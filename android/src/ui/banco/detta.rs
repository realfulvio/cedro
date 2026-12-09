//! «Detta il referto» dal vivo, sul telefono: lo stesso dettato del computer (`cedro::dettato`), col microfono
//! del telefono (AAudio) e whisper.cpp dentro l'APK. Si detta nella schermata grande (tempo, onda, il foglio che
//! si riempie, i comandi a voce), poi «Fine» porta al referto dettato: si controlla, si sceglie Word, testo o
//! audio, e lo salva un lavoro «dettato» del motore, nel caso e con l'impronta; «Manda al PC» apre Condividi.
//!
//! Sul telefono la ripassata col modello grande si fa a Fine (niente scheda video che regga due motori insieme).
//! Prima della conferma il file esce come «bozza».

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use cedro::dettato::{self, Documento, Evento, MiaParola, Ordine, Scelte, Sessione, Stato};
use cedro::ui::gfx::{Align, Painter, Weight};
use cedro::ui::theme::mix;

use super::{colore, BanAz, Cornice, Rgb, Vista, BIANCO, ICO_CONDIVIDI, ICO_FILE, ICO_INFO, ICO_MIC, ICO_SALVA, ICO_SPUNTA, TESTA};
use crate::ui::casa::telefono::{altezza_a, testo_a};
use crate::ui::{App, Azione, Effetto, Forma};

pub const ICO_PAUSA: &str = "M8 5v14M16 5v14";
pub const ICO_ONDA: &str = "M3 12h2M7 8v8M11 5v14M15 8v8M19 11v2";
pub const ICO_TESTO: &str = "M6 3h8l4 4v14H6zM14 3v5h4M9 12h6M9 16h6";

const ARANCIO: Rgb = colore::DET.0;
const CARTA_INK: Rgb = (0x22, 0x19, 0x2B);
const CARTA_PROV: Rgb = (0x9A, 0x8F, 0xAA);
const GIALLO: Rgb = (0xFF, 0xE9, 0xA8);

/// Le tre uscite del referto dettato (una alla volta): icona, nome, due parole sotto.
pub const USCITE: [(&str, &str, &str); 3] = [(ICO_FILE, "Word", ""), (ICO_TESTO, "Testo", ""), (ICO_ONDA, "Audio", "FLAC")];

/// A che punto è il dettato.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Fase {
    #[default]
    Pronto,
    Registra,
    Pausa,
    /// «Fine»: le ultime frasi e la ripassata.
    Finisce,
    /// Tutto scritto e ripassato.
    Finito,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DetAz {
    /// Il pulsante grande del microfono: registra, o pausa se sta registrando.
    Registra,
    /// «Pausa» a sinistra: pausa o riprendi.
    Pausa,
    /// «Fine» a destra: chiude le frasi e porta al referto dettato.
    Fine,
    Permesso,
    /// «Scarica e comincia»: i modelli che mancano.
    Scarica,
    MandaPc,
    SalvaCaso,
    /// Il foglio del referto dettato: si trascina per leggerlo tutto.
    Foglio,
    /// In alto a destra: la ripassata a Fine col modello grande, sì o no (come «Ripassata» sul computer).
    Ripassata,
}

pub struct StatoDetta {
    scelte: Option<Scelte>,
    mie: Vec<MiaParola>,
    pub doc: Documento,
    pub fase: Fase,
    sessione: Option<Sessione>,
    eventi: Arc<Mutex<Vec<Evento>>>,
    pub parziale: Option<String>,
    /// Il motore delle frasi è acceso.
    pub pronto: bool,
    pub stato: String,
    pub errore: Option<String>,
    /// La ripassata a Fine: fatte, totale.
    pub ripassata: (usize, usize),
    /// Le frasi dette e non ancora scritte (il telefono non sta al passo).
    pub coda: usize,
    /// La ripassata è stata saltata perché il telefono è lento.
    pub saltata: bool,
    pub secondi: f64,
    dir: Option<PathBuf>,
    wav: Option<PathBuf>,
    /// Il permesso del microfono (None = non ancora saputo) e se Android non lo chiede più.
    pub permesso: Option<bool>,
    pub bloccata: bool,
    chiedi: bool,
    /// I modelli da scaricare prima di cominciare (mostrati al primo tocco del microfono).
    pub scaricare: Vec<(String, u32)>,
    consenso: bool,
    /// Il referto è stato confermato: i file non escono più come «bozza».
    pub confermato: bool,
    /// Il lavoro «dettato» partito da qui, e se alla fine si apre Condividi.
    lavoro: Option<(u32, bool)>,
    condividi: Option<PathBuf>,
    /// Il foglio del referto dettato, scorso col dito: lo scostamento e il punto dove il dito è sceso.
    pub scorri: f32,
    presa: Option<(f32, f32)>,
    massimo: f32,
}

impl Default for StatoDetta {
    fn default() -> Self {
        StatoDetta {
            scelte: None,
            mie: Vec::new(),
            doc: Documento::nuovo(0),
            fase: Fase::Pronto,
            sessione: None,
            eventi: Arc::new(Mutex::new(Vec::new())),
            parziale: None,
            pronto: false,
            stato: String::new(),
            errore: None,
            ripassata: (0, 0),
            coda: 0,
            saltata: false,
            secondi: 0.0,
            dir: None,
            wav: None,
            permesso: None,
            bloccata: false,
            chiedi: false,
            scaricare: Vec::new(),
            consenso: false,
            confermato: false,
            lavoro: None,
            condividi: None,
            scorri: 0.0,
            presa: None,
            massimo: 0.0,
        }
    }
}

impl StatoDetta {
    /// Le scelte del dettato (le stesse del computer), lette la prima volta che servono.
    fn scelte(&mut self) -> &Scelte {
        if self.scelte.is_none() {
            let s = Scelte::carica();
            self.doc = Documento::nuovo(s.modello);
            self.mie = dettato::mie_parole();
            self.scelte = Some(s);
        }
        self.scelte.get_or_insert_with(Scelte::default)
    }

    /// La ripassata a Fine è accesa? (Come sul computer parte da «Nessuna»: si accende qui.)
    pub fn ripassa(&mut self) -> bool {
        self.scelte().ripassata < dettato::RIPASSATA_NESSUNA
    }

    /// Accende o spegne la ripassata a Fine per i prossimi dettati, e la ricorda (le stesse scelte del computer).
    /// Mentre si detta non cambia: vale quella scelta all'inizio.
    pub fn cambia_ripassata(&mut self) -> bool {
        if self.attivo() {
            return false;
        }
        let acceso = self.ripassa();
        if let Some(s) = self.scelte.as_mut() {
            // Sul telefono la ripassata è il turbo («Buona»): large-v3 costerebbe il doppio.
            s.ripassata = if acceso { dettato::RIPASSATA_NESSUNA } else { 1 };
            // Nelle prove non si toccano le scelte vere di chi le fa girare.
            if !cfg!(test) {
                s.salva();
            }
        }
        true
    }

    pub fn attivo(&self) -> bool {
        matches!(self.fase, Fase::Registra | Fase::Pausa | Fase::Finisce)
    }

    fn bozza(&self) {
        if let Some(d) = &self.dir {
            dettato::salva_bozza(d, &self.doc, self.secondi);
        }
    }

    /// Accende la sessione (la prima volta) e registra.
    fn registra(&mut self, sveglia: Arc<dyn Fn() + Send + Sync>) -> Result<(), String> {
        self.errore = None;
        let scelte = self.scelte().clone();
        if self.sessione.is_none() {
            let riprendi = if self.fase == Fase::Pronto { None } else { self.dir.clone() };
            let coda = self.eventi.clone();
            let eventi = Box::new(move |e: Evento| {
                coda.lock().unwrap_or_else(|e| e.into_inner()).push(e);
                sveglia();
            });
            let primo = self.doc.frasi.iter().map(|f| f.id + 1).max().unwrap_or(1);
            let s = Sessione::avvia(scelte.clone(), scelte.glossario(&self.mie), riprendi, primo, eventi)?;
            self.dir = Some(s.dir.clone());
            self.sessione = Some(s);
            if self.fase == Fase::Pronto {
                self.doc = Documento::nuovo(scelte.modello);
                self.confermato = false;
            }
        }
        if let Some(d) = &self.dir {
            let _ = std::fs::remove_file(d.join("salvato"));
        }
        if let Some(s) = &self.sessione {
            s.manda(Ordine::Registra);
        }
        self.fase = Fase::Registra;
        Ok(())
    }

    /// Si esce dalla schermata mentre si registra: pausa (il microfono non resta acceso di nascosto).
    pub fn pausa_fuori(&mut self) {
        self.pausa();
    }

    fn pausa(&mut self) {
        if self.fase == Fase::Registra {
            if let Some(s) = &self.sessione {
                s.manda(Ordine::Pausa);
            }
            self.fase = Fase::Pausa;
        }
    }

    fn fine(&mut self) {
        if matches!(self.fase, Fase::Registra | Fase::Pausa) {
            if let Some(s) = &self.sessione {
                s.manda(Ordine::Fine);
            }
            self.fase = Fase::Finisce;
            self.parziale = None;
        }
    }

    /// Quello che è arrivato dal dettato: vero se la schermata va ridisegnata. Un avviso breve, se serve.
    fn ricevi(&mut self) -> (bool, Option<String>) {
        let eventi: Vec<Evento> = std::mem::take(&mut *self.eventi.lock().unwrap_or_else(|e| e.into_inner()));
        let mut avviso = None;
        let cambiato = !eventi.is_empty();
        let ripassata_spenta = self.scelte.as_ref().is_some_and(|s| s.ripassata >= 2);
        for e in eventi {
            match e {
                Evento::Stato(s) => {
                    if s.starts_with("ripassata saltata") {
                        self.saltata = true;
                    }
                    self.stato = s;
                }
                Evento::Pronto { .. } => {
                    self.pronto = true;
                    self.stato.clear();
                }
                Evento::RipassataPronta => self.stato.clear(),
                Evento::Parziale(t) => self.parziale = t,
                Evento::Frase { id, testo, t0, t1 } => {
                    let s = self.scelte.clone().unwrap_or_default();
                    let scritta = self.doc.aggiungi(id, &testo, t0, t1, &s, &self.mie);
                    self.parziale = None;
                    if !scritta {
                        avviso = Some(format!("{} «{}»", cedro::i18n::tr("Comando a voce:"), testo.trim().trim_end_matches(['.', '!'])));
                    } else if ripassata_spenta {
                        self.doc.conferma(id);
                    }
                    if let Some(s) = &self.sessione {
                        self.secondi = s.misure.secondi();
                    }
                    self.bozza();
                }
                Evento::Definitiva { id, testo } => {
                    if testo.trim().is_empty() {
                        self.doc.conferma(id);
                    } else {
                        let s = self.scelte.clone().unwrap_or_default();
                        self.doc.ripassa(id, &testo, &s, &self.mie);
                    }
                    self.bozza();
                }
                Evento::Vuota { .. } => {}
                Evento::PausaAuto => {
                    self.fase = Fase::Pausa;
                    avviso = Some(cedro::i18n::tr_string("In pausa da sola: due minuti senza parlare"));
                }
                Evento::Registra(on) => {
                    if on {
                        self.fase = Fase::Registra;
                    } else if self.fase == Fase::Registra {
                        self.fase = Fase::Pausa;
                    }
                }
                Evento::Ripassata { fatte, totale } => self.ripassata = (fatte, totale),
                Evento::Coda(n) => self.coda = n,
                Evento::Finito { wav, secondi } => {
                    self.wav = Some(wav);
                    self.secondi = secondi;
                    self.parziale = None;
                    self.ripassata = (0, 0);
                    let ids: Vec<u32> = self.doc.frasi.iter().map(|f| f.id).collect();
                    for id in ids {
                        self.doc.conferma(id);
                    }
                    self.pronto = false;
                    if self.fase == Fase::Finisce {
                        self.fase = Fase::Finito;
                    }
                    self.bozza();
                }
                Evento::Errore(e) => {
                    self.errore = Some(e);
                    self.sessione = None;
                    self.pronto = false;
                    self.parziale = None;
                    if let Some(d) = &self.dir {
                        self.wav = Some(d.join("audio.wav"));
                    }
                    self.fase = if self.doc.vuoto() { Fase::Pronto } else { Fase::Finito };
                }
            }
        }
        if let Some(s) = &self.sessione {
            let sec = s.misure.secondi();
            if (sec - self.secondi).abs() > 0.05 {
                self.secondi = sec;
            }
        }
        (cambiato, avviso)
    }

    /// Gli ultimi volumi del microfono, per l'onda (0..1).
    fn onda(&self, n: usize) -> Vec<f32> {
        let Some(s) = &self.sessione else { return vec![0.0; n] };
        let o = s.misure.onda.lock().unwrap_or_else(|e| e.into_inner());
        let mut v: Vec<f32> = o.iter().rev().take(n).copied().collect();
        v.reverse();
        while v.len() < n {
            v.insert(0, 0.0);
        }
        v
    }

    /// Le parole evidenziate in giallo (cambiate dalla ripassata): da controllare prima di confermare.
    fn da_controllare(&self) -> usize {
        self.doc.frasi.iter().filter(|f| !f.a_mano).map(|f| f.gialle.len()).sum()
    }
}

/// Un pezzo del foglio: una parola col suo stile.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stile {
    Normale,
    /// Ancora da scrivere (la frase che si sta dicendo): grigio.
    Prov,
    /// Corretta da «Le mie parole» o dai termini: sottolineata a puntini.
    Corretta,
    /// Cambiata dalla ripassata: da controllare, in giallo.
    Gialla,
}

enum Blocco {
    Sezione(String),
    /// Le «unità» del paragrafo (tra uno spazio e l'altro: parola e punteggiatura attaccata), ognuna a pezzi colorati.
    Paragrafo(Vec<Vec<(String, Stile)>>),
    /// Il segno dove si scrive.
    Cursore,
}

/// Il testo di una frase in unità tra gli spazi: le parole con lo stile del loro indice, la punteggiatura attaccata.
fn dividi(t: &str, stile: impl Fn(usize) -> Stile) -> Vec<Vec<(String, Stile)>> {
    let mut out: Vec<Vec<(String, Stile)>> = vec![Vec::new()];
    let mut k = 0;
    for (parola, pezzo) in dettato::pezzi(t) {
        if parola {
            out.last_mut().unwrap().push((pezzo.to_string(), stile(k)));
            k += 1;
            continue;
        }
        // Tra le parole: la punteggiatura resta attaccata, lo spazio (o l'a capo detto a voce) divide.
        let mut resto = String::new();
        for c in pezzo.chars() {
            if c.is_whitespace() {
                if !resto.is_empty() {
                    out.last_mut().unwrap().push((std::mem::take(&mut resto), Stile::Normale));
                }
                if !out.last().unwrap().is_empty() {
                    out.push(Vec::new());
                }
            } else {
                resto.push(c);
            }
        }
        if !resto.is_empty() {
            out.last_mut().unwrap().push((resto, Stile::Normale));
        }
    }
    out.retain(|u| !u.is_empty());
    out
}

/// Il documento in blocchi da disegnare: le sezioni fino a quella dove si scrive, i paragrafi parola per parola.
fn blocchi(d: &StatoDetta, cursore: bool) -> Vec<Blocco> {
    let doc = &d.doc;
    let sezioni = doc.sezioni();
    let ultima = doc.frasi.iter().map(|f| f.sezione).max().unwrap_or(0).max(doc.cursore);
    let mut out = Vec::new();
    for (i, nome) in sezioni.iter().enumerate().take(ultima + 1) {
        let paragrafi = doc.paragrafi(i);
        if paragrafi.is_empty() && i != doc.cursore {
            continue;
        }
        if !nome.is_empty() {
            out.push(Blocco::Sezione(cedro::i18n::tr_string(nome).to_uppercase()));
        }
        for p in &paragrafi {
            let mut unita = Vec::new();
            for f in p {
                let stile = |k: usize| {
                    if f.gialle.contains(&k) && !f.a_mano {
                        Stile::Gialla
                    } else if f.verdi.contains(&k) {
                        Stile::Corretta
                    } else {
                        Stile::Normale
                    }
                };
                unita.extend(dividi(&f.testo, stile));
            }
            out.push(Blocco::Paragrafo(unita));
        }
        if i == doc.cursore {
            if let Some(t) = d.parziale.as_deref().filter(|t| !t.trim().is_empty()) {
                out.push(Blocco::Paragrafo(dividi(t, |_| Stile::Prov)));
            }
            if cursore {
                out.push(Blocco::Cursore);
            }
        }
    }
    out
}

/// Disegna (o solo misura, se `disegna` è falso) i blocchi nel foglio largo `w`. Ritorna l'altezza.
#[allow(clippy::too_many_arguments)]
fn impagina(p: &mut Painter, bl: &[Blocco], x: f32, y0: f32, w: f32, disegna: bool, c: Rgb, acceso: bool) -> f32 {
    const PX: f32 = 14.0;
    const LH: f32 = 21.0;
    let spazio = p.measure("a a", PX, Weight::Regular) - p.measure("aa", PX, Weight::Regular);
    let mut y = y0;
    // Dove finisce l'ultima riga scritta (per il cursore).
    let mut fine = (x, y0);
    for (n, b) in bl.iter().enumerate() {
        match b {
            Blocco::Sezione(t) => {
                if n > 0 {
                    y += 8.0;
                }
                if disegna {
                    p.text(&cedro::i18n::lit(t), x, y, w, 16.0, 11.0, Weight::Bold, c, Align::Left);
                }
                y += 18.0;
                fine = (x, y);
            }
            Blocco::Paragrafo(unita) => {
                let mut cx = x;
                for u in unita {
                    let pezzi: Vec<(String, f32, Stile)> = u.iter().map(|(t, st)| {
                        let s = cedro::i18n::lit(t);
                        let pw = p.measure(&s, PX, Weight::Regular);
                        (s, pw, *st)
                    }).collect();
                    let uw: f32 = pezzi.iter().map(|q| q.1).sum();
                    if cx > x && cx + uw > x + w {
                        cx = x;
                        y += LH;
                    }
                    for (s, pw, stile) in &pezzi {
                        if disegna {
                            if *stile == Stile::Gialla {
                                p.rrect(cx - 2.0, y + 1.0, pw + 4.0, LH - 2.0, 3.0, Some(GIALLO), None);
                            }
                            let col = if *stile == Stile::Prov { CARTA_PROV } else { CARTA_INK };
                            p.text(s, cx, y, pw + 2.0, LH, PX, Weight::Regular, col, Align::Left);
                            if *stile == Stile::Corretta {
                                let mut dx = cx;
                                while dx < cx + pw {
                                    p.line(dx, y + LH - 3.0, (dx + 1.6).min(cx + pw), y + LH - 3.0, c, 1.5);
                                    dx += 3.4;
                                }
                            }
                        }
                        cx += pw;
                    }
                    cx += spazio;
                }
                fine = (cx, y);
                y += LH + 4.0;
            }
            Blocco::Cursore => {
                // Sulla stessa riga dell'ultima parola, se c'è posto; altrimenti a capo.
                let (cx, cy) = if fine.0 > x && fine.0 + 4.0 < x + w { (fine.0, fine.1) } else { (x, y) };
                if disegna && acceso {
                    p.fill(cx, cy + 3.0, 2.0, 15.0, c);
                }
                if cy >= y {
                    y += LH;
                }
            }
        }
    }
    y - y0
}

impl App {
    fn detta_mut(&mut self) -> Option<&mut StatoDetta> {
        self.banco.as_mut().map(|b| &mut b.detta)
    }

    // ------------------------------------------------------------------ il ponte col microfono (glue)

    /// La schermata del dettato è aperta: il ponte controlla il permesso del microfono.
    pub fn detta_in_vista(&self) -> bool {
        self.banco_visibile() && self.banco.as_ref().is_some_and(|b| b.vista == Vista::Detta)
    }

    pub fn detta_permesso(&mut self, dato: bool, bloccata: bool) {
        if let Some(d) = self.detta_mut() {
            d.permesso = Some(dato);
            d.bloccata = !dato && bloccata;
        }
    }

    /// Il permesso da chiedere ad Android (una volta per tocco).
    pub fn detta_chiedi(&mut self) -> bool {
        self.detta_mut().is_some_and(|d| std::mem::take(&mut d.chiedi))
    }

    /// Si sta registrando o finendo: lo schermo resta acceso e si ridisegna spesso (tempo, onda).
    pub fn detta_vivo(&self) -> bool {
        self.banco.as_ref().is_some_and(|b| matches!(b.detta.fase, Fase::Registra | Fase::Finisce) || (b.detta.sessione.is_some() && !b.detta.pronto && b.detta.attivo()))
    }

    /// L'app va dietro: il microfono si mette in pausa (Android non lo lascia alle app in fondo).
    pub fn detta_app_dietro(&mut self) {
        if let Some(d) = self.detta_mut() {
            d.pausa();
        }
    }

    /// Fuori dal disegno: gli eventi del dettato, e Condividi dopo il salvataggio. Vero se va ridisegnato.
    pub(super) fn detta_poll(&mut self) -> (bool, Option<PathBuf>) {
        let Some(b) = self.banco.as_mut() else { return (false, None) };
        let (cambiato, avviso) = b.detta.ricevi();
        if let Some(a) = avviso {
            b.avviso = Some((a, Instant::now()));
        }
        // Tutto scritto dopo «Fine»: il referto dettato.
        if cambiato && b.detta.fase == Fase::Finito && b.vista == Vista::Detta && !b.nascosto {
            b.vista = Vista::DettaFatta;
            b.detta.scorri = 0.0;
        }
        (cambiato, b.detta.condividi.take())
    }

    /// Un lavoro è finito: se è il referto salvato da qui, l'avviso e (con «Manda al PC») Condividi.
    pub(in crate::ui) fn detta_lavoro_finito(&mut self, id: u32, r: Result<PathBuf, String>) {
        let caso = self.labs.caso.is_some();
        let Some(b) = self.banco.as_mut() else { return };
        let Some((lav, condividi)) = b.detta.lavoro else { return };
        if lav != id {
            return;
        }
        b.detta.lavoro = None;
        match r {
            Ok(p) if !p.as_os_str().is_empty() => {
                let testo = match (caso, condividi) {
                    (true, true) => "Salvato nel caso, con l'impronta SHA-256. Scegli dove mandarlo dal menu Condividi di Android.",
                    (true, false) => "Salvato nel caso, con l'impronta SHA-256.",
                    (false, true) => "Salvato in Documenti/Cedro, con l'impronta SHA-256. Scegli dove mandarlo dal menu Condividi di Android.",
                    (false, false) => "Salvato in Documenti/Cedro, con l'impronta SHA-256.",
                };
                b.avviso = Some((cedro::i18n::tr_string(testo), Instant::now()));
                if condividi {
                    b.detta.condividi = Some(p);
                }
                // Il dettato è al sicuro: la cartella non va più ripresa.
                if b.detta.confermato {
                    if let Some(d) = &b.detta.dir {
                        dettato::chiudi_cartella(d);
                    }
                }
            }
            Ok(_) => {}
            Err(e) => b.avviso = Some((e, Instant::now())),
        }
        (self.sveglia)();
    }

    // ------------------------------------------------------------------ tocchi

    pub(super) fn azione_detta(&mut self, az: DetAz) -> Effetto {
        let sveglia = self.sveglia.clone();
        let Some(b) = self.banco.as_mut() else { return Effetto::Niente };
        let d = &mut b.detta;
        match az {
            DetAz::Registra => match d.fase {
                Fase::Registra => d.pausa(),
                Fase::Finisce => {}
                _ => {
                    if d.permesso != Some(true) {
                        d.chiedi = true;
                    } else {
                        let s = d.scelte().clone();
                        d.scaricare = if d.consenso { Vec::new() } else { dettato::da_scaricare(&s) };
                        if d.scaricare.is_empty() {
                            if let Err(e) = d.registra(sveglia) {
                                d.errore = Some(e);
                            }
                        }
                    }
                }
            },
            DetAz::Scarica => {
                d.consenso = true;
                d.scaricare.clear();
                if let Err(e) = d.registra(sveglia) {
                    d.errore = Some(e);
                }
            }
            DetAz::Pausa => match d.fase {
                Fase::Registra => d.pausa(),
                Fase::Pausa => {
                    if let Err(e) = d.registra(sveglia) {
                        d.errore = Some(e);
                    }
                }
                _ => {}
            },
            DetAz::Fine => match d.fase {
                Fase::Registra | Fase::Pausa => {
                    d.fine();
                    b.vista = Vista::DettaFatta;
                    d.scorri = 0.0;
                }
                Fase::Finito => {
                    b.vista = Vista::DettaFatta;
                    d.scorri = 0.0;
                }
                _ => {}
            },
            DetAz::Permesso => d.chiedi = true,
            DetAz::MandaPc => return self.detta_salva(false, true),
            DetAz::SalvaCaso => return self.detta_salva(false, false),
            DetAz::Foglio => {}
            DetAz::Ripassata => {
                d.cambia_ripassata();
            }
        }
        Effetto::Ridisegna
    }

    /// Salva il referto col lavoro «dettato» del motore: `conferma` lo toglie dalla bozza, `condividi` apre poi Condividi.
    pub(super) fn detta_salva(&mut self, conferma: bool, condividi: bool) -> Effetto {
        let caso = self.labs.caso.as_ref().map(|c| c.code.clone());
        let Some(b) = self.banco.as_mut() else { return Effetto::Niente };
        let formato = b.uscita.min(2);
        let d = &mut b.detta;
        if d.fase != Fase::Finito || d.lavoro.is_some() {
            return Effetto::Niente;
        }
        if d.doc.vuoto() {
            b.avviso = Some((cedro::i18n::tr_string("Il dettato è vuoto: non c'è niente da salvare"), Instant::now()));
            return Effetto::Ridisegna;
        }
        if conferma {
            d.confermato = true;
        }
        d.bozza();
        let Some(dir) = d.dir.clone() else { return Effetto::Niente };
        let path = if formato == 2 { d.wav.clone().unwrap_or_else(|| dir.join("audio.wav")) } else { dir.join("documento.json") };
        if !path.is_file() {
            b.avviso = Some((cedro::i18n::tr_string("Il file del dettato non c'è più"), Instant::now()));
            return Effetto::Ridisegna;
        }
        let lingua = d.scelte().lingua_codice().to_string();
        let u = dettato::Uscita { formato, caso, secondi: d.secondi.round() as u32, lingua, bozza: !d.confermato };
        let nome = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let dim = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let kind = cedro::kind_of(&path);
        let prima = (self.file.take(), self.kind, self.sopra, self.casa_aperta, self.scheda);
        self.file = Some(super::super::Archivio { path, nome, dim });
        self.kind = kind;
        let e = self.avvia_con("dettato", "Detta il referto", true, Some(Box::new(cedro::Options { dettato: u, ..Default::default() })), Vec::new());
        (self.file, self.kind, self.sopra, self.casa_aperta, self.scheda) = prima;
        let id = match &e {
            Effetto::Converti { id, .. } => Some(*id),
            _ => None,
        };
        if let Some(b) = self.banco.as_mut() {
            b.detta.lavoro = id.map(|i| (i, condividi));
            b.avviso = Some((cedro::i18n::tr_string("Sto salvando il referto…"), Instant::now()));
        }
        e
    }

    /// Il dito sul foglio del referto dettato: lo si scorre.
    pub(super) fn detta_giu(&mut self, x: f32, y: f32) -> bool {
        let Some(b) = self.banco.as_mut() else { return false };
        if !Forma::R(b.area).dentro(x, y) {
            return false;
        }
        b.detta.presa = Some((y, b.detta.scorri));
        true
    }

    pub(super) fn detta_muovi(&mut self, _x: f32, y: f32) -> bool {
        let Some(b) = self.banco.as_mut() else { return false };
        let Some((y0, s0)) = b.detta.presa else { return false };
        b.detta.scorri = (s0 - (y - y0)).clamp(0.0, b.detta.massimo);
        true
    }

    pub(super) fn detta_su(&mut self) -> bool {
        self.detta_mut().is_some_and(|d| d.presa.take().is_some())
    }

    // ------------------------------------------------------------------ disegno

    fn detta_sotto(&mut self) -> String {
        let caso = self.labs.caso.as_ref().map(|c| c.code.clone());
        let Some(b) = self.banco.as_mut() else { return String::new() };
        let m = b.detta.scelte().modello.min(dettato::MODELLI.len() - 1);
        let nome = cedro::i18n::tr(dettato::MODELLI[m].nome).to_lowercase();
        match caso {
            Some(c) => format!("{} {nome} · {} {c}", cedro::i18n::tr("Modello:"), cedro::i18n::tr("caso")),
            None => format!("{} {nome} · {}", cedro::i18n::tr("Modello:"), cedro::i18n::tr("senza caso")),
        }
    }

    /// Il foglio bianco: i blocchi del documento, con l'ultima parte in vista (`coda`) o scorso col dito.
    fn foglio(&mut self, p: &mut Painter, r: (f32, f32, f32, f32), coda: bool, cursore: bool) {
        p.rrect(r.0, r.1, r.2, r.3, 16.0, Some(BIANCO), None);
        let acceso = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0) / 500) % 2 == 0;
        let Some(b) = self.banco.as_mut() else { return };
        let d = &b.detta;
        let (x, w) = (r.0 + 14.0, r.2 - 28.0);
        let bl = blocchi(d, cursore);
        if d.doc.vuoto() && d.parziale.is_none() {
            let testo = if d.fase == Fase::Registra { "Comincia a dettare…" } else { "Tocca il microfono e detta: le frasi compaiono qui, divise nelle sezioni del referto." };
            let sez = d.doc.sezioni().first().copied().unwrap_or("");
            let mut y = r.1 + 12.0;
            if !sez.is_empty() {
                p.text(&cedro::i18n::tr_string(sez).to_uppercase(), x, y, w, 16.0, 11.0, Weight::Bold, ARANCIO, Align::Left);
                y += 18.0;
            }
            testo_a(p, testo, x, y, w, 14.0, Weight::Regular, CARTA_PROV, 21.0, 0);
            b.area = r;
            return;
        }
        let alto = impagina(p, &bl, x, 0.0, w, false, ARANCIO, false);
        let spazio = r.3 - 24.0;
        let massimo = (alto - spazio).max(0.0);
        let scorri = if coda { massimo } else { b.detta.scorri.min(massimo) };
        b.detta.massimo = massimo;
        b.detta.scorri = scorri;
        b.area = r;
        p.push_clip(r.0, r.1 + 6.0, r.2, r.3 - 12.0);
        impagina(p, &bl, x, r.1 + 12.0 - scorri, w, true, ARANCIO, acceso);
        p.pop_clip();
        // Sopra e sotto si sfuma quando c'è altro testo.
        if scorri > 0.5 {
            for i in 0..8 {
                p.fill_a(r.0 + 8.0, r.1 + 6.0 + i as f32 * 2.0, r.2 - 16.0, 2.0, BIANCO, 0.9 - i as f32 * 0.11);
            }
        }
        if scorri + 0.5 < massimo {
            for i in 0..8 {
                p.fill_a(r.0 + 8.0, r.1 + r.3 - 8.0 - i as f32 * 2.0, r.2 - 16.0, 2.0, BIANCO, 0.9 - i as f32 * 0.11);
            }
        }
    }

    /// «Detta il referto»: tempo, onda, il foglio che si riempie, i comandi a voce, e sotto Pausa, microfono, Fine.
    pub(super) fn disegna_detta(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        let sotto = self.detta_sotto();
        // A destra la ripassata a Fine, sì o no: si sceglie prima di dettare (mentre si detta resta quella).
        let (ripassa, attivo) = self.banco.as_mut().map(|b| (b.detta.ripassa(), b.detta.attivo())).unwrap_or((false, false));
        let et = cedro::i18n::tr_string(if ripassa { "Ripassata: sì" } else { "Ripassata: no" });
        let lw = p.measure(&et, 12.0, Weight::Bold) + 24.0;
        self.testata_con(p, w, k, "Detta il referto", &sotto, false, lw + 4.0);
        {
            let az = Azione::Banco(BanAz::Detta(DetAz::Ripassata));
            let r = (w - lw - 10.0, (TESTA - 30.0) / 2.0, lw, 30.0);
            let prem = self.premuto == Some(az);
            let cb = colore::DET.0;
            if ripassa {
                p.rrect_a(r.0, r.1, r.2, r.3, 15.0, cb, if attivo { 0.35 } else if prem { 0.75 } else { 0.9 });
            } else {
                p.rrect_a(r.0, r.1, r.2, r.3, 15.0, k.hover, if prem { 0.18 } else { 0.08 });
                p.rrect_line(r.0, r.1, r.2, r.3, 15.0, k.line, 1.0, 1.0, None);
            }
            p.text(&et, r.0, r.1, r.2, r.3, 12.0, Weight::Bold, if ripassa { BIANCO } else if attivo { k.muted } else { k.ink }, Align::Center);
            if !attivo {
                self.colpi.push((Forma::R((r.0 - 4.0, 0.0, r.2 + 8.0, TESTA)), az));
            }
        }
        let Some(b) = self.banco.as_mut() else { return };
        let (fase, secondi, permesso, bloccata, errore, stato, pronto, scaricare) =
            (b.detta.fase, b.detta.secondi, b.detta.permesso, b.detta.bloccata, b.detta.errore.clone(), b.detta.stato.clone(), b.detta.pronto, b.detta.scaricare.clone());
        let onda = b.detta.onda(34);
        let sezioni: Vec<String> = b.detta.doc.sezioni().iter().filter(|s| !s.is_empty()).map(|s| cedro::i18n::tr_string(s).to_lowercase()).collect();
        // Il tempo e cosa sta succedendo.
        let mut y = TESTA + 2.0;
        let t = secondi.max(0.0) as u64;
        p.text(&format!("{:02}:{:02}", t / 60, t % 60), 0.0, y, w, 40.0, 34.0, Weight::Bold, k.ink, Align::Center);
        y += 40.0;
        let coda = b.detta.coda;
        let riga = if let Some(e) = &errore {
            e.clone()
        } else if !stato.is_empty() && !pronto && b.detta.sessione.is_some() {
            stato
        } else if coda > 1 && matches!(fase, Fase::Registra | Fase::Pausa | Fase::Finisce) {
            // Il telefono scrive più piano di quanto si parla: lo dice, l'audio è comunque tutto registrato.
            format!("{} {coda} {}", cedro::i18n::tr("Registro tutto · il telefono scrive più piano:"), cedro::i18n::tr("frasi in coda"))
        } else {
            cedro::i18n::tr_string(match fase {
                Fase::Pronto => "Tocca il microfono per cominciare",
                Fase::Registra if !pronto => "Sto accendendo il motore… intanto registro",
                Fase::Registra => "Sto ascoltando · frase chiusa dopo 0,5 s di pausa",
                Fase::Pausa => "In pausa · tocca per riprendere",
                Fase::Finisce => "Finisco le ultime frasi…",
                Fase::Finito => "Dettato finito · tocca il microfono per continuare",
            })
        };
        let r = p.ellipsize(&cedro::i18n::lit(&riga), 12.0, Weight::Bold, w - 32.0);
        p.text(&cedro::i18n::lit(&r), 16.0, y, w - 32.0, 18.0, 12.0, Weight::Bold, if errore.is_some() { (0xFF, 0x8C, 0x95) } else { k.muted }, Align::Center);
        y += 22.0;
        // L'onda: gli ultimi volumi del microfono.
        let n = onda.len() as f32;
        let (ox, ow) = (20.0, w - 40.0);
        let passo = ow / n;
        let viva = fase == Fase::Registra;
        for (i, v) in onda.iter().enumerate() {
            let hh = if viva { 3.0 + 44.0 * v.clamp(0.0, 1.0) } else { 3.0 };
            p.rrect_a(ox + i as f32 * passo + 1.2, y + 27.0 - hh / 2.0, (passo - 2.5).max(1.5), hh, 1.5, colore::DET.1, 0.9);
        }
        y += 58.0;
        // In fondo: Pausa, il microfono, Fine; sopra i comandi a voce.
        let ctl_y = h - 104.0;
        let chips_y = ctl_y - 30.0;
        let foglio = (8.0, y, w - 16.0, (chips_y - 6.0 - y).max(80.0));
        if permesso == Some(true) && scaricare.is_empty() {
            self.foglio(p, foglio, true, fase == Fase::Registra);
        } else {
            self.detta_avviso_foglio(p, foglio, k, permesso, bloccata, &scaricare);
        }
        let comandi: Vec<String> = {
            let mut v = vec![format!("«{}»", cedro::i18n::tr("a capo"))];
            if let Some(s) = sezioni.last() {
                v.push(format!("«{} {s}»", cedro::i18n::tr("sezione")));
            }
            v.push(format!("«{}»", cedro::i18n::tr("punto")));
            v
        };
        let larghe: Vec<f32> = comandi.iter().map(|c| p.measure(&cedro::i18n::lit(c), 11.0, Weight::Bold) + 16.0).collect();
        let tot = larghe.iter().sum::<f32>() + 5.0 * (larghe.len() as f32 - 1.0);
        let mut cx = ((w - tot) / 2.0).max(10.0);
        for (c, lw) in comandi.iter().zip(&larghe) {
            p.rrect_a(cx, chips_y, *lw, 20.0, 10.0, BIANCO, 0.1);
            p.text(&cedro::i18n::lit(c), cx, chips_y, *lw, 20.0, 11.0, Weight::Bold, (0xE6, 0xDE, 0xF1), Align::Center);
            cx += lw + 5.0;
        }
        let cy = ctl_y + 42.0;
        let cx = w / 2.0;
        let az_r = Azione::Banco(BanAz::Detta(DetAz::Registra));
        let az_p = Azione::Banco(BanAz::Detta(DetAz::Pausa));
        let az_f = Azione::Banco(BanAz::Detta(DetAz::Fine));
        // I due tondi ai lati, con il nome sotto.
        for (x, icona, nome, az, rosso, attivo) in [
            (cx - 118.0, ICO_PAUSA, if fase == Fase::Pausa { "Riprendi" } else { "Pausa" }, az_p, false, matches!(fase, Fase::Registra | Fase::Pausa)),
            (cx + 118.0, ICO_SPUNTA, "Fine", az_f, true, matches!(fase, Fase::Registra | Fase::Pausa | Fase::Finito)),
        ] {
            let prem = self.premuto == Some(az);
            if rosso {
                p.disc_a(x, cy - 8.0, 24.0, (0, 0, 0), 0.0);
                let (a, z) = if attivo { ((0xFF, 0x8C, 0x95), (0xD2, 0x3A, 0x45)) } else { (mix((0xFF, 0x8C, 0x95), k.frame, 0.6), mix((0xD2, 0x3A, 0x45), k.frame, 0.6)) };
                p.rrect_vgrad(x - 24.0, cy - 32.0, 48.0, 48.0, 24.0, if prem { z } else { a }, z);
                p.icon(icona, x - 11.0, cy - 19.0, 22.0, BIANCO);
            } else {
                p.disc_a(x, cy - 8.0, 24.0, k.hover, if prem { 0.2 } else { 0.08 });
                p.circle(x, cy - 8.0, 24.0, None, Some((k.line, 1.0)));
                p.icon(if fase == Fase::Pausa { ICO_MIC } else { icona }, x - 11.0, cy - 19.0, 22.0, if attivo { k.ink } else { k.muted });
            }
            p.text(nome, x - 40.0, cy + 19.0, 80.0, 16.0, 11.5, Weight::Bold, k.muted, Align::Center);
            self.colpi.push((Forma::Cerchio { cx: x, cy: cy - 8.0, r: 32.0 }, az));
        }
        // Il microfono grande: arancio, rosso mentre registra (e allora fa da pausa).
        let on = fase == Fase::Registra;
        let prem = self.premuto == Some(az_r);
        let (a, z) = if on { ((0xFF, 0x8C, 0x95), (0xD2, 0x3A, 0x45)) } else { ((0xFF, 0x9A, 0x5A), ARANCIO) };
        p.disc_a(cx, cy - 8.0, 43.0, if on { (0xFF, 0x6B, 0x78) } else { colore::DET.1 }, 0.28);
        p.shadow_pieno(cx - 38.0, cy - 46.0, 76.0, 76.0, 38.0, 12.0, 0.4, 10.0);
        p.rrect_vgrad(cx - 38.0, cy - 46.0, 76.0, 76.0, 38.0, if prem { z } else { a }, z);
        p.icon(if on { ICO_PAUSA } else { ICO_MIC }, cx - 16.0, cy - 24.0, 32.0, BIANCO);
        self.colpi.push((Forma::Cerchio { cx, cy: cy - 8.0, r: 44.0 }, az_r));
    }

    /// Al posto del foglio, finché non si può dettare: il permesso del microfono o i modelli da scaricare.
    fn detta_avviso_foglio(&mut self, p: &mut Painter, r: (f32, f32, f32, f32), k: &Cornice, permesso: Option<bool>, bloccata: bool, scaricare: &[(String, u32)]) {
        p.rrect(r.0, r.1, r.2, r.3, 16.0, Some(BIANCO), None);
        let (x, w) = (r.0 + 18.0, r.2 - 36.0);
        let (testo, pulsante, az) = if permesso != Some(true) {
            if bloccata {
                (cedro::i18n::tr_string("Il permesso del microfono è negato: si apre dalle impostazioni di Android (App › Cedro › Autorizzazioni)."), None, DetAz::Permesso)
            } else if permesso == Some(false) {
                (cedro::i18n::tr_string("Cedro usa il microfono solo qui, mentre detti: l'audio e il testo restano sul telefono finché non li mandi tu."), Some("Consenti il microfono"), DetAz::Permesso)
            } else {
                (cedro::i18n::tr_string("Controllo il microfono…"), None, DetAz::Permesso)
            }
        } else {
            let mb: u32 = scaricare.iter().map(|s| s.1).sum();
            let nomi: Vec<String> = scaricare.iter().map(|s| s.0.clone()).collect();
            (
                format!(
                    "{} {} ({}). {}",
                    cedro::i18n::tr("Per dettare servono i modelli della trascrizione:"),
                    nomi.join(", "),
                    cedro::size_words(mb as u64 * 1_000_000),
                    cedro::i18n::tr("Si scaricano una volta sola, meglio col Wi-Fi; poi tutto resta sul telefono.")
                ),
                Some("Scarica e comincia"),
                DetAz::Scarica,
            )
        };
        let ht = altezza_a(p, &testo, 14.0, Weight::Semibold, w - 34.0, 20.0, 0);
        let tot = ht + if pulsante.is_some() { 64.0 } else { 0.0 };
        let mut y = r.1 + ((r.3 - tot) / 2.0).max(14.0);
        p.icon(ICO_INFO, x, y + 1.0, 20.0, ARANCIO);
        testo_a(p, &cedro::i18n::lit(&testo), x + 30.0, y, w - 30.0, 14.0, Weight::Semibold, CARTA_INK, 20.0, 0);
        y += ht + 16.0;
        if let Some(et) = pulsante {
            let az = Azione::Banco(BanAz::Detta(az));
            let prem = self.premuto == Some(az);
            p.rrect_vgrad(x, y, w, 46.0, 13.0, mix(ARANCIO, BIANCO, if prem { 0.05 } else { 0.18 }), ARANCIO);
            p.text(et, x, y, w, 46.0, 14.5, Weight::Bold, BIANCO, Align::Center);
            self.colpi.push((Forma::R((x, y, w, 46.0)), az));
        }
        let _ = k;
    }

    /// Il referto dettato: il foglio da rileggere, l'avviso della bozza, Word/Testo/Audio, Manda al PC, Salva nel caso
    /// e il pulsante grande che conferma.
    pub(super) fn disegna_detta_fatta(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        let caso = self.labs.caso.as_ref().map(|c| c.code.clone());
        let Some(b) = self.banco.as_mut() else { return };
        let (fase, secondi, ripassata, gialle, confermato, salva, uscita) =
            (b.detta.fase, b.detta.secondi, b.detta.ripassata, b.detta.da_controllare(), b.detta.confermato, b.detta.lavoro.is_some(), b.uscita.min(2));
        let (coda, saltata) = (b.detta.coda, b.detta.saltata);
        let t = secondi.max(0.0) as u64;
        let durata = if t >= 60 { format!("{} min {} s", t / 60, t % 60) } else { format!("{t} s") };
        let sotto = format!("{} · {durata} · {}", caso.as_deref().unwrap_or(&cedro::i18n::tr_string("senza caso")), cedro::i18n::tr(if confermato { "confermato" } else { "bozza" }));
        self.testata(p, w, k, "Referto dettato", &sotto, false);
        // Il pannello chiaro in fondo, il foglio in tutto lo spazio sopra.
        let x = 8.0 + 12.0;
        let pw = w - 16.0;
        let cw = pw - 24.0;
        let avviso = if fase != Fase::Finito {
            if ripassata.1 > 0 {
                format!("{} {} {} {}…", cedro::i18n::tr("Ripasso le frasi col modello grande:"), ripassata.0, cedro::i18n::tr("di"), ripassata.1)
            } else if coda > 1 {
                format!("{} {} {}", cedro::i18n::tr("Scrivo le ultime"), coda, cedro::i18n::tr("frasi: il telefono è più lento del parlato, l'audio è già tutto registrato…"))
            } else {
                cedro::i18n::tr_string("Finisco di scrivere le ultime frasi…")
            }
        } else if confermato {
            cedro::i18n::tr_string("Confermato: il file esce senza «bozza» nel nome. Puoi salvarlo anche come testo o audio.")
        } else if gialle > 0 {
            format!(
                "{} {gialle} {}",
                cedro::i18n::tr("Bozza: controlla le"),
                cedro::i18n::tr(if gialle == 1 { "parola evidenziata (cambiata dalla ripassata) prima di confermare. Il file esce come «bozza» finché non lo fai." } else { "parole evidenziate (cambiate dalla ripassata) prima di confermare. Il file esce come «bozza» finché non lo fai." })
            )
        } else if saltata {
            cedro::i18n::tr_string("Bozza: il telefono era troppo lento per la ripassata col modello grande, quindi rileggi bene prima di confermare (o manda l'audio al PC). Il file esce come «bozza» finché non lo fai.")
        } else {
            cedro::i18n::tr_string("Bozza: rileggi il referto prima di confermare. Il file esce come «bozza» finché non lo fai.")
        };
        let ha = altezza_a(p, &avviso, 12.0, Weight::Semibold, cw - 40.0, 16.5, 0) + 15.0;
        let ph = 12.0 + ha + 8.0 + 62.0 + 8.0 + 42.0 + 8.0 + 50.0 + 12.0;
        let py = h - ph - 8.0;
        let foglio = (8.0, TESTA + 4.0, w - 16.0, (py - TESTA - 12.0).max(100.0));
        self.foglio(p, foglio, false, false);
        self.pannello_chiaro(p, k, (8.0, py, pw, ph));
        let mut y = py + 12.0;
        y += self.avviso_giallo(p, x, y, cw, &cedro::i18n::lit(&avviso)) + 8.0;
        y += self.tessere_uscita(p, k, x, y, cw, &USCITE, uscita, colore::DET) + 8.0;
        let bw = (cw - 6.0) / 2.0;
        let pronto = fase == Fase::Finito && !salva;
        for (i, (testo, icona, az)) in [("Manda al PC", ICO_CONDIVIDI, DetAz::MandaPc), ("Salva nel caso", ICO_SALVA, DetAz::SalvaCaso)].into_iter().enumerate() {
            let az = Azione::Banco(BanAz::Detta(az));
            let bx = x + i as f32 * (bw + 6.0);
            let fondo = if self.premuto == Some(az) && pronto { mix(k.p_alt, colore::DET.1, 0.12) } else { k.p_alt };
            p.rrect(bx, y, bw, 42.0, 12.0, Some(fondo), Some((k.p_line, 1.0)));
            let testo = if i == 1 && caso.is_none() { "Salva" } else { testo };
            let tl = p.measure(testo, 13.5, Weight::Bold);
            let sx = bx + (bw - tl - 23.0) / 2.0;
            p.icon(icona, sx, y + 12.5, 17.0, if pronto { ARANCIO } else { k.p_mut });
            p.text(testo, sx + 23.0, y, tl + 4.0, 42.0, 13.5, Weight::Bold, if pronto { k.p_ink } else { k.p_mut }, Align::Left);
            self.colpi.push((Forma::R((bx, y, bw, 42.0)), az));
        }
        y += 42.0 + 8.0;
        let et = if salva {
            "Sto salvando…"
        } else if fase != Fase::Finito {
            "Aspetto la fine della ripassata…"
        } else {
            ["Conferma e salva il Word", "Conferma e salva il testo", "Conferma e salva l'audio"][uscita as usize]
        };
        self.pulsante_grande(p, x, y, cw, et, ICO_SPUNTA, if pronto { ARANCIO } else { mix(ARANCIO, k.p_sf, 0.45) });
        let _ = Stato::Scritta;
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn frase(id: u32, testo: &str, sezione: usize) -> cedro::dettato::Frase {
        cedro::dettato::Frase { id, testo: testo.into(), stato: Stato::Definitiva, sezione, paragrafo: false, verdi: vec![1], gialle: vec![2], grezzo: testo.into(), a_mano: false, t0: 0.0, t1: 1.0 }
    }

    #[test]
    fn i_blocchi_seguono_sezioni_e_stili() {
        let mut d = StatoDetta { doc: Documento::nuovo(0), ..Default::default() };
        d.doc.frasi.push(frase(1, "Mastocitoma cutaneo di grado II.", 2));
        d.doc.cursore = 2;
        d.parziale = Some("indice mitotico".into());
        let bl = blocchi(&d, true);
        // Macroscopia e Microscopia vuote si saltano; Diagnosi ha la frase, la parziale grigia e il cursore.
        let titoli: Vec<&str> = bl.iter().filter_map(|b| if let Blocco::Sezione(t) = b { Some(t.as_str()) } else { None }).collect();
        assert_eq!(titoli, vec![cedro::i18n::tr_string("Diagnosi").to_uppercase().as_str()]);
        let Blocco::Paragrafo(p) = &bl[1] else { panic!("manca il paragrafo") };
        assert!(p[1][0].1 == Stile::Corretta && p[2][0].1 == Stile::Gialla && p[0][0].1 == Stile::Normale);
        // La punteggiatura resta attaccata all'ultima parola.
        let ultima: String = p.last().unwrap().iter().map(|q| q.0.as_str()).collect();
        assert_eq!(ultima, "II.");
        let Blocco::Paragrafo(g) = &bl[2] else { panic!("manca la parziale") };
        assert!(g.iter().flatten().all(|w| w.1 == Stile::Prov));
        assert!(matches!(bl.last(), Some(Blocco::Cursore)));
        assert_eq!(d.da_controllare(), 1);
    }

    #[test]
    fn la_ripassata_a_fine_parte_spenta_come_sul_computer_e_si_accende_prima_di_dettare() {
        // Dalla 0.71 il computer parte da «Nessuna»: sul telefono la ripassata a Fine si accende dalla testata.
        let mut d = StatoDetta { scelte: Some(Scelte::default()), ..Default::default() };
        assert!(!d.ripassa());
        assert!(d.cambia_ripassata());
        assert!(d.ripassa());
        assert_eq!(d.scelte.as_ref().unwrap().ripassata, 1, "sul telefono la ripassata è il turbo («Buona»)");
        // Mentre si detta resta quella scelta all'inizio.
        d.fase = Fase::Registra;
        assert!(!d.cambia_ripassata());
        assert!(d.ripassa());
        d.fase = Fase::Finito;
        assert!(d.cambia_ripassata());
        assert!(!d.ripassa());
        // La scelta si vede e si tocca nella testata.
        use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
        use cedro::ui::theme::ThemeId;
        let mut a = App::new(ThemeId::Cedro);
        a.attiva(Azione::Banco(BanAz::Apri));
        a.attiva(Azione::Banco(BanAz::Tessera(5)));
        a.banco.as_mut().unwrap().detta.scelte = Some(Scelte::default());
        let mut cache = GlyphCache::new();
        let mut p = Painter::new(392, 800, 1.0, Fonts::for_theme(ThemeId::Cedro), &mut cache);
        a.disegna(&mut p, 392.0, 800.0);
        let az = Azione::Banco(BanAz::Detta(DetAz::Ripassata));
        let r = a.colpi.iter().find_map(|(f, x)| match f { Forma::R(r) if *x == az => Some(*r), _ => None }).expect("la ripassata si tocca");
        assert_eq!(a.trova(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0), Some(az));
        a.attiva(az);
        assert!(a.banco.as_mut().unwrap().detta.ripassa());
    }

    #[test]
    fn il_microfono_chiede_il_permesso_e_poi_i_modelli() {
        use cedro::ui::theme::ThemeId;
        let mut a = App::new(ThemeId::Cedro);
        a.attiva(Azione::Banco(BanAz::Apri));
        a.attiva(Azione::Banco(BanAz::Tessera(5)));
        assert_eq!(a.banco.as_ref().map(|b| b.vista), Some(Vista::Detta));
        assert!(a.detta_in_vista() && !a.detta_vivo());
        // Senza permesso il tocco sul microfono chiede il permesso e non registra.
        a.detta_permesso(false, false);
        a.attiva(Azione::Banco(BanAz::Detta(DetAz::Registra)));
        assert!(a.detta_chiedi() && !a.detta_chiedi());
        assert_eq!(a.banco.as_ref().map(|b| b.detta.fase), Some(Fase::Pronto));
        // Col permesso, senza modelli sul computer di prova, prima si dice cosa scaricare.
        a.detta_permesso(true, false);
        if !dettato::da_scaricare(&Scelte::default()).is_empty() {
            a.attiva(Azione::Banco(BanAz::Detta(DetAz::Registra)));
            let b = a.banco.as_ref().unwrap();
            assert!(!b.detta.scaricare.is_empty() && b.detta.fase == Fase::Pronto && b.detta.sessione.is_none());
        }
        // «Fine» senza aver detto niente non porta al referto; indietro torna al banco.
        a.attiva(Azione::Banco(BanAz::Detta(DetAz::Fine)));
        assert_eq!(a.banco.as_ref().map(|b| b.vista), Some(Vista::Detta));
        a.attiva(Azione::Banco(BanAz::Indietro));
        assert_eq!(a.banco.as_ref().map(|b| b.vista), Some(Vista::Banco));
    }
}
