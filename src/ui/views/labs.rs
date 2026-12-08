//! Cedro 4 Labs: cornice scura, le pagine del laboratorio a sinistra, il file al centro sopra un
//! alone dei suoi stessi colori e a destra un pannello chiaro con i comandi veri del motore.
//! «Semplice» mostra solo le scelte pronte, «Completa» tutte le opzioni. Misure su 1536×1024:
//! barra e pannello restano, il centro si allarga.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use super::*;
use crate::ui::core::Scroll;
use crate::ui::gfx::{Fit, Image, Rgb};
use crate::ui::model::{FileState, Lab};
use crate::ui::theme::{lab_colors, LABS_FRAME, LABS_FRAME_HI, LABS_INK, LABS_LEAF, LABS_LINE, LABS_MUTED, LABS_STAGE};
use crate::ui::voci;

const TOP: f32 = 64.0;
/// La barra delle pagine: larga di base, e i limiti entro cui si trascina il suo bordo.
const RAIL: f32 = 276.0;
pub(crate) const RAIL_MIN: f32 = 64.0;
pub(crate) const RAIL_MAX: f32 = 400.0;
/// Sotto questa larghezza la barra mostra solo le icone (con il nome quando ci si passa sopra).
pub(crate) const RAIL_ICONS: f32 = 150.0;

/// La larghezza della barra delle pagine: quella scelta trascinando il bordo, o ridotta a sole icone.
fn rail_w(f: &Frame) -> f32 {
    if f.ui.rail_small {
        RAIL_MIN
    } else {
        f.ui.lab_rail_w.unwrap_or(RAIL).clamp(RAIL_MIN, RAIL_MAX)
    }
}

/// La barra è così stretta che si vedono solo le icone.
fn rail_icons(f: &Frame) -> bool {
    rail_w(f) < RAIL_ICONS
}

pub(crate) const PAD: f32 = 12.0;
/// Il pannello di destra: largo di base, e i limiti entro cui si trascina il suo bordo.
const SIDE: f32 = 372.0;
pub(crate) const SIDE_MIN: f32 = 300.0;
pub(crate) const SIDE_MAX: f32 = 560.0;
/// Quanto resta almeno al centro, per il file.
const STAGE_MIN: f32 = 420.0;

/// La larghezza del pannello di destra in un'area larga `area_w`.
fn side_w(f: &Frame, area_w: f32) -> f32 {
    f.ui.lab_side_w.unwrap_or(SIDE).clamp(SIDE_MIN, SIDE_MAX.min((area_w - PAD - STAGE_MIN).max(SIDE_MIN)))
}

/// Un bordo che si trascina (la barra o il pannello): una lineetta che si accende sotto il mouse.
fn grip(f: &mut Frame, r: R, act: Act) {
    let hot = f.hovered(&act) || f.ui.drag.as_ref().is_some_and(|d| d.0 == act);
    let c = if hot { LABS_INK } else { mix(LABS_INK, LABS_FRAME, 0.72) };
    f.p.rrect(r.0 + r.2 / 2.0 - 2.0, r.1 + r.3 / 2.0 - 28.0, 4.0, 56.0, 2.0, Some(c), None);
    f.hit_kind(r, act, crate::ui::core::HitKind::Slider);
}
const STRIP: f32 = 96.0;
/// La riga di stato in fondo alla finestra.
const STATUS: f32 = 32.0;
/// L'elenco dei file sotto l'anteprima: intestazione, righe, quante righe al massimo prima di scorrere.
const LIST_HEAD: f32 = 68.0;
pub const LIST_ROW: f32 = 34.0;
const LIST_ROWS: usize = 5;
const WHITE: Rgb = (255, 255, 255);

const OPT_LABS: OptStyle = OptStyle { label: 15.0, note: 14.0, control_h: 40.0, gap: 16.0, visible: 0, switch_w: 40.0, switch_h: 24.0, riga: true };

// Le icone della barra: disegni grandi e letterali (il microscopio, la piastra con i pozzetti, il dot plot,
// la doppia elica…), su una griglia di 24.
const ICON_HOME: &str = "M3 11l9-8 9 8v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z";
const ICON_MICROSCOPIO: &str = "M5 21h14 M8 21a7 7 0 0 0 8-11 M9.5 3.5l4.5 2.2-3.2 6.6-4.5-2.2z M7.5 17h6";
const ICON_ANONIMO: &str = "M8.4 8a3.6 3.6 0 1 0 7.2 0a3.6 3.6 0 1 0 -7.2 0z M5 20.5c0-4.2 3-6.3 7-6.3s7 2.1 7 6.3 M3.5 3.5l17 17";
const ICON_FIGURA: &str = "M4.5 3.5h5a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1 -1.5 1.5h-5a1.5 1.5 0 0 1 -1.5 -1.5v-5a1.5 1.5 0 0 1 1.5 -1.5z M14.5 3.5h5a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1 -1.5 1.5h-5a1.5 1.5 0 0 1 -1.5 -1.5v-5a1.5 1.5 0 0 1 1.5 -1.5z M4.5 13.5h15a1.5 1.5 0 0 1 1.5 1.5v4a1.5 1.5 0 0 1 -1.5 1.5h-15a1.5 1.5 0 0 1 -1.5 -1.5v-4a1.5 1.5 0 0 1 1.5 -1.5z M6 18.5l3-2.5 2.5 1.5 3-2.5 3.5 2.5";
const ICON_PIASTRA: &str = "M5.5 4.5h13a3 3 0 0 1 3 3v9a3 3 0 0 1 -3 3h-13a3 3 0 0 1 -3 -3v-9a3 3 0 0 1 3 -3z M6.7 9.5a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z M11.2 9.5a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z M15.7 9.5a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z M6.7 14.5a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z M11.2 14.5a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z M15.7 14.5a0.8 0.8 0 1 0 1.6 0a0.8 0.8 0 1 0 -1.6 0z";
const ICON_CITOMETRIA: &str = "M3.5 3v17.5H21 M7.6 15.5a0.9 0.9 0 1 0 1.8 0a0.9 0.9 0 1 0 -1.8 0z M10.6 13a0.9 0.9 0 1 0 1.8 0a0.9 0.9 0 1 0 -1.8 0z M7.4 11a0.6 0.6 0 1 0 1.2 0a0.6 0.6 0 1 0 -1.2 0z M14.6 8a0.9 0.9 0 1 0 1.8 0a0.9 0.9 0 1 0 -1.8 0z M17.6 5.5a0.9 0.9 0 1 0 1.8 0a0.9 0.9 0 1 0 -1.8 0z M17.9 10.5a0.6 0.6 0 1 0 1.2 0a0.6 0.6 0 1 0 -1.2 0z M13.4 4.5a0.6 0.6 0 1 0 1.2 0a0.6 0.6 0 1 0 -1.2 0z";
const ICON_SEQUENZE: &str = "M7 2.5c0 5.5 10 4.5 10 9.5s-10 4-10 9.5 M17 2.5c0 5.5-10 4.5-10 9.5s10 4 10 9.5 M9 5.5h6M9 18.5h6M10 9.5h4M10 14.5h4";
const ICON_REFERTO: &str = "M6 2.5h8.5L19 7v14.5H6z M14 2.5V7h5 M8.5 11h6 M8.5 17.5c1.2-2.8 2.2-2.8 2.8-.5s1.6 1.4 2.4-.2 1.4-.6 2.3.7";
const ICON_MICROFONO: &str = "M12 2.5a3.5 3.5 0 0 1 3.5 3.5v5a3.5 3.5 0 0 1 -7 0v-5a3.5 3.5 0 0 1 3.5 -3.5z M5 11.5a7 7 0 0 0 14 0M12 18.5V22M8.5 22h7";
const ICON_CONVERTI: &str = "M4 8.5h15l-3.5-3.5M20 15.5H5l3.5 3.5";
const ICON_PDF: &str = "M6 2.5h8.5L19 7v14.5H6z M14 2.5V7h5 M9 12h6M9 15.5h6";

pub(super) fn lab_icon(lab: Lab) -> &'static str {
    match lab {
        Lab::Home => ICON_HOME,
        Lab::Immagini => ICON_MICROSCOPIO,
        Lab::Anonimizza => ICON_ANONIMO,
        Lab::Figura => ICON_FIGURA,
        Lab::Dati => ICON_PIASTRA,
        Lab::Citometria => ICON_CITOMETRIA,
        Lab::Sequenze => ICON_SEQUENZE,
        Lab::Referti => ICON_REFERTO,
        Lab::Trascrivi => ICON_MICROFONO,
        Lab::Converti => ICON_CONVERTI,
        Lab::Pdf => ICON_PDF,
        Lab::Video => ic::WEB,
        Lab::Firma => ic::PEN,
    }
}

/// Le sei immagini di «Inizio» (disegnate per Cedro, 480×360).
fn tile_image(i: usize) -> Option<Image> {
    static IMAGES: OnceLock<Vec<Option<Image>>> = OnceLock::new();
    const DATA: [&[u8]; 6] = [
        include_bytes!("../../../assets/labs/vetrino.jpg"),
        include_bytes!("../../../assets/labs/radiografia.jpg"),
        include_bytes!("../../../assets/labs/microscopia.jpg"),
        include_bytes!("../../../assets/labs/tabella.jpg"),
        include_bytes!("../../../assets/labs/referto.jpg"),
        include_bytes!("../../../assets/labs/audio.jpg"),
    ];
    IMAGES
        .get_or_init(|| {
            DATA.iter()
                .map(|d| {
                    let img = image::load_from_memory(d).ok()?.to_rgba8();
                    Image::from_rgba(img.width(), img.height(), img.as_raw())
                })
                .collect()
        })
        .get(i)
        .cloned()
        .flatten()
}

thread_local! {
    /// L'alone di ogni file già visto: la miniatura ridotta a pochi pixel.
    static HALOS: RefCell<HashMap<PathBuf, (u32, u32, Image)>> = RefCell::new(HashMap::new());
}

pub(super) fn halo(app: &App, i: usize) -> Option<Image> {
    let file = app.files.get(i)?;
    let thumb = app.media_of(&file.path)?.thumb.as_ref()?;
    HALOS.with(|h| {
        let mut h = h.borrow_mut();
        if let Some((w, hh, img)) = h.get(&file.path) {
            if (*w, *hh) == (thumb.w, thumb.h) {
                return Some(img.clone());
            }
        }
        if h.len() > 64 {
            h.clear();
        }
        let img = thumb.tiny(8, 6)?;
        h.insert(file.path.clone(), (thumb.w, thumb.h, img.clone()));
        Some(img)
    })
}

/// La pagina su cui si sta lavorando (per i colori): a «Inizio» con un file quella del marchio.
pub(super) fn colors(app: &App) -> (Rgb, Rgb) {
    lab_colors(app.lab)
}

fn frame(f: &mut Frame, app: &App) {
    f.p.clear(LABS_FRAME);
    f.p.rrect_vgrad(0.0, 0.0, f.w, (f.h * 0.5).round(), 0.0, LABS_FRAME_HI, LABS_FRAME);
    f.caption((0.0, 0.0, f.w, TOP));
    f.p.symbol_labs(24.0, 17.0, 30.0);
    f.p.text("Cedro", 64.0, 17.0, 120.0, 30.0, 22.0, BOLD, LABS_INK, Align::Left);
    let cw = f.measure("Cedro", 22.0, BOLD);
    f.p.text("4 Labs", 64.0 + cw + 8.0, 17.0, 120.0, 30.0, 22.0, BOLD, LABS_LEAF, Align::Left);
    f.window_controls(f.w, 0.0, 48.0, LABS_INK, LABS_FRAME_HI);
    // Mentre lavora o scarica un componente, la riga dice cosa usa; a riposo che tutto resta sul PC.
    let left = match super::cedro::status_line(f, app, &crate::ui::theme::TINT_MELANZANA, false, 32.0) {
        Some(x) => x,
        None => {
            // Cedro lavora tutto sul computer: lo si dice in alto, dove in laboratorio lo si cerca.
            let local = "Niente esce da questo PC";
            let lw = f.measure(local, 15.0, SEMI);
            let lx = f.w - 3.0 * 46.0 - 26.0 - lw;
            f.p.disc_a(lx - 16.0, 32.0, 9.0, LABS_LEAF, 0.22);
            f.p.circle(lx - 16.0, 32.0, 5.0, Some(LABS_LEAF), None);
            f.p.text(local, lx, 17.0, lw + 4.0, 30.0, 15.0, SEMI, LABS_LEAF, Align::Left);
            lx - 16.0 - 9.0
        }
    };
    // Il caso su cui si lavora e l'elenco dei lavori di oggi.
    let jobs_w = lavori_button(f, app, left - 14.0);
    let cx = 64.0 + cw + 8.0 + f.measure("4 Labs", 22.0, BOLD) + 22.0;
    campione_field(f, app, cx, left - 14.0 - jobs_w - 12.0 - cx);

    // Le voci si stringono un poco se la finestra è bassa: tutte restano visibili, sopra i pulsanti in fondo.
    let voci = (1 + Lab::LAB.len() + Lab::STANDARD.len()) as f32;
    let room = f.h - PAD - STATUS - 132.0 - (TOP + 4.0) - 2.0 * 38.0 - 6.0;
    let step = (room / voci).clamp(44.0, 54.0).floor();
    let mut y = TOP + 4.0;
    rail_item(f, y, step, Lab::Home, Lab::Home.name(), app.lab == Lab::Home, Act::Lab(Lab::Home));
    y += step;
    rail_heading(f, "Laboratorio", y);
    y += 38.0;
    for lab in Lab::LAB {
        rail_item(f, y, step, lab, lab.name(), app.lab == lab, Act::Lab(lab));
        y += step;
    }
    rail_heading(f, "Cedro di sempre", y);
    y += 38.0;
    for lab in Lab::STANDARD {
        rail_item(f, y, step, lab, lab.name(), app.lab == lab, Act::Lab(lab));
        y += step;
    }
    // Il bordo della barra si trascina: da sole icone fino a larga.
    let rw = rail_w(f);
    grip(f, (rw - 7.0, TOP + 4.0, 14.0, f.h - TOP - STATUS - 8.0), Act::LabRailGrip);
    let small = rail_icons(f);
    let (toggle_label, toggle_icon) = rail_toggle(small);
    let items = [(toggle_label, toggle_icon, Act::RailToggle), ("Impostazioni", ic::SETTINGS, Act::OpenSettings), ("Guida", ic::HELP, Act::OpenGuide)];
    for (k, (label, icon, act)) in items.into_iter().enumerate() {
        let r = (12.0, f.h - PAD - STATUS - 132.0 + k as f32 * 44.0, rail_w(f) - 24.0, 40.0);
        let t = f.hover_t(&act, true);
        if t > 0.01 {
            f.p.rrect_a(r.0, r.1, r.2, r.3, 10.0, WHITE, 0.07 * t);
        }
        if small {
            f.icon(icon, r.0 + (r.2 - 22.0) / 2.0, r.1 + 9.0, 22.0, LABS_MUTED);
            rail_tip(f, r, &act, label);
        } else {
            f.icon(icon, r.0 + 14.0, r.1 + 9.0, 22.0, LABS_MUTED);
            f.p.text(label, r.0 + 50.0, r.1, r.2 - 56.0, r.3, 16.0, SANS, LABS_MUTED, Align::Left);
        }
        f.focus_ring(r, 10.0, &act);
        f.hit(r, act);
    }
}

/// Il titoletto di un gruppo della barra; ridotta, una lineetta al suo posto.
fn rail_heading(f: &mut Frame, label: &str, y: f32) {
    let w = rail_w(f);
    if rail_icons(f) {
        f.p.rrect_a(22.0, y + 20.0, w - 44.0, 2.0, 1.0, LABS_MUTED, 0.45);
    } else {
        f.p.text(label, 24.0, y + 8.0, w - 40.0, 26.0, 14.5, SEMI, LABS_MUTED, Align::Left);
    }
}

/// Un testo già tradotto, segnato perché il disegno non lo traduca una seconda volta.
fn tt(s: &str) -> String {
    crate::i18n::lit(&crate::i18n::tr_string(s))
}

/// Il campo «Campione» in alto, sempre allo stesso posto: il codice in uso, o «nessuno».
/// Sta accanto al nome, non occupa una fascia. Un clic apre la finestrella con codice e nota.
fn campione_field(f: &mut Frame, app: &App, x: f32, room: f32) {
    let act = Act::CasoApri;
    let (h, y) = (36.0, 14.0);
    let hover = f.hover_t(&act, true);
    let label = tt("Campione");
    let (code, set) = match &app.caso {
        Some(c) => (crate::i18n::lit(&c.code), true),
        None => (tt("nessuno"), false),
    };
    let (lw, cw) = (f.measure(&label, 14.5, SEMI), f.measure(&code, 14.5, if set { BOLD } else { SANS }));
    let mut w = 12.0 + lw + 10.0 + cw + 6.0 + 10.0 + 16.0 + 10.0;
    let note = app.caso.as_ref().filter(|c| !c.note.is_empty()).map(|c| crate::i18n::lit(&c.note));
    let nw = note.as_ref().map(|n| f.measure(n, 14.0, SANS)).unwrap_or(0.0);
    let show_note = note.is_some() && w + 10.0 + nw <= room;
    if show_note {
        w += 10.0 + nw;
    }
    let w = w.min(room.max(80.0));
    f.p.rrect_a(x, y, w, h, 8.0, WHITE, 0.07 + 0.06 * hover);
    f.p.rrect_line(x, y, w, h, 8.0, LABS_LINE, 1.5, 1.0, None);
    let mut tx = x + 12.0;
    f.p.text(&label, tx, y, lw + 2.0, h, 14.5, SEMI, LABS_MUTED, Align::Left);
    tx += lw + 10.0;
    let room_code = (x + w - 36.0 - tx).max(10.0);
    let shown = crate::i18n::lit(&f.p.ellipsize(&code, 14.5, if set { BOLD } else { SANS }, room_code));
    f.p.text(&shown, tx, y, room_code + 2.0, h, 14.5, if set { BOLD } else { SANS }, if set { LABS_INK } else { LABS_MUTED }, Align::Left);
    if show_note {
        f.p.text(note.as_deref().unwrap_or(""), tx + cw + 10.0, y, nw + 4.0, h, 14.0, SANS, LABS_MUTED, Align::Left);
    }
    f.icon(ic::CHEVRON_DOWN, x + w - 28.0, y + 9.0, 18.0, LABS_MUTED);
    f.focus_ring((x, y, w, h), 8.0, &act);
    f.hit((x, y, w, h), act);
}

/// La riga di stato in fondo: quanti file sono scelti, il campione, dove si salva, l'ultimo lavoro.
fn status_bar(f: &mut Frame, app: &App) {
    let y = f.h - STATUS;
    f.p.fill(0.0, y, f.w, 1.0, LABS_LINE);
    let mut x = 22.0;
    let mut item = |f: &mut Frame, text: &str, strong: bool| {
        let font = if strong { SEMI } else { SANS };
        let w = f.measure(text, 13.5, font);
        f.p.text(text, x, y, w + 4.0, STATUS, 13.5, font, if strong { LABS_INK } else { LABS_MUTED }, Align::Left);
        x += w + 26.0;
    };
    if !app.files.is_empty() && app.lab != Lab::Home {
        let vis = app.visible();
        let n = vis.iter().filter(|&&i| app.files[i].checked).count();
        let t = if n == 1 { tt("1 file scelto") } else { tt(&format!("{n} file scelti")) };
        item(f, &t, true);
    }
    let camp = match &app.caso {
        Some(c) => format!("{} {}", crate::i18n::tr_string("Campione"), c.code),
        None => tt("Nessun campione"),
    };
    item(f, &crate::i18n::lit(&camp), false);
    let dest = match &app.dest {
        None => tt("Salva accanto all'originale"),
        Some(p) => crate::i18n::lit(&format!("{} {}", crate::i18n::tr_string("Salva in"), crate::ui::model::short_dir(p))),
    };
    item(f, &dest, false);
    if let Some(l) = crate::caso::di_oggi(&app.lavori).first() {
        let n = l.outputs.len();
        let fatti = if n == 1 { crate::i18n::tr_string("1 file") } else { crate::i18n::tr_string(&format!("{n} file")) };
        let line = crate::i18n::lit(&format!("{} {} · {} · {}", crate::i18n::tr_string("Ultimo lavoro:"), l.ora(), crate::i18n::tr_string(&l.what), fatti));
        let w = f.measure(&line, 13.5, SANS);
        let lx = (f.w - 22.0 - w).max(x);
        f.p.text(&line, lx, y, f.w - 22.0 - lx, STATUS, 13.5, SANS, LABS_MUTED, Align::Left);
    }
}

/// «Lavori» con quanti ne sono usciti oggi, a destra prima di «Niente esce da questo PC». Ritorna la larghezza.
fn lavori_button(f: &mut Frame, app: &App, right: f32) -> f32 {
    let act = Act::LavoriApri;
    let n = crate::caso::di_oggi(&app.lavori).len();
    let label = crate::i18n::tr_string("Lavori");
    let count = if n > 0 { n.to_string() } else { String::new() };
    let lw = f.measure(&label, 14.5, SEMI);
    let cw = if n > 0 { f.measure(&count, 14.5, BOLD) + 6.0 } else { 0.0 };
    let (w, h, y) = (lw + cw + 28.0, 36.0, 14.0);
    let x = right - w;
    let hover = f.hover_t(&act, true);
    if app.lavori_aperti {
        f.p.rrect_a(x, y, w, h, 10.0, WHITE, 0.14);
    } else {
        f.p.rrect_a(x, y, w, h, 10.0, WHITE, 0.06 * hover);
    }
    f.p.rrect_line(x, y, w, h, 10.0, LABS_LINE, 1.5, 1.0, None);
    f.p.text(&label, x + 14.0, y, lw + 2.0, h, 14.5, SEMI, LABS_INK, Align::Left);
    if n > 0 {
        f.p.text(&count, x + 14.0 + lw + 6.0, y, cw, h, 14.5, BOLD, LABS_LEAF, Align::Left);
    }
    f.focus_ring((x, y, w, h), 10.0, &act);
    f.hit((x, y, w, h), act);
    w
}

/// L'elenco dei lavori di oggi: cosa si è fatto, per quale caso, i nomi dei file usciti e, per ognuno,
/// il testo da incollare nel quaderno.
fn lavori_page(f: &mut Frame, app: &App, area: R) {
    let pal = f.pal;
    f.p.rrect(area.0, area.1, area.2, area.3, 16.0, Some(pal.work), None);
    let list = crate::caso::di_oggi(&app.lavori);
    let inner = (area.0 + 32.0, area.1 + 26.0, area.2 - 64.0, area.3 - 40.0);
    f.text("Lavori di oggi", inner.0, inner.1, inner.2 - 300.0, 44.0, 32.0, BOLD, pal.text);
    // Il registro di tutti i lavori ricordati (non solo di oggi), in Excel con i filtri: per una pratica o un controllo.
    let reg = (inner.0 + inner.2 - 280.0, inner.1 + 2.0, 280.0, 42.0);
    f.primary(reg, "Registro in Excel", None, 15.5, Act::LavoriEsporta, !app.lavori.is_empty());
    let sub = if list.is_empty() { "Ancora nessuno. Ogni lavoro finisce qui, con i nomi dei file usciti." } else { "Gli originali non sono mai stati toccati." };
    f.text(sub, inner.0, inner.1 + 46.0, inner.2 - 300.0, 26.0, 16.5, SANS, pal.muted);
    let mut top = inner.1 + 88.0;
    match &app.lavori_esportato {
        Some(Ok(p)) => {
            let nome = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let riga = format!("{} {} · {}", crate::i18n::tr("Registro salvato:"), nome, super::super::model::short_dir(p.parent().unwrap_or(p)));
            f.text(&riga, inner.0, top - 10.0, inner.2 - 140.0, 26.0, 15.0, SEMI, pal.ok);
            f.button((inner.0 + inner.2 - 120.0, top - 14.0, 120.0, 34.0), "Apri", None, 14.5, Act::OpenPath(p.clone()));
            top += 30.0;
        }
        Some(Err(e)) => {
            f.text(&format!("{} {e}", crate::i18n::tr("Registro non salvato:")), inner.0, top - 10.0, inner.2, 26.0, 15.0, SEMI, pal.bad);
            top += 30.0;
        }
        None => {}
    }
    let body = (inner.0, top, inner.2, inner.3 - (top - inner.1));
    let list: Vec<(usize, &crate::caso::Lavoro)> = list.into_iter().enumerate().collect();
    crate::ui::views::scrolled(f, body, Scroll::Lavori, |f| {
        let mut y = body.1;
        for (i, l) in &list {
            let shown = l.outputs.len().min(6);
            let rows = shown + usize::from(l.outputs.len() > shown);
            let h = 46.0 + rows as f32 * 22.0 + 16.0;
            f.p.rrect_a(body.0, y + h - 1.0, body.2, 1.0, 0.0, pal.border, 1.0);
            let head = format!("{}  ·  {}", l.ora(), crate::i18n::tr_string(&l.what));
            f.p.text(&head, body.0, y + 8.0, body.2 - 260.0, 28.0, 17.0, BOLD, pal.text, Align::Left);
            if !l.caso.is_empty() {
                let hw = f.measure(&head, 17.0, BOLD);
                f.p.text(&format!("{} {}", crate::i18n::tr_string("Caso"), l.caso), body.0 + hw + 16.0, y + 8.0, (body.2 - 250.0 - hw - 16.0 - 12.0).clamp(20.0, 260.0), 28.0, 15.0, SEMI, pal.muted, Align::Left);
            }
            for (k, name) in l.outputs.iter().take(shown).enumerate() {
                f.p.text(name, body.0 + 4.0, y + 44.0 + k as f32 * 22.0, body.2 - 280.0, 22.0, 15.0, SANS, pal.text, Align::Left);
            }
            if l.outputs.len() > shown {
                let more = crate::i18n::tr_string(&format!("… e altri {} file", l.outputs.len() - shown));
                f.p.text(&more, body.0 + 4.0, y + 44.0 + shown as f32 * 22.0, body.2 - 280.0, 22.0, 15.0, SANS, pal.muted, Align::Left);
            }
            let copied = app.quaderno_copiato == Some(*i);
            let label = if copied { "Copiato" } else { "Copia per il quaderno" };
            f.button((body.0 + body.2 - 250.0, y + 6.0, 240.0, 38.0), label, None, 15.0, Act::Quaderno(*i));
            y += h + 6.0;
        }
        y - body.1
    });
}

/// La finestrella del caso: il codice (entra nei nomi dei file) e una nota libera.
pub fn caso_dialog(f: &mut Frame, app: &App) {
    let pal = f.pal;
    f.p.fill_a(0.0, 0.0, f.w, f.h, (0, 0, 0), 0.35);
    f.hit((0.0, 0.0, f.w, f.h), Act::CasoChiudi);
    let w = 560.0f32.min(f.w - 32.0);
    let h = 348.0;
    let (x, y) = ((f.w - w) / 2.0, ((f.h - h) / 2.0).max(8.0));
    f.p.shadow(x, y, w, h, 12.0, 18.0, 0.35, 8.0);
    f.card((x, y, w, h), 12.0);
    f.hit((x, y, w, h), Act::Nothing);
    let (cx, cw) = (x + 28.0, w - 56.0);
    let mut cy = y + 24.0;
    f.text("Caso o campione", cx, cy, cw, 34.0, 24.0, SEMI, pal.text);
    cy += 40.0;
    f.para("Se c'è, il codice entra nei nomi dei file che Cedro scrive, dopo la data. Resta finché non lo togli.", cx, cy, cw, 15.0, SANS, pal.muted, 1.4, 3);
    cy += 66.0;
    f.text("Codice", cx, cy, cw, 22.0, 14.0, SEMI, pal.muted);
    cy += 24.0;
    f.field((cx, cy, cw, 42.0), Field::CasoCodice, &app.caso_bozza.0, "V-2026-0457", 16.0, false);
    cy += 54.0;
    f.text("Nota (per te, non entra nei nomi)", cx, cy, cw, 22.0, 14.0, SEMI, pal.muted);
    cy += 24.0;
    f.field((cx, cy, cw, 42.0), Field::CasoNota, &app.caso_bozza.1, "Luna, labrador", 16.0, false);
    cy += 62.0;
    let bw = 130.0;
    if app.caso.is_some() {
        f.button((cx, cy, 150.0, 46.0), "Togli il caso", None, 16.0, Act::CasoTogli);
    }
    f.button((cx + cw - 2.0 * bw - 12.0, cy, bw, 46.0), "Annulla", None, 16.0, Act::CasoChiudi);
    f.primary((cx + cw - bw, cy, bw, 46.0), "Metti", None, 16.0, Act::CasoOk, !crate::caso::pulisci(&app.caso_bozza.0).is_empty());
}

/// Una voce della barra: l'icona su una piastrella sfumata del suo colore, e la voce scelta che si
/// accende di quel colore.
fn rail_item(f: &mut Frame, y: f32, step: f32, lab: Lab, label: &str, on: bool, act: Act) {
    let (deep, bright) = lab_colors(lab);
    let small = rail_icons(f);
    let r = (if small { 8.0 } else { 12.0 }, y, rail_w(f) - if small { 16.0 } else { 24.0 }, step - 4.0);
    if on {
        f.p.rrect(r.0, r.1, r.2, r.3, 12.0, Some(mix(bright, LABS_FRAME, 0.74)), Some((mix(bright, LABS_FRAME, 0.45), 1.0)));
    } else {
        let t = f.hover_t(&act, true);
        if t > 0.01 {
            f.p.rrect_a(r.0, r.1, r.2, r.3, 12.0, WHITE, 0.07 * t);
        }
    }
    // La piastrella di 37 con il disegno di 26: grande abbastanza da riconoscerlo al volo.
    let ts = 37.0f32.min(r.3 - 6.0);
    let (tx, ty) = (if small { r.0 + (r.2 - ts) / 2.0 } else { r.0 + 7.0 }, y + (r.3 - ts) / 2.0);
    f.p.shadow(tx, ty, ts, ts, 10.0, 5.0, 0.3, 2.0);
    f.p.rrect_vgrad(tx, ty, ts, ts, 10.0, bright, deep);
    f.p.rrect_line(tx, ty, ts, ts, 10.0, WHITE, 1.0, 0.22, None);
    let is = ts * 26.0 / 37.0;
    f.icon(lab_icon(lab), tx + (ts - is) / 2.0, ty + (ts - is) / 2.0, is, WHITE);
    if small {
        rail_tip(f, r, &act, label);
        f.focus_ring(r, 12.0, &act);
        f.hit(r, act);
        return;
    }
    let c = if on { WHITE } else { LABS_INK };
    // Si traduce prima di andare a capo: le righe spezzate non si ritroverebbero nella tabella.
    let label = &crate::i18n::lit(&crate::i18n::tr_string(label));
    let (lx, lw) = (r.0 + 56.0, r.2 - 64.0);
    let size = 16.0;
    if f.measure(label, size, SEMI) <= lw {
        f.p.text(label, lx, y, lw, r.3, size, SEMI, c, Align::Left);
    } else {
        // Le voci lunghe vanno su due righe invece di finire con i puntini.
        let lines = f.p.wrap_lines(label, size, SEMI, lw, 2);
        let lh = 19.0;
        let top = y + (r.3 - lh * lines.len() as f32) / 2.0;
        for (k, line) in lines.iter().enumerate() {
            f.p.text(&crate::i18n::lit(line), lx, top + k as f32 * lh, lw, lh, size, SEMI, c, Align::Left);
        }
    }
    f.focus_ring(r, 12.0, &act);
    f.hit(r, act);
}

pub fn draw(f: &mut Frame, app: &App) {
    frame(f, app);
    status_bar(f, app);
    let rail = rail_w(f);
    let area = (rail, TOP, f.w - rail - PAD, f.h - TOP - PAD - STATUS);
    if app.lavori_aperti {
        lavori_page(f, app, area);
        return;
    }
    let side = side_w(f, area.2);
    let stage = (area.0, area.1, area.2 - side - PAD, area.3);
    let panel = (area.0 + area.2 - side, area.1, side, area.3);
    match app.lab {
        Lab::Home if app.files.is_empty() => home(f, app, area),
        Lab::Home => {
            stage_draw(f, app, stage);
            file_card(f, app, panel);
        }
        Lab::Trascrivi if app.dett.vivo => super::dettato::draw(f, app, stage, panel),
        Lab::Referti | Lab::Trascrivi => page(f, app, area),
        _ => {
            stage_draw(f, app, stage);
            side_panel(f, app, panel);
        }
    }
    // Il bordo del pannello, tra il file e i comandi: si trascina per dare più spazio all'uno o agli altri.
    let pagina_intera = matches!(app.lab, Lab::Referti) || (app.lab == Lab::Trascrivi && !app.dett.vivo);
    if !(app.lab == Lab::Home && app.files.is_empty()) && !pagina_intera {
        grip(f, (stage.0 + stage.2 - 2.0, area.1 + 8.0, PAD + 4.0, area.3 - 16.0), Act::LabSideGrip);
    }
}

/// «Firma e manda referti» e «Trascrivi e riassumi»: le pagine di Cedro su una scheda chiara.
fn page(f: &mut Frame, app: &App, area: R) {
    let pal = f.pal;
    f.p.rrect(area.0, area.1, area.2, area.3, 16.0, Some(pal.work), None);
    let mut r = (area.0 + 28.0, area.1 + 22.0, area.2 - 56.0, area.3 - 40.0);
    if app.lab == Lab::Referti {
        // Le altre cose che si fanno con un referto stanno in altre pagine: qui le scorciatoie.
        let mut x = r.0;
        f.text("Anche:", x, r.1, 70.0, 40.0, 15.0, SEMI, pal.muted);
        x += f.measure("Anche:", 15.0, SEMI) + 14.0;
        // Le scorciatoie per radiografie e vetrini solo se in coda c'è un DICOM o un vetrino.
        // Il referto si può anche dettare: apre «Detta dal vivo», e il Word torna qui da firmare.
        let dw = f.measure("Detta il referto", 15.0, SEMI) + 60.0;
        let (deep, bright) = lab_colors(Lab::Trascrivi);
        let act = Act::DettaOra(true);
        let t = f.hover_t(&act, true);
        f.p.rrect_vgrad(x, r.1, dw, 40.0, 10.0, mix(bright, WHITE, 0.1 * t), deep);
        f.icon(ICON_MICROFONO, x + 14.0, r.1 + 10.0, 20.0, WHITE);
        f.text("Detta il referto", x + 42.0, r.1, dw - 46.0, 40.0, 15.0, SEMI, WHITE);
        f.focus_ring((x, r.1, dw, 40.0), 10.0, &act);
        f.hit((x, r.1, dw, 40.0), act);
        x += dw + 10.0;
        let scorciatoie = [("Radiografie per il proprietario", Lab::Immagini, "rx"), ("Pacchetto per un consulto", Lab::Immagini, "consult"), ("PDF in Word", Lab::Pdf, "docx")];
        let (dicom, vetrini) = (app.first_dicom().is_some(), app.first_slide().is_some());
        for (label, lab, id) in scorciatoie.into_iter().filter(|(_, _, id)| match *id {
            "rx" => dicom,
            "consult" => vetrini,
            _ => true,
        }) {
            let w = f.measure(label, 15.0, SEMI) + 32.0;
            f.button((x, r.1, w, 40.0), label, None, 15.0, Act::LabGo(lab, id));
            x += w + 10.0;
        }
        r = (r.0, r.1 + 56.0, r.2, r.3 - 56.0);
        firma_page(f, app, r, f.simple);
    } else {
        // Le due schede: «Da un file audio» (com'è sempre stata) e «Detta dal vivo».
        super::dettato::schede(f, app, r.0, r.1, false);
        r = (r.0, r.1 + 56.0, r.2, r.3 - 56.0);
        transcribe_page(f, app, r, f.simple);
    }
}

/// I formati che Cedro 4 Labs legge, per la ricerca di «Inizio»: sigla, che cos'è, chi lo scrive, la pagina.
const FORMATI: &[(&str, &str, &str, Lab)] = &[
    ("SVS", "Vetrino digitale", "Aperio, Leica", Lab::Immagini),
    ("NDPI", "Vetrino digitale", "Hamamatsu NanoZoomer", Lab::Immagini),
    ("MRXS", "Vetrino digitale", "3DHistech Pannoramic", Lab::Immagini),
    ("DICOM WSI", "Vetrino digitale, cartella di .dcm", "Leica Aperio GT 450, Philips, 3DHistech, Hamamatsu", Lab::Immagini),
    ("GEOJSON", "Annotazioni di un vetrino", "QuPath, anche da cellule e rilevamenti", Lab::Immagini),
    ("DICOM", "Radiografia, TAC, ecografia", "DCM, tutte le modalità", Lab::Immagini),
    ("CZI", "Microscopia", "Zeiss", Lab::Immagini),
    ("ND2", "Microscopia", "Nikon NIS-Elements", Lab::Immagini),
    ("LIF", "Microscopia", "Leica LAS X", Lab::Immagini),
    ("TIFF", "Immagine a 16 bit, OME-TIFF", "microscopi e scanner", Lab::Immagini),
    ("FCS", "Citometria a flusso 2.0, 3.0, 3.1", "BD FACSCanto e LSRFortessa, Beckman CytoFLEX, Cytek, Sony", Lab::Citometria),
    ("LMD", "Citometria a flusso", "Beckman Coulter", Lab::Citometria),
    ("AB1", "Sequenziamento Sanger", "Applied Biosystems 3130, 3500, 3730, SeqStudio", Lab::Sequenze),
    ("SCF", "Sequenziamento Sanger", "Staden e programmi di analisi", Lab::Sequenze),
    ("XML", "Elettroforesi, TapeStation", "Agilent 4150 e 4200 TapeStation: D1000, D5000, HS, RNA, gDNA", Lab::Dati),
    ("XML", "Elettroforesi, Bioanalyzer", "Agilent 2100 Bioanalyzer: DNA, RNA Nano e Pico, small RNA", Lab::Dati),
    ("CSV", "Elettroforesi, Fragment Analyzer", "Agilent 5200, 5300, 5400 e Femto Pulse (ProSize)", Lab::Dati),
    ("CSV", "Tabella", "lettori di piastre, qPCR, contacellule", Lab::Dati),
    ("XLSX", "Excel", "lettori di piastre, qPCR", Lab::Dati),
    ("PDF", "Referto, documento", "", Lab::Referti),
    ("DOCX", "Referto Word", "", Lab::Referti),
    ("MP3", "Audio", "dettato o riunione", Lab::Trascrivi),
    ("WAV", "Audio", "dettato o riunione", Lab::Trascrivi),
    ("M4A", "Audio", "registratore del telefono", Lab::Trascrivi),
];

/// Le righe che rispondono alla ricerca: i formati e gli strumenti che Cedro riconosce.
fn cerca(q: &str) -> Vec<(String, String, String, Lab)> {
    let parole: Vec<String> = q.split_whitespace().map(|p| p.to_lowercase()).collect();
    if parole.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(String, String, String, Lab)> = Vec::new();
    let mut prova = |sigla: String, cosa: String, chi: String, lab: Lab| {
        let tutto = format!("{sigla} {cosa} {chi} {}", crate::i18n::tr_string(lab.name())).to_lowercase();
        if parole.iter().all(|p| tutto.contains(p.as_str())) {
            out.push((sigla, cosa, chi, lab));
        }
    };
    for (sigla, cosa, chi, lab) in FORMATI {
        prova(sigla.to_string(), crate::i18n::tr_string(cosa), chi.to_string(), *lab);
    }
    for p in crate::strumenti::profili() {
        let sigla = p.estensioni.iter().map(|e| e.to_ascii_uppercase()).collect::<Vec<_>>().join(" · ");
        let chi = if p.nome.starts_with(p.produttore) { p.nome.to_string() } else { format!("{} {}", p.produttore, p.nome) };
        prova(sigla, crate::i18n::tr_string(p.tecnica.nome()), chi, Lab::Dati);
    }
    out
}

/// Le tessere delle pagine dei dati non hanno una foto: si disegnano un dot plot, un cromatogramma e un
/// elettroferogramma finti.
fn tile_dati(i: usize) -> Option<Image> {
    static IMAGES: OnceLock<[Option<Image>; 3]> = OnceLock::new();
    IMAGES
        .get_or_init(|| {
            let (w, h) = (480usize, 360usize);
            // Il dot plot: tre popolazioni a densità, sul fondo scuro dei programmi dei citometri.
            let mut conta = vec![0u32; w * h];
            let mut seme = 0x2545_F491_4F6C_DD1Du64;
            let mut u = || {
                seme ^= seme << 13;
                seme ^= seme >> 7;
                seme ^= seme << 17;
                (seme >> 11) as f32 / (1u64 << 53) as f32
            };
            for k in 0..60000 {
                let (cx, cy, sx, sy) = match k % 10 {
                    0..=4 => (0.36, 0.40, 0.06, 0.07),
                    5..=7 => (0.62, 0.66, 0.08, 0.06),
                    _ => (0.20, 0.78, 0.05, 0.05),
                };
                let (a, b) = (u().max(1e-6), u());
                let r = (-2.0 * a.ln()).sqrt();
                let (gx, gy) = (r * (6.2832 * b).cos(), r * (6.2832 * b).sin());
                let x = ((cx + sx * gx) * w as f32) as isize;
                let y = ((cy + sy * gy) * h as f32) as isize;
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                    conta[y as usize * w + x as usize] += 1;
                }
            }
            let max = conta.iter().copied().max().unwrap_or(1) as f32;
            let mut rgba = vec![0u8; w * h * 4];
            for (k, &c) in conta.iter().enumerate() {
                let col = if c == 0 { [16, 12, 26] } else { crate::citometria::grafico::colore_densita(((c + 1) as f32).ln() / (max + 1.0).ln()) };
                rgba[k * 4..k * 4 + 3].copy_from_slice(&col);
                rgba[k * 4 + 3] = 255;
            }
            let cito = Image::from_rgba(w as u32, h as u32, &rgba);
            // Il cromatogramma: quattro tracce di picchi colorati su carta bianca.
            let seq = tiny_skia::Pixmap::new(w as u32, h as u32).and_then(|mut pm| {
                pm.fill(tiny_skia::Color::from_rgba8(255, 255, 255, 255));
                let base = h as f32 * 0.56;
                let mut basi: Vec<(usize, f32, f32)> = Vec::new();
                let mut x = 8.0;
                while x < w as f32 {
                    basi.push(((u() * 4.0) as usize % 4, x, 0.45 + 0.5 * u()));
                    x += 15.0;
                }
                for (k, c) in crate::sequenze::grafico::COLORI.iter().enumerate() {
                    let mut pb = tiny_skia::PathBuilder::new();
                    for px in 0..w {
                        let xf = px as f32;
                        let mut v = 0.0f32;
                        for (b, bx, alto) in basi.iter().filter(|(b, bx, _)| *b == k && (bx - xf).abs() < 20.0) {
                            let _ = b;
                            v += alto * (-((xf - bx) * (xf - bx)) / 18.0).exp();
                        }
                        let y = base - v * (base - 26.0);
                        if px == 0 {
                            pb.move_to(xf, y);
                        } else {
                            pb.line_to(xf, y);
                        }
                    }
                    if let Some(path) = pb.finish() {
                        let mut paint = tiny_skia::Paint::default();
                        paint.set_color_rgba8(c[0], c[1], c[2], 255);
                        paint.anti_alias = true;
                        let st = tiny_skia::Stroke { width: 2.2, ..Default::default() };
                        pm.stroke_path(&path, &paint, &st, tiny_skia::Transform::identity(), None);
                    }
                }
                Image::from_rgba(w as u32, h as u32, pm.data())
            });
            // L'elettroferogramma: i due marker, un picco largo d'oro, sopra la griglia chiara.
            let elet = tiny_skia::Pixmap::new(w as u32, h as u32).and_then(|mut pm| {
                pm.fill(tiny_skia::Color::from_rgba8(255, 255, 255, 255));
                let base = h as f32 * 0.6;
                let mut paint = tiny_skia::Paint::default();
                paint.anti_alias = true;
                paint.set_color_rgba8(0xE4, 0xDC, 0xEC, 255);
                for k in 1..8 {
                    let x = k as f32 * w as f32 / 8.0;
                    if let Some(r) = tiny_skia::Rect::from_xywh(x, 18.0, 1.0, base - 18.0) {
                        pm.fill_rect(r, &paint, tiny_skia::Transform::identity(), None);
                    }
                }
                let picchi = [(0.08f32, 0.85f32, 0.012f32), (0.92, 0.75, 0.012), (0.47, 0.62, 0.09), (0.24, 0.18, 0.02)];
                let mut pb = tiny_skia::PathBuilder::new();
                pb.move_to(0.0, base);
                for px in 0..w {
                    let t = px as f32 / w as f32;
                    let v: f32 = picchi.iter().map(|(c, a, s)| a * (-((t - c) * (t - c)) / (2.0 * s * s)).exp()).sum();
                    pb.line_to(px as f32, base - v * (base - 26.0));
                }
                pb.line_to(w as f32, base);
                pb.close();
                if let Some(path) = pb.finish() {
                    paint.set_color_rgba8(0xF2, 0xB6, 0x31, 80);
                    pm.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
                    paint.set_color_rgba8(0xA6, 0x6D, 0x00, 255);
                    let st = tiny_skia::Stroke { width: 2.6, ..Default::default() };
                    pm.stroke_path(&path, &paint, &st, tiny_skia::Transform::identity(), None);
                }
                Image::from_rgba(w as u32, h as u32, pm.data())
            });
            [cito, seq, elet]
        })
        .get(i)
        .cloned()
        .flatten()
}

/// La ricerca di «Inizio», sul fondo scuro.
fn cerca_campo(f: &mut Frame, app: &App, r: R) {
    let field = Field::LabsCerca;
    let editing = f.ui.edit == Some(field);
    let text = app.labs_cerca.as_str();
    f.p.rrect(r.0, r.1, r.2, r.3, 13.0, Some(LABS_FRAME_HI), Some((if editing { LABS_LEAF } else { LABS_LINE }, 1.5)));
    f.icon(ic::SEARCH, r.0 + 16.0, r.1 + (r.3 - 22.0) / 2.0, 22.0, LABS_MUTED);
    let tx = r.0 + 50.0;
    let room = r.2 - 50.0 - if text.is_empty() { 14.0 } else { 44.0 };
    let size = 17.0;
    f.p.push_clip(tx, r.1, room, r.3);
    if text.is_empty() && !editing {
        f.p.text("Cerca un formato o uno strumento: FCS, AB1, CZI, NanoZoomer, Tecan…", tx, r.1, room, r.3, size, SANS, LABS_MUTED, Align::Left);
    } else {
        if editing && f.ui.sel_all && !text.is_empty() {
            let tw = f.measure(text, size, SANS).min(room);
            f.p.rrect_a(tx - 2.0, r.1 + r.3 * 0.2, tw + 4.0, r.3 * 0.6, 3.0, LABS_LEAF, 0.35);
        }
        let caret: String = text.chars().take(f.ui.caret.min(text.chars().count())).collect();
        let cx = f.measure(&crate::i18n::lit(&caret), size, SANS);
        let shift = if editing && cx > room - 4.0 { cx - room + 4.0 } else { 0.0 };
        f.p.text(&crate::i18n::lit(text), tx - shift, r.1, room + shift + 400.0, r.3, size, SANS, LABS_INK, Align::Left);
        if editing && (f.ms / 530).is_multiple_of(2) {
            f.p.rrect_a(tx - shift + cx, r.1 + r.3 * 0.24, 1.5, r.3 * 0.52, 0.0, LABS_INK, 1.0);
        }
    }
    f.p.pop_clip();
    if editing {
        f.animating = true;
    }
    f.hit_kind(r, Act::Edit(field), crate::ui::core::HitKind::Text);
    if !text.is_empty() {
        let b = (r.0 + r.2 - 38.0, r.1 + (r.3 - 26.0) / 2.0, 26.0, 26.0);
        let via = Act::LabsCercaVia;
        let h = f.hover_t(&via, true);
        f.p.disc_a(b.0 + 13.0, b.1 + 13.0, 13.0, WHITE, 0.10 + 0.1 * h);
        f.icon(ic::CLOSE, b.0 + 6.0, b.1 + 6.0, 14.0, LABS_INK);
        f.hit(b, via);
    }
}

/// I formati trovati: sigla, che cos'è, chi lo scrive, e la pagina dove si apre (un clic ci porta).
fn risultati(f: &mut Frame, app: &App, r: R) {
    let righe = cerca(&app.labs_cerca);
    if righe.is_empty() {
        f.p.rrect(r.0, r.1, r.2, 90.0f32.min(r.3), 14.0, Some(LABS_FRAME_HI), Some((LABS_LINE, 1.0)));
        let t = crate::i18n::lit(&format!("{} «{}». {}", crate::i18n::tr_string("Nessun formato per"), app.labs_cerca.trim(), crate::i18n::tr_string("Trascina comunque il file: se Cedro lo sa leggere, apre la pagina giusta.")));
        f.text_c(&t, (r.0 + 20.0, r.1, r.2 - 40.0, 90.0), 16.0, SANS, LABS_MUTED);
        return;
    }
    let rh = 50.0;
    let max = (((r.3 - 8.0) / rh).floor() as usize).max(1);
    // Il riquadro è alto quanto le righe che mostra, non fino in fondo.
    let alto = (righe.len().min(max) as f32 * rh + 8.0).min(r.3);
    f.p.rrect(r.0, r.1, r.2, alto, 14.0, Some(LABS_FRAME_HI), Some((LABS_LINE, 1.0)));
    // Sigla, che cos'è, chi lo scrive e la pagina (a destra): le colonne di mezzo si dividono lo spazio.
    let (c1, c2) = (r.0 + 16.0, r.0 + 16.0 + 170.0);
    let pw = 250.0f32.min(r.2 * 0.24);
    let c4 = r.0 + r.2 - 16.0 - pw;
    let mezzo = (c4 - 16.0 - c2).max(40.0);
    let c3 = c2 + mezzo * 0.45;
    let mostrate = if righe.len() > max { max - 1 } else { righe.len() };
    for (k, (sigla, cosa, chi, lab)) in righe.iter().take(mostrate).enumerate() {
        let y = r.1 + 4.0 + k as f32 * rh;
        let act = Act::Lab(*lab);
        let (deep, bright) = lab_colors(*lab);
        if k > 0 {
            f.p.fill(r.0 + 1.0, y, r.2 - 2.0, 1.0, LABS_LINE);
        }
        if f.hovered(&act) {
            f.p.fill_a(r.0 + 1.0, y + 1.0, r.2 - 2.0, rh - 1.0, WHITE, 0.06);
        }
        let s = crate::i18n::lit(sigla);
        let sw = (f.measure(&s, 12.5, BOLD) + 16.0).min(160.0);
        f.p.rrect(c1, y + (rh - 26.0) / 2.0, sw, 26.0, 6.0, Some(deep), None);
        f.text_c(&s, (c1, y + (rh - 26.0) / 2.0, sw, 26.0), 12.5, BOLD, WHITE);
        f.p.text(&crate::i18n::lit(cosa), c2, y, c3 - c2 - 16.0, rh, 15.5, BOLD, LABS_INK, Align::Left);
        f.p.text(&crate::i18n::lit(chi), c3, y, c4 - 16.0 - c3, rh, 14.5, SANS, LABS_MUTED, Align::Left);
        let pagina = crate::i18n::lit(&format!("→ {}", crate::i18n::tr_string(lab.name())));
        f.p.text(&pagina, c4, y, pw, rh, 15.0, BOLD, bright, Align::Right);
        f.hit((r.0, y, r.2, rh), act);
    }
    if righe.len() > mostrate {
        let y = r.1 + 4.0 + mostrate as f32 * rh;
        let t = crate::i18n::lit(&format!("{} {}", righe.len() - mostrate, crate::i18n::tr_string("altri: scrivi qualcosa di più preciso")));
        f.p.text(&t, c1, y, r.2 - 32.0, rh, 14.5, SANS, LABS_MUTED, Align::Left);
    }
}

fn home(f: &mut Frame, app: &App, area: R) {
    let x = area.0 + 12.0;
    let w = area.2 - 24.0;
    f.p.text("Che file hai?", x, area.1 + 6.0, w, 50.0, 38.0, BOLD, LABS_INK, Align::Left);
    f.p.text("Trascinalo qui dentro: Cedro apre la pagina giusta. Oppure cerca il formato, o scegli il tipo di dato.", x, area.1 + 58.0, w, 28.0, 17.0, SANS, LABS_MUTED, Align::Left);
    cerca_campo(f, app, (x, area.1 + 100.0, w, 50.0));
    let top = area.1 + 100.0 + 50.0 + 18.0;
    let bottom = area.1 + area.3 - 44.0;
    if !app.labs_cerca.trim().is_empty() {
        risultati(f, app, (x, top, w, bottom - top - 8.0));
    } else {
        // Una tessera per tipo di dato (non per formato): sotto il nome, i formati che apre.
        let tiles: [(&str, &str, Lab, (u8, usize)); 9] = [
            ("Vetrino", "SVS · NDPI · MRXS · DICOM WSI", Lab::Immagini, (0, 0)),
            ("Microscopia", "CZI, ND2, LIF, TIFF a 16 bit", Lab::Immagini, (0, 2)),
            ("Radiografia", "DICOM", Lab::Immagini, (0, 1)),
            ("Piastre e strumenti", "CSV, Excel, qPCR", Lab::Dati, (0, 3)),
            ("Elettroforesi", "TapeStation · Bioanalyzer · Fragment Analyzer", Lab::Dati, (1, 2)),
            ("Citometria", "FCS · LMD", Lab::Citometria, (1, 0)),
            ("Sequenze", "AB1 · SCF", Lab::Sequenze, (1, 1)),
            ("Referto", "PDF, Word", Lab::Referti, (0, 4)),
            ("Audio", "Dettato o riunione", Lab::Trascrivi, (0, 5)),
        ];
        let gap = 16.0;
        let cols = 3usize;
        let tw = ((w - (cols - 1) as f32 * gap) / cols as f32).floor();
        let th = ((bottom - top - 2.0 * gap - 8.0) / 3.0).clamp(90.0, 220.0).floor();
        for (i, (name, kinds, lab, (src, idx))) in tiles.into_iter().enumerate() {
            let (deep, _) = lab_colors(lab);
            let act = Act::LabGo(Lab::Home, kinds);
            let t = f.hover_t(&act, true);
            let tx = x + (i % cols) as f32 * (tw + gap);
            let ty = top + (i / cols) as f32 * (th + gap) - 4.0 * t;
            f.p.shadow(tx, ty, tw, th, 16.0, 12.0 + 6.0 * t, 0.45, 8.0);
            f.p.rrect(tx, ty, tw, th, 16.0, Some(LABS_STAGE), None);
            let img = if src == 0 { tile_image(idx) } else { tile_dati(idx) };
            if let Some(img) = img {
                f.p.image(&img, tx, ty, tw, th, 16.0, Fit::Cover);
            }
            // La didascalia sfuma nel colore del tipo di file: fasce sempre più piene, poi il fondo arrotondato.
            let c = mix(deep, (0, 0, 0), 0.06);
            let (g0, g1) = (ty + th * 0.38, ty + th - 16.0);
            let bands = 28;
            let bh = (g1 - g0) / bands as f32;
            for k in 0..bands {
                let a = ((k + 1) as f32 / bands as f32).powf(1.5) * 0.96;
                f.p.fill_a(tx, g0 + k as f32 * bh, tw, bh + 0.6, c, a);
            }
            f.p.push_clip(tx, ty + th - 16.0, tw, 16.0);
            f.p.rrect_a(tx, ty + th - 48.0, tw, 48.0, 16.0, c, 0.96);
            f.p.pop_clip();
            f.p.rrect_line(tx, ty, tw, th, 16.0, WHITE, 1.0, 0.14, None);
            f.p.text(name, tx + 18.0, ty + th - 62.0, tw - 36.0, 30.0, 22.0, BOLD, WHITE, Align::Left);
            f.p.text(kinds, tx + 18.0, ty + th - 34.0, tw - 36.0, 22.0, 14.5, SEMI, WHITE, Align::Left);
            f.focus_ring((tx, ty, tw, th), 16.0, &act);
            f.hit((tx, ty, tw, th), act);
            // L'audio si può anche dettare ora, dal microfono.
            if lab == Lab::Trascrivi {
                let dact = Act::DettaOra(false);
                let bw = f.measure("Detta ora", 14.5, BOLD) + 48.0;
                let b = (tx + tw - bw - 12.0, ty + 12.0, bw, 36.0);
                let dt = f.hover_t(&dact, true);
                f.p.shadow(b.0, b.1, b.2, b.3, 18.0, 8.0, 0.4, 3.0);
                f.p.rrect_vgrad(b.0, b.1, b.2, b.3, 18.0, mix((0xFF, 0x6B, 0x6B), WHITE, 0.1 * dt), (0xC6, 0x28, 0x28));
                f.p.circle(b.0 + 20.0, b.1 + 18.0, 6.0, Some(WHITE), None);
                f.p.text("Detta ora", b.0 + 34.0, b.1, bw - 38.0, b.3, 14.5, BOLD, WHITE, Align::Left);
                f.focus_ring(b, 18.0, &dact);
                f.hit(b, dact);
            }
        }
    }
    let by = bottom + 8.0;
    let q = "Foto, documenti, video o archivi?";
    f.p.text(q, x, by, w, 26.0, 16.0, SANS, LABS_MUTED, Align::Left);
    let qx = x + f.measure(q, 16.0, SANS) + 8.0;
    let link = "Converti file";
    let lw = f.measure(link, 16.0, SEMI);
    let act = Act::Lab(Lab::Converti);
    let c = lab_colors(Lab::Converti).1;
    f.p.text(link, qx, by, lw + 4.0, 26.0, 16.0, SEMI, c, Align::Left);
    f.p.fill(qx, by + 23.0, lw, 1.0, c);
    f.focus_ring((qx - 4.0, by - 2.0, lw + 8.0, 30.0), 6.0, &act);
    f.hit((qx - 4.0, by - 2.0, lw + 8.0, 30.0), act);
}

/// Il centro: il file scelto, grande, sopra l'alone dei suoi colori; sotto, la striscia dei file in coda.
pub(super) fn stage_draw(f: &mut Frame, app: &App, r: R) {
    let vis = app.visible();
    let sel = app.selected.filter(|i| vis.contains(i)).or(vis.first().copied());
    f.p.rrect(r.0, r.1, r.2, r.3, 16.0, Some(LABS_STAGE), None);
    // Il file di uno strumento (lettore di piastre, qPCR…) non ha un'immagine: si vede la sua piastra.
    let strum = app.strum_corrente().filter(|(j, _)| Some(*j) == sel);
    // Così un FCS o una corsa Sanger: il dot plot, il cromatogramma.
    let cito = app.cito_corrente().filter(|(j, _)| Some(*j) == sel);
    let seq = app.seq_corrente().filter(|(j, _)| Some(*j) == sel);
    // E una corsa di elettroforesi: l'elettroferogramma e il gel.
    let elet = app.elet_corrente().filter(|(j, _)| Some(*j) == sel);
    let dati = strum.is_some() || cito.is_some() || seq.is_some() || elet.is_some();
    if let Some(img) = sel.filter(|_| !dati).and_then(|i| halo(app, i)) {
        f.p.image(&img, r.0, r.1, r.2, r.3, 16.0, Fit::Cover);
        // Una pagina bianca abbaglierebbe: più il file è chiaro, più l'alone si spegne.
        f.p.rrect_a(r.0, r.1, r.2, r.3, 16.0, LABS_STAGE, 0.34 + 0.5 * img.luma().powf(1.5));
    }
    let Some(i) = sel else {
        // Senza file il fondo prende appena il colore della pagina, invece di restare un buco nero.
        let (_, bright) = colors(app);
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 16.0, mix(bright, LABS_STAGE, 0.84), mix(bright, LABS_STAGE, 0.95));
        empty(f, app, (r.0 + 28.0, r.1 + 28.0, r.2 - 56.0, r.3 - 56.0));
        return;
    };
    // Sotto l'anteprima i file: elenco a tabella (come in Esplora file) o la striscia di miniature.
    let low = if app.lab_miniature { STRIP } else { list_h(vis.len(), r.3) };
    let area = (r.0 + 18.0, r.1 + 18.0, r.2 - 36.0, r.3 - 18.0 - low);
    if dati {
        let (_, bright) = colors(app);
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 16.0, mix(bright, LABS_STAGE, 0.84), mix(bright, LABS_STAGE, 0.95));
    }
    match (&strum, &cito, &seq) {
        _ if elet.is_some() => super::elettroforesi::stage(f, app, i, &elet.as_ref().unwrap().1, area),
        (Some((_, l)), _, _) => super::strumenti::stage(f, app, i, l, area),
        (_, Some((_, c)), _) => super::citometria::stage(f, app, c, area),
        (_, _, Some((_, s))) => super::sequenze::stage(f, app, s, area),
        _ => viewer(f, app, i, area),
    }
    if app.lab_miniature {
        strip(f, app, (r.0, r.1 + r.3 - STRIP, r.2, STRIP), &vis, i);
    } else {
        file_table(f, app, (r.0, r.1 + r.3 - low, r.2, low), &vis, i);
    }
}

/// Il tipo del file nella colonna «Tipo»: per il laboratorio prima di tutto (vetrino, DICOM, strumento).
fn kind_label(app: &App, i: usize) -> &'static str {
    let file = &app.files[i];
    if let Some(m) = app.media_of(&file.path) {
        if m.slide.is_some() {
            return "Vetrino";
        }
        if m.dicom.is_some() {
            return "DICOM";
        }
        if m.micro.is_some() {
            return "Microscopia";
        }
        if m.strumento.is_some() {
            return "Strumento";
        }
        if m.elettroforesi.is_some() {
            return "Elettroforesi";
        }
    }
    let ext = file.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "csv" | "tsv" | "xls" | "xlsx" | "ods" | "json") {
        return "Tabella";
    }
    match file.kind {
        Kind::Image => "Immagine",
        Kind::Pdf => "PDF",
        Kind::Doc => "Documento",
        Kind::Text => "Testo",
        Kind::Audio => "Audio",
        Kind::Video => "Video",
        Kind::Archive => "Archivio",
        Kind::Citometria => "Citometria",
        Kind::Sequenza => "Sequenza",
        Kind::Other => "Altro",
    }
}

/// L'altezza dell'elenco dei file: l'intestazione e fino a `LIST_ROWS` righe, poi scorre.
/// Con la finestra alta (o massimizzata) l'elenco si allunga fino a un terzo dello spazio.
fn list_h(n: usize, avail: f32) -> f32 {
    let fit = ((avail * 0.36 - LIST_HEAD - 10.0) / LIST_ROW).floor().max(0.0) as usize;
    LIST_HEAD + LIST_ROW * n.clamp(1, LIST_ROWS.max(fit)) as f32 + 10.0
}

/// «Elenco | Miniature»: come vedere i file in coda. Restituisce la x a sinistra del selettore.
fn view_switch(f: &mut Frame, app: &App, right: f32, y: f32) -> f32 {
    let items = [("Elenco", false), ("Miniature", true)];
    let ws: Vec<f32> = items.iter().map(|(l, _)| f.measure(l, 13.5, SEMI) + 22.0).collect();
    let total: f32 = ws.iter().sum::<f32>() + 4.0;
    let x0 = right - total;
    f.p.rrect_line(x0, y, total, 30.0, 8.0, LABS_LINE, 1.2, 1.0, None);
    let mut x = x0 + 2.0;
    for ((label, mini), w) in items.into_iter().zip(ws) {
        let on = app.lab_miniature == mini;
        let act = Act::LabMiniature(mini);
        let t = f.hover_t(&act, !on);
        if on {
            f.p.rrect_a(x, y + 2.0, w, 26.0, 6.0, WHITE, 0.16);
        } else if t > 0.01 {
            f.p.rrect_a(x, y + 2.0, w, 26.0, 6.0, WHITE, 0.07 * t);
        }
        f.p.text(label, x, y + 2.0, w, 26.0, 13.5, SEMI, if on { LABS_INK } else { LABS_MUTED }, Align::Center);
        f.focus_ring((x, y + 2.0, w, 26.0), 6.0, &act);
        f.hit((x, y + 2.0, w, 26.0), act);
        x += w;
    }
    x0
}

/// L'elenco dei file in coda, a tabella: spunta, nome, tipo, misure, dimensione, stato, togli.
/// Clic sulla riga = la guardi nell'anteprima; la casella = entra nel lavoro. Spazio e Ctrl+A come in Esplora file.
fn file_table(f: &mut Frame, app: &App, r: R, vis: &[usize], sel: usize) {
    let (deep, bright) = colors(app);
    f.p.rrect_a(r.0, r.1, r.2, r.3, 16.0, LABS_FRAME_HI, 1.0);
    f.p.fill(r.0 + 16.0, r.1, r.2 - 32.0, 1.0, LABS_LINE);
    let (x0, w) = (r.0 + 14.0, r.2 - 28.0);
    // Intestazione: «File · 2 scelti su 3», gli altri tipi in coda, «Aggiungi», Elenco | Miniature.
    let hy = r.1 + 8.0;
    let n_on = vis.iter().filter(|&&i| app.files[i].checked).count();
    let all = !vis.is_empty() && n_on == vis.len();
    let cb = |f: &mut Frame, x: f32, y: f32, on: bool, act: Act| {
        if on {
            f.p.rrect(x, y, 18.0, 18.0, 4.0, Some(deep), None);
            f.icon(ic::CHECK, x + 2.0, y + 2.0, 14.0, WHITE);
        } else {
            f.p.rrect(x, y, 18.0, 18.0, 4.0, None, Some((LABS_MUTED, 1.6)));
        }
        f.hit((x - 7.0, y - 7.0, 32.0, 32.0), act);
    };
    cb(f, x0 + 2.0, hy + 6.0, all, Act::CheckAll);
    let head = if vis.len() == 1 { tt(&format!("{n_on} scelto su 1")) } else { tt(&format!("{n_on} scelti su {}", vis.len())) };
    f.p.text("File", x0 + 32.0, hy, 60.0, 30.0, 15.0, BOLD, LABS_INK, Align::Left);
    let fw = f.measure("File", 15.0, BOLD);
    f.p.text(&head, x0 + 32.0 + fw + 10.0, hy, 160.0, 30.0, 13.5, SANS, LABS_MUTED, Align::Left);
    let sw_x = view_switch(f, app, x0 + w, hy);
    let add_label = "Aggiungi";
    let aw = f.measure(add_label, 13.5, SEMI) + 34.0;
    let add = (sw_x - 10.0 - aw, hy, aw, 30.0);
    let act = Act::AddFiles;
    let t = f.hover_t(&act, true);
    f.p.rrect_a(add.0, add.1, add.2, add.3, 8.0, WHITE, 0.06 + 0.08 * t);
    f.icon(ic::ADD, add.0 + 8.0, add.1 + 6.0, 18.0, LABS_INK);
    f.p.text(add_label, add.0 + 28.0, add.1, add.2 - 30.0, add.3, 13.5, SEMI, LABS_INK, Align::Left);
    f.focus_ring(add, 8.0, &act);
    f.hit(add, act);
    let ox = x0 + 32.0 + fw + 10.0 + f.measure(&head, 13.5, SANS) + 24.0;
    if add.0 - 16.0 - ox > 180.0 {
        others(f, app, ox, hy + 2.0, add.0 - 16.0 - ox);
    }
    // Le colonne: la misura che conta per il tipo (risoluzione, pagine, durata…), dimensione, stato.
    // Con la finestra stretta la colonna «Misure» lascia il posto al nome.
    let misure = w >= 760.0;
    // La colonna «Stato» larga quanto la sua parola più lunga nella lingua scelta («Tareas pendientes»…).
    let stato_w = ["Da fare", "Escluso", "In corso", "Fatto", "Errore", "Stato"].iter().map(|l| f.measure(&tt(l), 13.5, SEMI)).fold(70.0f32, f32::max) + 34.0;
    let col_stato = x0 + w - stato_w;
    let col_size = col_stato - 96.0;
    let col_extra = if misure { col_size - 116.0 } else { col_size };
    let col_tipo = col_extra - 104.0;
    let name_x = x0 + 32.0;
    let cy = r.1 + LIST_HEAD;
    let mut cols = vec![("Nome", name_x), ("Tipo", col_tipo)];
    if misure {
        cols.push(("Misure", col_extra));
    }
    cols.extend([("Dimensione", col_size), ("Stato", col_stato)]);
    for (label, x) in cols {
        f.p.text(label, x, cy - 22.0, 110.0, 18.0, 12.5, SEMI, LABS_MUTED, Align::Left);
    }
    let body = (r.0 + 1.0, cy, r.2 - 2.0, r.1 + r.3 - cy - 6.0);
    let rows = vis.to_vec();
    super::scrolled(f, body, Scroll::Queue, |f| {
        for (n, &i) in rows.iter().enumerate() {
            let y = body.1 + n as f32 * LIST_ROW;
            if !f.p.shows_y(y, LIST_ROW) {
                continue;
            }
            let file = &app.files[i];
            f.p.fill_a(x0, y, w, 1.0, WHITE, 0.07);
            let on = i == sel;
            let act = Act::Select(i);
            let t = f.hover_t(&act, !on);
            if on {
                f.p.rrect_a(x0 - 6.0, y + 1.0, w + 12.0, LIST_ROW - 2.0, 6.0, bright, 0.2);
            } else if t > 0.01 {
                f.p.rrect_a(x0 - 6.0, y + 1.0, w + 12.0, LIST_ROW - 2.0, 6.0, WHITE, 0.05 * t);
            }
            f.hit((x0 - 6.0, y, w + 12.0, LIST_ROW), act);
            cb(f, x0 + 2.0, y + (LIST_ROW - 18.0) / 2.0, file.checked, Act::Check(i));
            let name = crate::i18n::lit(&f.p.ellipsize(&file.name(), 14.5, SEMI, col_tipo - name_x - 14.0));
            f.p.text(&name, name_x, y, col_tipo - name_x - 10.0, LIST_ROW, 14.5, if on { SEMI } else { SANS }, LABS_INK, Align::Left);
            let tipo = tt(kind_label(app, i));
            f.p.text(&tipo, col_tipo, y, 98.0, LIST_ROW, 13.5, SANS, LABS_MUTED, Align::Left);
            let (size, extra) = super::file_meta(app, i);
            if misure {
                f.p.text(&extra, col_extra, y, 110.0, LIST_ROW, 13.5, SANS, LABS_MUTED, Align::Left);
            }
            f.p.text(&size, col_size, y, 80.0, LIST_ROW, 13.5, SANS, LABS_MUTED, Align::Left);
            // Fatto con scelte diverse da quelle di adesso: torna «Da fare».
            let stato = if file.state == FileState::Done && !app.is_fresh_done(i) { FileState::Waiting } else { file.state };
            let (label, c) = match stato {
                FileState::Waiting if file.checked => ("Da fare", LABS_INK),
                FileState::Waiting => ("Escluso", LABS_MUTED),
                FileState::Running => ("In corso", bright),
                FileState::Done | FileState::Skipped => ("Fatto", LABS_LEAF),
                FileState::Failed => ("Errore", (0xFF, 0x8A, 0x8F)),
            };
            f.p.text(label, col_stato, y, stato_w - 26.0, LIST_ROW, 13.5, SEMI, c, Align::Left);
            if let Some(p) = file.percent.filter(|_| file.state == FileState::Running) {
                f.p.rrect_a(col_stato, y + LIST_ROW - 7.0, 90.0, 3.0, 1.5, WHITE, 0.25);
                f.p.rrect(col_stato, y + LIST_ROW - 7.0, 90.0 * p.clamp(0.0, 1.0), 3.0, 1.5, Some(bright), None);
            }
            let cx = x0 + w - 14.0;
            if stato == FileState::Waiting {
                let rm = Act::Remove(i);
                if on || t > 0.5 || f.hovered(&rm) {
                    if f.hovered(&rm) {
                        f.p.disc_a(cx, y + LIST_ROW / 2.0, 13.0, WHITE, 0.12);
                    }
                    f.icon(ic::CLOSE, cx - 8.0, y + LIST_ROW / 2.0 - 8.0, 16.0, LABS_MUTED);
                    f.hit((cx - 14.0, y + 3.0, 28.0, LIST_ROW - 6.0), rm);
                }
            } else {
                f.state_icon(stato, cx, y + LIST_ROW / 2.0, 8.0);
                if let Some(out) = &file.output {
                    f.hit((cx - 14.0, y + 3.0, 28.0, LIST_ROW - 6.0), Act::OpenPath(out.clone()));
                }
            }
        }
        rows.len() as f32 * LIST_ROW + 1.0
    });
}

/// Niente file: la zona dove lasciarli, con le scritte chiare sulla cornice scura.
fn empty(f: &mut Frame, app: &App, r: R) {
    let (_, bright) = colors(app);
    let t = f.hover_t(&Act::AddFiles, true);
    f.p.rrect_a(r.0, r.1, r.2, r.3, 14.0, WHITE, 0.03 + 0.03 * t);
    f.p.rrect_line(r.0, r.1, r.2, r.3, 14.0, mix(bright, WHITE, 0.3), 2.0, 0.55, Some((9.0, 6.0)));
    let cy = r.1 + r.3 / 2.0;
    f.p.disc_a(r.0 + r.2 / 2.0, cy - 64.0, 46.0, bright, 0.22);
    f.p.circle(r.0 + r.2 / 2.0, cy - 64.0, 36.0, Some(bright), None);
    f.icon(ic::DOWNLOAD, r.0 + r.2 / 2.0 - 20.0, cy - 84.0, 40.0, WHITE);
    f.p.text("Trascina qui i file oppure fai clic", r.0, cy, r.2, 32.0, 23.0, SEMI, LABS_INK, Align::Center);
    let cat = &conversioni::CATEGORIES[app.category];
    let accepts = match app.lab {
        Lab::Immagini | Lab::Figura => "Vetrini SVS, NDPI e MRXS, DICOM, CZI, ND2, LIF, TIFF a 16 bit, PNG, JPEG e le altre immagini".to_string(),
        Lab::Anonimizza => "DICOM, vetrini SVS, NDPI e MRXS, foto, PDF, Word".to_string(),
        Lab::Dati => "CSV, TSV, Excel, ODS, JSON".to_string(),
        Lab::Citometria => "File FCS 2.0, 3.0 e 3.1 e LMD dei citometri a flusso (BD, Beckman Coulter, Cytek, Sony…)".to_string(),
        Lab::Sequenze => "Corse Sanger AB1 e SCF (Applied Biosystems 3130, 3500, 3730, SeqStudio)".to_string(),
        Lab::Converti => "Immagini, documenti, PDF, testi, audio, video, archivi".to_string(),
        _ => format!("{} · {}", cat.hint, cat.accepts),
    };
    let lines = f.p.wrap_lines(&accepts, 16.0, SANS, r.2 - 80.0, 3);
    for (k, line) in lines.iter().enumerate() {
        f.p.text(&crate::i18n::lit(line), r.0 + 40.0, cy + 40.0 + k as f32 * 23.0, r.2 - 80.0, 23.0, 16.0, SANS, LABS_MUTED, Align::Center);
    }
    f.focus_ring(r, 14.0, &Act::AddFiles);
    f.hit(r, Act::AddFiles);
    // I file in coda di un altro tipo non spariscono: si dice quanti sono e ci si arriva con un clic.
    others(f, app, r.0 + 24.0, r.1 + r.3 - 50.0, r.2 - 48.0);
}

/// «In coda anche: 2 PDF, 1 Audio»: ogni voce porta ai file di quel tipo.
fn others(f: &mut Frame, app: &App, x: f32, y: f32, w: f32) -> f32 {
    let list = app.others();
    if list.is_empty() || app.activity != Activity::Convert {
        return 0.0;
    }
    let head = "In coda anche:";
    f.p.text(head, x, y, w, 26.0, 14.5, SANS, LABS_MUTED, Align::Left);
    let mut cx = x + f.measure(head, 14.5, SANS) + 10.0;
    for (ci, n) in list {
        let label = format!("{n} {}", crate::i18n::tr(conversioni::CATEGORIES[ci].name));
        let lw = f.measure(&label, 14.5, SEMI);
        if cx + lw > x + w {
            break;
        }
        let act = Act::Category(ci);
        let hot = f.hovered(&act);
        f.p.rrect_a(cx - 8.0, y - 1.0, lw + 16.0, 28.0, 14.0, WHITE, if hot { 0.2 } else { 0.1 });
        f.p.text(&label, cx, y, lw + 4.0, 26.0, 14.5, SEMI, LABS_INK, Align::Left);
        f.hit((cx - 8.0, y - 1.0, lw + 16.0, 28.0), act);
        cx += lw + 26.0;
    }
    cx - x
}

pub(super) fn viewer(f: &mut Frame, app: &App, i: usize, area: R) {
    let file = &app.files[i];
    if matches!(file.kind, Kind::Audio | Kind::Video | Kind::Other | Kind::Archive) {
        super::documento::media_card(f, app, i, area);
        return;
    }
    let pages = app.page_count(i).unwrap_or(1).max(1);
    let page = app.preview_page.min(pages - 1);
    let img = app.previews.get(&(file.path.clone(), page)).and_then(|o| o.clone()).or_else(|| app.media_of(&file.path).and_then(|m| m.thumb.clone()));
    let Some(img) = img else {
        // Un file che non si è potuto leggere (troncato, danneggiato) lo dice, invece di girare per sempre.
        if app.previews_failed.contains(&(file.path.clone(), page)) {
            f.p.text("Anteprima non disponibile: il file sembra danneggiato o incompleto.", area.0, area.1 + area.3 / 2.0 - 15.0, area.2, 30.0, 17.0, SANS, LABS_MUTED, Align::Center);
            return;
        }
        f.spinner(area.0 + area.2 / 2.0, area.1 + area.3 / 2.0 - 20.0, 16.0, LABS_INK);
        f.p.text("Preparo l'anteprima…", area.0, area.1 + area.3 / 2.0 + 10.0, area.2, 30.0, 17.0, SANS, LABS_MUTED, Align::Center);
        f.animating = true;
        return;
    };
    let (iw, ih) = (img.w.max(1) as f32, img.h.max(1) as f32);
    if file.kind == Kind::Image {
        // Le immagini stanno per intero nel riquadro.
        let k = (area.2 / iw).min(area.3 / ih);
        let (pw, ph) = ((iw * k).floor(), (ih * k).floor());
        let (px, py) = (area.0 + (area.2 - pw) / 2.0, area.1 + (area.3 - ph) / 2.0);
        f.p.shadow(px, py, pw, ph, 12.0, 22.0, 0.55, 10.0);
        f.p.image(&img, px, py, pw, ph, 12.0, Fit::Cover);
        f.p.rrect_line(px, py, pw, ph, 12.0, WHITE, 1.0, 0.12, None);
        return;
    }
    // Documenti, PDF e testi: la pagina larga, che scorre, con i comandi per sfogliare.
    let pw = (area.2 - 60.0).min(860.0).max(200.0);
    let ph = pw * ih / iw;
    let px = area.0 + (area.2 - pw) / 2.0;
    super::scrolled(f, area, Scroll::Page, |f| {
        let py = area.1 + 6.0;
        f.p.shadow(px, py, pw, ph, 4.0, 18.0, 0.5, 8.0);
        f.p.rrect(px, py, pw, ph, 4.0, Some(WHITE), None);
        f.p.image(&img, px, py, pw, ph, 4.0, Fit::Contain);
        ph + 30.0
    });
    if pages > 1 {
        let (bx, by) = (area.0 + 4.0, area.1 + 4.0);
        let label = format!("{} / {pages}", page + 1);
        let lw = f.measure(&label, 15.0, SEMI);
        f.p.rrect_a(bx, by, 88.0 + lw, 40.0, 20.0, LABS_STAGE, 0.82);
        for (k, (icon, act, on)) in [(ic::ARROW_LEFT, Act::PagePrev, page > 0), (ic::ARROW_RIGHT, Act::PageNext, page + 1 < pages)].into_iter().enumerate() {
            let ax = bx + 8.0 + k as f32 * (40.0 + lw);
            if on && f.hovered(&act) {
                f.p.disc_a(ax + 14.0, by + 20.0, 16.0, WHITE, 0.16);
            }
            f.icon(icon, ax + 2.0, by + 8.0, 24.0, if on { LABS_INK } else { mix(LABS_INK, LABS_STAGE, 0.6) });
            if on {
                f.hit((ax - 4.0, by, 36.0, 40.0), act);
            }
        }
        f.p.text(&label, bx + 40.0, by, lw + 8.0, 40.0, 15.0, SEMI, LABS_INK, Align::Center);
    }
}

/// La striscia dei file in coda: miniature, «Aggiungi», quanti sono.
/// Le miniature si stringono fin dove restano leggibili; se ancora non ci stanno
/// tutte compaiono le frecce per passare al file prima e dopo.
fn strip(f: &mut Frame, app: &App, r: R, vis: &[usize], sel: usize) {
    let (_, bright) = colors(app);
    let (tw_max, th_max, gap) = (88.0f32, 60.0f32, 10.0f32);
    let th = th_max;
    let y = r.1 + (r.3 - th) / 2.0;
    let count = if vis.len() == 1 { "1 file".to_string() } else { format!("{} file", vis.len()) };
    let cw = f.measure(&count, 14.5, SEMI);
    let add_w = f.measure("Aggiungi", 15.0, SEMI) + 58.0;
    let room = r.2 - 36.0 - add_w - gap - cw - 24.0 - 190.0;
    let n = vis.len();
    // Larghezza della miniatura: piena se ci stanno tutte, altrimenti più stretta (minimo 52).
    let tw_min = 52.0f32;
    let tw_all = (room - (n as f32 - 1.0) * gap) / n as f32;
    let (tw, arrows) = if tw_all >= tw_max {
        (tw_max, false)
    } else if tw_all >= tw_min {
        (tw_all.floor(), false)
    } else {
        (tw_min, n > 1)
    };
    let tt = (tw * th_max / tw_max).round(); // altezza della miniatura, in proporzione
    let ty0 = y + (th - tt) / 2.0;
    let arrows_w = if arrows { 64.0 } else { 0.0 };
    let fit = (((room - arrows_w + gap) / (tw + gap)).floor() as usize).clamp(1, n);
    // Se non ci stanno tutte, la striscia parte in modo che quella scelta si veda.
    let pos = vis.iter().position(|&v| v == sel).unwrap_or(0);
    let start = if n > fit { (pos + 1).saturating_sub(fit).min(n - fit) } else { 0 };
    let mut x = r.0 + 18.0;
    if arrows {
        for (k, (icon, target)) in [(ic::ARROW_LEFT, pos.checked_sub(1)), (ic::ARROW_RIGHT, (pos + 1 < n).then_some(pos + 1))].into_iter().enumerate() {
            let ax = x + k as f32 * 30.0;
            let ay = y + (th - 28.0) / 2.0;
            match target {
                Some(t) => {
                    let act = Act::Select(vis[t]);
                    if f.hovered(&act) {
                        f.p.disc_a(ax + 14.0, ay + 14.0, 15.0, WHITE, 0.16);
                    }
                    f.icon(icon, ax + 2.0, ay + 2.0, 24.0, LABS_INK);
                    f.hit((ax, ay, 28.0, 28.0), act);
                }
                None => f.icon(icon, ax + 2.0, ay + 2.0, 24.0, mix(LABS_INK, LABS_STAGE, 0.6)),
            }
        }
        x += arrows_w;
    }
    for &i in vis.iter().skip(start).take(fit) {
        let file = &app.files[i];
        // Un file fatto con scelte diverse da quelle di adesso non ha più la spunta: si rifà.
        let stato = if file.state == FileState::Done && !app.is_fresh_done(i) { FileState::Waiting } else { file.state };
        let on = i == sel;
        let act = Act::Select(i);
        let t = f.hover_t(&act, !on);
        let ty = ty0 - if on { 2.0 } else { 0.0 };
        f.thumb(app, i, (x, ty, tw, tt), 9.0);
        if on {
            f.p.rrect_line(x - 3.0, ty - 3.0, tw + 6.0, tt + 6.0, 12.0, bright, 2.5, 1.0, None);
        } else {
            f.p.rrect_a(x, ty, tw, tt, 9.0, LABS_STAGE, 0.42 * (1.0 - t));
        }
        f.hit((x, ty, tw, tt), act);
        if stato == FileState::Waiting {
            // La crocetta per togliere il file: su quello scelto, o sotto il mouse.
            let rm = Act::Remove(i);
            if on || t > 0.5 || f.hovered(&rm) {
                let (cx, cy) = (x + tw - 12.0, ty + 12.0);
                f.p.disc_a(cx, cy, 10.0, LABS_STAGE, if f.hovered(&rm) { 0.95 } else { 0.7 });
                f.icon(ic::CLOSE, cx - 7.0, cy - 7.0, 14.0, WHITE);
                f.hit((cx - 12.0, cy - 12.0, 24.0, 24.0), rm);
            }
        } else {
            f.state_icon(stato, x + tw - 13.0, ty + 13.0, 9.0);
            if let Some(out) = &file.output {
                f.hit((x + tw - 26.0, ty, 26.0, 26.0), Act::OpenPath(out.clone()));
            }
        }
        if let Some(p) = file.percent.filter(|_| file.state == FileState::Running) {
            f.p.rrect_a(x + 6.0, ty + tt - 10.0, tw - 12.0, 4.0, 2.0, WHITE, 0.3);
            f.p.rrect(x + 6.0, ty + tt - 10.0, (tw - 12.0) * p.clamp(0.0, 1.0), 4.0, 2.0, Some(bright), None);
        }
        x += tw + gap;
    }
    let add = (x, y, add_w, th);
    let act = Act::AddFiles;
    let t = f.hover_t(&act, true);
    f.p.rrect_a(add.0, add.1, add.2, add.3, 9.0, WHITE, 0.05 + 0.07 * t);
    f.p.rrect_line(add.0, add.1, add.2, add.3, 9.0, WHITE, 1.5, 0.32, Some((6.0, 5.0)));
    f.icon(ic::ADD, add.0 + 14.0, add.1 + (th - 22.0) / 2.0, 22.0, LABS_INK);
    f.p.text("Aggiungi", add.0 + 44.0, add.1, add.2 - 50.0, th, 15.0, SEMI, LABS_INK, Align::Left);
    f.focus_ring(add, 9.0, &act);
    f.hit(add, act);
    let sw_x = view_switch(f, app, r.0 + r.2 - 18.0, y + (th - 30.0) / 2.0);
    f.p.text(&count, sw_x - 14.0 - cw - 4.0, y, cw + 4.0, th, 14.5, SEMI, LABS_MUTED, Align::Right);
    let ox = add.0 + add.2 + 18.0;
    let ow = sw_x - 14.0 - cw - 20.0 - ox;
    if ow > 160.0 {
        others(f, app, ox, y + (th - 26.0) / 2.0, ow);
    }
}

/// Il nome del file scelto e che cos'è, in cima al pannello. Restituisce l'altezza usata.
pub(super) fn file_head(f: &mut Frame, app: &App, x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    let vis = app.visible();
    match app.selected.filter(|i| vis.contains(i)).or(vis.first().copied()) {
        Some(i) => {
            super::file_name(f, app, i, x, y, w, 28.0, 19.0, BOLD, pal.text);
            let file = &app.files[i];
            // Fatto, ma con scelte diverse da quelle di adesso (un ruolo, lo strumento): «Converti» lo rifà.
            let superato = file.state == FileState::Done && !app.is_fresh_done(i);
            let line = if superato {
                "Fatto con altre scelte: «Converti» lo rifà con quelle di adesso.".to_string()
            } else if file.state != FileState::Waiting {
                file.message.clone()
            } else {
                let media = app.media_of(&file.path);
                if media.is_some_and(|m| m.slide.is_some() || m.dicom.is_some() || m.micro.is_some()) {
                    super::waiting_line(app, i)
                } else {
                    let (size, extra) = super::file_meta(app, i);
                    [extra, size].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ")
                }
            };
            let c = match file.state {
                _ if superato => pal.muted,
                FileState::Failed => pal.bad,
                FileState::Done => pal.ok,
                _ => pal.muted,
            };
            28.0 + f.para(&line, x, y + 30.0, w, 14.5, SANS, c, 1.35, 3) + 8.0
        }
        None => {
            f.text(app.lab.name(), x, y, w, 28.0, 19.0, BOLD, pal.text);
            f.text("Nessun file in coda", x, y + 30.0, w, 22.0, 14.5, SANS, pal.muted);
            60.0
        }
    }
}

/// Che cosa Cedro ha riconosciuto nel file in evidenza: titolo e riga dei dettagli, per la testa del pannello.
/// Gli strumenti hanno il loro riquadro (con «Cambia strumento»), dentro il pannello.
fn riconosciuto_testo(app: &App) -> Option<(String, String)> {
    if app.strum_corrente().is_some() {
        return None;
    }
    if let Some((_, fcs)) = app.cito_corrente() {
        return Some(super::citometria::riconosciuto_testo(&fcs));
    }
    if let Some((_, s)) = app.seq_corrente() {
        return Some(super::sequenze::riconosciuto_testo(&s));
    }
    if let Some((_, c)) = app.elet_corrente() {
        return Some(super::elettroforesi::riconosciuto_testo(&c));
    }
    let vis = app.visible();
    let i = app.selected.filter(|i| vis.contains(i)).or(vis.first().copied())?;
    let file = &app.files[i];
    let ext = file.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_uppercase();
    let tipo = crate::i18n::tr_string(kind_label(app, i));
    let titolo = crate::i18n::lit(&if ext.is_empty() || tipo.eq_ignore_ascii_case(&ext) { tipo } else { format!("{tipo} · {ext}") });
    let (size, extra) = super::file_meta(app, i);
    let riga = crate::i18n::lit(&[size, crate::i18n::tr_string(&extra)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "));
    Some((titolo, riga))
}

/// La testa del pannello: l'icona e il nome della pagina, che cosa è il file, quanti file prende il pulsante.
fn panel_head(f: &mut Frame, app: &App, x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    let (deep, bright) = colors(app);
    f.p.rrect_vgrad(x, y, 32.0, 32.0, 9.0, bright, deep);
    f.icon(lab_icon(app.lab), x + 6.0, y + 6.0, 20.0, WHITE);
    f.text(app.lab.name(), x + 44.0, y, w - 44.0, 32.0, 20.0, BOLD, pal.text);
    let mut h = 40.0;
    if let Some((titolo, riga)) = riconosciuto_testo(app) {
        f.p.disc_a(x + 10.0, y + h + 11.0, 9.0, deep, 1.0);
        f.icon(ic::CHECK, x + 3.5, y + h + 4.5, 13.0, WHITE);
        f.text(&titolo, x + 26.0, y + h, w - 26.0, 22.0, 15.0, BOLD, pal.text);
        h += 23.0;
        if !riga.is_empty() {
            h += f.para(&riga, x + 26.0, y + h, w - 26.0, 13.5, SANS, pal.muted, 1.3, 2) + 2.0;
        }
    }
    let vis = app.visible();
    let targets = app.targets();
    let bytes: u64 = targets.iter().filter_map(|&i| app.media_of(&app.files[i].path).map(|m| m.bytes)).sum();
    let size = crate::ui::model::human_size(bytes);
    let sub = match targets.len() {
        _ if vis.is_empty() => tt("Nessun file in coda"),
        0 => tt("Nessun file scelto: spunta i file nell'elenco"),
        1 => crate::i18n::lit(&format!("{} · {size}", crate::i18n::tr_string("1 file scelto"))),
        n => crate::i18n::lit(&format!("{} · {size}", crate::i18n::tr_string(&format!("{n} file scelti")))),
    };
    f.text(&sub, x, y + h + 2.0, w, 22.0, 14.0, SANS, pal.muted);
    h + 28.0
}

/// Il titolo di un blocco del pannello: il numero nel cerchio del colore della pagina, il nome, a destra una nota.
pub(super) fn sezione(f: &mut Frame, n: u32, titolo: &str, nota: &str, x: f32, y: f32, w: f32, deep: Rgb) -> f32 {
    let pal = f.pal;
    f.p.disc_a(x + 12.0, y + 14.0, 12.0, deep, 1.0);
    f.p.text(&crate::i18n::lit(&n.to_string()), x, y + 2.0, 24.0, 24.0, 13.5, BOLD, WHITE, Align::Center);
    let nw = if nota.is_empty() { 0.0 } else { f.measure(nota, 13.5, SEMI) + 12.0 };
    f.text(titolo, x + 34.0, y, w - 34.0 - nw, 28.0, 17.0, BOLD, pal.text);
    if !nota.is_empty() {
        f.text_r(nota, (x, y, w, 28.0), 13.5, SEMI, pal.muted);
    }
    40.0
}

/// Il nome di un gruppo di regolazioni, nel colore della pagina.
pub(super) fn gruppo(f: &mut Frame, titolo: &str, x: f32, y: f32, w: f32, deep: Rgb) -> f32 {
    f.text(titolo, x, y, w, 22.0, 14.0, BOLD, mix(deep, (0, 0, 0), 0.2));
    28.0
}

/// Il segno a sinistra di una riga «Trasforma in»: la sigla del formato su un tassello colorato,
/// oppure l'iconcina della voce per le operazioni che non sono un formato.
pub(super) enum Segno<'a> {
    Sigla(&'a str, Rgb),
    Voce(&'a voci::Voce),
}

/// Una riga di «Trasforma in»: il segno, il nome, una riga che spiega, e a destra la casella (più uscite)
/// o il pallino (una sola). Restituisce l'altezza usata, spazio sotto compreso.
pub(super) fn uscita(f: &mut Frame, x: f32, y: f32, w: f32, segno: Segno, label: &str, hint: &str, on: bool, multi: bool, act: Act, deep: Rgb) -> f32 {
    let pal = f.pal;
    let (tx, tw) = (x + 74.0, w - 74.0 - 40.0);
    // Le altezze vere dei testi (anche con i caratteri grandi): la scheda cresce quanto serve.
    let lab_h = f.p.wrap_height(label, 15.5, SEMI, tw, 15.5 * 1.25, 2);
    let lr = f.p.wrap_lines(label, 15.5, SEMI, tw, 2).len().max(1);
    let hint_h = if hint.is_empty() { 0.0 } else { f.p.wrap_height(hint, 13.5, SANS, tw, 13.5 * 1.3, 2) };
    let h = (10.0 + lab_h + if hint.is_empty() { 0.0 } else { 2.0 + hint_h } + 10.0).max(48.0);
    let t = f.hover_t(&act, !on);
    if on {
        f.p.rrect(x, y, w, h, 11.0, Some(mix(deep, pal.surface, 0.9)), Some((deep, 1.5)));
    } else {
        f.p.rrect(x, y, w, h, 11.0, Some(pal.surface), Some((mix(pal.border, deep, 0.5 * t), 1.5)));
    }
    match segno {
        Segno::Sigla(s, c) => {
            let s = crate::i18n::lit(s);
            f.p.rrect(x + 10.0, y + (h - 24.0) / 2.0, 54.0, 24.0, 6.0, Some(c), None);
            let size = if s.chars().count() > 4 { 10.5 } else { 11.5 };
            f.p.text(&s, x + 10.0, y + (h - 24.0) / 2.0, 54.0, 24.0, size, BOLD, WHITE, Align::Center);
        }
        Segno::Voce(v) => f.voce_tile(x + 22.0, y + (h - 30.0) / 2.0, 30.0, v),
    }
    if hint.is_empty() && lr == 1 {
        f.text(label, tx, y, tw, h, 15.5, SEMI, pal.text);
    } else {
        let ty = y + (h - lab_h - if hint.is_empty() { 0.0 } else { 2.0 + hint_h }) / 2.0;
        f.para(label, tx, ty, tw, 15.5, SEMI, pal.text, 1.25, 2);
        if !hint.is_empty() {
            f.para(hint, tx, ty + lab_h + 2.0, tw, 13.5, SANS, pal.muted, 1.3, 2);
        }
    }
    let (mx, my) = (x + w - 32.0, y + (h - 20.0) / 2.0);
    if multi {
        if on {
            f.p.rrect(mx, my, 20.0, 20.0, 5.0, Some(deep), None);
            f.icon(ic::CHECK, mx + 2.0, my + 2.0, 16.0, WHITE);
        } else {
            f.p.rrect(mx, my, 20.0, 20.0, 5.0, Some(pal.surface), Some((mix(pal.border, pal.muted, 0.5), 2.0)));
        }
    } else if on {
        f.p.circle(mx + 10.0, my + 10.0, 10.0, Some(deep), None);
        f.p.circle(mx + 10.0, my + 10.0, 4.0, Some(WHITE), None);
    } else {
        f.p.circle(mx + 10.0, my + 10.0, 9.0, Some(pal.surface), Some((mix(pal.border, pal.muted, 0.5), 2.0)));
    }
    f.focus_ring((x, y, w, h), 11.0, &act);
    f.hit((x, y, w, h), act);
    h + 6.0
}

/// Una regolazione sì/no: la levetta a sinistra, il nome e la nota accanto. Tutta la riga si clicca.
pub(super) fn interruttore(f: &mut Frame, x: f32, y: f32, w: f32, label: &str, hint: &str, on: bool, act: Act, deep: Rgb) -> f32 {
    let pal = f.pal;
    let (tx, tw) = (x + 52.0, w - 52.0);
    let nh = if hint.is_empty() { 0.0 } else { f.para(hint, tx, y + 24.0, tw, 13.5, SANS, pal.muted, 1.35, 3) };
    f.text(label, tx, y - 1.0, tw, 24.0, 15.0, SEMI, pal.text);
    let h = 24.0 + nh;
    f.hit((x - 4.0, y - 4.0, w + 8.0, h + 6.0), act.clone());
    f.switch(x, y, 40.0, 24.0, on, act, Some(deep));
    h + 12.0
}

/// Una regolazione a scelte: il nome a sinistra e le scelte accanto, o sotto se non ci stanno.
pub(super) fn riga_scelte(f: &mut Frame, x: f32, y: f32, w: f32, label: &str, voci: &[(&str, bool, Act)]) -> f32 {
    let pal = f.pal;
    let col = (w * 0.4).round();
    let entra = voci.iter().all(|(l, _, _)| f.measure(l, 14.5, SEMI) + 18.0 <= (w - col) / voci.len() as f32);
    if entra {
        f.text(label, x, y, col - 8.0, 38.0, 15.0, SEMI, pal.text);
        super::strumenti::segmento(f, (x + col, y, w - col, 38.0), voci);
        48.0
    } else {
        f.text(label, x, y, w, 24.0, 15.0, SEMI, pal.text);
        super::strumenti::segmento(f, (x, y + 28.0, w, 38.0), voci);
        76.0
    }
}

/// La sigla e il colore di un formato d'uscita, per il tassello di «Trasforma in».
pub(super) fn sigla(id: &str) -> Option<(&'static str, Rgb)> {
    Some(match id {
        "xlsx" | "excel" => ("XLSX", (0x1D, 0x7A, 0x45)),
        "csv" => ("CSV", (0x5F, 0x6B, 0x7A)),
        "json" => ("JSON", (0x79, 0x3F, 0xCB)),
        "pdf" => ("PDF", (0xC8, 0x32, 0x3C)),
        "jpeg" | "jpg" => ("JPEG", (0xC7, 0x77, 0x00)),
        "png" => ("PNG", (0x0E, 0x7C, 0x86)),
        "tiff" | "tif" => ("TIFF", (0x00, 0x72, 0xB2)),
        "svs" => ("SVS", (0xB0, 0x2E, 0x6E)),
        "ometiff" => ("OME", (0x2F, 0x5D, 0x8C)),
        "ndpi" => ("NDPI", (0x6A, 0x3D, 0x9A)),
        "dicomwsi" => ("DCM", (0x1F, 0x7A, 0x6B)),
        "webp" => ("WEBP", (0x2E, 0x7D, 0x6B)),
        "avif" => ("AVIF", (0x4F, 0x7D, 0x00)),
        "heic" => ("HEIC", (0x8A, 0x55, 0x2E)),
        "jxl" => ("JXL", (0x4F, 0x5B, 0x9A)),
        "gif" => ("GIF", (0xB4, 0x44, 0x7F)),
        "bmp" => ("BMP", (0x6A, 0x5A, 0x7E)),
        "docx" => ("DOCX", (0x2B, 0x57, 0x9A)),
        "odt" => ("ODT", (0x2B, 0x57, 0x9A)),
        "ods" => ("ODS", (0x1D, 0x7A, 0x45)),
        "txt" => ("TXT", (0x5F, 0x6B, 0x7A)),
        "md" => ("MD", (0x5F, 0x6B, 0x7A)),
        "html" => ("HTML", (0xC2, 0x4F, 0x00)),
        "mp3" => ("MP3", (0x7B, 0x4F, 0xC9)),
        "wav" => ("WAV", (0x7B, 0x4F, 0xC9)),
        "flac" => ("FLAC", (0x7B, 0x4F, 0xC9)),
        "opus" => ("OPUS", (0x7B, 0x4F, 0xC9)),
        "mp4" => ("MP4", (0xB4, 0x44, 0x7F)),
        _ => return None,
    })
}

/// La parola del formato sul pulsante: «Salva 3 file in PNG».
fn nome_formato(app: &App, id: &str) -> Option<&'static str> {
    sigla(id)?;
    // La stessa parola della riga scelta («WebP», «JPG», «Excel»), se è corta; se no la sigla.
    let v = app.voce(id);
    Some(if v.label.chars().count() <= 8 { v.label } else { sigla(id)?.0 })
}

/// Le parole delle uscite spuntate, per il pulsante: «Excel + Grafico».
fn uscite_scelte(app: &App) -> Option<(&'static str, Vec<&'static str>)> {
    if let Some((i, _)) = app.strum_corrente() {
        let s = app.strum_scelte_per(&app.files[i].path);
        let v: Vec<&str> = [(s.excel, "Excel"), (s.csv, "CSV"), (s.asm, "Allotrope"), (s.piatto && s.asm, "CSV piatto")].into_iter().filter(|p| p.0).map(|p| p.1).collect();
        return Some(("Converti {} file in", v));
    }
    if app.cito_corrente().is_some() {
        let s = &app.cito.scelte;
        let v: Vec<&str> = [(s.excel, "Excel"), (s.csv, "CSV"), (s.grafico, "Grafico"), (s.anonimo, "Copia anonima")].into_iter().filter(|p| p.0).map(|p| p.1).collect();
        return Some(("Esporta {} file in", v));
    }
    if app.seq_corrente().is_some() {
        let s = &app.seq.scelte;
        let v: Vec<&str> = [(s.fasta, "FASTA"), (s.fastq, "FASTQ"), (s.pdf, "Cromatogramma"), (s.testo, "Testo"), (s.excel, "Excel")].into_iter().filter(|p| p.0).map(|p| p.1).collect();
        return Some(("Salva {} file in", v));
    }
    if app.elet_corrente().is_some() {
        let s = &app.elet.scelte;
        let v: Vec<&str> = [(s.excel, "Excel"), (s.pdf, "Rapporto"), (s.png, "Grafico"), (s.csv, "CSV"), (s.asm, "Allotrope")].into_iter().filter(|p| p.0).map(|p| p.1).collect();
        return Some(("Esporta {} file in", v));
    }
    None
}

/// Il testo del pulsante grande con il verbo del comando: «Salva 3 file in PNG», «Esporta 1 file in Excel + Grafico»…
pub(crate) fn go_label_labs(app: &App) -> String {
    let base = super::go_label(app);
    let comprimi = app.lab == Lab::Pdf && app.pdf_mode() == crate::ui::model::PdfMode::Compress;
    if app.job.is_some() || app.finished() || app.activity != Activity::Convert || (super::pagine::go_label(app).is_some() && !comprimi) {
        return base;
    }
    let n = app.todo().len();
    if let Some((verbo, parti)) = uscite_scelte(app) {
        if n == 0 || parti.is_empty() {
            return base;
        }
        let testa = crate::i18n::tr_string(&verbo.replace("{}", &n.to_string()));
        // Tre o più uscite non stanno sul pulsante: si dice quante sono (sono tutte spuntate qui sopra).
        let coda = if parti.len() > 2 {
            crate::i18n::tr_string(&format!("{} formati", parti.len()))
        } else {
            parti.iter().map(|p| crate::i18n::tr_string(p)).collect::<Vec<_>>().join(" + ")
        };
        return crate::i18n::lit(&format!("{testa} {coda}"));
    }
    let formato = nome_formato(app, &app.action).filter(|_| !matches!(app.lab, Lab::Anonimizza | Lab::Figura));
    let con_formato = |s: String| match formato {
        Some(fm) if n > 0 => crate::i18n::lit(&format!("{} {fm}", crate::i18n::tr_string(&format!("{s} in")))),
        _ => s,
    };
    match (app.lab, n) {
        (Lab::Pdf, 0) if app.pdf_mode() == crate::ui::model::PdfMode::Compress => "Comprimi".into(),
        (Lab::Pdf, n) if app.pdf_mode() == crate::ui::model::PdfMode::Compress => format!("Comprimi {n} PDF"),
        (Lab::Immagini, 0) => "Salva".into(),
        (Lab::Immagini, 1) => con_formato("Salva 1 file".into()),
        (Lab::Immagini, n) => con_formato(format!("Salva {n} file")),
        (Lab::Anonimizza, 0) => "Togli i nomi".into(),
        (Lab::Anonimizza, 1) => "Togli i nomi da 1 file".into(),
        (Lab::Anonimizza, n) => format!("Togli i nomi da {n} file"),
        (Lab::Figura, 0) => "Prepara la figura".into(),
        (Lab::Figura, 1) => "Prepara la figura con 1 file".into(),
        (Lab::Figura, n) => format!("Prepara la figura con {n} file"),
        (Lab::Dati | Lab::Converti | Lab::Pdf, n) if n > 0 && formato.is_some() => con_formato(if n == 1 { "Converti 1 file".into() } else { format!("Converti {n} file") }),
        _ => base,
    }
}

/// Sotto il pulsante, quando non c'è altro da dire: come si chiama quello che esce (o l'esito del file in evidenza).
fn salva_come(app: &App) -> Option<(String, bool, bool)> {
    let vis = app.visible();
    let i = app.selected.filter(|i| vis.contains(i)).or(vis.first().copied())?;
    let file = &app.files[i];
    match file.state {
        FileState::Failed => return Some((crate::i18n::lit(&format!("{}: {}", file.name(), crate::i18n::tr_string(&file.message))), true, false)),
        FileState::Done if app.is_fresh_done(i) => return Some((crate::i18n::lit(&format!("{}: {}", file.name(), crate::i18n::tr_string(&file.message))), false, true)),
        _ => {}
    }
    let base = file.base();
    let nomi: Vec<String> = if app.strum_corrente().is_some() {
        let s = app.strum_scelte_per(&file.path);
        let ext0 = file.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let per = |ext: &str, suf: &str| format!("{base}{}.{ext}", if suf.is_empty() && ext == ext0 { "-pulito" } else { suf });
        let piastra = app.strum_corrente().is_some_and(|(_, l)| l.a_piastra());
        [(s.excel, per("xlsx", "")), (s.csv, per("csv", if piastra { "_pozzetti" } else { "" })), (s.asm, format!("{base}{}.asm.json", if ext0 == "json" { "-pulito" } else { "" })), (s.asm && s.piatto, per("csv", "_piatto"))].into_iter().filter(|p| p.0).map(|p| p.1).collect()
    } else if app.cito_corrente().is_some() {
        let s = &app.cito.scelte;
        [(s.excel, format!("{base}.xlsx")), (s.csv, format!("{base}_eventi.csv")), (s.grafico, format!("{base}_grafico.png")), (s.anonimo, format!("{base}_anonimo.fcs"))].into_iter().filter(|p| p.0).map(|p| p.1).collect()
    } else if app.elet_corrente().is_some() {
        let s = app.elet_scelte();
        // Come il motore: «corsa.xml.gz» si chiama «corsa», il CSV del segnale come la sua corsa.
        let base = if file.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("gz")) {
            let basso = base.to_ascii_lowercase();
            [".xml", ".csv", ".zip"].iter().find(|e| basso.ends_with(*e)).map(|e| base[..base.len() - e.len()].to_string()).unwrap_or(base)
        } else {
            base
        };
        let base = base.strip_suffix(".csv").unwrap_or(&base).to_string();
        let base = ["_Electropherogram", " Electropherogram", "_electropherogram"].iter().find_map(|suf| base.strip_suffix(suf)).unwrap_or(&base).to_string();
        let png = if s.png_gel { "gel" } else { "elettroferogramma" };
        [(s.excel, format!("{base}.xlsx")), (s.pdf, format!("{base}_rapporto.pdf")), (s.png, format!("{base}_{png}.png")), (s.csv, format!("{base}_tracce.csv")), (s.asm, format!("{base}.asm.json"))].into_iter().filter(|p| p.0).map(|p| p.1).collect()
    } else if app.seq_corrente().is_some() {
        let s = &app.seq.scelte;
        [(s.fasta, format!("{base}.fasta")), (s.fastq, format!("{base}.fastq")), (s.pdf, format!("{base}_cromatogramma.pdf")), (s.testo, format!("{base}_sequenza.txt")), (s.excel, format!("{base}.xlsx"))].into_iter().filter(|p| p.0).map(|p| p.1).collect()
    } else if app.activity == Activity::Convert && app.values.text_of(conversioni::Opt::NameTemplate).is_empty() && !conversioni::is_page_action(app.kind(), &app.action) {
        let (name, ext) = app.example_name();
        let name = crate::i18n::tr_string(name).replacen("nomefile", &base, 1);
        vec![if ext.is_empty() { name } else { format!("{name}.{ext}") }]
    } else {
        Vec::new()
    };
    if nomi.is_empty() {
        return None;
    }
    // Con «Aggiungi -2» un nome già preso diventa «-2», «-3»…: lo si dice prima, come farà il motore.
    let dir = app.dest.clone().or_else(|| file.path.parent().map(|p| p.to_path_buf()));
    let nomi: Vec<String> = match (&dir, app.values.exists) {
        (Some(dir), crate::engine::Exists::Number) => nomi.into_iter().map(|n| libero(dir, n)).collect(),
        _ => nomi,
    };
    Some((crate::i18n::lit(&format!("{} {}", crate::i18n::tr_string("Salva come"), nomi.join(", "))), false, false))
}

/// Il primo nome libero in `dir` come lo sceglie il motore con «Aggiungi -2»: «nome.ext», poi «nome-2.ext»…
fn libero(dir: &std::path::Path, nome: String) -> String {
    if !dir.join(&nome).exists() {
        return nome;
    }
    let (stem, ext) = match nome.strip_suffix(".asm.json") {
        Some(s) => (s.to_string(), "asm.json".to_string()),
        None => match nome.rsplit_once('.') {
            Some((s, e)) => (s.to_string(), e.to_string()),
            None => (nome.clone(), String::new()),
        },
    };
    for i in 2..100 {
        let n = if ext.is_empty() { format!("{stem}-{i}") } else { format!("{stem}-{i}.{ext}") };
        if !dir.join(&n).exists() {
            return n;
        }
    }
    nome
}

/// Semplice | Completa: quanti comandi vedere.
pub(super) fn mode_switch(f: &mut Frame, r: R) {
    let pal = f.pal;
    f.p.rrect(r.0, r.1, r.2, r.3, 10.0, Some(pal.alt), None);
    let half = (r.2 - 6.0) / 2.0;
    for (k, (label, simple)) in [("Semplice", true), ("Completa", false)].into_iter().enumerate() {
        let b = (r.0 + 3.0 + k as f32 * half, r.1 + 3.0, half, r.3 - 6.0);
        let on = f.simple == simple;
        let act = Act::SetSimple(simple);
        if on {
            f.p.shadow(b.0, b.1, b.2, b.3, 8.0, 4.0, 0.14, 1.0);
            f.p.rrect(b.0, b.1, b.2, b.3, 8.0, Some(pal.surface), None);
        }
        let hot = !on && f.hovered(&act);
        f.text_c(label, b, 15.0, SEMI, if on || hot { pal.text } else { pal.muted });
        f.focus_ring(b, 8.0, &act);
        f.hit(b, act);
    }
}

/// Le scelte pronte di una pagina: sempre voci che il motore ha per quel tipo di file.
fn choices(app: &App) -> Vec<&'static str> {
    let kind = app.kind();
    let tools = app.tools();
    let have = |id: &str| conversioni::formats(kind).iter().any(|s| s.id == id) || tools.iter().any(|s| s.id == id);
    let pick = |ids: &[&'static str]| ids.iter().copied().filter(|id| have(id)).collect::<Vec<_>>();
    match app.lab {
        // Per un vetrino il primo è l'SVS: ci si salva un vetrino senza farlo diventare una foto enorme.
        Lab::Immagini => pick(&["svs", "ometiff", "ndpi", "dicomwsi", "jpeg", "tiff", "png", "pdf", "tiles", "mitosi", "consult", "rx"]),
        Lab::Anonimizza => pick(&["strip"]),
        Lab::Figura => pick(&["figure"]),
        Lab::Dati => pick(&["xlsx", "csv"]),
        _ => app.simple_choices().iter().map(|c| c.id).collect(),
    }
}

/// Una riga da scegliere: l'iconcina colorata, il nome, una riga che spiega.
pub(super) fn choice_row(f: &mut Frame, r: R, voce: &voci::Voce, label: &str, hint: &str, on: bool, act: Act, deep: Rgb) {
    let pal = f.pal;
    let t = f.hover_t(&act, !on);
    if on {
        f.p.shadow(r.0, r.1, r.2, r.3, 12.0, 6.0, 0.12, 3.0);
        f.p.rrect(r.0, r.1, r.2, r.3, 12.0, Some(mix(deep, pal.surface, 0.91)), Some((deep, 1.5)));
    } else {
        f.p.rrect(r.0, r.1, r.2, r.3, 12.0, Some(pal.surface), Some((mix(pal.border, deep, 0.55 * t), 1.5)));
    }
    f.voce_tile(r.0 + 12.0, r.1 + (r.3 - 38.0) / 2.0, 38.0, voce);
    let (tx, tw) = (r.0 + 62.0, r.2 - 74.0);
    if hint.is_empty() {
        f.text(label, tx, r.1, tw, r.3, 16.5, SEMI, pal.text);
    } else {
        f.text(label, tx, r.1 + 9.0, tw, 24.0, 16.5, SEMI, pal.text);
        f.text(hint, tx, r.1 + 32.0, tw, 20.0, 14.0, SANS, pal.muted);
    }
    f.focus_ring(r, 12.0, &act);
    f.hit(r, act);
}

/// Il pulsante grande, del colore della pagina.
pub(super) fn go_button(f: &mut Frame, app: &App, r: R, deep: Rgb) {
    let pal = f.pal;
    let label = go_label_labs(app);
    let enabled = !app.busy() && !app.targets().is_empty();
    let act = Act::Start;
    if enabled {
        let t = f.hover_t(&act, true);
        let press = f.press_t(&act, true);
        let b = Frame::pressed_rect(r, press);
        f.p.shadow(b.0, b.1, b.2, b.3, 13.0, 9.0 * (1.0 + 0.3 * t - 0.6 * press), 0.26, 5.0);
        f.p.rrect_vgrad(b.0, b.1, b.2, b.3, 13.0, mix(deep, WHITE, 0.16 + 0.06 * t), mix(deep, (0, 0, 0), 0.04));
        f.p.rrect_line(b.0, b.1, b.2, b.3, 13.0, WHITE, 1.0, 0.2, None);
    } else {
        f.p.rrect(r.0, r.1, r.2, r.3, 13.0, Some(mix(deep, pal.surface, 0.6)), None);
    }
    let icon = super::go_icon(app);
    // Il verbo con i formati («Converti 1 file in Excel + Allotrope») può essere lungo: si stringe un po'.
    let size = [19.0f32, 17.5, 16.0, 15.0].into_iter().find(|&sz| f.measure(&label, sz, BOLD) <= r.2 - 38.0 - 28.0).unwrap_or(15.0);
    let tw = f.measure(&label, size, BOLD).min(r.2 - 38.0 - 28.0);
    let x = r.0 + (r.2 - tw - 38.0) / 2.0;
    if app.busy() {
        f.spinner(x + 12.0, r.1 + r.3 / 2.0, 10.0, WHITE);
    } else {
        let ip = f.icon_t(&act, enabled);
        f.icon_live(icon, x, r.1 + (r.3 - 26.0) / 2.0, 26.0, WHITE, ip);
    }
    f.p.text(&label, x + 38.0, r.1, tw + 4.0, r.3, size, BOLD, WHITE, Align::Left);
    f.focus_ring(r, 13.0, &act);
    if enabled {
        f.hit(r, act);
    }
    if app.busy() {
        if let Some(p) = app.progress() {
            f.p.rrect(r.0, r.1 + r.3 + 8.0, r.2, 5.0, 2.5, Some(pal.border), None);
            f.p.rrect(r.0, r.1 + r.3 + 8.0, r.2 * p.clamp(0.0, 1.0), 5.0, 2.5, Some(deep), None);
        }
    }
}

/// Il pannello dei comandi, fatto allo stesso modo in tutte le pagine: in testa la pagina e che file è;
/// poi tre blocchi numerati («Trasforma in», «Regola», «Altre azioni»); in fondo, sempre in vista, dove
/// salva, il pulsante con il verbo e il formato, e come si chiamerà quello che esce.
fn side_panel(f: &mut Frame, app: &App, r: R) {
    let pal = f.pal;
    let (deep, _) = colors(app);
    f.p.rrect(r.0, r.1, r.2, r.3, 16.0, Some(pal.surface), None);
    let (x, w) = (r.0 + 24.0, r.2 - 48.0);
    let mut y = r.1 + 20.0;
    y += panel_head(f, app, x, y, w);
    f.hline(r.0 + 1.0, y, r.2 - 2.0);
    // A lavoro finito, sotto l'esito, il testo del lavoro da incollare nel quaderno di laboratorio.
    let quaderno = app.lavoro_appena && app.finished() && !app.lavori.is_empty();
    let foot_h = if quaderno { FOOT + 52.0 } else { FOOT };
    let foot_y = r.1 + r.3 - foot_h;
    let body = (r.0 + 1.0, y + 1.0, r.2 - 2.0, foot_y - y - 1.0);
    if let Some((j, l)) = app.strum_corrente() {
        super::strumenti::side_body(f, app, j, &l, body, x, w, deep);
    } else if let Some((j, c)) = app.cito_corrente() {
        super::citometria::side_body(f, app, j, &c, body, x, w);
    } else if let Some((j, s)) = app.seq_corrente() {
        super::sequenze::side_body(f, app, j, &s, body, x, w);
    } else if let Some((j, c)) = app.elet_corrente() {
        super::elettroforesi::side_body(f, app, j, &c, body, x, w);
    } else {
        super::scrolled(f, body, Scroll::Inspector, |f| {
            let h = blocchi(f, app, x, body.1 + 16.0, w, deep);
            h + 16.0 + 18.0
        });
    }
    piede(f, app, r, foot_y, x, w, deep, quaderno);
}

/// L'altezza del piede del pannello: «Salva in» e «Se c'è già», il pulsante, la riga sotto.
const FOOT: f32 = 228.0;

/// Il piede fermo del pannello: dove salva e che cosa fa se il file c'è già, il pulsante, e sotto come si
/// chiamerà quello che esce (o l'esito, o l'avviso).
#[allow(clippy::too_many_arguments)]
fn piede(f: &mut Frame, app: &App, r: R, foot_y: f32, x: f32, w: f32, deep: Rgb, quaderno: bool) {
    let pal = f.pal;
    f.hline(r.0 + 1.0, foot_y, r.2 - 2.0);
    let mut fy = foot_y + 14.0;
    // «Salva in» e «Se c'è già» su due righe: il nome a sinistra, il menu largo accanto (si legge tutto).
    let col = 104.0f32.min((w * 0.34).round());
    f.icon(ic::FOLDER, x, fy + 11.0, 16.0, pal.muted);
    f.text("Salva in", x + 22.0, fy, col - 22.0, 38.0, 14.0, SEMI, pal.muted);
    super::dest_select(f, app, (x + col, fy, w - col, 38.0), 14.5);
    fy += 44.0;
    f.text("Se c'è già", x, fy, col, 38.0, 14.0, SEMI, pal.muted);
    super::exists_select(f, app, (x + col, fy, w - col, 38.0), 14.5);
    fy += 52.0;
    let go = (x, fy, w, 58.0);
    go_button(f, app, go, deep);
    let sotto = go.1 + go.3 + 10.0;
    if !super::notice(f, app, (x - 6.0, sotto, w + 12.0, 44.0), 14.0) {
        if app.busy() {
            super::go_extras(f, app, (go.0, go.1, go.2, go.3 + 4.0), false);
        } else {
            let mut righe = 2;
            if app.finished() {
                // A lavoro finito sotto c'è anche «Ricomincia»: l'esito sta su una riga.
                righe = 1;
                super::go_extras(f, app, (go.0, go.1, go.2, go.3 + 26.0), false);
            }
            if let Some((testo, err, ok)) = salva_come(app) {
                let c = if err { pal.bad } else if ok { pal.ok } else { pal.muted };
                f.para(&testo, x, sotto + 2.0, w, 13.5, SANS, c, 1.3, righe);
            }
        }
    }
    if quaderno {
        let label = if app.lavoro_appena_copiato { "Copiato" } else { "Copia per il quaderno" };
        f.button((x, go.1 + go.3 + 62.0, w, 42.0), label, Some(if app.lavoro_appena_copiato { ic::CHECK } else { ic::COPY }), 15.0, Act::QuadernoUltimo);
    }
}

/// La nota del blocco «Trasforma in» quando se ne spuntano più d'uno: «2 scelti».
pub(super) fn scelti(n: usize) -> String {
    match n {
        1 => crate::i18n::lit(&crate::i18n::tr_string("1 scelto")),
        n => crate::i18n::lit(&crate::i18n::tr_string(&format!("{n} scelti"))),
    }
}

/// La nota del blocco «Regola»: con più file le regolazioni valgono per tutti.
pub(super) fn nota_regola(app: &App) -> String {
    match app.targets().len() {
        0 | 1 => String::new(),
        n => crate::i18n::lit(&crate::i18n::tr_string(&format!("vale per tutti i {n} file"))),
    }
}

/// Le pagine vicine che hanno senso per il file in evidenza: (pagina, voce per l'iconcina, che cosa fa).
fn altre_azioni(app: &App) -> Vec<(Lab, &'static str, &'static str)> {
    let ano = (Lab::Anonimizza, "strip", "nome del paziente e dati nascosti");
    let fig = (Lab::Figura, "figure", "più immagini in una tavola");
    match (app.kind(), app.lab) {
        (Kind::Image, Lab::Anonimizza) => vec![fig],
        (Kind::Image, Lab::Figura) => vec![ano],
        (Kind::Image, _) => vec![ano, fig],
        (Kind::Pdf | Kind::Doc, Lab::Pdf | Lab::Converti) => vec![ano],
        _ => Vec::new(),
    }
}

/// I tre blocchi del pannello per le pagine che usano le voci del motore (Immagini, Dati, PDF, Converti,
/// Togli i nomi, Figura). Restituisce l'altezza usata.
fn blocchi(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, deep: Rgb) -> f32 {
    let mut cy = y;
    let fixed = matches!(app.lab, Lab::Anonimizza | Lab::Figura);
    let modi = !fixed && super::pagine::shows_modes(f, app);
    let converti = !modi || app.pdf_mode() == crate::ui::model::PdfMode::Convert;
    // 1 · Trasforma in: i formati come righe da vedere tutte, con la sigla colorata.
    cy += sezione(f, 1, if fixed { "Risultato" } else { "Trasforma in" }, "", x, cy, w, deep);
    if modi {
        cy += super::pagine::modes(f, app, x, cy, w, (OPT_LABS.control_h * 1.85).round()) + 14.0;
        if !converti {
            let h = super::pagine::panel_extras(f, app, x, cy, w, OPT_LABS);
            if h > 0.0 {
                cy += h + 14.0;
            }
        }
    }
    if fixed {
        let v = app.action_voce();
        let id: &'static str = if app.lab == Lab::Figura { "figure" } else { "strip" };
        cy += uscita(f, x, cy, w, Segno::Voce(&v), v.label, v.hint, true, false, Act::Action(id), deep);
    } else if converti {
        let ids = choices(app);
        let (formati, mut azioni): (Vec<&'static str>, Vec<&'static str>) = ids.iter().partition(|id| sigla(id).is_some());
        // Nel PDF unire, dividire, comprimere… sono già i pulsanti qui sopra: non si ripetono.
        if modi {
            azioni.retain(|id| !conversioni::is_page_action(app.kind(), id) && !matches!(*id, "merge" | "split" | "compress" | "pages" | "edit"));
        }
        for id in &formati {
            let v = app.voce(id);
            let (s, c) = sigla(id).unwrap_or(("", deep));
            cy += uscita(f, x, cy, w, Segno::Sigla(s, c), v.label, v.hint, app.action == *id, false, Act::Action(id), deep);
        }
        // I vetrini con le annotazioni di QuPath: le uscite in più e le classi.
        if app.lab == Lab::Immagini {
            cy += super::qupath::blocco(f, app, x, cy, w, deep);
        }
        if !azioni.is_empty() {
            let vis = app.visible();
            let sel = app.selected.filter(|i| vis.contains(i)).or(vis.first().copied());
            let slide = sel.and_then(|i| app.media_of(&app.files[i].path)).is_some_and(|m| m.slide.is_some());
            cy += 6.0 + gruppo(f, if slide { "Oppure, per il vetrino" } else { "Oppure" }, x, cy + 6.0, w, deep);
            for id in &azioni {
                let v = app.voce(id);
                cy += uscita(f, x, cy, w, Segno::Voce(&v), v.label, v.hint, app.action == *id, false, Act::Action(id), deep);
            }
        }
        // Tutte le altre voci del motore per questo file restano nel menu completo; se è scelta una di
        // quelle, il menu la mostra con il suo nome.
        let r = (x, cy + 4.0, w, 44.0);
        if ids.iter().any(|id| app.action == *id) {
            f.select(r, "Altri formati e strumenti", Some(ic::MENU), 15.0, Act::FormatMenu);
        } else {
            let title = super::action_title(app, false);
            f.select_voce(r, &title, app.action_voce(), 15.0, Act::FormatMenu);
        }
        cy += 4.0 + 44.0 + 6.0;
    }
    cy += 18.0;
    // 2 · Regola: le opzioni vere del motore per la voce scelta, a righe.
    cy += sezione(f, 2, "Regola", &nota_regola(app), x, cy, w, deep);
    if modi && app.pdf_mode() == crate::ui::model::PdfMode::Pages {
        let h = super::pagine::pages_summary(f, app, x, cy, w, OPT_LABS);
        if h > 0.0 {
            cy += h + 12.0;
        }
    }
    cy += super::options_panel_ex(f, app, x, cy, w, OPT_LABS, false, true);
    // 3 · Altre azioni: le pagine vicine che hanno senso per questo file.
    let altre = altre_azioni(app);
    if !altre.is_empty() {
        cy += 8.0;
        cy += sezione(f, 3, "Altre azioni", "", x, cy, w, deep);
        for (lab, id, hint) in altre {
            let v = app.voce(id);
            choice_row(f, (x, cy, w, 60.0), &v, lab.name(), hint, false, Act::Lab(lab), lab_colors(lab).0);
            cy += 68.0;
        }
    }
    cy - y
}

/// «Inizio» con un file: che cosa ci si può fare, e in quale pagina.
pub(super) fn file_card(f: &mut Frame, app: &App, r: R) {
    let pal = f.pal;
    f.p.rrect(r.0, r.1, r.2, r.3, 16.0, Some(pal.surface), None);
    let (x, w) = (r.0 + 24.0, r.2 - 48.0);
    let mut y = r.1 + 20.0;
    y += file_head(f, app, x, y, w) + 10.0;
    f.text("Con questo file puoi", x, y, w, 30.0, 21.0, BOLD, pal.text);
    y += 42.0;
    let vis = app.visible();
    let Some(i) = app.selected.filter(|i| vis.contains(i)).or(vis.first().copied()) else { return };
    let file = &app.files[i];
    let kind = file.kind;
    let media = app.media_of(&file.path);
    let slide = media.is_some_and(|m| m.slide.is_some());
    let dicom = media.is_some_and(|m| m.dicom.is_some());
    // (pagina, voce del motore, come chiamarla qui: vuoto = il nome della voce)
    let mut rows: Vec<(Lab, &'static str, &'static str)> = Vec::new();
    if file.voice_only || app.activity == Activity::Transcribe || matches!(kind, Kind::Audio | Kind::Video) {
        rows.push((Lab::Trascrivi, "", "Trascrivi e riassumi"));
    }
    match kind {
        Kind::Image => {
            rows.push((Lab::Immagini, "jpeg", "Salva in JPEG, TIFF o PNG"));
            if slide {
                rows.extend([(Lab::Immagini, "svs", "Salva come vetrino SVS"), (Lab::Immagini, "tiles", ""), (Lab::Immagini, "mitosi", ""), (Lab::Immagini, "consult", "")]);
            }
            if dicom {
                rows.push((Lab::Immagini, "rx", ""));
            }
            rows.push((Lab::Figura, "figure", "Mettila in una figura"));
            rows.push((Lab::Anonimizza, "strip", if dicom || slide { "Togli nomi e dati del proprietario" } else { "" }));
        }
        Kind::Pdf => rows.extend([(Lab::Pdf, "docx", "Porta in Word"), (Lab::Pdf, "merge", "Unisci a un altro PDF"), (Lab::Pdf, "split", "Dividi"), (Lab::Pdf, "compress", "Comprimi"), (Lab::Anonimizza, "strip", "")]),
        Kind::Doc => rows.extend([(Lab::Converti, "pdf", "Porta in PDF"), (Lab::Anonimizza, "strip", "")]),
        // Un Excel non si porta in Excel: diventa CSV (o un Excel per pozzetto, se ha piastre).
        Kind::Text if crate::ui::model::foglio_di_calcolo(&file.path) => rows.extend([(Lab::Dati, "csv", "Porta in CSV"), (Lab::Converti, "pdf", "Porta in PDF")]),
        Kind::Text => rows.extend([(Lab::Dati, "xlsx", "Porta in Excel"), (Lab::Dati, "csv", "CSV pulito"), (Lab::Converti, "pdf", "Porta in PDF")]),
        Kind::Audio => rows.push((Lab::Converti, "mp3", "Converti in MP3, WAV, FLAC…")),
        Kind::Video => rows.push((Lab::Converti, "mp4", "Converti in MP4")),
        Kind::Archive => rows.extend([(Lab::Converti, "verify-pack", "Verifica il pacchetto di dati"), (Lab::Converti, "z-webp", "Converti i file dentro lo ZIP")]),
        Kind::Citometria => rows.push((Lab::Citometria, "citometria", "Statistiche, gate e grafici")),
        Kind::Sequenza => rows.push((Lab::Sequenze, "sequenze", "FASTA, FASTQ e cromatogramma")),
        Kind::Other => {}
    }
    let body = (r.0 + 1.0, y, r.2 - 2.0, r.1 + r.3 - y - 12.0);
    super::scrolled(f, body, Scroll::Inspector, |f| {
        let mut cy = body.1;
        for (lab, id, name) in rows {
            let (deep, bright) = lab_colors(lab);
            let act = Act::LabGo(lab, id);
            let row = (x - 8.0, cy, w + 16.0, 62.0);
            let t = f.hover_t(&act, true);
            f.hover_fill(row, 12.0, pal.alt, t);
            f.p.rrect_vgrad(x, cy + 13.0, 36.0, 36.0, 10.0, bright, deep);
            f.icon(lab_icon(lab), x + 8.0, cy + 21.0, 20.0, WHITE);
            let label = if name.is_empty() { app.voce(id).label } else { name };
            f.text(label, x + 50.0, cy + 9.0, w - 54.0, 24.0, 16.5, SEMI, pal.text);
            let sub = format!("in «{}»", lab.name());
            f.text(&sub, x + 50.0, cy + 32.0, w - 54.0, 20.0, 14.0, SANS, pal.muted);
            f.focus_ring(row, 12.0, &act);
            f.hit(row, act);
            cy += 64.0;
            f.hline(x, cy - 1.0, w);
        }
        cy - body.1 + 12.0
    });
}
