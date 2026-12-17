//! «Segnala un problema» sul telefono (anteprima approvata da Luca il 17/12/2026): lo stesso servizio e lo
//! stesso motore del computer (`cedro::segnala`), con il foglio che sale dal basso.
//!
//! La piastrella corallo col fumetto sta nella testata di Inizio e del Laboratorio (prima di Lavori e
//! Impostazioni) e in tutti i temi di prima; c'è anche la riga nelle Impostazioni e il riquadro in fondo alla
//! Guida. Toccarla fa la foto della schermata di Cedro di quell'attimo (`glue` copia i pixel del fotogramma
//! disegnato subito dopo il tocco, prima che il foglio salga), poi apre il foglio: tipo, oggetto, cosa è
//! successo, che cosa allegare (foto, registro, dati del telefono, ognuno con l'interruttore), l'email.
//! «Copri una parte» annerisce col dito nomi e dati prima che la foto parta. Senza rete la segnalazione resta
//! in coda (il numerino sulla piastrella) e parte da sola. Dopo una chiusura improvvisa Inizio propone la
//! segnalazione già pronta col punto dell'errore.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use cedro::segnala::{Esito, Segnalazione, Tipo};
use cedro::ui::gfx::{Align, Fit, Image, Painter, Rgb, Weight};
use cedro::ui::theme::mix;

use super::pdf::{Campo, Tasto};
use super::{App, Azione, Effetto, Forma, R};

pub(super) const CORALLO: Rgb = (0xE0, 0x44, 0x4F);
pub(super) const CORALLO_CHIARO: Rgb = (0xFF, 0x9A, 0x62);
const AMBRA: Rgb = (0xD9, 0x8A, 0x1C);
const AMBRA_CHIARA: Rgb = (0xFB, 0xBF, 0x24);
const VERDE: Rgb = (0x1E, 0x8A, 0x55);
const VERDE_CHIARO: Rgb = (0x7F, 0xD3, 0xA8);
const BLU: Rgb = (0x2B, 0x6F, 0xD3);
const BLU_CHIARO: Rgb = (0x5B, 0x9B, 0xF5);
const VIOLA: Rgb = (0x79, 0x3F, 0xCB);
const VIOLA_CHIARO: Rgb = (0xB0, 0x8C, 0xF5);
const BIANCO: Rgb = (255, 255, 255);

// Il foglio è chiaro in ogni tema, come nell'anteprima.
const F_BG: Rgb = (255, 255, 255);
const F_INK: Rgb = (0x1F, 0x15, 0x30);
const F_MUT: Rgb = (0x6B, 0x5F, 0x7B);
const F_LINE: Rgb = (0xE3, 0xDA, 0xEE);
const F_CARD: Rgb = (0xF4, 0xEF, 0xFA);
const F_CAMPO: Rgb = (0xFC, 0xFA, 0xFE);
const F_PH: Rgb = (0xA8, 0x9D, 0xB6);
const F_TASTO: Rgb = (0xF1, 0xEC, 0xF7);
const F_GRAB: Rgb = (0xD9, 0xD0, 0xE4);
// «Copri una parte» e il registro: scuri.
const C_BG: Rgb = (0x0D, 0x09, 0x12);
const C_TASTO: Rgb = (0x2A, 0x21, 0x34);
const C_MUT: Rgb = (0xBF, 0xB3, 0xCE);
const L_BG: Rgb = (0x18, 0x12, 0x1F);
const L_INK: Rgb = (0xDC, 0xD3, 0xE8);
const L_ERR: Rgb = (0xFF, 0x8A, 0x8F);
const L_AVV: Rgb = (0xFF, 0xC4, 0x6B);

/// Il fumetto col punto esclamativo (lo stesso del computer).
pub(super) const ICONA: &str = "M4 5h16v11H9l-5 4z M12 8.5v3.5M12 14.6v.1";
const I_X: &str = "M6 6l12 12M18 6 6 18";
const I_BACK: &str = "M15 5l-7 7 7 7";
const I_FOTO: &str = "M4 7h3l2-3h6l2 3h3v12H4z M8.5 13a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0z";
const I_REG: &str = "M6 3h9l4 4v14H6z M9 11h7M9 15h7M9 7h3";
const I_TEL: &str = "M7 2h10v20H7zM11 18.5h2";
const I_MANDA: &str = "M4 12 20 4l-6 16-3-7z";
const I_OK: &str = "M5 12l5 5 9-10";
const I_ORA: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM12 7v5l3 2";
const I_EYE: &str = "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0z";
const I_COPRI: &str = "M4 4h16v16H4zM8 9h8v6H8z";
const I_LOCK: &str = "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3";
const I_UNDO: &str = "M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-2";
const I_COPIA: &str = "M8 8h11v12H8zM5 16V4h11";

/// I tre tipi che si scelgono: nome e colore.
const TIPI: [(&str, Rgb, Tipo); 3] = [("Qualcosa non va", CORALLO, Tipo::Problema), ("Un'idea", VERDE, Tipo::Idea), ("Una domanda", BLU, Tipo::Domanda)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SegAz {
    /// La piastrella (o la riga): foto della schermata, poi il foglio.
    Apri,
    Chiudi,
    Tipo(u8),
    /// L'interruttore di un allegato: 0 foto, 1 registro, 2 dati del telefono.
    Allegato(u8),
    /// «Guarda» la foto (0) o il registro (1).
    Guarda(u8),
    /// Da «Guarda» torna al foglio.
    Indietro,
    Copri,
    CopriAnnulla,
    CopriFatto,
    /// La zona della foto in «Copri una parte» (si trascina).
    CopriArea,
    Manda,
    /// Copia il codice della segnalazione.
    Copia,
    /// «Non è partita»: torna al foglio.
    Torna,
    CrashNo,
    CrashGuarda,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Vista {
    #[default]
    Foglio,
    Foto,
    Registro,
    Copri,
    Esito,
}

/// La foto della schermata: i pixel per il JPEG, la miniatura per guardarla, il JPEG che parte.
pub struct Foto {
    rgba: Vec<u8>,
    w: u32,
    h: u32,
    img: Image,
    jpeg: Vec<u8>,
}

type Manda = Arc<dyn Fn(&Segnalazione) -> Esito + Send + Sync>;

#[derive(Default)]
pub struct Segnala {
    /// Il foglio è aperto (con una delle sue viste).
    pub aperto: bool,
    pub vista: Vista,
    /// Toccata la piastrella: al prossimo fotogramma `glue` fa la foto e il foglio sale.
    pub chiedi_foto: bool,
    pub tipo: Tipo,
    pub oggetto: String,
    pub testo: String,
    pub email: String,
    /// Foto, registro, dati del telefono.
    pub allegati: [bool; 3],
    pub foto: Option<Foto>,
    /// Le zone coperte, in frazioni della foto (x, y, larghezza, altezza).
    pub coperte: Vec<(f32, f32, f32, f32)>,
    pub registro: String,
    pub dati: String,
    codice: String,
    /// La chiusura improvvisa dell'ultima volta: la carta sopra Inizio.
    pub crash: Option<cedro::segnala::Crash>,
    invio: Option<Arc<Mutex<Option<Esito>>>>,
    pub esito: Option<Esito>,
    copiato: bool,
    scorri: f32,
    scorri_max: f32,
    /// Il corpo del foglio misurato al fotogramma prima (decide l'altezza del foglio).
    alto: f32,
    /// Il corpo più alto che il foglio può avere su questo schermo (la foto si misura su questo, non sul corpo
    /// di adesso, che dipende dalla foto stessa).
    corpo_max: f32,
    /// Il tocco nel foglio: y di partenza, scorrimento di partenza, mosso.
    trascina: Option<(f32, f32, bool)>,
    /// «Copri una parte»: la zona della foto sullo schermo e il riquadro che il dito sta tirando.
    area: R,
    tira: Option<(f32, f32, f32, f32)>,
    /// Il campo attivo sullo schermo, per tenerlo sopra la tastiera.
    campo_vis: Option<(f32, f32)>,
    /// La piastrella pulsa tre volte la prima volta che si vede.
    pulsa: Option<Instant>,
    /// Per le prove: al posto del servizio vero.
    pub manda: Option<Manda>,
}

fn file_email() -> std::path::PathBuf {
    cedro::config_dir().join("segnala-email.txt")
}

fn file_vista() -> std::path::PathBuf {
    cedro::config_dir().join("segnala-vista.txt")
}

/// La lingua com'è scritta nei dati del telefono.
fn nome_lingua() -> &'static str {
    match cedro::i18n::lang() {
        cedro::i18n::Lang::It => "italiano",
        cedro::i18n::Lang::En => "English",
        cedro::i18n::Lang::Es => "español",
        cedro::i18n::Lang::De => "Deutsch",
        cedro::i18n::Lang::Fr => "français",
        cedro::i18n::Lang::Pt => "português",
    }
}

/// «2 cose · 214 KB».
fn peso_testo(n: usize, b: usize) -> String {
    if n == 0 {
        return cedro::i18n::tr_string("niente allegati");
    }
    let kb = (b + 999) / 1000;
    let cose = if n == 1 { cedro::i18n::tr_string("1 cosa") } else { cedro::i18n::tr_string(&format!("{n} cose")) };
    format!("{cose} · {kb} KB")
}

/// Le righe del registro che stanno in `w`: quelle lunghe vanno a capo anche in mezzo a una parola.
fn righe_strette(p: &Painter, testo: &str, size: f32, w: f32) -> Vec<String> {
    let mut out = Vec::new();
    for riga in testo.lines() {
        let mut cur = String::new();
        for c in riga.chars() {
            cur.push(c);
            if p.measure(&cedro::i18n::lit(&cur), size, Weight::Regular) > w && cur.chars().count() > 1 {
                let ultimo = cur.pop().unwrap_or(' ');
                out.push(std::mem::take(&mut cur));
                cur.push(ultimo);
            }
        }
        out.push(cur);
    }
    out
}

impl App {
    // ------------------------------------------------------------------ stato

    /// All'avvio: la chiusura improvvisa dell'ultima volta e se la piastrella è nuova.
    pub fn segnala_avvio(&mut self) {
        self.seg.crash = cedro::segnala::crash_precedente();
        if !file_vista().exists() {
            self.seg.pulsa = Some(Instant::now());
        }
    }

    /// `glue` deve fare la foto del fotogramma appena disegnato.
    pub fn segnala_vuole_foto(&self) -> bool {
        self.seg.chiedi_foto
    }

    /// I pixel del fotogramma appena disegnato (RGBA, `w`×`h` pixel): diventano la foto e il foglio sale.
    pub fn segnala_foto(&mut self, rgba: &[u8], w: u32, h: u32) {
        self.seg.chiedi_foto = false;
        self.seg.foto = None;
        if w > 0 && h > 0 && rgba.len() >= (w * h * 4) as usize {
            let rgba = rgba[..(w * h * 4) as usize].to_vec();
            // La miniatura per guardarla e coprirla: mezza misura basta a leggere i nomi da coprire.
            let k = (720.0 / w.max(h) as f32).min(1.0);
            let img = Image::from_rgba(w, h, &rgba).and_then(|i| i.tiny(((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1)));
            if let Some(img) = img {
                let jpeg = cedro::segnala::foto_jpeg(&rgba, w, h, &[]).unwrap_or_default();
                self.seg.foto = Some(Foto { rgba, w, h, img, jpeg });
            }
        }
        self.apri_foglio_segnala();
    }

    /// Apre il foglio con quello che c'è (la foto, se `glue` l'ha fatta).
    fn apri_foglio_segnala(&mut self) {
        let s = &mut self.seg;
        s.aperto = true;
        s.vista = Vista::Foglio;
        s.esito = None;
        s.copiato = false;
        s.scorri = 0.0;
        // Il primo fotogramma usa tutta l'altezza (il foglio sale da sotto e non si vede): dal secondo il corpo è
        // misurato. Così i campi ci sono già al primo tocco.
        s.alto = 10_000.0;
        s.coperte.clear();
        s.codice = cedro::segnala::nuovo_codice();
        s.allegati = [s.foto.is_some(), true, true];
        if s.email.is_empty() {
            s.email = std::fs::read_to_string(file_email()).map(|t| t.trim().to_string()).unwrap_or_default();
        }
        s.registro = cedro::segnala::coda_registro(cedro::segnala::RIGHE_REGISTRO);
        self.seg.dati = self.dati_telefono();
        let s = &mut self.seg;
        if s.pulsa.take().is_some() || !file_vista().exists() {
            let _ = std::fs::create_dir_all(cedro::config_dir());
            let _ = std::fs::write(file_vista(), "1");
        }
        self.campo = None;
    }

    /// I dati del telefono che partono: quelli di Informazioni, più tinta e lingua.
    fn dati_telefono(&self) -> String {
        let mut t = self.info.testo();
        t += &cedro::i18n::tr_string(&format!("Tema: {}", self.tema.name()));
        t += "\n";
        t += &cedro::i18n::tr_string(&format!("Lingua: {}", nome_lingua()));
        t += "\n";
        t
    }

    /// I dati del telefono in una riga: «Cedro 0.73.2 · Android 11 · Xiaomi Mi 9T · 6 GB · Adreno 640 · …».
    fn dati_in_breve(&self) -> String {
        let senza_parentesi = |s: &str| s.split(" (").next().unwrap_or(s).trim().to_string();
        let mut v = vec![format!("Cedro {}", senza_parentesi(&self.info.versione))];
        let g = |k: &str| self.info.generali.iter().find(|(n, _)| n == k).map(|(_, v)| senza_parentesi(v));
        if let Some(a) = g("Android") {
            v.push(format!("Android {a}"));
        }
        for k in ["Telefono", "Memoria", "Scheda video"] {
            if let Some(x) = g(k).filter(|x| !x.is_empty() && !x.contains("non indicat")) {
                v.push(x);
            }
        }
        v.push(cedro::i18n::tr_string(&format!("tinta {}", self.tema.name())));
        v.push(nome_lingua().to_string());
        v.join(" · ")
    }

    /// La segnalazione si può mandare: c'è almeno l'oggetto o qualche parola.
    fn segnala_pronta(&self) -> bool {
        let s = &self.seg;
        s.crash_pronta() || !s.oggetto.trim().is_empty() || s.testo.trim().chars().count() >= 3
    }

    /// Quante cose partono e quanto pesano.
    fn peso_segnala(&self) -> (usize, usize) {
        let s = &self.seg;
        let mut n = 0;
        let mut b = s.oggetto.len() + s.testo.len();
        if s.allegati[0] {
            if let Some(f) = &s.foto {
                n += 1;
                b += f.jpeg.len() * 4 / 3;
            }
        }
        if s.allegati[1] && !s.registro.is_empty() {
            n += 1;
            b += s.registro.len();
        }
        if s.allegati[2] {
            n += 1;
            b += s.dati.len();
        }
        (n, b)
    }

    /// Il foglio si sta mandando: si aspetta l'esito.
    pub fn segnala_in_volo(&self) -> bool {
        self.seg.invio.is_some()
    }

    /// Ogni giro del ciclo: è arrivato l'esito? Vero se va ridisegnato.
    pub fn segnala_poll(&mut self) -> bool {
        let Some(slot) = self.seg.invio.as_ref() else { return false };
        let Some(e) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() else { return false };
        self.seg.invio = None;
        if matches!(e, Esito::Mandata(_) | Esito::InCoda(_)) {
            // Partita o in coda: il foglio si svuota per la prossima.
            let s = &mut self.seg;
            s.oggetto.clear();
            s.testo.clear();
            s.coperte.clear();
            s.foto = None;
            s.crash = None;
        }
        self.seg.esito = Some(e);
        self.seg.vista = Vista::Esito;
        true
    }

    fn manda_segnala(&mut self) -> Effetto {
        if self.seg.invio.is_some() || !self.segnala_pronta() {
            return Effetto::Ridisegna;
        }
        self.campo = None;
        let s = &self.seg;
        let mut r = Segnalazione::nuova(if s.crash_pronta() { Tipo::Crash } else { s.tipo });
        if let Some(c) = s.crash.as_ref().filter(|_| s.crash_pronta()) {
            // Il punto dell'errore e il registro di allora, come sul computer.
            let pronta = cedro::segnala::da_crash(c);
            r.oggetto = pronta.oggetto;
            r.testo = pronta.testo;
        }
        r.codice = s.codice.clone();
        if !s.oggetto.trim().is_empty() {
            r.oggetto = s.oggetto.trim().to_string();
        }
        if !s.testo.trim().is_empty() {
            r.testo = if r.testo.is_empty() { s.testo.trim().to_string() } else { format!("{}\n\n{}", s.testo.trim(), r.testo) };
        }
        if r.oggetto.is_empty() {
            r.oggetto = r.testo.lines().next().unwrap_or("").chars().take(80).collect();
        }
        r.email = s.email.trim().to_string();
        r.tema = self.tema.key().to_string();
        r.lingua = cedro::i18n::lang().code().to_string();
        if s.allegati[0] {
            r.foto = s.foto.as_ref().map(|f| f.jpeg.clone()).filter(|j| !j.is_empty());
        }
        if s.allegati[1] && !s.registro.is_empty() {
            r.registro = Some(s.registro.clone());
        }
        if s.allegati[2] {
            r.pc = Some(s.dati.clone());
        }
        // L'email si ricorda per la prossima volta (anche vuota: chi la toglie non la vuole più).
        let _ = std::fs::create_dir_all(cedro::config_dir());
        let _ = std::fs::write(file_email(), &r.email);
        if s.crash.is_some() {
            cedro::segnala::dimentica_crash();
        }
        let slot: Arc<Mutex<Option<Esito>>> = Arc::new(Mutex::new(None));
        let (dentro, sveglia) = (slot.clone(), self.sveglia.clone());
        let manda: Manda = s.manda.clone().unwrap_or_else(|| Arc::new(cedro::segnala::manda_o_accoda));
        let _ = std::thread::Builder::new().name("cedro-segnala-manda".into()).spawn(move || {
            let e = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| manda(&r))).unwrap_or_else(|_| Esito::Rifiutata("errore interno".into()));
            *dentro.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
            sveglia();
        });
        self.seg.invio = Some(slot);
        Effetto::Ridisegna
    }

    /// Le coperte in pixel della foto, e il JPEG rifatto con le zone nere.
    fn rifai_jpeg(&mut self) {
        let s = &mut self.seg;
        let Some(f) = s.foto.as_mut() else { return };
        let (w, h) = (f.w as f32, f.h as f32);
        let px: Vec<(u32, u32, u32, u32)> = s.coperte.iter().map(|&(x, y, cw, ch)| ((x * w).floor() as u32, (y * h).floor() as u32, (cw * w).ceil() as u32 + 1, (ch * h).ceil() as u32 + 1)).collect();
        f.jpeg = cedro::segnala::foto_jpeg(&f.rgba, f.w, f.h, &px).unwrap_or_default();
    }

    pub(super) fn azione_seg(&mut self, az: SegAz) -> Effetto {
        match az {
            SegAz::Apri => {
                // Il foglio sale dopo la foto: il fotogramma che `glue` fotografa è ancora senza foglio.
                if self.seg.aperto {
                    return Effetto::Ridisegna;
                }
                self.campo = None;
                self.seg.chiedi_foto = true;
            }
            SegAz::Chiudi => self.chiudi_segnala(),
            SegAz::Tipo(k) => self.seg.tipo = TIPI.get(k as usize).map(|t| t.2).unwrap_or_default(),
            SegAz::Allegato(k) => {
                let k = (k as usize).min(2);
                if k != 0 || self.seg.foto.is_some() {
                    self.seg.allegati[k] = !self.seg.allegati[k];
                }
            }
            SegAz::Guarda(k) => {
                self.campo = None;
                self.seg.vista = if k == 0 { Vista::Foto } else { Vista::Registro };
                self.seg.scorri = 0.0;
            }
            SegAz::Indietro | SegAz::Torna => {
                self.seg.vista = Vista::Foglio;
                self.seg.esito = None;
                self.seg.scorri = 0.0;
            }
            SegAz::Copri => {
                self.campo = None;
                if self.seg.foto.is_some() {
                    self.seg.vista = Vista::Copri;
                    self.seg.allegati[0] = true;
                }
            }
            SegAz::CopriAnnulla => {
                self.seg.coperte.pop();
            }
            SegAz::CopriFatto => {
                self.rifai_jpeg();
                self.seg.vista = Vista::Foglio;
            }
            SegAz::CopriArea => {}
            SegAz::Manda => return self.manda_segnala(),
            SegAz::Copia => {
                self.seg.copiato = true;
                let c = match &self.seg.esito {
                    Some(Esito::Mandata(c) | Esito::InCoda(c)) => c.clone(),
                    _ => self.seg.codice.clone(),
                };
                return Effetto::Copia(c);
            }
            SegAz::CrashNo => {
                self.seg.crash = None;
                cedro::segnala::dimentica_crash();
            }
            SegAz::CrashGuarda => {
                // Niente foto: la schermata dell'errore non c'è più.
                self.seg.foto = None;
                self.seg.tipo = Tipo::Problema;
                self.apri_foglio_segnala();
            }
        }
        Effetto::Ridisegna
    }

    pub(super) fn chiudi_segnala(&mut self) {
        let s = &mut self.seg;
        s.aperto = false;
        s.vista = Vista::Foglio;
        s.esito = None;
        s.tira = None;
        s.trascina = None;
        // La carta della chiusura improvvisa resta solo se non si è mandato niente: ma il foglio chiuso vale «no».
        if s.crash.is_some() && s.invio.is_none() {
            s.crash = None;
            cedro::segnala::dimentica_crash();
        }
        if matches!(self.campo, Some(Campo::Seg(_))) {
            self.campo = None;
        }
    }

    /// Il tasto indietro del telefono col foglio aperto.
    pub(super) fn indietro_segnala(&mut self) -> bool {
        if !self.seg.aperto {
            if self.seg.crash.is_some() && self.casa_aperta {
                self.azione_seg(SegAz::CrashNo);
                return true;
            }
            return false;
        }
        match self.seg.vista {
            Vista::Foto | Vista::Registro => {
                self.azione_seg(SegAz::Indietro);
            }
            Vista::Copri => {
                self.azione_seg(SegAz::CopriFatto);
            }
            Vista::Esito if matches!(self.seg.esito, Some(Esito::Rifiutata(_))) => {
                self.azione_seg(SegAz::Torna);
            }
            _ => self.chiudi_segnala(),
        }
        true
    }

    /// Un tasto nei campi del foglio: 0 oggetto, 1 cosa è successo, 2 email.
    pub(super) fn tasto_seg(&mut self, k: u8, t: Tasto) -> Effetto {
        let s = &mut self.seg;
        let (testo, max) = match k {
            0 => (&mut s.oggetto, 120),
            1 => (&mut s.testo, 6000),
            _ => (&mut s.email, 120),
        };
        match t {
            Tasto::Canc => {
                testo.pop();
            }
            Tasto::Invio if k == 1 => testo.push('\n'),
            Tasto::Invio => self.campo = Some(Campo::Seg(if k == 0 { 1 } else { k })).filter(|_| k == 0),
            Tasto::Car(c) if !c.is_control() && testo.chars().count() < max => testo.push(c),
            _ => {}
        }
        Effetto::Ridisegna
    }

    // ------------------------------------------------------------------ tocco

    /// Col foglio (o la carta) sopra: il tocco è suo. `None`: il foglio non c'è.
    pub(super) fn seg_giu(&mut self, x: f32, y: f32) -> Option<Effetto> {
        if !self.seg.aperto && !self.carta_crash_visibile() {
            return None;
        }
        self.premuto = self.trova(x, y);
        if self.seg.aperto && self.seg.vista == Vista::Copri && self.premuto == Some(Azione::Seg(SegAz::CopriArea)) {
            let a = self.seg.area;
            let (fx, fy) = (((x - a.0) / a.2).clamp(0.0, 1.0), ((y - a.1) / a.3).clamp(0.0, 1.0));
            self.seg.tira = Some((fx, fy, fx, fy));
            self.premuto = None;
            return Some(Effetto::Ridisegna);
        }
        self.seg.trascina = Some((y, self.seg.scorri, false));
        Some(Effetto::Ridisegna)
    }

    pub(super) fn seg_muovi(&mut self, x: f32, y: f32) -> Option<Effetto> {
        if !self.seg.aperto && !self.carta_crash_visibile() {
            return None;
        }
        if let Some((x0, y0, _, _)) = self.seg.tira {
            let a = self.seg.area;
            self.seg.tira = Some((x0, y0, ((x - a.0) / a.2).clamp(0.0, 1.0), ((y - a.1) / a.3).clamp(0.0, 1.0)));
            return Some(Effetto::Ridisegna);
        }
        if let Some((y0, s0, mosso)) = self.seg.trascina {
            if mosso || (y - y0).abs() > 10.0 {
                self.seg.scorri = (s0 - (y - y0)).clamp(0.0, self.seg.scorri_max);
                self.seg.trascina = Some((y0, s0, true));
                self.premuto = None;
                return Some(Effetto::Ridisegna);
            }
        }
        Some(Effetto::Niente)
    }

    pub(super) fn seg_su(&mut self, x: f32, y: f32) -> Option<Effetto> {
        if !self.seg.aperto && !self.carta_crash_visibile() {
            return None;
        }
        if let Some((x0, y0, _, _)) = self.seg.tira.take() {
            let a = self.seg.area;
            let (x1, y1) = (((x - a.0) / a.2).clamp(0.0, 1.0), ((y - a.1) / a.3).clamp(0.0, 1.0));
            let r = (x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs());
            // Un tocco solo (niente trascinata) non copre niente.
            if r.2 * a.2 > 6.0 && r.3 * a.3 > 4.0 {
                self.seg.coperte.push(r);
            }
            return Some(Effetto::Ridisegna);
        }
        let giu = self.premuto.take();
        let mosso = self.seg.trascina.take().is_some_and(|t| t.2);
        let su = self.trova(x, y);
        Some(match (giu, su) {
            (Some(a), Some(b)) if a == b && !mosso => self.attiva(a),
            _ => Effetto::Ridisegna,
        })
    }

    pub(super) fn seg_annulla(&mut self) {
        self.seg.tira = None;
        self.seg.trascina = None;
    }

    // ------------------------------------------------------------------ disegno

    /// La piastrella corallo col fumetto (lato `s`, angolo in alto a sinistra in `x`, `y`). `anello`: il colore
    /// dietro, per staccare il numerino delle segnalazioni in coda.
    pub(super) fn piastrella_segnala(&mut self, p: &mut Painter, x: f32, y: f32, s: f32, anello: Rgb) {
        let az = Azione::Seg(SegAz::Apri);
        let prem = self.premuto == Some(az);
        let r = (s * 0.3).round();
        // Tre impulsi leggeri la prima volta che si vede.
        if let Some(t0) = self.seg.pulsa.filter(|_| !self.anim.calmo) {
            let t = t0.elapsed().as_secs_f32();
            if t < 4.8 {
                let fase = (t / 1.6).fract();
                let a = (fase * std::f32::consts::PI).sin();
                p.rrect_a(x - 7.0 * a, y - 7.0 * a, s + 14.0 * a, s + 14.0 * a, r + 7.0 * a, CORALLO_CHIARO, 0.35 * a);
                self.pdf.ridisegna = true;
            }
        }
        p.glow(x + s / 2.0, y + s * 0.75, s * 0.62, CORALLO, 0.32);
        p.shadow_pieno(x, y, s, s, r, 4.0, 0.25, 3.0);
        let (su, giu) = if prem { (mix(CORALLO_CHIARO, CORALLO, 0.55), mix(CORALLO, (0, 0, 0), 0.12)) } else { (CORALLO_CHIARO, CORALLO) };
        p.rrect_vgrad(x, y, s, s, r, su, giu);
        p.rrect_line(x, y, s, s, r, BIANCO, 1.0, 0.25, None);
        let k = (s * 0.6).round();
        p.icon(ICONA, x + (s - k) / 2.0, y + (s - k) / 2.0, k, BIANCO);
        let n = cedro::segnala::in_coda();
        if n > 0 {
            let t = n.min(99).to_string();
            let bw = (p.measure(&t, 11.0, Weight::Bold) + 10.0).max(19.0);
            let (bx, by) = (x + s + 7.0 - bw, y - 6.0);
            p.rrect(bx - 2.0, by - 2.0, bw + 4.0, 23.0, 11.5, Some(anello), None);
            p.rrect(bx, by, bw, 19.0, 9.5, Some(AMBRA), None);
            p.text(&t, bx, by, bw, 19.0, 11.0, Weight::Bold, BIANCO, Align::Center);
        }
        let pad = ((48.0 - s) / 2.0).max(0.0);
        self.colpi.push((Forma::R((x - pad, y - pad, s + 2.0 * pad, s + 2.0 * pad)), az));
    }

    /// La carta della chiusura improvvisa si vede (sopra la finestra principale, senza altro aperto sopra).
    fn carta_crash_visibile(&self) -> bool {
        self.seg.crash.is_some() && !self.seg.aperto && self.casa_aperta && self.editor.is_none() && !self.banco_visibile() && self.rivedi.is_none() && self.firma.viewer.is_none()
    }

    /// Dopo tutto il resto: il foglio, o la carta della chiusura improvvisa.
    pub(super) fn disegna_segnala(&mut self, p: &mut Painter, w: f32, h: f32) {
        if self.seg.aperto {
            match self.seg.vista {
                Vista::Copri => self.pagina_copri(p, w, h),
                _ => self.foglio_segnala(p, w, h),
            }
        } else if self.carta_crash_visibile() {
            self.carta_crash(p, w, h);
        }
    }

    /// Il velo scuro che copre la schermata sotto (e i suoi tocchi).
    fn velo(&mut self, p: &mut Painter, w: f32, h: f32, a: f32) {
        let (ml, mt, mr, mb) = self.margini;
        p.rrect_a(-ml, -mt, w + ml + mr, h + mt + mb, 0.0, (12, 6, 20), a);
        self.colpi.push((Forma::R((-ml, -mt, w + ml + mr, h + mt + mb)), Azione::Niente));
    }

    fn carta_crash(&mut self, p: &mut Painter, w: f32, h: f32) {
        let Some(c) = self.seg.crash.clone() else { return };
        self.velo(p, w, h, 0.4);
        let cw = (w - 24.0).min(460.0);
        let x = (w - cw) / 2.0;
        let y = 66.0;
        let (g, m, o, mi) = c.ora_locale();
        let testo = cedro::i18n::tr_string(&format!("Era il {g:02}/{m:02} alle {o:02}:{mi:02}. La segnalazione è già pronta con il punto dell'errore: ti basta mandarla, se vuoi aggiungi due righe."));
        let tx = x + 14.0 + 40.0 + 11.0;
        let tw = x + cw - 14.0 - tx;
        let titolo = cedro::i18n::tr_string("L'ultima volta Cedro si è chiuso di colpo");
        let h1 = p.wrap_height(&titolo, 15.5, Weight::Bold, tw, 20.0, 3);
        let h2 = p.wrap_height(&cedro::i18n::lit(&testo), 13.0, Weight::Regular, tw, 18.0, 6);
        let ch = 13.0 + h1 + 4.0 + h2 + 8.0 + 42.0 + 12.0;
        p.shadow_pieno(x, y, cw, ch, 18.0, 16.0, 0.45, 8.0);
        p.rrect(x, y, cw, ch, 18.0, Some(F_BG), None);
        self.colpi.push((Forma::R((x, y, cw, ch)), Azione::Niente));
        // La piastrella senza tocco: qui è solo il segno.
        let (ix, iy) = (x + 14.0, y + 13.0);
        p.rrect_vgrad(ix, iy, 40.0, 40.0, 12.0, CORALLO_CHIARO, CORALLO);
        p.rrect_line(ix, iy, 40.0, 40.0, 12.0, BIANCO, 1.0, 0.25, None);
        p.icon(ICONA, ix + 8.0, iy + 8.0, 24.0, BIANCO);
        let mut ty = y + 13.0;
        ty += p.text_wrap(&titolo, tx, ty, tw, 15.5, Weight::Bold, F_INK, 20.0, 3) + 4.0;
        p.text_wrap(&cedro::i18n::lit(&testo), tx, ty, tw, 13.0, Weight::Regular, F_MUT, 18.0, 6);
        let by = y + ch - 12.0 - 42.0;
        let bw = (cw - 28.0 - 8.0) / 2.0;
        self.tasto_chiaro(p, (x + 14.0, by, bw, 42.0), "No, grazie", None, Azione::Seg(SegAz::CrashNo));
        self.tasto_corallo(p, (x + 14.0 + bw + 8.0, by, bw, 42.0), "Guarda e manda", None, Some(Azione::Seg(SegAz::CrashGuarda)), 14.0);
    }

    /// Il pulsante corallo pieno (Manda, Fatto, Guarda e manda). Senza azione è spento.
    fn tasto_corallo(&mut self, p: &mut Painter, rc: R, testo: &str, icona: Option<&str>, az: Option<Azione>, dim: f32) {
        let prem = az.is_some() && self.premuto == az;
        let r = (rc.3 * 0.28).round();
        if az.is_some() {
            p.shadow_pieno(rc.0, rc.1, rc.2, rc.3, r, 9.0, 0.22, 5.0);
            p.glow(rc.0 + rc.2 / 2.0, rc.1 + rc.3, rc.2 * 0.35, CORALLO, 0.22);
            let (su, giu) = if prem { (mix(CORALLO_CHIARO, CORALLO, 0.5), mix(CORALLO, (0, 0, 0), 0.12)) } else { (CORALLO_CHIARO, CORALLO) };
            p.rrect_vgrad(rc.0, rc.1, rc.2, rc.3, r, su, giu);
            p.rrect_line(rc.0, rc.1, rc.2, rc.3, r, BIANCO, 1.0, 0.3, None);
        } else {
            p.rrect(rc.0, rc.1, rc.2, rc.3, r, Some(mix(CORALLO, F_BG, 0.55)), None);
        }
        let ik = if icona.is_some() { dim * 1.3 } else { 0.0 };
        let tw = p.measure(testo, dim, Weight::Bold).min(rc.2 - 24.0 - ik);
        let x0 = rc.0 + (rc.2 - tw - if ik > 0.0 { ik + 10.0 } else { 0.0 }) / 2.0;
        if let Some(i) = icona {
            p.icon(i, x0, rc.1 + (rc.3 - ik) / 2.0, ik, BIANCO);
        }
        let tx = if ik > 0.0 { x0 + ik + 10.0 } else { x0 };
        p.text(testo, tx, rc.1, tw + 2.0, rc.3, dim, Weight::Bold, BIANCO, Align::Left);
        if let Some(a) = az {
            self.colpi.push((Forma::R(rc), a));
        }
    }

    /// Il pulsante chiaro (Chiudi, Va bene, No grazie).
    fn tasto_chiaro(&mut self, p: &mut Painter, rc: R, testo: &str, icona: Option<&str>, az: Azione) {
        let prem = self.premuto == Some(az);
        let r = (rc.3 * 0.28).round();
        p.rrect(rc.0, rc.1, rc.2, rc.3, r, Some(if prem { mix(F_TASTO, F_INK, 0.08) } else { F_TASTO }), None);
        let dim = if rc.3 >= 50.0 { 16.0 } else { 14.0 };
        let ik = if icona.is_some() { 20.0 } else { 0.0 };
        let tw = p.measure(testo, dim, Weight::Bold).min(rc.2 - 20.0 - ik);
        let x0 = rc.0 + (rc.2 - tw - if ik > 0.0 { ik + 8.0 } else { 0.0 }) / 2.0;
        if let Some(i) = icona {
            p.icon(i, x0, rc.1 + (rc.3 - ik) / 2.0, ik, F_INK);
        }
        let tx = if ik > 0.0 { x0 + ik + 8.0 } else { x0 };
        p.text(testo, tx, rc.1, tw + 2.0, rc.3, dim, Weight::Bold, F_INK, Align::Left);
        self.colpi.push((Forma::R(rc), az));
    }

    /// Il piccolo pulsante dentro un allegato («Guarda», «Copri una parte»). Restituisce la larghezza.
    fn mini(&mut self, p: &mut Painter, x: f32, y: f32, icona: &str, testo: &str, az: Azione, vista: R) -> f32 {
        let tw = p.measure(testo, 13.0, Weight::Bold);
        let w = tw + 16.0 + 5.0 + 22.0;
        let prem = self.premuto == Some(az);
        p.rrect(x, y, w, 32.0, 10.0, Some(if prem { F_TASTO } else { F_BG }), Some((F_LINE, 1.5)));
        p.icon(icona, x + 11.0, y + 8.0, 16.0, F_INK);
        p.text(testo, x + 32.0, y, tw + 2.0, 32.0, 13.0, Weight::Bold, F_INK, Align::Left);
        self.colpo((x, y - 6.0, w, 44.0), az, vista);
        w
    }

    /// L'interruttore corallo del foglio.
    fn interruttore_seg(&mut self, p: &mut Painter, x: f32, cy: f32, on: bool, k: u64) {
        let v = self.anim.verso(super::anim::Chiave::Interruttore(9000 + k), if on { 1.0 } else { 0.0 }, 150.0);
        p.rrect(x, cy - 14.0, 46.0, 28.0, 14.0, Some(mix((0xCF, 0xC6, 0xDA), CORALLO, v)), None);
        let cx = x + 14.0 + 18.0 * v;
        p.shadow_pieno(cx - 11.0, cy - 11.0, 22.0, 22.0, 11.0, 2.0, 0.25, 1.0);
        p.circle(cx, cy, 11.0, Some(BIANCO), None);
    }

    /// Un campo del foglio: etichetta piccola sopra, testo (o il suggerimento grigio) sotto, cursore corallo.
    #[allow(clippy::too_many_arguments)]
    fn campo_seg(&mut self, p: &mut Painter, x: f32, y: f32, cw: f32, k: u8, etichetta: &str, suggerimento: &str, area: bool, vista: R) -> f32 {
        let attivo = self.campo == Some(Campo::Seg(k));
        let testo = match k {
            0 => self.seg.oggetto.clone(),
            1 => self.seg.testo.clone(),
            _ => self.seg.email.clone(),
        };
        let tw = cw - 24.0;
        let (righe, rh) = if testo.is_empty() {
            (Vec::new(), 20.0)
        } else if area {
            (p.wrap_lines(&cedro::i18n::lit(&testo), 14.5, Weight::Regular, tw, 0), 20.0)
        } else {
            (vec![testo.clone()], 20.0)
        };
        let n = if area { (righe.len().max(1) as f32 * rh).max(84.0).min(8.0 * rh) } else { 20.0 };
        let h = 9.0 + 16.0 + n + 9.0;
        if attivo {
            p.rrect_a(x - 3.0, y - 3.0, cw + 6.0, h + 6.0, 15.0, CORALLO, 0.15);
        }
        p.rrect(x, y, cw, h, 12.0, Some(F_CAMPO), Some((if attivo { CORALLO } else { F_LINE }, 1.5)));
        p.text(etichetta, x + 12.0, y + 9.0, tw, 16.0, 12.0, Weight::Bold, F_MUT, Align::Left);
        let ty = y + 9.0 + 16.0;
        let caret = |p: &mut Painter, cx: f32, cy: f32| {
            p.fill(cx, cy + 2.0, 2.0, 17.0, CORALLO);
        };
        if testo.is_empty() {
            p.text_wrap(suggerimento, x + 12.0, ty, tw, 14.5, Weight::Regular, F_PH, rh, if area { 4 } else { 1 });
            if attivo {
                caret(p, x + 12.0, ty);
            }
        } else if area {
            // Si vede la fine, dove si scrive.
            let max = (n / rh) as usize;
            let da = righe.len().saturating_sub(max);
            for (i, r) in righe[da..].iter().enumerate() {
                p.text(&cedro::i18n::lit(r), x + 12.0, ty + i as f32 * rh, tw, rh, 14.5, Weight::Regular, F_INK, Align::Left);
            }
            if attivo {
                let ultima = righe.last().cloned().unwrap_or_default();
                let i = righe.len() - da - 1;
                let fine = if testo.ends_with('\n') { 0.0 } else { p.measure(&cedro::i18n::lit(&ultima), 14.5, Weight::Regular) };
                caret(p, x + 12.0 + fine.min(tw), ty + i as f32 * rh);
            }
        } else {
            let mut vis = testo.clone();
            while !vis.is_empty() && p.measure(&cedro::i18n::lit(&vis), 14.5, Weight::Regular) > tw - 4.0 {
                vis.remove(0);
            }
            p.text(&cedro::i18n::lit(&vis), x + 12.0, ty, tw, rh, 14.5, Weight::Regular, F_INK, Align::Left);
            if attivo {
                caret(p, x + 12.0 + p.measure(&cedro::i18n::lit(&vis), 14.5, Weight::Regular) + 1.0, ty);
            }
        }
        if attivo {
            self.seg.campo_vis = Some((y, h));
        }
        self.colpo((x, y, cw, h), Azione::Campo(Campo::Seg(k)), vista);
        h
    }

    /// Un allegato: icona a gradiente, titolo, spiegazione, interruttore e i pulsanti sotto.
    #[allow(clippy::too_many_arguments)]
    fn allegato(&mut self, p: &mut Painter, x: f32, y: f32, cw: f32, k: u8, icona: &str, colori: (Rgb, Rgb), titolo: &str, sotto: &str, vista: R) -> f32 {
        let on = self.seg.allegati[k as usize];
        let tx = x + 11.0 + 36.0 + 10.0;
        let tw = cw - 11.0 - 36.0 - 10.0 - 10.0 - 46.0 - 11.0;
        let h_t = p.wrap_height(titolo, 14.5, Weight::Bold, tw, 18.0, 2);
        let h_s = p.wrap_height(&cedro::i18n::lit(sotto), 12.5, Weight::Regular, tw, 16.0, 3);
        let azioni = match k {
            0 if self.seg.foto.is_some() => 2,
            1 => 1,
            _ => 0,
        };
        let h = 10.0 + (h_t + h_s).max(36.0) + if azioni > 0 { 4.0 + 32.0 } else { 0.0 } + 10.0;
        p.rrect(x, y, cw, h, 14.0, Some(F_CARD), Some((F_LINE, 1.0)));
        let cy = y + 10.0 + (h_t + h_s).max(36.0) / 2.0;
        let iy = cy - 18.0;
        p.shadow_pieno(x + 11.0, iy, 36.0, 36.0, 11.0, 4.0, 0.25, 2.0);
        p.rrect_vgrad(x + 11.0, iy, 36.0, 36.0, 11.0, colori.1, colori.0);
        p.rrect_line(x + 11.0, iy, 36.0, 36.0, 11.0, BIANCO, 1.0, 0.22, None);
        p.icon(icona, x + 11.0 + 8.0, iy + 8.0, 20.0, BIANCO);
        let mut ty = cy - (h_t + h_s) / 2.0;
        ty += p.text_wrap(titolo, tx, ty, tw, 14.5, Weight::Bold, F_INK, 18.0, 2);
        p.text_wrap(&cedro::i18n::lit(sotto), tx, ty, tw, 12.5, Weight::Regular, F_MUT, 16.0, 3);
        if !on {
            // Spento: tutto più chiaro, tranne l'interruttore.
            p.rrect_a(x, y, cw, h, 14.0, F_BG, 0.38);
        }
        self.interruttore_seg(p, x + cw - 11.0 - 46.0, cy, on, k as u64);
        let az = Azione::Seg(SegAz::Allegato(k));
        self.colpo((x + cw - 11.0 - 46.0 - 12.0, cy - 24.0, 46.0 + 24.0, 48.0), az, vista);
        if azioni > 0 {
            let by = y + h - 10.0 - 32.0;
            let mut bx = tx;
            if k == 0 {
                bx += self.mini(p, bx, by, I_EYE, &cedro::i18n::tr_string("Guarda"), Azione::Seg(SegAz::Guarda(0)), vista) + 6.0;
                let n = self.seg.coperte.len();
                let t = if n > 0 { format!("{} · {n}", cedro::i18n::tr("Copri una parte")) } else { cedro::i18n::tr_string("Copri una parte") };
                self.mini(p, bx, by, I_COPRI, &cedro::i18n::lit(&t), Azione::Seg(SegAz::Copri), vista);
            } else {
                self.mini(p, bx, by, I_EYE, &cedro::i18n::tr_string("Guarda cosa parte"), Azione::Seg(SegAz::Guarda(1)), vista);
            }
        }
        h
    }

    /// Il foglio dal basso: la segnalazione, «Guarda» (foto e registro) e l'esito.
    fn foglio_segnala(&mut self, p: &mut Painter, w: f32, h: f32) {
        let (_, mt, _, mb) = self.margini;
        let salita = self.anim.comparsa(super::anim::Chiave::Segnala, 220.0);
        self.velo(p, w, h, 0.55 * salita);
        let fw = if w > 700.0 { 560.0 } else { w };
        let fx = (w - fw) / 2.0;
        let vista_ora = self.seg.vista;
        let esito = vista_ora == Vista::Esito;
        let (titolo, sotto, indietro) = match vista_ora {
            Vista::Foto => ("La foto che parte", "La schermata di Cedro di un attimo prima del foglio".to_string(), true),
            Vista::Registro => ("Registro di Cedro", cedro::i18n::tr_string(&format!("Le ultime righe che partono ({} su {})", self.seg.registro.lines().count(), cedro::segnala::RIGHE_REGISTRO)), true),
            _ if self.seg.crash_pronta() => ("Segnala un problema", "Cedro ha già preparato quel che serve: aggiungi due righe se vuoi.".to_string(), false),
            _ => ("Segnala un problema", "Arriva diretta a chi fa Cedro. Bastano due righe.".to_string(), false),
        };
        let (tx, tw) = if indietro { (fx + 18.0 + 46.0, fw - 36.0 - 46.0) } else { (fx + 18.0, fw - 36.0 - 46.0) };
        // La riga sotto il titolo va a capo (al massimo due righe) invece di tagliarsi.
        let h_sotto = p.wrap_height(&sotto, 13.5, Weight::Semibold, tw, 18.0, 2);
        // Testata e pulsante in fondo, poi il corpo che scorre.
        let testa = if esito { 18.0 } else { 18.0 + 40.0 + h_sotto.max(18.0) };
        let piede = match vista_ora {
            Vista::Foto => 4.0 + 56.0 + 14.0,
            Vista::Registro | Vista::Foglio => 4.0 + 56.0 + 14.0,
            _ => 14.0 + 52.0 + 14.0,
        };
        let massimo = (h - mt.max(12.0) - 12.0).max(200.0);
        self.seg.corpo_max = (massimo - testa - piede).max(40.0);
        let fh = (testa + self.seg.alto + piede).min(massimo).max(220.0);
        let fy = h - fh + (1.0 - salita) * (fh + mb);
        p.shadow_pieno(fx, fy, fw, fh + mb + 30.0, 26.0, 18.0, 0.35, -4.0);
        p.rrect(fx, fy, fw, fh + mb + 30.0, 26.0, Some(F_BG), None);
        self.colpi.push((Forma::R((fx, fy, fw, fh + mb)), Azione::Niente));
        p.rrect(fx + fw / 2.0 - 22.0, fy + 9.0, 44.0, 5.0, 3.0, Some(F_GRAB), None);
        if !esito {
            let ty = fy + 24.0;
            p.text(titolo, tx, ty, tw, 26.0, 20.0, Weight::Bold, F_INK, Align::Left);
            p.text_wrap(&sotto, tx, ty + 28.0, tw, 13.5, Weight::Semibold, F_MUT, 18.0, 2);
            let (bx, az, icona) = if indietro { (fx + 14.0, Azione::Seg(SegAz::Indietro), I_BACK) } else { (fx + fw - 18.0 - 36.0, Azione::Seg(SegAz::Chiudi), I_X) };
            let prem = self.premuto == Some(az);
            p.circle(bx + 18.0, ty + 18.0, 18.0, Some(if prem { mix(F_TASTO, F_INK, 0.1) } else { F_TASTO }), None);
            p.icon(icona, bx + 8.0, ty + 8.0, 20.0, F_INK);
            self.colpi.push((Forma::R((bx - 6.0, ty - 6.0, 48.0, 48.0)), az));
        }
        let corpo = (fx, fy + testa, fw, (fh - testa - piede).max(40.0));
        p.push_clip(corpo.0, corpo.1, corpo.2, corpo.3);
        self.seg.campo_vis = None;
        let x = fx + 16.0;
        let cw = fw - 32.0;
        let y0 = corpo.1 + 4.0 - self.seg.scorri;
        let prima = self.colpi.len();
        let alto = match vista_ora {
            Vista::Foto => self.corpo_foto(p, x, y0, cw, corpo),
            Vista::Registro => self.corpo_registro(p, x, y0, cw, corpo),
            Vista::Esito => self.corpo_esito(p, x, y0, cw, corpo),
            _ => self.corpo_foglio(p, x, y0, cw, corpo),
        } + 8.0;
        p.pop_clip();
        // I tocchi del corpo valgono solo dove si vede.
        let dentro: Vec<_> = self.colpi.drain(prima..).filter_map(|(f, a)| match f {
            Forma::R(r) => super::intersezione(r, corpo).map(|r| (Forma::R(r), a)),
            f => Some((f, a)),
        }).collect();
        self.colpi.extend(dentro);
        if (alto - self.seg.alto).abs() > 0.5 {
            self.seg.alto = alto;
            self.pdf.ridisegna = true;
        }
        self.seg.scorri_max = (alto - corpo.3).max(0.0);
        let prima_s = self.seg.scorri;
        self.seg.scorri = self.seg.scorri.clamp(0.0, self.seg.scorri_max);
        // Il campo dove si scrive resta sopra la tastiera.
        if let (Some(Campo::Seg(_)), Some((cy, ch))) = (self.campo, self.seg.campo_vis) {
            if cy + ch > corpo.1 + corpo.3 - 8.0 {
                self.seg.scorri = (self.seg.scorri + cy + ch - (corpo.1 + corpo.3) + 12.0).min(self.seg.scorri_max);
            } else if cy < corpo.1 + 4.0 {
                self.seg.scorri = (self.seg.scorri - (corpo.1 - cy) - 12.0).max(0.0);
            }
        }
        if self.seg.scorri != prima_s {
            self.pdf.ridisegna = true;
        }
        // In fondo.
        let by = fy + fh - piede;
        match vista_ora {
            Vista::Foglio => {
                let br = (fx + 16.0, by + 4.0, fw - 32.0, 56.0);
                if self.seg.invio.is_some() {
                    self.tasto_corallo(p, br, &cedro::i18n::tr_string("Mando…"), Some(I_MANDA), None, 17.0);
                    self.pdf.ridisegna = true;
                } else {
                    let on = self.segnala_pronta();
                    self.tasto_corallo(p, br, &cedro::i18n::tr_string("Manda la segnalazione"), Some(I_MANDA), on.then_some(Azione::Seg(SegAz::Manda)), 17.0);
                }
            }
            Vista::Registro => {
                self.tasto_chiaro(p, (fx + 16.0, by + 4.0, fw - 32.0, 56.0), &cedro::i18n::tr_string("Torna alla segnalazione"), None, Azione::Seg(SegAz::Indietro));
            }
            Vista::Foto => {
                let bw = (fw - 32.0 - 8.0) / 2.0;
                self.tasto_chiaro(p, (fx + 16.0, by + 4.0, bw, 56.0), &cedro::i18n::tr_string("Va bene"), None, Azione::Seg(SegAz::Indietro));
                self.tasto_corallo(p, (fx + 16.0 + bw + 8.0, by + 4.0, bw, 56.0), &cedro::i18n::tr_string("Copri una parte"), Some(I_COPRI), Some(Azione::Seg(SegAz::Copri)), 15.5);
            }
            _ => {
                if matches!(self.seg.esito, Some(Esito::Rifiutata(_))) {
                    let bw = (fw - 32.0 - 8.0) / 2.0;
                    self.tasto_chiaro(p, (fx + 16.0, by + 14.0, bw, 52.0), &cedro::i18n::tr_string("Torna alla segnalazione"), None, Azione::Seg(SegAz::Torna));
                    self.tasto_corallo(p, (fx + 16.0 + bw + 8.0, by + 14.0, bw, 52.0), &cedro::i18n::tr_string("Chiudi"), None, Some(Azione::Seg(SegAz::Chiudi)), 16.0);
                } else {
                    self.tasto_chiaro(p, (fx + 16.0, by + 14.0, fw - 32.0, 52.0), &cedro::i18n::tr_string("Chiudi"), None, Azione::Seg(SegAz::Chiudi));
                }
            }
        }
    }

    /// Il foglio da compilare. Restituisce l'altezza del corpo.
    fn corpo_foglio(&mut self, p: &mut Painter, x: f32, y0: f32, cw: f32, vista: R) -> f32 {
        let mut y = y0;
        // Il tipo, a pillole. Dopo una chiusura improvvisa la prima è «Chiusura improvvisa».
        let crash = self.seg.crash_pronta();
        let nomi: Vec<String> = TIPI.iter().enumerate().map(|(k, t)| cedro::i18n::tr_string(if crash && k == 0 { "Chiusura improvvisa" } else { t.0 })).collect();
        let gap = 6.0;
        let larghe: Vec<f32> = nomi.iter().map(|n| p.measure(&cedro::i18n::lit(n), 13.5, Weight::Bold) + 9.0 + 6.0 + 16.0).collect();
        let tot: f32 = larghe.iter().sum();
        let libero = cw - 2.0 * gap;
        let k = libero / tot;
        let dim = if k < 1.0 { (13.5 * k).max(10.5) } else { 13.5 };
        let mut px = x;
        for (i, (n, (_, col, tipo))) in nomi.iter().zip(TIPI.iter()).enumerate() {
            let pw = larghe[i] * k;
            let on = self.seg.tipo == *tipo || crash && i == 0;
            let az = Azione::Seg(SegAz::Tipo(i as u8));
            let prem = self.premuto == Some(az);
            if on {
                p.rrect_vgrad(px, y, pw, 40.0, 12.0, mix(*col, BIANCO, 0.12), mix(*col, (0, 0, 0), 0.05));
            } else {
                p.rrect(px, y, pw, 40.0, 12.0, Some(if prem { F_TASTO } else { F_BG }), Some((F_LINE, 1.5)));
            }
            let tw = p.measure(&cedro::i18n::lit(n), dim, Weight::Bold).min(pw - 25.0);
            let cx0 = px + (pw - tw - 15.0) / 2.0;
            p.circle(cx0 + 4.5, y + 20.0, 4.5, Some(if on { BIANCO } else { *col }), None);
            p.text(&cedro::i18n::lit(n), cx0 + 15.0, y, tw + 2.0, 40.0, dim, Weight::Bold, if on { BIANCO } else { F_INK }, Align::Left);
            if !crash {
                self.colpo((px, y - 4.0, pw, 48.0), az, vista);
            }
            px += pw + gap;
        }
        y += 40.0 + 10.0;
        y += self.campo_seg(p, x, y, cw, 0, "Oggetto", "Due parole, es. «la figura esce vuota»", false, vista) + 10.0;
        y += self.campo_seg(p, x, y, cw, 1, "Cosa è successo", "Cosa facevi, cosa ti aspettavi, cosa è uscito invece", true, vista) + 12.0;
        // Cosa allego.
        let (n, b) = self.peso_segnala();
        let peso = peso_testo(n, b);
        let pw = p.measure(&cedro::i18n::lit(&peso), 13.0, Weight::Semibold);
        p.text("Cosa allego", x, y, cw - pw - 8.0, 22.0, 15.0, Weight::Bold, F_INK, Align::Left);
        p.text(&cedro::i18n::lit(&peso), x + cw - pw, y, pw, 22.0, 13.0, Weight::Semibold, F_MUT, Align::Right);
        y += 22.0 + 8.0;
        let (sotto_foto, foto_c) = if self.seg.foto.is_some() {
            ("Solo Cedro, non le altre app. Puoi coprire i dati dei pazienti.".to_string(), (BLU, BLU_CHIARO))
        } else {
            ("Non c'è: la schermata di allora non si vede più.".to_string(), (BLU, BLU_CHIARO))
        };
        y += self.allegato(p, x, y, cw, 0, I_FOTO, foto_c, "Foto di questa schermata", &cedro::i18n::tr_string(&sotto_foto), vista) + 8.0;
        let n_reg = self.seg.registro.lines().count();
        let reg = if n_reg < 2 { cedro::i18n::tr_string("Cosa ha fatto Cedro e gli errori.") } else { cedro::i18n::tr_string(&format!("Le ultime {n_reg} righe: cosa ha fatto Cedro e gli errori.")) };
        y += self.allegato(p, x, y, cw, 1, I_REG, (VIOLA, VIOLA_CHIARO), "Registro di Cedro", &reg, vista) + 8.0;
        let breve = self.dati_in_breve();
        y += self.allegato(p, x, y, cw, 2, I_TEL, (VERDE, VERDE_CHIARO), "Dati del telefono", &breve, vista) + 10.0;
        y += self.campo_seg(p, x, y, cw, 2, "La tua email · facoltativa", "Solo se vuoi una risposta; Cedro se la ricorda", false, vista) + 10.0;
        p.icon(I_LOCK, x, y + 1.0, 16.0, F_MUT);
        y += p.text_wrap("Parte solo quello che è acceso qui sopra. I tuoi file non partono mai. Senza rete resta in coda e parte da sola.", x + 23.0, y, cw - 23.0, 12.5, Weight::Regular, F_MUT, 17.0, 4);
        y - y0
    }

    /// La foto che parte, con le zone coperte.
    fn corpo_foto(&mut self, p: &mut Painter, x: f32, y0: f32, cw: f32, _vista: R) -> f32 {
        let Some(img) = self.seg.foto.as_ref().map(|f| f.img.clone()) else { return 0.0 };
        let iw = (cw * 0.62).min(self.seg.corpo_max * 0.92 * img.w as f32 / img.h.max(1) as f32).max(120.0);
        let ih = iw * img.h as f32 / img.w.max(1) as f32;
        let ix = x + (cw - iw) / 2.0;
        p.shadow_pieno(ix, y0, iw, ih, 12.0, 8.0, 0.18, 3.0);
        p.image(&img, ix, y0, iw, ih, 12.0, Fit::Contain);
        p.rrect_line(ix, y0, iw, ih, 12.0, F_LINE, 1.0, 1.0, None);
        for &(cx, cy, cww, chh) in &self.seg.coperte {
            p.rrect(ix + cx * iw, y0 + cy * ih, cww * iw, chh * ih, 2.0, Some((0, 0, 0)), None);
        }
        ih
    }

    /// Le righe del registro che partono: gli errori in rosso, gli avvisi in giallo.
    fn corpo_registro(&mut self, p: &mut Painter, x: f32, y0: f32, cw: f32, _vista: R) -> f32 {
        let testo = if self.seg.registro.trim().is_empty() { cedro::i18n::tr_string("Il registro è vuoto.") } else { self.seg.registro.clone() };
        let righe = righe_strette(p, &testo, 11.5, cw - 20.0);
        let lh = 17.0;
        let bh = righe.len() as f32 * lh + 18.0;
        p.rrect(x, y0, cw, bh, 10.0, Some(L_BG), None);
        let mut colore = L_INK;
        let mut yy = y0 + 9.0;
        for r in &righe {
            // Le righe che proseguono (a capo nel mezzo) hanno il colore della riga di prima.
            if r.len() > 19 && r.as_bytes().get(4) == Some(&b'-') {
                let l = r.to_lowercase();
                colore = if l.contains("errore") || l.contains("panic") { L_ERR } else if l.contains("avviso") { L_AVV } else { L_INK };
            }
            if p.shows_y(yy, lh) {
                p.text(&cedro::i18n::lit(r), x + 10.0, yy, cw - 20.0, lh, 11.5, Weight::Regular, colore, Align::Left);
            }
            yy += lh;
        }
        let mut y = y0 + bh + 10.0;
        p.icon(I_LOCK, x, y + 1.0, 16.0, F_MUT);
        y += p.text_wrap("La cartella del telefono diventa «~»: niente nome utente né percorsi personali.", x + 23.0, y, cw - 23.0, 12.5, Weight::Regular, F_MUT, 17.0, 3);
        y - y0
    }

    /// Com'è andata: mandata, in coda o rifiutata.
    fn corpo_esito(&mut self, p: &mut Painter, x: f32, y0: f32, cw: f32, vista: R) -> f32 {
        let Some(e) = self.seg.esito.clone() else { return 0.0 };
        let (icona, su, giu, titolo, testo) = match &e {
            Esito::Mandata(_) => (I_OK, VERDE_CHIARO, VERDE, "Mandata, grazie", cedro::i18n::tr_string("È arrivata a chi fa Cedro. Se hai lasciato l'email ti rispondono lì. Se ne riparli, cita questo codice:")),
            Esito::InCoda(c) => (I_ORA, AMBRA_CHIARA, AMBRA, "Sei senza rete", cedro::i18n::tr_string(&format!("La segnalazione {c} resta sul telefono e parte da sola appena torna la rete: all'apertura di Cedro e ogni 10 minuti mentre è aperto. Il numerino sulla piastrella dice quante aspettano."))),
            Esito::Rifiutata(m) => (I_X, CORALLO_CHIARO, CORALLO, "Non è partita", cedro::i18n::tr_string(&format!("Il servizio ha risposto: {m}"))),
        };
        let mut y = y0 + 4.0;
        let cx = x + cw / 2.0;
        p.glow(cx, y + 40.0, 46.0, giu, 0.25);
        p.shadow_pieno(cx - 32.0, y, 64.0, 64.0, 32.0, 8.0, 0.25, 3.0);
        p.rrect_vgrad(cx - 32.0, y, 64.0, 64.0, 32.0, su, giu);
        p.icon(icona, cx - 17.0, y + 15.0, 34.0, BIANCO);
        y += 64.0 + 10.0;
        p.text(titolo, x, y, cw, 28.0, 21.0, Weight::Bold, F_INK, Align::Center);
        y += 32.0;
        let righe = p.wrap_lines(&cedro::i18n::lit(&testo), 14.5, Weight::Regular, cw - 24.0, 0);
        for r in &righe {
            p.text(&cedro::i18n::lit(r), x, y, cw, 20.0, 14.5, Weight::Regular, F_MUT, Align::Center);
            y += 20.0;
        }
        if let Esito::Mandata(c) = &e {
            y += 10.0;
            let etichetta = if self.seg.copiato { cedro::i18n::tr_string("Copiato") } else { cedro::i18n::tr_string("Copia") };
            let cww = p.measure(&cedro::i18n::lit(c), 24.0, Weight::Bold);
            let ew = p.measure(&etichetta, 13.0, Weight::Bold) + 22.0;
            let bw = 16.0 + cww + 10.0 + ew + 12.0;
            let bx = cx - bw / 2.0;
            p.rrect(bx, y, bw, 48.0, 12.0, Some(F_CARD), None);
            p.rrect_line(bx, y, bw, 48.0, 12.0, (0xCB, 0xBE, 0xDC), 1.5, 1.0, Some((5.0, 4.0)));
            p.text(&cedro::i18n::lit(c), bx + 16.0, y, cww + 2.0, 48.0, 24.0, Weight::Bold, F_INK, Align::Left);
            let ax = bx + 16.0 + cww + 10.0;
            p.icon(if self.seg.copiato { I_OK } else { I_COPIA }, ax, y + 16.0, 16.0, BLU);
            p.text(&etichetta, ax + 20.0, y, ew - 20.0, 48.0, 13.0, Weight::Bold, BLU, Align::Left);
            self.colpo((ax - 8.0, y, ew + 12.0, 48.0), Azione::Seg(SegAz::Copia), vista);
            y += 48.0;
        }
        y - y0 + 4.0
    }

    /// «Copri una parte»: a tutto schermo, il dito tira riquadri neri sulla foto.
    fn pagina_copri(&mut self, p: &mut Painter, w: f32, h: f32) {
        let (ml, mt, mr, mb) = self.margini;
        p.fill(-ml, -mt, w + ml + mr, h + mt + mb, C_BG);
        self.colpi.push((Forma::R((-ml, -mt, w + ml + mr, h + mt + mb)), Azione::Niente));
        let Some(img) = self.seg.foto.as_ref().map(|f| f.img.clone()) else { return };
        // In alto: titolo, annulla, fatto.
        let fatto = cedro::i18n::tr_string("Fatto");
        let fw = p.measure(&fatto, 15.0, Weight::Bold) + 28.0;
        let fr = (w - 12.0 - fw, 12.0, fw, 40.0);
        let ur = (fr.0 - 8.0 - 44.0, 12.0, 44.0, 40.0);
        let tw = ur.0 - 12.0 - 8.0;
        p.text("Copri una parte", 12.0, 8.0, tw, 24.0, 17.0, Weight::Bold, BIANCO, Align::Left);
        p.text_wrap("Trascina il dito sopra nomi e dati: diventano neri", 12.0, 31.0, tw, 12.5, Weight::Regular, C_MUT, 16.0, 2);
        let puo = !self.seg.coperte.is_empty();
        let az_u = Azione::Seg(SegAz::CopriAnnulla);
        p.rrect(ur.0, ur.1, ur.2, ur.3, 12.0, Some(if self.premuto == Some(az_u) { mix(C_TASTO, BIANCO, 0.1) } else { C_TASTO }), None);
        p.icon(I_UNDO, ur.0 + 12.0, ur.1 + 10.0, 20.0, if puo { BIANCO } else { mix(BIANCO, C_TASTO, 0.6) });
        if puo {
            self.colpi.push((Forma::R((ur.0, ur.1 - 4.0, ur.2, 48.0)), az_u));
        }
        self.tasto_corallo(p, fr, &fatto, None, Some(Azione::Seg(SegAz::CopriFatto)), 15.0);
        // La foto, più grande che si può.
        let top = 66.0;
        let suggerimento_h = 56.0;
        let (aw, ah) = (w - 24.0, h - top - suggerimento_h - 8.0);
        let k = (aw / img.w as f32).min(ah / img.h as f32);
        let (iw, ih) = (img.w as f32 * k, img.h as f32 * k);
        let a = ((w - iw) / 2.0, top + (ah - ih) / 2.0, iw, ih);
        self.seg.area = a;
        p.image(&img, a.0, a.1, a.2, a.3, 14.0, Fit::Contain);
        p.rrect_line(a.0, a.1, a.2, a.3, 14.0, BIANCO, 1.0, 0.18, None);
        let tirato = self.seg.tira.map(|(x0, y0, x1, y1)| (x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()));
        for &(cx, cy, cww, chh) in self.seg.coperte.iter().chain(tirato.iter()) {
            let r = (a.0 + cx * a.2, a.1 + cy * a.3, cww * a.2, chh * a.3);
            p.rrect(r.0, r.1, r.2, r.3, 4.0, Some((0, 0, 0)), Some((CORALLO_CHIARO, 2.0)));
        }
        self.colpi.push((Forma::R(a), Azione::Seg(SegAz::CopriArea)));
        let n = self.seg.coperte.len();
        let hint = match n {
            0 => cedro::i18n::tr_string("Trascina un riquadro sulla schermata qui sopra."),
            1 => cedro::i18n::tr_string("1 zona coperta: nella foto che parte è nera, senza modo di toglierla."),
            n => cedro::i18n::tr_string(&format!("{n} zone coperte: nella foto che parte sono nere, senza modo di toglierle.")),
        };
        p.text_wrap(&cedro::i18n::lit(&hint), 20.0, h - suggerimento_h + 4.0, w - 40.0, 13.0, Weight::Regular, C_MUT, 18.0, 2);
    }
}

impl App {
    /// Le schermate di prova sul computer (`examples/vista_segnala.rs`): porta il foglio a un passo.
    #[doc(hidden)]
    pub fn vista_segnala(&mut self, passo: &str, pixel: &[u8], w: u32, h: u32) {
        match passo {
            "apri" => {
                self.azione_seg(SegAz::Apri);
                self.segnala_foto(pixel, w, h);
            }
            "scritto" => {
                self.seg.oggetto = "La figura esce vuota".into();
                self.seg.testo = "Converto il vetrino in PNG con la scala: il file c'è ma è tutto bianco.".into();
                self.campo = Some(Campo::Seg(1));
            }
            "foto" => {
                self.azione_seg(SegAz::Guarda(0));
            }
            "registro" => {
                self.azione_seg(SegAz::Guarda(1));
            }
            "copri" => {
                self.azione_seg(SegAz::Copri);
                self.seg.coperte.push((0.05, 0.16, 0.55, 0.05));
            }
            "mandata" => {
                self.seg.esito = Some(Esito::Mandata(self.seg.codice.clone()));
                self.seg.vista = Vista::Esito;
            }
            "coda" => {
                self.seg.esito = Some(Esito::InCoda(self.seg.codice.clone()));
                self.seg.vista = Vista::Esito;
            }
            "banco" => self.apri_banco_vuoto(),
            "impostazioni" => {
                let _ = self.apri_impostazioni(None);
            }
            "crash" => {
                let quando = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) - 3600;
                self.seg.crash = Some(cedro::segnala::Crash { quando, thread: "senza nome".into(), dove: "android/src/ui/banco.rs:412".into(), cosa: "index out of bounds".into() });
            }
            _ => {}
        }
    }
}

impl Segnala {
    /// Il foglio è quello preparato da una chiusura improvvisa.
    fn crash_pronta(&self) -> bool {
        self.crash.is_some() && self.aperto
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    use cedro::ui::gfx::{Fonts, GlyphCache};
    use cedro::ui::theme::ThemeId;

    fn disegna(app: &mut App) -> Vec<u8> {
        let mut cache = GlyphCache::new();
        let mut p = Painter::new(392, 800, 1.0, Fonts::for_theme(app.tema), &mut cache);
        app.disegna(&mut p, 392.0, 800.0);
        p.pixmap.data().to_vec()
    }

    fn tocca(app: &mut App, az: Azione) -> Effetto {
        let (x, y) = app.colpi.iter().rev().find(|(_, a)| *a == az).map(|(f, _)| match f {
            Forma::R(r) => (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0),
            _ => (0.0, 0.0),
        }).unwrap_or_else(|| panic!("{az:?} non c'è"));
        app.tocca_giu(x, y);
        app.tocca_su(x, y)
    }

    fn app() -> App {
        let mut a = App::new(ThemeId::Cedro);
        a.info.versione = "0.73.2 (7302)".into();
        a.info.generali = vec![("Telefono".into(), "Xiaomi Mi 9T".into()), ("Android".into(), "11 (API 30)".into()), ("Memoria".into(), "6 GB (2 GB liberi)".into()), ("Scheda video".into(), "Adreno 640".into())];
        a
    }

    #[test]
    fn la_piastrella_fa_la_foto_poi_apre_il_foglio() {
        let mut a = app();
        let pixel = disegna(&mut a);
        assert!(a.colpi.iter().any(|(_, az)| *az == Azione::Seg(SegAz::Apri)), "la piastrella manca in Inizio");
        tocca(&mut a, Azione::Seg(SegAz::Apri));
        assert!(a.segnala_vuole_foto() && !a.seg.aperto, "prima la foto, poi il foglio");
        a.segnala_foto(&pixel, 392, 800);
        assert!(a.seg.aperto && a.seg.foto.is_some());
        assert_eq!(a.seg.allegati, [true, true, true]);
        assert!(a.seg.foto.as_ref().is_some_and(|f| f.jpeg.starts_with(&[0xFF, 0xD8])), "la foto parte in JPEG");
        disegna(&mut a);
        // Il foglio copre la schermata: sotto non si tocca niente.
        assert!(!a.colpi.iter().any(|(_, az)| *az == Azione::Seg(SegAz::Apri)) || a.trova(272.0, 26.0) != Some(Azione::Seg(SegAz::Apri)));
        assert!(a.dati_in_breve().contains("Xiaomi Mi 9T") && a.dati_in_breve().starts_with("Cedro 0.73.2 ·"), "{}", a.dati_in_breve());
    }

    #[test]
    fn senza_testo_non_parte_e_coi_campi_si_scrive() {
        let mut a = app();
        disegna(&mut a);
        a.azione_seg(SegAz::Apri);
        a.segnala_foto(&[], 0, 0);
        disegna(&mut a);
        assert!(!a.colpi.iter().any(|(_, az)| *az == Azione::Seg(SegAz::Manda)), "vuoto: Manda è spento");
        tocca(&mut a, Azione::Campo(Campo::Seg(0)));
        assert_eq!(a.campo, Some(Campo::Seg(0)));
        for c in "La figura esce vuota".chars() {
            a.tasto(Tasto::Car(c));
        }
        a.tasto(Tasto::Invio);
        assert_eq!(a.campo, Some(Campo::Seg(1)), "Invio nell'oggetto passa a «Cosa è successo»");
        for c in "riga uno".chars() {
            a.tasto(Tasto::Car(c));
        }
        a.tasto(Tasto::Invio);
        a.tasto(Tasto::Car('x'));
        assert_eq!(a.seg.testo, "riga uno\nx");
        assert_eq!(a.seg.oggetto, "La figura esce vuota");
        // Senza foto l'allegato non si accende.
        a.azione_seg(SegAz::Allegato(0));
        assert!(!a.seg.allegati[0]);
        disegna(&mut a);
        assert!(a.colpi.iter().any(|(_, az)| *az == Azione::Seg(SegAz::Manda)));
    }

    #[test]
    fn manda_e_ricorda_quello_che_e_acceso() {
        let mut a = app();
        let pixel = disegna(&mut a);
        a.azione_seg(SegAz::Apri);
        a.segnala_foto(&pixel, 392, 800);
        let preso: Arc<Mutex<Option<Segnalazione>>> = Arc::new(Mutex::new(None));
        let p2 = preso.clone();
        a.seg.manda = Some(Arc::new(move |s| {
            *p2.lock().unwrap() = Some(s.clone());
            Esito::InCoda(s.codice.clone())
        }));
        a.seg.oggetto = "Vuota".into();
        a.azione_seg(SegAz::Allegato(1));
        a.azione_seg(SegAz::Manda);
        for _ in 0..200 {
            if a.segnala_poll() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let s = preso.lock().unwrap().clone().expect("mandata");
        assert_eq!(s.oggetto, "Vuota");
        assert!(s.foto.is_some() && s.registro.is_none() && s.pc.as_deref().is_some_and(|p| p.contains("Xiaomi Mi 9T")));
        assert_eq!(s.tema, ThemeId::Cedro.key());
        assert!(matches!(a.seg.esito, Some(Esito::InCoda(_))) && a.seg.vista == Vista::Esito);
        assert!(a.seg.oggetto.is_empty() && a.seg.foto.is_none(), "in coda: il foglio si svuota");
        disegna(&mut a);
        assert!(a.indietro());
        assert!(!a.seg.aperto);
    }

    #[test]
    fn copri_una_parte_annerisce_la_foto() {
        let mut a = app();
        let pixel = disegna(&mut a);
        a.azione_seg(SegAz::Apri);
        a.segnala_foto(&pixel, 392, 800);
        let prima = a.seg.foto.as_ref().unwrap().jpeg.clone();
        a.azione_seg(SegAz::Copri);
        disegna(&mut a);
        let r = a.seg.area;
        // Un tocco senza trascinare non copre niente.
        a.tocca_giu(r.0 + 40.0, r.1 + 40.0);
        a.tocca_su(r.0 + 40.0, r.1 + 40.0);
        assert!(a.seg.coperte.is_empty());
        a.tocca_giu(r.0 + 20.0, r.1 + 20.0);
        a.tocca_muovi(r.0 + 120.0, r.1 + 60.0);
        a.tocca_su(r.0 + 140.0, r.1 + 70.0);
        assert_eq!(a.seg.coperte.len(), 1);
        a.azione_seg(SegAz::CopriFatto);
        let dopo = &a.seg.foto.as_ref().unwrap().jpeg;
        assert_ne!(&prima, dopo, "il JPEG è rifatto con la zona nera");
        assert_eq!(a.seg.vista, Vista::Foglio);
    }

    #[test]
    fn la_carta_della_chiusura_si_vede_in_inizio() {
        let mut a = app();
        a.seg.crash = Some(cedro::segnala::Crash { quando: 1_700_000_000, thread: "senza nome".into(), dove: "android/src/ui.rs:1".into(), cosa: "prova".into() });
        disegna(&mut a);
        assert_eq!(a.trova(200.0, 400.0), Some(Azione::Niente), "la carta ferma i tocchi sotto");
        assert!(a.colpi.iter().any(|(_, az)| *az == Azione::Seg(SegAz::CrashGuarda)));
        a.azione_seg(SegAz::CrashGuarda);
        assert!(a.seg.aperto && a.seg.crash.is_some() && a.seg.foto.is_none());
        assert!(a.segnala_pronta(), "la segnalazione della chiusura parte anche senza scrivere");
    }
}
