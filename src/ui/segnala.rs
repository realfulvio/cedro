//! La finestrella «Segnala un problema» (anteprima approvata: fumetto corallo accanto a Guida e Impostazioni).
//!
//! Si apre dal fumetto in tutti i temi, dalla Guida e dopo una chiusura improvvisa. Quando si apre, Cedro
//! fotografa la sua finestra così com'era (il fotogramma appena disegnato, prima della finestrella): niente
//! schermo intero, niente altri programmi. Si scrive oggetto e testo; sotto, quello che parte con la
//! segnalazione, ognuno con la sua levetta e «Guarda»: la foto (dove si coprono i dati dei pazienti
//! trascinando), le ultime righe del registro, i dati del PC. L'invio e la coda sono in `crate::segnala`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use super::core::{Act, Field, Frame, HitKind, Scroll, BOLD, R, SANS, SEMI};
use super::gfx::{Align, Fit, Image, Rgb, Weight};
use super::model::App;
use super::screen::{Platform, Screen};
use super::theme::{dietro, mix, se};
use crate::segnala::{Esito, Tipo};

/// Il fumetto con il punto esclamativo.
pub const ICONA: &str = "M4 5h16v11H9l-5 4z M12 8.5v3.5M12 14.6v.1";
const I_FOTO: &str = "M4 7h3l2-3h6l2 3h3v12H4z M8.5 13a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0z";
const I_REGISTRO: &str = "M6 3h9l4 4v14H6z M9 11h7M9 15h7M9 7h3";
const I_PC: &str = "M3 4h18v12H3z M8 20h8M12 16v4";
const I_MANDA: &str = "M4 12 20 4l-6 16-3-7z";
const I_OK: &str = "M5 12l5 5 9-10";
const I_ORA: &str = "M3.0 12.0a9.0 9.0 0 1 0 18.0 0a9.0 9.0 0 1 0 -18.0 0z M12 7v5l3 2";
const I_X: &str = "M6 6l12 12M18 6 6 18";

/// I due toni del corallo: diverso da tutte le attività, si trova subito.
pub const CORALLO: Rgb = (0xE0, 0x44, 0x4F);
pub const CORALLO_CHIARO: Rgb = (0xFF, 0x9A, 0x62);
const AMBRA: Rgb = (0xD9, 0x8A, 0x1C);
const VERDE: Rgb = (0x1E, 0x8A, 0x55);
const WHITE: Rgb = (255, 255, 255);

const W: f32 = 720.0;

/// Cosa fa un clic nella finestrella.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SegAct {
    Apri,
    Chiudi,
    /// 0 qualcosa non va, 1 un'idea, 2 una domanda.
    Tipo(u8),
    /// La levetta di un allegato: 0 foto, 1 registro, 2 dati del PC.
    Allega(u8),
    /// Apre in grande un allegato (0 foto, 1 registro, 2 dati del PC).
    Guarda(u8),
    ChiudiGuarda,
    /// Trascinando sulla foto in grande si copre una parte; un clic su una parte coperta la scopre.
    Copri,
    TogliCoperte,
    Manda,
    /// Dopo un rifiuto: torna a quel che si era scritto.
    Indietro,
    /// Dopo una chiusura improvvisa: «Guarda e manda» o «No, grazie».
    CrashGuarda,
    CrashNo,
}

/// A che punto è.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fase {
    /// Appena aperta: il prossimo fotogramma diventa la foto della finestra, poi si scrive.
    Foto,
    Scrivi,
    Manda,
    Fatto(Esito),
}

/// La foto della finestra, già rimpicciolita per la segnalazione.
pub struct Foto {
    pub rgba: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub img: Image,
    /// Il JPEG che parte (con le parti coperte), rifatto quando cambiano.
    pub jpeg: Vec<u8>,
}

pub struct Segnala {
    pub fase: Fase,
    pub tipo: Tipo,
    pub oggetto: String,
    pub testo: String,
    pub email: String,
    pub foto: Option<Foto>,
    /// Le parti coperte, in frazioni della foto: x, y, larghezza, altezza.
    pub coperte: Vec<[f32; 4]>,
    pub allega: [bool; 3],
    pub registro: String,
    pub pc: String,
    /// L'allegato aperto in grande.
    pub guarda: Option<u8>,
    rx: Option<mpsc::Receiver<Esito>>,
    codice: String,
    /// Il cursore va nell'oggetto al prossimo fotogramma.
    fuoco: bool,
}

impl Segnala {
    fn nuova(tipo: Tipo) -> Segnala {
        Segnala {
            fase: Fase::Foto,
            tipo,
            oggetto: String::new(),
            testo: String::new(),
            email: email_salvata(),
            foto: None,
            coperte: Vec::new(),
            allega: [true, true, true],
            registro: crate::segnala::coda_registro(crate::segnala::RIGHE_REGISTRO),
            pc: crate::segnala::dati_pc(),
            guarda: None,
            rx: None,
            codice: crate::segnala::nuovo_codice(),
            fuoco: false,
        }
    }

    /// Si può mandare: c'è almeno l'oggetto o due parole.
    pub fn pronta(&self) -> bool {
        !self.oggetto.trim().is_empty() || self.testo.trim().chars().count() >= 3
    }

    /// Quante cose partono e quanto pesano, per la riga «3 cose · 412 KB».
    fn peso(&self) -> (usize, usize) {
        let mut n = 0;
        let mut b = self.oggetto.len() + self.testo.len();
        if self.allega[0] {
            if let Some(f) = &self.foto {
                n += 1;
                b += f.jpeg.len();
            }
        }
        if self.allega[1] && !self.registro.is_empty() {
            n += 1;
            b += self.registro.len();
        }
        if self.allega[2] {
            n += 1;
            b += self.pc.len();
        }
        (n, b)
    }

    fn rifai_jpeg(&mut self) {
        if let Some(f) = self.foto.as_mut() {
            let (w, h) = (f.w as f32, f.h as f32);
            let px: Vec<(u32, u32, u32, u32)> = self.coperte.iter().map(|c| ((c[0] * w) as u32, (c[1] * h) as u32, (c[2] * w).ceil() as u32, (c[3] * h).ceil() as u32)).collect();
            if let Some(j) = crate::segnala::foto_jpeg(&f.rgba, f.w, f.h, &px) {
                f.jpeg = j;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// La richiesta dagli altri posti (menu dell'icona, finestrella compatta)

static RICHIESTA: AtomicBool = AtomicBool::new(false);

/// La finestra principale apre la segnalazione al suo prossimo fotogramma.
pub fn chiedi() {
    RICHIESTA.store(true, Ordering::Relaxed);
}

pub fn richiesta() -> bool {
    RICHIESTA.load(Ordering::Relaxed)
}

fn file_email() -> std::path::PathBuf {
    crate::config_dir().join("segnala-email.txt")
}

fn email_salvata() -> String {
    std::fs::read_to_string(file_email()).map(|t| t.trim().to_string()).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// Le azioni

impl Screen {
    /// Apre la finestrella (la foto si fa al prossimo fotogramma).
    pub fn apri_segnala(&mut self) {
        // Già aperta (e non finita): resta quella, con quel che c'è scritto.
        if self.app.segnala.as_ref().is_some_and(|s| !matches!(s.fase, Fase::Fatto(_))) {
            return;
        }
        self.ui.menu = None;
        self.ui.edit = None;
        self.app.crash = None;
        self.app.segnala = Some(Box::new(Segnala::nuova(Tipo::Problema)));
    }

    pub fn segnala_aperta(&self) -> bool {
        self.app.segnala.is_some() || self.app.crash.is_some()
    }

    /// Il menu dell'icona l'ha chiesta.
    pub(super) fn richiesta_segnala(&mut self) {
        if RICHIESTA.swap(false, Ordering::Relaxed) {
            self.apri_segnala();
        }
    }

    pub(super) fn segnala_act(&mut self, a: SegAct, plat: &mut dyn Platform) {
        let _ = plat;
        match a {
            SegAct::Apri => self.apri_segnala(),
            SegAct::CrashNo => {
                crate::segnala::dimentica_crash();
                self.app.crash = None;
            }
            SegAct::CrashGuarda => {
                let Some(c) = self.app.crash.take() else { return };
                crate::segnala::dimentica_crash();
                let pronta = crate::segnala::da_crash(&c);
                let mut s = Segnala::nuova(Tipo::Crash);
                s.fase = Fase::Scrivi;
                s.oggetto = pronta.oggetto;
                s.testo = format!("{}\n", pronta.testo);
                s.allega = [false, true, true];
                self.app.segnala = Some(Box::new(s));
                self.ui.edit = Some(Field::SegnalaTesto);
                self.ui.caret = self.app.segnala.as_ref().map_or(0, |s| s.testo.chars().count());
            }
            _ => {}
        }
        let Some(s) = self.app.segnala.as_mut() else { return };
        match a {
            SegAct::Chiudi => {
                if s.fase != Fase::Manda {
                    self.app.segnala = None;
                    if matches!(self.ui.edit, Some(Field::SegnalaOggetto | Field::SegnalaTesto | Field::SegnalaEmail)) {
                        self.ui.edit = None;
                    }
                }
            }
            SegAct::Tipo(k) => {
                if s.tipo != Tipo::Crash || k == 0 {
                    s.tipo = [Tipo::Problema, Tipo::Idea, Tipo::Domanda][k.min(2) as usize];
                }
            }
            SegAct::Allega(k) => {
                let k = k.min(2) as usize;
                s.allega[k] = !s.allega[k];
            }
            SegAct::Guarda(k) => {
                s.guarda = Some(k.min(2));
                self.ui.edit = None;
                self.ui.scroll.insert(Scroll::Segnala, f32::MAX);
            }
            SegAct::ChiudiGuarda => s.guarda = None,
            SegAct::TogliCoperte => {
                s.coperte.clear();
                s.rifai_jpeg();
            }
            SegAct::Indietro => s.fase = Fase::Scrivi,
            SegAct::Manda => {
                if s.fase != Fase::Scrivi || !s.pronta() {
                    return;
                }
                self.ui.edit = None;
                let mut r = crate::segnala::Segnalazione::nuova(s.tipo);
                r.codice = s.codice.clone();
                r.oggetto = s.oggetto.trim().to_string();
                r.testo = s.testo.trim().to_string();
                r.email = s.email.trim().to_string();
                if r.oggetto.is_empty() {
                    r.oggetto = r.testo.lines().next().unwrap_or("").chars().take(80).collect();
                }
                if s.allega[0] {
                    r.foto = s.foto.as_ref().map(|f| f.jpeg.clone());
                }
                if s.allega[1] && !s.registro.is_empty() {
                    r.registro = Some(s.registro.clone());
                }
                if s.allega[2] {
                    r.pc = Some(s.pc.clone());
                }
                // L'email si ricorda per la prossima volta (anche vuota: chi la toglie non la vuole più).
                let _ = std::fs::create_dir_all(crate::config_dir());
                let _ = std::fs::write(file_email(), &r.email);
                let (tx, rx) = mpsc::channel();
                let wake = self.app.wake.clone();
                let _ = std::thread::Builder::new().name("cedro-segnala-manda".into()).spawn(move || {
                    let _ = tx.send(crate::segnala::manda_o_accoda(&r));
                    wake();
                });
                s.rx = Some(rx);
                s.fase = Fase::Manda;
            }
            _ => {}
        }
    }

    /// Ogni fotogramma: il cursore nell'oggetto dopo la foto, l'esito dell'invio se è arrivato.
    pub(super) fn segnala_sync(&mut self) {
        let Some(s) = self.app.segnala.as_mut() else { return };
        if std::mem::take(&mut s.fuoco) {
            self.ui.edit = Some(Field::SegnalaOggetto);
            self.ui.caret = s.oggetto.chars().count();
            self.ui.sel_all = false;
        }
        if let Some(rx) = &s.rx {
            if let Ok(e) = rx.try_recv() {
                s.rx = None;
                s.fase = Fase::Fatto(e);
            }
        }
    }

    /// Esc: chiude l'allegato in grande; poi la finestrella, ma solo se non c'è niente di scritto.
    pub(super) fn segnala_escape(&mut self, plat: &mut dyn Platform) {
        if self.app.crash.is_some() && self.app.segnala.is_none() {
            self.segnala_act(SegAct::CrashNo, plat);
            return;
        }
        let Some(s) = self.app.segnala.as_mut() else { return };
        if s.guarda.take().is_some() {
            return;
        }
        let vuota = s.oggetto.trim().is_empty() && s.testo.trim().is_empty();
        if vuota || matches!(s.fase, Fase::Fatto(_)) {
            self.segnala_act(SegAct::Chiudi, plat);
        }
    }

    /// Il trascinamento sulla foto in grande, appena lasciato: copre il riquadro tirato (un clic scopre).
    pub(super) fn segnala_copri(&mut self, r: R, x: f32, y: f32) {
        let (x0, y0) = (self.ui.drag_x.0, self.ui.drag_y.0);
        let Some(s) = self.app.segnala.as_mut() else { return };
        let fr = |px: f32, py: f32| (((px - r.0) / r.2.max(1.0)).clamp(0.0, 1.0), ((py - r.1) / r.3.max(1.0)).clamp(0.0, 1.0));
        let (a, b) = (fr(x0, y0), fr(x, y));
        if (x - x0).abs() < 6.0 && (y - y0).abs() < 6.0 {
            // Un clic: scopre la parte coperta sotto il mouse (l'ultima messa, se sono una sopra l'altra).
            if let Some(i) = s.coperte.iter().rposition(|c| b.0 >= c[0] && b.0 <= c[0] + c[2] && b.1 >= c[1] && b.1 <= c[1] + c[3]) {
                s.coperte.remove(i);
                s.rifai_jpeg();
            }
            return;
        }
        s.coperte.push([a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()]);
        s.rifai_jpeg();
    }
}

impl Segnala {
    /// La foto fatta al fotogramma senza la finestrella: adesso si scrive.
    pub(super) fn metti_foto(&mut self, foto: Option<Foto>) {
        if self.fase != Fase::Foto {
            return;
        }
        self.fase = Fase::Scrivi;
        self.allega[0] = foto.is_some();
        self.foto = foto;
        self.fuoco = true;
    }
}

/// La foto dal fotogramma: premoltiplicato va bene (la finestra è opaca), rimpicciolita a `LATO_FOTO`.
pub(super) fn foto_da(pm: &tiny_skia::Pixmap) -> Option<Foto> {
    let (w, h) = (pm.width(), pm.height());
    let src = image::RgbaImage::from_raw(w, h, pm.data().to_vec())?;
    let lato = w.max(h);
    let img = if lato > crate::segnala::LATO_FOTO {
        let k = crate::segnala::LATO_FOTO as f32 / lato as f32;
        image::imageops::resize(&src, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1), image::imageops::FilterType::Triangle)
    } else {
        src
    };
    let (w, h) = img.dimensions();
    let rgba = img.into_raw();
    let jpeg = crate::segnala::foto_jpeg(&rgba, w, h, &[])?;
    let img = Image::from_rgba(w, h, &rgba)?;
    Some(Foto { rgba, w, h, img, jpeg })
}

// ---------------------------------------------------------------------------------------------
// Il disegno

/// La piastrella corallo con il fumetto: la stessa in tutti i temi.
pub fn tile(f: &mut Frame, x: f32, y: f32, s: f32) {
    let rad = (s * 0.28).round();
    f.p.shadow(x, y, s, s, rad, (s * 0.16).max(3.0), 0.35, s * 0.08);
    f.p.rrect_vgrad(x, y, s, s, rad, CORALLO_CHIARO, CORALLO);
    f.p.rrect_line(x, y, s, s, rad, WHITE, 1.0, 0.25, None);
    let is = (s * 0.62).round();
    f.icon(ICONA, x + (s - is) / 2.0, y + (s - is) / 2.0, is, WHITE);
}

/// Il numerino delle segnalazioni che aspettano la rete, in alto a destra di `r`.
pub fn badge(f: &mut Frame, x: f32, y: f32) {
    let n = crate::segnala::in_coda();
    if n == 0 {
        return;
    }
    let t = n.min(99).to_string();
    let w = f.measure(&t, 12.0, BOLD) + 12.0;
    f.p.rrect(x - w / 2.0, y - 9.0, w.max(18.0), 18.0, 9.0, Some((0xFF, 0xB8, 0x6B)), Some(((0x2B, 0x1F, 0x38), 1.5)));
    f.p.text(&t, x - w / 2.0, y - 9.0, w.max(18.0), 18.0, 12.0, BOLD, (0x2B, 0x1F, 0x38), Align::Center);
}

/// Il suggerimento sotto il mouse del fumetto (con quante aspettano la rete, se ce ne sono).
pub fn etichetta() -> String {
    match crate::segnala::in_coda() {
        0 => crate::i18n::tr_string("Segnala un problema"),
        1 => crate::i18n::tr_string("Segnala un problema · 1 aspetta la rete"),
        n => crate::i18n::tr_string(&format!("Segnala un problema · {n} aspettano la rete")),
    }
}

/// La voce della barra di sinistra (Cedro, Labs, Windows essenziale): la piastrella corallo e «Segnala un
/// problema», sopra Guida e Impostazioni. Ridotta a icone, solo la piastrella (il nome compare col mouse).
pub fn rail_item(f: &mut Frame, r: R, small: bool, ink: Rgb, hover: Rgb, size: f32) {
    let act = Act::Segnala(SegAct::Apri);
    let t = f.hover_t(&act, true);
    if t > 0.01 {
        f.p.rrect_a(r.0, r.1, r.2, r.3, 10.0, hover, 0.08 * t);
    }
    let s = (r.3 - 10.0).clamp(26.0, 34.0);
    let lift = 1.5 * t;
    let tx = if small { r.0 + (r.2 - s) / 2.0 } else { r.0 + 9.0 };
    tile(f, tx, r.1 + (r.3 - s) / 2.0 - lift, s);
    badge(f, tx + s - 1.0, r.1 + (r.3 - s) / 2.0 + 1.0);
    if small {
        if f.hovered(&act) {
            f.tip = Some((r, crate::i18n::lit(&etichetta())));
        }
    } else {
        let label = crate::i18n::tr_string("Segnala un problema");
        let lx = tx + s + 12.0;
        f.p.text(&crate::i18n::lit(&label), lx, r.1, r.0 + r.2 - lx - 4.0, r.3, size, SEMI, ink, Align::Left);
        if crate::segnala::in_coda() > 0 && f.hovered(&act) {
            f.tip = Some((r, crate::i18n::lit(&etichetta())));
        }
    }
    f.focus_ring(r, 10.0, &act);
    f.hit(r, act);
}

/// Il pulsante a icona per i temi che hanno Guida e Impostazioni in alto: il fumetto in una piastrella.
pub fn icon_button(f: &mut Frame, cx: f32, cy: f32) {
    let act = Act::Segnala(SegAct::Apri);
    let s = 32.0;
    let t = f.hover_t(&act, true);
    let lift = 1.5 * t;
    tile(f, cx - s / 2.0, cy - s / 2.0 - lift, s);
    badge(f, cx + s / 2.0 - 2.0, cy - s / 2.0 + 2.0);
    let r = (cx - 22.0, cy - 22.0, 44.0, 44.0);
    if f.hovered(&act) {
        f.tip = Some((r, crate::i18n::lit(&etichetta())));
    }
    f.focus_ring(r, 12.0, &act);
    f.hit(r, act);
}

/// Sopra tutto: la domanda dopo una chiusura improvvisa, la finestrella, l'allegato in grande.
pub fn draw(f: &mut Frame, app: &App) {
    if let Some(c) = &app.crash {
        if app.segnala.is_none() {
            crash(f, c);
        }
        return;
    }
    let Some(s) = app.segnala.as_deref() else { return };
    match &s.fase {
        Fase::Fatto(e) => {
            velo(f);
            esito(f, s, e);
        }
        _ => {
            velo(f);
            finestra(f, s);
            if let Some(k) = s.guarda {
                guarda(f, s, k);
            }
        }
    }
}

fn velo(f: &mut Frame) {
    let (c, a) = dietro((0x0E, 0x09, 0x16), 0.55);
    f.p.fill_a(0.0, 0.0, f.w, f.h, c, a);
    // Un clic fuori non la chiude: quel che si è scritto non si perde per sbaglio.
    f.hit((0.0, 0.0, f.w, f.h), Act::Nothing);
}

fn card(f: &mut Frame, r: R) {
    f.p.shadow(r.0, r.1, r.2, r.3, 18.0, 30.0, 0.5, 14.0);
    f.p.rrect(r.0, r.1, r.2, r.3, 18.0, Some(f.pal.surface), Some((mix(f.pal.border, f.pal.surface, 0.3), 1.0)));
    f.hit(r, Act::Nothing);
}

/// La testata: la piastrella, il titolo, la riga sotto, la crocetta.
fn testata(f: &mut Frame, x: f32, y: f32, w: f32, titolo: &str, sotto: &str, chiudi: Option<Act>) -> f32 {
    let pal = f.pal;
    let h = 78.0;
    // Un velo caldo sulla testata, come nell'anteprima.
    f.p.push_clip(x, y, w, h);
    f.p.rrect_vgrad(x, y, w, h + 18.0, 18.0, mix(CORALLO_CHIARO, pal.surface, 0.88), pal.surface);
    f.p.pop_clip();
    f.p.fill(x, y + h, w, 1.0, mix(pal.border, pal.surface, 0.3));
    tile(f, x + 22.0, y + 16.0, 46.0);
    let (titolo, sotto) = (crate::i18n::lit(&crate::i18n::tr_string(titolo)), crate::i18n::lit(&crate::i18n::tr_string(sotto)));
    let tw = w - 84.0 - if chiudi.is_some() { 70.0 } else { 20.0 };
    let (s1, s2) = (adatta(f, &titolo, 21.0, BOLD, tw), adatta(f, &sotto, 14.5, SANS, tw));
    f.p.text(&titolo, x + 84.0, y + 14.0, tw, 30.0, s1, BOLD, pal.text, Align::Left);
    f.p.text(&sotto, x + 84.0, y + 42.0, tw, 22.0, s2, SANS, pal.muted, Align::Left);
    if let Some(act) = chiudi {
        let r = (x + w - 58.0, y + 21.0, 36.0, 36.0);
        let t = f.hover_t(&act, true);
        f.p.rrect(r.0, r.1, r.2, r.3, 10.0, Some(mix(pal.surface, pal.alt, t)), Some((pal.border, 1.0)));
        f.icon(I_X, r.0 + 8.0, r.1 + 8.0, 20.0, pal.muted);
        f.focus_ring(r, 10.0, &act);
        f.hit(r, act);
    }
    y + h
}

fn etichetta_campo(f: &mut Frame, x: f32, y: f32, w: f32, nome: &str, nota: &str) {
    let pal = f.pal;
    let nome = crate::i18n::tr_string(nome);
    f.p.text(&crate::i18n::lit(&nome), x, y, w, 22.0, 14.5, SEMI, pal.text, Align::Left);
    if !nota.is_empty() {
        let nw = f.measure(&crate::i18n::lit(&nome), 14.5, SEMI);
        let nota = format!("· {}", crate::i18n::tr_string(nota));
        f.p.text(&crate::i18n::lit(&nota), x + nw + 6.0, y, w - nw - 6.0, 22.0, 13.5, SANS, pal.muted, Align::Left);
    }
}

fn finestra(f: &mut Frame, s: &Segnala) {
    let pal = f.pal;
    let w = W.min(f.w - 24.0);
    // L'altezza segue lo spazio: il riquadro del testo si stringe nelle finestre basse, e nelle più basse
    // (Cedro compatto) le righe degli allegati perdono la descrizione.
    let fissa_con = |ra: f32| 78.0 + 16.0 + 40.0 + 12.0 + 26.0 + 44.0 + 12.0 + 26.0 + 14.0 + 30.0 + 3.0 * (ra + 6.0) + 12.0 + 26.0 + 44.0 + 14.0 + 78.0;
    let ra = if f.h - 24.0 >= fissa_con(74.0) + 56.0 { 74.0 } else { 56.0 };
    let fissa = fissa_con(ra);
    let testo_h = (f.h - 24.0 - fissa).clamp(56.0, 120.0);
    let h = (fissa + testo_h).min(f.h - 16.0);
    let (x, y) = ((f.w - w) / 2.0, ((f.h - h) / 2.0).max(8.0));
    card(f, (x, y, w, h));
    let crash = s.tipo == Tipo::Crash;
    let sotto = if crash { "Cedro ha già preparato quel che serve: aggiungi due righe se vuoi." } else { "Arriva diretta a chi fa Cedro. Bastano due righe." };
    let mut cy = testata(f, x, y, w, "Segnala un problema", sotto, Some(Act::Segnala(SegAct::Chiudi)));
    let (cx, cw) = (x + 22.0, w - 44.0);
    cy += 16.0;
    // Il tipo: tre pastiglie, sempre tutte in vista.
    let tipi: [(&str, Rgb, Tipo); 3] = [("Qualcosa non va", CORALLO, Tipo::Problema), ("Un'idea", VERDE, Tipo::Idea), ("Una domanda", (0x2B, 0x6F, 0xD3), Tipo::Domanda)];
    let mut px = cx;
    let nomi: Vec<String> = tipi.iter().enumerate().map(|(k, t)| crate::i18n::lit(&crate::i18n::tr_string(if crash && k == 0 { "Chiusura improvvisa" } else { t.0 }))).collect();
    // Le tre pastiglie stanno sempre su una riga: nelle finestre strette il testo si rimpicciolisce.
    let mut ps = 14.5f32;
    while ps > 11.0 && nomi.iter().map(|n| f.measure(n, ps, SEMI) + 46.0).sum::<f32>() + 16.0 > cw {
        ps -= 0.5;
    }
    for (k, (_, col, tipo)) in tipi.into_iter().enumerate() {
        let on = s.tipo == tipo || (crash && k == 0);
        let act = Act::Segnala(SegAct::Tipo(k as u8));
        let nome = nomi[k].clone();
        let pw = f.measure(&nome, ps, SEMI) + 46.0;
        let r = (px, cy, pw, 38.0);
        let t = f.hover_t(&act, true);
        if on {
            f.p.rrect(r.0, r.1, r.2, r.3, 19.0, Some(mix(col, pal.surface, 0.88)), Some((col, 1.5)));
        } else {
            f.p.rrect(r.0, r.1, r.2, r.3, 19.0, Some(mix(pal.surface, pal.alt, t)), Some((pal.border, 1.5)));
        }
        f.p.circle(r.0 + 20.0, cy + 19.0, 5.0, Some(col), None);
        f.p.text(&nome, r.0 + 32.0, cy, pw - 36.0, 38.0, ps, SEMI, if on { mix(col, pal.text, 0.35) } else { pal.text }, Align::Left);
        f.focus_ring(r, 19.0, &act);
        f.hit(r, act);
        px += pw + 8.0;
    }
    cy += 40.0 + 12.0;
    etichetta_campo(f, cx, cy, cw, "Oggetto", "");
    cy += 26.0;
    f.field((cx, cy, cw, 44.0), Field::SegnalaOggetto, &s.oggetto, &crate::i18n::tr_string("In breve: cosa non va"), 15.5, false);
    cy += 44.0 + 12.0;
    etichetta_campo(f, cx, cy, cw, "Cosa è successo", "cosa facevi, cosa ti aspettavi, cosa è uscito invece");
    cy += 26.0;
    area(f, (cx, cy, cw, testo_h), Field::SegnalaTesto, &s.testo, "Scrivi qui. Va bene anche in due parole.");
    cy += testo_h + 14.0;
    // Cosa parte.
    let (n, peso) = s.peso();
    f.p.text(&crate::i18n::tr_string("Cosa allego"), cx, cy, cw, 26.0, 14.5, SEMI, pal.text, Align::Left);
    let quanto = match n {
        0 => crate::i18n::tr_string("niente, solo il testo"),
        1 => crate::i18n::tr_string(&format!("1 cosa · {}", kb(peso))),
        n => crate::i18n::tr_string(&format!("{n} cose · {}", kb(peso))),
    };
    f.p.text(&crate::i18n::lit(&quanto), cx, cy, cw, 26.0, 14.5, SEMI, VERDE, Align::Right);
    cy += 30.0;
    for k in 0..3u8 {
        allegato(f, s, k, (cx, cy, cw, ra));
        cy += ra + 6.0;
    }
    cy += 12.0;
    etichetta_campo(f, cx, cy, cw, "La tua email", "solo se vuoi una risposta; Cedro se la ricorda");
    cy += 26.0;
    f.field((cx, cy, cw, 44.0), Field::SegnalaEmail, &s.email, "nome@laboratorio.it", 15.5, false);
    // Il piede: cosa parte davvero e il pulsante.
    let fy = y + h - 78.0;
    f.p.push_clip(x, fy, w, 78.0);
    f.p.rrect(x, fy - 20.0, w, 98.0, 18.0, Some(mix(pal.surface, pal.alt, 0.5)), None);
    f.p.pop_clip();
    f.p.fill(x, fy, w, 1.0, mix(pal.border, pal.surface, 0.3));
    let bw = 280.0f32.min(cw * 0.56);
    let (l1, l2) = (crate::i18n::tr_string("Parte solo quello che è acceso qui sopra."), crate::i18n::tr_string("I tuoi file non partono mai."));
    let lw = cw - bw - 16.0;
    let (s1, s2) = (adatta(f, &l1, 13.5, SANS, lw), adatta(f, &l2, 13.5, SEMI, lw));
    f.p.text(&crate::i18n::lit(&l1), cx, fy + 14.0, lw, 22.0, s1, SANS, pal.muted, Align::Left);
    f.p.text(&crate::i18n::lit(&l2), cx, fy + 36.0, lw, 22.0, s2, SEMI, VERDE, Align::Left);
    let br = (x + w - 22.0 - bw, fy + 14.0, bw, 50.0);
    if s.fase == Fase::Manda {
        f.p.rrect_vgrad(br.0, br.1, br.2, br.3, 12.0, mix(CORALLO, pal.surface, 0.3), mix(CORALLO_CHIARO, pal.surface, 0.3));
        f.spinner(br.0 + 34.0, br.1 + 25.0, 10.0, WHITE);
        f.p.text(&crate::i18n::tr_string("Mando…"), br.0 + 56.0, br.1, br.2 - 64.0, br.3, 17.0, BOLD, WHITE, Align::Left);
        f.animating = true;
    } else {
        manda_btn(f, br, s.pronta());
    }
}

fn manda_btn(f: &mut Frame, r: R, on: bool) {
    let act = Act::Segnala(SegAct::Manda);
    let t = f.hover_t(&act, on);
    let press = f.press_t(&act, on);
    let r2 = Frame::pressed_rect(r, press);
    let pal = f.pal;
    if on {
        f.p.shadow(r2.0, r2.1, r2.2, r2.3, 12.0, 10.0 + 3.0 * t, 0.35, 5.0);
        f.p.rrect_vgrad(r2.0, r2.1, r2.2, r2.3, 12.0, mix(CORALLO, WHITE, 0.06 * (1.0 - t)), mix(CORALLO_CHIARO, CORALLO, 0.25 * t));
        f.p.rrect_line(r2.0, r2.1, r2.2, r2.3, 12.0, WHITE, 1.0, 0.18, None);
    } else {
        f.p.rrect(r2.0, r2.1, r2.2, r2.3, 12.0, Some(mix(CORALLO, pal.surface, 0.6)), None);
    }
    let label = crate::i18n::lit(&crate::i18n::tr_string("Manda la segnalazione"));
    // L'icona solo se c'è posto: prima di tutto si legge il testo.
    let con_icona = f.measure(&label, 17.0 * 0.85, BOLD) + 32.0 <= r.2 - 28.0;
    let size = adatta(f, &label, 17.0, BOLD, r.2 - 28.0 - if con_icona { 32.0 } else { 0.0 });
    let tw = f.measure(&label, size, BOLD);
    let iw = if con_icona { 32.0 } else { 0.0 };
    let x0 = r2.0 + (r2.2 - tw - iw) / 2.0;
    if con_icona {
        f.icon(I_MANDA, x0, r2.1 + (r2.3 - 22.0) / 2.0, 22.0, WHITE);
    }
    f.p.text(&label, x0 + iw, r2.1, tw + 4.0, r2.3, size, BOLD, WHITE, Align::Left);
    f.focus_ring(r, 12.0, &act);
    if on {
        f.hit(r, act);
    }
}

/// Il corpo con cui un testo (già tradotto) sta in `w`: si rimpicciolisce fino a sette decimi, anche in italiano
/// (la finestrella sta anche nella finestra stretta di Cedro compatto).
fn adatta(f: &Frame, s: &str, size: f32, weight: Weight, w: f32) -> f32 {
    let mut k = 1.0;
    while k > 0.7 && f.measure(s, size * k, weight) > w {
        k -= 0.03;
    }
    size * k
}

fn kb(b: usize) -> String {
    if b >= 1024 * 1024 {
        format!("{:.1} MB", b as f32 / (1024.0 * 1024.0)).replace('.', ",")
    } else {
        format!("{} KB", b.div_ceil(1024).max(1))
    }
}

/// Una riga di «Cosa allego»: la foto (o l'icona), il nome, cosa contiene, «Guarda», la levetta.
fn allegato(f: &mut Frame, s: &Segnala, k: u8, r: R) {
    let pal = f.pal;
    let on = s.allega[k as usize];
    let manca = k == 0 && s.foto.is_none();
    f.p.rrect(r.0, r.1, r.2, r.3, 12.0, Some(if on { pal.surface } else { mix(pal.surface, pal.alt, 0.6) }), Some((mix(pal.border, pal.surface, 0.1), 1.5)));
    let mut tx = r.0 + 12.0;
    match (k, &s.foto) {
        (0, Some(foto)) => {
            let (tw, th) = (100.0, r.3 - 14.0);
            f.p.image(&foto.img, tx, r.1 + 7.0, tw, th, 6.0, Fit::Cover);
            let (k2, iw, ih) = cover_k(foto, tw, th);
            for c in &s.coperte {
                let (ox, oy) = (tx + (tw - iw) / 2.0, r.1 + 7.0 + (th - ih) / 2.0);
                let _ = k2;
                f.p.push_clip(tx, r.1 + 7.0, tw, th);
                f.p.fill(ox + c[0] * iw, oy + c[1] * ih, c[2] * iw, c[3] * ih, (17, 17, 17));
                f.p.pop_clip();
            }
            f.p.rrect_line(tx, r.1 + 7.0, tw, th, 6.0, pal.border, 1.0, 1.0, None);
            tx += tw + 12.0;
        }
        _ => {
            let (icona, a, b) = match k {
                0 => (I_FOTO, (0x1F, 0x8A, 0x62), (0x3C, 0xCB, 0x9A)),
                1 => (I_REGISTRO, (0x2B, 0x4C, 0x8C), (0x5B, 0x8B, 0xF5)),
                _ => (I_PC, (0x4A, 0x3D, 0x5A), (0x8F, 0x7F, 0xA6)),
            };
            let ts = 44.0;
            f.p.rrect_vgrad(tx, r.1 + (r.3 - ts) / 2.0, ts, ts, 11.0, b, a);
            f.icon(icona, tx + 11.0, r.1 + (r.3 - 22.0) / 2.0, 22.0, WHITE);
            tx += ts + 12.0;
        }
    }
    let (nome, cosa) = match k {
        0 if manca => ("Foto della finestra di Cedro", crate::i18n::tr_string("Non c'è: la finestra di allora non si vede più.")),
        0 => ("Foto della finestra di Cedro", crate::i18n::tr_string("Solo la finestra di Cedro, non lo schermo intero. Puoi coprire i dati dei pazienti.")),
        1 => ("Registro di Cedro", crate::i18n::tr_string(&format!("Le ultime {} righe di log.txt: cosa ha fatto Cedro e gli errori.", s.registro.lines().count()))),
        _ => ("Dati del PC", s.pc.lines().take(4).map(|l| l.split_once(": ").map_or(l, |p| p.1)).collect::<Vec<_>>().join(" · ")),
    };
    let lw = r.0 + r.2 - 70.0 - tx;
    f.p.text(&crate::i18n::tr_string(nome), tx, r.1 + 6.0, lw, 22.0, 15.0, SEMI, pal.text, Align::Left);
    // Nelle righe basse la descrizione non ci sta: restano il nome e i pulsanti.
    if r.3 >= 70.0 {
        f.p.text(&crate::i18n::lit(&cosa), tx, r.1 + 27.0, lw, 20.0, 13.0, SANS, pal.muted, Align::Left);
    }
    if !manca {
        let mut bx = tx;
        let voci: &[(&str, SegAct)] = if k == 0 { &[("Guarda", SegAct::Guarda(0)), ("Copri una parte", SegAct::Guarda(0))] } else if k == 1 { &[("Guarda cosa parte", SegAct::Guarda(1))] } else { &[("Guarda", SegAct::Guarda(2))] };
        for (i, (label, a)) in voci.iter().enumerate() {
            let label = crate::i18n::tr_string(label);
            let bw = f.measure(&label, 13.0, SEMI) + 20.0;
            let br = (bx, r.1 + r.3 - 27.0, bw, 22.0);
            let act = Act::Segnala(*a);
            // Due pulsanti con lo stesso comando: il secondo si distingue per la posizione nell'animazione.
            let t = if i == 0 { f.hover_t(&act, true) } else { 0.0 };
            f.p.rrect(br.0, br.1, br.2, br.3, 7.0, Some(mix(pal.surface, pal.alt, t)), Some((pal.border, 1.0)));
            f.p.text(&crate::i18n::lit(&label), br.0, br.1, br.2, br.3, 13.0, SEMI, pal.text, Align::Center);
            f.hit(br, act);
            bx += bw + 6.0;
        }
        f.switch(r.0 + r.2 - 62.0, r.1 + (r.3 - 28.0) / 2.0, 50.0, 28.0, on, Act::Segnala(SegAct::Allega(k)), Some(se((0x5B, 0x6C, 0xF0), f.theme.tint().brand)));
    }
}

/// Quanto si ingrandisce la foto per coprire il riquadro (Fit::Cover): fattore, larghezza e altezza disegnate.
fn cover_k(foto: &Foto, w: f32, h: f32) -> (f32, f32, f32) {
    let k = (w / foto.w as f32).max(h / foto.h as f32);
    (k, foto.w as f32 * k, foto.h as f32 * k)
}

/// Il testo su più righe, con il cursore.
fn area(f: &mut Frame, r: R, field: Field, text: &str, placeholder: &str) {
    let pal = f.pal;
    let editing = f.ui.edit == Some(field);
    f.p.rrect(r.0, r.1, r.2, r.3, 10.0, Some(mix(pal.surface, pal.alt, 0.25)), Some((if editing { pal.primary } else { pal.border }, if editing { 2.0 } else { 1.5 })));
    let (size, lh, pad) = (15.5, 21.0, 12.0);
    let lines = righe(f, text, size, SANS, r.2 - 2.0 * pad);
    let caret = f.ui.caret.min(text.chars().count());
    let riga = lines.iter().rposition(|l| l.0 <= caret).unwrap_or(0);
    let room = ((r.3 - 2.0 * 9.0) / lh).floor().max(1.0) as usize;
    let first = if editing { riga.saturating_sub(room - 1) } else { 0 };
    f.p.push_clip(r.0 + 2.0, r.1 + 2.0, r.2 - 4.0, r.3 - 4.0);
    if text.is_empty() && !editing {
        f.p.text(&crate::i18n::tr_string(placeholder), r.0 + pad, r.1 + 9.0, r.2 - 2.0 * pad, lh, size, SANS, pal.muted, Align::Left);
    }
    let chars: Vec<char> = text.chars().collect();
    let acceso = editing && f.lampeggio();
    let (asc, desc) = f.p.fonts().extents(super::gfx::text_size(size) * f.p.scale, SANS);
    for (i, (s, e, xs)) in lines.iter().enumerate().skip(first).take(room) {
        let y = r.1 + 9.0 + (i - first) as f32 * lh;
        let base = y + (lh - (asc + desc) / f.p.scale) / 2.0 + asc / f.p.scale;
        let t: String = chars[*s..*e].iter().filter(|c| **c != '\n').collect();
        if editing && f.ui.sel_all {
            f.p.rrect_a(r.0 + pad, y + 2.0, xs.last().copied().unwrap_or(0.0).max(4.0), lh - 4.0, 2.0, pal.primary, 0.3);
        }
        // `text_at` disegna le lettere così come sono: con `lit` i suoi segni uscirebbero in testa alla riga.
        f.p.text_at(&t, r.0 + pad, base, size, SANS, pal.text);
        if acceso && i == riga {
            let cx = xs.get(caret - s).copied().unwrap_or(0.0);
            f.p.rrect_a(r.0 + pad + cx, y + 3.0, 1.5, lh - 6.0, 0.0, pal.text, 1.0);
        }
    }
    f.p.pop_clip();
    f.hit_kind(r, Act::Edit(field), HitKind::Text);
}

/// Le righe del testo a capo: (primo carattere, fine, posizione x prima di ogni carattere della riga).
fn righe(f: &Frame, text: &str, size: f32, weight: Weight, w: f32) -> Vec<(usize, usize, Vec<f32>)> {
    let chars: Vec<char> = text.chars().collect();
    let misura = |a: usize, b: usize| -> f32 {
        if a >= b {
            0.0
        } else {
            f.measure(&crate::i18n::lit(&chars[a..b].iter().collect::<String>()), size, weight)
        }
    };
    let mut out = Vec::new();
    let mut start = 0usize;
    loop {
        let fine_par = chars[start..].iter().position(|c| *c == '\n').map_or(chars.len(), |p| start + p);
        let mut ls = start;
        loop {
            let mut le = ls;
            let mut spazio = None;
            while le < fine_par {
                if chars[le] == ' ' {
                    spazio = Some(le);
                }
                if le > ls && misura(ls, le + 1) > w {
                    if let Some(sp) = spazio.filter(|sp| *sp > ls) {
                        le = sp + 1;
                    }
                    break;
                }
                le += 1;
            }
            let xs: Vec<f32> = (0..=(le - ls)).map(|j| misura(ls, ls + j)).collect();
            out.push((ls, le, xs));
            if le >= fine_par {
                break;
            }
            ls = le;
        }
        if fine_par >= chars.len() {
            break;
        }
        // L'a capo appartiene alla riga che chiude: la riga dopo parte dal carattere seguente.
        if let Some(last) = out.last_mut() {
            last.1 = fine_par + 1;
        }
        start = fine_par + 1;
        if start >= chars.len() {
            out.push((start, start, vec![0.0]));
            break;
        }
    }
    out
}

/// Un allegato in grande: la foto (dove si coprono le parti) o il testo che parte.
fn guarda(f: &mut Frame, s: &Segnala, k: u8) {
    let pal = f.pal;
    let (c, a) = dietro((0x0E, 0x09, 0x16), 0.45);
    f.p.fill_a(0.0, 0.0, f.w, f.h, c, a);
    f.hit((0.0, 0.0, f.w, f.h), Act::Nothing);
    let w = (f.w - 80.0).min(1320.0);
    let h = f.h - 60.0;
    let (x, y) = ((f.w - w) / 2.0, (f.h - h) / 2.0);
    card(f, (x, y, w, h));
    let (titolo, sotto) = match k {
        0 => ("Foto della finestra di Cedro", "Trascina sopra i nomi e i dati dei pazienti per coprirli. Un clic su una parte coperta la scopre."),
        1 => ("Registro di Cedro", "È proprio quello che parte: le righe in rosso sono gli errori."),
        _ => ("Dati del PC", "È proprio quello che parte con la segnalazione."),
    };
    let top = testata(f, x, y, w, titolo, sotto, Some(Act::Segnala(SegAct::ChiudiGuarda)));
    let body = (x + 22.0, top + 16.0, w - 44.0, h - (top - y) - 16.0 - 80.0);
    match (k, &s.foto) {
        (0, Some(foto)) => {
            let kk = (body.2 / foto.w as f32).min(body.3 / foto.h as f32);
            let (iw, ih) = (foto.w as f32 * kk, foto.h as f32 * kk);
            let ir = (body.0 + (body.2 - iw) / 2.0, body.1 + (body.3 - ih) / 2.0, iw, ih);
            f.p.image(&foto.img, ir.0, ir.1, ir.2, ir.3, 4.0, Fit::Contain);
            for c in &s.coperte {
                f.p.fill(ir.0 + c[0] * iw, ir.1 + c[1] * ih, c[2] * iw, c[3] * ih, (17, 17, 17));
            }
            // La parte che si sta tirando.
            if f.ui.drag.as_ref().is_some_and(|d| d.0 == Act::Segnala(SegAct::Copri)) {
                let (x0, x1) = (f.ui.drag_x.0.clamp(ir.0, ir.0 + iw), f.ui.drag_x.1.clamp(ir.0, ir.0 + iw));
                let (y0, y1) = (f.ui.drag_y.0.clamp(ir.1, ir.1 + ih), f.ui.drag_y.1.clamp(ir.1, ir.1 + ih));
                f.p.fill_a(x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs(), (17, 17, 17), 0.75);
                f.p.rrect_line(x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs(), 2.0, CORALLO_CHIARO, 2.0, 1.0, Some((6.0, 4.0)));
            }
            f.p.rrect_line(ir.0, ir.1, ir.2, ir.3, 4.0, pal.border, 1.0, 1.0, None);
            f.hit_kind(ir, Act::Segnala(SegAct::Copri), HitKind::Slider);
        }
        _ => {
            let testo = if k == 1 { &s.registro } else { &s.pc };
            f.p.rrect(body.0, body.1, body.2, body.3, 10.0, Some(se((0x18, 0x12, 0x1F), pal.alt)), None);
            let inner = (body.0 + 12.0, body.1 + 10.0, body.2 - 24.0, body.3 - 20.0);
            let lh = 19.0;
            let lines: Vec<&str> = testo.lines().collect();
            super::views::scrolled(f, inner, Scroll::Segnala, |f| {
                for (i, l) in lines.iter().enumerate() {
                    let low = l.to_lowercase();
                    let c = if low.contains("errore") || low.contains("panic") || low.contains("error") {
                        se((0xFF, 0x8A, 0x8A), pal.bad)
                    } else if low.contains("avviso") || low.contains("warn") {
                        se((0xFF, 0xC8, 0x6B), (0x8A, 0x5A, 0x00))
                    } else {
                        se((0xDC, 0xD3, 0xE8), pal.text)
                    };
                    f.p.text(&crate::i18n::lit(l), inner.0, inner.1 + i as f32 * lh, inner.2, lh, 12.5, Weight::Mono, c, Align::Left);
                }
                lines.len() as f32 * lh + 4.0
            });
        }
    }
    let fy = y + h - 70.0;
    let bw = 150.0;
    if k == 0 && !s.coperte.is_empty() {
        f.button((x + 22.0, fy + 10.0, 240.0, 46.0), "Togli le coperture", None, 15.5, Act::Segnala(SegAct::TogliCoperte));
    }
    f.primary((x + w - 22.0 - bw, fy + 10.0, bw, 46.0), "Fatto", None, 16.0, Act::Segnala(SegAct::ChiudiGuarda), true);
}

fn esito(f: &mut Frame, s: &Segnala, e: &Esito) {
    let pal = f.pal;
    let w = 580.0f32.min(f.w - 24.0);
    let h = 330.0;
    let (x, y) = ((f.w - w) / 2.0, (f.h - h) / 2.0);
    card(f, (x, y, w, h));
    let (icona, a, b, titolo, testo) = match e {
        Esito::Mandata(_) => (I_OK, (0x3D, 0xCB, 0x8A), VERDE, "Mandata, grazie", "È arrivata a chi fa Cedro. Se hai lasciato l'email ti rispondono lì. Se ne riparli, cita questo codice:".to_string()),
        Esito::InCoda(_) => (I_ORA, (0xFF, 0xB8, 0x6B), AMBRA, "Sei senza rete", "La segnalazione resta in coda e parte da sola appena torna la rete, anche se chiudi Cedro. Il suo codice:".to_string()),
        Esito::Rifiutata(m) => (I_X, CORALLO_CHIARO, CORALLO, "Non è partita", crate::i18n::tr_string(&format!("Il servizio ha risposto: {m}"))),
    };
    let d = 76.0;
    let (cx, cy) = (x + w / 2.0, y + 30.0 + d / 2.0);
    f.p.shadow(cx - d / 2.0, cy - d / 2.0, d, d, d / 2.0, 12.0, 0.3, 4.0);
    f.p.circle(cx, cy, d / 2.0, Some(b), None);
    f.p.circle(cx, cy - 2.0, d / 2.0 - 4.0, Some(mix(a, b, 0.3)), None);
    f.icon(icona, cx - 19.0, cy - 19.0, 38.0, WHITE);
    let mut ty = y + 30.0 + d + 14.0;
    f.p.text(&crate::i18n::tr_string(titolo), x, ty, w, 32.0, 23.0, BOLD, pal.text, Align::Center);
    ty += 38.0;
    let th = f.para(&crate::i18n::lit(&crate::i18n::tr_string(&testo)), x + 40.0, ty, w - 80.0, 15.0, SANS, pal.muted, 1.4, 3);
    ty += th + 10.0;
    let codice = match e {
        Esito::Mandata(c) | Esito::InCoda(c) => Some(c.clone()),
        Esito::Rifiutata(_) => None,
    };
    if let Some(c) = codice {
        let cw = f.measure(&c, 19.0, Weight::Mono) + 36.0;
        f.p.rrect(cx - cw / 2.0, ty, cw, 36.0, 10.0, Some(pal.alt), Some((pal.border, 1.0)));
        f.p.text(&crate::i18n::lit(&c), cx - cw / 2.0, ty, cw, 36.0, 19.0, Weight::Mono, pal.text, Align::Center);
    }
    let by = y + h - 64.0;
    if matches!(e, Esito::Rifiutata(_)) {
        f.button((cx - 210.0, by, 200.0, 46.0), "Torna alla segnalazione", None, 15.0, Act::Segnala(SegAct::Indietro));
        f.primary((cx + 10.0, by, 200.0, 46.0), "Chiudi", None, 16.0, Act::Segnala(SegAct::Chiudi), true);
    } else {
        f.primary((cx - 80.0, by, 160.0, 46.0), "Chiudi", None, 16.0, Act::Segnala(SegAct::Chiudi), true);
    }
    let _ = s;
}

fn crash(f: &mut Frame, c: &crate::segnala::Crash) {
    let pal = f.pal;
    velo(f);
    let w = 600.0f32.min(f.w - 24.0);
    let h = 330.0;
    let (x, y) = ((f.w - w) / 2.0, (f.h - h) / 2.0);
    card(f, (x, y, w, h));
    let d = 76.0;
    let (cx, cy) = (x + w / 2.0, y + 30.0 + d / 2.0);
    f.p.shadow(cx - d / 2.0, cy - d / 2.0, d, d, d / 2.0, 12.0, 0.3, 4.0);
    f.p.circle(cx, cy, d / 2.0, Some(CORALLO), None);
    f.p.circle(cx, cy - 2.0, d / 2.0 - 4.0, Some(mix(CORALLO_CHIARO, CORALLO, 0.3)), None);
    f.icon("M12 7v6M12 17v.1", cx - 19.0, cy - 19.0, 38.0, WHITE);
    let mut ty = y + 30.0 + d + 14.0;
    f.p.text(&crate::i18n::tr_string("L'ultima volta Cedro si è chiuso di colpo"), x + 20.0, ty, w - 40.0, 32.0, 22.0, BOLD, pal.text, Align::Center);
    ty += 40.0;
    let t = crate::nametemplate::local(c.quando);
    let testo = crate::i18n::tr_string(&format!("Era il {:02}/{:02} alle {:02}:{:02}. La segnalazione è già pronta con il punto dell'errore: ti basta mandarla, se vuoi aggiungi due righe.", t.day, t.month, t.hour, t.minute));
    f.para(&crate::i18n::lit(&testo), x + 40.0, ty, w - 80.0, 15.0, SANS, pal.muted, 1.4, 3);
    let by = y + h - 64.0;
    f.button((cx - 210.0, by, 200.0, 46.0), "No, grazie", None, 15.5, Act::Segnala(SegAct::CrashNo));
    let r = (cx + 10.0, by, 200.0, 46.0);
    let act = Act::Segnala(SegAct::CrashGuarda);
    let t = f.hover_t(&act, true);
    f.p.shadow(r.0, r.1, r.2, r.3, 10.0, 8.0, 0.3, 4.0);
    f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 10.0, mix(CORALLO, WHITE, 0.06 * (1.0 - t)), mix(CORALLO_CHIARO, CORALLO, 0.25 * t));
    f.p.text(&crate::i18n::tr_string("Guarda e manda"), r.0, r.1, r.2, r.3, 16.0, BOLD, WHITE, Align::Center);
    f.focus_ring(r, 10.0, &act);
    f.hit(r, act);
}
