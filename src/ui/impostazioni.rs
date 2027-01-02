//! Le Impostazioni come pagina dentro la finestra di Cedro (grafica «Scura in rilievo»): a sinistra le
//! nove sezioni con le icone incise colorate, a destra tutte le sezioni in una pagina sola che scorre
//! (la voce a sinistra segue), la ricerca in alto, in fondo quante modifiche ci sono, Annulla e Salva.
//! Si disegna con il resto dell'interfaccia, uguale su Windows e Linux: le poche cose del sistema
//! (avvio automatico, ruota, aggiornamenti, aprire un documento) arrivano da `Hooks`.
//!
//! Le scelte si fanno su una bozza (`Imp::s`): il file delle impostazioni cambia solo con «Salva».
//! Il tema scelto si vede subito su tutta la finestra; «Annulla» (o la pagina chiusa) torna a quello salvato.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use super::anim::{back_out, ease_out, Slot};
use super::assets as ic;
use super::aspetto::Aspetto;
use super::core::{inside, Act, Field, Frame, HitKind, Scroll, BOLD, R, SANS, SEMI};
use super::gfx::{Align, Fit, Rgb, Weight};
use super::model::App;
use super::screen::{Platform, Screen, Surface};
use super::theme::{labs_pulito, mix, pulito, se, va, velo, ThemeId, Tint, THEMES};
use crate::{Dest, Settings};

// ---------------------------------------------------------------------------------------------
// Il sistema

/// Le cose delle Impostazioni che dipendono dal sistema: le dà la finestra (Windows o Linux) all'avvio.
#[derive(Clone, Copy)]
pub struct Hooks {
    /// Cedro parte con il sistema.
    pub autostart: fn() -> bool,
    pub set_autostart: fn(bool) -> Result<(), String>,
    /// Le impostazioni appena salvate: la ruota, i tasti, i menu dei file le prendono subito.
    pub saved: fn(&Settings),
    /// «Controlla ora» quando c'è una versione nuova: la proposta del sistema (scarica e installa).
    pub check_updates: fn(),
    /// Apre un documento o un indirizzo con il programma del sistema (le licenze complete, il sito).
    pub open: fn(&str),
}

static HOOKS: OnceLock<Hooks> = OnceLock::new();

pub fn set_hooks(h: Hooks) {
    let _ = HOOKS.set(h);
}

fn hooks() -> Option<&'static Hooks> {
    HOOKS.get()
}

/// Apre un indirizzo con il programma del sistema (la Guida: novità, segnalazioni).
pub(super) fn apri_link(url: &str, plat: &mut dyn super::screen::Platform) {
    match hooks() {
        Some(h) => (h.open)(url),
        None => plat.open_path(std::path::Path::new(url)),
    }
}

/// Il nome della sezione `i` (la Guida lo mostra nel pulsante «Apri Impostazioni › …»).
pub(super) fn nome_sezione(i: usize) -> &'static str {
    SEZ.get(i).map(|s| s.nome).unwrap_or("Generale")
}

/// Qualcuno (il menu dell'icona, `cedro impostazioni`, la finestrella compatta) vuole la pagina:
/// la finestra principale la apre al suo prossimo fotogramma.
static RICHIESTA: AtomicBool = AtomicBool::new(false);

pub fn chiedi() {
    RICHIESTA.store(true, Ordering::Relaxed);
}

pub fn richiesta() -> bool {
    RICHIESTA.load(Ordering::Relaxed)
}

// ---------------------------------------------------------------------------------------------
// Le sezioni

struct Sez {
    nome: &'static str,
    sub: &'static str,
    icon: &'static str,
    /// Il colore pieno e quello acceso.
    c: Rgb,
    cb: Rgb,
}

pub(super) const fn hex(v: u32) -> Rgb {
    ((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

const I_GEAR: &str = "M12 2.8l1.6 2.3 2.7-.6.6 2.7 2.3 1.6-1.2 2.5 1.2 2.5-2.3 1.6-.6 2.7-2.7-.6L12 21.2l-1.6-2.3-2.7.6-.6-2.7-2.3-1.6L6 12.7 4.8 10.2l2.3-1.6.6-2.7 2.7.6zM9 12a3 3 0 1 0 6 0a3 3 0 1 0-6 0z";
const I_GEN: &str = "M4 7h8M16 7h4M4 17h2M10 17h10M12 7a2 2 0 1 0 4 0a2 2 0 1 0-4 0zM6 17a2 2 0 1 0 4 0a2 2 0 1 0-4 0z";
const I_ASP: &str = "M12 3a9 9 0 1 0 0 18c1.4 0 2-1 2-2s-1-1.6-1-2.6 1-1.4 2-1.4h2a4 4 0 0 0 4-4c0-4.4-4-8-9-8zM7.5 12a1 1 0 1 0 0 .1M9.5 7.6a1 1 0 1 0 0 .1M14.5 7.6a1 1 0 1 0 0 .1";
const I_RUOTA: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM12 3v6.5M12 14.5V21M3.6 9.2l6 2M14.4 12.8l6 2M10 12a2 2 0 1 0 4 0a2 2 0 1 0-4 0z";
const I_SALVA: &str = "M3 7.5A2.5 2.5 0 0 1 5.5 5H9l2 2h7.5A2.5 2.5 0 0 1 21 9.5v8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5zM12 10.5v6M9.5 14l2.5 2.5 2.5-2.5";
const I_QUAL: &str = "M7 4h10l4 5-9 11L3 9zM3 9h18M10 4l-2 5 4 11 4-11-2-5";
const I_OCR: &str = "M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16M8 9h8M8 12h8M8 15h5";
const I_AGG: &str = "M20 12a8 8 0 1 1-2.4-5.7M20 4v5h-5M12 8.5v6M9.5 12.2L12 14.7l2.5-2.5";
const I_SYS: &str = "M7 7h10v10H7zM10 10h4v4h-4zM9.5 3v4M14.5 3v4M9.5 17v4M14.5 17v4M3 9.5h4M3 14.5h4M17 9.5h4M17 14.5h4";
const I_INFO: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM12 11v5.5M12 7.6h.01";

const I_POWER: &str = "M12 3v8M7.1 6.3a7 7 0 1 0 9.8 0";
const I_BELL: &str = "M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5a2.2 2.2 0 0 0 4 0";
const I_EYE: &str = "M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12zM9.5 12a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0z";
const I_BAR: &str = "M3 17h18M3 17h11M4 8h16v5H4zM7 10.5h6";
const I_LOG: &str = "M7 3h7l4 4v14H7zM14 3v4h4M10 12h5M10 15.5h5M10 9h2";
const I_GLOBE: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18";
const I_SHIFT: &str = "M12 4l8 8h-4.5v7h-7v-7H4z";
const I_CTRL: &str = "M4 6h16v12H4zM8 10h.01M12 10h.01M16 10h.01M8 14h8";
const I_ALT: &str = "M4 6h5l6 12h5M14 6h6";
const I_DLG: &str = "M3 5h18v14H3zM3 9h18M7 13h6M7 16h4";
const I_EXISTS: &str = "M8 3h7l4 4v10H8zM15 3v4h4M5 7v14h10M12 11h4M14 9v4";
const I_IMG: &str = "M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5M15 9a1 1 0 1 0 0 .1";
const I_DPI: &str = "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM15.5 15.5h2v2h-2z";
const I_COMP: &str = "M4 4l6 6M10 5v5H5M20 20l-6-6M14 19v-5h5";
const I_LANG: &str = "M4 6h9M8.5 4v2c0 4-2 7-5 8.5M6 10c1 2.5 3.5 4.5 6.5 5M13 20l4-10 4 10M14.5 16.5h5";
const I_PAGES: &str = "M8 3h9l3 3v12H8zM5 6v15h11";
const I_TAG: &str = "M4 4h8l8 8-8 8-8-8zM8 8h.01";
const I_AUTO: &str = "M4 12a8 8 0 0 1 14-5.3M20 12a8 8 0 0 1-14 5.3M18 3v4h-4M6 21v-4h4";
const I_SKIP: &str = "M5 5l14 14M4 12a8 8 0 0 0 13.7 5.7M20 12A8 8 0 0 0 6.3 6.3";
const I_CPU: &str = "M7 7h10v10H7zM9.5 3v4M14.5 3v4M9.5 17v4M14.5 17v4M3 9.5h4M3 14.5h4M17 9.5h4M17 14.5h4";
const I_RAM: &str = "M3 8h18v8H3zM7 11v2M11 11v2M15 11v2M6 16v3M18 16v3";
const I_GPU: &str = "M3 7h15v10H3zM18 10h3M18 14h3M7 12a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0zM6 17v3";
const I_OS: &str = "M3 4h18v12H3zM8 20h8M12 16v4";
const I_BOLT: &str = "M13 3L5 13h6l-1 8 8-10h-6z";
const I_COPY: &str = "M8 8h11v12H8zM5 16V4h11";
const I_FOLDER: &str = "M3 7.5A2.5 2.5 0 0 1 5.5 5H9l2 2h7.5A2.5 2.5 0 0 1 21 9.5v8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z";
const I_CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
const I_DOWN: &str = "M6 9l6 6 6-6";
const I_EXT: &str = "M14 4h6v6M20 4l-9 9M18 14v6H4V6h6";
const I_FIND: &str = "M4 11a7 7 0 1 0 14 0a7 7 0 1 0-14 0zM20 20l-4-4";
const I_DOC: &str = "M8 7h5l3 3v8H8z";
const I_ARROW: &str = "M12 3v11M7 9l5 5 5-5M4 15v4h16v-4";

const SEZ: [Sez; 9] = [
    Sez { nome: "Generale", sub: "Avvio, avvisi, registro e lingua dell'interfaccia", icon: I_GEN, c: hex(0x2563B8), cb: hex(0x4C9BF5) },
    Sez { nome: "Aspetto", sub: "La vista e il tema: anche questa pagina ne prende i colori", icon: I_ASP, c: hex(0x7A3FC8), cb: hex(0xB08CF5) },
    Sez { nome: "Ruota", sub: "La ruota che si apre sul file con tasto e clic destro", icon: I_RUOTA, c: hex(0xD4570E), cb: hex(0xFF8A3D) },
    Sez { nome: "Salvataggio", sub: "Dove finiscono le copie. L'originale resta sempre dov'è", icon: I_SALVA, c: hex(0x1F8A62), cb: hex(0x3DCB8A) },
    Sez { nome: "Qualità", sub: "Immagini, PDF in JPG e compressione", icon: I_QUAL, c: hex(0x0D7C8F), cb: hex(0x38C6DA) },
    Sez { nome: "OCR", sub: "Il riconoscimento del testo nelle immagini e nelle scansioni", icon: I_OCR, c: hex(0xD2382C), cb: hex(0xFF6B60) },
    Sez { nome: "Aggiornamenti", sub: "La versione installata e i controlli automatici", icon: I_AGG, c: hex(0x4F46E5), cb: hex(0x8F88FF) },
    Sez { nome: "Sistema", sub: "Questo PC e le accelerazioni che Cedro può usare", icon: I_SYS, c: hex(0x55657A), cb: hex(0x9AAABF) },
    Sez { nome: "Informazioni", sub: "Chi siamo e il codice aperto che Cedro usa", icon: I_INFO, c: hex(0xA2760A), cb: hex(0xF2B631) },
];

/// «Aspetto» in «4 Labs · Pulito»: petrolio, perché lì il viola del marchio non c'è.
const ASPETTO_LABS: Sez = Sez { nome: SEZ[1].nome, sub: SEZ[1].sub, icon: SEZ[1].icon, c: hex(0x1D5A68), cb: hex(0x5BA3B3) };

/// La sezione `i`, con i colori del tema che si sta disegnando.
fn sezione(i: usize) -> &'static Sez {
    if i == 1 && labs_pulito() {
        &ASPETTO_LABS
    } else {
        &SEZ[i]
    }
}

const SALVATAGGIO: usize = 3;
const DPI: [u32; 4] = [100, 144, 200, 300];
const MAX_PAGES: [u32; 4] = [50, 100, 300, 0];
const OCR_LANGS: [&str; 3] = ["auto", "it", "en"];

/// Il testo per Windows o per Linux.
fn os<'a>(win: &'a str, lin: &'a str) -> &'a str {
    if cfg!(windows) {
        win
    } else {
        lin
    }
}

// ---------------------------------------------------------------------------------------------
// Lo stato

/// Gli interruttori delle Impostazioni.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chiave {
    Auto,
    Notify,
    Reveal,
    Progress,
    Wheel,
    Shift,
    Ctrl,
    Alt,
    Dialogs,
    Update,
    Gpu,
    Avx,
}

/// Cosa fa un clic nella pagina.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ImpAct {
    Close,
    Save,
    Cancel,
    /// Una sezione della colonna di sinistra: la pagina scorre fin lì.
    Nav(u8),
    Toggle(Chiave),
    /// La tendina della lingua dell'interfaccia, e una lingua (indice in `i18n::setting_keys`).
    Lingua,
    LinguaPick(u8),
    /// Chiude la tendina (clic fuori).
    DropClose,
    Simple(bool),
    Theme(ThemeId),
    Dest(u8),
    Browse,
    Exists(bool),
    /// Il cursore della qualità (si trascina).
    Quality,
    Dpi(u8),
    Compress(u8),
    OcrLang(u8),
    MaxPages(u8),
    Log,
    CheckNow,
    /// C'è una versione nuova: la proposta del sistema.
    Update,
    Unskip,
    CopyInfo,
    FullLicenses,
    ClearQuery,
    ClearCredits,
    /// La pagina di un componente (indice nell'elenco dei crediti).
    Credit(u16),
    /// Solo per tenere le animazioni (non si clicca).
    Anchor(u8),
}

#[derive(Clone, PartialEq, Debug)]
enum Controllo {
    Fermo,
    InCorso,
    Ultima,
    Nuova(String),
    Errore,
}

pub struct Imp {
    /// La pagina si vede (chiusa con le modifiche in sospeso, la bozza resta).
    pub open: bool,
    pub s: Settings,
    saved: Settings,
    auto: bool,
    auto0: bool,
    pub query: String,
    pub credits_q: String,
    drop: bool,
    copied: bool,
    toast: Option<(String, bool, Instant)>,
    check: Arc<Mutex<Controllo>>,
    skipped: Option<String>,
    aspetto: Aspetto,
    /// Dove comincia ogni sezione nella pagina (nell'ultimo fotogramma), e quella in vista.
    tops: RefCell<[f32; 9]>,
    active: Cell<usize>,
    /// La durata dello scorrimento in corso (la rotella è breve, il salto a una sezione più lungo).
    glide_ms: Cell<u64>,
    /// La sezione da raggiungere appena la pagina sa dove comincia (aperta dalla Guida).
    pending: Option<usize>,
}

impl Imp {
    fn new(app: &App) -> Imp {
        let s = crate::read_settings();
        let auto = hooks().map(|h| (h.autostart)()).unwrap_or(false);
        let theme = ThemeId::from_key(&s.ui_theme);
        Imp {
            open: true,
            saved: s.clone(),
            aspetto: Aspetto::condiviso(theme, s.simple, app.wake.clone()),
            s,
            auto,
            auto0: auto,
            query: String::new(),
            credits_q: String::new(),
            drop: false,
            copied: false,
            toast: None,
            check: Arc::new(Mutex::new(Controllo::Fermo)),
            skipped: crate::update::skipped_version(),
            tops: RefCell::new([0.0; 9]),
            active: Cell::new(0),
            glide_ms: Cell::new(180),
            pending: None,
        }
    }

    fn theme(&self) -> ThemeId {
        ThemeId::from_key(&self.s.ui_theme)
    }

    fn on(&self, k: Chiave) -> bool {
        let s = &self.s;
        match k {
            Chiave::Auto => self.auto,
            Chiave::Notify => s.notify,
            Chiave::Reveal => s.reveal,
            Chiave::Progress => s.progress,
            Chiave::Wheel => s.wheel,
            Chiave::Shift => s.key_shift,
            Chiave::Ctrl => s.key_ctrl,
            Chiave::Alt => s.key_alt,
            Chiave::Dialogs => s.dialogs && !cfg!(target_os = "linux"),
            Chiave::Update => s.update_check,
            Chiave::Gpu => s.gpu && crate::accel::hardware().gpu.is_some(),
            Chiave::Avx => s.avx512 && crate::accel::hardware().avx512,
        }
    }

    fn flip(&mut self, k: Chiave) {
        let s = &mut self.s;
        match k {
            Chiave::Auto => self.auto = !self.auto,
            Chiave::Notify => s.notify = !s.notify,
            Chiave::Reveal => s.reveal = !s.reveal,
            Chiave::Progress => s.progress = !s.progress,
            Chiave::Wheel => s.wheel = !s.wheel,
            Chiave::Shift => s.key_shift = !s.key_shift,
            Chiave::Ctrl => s.key_ctrl = !s.key_ctrl,
            Chiave::Alt => s.key_alt = !s.key_alt,
            Chiave::Dialogs => {
                if !cfg!(target_os = "linux") {
                    s.dialogs = !s.dialogs
                }
            }
            Chiave::Update => s.update_check = !s.update_check,
            Chiave::Gpu => {
                if crate::accel::hardware().gpu.is_some() {
                    s.gpu = !s.gpu
                }
            }
            Chiave::Avx => {
                if crate::accel::hardware().avx512 {
                    s.avx512 = !s.avx512
                }
            }
        }
    }

    /// Quante scelte sono diverse da quelle salvate.
    pub fn changes(&self) -> usize {
        let (a, b) = (&self.s, &self.saved);
        let hw = crate::accel::hardware();
        [
            self.auto != self.auto0,
            a.notify != b.notify,
            a.reveal != b.reveal,
            a.progress != b.progress,
            a.language != b.language,
            ThemeId::from_key(&a.ui_theme) != ThemeId::from_key(&b.ui_theme),
            a.simple != b.simple,
            a.wheel != b.wheel,
            a.key_shift != b.key_shift,
            a.key_ctrl != b.key_ctrl,
            a.key_alt != b.key_alt,
            a.dialogs != b.dialogs,
            a.dest != b.dest,
            a.dest == Dest::Fixed && a.dest_dir != b.dest_dir,
            a.replace != b.replace,
            a.quality != b.quality,
            a.pdf_dpi != b.pdf_dpi,
            a.compress != b.compress,
            a.ocr_lang != b.ocr_lang,
            a.ocr_max != b.ocr_max,
            a.update_check != b.update_check,
            hw.gpu.is_some() && a.gpu != b.gpu,
            hw.avx512 && a.avx512 != b.avx512,
        ]
        .iter()
        .filter(|d| **d)
        .count()
    }

    fn toast(&mut self, text: &str, ok: bool) {
        self.toast = Some((text.to_string(), ok, Instant::now()));
    }
}

/// Le scelte della pagina copiate sulle impostazioni del file (le altre restano com'erano).
fn merge(page: &Settings, base: &mut Settings) {
    let hw = crate::accel::hardware();
    base.quality = page.quality;
    base.notify = page.notify;
    base.update_check = page.update_check;
    base.wheel = page.wheel;
    base.key_shift = page.key_shift;
    base.key_ctrl = page.key_ctrl;
    base.key_alt = page.key_alt;
    base.dialogs = page.dialogs;
    base.reveal = page.reveal;
    base.progress = page.progress;
    base.simple = page.simple;
    base.ui_theme = page.ui_theme.clone();
    // Dove il PC non ha l'accelerazione l'interruttore è bloccato: resta la scelta di prima.
    if hw.gpu.is_some() {
        base.gpu = page.gpu;
    }
    if hw.avx512 {
        base.avx512 = page.avx512;
    }
    base.dest = page.dest;
    base.dest_dir = page.dest_dir.clone();
    base.replace = page.replace;
    base.pdf_dpi = page.pdf_dpi;
    base.compress = page.compress.min(2);
    base.ocr_lang = page.ocr_lang.clone();
    base.language = page.language.clone();
    base.ocr_max = page.ocr_max;
}

// ---------------------------------------------------------------------------------------------
// I comandi

impl Screen {
    /// Apre la pagina delle Impostazioni (o torna a quella chiusa con le modifiche in sospeso).
    pub fn apri_impostazioni(&mut self) {
        self.chiudi_guida();
        self.ui.menu = None;
        self.ui.edit = None;
        let keep = self.ui.imp.as_ref().is_some_and(|i| i.changes() > 0);
        if !keep {
            let fresh = Imp::new(&self.app);
            self.ui.imp = Some(Box::new(fresh));
            self.ui.scroll.insert(Scroll::Imp, 0.0);
            self.ui.scroll.insert(Scroll::ImpCrediti, 0.0);
        }
        let (theme, simple) = match self.ui.imp.as_mut() {
            Some(imp) => {
                imp.open = true;
                imp.skipped = crate::update::skipped_version();
                (imp.theme(), imp.s.simple)
            }
            None => return,
        };
        // Il tema della bozza si vede su tutta la finestra.
        if theme != self.theme || simple != self.simple {
            self.request_appearance(theme, simple);
        }
    }

    /// Apre le Impostazioni su una sezione (dalla Guida: «Apri Impostazioni › Ruota»).
    pub(super) fn apri_impostazioni_a(&mut self, i: usize) {
        self.apri_impostazioni();
        if let Some(imp) = self.ui.imp.as_mut() {
            imp.pending = Some(i.min(SEZ.len() - 1));
        }
    }

    /// La sezione chiesta dalla Guida: si raggiunge quando un fotogramma ha misurato la pagina.
    pub(super) fn imp_pending(&mut self) {
        let Some(imp) = self.ui.imp.as_ref().filter(|i| i.open) else { return };
        let Some(i) = imp.pending else { return };
        let ready = imp.tops.borrow().iter().skip(1).any(|t| *t > 0.0);
        if !ready {
            return;
        }
        if let Some(imp) = self.ui.imp.as_mut() {
            imp.pending = None;
        }
        self.imp_goto(i);
    }

    /// La pagina è aperta.
    pub fn impostazioni_aperte(&self) -> bool {
        self.ui.imp.as_ref().is_some_and(|i| i.open)
    }

    /// La finestra principale prende la richiesta del menu dell'icona (vedi `chiedi`).
    pub fn richiesta_impostazioni(&mut self) {
        if self.surface == Surface::Main && RICHIESTA.swap(false, Ordering::Relaxed) {
            self.apri_impostazioni();
        }
        if self.surface == Surface::Main {
            self.richiesta_guida();
        }
    }

    /// Chiude la pagina: la bozza resta (riaprendo si ritrova), la finestra torna al tema salvato.
    pub fn chiudi_impostazioni(&mut self) {
        let Some(imp) = self.ui.imp.as_mut() else { return };
        if !imp.open {
            return;
        }
        imp.open = false;
        imp.drop = false;
        let saved = (ThemeId::from_key(&imp.saved.ui_theme), imp.saved.simple);
        let none = imp.changes() == 0;
        if none {
            self.ui.imp = None;
        }
        self.ui.edit = None;
        if saved != (self.theme, self.simple) {
            self.request_appearance(saved.0, saved.1);
        }
    }

    pub(super) fn imp_act(&mut self, a: ImpAct, plat: &mut dyn Platform) {
        if self.ui.imp.is_none() {
            return;
        }
        if !matches!(a, ImpAct::LinguaPick(_) | ImpAct::Lingua) {
            if let Some(imp) = self.ui.imp.as_mut() {
                imp.drop = false;
            }
        }
        match a {
            ImpAct::Close => self.chiudi_impostazioni(),
            ImpAct::Save => self.imp_save(),
            ImpAct::Cancel => {
                let imp = self.ui.imp.as_mut().unwrap();
                let n = imp.changes();
                imp.s = imp.saved.clone();
                imp.auto = imp.auto0;
                if n > 0 {
                    imp.toast("Modifiche annullate", true);
                }
                let back = (imp.theme(), imp.s.simple);
                if back != (self.theme, self.simple) {
                    self.request_appearance(back.0, back.1);
                }
            }
            ImpAct::Nav(i) => self.imp_goto(i as usize),
            ImpAct::Toggle(k) => self.ui.imp.as_mut().unwrap().flip(k),
            ImpAct::Lingua => {
                let imp = self.ui.imp.as_mut().unwrap();
                imp.drop = !imp.drop;
            }
            ImpAct::LinguaPick(i) => {
                let imp = self.ui.imp.as_mut().unwrap();
                if let Some(k) = crate::i18n::setting_keys().get(i as usize) {
                    imp.s.language = k.to_string();
                }
                imp.drop = false;
            }
            ImpAct::DropClose => {}
            ImpAct::Simple(on) => {
                self.ui.imp.as_mut().unwrap().s.simple = on;
                let theme = self.theme;
                self.request_appearance(theme, on);
            }
            ImpAct::Theme(t) => {
                self.ui.imp.as_mut().unwrap().s.ui_theme = t.key().to_string();
                let simple = self.simple;
                self.request_appearance(t, simple);
            }
            ImpAct::Dest(d) => {
                let imp = self.ui.imp.as_mut().unwrap();
                imp.s.dest = match d {
                    0 => Dest::Same,
                    1 => Dest::Sub,
                    _ => Dest::Fixed,
                };
                // «Sempre in questa cartella» senza cartella: si sceglie subito.
                if imp.s.dest == Dest::Fixed && imp.s.dest_dir.trim().is_empty() {
                    self.imp_act(ImpAct::Browse, plat);
                }
            }
            ImpAct::Browse => {
                if let Some(dir) = plat.pick_folder("Cartella dove salvare le copie") {
                    let imp = self.ui.imp.as_mut().unwrap();
                    imp.s.dest_dir = dir.display().to_string();
                    imp.s.dest = Dest::Fixed;
                }
            }
            ImpAct::Exists(replace) => self.ui.imp.as_mut().unwrap().s.replace = replace,
            ImpAct::Quality => {}
            ImpAct::Dpi(i) => self.ui.imp.as_mut().unwrap().s.pdf_dpi = DPI[(i as usize).min(3)],
            ImpAct::Compress(i) => self.ui.imp.as_mut().unwrap().s.compress = i.min(2),
            ImpAct::OcrLang(i) => self.ui.imp.as_mut().unwrap().s.ocr_lang = OCR_LANGS[(i as usize).min(2)].to_string(),
            ImpAct::MaxPages(i) => self.ui.imp.as_mut().unwrap().s.ocr_max = MAX_PAGES[(i as usize).min(3)],
            ImpAct::Log => {
                let dir = crate::config_dir();
                let _ = std::fs::create_dir_all(&dir);
                match hooks() {
                    Some(h) => (h.open)(&dir.display().to_string()),
                    None => plat.open_path(&dir),
                }
            }
            ImpAct::CheckNow => {
                let imp = self.ui.imp.as_mut().unwrap();
                let slot = imp.check.clone();
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Controllo::InCorso;
                let wake = self.app.wake.clone();
                std::thread::spawn(move || {
                    let found = match crate::update::check() {
                        Ok(Some(r)) => Controllo::Nuova(r.version),
                        Ok(None) => Controllo::Ultima,
                        Err(e) => {
                            crate::append_log(&format!("aggiornamenti: {e}"));
                            Controllo::Errore
                        }
                    };
                    *slot.lock().unwrap_or_else(|e| e.into_inner()) = found;
                    wake();
                });
            }
            ImpAct::Update => {
                if let Some(h) = hooks() {
                    (h.check_updates)();
                }
            }
            ImpAct::Unskip => {
                crate::update::unskip();
                let imp = self.ui.imp.as_mut().unwrap();
                imp.skipped = None;
                imp.toast("La riproporrò al prossimo controllo", true);
            }
            ImpAct::CopyInfo => {
                plat.copy_text(&crate::sysinfo::report());
                self.ui.imp.as_mut().unwrap().copied = true;
            }
            ImpAct::FullLicenses => {
                let target = crate::credits::full_file().map(|p| p.display().to_string()).unwrap_or_else(|| "https://github.com/realfulvio/cedro".to_string());
                if let Some(h) = hooks() {
                    (h.open)(&target);
                }
            }
            ImpAct::Credit(i) => {
                let url = crate::credits::visible().into_iter().flat_map(|g| g.1).nth(i as usize).map(|c| c.url);
                if let (Some(url), Some(h)) = (url.filter(|u| !u.is_empty()), hooks()) {
                    (h.open)(url);
                }
            }
            ImpAct::ClearQuery => {
                self.ui.imp.as_mut().unwrap().query.clear();
                self.ui.scroll.insert(Scroll::Imp, 0.0);
                self.ui.edit = Some(Field::ImpCerca);
                self.ui.caret = 0;
            }
            ImpAct::ClearCredits => {
                self.ui.imp.as_mut().unwrap().credits_q.clear();
                self.ui.scroll.insert(Scroll::ImpCrediti, 0.0);
            }
            ImpAct::Anchor(_) => {}
        }
    }

    /// Scorre fino alla sezione `i`, più a lungo se è lontana.
    fn imp_goto(&mut self, i: usize) {
        let Some(imp) = self.ui.imp.as_ref() else { return };
        let to = imp.tops.borrow().get(i).copied().unwrap_or(0.0);
        let max = self.imp_max();
        let to = (to - 4.0).clamp(0.0, max);
        let from = self.ui.scroll(Scroll::Imp);
        let ms = (260.0 + (to - from).abs() * 0.18).min(620.0) as u64;
        imp.glide_ms.set(ms);
        self.ui.scroll.insert(Scroll::Imp, to);
    }

    fn imp_max(&self) -> f32 {
        self.imp_scrolls().map(|s| s.2).unwrap_or(0.0)
    }

    fn imp_save(&mut self) {
        let theme_now = (self.theme, self.simple);
        let imp = self.ui.imp.as_mut().unwrap();
        if imp.changes() == 0 {
            imp.toast("Niente da salvare", true);
            return;
        }
        if imp.s.dest == Dest::Fixed && imp.s.dest_dir.trim().is_empty() {
            imp.toast("Scegli la cartella di destinazione con «Sfoglia…».", false);
            self.imp_goto(SALVATAGGIO);
            return;
        }
        let mut base = crate::read_settings();
        merge(&imp.s, &mut base);
        if let Err(e) = crate::write_settings(&base) {
            crate::append_log(&format!("impostazioni non salvate: {e}"));
            imp.toast(&format!("Impostazioni non salvate: {e}"), false);
            return;
        }
        if let Some(h) = hooks() {
            (h.saved)(&base);
            if imp.auto != imp.auto0 {
                match (h.set_autostart)(imp.auto) {
                    Ok(()) => imp.auto0 = imp.auto,
                    Err(e) => {
                        crate::append_log(&format!("avvio automatico: {e}"));
                        imp.auto = imp.auto0;
                        imp.toast(&format!("Avvio automatico non cambiato: {e}"), false);
                    }
                }
            }
        }
        imp.saved = base.clone();
        imp.s = base;
        if imp.toast.as_ref().is_none_or(|t| t.1 || t.2.elapsed().as_millis() > 100) {
            imp.toast("Impostazioni salvate", true);
        }
        let want = (imp.theme(), imp.s.simple);
        if want != theme_now {
            self.request_appearance(want.0, want.1);
        }
    }

    fn imp_scrolls(&self) -> Option<(R, Scroll, f32)> {
        self.scrolls_of(Scroll::Imp)
    }

    /// Il cursore della qualità trascinato: `frac` da 0 a 1.
    pub(super) fn imp_slide(&mut self, frac: f32) {
        if let Some(imp) = self.ui.imp.as_mut() {
            imp.s.quality = (40.0 + frac.clamp(0.0, 1.0) * 55.0).round() as u8;
        }
    }

    /// La rotella sulla pagina: scorre morbida (la pagina va verso il punto nuovo).
    pub(super) fn imp_wheel(&mut self, which: Scroll, dy: f32, max: f32) -> bool {
        if which != Scroll::Imp {
            return false;
        }
        if let Some(imp) = self.ui.imp.as_ref() {
            imp.glide_ms.set(170);
        }
        let v = (self.ui.scroll(Scroll::Imp) + dy).clamp(0.0, max);
        self.ui.scroll.insert(Scroll::Imp, v);
        true
    }

    /// Esc nella pagina: chiude la tendina, poi la ricerca, poi la pagina.
    pub(super) fn imp_escape(&mut self) -> bool {
        let Some(imp) = self.ui.imp.as_mut().filter(|i| i.open) else { return false };
        if std::mem::take(&mut imp.drop) {
            return true;
        }
        if !imp.query.is_empty() {
            imp.query.clear();
            self.ui.scroll.insert(Scroll::Imp, 0.0);
            return true;
        }
        if !imp.credits_q.is_empty() {
            imp.credits_q.clear();
            self.ui.scroll.insert(Scroll::ImpCrediti, 0.0);
            return true;
        }
        self.chiudi_impostazioni();
        true
    }
}

// ---------------------------------------------------------------------------------------------
// I colori

#[derive(Clone, Copy)]
pub(super) struct Col {
    pub stage: Rgb,
    pub e1: Rgb,
    pub txt: Rgb,
    pub dim: Rgb,
    pub faint: Rgb,
    pub acc: Rgb,
}

pub(super) const WHITE: Rgb = (255, 255, 255);
pub(super) const BLACK: Rgb = (0, 0, 0);
pub(super) const GOLD: Rgb = hex(0xF2B631);
const GREEN: Rgb = hex(0x3DCB8A);
const MINT: Rgb = hex(0x7EE2B3);
const CORAL: Rgb = hex(0xFF8A80);

pub(super) fn colori(theme: ThemeId) -> Col {
    let t: &Tint = theme.tint();
    if theme.pulito() {
        return Col { stage: mix(t.frame, WHITE, 0.45), e1: WHITE, txt: t.ink, dim: t.muted, faint: mix(t.muted, WHITE, 0.18), acc: t.brand };
    }
    let stage = t.stage;
    let e1 = mix(stage, WHITE, 0.12);
    let (acc, dim, faint) = match theme {
        ThemeId::CedroNotte => (hex(0x8FB4F5), hex(0x9FB0C4), hex(0x73849A)),
        ThemeId::CedroBosco => (hex(0x6FD3A6), hex(0x9DBBAE), hex(0x708B7F)),
        _ => (hex(0xB08CF5), hex(0xA99DBB), hex(0x7F7492)),
    };
    Col { stage, e1, txt: hex(0xEEE8F6), dim, faint, acc }
}

/// Più giù del fondo (incavi) e più su (rilievi): sul chiaro un'ombra d'inchiostro leggera, sullo scuro nero e bianco.
pub(super) fn giu(c: Rgb, k: f32) -> Rgb {
    if pulito() {
        mix(c, velo(), k * 0.16)
    } else {
        mix(c, BLACK, k)
    }
}

pub(super) fn su(c: Rgb, k: f32) -> Rgb {
    if pulito() {
        c
    } else {
        mix(c, WHITE, k)
    }
}

/// Il filo scuro che stacca i rilievi, e la sua forza.
pub(super) fn filo() -> Rgb {
    se(BLACK, velo())
}

pub(super) fn fa(a: f32) -> f32 {
    if pulito() {
        a * 0.3
    } else {
        a
    }
}

// ---------------------------------------------------------------------------------------------
// Il disegno

const HEAD: f32 = 70.0;
const FOOT: f32 = 66.0;
const NAV: f32 = 232.0;
const NAV_ROW: f32 = 46.0;
const PANE_PAD: f32 = 26.0;
const CRED_H: f32 = 260.0;

/// Disegna la pagina. Nei temi Cedro sta al posto dell'attività, a destra della barra; negli altri
/// prende tutta la finestra sotto una barra del titolo.
pub fn draw(f: &mut Frame, app: &App, imp: &Imp) {
    let area = if f.theme.is_cedro() {
        super::views::cedro_frame(f, app);
        super::views::cedro_area(f)
    } else {
        own_frame(f);
        (12.0, 60.0, f.w - 24.0, f.h - 72.0)
    };
    page(f, imp, area);
}

/// La cornice dei temi che non sono Cedro: la barra con il nome e i pulsanti della finestra.
pub(super) fn own_frame(f: &mut Frame) {
    let t = if pulito() { f.theme.tint() } else { ThemeId::Cedro.tint() };
    f.p.clear(t.frame);
    f.p.rrect_vgrad(0.0, 0.0, f.w, (f.h * 0.55).round(), 0.0, t.frame_hi, t.frame);
    f.caption((0.0, 0.0, f.w, 60.0));
    f.p.symbol(22.0, 16.0, 28.0);
    f.p.text("Cedro", 58.0, 14.0, 140.0, 32.0, 21.0, BOLD, t.ink, Align::Left);
    f.window_controls(f.w, 0.0, 48.0, t.ink, t.frame_hi);
}

/// L'incavo rotondo con l'icona colorata (le sezioni, la testata).
#[allow(clippy::too_many_arguments)]
pub(super) fn socket(f: &mut Frame, cx: f32, cy: f32, r: f32, icon: &str, isz: f32, c: Rgb, cb: Rgb, on: bool, col: &Col) {
    let p = &mut f.p;
    if pulito() {
        p.shadow(cx - r, cy - r, 2.0 * r, 2.0 * r, r, 5.0, 0.35, 2.0);
        let (hi, lo) = if on { (cb, c) } else { (mix(cb, WHITE, 0.78), mix(cb, WHITE, 0.62)) };
        p.rrect_vgrad(cx - r, cy - r, 2.0 * r, 2.0 * r, r, hi, lo);
        p.rrect_line(cx - r, cy - r, 2.0 * r, 2.0 * r, r, if on { WHITE } else { mix(c, WHITE, 0.45) }, 1.0, if on { 0.35 } else { 0.7 }, None);
        let s = if on { WHITE } else { c };
        p.icon_vgrad(icon, cx - isz / 2.0, cy - isz / 2.0, isz, s, s, 2.0);
        return;
    }
    if on {
        p.glow(cx, cy, r + 14.0, cb, 0.32);
    }
    // Il filo chiaro sotto l'incavo e l'incavo, più chiaro in alto (la luce viene da sopra).
    p.disc_a(cx, cy + 1.0, r, WHITE, 0.09);
    let dark = giu(col.stage, 0.35);
    let k = if on { 0.45 } else { 0.22 };
    p.rrect_vgrad(cx - r, cy - r, 2.0 * r, 2.0 * r, r, mix(dark, c, k), mix(dark, c, k * 0.25));
    // L'ombra dentro, in alto.
    p.rrect_line(cx - r, cy - r, 2.0 * r, 2.0 * r, r, filo(), 2.2, fa(0.55), None);
    p.rrect_line(cx - r + 1.0, cy - r + 2.0, 2.0 * r - 2.0, 2.0 * r - 3.0, r - 1.0, filo(), 1.5, fa(0.25), None);
    if on {
        p.circle(cx, cy, r + 1.2, None, Some((mix(cb, col.stage, 0.15), 1.5)));
    }
    let stroke = if on { WHITE } else { mix(cb, WHITE, 0.22) };
    p.glow(cx, cy, isz * 0.7, cb, if on { 0.38 } else { 0.22 });
    p.icon_vgrad(icon, cx - isz / 2.0, cy - isz / 2.0, isz, mix(stroke, WHITE, 0.35), stroke, 2.0);
}

/// Il fondo infossato dei campi e delle scelte (più scuro, ombra dentro in alto, filo chiaro sotto).
pub(super) fn sunken(f: &mut Frame, r: R, rad: f32, col: &Col) {
    f.p.rrect_a(r.0, r.1 + 1.0, r.2, r.3, rad, WHITE, 0.07);
    f.p.rrect_vgrad(r.0, r.1, r.2, r.3, rad, giu(col.e1, 0.34), giu(col.e1, 0.16));
    f.p.rrect_line(r.0, r.1, r.2, r.3, rad, filo(), 1.2, fa(0.45), None);
}

/// Un pulsante in rilievo (chiaro su scuro); `go` è quello pieno del colore della tinta.
#[allow(clippy::too_many_arguments)]
pub(super) fn relief(f: &mut Frame, r: R, label: &str, icon: Option<&str>, act: Act, en: bool, go: Option<Rgb>, col: &Col) {
    let t = f.hover_t(&act, en);
    let press = f.press_t(&act, en);
    let r = Frame::pressed_rect(r, press);
    if let Some(a) = go {
        f.p.shadow(r.0, r.1, r.2, r.3, 10.0, 10.0, 0.45 + 0.15 * t, 6.0);
        f.p.glow(r.0 + r.2 / 2.0, r.1 + r.3, r.2 * 0.5, a, 0.18 + 0.12 * t);
        let (alto, basso) = if pulito() { (0.2, 0.1) } else { (0.5, 0.18) };
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 10.0, mix(mix(a, WHITE, alto), WHITE, 0.08 * t), mix(a, BLACK, basso - 0.08 * t));
        f.p.rrect_line(r.0, r.1, r.2, r.3, 10.0, mix(a, BLACK, if pulito() { 0.12 } else { 0.5 }), 1.0, 1.0, None);
        f.p.fill_a(r.0 + 8.0, r.1 + 1.0, r.2 - 16.0, 1.0, WHITE, if pulito() { 0.35 } else { 0.6 });
    } else {
        let a = if en { 1.0 } else { 0.45 };
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 10.0, su(col.e1, (0.12 + 0.1 * t) * a), su(col.e1, (0.03 + 0.05 * t) * a));
        f.p.rrect_line(r.0, r.1, r.2, r.3, 10.0, filo(), 1.0, fa(0.35), None);
        f.p.fill_a(r.0 + 8.0, r.1 + 1.0, r.2 - 16.0, 1.0, WHITE, 0.14 * a);
    }
    let ink = if go.is_some() { se(hex(0x1A1228), WHITE) } else if en { col.txt } else { mix(col.txt, col.e1, 0.55) };
    let size = 14.0;
    let isz = 17.0;
    let tw = f.measure(label, size, BOLD);
    let total = tw + if icon.is_some() { isz + 8.0 } else { 0.0 };
    let mut x = r.0 + (r.2 - total) / 2.0;
    if let Some(d) = icon {
        f.p.icon(d, x, r.1 + (r.3 - isz) / 2.0, isz, ink);
        x += isz + 8.0;
    }
    f.p.text(label, x, r.1, tw + 2.0, r.3, size, BOLD, ink, Align::Left);
    f.focus_ring(r, 10.0, &act);
}

pub(super) fn btn_w(f: &Frame, label: &str, icon: bool) -> f32 {
    (f.measure(label, 14.0, BOLD) + 32.0 + if icon { 25.0 } else { 0.0 }).ceil()
}

/// Il campo di testo infossato con la lente (la ricerca in alto e quella dei componenti).
pub(super) fn find_field(f: &mut Frame, r: R, field: Field, text: &str, placeholder: &str, clear: Act, col: &Col) {
    let editing = f.ui.edit == Some(field);
    sunken(f, r, 10.0, col);
    if editing {
        f.p.rrect_line(r.0 - 1.0, r.1 - 1.0, r.2 + 2.0, r.3 + 2.0, 11.0, col.acc, 2.0, 0.7, None);
    }
    f.p.icon(I_FIND, r.0 + 12.0, r.1 + (r.3 - 18.0) / 2.0, 18.0, col.dim);
    let tx = r.0 + 40.0;
    let room = r.2 - 40.0 - if text.is_empty() { 12.0 } else { 38.0 };
    let size = 14.5;
    f.p.push_clip(tx, r.1, room, r.3);
    if text.is_empty() && !editing {
        f.p.text(placeholder, tx, r.1, room, r.3, size, SANS, col.faint, Align::Left);
    } else {
        if editing && f.ui.sel_all && !text.is_empty() {
            let tw = f.measure(&crate::i18n::lit(text), size, SANS).min(room);
            f.p.rrect_a(tx - 2.0, r.1 + r.3 * 0.2, tw + 4.0, r.3 * 0.6, 3.0, col.acc, 0.35);
        }
        let caret: String = text.chars().take(f.ui.caret.min(text.chars().count())).collect();
        let cx = f.measure(&crate::i18n::lit(&caret), size, SANS);
        let shift = if editing && cx > room - 4.0 { cx - room + 4.0 } else { 0.0 };
        let shown = crate::i18n::lit(text);
        let (asc, desc) = f.p.fonts().extents(super::gfx::text_size(size) * f.p.scale, SANS);
        let base = r.1 + (r.3 - (asc + desc) / f.p.scale) / 2.0 + asc / f.p.scale;
        f.p.text_at(&shown, tx - shift, base, size, SANS, col.txt);
        if editing && f.lampeggio() {
            f.p.rrect_a(tx - shift + cx, r.1 + r.3 * 0.24, 1.5, r.3 * 0.52, 0.0, col.txt, 1.0);
        }
    }
    f.p.pop_clip();
    f.hit_kind(r, Act::Edit(field), HitKind::Text);
    if !text.is_empty() {
        let b = (r.0 + r.2 - 32.0, r.1 + (r.3 - 22.0) / 2.0, 22.0, 22.0);
        let h = f.hover_t(&clear, true);
        f.p.disc_a(b.0 + 11.0, b.1 + 11.0, 11.0, WHITE, 0.10 + 0.08 * h);
        f.p.icon(ic::CLOSE, b.0 + 5.0, b.1 + 5.0, 12.0, col.txt);
        f.hit(b, clear);
    }
}

fn page(f: &mut Frame, imp: &Imp, area: R) {
    // Aperta dalla Guida su una sezione: un altro fotogramma, per arrivarci appena la pagina è misurata.
    if imp.pending.is_some() {
        f.animating = true;
    }
    let col = colori(f.theme);
    let (x, y, w, h) = area;
    // Il fondo della pagina: scuro come la zona del file, appena più chiaro in alto.
    f.p.shadow(x, y, w, h, 14.0, 18.0, 0.5, 12.0);
    f.p.rrect_vgrad(x, y, w, h, 14.0, mix(col.e1, se(hex(0x4A3D5C), WHITE), 0.22), col.stage);
    f.p.glow(x + w * 0.6, y, w * 0.55, mix(col.e1, se(hex(0x4A3D5C), WHITE), 0.4), 0.35);
    f.p.rrect_line(x, y, w, h, 14.0, WHITE, 1.0, 0.09, None);
    let body = (x, y + HEAD, w, h - HEAD - FOOT);
    f.p.push_clip(x, y, w, h);
    pane(f, imp, (body.0 + NAV, body.1, body.2 - NAV, body.3), &col);
    nav(f, imp, (body.0, body.1, NAV, body.3), &col);
    head(f, imp, (x, y, w, HEAD), &col);
    foot(f, imp, (x, y + h - FOOT, w, FOOT), &col);
    if imp.drop {
        lingua_menu(f, imp, &col);
    }
    toast(f, imp, (x, y, w, h));
    f.p.pop_clip();
}

fn head(f: &mut Frame, imp: &Imp, r: R, col: &Col) {
    f.p.push_clip(r.0, r.1, r.2, r.3);
    f.p.rrect_vgrad(r.0, r.1, r.2, r.3 + 14.0, 14.0, su(col.e1, 0.10), giu(col.e1, 0.02));
    f.p.pop_clip();
    f.p.fill_a(r.0 + 14.0, r.1 + 1.0, r.2 - 28.0, 1.0, WHITE, 0.12);
    f.p.fill_a(r.0, r.1 + r.3 - 1.0, r.2, 1.0, filo(), fa(0.5));
    f.p.fill_a(r.0, r.1 + r.3, r.2, 6.0, filo(), fa(0.12));
    let cy = r.1 + r.3 / 2.0;
    socket(f, r.0 + 40.0, cy, 21.0, I_GEAR, 22.0, col.acc, col.acc, false, col);
    f.p.text("Impostazioni", r.0 + 74.0, cy - 22.0, 300.0, 26.0, 20.0, BOLD, col.txt, Align::Left);
    let sub = format!("Cedro {} · {}", crate::update::CURRENT, crate::i18n::tr("valgono per tutte le attività"));
    f.p.text(&crate::i18n::lit(&sub), r.0 + 74.0, cy + 2.0, 380.0, 20.0, 13.0, SANS, col.dim, Align::Left);
    let close = Act::Imp(ImpAct::Close);
    let cb = (r.0 + r.2 - 16.0 - 38.0, cy - 19.0, 38.0, 38.0);
    let fw = 320.0f32.min(r.2 - 520.0).max(180.0);
    let fr = (cb.0 - 12.0 - fw, cy - 19.0, fw, 38.0);
    find_field(f, fr, Field::ImpCerca, &imp.query, "Cerca un'impostazione", Act::Imp(ImpAct::ClearQuery), col);
    let t = f.hover_t(&close, true);
    f.p.rrect_vgrad(cb.0, cb.1, cb.2, cb.3, 10.0, su(col.e1, 0.10 + 0.08 * t), su(col.e1, 0.03 + 0.03 * t));
    f.p.rrect_line(cb.0, cb.1, cb.2, cb.3, 10.0, filo(), 1.0, fa(0.3), None);
    f.p.icon(ic::CLOSE, cb.0 + 11.0, cb.1 + 11.0, 16.0, mix(col.dim, se(WHITE, col.txt), t));
    f.focus_ring(cb, 10.0, &close);
    f.hit(cb, close);
}

fn nav(f: &mut Frame, imp: &Imp, r: R, col: &Col) {
    // Un velo chiaro in alto che svanisce in 160 px (trasparente: sotto resta il fondo della pagina).
    for k in 0..16 {
        let h = 10.0f32.min(r.3 - k as f32 * 10.0);
        if h > 0.0 {
            f.p.fill_a(r.0, r.1 + k as f32 * 10.0, r.2, h, WHITE, 0.05 * (1.0 - k as f32 / 16.0));
        }
    }
    f.p.fill_a(r.0 + r.2 - 1.0, r.1, 1.0, r.3, filo(), fa(0.4));
    f.p.fill_a(r.0 + r.2 - 2.0, r.1, 1.0, r.3, WHITE, 0.04);
    let active = imp.active.get();
    let top = r.1 + 12.0;
    let q = norm(&imp.query);
    // La fascia della sezione in vista: scivola da una voce all'altra.
    let py = f.tween(&Act::Imp(ImpAct::Anchor(0)), Slot::Glide, top + active as f32 * NAV_ROW, 380, ease_out);
    let s = sezione(active);
    let pr = (r.0 + 10.0, py, r.2 - 20.0, NAV_ROW - 2.0);
    f.p.shadow(pr.0, pr.1, pr.2, pr.3, 11.0, 9.0, 0.4, 6.0);
    f.p.glow(pr.0 + 30.0, pr.1 + pr.3 / 2.0, 60.0, s.cb, 0.12);
    f.p.rrect_vgrad(pr.0, pr.1, pr.2, pr.3, 11.0, mix(col.stage, s.cb, 0.38), mix(col.stage, s.cb, 0.16));
    f.p.rrect_line(pr.0, pr.1, pr.2, pr.3, 11.0, s.cb, 1.0, 0.5, None);
    f.p.fill_a(pr.0 + 10.0, pr.1 + 1.0, pr.2 - 20.0, 1.0, WHITE, 0.22);
    for i in 0..SEZ.len() {
        let s = sezione(i);
        let act = Act::Imp(ImpAct::Nav(i as u8));
        let b = (r.0 + 10.0, top + i as f32 * NAV_ROW, r.2 - 20.0, NAV_ROW - 2.0);
        let on = i == active;
        let hot = f.hover_t(&act, true);
        let off = !q.is_empty() && !section_matches(i, &q);
        let lift = f.tween(&act, Slot::Icon, hot, 300, back_out);
        socket(f, b.0 + 24.0, b.1 + b.3 / 2.0 - lift * 1.5, 16.0 + lift * 0.8, s.icon, 20.0, s.c, s.cb, on, col);
        let c = if on { se(WHITE, col.txt) } else { mix(col.dim, col.txt, hot) };
        let c = if off { mix(c, col.stage, 0.62) } else { c };
        f.p.text(s.nome, b.0 + 50.0, b.1, b.2 - 56.0, b.3, 15.0, if on { BOLD } else { SEMI }, c, Align::Left);
        f.focus_ring(b, 11.0, &act);
        f.hit(b, act);
    }
}

fn foot(f: &mut Frame, imp: &Imp, r: R, col: &Col) {
    f.p.fill_a(r.0, r.1, r.2, 1.0, filo(), fa(0.5));
    f.p.fill_a(r.0, r.1 + 1.0, r.2, 1.0, WHITE, 0.05);
    f.p.push_clip(r.0, r.1 + 1.0, r.2, r.3);
    f.p.rrect_vgrad(r.0, r.1 - 14.0, r.2, r.3 + 14.0, 14.0, giu(col.e1, 0.1), giu(col.stage, 0.1));
    f.p.pop_clip();
    let cy = r.1 + r.3 / 2.0;
    let pw = f.measure("Powered by ", 13.0, SANS);
    f.p.text("Powered by ", r.0 + 18.0, cy - 10.0, pw + 2.0, 20.0, 13.0, SANS, col.faint, Align::Left);
    f.p.text(&crate::i18n::lit("real>hcok_"), r.0 + 18.0 + pw, cy - 10.0, 120.0, 20.0, 13.0, BOLD, col.dim, Align::Left);
    let save = Act::Imp(ImpAct::Save);
    let cancel = Act::Imp(ImpAct::Cancel);
    let sw = btn_w(f, "Salva", false).max(110.0);
    let cw = btn_w(f, "Annulla", false).max(84.0);
    let sb = (r.0 + r.2 - 16.0 - sw, cy - 21.0, sw, 42.0);
    let cbx = (sb.0 - 10.0 - cw, cy - 18.0, cw, 36.0);
    relief(f, sb, "Salva", None, save.clone(), true, Some(col.acc), col);
    f.hit(sb, save);
    relief(f, cbx, "Annulla", None, cancel.clone(), true, None, col);
    f.hit(cbx, cancel);
    let n = imp.changes();
    let shown = f.tween(&Act::Imp(ImpAct::Anchor(1)), Slot::Open, (n > 0) as u8 as f32, 260, ease_out);
    if shown > 0.01 {
        // Mentre la scritta sfuma (n è già 0) non deve leggersi «0 modifiche».
        let text = if n <= 1 { "1 modifica da salvare".to_string() } else { format!("{n} modifiche da salvare") };
        let text = crate::i18n::tr(&text).into_owned();
        let tw = f.measure(&text, 13.5, BOLD);
        let tx = cbx.0 - 16.0 - tw + 8.0 * (1.0 - shown);
        let c = mix(col.stage, se(hex(0xFFD98A), hex(0x8A5C00)), shown);
        f.p.glow(tx - 12.0, cy, 9.0, GOLD, 0.5 * shown);
        f.p.circle(tx - 12.0, cy, 4.0, Some(mix(col.stage, GOLD, shown)), None);
        f.p.text(&crate::i18n::lit(&text), tx, cy - 10.0, tw + 2.0, 20.0, 13.5, BOLD, c, Align::Left);
    }
}

fn toast(f: &mut Frame, imp: &Imp, r: R) {
    let Some((text, ok, at)) = imp.toast.as_ref() else { return };
    let ms = at.elapsed().as_millis() as f32;
    if ms > 2300.0 {
        return;
    }
    f.animating = true;
    let a = (ms / 220.0).min(1.0).min(((2300.0 - ms) / 300.0).max(0.0));
    let size = 14.0;
    let tw = f.measure(text, size, BOLD);
    let w = tw + 54.0;
    let x = r.0 + (r.2 - w) / 2.0;
    let y = r.1 + r.3 - FOOT - 56.0 + 10.0 * (1.0 - ease_out(a));
    let (top, bottom, ink) = if *ok { (hex(0xC9F5DF), hex(0x5BD69C), hex(0x0F2A1D)) } else { (hex(0xFFD0C4), hex(0xFF8A70), hex(0x3A120A)) };
    f.p.shadow(x, y, w, 40.0, 12.0, 14.0, 0.5 * a, 8.0);
    let bg = |c: Rgb| mix(mix(hex(0x101010), c, 1.0), c, a);
    f.p.rrect_vgrad(x, y, w, 40.0, 12.0, bg(top), bg(bottom));
    let ink = mix(bottom, ink, a);
    f.p.icon(if *ok { I_CHECK } else { ic::WARNING }, x + 14.0, y + 11.0, 18.0, ink);
    f.p.text(text, x + 40.0, y, tw + 4.0, 40.0, size, BOLD, ink, Align::Left);
}

fn lingua_menu(f: &mut Frame, imp: &Imp, col: &Col) {
    let Some(anchor) = f.hits.iter().rev().find(|h| h.act == Act::Imp(ImpAct::Lingua)).map(|h| h.r) else { return };
    f.hit((0.0, 0.0, f.w, f.h), Act::Imp(ImpAct::DropClose));
    let keys = crate::i18n::setting_keys();
    let names: Vec<String> = std::iter::once(crate::i18n::tr("Automatica").into_owned()).chain(crate::i18n::setting_names().into_iter().map(String::from)).collect();
    let row = 34.0;
    let w = anchor.2.max(200.0);
    let h = names.len() as f32 * row + 10.0;
    let x = anchor.0 + anchor.2 - w;
    let below = anchor.1 + anchor.3 + 6.0;
    let y = if below + h > f.h - 10.0 { anchor.1 - 6.0 - h } else { below };
    let a = f.tween(&Act::Imp(ImpAct::Anchor(2)), Slot::Menu, 1.0, 1, ease_out);
    let _ = a;
    f.p.shadow(x, y, w, h, 12.0, 18.0, 0.6, 12.0);
    f.p.rrect_vgrad(x, y, w, h, 12.0, su(col.e1, 0.16), col.e1);
    f.p.rrect_line(x, y, w, h, 12.0, filo(), 1.0, fa(0.5), None);
    f.p.fill_a(x + 10.0, y + 1.0, w - 20.0, 1.0, WHITE, 0.16);
    let sez = &SEZ[0];
    for (i, name) in names.iter().enumerate() {
        let act = Act::Imp(ImpAct::LinguaPick(i as u8));
        let b = (x + 5.0, y + 5.0 + i as f32 * row, w - 10.0, row);
        let on = keys.get(i).is_some_and(|k| *k == imp.s.language);
        let t = f.hover_t(&act, true);
        if on {
            f.p.rrect_a(b.0, b.1, b.2, b.3, 8.0, sez.cb, 0.30);
        }
        if t > 0.01 {
            f.p.rrect_a(b.0, b.1, b.2, b.3, 8.0, velo(), va(0.08 * t));
        }
        if on {
            f.p.icon(I_CHECK, b.0 + 8.0, b.1 + 10.0, 14.0, sez.cb);
        }
        f.p.text(&crate::i18n::lit(name), b.0 + 30.0, b.1, b.2 - 36.0, b.3, 14.0, if on { BOLD } else { SANS }, col.txt, Align::Left);
        f.hit(b, act);
    }
}

// ---------------------------------------------------------------------------------------------
// La pagina che scorre

/// Il testo per la ricerca: minuscolo, nella lingua dell'interfaccia.
fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

fn has(text: &str, q: &str) -> bool {
    q.is_empty() || crate::i18n::tr(text).to_lowercase().contains(q)
}

fn section_matches(i: usize, q: &str) -> bool {
    has(SEZ[i].nome, q) || rows_of(i).iter().any(|r| r.matches(q))
}

/// Una riga di una sezione: icona, titolo, descrizione e il controllo a destra.
struct Riga {
    icon: &'static str,
    title: String,
    desc: String,
    ctl: Ctl,
    /// Parole in più per la ricerca (i nomi delle lingue, le scelte).
    extra: &'static str,
    /// L'etichetta sotto la descrizione: testo e se è verde.
    tag: Option<(String, bool)>,
}

impl Riga {
    fn matches(&self, q: &str) -> bool {
        q.is_empty() || has(&self.title, q) || has(&self.desc, q) || self.extra.to_lowercase().contains(q)
    }
}

enum Ctl {
    Toggle(Chiave, bool),
    Button(&'static str, Option<&'static str>, ImpAct, bool),
    Drop(String),
    Seg(Vec<(&'static str, &'static str)>, usize, fn(u8) -> ImpAct),
    Slider,
    #[cfg_attr(not(windows), allow(dead_code))]
    Status(&'static str, bool),
    Check,
    Dest,
}

fn t(k: Chiave) -> Ctl {
    let en = match k {
        Chiave::Dialogs => !cfg!(target_os = "linux"),
        Chiave::Gpu => crate::accel::hardware().gpu.is_some(),
        Chiave::Avx => crate::accel::hardware().avx512,
        _ => true,
    };
    Ctl::Toggle(k, en)
}

fn riga(icon: &'static str, title: &str, desc: &str, ctl: Ctl) -> Riga {
    Riga { icon, title: title.to_string(), desc: desc.to_string(), ctl, extra: "", tag: None }
}

/// I gruppi di righe di una sezione (quelle fatte di righe), con il loro titolino.
fn groups_of(i: usize, imp: Option<&Imp>) -> Vec<(Option<&'static str>, Vec<Riga>)> {
    match i {
        0 => {
            let log = if cfg!(windows) {
                if crate::portable::is_portable() {
                    "Il file log.txt e config.txt stanno nella cartella Dati, accanto a cedro.exe."
                } else {
                    "Il file log.txt e config.txt stanno in %APPDATA%\\Cedro."
                }
            } else {
                "Il file log.txt e config.txt stanno nella cartella di Cedro."
            };
            let lang = imp.map(|m| lang_name(&m.s.language)).unwrap_or_default();
            vec![
                (
                    None,
                    vec![
                        riga(I_POWER, os("Avvia Cedro con Windows", "Avvia Cedro con il computer"), os("La stessa voce del menu dell'icona e dell'installatore.", "La stessa voce del menu dell'icona."), t(Chiave::Auto)),
                        riga(I_BELL, "Avviso a fine conversione", os("Il fumetto vicino all'orologio con il nome del file creato.", "Una notifica con il nome del file creato."), t(Chiave::Notify)),
                        riga(I_EYE, "Mostra il file nuovo", os("A lavoro finito apre la cartella in Esplora file e seleziona la copia.", "A lavoro finito apre la cartella e seleziona la copia."), t(Chiave::Reveal)),
                        riga(I_BAR, os("Barra di avanzamento", "Avanzamento mentre converte"), os("Una linea sottile in basso a destra mentre converte, verde a lavoro finito.", "Una linea sottile nel pannello e, su KDE, tra le notifiche."), t(Chiave::Progress)),
                    ],
                ),
                (
                    None,
                    vec![
                        riga(I_LOG, "Registro attività", log, Ctl::Button("Apri cartella", Some(I_FOLDER), ImpAct::Log, true)),
                        Riga { extra: "automatica italiano english español deutsch français português", ..riga(I_GLOBE, "Lingua dell'interfaccia", os("Automatica segue la lingua di Windows. Vale subito dopo «Salva».", "Automatica segue la lingua del sistema. Vale subito dopo «Salva»."), Ctl::Drop(lang)) },
                    ],
                ),
            ]
        }
        2 => vec![
            (None, vec![riga(I_RUOTA, "Usa la ruota", os("Tasto più clic destro su un file apre la ruota. Spenta, i file si convertono dalla finestra Conversioni.", "Dal menu del file si apre la ruota. Spenta, «Apri in Cedro» porta i file nella finestra Conversioni."), t(Chiave::Wheel))]),
            (
                Some("Tasti"),
                vec![
                    riga(I_SHIFT, "Shift apre le conversioni", "Tieni premuto Shift e fai clic destro sul file.", t(Chiave::Shift)),
                    riga(I_CTRL, "Ctrl apre gli strumenti", "Comprimi, ruota, OCR e le altre fette di Ctrl.", t(Chiave::Ctrl)),
                    riga(I_ALT, "Alt apre le azioni", "Duplica, percorso e ZIP. Spegnilo se Alt dà fastidio ad altri programmi.", t(Chiave::Alt)),
                ],
            ),
            (
                None,
                vec![riga(
                    I_DLG,
                    "Apri nelle finestre Apri/Salva",
                    os("Usa la ruota anche scegliendo un file in un programma.", "Non disponibile su Wayland: il desktop non lascia a Cedro intervenire nelle finestre degli altri programmi. Usa il menu del file."),
                    t(Chiave::Dialogs),
                )],
            ),
        ],
        3 => {
            let exists = imp.map(|m| m.s.replace as usize).unwrap_or(0);
            vec![(
                None,
                vec![
                    Riga { extra: "stessa cartella sottocartella sempre sfoglia", ..riga(I_SALVA, "Dove mettere la copia", "L'originale resta sempre dov'è.", Ctl::Dest) },
                    riga(I_EXISTS, "Se il file esiste già", "Aggiungi un numero: foto-2.jpg. Sostituisci riscrive il file.", Ctl::Seg(vec![("Aggiungi un numero", ""), ("Sostituisci", "")], exists, |i| ImpAct::Exists(i == 1))),
                ],
            )]
        }
        4 => {
            let dpi = imp.map(|m| DPI.iter().position(|d| *d == m.s.pdf_dpi).unwrap_or(1)).unwrap_or(1);
            let comp = imp.map(|m| m.s.compress.min(2) as usize).unwrap_or(1);
            vec![(
                None,
                vec![
                    riga(I_IMG, "Qualità JPEG e WebP", "Anche per MP3 e PDF in JPG. Più alta, file più grandi.", Ctl::Slider),
                    riga(I_DPI, "PDF in JPG: risoluzione", "Più dpi, immagini più nitide e più grandi.", Ctl::Seg(vec![("100 dpi", "leggero"), ("144 dpi", "normale"), ("200 dpi", ""), ("300 dpi", "stampa")], dpi, ImpAct::Dpi)),
                    riga(I_COMP, "Comprimi immagine", "Quanto riduce la fetta «Comprimi».", Ctl::Seg(vec![("Poco", ""), ("Medio", ""), ("Molto", "")], comp, ImpAct::Compress)),
                ],
            )]
        }
        5 => {
            let lang = imp.map(|m| OCR_LANGS.iter().position(|l| *l == m.s.ocr_lang).unwrap_or(0)).unwrap_or(0);
            let max = imp.map(|m| MAX_PAGES.iter().position(|v| *v == m.s.ocr_max).unwrap_or(1)).unwrap_or(1);
            let mut rows = vec![riga(
                I_LANG,
                "Lingua del testo",
                os("Automatica usa l'italiano di Windows. Se la lingua manca, quella dell'utente.", "Automatica sceglie da sola tra italiano e inglese."),
                Ctl::Seg(vec![("Automatica", ""), ("Italiano", ""), ("Inglese", "")], lang, ImpAct::OcrLang),
            )];
            #[cfg(windows)]
            {
                let ok = crate::windows_italian_installed();
                rows.push(riga(I_GLOBE, "Italiano per l'OCR di Windows", "Senza, le lettere accentate escono peggio.", Ctl::Status(if ok { "Installato" } else { "Non installato" }, ok)));
            }
            rows.push(riga(I_PAGES, "Pagine al massimo per PDF", "Oltre il limite l'OCR salta le pagine e lo dice.", Ctl::Seg(vec![("50", ""), ("100", ""), ("300", ""), ("Tutte", "")], max, ImpAct::MaxPages)));
            vec![(None, rows)]
        }
        6 => {
            let skipped = imp.and_then(|m| m.skipped.clone());
            let skipped_text = match &skipped {
                Some(v) => format!("Hai detto no alla {v}: all'avvio non la propone più."),
                None => "Nessuna versione rifiutata.".to_string(),
            };
            vec![(
                None,
                vec![
                    riga(I_TAG, "Versione installata", &format!("Cedro {}", crate::update::CURRENT), Ctl::Check),
                    riga(I_AUTO, "Cerca gli aggiornamenti da solo", "All'avvio e poi ogni 24 ore, in silenzio se non c'è niente.", t(Chiave::Update)),
                    riga(I_SKIP, "Versione saltata", &skipped_text, Ctl::Button("Proponila di nuovo", None, ImpAct::Unskip, skipped.is_some())),
                ],
            )]
        }
        7 => {
            let hw = crate::accel::hardware();
            let gpu_tag = match &hw.gpu {
                Some(found) => (format!("Trovata: {found}"), true),
                None => ("Non disponibile su questo PC".to_string(), false),
            };
            let avx_tag = if hw.avx512 { (format!("Trovato: {}", crate::accel::BOOST_FOUND), true) } else { (format!("Il processore non ha {}", crate::accel::BOOST_NAME), false) };
            vec![(
                Some("Accelerazioni"),
                vec![
                    Riga { tag: Some(gpu_tag), ..riga(I_BOLT, "Accelerazione GPU", "Video in MP4 con la scheda video o la grafica integrata. Se la scheda rifiuta un video, Cedro lo rifà col processore.", t(Chiave::Gpu)) },
                    Riga { tag: Some(avx_tag), ..riga(I_CPU, &format!("Accelerazione {}", crate::accel::BOOST_NAME), "Calcoli più veloci per OCR e trascrizione dell'audio.", t(Chiave::Avx)) },
                ],
            )]
        }
        _ => Vec::new(),
    }
}

fn rows_of(i: usize) -> Vec<Riga> {
    let mut v: Vec<Riga> = groups_of(i, None).into_iter().flat_map(|g| g.1).collect();
    // Le sezioni fatte d'altro: le parole che vi si cercano.
    let extra: &[(&str, &str)] = match i {
        1 => &[("Vista", "Semplice Completa"), ("Tema", "Cedro Melanzana Notte Bosco Carta Labs colori")],
        7 => &[("Questo PC", "Processore Memoria Scheda video Sistema"), ("Istruzioni del processore", "SSE AVX"), ("Copia informazioni", "segnalazione")],
        8 => &[("Codice aperto usato da Cedro", "licenze componenti versione MIT")],
        _ => &[],
    };
    for (title, words) in extra {
        v.push(Riga { title: title.to_string(), desc: words.to_string(), ctl: Ctl::Check, icon: "", extra: "", tag: None });
    }
    v
}

fn lang_name(key: &str) -> String {
    let keys = crate::i18n::setting_keys();
    let i = keys.iter().position(|k| *k == key).unwrap_or(0);
    if i == 0 {
        crate::i18n::tr("Automatica").into_owned()
    } else {
        crate::i18n::setting_names().get(i - 1).map(|s| crate::i18n::lit(s)).unwrap_or_default()
    }
}

/// Disegna dentro la zona che scorre: i clic valgono solo nella parte che si vede.
struct Pane<'f, 'a, 'i> {
    f: &'f mut Frame<'a>,
    imp: &'i Imp,
    col: Col,
    clip: R,
    q: String,
    sez: usize,
}

impl Pane<'_, '_, '_> {
    fn hit(&mut self, r: R, act: Act) {
        self.hit_kind(r, act, HitKind::Button);
    }

    fn hit_kind(&mut self, r: R, act: Act, kind: HitKind) {
        let c = self.clip;
        let x0 = r.0.max(c.0);
        let y0 = r.1.max(c.1);
        let x1 = (r.0 + r.2).min(c.0 + c.2);
        let y1 = (r.1 + r.3).min(c.1 + c.3);
        if x1 > x0 && y1 > y0 {
            self.f.hit_kind((x0, y0, x1 - x0, y1 - y0), act, kind);
        }
    }

    fn shows(&self, y: f32, h: f32) -> bool {
        y + h >= self.clip.1 - 30.0 && y <= self.clip.1 + self.clip.3 + 30.0
    }

    fn s(&self) -> &'static Sez {
        sezione(self.sez)
    }

    /// Il titolino maiuscolo sopra un gruppo.
    fn cap(&mut self, text: &str, x: f32, y: f32, w: f32) -> f32 {
        if self.shows(y, 24.0) {
            let up = crate::i18n::tr(text).to_uppercase();
            self.f.p.text(&crate::i18n::lit(&up), x + 4.0, y + 6.0, w, 18.0, 11.5, BOLD, self.col.faint, Align::Left);
        }
        26.0
    }

    /// Il riquadro in rilievo di un gruppo.
    fn group_bg(&mut self, r: R) {
        if !self.shows(r.1, r.3) {
            return;
        }
        let col = self.col;
        let p = &mut self.f.p;
        p.shadow(r.0, r.1, r.2, r.3, 14.0, 12.0, 0.5, 9.0);
        p.rrect_vgrad(r.0, r.1, r.2, r.3, 14.0, su(col.e1, 0.09), giu(col.e1, 0.07));
        p.rrect_line(r.0, r.1, r.2, r.3, 14.0, filo(), 1.0, fa(0.45), None);
        p.fill_a(r.0 + 12.0, r.1 + 1.0, r.2 - 24.0, 1.0, WHITE, 0.11);
    }

    fn ctl_w(&self, ctl: &Ctl) -> f32 {
        let f = &*self.f;
        match ctl {
            Ctl::Toggle(..) => 48.0,
            Ctl::Button(label, icon, ..) => btn_w(f, label, icon.is_some()),
            Ctl::Drop(_) => 200.0,
            Ctl::Seg(items, ..) => seg_w(f, items),
            Ctl::Slider => 372.0,
            Ctl::Status(text, _) => f.measure(text, 13.5, BOLD) + 40.0,
            Ctl::Check => 360.0,
            Ctl::Dest => 0.0,
        }
    }

    /// L'altezza di una riga e le righe di testo del titolo e della descrizione.
    fn row_layout(&mut self, r: &Riga, w: f32) -> (f32, f32, Vec<String>, Vec<String>) {
        let cw = self.ctl_w(&r.ctl);
        let tw = (w - 16.0 - 30.0 - 14.0 - if cw > 0.0 { cw + 14.0 } else { 0.0 } - 16.0).max(120.0);
        let title = self.f.p.wrap_lines(&r.title, 15.0, BOLD, tw, 2);
        let desc = self.f.p.wrap_lines(&r.desc, 13.2, SANS, tw, 4);
        let mut h = 13.0 + title.len() as f32 * 20.0 + 1.0 + desc.len() as f32 * 18.5 + 13.0;
        if r.tag.is_some() {
            h += 28.0;
        }
        if matches!(r.ctl, Ctl::Dest) {
            let fixed = self.f.tween(&Act::Imp(ImpAct::Anchor(10)), Slot::Open, (self.imp.s.dest == Dest::Fixed) as u8 as f32, 350, ease_out);
            h += 10.0 + dest_card_h(self.f, (w - 60.0 - 16.0 - 20.0) / 3.0) + 58.0 * fixed;
        }
        (h.max(64.0), tw, title, desc)
    }

    /// Un gruppo di righe; restituisce l'altezza (0 se la ricerca non ne lascia nessuna).
    fn group(&mut self, x: f32, y: f32, w: f32, cap: Option<&str>, rows: &[Riga], all: bool) -> f32 {
        let shown: Vec<&Riga> = rows.iter().filter(|r| all || r.matches(&self.q)).collect();
        if shown.is_empty() {
            return 0.0;
        }
        let mut cy = y;
        if let Some(c) = cap {
            cy += self.cap(c, x, cy, w);
        }
        let layouts: Vec<_> = shown.iter().map(|r| self.row_layout(r, w)).collect();
        let total: f32 = layouts.iter().map(|l| l.0).sum();
        self.group_bg((x, cy, w, total));
        for (k, (r, l)) in shown.iter().zip(layouts).enumerate() {
            if k > 0 && self.shows(cy, 2.0) {
                self.f.p.fill_a(x + 60.0, cy, w - 76.0, 1.0, filo(), fa(0.38));
                self.f.p.fill_a(x + 60.0, cy + 1.0, w - 76.0, 1.0, WHITE, 0.05);
            }
            let lh = l.0;
            self.row(r, x, cy, w, l);
            cy += lh;
        }
        cy - y + 12.0
    }

    fn row(&mut self, r: &Riga, x: f32, y: f32, w: f32, l: (f32, f32, Vec<String>, Vec<String>)) {
        let (h, tw, title, desc) = l;
        if !self.shows(y, h) {
            return;
        }
        let col = self.col;
        let s = self.s();
        let row_act = match &r.ctl {
            Ctl::Toggle(k, true) => Some(Act::Imp(ImpAct::Toggle(*k))),
            _ => None,
        };
        if let Some(a) = &row_act {
            let t = self.f.hover_t(a, true);
            if t > 0.01 {
                self.f.p.rrect_a(x + 1.0, y + 1.0, w - 2.0, h - 2.0, 13.0, WHITE, 0.04 * t);
            }
        }
        let text_top = y + 13.0;
        let icon_y = if matches!(r.ctl, Ctl::Dest) { text_top + 2.0 } else { y + (h - 18.0).min(h * 0.5 + 9.0) / 2.0 };
        let icon_y = if r.tag.is_some() || matches!(r.ctl, Ctl::Dest) { text_top + 2.0 } else { icon_y };
        if !r.icon.is_empty() {
            self.f.p.icon(r.icon, x + 16.0 + 6.0, icon_y, 18.0, se(mix(s.cb, WHITE, 0.3), s.c));
        }
        let tx = x + 16.0 + 30.0 + 14.0;
        let mut ty = text_top;
        for line in &title {
            self.mark(line, tx, ty, 15.0, BOLD);
            self.f.p.text(line, tx, ty, tw + 4.0, 20.0, 15.0, BOLD, col.txt, Align::Left);
            ty += 20.0;
        }
        ty += 1.0;
        for line in &desc {
            self.f.p.text(line, tx, ty, tw + 4.0, 18.5, 13.2, SANS, col.dim, Align::Left);
            ty += 18.5;
        }
        if let Some((tag, ok)) = &r.tag {
            let size = 12.5;
            let tw2 = self.f.measure(tag, size, BOLD) + 18.0;
            let tr = (tx, ty + 6.0, tw2.min(w - (tx - x) - 80.0), 21.0);
            let c = if *ok { GREEN } else { WHITE };
            self.f.p.rrect_a(tr.0, tr.1, tr.2, tr.3, 8.0, c, if *ok { 0.13 } else { 0.06 });
            self.f.p.rrect_line(tr.0, tr.1, tr.2, tr.3, 8.0, c, 1.0, if *ok { 0.3 } else { 0.12 }, None);
            self.f.p.text(tag, tr.0 + 9.0, tr.1, tr.2 - 14.0, tr.3, size, BOLD, if *ok { MINT } else { col.dim }, Align::Left);
        }
        let cw = self.ctl_w(&r.ctl);
        let right = x + w - 16.0;
        let cy = if r.tag.is_some() { y + h / 2.0 } else { y + h / 2.0 };
        match &r.ctl {
            Ctl::Toggle(k, en) => {
                let on = self.imp.on(*k);
                let act = Act::Imp(ImpAct::Toggle(*k));
                toggle(self.f, right - 48.0, cy - 14.0, on, &act, *en, s);
                if *en {
                    self.hit((x, y, w, h), act);
                }
            }
            Ctl::Button(label, icon, a, en) => {
                let b = (right - cw, cy - 18.0, cw, 36.0);
                let act = Act::Imp(*a);
                relief(self.f, b, label, *icon, act.clone(), *en, None, &col);
                if *en {
                    self.hit(b, act);
                }
            }
            Ctl::Drop(label) => {
                let b = (right - cw, cy - 18.0, cw, 36.0);
                let act = Act::Imp(ImpAct::Lingua);
                sunken(self.f, b, 10.0, &col);
                let open = self.imp.drop;
                let turn = self.f.tween(&act, Slot::Open, open as u8 as f32, 250, ease_out);
                let t = self.f.hover_t(&act, true);
                if t > 0.01 {
                    self.f.p.rrect_a(b.0, b.1, b.2, b.3, 10.0, velo(), va(0.05 * t));
                }
                self.f.p.text(&crate::i18n::lit(label), b.0 + 13.0, b.1, b.2 - 46.0, b.3, 14.0, SEMI, col.txt, Align::Left);
                self.f.p.icon_turned(I_DOWN, b.0 + b.2 - 28.0, b.1 + 10.0, 16.0, col.dim, 180.0 * turn);
                self.f.focus_ring(b, 10.0, &act);
                self.hit(b, act);
            }
            Ctl::Seg(items, sel, mk) => {
                let b = (right - cw, cy - 19.0, cw, 38.0);
                self.seg(b, items, *sel, *mk);
            }
            Ctl::Slider => self.slider(right - cw, cy, cw),
            Ctl::Status(text, ok) => {
                let sw = cw - 10.0;
                let b = (right - sw, cy - 15.0, sw, 30.0);
                let (c, ink) = if *ok { (GREEN, se(MINT, hex(0x14845B))) } else { (hex(0xFF8A3D), se(hex(0xFFB38A), hex(0xA84400))) };
                self.f.p.rrect_a(b.0, b.1, b.2, b.3, 15.0, c, 0.14);
                self.f.p.rrect_line(b.0, b.1, b.2, b.3, 15.0, c, 1.0, 0.35, None);
                self.f.p.glow(b.0 + 15.0, cy, 8.0, ink, 0.5);
                self.f.p.circle(b.0 + 15.0, cy, 3.5, Some(ink), None);
                self.f.p.text(text, b.0 + 26.0, b.1, b.2 - 30.0, b.3, 13.5, BOLD, ink, Align::Left);
            }
            Ctl::Check => self.check_now(right, cy),
            Ctl::Dest => {
                let top = ty + 8.0;
                self.dest(tx, top, x + w - 16.0 - tx);
            }
        }
    }

    /// Lo sfondo dorato sotto le lettere cercate.
    fn mark(&mut self, line: &str, x: f32, y: f32, size: f32, weight: Weight) {
        if self.q.is_empty() {
            return;
        }
        let shown = crate::i18n::tr(line).into_owned();
        let low = shown.to_lowercase();
        if low.len() != shown.len() {
            return;
        }
        if let Some(at) = low.find(&self.q) {
            let before = &shown[..at];
            let hit = &shown[at..at + self.q.len()];
            let x0 = x + self.f.measure(&crate::i18n::lit(before), size, weight);
            let w = self.f.measure(&crate::i18n::lit(hit), size, weight);
            self.f.p.rrect_a(x0 - 1.0, y + 1.0, w + 2.0, 19.0, 3.0, GOLD, 0.45);
        }
    }

    /// Le scelte affiancate: la parte scelta è una piastrella del colore della sezione che scivola.
    fn seg(&mut self, b: R, items: &[(&str, &str)], sel: usize, mk: fn(u8) -> ImpAct) {
        let col = self.col;
        let s = self.s();
        sunken(self.f, b, 11.0, &col);
        let ws: Vec<f32> = items.iter().map(|(l, sub)| seg_item_w(self.f, l, sub)).collect();
        let mut xs = Vec::new();
        let mut x = b.0 + 3.0;
        for w in &ws {
            xs.push(x);
            x += w;
        }
        let key = Act::Imp(mk(200));
        let sel = sel.min(items.len().saturating_sub(1));
        let kx = self.f.tween(&key, Slot::Glide, xs[sel], 340, ease_out);
        let kw = self.f.tween(&key, Slot::Open, ws[sel], 340, ease_out);
        let k = (kx, b.1 + 3.0, kw, b.3 - 6.0);
        self.f.p.shadow(k.0, k.1, k.2, k.3, 8.0, 8.0, 0.45, 4.0);
        self.f.p.glow(k.0 + k.2 / 2.0, k.1 + k.3, k.2 * 0.5, s.cb, fa(0.18));
        self.f.p.rrect_vgrad(k.0, k.1, k.2, k.3, 8.0, mix(s.cb, s.c, 0.2), mix(s.c, BLACK, 0.18));
        self.f.p.fill_a(k.0 + 6.0, k.1 + 1.0, k.2 - 12.0, 1.0, WHITE, 0.45);
        for (i, (label, sub)) in items.iter().enumerate() {
            let r = (xs[i], b.1 + 3.0, ws[i], b.3 - 6.0);
            let act = Act::Imp(mk(i as u8));
            let on = i == sel;
            let hot = self.f.hover_t(&act, !on);
            let c = if on { WHITE } else { mix(col.dim, col.txt, hot) };
            if sub.is_empty() {
                self.f.p.text(label, r.0, r.1, r.2, r.3, 13.6, SEMI, c, Align::Center);
            } else {
                self.f.p.text(label, r.0, r.1 + 1.0, r.2, 18.0, 13.6, SEMI, c, Align::Center);
                self.f.p.text(sub, r.0, r.1 + 16.0, r.2, 14.0, 11.0, SANS, mix(c, col.e1, 0.2), Align::Center);
            }
            self.f.focus_ring(r, 8.0, &act);
            if !on {
                self.hit(r, act);
            }
        }
    }

    /// Il cursore della qualità: la parola che dice com'è, la barra sfumata, il numero.
    fn slider(&mut self, x: f32, cy: f32, w: f32) {
        let col = self.col;
        let s = self.s();
        let q = self.imp.s.quality.clamp(40, 95);
        let hint = match q {
            0..=59 => "più leggero",
            60..=79 => "equilibrato",
            80..=89 => "consigliato",
            _ => "massima",
        };
        self.f.p.text(hint, x, cy - 10.0, 76.0, 20.0, 12.0, SANS, col.faint, Align::Left);
        let tr = (x + 82.0, cy - 4.0, 230.0, 8.0);
        let frac = (q as f32 - 40.0) / 55.0;
        let shown = self.f.tween(&Act::Imp(ImpAct::Anchor(11)), Slot::Glide, frac, 90, ease_out);
        self.f.p.rrect_a(tr.0, tr.1 + 1.0, tr.2, tr.3, 4.0, WHITE, 0.07);
        self.f.p.rrect(tr.0, tr.1, tr.2, tr.3, 4.0, Some(giu(col.e1, 0.4)), None);
        if shown > 0.0 {
            self.f.p.rrect_vgrad(tr.0, tr.1, (tr.2 * shown).max(8.0), tr.3, 4.0, mix(s.cb, WHITE, 0.15), s.c);
        }
        let kx = tr.0 + tr.2 * shown;
        let act = Act::Imp(ImpAct::Quality);
        let hot = self.f.hover_t(&act, true).max(self.f.ui.drag.as_ref().is_some_and(|d| d.0 == act) as u8 as f32);
        self.f.p.glow(kx, cy, 18.0 + 4.0 * hot, s.cb, 0.25 + 0.2 * hot);
        self.f.p.circle(kx, cy + 2.0, 12.0, Some(giu(col.stage, 0.4)), None);
        self.f.p.circle(kx, cy, 12.5, Some(mix(s.cb, col.e1, 0.4)), None);
        self.f.p.rrect_vgrad(kx - 10.0, cy - 10.0, 20.0, 20.0, 10.0, WHITE, hex(0xD9D2E4));
        let vb = (x + w - 48.0, cy - 15.0, 48.0, 30.0);
        self.f.p.rrect_a(vb.0, vb.1, vb.2, vb.3, 8.0, s.c, 0.3);
        self.f.p.rrect_line(vb.0, vb.1, vb.2, vb.3, 8.0, s.cb, 1.0, 0.35, None);
        self.f.p.text(&q.to_string(), vb.0, vb.1, vb.2, vb.3, 15.0, BOLD, col.txt, Align::Center);
        self.f.focus_ring(tr, 4.0, &act);
        self.hit_kind((tr.0 - 10.0, cy - 16.0, tr.2 + 20.0, 32.0), act, HitKind::Slider);
    }

    /// «Controlla ora» e, accanto, com'è andata.
    fn check_now(&mut self, right: f32, cy: f32) {
        let col = self.col;
        let state = self.imp.check.lock().map(|c| c.clone()).unwrap_or(Controllo::Fermo);
        // Mentre scarica e installa: il pulsante resta fermo e accanto si vede a che punto è.
        let scarico = crate::update::avanzamento();
        let state = if scarico.is_some() { Controllo::InCorso } else { state };
        let (label, act) = match &state {
            Controllo::Nuova(_) if hooks().is_some() => ("Aggiorna", ImpAct::Update),
            _ => ("Controlla ora", ImpAct::CheckNow),
        };
        let bw = btn_w(self.f, label, true);
        let b = (right - bw, cy - 18.0, bw, 36.0);
        let busy = state == Controllo::InCorso;
        let a = Act::Imp(act);
        relief(self.f, b, label, Some(I_AUTO), a.clone(), !busy, if matches!(state, Controllo::Nuova(_)) { Some(se(SEZ[6].cb, SEZ[6].c)) } else { None }, &col);
        if !busy {
            self.hit(b, a);
        }
        let (text, c): (String, Rgb) = match &state {
            Controllo::Fermo => return,
            Controllo::InCorso => (scarico.unwrap_or_else(|| "Controllo…".into()), col.dim),
            Controllo::Ultima => (format!("Hai già l'ultima versione ({}).", crate::update::CURRENT), MINT),
            Controllo::Nuova(v) => (format!("C'è la versione {v}"), se(hex(0xFFD98A), hex(0x8A5C00))),
            Controllo::Errore => ("Non riesco a controllare adesso".into(), CORAL),
        };
        let text = crate::i18n::tr(&text).into_owned();
        let tw = self.f.measure(&text, 13.0, SEMI).min(260.0);
        let tx = b.0 - 14.0 - tw;
        if busy {
            self.f.spinner(tx - 14.0, cy, 7.0, SEZ[6].cb);
        }
        self.f.p.text(&crate::i18n::lit(&text), tx, cy - 10.0, tw + 2.0, 20.0, 13.0, SEMI, c, Align::Left);
    }

    /// Le tre schede di «Dove mettere la copia» e, sotto, la cartella fissa.
    fn dest(&mut self, x: f32, y: f32, w: f32) {
        let col = self.col;
        let s = self.s();
        let gap = 10.0;
        let cw = (w - 2.0 * gap) / 3.0;
        let ch = dest_card_h(self.f, cw);
        let sel = match self.imp.s.dest {
            Dest::Same => 0,
            Dest::Sub => 1,
            Dest::Fixed => 2,
        };
        let cards = [
            ("Nella stessa cartella del file", "foto.heic → foto.jpg, una accanto all'altra"),
            ("In una sottocartella «Cedro»", os("Le copie in Cedro\\ dentro la cartella del file", "Le copie in Cedro/ dentro la cartella del file")),
            ("Sempre in questa cartella", "Tutte le copie nello stesso posto"),
        ];
        for (i, (title, note)) in cards.iter().enumerate() {
            let act = Act::Imp(ImpAct::Dest(i as u8));
            let on = i == sel;
            let hot = self.f.hover_t(&act, !on);
            let lift = self.f.tween(&act, Slot::Icon, hot, 300, back_out);
            let r = (x + i as f32 * (cw + gap), y - 2.0 * lift, cw, ch);
            if on {
                self.f.p.shadow(r.0, r.1, r.2, r.3, 12.0, 10.0, 0.4, 8.0);
                self.f.p.glow(r.0 + r.2 / 2.0, r.1 + r.3, r.2 * 0.45, s.cb, fa(0.18));
                self.f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 12.0, mix(col.e1, s.cb, 0.30), mix(col.e1, s.c, 0.12));
                self.f.p.rrect_line(r.0, r.1, r.2, r.3, 12.0, s.cb, 1.5, 0.7, None);
                self.f.p.fill_a(r.0 + 10.0, r.1 + 1.0, r.2 - 20.0, 1.0, WHITE, 0.25);
            } else {
                sunken(self.f, r, 12.0, &col);
            }
            let pic = (r.0 + 12.0, r.1 + 12.0, r.2 - 24.0, 58.0);
            self.f.p.rrect_a(pic.0, pic.1, pic.2, pic.3, 8.0, WHITE, 0.04);
            dest_pic(self.f, i, pic, s);
            // Il pallino della scelta.
            let (rx, ry) = (r.0 + r.2 - 19.0, r.1 + 19.0);
            if on {
                self.f.p.glow(rx, ry, 12.0, s.cb, 0.5);
                self.f.p.circle(rx, ry, 9.0, Some(s.cb), None);
                self.f.p.circle(rx, ry, 4.0, Some(WHITE), None);
            } else {
                self.f.p.circle(rx, ry, 8.0, None, Some((su(col.e1, 0.3), 2.0)));
            }
            let lines = self.f.p.wrap_lines(title, 14.0, BOLD, r.2 - 24.0, 2);
            let mut ty = pic.1 + pic.3 + 8.0;
            for l in &lines {
                self.f.p.text(l, r.0 + 12.0, ty, r.2 - 24.0, 19.0, 14.0, BOLD, col.txt, Align::Left);
                ty += 19.0;
            }
            self.f.p.text_wrap(note, r.0 + 12.0, ty + 2.0, r.2 - 24.0, 12.5, SANS, col.dim, 17.0, 2);
            self.f.focus_ring(r, 12.0, &act);
            self.hit(r, act);
        }
        // La cartella fissa: si apre sotto le schede quando è scelta.
        let open = self.f.tween(&Act::Imp(ImpAct::Anchor(10)), Slot::Open, (sel == 2) as u8 as f32, 350, ease_out);
        if open > 0.02 {
            let r = (x, y + ch + 10.0, w, 46.0);
            self.f.p.push_clip(r.0 - 4.0, r.1 - 2.0, r.2 + 8.0, (r.3 + 4.0) * open);
            sunken(self.f, r, 10.0, &col);
            self.f.p.icon(I_FOLDER, r.0 + 12.0, r.1 + 13.0, 20.0, s.cb);
            let bw = btn_w(self.f, "Sfoglia…", false);
            let path = if self.imp.s.dest_dir.trim().is_empty() { crate::i18n::tr("Nessuna cartella scelta").into_owned() } else { self.imp.s.dest_dir.clone() };
            let room = r.2 - 44.0 - bw - 20.0;
            let shown = ellipsize_start(self.f, &path, 13.5, room);
            self.f.p.text(&crate::i18n::lit(&shown), r.0 + 42.0, r.1, room, r.3, 13.5, SEMI, col.txt, Align::Left);
            let b = (r.0 + r.2 - bw - 6.0, r.1 + 5.0, bw, 36.0);
            let act = Act::Imp(ImpAct::Browse);
            relief(self.f, b, "Sfoglia…", None, act.clone(), true, None, &col);
            self.f.p.pop_clip();
            if open > 0.9 {
                self.hit(b, act);
            }
        }
    }
}

/// Toglie l'inizio di un percorso troppo lungo: «…\Documenti\Convertiti».
fn ellipsize_start(f: &Frame, s: &str, size: f32, w: f32) -> String {
    if f.measure(s, size, SEMI) <= w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    for k in 1..chars.len() {
        let t: String = std::iter::once('…').chain(chars[k..].iter().copied()).collect();
        if f.measure(&t, size, SEMI) <= w {
            return t;
        }
    }
    "…".into()
}

fn dest_card_h(f: &Frame, cw: f32) -> f32 {
    let titles = ["Nella stessa cartella del file", "In una sottocartella «Cedro»", "Sempre in questa cartella"];
    let lines = titles.iter().map(|t| f.p.wrap_lines(t, 14.0, BOLD, cw - 24.0, 2).len()).max().unwrap_or(1) as f32;
    12.0 + 58.0 + 8.0 + lines * 19.0 + 2.0 + 2.0 * 17.0 + 12.0
}

/// I disegnini delle schede di «Dove mettere la copia».
fn dest_pic(f: &mut Frame, i: usize, r: R, s: &Sez) {
    let (cx, cy) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    let light = MINT;
    match i {
        0 => {
            f.p.icon(I_FOLDER, cx - 46.0, cy - 21.0, 42.0, s.cb);
            f.p.icon(I_DOC, cx + 4.0, cy - 17.0, 34.0, WHITE);
            f.p.icon(I_DOC, cx + 12.0, cy - 17.0, 34.0, light);
        }
        1 => {
            f.p.icon(I_FOLDER, cx - 46.0, cy - 21.0, 42.0, s.cb);
            f.p.icon(I_FOLDER, cx + 6.0, cy - 15.0, 30.0, light);
        }
        _ => f.p.icon(I_ARROW, cx - 20.0, cy - 20.0, 40.0, light),
    }
}

fn seg_item_w(f: &Frame, label: &str, sub: &str) -> f32 {
    (f.measure(label, 13.6, SEMI).max(f.measure(sub, 11.0, SANS)) + 26.0).ceil()
}

fn seg_w(f: &Frame, items: &[(&str, &str)]) -> f32 {
    items.iter().map(|(l, s)| seg_item_w(f, l, s)).sum::<f32>() + 6.0
}

/// La levetta lucida: dentro, il colore della sezione quando è accesa; il pallino scatta con la molla.
fn toggle(f: &mut Frame, x: f32, y: f32, on: bool, act: &Act, en: bool, s: &Sez) {
    let col = colori(f.theme);
    let k = f.tween(act, Slot::Glide, on as u8 as f32, 340, back_out);
    let press = f.press_t(act, en);
    let r = (x, y, 48.0, 28.0);
    f.p.rrect_a(r.0, r.1 + 1.0, r.2, r.3, 14.0, WHITE, 0.08);
    let off_top = giu(col.e1, 0.42);
    let off_bot = giu(col.e1, 0.22);
    let kk = k.clamp(0.0, 1.0);
    let top = mix(off_top, se(mix(s.cb, WHITE, 0.3), s.c), kk);
    let bot = mix(off_bot, mix(s.c, s.cb, 0.3), kk);
    let (top, bot) = if en { (top, bot) } else { (mix(top, col.e1, 0.6), mix(bot, col.e1, 0.6)) };
    if kk > 0.01 && en {
        f.p.glow(x + 24.0, y + 22.0, 26.0, s.cb, 0.22 * kk);
    }
    f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 14.0, top, bot);
    f.p.rrect_line(r.0, r.1, r.2, r.3, 14.0, filo(), 1.0, fa(0.45 - 0.15 * kk), None);
    if kk > 0.5 {
        f.p.fill_a(r.0 + 10.0, r.1 + 1.0, r.2 - 20.0, 1.0, WHITE, 0.35 * kk);
    }
    // Il pallino: premuto si allarga un poco.
    let kw = 22.0 + 4.0 * press;
    let kx = x + 3.0 + (20.0 - 4.0 * press) * k;
    f.p.shadow(kx, y + 3.0, kw, 22.0, 11.0, 4.0, 0.5, 2.0);
    let (k1, k2) = if en { (WHITE, hex(0xD9D2E4)) } else { (hex(0x8A8494), hex(0x6E6878)) };
    f.p.rrect_vgrad(kx, y + 3.0, kw, 22.0, 11.0, k1, k2);
    f.focus_ring(r, 14.0, act);
}

fn pane(f: &mut Frame, imp: &Imp, r: R, col: &Col) {
    let q = norm(&imp.query);
    let target = f.ui.scroll(Scroll::Imp);
    let off = f.tween(&Act::Imp(ImpAct::Anchor(3)), Slot::Glide, target, imp.glide_ms.get(), ease_out);
    let x = r.0 + PANE_PAD;
    let w = r.2 - 2.0 * PANE_PAD - 4.0;
    let clip = (r.0, r.1, r.2, r.3);
    f.p.push_clip(clip.0, clip.1, clip.2, clip.3);
    let mut y = r.1 + 6.0 - off;
    let mut tops = [f32::NAN; 9];
    let mut any = false;
    {
        let mut pg = Pane { f: &mut *f, imp, col: *col, clip, q: q.clone(), sez: 0 };
        for i in 0..SEZ.len() {
            let all = q.is_empty() || has(SEZ[i].nome, &q);
            if !all && !section_matches(i, &q) {
                continue;
            }
            any = true;
            pg.sez = i;
            tops[i] = y + off - r.1;
            y += section_head(&mut pg, i, x, y, w);
            y += match i {
                1 => aspetto(&mut pg, x, y, w, all),
                7 => sistema(&mut pg, x, y, w, all),
                8 => informazioni(&mut pg, x, y, w, all),
                _ => {
                    let mut h = 0.0;
                    for (cap, rows) in groups_of(i, Some(imp)) {
                        h += pg.group(x, y + h, w, cap, &rows, all);
                    }
                    h
                }
            };
        }
        if !any {
            let text = format!("{} «{}»", crate::i18n::tr("Nessuna impostazione con"), imp.query.trim());
            pg.f.p.icon(I_FIND, x + w / 2.0 - 18.0, r.1 + 80.0, 36.0, col.faint);
            pg.f.p.text(&crate::i18n::lit(&text), x, r.1 + 126.0, w, 26.0, 16.0, SEMI, col.dim, Align::Center);
        }
    }
    // Sotto l'ultima sezione resta spazio: anche l'ultima può arrivare in cima.
    let content = y + off - r.1 + r.3 * 0.55;
    let max = (content - r.3).max(0.0);
    f.p.pop_clip();
    f.scrolls.push((r, Scroll::Imp, max));
    // La barra di scorrimento sottile.
    if max > 0.0 {
        let bar = (r.3 * r.3 / content).max(36.0);
        let by = r.1 + 4.0 + (r.3 - 8.0 - bar) * (off / max).clamp(0.0, 1.0);
        f.p.rrect_a(r.0 + r.2 - 9.0, by, 5.0, bar, 2.5, velo(), if pulito() { 0.19 } else { 0.16 });
    }
    // La sezione in vista: l'ultima che comincia sopra il primo terzo della pagina.
    let mut active = imp.active.get();
    let probe = off + 60.0;
    let mut best = None;
    for (i, top) in tops.iter().enumerate() {
        if top.is_nan() {
            continue;
        }
        if best.is_none() || *top <= probe {
            best = Some(i);
        }
    }
    if off >= max - 1.0 && max > 0.0 {
        // In fondo alla pagina: l'ultima sezione che si vede.
        if let Some(last) = tops.iter().rposition(|t| !t.is_nan() && *t < off + r.3 * 0.6) {
            best = Some(last);
        }
    }
    if let Some(b) = best {
        active = b;
    }
    imp.active.set(active);
    let mut stored = imp.tops.borrow_mut();
    for (i, t) in tops.iter().enumerate() {
        stored[i] = if t.is_nan() { stored[i] } else { *t };
    }
}

/// La testata di una sezione: l'incavo grande, il nome e una riga che spiega.
fn section_head(pg: &mut Pane, i: usize, x: f32, y: f32, w: f32) -> f32 {
    let s = sezione(i);
    let h = 22.0 + 56.0 + 8.0;
    if pg.shows(y, h) {
        let col = pg.col;
        socket(pg.f, x + 28.0, y + 22.0 + 28.0, 26.0, s.icon, 30.0, s.c, s.cb, true, &col);
        pg.f.p.text(s.nome, x + 68.0, y + 22.0 + 6.0, w - 80.0, 28.0, 22.0, BOLD, col.txt, Align::Left);
        pg.f.p.text(s.sub, x + 68.0, y + 22.0 + 33.0, w - 80.0, 20.0, 13.5, SANS, col.dim, Align::Left);
    }
    h
}

/// «Aspetto»: la vista e i temi, con le anteprime vere.
fn aspetto(pg: &mut Pane, x: f32, y: f32, w: f32, all: bool) -> f32 {
    let col = pg.col;
    let s = sezione(1);
    let mut cy = y;
    let show_vista = all || has("Vista", &pg.q) || has("Semplice", &pg.q) || has("Completa", &pg.q);
    let show_tema = all || ["Tema", "Cedro", "Melanzana", "Notte", "Bosco", "Carta", "Labs", "colori"].iter().any(|k| has(k, &pg.q));
    let theme = pg.imp.theme();
    if show_vista {
        cy += pg.cap("Vista", x, cy, w);
        let gh = 132.0;
        pg.group_bg((x, cy, w, gh));
        let gap = 12.0;
        let cw = (w - 32.0 - gap) / 2.0;
        for (k, (simple, name, note)) in [(true, "Semplice", "Le scelte più usate, grandi e chiare"), (false, "Completa", "Tutte le opzioni di ogni attività in vista")].into_iter().enumerate() {
            let r = (x + 16.0 + k as f32 * (cw + gap), cy + 14.0, cw, gh - 28.0);
            let on = pg.imp.s.simple == simple;
            let act = Act::Imp(ImpAct::Simple(simple));
            if !pg.shows(r.1, r.3) {
                continue;
            }
            let lift = card(pg, r, on, &act, s);
            let r = (r.0, r.1 - lift, r.2, r.3);
            let tw = 170.0f32.min(r.2 * 0.45);
            thumb(pg, (r.0 + 10.0, r.1 + 10.0, tw, r.3 - 20.0), theme, simple);
            pg.f.p.text(name, r.0 + tw + 26.0, r.1 + r.3 / 2.0 - 26.0, r.2 - tw - 40.0, 22.0, 15.0, BOLD, col.txt, Align::Left);
            pg.f.p.text_wrap(note, r.0 + tw + 26.0, r.1 + r.3 / 2.0 - 2.0, r.2 - tw - 40.0, 13.0, SANS, col.dim, 18.0, 2);
            pg.hit(r, act);
        }
        cy += gh + 12.0;
    }
    if show_tema {
        cy += pg.cap("Tema", x, cy, w);
        let gap = 12.0;
        let n = THEMES.len();
        let cols = if w >= 820.0 { 4 } else if w >= 560.0 { 3 } else { 2 };
        let cw = (w - 32.0 - gap * (cols as f32 - 1.0)) / cols as f32;
        let th = (cw - 16.0) * 0.62;
        let ch = 8.0 + th + 8.0 + 20.0 + 2.0 + 2.0 * 17.0 + 10.0;
        let rows = n.div_ceil(cols);
        let gh = 28.0 + rows as f32 * ch + (rows as f32 - 1.0) * gap;
        pg.group_bg((x, cy, w, gh));
        for (i, t) in THEMES.into_iter().enumerate() {
            let (c, rw) = (i % cols, i / cols);
            let r = (x + 16.0 + c as f32 * (cw + gap), cy + 14.0 + rw as f32 * (ch + gap), cw, ch);
            if !pg.shows(r.1, r.3) {
                continue;
            }
            let on = theme == t;
            let act = Act::Imp(ImpAct::Theme(t));
            let lift = card(pg, r, on, &act, s);
            let r = (r.0, r.1 - lift, r.2, r.3);
            thumb(pg, (r.0 + 8.0, r.1 + 8.0, r.2 - 16.0, th), t, pg.imp.s.simple);
            let name = match t {
                ThemeId::Cedro => "Cedro",
                ThemeId::CedroLabs => "Cedro 4 Labs",
                ThemeId::CedroPulito => "Cedro · Pulito",
                ThemeId::LabsPulito => "4 Labs · Pulito",
                _ => t.name(),
            };
            let note = match t {
                ThemeId::Cedro => "Melanzana, la tinta di partenza",
                ThemeId::CedroNotte => "Lo stesso Cedro, cornice blu notte",
                ThemeId::CedroBosco => "Lo stesso Cedro, cornice verde bosco",
                ThemeId::CedroCarta => "Cornice chiara, zona del file scura",
                ThemeId::CedroPulito => "Tutto chiaro: il colore lo mettono i file",
                ThemeId::LabsPulito => "Tutto chiaro; le immagini scure restano al buio",
                _ => "Per i laboratori: casi, immagini, strumenti",
            };
            let ty = r.1 + 8.0 + th + 8.0;
            pg.f.p.text(name, r.0 + 12.0, ty, r.2 - 24.0, 20.0, 14.0, BOLD, col.txt, Align::Left);
            pg.f.p.text_wrap(note, r.0 + 12.0, ty + 22.0, r.2 - 24.0, 12.0, SANS, col.dim, 17.0, 2);
            if on {
                let (cx2, cy2) = (r.0 + r.2 - 20.0, r.1 + 20.0);
                pg.f.p.glow(cx2, cy2, 16.0, s.cb, 0.6);
                pg.f.p.rrect_vgrad(cx2 - 11.0, cy2 - 11.0, 22.0, 22.0, 11.0, mix(s.cb, WHITE, 0.4), s.c);
                pg.f.p.icon(I_CHECK, cx2 - 7.0, cy2 - 7.0, 14.0, WHITE);
            }
            pg.hit(r, act);
        }
        cy += gh + 12.0;
    }
    cy - y
}

/// La scheda di una scelta grande (vista, tema): sale un poco sotto il mouse. Restituisce di quanto.
fn card(pg: &mut Pane, r: R, on: bool, act: &Act, s: &Sez) -> f32 {
    let col = pg.col;
    let hot = pg.f.hover_t(act, !on);
    let lift = pg.f.tween(act, Slot::Icon, hot, 300, back_out) * 3.0;
    let r = (r.0, r.1 - lift, r.2, r.3);
    if on {
        pg.f.p.shadow(r.0, r.1, r.2, r.3, 13.0, 12.0, 0.45, 8.0);
        pg.f.p.glow(r.0 + r.2 / 2.0, r.1 + r.3, r.2 * 0.5, s.cb, fa(0.2));
        pg.f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 13.0, mix(col.e1, s.cb, 0.12), giu(col.e1, 0.12));
        pg.f.p.rrect_line(r.0, r.1, r.2, r.3, 13.0, s.cb, 2.0, 0.85, None);
    } else {
        sunken(pg.f, r, 13.0, &col);
        if hot > 0.01 {
            pg.f.p.rrect_a(r.0, r.1, r.2, r.3, 13.0, velo(), va(0.04 * hot));
        }
    }
    pg.f.focus_ring(r, 13.0, act);
    lift
}

/// L'anteprima vera di un tema (o «Preparo l'anteprima…» finché non è pronta).
fn thumb(pg: &mut Pane, r: R, theme: ThemeId, simple: bool) {
    let col = pg.col;
    match pg.imp.aspetto.anteprima(theme, simple) {
        Some(img) => {
            pg.f.p.rrect(r.0, r.1, r.2, r.3, 8.0, Some(BLACK), None);
            pg.f.p.image(&img, r.0, r.1, r.2, r.3, 8.0, Fit::Cover);
            pg.f.p.rrect_line(r.0, r.1, r.2, r.3, 8.0, WHITE, 1.0, 0.1, None);
        }
        None => {
            pg.f.p.rrect_a(r.0, r.1, r.2, r.3, 8.0, BLACK, if pulito() { 0.05 } else { 0.3 });
            pg.f.p.text("Preparo l'anteprima…", r.0, r.1, r.2, r.3, 12.0, SANS, col.faint, Align::Center);
            pg.f.animating = true;
        }
    }
}

/// «Sistema»: com'è fatto il PC, le istruzioni del processore, le accelerazioni, «Copia informazioni».
fn sistema(pg: &mut Pane, x: f32, y: f32, w: f32, all: bool) -> f32 {
    let col = pg.col;
    let s = &SEZ[7];
    let info = crate::sysinfo::info();
    let mut cy = y;
    if all || ["Questo PC", "Processore", "Memoria", "Scheda video", "Sistema"].iter().any(|k| has(k, &pg.q)) {
        cy += pg.cap("Questo PC", x, cy, w);
        let rows = [(I_CPU, "Processore", &info.cpu, &info.cpu_detail), (I_RAM, "Memoria", &info.ram, &String::new()), (I_GPU, "Scheda video", &info.gpu, &info.gpu_detail), (I_OS, "Sistema", &info.os, &String::new())];
        let gh = 14.0 + rows.iter().map(|r| if r.3.is_empty() { 30.0 } else { 46.0 }).sum::<f32>() + 8.0;
        pg.group_bg((x, cy, w, gh));
        let mut ry = cy + 14.0;
        for (icon, label, value, detail) in rows {
            if pg.shows(ry, 40.0) {
                pg.f.p.icon(icon, x + 18.0, ry + 2.0, 16.0, se(mix(s.cb, WHITE, 0.3), s.c));
                pg.f.p.text(label, x + 44.0, ry, 120.0, 22.0, 14.0, SANS, col.dim, Align::Left);
                pg.f.p.text(&crate::i18n::lit(value), x + 176.0, ry, w - 196.0, 22.0, 14.5, BOLD, col.txt, Align::Left);
                if !detail.is_empty() {
                    pg.f.p.text(&crate::i18n::lit(detail), x + 176.0, ry + 20.0, w - 196.0, 18.0, 12.5, SANS, col.dim, Align::Left);
                }
            }
            ry += if detail.is_empty() { 30.0 } else { 46.0 };
        }
        cy += gh + 12.0;
    }
    if all || has("Istruzioni del processore", &pg.q) || info.isa.iter().any(|i| i.0.to_lowercase().contains(&pg.q)) {
        cy += pg.cap("Istruzioni del processore", x, cy, w);
        // Le piastrine vanno a capo: prima si misurano.
        let mut lines = 1;
        let mut cx = 0.0;
        let room = w - 32.0;
        let ws: Vec<f32> = info.isa.iter().map(|(n, _)| pg.f.measure(n, 12.0, BOLD) + 20.0).collect();
        for cw in &ws {
            if cx + cw > room && cx > 0.0 {
                lines += 1;
                cx = 0.0;
            }
            cx += cw + 6.0;
        }
        let gh = 14.0 + lines as f32 * 30.0 + 10.0;
        pg.group_bg((x, cy, w, gh));
        if pg.shows(cy, gh) {
            let (mut cx, mut ry) = (0.0, cy + 14.0);
            for ((name, on), cw) in info.isa.iter().zip(ws) {
                if cx + cw > room && cx > 0.0 {
                    cx = 0.0;
                    ry += 30.0;
                }
                let r = (x + 16.0 + cx, ry, cw, 24.0);
                let hot = *on && name.contains("512");
                if hot {
                    pg.f.p.glow(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0, r.2 * 0.55, GREEN, fa(0.25));
                    pg.f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 7.0, hex(0xC9F5DF), hex(0x5BD69C));
                } else if *on {
                    pg.f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 7.0, su(col.e1, 0.13), su(col.e1, 0.04));
                } else {
                    pg.f.p.rrect_a(r.0, r.1, r.2, r.3, 7.0, BLACK, 0.25);
                }
                pg.f.p.rrect_line(r.0, r.1, r.2, r.3, 7.0, filo(), 1.0, fa(0.4), None);
                let ink = if hot { se(hex(0x1A1228), WHITE) } else if *on { se(hex(0xE9F1FF), col.txt) } else { col.faint };
                pg.f.p.text(&crate::i18n::lit(name), r.0, r.1, r.2, r.3, 12.0, BOLD, ink, Align::Center);
                cx += cw + 6.0;
            }
        }
        cy += gh + 12.0;
    }
    for (cap, rows) in groups_of(7, Some(pg.imp)) {
        cy += pg.group(x, cy, w, cap, &rows, all);
    }
    if all || has("Copia informazioni", &pg.q) || has("segnalazione", &pg.q) {
        let note = if pg.imp.copied { "Copiate: incollale in una segnalazione." } else { "Letto all'avvio di Cedro." };
        let row = Riga { tag: None, ..riga(I_COPY, "Per una segnalazione", note, Ctl::Button("Copia informazioni", Some(I_COPY), ImpAct::CopyInfo, true)) };
        cy += pg.group(x, cy, w, None, &[row], true);
    }
    cy - y
}

/// «Informazioni»: chi siamo e il codice aperto usato, con la sua ricerca.
fn informazioni(pg: &mut Pane, x: f32, y: f32, w: f32, all: bool) -> f32 {
    let col = pg.col;
    let s = &SEZ[8];
    let mut cy = y;
    let gh = 96.0;
    pg.group_bg((x, cy, w, gh));
    if pg.shows(cy, gh) {
        pg.f.p.glow(x + 46.0, cy + 52.0, 40.0, BLACK, fa(0.4));
        pg.f.p.symbol(x + 16.0, cy + 18.0, 60.0);
        let tx = x + 92.0;
        pg.f.p.text(&crate::i18n::lit(&format!("Cedro {}", crate::update::CURRENT)), tx, cy + 16.0, w - 110.0, 28.0, 20.0, BOLD, col.txt, Align::Left);
        pg.f.p.text("Convertitore di file, con una ruota al cursore · Licenza MIT", tx, cy + 44.0, w - 110.0, 20.0, 13.5, SANS, col.dim, Align::Left);
        let pw = pg.f.measure("Powered by ", 13.5, SANS);
        pg.f.p.text("Powered by ", tx, cy + 64.0, pw + 2.0, 20.0, 13.5, SANS, col.dim, Align::Left);
        pg.f.p.text(&crate::i18n::lit("real>hcok_"), tx + pw, cy + 64.0, 140.0, 20.0, 13.5, BOLD, col.dim, Align::Left);
    }
    cy += gh + 12.0;
    let _ = all;
    cy += pg.cap("Codice aperto usato da Cedro", x, cy, w);
    let groups = crate::credits::visible();
    let cq = norm(&pg.imp.credits_q);
    let mut items: Vec<(usize, &crate::credits::Component)> = Vec::new();
    let mut k = 0usize;
    for (_, list) in &groups {
        for c in list {
            let hay = format!("{} {} {} {}", c.name, c.author, c.license, crate::i18n::tr(c.what)).to_lowercase();
            if cq.is_empty() || hay.contains(&cq) {
                items.push((k, c));
            }
            k += 1;
        }
    }
    let gh = 16.0 + 40.0 + 30.0 + CRED_H + 58.0;
    pg.group_bg((x, cy, w, gh));
    let ix = x + 16.0;
    let iw = w - 32.0;
    // La ricerca dei componenti e quanti sono.
    let count = if items.len() == 1 { "1 componente".to_string() } else { format!("{} componenti", items.len()) };
    let count = crate::i18n::tr(&count).into_owned();
    let cw = pg.f.measure(&count, 13.0, SANS) + 12.0;
    let fr = (ix, cy + 16.0, iw - cw - 8.0, 38.0);
    if pg.shows(fr.1, fr.3) {
        let clip = pg.clip;
        let visible = fr.1 >= clip.1 && fr.1 + fr.3 <= clip.1 + clip.3;
        if visible {
            find_field(pg.f, fr, Field::ImpCrediti, &pg.imp.credits_q, "Cerca un componente o una licenza", Act::Imp(ImpAct::ClearCredits), &col);
        } else {
            sunken(pg.f, fr, 10.0, &col);
        }
        pg.f.p.text(&crate::i18n::lit(&count), fr.0 + fr.2 + 8.0, fr.1, cw, fr.3, 13.0, SANS, col.dim, Align::Right);
        pg.f.p.text("Cedro esiste grazie a queste persone e ai loro progetti. Grazie.", ix + 2.0, fr.1 + fr.3 + 6.0, iw, 20.0, 13.0, SANS, col.dim, Align::Left);
    }
    let lr = (ix, cy + 16.0 + 40.0 + 30.0, iw, CRED_H);
    if pg.shows(lr.1, lr.3) {
        sunken(pg.f, lr, 10.0, &col);
        let row_h = 58.0;
        let content = items.len() as f32 * row_h;
        let max = (content - lr.3).max(0.0);
        let off = pg.f.ui.scroll(Scroll::ImpCrediti).clamp(0.0, max);
        // Il riquadro dell'elenco dentro la parte visibile della pagina.
        let c = pg.clip;
        let vis = (lr.0, lr.1.max(c.1), lr.2, ((lr.1 + lr.3).min(c.1 + c.3) - lr.1.max(c.1)).max(0.0));
        if vis.3 > 0.0 {
            pg.f.scrolls.push((vis, Scroll::ImpCrediti, max));
        }
        pg.f.p.push_clip(lr.0, lr.1, lr.2, lr.3);
        let keep = pg.clip;
        pg.clip = (vis.0, vis.1, vis.2, vis.3);
        for (n, (k, comp)) in items.iter().enumerate() {
            let ry = lr.1 + n as f32 * row_h - off;
            if ry + row_h < vis.1 || ry > vis.1 + vis.3 {
                continue;
            }
            let act = Act::Imp(ImpAct::Credit(*k as u16));
            let hot = pg.f.hover_t(&act, true);
            if hot > 0.01 {
                pg.f.p.fill_a(lr.0, ry, lr.2, row_h, velo(), va(0.04 * hot));
            }
            if n > 0 {
                pg.f.p.fill_a(lr.0 + 12.0, ry, lr.2 - 24.0, 1.0, filo(), fa(0.35));
            }
            let lic = crate::i18n::lit(comp.license);
            let lw = pg.f.measure(&lic, 11.5, BOLD) + 16.0;
            let nx = lr.0 + 12.0;
            let name = crate::i18n::lit(comp.name);
            let nw = pg.f.measure(&name, 14.0, BOLD);
            pg.f.p.text(&name, nx, ry + 8.0, lr.2 - lw - 40.0, 20.0, 14.0, BOLD, col.txt, Align::Left);
            if let Some(v) = crate::credits::version_text(comp) {
                pg.f.p.text(&crate::i18n::lit(&v), nx + nw + 8.0, ry + 9.0, 120.0, 20.0, 12.0, SANS, col.faint, Align::Left);
            }
            let what = if comp.author.is_empty() { crate::i18n::tr(comp.what).into_owned() } else { format!("{} · {}", comp.author, crate::i18n::tr(comp.what)) };
            pg.f.p.text(&crate::i18n::lit(&what), nx, ry + 30.0, lr.2 - lw - 40.0, 18.0, 12.5, SANS, col.dim, Align::Left);
            let lb = (lr.0 + lr.2 - 12.0 - lw, ry + (row_h - 22.0) / 2.0, lw, 22.0);
            pg.f.p.rrect_a(lb.0, lb.1, lb.2, lb.3, 7.0, s.c, 0.28);
            pg.f.p.rrect_line(lb.0, lb.1, lb.2, lb.3, 7.0, s.cb, 1.0, 0.45, None);
            pg.f.p.text(&lic, lb.0, lb.1, lb.2, lb.3, 11.5, BOLD, se(hex(0xFFE7A8), hex(0x7A5200)), Align::Center);
            pg.hit((lr.0, ry, lr.2, row_h), act);
        }
        if items.is_empty() {
            pg.f.p.text("Nessun componente trovato", lr.0, lr.1, lr.2, 80.0, 14.0, SANS, col.dim, Align::Center);
        }
        pg.clip = keep;
        pg.f.p.pop_clip();
        if max > 0.0 {
            let bar = (lr.3 * lr.3 / content).max(30.0);
            let by = lr.1 + 3.0 + (lr.3 - 6.0 - bar) * off / max;
            pg.f.p.rrect_a(lr.0 + lr.2 - 8.0, by, 4.0, bar, 2.0, velo(), if pulito() { 0.19 } else { 0.18 });
        }
    }
    let fy = lr.1 + lr.3 + 12.0;
    if pg.shows(fy, 40.0) {
        let label = "Apri le licenze complete";
        let bw = btn_w(pg.f, label, true);
        let b = (ix, fy, bw, 36.0);
        let act = Act::Imp(ImpAct::FullLicenses);
        relief(pg.f, b, label, Some(I_EXT), act.clone(), true, None, &col);
        pg.hit(b, act);
        let note = match crate::credits::full_count() {
            Some(n) => format!("Tutti i {n} componenti, anche quelli minori, nel file «Licenze di terze parti»."),
            None => "Tutti i componenti, anche quelli minori, nel file «Licenze di terze parti».".to_string(),
        };
        pg.f.p.text_wrap(&note, ix + bw + 14.0, fy + 1.0, iw - bw - 14.0, 12.5, SANS, col.dim, 17.0, 2);
    }
    cy += gh + 12.0;
    cy - y
}

/// Vero se il punto è sopra la pagina aperta (per il cursore e la rotella).
pub fn covers(imp: Option<&Imp>, r: R, x: f32, y: f32) -> bool {
    imp.is_some_and(|i| i.open) && inside(r, x, y)
}
