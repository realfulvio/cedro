//! Dettatura dal vivo (Cedro 4 Labs): il microfono registra con pausa e ripresa, le frasi si chiudono da sole
//! alle pause del parlato e il motore della trascrizione le scrive mentre si detta.
//!
//! Due motori whisper: «Veloce» (large-v3-turbo) scrive ogni frase appena chiusa; con la scheda video scrive anche
//! in grigio la frase che si sta ancora dicendo. Il secondo motore (large-v3, ricerca a fascio 8 per «Massima»)
//! ripassa ogni frase qualche secondo dopo e corregge quello che il primo ha sentito male. Senza scheda video i
//! due motori insieme non stanno al passo: la ripassata si fa a Fine, su tutte le frasi.
//!
//! L'audio va su disco mentre si registra (WAV 16 kHz, intestazione aggiornata ogni secondo) e il documento si
//! salva a ogni frase: se Cedro o il PC si fermano, il dettato si riprende da dove era rimasto.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Il motore lavora a 16 kHz mono: il microfono si porta lì.
pub const RATE: u32 = 16_000;
/// 20 ms: il passo con cui si misura il parlato.
const FRAME: usize = (RATE / 50) as usize;
/// Una pausa di 0,7 s chiude la frase.
const PAUSA_FRASE: usize = (RATE as usize * 7) / 10;
/// L'audio tenuto prima dell'inizio del parlato (le consonanti iniziali sono deboli).
const PRIMA: usize = (RATE as usize * 3) / 10;
/// E quello tenuto dopo l'ultima parola.
const DOPO: usize = RATE as usize / 4;
/// Una frase lunga senza pause si taglia comunque: whisper lavora su 30 s.
const FRASE_MAX: usize = RATE as usize * 25;
/// Meno di 0,2 s di parlato non è una frase (un colpo di tosse, un clic).
const VOCE_MIN: usize = 10;
/// Due minuti di silenzio mettono in pausa da soli, se richiesto.
const SILENZIO_PAUSA: usize = RATE as usize * 120;

// ---------------------------------------------------------------- scelte

/// I modelli del documento: le sezioni in cui si detta.
pub struct Modello {
    pub nome: &'static str,
    pub titolo: &'static str,
    pub sezioni: &'static [&'static str],
}

pub const MODELLI: &[Modello] = &[
    Modello { nome: "Referto istologico", titolo: "Referto istologico", sezioni: &["Macroscopia", "Microscopia", "Diagnosi"] },
    Modello { nome: "Referto citologico", titolo: "Referto citologico", sezioni: &["Materiale", "Descrizione", "Diagnosi"] },
    Modello { nome: "Riscontro autoptico", titolo: "Riscontro autoptico", sezioni: &["Esame esterno", "Esame interno", "Diagnosi"] },
    Modello { nome: "Foglio vuoto", titolo: "Dettato", sezioni: &[""] },
];

pub const LINGUE: &[(&str, &str)] = &[("Italiano", "it"), ("English", "en"), ("Automatica", "auto")];
pub const RIPASSATE: &[&str] = &["Massima", "Buona", "Nessuna"];
/// La voce «Nessuna» di `RIPASSATE`: è la scelta preimpostata.
pub const RIPASSATA_NESSUNA: usize = 2;
/// Tutte le raccolte usano il dizionario di Cedro (anatomia patologica, veterinaria, laboratorio e biologia
/// molecolare insieme): la scelta dice quale si vuole, «Nessuno» lo spegne.
pub const TERMINI: &[&str] = &["Anatomia patologica", "Veterinaria", "Biotech e ricerca", "Nessuno"];
pub const FORMATI_AUDIO: &[&str] = &["FLAC", "WAV", "MP3"];

/// Le scelte del pannello, ricordate tra un dettato e l'altro.
#[derive(Clone, Debug, PartialEq)]
pub struct Scelte {
    pub lingua: usize,
    pub termini: usize,
    pub ripassata: usize,
    pub modello: usize,
    pub comandi: bool,
    pub cursore: bool,
    pub pausa_auto: bool,
    /// Il nome del microfono; vuoto = quello predefinito del sistema.
    pub microfono: String,
    pub word: bool,
    pub testo: bool,
    pub audio: bool,
    pub formato_audio: usize,
}

impl Default for Scelte {
    fn default() -> Self {
        Scelte {
            lingua: 0,
            termini: 0,
            // «Nessuna»: resta il testo scritto mentre parli; la ripassata col modello grande si sceglie.
            ripassata: RIPASSATA_NESSUNA,
            modello: 0,
            comandi: true,
            cursore: true,
            pausa_auto: true,
            microfono: String::new(),
            word: true,
            testo: false,
            audio: true,
            formato_audio: 0,
        }
    }
}

fn file_scelte() -> PathBuf {
    crate::trascrizione::data_dir().join("dettato.cfg")
}

impl Scelte {
    pub fn carica() -> Scelte {
        std::fs::read_to_string(file_scelte()).map(|t| Scelte::da_testo(&t)).unwrap_or_default()
    }

    pub fn salva(&self) {
        let _ = std::fs::create_dir_all(crate::trascrizione::data_dir());
        let _ = crate::engine::scrivi_sicuro(&file_scelte(), self.a_testo().as_bytes());
    }

    fn a_testo(&self) -> String {
        format!(
            "lingua={}\ntermini={}\nripassata={}\nmodello={}\ncomandi={}\ncursore={}\npausa_auto={}\nmicrofono={}\nword={}\ntesto={}\naudio={}\nformato_audio={}\nripassata_v=2\n",
            self.lingua, self.termini, self.ripassata, self.modello, self.comandi, self.cursore, self.pausa_auto, self.microfono, self.word, self.testo, self.audio, self.formato_audio
        )
    }

    fn da_testo(t: &str) -> Scelte {
        let mut s = Scelte::default();
        // Le scelte salvate dalla 0.69/0.70 scrivevano «Massima» anche a chi non l'aveva mai toccata (era la
        // preimpostata): senza il segno `ripassata_v` non si sa se fosse una scelta, quindi si riparte da «Nessuna».
        let mut versione_ripassata = 0;
        for riga in t.lines() {
            let Some((k, v)) = riga.split_once('=') else { continue };
            let n = |max: usize, d: usize| v.trim().parse::<usize>().ok().filter(|n| *n < max).unwrap_or(d);
            let b = v.trim() == "true";
            match k.trim() {
                "lingua" => s.lingua = n(LINGUE.len(), 0),
                "termini" => s.termini = n(TERMINI.len(), 0),
                "ripassata" => s.ripassata = n(RIPASSATE.len(), RIPASSATA_NESSUNA),
                "ripassata_v" => versione_ripassata = n(10, 0),
                "modello" => s.modello = n(MODELLI.len(), 0),
                "comandi" => s.comandi = b,
                "cursore" => s.cursore = b,
                "pausa_auto" => s.pausa_auto = b,
                "microfono" => s.microfono = v.trim().to_string(),
                "word" => s.word = b,
                "testo" => s.testo = b,
                "audio" => s.audio = b,
                "formato_audio" => s.formato_audio = n(FORMATI_AUDIO.len(), 0),
                _ => {}
            }
        }
        if versione_ripassata < 2 {
            s.ripassata = RIPASSATA_NESSUNA;
        }
        if !(s.word || s.testo || s.audio) {
            s.word = true;
        }
        s
    }

    pub fn lingua_codice(&self) -> &'static str {
        LINGUE.get(self.lingua).map_or("it", |l| l.1)
    }

    /// Il glossario per il motore: i termini pronti (in italiano) più «Le mie parole».
    pub fn glossario(&self, mie: &[MiaParola]) -> Option<String> {
        let mut g: Vec<String> = Vec::new();
        // «anatomia»: istotipi, gradi e anticorpi dei referti umani; «veterinaria» anche per biotech e ricerca. Il
        // dizionario delle correzioni è lo stesso, cambia l'esempio dato al modello.
        match self.termini {
            0 => g.push("anatomia".into()),
            t if t + 1 < TERMINI.len() => g.push("veterinaria".into()),
            _ => {}
        }
        for p in mie {
            if !g.iter().any(|x| x.eq_ignore_ascii_case(&p.giusta)) {
                g.push(p.giusta.clone());
            }
        }
        (!g.is_empty()).then(|| g.join(", "))
    }
}

// ---------------------------------------------------------------- le mie parole

/// Una parola che il motore sbaglia e come va scritta. `sbagliata` vuota: solo da suggerire al motore.
#[derive(Clone, Debug, PartialEq)]
pub struct MiaParola {
    pub sbagliata: String,
    pub giusta: String,
}

fn file_mie_parole() -> PathBuf {
    crate::trascrizione::data_dir().join("le-mie-parole.txt")
}

pub fn mie_parole() -> Vec<MiaParola> {
    std::fs::read_to_string(file_mie_parole()).map(|t| mie_parole_da_testo(&t)).unwrap_or_default()
}

fn mie_parole_da_testo(t: &str) -> Vec<MiaParola> {
    t.lines()
        .map(str::trim)
        .filter(|r| !r.is_empty() && !r.starts_with('#'))
        .map(|r| match r.split_once("=>") {
            Some((a, b)) => MiaParola { sbagliata: a.trim().to_string(), giusta: b.trim().to_string() },
            None => MiaParola { sbagliata: String::new(), giusta: r.to_string() },
        })
        .filter(|p| !p.giusta.is_empty())
        .collect()
}

/// Ricorda che `sbagliata` si scrive `giusta` (da ora in tutti i dettati).
pub fn ricorda(sbagliata: &str, giusta: &str) -> Result<Vec<MiaParola>, String> {
    let mut tutte = mie_parole();
    let s = sbagliata.trim();
    let g = giusta.trim();
    if g.is_empty() {
        return Ok(tutte);
    }
    tutte.retain(|p| !(p.sbagliata.eq_ignore_ascii_case(s) && !s.is_empty()));
    if s.eq_ignore_ascii_case(g) || s.is_empty() {
        if !tutte.iter().any(|p| p.sbagliata.is_empty() && p.giusta == g) {
            tutte.push(MiaParola { sbagliata: String::new(), giusta: g.to_string() });
        }
    } else {
        tutte.push(MiaParola { sbagliata: s.to_string(), giusta: g.to_string() });
    }
    scrivi_mie_parole(&tutte)?;
    Ok(tutte)
}

pub fn dimentica(giusta: &str) -> Result<Vec<MiaParola>, String> {
    let mut tutte = mie_parole();
    tutte.retain(|p| p.giusta != giusta);
    scrivi_mie_parole(&tutte)?;
    Ok(tutte)
}

fn scrivi_mie_parole(tutte: &[MiaParola]) -> Result<(), String> {
    let mut t = String::from("# Le mie parole di Cedro: «sbagliata => giusta», oppure solo la parola giusta.\n");
    for p in tutte {
        if p.sbagliata.is_empty() {
            t.push_str(&format!("{}\n", p.giusta));
        } else {
            t.push_str(&format!("{} => {}\n", p.sbagliata, p.giusta));
        }
    }
    let _ = std::fs::create_dir_all(crate::trascrizione::data_dir());
    crate::engine::scrivi_sicuro(&file_mie_parole(), t.as_bytes()).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- il testo

fn is_parola(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '’' || c == '-'
}

/// Il testo diviso in parole e in quello che sta tra le parole, per sostituire e colorare.
pub fn pezzi(t: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut inizio = 0;
    let mut tipo: Option<bool> = None;
    for (i, c) in t.char_indices() {
        let p = is_parola(c);
        match tipo {
            Some(x) if x == p => {}
            Some(x) => {
                out.push((x, &t[inizio..i]));
                inizio = i;
                tipo = Some(p);
            }
            None => tipo = Some(p),
        }
    }
    if let Some(x) = tipo {
        out.push((x, &t[inizio..]));
    }
    out
}

/// Le parole del testo, nell'ordine.
pub fn parole(t: &str) -> Vec<&str> {
    pezzi(t).into_iter().filter(|(p, _)| *p).map(|(_, s)| s).collect()
}

/// Le correzioni di «Le mie parole» (anche di più parole: «sindrome di sharp»): il testo nuovo e gli indici
/// delle parole che ne sono uscite.
pub fn applica_mie_parole(t: &str, mie: &[MiaParola]) -> (String, Vec<usize>) {
    let mut testo = t.to_string();
    for p in mie.iter().filter(|p| !p.sbagliata.is_empty()) {
        testo = sostituisci_parole(&testo, &p.sbagliata, &p.giusta);
    }
    let giuste: Vec<Vec<String>> = mie.iter().map(|p| parole(&p.giusta).iter().map(|w| w.to_lowercase()).collect()).filter(|v: &Vec<String>| !v.is_empty()).collect();
    let ws: Vec<String> = parole(&testo).iter().map(|w| w.to_lowercase()).collect();
    let mut verdi = Vec::new();
    for g in &giuste {
        if g.len() > ws.len() {
            continue;
        }
        for i in 0..=ws.len() - g.len() {
            if ws[i..i + g.len()] == g[..] {
                verdi.extend(i..i + g.len());
            }
        }
    }
    verdi.sort_unstable();
    verdi.dedup();
    (testo, verdi)
}

/// Sostituisce la sequenza di parole `da` (senza badare a maiuscole) con `a`, solo a parole intere.
fn sostituisci_parole(t: &str, da: &str, a: &str) -> String {
    let cerca: Vec<String> = parole(da).iter().map(|w| w.to_lowercase()).collect();
    if cerca.is_empty() {
        return t.to_string();
    }
    let pz = pezzi(t);
    let idx: Vec<usize> = pz.iter().enumerate().filter(|(_, (p, _))| *p).map(|(i, _)| i).collect();
    let mut out = String::new();
    let mut k = 0; // indice in pz
    let mut w = 0; // indice in idx
    while k < pz.len() {
        if pz[k].0 && w + cerca.len() <= idx.len() && idx[w] == k {
            let combacia = (0..cerca.len()).all(|j| pz[idx[w + j]].1.to_lowercase() == cerca[j])
                // tra le parole della sequenza solo spazi
                && (0..cerca.len().saturating_sub(1)).all(|j| (idx[w + j] + 1..idx[w + j + 1]).all(|m| pz[m].1.trim().is_empty()));
            if combacia {
                let prima = pz[k].1;
                // La maiuscola a inizio frase resta.
                if prima.chars().next().is_some_and(char::is_uppercase) && a.chars().next().is_some_and(char::is_lowercase) {
                    out.push_str(&maiuscola(a));
                } else {
                    out.push_str(a);
                }
                k = idx[w + cerca.len() - 1] + 1;
                w += cerca.len();
                continue;
            }
        }
        if pz[k].0 {
            w += 1;
        }
        out.push_str(pz[k].1);
        k += 1;
    }
    out
}

fn maiuscola(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

fn minuscola_iniziale(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        // «TC», «HE»: le sigle restano come sono.
        Some(f) if c.clone().next().is_some_and(|n| n.is_lowercase()) => f.to_lowercase().chain(c).collect(),
        Some(f) => std::iter::once(f).chain(c).collect(),
        None => String::new(),
    }
}

/// Un comando detto da solo: non si scrive, cambia il documento.
#[derive(Clone, Debug, PartialEq)]
pub enum Comando {
    /// «sezione diagnosi», «vai a microscopia»: l'indice della sezione del modello.
    Sezione(usize),
    /// «cancella l'ultima frase», «cancella».
    CancellaUltima,
    /// «nuovo paragrafo», «a capo».
    NuovoParagrafo,
}

fn normalizza(t: &str) -> String {
    parole(&t.to_lowercase()).join(" ").replace('’', "'")
}

/// Riconosce un comando detto da solo.
pub fn comando(t: &str, sezioni: &[&str]) -> Option<Comando> {
    let n = normalizza(t);
    let n = n.trim();
    if matches!(n, "cancella l'ultima frase" | "cancella ultima frase" | "cancella la frase" | "cancella" | "annulla") {
        return Some(Comando::CancellaUltima);
    }
    if matches!(n, "nuovo paragrafo" | "a capo" | "punto a capo" | "vai a capo") {
        return Some(Comando::NuovoParagrafo);
    }
    for pref in ["sezione ", "vai a ", "vai alla ", "vai al ", "passa a ", "passa alla "] {
        if let Some(resto) = n.strip_prefix(pref) {
            let resto = resto.trim();
            if let Some(i) = sezioni.iter().position(|s| !s.is_empty() && normalizza(s) == resto) {
                return Some(Comando::Sezione(i));
            }
        }
    }
    // Il nome della sezione da solo («Diagnosi.»).
    sezioni.iter().position(|s| !s.is_empty() && normalizza(s) == n).map(Comando::Sezione)
}

/// La punteggiatura detta a voce dentro la frase: «virgola», «due punti», «apri parentesi»…
pub fn punteggiatura(t: &str) -> String {
    // Whisper scrive già la punteggiatura che sente nella voce; qui si tolgono le parole dette apposta.
    const REGOLE: &[(&str, &str)] = &[
        ("punto e virgola", ";"),
        ("due punti", ":"),
        ("punto interrogativo", "?"),
        ("punto esclamativo", "!"),
        ("apri parentesi", "("),
        ("aperta parentesi", "("),
        ("chiudi parentesi", ")"),
        ("chiusa parentesi", ")"),
        ("apri virgolette", "«"),
        ("chiudi virgolette", "»"),
        ("punto a capo", ".\n"),
        ("nuova riga", "\n"),
        ("virgola", ","),
    ];
    let pz = pezzi(t);
    // gli indici (in pz) delle parole
    let idx: Vec<usize> = pz.iter().enumerate().filter(|(_, (p, _))| *p).map(|(i, _)| i).collect();
    let mut out = String::new();
    let mut k = 0;
    let mut w = 0;
    // dopo un segno detto: la punteggiatura che whisper aveva messo lì si salta
    let mut salta = false;
    while k < pz.len() {
        let (p, s) = pz[k];
        if !p {
            if salta {
                let resto = s.trim_start_matches([',', '.', ';', ':', ' ']);
                if !out.ends_with(['\n', '(', '«']) && !resto.starts_with(' ') && !resto.is_empty() || (!out.ends_with(['\n', '(', '«']) && resto.is_empty() && k + 1 < pz.len()) {
                    out.push(' ');
                }
                out.push_str(resto.trim_start());
                salta = false;
            } else {
                out.push_str(s);
            }
            k += 1;
            continue;
        }
        let mut detto: Option<(&str, usize)> = None;
        for (frase, segno) in REGOLE {
            let d: Vec<&str> = frase.split(' ').collect();
            if w + d.len() <= idx.len() && (0..d.len()).all(|j| pz[idx[w + j]].1.to_lowercase() == d[j]) {
                detto = Some((segno, d.len()));
                break;
            }
        }
        // «punto» solo come ultima parola: in mezzo è una parola vera («punto di repere»).
        if detto.is_none() && s.eq_ignore_ascii_case("punto") && w + 1 == idx.len() {
            detto = Some((".", 1));
        }
        let Some((segno, n)) = detto else {
            out.push_str(s);
            w += 1;
            k += 1;
            continue;
        };
        if segno == "(" || segno == "«" {
            if !out.is_empty() && !out.ends_with([' ', '\n']) {
                out.push(' ');
            }
            out.push_str(segno);
            // lo spazio dopo la parentesi aperta si toglie
            k = idx[w + n - 1] + 1;
            w += n;
            if k < pz.len() && !pz[k].0 {
                let resto = pz[k].1.trim_start_matches([',', ' ']);
                out.push_str(resto.trim_start());
                k += 1;
            }
            continue;
        }
        // un segno detto sostituisce quello che whisper aveva messo prima
        while out.ends_with([' ', ',', '.', ';', ':']) {
            out.pop();
        }
        out.push_str(segno);
        k = idx[w + n - 1] + 1;
        w += n;
        salta = true;
        if segno.ends_with('\n') {
            // dopo l'a capo niente spazio
            if k < pz.len() && !pz[k].0 {
                k += 1;
            }
            salta = false;
        }
    }
    // Dopo un punto a capo la frase riparte con la maiuscola.
    let mut res = String::new();
    let mut su = false;
    for c in out.chars() {
        if su && c.is_alphabetic() {
            res.extend(c.to_uppercase());
            su = false;
            continue;
        }
        if c == '\n' {
            su = true;
        }
        res.push(c);
    }
    res.trim().to_string()
}

/// Lo stato di una frase nel documento (i colori della legenda).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stato {
    /// Scritta dal motore veloce, la ripassata deve ancora arrivare.
    Scritta,
    /// Definitiva (ripassata, o senza ripassata).
    Definitiva,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frase {
    pub id: u32,
    pub testo: String,
    pub stato: Stato,
    pub sezione: usize,
    /// La frase apre un paragrafo nuovo.
    pub paragrafo: bool,
    /// Le parole (per indice) corrette da «Le mie parole» o dai termini.
    pub verdi: Vec<usize>,
    /// Le parole cambiate dalla ripassata.
    pub gialle: Vec<usize>,
    /// Il testo uscito dal motore, prima delle correzioni di Cedro (per la ripassata).
    pub grezzo: String,
    /// Toccata a mano: la ripassata non la cambia più.
    pub a_mano: bool,
    /// Inizio e fine nell'audio (secondi).
    pub t0: f64,
    pub t1: f64,
}

/// Il documento che si detta.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Documento {
    pub modello: usize,
    pub frasi: Vec<Frase>,
    /// La sezione dove si scrive.
    pub cursore: usize,
    /// La prossima frase apre un paragrafo.
    pub a_capo: bool,
}

impl Documento {
    pub fn nuovo(modello: usize) -> Documento {
        Documento { modello: modello.min(MODELLI.len() - 1), ..Default::default() }
    }

    pub fn sezioni(&self) -> &'static [&'static str] {
        MODELLI[self.modello.min(MODELLI.len() - 1)].sezioni
    }

    /// Una frase nuova dal motore veloce. `false` se era un comando (non scritta).
    pub fn aggiungi(&mut self, id: u32, grezzo: &str, t0: f64, t1: f64, scelte: &Scelte, mie: &[MiaParola]) -> bool {
        let grezzo = grezzo.trim();
        if grezzo.is_empty() {
            return false;
        }
        if scelte.comandi {
            if let Some(c) = comando(grezzo, self.sezioni()) {
                match c {
                    Comando::Sezione(i) => {
                        self.cursore = i;
                        self.a_capo = false;
                    }
                    Comando::NuovoParagrafo => self.a_capo = true,
                    Comando::CancellaUltima => {
                        if let Some(k) = self.frasi.iter().rposition(|f| f.sezione == self.cursore) {
                            self.frasi.remove(k);
                        }
                    }
                }
                return false;
            }
        }
        let (testo, verdi) = self.rifinisci(grezzo, scelte, mie, self.cursore, None);
        let paragrafo = std::mem::take(&mut self.a_capo);
        // La frase va in fondo alla sua sezione.
        let dove = self.frasi.iter().rposition(|f| f.sezione <= self.cursore).map_or(0, |k| k + 1);
        self.frasi.insert(
            dove,
            Frase { id, testo, stato: Stato::Scritta, sezione: self.cursore, paragrafo, verdi, gialle: Vec::new(), grezzo: grezzo.to_string(), a_mano: false, t0, t1 },
        );
        true
    }

    /// La ripassata della frase `id`: il testo nuovo, con in giallo le parole cambiate.
    pub fn ripassa(&mut self, id: u32, grezzo: &str, scelte: &Scelte, mie: &[MiaParola]) {
        let Some(k) = self.frasi.iter().position(|f| f.id == id) else { return };
        let grezzo = grezzo.trim();
        if self.frasi[k].a_mano || grezzo.is_empty() {
            self.frasi[k].stato = Stato::Definitiva;
            return;
        }
        let sezione = self.frasi[k].sezione;
        // Il modello veloce non aveva capito «sezione diagnosi» («sezione di Aniosi»): la ripassata sì. La frase
        // diventa il comando, e quello che è stato detto dopo (fino al comando seguente) passa nella sezione giusta.
        if scelte.comandi {
            if let Some(Comando::Sezione(i)) = comando(grezzo, self.sezioni()) {
                self.frasi.remove(k);
                let mut dopo = Vec::new();
                let mut j = 0;
                while j < self.frasi.len() {
                    if self.frasi[j].id > id && self.frasi[j].sezione == sezione {
                        dopo.push(self.frasi.remove(j));
                    } else {
                        j += 1;
                    }
                }
                for mut f in dopo {
                    f.sezione = i;
                    let dove = self.frasi.iter().rposition(|g| g.sezione <= i).map_or(0, |k| k + 1);
                    self.frasi.insert(dove, f);
                }
                if self.cursore == sezione {
                    self.cursore = i;
                }
                return;
            }
        }
        // Il modello grande a volte toglie punti e maiuscole: se le parole sono le stesse resta il testo di prima,
        // se sono cambiate ma manca il punto in fondo si rimette quello di prima.
        let chiave = |t: &str| t.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>()).filter(|w| !w.is_empty()).collect::<Vec<_>>();
        if scelte.comandi && chiave(&punteggiatura(grezzo)) == chiave(&self.frasi[k].testo) || chiave(grezzo) == chiave(&self.frasi[k].testo) {
            let f = &mut self.frasi[k];
            f.grezzo = grezzo.to_string();
            f.stato = Stato::Definitiva;
            return;
        }
        let (mut testo, verdi) = self.rifinisci(grezzo, scelte, mie, sezione, Some(k));
        let fine_prima = self.frasi[k].testo.trim_end().chars().last().filter(|c| matches!(c, '.' | '?' | '!'));
        if let Some(c) = fine_prima {
            let t = testo.trim_end().trim_end_matches([',', ';']);
            if !t.ends_with(['.', '?', '!', ':']) {
                testo = format!("{t}{c}");
            }
        }
        let gialle = cambiate(&self.frasi[k].testo, &testo);
        let f = &mut self.frasi[k];
        f.testo = testo;
        f.verdi = verdi;
        f.gialle = gialle;
        f.grezzo = grezzo.to_string();
        f.stato = Stato::Definitiva;
    }

    /// La frase non ha ripassata: resta com'è, nera.
    pub fn conferma(&mut self, id: u32) {
        if let Some(f) = self.frasi.iter_mut().find(|f| f.id == id) {
            f.stato = Stato::Definitiva;
        }
    }

    fn rifinisci(&self, grezzo: &str, scelte: &Scelte, mie: &[MiaParola], sezione: usize, k: Option<usize>) -> (String, Vec<usize>) {
        let mut t = if scelte.comandi { punteggiatura(grezzo) } else { grezzo.to_string() };
        // La maiuscola dipende da cosa viene prima: whisper la mette sempre, a metà periodo va tolta.
        let prima = match k {
            Some(k) => self.frasi[..k].iter().rev().find(|f| f.sezione == sezione),
            None => self.frasi.iter().rev().find(|f| f.sezione == sezione),
        };
        let continua = prima.is_some_and(|p| !p.testo.trim_end().ends_with(['.', '?', '!', ':', '\n'])) && !self.a_capo;
        if continua {
            t = minuscola_iniziale(&t);
        } else {
            t = maiuscola(&t);
        }
        applica_mie_parole(&t, mie)
    }

    /// Corregge a mano la parola numero `parola` della frase `id`.
    pub fn correggi(&mut self, id: u32, parola: usize, nuova: &str) -> Option<String> {
        let f = self.frasi.iter_mut().find(|f| f.id == id)?;
        let pz = pezzi(&f.testo);
        let mut n = 0;
        let mut vecchia = None;
        let mut out = String::new();
        for (p, s) in pz {
            if p {
                if n == parola {
                    vecchia = Some(s.to_string());
                    out.push_str(nuova.trim());
                } else {
                    out.push_str(s);
                }
                n += 1;
            } else {
                out.push_str(s);
            }
        }
        let vecchia = vecchia?;
        f.testo = out;
        f.a_mano = true;
        f.stato = Stato::Definitiva;
        f.gialle.retain(|i| *i != parola);
        if !f.verdi.contains(&parola) {
            f.verdi.push(parola);
        }
        Some(vecchia)
    }

    /// Le frasi di una sezione divise in paragrafi.
    pub fn paragrafi(&self, sezione: usize) -> Vec<Vec<&Frase>> {
        let mut out: Vec<Vec<&Frase>> = Vec::new();
        for f in self.frasi.iter().filter(|f| f.sezione == sezione) {
            if f.paragrafo || out.is_empty() {
                out.push(Vec::new());
            }
            out.last_mut().unwrap().push(f);
        }
        out
    }

    /// Il testo di un paragrafo (le frasi unite, i «a capo» detti a voce restano).
    pub fn testo_paragrafo(p: &[&Frase]) -> String {
        let mut t = String::new();
        for f in p {
            if !t.is_empty() && !t.ends_with('\n') {
                t.push(' ');
            }
            t.push_str(&f.testo);
        }
        t
    }

    pub fn vuoto(&self) -> bool {
        self.frasi.is_empty()
    }

    pub fn da_ripassare(&self) -> usize {
        self.frasi.iter().filter(|f| f.stato == Stato::Scritta).count()
    }

    pub fn parole_totali(&self) -> usize {
        self.frasi.iter().map(|f| parole(&f.testo).len()).sum()
    }

    // ------------------------------------------------ salvataggio della bozza (per riprendere dopo un arresto)

    pub fn a_json(&self) -> serde_json::Value {
        serde_json::json!({
            "modello": self.modello,
            "cursore": self.cursore,
            "frasi": self.frasi.iter().map(|f| serde_json::json!({
                "id": f.id, "testo": f.testo, "def": f.stato == Stato::Definitiva, "sezione": f.sezione,
                "paragrafo": f.paragrafo, "verdi": f.verdi, "gialle": f.gialle, "grezzo": f.grezzo, "a_mano": f.a_mano,
                "t0": f.t0, "t1": f.t1,
            })).collect::<Vec<_>>(),
        })
    }

    pub fn da_json(v: &serde_json::Value) -> Documento {
        let n = |v: &serde_json::Value| v.as_u64().unwrap_or(0) as usize;
        let lista = |v: &serde_json::Value| v.as_array().map(|a| a.iter().filter_map(|x| x.as_u64()).map(|x| x as usize).collect()).unwrap_or_default();
        let mut d = Documento::nuovo(n(&v["modello"]));
        let sez = d.sezioni().len();
        d.cursore = n(&v["cursore"]).min(sez - 1);
        for f in v["frasi"].as_array().into_iter().flatten() {
            d.frasi.push(Frase {
                id: f["id"].as_u64().unwrap_or(0) as u32,
                testo: f["testo"].as_str().unwrap_or_default().to_string(),
                stato: if f["def"].as_bool().unwrap_or(true) { Stato::Definitiva } else { Stato::Scritta },
                sezione: n(&f["sezione"]).min(sez - 1),
                paragrafo: f["paragrafo"].as_bool().unwrap_or(false),
                verdi: lista(&f["verdi"]),
                gialle: lista(&f["gialle"]),
                grezzo: f["grezzo"].as_str().unwrap_or_default().to_string(),
                a_mano: f["a_mano"].as_bool().unwrap_or(false),
                t0: f["t0"].as_f64().unwrap_or(0.0),
                t1: f["t1"].as_f64().unwrap_or(0.0),
            });
        }
        d
    }
}

/// Gli indici delle parole di `nuovo` che non erano in `vecchio` (confronto parola per parola, LCS).
pub fn cambiate(vecchio: &str, nuovo: &str) -> Vec<usize> {
    let a: Vec<String> = parole(vecchio).iter().map(|w| w.to_lowercase()).collect();
    let b: Vec<String> = parole(nuovo).iter().map(|w| w.to_lowercase()).collect();
    let (n, m) = (a.len(), b.len());
    let mut l = vec![vec![0u16; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i][j] = if a[i] == b[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while j < m {
        if i < n && a[i] == b[j] {
            i += 1;
            j += 1;
        } else if i < n && l[i + 1][j] >= l[i][j + 1] {
            i += 1;
        } else {
            out.push(j);
            j += 1;
        }
    }
    out
}

// ---------------------------------------------------------------- salvare

fn xml(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// La riga sotto il titolo: data, durata, chi ha dettato.
pub fn riga_meta(secondi: f64, caso: Option<&str>) -> String {
    let min = (secondi / 60.0).floor() as u64;
    let s = (secondi as u64) % 60;
    let mut t = crate::i18n::tr_string(&format!("Dettato del {} · {min}:{s:02} di audio", crate::trascrizione::today_text()));
    if let Some(c) = caso.filter(|c| !c.is_empty()) {
        t.push_str(&format!(" · {c}"));
    }
    t
}

/// Il dettato come testo semplice.
pub fn testo_bytes(doc: &Documento, meta: &str) -> Vec<u8> {
    let m = &MODELLI[doc.modello.min(MODELLI.len() - 1)];
    let mut out = format!("{}\n{meta}\n", crate::i18n::tr(m.titolo));
    for (i, s) in m.sezioni.iter().enumerate() {
        let ps = doc.paragrafi(i);
        if !s.is_empty() {
            out.push_str(&format!("\n{}\n", crate::i18n::tr(s).to_uppercase()));
        } else {
            out.push('\n');
        }
        for p in ps {
            out.push_str(&Documento::testo_paragrafo(&p));
            out.push('\n');
        }
    }
    out.into_bytes()
}

/// Il dettato come documento Word: titolo, riga della data, le sezioni del modello con i paragrafi.
pub fn docx_bytes(doc: &Documento, meta: &str, lang: &str) -> Vec<u8> {
    let m = &MODELLI[doc.modello.min(MODELLI.len() - 1)];
    let p = |stile: &str, t: &str| format!("<w:p><w:pPr><w:pStyle w:val=\"{stile}\"/></w:pPr><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>", xml(t));
    let mut body = p("Title", &crate::i18n::tr_string(m.titolo));
    body.push_str(&p("Meta", meta));
    for (i, s) in m.sezioni.iter().enumerate() {
        if !s.is_empty() {
            body.push_str(&p("Sezione", &crate::i18n::tr_string(s).to_uppercase()));
        }
        for par in doc.paragrafi(i) {
            let t = Documento::testo_paragrafo(&par);
            // Le righe dette a voce («nuova riga») restano righe del paragrafo.
            let mut runs = String::new();
            for (k, riga) in t.split('\n').enumerate() {
                if k > 0 {
                    runs.push_str("<w:r><w:br/></w:r>");
                }
                runs.push_str(&format!("<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>", xml(riga)));
            }
            body.push_str(&format!("<w:p>{runs}</w:p>"));
        }
    }
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"567\" w:footer=\"567\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    );
    let types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
</Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
</Relationships>";
    let word_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
</Relationships>";
    let lingua = match lang {
        "en" => "en-GB",
        _ => "it-IT",
    };
    let styles = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\"/>\
<w:sz w:val=\"22\"/><w:lang w:val=\"{lingua}\"/></w:rPr></w:rPrDefault>\
<w:pPrDefault><w:pPr><w:spacing w:after=\"160\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/><w:pPr><w:jc w:val=\"both\"/></w:pPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/>\
<w:pPr><w:jc w:val=\"left\"/><w:spacing w:after=\"60\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"1F3864\"/><w:sz w:val=\"36\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Meta\"><w:name w:val=\"Meta\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/>\
<w:pPr><w:jc w:val=\"left\"/><w:pBdr><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"6\" w:color=\"D6DEE5\"/></w:pBdr><w:spacing w:after=\"280\"/></w:pPr><w:rPr><w:color w:val=\"5D7080\"/><w:sz w:val=\"20\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Sezione\"><w:name w:val=\"Sezione del referto\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/>\
<w:pPr><w:keepNext/><w:jc w:val=\"left\"/><w:spacing w:before=\"240\" w:after=\"80\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"1F3864\"/><w:spacing w:val=\"10\"/><w:sz w:val=\"20\"/></w:rPr></w:style>\
</w:styles>"
    );
    crate::zipstore::zip_archive(&[
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("word/document.xml", document.as_bytes()),
        ("word/_rels/document.xml.rels", word_rels.as_bytes()),
        ("word/styles.xml", styles.as_bytes()),
    ])
}

/// Il nome libero per `base.ext` in `dir`: con `aggiungi` «base (2).ext», altrimenti si sovrascrive.
pub fn nome_libero(dir: &Path, base: &str, ext: &str, aggiungi: bool) -> PathBuf {
    let p = dir.join(format!("{base}.{ext}"));
    if !aggiungi || !p.exists() {
        return p;
    }
    let mut n = 2;
    loop {
        let p = dir.join(format!("{base} ({n}).{ext}"));
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

/// Il dettato salvato da un lavoro del motore (azione «dettato», il banco del telefono): un file alla volta.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Uscita {
    /// 0 Word, 1 testo, 2 audio FLAC.
    pub formato: u8,
    pub caso: Option<String>,
    /// La durata del dettato, in secondi (va nella riga sotto il titolo).
    pub secondi: u32,
    /// La lingua del documento Word («it», «en»).
    pub lingua: String,
    /// Non ancora confermato: il nome finisce in «_bozza».
    pub bozza: bool,
}

/// Il nome dei file del dettato: il codice del caso, oppure «Dettato» e la data.
pub fn nome_base(caso: Option<&str>) -> String {
    match caso.map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => format!("{c}_dettato"),
        None => {
            let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
            let (y, m, d) = crate::firma::asn1::civil_from_days(secs.div_euclid(86_400));
            format!("{} {y:04}-{m:02}-{d:02}", crate::i18n::tr_string("Dettato"))
        }
    }
}

/// I byte del documento per l'azione «dettato»: dal file della bozza (`documento.json`) il Word o il testo.
pub fn uscita_bytes(bozza: &Path, u: &Uscita) -> Result<Vec<u8>, String> {
    let t = std::fs::read_to_string(bozza).map_err(|e| format!("bozza del dettato: {e}"))?;
    let v: serde_json::Value = serde_json::from_str(&t).map_err(|e| format!("bozza del dettato: {e}"))?;
    let doc = Documento::da_json(&v["documento"]);
    if doc.vuoto() {
        return Err(crate::i18n::tr_string("Il dettato è vuoto: non c'è niente da salvare"));
    }
    let meta = riga_meta(u.secondi as f64, u.caso.as_deref());
    Ok(if u.formato == 1 { testo_bytes(&doc, &meta) } else { docx_bytes(&doc, &meta, if u.lingua.is_empty() { "it" } else { &u.lingua }) })
}

/// Salva il dettato nei formati scelti. Ritorna i file scritti.
pub fn salva(doc: &Documento, audio: Option<&Path>, secondi: f64, scelte: &Scelte, dir: &Path, base: &str, aggiungi: bool, caso: Option<&str>) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cartella {}: {e}", dir.display()))?;
    let meta = riga_meta(secondi, caso);
    let mut scritti = Vec::new();
    if scelte.word {
        let p = nome_libero(dir, base, "docx", aggiungi);
        crate::engine::scrivi_sicuro(&p, &docx_bytes(doc, &meta, scelte.lingua_codice())).map_err(|e| format!("{}: {e}", p.display()))?;
        scritti.push(p);
    }
    if scelte.testo {
        let p = nome_libero(dir, base, "txt", aggiungi);
        crate::engine::scrivi_sicuro(&p, &testo_bytes(doc, &meta)).map_err(|e| format!("{}: {e}", p.display()))?;
        scritti.push(p);
    }
    if scelte.audio {
        if let Some(wav) = audio.filter(|a| a.exists()) {
            let opts = crate::engine::Options::default();
            let (ext, r) = match scelte.formato_audio {
                1 => ("wav", None),
                2 => ("mp3", Some(2u8)),
                _ => ("flac", None),
            };
            let p = nome_libero(dir, base, ext, aggiungi);
            match (scelte.formato_audio, r) {
                (1, _) => std::fs::copy(wav, &p).map(|_| ()).map_err(|e| e.to_string())?,
                (2, Some(q)) => crate::audio::to_mp3(wav, &p, q, &opts)?,
                _ => crate::audio::to_flac(wav, &p, &opts)?,
            }
            scritti.push(p);
        }
    }
    Ok(scritti)
}

// ---------------------------------------------------------------- le cartelle dei dettati (ripresa)

/// La cartella dei dettati in corso: una per dettato, con l'audio e la bozza.
pub fn cartella_dettati() -> PathBuf {
    crate::trascrizione::data_dir().join("dettati")
}

/// Un dettato rimasto a metà (Cedro chiuso o PC spento prima di salvare).
pub struct Interrotto {
    pub dir: PathBuf,
    pub doc: Documento,
    pub secondi: f64,
}

pub fn interrotto() -> Option<Interrotto> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(cartella_dettati()).ok()?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for dir in dirs.into_iter().rev() {
        if dir.join("salvato").exists() {
            continue;
        }
        let Ok(t) = std::fs::read_to_string(dir.join("documento.json")) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { continue };
        let doc = Documento::da_json(&v["documento"]);
        if doc.vuoto() {
            continue;
        }
        let secondi = v["secondi"].as_f64().unwrap_or(0.0);
        return Some(Interrotto { dir, doc, secondi });
    }
    None
}

/// Salva la bozza del dettato (a ogni frase).
pub fn salva_bozza(dir: &Path, doc: &Documento, secondi: f64) {
    let v = serde_json::json!({"documento": doc.a_json(), "secondi": secondi});
    let tmp = dir.join("documento.json.tmp");
    if std::fs::write(&tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, dir.join("documento.json"));
    }
}

/// Il dettato è salvato: la cartella non va più ripresa, e si fa pulizia dei dettati vecchi.
pub fn chiudi_cartella(dir: &Path) {
    let _ = std::fs::write(dir.join("salvato"), b"");
    let _ = std::fs::remove_dir_all(dir.join("frasi"));
    // Si tengono gli ultimi 5 dettati salvati (l'audio WAV può servire), gli altri si cancellano.
    if let Ok(rd) = std::fs::read_dir(cartella_dettati()) {
        let mut salvati: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join("salvato").exists()).collect();
        salvati.sort();
        let n = salvati.len();
        for d in salvati.into_iter().take(n.saturating_sub(5)) {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}

fn nuova_cartella() -> Result<PathBuf, String> {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut dir = cartella_dettati().join(format!("{secs}"));
    let mut n = 2;
    while dir.exists() {
        dir = cartella_dettati().join(format!("{secs}-{n}"));
        n += 1;
    }
    std::fs::create_dir_all(dir.join("frasi")).map_err(|e| format!("cartella del dettato: {e}"))?;
    Ok(dir)
}

// ---------------------------------------------------------------- dove finisce la frase

/// Taglia il parlato in frasi dalle pause: misura l'energia ogni 20 ms contro il rumore di fondo, che si adatta
/// alla stanza. Le posizioni sono in campioni dall'inizio della registrazione (senza le pause).
pub struct Taglio {
    pos: usize,
    resto: Vec<i16>,
    fondo: f32,
    inizio: Option<usize>,
    /// Fine dell'ultimo blocco con voce.
    ultima_voce: usize,
    /// Blocchi con voce di fila (per partire) e nella frase (per tenerla).
    di_fila: usize,
    voce_frase: usize,
    /// Dove finisce l'ultima frase tagliata: la successiva non può ripartire prima.
    ultimo_taglio: usize,
}

impl Default for Taglio {
    fn default() -> Self {
        Self::new()
    }
}

impl Taglio {
    pub fn new() -> Taglio {
        Taglio { pos: 0, resto: Vec::new(), fondo: 120.0, inizio: None, ultima_voce: 0, di_fila: 0, voce_frase: 0, ultimo_taglio: 0 }
    }

    /// I campioni registrati finora.
    pub fn pos(&self) -> usize {
        self.pos + self.resto.len()
    }

    /// L'inizio della frase che si sta dicendo.
    pub fn aperta(&self) -> Option<usize> {
        self.inizio
    }

    /// Da quanti campioni non si sente voce.
    pub fn silenzio(&self) -> usize {
        self.pos.saturating_sub(self.ultima_voce)
    }

    /// Aggiunge audio; ritorna le frasi chiuse (inizio, fine).
    pub fn spingi(&mut self, s: &[i16]) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        self.resto.extend_from_slice(s);
        let n = self.resto.len() / FRAME * FRAME;
        let blocchi: Vec<i16> = self.resto.drain(..n).collect();
        for b in blocchi.chunks(FRAME) {
            let rms = (b.iter().map(|&x| (x as f32) * (x as f32)).sum::<f32>() / FRAME as f32).sqrt();
            let soglia = (self.fondo * 3.2).max(260.0);
            let voce = rms > soglia;
            let start = self.pos;
            self.pos += FRAME;
            if voce {
                self.di_fila += 1;
                self.ultima_voce = self.pos;
                // Venti secondi di «voce» senza un attimo di respiro: è rumore che è salito (una ventola, un
                // aspiratore). Il fondo lo insegue piano, così le frasi tornano a chiudersi.
                if self.di_fila > 1000 {
                    self.fondo += (rms.min(self.fondo * 4.0) - self.fondo) * 0.002;
                }
            } else {
                self.di_fila = 0;
                self.fondo += (rms - self.fondo) * if rms < self.fondo { 0.2 } else { 0.03 };
                self.fondo = self.fondo.max(20.0);
            }
            match self.inizio {
                None => {
                    if self.di_fila >= 3 {
                        let i = (start + FRAME).saturating_sub(3 * FRAME + PRIMA).max(self.ultimo_taglio);
                        self.inizio = Some(i);
                        self.voce_frase = 3;
                    }
                }
                Some(i) => {
                    if voce {
                        self.voce_frase += 1;
                    }
                    if self.pos - self.ultima_voce >= PAUSA_FRASE {
                        let fine = (self.ultima_voce + DOPO).min(self.pos);
                        if self.voce_frase >= VOCE_MIN {
                            out.push((i, fine));
                        }
                        self.ultimo_taglio = fine;
                        self.inizio = None;
                        self.voce_frase = 0;
                    } else if self.pos - i >= FRASE_MAX {
                        out.push((i, self.pos));
                        self.ultimo_taglio = self.pos;
                        self.inizio = Some(self.pos);
                        self.voce_frase = 0;
                    }
                }
            }
        }
        out
    }

    /// Chiude la frase aperta (Pausa o Fine).
    pub fn chiudi(&mut self) -> Option<(usize, usize)> {
        let pos = self.pos();
        let i = self.inizio.take()?;
        let fine = (self.ultima_voce + DOPO).min(pos).max(i);
        let voce = std::mem::take(&mut self.voce_frase);
        self.ultimo_taglio = fine;
        self.di_fila = 0;
        (voce >= VOCE_MIN).then_some((i, fine))
    }
}

// ---------------------------------------------------------------- dal microfono a 16 kHz

/// Porta l'audio del microfono a 16 kHz: filtro passa basso (due biquad) e interpolazione lineare.
struct Ricampiona {
    passo: f64,
    t: f64,
    ultimo: f32,
    filtro: [Biquad; 2],
}

#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn passa_basso(rate: f32, taglio: f32) -> Biquad {
        let w = 2.0 * std::f32::consts::PI * taglio / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        Biquad { b0: (1.0 - c) / 2.0 / a0, b1: (1.0 - c) / a0, b2: (1.0 - c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - alpha) / a0, z1: 0.0, z2: 0.0 }
    }

    fn passa(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

impl Ricampiona {
    fn new(rate: u32) -> Ricampiona {
        let r = rate.max(1) as f32;
        let f = Biquad::passa_basso(r, (RATE as f32 * 0.45).min(r * 0.45));
        // Un microfono (o un WAV di prova) che dice 0 Hz: con passo zero il ciclo di `spingi` non finiva più.
        Ricampiona { passo: rate.max(1) as f64 / RATE as f64, t: 0.0, ultimo: 0.0, filtro: [f, f] }
    }

    fn spingi(&mut self, x: &[f32], out: &mut Vec<i16>) {
        let filtra = self.passo > 1.0001;
        for &v in x {
            let v = if filtra {
                let [f0, f1] = &mut self.filtro;
                f1.passa(f0.passa(v))
            } else {
                v
            };
            // campioni d'uscita che cadono tra `ultimo` (posizione -1) e `v` (posizione 0)
            while self.t <= 1.0 {
                let y = self.ultimo + (v - self.ultimo) * self.t as f32;
                out.push((y * 32767.0).clamp(-32768.0, 32767.0) as i16);
                self.t += self.passo;
            }
            self.t -= 1.0;
            self.ultimo = v;
        }
    }
}

/// I microfoni del sistema (il nome com'è scritto nelle impostazioni audio).
pub fn microfoni() -> Vec<String> {
    use cpal::traits::HostTrait;
    let host = cpal::default_host();
    let mut v: Vec<String> = host.input_devices().map(|d| d.map(|d| d.to_string()).collect()).unwrap_or_default();
    v.dedup();
    v
}

/// Quello che arriva dal microfono, prima del ricampionamento.
struct Presa {
    campioni: Mutex<Vec<f32>>,
    pausa: AtomicBool,
}

/// Lo stato che la finestra legge a ogni disegno, senza aspettare eventi.
#[derive(Default)]
pub struct Misure {
    /// Il volume attuale (0..1000).
    pub livello: AtomicU32,
    /// I campioni registrati (senza le pause).
    pub campioni: AtomicU64,
    /// Gli ultimi volumi, uno ogni 50 ms, per l'onda.
    pub onda: Mutex<VecDeque<f32>>,
    /// Campioni di fila esattamente a zero dal microfono: Windows manda così il microfono negato dalla privacy.
    pub zeri: AtomicU64,
}

impl Misure {
    pub fn secondi(&self) -> f64 {
        self.campioni.load(Ordering::Relaxed) as f64 / RATE as f64
    }

    pub fn livello(&self) -> f32 {
        self.livello.load(Ordering::Relaxed) as f32 / 1000.0
    }

    /// Il microfono manda solo zeri da più di 3 secondi (un microfono vero ha sempre un po' di fruscio).
    pub fn muto(&self) -> bool {
        self.zeri.load(Ordering::Relaxed) > 3 * RATE as u64
    }

    fn conta_zeri(&self, c: &[i16]) {
        if c.iter().all(|&x| x == 0) {
            self.zeri.fetch_add(c.len() as u64, Ordering::Relaxed);
        } else {
            self.zeri.store(0, Ordering::Relaxed);
        }
    }
}

enum Sorgente {
    Microfono(#[allow(dead_code)] cpal::Stream),
    /// Un WAV letto a tempo (prove senza microfono: `CEDRO_DETTATO_FINTO`).
    Finto { campioni: Vec<i16>, letti: usize, inizio: Instant, gia: f64 },
}

fn apri_microfono(nome: &str, presa: Arc<Presa>) -> Result<(cpal::Stream, u32), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::SampleFormat;
    let host = cpal::default_host();
    let device = if nome.is_empty() {
        None
    } else {
        host.input_devices().ok().and_then(|mut d| d.find(|d| d.to_string() == nome))
    };
    let device = match device.or_else(|| host.default_input_device()) {
        Some(d) => d,
        None => return Err("nessun microfono trovato: collegalo o controlla le impostazioni audio del sistema".into()),
    };
    let supported = device.default_input_config().map_err(|e| format!("il microfono non risponde: {e}"))?;
    let format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let rate = config.sample_rate;
    let stream = match format {
        SampleFormat::I16 => costruisci::<i16>(&device, &config, presa),
        SampleFormat::U16 => costruisci::<u16>(&device, &config, presa),
        SampleFormat::I32 => costruisci::<i32>(&device, &config, presa),
        SampleFormat::I24 => costruisci::<cpal::I24>(&device, &config, presa),
        SampleFormat::F64 => costruisci::<f64>(&device, &config, presa),
        _ => costruisci::<f32>(&device, &config, presa),
    }?;
    stream.play().map_err(|e| format!("il microfono non parte: {e}"))?;
    Ok((stream, rate))
}

fn costruisci<T>(device: &cpal::Device, config: &cpal::StreamConfig, presa: Arc<Presa>) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    use cpal::traits::DeviceTrait;
    use cpal::Sample;
    let ch = config.channels.max(1) as usize;
    device
        .build_input_stream(
            *config,
            move |data: &[T], _| {
                if presa.pausa.load(Ordering::Relaxed) {
                    return;
                }
                let mut buf = match presa.campioni.lock() {
                    Ok(b) => b,
                    Err(_) => return,
                };
                // Mono: la media dei canali.
                for f in data.chunks(ch) {
                    let s: f32 = f.iter().map(|x| f32::from_sample(*x)).sum::<f32>() / ch as f32;
                    buf.push(s);
                }
            },
            |e| eprintln!("microfono: {e}"),
            None,
        )
        .map_err(|e| format!("il microfono non si apre: {e}"))
}

/// La prova del microfono (pulsante «Prova»): il volume per qualche secondo, senza registrare.
pub struct Ascolto {
    pub misure: Arc<Misure>,
    stop: Arc<AtomicBool>,
    pub fine: Instant,
}

impl Ascolto {
    pub fn avvia(nome: &str, secondi: u64) -> Ascolto {
        let misure = Arc::new(Misure::default());
        let stop = Arc::new(AtomicBool::new(false));
        let (m, st, nome) = (misure.clone(), stop.clone(), nome.to_string());
        let fine = Instant::now() + Duration::from_secs(secondi);
        std::thread::spawn(move || {
            let presa = Arc::new(Presa { campioni: Mutex::new(Vec::new()), pausa: AtomicBool::new(false) });
            let Ok((_stream, rate)) = apri_microfono(&nome, presa.clone()) else {
                m.livello.store(u32::MAX, Ordering::Relaxed);
                return;
            };
            let mut r = Ricampiona::new(rate);
            while !st.load(Ordering::Relaxed) && Instant::now() < fine {
                std::thread::sleep(Duration::from_millis(40));
                let grezzi = presa.campioni.lock().map(|mut b| std::mem::take(&mut *b)).unwrap_or_default();
                let mut out = Vec::new();
                r.spingi(&grezzi, &mut out);
                if out.is_empty() {
                    continue;
                }
                m.conta_zeri(&out);
                let rms = (out.iter().map(|&x| (x as f32 / 32768.0).powi(2)).sum::<f32>() / out.len() as f32).sqrt();
                let liv = ((rms.max(1e-5).log10() * 20.0 + 60.0) / 60.0).clamp(0.0, 1.0);
                m.livello.store((liv * 1000.0) as u32, Ordering::Relaxed);
            }
            m.livello.store(0, Ordering::Relaxed);
        });
        Ascolto { misure, stop, fine }
    }

    /// Il microfono non si è aperto.
    pub fn guasto(&self) -> bool {
        self.misure.livello.load(Ordering::Relaxed) == u32::MAX
    }

    pub fn finita(&self) -> bool {
        Instant::now() >= self.fine
    }
}

impl Drop for Ascolto {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Dove va il dettato se non si sceglie una cartella: «Documenti\Cedro dettati».
pub fn cartella_predefinita() -> PathBuf {
    documenti().join("Cedro dettati")
}

fn documenti() -> PathBuf {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};
        if let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Documents, KNOWN_FOLDER_FLAG(0), None) {
            let t = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            if let Some(t) = t {
                return PathBuf::from(t);
            }
        }
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    // La cartella dei documenti di XDG (in italiano «Documenti»).
    if let Ok(t) = std::fs::read_to_string(home.join(".config").join("user-dirs.dirs")) {
        for riga in t.lines() {
            if let Some(v) = riga.strip_prefix("XDG_DOCUMENTS_DIR=") {
                let v = v.trim_matches('"').replace("$HOME", &home.to_string_lossy());
                let p = PathBuf::from(v);
                if p.is_dir() {
                    return p;
                }
            }
        }
    }
    for n in ["Documenti", "Documents"] {
        if home.join(n).is_dir() {
            return home.join(n);
        }
    }
    home
}

// ---------------------------------------------------------------- il lavoro

pub enum Ordine {
    /// Registra (anche dopo una pausa).
    Registra,
    Pausa,
    /// Finisce: chiude l'ultima frase, aspetta le trascrizioni e la ripassata.
    Fine,
    /// Butta via tutto (si chiude Cedro o si annulla).
    Chiudi,
    /// Scelte cambiate mentre si detta (lingua, termini, ripassata, una parola nuova in «Le mie parole»).
    Scelte(Scelte, Option<String>),
}

#[derive(Debug)]
pub enum Evento {
    /// Una riga di stato (scaricamento del modello, motore acceso…).
    Stato(String),
    /// I motori: `gpu` = con la scheda video; `ripassa_dopo` = la ripassata si fa a Fine.
    Pronto { gpu: bool, ripassa_dopo: bool },
    /// La ripassata è pronta (motore acceso).
    RipassataPronta,
    /// La frase che si sta dicendo, in grigio (`None` = sparita).
    Parziale(Option<String>),
    Frase { id: u32, testo: String, t0: f64, t1: f64 },
    Definitiva { id: u32, testo: String },
    /// La frase era vuota (rumore).
    Vuota { id: u32 },
    PausaAuto,
    /// Microfono acceso e in registrazione / in pausa.
    Registra(bool),
    /// Avanzamento della ripassata a Fine (fatte, totale).
    Ripassata { fatte: usize, totale: usize },
    /// Le frasi dette e non ancora scritte (il motore non sta al passo: sul telefono succede).
    Coda(usize),
    /// Tutto scritto e ripassato: l'audio completo.
    Finito { wav: PathBuf, secondi: f64 },
    Errore(String),
}

/// Il dettato in corso: si comanda con `manda`, gli eventi arrivano alla funzione data ad `avvia`.
pub struct Sessione {
    ordini: Sender<Ordine>,
    pub misure: Arc<Misure>,
    pub dir: PathBuf,
}

impl Sessione {
    /// Prepara la cartella e accende i motori; la registrazione parte con `Ordine::Registra`.
    /// `riprendi`: la cartella di un dettato interrotto (si continua il suo audio).
    pub fn avvia(scelte: Scelte, glossario: Option<String>, riprendi: Option<PathBuf>, primo_id: u32, eventi: Box<dyn Fn(Evento) + Send>) -> Result<Sessione, String> {
        let dir = match riprendi {
            Some(d) => {
                std::fs::create_dir_all(d.join("frasi")).map_err(|e| e.to_string())?;
                d
            }
            None => nuova_cartella()?,
        };
        let (tx, rx) = channel();
        let misure = Arc::new(Misure::default());
        let m = misure.clone();
        let d = dir.clone();
        std::thread::Builder::new()
            .name("dettato".into())
            .spawn(move || {
                let mut l = Lavoro::new(scelte, glossario, d, m, eventi, primo_id);
                if let Err(e) = l.gira(&rx) {
                    (l.eventi)(Evento::Errore(e));
                }
                l.spegni();
            })
            .map_err(|e| e.to_string())?;
        Ok(Sessione { ordini: tx, misure, dir })
    }

    pub fn manda(&self, o: Ordine) {
        let _ = self.ordini.send(o);
    }
}

impl Drop for Sessione {
    fn drop(&mut self) {
        let _ = self.ordini.send(Ordine::Chiudi);
    }
}

/// Un motore e la frase che sta scrivendo.
struct Motore {
    m: crate::trascrizione::MotoreFrasi,
    /// La frase in corso (`u32::MAX` = la parziale) e i pezzi arrivati.
    lavoro: Option<(u32, Vec<String>)>,
}

impl Motore {
    fn libero(&self) -> bool {
        self.lavoro.is_none()
    }

    /// Le frasi finite: (id, testo); `Err` se il motore si è fermato.
    fn raccogli(&mut self) -> Result<Vec<(u32, String)>, String> {
        let mut out = Vec::new();
        for v in self.m.leggi()? {
            let e = v["e"].as_str().unwrap_or_default();
            match e {
                "seg" => {
                    if let Some((_, pezzi)) = self.lavoro.as_mut() {
                        pezzi.push(v["text"].as_str().unwrap_or_default().trim().to_string());
                    }
                }
                "end" | "error" => {
                    if let Some((id, pezzi)) = self.lavoro.take() {
                        let t = pezzi.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
                        out.push((id, pulisci_allucinazioni(&t)));
                    }
                }
                "fatal" => return Err(v["msg"].as_str().unwrap_or("il motore si è fermato").to_string()),
                _ => {}
            }
        }
        Ok(out)
    }
}

/// Le frasi che whisper inventa sul silenzio a fine frase («Grazie per la visione», «Sottotitoli…»).
fn pulisci_allucinazioni(t: &str) -> String {
    let n = normalizza(t);
    const FINTE: &[&str] = &[
        "grazie per la visione",
        "grazie a tutti",
        "sottotitoli creati dalla comunità amara org",
        "sottotitoli a cura di qtss",
        "grazie per l'attenzione",
        "thank you for watching",
        "thanks for watching",
        "grazie",
    ];
    if FINTE.contains(&n.as_str()) {
        return String::new();
    }
    t.trim().to_string()
}

/// Accende un motore in un thread: la registrazione non aspetta il modello.
fn accendi_in_thread(model: usize, gpu: bool, avx512: bool, cancel: Arc<AtomicBool>, stato: Sender<String>) -> Receiver<Result<crate::trascrizione::MotoreFrasi, String>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let sink = move |e: crate::trascrizione::Event| {
            if let crate::trascrizione::Event::Log(l) = e {
                let _ = stato.send(l.text);
            }
        };
        let _ = tx.send(crate::trascrizione::MotoreFrasi::accendi(model, gpu, avx512, &sink, &cancel));
    });
    rx
}

const PARZIALE: u32 = u32::MAX;
/// I modelli in `trascrizione::MODELS`: «Veloce» (turbo) per scrivere, «Massima» (large-v3) per ripassare.
#[cfg(not(target_os = "android"))]
const MODELLO_VIVO: usize = 0;
/// Sul telefono le frasi le scrive «Veloce» (medium), con l'encoder accorciato alla frase: misurato sul Mi 9T
/// (8/12/2026) è il più pulito a quella velocità; il turbo con l'encoder corto ripete le frasi.
#[cfg(target_os = "android")]
const MODELLO_VIVO: usize = 0;
#[cfg(not(target_os = "android"))]
const MODELLO_RIPASSA: usize = 2;
/// La ripassata sul telefono: il turbo («Buona») con la finestra intera; large-v3 costerebbe il doppio.
#[cfg(target_os = "android")]
const MODELLO_RIPASSA: usize = 1;

/// Il modello delle frasi: quello sopra, o un altro di `trascrizione::MODELS` per le misure
/// (`CEDRO_DETTATO_MODELLO=0`, per confrontare medium e turbo sul telefono).
fn modello_vivo() -> usize {
    std::env::var("CEDRO_DETTATO_MODELLO").ok().and_then(|v| v.parse::<usize>().ok()).filter(|&i| i < crate::trascrizione::MODELS.len()).unwrap_or(MODELLO_VIVO)
}

/// Le ipotesi del modello delle frasi: 5 come per i file; sul telefono si possono provare meno ipotesi
/// (`CEDRO_DETTATO_BEAM=1`): la ripassata a Fine rilegge comunque tutto col modello grande.
fn beam_vivo() -> u8 {
    std::env::var("CEDRO_DETTATO_BEAM").ok().and_then(|v| v.parse::<u8>().ok()).filter(|&b| (1..=8).contains(&b)).unwrap_or(5)
}

/// I secondi di audio di un WAV delle frasi.
fn durata_wav(p: &Path) -> f64 {
    hound::WavReader::open(p).map(|r| r.duration() as f64 / r.spec().sample_rate.max(1) as f64).unwrap_or(0.0)
}

/// I modelli che il dettato userà e che non sono ancora scaricati: (nome del modello, megabyte). Il telefono li
/// mostra prima di cominciare, perché si scaricano una volta sola ma pesano.
pub fn da_scaricare(scelte: &Scelte) -> Vec<(String, u32)> {
    let mut v = vec![modello_vivo()];
    if scelte.ripassata < 2 && MODELLO_RIPASSA != modello_vivo() {
        v.push(MODELLO_RIPASSA);
    }
    v.into_iter()
        .filter(|&i| !crate::trascrizione::model_ready(i))
        .filter_map(|i| crate::trascrizione::MODELS.get(i).map(|m| (crate::trascrizione::model_names(i), m.megabytes)))
        .collect()
}

struct Lavoro {
    scelte: Scelte,
    glossario: Option<String>,
    dir: PathBuf,
    misure: Arc<Misure>,
    eventi: Box<dyn Fn(Evento) + Send>,
    presa: Arc<Presa>,
    sorgente: Option<Sorgente>,
    ricampiona: Option<Ricampiona>,
    wav: Option<hound::WavWriter<std::io::BufWriter<std::fs::File>>>,
    taglio: Taglio,
    /// L'audio da `base` in poi (quello che serve ancora per le frasi).
    buf: Vec<i16>,
    base: usize,
    /// Campioni già presenti nel WAV di un dettato ripreso.
    offset: usize,
    registra: bool,
    fine: bool,
    prossimo: u32,
    cancel: Arc<AtomicBool>,
    stato_tx: Sender<String>,
    stato_rx: Receiver<String>,
    vivo: Option<Motore>,
    vivo_rx: Option<Receiver<Result<crate::trascrizione::MotoreFrasi, String>>>,
    rip: Option<Motore>,
    rip_rx: Option<Receiver<Result<crate::trascrizione::MotoreFrasi, String>>>,
    /// Frasi da scrivere e da ripassare: (id, wav).
    coda_vivo: VecDeque<(u32, PathBuf)>,
    coda_rip: VecDeque<(u32, PathBuf)>,
    /// La ripassata si fa a Fine (niente scheda video).
    ripassa_dopo: bool,
    ripassa_totale: usize,
    ripassa_fatte: usize,
    ultima_parziale: Instant,
    parziale_da: usize,
    parziale_visibile: bool,
    ultimo_flush: Instant,
    ultima_onda: Instant,
    /// La frase mandata al motore veloce: quando, e quanti secondi di parlato.
    inviata: Option<(Instant, f64)>,
    /// Secondi di calcolo e di parlato delle frasi scritte: dice se il motore sta al passo.
    calcolo: f64,
    parlato: f64,
    ultima_coda: usize,
}

impl Lavoro {
    fn new(scelte: Scelte, glossario: Option<String>, dir: PathBuf, misure: Arc<Misure>, eventi: Box<dyn Fn(Evento) + Send>, primo_id: u32) -> Lavoro {
        let (stato_tx, stato_rx) = channel();
        Lavoro {
            scelte,
            glossario,
            dir,
            misure,
            eventi,
            presa: Arc::new(Presa { campioni: Mutex::new(Vec::new()), pausa: AtomicBool::new(true) }),
            sorgente: None,
            ricampiona: None,
            wav: None,
            taglio: Taglio::new(),
            buf: Vec::new(),
            base: 0,
            offset: 0,
            registra: false,
            fine: false,
            prossimo: primo_id,
            cancel: Arc::new(AtomicBool::new(false)),
            stato_tx,
            stato_rx,
            vivo: None,
            vivo_rx: None,
            rip: None,
            rip_rx: None,
            coda_vivo: VecDeque::new(),
            coda_rip: VecDeque::new(),
            ripassa_dopo: false,
            ripassa_totale: 0,
            ripassa_fatte: 0,
            ultima_parziale: Instant::now(),
            parziale_da: 0,
            parziale_visibile: false,
            ultimo_flush: Instant::now(),
            ultima_onda: Instant::now(),
            inviata: None,
            calcolo: 0.0,
            parlato: 0.0,
            ultima_coda: 0,
        }
    }

    fn wav_path(&self) -> PathBuf {
        self.dir.join("audio.wav")
    }

    fn apri_wav(&mut self) -> Result<(), String> {
        let path = self.wav_path();
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        // Un dettato ripreso continua il suo audio.
        if path.exists() {
            if let Ok(r) = hound::WavReader::open(&path) {
                self.offset = r.len() as usize;
            }
            if let Ok(w) = hound::WavWriter::append(&path) {
                self.wav = Some(w);
                self.taglio = Taglio::new();
                self.misure.campioni.store(self.offset as u64, Ordering::Relaxed);
                return Ok(());
            }
        }
        self.offset = 0;
        self.wav = Some(hound::WavWriter::create(&path, spec).map_err(|e| format!("audio del dettato: {e}"))?);
        Ok(())
    }

    fn gira(&mut self, rx: &Receiver<Ordine>) -> Result<(), String> {
        self.apri_wav()?;
        let gpu = crate::settings::read_settings();
        self.vivo_rx = Some(accendi_in_thread(modello_vivo(), gpu.gpu, gpu.avx512, self.cancel.clone(), self.stato_tx.clone()));
        loop {
            // Ordini dalla finestra.
            loop {
                match rx.try_recv() {
                    Ok(o) => {
                        if !self.ordine(o)? {
                            return Ok(());
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return Ok(()),
                }
            }
            while let Ok(s) = self.stato_rx.try_recv() {
                (self.eventi)(Evento::Stato(s));
            }
            self.motori(gpu.gpu, gpu.avx512)?;
            self.audio()?;
            self.lavora()?;
            if self.fine && self.tutto_fatto() {
                self.chiudi_wav();
                (self.eventi)(Evento::Finito { wav: self.wav_path(), secondi: self.misure.secondi() });
                // Si resta in attesa: la finestra può ancora registrare (Registra dopo Fine riprende) o chiudere.
                self.fine = false;
                self.spegni_motori();
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    fn tutto_fatto(&self) -> bool {
        self.coda_vivo.is_empty()
            && self.coda_rip.is_empty()
            && self.vivo.as_ref().is_none_or(Motore::libero)
            && self.rip.as_ref().is_none_or(Motore::libero)
            && (self.vivo.is_some() || self.vivo_rx.is_none())
            && !(self.ripassa_dopo && self.scelte.ripassata < 2 && self.ripassa_fatte < self.ripassa_totale)
    }

    /// `false` = chiudere.
    fn ordine(&mut self, o: Ordine) -> Result<bool, String> {
        match o {
            Ordine::Registra => {
                if self.wav.is_none() {
                    self.apri_wav()?;
                }
                if self.vivo.is_none() && self.vivo_rx.is_none() {
                    let s = crate::settings::read_settings();
                    self.vivo_rx = Some(accendi_in_thread(modello_vivo(), s.gpu, s.avx512, self.cancel.clone(), self.stato_tx.clone()));
                }
                self.fine = false;
                self.avvia_sorgente()?;
                self.presa.pausa.store(false, Ordering::Relaxed);
                if let Some(Sorgente::Finto { inizio, letti, gia, .. }) = self.sorgente.as_mut() {
                    *gia = *letti as f64 / RATE as f64;
                    *inizio = Instant::now();
                }
                self.registra = true;
                (self.eventi)(Evento::Registra(true));
            }
            Ordine::Pausa => {
                self.ferma_presa();
                (self.eventi)(Evento::Registra(false));
            }
            Ordine::Fine => {
                self.ferma_presa();
                self.sorgente = None;
                (self.eventi)(Evento::Registra(false));
                self.fine = true;
                // Sul telefono la ripassata a Fine costa più del dettato stesso quando il motore veloce non stava al passo:
                // si salta e le frasi restano quelle già scritte (lo stato lo dice).
                #[cfg(target_os = "android")]
                if self.ripassa_dopo && self.scelte.ripassata < 2 && self.parlato > 0.0 && self.calcolo > 2.0 * self.parlato {
                    self.scelte.ripassata = 2;
                    (self.eventi)(Evento::Stato("ripassata saltata: il telefono è troppo lento per rileggere tutto col modello grande".into()));
                    for (id, _) in self.coda_rip.drain(..) {
                        (self.eventi)(Evento::Definitiva { id, testo: String::new() });
                    }
                    self.ripassa_totale = self.ripassa_fatte;
                }
                if self.ripassa_dopo && self.scelte.ripassata < 2 {
                    (self.eventi)(Evento::Ripassata { fatte: self.ripassa_fatte, totale: self.ripassa_totale });
                }
            }
            Ordine::Chiudi => return Ok(false),
            Ordine::Scelte(s, g) => {
                // Il microfono e la ripassata scelti all'inizio restano: si cambiano al prossimo dettato.
                let (mic, rip) = (self.scelte.microfono.clone(), self.scelte.ripassata);
                self.scelte = Scelte { microfono: mic, ripassata: rip, ..s };
                self.glossario = g;
            }
        }
        Ok(true)
    }

    fn avvia_sorgente(&mut self) -> Result<(), String> {
        if self.sorgente.is_some() {
            return Ok(());
        }
        if let Some(f) = std::env::var_os("CEDRO_DETTATO_FINTO") {
            let mut r = hound::WavReader::open(&f).map_err(|e| e.to_string())?;
            let spec = r.spec();
            let ch = spec.channels.max(1) as usize;
            let s: Vec<i16> = r.samples::<i16>().filter_map(Result::ok).collect();
            let mono: Vec<f32> = s.chunks(ch).map(|c| c.iter().map(|&x| x as f32 / 32768.0).sum::<f32>() / ch as f32).collect();
            let mut out = Vec::new();
            Ricampiona::new(spec.sample_rate).spingi(&mono, &mut out);
            self.ricampiona = Some(Ricampiona::new(RATE));
            self.sorgente = Some(Sorgente::Finto { campioni: out, letti: 0, inizio: Instant::now(), gia: 0.0 });
            return Ok(());
        }
        let (stream, rate) = apri_microfono(&self.scelte.microfono, self.presa.clone())?;
        self.ricampiona = Some(Ricampiona::new(rate));
        self.sorgente = Some(Sorgente::Microfono(stream));
        Ok(())
    }

    fn ferma_presa(&mut self) {
        self.presa.pausa.store(true, Ordering::Relaxed);
        self.registra = false;
        // L'audio già arrivato si tiene; la frase aperta si chiude.
        let _ = self.audio();
        if let Some((a, b)) = self.taglio.chiudi() {
            self.nuova_frase(a, b);
        }
        self.parziale_via();
        self.flush();
    }

    fn flush(&mut self) {
        if let Some(w) = self.wav.as_mut() {
            let _ = w.flush();
        }
        self.ultimo_flush = Instant::now();
    }

    fn chiudi_wav(&mut self) {
        if let Some(w) = self.wav.take() {
            let _ = w.finalize();
        }
    }

    /// Prende l'audio arrivato, lo scrive su disco e taglia le frasi.
    fn audio(&mut self) -> Result<(), String> {
        let mut nuovi: Vec<i16> = Vec::new();
        match self.sorgente.as_mut() {
            Some(Sorgente::Microfono(_)) => {
                let grezzi = std::mem::take(&mut *self.presa.campioni.lock().map_err(|_| "microfono bloccato")?);
                if let Some(r) = self.ricampiona.as_mut() {
                    r.spingi(&grezzi, &mut nuovi);
                }
                self.misure.conta_zeri(&nuovi);
            }
            Some(Sorgente::Finto { campioni, letti, inizio, gia }) if self.registra => {
                let fino = (((gia.to_owned() + inizio.elapsed().as_secs_f64()) * RATE as f64) as usize).min(campioni.len());
                if fino > *letti {
                    nuovi.extend_from_slice(&campioni[*letti..fino]);
                    *letti = fino;
                }
                if *letti == campioni.len() {
                    // Il file è finito (una volta sola: poi `letti` va oltre la fine): si aggiunge un secondo di silenzio e ci si ferma come con Fine.
                    nuovi.extend(std::iter::repeat_n(0i16, RATE as usize));
                    *letti = usize::MAX / 2;
                    let _ = self.stato_tx.send("fine del file di prova".into());
                }
            }
            _ => {}
        }
        if nuovi.is_empty() {
            if self.registra && self.ultima_onda.elapsed() > Duration::from_millis(100) {
                self.misure.livello.store(0, Ordering::Relaxed);
            }
            return Ok(());
        }
        if let Some(w) = self.wav.as_mut() {
            for &s in &nuovi {
                w.write_sample(s).map_err(|e| format!("audio del dettato: {e}"))?;
            }
        }
        if self.ultimo_flush.elapsed() > Duration::from_secs(1) {
            self.flush();
        }
        // Volume e onda.
        let rms = (nuovi.iter().map(|&x| (x as f32 / 32768.0).powi(2)).sum::<f32>() / nuovi.len() as f32).sqrt();
        let liv = ((rms.max(1e-5).log10() * 20.0 + 60.0) / 60.0).clamp(0.0, 1.0);
        self.misure.livello.store((liv * 1000.0) as u32, Ordering::Relaxed);
        if self.ultima_onda.elapsed() >= Duration::from_millis(50) {
            self.ultima_onda = Instant::now();
            if let Ok(mut o) = self.misure.onda.lock() {
                o.push_back(liv);
                while o.len() > 400 {
                    o.pop_front();
                }
            }
        }
        self.buf.extend_from_slice(&nuovi);
        let frasi = self.taglio.spingi(&nuovi);
        self.misure.campioni.store((self.offset + self.taglio.pos()) as u64, Ordering::Relaxed);
        for (a, b) in frasi {
            self.nuova_frase(a, b);
        }
        // Due minuti zitti: pausa da sola.
        if self.scelte.pausa_auto && self.registra && self.taglio.silenzio() >= SILENZIO_PAUSA && self.taglio.aperta().is_none() {
            self.ferma_presa();
            (self.eventi)(Evento::PausaAuto);
            (self.eventi)(Evento::Registra(false));
        }
        // Si tiene solo l'audio che serve ancora (la frase aperta e un secondo prima).
        let serve = self.taglio.aperta().unwrap_or(self.taglio.pos()).saturating_sub(RATE as usize);
        if serve > self.base + RATE as usize * 10 {
            let via = serve - self.base;
            self.buf.drain(..via.min(self.buf.len()));
            self.base += via;
        }
        Ok(())
    }

    fn pezzo(&self, a: usize, b: usize) -> Vec<i16> {
        let a = a.saturating_sub(self.base).min(self.buf.len());
        let b = b.saturating_sub(self.base).min(self.buf.len());
        self.buf[a..b.max(a)].to_vec()
    }

    fn scrivi_wav(path: &Path, s: &[i16]) -> Result<(), String> {
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(path, spec).map_err(|e| e.to_string())?;
        // Un po' di silenzio attorno aiuta whisper a non tagliare la prima e l'ultima parola.
        let pad = RATE as usize / 5;
        for &x in std::iter::repeat_n(&0i16, pad).chain(s.iter()).chain(std::iter::repeat_n(&0i16, pad)) {
            w.write_sample(x).map_err(|e| e.to_string())?;
        }
        w.finalize().map_err(|e| e.to_string())
    }

    fn nuova_frase(&mut self, a: usize, b: usize) {
        let s = self.pezzo(a, b);
        if s.len() < RATE as usize / 5 {
            return;
        }
        let id = self.prossimo;
        self.prossimo += 1;
        let path = self.dir.join("frasi").join(format!("f{id:05}.wav"));
        if Self::scrivi_wav(&path, &s).is_ok() {
            let t0 = (self.offset + a) as f64 / RATE as f64;
            let t1 = (self.offset + b) as f64 / RATE as f64;
            let _ = std::fs::write(path.with_extension("t"), format!("{t0} {t1}"));
            self.coda_vivo.push_back((id, path));
        }
        self.parziale_da = b;
    }

    fn parziale_via(&mut self) {
        if self.parziale_visibile {
            self.parziale_visibile = false;
            (self.eventi)(Evento::Parziale(None));
        }
    }

    fn motori(&mut self, gpu: bool, avx512: bool) -> Result<(), String> {
        if let Some(rx) = &self.vivo_rx {
            match rx.try_recv() {
                Ok(Ok(m)) => {
                    let su_gpu = m.gpu;
                    self.vivo = Some(Motore { m, lavoro: None });
                    self.vivo_rx = None;
                    self.ripassa_dopo = !su_gpu;
                    (self.eventi)(Evento::Pronto { gpu: su_gpu, ripassa_dopo: self.ripassa_dopo && self.scelte.ripassata < 2 });
                    // Con la scheda video il motore della ripassata gira insieme.
                    if su_gpu && self.scelte.ripassata < 2 && self.rip.is_none() && self.rip_rx.is_none() {
                        self.rip_rx = Some(accendi_in_thread(MODELLO_RIPASSA, gpu, avx512, self.cancel.clone(), self.stato_tx.clone()));
                    }
                }
                Ok(Err(e)) => {
                    self.vivo_rx = None;
                    return Err(e);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.vivo_rx = None;
                    return Err("il motore della trascrizione non è partito".into());
                }
            }
        }
        if let Some(rx) = &self.rip_rx {
            match rx.try_recv() {
                Ok(Ok(m)) => {
                    self.rip = Some(Motore { m, lavoro: None });
                    self.rip_rx = None;
                    (self.eventi)(Evento::RipassataPronta);
                }
                Ok(Err(e)) => {
                    // Senza ripassata si continua: le frasi restano quelle del motore veloce.
                    self.rip_rx = None;
                    (self.eventi)(Evento::Stato(format!("ripassata non disponibile: {e}")));
                    for (id, _) in self.coda_rip.drain(..) {
                        (self.eventi)(Evento::Definitiva { id, testo: String::new() });
                    }
                    self.scelte.ripassata = 2;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.rip_rx = None,
            }
        }
        // Senza scheda video, a Fine: finite le frasi, si spegne il veloce e si accende la ripassata.
        if self.fine && self.ripassa_dopo && self.scelte.ripassata < 2 && self.coda_vivo.is_empty() && self.vivo.as_ref().is_some_and(Motore::libero) && !self.coda_rip.is_empty() {
            if let Some(v) = self.vivo.take() {
                v.m.spegni();
            }
            if self.rip.is_none() && self.rip_rx.is_none() {
                self.rip_rx = Some(accendi_in_thread(MODELLO_RIPASSA, gpu, avx512, self.cancel.clone(), self.stato_tx.clone()));
            }
        }
        Ok(())
    }

    fn lavora(&mut self) -> Result<(), String> {
        let lingua = self.scelte.lingua_codice();
        // In inglese gli esempi pronti (in italiano) restano fuori: solo «Le mie parole».
        let glossario = if lingua == "en" {
            self.glossario.as_deref().map(|g| g.split(", ").filter(|t| !matches!(*t, "veterinaria" | "anatomia")).collect::<Vec<_>>().join(", ")).filter(|g| !g.is_empty())
        } else {
            self.glossario.clone()
        };
        // Il motore veloce.
        if let Some(mut v) = self.vivo.take() {
            for (id, testo) in v.raccogli()? {
                if id == PARZIALE {
                    if !testo.is_empty() && self.registra && self.taglio.aperta().is_some() {
                        self.parziale_visibile = true;
                        (self.eventi)(Evento::Parziale(Some(testo)));
                    }
                    continue;
                }
                if let Some((quando, durata)) = self.inviata.take() {
                    self.calcolo += quando.elapsed().as_secs_f64();
                    self.parlato += durata;
                }
                let path = self.dir.join("frasi").join(format!("f{id:05}.wav"));
                let (t0, t1) = std::fs::read_to_string(path.with_extension("t"))
                    .ok()
                    .and_then(|t| t.split_once(' ').map(|(a, b)| (a.parse().unwrap_or(0.0), b.parse().unwrap_or(0.0))))
                    .unwrap_or((0.0, 0.0));
                if testo.is_empty() {
                    (self.eventi)(Evento::Vuota { id });
                    continue;
                }
                if self.coda_vivo.is_empty() {
                    self.parziale_via();
                }
                (self.eventi)(Evento::Frase { id, testo, t0, t1 });
                if self.scelte.ripassata < 2 {
                    self.coda_rip.push_back((id, path));
                    if self.ripassa_dopo {
                        self.ripassa_totale += 1;
                    }
                }
            }
            if v.libero() {
                if let Some((id, path)) = self.coda_vivo.pop_front() {
                    v.m.manda(&path, lingua, glossario.as_deref(), beam_vivo(), true)?;
                    v.lavoro = Some((id, Vec::new()));
                    self.inviata = Some((Instant::now(), durata_wav(&path)));
                } else if v.m.gpu && self.registra {
                    // La frase che si sta dicendo, in grigio: solo con la scheda video (sulla CPU rallenterebbe le frasi vere).
                    if let Some(a) = self.taglio.aperta() {
                        let fine = self.taglio.pos();
                        if fine.saturating_sub(a) > RATE as usize * 6 / 10 && self.ultima_parziale.elapsed() > Duration::from_millis(600) {
                            let s = self.pezzo(a, fine);
                            let p = self.dir.join("frasi").join("parziale.wav");
                            if Self::scrivi_wav(&p, &s).is_ok() {
                                v.m.manda(&p, lingua, glossario.as_deref(), 1, true)?;
                                v.lavoro = Some((PARZIALE, Vec::new()));
                                self.ultima_parziale = Instant::now();
                            }
                        }
                    }
                }
            }
            let coda = self.coda_vivo.len() + usize::from(v.lavoro.as_ref().is_some_and(|(id, _)| *id != PARZIALE));
            if coda != self.ultima_coda {
                self.ultima_coda = coda;
                (self.eventi)(Evento::Coda(coda));
            }
            self.vivo = Some(v);
        }
        // La ripassata.
        if let Some(r) = self.rip.as_mut() {
            for (id, testo) in r.raccogli()? {
                self.ripassa_fatte += 1;
                (self.eventi)(Evento::Definitiva { id, testo });
                if self.ripassa_dopo {
                    (self.eventi)(Evento::Ripassata { fatte: self.ripassa_fatte, totale: self.ripassa_totale });
                }
            }
            if r.libero() {
                if let Some((id, path)) = self.coda_rip.pop_front() {
                    let beam = if self.scelte.ripassata == 0 { r.m.beam.max(8) } else { 5 };
                    r.m.manda(&path, lingua, glossario.as_deref(), beam, false)?;
                    r.lavoro = Some((id, Vec::new()));
                }
            }
        }
        Ok(())
    }

    fn spegni_motori(&mut self) {
        if let Some(v) = self.vivo.take() {
            v.m.spegni();
        }
        if let Some(r) = self.rip.take() {
            r.m.spegni();
        }
        self.ripassa_totale = 0;
        self.ripassa_fatte = 0;
    }

    fn spegni(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.presa.pausa.store(true, Ordering::Relaxed);
        self.sorgente = None;
        self.chiudi_wav();
        self.spegni_motori();
    }
}

#[cfg(test)]
mod tests {
    /// Il telefono salva il referto col lavoro «dettato»: dalla bozza il Word, con «_bozza» nel nome finché non si conferma.
    #[test]
    fn azione_dettato_del_motore() {
        let dir = std::env::temp_dir().join(format!("cedro-dettato-az-{}", std::process::id()));
        let out = dir.join("uscita");
        std::fs::create_dir_all(&out).unwrap();
        let mut doc = Documento::nuovo(0);
        doc.cursore = 2;
        assert!(doc.aggiungi(1, "Mastocitoma cutaneo di grado due.", 0.0, 2.0, &Scelte::default(), &[]));
        salva_bozza(&dir, &doc, 72.0);
        let bozza = dir.join("documento.json");
        let u = Uscita { formato: 0, caso: Some("IST-04471".into()), secondi: 72, lingua: "it".into(), bozza: true };
        let o = crate::engine::perform_with(&bozza, "dettato", 90, Some(&out), &crate::Options { dettato: u.clone(), ..Default::default() }).unwrap();
        assert_eq!(o.path.file_name().unwrap().to_string_lossy(), "IST-04471_dettato_bozza.docx");
        let docx = std::fs::read(&o.path).unwrap();
        assert!(docx.starts_with(b"PK"));
        let t = uscita_bytes(&bozza, &Uscita { formato: 1, bozza: false, ..u }).unwrap();
        let t = String::from_utf8(t).unwrap();
        assert!(t.contains("Mastocitoma") && t.contains("IST-04471") && t.contains("1:12"), "{t}");
        std::fs::remove_dir_all(&dir).ok();
    }

    use super::*;

    fn voce(n: usize, amp: f32) -> Vec<i16> {
        (0..n).map(|i| ((i as f32 * 0.07).sin() * amp * ((i as f32 * 0.0021).sin().abs() * 0.5 + 0.5)) as i16).collect()
    }

    fn rumore(n: usize, amp: f32) -> Vec<i16> {
        let mut x: u32 = 12345;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (((x >> 16) as f32 / 32768.0 - 1.0) * amp) as i16
            })
            .collect()
    }

    #[test]
    fn il_taglio_trova_le_frasi_alle_pause() {
        let r = RATE as usize;
        let mut t = Taglio::new();
        let mut frasi = Vec::new();
        let mut audio = rumore(r, 60.0);
        audio.extend(voce(2 * r, 6000.0));
        audio.extend(rumore(r, 60.0));
        audio.extend(voce(r * 3 / 2, 6000.0));
        audio.extend(rumore(r / 3, 60.0)); // pausa corta: la frase continua
        audio.extend(voce(r, 6000.0));
        audio.extend(rumore(r, 60.0));
        for c in audio.chunks(777) {
            frasi.extend(t.spingi(c));
        }
        assert_eq!(frasi.len(), 2, "{frasi:?}");
        let (a, b) = frasi[0];
        assert!(a <= r && a + PRIMA + FRAME * 4 >= r, "inizio {a}");
        assert!(b >= 3 * r && b <= 3 * r + DOPO + FRAME, "fine {b}");
        let (a2, b2) = frasi[1];
        assert!(a2 >= b && a2 <= 4 * r);
        assert!(b2 > 4 * r + r * 3 / 2 + r / 3 + r - FRAME);
    }

    #[test]
    fn il_rumore_e_i_colpi_non_sono_frasi() {
        let r = RATE as usize;
        let mut t = Taglio::new();
        let mut audio = rumore(3 * r, 400.0);
        audio.extend(voce(FRAME * 5, 8000.0)); // un clic di 0,1 s
        audio.extend(rumore(2 * r, 400.0));
        assert!(t.spingi(&audio).is_empty());
        assert!(t.chiudi().is_none());
    }

    #[test]
    fn una_frase_senza_pause_si_taglia_a_25_secondi() {
        let r = RATE as usize;
        let mut t = Taglio::new();
        // Parlato senza pause lunghe: solo i piccoli stacchi tra le parole (60 ms ogni 400 ms).
        let mut a = Vec::new();
        while a.len() < 40 * r {
            a.extend(voce(r * 2 / 5, 6000.0));
            a.extend(rumore(r * 6 / 100, 50.0));
        }
        let frasi = t.spingi(&a);
        assert_eq!(frasi.len(), 1);
        assert!(frasi[0].1 - frasi[0].0 <= FRASE_MAX + FRAME);
        let ultima = t.chiudi().unwrap();
        assert_eq!(ultima.0, frasi[0].1);
    }

    #[test]
    fn pausa_chiude_la_frase_aperta() {
        let r = RATE as usize;
        let mut t = Taglio::new();
        let mut a = rumore(r / 2, 50.0);
        a.extend(voce(r, 6000.0));
        assert!(t.spingi(&a).is_empty());
        let (i, f) = t.chiudi().unwrap();
        assert!(i < r / 2 && f >= r * 3 / 2 - FRAME);
    }

    #[test]
    fn ricampiona_da_48k_tiene_la_durata_e_toglie_gli_acuti() {
        let mut r = Ricampiona::new(48_000);
        let tono: Vec<f32> = (0..48_000).map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 440.0 / 48_000.0).sin() * 0.5).collect();
        let mut out = Vec::new();
        r.spingi(&tono, &mut out);
        assert!((out.len() as i64 - 16_000).abs() <= 2, "{}", out.len());
        let rms = (out[2000..].iter().map(|&x| (x as f32 / 32768.0).powi(2)).sum::<f32>() / (out.len() - 2000) as f32).sqrt();
        assert!((rms - 0.354).abs() < 0.03, "{rms}");
        // 12 kHz sopra Nyquist: va tolto, altrimenti torna come rumore a 4 kHz.
        let mut r = Ricampiona::new(48_000);
        let acuto: Vec<f32> = (0..48_000).map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 12_000.0 / 48_000.0).sin() * 0.5).collect();
        let mut out = Vec::new();
        r.spingi(&acuto, &mut out);
        let rms = (out[2000..].iter().map(|&x| (x as f32 / 32768.0).powi(2)).sum::<f32>() / (out.len() - 2000) as f32).sqrt();
        assert!(rms < 0.03, "{rms}");
    }

    #[test]
    fn ricampiona_a_zero_hertz_non_si_blocca() {
        let mut r = Ricampiona::new(0);
        let mut out = Vec::new();
        r.spingi(&[0.1, 0.2, 0.3], &mut out);
        assert!(out.len() <= 3 * RATE as usize + 1, "{}", out.len());
    }

    #[test]
    fn comandi_a_voce() {
        let s = MODELLI[0].sezioni;
        assert_eq!(comando("Sezione diagnosi.", s), Some(Comando::Sezione(2)));
        assert_eq!(comando("Vai a microscopia", s), Some(Comando::Sezione(1)));
        assert_eq!(comando("Diagnosi.", s), Some(Comando::Sezione(2)));
        assert_eq!(comando("Cancella l'ultima frase.", s), Some(Comando::CancellaUltima));
        assert_eq!(comando("Nuovo paragrafo.", s), Some(Comando::NuovoParagrafo));
        assert_eq!(comando("La diagnosi è carcinoma.", s), None);
        assert_eq!(comando("Sezione esame esterno", MODELLI[2].sezioni), Some(Comando::Sezione(0)));
    }

    #[test]
    fn punteggiatura_detta() {
        assert_eq!(punteggiatura("Frammento di cute virgola di 2 cm punto"), "Frammento di cute, di 2 cm.");
        assert_eq!(punteggiatura("Margini liberi due punti profondo 3 mm"), "Margini liberi: profondo 3 mm");
        assert_eq!(punteggiatura("Lesione apri parentesi nevo chiudi parentesi asportata."), "Lesione (nevo) asportata.");
        assert_eq!(punteggiatura("Punto di repere al margine."), "Punto di repere al margine.");
        assert_eq!(punteggiatura("Fine della prima parte punto a capo seconda parte."), "Fine della prima parte.\nSeconda parte.");
        // Whisper ha già messo la virgola e la persona l'ha anche detta.
        assert_eq!(punteggiatura("Cute, virgola, sottocute."), "Cute, sottocute.");
    }

    #[test]
    fn le_mie_parole_correggono_e_si_colorano() {
        let mie = mie_parole_da_testo("# commento\nmastocitoma\nsindrome di sharp => sindrome di Sharp\nKi 67 => Ki-67\n");
        assert_eq!(mie.len(), 3);
        let (t, verdi) = applica_mie_parole("Positività per ki 67 nella sindrome di sharp, mastocitoma.", &mie);
        assert_eq!(t, "Positività per Ki-67 nella sindrome di Sharp, mastocitoma.");
        // Ki-67 è una parola sola (col trattino); sindrome di Sharp tre; mastocitoma una.
        let ws = parole(&t);
        let colorate: Vec<&str> = verdi.iter().map(|&i| ws[i]).collect();
        assert_eq!(colorate, vec!["Ki-67", "sindrome", "di", "Sharp", "mastocitoma"]);
        // Solo parole intere.
        assert_eq!(sostituisci_parole("subito", "sub", "SUB"), "subito");
    }

    #[test]
    fn la_ripassata_segna_in_giallo_le_parole_cambiate() {
        assert_eq!(cambiate("Carcinoma duttale infiltrante G2", "Carcinoma duttale infiltrante, G2."), Vec::<usize>::new());
        assert_eq!(cambiate("aspetto mastocitoma", "aspetto di mastocitoma"), vec![1]);
        assert_eq!(cambiate("nevo di spitz", "nevo di Spitz"), Vec::<usize>::new());
        assert_eq!(cambiate("foglia di quercia", "foglia di Quercia giallo"), vec![3]);
    }

    #[test]
    fn il_documento_segue_le_sezioni_e_i_comandi() {
        let s = Scelte::default();
        let mut d = Documento::nuovo(0);
        assert!(d.aggiungi(1, "Frammento di cute di 2 cm.", 0.0, 2.0, &s, &[]));
        assert!(d.aggiungi(2, "Di colore bruno", 2.0, 3.0, &s, &[]));
        assert!(d.aggiungi(3, "Con margini netti.", 3.0, 4.0, &s, &[]));
        assert!(!d.aggiungi(4, "Sezione diagnosi.", 4.0, 5.0, &s, &[]));
        assert!(d.aggiungi(5, "Nevo composto.", 5.0, 6.0, &s, &[]));
        assert!(!d.aggiungi(6, "Vai a microscopia", 6.0, 7.0, &s, &[]));
        assert!(d.aggiungi(7, "Melanociti in teche.", 7.0, 8.0, &s, &[]));
        assert!(!d.aggiungi(8, "Cancella l'ultima frase", 8.0, 9.0, &s, &[]));
        assert!(d.aggiungi(9, "Melanociti in nidi.", 9.0, 10.0, &s, &[]));
        let macro_ = d.paragrafi(0);
        assert_eq!(Documento::testo_paragrafo(&macro_[0]), "Frammento di cute di 2 cm. Di colore bruno con margini netti.");
        assert_eq!(Documento::testo_paragrafo(&d.paragrafi(1)[0]), "Melanociti in nidi.");
        assert_eq!(Documento::testo_paragrafo(&d.paragrafi(2)[0]), "Nevo composto.");
        // L'ordine nel documento segue le sezioni, non l'ordine detto.
        let sez: Vec<usize> = d.frasi.iter().map(|f| f.sezione).collect();
        assert_eq!(sez, vec![0, 0, 0, 1, 2]);
        // La ripassata cambia «teche»… su una frase che esiste.
        d.ripassa(9, "Melanociti in teche giunzionali.", &s, &[]);
        let f = d.frasi.iter().find(|f| f.id == 9).unwrap();
        assert_eq!(f.testo, "Melanociti in teche giunzionali.");
        assert_eq!(f.gialle, vec![2, 3]);
        assert_eq!(f.stato, Stato::Definitiva);
        // Correzione a mano: la ripassata dopo non la tocca.
        assert_eq!(d.correggi(5, 0, "Nevo").as_deref(), Some("Nevo"));
        assert_eq!(d.correggi(5, 1, "giunzionale").as_deref(), Some("composto"));
        d.ripassa(5, "Nevo composto.", &s, &[]);
        assert_eq!(d.frasi.iter().find(|f| f.id == 5).unwrap().testo, "Nevo giunzionale.");
        // Senza comandi a voce «sezione diagnosi» si scrive.
        let s2 = Scelte { comandi: false, ..Scelte::default() };
        assert!(d.aggiungi(10, "Sezione diagnosi.", 0.0, 1.0, &s2, &[]));
        // La bozza si salva e si rilegge uguale.
        assert_eq!(Documento::da_json(&d.a_json()), d);
    }

    #[test]
    fn nuovo_paragrafo_e_minuscole() {
        let s = Scelte::default();
        let mut d = Documento::nuovo(3);
        d.aggiungi(1, "Prima frase.", 0.0, 1.0, &s, &[]);
        d.aggiungi(2, "Nuovo paragrafo", 0.0, 1.0, &s, &[]);
        d.aggiungi(3, "seconda frase", 0.0, 1.0, &s, &[]);
        d.aggiungi(4, "Che continua.", 0.0, 1.0, &s, &[]);
        let p = d.paragrafi(0);
        assert_eq!(p.len(), 2);
        assert_eq!(Documento::testo_paragrafo(&p[1]), "Seconda frase che continua.");
    }

    #[test]
    fn word_e_testo_hanno_le_sezioni() {
        let s = Scelte::default();
        let mut d = Documento::nuovo(0);
        d.aggiungi(1, "Frammento di cute.", 0.0, 1.0, &s, &[]);
        d.aggiungi(2, "Sezione diagnosi", 0.0, 1.0, &s, &[]);
        d.aggiungi(3, "Nevo <composto> & benigno.", 0.0, 1.0, &s, &[]);
        let t = String::from_utf8(testo_bytes(&d, "Dettato di prova")).unwrap();
        assert!(t.starts_with("Referto istologico\nDettato di prova\n\nMACROSCOPIA\nFrammento di cute.\n\nMICROSCOPIA\n\nDIAGNOSI\nNevo <composto> & benigno.\n"), "{t}");
        let docx = docx_bytes(&d, "Dettato di prova", "it");
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(docx)).unwrap();
        let mut x = String::new();
        std::io::Read::read_to_string(&mut z.by_name("word/document.xml").unwrap(), &mut x).unwrap();
        assert!(x.contains("MACROSCOPIA") && x.contains("Nevo &lt;composto&gt; &amp; benigno."));
    }

    #[test]
    fn le_scelte_si_rileggono() {
        let s = Scelte { lingua: 2, ripassata: 1, modello: 2, comandi: false, microfono: "USB Mic (Rode)".into(), testo: true, formato_audio: 2, ..Scelte::default() };
        assert_eq!(Scelte::da_testo(&s.a_testo()), s);
        // La ripassata preimpostata è «Nessuna»; una scelta fatta col segno nuovo si ricorda.
        assert_eq!(Scelte::default().ripassata, RIPASSATA_NESSUNA);
        assert_eq!(RIPASSATE[RIPASSATA_NESSUNA], "Nessuna");
        assert_eq!(Scelte::da_testo("").ripassata, RIPASSATA_NESSUNA);
        assert_eq!(Scelte::da_testo(&Scelte { ripassata: 0, ..Scelte::default() }.a_testo()).ripassata, 0);
        // Le scelte salvate dalla 0.69/0.70 (senza segno) ripartono da «Nessuna», anche se dicevano «Massima».
        assert_eq!(Scelte::da_testo("lingua=0\nripassata=0\nmodello=0\n").ripassata, RIPASSATA_NESSUNA);
        // Niente uscite scelte: almeno Word.
        assert!(Scelte::da_testo("word=false\naudio=false\ntesto=false").word);
        let mie = vec![MiaParola { sbagliata: "x".into(), giusta: "Ki-67".into() }];
        assert_eq!(s.glossario(&mie).as_deref(), Some("anatomia, Ki-67"));
        assert_eq!(Scelte { termini: 1, ..s.clone() }.glossario(&[]).as_deref(), Some("veterinaria"));
        assert_eq!(Scelte { termini: 3, ..s }.glossario(&[]), None);
    }

    #[test]
    fn nomi_liberi() {
        let d = std::env::temp_dir().join(format!("cedro-dettato-nomi-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("IST-1_dettato.docx"), b"x").unwrap();
        assert_eq!(nome_libero(&d, "IST-1_dettato", "docx", true), d.join("IST-1_dettato (2).docx"));
        assert_eq!(nome_libero(&d, "IST-1_dettato", "docx", false), d.join("IST-1_dettato.docx"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn le_allucinazioni_sul_silenzio_si_tolgono() {
        assert_eq!(pulisci_allucinazioni("Grazie per la visione."), "");
        assert_eq!(pulisci_allucinazioni(" Nevo composto. "), "Nevo composto.");
    }

    #[test]
    fn la_ripassata_senza_punti_non_toglie_la_punteggiatura() {
        let sc = Scelte::default();
        let mut d = Documento::nuovo(0);
        d.aggiungi(1, "Carcinoma basocellulare. Margini indenni.", 0.0, 1.0, &sc, &[]);
        d.ripassa(1, "carcinoma basocellulare margini indenni", &sc, &[]);
        assert_eq!(d.frasi[0].testo, "Carcinoma basocellulare. Margini indenni.");
        assert_eq!(d.frasi[0].stato, Stato::Definitiva);
        assert!(d.frasi[0].gialle.is_empty());
        d.aggiungi(2, "Nevo compost.", 1.0, 2.0, &sc, &[]);
        d.ripassa(2, "nevo composto", &sc, &[]);
        assert_eq!(d.frasi[1].testo, "Nevo composto.");
    }

    #[test]
    fn la_ripassata_capisce_il_comando_che_il_veloce_aveva_perso() {
        let sc = Scelte::default();
        let mut d = Documento::nuovo(0);
        d.aggiungi(1, "Frammento di cute.", 0.0, 1.0, &sc, &[]);
        d.aggiungi(2, "Sezione di Aniosi.", 1.0, 2.0, &sc, &[]);
        d.aggiungi(3, "Nevo composto.", 2.0, 3.0, &sc, &[]);
        assert_eq!(d.paragrafi(0)[0].len(), 3);
        d.ripassa(1, "Frammento di cute.", &sc, &[]);
        d.ripassa(2, "Sezione diagnosi.", &sc, &[]);
        assert_eq!(d.paragrafi(0)[0].len(), 1);
        assert_eq!(d.paragrafi(2)[0][0].testo, "Nevo composto.");
        assert_eq!(d.cursore, 2);
        d.aggiungi(4, "Benigno.", 3.0, 4.0, &sc, &[]);
        assert_eq!(d.paragrafi(2)[0].len(), 2);
    }

    /// Prova sul PC, col motore vero: con `CEDRO_TRASCRIVI_DIR` (i motori compilati) ed `espeak-ng` detta tre frasi
    /// con le pause, come dal microfono (`CEDRO_DETTATO_FINTO`), e guarda le frasi arrivare. Con
    /// `CEDRO_DETTATO_RIPASSA=1` anche la ripassata col modello grande. Altrove non fa niente.
    #[test]
    fn dettato_vero_col_motore() {
        if std::env::var_os("CEDRO_TRASCRIVI_DIR").is_none() {
            return;
        }
        let work = std::env::temp_dir().join(format!("cedro-dettato-vero-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).unwrap();
        let frasi = ["Si ricevono tre frammenti di cute.", "Sezione diagnosi.", "Carcinoma basocellulare, margini indenni."];
        let mut tutto: Vec<i16> = Vec::new();
        for (i, f) in frasi.iter().enumerate() {
            let w = work.join(format!("{i}.wav"));
            let ok = std::process::Command::new("espeak-ng").args(["-v", "it", "-s", "120", "-w"]).arg(&w).arg(f).status();
            if !ok.is_ok_and(|s| s.success()) {
                eprintln!("espeak-ng non c'è: prova saltata");
                return;
            }
            let mut r = hound::WavReader::open(&w).unwrap();
            let rate = r.spec().sample_rate;
            let campioni: Vec<f32> = r.samples::<i16>().filter_map(Result::ok).map(|x| x as f32 / 32768.0).collect();
            let mut a16 = Vec::new();
            Ricampiona::new(rate).spingi(&campioni, &mut a16);
            tutto.extend(a16);
            tutto.extend(std::iter::repeat_n(0i16, RATE as usize * 3 / 2));
        }
        let finto = work.join("dettato.wav");
        let spec = hound::WavSpec { channels: 1, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&finto, spec).unwrap();
        for c in &tutto {
            w.write_sample(*c).unwrap();
        }
        w.finalize().unwrap();
        std::env::set_var("CEDRO_DETTATO_FINTO", &finto);
        let ripassa = std::env::var_os("CEDRO_DETTATO_RIPASSA").is_some();
        let scelte = Scelte { ripassata: if ripassa { 1 } else { 2 }, ..Scelte::default() };
        let (tx, rx) = channel();
        let sessione = Sessione::avvia(scelte.clone(), scelte.glossario(&[]), None, 1, Box::new(move |e| drop(tx.send(e)))).unwrap();
        sessione.manda(Ordine::Registra);
        let mut doc = Documento::nuovo(0);
        let (mut finito, mut fine_mandata) = (None, false);
        let limite = Instant::now() + Duration::from_secs(1800);
        while finito.is_none() && Instant::now() < limite {
            let Ok(e) = rx.recv_timeout(Duration::from_secs(5)) else { continue };
            match e {
                Evento::Stato(t) => {
                    eprintln!("stato: {t}");
                    if t == "fine del file di prova" && !fine_mandata {
                        sessione.manda(Ordine::Fine);
                        fine_mandata = true;
                    }
                }
                Evento::Frase { id, testo, t0, t1 } => {
                    eprintln!("frase {id} ({t0:.1}-{t1:.1} s): {testo}");
                    doc.aggiungi(id, &testo, t0, t1, &scelte, &[]);
                }
                Evento::Definitiva { id, testo } => {
                    eprintln!("ripassata {id}: {testo}");
                    doc.ripassa(id, &testo, &scelte, &[]);
                }
                Evento::Errore(t) => panic!("errore: {t}"),
                Evento::Finito { wav, secondi } => finito = Some((wav, secondi)),
                altro => eprintln!("{altro:?}"),
            }
        }
        let (wav, secondi) = finito.expect("il dettato non è finito");
        assert!(wav.is_file() && secondi > 6.0, "{} {secondi}", wav.display());
        let testo = String::from_utf8(testo_bytes(&doc, "")).unwrap().to_lowercase();
        eprintln!("{testo}");
        // La voce di espeak è robotica: «diagnosi» a volte non si capisce, quindi il comando non si controlla qui.
        assert!(testo.contains("frammenti") && testo.contains("carcinoma"), "{testo}");
        if ripassa {
            assert!(doc.da_ripassare() == 0, "frasi non ripassate: {testo}");
            // Il modello grande capisce «sezione diagnosi»: il carcinoma finisce nella diagnosi.
            assert!(doc.paragrafi(2).iter().flatten().any(|f| f.testo.to_lowercase().contains("carcinoma")), "{testo}");
        }
        drop(sessione);
        let _ = std::fs::remove_dir_all(&work);
    }
}
