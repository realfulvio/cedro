//! Le disposizioni dei temi. Ogni tema disegna la sua finestra con le misure delle tavole del kit
//! (canvas 1536×1024) e la allarga o la stringe tenendo fermi navigazione e piede: cresce la parte
//! centrale. Qui ci sono anche i pezzi che tutti usano: le opzioni del formato scelto, le pagine
//! di trascrizione e download, gli avvisi e la domanda «il file esiste già».

mod activity;
mod banco;
pub mod cedro;
pub mod citometria;
mod elettroforesi;
mod compatto;
mod dettato;
mod documento;
mod essenziale;
mod firma;
mod firmare;
mod guidato;
pub(crate) mod labs;
mod onda;
mod pagine;
mod pdfeditor;
mod pdfedorg;
mod pdfedpage;
mod pdfedprops;
mod qupath;
mod revisione;
mod riassunto;
mod sequenze;
mod strumenti;
mod vetrino;

pub use activity::{links_page, transcribe_page};
pub use firma::{draw_viewer, firma_page, viewer_size};
pub use strumenti::strumenti_profili;
pub use vetrino::preset as vetrino_preset;
pub use pdfeditor::{comment_icon as editor_comment_icon, icons as editor_icons, tool_icon as editor_tool_icon};
pub use pagine::{merged_pages, page_drop, split_file, BOARD_MAX, MERGE as ICON_MERGE, MERGED_MAX, SPLIT as ICON_SPLIT, SHRINK as ICON_SHRINK, STRIP_MAX};

/// Margine a destra della finestra, fino al pannello (serve a trascinarne il bordo).
pub const SIDE_RIGHT: f32 = 12.0;

use super::assets as ic;
use super::core::{Act, Field, Fold, Frame, Scroll, BOLD, R, SANS, SEMI};
use super::gfx::Align;
use super::model::{Activity, App};
use super::screen::Surface;
use super::theme::{dietro, mix, ThemeId};
use crate::conversioni::{self, Control, OptionDef};
use crate::engine::{ExistsChoice, Kind};
use crate::trascrizione;

/// Quanto è grande la finestra appena aperta, in unità di disegno.
pub fn preferred_size(theme: ThemeId, simple: bool, surface: Surface) -> (f32, f32) {
    match (theme, surface) {
        (_, Surface::Viewer) => viewer_size(),
        (_, Surface::Compact) | (ThemeId::CedroCompatto, Surface::Main) => compatto::size(simple),
        _ => (1536.0, 1024.0),
    }
}

/// Sotto questa misura le disposizioni si accavallano: la finestra più piccola si disegna rimpicciolita
/// (vedi `Screen::fit_scale`) invece di stringere i pezzi.
pub fn min_size(theme: ThemeId, surface: Surface) -> (f32, f32) {
    match (theme, surface) {
        (_, Surface::Viewer) => (960.0, 640.0),
        (_, Surface::Compact) | (ThemeId::CedroCompatto, Surface::Main) => (480.0, 560.0),
        _ => (1400.0, 920.0),
    }
}

/// La zona delle pagine dell'editor dei PDF, con le pagine vere, quel che c'è sopra e l'organizzatore delle
/// pagine. Cedro Android la disegna nel suo riquadro e mette attorno i suoi comandi, a misura di dito.
pub fn editor_pages(f: &mut Frame, app: &App, r: R) {
    if let Some(ed) = app.ed.as_deref() {
        pdfedpage::canvas(f, app, ed, pdfeditor::colors(f.theme), r);
    }
}

pub fn draw(f: &mut Frame, app: &App, surface: Surface) {
    if surface == Surface::Viewer {
        draw_viewer(f, app);
        return;
    }
    // Le Impostazioni stanno sopra a tutto il resto della finestra principale.
    if surface == Surface::Main {
        if let Some(imp) = f.ui.imp.as_deref().filter(|i| i.open) {
            super::impostazioni::draw(f, app, imp);
            return;
        }
        if let Some(g) = f.ui.guida.as_deref().filter(|g| g.open) {
            super::guida::draw(f, app, g);
            return;
        }
    }
    // L'editor dei PDF prende tutta la finestra.
    if surface == Surface::Main && app.ed.is_some() {
        pdfeditor::draw(f, app);
        return;
    }
    if app.review.is_some() {
        revisione::draw(f, app);
        return;
    }
    if surface == Surface::Compact {
        compatto::draw(f, app);
        return;
    }
    match f.theme {
        ThemeId::WindowsEssenziale | ThemeId::Bondeno => essenziale::draw(f, app),
        ThemeId::CedroLabs | ThemeId::LabsPulito => labs::draw(f, app),
        ThemeId::Cedro | ThemeId::CedroNotte | ThemeId::CedroBosco | ThemeId::CedroCarta | ThemeId::CedroPulito => cedro::draw(f, app),
        ThemeId::PercorsoGuidato => guidato::draw(f, app),
        ThemeId::CedroCompatto => compatto::draw_full(f, app),
        ThemeId::BancoDiLavoro => banco::draw(f, app),
        ThemeId::DocumentoAlCentro => documento::draw(f, app),
    }
}

/// Il pulsante in fondo alla barra delle pagine che la riduce a sole icone o la riallarga: nome e icona.
pub(super) fn rail_toggle(small: bool) -> (&'static str, &'static str) {
    if small {
        ("Allarga barra", "M6 7l5 5-5 5M13 7l5 5-5 5")
    } else {
        ("Riduci barra", "M11 7l-5 5 5 5M18 7l-5 5 5 5")
    }
}

/// Nella barra ridotta, il nome della voce sotto il mouse: si disegna dopo tutto il resto (vedi `overlays`).
pub(super) fn rail_tip(f: &mut Frame, r: R, act: &Act, label: &str) {
    if f.hovered(act) {
        f.tip = Some((r, label.to_string()));
    }
}

/// Il fumetto col nome accanto alla voce della barra ridotta.
fn draw_tip(f: &mut Frame) {
    let Some((r, label)) = f.tip.take() else { return };
    let size = 14.5;
    let w = f.measure(&label, size, SEMI) + 24.0;
    let h = 32.0;
    let (mut x, mut y) = (r.0 + r.2 + 10.0, (r.1 + (r.3 - h) / 2.0).clamp(0.0, (f.h - h).max(0.0)));
    // Al bordo destro della finestra (i pulsanti del pannello di Labs) il nome va sotto, non fuori.
    if x + w > f.w - 4.0 {
        x = (r.0 + r.2 - w).clamp(4.0, (f.w - w - 4.0).max(4.0));
        y = r.1 + r.3 + 6.0;
    }
    f.p.shadow(x, y, w, h, 8.0, 8.0, 0.35, 3.0);
    f.p.rrect(x, y, w, h, 8.0, Some((0x24, 0x1E, 0x2E)), Some(((0x4A, 0x40, 0x58), 1.0)));
    f.p.text(&label, x + 12.0, y, w - 18.0, h, size, SEMI, (0xF4, 0xEF, 0xFA), Align::Left);
}

/// Le due frecce in alto a destra, Annulla e Ripeti (come Ctrl+Z e Ctrl+Y): valgono per quel che si vede (vedi
/// `App::undo_where`), grigie quando non c'è niente da fare. `right` è il bordo destro, `cy` il centro;
/// `ink` il colore delle frecce, `hover` quello del cerchio sotto il mouse. Ritorna il bordo sinistro.
pub(super) fn undo_arrows(f: &mut Frame, app: &App, right: f32, cy: f32, ink: super::gfx::Rgb, hover: super::gfx::Rgb) -> f32 {
    let (d, gap, isz) = (40.0, 2.0, 24.0);
    let (undo_w, redo_w) = super::core::undo_words();
    let items = [(true, super::core::UNDO_ICON, undo_w, "Ctrl+Z"), (false, super::core::REDO_ICON, redo_w, "Ctrl+Y")];
    let mut x = right - 2.0 * d - gap;
    let left = x;
    for (back, icon, word, keys) in items {
        let act = Act::UndoHere(back);
        let on = app.undo_where(back).is_some();
        let r = (x, cy - d / 2.0, d, d);
        let t = f.hover_t(&act, on);
        if t > 0.01 {
            f.p.disc_a(x + d / 2.0, cy, d / 2.0, hover, 0.9 * t);
        }
        let c = if on { ink } else { mix(ink, hover, 0.62) };
        f.icon(icon, x + (d - isz) / 2.0, cy - isz / 2.0, isz, c);
        if f.hovered(&act) {
            f.tip = Some((r, crate::i18n::lit(&format!("{} · {}", word, crate::i18n::tr(keys)))));
        }
        if on {
            f.focus_ring(r, d / 2.0, &act);
            f.hit(r, act);
        }
        x += d + gap;
    }
    left
}

/// La cornice dei temi Cedro (barra di sinistra, titolo), per le pagine che ci stanno dentro.
pub fn cedro_frame(f: &mut Frame, app: &App) {
    cedro::frame(f, app);
}

/// Il posto delle pagine a destra della barra dei temi Cedro.
pub fn cedro_area(f: &Frame) -> crate::ui::core::R {
    (cedro::rail_w(f), cedro::TOP, f.w - cedro::rail_w(f) - cedro::PAD, f.h - cedro::TOP - cedro::PAD)
}

/// Quello che sta sopra a tutto: i file trascinati, la domanda sul file che esiste, l'avviso.
pub fn overlays(f: &mut Frame, app: &App) {
    draw_tip(f);
    let pal = f.pal;
    if f.ui.dropping {
        f.p.fill_a(0.0, 0.0, f.w, f.h, pal.primary, 0.10);
        let (w, h) = (520.0f32.min(f.w - 40.0), 150.0);
        let (x, y) = ((f.w - w) / 2.0, (f.h - h) / 2.0);
        f.p.rrect(x, y, w, h, 14.0, Some(pal.surface), None);
        f.p.rrect_line(x, y, w, h, 14.0, pal.primary, 2.5, 1.0, Some((10.0, 6.0)));
        f.icon(ic::ADD, x + w / 2.0 - 18.0, y + 28.0, 36.0, pal.primary);
        f.text_c("Lascia qui i file da aggiungere", (x, y + 78.0, w, 40.0), 22.0, SEMI, pal.text);
    }
    if let Some(ask) = &app.ask {
        let (c, a) = dietro((0, 0, 0), 0.35);
        f.p.fill_a(0.0, 0.0, f.w, f.h, c, a);
        f.hit((0.0, 0.0, f.w, f.h), Act::Nothing);
        let (w, h) = (620.0f32.min(f.w - 40.0), 250.0);
        let (x, y) = ((f.w - w) / 2.0, (f.h - h) / 2.0);
        f.p.shadow(x, y, w, h, 12.0, 16.0, 0.3, 6.0);
        f.card((x, y, w, h), 12.0);
        f.icon(ic::COPY, x + 28.0, y + 30.0, 28.0, pal.primary);
        f.text("Il file esiste già", x + 70.0, y + 26.0, w - 100.0, 36.0, 24.0, SEMI, pal.text);
        let name = ask.path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        f.para(&format!("«{name}» c'è già nella cartella di destinazione. Cosa vuoi fare?"), x + 70.0, y + 72.0, w - 100.0, 17.0, SANS, pal.muted, 1.4, 3);
        let bw = (w - 56.0 - 24.0) / 3.0;
        let by = y + h - 76.0;
        f.button((x + 28.0, by, bw, 48.0), "Salta", None, 17.0, Act::Answer(ExistsChoice::Skip));
        f.button((x + 40.0 + bw, by, bw, 48.0), "Tieni entrambi", None, 17.0, Act::Answer(ExistsChoice::KeepBoth));
        f.primary((x + 52.0 + 2.0 * bw, by, bw, 48.0), "Sostituisci", None, 17.0, Act::Answer(ExistsChoice::Replace), true);
    }
    if app.transcribe.asking {
        voices_dialog(f, app);
    }
    if app.caso_aperto {
        labs::caso_dialog(f, app);
    }
    // «Segnala un problema» sta sopra a tutto.
    crate::ui::segnala::draw(f, app);
}

/// Il consiglio sotto i numeri della finestrella «Quante persone parlano?».
pub fn voices_hint(n: u8) -> String {
    match n {
        0 => "Va bene quasi sempre. Se poi Cedro divide una persona in due, in Rivedi le unisci con un clic.".into(),
        1 => "Una sola voce: Cedro salta il riconoscimento delle voci. Veloce come oggi, senza nomi nel testo.".into(),
        2 => "Due voci, per esempio un'intervista o una telefonata.".into(),
        3 => "Tre voci: Cedro le raggruppa esattamente in tre.".into(),
        n => format!("{n} voci: Cedro le raggruppa esattamente in {n}. Con tante voci conviene un audio pulito."),
    }
}

/// «Quante persone parlano?»: si apre su «Trascrivi», come la finestra «Il file esiste già».
fn voices_dialog(f: &mut Frame, app: &App) {
    let pal = f.pal;
    let sel = app.transcribe.speakers;
    let (c, a) = dietro((0, 0, 0), 0.35);
    f.p.fill_a(0.0, 0.0, f.w, f.h, c, a);
    f.hit((0.0, 0.0, f.w, f.h), Act::Nothing);
    let w = 640.0f32.min(f.w - 32.0);
    let pad = if w < 520.0 { 20.0 } else { 30.0 };
    let cw = w - 2.0 * pad;
    let lines = |f: &Frame, s: &str, size: f32, width: f32| (f.measure(s, size, SANS) / width.max(1.0)).ceil().clamp(1.0, 4.0);
    let intro = "Cedro riconosce le voci e scrive chi parla prima di ogni frase. Se non lo sai, lascia Automatico: le conta da solo.";
    let head_h = 32.0 + 6.0 + lines(f, intro, 16.0, cw - 50.0) * 16.0 * 1.45;
    let hint = voices_hint(sel);
    let hint_h = (lines(f, &hint, 14.5, cw - 52.0) * 14.5 * 1.4 + 20.0).max(44.0);
    let (auto_h, nums_h, foot_h, gap, gloss_h) = (64.0, 58.0, 48.0, 18.0, 30.0);
    let h = 28.0 + head_h + gap + auto_h + gap + 16.0 + 10.0 + nums_h + gap + hint_h + gap + gloss_h + gap + foot_h + 26.0;
    let (x, y) = ((f.w - w) / 2.0, ((f.h - h) / 2.0).max(8.0));
    f.p.shadow(x, y, w, h, 12.0, 18.0, 0.35, 8.0);
    f.card((x, y, w, h), 12.0);
    let cx = x + pad;
    let mut cy = y + 28.0;
    // Intestazione.
    f.icon(ic::PEOPLE, cx, cy + 2.0, 34.0, pal.primary);
    f.text("Quante persone parlano?", cx + 50.0, cy, cw - 50.0, 30.0, 24.0, SEMI, pal.text);
    f.para(intro, cx + 50.0, cy + 38.0, cw - 50.0, 16.0, SANS, pal.muted, 1.45, 4);
    cy += head_h + gap;
    // Automatico.
    let ar = (cx, cy, cw, auto_h);
    let act = Act::VoicesPick(0);
    let on = sel == 0;
    let tint = mix(pal.primary, pal.surface, if f.theme.dark() { 0.82 } else { 0.92 });
    let bg = if on { tint } else if f.hovered(&act) { pal.alt } else { pal.surface };
    f.p.rrect(ar.0, ar.1, ar.2, ar.3, 10.0, Some(bg), Some((if on { pal.primary } else { pal.border }, 1.5)));
    let (rx, ry) = (ar.0 + 27.0, ar.1 + ar.3 / 2.0);
    f.p.circle(rx, ry, 10.0, None, Some((if on { pal.primary } else { pal.border }, 2.0)));
    if on {
        f.p.circle(rx, ry, 5.0, Some(pal.primary), None);
    }
    f.text("Automatico", ar.0 + 52.0, ar.1 + 9.0, cw - 70.0, 24.0, 17.0, BOLD, pal.text);
    f.text("Cedro ascolta e conta le voci da solo", ar.0 + 52.0, ar.1 + 33.0, cw - 70.0, 20.0, 14.0, SANS, pal.muted);
    f.focus_ring(ar, 10.0, &act);
    f.hit(ar, act);
    cy += auto_h + gap;
    f.text("OPPURE DIMMI QUANTE SONO", cx, cy, cw, 16.0, 13.0, SANS, pal.muted);
    cy += 16.0 + 10.0;
    // I numeri, ognuno con i pallini delle sue voci.
    let n = trascrizione::MAX_VOICES;
    let bw = (cw - 8.0 * (n as f32 - 1.0)) / n as f32;
    for k in 1..=n {
        let br = (cx + (k - 1) as f32 * (bw + 8.0), cy, bw, nums_h);
        let act = Act::VoicesPick(k as u8);
        let on = sel as usize == k;
        let bg = if on { pal.primary } else if f.hovered(&act) { pal.alt } else { pal.surface };
        f.p.rrect(br.0, br.1, br.2, br.3, 10.0, Some(bg), Some((if on { pal.primary } else { pal.border }, 1.5)));
        let fg = if on { pal.on_primary } else { pal.text };
        f.text_c(&k.to_string(), (br.0, br.1 + 6.0, br.2, 30.0), 20.0, BOLD, fg);
        // I pallini stanno nel tasto anche quando è stretto (la finestrella dell'icona).
        let dot = 5.0f32.min((bw - 10.0 - (k as f32 - 1.0) * 2.0) / k as f32).max(2.5);
        let dw = k as f32 * dot + (k as f32 - 1.0) * 2.0;
        let mut dx = br.0 + (br.2 - dw) / 2.0;
        for v in 0..k {
            f.p.circle(dx + dot / 2.0, br.1 + 42.0, dot / 2.0, Some(if on { pal.on_primary } else { f.voice(v) }), None);
            dx += dot + 2.0;
        }
        f.focus_ring(br, 10.0, &act);
        f.hit(br, act);
    }
    cy += nums_h + gap;
    // Il consiglio.
    f.p.rrect(cx, cy, cw, hint_h, 8.0, Some(pal.alt), None);
    f.icon(ic::INFO, cx + 12.0, cy + (hint_h - 18.0) / 2.0, 18.0, pal.primary);
    let th = lines(f, &hint, 14.5, cw - 52.0) * 14.5 * 1.4;
    f.para(&hint, cx + 40.0, cy + (hint_h - th) / 2.0, cw - 52.0, 14.5, SANS, pal.text, 1.4, 4);
    cy += hint_h + gap;
    // I termini dei referti veterinari: una spunta, ricordata per le volte dopo.
    let act = Act::VoicesGlossary;
    let on = app.transcribe.glossario_vet;
    f.checkbox(cx, cy + 3.0, 24.0, on, None);
    f.text("Referti veterinari", cx + 36.0, cy, 180.0, gloss_h, 16.0, BOLD, pal.text);
    f.text("termini di anatomia patologica", cx + 36.0 + f.measure("Referti veterinari", 16.0, BOLD) + 10.0, cy + 1.0, cw - 230.0, gloss_h, 14.0, SANS, pal.muted);
    f.focus_ring((cx - 4.0, cy - 2.0, cw + 8.0, gloss_h + 4.0), 6.0, &act);
    f.hit((cx - 4.0, cy - 2.0, cw + 8.0, gloss_h + 4.0), act);
    cy += gloss_h + gap;
    // In fondo: per quanti file vale, Annulla, Trascrivi.
    let files = app.todo().len();
    let bw = if w < 520.0 { 104.0 } else { 150.0 };
    let note = if files == 1 { "Vale per il file in coda.".to_string() } else { format!("Vale per i {files} file in coda.") };
    f.text(&note, cx, cy, cw - 2.0 * bw - 24.0, foot_h, 14.5, SANS, pal.muted);
    f.button((cx + cw - 2.0 * bw - 12.0, cy, bw, foot_h), "Annulla", None, 17.0, Act::VoicesCancel);
    f.primary((cx + cw - bw, cy, bw, foot_h), "Trascrivi", None, 17.0, Act::VoicesGo, true);
}

/// La riga dell'avviso (errore in rosso, «fatto» in verde) con la crocetta per chiuderla.
pub fn notice(f: &mut Frame, app: &App, r: R, size: f32) -> bool {
    let Some(n) = &app.notice else { return false };
    let pal = f.pal;
    let c = if n.error { pal.bad } else { pal.ok };
    f.p.rrect(r.0, r.1, r.2, r.3, 8.0, Some(mix(c, pal.surface, 0.88)), Some((mix(c, pal.surface, 0.5), 1.0)));
    let isz = (size * 1.3).round();
    f.icon(if n.error { ic::WARNING } else { ic::CHECK }, r.0 + 14.0, r.1 + (r.3 - isz) / 2.0, isz, c);
    let (tx, tw) = (r.0 + 24.0 + isz, r.2 - 80.0 - isz);
    if f.measure(&n.text, size, SANS) <= tw {
        f.text(&n.text, tx, r.1, tw, r.3, size, SANS, pal.text);
    } else {
        // Troppo lunga per una riga: va a capo su due, al centro della barra.
        let lines = f.p.wrap_lines(&n.text, size, SANS, tw, 2).len().max(1);
        let lh = size * 1.22;
        f.para(&n.text, tx, r.1 + (r.3 - lines as f32 * lh) / 2.0, tw, size, SANS, pal.text, 1.22, 2);
    }
    let cr = (r.0 + r.2 - 40.0, r.1 + (r.3 - 32.0) / 2.0, 32.0, 32.0);
    f.icon(ic::CLOSE, cr.0 + 6.0, cr.1 + 6.0, 20.0, pal.muted);
    f.hit(cr, Act::DismissNotice);
    true
}

/// Le misure dei pezzi delle opzioni (le tavole cambiano poco da un tema all'altro).
#[derive(Clone, Copy)]
pub struct OptStyle {
    pub label: f32,
    pub note: f32,
    pub control_h: f32,
    pub gap: f32,
    /// Opzioni prima di «Altre opzioni» (0 = tutte in vista).
    pub visible: usize,
    pub switch_w: f32,
    pub switch_h: f32,
    /// Opzioni a righe (Cedro 4 Labs): la levetta a sinistra del nome, il menu accanto al nome se c'è posto.
    pub riga: bool,
}

pub const OPT_STD: OptStyle = OptStyle { label: 15.0, note: 14.0, control_h: 42.0, gap: 24.0, visible: 2, switch_w: 52.0, switch_h: 28.0, riga: false };

/// Vero se il motore usa la qualità per la voce scelta (JPEG, WebP, AVIF, compressione, PDF di immagini, video).
pub fn uses_quality(kind: Kind, action: &str) -> bool {
    matches!((kind, action), (Kind::Image, "jpeg" | "webp" | "avif" | "compress" | "pdf") | (Kind::Pdf, "jpg") | (Kind::Video, "mp4"))
}

/// Il nome della voce scelta per la scelta «Formato».
pub fn action_title(app: &App, simple: bool) -> String {
    let kind = app.kind();
    if simple {
        if let Some(sf) = conversioni::simple_formats(kind).iter().find(|s| s.id == app.action) {
            return sf.title.to_string();
        }
    }
    app.action_label().to_string()
}

/// Il cursore della qualità con il numero accanto e le due parole agli estremi.
pub fn quality(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, st: OptStyle, ends: bool) -> f32 {
    let pal = f.pal;
    f.text("Qualità", x, y, w - 80.0, 24.0, st.label, SANS, pal.text);
    f.numbox((x + w - 60.0, y - 10.0, 60.0, 40.0), &app.quality.to_string(), 17.0);
    let frac = (app.quality as f32 - 40.0) / 55.0;
    f.slider((x, y + 36.0, w, 24.0), frac, Act::Quality);
    let mut h = 64.0;
    if ends {
        f.text("Minore dimensione", x, y + 62.0, w / 2.0, 20.0, st.note, SANS, pal.muted);
        f.text_r("Qualità superiore", (x + w / 2.0, y + 62.0, w / 2.0, 20.0), st.note, SANS, pal.muted);
        h += 22.0;
    }
    h
}

/// Una opzione del motore (levetta, scelta, cursore, campo). Restituisce l'altezza usata.
pub fn option(f: &mut Frame, app: &App, def: &'static OptionDef, x: f32, y: f32, w: f32, st: OptStyle) -> f32 {
    // Il riquadro «DICOM» comincia con la sua intestazione, sopra la prima delle sue opzioni.
    if app.first_dicom().is_some() && conversioni::dicom_option_defs(&app.action).first().is_some_and(|d| d.opt == def.opt) {
        let head = dicom_head(f, app, x, y, w, st);
        return head + option_body(f, app, def, x, y + head, w, st);
    }
    // E il riquadro «Microscopia», sopra la prima delle sue opzioni.
    if let Some((m, _)) = app.first_micro() {
        if conversioni::micro_option_defs(&app.action, m.canali, m.z, m.t).first().is_some_and(|d| d.opt == def.opt) {
            let head = micro_head(f, app, x, y, w, st);
            return head + option_body(f, app, def, x, y + head, w, st);
        }
    }
    option_body(f, app, def, x, y, w, st)
}

/// Il colore delle immagini di microscopia: un verde da fluorescenza (GFP).
pub const MICRO: super::gfx::Rgb = (0x1F, 0x9D, 0x55);

/// L'intestazione del riquadro «Microscopia»: che file è (canali, piani, scala).
fn micro_head(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, st: OptStyle) -> f32 {
    let pal = f.pal;
    let Some((info, count)) = app.first_micro() else { return 0.0 };
    f.p.rrect(x, y + 7.0, 10.0, 10.0, 3.0, Some(MICRO), None);
    f.text("Microscopia", x + 18.0, y, w - 18.0, 24.0, st.label, SEMI, pal.text);
    let mut line = crate::i18n::lit(&info.summary[crate::i18n::foreign() as usize]);
    if count > 1 {
        line = format!("{line} · {count} file");
    }
    let mut h = 28.0 + f.para(&line, x, y + 28.0, w, st.note, SANS, pal.muted, 1.4, 3);
    if !info.scala {
        h += 4.0 + f.para("Il file non dice quanto è grande un pixel: senza barra di scala.", x, y + h + 4.0, w, st.note, SANS, pal.muted, 1.4, 2);
    }
    h + 10.0
}

/// Il colore dei DICOM (il quadratino del riquadro e l'etichetta nella coda): un blu da negativo radiografico.
pub const DICOM: super::gfx::Rgb = (0x2F, 0x6F, 0xB3);

/// L'intestazione del riquadro «DICOM»: che esame è, e l'avviso se il nome può stare nei pixel.
fn dicom_head(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, st: OptStyle) -> f32 {
    let pal = f.pal;
    let Some((info, count)) = app.first_dicom() else { return 0.0 };
    f.p.rrect(x, y + 7.0, 10.0, 10.0, 3.0, Some(DICOM), None);
    f.text("DICOM", x + 18.0, y, w - 18.0, 24.0, st.label, SEMI, pal.text);
    let mut line = crate::i18n::lit(&info.summary[crate::i18n::foreign() as usize]);
    if count > 1 {
        line = format!("{line} · {count} file");
    }
    let mut h = 28.0 + f.para(&line, x, y + 28.0, w, st.note, SANS, pal.muted, 1.4, 2);
    if info.burned_in {
        h += 4.0 + f.para("In ecografie e catture dello schermo il nome può essere scritto dentro l'immagine: Cedro non lo cancella, controlla prima di condividere.", x, y + h + 4.0, w, st.note, SANS, pal.bad, 1.4, 3);
    }
    h + 10.0
}

fn option_body(f: &mut Frame, app: &App, def: &'static OptionDef, x: f32, y: f32, w: f32, st: OptStyle) -> f32 {
    let pal = f.pal;
    let note_lines = |f: &mut Frame, text: &str, top: f32, width: f32| -> f32 {
        if text.is_empty() {
            0.0
        } else {
            f.para(text, x, top, width, st.note, SANS, pal.muted, 1.45, 3)
        }
    };
    match &def.control {
        Control::Switch if st.riga => {
            // La levetta a sinistra, il nome e la nota accanto: tutta la riga si clicca.
            let on = app.values.get(def) != 0;
            let act = Act::OptSwitch(def.opt);
            let tx = x + st.switch_w + 12.0;
            let tw = w - st.switch_w - 12.0;
            let nh = if def.note.is_empty() { 0.0 } else { f.para(def.note, tx, y + 24.0, tw, st.note - 0.5, SANS, pal.muted, 1.35, 3) };
            f.text(def.title, tx, y - 1.0, tw, 24.0, st.label, SEMI, pal.text);
            let h = 24.0 + nh;
            f.hit((x - 4.0, y - 4.0, w + 8.0, h + 6.0), act.clone());
            f.switch(x, y, st.switch_w, st.switch_h, on, act, Some(pal.primary));
            h + 2.0
        }
        Control::Choice(choices) if st.riga && w >= 300.0 => {
            // Il nome a sinistra, il menu a destra; la nota sotto, su tutta la larghezza.
            let v = app.values.get(def);
            let label = choices.iter().find(|c| c.value == v).map(|c| c.label).unwrap_or("");
            let col = (w * 0.4).round();
            f.text(def.title, x, y, col - 8.0, st.control_h, st.label, SEMI, pal.text);
            match crate::ui::voci::opzione(def.opt) {
                Some(vc) => f.select_voce((x + col, y, w - col, st.control_h), label, vc, 15.0, Act::OptMenu(def.opt)),
                None => f.select((x + col, y, w - col, st.control_h), label, None, 15.0, Act::OptMenu(def.opt)),
            }
            st.control_h + 6.0 + note_lines(f, def.note, y + st.control_h + 6.0, w)
        }
        Control::Segments(choices) if st.riga && choices.len() == 2 && {
            let col = (w * 0.4).round();
            choices.iter().all(|c| f.measure(c.label, st.note + 1.0, SEMI) + 20.0 <= (w - col) / 2.0)
        } => {
            // Due scelte corte: il nome a sinistra, le due scelte accanto.
            let v = app.values.get(def);
            let col = (w * 0.4).round();
            f.text(def.title, x, y, col - 8.0, st.control_h - 4.0, st.label, SEMI, pal.text);
            let voci: Vec<(&str, bool, Act)> = choices.iter().map(|c| (c.label, c.value == v, Act::OptPick(def.opt, c.value))).collect();
            strumenti::segmento(f, (x + col, y, w - col, st.control_h - 4.0), &voci);
            st.control_h + 2.0 + note_lines(f, def.note, y + st.control_h + 2.0, w)
        }
        Control::Switch => {
            let on = app.values.get(def) != 0;
            f.text(def.title, x, y, w - st.switch_w - 16.0, 26.0, st.label, SEMI, pal.text);
            f.switch(x + w - st.switch_w, y - 1.0, st.switch_w, st.switch_h, on, Act::OptSwitch(def.opt), None);
            34.0 + note_lines(f, def.note, y + 34.0, w - st.switch_w - 16.0)
        }
        Control::Choice(choices) => {
            let v = app.values.get(def);
            let label = choices.iter().find(|c| c.value == v).map(|c| c.label).unwrap_or("");
            match crate::ui::voci::opzione(def.opt) {
                Some(v) => {
                    f.voce_tile(x, y + 1.0, 22.0, &v);
                    f.text(def.title, x + 30.0, y, w - 30.0, 24.0, st.label, SEMI, pal.text);
                    f.select_voce((x, y + 28.0, w, st.control_h), label, v, 16.0, Act::OptMenu(def.opt));
                }
                None => {
                    f.text(def.title, x, y, w, 24.0, st.label, SEMI, pal.text);
                    f.select((x, y + 28.0, w, st.control_h), label, None, 16.0, Act::OptMenu(def.opt));
                }
            }
            let top = y + 28.0 + st.control_h + 8.0;
            28.0 + st.control_h + 8.0 + note_lines(f, def.note, top, w)
        }
        Control::Range { min, max, unit } => {
            let v = app.values.get(def);
            f.text(def.title, x, y, w - 90.0, 24.0, st.label, SEMI, pal.text);
            f.numbox((x + w - 80.0, y - 8.0, 80.0, 38.0), &format!("{v}{unit}"), 16.0);
            let frac = (v - min) as f32 / (*max - *min).max(1) as f32;
            f.slider((x, y + 36.0, w, 24.0), frac, Act::OptSlider(def.opt));
            66.0 + note_lines(f, def.note, y + 66.0, w)
        }
        Control::Text { hint } => {
            f.text(def.title, x, y, w, 24.0, st.label, SEMI, pal.text);
            f.field((x, y + 28.0, w, st.control_h), Field::Opt(def.opt), app.values.text(def), hint, 16.0, false);
            let top = y + 28.0 + st.control_h + 8.0;
            28.0 + st.control_h + 8.0 + note_lines(f, def.note, top, w)
        }
        Control::Segments(choices) => {
            let v = app.values.get(def);
            f.text(def.title, x, y, w, 24.0, st.label, SEMI, pal.text);
            // A gruppi di tre per riga, come nella tavola: «Ogni pagina · Ogni N · Intervalli», poi gli altri.
            let seg_h = (st.control_h - 2.0).max(34.0);
            let mut top = y + 28.0;
            // Quattro scelte (la finestra dei DICOM) stanno meglio due per riga: nessuna scritta tagliata.
            let per_row = if choices.len() == 4 { 2 } else { 3 };
            for row in choices.chunks(per_row) {
                f.p.rrect(x, top, w, seg_h, 6.0, Some(pal.surface), Some((pal.border, 1.0)));
                // Colonne uguali; se una scritta non ci sta («Un foglio per tabella») si dividono in proporzione.
                let need: Vec<f32> = row.iter().map(|c| f.measure(c.label, st.note + 1.0, SEMI) + 20.0).collect();
                let equal = w / row.len() as f32;
                let total: f32 = need.iter().sum();
                let mut cx = x;
                for (k, c) in row.iter().enumerate() {
                    let cw = if need.iter().all(|n| *n <= equal) { equal } else { need[k] * w / total };
                    let r = (cx, top, cw, seg_h);
                    cx += cw;
                    let act = Act::OptPick(def.opt, c.value);
                    let on = c.value == v;
                    if on {
                        f.p.rrect(r.0 + 1.0, r.1 + 1.0, r.2 - 2.0, r.3 - 2.0, 5.0, Some(pal.alt), None);
                        f.p.fill(r.0 + 1.0, r.1 + r.3 - 3.0, r.2 - 2.0, 3.0, pal.primary);
                    } else if f.hovered(&act) {
                        f.p.rrect(r.0 + 1.0, r.1 + 1.0, r.2 - 2.0, r.3 - 2.0, 5.0, Some(mix(pal.alt, pal.surface, 0.5)), None);
                    }
                    if k > 0 {
                        f.vline(r.0, r.1 + 1.0, r.3 - 2.0);
                    }
                    f.text_c(c.label, (r.0 + 4.0, r.1, r.2 - 8.0, r.3), st.note + 1.0, if on { SEMI } else { SANS }, if on { pal.primary } else { pal.text });
                    f.focus_ring(r, 6.0, &act);
                    f.hit(r, act);
                }
                top += seg_h + 6.0;
            }
            top - y + 2.0 + note_lines(f, def.note, top + 2.0, w)
        }
        Control::Position => {
            // La pagina in piccolo con i nove punti: angoli, lati e centro.
            let v = app.values.get(def);
            f.text(def.title, x, y + 20.0, w - 110.0, 24.0, st.label, SANS, pal.text);
            let (cw, ch, gap) = (28.0, 20.0, 4.0);
            let gx = x + w - (cw * 3.0 + gap * 2.0);
            f.p.rrect(gx - 5.0, y - 5.0, cw * 3.0 + gap * 2.0 + 10.0, ch * 3.0 + gap * 2.0 + 10.0, 6.0, Some(pal.surface), Some((pal.border, 1.0)));
            for k in 0..9u32 {
                let r = (gx + (k % 3) as f32 * (cw + gap), y + (k / 3) as f32 * (ch + gap), cw, ch);
                let act = Act::OptPick(def.opt, k);
                let on = k == v;
                let fill = if on {
                    pal.primary
                } else if f.hovered(&act) {
                    mix(pal.alt, pal.border, 0.5)
                } else {
                    pal.alt
                };
                f.p.rrect(r.0, r.1, r.2, r.3, 4.0, Some(fill), None);
                f.focus_ring(r, 4.0, &act);
                f.hit(r, act);
            }
            let used = ch * 3.0 + gap * 2.0 + 12.0;
            used + note_lines(f, def.note, y + used, w)
        }
        Control::Levels(choices) => slide_levels(f, app, def, choices, x, y, w, st),
        Control::Password => {
            f.text(def.title, x, y, w, 24.0, st.label, SANS, pal.text);
            f.field((x, y + 28.0, w, st.control_h), Field::Opt(def.opt), app.values.text(def), "nessuna", 16.0, true);
            let top = y + 28.0 + st.control_h + 8.0;
            28.0 + st.control_h + 8.0 + note_lines(f, def.note, top, w)
        }
    }
}

/// Il colore dei vetrini digitali (il quadratino del riquadro «Vetrino» e l'etichetta nella coda).
pub const SLIDE: super::gfx::Rgb = (0xB4, 0x41, 0x7A);

/// Un numero con il separatore delle migliaia: 46.000 (in inglese 46,000).
fn thousands(n: u32) -> String {
    let sep = if crate::i18n::english() { ',' } else { '.' };
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// Quanto pesa, a occhio, un livello di `pixels` pixel nel formato scelto (un vetrino colorato con l'ematossilina:
/// rapporti misurati su CMU-1). Serve solo a dare l'ordine di grandezza accanto alla scelta.
fn slide_weight(action: &str, quality: u8, pixels: u64) -> u64 {
    let jpeg = 0.06 + 0.0025 * (quality.clamp(40, 95) as f64 - 40.0);
    let per_pixel = match action {
        "jpeg" | "compress" => jpeg,
        "webp" => jpeg * 0.6,
        "avif" => jpeg * 0.4,
        "pdf" => 0.25,
        "png" | "strip" | "half" | "gray" | "rot90" => 1.7,
        "jxl" => 1.3,
        "tiff" => 1.9,
        "gif" => 1.0,
        "qoi" => 2.2,
        "hdr" => 4.0,
        "exr" => 6.0,
        _ => 3.0,
    };
    (pixels as f64 * per_pixel) as u64
}

/// Il riquadro «Vetrino»: una scheda per livello (Panoramica, Media, Piena) con misure e peso, e una riga che spiega.
#[allow(clippy::too_many_arguments)]
fn slide_levels(f: &mut Frame, app: &App, def: &'static OptionDef, choices: &'static [conversioni::Choice], x: f32, y: f32, w: f32, st: OptStyle) -> f32 {
    let pal = f.pal;
    f.p.rrect(x, y + 7.0, 10.0, 10.0, 3.0, Some(SLIDE), None);
    f.text(def.title, x + 18.0, y, w - 18.0, 24.0, st.label, SEMI, pal.text);
    let Some((info, count)) = app.first_slide() else { return 28.0 };
    let v = app.values.get(def);
    // Le scelte che danno lo stesso livello (vetrini piccoli) diventano una scheda sola.
    let mut groups: Vec<(usize, Vec<&conversioni::Choice>)> = Vec::new();
    for c in choices {
        let level = info.picks[c.value.min(2) as usize].0;
        match groups.iter_mut().find(|g| g.0 == level) {
            Some(g) => g.1.push(c),
            None => groups.push((level, vec![c])),
        }
    }
    let card_h = 52.0;
    let mut top = y + 32.0;
    let mut chosen = (0u32, 0u32, 2u32);
    for (_, group) in &groups {
        let on = group.iter().any(|c| c.value == v);
        let shown = group[group.len() - 1];
        let k = shown.value.min(2) as usize;
        let act = Act::OptPick(def.opt, if on { v } else { shown.value });
        let (_, lw, lh) = info.picks[k];
        if on {
            chosen = (lw, lh, k as u32);
        }
        let r = (x, top, w, card_h);
        if on {
            f.p.rrect(r.0, r.1, r.2, r.3, 8.0, Some(pal.alt), Some((pal.primary, 2.0)));
        } else {
            let fill = if f.hovered(&act) { mix(pal.alt, pal.surface, 0.5) } else { pal.surface };
            f.p.rrect(r.0, r.1, r.2, r.3, 8.0, Some(fill), Some((pal.border, 1.0)));
        }
        let (cx, cy) = (x + 20.0, top + card_h / 2.0);
        if on {
            f.p.circle(cx, cy, 8.0, Some(pal.primary), None);
            f.p.circle(cx, cy, 3.5, Some(pal.surface), None);
        } else {
            f.p.circle(cx, cy, 7.0, Some(pal.surface), Some((pal.border, 2.0)));
        }
        let weight = format!("~{}", super::model::human_size(slide_weight(&app.action, app.quality, lw as u64 * lh as u64)));
        let ww = f.measure(&weight, st.note - 1.0, SANS) + 12.0;
        let ratio = info.ratios[k];
        let dims = if ratio <= 1 { format!("{} × {} px · pieno", thousands(lw), thousands(lh)) } else { format!("{} × {} px · ÷{ratio}", thousands(lw), thousands(lh)) };
        f.text(shown.label, x + 38.0, top + 6.0, w - 46.0 - ww, 22.0, st.note + 0.5, SEMI, pal.text);
        f.text(&dims, x + 38.0, top + 27.0, w - 46.0 - ww, 18.0, st.note - 1.5, SANS, pal.muted);
        f.text_r(&weight, (x, top, w - 12.0, card_h), st.note - 1.0, SANS, pal.muted);
        f.focus_ring(r, 8.0, &act);
        f.hit(r, act);
        top += card_h + 6.0;
    }
    let pixels = chosen.0 as u64 * chosen.1 as u64;
    let mut hint = match chosen.2 {
        0 => "Per guardarlo a schermo o metterlo in un documento.".to_string(),
        1 => "Il livello più grande che sta comodo in memoria. È la scelta di partenza.".to_string(),
        _ if pixels > crate::svs::IN_MEMORY_PIXELS => "Ogni dettaglio dello scanner. Si scrive a strisce: ci vuole qualche minuto.".to_string(),
        _ => "Ogni dettaglio dello scanner.".to_string(),
    };
    if pixels > crate::svs::IN_MEMORY_PIXELS {
        let side = chosen.0.max(chosen.1);
        let as_tiff = match app.action.as_str() {
            "png" | "tiff" => false,
            "jpeg" | "compress" => side > crate::svs::JPEG_MAX_SIDE,
            "webp" | "avif" | "jxl" | "bmp" | "gif" | "tga" | "qoi" | "pnm" | "hdr" | "exr" => true,
            _ => {
                hint.push_str(" Per questa voce si usa il livello più grande che sta in memoria.");
                false
            }
        };
        if as_tiff {
            hint.push_str(" A questa misura esce in TIFF.");
        }
    }
    if count > 1 {
        hint.push_str(" Misure del primo vetrino: ogni vetrino usa il suo livello.");
    }
    top += 2.0;
    top += f.para(&hint, x, top, w, st.note, SANS, pal.muted, 1.45, 4);
    top - y
}

/// Il nome di un file in coda; per un vetrino digitale con l'etichetta «Vetrino» accanto.
#[allow(clippy::too_many_arguments)]
pub fn file_name(f: &mut Frame, app: &App, i: usize, x: f32, y: f32, w: f32, h: f32, size: f32, weight: super::gfx::Weight, c: super::gfx::Rgb) {
    let file = &app.files[i];
    let name = file.name();
    let media = app.media_of(&file.path);
    let (chip, tint) = if media.and_then(|m| m.slide.as_ref()).is_some() {
        ("Vetrino", SLIDE)
    } else if media.and_then(|m| m.dicom.as_ref()).is_some() {
        ("DICOM", DICOM)
    } else if media.and_then(|m| m.micro.as_ref()).is_some() {
        ("Microscopia", MICRO)
    } else {
        f.text(&name, x, y, w, h, size, weight, c);
        return;
    };
    let cs = (size * 0.72).max(11.0);
    let cw = f.measure(chip, cs, SEMI) + 16.0;
    let nw = f.measure(&name, size, weight).min(w - cw - 8.0).max(0.0);
    f.text(&name, x, y, nw + 2.0, h, size, weight, c);
    let pal = f.pal;
    let ch = cs + 8.0;
    let r = (x + nw + 8.0, y + (h - ch) / 2.0, cw, ch);
    f.p.rrect(r.0, r.1, r.2, r.3, ch / 2.0, Some(mix(tint, pal.surface, 0.86)), None);
    f.text_c(chip, r, cs, SEMI, mix(tint, pal.text, 0.15));
}

/// La seconda riga di un file in attesa: la cartella, o per un vetrino che cosa contiene.
pub fn waiting_line(app: &App, i: usize) -> String {
    let file = &app.files[i];
    let media = app.media_of(&file.path);
    if let Some(s) = media.and_then(|m| m.slide.as_ref()) {
        return crate::i18n::lit(&s.summary[crate::i18n::foreign() as usize]);
    }
    if let Some(d) = media.and_then(|m| m.dicom.as_ref()) {
        return crate::i18n::lit(&d.summary[crate::i18n::foreign() as usize]);
    }
    if let Some(d) = media.and_then(|m| m.micro.as_ref()) {
        return crate::i18n::lit(&d.summary[crate::i18n::foreign() as usize]);
    }
    crate::i18n::lit(&file.path.display().to_string())
}

/// Formato, qualità e opzioni della voce scelta, con «Altre opzioni» che si apre.
/// Restituisce l'altezza disegnata (per lo scorrimento).
pub fn options_panel(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, st: OptStyle, with_format: bool) -> f32 {
    options_panel_ex(f, app, x, y, w, st, with_format, true)
}

/// Come `options_panel`; nella scheda PDF in cima ci sono i tre pulsanti «Cosa vuoi fare». `in_panel`
/// dice se l'ordine dei file (Unisci) e la striscia delle pagine (Dividi) stanno qui, con la scritta
/// sopra i pulsanti, o se il tema li mette nella sua coda e scrive «Cosa vuoi fare» per conto suo.
pub fn options_panel_ex(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, st: OptStyle, with_format: bool, in_panel: bool) -> f32 {
    let pal = f.pal;
    let mut cy = y;
    let modes = with_format && pagine::shows_modes(f, app);
    if modes {
        if in_panel {
            f.text("Cosa vuoi fare", x, cy, w, 24.0, st.label, SANS, pal.text);
            cy += 28.0;
        }
        cy += pagine::modes(f, app, x, cy, w, (st.control_h * 1.85).round()) + 16.0;
        f.hline(x - 23.0, cy, w + 44.0);
        cy += 16.0;
        if in_panel {
            let h = pagine::panel_extras(f, app, x, cy, w, st);
            if h > 0.0 {
                cy += h + st.gap;
            }
        }
    }
    if with_format && (!modes || app.pdf_mode() == super::model::PdfMode::Convert) {
        f.text("Formato", x, cy, w, 24.0, st.label, SEMI, pal.text);
        let title = action_title(app, f.simple);
        f.select_voce((x, cy + 28.0, w, st.control_h), &title, app.action_voce(), 16.0, Act::FormatMenu);
        cy += 28.0 + st.control_h + st.gap;
    }
    if uses_quality(app.kind(), &app.action) {
        cy += quality(f, app, x, cy + 4.0, w, st, true) + st.gap;
    }
    if modes && app.pdf_mode() == super::model::PdfMode::Pages {
        let h = pagine::pages_summary(f, app, x, cy, w, st);
        if h > 0.0 {
            cy += h + 4.0;
            f.hline(x, cy, w);
            cy += 14.0;
        }
    }
    let defs = app.option_defs();
    // «Pagine» e «Comprimi» mostrano subito le loro opzioni; password e segnalibri stanno in «Altre opzioni».
    let lead = match (app.kind(), app.action.as_str()) {
        (Kind::Pdf, "pages") => defs.iter().position(|d| d.opt == conversioni::Opt::KeepBookmarks),
        (Kind::Pdf, "compress") => defs.iter().position(|d| d.opt == conversioni::Opt::Password),
        // Il riquadro «Vetrino» si vede tutto; dimensioni e raddrizza vanno in «Altre opzioni».
        _ => defs
            .iter()
            .rposition(|d| conversioni::is_lead(d.opt))
            .map(|i| i + 1),
    };
    let shown = match lead {
        Some(n) if st.visible != 0 => n,
        _ if st.visible == 0 => defs.len(),
        _ => st.visible.min(defs.len()),
    };
    for def in &defs[..shown] {
        cy += option(f, app, def, x, cy, w, st) + st.gap;
    }
    if defs.len() > shown {
        let open = f.ui.is_open(Fold::MoreOptions);
        f.hline(x, cy - st.gap / 2.0, w);
        let r = (x, cy, w, 34.0);
        if f.hovered(&Act::Fold(Fold::MoreOptions)) {
            f.p.rrect(r.0 - 6.0, r.1, r.2 + 12.0, r.3, 6.0, Some(pal.alt), None);
        }
        f.text(&format!("Altre opzioni ({})", defs.len() - shown), x, cy, w - 40.0, 34.0, st.label + 1.0, SEMI, pal.text);
        let chev = if open { "M6 15l6-6 6 6" } else { ic::CHEVRON_DOWN };
        f.icon(chev, x + w - 30.0, cy + 5.0, 24.0, pal.text);
        f.hit(r, Act::Fold(Fold::MoreOptions));
        cy += 34.0 + 14.0;
        if open {
            for def in &defs[shown..] {
                cy += option(f, app, def, x, cy, w, st) + st.gap;
            }
        }
    } else if defs.is_empty() && !uses_quality(app.kind(), &app.action) {
        f.para("Questa voce non ha altre opzioni.", x, cy, w, st.note, SANS, pal.muted, 1.4, 2);
        cy += 24.0;
    }
    cy - y
}

/// La scelta della destinazione (con la riga che spiega dove finiscono i file).
pub fn dest_select(f: &mut Frame, app: &App, r: R, size: f32) {
    let label = match &app.dest {
        None => "Accanto all'originale".to_string(),
        Some(p) => super::model::short_dir(p),
    };
    f.select(r, &label, None, size, Act::DestMenu);
}

pub fn dest_note(app: &App) -> String {
    if app.activity == Activity::Convert && app.kind() == Kind::Pdf {
        match (app.pdf_mode(), &app.dest) {
            (super::model::PdfMode::Merge, None) => return "Il file unito verrà salvato nella cartella del primo file.".into(),
            (super::model::PdfMode::Merge, Some(p)) => return format!("Il file unito verrà salvato in {}.", p.display()),
            (super::model::PdfMode::Split, None) => return "I file nuovi verranno salvati nella stessa cartella dell'originale.".into(),
            (super::model::PdfMode::Split, Some(p)) => return format!("I file nuovi verranno salvati in {}.", p.display()),
            (super::model::PdfMode::Pages, None) => return "Il file nuovo viene salvato accanto all'originale.".into(),
            (super::model::PdfMode::Pages, Some(p)) => return format!("Il file nuovo viene salvato in {}.", p.display()),
            (super::model::PdfMode::Compress, None) => return "I file compressi vengono salvati accanto agli originali.".into(),
            (super::model::PdfMode::Compress, Some(p)) => return format!("I file compressi vengono salvati in {}.", p.display()),
            _ => {}
        }
    }
    match &app.dest {
        None => "I file convertiti verranno salvati nella stessa cartella dei file originali.".into(),
        Some(p) => format!("I file convertiti verranno salvati in {}.", p.display()),
    }
}

pub fn exists_select(f: &mut Frame, app: &App, r: R, size: f32) {
    let short = match app.values.exists {
        crate::engine::Exists::Number => "Aggiungi -2",
        crate::engine::Exists::Replace => "Sostituisci",
        crate::engine::Exists::Skip => "Salta",
        crate::engine::Exists::Ask => "Chiedi",
    };
    f.select(r, short, None, size, Act::ExistsMenu);
}

/// Il testo del pulsante principale: «Converti 3 file», «Trascrivi 2 file», «Annulla»…
pub fn go_label(app: &App) -> String {
    if let Some(job) = &app.job {
        return match job.kind {
            super::model::JobKind::Download { .. } => "Annulla".into(),
            _ if app.si_sta_fermando() => "Mi fermo…".into(),
            _ => format!("{} di {}…", job.done, job.total),
        };
    }
    if app.finished() {
        let one = match pagine::go_label(app).map(|_| app.pdf_mode()) {
            Some(super::model::PdfMode::Merge) => true,
            Some(super::model::PdfMode::Split) => false,
            _ => app.targets().len() <= 1,
        };
        return if one { "Apri risultato".into() } else { "Apri cartella".into() };
    }
    let n = if matches!(app.activity, Activity::Convert | Activity::Transcribe) { app.todo().len() } else { app.targets().len() };
    match app.activity {
        Activity::Transcribe if n == 0 => "Trascrivi".into(),
        Activity::Transcribe => format!("Trascrivi {n} file"),
        Activity::YouTube | Activity::Web => "Scarica".into(),
        Activity::Firma => "Verifica".into(),
        Activity::Convert => {
            if let Some(label) = pagine::go_label(app) {
                return label;
            }
            if n == 0 {
                "Converti".into()
            } else if n == 1 {
                "Converti 1 file".into()
            } else {
                format!("Converti {n} file")
            }
        }
    }
}

/// Mentre si lavora su più file, a destra del pulsante grande c'è «Annulla». Ritorna il posto che resta al pulsante.
pub(super) fn con_annulla(f: &mut Frame, app: &App, r: R, size: f32) -> R {
    if !app.si_puo_fermare() {
        return r;
    }
    let bw = (f.measure("Annulla", size, SANS) + (size * 1.3).round() + 10.0 + 28.0).ceil().min(r.2 * 0.55);
    f.button((r.0 + r.2 - bw, r.1, bw, r.3), "Annulla", Some(ic::CLOSE), size, Act::Cancel);
    (r.0, r.1, r.2 - bw - 8.0, r.3)
}

/// L'icona della scheda di una categoria (una per ogni `Kind`: aggiungere una categoria non deve fare uscire dai bordi).
pub fn category_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Image => ic::IMAGE,
        Kind::Doc | Kind::Pdf => ic::FILE,
        Kind::Text => ic::MENU,
        Kind::Audio => ic::AUDIO,
        Kind::Video => ic::VIDEO,
        Kind::Archive | Kind::Other => ic::FOLDER,
        Kind::Citometria | Kind::Sequenza => ic::FILE,
    }
}

/// Sotto il pulsante grande: durante il lavoro la spia (puntino + istruzione in uso, solo se c'è),
/// a lavoro finito il link «Ricomincia». `r` è il pulsante; `side` mette la riga alla sua sinistra.
pub fn go_extras(f: &mut Frame, app: &App, r: R, side: bool) {
    let pal = f.pal;
    let size = 14.0;
    // Nelle pagine Cedro la scheda video si legge già in alto: qui una riga dice cosa sta facendo Cedro.
    let line = if f.theme.is_cedro() && app.activity == Activity::Transcribe && app.busy() {
        Some((activity::transcribe_what(app), pal.primary))
    } else {
        app.spia().map(|u| if u.gpu { (u.detail.clone(), pal.primary) } else { (format!("Processore · {}", u.detail), pal.ok) })
    };
    if let Some((text, dot)) = line {
        let tw = f.measure(&text, size, SANS).min(if side { 190.0 } else { r.2 - 30.0 });
        let (x, y) = if side { (r.0 - 24.0 - tw - 14.0, r.1 + r.3 / 2.0 - 11.0) } else { (r.0 + (r.2 - tw - 14.0) / 2.0, r.1 + r.3 + 14.0) };
        f.p.rrect(x, y + 7.0, 8.0, 8.0, 4.0, Some(dot), None);
        f.text(&text, x + 14.0, y, tw + 2.0, 22.0, size, SANS, pal.muted);
    } else if app.finished() {
        let label = "Ricomincia";
        let tw = f.measure(label, size, SEMI);
        let (x, y) = if side { (r.0 - 24.0 - tw, r.1 + r.3 / 2.0 - 11.0) } else { (r.0 + (r.2 - tw) / 2.0, r.1 + r.3 + 14.0) };
        let hot = f.hovered(&Act::Restart);
        let c = if hot { mix(pal.primary, pal.text, 0.3) } else { pal.primary };
        f.p.text(label, x, y, tw + 2.0, 22.0, size, SEMI, c, Align::Left);
        f.p.fill(x, y + 19.0, tw, 1.0, c);
        f.hit((x - 6.0, y - 4.0, tw + 12.0, 30.0), Act::Restart);
    }
}

/// Riepilogo in parole di dove e come salva (Semplificata): veritiero, mai «consigliate» se non lo sono.
pub fn summary_line(app: &App) -> String {
    if app.kind() == Kind::Pdf && app.action == "compress" && app.activity == Activity::Convert {
        let many = app.targets().len() > 1;
        return match pagine::squeeze_total(app) {
            Some((b, a, _)) if a * 100 < b * 67 => {
                let r = format!("{:.1}", b as f64 / a.max(1) as f64).replace('.', ",");
                if many { format!("I PDF diventano circa {r} volte più piccoli e restano leggibili. Gli originali non si toccano.") } else { format!("Il PDF diventa circa {r} volte più piccolo e resta leggibile. L'originale non si tocca.") }
            }
            Some((b, a, _)) if a < b => {
                let p = 100 - a * 100 / b.max(1);
                if many { format!("I PDF diventano circa il {p}% più leggeri e restano leggibili. Gli originali non si toccano.") } else { format!("Il PDF diventa circa il {p}% più leggero e resta leggibile. L'originale non si tocca.") }
            }
            Some(_) => if many { "I PDF sono già leggeri: restano come sono.".into() } else { "Il PDF è già leggero: resta com'è.".into() },
            None => "Si calcola quanto si risparmia…".into(),
        };
    }
    let dest = match &app.dest {
        None => "Copie accanto agli originali".to_string(),
        Some(p) => format!("Copie in {}", super::model::short_dir(p)),
    };
    let opts = if app.customized() { "Impostazioni personalizzate" } else { "Impostazioni consigliate" };
    format!("{dest} · {opts}.")
}

/// «1 archivio», «2 immagini»: la categoria al singolare o al plurale secondo il numero.
pub fn count_noun(n: usize, category: &str) -> String {
    let one = match category {
        "Immagini" => "immagine",
        "Documenti" => "documento",
        "Archivi" => "archivio",
        "Testo" => "testo",
        _ => "",
    };
    if n == 1 && !one.is_empty() {
        format!("1 {one}")
    } else {
        format!("{n} {}", category.to_lowercase())
    }
}

/// I file della coda che appartengono a un'altra categoria: «Altri file in coda: 2 PDF».
pub fn others_link(f: &mut Frame, app: &App, x: f32, y: f32, h: f32, size: f32) -> f32 {
    others_link_in(f, app, x, y, h, size, f32::INFINITY)
}

/// Come `others_link`, ma entro `max_w`: si rimpicciolisce un poco e, se non basta, lascia solo i link
/// (nella finestrella di «Cedro compatto» l'ultimo finiva tagliato a metà).
pub fn others_link_in(f: &mut Frame, app: &App, x: f32, y: f32, h: f32, size: f32, max_w: f32) -> f32 {
    let others = app.others();
    if others.is_empty() || app.activity != Activity::Convert {
        return 0.0;
    }
    let pal = f.pal;
    let prefix = "Altri file in coda:";
    let links = |f: &Frame, size: f32| -> f32 { others.iter().map(|&(ci, n)| f.measure(&count_noun(n, conversioni::CATEGORIES[ci].name), size, SEMI) + 18.0).sum() };
    let full = |f: &Frame, size: f32| f.measure(prefix, size, SANS) + 10.0 + links(f, size) - 10.0;
    let mut size = size;
    while size > 11.0 && full(f, size) > max_w {
        size -= 0.5;
    }
    let show_prefix = full(f, size) <= max_w;
    let mut cx = x;
    if show_prefix {
        f.text(prefix, cx, y, 200.0, h, size, SANS, pal.muted);
        cx += f.measure(prefix, size, SANS) + 10.0;
    }
    for (ci, n) in others {
        let label = count_noun(n, conversioni::CATEGORIES[ci].name);
        let w = f.measure(&label, size, SEMI) + 8.0;
        let r = (cx - 4.0, y, w, h);
        let c = if f.hovered(&Act::Category(ci)) { mix(pal.primary, pal.text, 0.3) } else { pal.primary };
        f.p.text(&label, cx, y, w, h, size, SEMI, c, Align::Left);
        f.p.fill(cx, y + h * 0.78, w - 8.0, 1.0, c);
        f.hit(r, Act::Category(ci));
        cx += w + 10.0;
    }
    cx - x
}

/// La zona vuota dove si lasciano i file (bordo tratteggiato, icona, due righe).
pub fn drop_zone(f: &mut Frame, app: &App, r: R, big: bool) {
    let pal = f.pal;
    let isz = if big { 44.0 } else { 32.0 };
    let cy = r.1 + r.3 / 2.0;
    // La zona prende il colore del tipo di file scelto (o l'arancio della trascrizione).
    let c = match app.activity {
        Activity::Convert => f.kind_color(conversioni::CATEGORIES[app.category].kind),
        a => f.act_color(a),
    };
    tinted_empty(f, r, c, ic::DOWNLOAD, isz);
    let cat = &conversioni::CATEGORIES[app.category];
    let (t, s) = match app.activity {
        Activity::Transcribe => ("Trascina qui audio e video", "MP3, WAV, M4A, OGG, OPUS, FLAC, WMA, AMR e video".to_string()),
        _ => ("Trascina qui i file oppure fai clic", format!("{} · Accetta: {}", cat.hint, cat.accepts)),
    };
    f.text_c(t, (r.0, cy, r.2, 30.0), if big { 22.0 } else { 18.0 }, SEMI, pal.text);
    let size = if big { 16.0 } else { 14.0 };
    // L'elenco dei formati va a capo invece di finire con «…».
    // Quante righe ci stanno sotto il titolo senza toccare il bordo (nelle zone basse anche una sola, con «…»).
    let room = ((r.1 + r.3 - 10.0 - (cy + 30.0)) / (size * 1.35)).floor().clamp(1.0, 3.0) as usize;
    let lines = f.p.wrap_lines(&s, size, SANS, r.2 - 48.0, room);
    for (i, line) in lines.iter().enumerate() {
        f.text_c(line, (r.0 + 12.0, cy + 30.0 + i as f32 * (size * 1.35), r.2 - 24.0, 26.0), size, SANS, pal.muted);
    }
    f.hit(r, Act::AddFiles);
}

/// La zona vuota del tema base: fondo appena tinto del colore `c`, bordo tratteggiato e il bollo
/// con l'icona bianca sopra il centro (le scritte vanno da `r.1 + r.3 / 2` in giù).
pub fn tinted_empty(f: &mut Frame, r: R, c: super::gfx::Rgb, icon: &str, isz: f32) {
    let pal = f.pal;
    let cy = r.1 + r.3 / 2.0;
    f.p.rrect(r.0, r.1, r.2, r.3, 12.0, Some(mix(c, pal.surface, 0.95)), None);
    f.p.rrect_line(r.0, r.1, r.2, r.3, 12.0, mix(c, pal.surface, 0.45), 2.0, 1.0, Some((9.0, 6.0)));
    // Nelle zone basse (finestrella compatta) il bollo si rimpicciolisce per restare dentro al riquadro.
    let d = (isz + 36.0).min(r.3 * 0.34);
    let halo = if d < 60.0 { 4.0 } else { 8.0 };
    let isz = isz.min(d - 18.0);
    let (ccx, ccy) = (r.0 + r.2 / 2.0, (cy - d / 2.0 - 18.0).max(r.1 + d / 2.0 + halo + 8.0));
    f.p.circle(ccx, ccy, d / 2.0 + halo, Some(mix(c, pal.surface, 0.9)), None);
    f.p.shadow(ccx - d / 2.0, ccy - d / 2.0, d, d, d / 2.0, 6.0, 0.14, 3.0);
    f.p.circle(ccx, ccy, d / 2.0, Some(c), None);
    f.icon(icon, ccx - isz / 2.0, ccy - isz / 2.0, isz, (255, 255, 255));
}

/// La miniatura con le misure e lo stato, una riga della coda (usata dai temi chiari).
pub fn file_meta(app: &App, index: usize) -> (String, String) {
    let f = &app.files[index];
    let m = app.media_of(&f.path);
    let size = m.map(|m| super::model::human_size(m.bytes)).unwrap_or_default();
    let extra = match (m.and_then(|m| m.size), m.and_then(|m| m.pages)) {
        (Some((w, h)), _) => format!("{w} × {h}"),
        (_, Some(1)) => "1 pagina".to_string(),
        (_, Some(p)) => format!("{p} pagine"),
        _ => String::new(),
    };
    (size, extra)
}

/// La zona elastica: con la finestra stretta, il numero si accorcia ma non va sotto `min`.
pub fn flex(total: f32, fixed: f32, min: f32) -> f32 {
    (total - fixed).max(min)
}

/// Sposta le zone cliccabili aggiunte da `from` in poi e taglia quelle fuori dal riquadro visibile.
pub fn shift_hits(f: &mut Frame, from: usize, dy: f32, clip: R) {
    let mut keep = Vec::new();
    for mut h in f.hits.drain(from..) {
        h.r.1 += dy;
        let top = h.r.1.max(clip.1);
        let bottom = (h.r.1 + h.r.3).min(clip.1 + clip.3);
        if bottom > top {
            h.r.3 = bottom - top;
            h.r.1 = top;
            keep.push(h);
        }
    }
    f.hits.extend(keep);
}

/// Disegna dentro una zona che scorre: `body` riceve la y di partenza e restituisce l'altezza.
pub fn scrolled(f: &mut Frame, r: R, which: Scroll, body: impl FnOnce(&mut Frame) -> f32) {
    let off = f.ui.scroll(which);
    f.p.push_clip(r.0, r.1, r.2, r.3);
    f.p.dy -= off;
    let from = f.hits.len();
    let content = body(f);
    f.p.dy += off;
    f.p.pop_clip();
    let max = (content - r.3).max(0.0);
    shift_hits(f, from, -off, r);
    let _ = max;
    f.scrollbar(r, which, content);
}

/// Il nome del tasto «Strumenti» di un tema, se la voce è uno strumento e non un formato.
pub fn is_tool(app: &App) -> bool {
    conversioni::tools(app.kind()).iter().any(|s| s.id == app.action)
}

/// L'ordine dei file (Unisci) o la striscia delle pagine (Dividi) nella scheda PDF; 0 per il resto.
pub fn page_extras(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, st: OptStyle) -> f32 {
    if f.simple || app.activity != Activity::Convert || app.kind() != Kind::Pdf {
        return 0.0;
    }
    pagine::panel_extras(f, app, x, y, w, st)
}

/// L'icona del pulsante grande: unire e dividere hanno la loro.
pub fn go_icon(app: &App) -> &'static str {
    pagine::go_icon(app)
}

pub const BOLD_W: super::gfx::Weight = BOLD;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quality_slider_shows_for_every_lossy_image_format() {
        for action in ["jpeg", "webp", "avif", "compress"] {
            assert!(uses_quality(Kind::Image, action), "{action}");
        }
        // Senza perdita o senza qualità: niente cursore.
        for action in ["png", "gif", "bmp", "jxl"] {
            assert!(!uses_quality(Kind::Image, action), "{action}");
        }
    }
}
