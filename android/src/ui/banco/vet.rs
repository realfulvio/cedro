//! Vetrini sul telefono (la tessera «Vetrini» del banco): il vetrino a tutto schermo, col dito. Si trascina per
//! spostarsi, due dita ingrandiscono fino ai pixel dello scanner, la panoramica in alto a sinistra salta da un
//! punto all'altro, in basso la barra di scala. «Annotazioni» accende le regioni di QuPath per classe e un tocco
//! su una regione dà area e perimetro. «Salva» apre il foglio: la vista, un'area, la figura con la barra di
//! scala, le misure. Le tessere le legge il visore del computer (`cedro::ui::vetrino`), in un thread di fondo;
//! i file li scrive il processo lavoro (`cedro::vetrino_vista`). Il vetrino intero resta al computer.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use cedro::qupath::{self, Annotazioni, Forma as Fq, Oggetto};
use cedro::svs::Slide;
use cedro::ui::gfx::{Align, Image, Painter, Weight};
use cedro::ui::theme::mix;
use cedro::ui::vetrino::{da_rgb, livello_per, Misure, Vetrino, Vista as VistaVet, TESSERA, Z_MAX};
use cedro::vetrino_vista as vv;

use super::{colore, icona_grad, BanAz, Cornice, Rgb, BIANCO, ICO_IMG, ICO_INFO, ICO_PC, ICO_PIU, ICO_SALVA, ICO_XLS, TESTA};
use crate::ui::casa::telefono::{altezza_a, testo_a};
use crate::ui::{App, Azione, Effetto, Forma, Sorgente, R};

const ICO_LAYERS: &str = "M12 3l9 5-9 5-9-5zM3 13l9 5 9-5";
const ICO_CROP: &str = "M6 2v16h16M2 6h16v16";
const ICO_FIG: &str = "M4 5h16v14H4zM8 15v-4M12 15V8M16 15v-6";
const ICO_MENO: &str = "M5 12h14";

/// Il vetro: dove il vetrino non ha tessuto.
const VETRO: Rgb = (0xEE, 0xE6, 0xF0);
/// L'inchiostro su fondo chiaro e il vetro scuro dei comandi sopra il visore.
const INCHIOSTRO: Rgb = (0x2B, 0x1F, 0x38);
const SCURO: Rgb = (0x12, 0x0D, 0x18);
const CHIARO: Rgb = (0xF4, 0xEE, 0xFA);
/// Il riquadro della panoramica (come l'anteprima: 86 × 104).
const MAPPA: (f32, f32) = (86.0, 104.0);
/// Quanto ingrandiscono + e −.
const PASSO: f32 = 1.6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VetAz {
    Piu,
    Meno,
    Intero,
    /// Vetrino, Etichetta, Dati.
    Scheda(u8),
    /// Accende o spegne le regioni di QuPath.
    Annotazioni,
    /// Accende o spegne una classe.
    Classe(u8),
    /// Sceglie il file .geojson delle annotazioni.
    Geojson,
    /// Apre o chiude il foglio «Salva da questo vetrino».
    Salva,
    Opzione(u8),
    Formato(u8),
    /// Il pulsante grande del foglio.
    Fai,
    /// Il riquadro disegnato col dito: via, oppure si salva.
    AreaAnnulla,
    AreaSalva,
    ChiudiBolla,
}

#[derive(Clone, Copy, Debug)]
enum Gesto {
    Trascina { x0: f32, y0: f32, cx0: f32, cy0: f32, mosso: bool },
    Mappa,
    /// Il riquadro dell'area: l'angolo da cui si è partiti, in pixel del vetrino.
    Area { ancora: (f64, f64) },
    /// Due dita hanno appena finito: quella rimasta non fa niente finché non si alza.
    Ignora,
}

/// Cosa dice il tocco su una regione.
#[derive(Clone, Debug)]
pub struct Bolla {
    pub classe: String,
    pub colore: Rgb,
    pub riga: String,
    pub nota: String,
}

/// Quello che il thread di fondo legge in più: miniatura, etichetta, foto del vetrino, le righe dei dati.
#[derive(Default)]
pub struct Extra {
    pub miniatura: Option<Image>,
    pub etichetta: Option<Image>,
    pub foto: Option<Image>,
    pub righe: Vec<(String, String)>,
}

#[derive(Default)]
pub struct StatoVet {
    pub v: Option<Vetrino>,
    extra: Arc<Mutex<Option<Extra>>>,
    pub info: Option<Arc<Extra>>,
    /// 0 Vetrino, 1 Etichetta, 2 Dati.
    pub scheda: u8,
    pub ann: bool,
    ann_arrivo: Arc<Mutex<Option<Result<Annotazioni, String>>>>,
    ann_cerca: bool,
    pub regioni: Option<Arc<Annotazioni>>,
    pub ann_errore: Option<String>,
    pub spente: HashSet<String>,
    pub foglio: bool,
    pub opzione: u8,
    pub formato: u8,
    /// Il riquadro dell'area si disegna col dito, e quello già disegnato (pixel del vetrino).
    pub scegli_area: bool,
    pub area_sel: Option<[f64; 4]>,
    pub bolla: Option<Bolla>,
    gesto: Option<Gesto>,
    pizzico: Option<(f32, (f32, f32))>,
    /// Il riquadro del visore nell'ultimo fotogramma, la panoramica e i comandi sopra il visore.
    pub riquadro: R,
    mappa: R,
    mappa_img: R,
    sopra: Vec<R>,
    mpp: Option<f32>,
}

fn dentro(r: R, x: f32, y: f32) -> bool {
    x >= r.0 && x <= r.0 + r.2 && y >= r.1 && y <= r.1 + r.3
}

/// «2,5×» con la virgola, o la percentuale se l'ingrandimento non si sa.
pub fn valore(m: &Misure, z: f32) -> String {
    match m.ingr0() {
        Some(i0) => {
            let x = i0 * z;
            let s = if x >= 10.0 { format!("{x:.0}") } else { format!("{x:.1}").trim_end_matches(".0").to_string() };
            format!("{}×", s.replace('.', ","))
        }
        None => format!("{:.0}%", z * 100.0),
    }
}

fn virgola(v: f64, cifre: usize) -> String {
    format!("{v:.cifre$}").replace('.', ",")
}

/// Quanti pixel avrebbe in uscita la zona (pixel del livello pieno) e di quanto il motore la riduce: dal primo livello
/// in cui sta nel limite (1 = a piena risoluzione, 4 = a un quarto, cioè un 20× esce a 5×).
fn livello_zona(m: &Misure, zona: [f64; 4]) -> (u64, f64) {
    let (w0, _) = m.pieno();
    let (dx, dy) = ((zona[2] - zona[0]).max(1.0), (zona[3] - zona[1]).max(1.0));
    let (mut px, mut rid) = (0, 1.0);
    for (lw, _) in &m.livelli {
        let r = w0 as f64 / (*lw).max(1) as f64;
        px = ((dx / r) * (dy / r)) as u64;
        rid = r;
        if px <= vv::MAX_PIXEL {
            break;
        }
    }
    (px, rid)
}

fn pixel_zona(m: &Misure, zona: [f64; 4]) -> u64 {
    livello_zona(m, zona).0
}

/// L'ingrandimento a cui esce l'area: quello del vetrino diviso per la riduzione (se si sa).
fn ingr_area(m: &Misure, zona: [f64; 4]) -> Option<(String, bool)> {
    let (_, rid) = livello_zona(m, zona);
    m.ingr0().map(|i| (virgola((i as f64 / rid).max(0.1), if (i as f64 / rid).fract().abs() < 0.05 || i as f64 / rid >= 10.0 { 0 } else { 1 }), rid > 1.05))
}

fn stima(m: &Misure, zona: [f64; 4], byte_px: f64) -> String {
    // I vetrini hanno molto vuoto, che si comprime: la stima è un massimo, il file spesso è molto più piccolo.
    format!("{} {}", cedro::i18n::tr_string("fino a"), cedro::size_words((pixel_zona(m, zona) as f64 * byte_px) as u64))
}

/// Il sotto-titolo della testata: «Vetrino · 40× · 0,23 µm/px».
fn riga_sotto(m: &Misure) -> String {
    let mut s = cedro::i18n::tr_string("Vetrino");
    if let Some(i) = m.ingr0() {
        s.push_str(&format!(" · {}×", virgola(i as f64, if i.fract().abs() < 0.05 { 0 } else { 1 })));
    }
    match m.mpp.filter(|v| *v > 0.0) {
        Some(mpp) => s.push_str(&format!(" · {} µm/px", virgola(mpp as f64, if mpp < 1.0 { 2 } else { 1 }))),
        None => {
            let (w, h) = m.pieno();
            s.push_str(&format!(" · {} × {} px", super::intero(w as usize), super::intero(h as usize)));
        }
    }
    s
}

/// L'inizio del file letto in un thread: la miniatura per sotto, l'etichetta, la foto e le righe dei dati.
fn leggi_extra(path: &Path) -> Extra {
    let mut e = Extra::default();
    let Ok(s) = Slide::open(path) else { return e };
    e.miniatura = s.preview(path, 1024).ok().and_then(|i| da_rgb(&i));
    e.etichetta = s.label.and_then(|i| s.read_extra(path, i).ok()).and_then(|i| da_rgb(&i));
    e.foto = s.macro_image.and_then(|i| s.read_extra(path, i).ok()).and_then(|i| da_rgb(&i));
    let tr = cedro::i18n::tr_string;
    let (w, h) = (s.full().width, s.full().height);
    e.righe.push((tr("Formato"), s.summary(false)));
    e.righe.push((tr("Dimensioni"), format!("{} × {} px", super::intero(w as usize), super::intero(h as usize))));
    e.righe.push((tr("Livelli"), s.levels.len().to_string()));
    if let Some(m) = s.magnification {
        e.righe.push((tr("Ingrandimento"), format!("{}×", virgola(m as f64, if m.fract().abs() < 0.05 { 0 } else { 1 }))));
    }
    if let Some(m) = s.mpp {
        e.righe.push((tr("Risoluzione"), format!("{} µm/px", virgola(m as f64, 3))));
    }
    e.righe.push((tr("Etichetta"), tr(if s.label.is_some() { "sì" } else { "no" })));
    e.righe.push((tr("Foto del vetrino"), tr(if s.macro_image.is_some() { "sì" } else { "no" })));
    if let Ok(md) = std::fs::metadata(path) {
        e.righe.push((tr("File"), cedro::size_words(md.len())));
    }
    e
}

impl StatoVet {
    /// Apre il vetrino: il visore e il thread di fondo con miniatura, etichetta e dati.
    pub fn apri(path: &Path, sveglia: Arc<dyn Fn() + Send + Sync>) -> StatoVet {
        let s = StatoVet { v: Some(Vetrino::apri(path, sveglia.clone())), ..Default::default() };
        let (a, p) = (s.extra.clone(), path.to_path_buf());
        let _ = std::thread::Builder::new().name("vetrino-extra".into()).spawn(move || {
            let r = std::panic::catch_unwind(|| leggi_extra(&p)).unwrap_or_default();
            *a.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            sveglia();
        });
        s
    }

    pub fn misure(&self) -> Option<Misure> {
        self.v.as_ref()?.misure()
    }

    pub fn errore(&self) -> Option<String> {
        self.v.as_ref()?.errore()
    }

    /// Qualcosa sta ancora arrivando dai thread di fondo (tessere, miniatura, annotazioni): finché dura il disegno
    /// si rifà a ogni fotogramma, senza aspettare un tocco.
    pub fn in_attesa(&self) -> bool {
        let tessere = self.v.as_ref().is_some_and(|v| v.occupato());
        let extra = self.v.is_some() && self.info.is_none();
        let annotazioni = self.ann && self.ann_cerca && self.regioni.is_none() && self.ann_errore.is_none();
        tessere || extra || annotazioni
    }

    /// Prende quello che i thread di fondo hanno finito (extra e annotazioni).
    pub fn ricevi(&mut self) {
        if self.info.is_none() {
            let r = self.extra.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(e) = r {
                self.info = Some(Arc::new(e));
            }
        }
        let r = self.ann_arrivo.lock().unwrap_or_else(|e| e.into_inner()).take();
        match r {
            Some(Ok(a)) => {
                self.ann_errore = None;
                self.regioni = Some(Arc::new(a));
            }
            Some(Err(e)) => {
                self.regioni = None;
                self.ann_errore = Some(e);
            }
            None => {}
        }
        if self.mpp.is_none() {
            self.mpp = self.misure().and_then(|m| m.mpp).filter(|v| *v > 0.0);
        }
    }

    /// Cerca le annotazioni accanto al vetrino (in un thread: un GeoJSON può essere grosso).
    pub fn cerca_annotazioni(&mut self, vetrino: &Path, sveglia: Arc<dyn Fn() + Send + Sync>) {
        self.ann_cerca = true;
        self.ann_errore = None;
        let (a, p) = (self.ann_arrivo.clone(), vetrino.to_path_buf());
        let _ = std::thread::Builder::new().name("annotazioni".into()).spawn(move || {
            let r = match qupath::abbinate(&p) {
                Some(g) => qupath::leggi(&g),
                None => Err(cedro::i18n::tr_string("Nessuna annotazione di QuPath accanto al vetrino.")),
            };
            *a.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            sveglia();
        });
    }

    /// Lo zoom e il centro dell'ultima volta che si è disegnato.
    fn vista(&self) -> Option<VistaVet> {
        self.v.as_ref().map(|v| *v.vista.borrow())
    }

    /// Un punto dello schermo, in pixel del vetrino.
    fn a_vetrino(&self, x: f32, y: f32) -> Option<(f64, f64)> {
        let vs = self.vista()?;
        let z = vs.z.max(1e-6);
        let (mx, my) = (vs.zona.0 + vs.zona.2 / 2.0, vs.zona.1 + vs.zona.3 / 2.0);
        Some(((vs.cx + (x - mx) / z) as f64, (vs.cy + (y - my) / z) as f64))
    }

    /// Quello che si vede, in pixel del vetrino (x0, y0, x1, y1).
    pub fn zona_attuale(&self) -> Option<[f64; 4]> {
        let m = self.misure()?;
        let vs = self.vista()?;
        let (w0, h0) = m.pieno();
        let (hw, hh) = (vs.zona.2 / 2.0 / vs.z.max(1e-6), vs.zona.3 / 2.0 / vs.z.max(1e-6));
        Some([(vs.cx - hw).max(0.0) as f64, (vs.cy - hh).max(0.0) as f64, (vs.cx + hw).min(w0) as f64, (vs.cy + hh).min(h0) as f64])
    }

    /// Tiene «Intero» acceso se lo zoom è quello che fa stare tutto.
    fn rimetti_intero(&self) {
        let (Some(v), Some(m)) = (self.v.as_ref(), self.misure()) else { return };
        let mut vs = v.vista.borrow_mut();
        let fit = Vetrino::intero(&m, vs.zona);
        if (vs.z - fit).abs() <= fit * 1e-3 {
            vs.intero = true;
            Vetrino::limita(&mut vs, &m);
        }
    }

    pub fn zoom(&self, k: f32) {
        let Some(v) = self.v.as_ref() else { return };
        let r = self.riquadro;
        v.zoom_a(k, r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    }

    fn mappa_a(&mut self, x: f32, y: f32) {
        let (Some(v), Some(m)) = (self.v.as_ref(), self.misure()) else { return };
        let (w0, h0) = m.pieno();
        let r = self.mappa_img;
        if r.2 <= 0.0 || r.3 <= 0.0 {
            return;
        }
        let (fx, fy) = (((x - r.0) / r.2).clamp(0.0, 1.0), ((y - r.1) / r.3).clamp(0.0, 1.0));
        v.centra(fx * w0, fy * h0);
        self.bolla = None;
    }

    // ---------------------------------------------------------------- dito

    /// Il dito giù sul visore. Falso se non è per il visore (un pulsante, o il visore non c'è).
    pub fn giu(&mut self, x: f32, y: f32) -> bool {
        if self.scheda != 0 || self.foglio || self.misure().is_none() || !dentro(self.riquadro, x, y) || self.sopra.iter().any(|r| dentro(*r, x, y)) {
            return false;
        }
        if dentro(self.mappa, x, y) {
            self.gesto = Some(Gesto::Mappa);
            self.mappa_a(x, y);
            return true;
        }
        if self.scegli_area {
            if let Some(a) = self.a_vetrino(x, y) {
                self.gesto = Some(Gesto::Area { ancora: a });
                self.area_sel = None;
            }
            return true;
        }
        let Some(vs) = self.vista() else { return false };
        self.gesto = Some(Gesto::Trascina { x0: x, y0: y, cx0: vs.cx, cy0: vs.cy, mosso: false });
        true
    }

    pub fn muovi(&mut self, x: f32, y: f32) -> bool {
        let Some(g) = self.gesto else { return false };
        match g {
            Gesto::Trascina { x0, y0, cx0, cy0, mosso } => {
                let (dx, dy) = (x - x0, y - y0);
                if !mosso && dx.abs() + dy.abs() < 8.0 {
                    return true;
                }
                let z = self.vista().map(|v| v.z).unwrap_or(1.0).max(1e-6);
                if let Some(v) = self.v.as_ref() {
                    v.centra(cx0 - dx / z, cy0 - dy / z);
                }
                self.bolla = None;
                self.gesto = Some(Gesto::Trascina { x0, y0, cx0, cy0, mosso: true });
            }
            Gesto::Mappa => self.mappa_a(x, y),
            Gesto::Area { ancora } => {
                if let Some((px, py)) = self.a_vetrino(x, y) {
                    self.area_sel = Some([ancora.0.min(px), ancora.1.min(py), ancora.0.max(px), ancora.1.max(py)]);
                }
            }
            Gesto::Ignora => {}
        }
        true
    }

    /// Il dito su: un tocco senza movimento su una regione dà le sue misure. Vero se il dito era del visore.
    pub fn su(&mut self) -> bool {
        let Some(g) = self.gesto.take() else { return false };
        if let Gesto::Trascina { x0, y0, mosso: false, .. } = g {
            self.tocco(x0, y0);
        }
        true
    }

    /// Due dita: la distanza ingrandisce, il punto in mezzo resta sotto le dita e spostandolo si sposta il vetrino.
    pub fn pizzico(&mut self, a: (f32, f32), b: (f32, f32), fine: bool) {
        if fine {
            self.pizzico = None;
            if self.gesto.is_some() {
                self.gesto = Some(Gesto::Ignora);
            }
            return;
        }
        let d = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt().max(24.0);
        let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        if let (Some((d0, m0)), Some(v)) = (self.pizzico, self.v.as_ref()) {
            v.zoom_a(d / d0, mid.0, mid.1);
            let (z, cx, cy) = {
                let vs = v.vista.borrow();
                (vs.z.max(1e-6), vs.cx, vs.cy)
            };
            if (mid.0 - m0.0).abs() + (mid.1 - m0.1).abs() > 0.5 {
                v.centra(cx - (mid.0 - m0.0) / z, cy - (mid.1 - m0.1) / z);
            }
            self.rimetti_intero();
        }
        self.pizzico = Some((d, mid));
        self.gesto = Some(Gesto::Ignora);
        self.bolla = None;
    }

    /// Il visore vuole due dita.
    pub fn vuole_due_dita(&self) -> bool {
        self.scheda == 0 && !self.foglio && self.misure().is_some()
    }

    /// Un tocco sul visore: la regione sotto il dito, la più piccola, con area e perimetro.
    fn tocco(&mut self, x: f32, y: f32) {
        self.bolla = None;
        if !self.ann {
            return;
        }
        let (Some(a), Some((px, py))) = (self.regioni.clone(), self.a_vetrino(x, y)) else { return };
        let o: Option<&Oggetto> = a
            .oggetti
            .iter()
            .filter(|o| !self.spente.contains(o.classe_o()) && o.area_px() > 0.0 && o.contiene((px, py)))
            .min_by(|a, b| a.area_px().total_cmp(&b.area_px()));
        let Some(o) = o else { return };
        let c = o.colore_o();
        let tr = cedro::i18n::tr;
        let (area, per, nota) = match self.mpp {
            Some(m) => {
                let m = m as f64;
                let um = o.lunghezza_px() * m;
                let mm2 = o.area_px() * m * m / 1e6;
                (
                    // Una regione minuscola si dice in µm², non in «0,00 mm²».
                    if mm2 >= 0.01 { format!("{} mm²", virgola(mm2, 2)) } else { format!("{} µm²", super::intero((o.area_px() * m * m).round() as usize)) },
                    if um >= 1000.0 { format!("{} mm", virgola(um / 1000.0, 1)) } else { format!("{um:.0} µm") },
                    format!("{} {} µm/px.", tr("Misurata sul vetrino a"), virgola(m, if m < 1.0 { 2 } else { 1 })),
                )
            }
            None => (
                format!("{} px²", super::intero(o.area_px() as usize)),
                format!("{} px", super::intero(o.lunghezza_px() as usize)),
                cedro::i18n::tr_string("Il vetrino non dice la risoluzione: misure in pixel."),
            ),
        };
        self.bolla = Some(Bolla { classe: o.classe_o().to_string(), colore: (c[0], c[1], c[2]), riga: format!("{} {area} · {} {per}", tr("Area"), tr("perimetro")), nota });
    }
}

// -------------------------------------------------------------------- disegno

/// Il colore dello sfondo del banco in un punto: il bagliore parte da in alto a sinistra e sfuma.
fn fondo_in(k: &Cornice, w: f32, x: f32, y: f32) -> Rgb {
    let t = (x.hypot(y) / (w * 1.3)).clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    let a = (1.0 - s) * (1.0 - s);
    mix(k.frame, k.frame_hi, a)
}

/// Gli angoli fuori dal riquadro arrotondato, ridipinti col fondo (le tessere sono quadrate).
fn angoli(p: &mut Painter, k: &Cornice, w: f32, r: R, raggio: f32) {
    let c = raggio * 0.5523;
    for (cx, cy, sx, sy) in [(r.0, r.1, 1.0, 1.0), (r.0 + r.2, r.1, -1.0, 1.0), (r.0, r.1 + r.3, 1.0, -1.0), (r.0 + r.2, r.1 + r.3, -1.0, -1.0)] {
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(cx, cy);
        pb.line_to(cx + sx * raggio, cy);
        pb.cubic_to(cx + sx * (raggio - c), cy, cx, cy + sy * (raggio - c), cx, cy + sy * raggio);
        pb.close();
        if let Some(path) = pb.finish() {
            p.fill_path(&path, fondo_in(k, w, cx + sx * raggio * 0.4, cy + sy * raggio * 0.4), 1.0, false);
        }
    }
}

/// Le regioni di QuPath sul vetrino: poligoni velati e contornati col colore della classe, linee e punti.
fn disegna_regioni(p: &mut Painter, a: &Annotazioni, spente: &HashSet<String>, t: (f32, f32, f32), r: R) {
    let (sx, sy, z) = t;
    let porta = |q: &(f64, f64)| (sx + q.0 as f32 * z, sy + q.1 as f32 * z);
    for o in &a.oggetti {
        if spente.contains(o.classe_o()) {
            continue;
        }
        let b = o.riquadro();
        let (x0, y0) = porta(&(b.0, b.1));
        let (x1, y1) = porta(&(b.2, b.3));
        if x1 < r.0 - 8.0 || y1 < r.1 - 8.0 || x0 > r.0 + r.2 + 8.0 || y0 > r.1 + r.3 + 8.0 {
            continue;
        }
        let c = o.colore_o();
        let c = (c[0], c[1], c[2]);
        let contorno = |p: &mut Painter, path: &tiny_skia::Path| {
            p.stroke_path(path, (0x1E, 0x14, 0x24), 3.2);
            p.stroke_path(path, c, 2.0);
        };
        match &o.forma {
            Fq::Poligoni(pol) => {
                if (x1 - x0).max(y1 - y0) < 1.5 {
                    p.disc_a((x0 + x1) / 2.0, (y0 + y1) / 2.0, 1.5, c, 0.9);
                    continue;
                }
                let mut pb = tiny_skia::PathBuilder::new();
                for anello in pol.iter().flatten() {
                    for (i, q) in anello.iter().enumerate() {
                        let (x, y) = porta(q);
                        if i == 0 {
                            pb.move_to(x, y);
                        } else {
                            pb.line_to(x, y);
                        }
                    }
                    pb.close();
                }
                if let Some(path) = pb.finish() {
                    p.fill_path(&path, c, 0.18, true);
                    contorno(p, &path);
                }
            }
            Fq::Linee(linee) => {
                let mut pb = tiny_skia::PathBuilder::new();
                for l in linee {
                    for (i, q) in l.iter().enumerate() {
                        let (x, y) = porta(q);
                        if i == 0 {
                            pb.move_to(x, y);
                        } else {
                            pb.line_to(x, y);
                        }
                    }
                }
                if let Some(path) = pb.finish() {
                    contorno(p, &path);
                }
            }
            Fq::Punti(punti) => {
                for q in punti {
                    let (x, y) = porta(q);
                    if x < r.0 - 8.0 || y < r.1 - 8.0 || x > r.0 + r.2 + 8.0 || y > r.1 + r.3 + 8.0 {
                        continue;
                    }
                    p.disc_a(x, y, 6.0, (0x1E, 0x14, 0x24), 0.55);
                    p.disc_a(x, y, 4.5, c, 0.95);
                    p.disc_a(x, y, 1.6, BIANCO, 0.9);
                }
            }
        }
    }
}

/// Un comando tondo sul vetro scuro del visore (più, meno).
fn tasto_vetro(p: &mut Painter, hits: &mut Vec<(R, Azione)>, sopra: &mut Vec<R>, r: R, icona: Option<&str>, testo: &str, az: Azione, premuto: bool, forte: bool) {
    let a = if premuto { 0.24 } else if forte { 0.14 } else { 0.10 };
    p.rrect_a(r.0, r.1, r.2, r.3, (r.3.min(r.2)) / 2.0, BIANCO, a);
    if let Some(i) = icona {
        let s = 18.0;
        p.icon(i, r.0 + (r.2 - s) / 2.0, r.1 + (r.3 - s) / 2.0, s, CHIARO);
    } else {
        p.text(testo, r.0, r.1, r.2, r.3, 11.0, Weight::Bold, CHIARO, Align::Center);
    }
    hits.push((r, az));
    sopra.push(r);
}

/// Disegna il vetrino nel riquadro: sotto la miniatura, poi le tessere del livello giusto, poi le regioni.
fn disegna_vetrino(p: &mut Painter, v: &Vetrino, m: &Misure, thumb: Option<&Image>, regioni: Option<(&Annotazioni, &HashSet<String>)>, r: R) {
    let (w0, h0) = m.pieno();
    let (z, cx, cy) = {
        let mut vs = v.vista.borrow_mut();
        vs.r = r;
        vs.zona = r;
        Vetrino::limita(&mut vs, m);
        (vs.z, vs.cx, vs.cy)
    };
    let (sx, sy) = (r.0 + r.2 / 2.0 - cx * z, r.1 + r.3 / 2.0 - cy * z);
    p.rrect(r.0, r.1, r.2, r.3, 17.0, Some(VETRO), None);
    p.push_clip(r.0, r.1, r.2, r.3);
    if let Some(img) = thumb {
        p.image_rect(img, sx, sy, w0 * z, h0 * z);
    }
    let dpr = p.scale;
    let lv = livello_per(m, z, dpr);
    let zona = |l: usize| -> Option<((u32, u32), (u32, u32), f32)> {
        let (lw, lh) = m.livelli[l];
        let d = w0 / lw.max(1) as f32;
        let k = z * d;
        let x0 = ((r.0 - sx) / k).max(0.0);
        let x1 = ((r.0 + r.2 - sx) / k).min(lw as f32);
        let y0 = ((r.1 - sy) / k).max(0.0);
        let y1 = ((r.1 + r.3 - sy) / k).min(lh as f32);
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        let t = TESSERA as f32;
        Some((((x0 / t) as u32, ((x1 - 0.5) / t) as u32), ((y0 / t) as u32, ((y1 - 0.5) / t) as u32), k))
    };
    let tessere = |p: &mut Painter, tiles: Vec<((usize, u32, u32), Image)>, k: f32| {
        for ((_, tx, ty), img) in tiles {
            // Ai pixel interi dello schermo: fra una tessera e l'altra non resta una riga di fondo.
            let snap = |q: f32| (q * dpr).round() / dpr;
            let x = snap(sx + (tx * TESSERA) as f32 * k);
            let y = snap(sy + (ty * TESSERA) as f32 * k);
            let x2 = snap(sx + (tx * TESSERA + img.w) as f32 * k);
            let y2 = snap(sy + (ty * TESSERA + img.h) as f32 * k);
            p.image_rect(&img, x, y, x2 - x, y2 - y);
        }
    };
    for l in ((lv + 1)..m.livelli.len().min(lv + 3)).rev() {
        if let Some((c, rr, k)) = zona(l) {
            let pronte = v.pronte(l, c, rr);
            tessere(p, pronte, k);
        }
    }
    if let Some(((c0, c1), (r0, r1), k)) = zona(lv) {
        let (mx, my) = ((c0 + c1) as f32 / 2.0, (r0 + r1) as f32 / 2.0);
        let mut chieste: Vec<(usize, u32, u32)> = (r0..=r1).flat_map(|ty| (c0..=c1).map(move |tx| (lv, tx, ty))).collect();
        chieste.sort_by(|a, b| {
            let da = (a.1 as f32 - mx).powi(2) + (a.2 as f32 - my).powi(2);
            let db = (b.1 as f32 - mx).powi(2) + (b.2 as f32 - my).powi(2);
            da.total_cmp(&db)
        });
        let pronte = v.tessere(&chieste, &[]);
        tessere(p, pronte, k);
    }
    if let Some((a, spente)) = regioni {
        disegna_regioni(p, a, spente, (sx, sy, z), r);
    }
    p.pop_clip();
}

impl App {
    /// Il visore dei vetrini: la testata col «Salva», il vetrino, in basso le schede e le annotazioni.
    pub(super) fn disegna_vet(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        if let Some(b) = self.banco.as_mut() {
            b.vet.ricevi();
            // Le annotazioni si cercano la prima volta che si accendono.
            if b.vet.ann && !b.vet.ann_cerca {
                if let Some(a) = b.aperto.as_ref() {
                    let (path, sv) = (a.path.clone(), self.sveglia.clone());
                    b.vet.cerca_annotazioni(&path, sv);
                }
            }
        }
        let Some(b) = self.banco.as_ref() else { return };
        let nome = b.aperto.as_ref().map(|a| a.nome.clone()).unwrap_or_default();
        let m = b.vet.misure();
        let sotto = m.as_ref().map(riga_sotto).unwrap_or_default();
        let con_salva = m.is_some() && b.vet.errore().is_none();
        // La testata: indietro, il nome, «Salva» e Condividi.
        let salva_w = p.measure("Salva", 13.5, Weight::Bold) + 16.0 + 5.0 + 26.0;
        self.testata_con(p, w, k, &nome, &sotto, true, if con_salva { salva_w + 6.0 } else { 0.0 });
        if con_salva {
            let (x, y) = (w - 52.0 - salva_w, (TESTA - 36.0) / 2.0);
            let az = Azione::Banco(BanAz::Vet(VetAz::Salva));
            let prem = self.premuto == Some(az);
            p.shadow_pieno(x, y, salva_w, 36.0, 18.0, 8.0, 0.35, 6.0);
            p.rrect_vgrad(x, y, salva_w, 36.0, 18.0, mix((0x6F, 0xB0, 0xFF), BIANCO, if prem { 0.2 } else { 0.0 }), (0x25, 0x63, 0xB8));
            p.icon(ICO_SALVA, x + 13.0, y + 10.0, 16.0, BIANCO);
            p.text("Salva", x + 13.0 + 21.0, y, salva_w - 34.0, 36.0, 13.5, Weight::Bold, BIANCO, Align::Left);
            self.colpi.push((Forma::R((x, y, salva_w, 36.0)), az));
        }
        // Il vetrino non si apre: lo dice e lascia scegliere un altro file.
        if let Some(e) = self.banco.as_ref().and_then(|b| b.vet.errore()) {
            self.vet_errore(p, w, h, k, &e);
            return;
        }
        let premuto = self.premuto;
        let (scheda, ann, foglio, scegli_area) = self.banco.as_ref().map(|b| (b.vet.scheda, b.vet.ann, b.vet.foglio, b.vet.scegli_area)).unwrap_or((0, false, false, false));
        // In basso: le schede e «Annotazioni», e se servono le classi.
        let bar_h = 34.0;
        let chip_righe = if ann && scheda == 0 { self.vet_chip_righe(p, w) } else { 0 };
        let ann_h = if ann && scheda == 0 { 7.0 + chip_righe as f32 * 30.0 } else { 8.0 };
        let area = (8.0, TESTA, w - 16.0, (h - TESTA - 8.0 - bar_h - ann_h - 8.0).max(160.0));
        if let Some(b) = self.banco.as_mut() {
            b.area = if scheda == 0 { area } else { (0.0, 0.0, 0.0, 0.0) };
            b.vet.riquadro = area;
        }
        let mut hits: Vec<(R, Azione)> = Vec::new();
        match scheda {
            1 => self.vet_etichetta(p, k, area),
            2 => self.vet_dati(p, k, area),
            _ => {
                let Some(b) = self.banco.as_mut() else { return };
                b.vet.visore(p, k, w, area, premuto, scegli_area, &mut hits);
            }
        }
        for (r, a) in hits {
            self.colpi.push((Forma::R(r), a));
        }
        self.vet_barra(p, k, area.1 + area.3 + 8.0, w, scheda, ann, premuto);
        if ann && scheda == 0 {
            self.vet_chips(p, k, area.1 + area.3 + 8.0 + bar_h + 7.0, w, premuto);
        }
        if foglio {
            self.vet_foglio(p, w, h, k);
        }
    }

    fn vet_errore(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice, e: &str) {
        let x = 20.0;
        let mut y = h * 0.3;
        icona_grad(p, w / 2.0 - 23.0, y, 46.0, colore::VET.0, colore::VET.1, ICO_INFO);
        y += 62.0;
        y += testo_a(p, "Questo vetrino non si apre", x, y, w - 40.0, 17.0, Weight::Bold, k.ink, 22.0, 0) + 6.0;
        y += testo_a(p, &cedro::i18n::lit(e), x, y, w - 40.0, 13.5, Weight::Regular, k.muted, 19.0, 0) + 18.0;
        let bw = w - 40.0;
        let az = Azione::Banco(BanAz::Scegli);
        p.rrect(x, y, bw, 48.0, 13.0, Some(mix(k.frame, BIANCO, if self.premuto == Some(az) { 0.16 } else { 0.08 })), Some((k.line, 1.0)));
        p.text("Scegli un altro file", x, y, bw, 48.0, 14.5, Weight::Bold, k.ink, Align::Center);
        self.colpi.push((Forma::R((x, y, bw, 48.0)), az));
    }

    /// Quante righe di classi servono (al massimo due).
    fn vet_chip_righe(&self, p: &Painter, w: f32) -> usize {
        let Some(b) = self.banco.as_ref() else { return 1 };
        let Some(a) = b.vet.regioni.as_ref() else { return 1 };
        let mut righe = 1;
        let mut x = 10.0;
        for c in a.classi(None) {
            let cw = p.measure(&cedro::i18n::lit(&c.nome), 12.0, Weight::Bold) + 31.0;
            if x + cw > w - 10.0 {
                righe += 1;
                x = 10.0;
            }
            x += cw + 5.0;
        }
        righe.min(2)
    }

    /// Le schede Vetrino / Etichetta / Dati e il pulsante «Annotazioni».
    #[allow(clippy::too_many_arguments)]
    fn vet_barra(&mut self, p: &mut Painter, _k: &Cornice, y: f32, w: f32, scheda: u8, ann: bool, premuto: Option<Azione>) {
        let nomi = ["Vetrino", "Etichetta", "Dati"];
        let larghi: Vec<f32> = nomi.iter().map(|n| p.measure(n, 12.5, Weight::Bold) + 22.0).collect();
        let tot: f32 = larghi.iter().sum();
        p.rrect_a(10.0, y, tot + 6.0, 34.0, 17.0, BIANCO, 0.10);
        let mut x = 13.0;
        for (i, n) in nomi.iter().enumerate() {
            let on = i as u8 == scheda;
            let az = Azione::Banco(BanAz::Vet(VetAz::Scheda(i as u8)));
            if on {
                p.rrect(x, y + 3.0, larghi[i], 28.0, 14.0, Some(BIANCO), None);
            } else if premuto == Some(az) {
                p.rrect_a(x, y + 3.0, larghi[i], 28.0, 14.0, BIANCO, 0.12);
            }
            p.text(n, x, y + 3.0, larghi[i], 28.0, 12.5, Weight::Bold, if on { (0x20, 0x17, 0x29) } else { (0xD9, 0xD0, 0xE6) }, Align::Center);
            self.colpi.push((Forma::R((x - 2.0, y - 4.0, larghi[i] + 4.0, 42.0)), az));
            x += larghi[i];
        }
        // «Annotazioni», a destra.
        let aw = p.measure("Annotazioni", 12.5, Weight::Bold) + 16.0 + 5.0 + 22.0;
        let ax = w - 10.0 - aw;
        let az = Azione::Banco(BanAz::Vet(VetAz::Annotazioni));
        if ann {
            p.rrect(ax, y, aw, 34.0, 17.0, Some(BIANCO), None);
        } else {
            p.rrect_a(ax, y, aw, 34.0, 17.0, BIANCO, if premuto == Some(az) { 0.2 } else { 0.10 });
        }
        let ink = if ann { (0x20, 0x17, 0x29) } else { CHIARO };
        p.icon(ICO_LAYERS, ax + 11.0, y + 9.0, 16.0, ink);
        p.text("Annotazioni", ax + 32.0, y, aw - 36.0, 34.0, 12.5, Weight::Bold, ink, Align::Left);
        self.colpi.push((Forma::R((ax - 4.0, y - 4.0, aw + 8.0, 42.0)), az));
    }

    /// Le classi di QuPath come pillole accendibili; senza annotazioni, come sceglierle.
    fn vet_chips(&mut self, p: &mut Painter, k: &Cornice, y: f32, w: f32, premuto: Option<Azione>) {
        let Some(b) = self.banco.as_ref() else { return };
        let Some(a) = b.vet.regioni.clone() else {
            // Nessuna annotazione: la ragione e il modo di sceglierle.
            let msg = b.vet.ann_errore.clone().unwrap_or_else(|| cedro::i18n::tr_string("Cerco le annotazioni…"));
            let cerca = b.vet.ann_errore.is_some();
            let bw = p.measure("Scegli il .geojson", 12.0, Weight::Bold) + 24.0;
            let tw = if cerca { w - 20.0 - bw - 8.0 } else { w - 20.0 };
            let t = p.ellipsize(&cedro::i18n::lit(&msg), 11.5, Weight::Semibold, tw);
            p.text(&cedro::i18n::lit(&t), 10.0, y, tw, 26.0, 11.5, Weight::Semibold, k.muted, Align::Left);
            if cerca {
                let az = Azione::Banco(BanAz::Vet(VetAz::Geojson));
                let x = w - 10.0 - bw;
                p.rrect(x, y, bw, 26.0, 13.0, Some(mix(colore::VET.0, BIANCO, if premuto == Some(az) { 0.2 } else { 0.0 })), None);
                p.text("Scegli il .geojson", x, y, bw, 26.0, 12.0, Weight::Bold, BIANCO, Align::Center);
                self.colpi.push((Forma::R((x - 4.0, y - 6.0, bw + 8.0, 40.0)), az));
            }
            return;
        };
        let classi = a.classi(None);
        let (mut x, mut yy, mut riga) = (10.0, y, 0);
        let mut nascoste = 0;
        for (i, c) in classi.iter().enumerate() {
            let nome = cedro::i18n::lit(&c.nome);
            let cw = p.measure(&nome, 12.0, Weight::Bold) + 31.0;
            if x + cw > w - 10.0 {
                riga += 1;
                x = 10.0;
                yy += 30.0;
            }
            if riga >= 2 {
                nascoste = classi.len() - i;
                break;
            }
            let on = !b.vet.spente.contains(&c.nome);
            let az = Azione::Banco(BanAz::Vet(VetAz::Classe(i as u8)));
            p.rrect_a(x, yy, cw, 26.0, 13.0, BIANCO, if premuto == Some(az) { 0.2 } else { 0.10 });
            let col = (c.colore[0], c.colore[1], c.colore[2]);
            p.rrect_a(x + 8.0, yy + 8.5, 9.0, 9.0, 3.0, col, if on { 1.0 } else { 0.4 });
            let tx = x + 22.0;
            let tc = if on { (0xED, 0xE6, 0xF7) } else { (0x9F, 0x93, 0xB4) };
            p.text(&nome, tx, yy, cw - 25.0, 26.0, 12.0, Weight::Bold, tc, Align::Left);
            if !on {
                let tw = p.measure(&nome, 12.0, Weight::Bold);
                p.line(tx, yy + 13.0, tx + tw, yy + 13.0, tc, 1.2);
            }
            self.colpi.push((Forma::R((x, yy - 2.0, cw, 30.0)), az));
            x += cw + 5.0;
        }
        if nascoste > 0 {
            let t = format!("+{nascoste}");
            p.text(&t, x, yy, 40.0, 26.0, 12.0, Weight::Bold, k.muted, Align::Left);
        } else if x + 120.0 < w - 10.0 {
            let t = cedro::i18n::tr_string("da QuPath · tocca una regione");
            let t = p.ellipsize(&cedro::i18n::lit(&t), 11.0, Weight::Semibold, w - 10.0 - x);
            p.text(&cedro::i18n::lit(&t), x + 2.0, yy, w - 10.0 - x, 26.0, 11.0, Weight::Semibold, k.muted, Align::Left);
        }
    }

    /// L'etichetta del vetrino (e la foto del vetrino) quando ci sono.
    fn vet_etichetta(&mut self, p: &mut Painter, k: &Cornice, area: R) {
        p.rrect(area.0, area.1, area.2, area.3, 17.0, Some((0x14, 0x12, 0x1A)), Some((k.line, 1.0)));
        let Some(info) = self.banco.as_ref().and_then(|b| b.vet.info.clone()) else {
            p.text("Sto leggendo il vetrino…", area.0, area.1, area.2, area.3, 14.0, Weight::Semibold, k.muted, Align::Center);
            return;
        };
        let immagini: Vec<(&Image, &str)> = [(info.etichetta.as_ref(), "Etichetta"), (info.foto.as_ref(), "Foto del vetrino")].into_iter().filter_map(|(i, n)| i.map(|i| (i, n))).collect();
        if immagini.is_empty() {
            testo_a(p, "Questo vetrino non ha l'etichetta né la foto del vetrino.", area.0 + 18.0, area.1 + area.3 * 0.4, area.2 - 36.0, 14.0, Weight::Semibold, k.muted, 20.0, 0);
            return;
        }
        let n = immagini.len() as f32;
        let hh = (area.3 - 16.0 - (n - 1.0) * 8.0) / n;
        for (i, (img, nome)) in immagini.iter().enumerate() {
            let y = area.1 + 8.0 + i as f32 * (hh + 8.0);
            p.image(img, area.0 + 8.0, y, area.2 - 16.0, hh, 10.0, cedro::ui::gfx::Fit::Contain);
            let tw = p.measure(nome, 10.5, Weight::Bold) + 14.0;
            p.rrect_a(area.0 + 14.0, y + 6.0, tw, 18.0, 6.0, (0, 0, 0), 0.55);
            p.text(nome, area.0 + 14.0, y + 6.0, tw, 18.0, 10.5, Weight::Bold, BIANCO, Align::Center);
        }
    }

    /// I dati del file: formato, misure, risoluzione, e le annotazioni se ci sono.
    fn vet_dati(&mut self, p: &mut Painter, k: &Cornice, area: R) {
        p.rrect(area.0, area.1, area.2, area.3, 17.0, Some(k.p_sf), Some((k.p_line, 1.0)));
        let Some(b) = self.banco.as_ref() else { return };
        let Some(info) = b.vet.info.clone() else {
            p.text("Sto leggendo il vetrino…", area.0, area.1, area.2, area.3, 14.0, Weight::Semibold, k.p_mut, Align::Center);
            return;
        };
        let mut righe = info.righe.clone();
        if let Some(a) = b.vet.regioni.as_ref() {
            righe.push((cedro::i18n::tr_string("Annotazioni"), qupath::frase(a)));
        }
        let (x, w) = (area.0 + 14.0, area.2 - 28.0);
        let mut y = area.1 + 12.0;
        for (i, (nome, val)) in righe.iter().enumerate() {
            if y > area.1 + area.3 - 30.0 {
                break;
            }
            let lw = (w * 0.34).min(120.0);
            p.text(&cedro::i18n::lit(nome), x, y, lw, 20.0, 12.0, Weight::Semibold, k.p_mut, Align::Left);
            let hh = testo_a(p, &cedro::i18n::lit(val), x + lw + 6.0, y + 1.0, w - lw - 6.0, 13.0, Weight::Bold, k.p_ink, 18.0, 3).max(20.0);
            y += hh + 8.0;
            if i + 1 < righe.len() {
                p.line(x, y - 4.0, x + w, y - 4.0, k.p_line, 1.0);
            }
        }
    }

    // ------------------------------------------------------------------ il foglio «Salva»

    #[allow(clippy::too_many_arguments)]
    fn vet_opzione(&mut self, p: &mut Painter, k: &Cornice, x: f32, y: f32, w: f32, i: u8, icona: &str, titolo: &str, sotto: &str, sz: &str, on: bool) -> f32 {
        let az = Azione::Banco(BanAz::Vet(VetAz::Opzione(i)));
        let szw = p.measure(&cedro::i18n::lit(sz), 11.5, Weight::Bold);
        let tw = w - 50.0 - szw - 22.0;
        let hs = altezza_a(p, sotto, 11.5, Weight::Semibold, tw, 14.5, 3);
        let hh = (10.0 + 18.0 + hs + 9.0).max(54.0);
        let fondo = if on { mix(k.p_sf, colore::VET.1, 0.16) } else if self.premuto == Some(az) { mix(k.p_alt, colore::VET.1, 0.1) } else { k.p_alt };
        p.rrect(x, y, w, hh, 12.0, Some(fondo), Some(if on { (colore::VET.0, 2.0) } else { (k.p_line, 1.0) }));
        icona_grad(p, x + 10.0, y + (hh - 30.0) / 2.0, 30.0, colore::VET.0, colore::VET.1, icona);
        p.text(titolo, x + 50.0, y + 8.0, tw, 20.0, 13.5, Weight::Bold, k.p_ink, Align::Left);
        testo_a(p, sotto, x + 50.0, y + 27.0, tw, 11.5, Weight::Semibold, k.p_mut, 14.5, 3);
        p.text(&cedro::i18n::lit(sz), x + w - szw - 11.0, y, szw + 2.0, hh, 11.5, Weight::Bold, colore::VET.0, Align::Left);
        self.colpi.push((Forma::R((x, y, w, hh)), az));
        hh
    }

    /// Il foglio che sale dal basso: cosa salvare da questo vetrino.
    fn vet_foglio(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        let Some(b) = self.banco.as_ref() else { return };
        let Some(m) = b.vet.misure() else { return };
        let (opz, formato, ann_ok) = (b.vet.opzione, b.vet.formato, b.vet.ann && b.vet.regioni.is_some());
        let zona = b.vet.zona_attuale().unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let z = b.vet.vista().map(|v| v.z).unwrap_or(1.0);
        let intero = b.vet.vista().is_some_and(|v| v.intero);
        let area_fatta = b.vet.area_sel.is_some();
        let dim = b.aperto.as_ref().and_then(|a| std::fs::metadata(&a.path).ok()).map(|md| md.len()).unwrap_or(0);
        let ingr = m.ingr0().map(|i| i.max(1.0)).map(|i| virgola(i as f64, 0));
        let (ml, mt, mr, mb) = self.margini;
        p.fill_a(-ml, -mt, w + ml + mr, h + mt + mb, (0, 0, 0), 0.55);
        self.colpi.push((Forma::R((-ml, -mt, w + ml + mr, h + mt + mb)), Azione::Banco(BanAz::Vet(VetAz::Salva))));
        let x = 14.0;
        let iw = w - 28.0;
        // Se l'area disegnata è troppo grossa per uscire a piena risoluzione, la voce dice a quanto esce davvero.
        let area_ridotta = b.vet.area_sel.and_then(|a| ingr_area(&m, a)).filter(|(_, ridotta)| *ridotta);
        let titolo_area = match (&area_ridotta, &ingr) {
            (Some((i, _)), _) => format!("{} {i}×", cedro::i18n::tr("Un'area a")),
            (None, Some(i)) => format!("{} {i}×", cedro::i18n::tr("Un'area a")),
            (None, None) => cedro::i18n::tr_string("Un'area a piena risoluzione"),
        };
        let sotto_area = if area_ridotta.is_some() {
            "Il riquadro è grande: a piena risoluzione non sta nel telefono, esce ridotto · TIFF"
        } else {
            "Disegna un riquadro: ritaglio TIFF senza perdita"
        };
        let voci: Vec<(u8, &str, String, &str, String)> = {
            let tr = cedro::i18n::tr_string;
            // Ogni voce ha il suo formato (parte dal primo): quella non scelta si stima col primo.
            let (f_vista, f_figura) = (if opz == 0 { formato } else { 0 }, if opz == 2 { formato } else { 0 });
            let jp = if f_vista == 0 { 0.35 } else { 2.2 };
            let fg = if f_figura == 0 { 2.2 } else { 0.4 };
            let mut v = vec![
                (0, ICO_IMG, tr("Questa vista"), "Quello che vedi ora, a piena risoluzione · JPEG o PNG", stima(&m, zona, jp)),
                (1, ICO_CROP, titolo_area, sotto_area, "TIFF".to_string()),
                (2, ICO_FIG, tr("Figura con barra di scala"), "Per articolo o presentazione · PNG o PDF", stima(&m, zona, fg)),
            ];
            if ann_ok {
                v.push((3, ICO_XLS, tr("Misure delle regioni"), "Aree e lunghezze da QuPath · Excel", "Excel".to_string()));
            }
            v
        };
        // L'altezza: le voci, i formati, il riquadro del computer, il pulsante.
        let tr_s = cedro::i18n::tr_string;
        let sotto_pc = format!("{} {} ({}, {}). {}", tr_s("Sul computer:"), tr_s("il vetrino intero in SVS, OME-TIFF o DICOM WSI"), cedro::size_words(dim), tr_s("tessere a blocchi"), tr_s("Il telefono non ci sta: Cedro sul PC lo fa da solo."));
        let hpc = altezza_a(p, &cedro::i18n::lit(&sotto_pc), 12.0, Weight::Semibold, iw - 20.0 - 26.0, 16.5, 0) + 20.0;
        let mut tot = 8.0 + 14.0 + 26.0 + 8.0;
        for (_, _, _, sotto, sz) in &voci {
            let szw = p.measure(&cedro::i18n::lit(sz), 11.5, Weight::Bold);
            let tw = iw - 50.0 - szw - 22.0;
            tot += (10.0 + 18.0 + altezza_a(p, sotto, 11.5, Weight::Semibold, tw, 14.5, 3) + 9.0).max(54.0) + 8.0;
        }
        let con_formato = matches!(opz, 0 | 2);
        if con_formato {
            tot += 34.0 + 8.0;
        }
        tot += hpc + 10.0 + 48.0 + 14.0;
        let fh = tot.min(h - 20.0);
        let y0 = h - fh;
        p.shadow_pieno(0.0, y0, w, fh + 30.0, 22.0, 20.0, 0.5, -8.0);
        p.rrect(0.0, y0, w, fh + 30.0, 22.0, Some(k.p_sf), None);
        p.rrect(w / 2.0 - 20.0, y0 + 8.0, 40.0, 4.0, 2.0, Some(k.p_line), None);
        self.colpi.push((Forma::R((0.0, y0, w, fh)), Azione::Niente));
        let mut y = y0 + 22.0;
        p.text("Salva da questo vetrino", x, y, iw - 70.0, 26.0, 16.5, Weight::Bold, k.p_ink, Align::Left);
        let zt = if intero { cedro::i18n::tr_string("Intero") } else { valore(&m, z) };
        p.text(&cedro::i18n::lit(&zt), x, y, iw, 26.0, 12.0, Weight::Bold, k.p_mut, Align::Right);
        y += 34.0;
        for (i, icona, titolo, sotto, sz) in &voci {
            y += self.vet_opzione(p, k, x, y, iw, *i, icona, &cedro::i18n::lit(titolo), sotto, sz, *i == opz) + 8.0;
        }
        if con_formato {
            let nomi = if opz == 0 { ["JPEG", "PNG"] } else { ["PNG", "PDF"] };
            p.text("Formato", x, y, 70.0, 34.0, 12.0, Weight::Semibold, k.p_mut, Align::Left);
            let mut cx = x + 62.0;
            for (i, n) in nomi.iter().enumerate() {
                let az = Azione::Banco(BanAz::Vet(VetAz::Formato(i as u8)));
                let cw = p.measure(n, 12.5, Weight::Bold) + 26.0;
                let on = i as u8 == formato.min(1);
                p.rrect(cx, y + 3.0, cw, 28.0, 14.0, Some(if on { colore::VET.0 } else { k.p_alt }), Some((if on { colore::VET.0 } else { k.p_line }, 1.0)));
                p.text(n, cx, y + 3.0, cw, 28.0, 12.5, Weight::Bold, if on { BIANCO } else { k.p_ink }, Align::Center);
                self.colpi.push((Forma::R((cx, y - 3.0, cw, 40.0)), az));
                cx += cw + 6.0;
            }
            y += 34.0 + 8.0;
        }
        // «Sul computer»: il vetrino intero non entra nel telefono.
        p.rrect(x, y, iw, hpc, 12.0, Some(k.p_alt), Some((k.p_line, 1.0)));
        p.icon(ICO_PC, x + 10.0, y + 9.0, 18.0, k.p_mut);
        testo_a(p, &cedro::i18n::lit(&sotto_pc), x + 36.0, y + 10.0, iw - 46.0, 12.0, Weight::Semibold, k.p_mut, 16.5, 0);
        y += hpc + 10.0;
        // Il pulsante grande.
        let (testo, icona) = match opz {
            0 => ("Salva la vista", ICO_IMG),
            1 if area_fatta => ("Salva l'area", ICO_CROP),
            1 => ("Disegna il riquadro", ICO_CROP),
            2 => ("Salva la figura", ICO_FIG),
            _ => ("Salva la tabella", ICO_XLS),
        };
        let az = Azione::Banco(BanAz::Vet(VetAz::Fai));
        let prem = self.premuto == Some(az);
        p.shadow_pieno(x, y, iw, 48.0, 14.0, 10.0, 0.35, 8.0);
        p.rrect_vgrad(x, y, iw, 48.0, 14.0, mix(colore::VET.0, BIANCO, if prem { 0.06 } else { 0.18 }), colore::VET.0);
        let tw = p.measure(testo, 16.0, Weight::Bold) + 30.0;
        let sx = x + (iw - tw).max(0.0) / 2.0;
        p.icon(icona, sx, y + 14.0, 20.0, BIANCO);
        p.text(testo, sx + 30.0, y, iw - (sx - x) - 30.0, 48.0, 16.0, Weight::Bold, BIANCO, Align::Left);
        self.colpi.push((Forma::R((x, y, iw, 48.0)), az));
    }
}

impl StatoVet {
    /// Il vetrino con tutto quello che ha sopra: panoramica, zoom, barra di scala, suggerimenti, bolla.
    #[allow(clippy::too_many_arguments)]
    fn visore(&mut self, p: &mut Painter, k: &Cornice, w: f32, area: R, premuto: Option<Azione>, scegli_area: bool, hits: &mut Vec<(R, Azione)>) {
        self.sopra.clear();
        let Some(m) = self.misure() else {
            p.rrect(area.0, area.1, area.2, area.3, 17.0, Some((0x14, 0x12, 0x1A)), Some((k.line, 1.0)));
            p.text("Sto aprendo il vetrino…", area.0, area.1, area.2, area.3, 14.0, Weight::Semibold, k.muted, Align::Center);
            return;
        };
        let Some(v) = self.v.as_ref() else { return };
        let regioni = if self.ann { self.regioni.as_deref().map(|a| (a, &self.spente)) } else { None };
        let thumb = self.info.as_ref().and_then(|i| i.miniatura.as_ref());
        disegna_vetrino(p, v, &m, thumb, regioni, area);
        angoli(p, k, w, area, 17.0);
        p.rrect_line(area.0, area.1, area.2, area.3, 17.0, k.line, 1.0, 1.0, None);
        let vs = *v.vista.borrow();
        let (w0, h0) = m.pieno();
        let z = vs.z.max(1e-6);
        // L'area che si sta disegnando: il resto si vela, il riquadro resta bianco e tratteggiato.
        if let (true, Some(sel)) = (scegli_area, self.area_sel) {
            let (sx, sy) = (area.0 + area.2 / 2.0 - vs.cx * z, area.1 + area.3 / 2.0 - vs.cy * z);
            let (x0, y0) = (sx + sel[0] as f32 * z, sy + sel[1] as f32 * z);
            let (x1, y1) = (sx + sel[2] as f32 * z, sy + sel[3] as f32 * z);
            let (cx0, cy0, cx1, cy1) = (x0.clamp(area.0, area.0 + area.2), y0.clamp(area.1, area.1 + area.3), x1.clamp(area.0, area.0 + area.2), y1.clamp(area.1, area.1 + area.3));
            p.push_clip(area.0, area.1, area.2, area.3);
            p.fill_a(area.0, area.1, area.2, cy0 - area.1, (0, 0, 0), 0.38);
            p.fill_a(area.0, cy1, area.2, area.1 + area.3 - cy1, (0, 0, 0), 0.38);
            p.fill_a(area.0, cy0, cx0 - area.0, cy1 - cy0, (0, 0, 0), 0.38);
            p.fill_a(cx1, cy0, area.0 + area.2 - cx1, cy1 - cy0, (0, 0, 0), 0.38);
            p.rrect_line(x0, y0, (x1 - x0).max(2.0), (y1 - y0).max(2.0), 2.0, (0x20, 0x17, 0x29), 3.0, 0.6, None);
            p.rrect_line(x0, y0, (x1 - x0).max(2.0), (y1 - y0).max(2.0), 2.0, BIANCO, 1.6, 1.0, Some((7.0, 4.0)));
            p.pop_clip();
        }
        // La panoramica, in alto a sinistra: il vetrino intero e il riquadro di quello che si guarda.
        let mx = (area.0 + 8.0, area.1 + 8.0, MAPPA.0, MAPPA.1);
        self.mappa = mx;
        p.rrect(mx.0, mx.1, mx.2, mx.3, 9.0, Some((0xF7, 0xF2, 0xF8)), None);
        p.rrect_line(mx.0, mx.1, mx.2, mx.3, 9.0, BIANCO, 2.0, 1.0, None);
        let kk = ((mx.2 - 4.0) / w0).min((mx.3 - 4.0) / h0);
        let (iw, ih) = (w0 * kk, h0 * kk);
        let img_r = (mx.0 + (mx.2 - iw) / 2.0, mx.1 + (mx.3 - ih) / 2.0, iw, ih);
        self.mappa_img = img_r;
        if let Some(img) = self.info.as_ref().and_then(|i| i.miniatura.as_ref()) {
            p.image_rect(img, img_r.0, img_r.1, img_r.2, img_r.3);
        } else {
            p.rrect(img_r.0, img_r.1, img_r.2, img_r.3, 2.0, Some(VETRO), None);
        }
        if !vs.intero {
            let (hw, hh) = (vs.zona.2 / 2.0 / z, vs.zona.3 / 2.0 / z);
            let (vx0, vy0) = (((vs.cx - hw).max(0.0)) * kk, ((vs.cy - hh).max(0.0)) * kk);
            let (vx1, vy1) = (((vs.cx + hw).min(w0)) * kk, ((vs.cy + hh).min(h0)) * kk);
            p.push_clip(mx.0 + 2.0, mx.1 + 2.0, mx.2 - 4.0, mx.3 - 4.0);
            p.rrect_a(img_r.0 + vx0, img_r.1 + vy0, (vx1 - vx0).max(4.0), (vy1 - vy0).max(4.0), 2.0, (0xE5, 0x38, 0x4A), 0.14);
            p.rrect_line(img_r.0 + vx0, img_r.1 + vy0, (vx1 - vx0).max(4.0), (vy1 - vy0).max(4.0), 2.0, (0xE5, 0x38, 0x4A), 2.0, 1.0, None);
            p.pop_clip();
        }
        // I comandi dello zoom, a destra a metà altezza: più, il valore, meno, Intero.
        let (cw, bw) = (46.0, 38.0);
        let cx = area.0 + area.2 - 8.0 - cw;
        let alto = 4.0 + bw + 2.0 + 20.0 + 2.0 + bw + 6.0 + 28.0 + 4.0;
        let cy = area.1 + (area.3 - alto) / 2.0;
        p.rrect_a(cx, cy, cw, alto, 22.0, SCURO, 0.78);
        let bx = cx + (cw - bw) / 2.0;
        let mut yy = cy + 4.0;
        tasto_vetro(p, hits, &mut self.sopra, (bx, yy, bw, bw), Some(ICO_PIU), "", Azione::Banco(BanAz::Vet(VetAz::Piu)), premuto == Some(Azione::Banco(BanAz::Vet(VetAz::Piu))), false);
        yy += bw + 2.0;
        p.text(&cedro::i18n::lit(&valore(&m, vs.z)), cx, yy, cw, 20.0, 11.5, Weight::Bold, CHIARO, Align::Center);
        yy += 22.0;
        tasto_vetro(p, hits, &mut self.sopra, (bx, yy, bw, bw), Some(ICO_MENO), "", Azione::Banco(BanAz::Vet(VetAz::Meno)), premuto == Some(Azione::Banco(BanAz::Vet(VetAz::Meno))), false);
        yy += bw + 6.0;
        let az = Azione::Banco(BanAz::Vet(VetAz::Intero));
        let on = vs.intero;
        if on {
            p.rrect(bx - 1.0, yy, bw + 2.0, 28.0, 14.0, Some(BIANCO), None);
            p.text("Intero", bx - 1.0, yy, bw + 2.0, 28.0, 10.5, Weight::Bold, (0x20, 0x17, 0x29), Align::Center);
            hits.push(((bx - 1.0, yy, bw + 2.0, 28.0), az));
            self.sopra.push((bx - 1.0, yy, bw + 2.0, 28.0));
        } else {
            tasto_vetro(p, hits, &mut self.sopra, (bx - 1.0, yy, bw + 2.0, 28.0), None, "Intero", az, premuto == Some(az), false);
        }
        // La barra di scala, in basso a sinistra, se il file dice quanti micrometri è un pixel.
        let mut fondo = area.1 + area.3 - 10.0;
        if let Some(mpp) = m.mpp.filter(|v| *v > 0.0) {
            let um = mpp / z;
            let tondo = [1.0f32, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0].into_iter().find(|n| n / um >= 56.0).unwrap_or(20000.0);
            let len = (tondo / um).round();
            let etichetta = vv::scritta_scala(tondo as f64);
            let tw = p.measure(&etichetta, 11.0, Weight::Bold);
            let wb = len.max(tw) + 14.0;
            let b = (area.0 + 10.0, fondo - 34.0, wb, 34.0);
            p.rrect_a(b.0, b.1, b.2, b.3, 8.0, BIANCO, 0.84);
            p.text(&etichetta, b.0 + 7.0, b.1 + 3.0, wb - 14.0, 15.0, 11.0, Weight::Bold, INCHIOSTRO, Align::Left);
            let (lx, ly) = (b.0 + 7.0, b.1 + 22.0);
            p.fill(lx, ly + 3.0, len, 2.0, INCHIOSTRO);
            p.fill(lx, ly - 2.0, 2.0, 7.0, INCHIOSTRO);
            p.fill(lx + len - 2.0, ly - 2.0, 2.0, 7.0, INCHIOSTRO);
            fondo = b.1 - 8.0;
        }
        // Il suggerimento: finché si vede il vetrino intero, o mentre si disegna l'area.
        // In modo «area» i pulsanti stanno a 90 px dal fondo: il suggerimento sale sopra di loro.
        let y_pulsanti = area.1 + area.3 - 10.0 - 40.0 - 36.0 - 4.0;
        let ridotta = if scegli_area { self.area_sel.and_then(|a| ingr_area(&m, a)).filter(|(_, r)| *r) } else { None };
        let suggerimento = if scegli_area {
            Some(match (&ridotta, m.ingr0()) {
                (Some((i, _)), Some(i0)) => format!("{} {i}×: {} {}× {}", cedro::i18n::tr("Esce a"), cedro::i18n::tr("a"), virgola(i0 as f64, 0), cedro::i18n::tr("non ci sta")),
                _ => cedro::i18n::tr_string("Trascina per disegnare il riquadro"),
            })
        } else if vs.intero && self.bolla.is_none() {
            Some(cedro::i18n::tr_string("Due dita per ingrandire · un dito per spostare"))
        } else {
            None
        };
        if let Some(t) = suggerimento {
            let tw = (p.measure(&cedro::i18n::lit(&t), 11.5, Weight::Bold) + 22.0).min(area.2 - 70.0);
            let x = area.0 + (area.2 - tw) / 2.0 - 20.0;
            let ys = if scegli_area { y_pulsanti - 8.0 - 28.0 } else { fondo - 28.0 };
            p.rrect_a(x, ys, tw, 28.0, 14.0, SCURO, 0.78);
            let tt = p.ellipsize(&cedro::i18n::lit(&t), 11.5, Weight::Bold, tw - 16.0);
            p.text(&cedro::i18n::lit(&tt), x, ys, tw, 28.0, 11.5, Weight::Bold, BIANCO, Align::Center);
        }
        // In modo «area»: Annulla e Salva l'area, sul vetrino in basso.
        if scegli_area {
            let pronto = self.area_sel.is_some_and(|a| a[2] - a[0] > 8.0 && a[3] - a[1] > 8.0);
            let (aw, sw) = (84.0, 142.0);
            let x = area.0 + (area.2 - aw - sw - 8.0) / 2.0 - 20.0;
            let y = y_pulsanti;
            let (b1, b2) = ((x, y, aw, 40.0), (x + aw + 8.0, y, sw, 40.0));
            p.rrect_a(b1.0, b1.1, b1.2, b1.3, 20.0, SCURO, 0.85);
            p.text("Annulla", b1.0, b1.1, b1.2, b1.3, 13.0, Weight::Bold, CHIARO, Align::Center);
            hits.push((b1, Azione::Banco(BanAz::Vet(VetAz::AreaAnnulla))));
            self.sopra.push(b1);
            let az = Azione::Banco(BanAz::Vet(VetAz::AreaSalva));
            if pronto {
                p.rrect_vgrad(b2.0, b2.1, b2.2, b2.3, 20.0, mix(colore::VET.1, BIANCO, if premuto == Some(az) { 0.1 } else { 0.0 }), colore::VET.0);
                p.text("Salva l'area", b2.0, b2.1, b2.2, b2.3, 13.5, Weight::Bold, BIANCO, Align::Center);
                hits.push((b2, az));
            } else {
                p.rrect_a(b2.0, b2.1, b2.2, b2.3, 20.0, SCURO, 0.6);
                p.text("Salva l'area", b2.0, b2.1, b2.2, b2.3, 13.5, Weight::Bold, (0x9F, 0x93, 0xB4), Align::Center);
            }
            self.sopra.push(b2);
        }
        // La bolla della regione toccata: classe, area e perimetro.
        if let Some(b) = self.bolla.clone() {
            let (x, y, bw) = (area.0 + 12.0, area.1 + 8.0 + MAPPA.1 + 10.0, area.2 - 12.0 - 60.0);
            let corpo = format!("{}\n{}", b.riga, b.nota);
            let hc = altezza_a(p, &cedro::i18n::lit(&corpo), 12.0, Weight::Semibold, bw - 22.0, 16.0, 0);
            let hh = 9.0 + 20.0 + hc + 9.0;
            p.shadow(x, y, bw, hh, 12.0, 14.0, 0.5, 8.0);
            p.rrect(x, y, bw, hh, 12.0, Some(BIANCO), None);
            p.rrect(x + 11.0, y + 14.0, 11.0, 11.0, 3.0, Some(b.colore), None);
            p.text(&cedro::i18n::lit(&b.classe), x + 28.0, y + 9.0, bw - 40.0, 20.0, 13.5, Weight::Bold, INCHIOSTRO, Align::Left);
            testo_a(p, &cedro::i18n::lit(&corpo), x + 11.0, y + 31.0, bw - 22.0, 12.0, Weight::Semibold, INCHIOSTRO, 16.0, 0);
            let r = (x, y, bw, hh);
            hits.push((r, Azione::Banco(BanAz::Vet(VetAz::ChiudiBolla))));
            self.sopra.push(r);
        }
        // Tutto il resto si trascina: il riquadro è del visore (il dito lo prende in `giu`). Va per PRIMO: `trova`
        // scorre i colpi dall'ultimo, così i tasti messi sopra (zoom, area, bolla) prendono il tocco prima.
        hits.insert(0, (area, Azione::Banco(BanAz::Grafico)));
        let _ = Z_MAX;
    }

    /// Le classi accese: `None` se sono tutte accese (il motore le prende tutte).
    pub fn classi_accese(&self) -> Option<Vec<String>> {
        let a = self.regioni.as_ref()?;
        if self.spente.is_empty() {
            return None;
        }
        let v: Vec<String> = a.classi(None).into_iter().map(|c| c.nome).filter(|n| !self.spente.contains(n)).collect();
        Some(v)
    }
}

// -------------------------------------------------------------------- azioni

impl App {
    pub(super) fn azione_vet(&mut self, az: VetAz) -> Effetto {
        let sveglia = self.sveglia.clone();
        let Some(b) = self.banco.as_mut() else { return Effetto::Niente };
        match az {
            VetAz::Piu => b.vet.zoom(PASSO),
            VetAz::Meno => b.vet.zoom(1.0 / PASSO),
            VetAz::Intero => {
                if let Some(v) = b.vet.v.as_ref() {
                    v.zoom(0.0);
                }
                b.vet.bolla = None;
            }
            VetAz::Scheda(i) => {
                b.vet.scheda = i.min(2);
                b.vet.bolla = None;
            }
            VetAz::Annotazioni => {
                b.vet.ann = !b.vet.ann;
                b.vet.bolla = None;
                if b.vet.ann && !b.vet.ann_cerca {
                    if let Some(a) = b.aperto.as_ref() {
                        let path = a.path.clone();
                        b.vet.cerca_annotazioni(&path, sveglia);
                    }
                }
            }
            VetAz::Classe(i) => {
                if let Some(a) = b.vet.regioni.clone() {
                    if let Some(c) = a.classi(None).get(i as usize) {
                        if !b.vet.spente.remove(&c.nome) {
                            b.vet.spente.insert(c.nome.clone());
                        }
                    }
                }
                b.vet.bolla = None;
            }
            VetAz::Geojson => return Effetto::Scegli(Sorgente::Banco),
            VetAz::Salva => {
                b.vet.foglio = !b.vet.foglio;
                b.vet.bolla = None;
            }
            VetAz::Opzione(i) => {
                // Ogni voce parte dal suo primo formato (JPEG, PNG): quello scelto per un'altra non si porta dietro.
                if b.vet.opzione != i {
                    b.vet.formato = 0;
                }
                b.vet.opzione = i;
            }
            VetAz::Formato(i) => b.vet.formato = i.min(1),
            VetAz::AreaAnnulla => {
                b.vet.scegli_area = false;
                b.vet.area_sel = None;
            }
            VetAz::AreaSalva => return self.vet_salva(1),
            VetAz::ChiudiBolla => b.vet.bolla = None,
            VetAz::Fai => {
                let opz = b.vet.opzione;
                if opz == 1 && b.vet.area_sel.is_none() {
                    // Si disegna il riquadro sul vetrino: il foglio si chiude e il visore chiede il dito.
                    b.vet.foglio = false;
                    b.vet.scegli_area = true;
                    b.vet.scheda = 0;
                    return Effetto::Ridisegna;
                }
                b.vet.foglio = false;
                return self.vet_salva(opz);
            }
        }
        Effetto::Ridisegna
    }

    /// Un file dal vetrino: la vista, l'area, la figura (motore «vetrino_vista») o le misure («qpmisure»).
    fn vet_salva(&mut self, opz: u8) -> Effetto {
        let Some(b) = self.banco.as_mut() else { return Effetto::Niente };
        let Some(a) = b.aperto.as_ref() else { return Effetto::Niente };
        let (path, nome) = (a.path.clone(), a.nome.clone());
        let zona = match opz {
            1 => b.vet.area_sel,
            _ => b.vet.zona_attuale(),
        };
        let Some(zona) = zona else { return Effetto::Niente };
        let zona = [zona[0].max(0.0) as u32, zona[1].max(0.0) as u32, zona[2].max(0.0).ceil() as u32, zona[3].max(0.0).ceil() as u32];
        let regioni = b.vet.ann && b.vet.regioni.is_some();
        let qp_classes = if regioni { b.vet.classi_accese() } else { None };
        let f = b.vet.formato.min(1);
        let (azione, etichetta, vs) = match opz {
            0 => ("vetrino_vista", "Vista del vetrino", vv::Scelte { cosa: vv::VISTA, zona, formato: if f == 0 { vv::JPEG } else { vv::PNG }, regioni }),
            1 => ("vetrino_vista", "Area del vetrino in TIFF", vv::Scelte { cosa: vv::AREA, zona, formato: vv::PNG, regioni }),
            2 => ("vetrino_vista", "Figura con barra di scala", vv::Scelte { cosa: vv::FIGURA, zona, formato: if f == 0 { vv::PNG } else { vv::PDF }, regioni }),
            _ => ("qpmisure", "Misure delle regioni in Excel", vv::Scelte::default()),
        };
        b.vet.scegli_area = false;
        b.vet.area_sel = None;
        let opts = cedro::Options { vetrino_vista: vs, qp_classes, ..Default::default() };
        self.banco_lavoro(path, nome, azione, etichetta, opts)
    }

    /// Il GeoJSON scelto per il vetrino aperto: si mette accanto col nome del vetrino e si legge. Vero se era per il visore.
    pub fn vet_geojson(&mut self, geojson: PathBuf) -> bool {
        let sveglia = self.sveglia.clone();
        let Some(b) = self.banco.as_mut() else { return false };
        let Some(a) = b.aperto.as_ref() else { return false };
        let vetrino = a.path.clone();
        match qupath::accanto(&vetrino, &geojson) {
            Ok(_) => {
                b.vet.ann = true;
                b.vet.regioni = None;
                b.vet.spente.clear();
                b.vet.cerca_annotazioni(&vetrino, sveglia);
            }
            Err(e) => {
                b.vet.ann = true;
                b.vet.ann_errore = Some(e);
            }
        }
        true
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn misure() -> Misure {
        Misure { livelli: vec![(40000, 30000), (10000, 7500), (2500, 1875)], mpp: Some(0.23), ingr: Some(40.0) }
    }

    #[test]
    fn la_riga_sotto_dice_ingrandimento_e_risoluzione() {
        // La prima parola dipende dalla lingua (altre prove la cambiano): conta il resto.
        assert!(riga_sotto(&misure()).ends_with(" · 40× · 0,23 µm/px"), "{}", riga_sotto(&misure()));
        assert_eq!(valore(&misure(), 0.5), "20×");
        assert_eq!(valore(&misure(), 0.0625), "2,5×");
    }

    #[test]
    fn l_area_troppo_grossa_dice_a_quanto_esce() {
        let m = misure();
        // Un riquadro piccolo esce a piena risoluzione (40×), uno enorme scende di livello e lo dice.
        assert_eq!(ingr_area(&m, [100.0, 100.0, 900.0, 700.0]), Some(("40".to_string(), false)));
        assert_eq!(ingr_area(&m, [0.0, 0.0, 40000.0, 30000.0]), Some(("2,5".to_string(), true)));
    }

    #[test]
    fn i_pixel_in_uscita_stanno_nel_limite() {
        let m = misure();
        // Il vetrino intero non sta a piena risoluzione: si scende di livello.
        let px = pixel_zona(&m, [0.0, 0.0, 40000.0, 30000.0]);
        assert!(px <= vv::MAX_PIXEL, "{px}");
        // Una vista piccola è a piena risoluzione.
        assert_eq!(pixel_zona(&m, [100.0, 100.0, 900.0, 700.0]), 800 * 600);
    }

    /// Un vetrino di prova (un pezzo di CMU-1) con un GeoJSON: tumore al centro e due mitosi.
    fn vetrino_di_prova(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cedro-vet-{nome}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/svs/cmu1-pezzo.svs");
        let dst = dir.join("caso.svs");
        std::fs::copy(src, &dst).unwrap();
        let g = r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[100,100],[380,100],[380,380],[100,380],[100,100]]]},"properties":{"objectType":"annotation","classification":{"name":"Tumore","color":[229,56,74]}}},{"type":"Feature","geometry":{"type":"MultiPoint","coordinates":[[200,200],[300,300]]},"properties":{"objectType":"annotation","classification":{"name":"Mitosi","color":[255,214,10]}}}]}"#;
        std::fs::write(dir.join("caso.geojson"), g).unwrap();
        dst
    }

    fn disegna(a: &mut App) {
        use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
        let mut cache = GlyphCache::new();
        let mut p = Painter::new(392, 800, 1.0, Fonts::for_theme(cedro::ui::theme::ThemeId::Cedro), &mut cache);
        a.disegna(&mut p, 392.0, 800.0);
    }

    fn aspetta_il_vetrino(a: &mut App) {
        for _ in 0..200 {
            disegna(a);
            if a.banco.as_ref().is_some_and(|b| b.vet.misure().is_some() || b.vet.errore().is_some()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        disegna(a);
    }

    #[test]
    fn il_dito_sposta_due_dita_ingrandiscono_e_un_tocco_misura_una_regione() {
        use cedro::ui::theme::ThemeId;
        let path = vetrino_di_prova("dito");
        let mut a = App::new(ThemeId::Cedro);
        a.anim.calmo = true;
        a.attiva(Azione::Banco(BanAz::Apri));
        assert!(a.apri_banco(path.clone(), "caso.svs".into()));
        aspetta_il_vetrino(&mut a);
        assert_eq!(a.banco.as_ref().map(|b| b.vista), Some(super::super::Vista::Vet));
        assert!(a.banco_due_dita(), "il visore vuole due dita");
        let vista = |a: &App| a.banco.as_ref().unwrap().vet.vista().unwrap();
        assert!(vista(&a).intero);
        // Più ingrandisce; il dito trascina il vetrino.
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Piu)));
        disegna(&mut a);
        let z0 = vista(&a);
        assert!(!z0.intero && z0.z > 0.0);
        let r = a.banco.as_ref().unwrap().vet.riquadro;
        let (x, y) = (r.0 + r.2 * 0.5, r.1 + r.3 * 0.5);
        a.tocca_giu(x, y);
        a.tocca_muovi(x - 40.0, y);
        a.tocca_muovi(x - 60.0, y);
        a.tocca_su(x - 60.0, y);
        disegna(&mut a);
        let z1 = vista(&a);
        assert!(z1.cx > z0.cx + 1.0, "il vetrino segue il dito: {} → {}", z0.cx, z1.cx);
        assert!(a.banco.as_ref().unwrap().vet.bolla.is_none(), "un trascinamento non è un tocco");
        // Due dita che si allargano ingrandiscono, e che si stringono tornano indietro.
        let (c, d) = ((x - 30.0, y), (x + 30.0, y));
        a.banco_pizzico(c, d, false);
        a.banco_pizzico((x - 60.0, y), (x + 60.0, y), false);
        let z2 = vista(&a);
        assert!(z2.z > z1.z * 1.5, "si ingrandisce: {} → {}", z1.z, z2.z);
        a.banco_pizzico((x - 60.0, y), (x + 60.0, y), true);
        // Intero e un tocco su una regione: con le annotazioni spente non dice niente, accese sì.
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Intero)));
        disegna(&mut a);
        let r = a.banco.as_ref().unwrap().vet.riquadro;
        let (x, y) = (r.0 + r.2 * 0.5, r.1 + r.3 * 0.5);
        a.tocca_giu(x, y);
        a.tocca_su(x, y);
        assert!(a.banco.as_ref().unwrap().vet.bolla.is_none());
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Annotazioni)));
        for _ in 0..200 {
            disegna(&mut a);
            if a.banco.as_ref().unwrap().vet.regioni.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let b = a.banco.as_ref().unwrap();
        assert_eq!(b.vet.regioni.as_ref().map(|r| r.oggetti.len()), Some(2), "{:?}", b.vet.ann_errore);
        a.tocca_giu(x, y);
        a.tocca_su(x, y);
        let bolla = a.banco.as_ref().unwrap().vet.bolla.clone().expect("la regione sotto il dito");
        assert_eq!(bolla.classe, "Tumore");
        assert!(bolla.riga.contains("Area") && bolla.riga.contains("perimetro"), "{}", bolla.riga);
        // Una classe spenta non si tocca più.
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Classe(0))));
        a.tocca_giu(x, y);
        a.tocca_su(x, y);
        assert!(a.banco.as_ref().unwrap().vet.bolla.is_none());
        // «Indietro» chiude il foglio, poi esce dal visore.
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Salva)));
        assert!(a.banco.as_ref().unwrap().vet.foglio);
        assert!(a.indietro_banco() && !a.banco.as_ref().unwrap().vet.foglio);
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    /// Il centro del tasto che porta quell'azione, come sta nei colpi dell'ultimo fotogramma.
    fn centro_di(a: &App, az: VetAz) -> Option<(f32, f32)> {
        a.colpi.iter().rev().find_map(|(f, x)| match (f, x) {
            (Forma::R(r), Azione::Banco(BanAz::Vet(v))) if *v == az => Some((r.0 + r.2 / 2.0 + a.margini.0, r.1 + r.3 / 2.0 + a.margini.1)),
            _ => None,
        })
    }

    #[test]
    fn i_tasti_sopra_il_visore_prendono_il_tocco() {
        use cedro::ui::theme::ThemeId;
        let path = vetrino_di_prova("tasti");
        let mut a = App::new(ThemeId::Cedro);
        a.anim.calmo = true;
        a.attiva(Azione::Banco(BanAz::Apri));
        assert!(a.apri_banco(path.clone(), "caso.svs".into()));
        aspetta_il_vetrino(&mut a);
        let vista = |a: &App| a.banco.as_ref().unwrap().vet.vista().unwrap();
        let tocca = |a: &mut App, az: VetAz| {
            let (x, y) = centro_di(a, az).unwrap_or_else(|| panic!("il tasto {az:?} non c'è"));
            // Il tasto sta sopra l'area del visore: il tocco deve essere suo, non del trascinamento.
            assert_eq!(a.trova(x - a.margini.0, y - a.margini.1), Some(Azione::Banco(BanAz::Vet(az))), "{az:?} coperto dal visore");
            a.tocca_giu(x, y);
            a.tocca_su(x, y);
            disegna(a);
        };
        assert!(vista(&a).intero);
        tocca(&mut a, VetAz::Piu);
        assert!(!vista(&a).intero, "Più ingrandisce");
        tocca(&mut a, VetAz::Intero);
        assert!(vista(&a).intero, "Intero torna al vetrino tutto");
        // Modo «area»: Annulla e Salva l'area si toccano, e il suggerimento non copre i pulsanti.
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Salva)));
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Opzione(1))));
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Fai)));
        disegna(&mut a);
        assert!(a.banco.as_ref().unwrap().vet.scegli_area);
        tocca(&mut a, VetAz::AreaAnnulla);
        assert!(!a.banco.as_ref().unwrap().vet.scegli_area, "Annulla chiude il modo area");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn il_visore_chiede_fotogrammi_finche_arrivano_le_tessere() {
        use cedro::ui::theme::ThemeId;
        let path = vetrino_di_prova("attesa");
        let mut a = App::new(ThemeId::Cedro);
        a.anim.calmo = true;
        a.attiva(Azione::Banco(BanAz::Apri));
        assert!(a.apri_banco(path.clone(), "caso.svs".into()));
        // Appena aperto qualcosa sta arrivando (miniatura, tessere): si ridisegna senza aspettare un tocco.
        assert!(a.animando(), "il vetrino sta arrivando");
        // Quando tutto è arrivato il ciclo si ferma: niente fotogrammi a vuoto.
        let mut fermo = false;
        for _ in 0..400 {
            disegna(&mut a);
            if !a.animando() {
                fermo = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(fermo, "il visore non si ferma mai");
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn il_foglio_salva_parte_col_motore_giusto() {
        use cedro::ui::theme::ThemeId;
        let path = vetrino_di_prova("salva");
        let mut a = App::new(ThemeId::Cedro);
        a.anim.calmo = true;
        a.attiva(Azione::Banco(BanAz::Apri));
        assert!(a.apri_banco(path.clone(), "caso.svs".into()));
        aspetta_il_vetrino(&mut a);
        let scelte = |e: Effetto| match e {
            Effetto::Converti { azione, opts, .. } => (azione, opts.map(|o| *o)),
            _ => panic!("doveva partire un lavoro"),
        };
        // La vista in PNG, con le regioni accese solo se ci sono.
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Salva)));
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Formato(1))));
        let (az, o) = scelte(a.attiva(Azione::Banco(BanAz::Vet(VetAz::Fai))));
        let o = o.unwrap();
        assert_eq!(az, "vetrino_vista");
        assert_eq!((o.vetrino_vista.cosa, o.vetrino_vista.formato, o.vetrino_vista.regioni), (vv::VISTA, vv::PNG, false));
        assert!(o.vetrino_vista.zona[2] > o.vetrino_vista.zona[0] && o.vetrino_vista.zona[3] > o.vetrino_vista.zona[1]);
        assert!(!a.banco.as_ref().unwrap().vet.foglio);
        // La figura in PDF.
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Salva)));
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Opzione(2))));
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Formato(1))));
        let (_, o) = scelte(a.attiva(Azione::Banco(BanAz::Vet(VetAz::Fai))));
        let o = o.unwrap();
        assert_eq!((o.vetrino_vista.cosa, o.vetrino_vista.formato), (vv::FIGURA, vv::PDF));
        // L'area: prima si disegna il riquadro (il foglio si chiude), poi si salva.
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Salva)));
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Opzione(1))));
        assert!(matches!(a.attiva(Azione::Banco(BanAz::Vet(VetAz::Fai))), Effetto::Ridisegna));
        assert!(a.banco.as_ref().unwrap().vet.scegli_area);
        disegna(&mut a);
        let r = a.banco.as_ref().unwrap().vet.riquadro;
        let (x, y) = (r.0 + r.2 * 0.4, r.1 + r.3 * 0.45);
        a.tocca_giu(x, y);
        a.tocca_muovi(x + 80.0, y + 90.0);
        a.tocca_su(x + 80.0, y + 90.0);
        let sel = a.banco.as_ref().unwrap().vet.area_sel.expect("il riquadro disegnato");
        assert!(sel[2] > sel[0] + 10.0 && sel[3] > sel[1] + 10.0, "{sel:?}");
        let (az, o) = scelte(a.attiva(Azione::Banco(BanAz::Vet(VetAz::AreaSalva))));
        let o = o.unwrap();
        assert_eq!((az, o.vetrino_vista.cosa), ("vetrino_vista", vv::AREA));
        assert!(!a.banco.as_ref().unwrap().vet.scegli_area);
        // Le misure vanno col motore di QuPath, solo delle classi accese.
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Annotazioni)));
        for _ in 0..200 {
            disegna(&mut a);
            if a.banco.as_ref().unwrap().vet.regioni.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Classe(1))));
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Salva)));
        a.attiva(Azione::Banco(BanAz::Vet(VetAz::Opzione(3))));
        let (az, o) = scelte(a.attiva(Azione::Banco(BanAz::Vet(VetAz::Fai))));
        assert_eq!(az, "qpmisure");
        assert_eq!(o.unwrap().qp_classes, Some(vec!["Tumore".to_string()]));
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }

    #[test]
    fn il_geojson_scelto_si_mette_accanto_al_vetrino() {
        use cedro::ui::theme::ThemeId;
        let path = vetrino_di_prova("geojson");
        let dir = path.parent().unwrap().to_path_buf();
        // Un GeoJSON con un altro nome, preso da un'altra cartella: finisce accanto al vetrino col suo nome.
        let altra = std::env::temp_dir().join(format!("cedro-vet-altro-{}", std::process::id()));
        std::fs::create_dir_all(&altra).unwrap();
        std::fs::rename(dir.join("caso.geojson"), altra.join("qupath-export.geojson")).unwrap();
        assert!(cedro::qupath::abbinate(&path).is_none());
        let mut a = App::new(ThemeId::Cedro);
        a.anim.calmo = true;
        a.attiva(Azione::Banco(BanAz::Apri));
        assert!(a.apri_banco(path.clone(), "caso.svs".into()));
        aspetta_il_vetrino(&mut a);
        assert!(a.apri_banco(altra.join("qupath-export.geojson"), "qupath-export.geojson".into()), "il GeoJSON è per il visore");
        assert!(dir.join("caso.geojson").is_file());
        for _ in 0..200 {
            disegna(&mut a);
            if a.banco.as_ref().unwrap().vet.regioni.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let b = a.banco.as_ref().unwrap();
        assert!(b.vet.ann && b.vet.regioni.is_some(), "{:?}", b.vet.ann_errore);
        // Un file che non è GeoJSON si dice.
        assert!(cedro::qupath::accanto(&path, &path).is_err());
        std::fs::remove_dir_all(&dir).ok();
        std::fs::remove_dir_all(&altra).ok();
    }

    #[test]
    fn il_fondo_in_un_punto_sfuma_dal_bagliore() {
        let k = Cornice { frame: (10, 10, 10), frame_hi: (110, 110, 110), line: (0, 0, 0), ink: (0, 0, 0), muted: (0, 0, 0), hover: (0, 0, 0), light: false, p_sf: (0, 0, 0), p_alt: (0, 0, 0), p_ink: (0, 0, 0), p_mut: (0, 0, 0), p_line: (0, 0, 0) };
        assert_eq!(fondo_in(&k, 360.0, 0.0, 0.0), (110, 110, 110));
        assert_eq!(fondo_in(&k, 360.0, 600.0, 600.0), (10, 10, 10));
    }
}
