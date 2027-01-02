//! Il Cedro di partenza (2026): la casa di Cedro 4 Labs con le attività di sempre. Cornice scura (o chiara
//! con la tinta «Carta»), a sinistra le sei pagine con le icone a gradiente, al centro il file grande sopra
//! un alone dei suoi colori, a destra un pannello chiaro con tutti i comandi veri del motore: in fondo
//! al pannello, sempre in vista, dove si salva e il pulsante. «Semplice» mostra le scelte pronte,
//! «Completa» tutti i formati e tutte le opzioni, aperti. Misure su 1536×1024: barra e pannello
//! restano, il centro si allarga.
//!
//! I pezzi in comune con Cedro 4 Labs (il file sul suo alone, Semplice | Completa, le righe da scegliere,
//! il pulsante grande) stanno in `labs`; quelli delle pagine di sempre (campi dei link, avanzamento della
//! trascrizione, pagine dei PDF) in `activity` e `pagine`. Sulla zona scura del file si disegnano con i
//! colori di `theme::STAGE`, così si leggono.

use std::sync::OnceLock;

use super::*;
use crate::engine::Slice;
use crate::ui::voci;
use crate::ui::core::{LinkFlag, LinkMenu, Scroll};
use crate::ui::gfx::{Fit, Image, Rgb};
use crate::ui::model::{FileState, Lab, PdfMode, AUDIO_QUALITY, SUBTITLES, VIDEO_QUALITY};
use crate::ui::theme::{cima, kind_bright, kind_color, page_colors, pannello, perla, pulito, se, stage_ink, stage_muted, stage_pal, va, velo, Tint};

pub(super) const TOP: f32 = 60.0;
pub(super) const RAIL: f32 = 252.0;
/// La barra ridotta a sole icone (il pulsante «Riduci barra» in fondo).
pub(super) const RAIL_SMALL: f32 = 68.0;

/// La larghezza della barra delle pagine: larga, o ridotta a sole icone.
pub(super) fn rail_w(f: &Frame) -> f32 {
    if f.ui.rail_small { RAIL_SMALL } else { RAIL }
}
pub(super) const PAD: f32 = 12.0;
/// Larghezza di base del pannello di destra, e i limiti entro cui si trascina il suo bordo.
const SIDE: f32 = 440.0;
const SIDE_MIN: f32 = 340.0;
/// Quanto resta almeno al centro (il file) quando il pannello si allarga.
const STAGE_MIN: f32 = 560.0;
const STRIP: f32 = 92.0;
/// Barra dei comandi in cima alla zona del file.
const BAR: f32 = 62.0;
/// Il piede del pannello: cartella, «se esiste già», pulsante e riga di quello che esce.
const FOOT: f32 = 214.0;
pub(super) const WHITE: Rgb = (255, 255, 255);

const OPT: OptStyle = OptStyle { label: 15.0, note: 14.0, control_h: 42.0, gap: 18.0, visible: 0, switch_w: 52.0, switch_h: 28.0, riga: false };

const ICON_HOME: &str = "M4 11l8-7 8 7v8a1 1 0 0 1-1 1h-4v-6h-6v6H5a1 1 0 0 1-1-1z";
const ICON_CONV: &str = "M4 8h13l-3-3M20 16H7l3 3";
const ICON_PDF: &str = "M7 3h7l4 4v14H7zM14 3v4h4M10 13h5M10 17h3";
const ICON_TR: &str = "M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4";
const ICON_WEB: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18";
const ICON_FIRMA: &str = "M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6zM9 12l2.5 2.5L15.5 10";
const ICON_BIG: &str = "M3 4h18v12H3zM7 20h2M11 20h2M15 20h2";
const ICON_LIST: &str = "M8 6h12M8 12h12M8 18h12M4 6h.01M4 12h.01M4 18h.01";
const ICON_KEY: &str = "M9 2h6v6H9zM7 8h10v11a3 3 0 0 1-3 3h-4a3 3 0 0 1-3-3zM12 13v4";

fn page_icon(lab: Lab) -> &'static str {
    match lab {
        Lab::Home => ICON_HOME,
        Lab::Pdf => ICON_PDF,
        Lab::Trascrivi => ICON_TR,
        Lab::Video => ICON_WEB,
        Lab::Firma => ICON_FIRMA,
        _ => ICON_CONV,
    }
}

/// Le sei immagini di «Inizio» (disegnate per Cedro, 480×360), nell'ordine delle tessere; nel tema pulito le stesse
/// sei scene su fondo chiaro, ognuna nella tinta del suo tipo di file.
pub fn tile_image(i: usize) -> Option<Image> {
    static IMAGES: OnceLock<Vec<Option<Image>>> = OnceLock::new();
    static CHIARE: OnceLock<Vec<Option<Image>>> = OnceLock::new();
    const DATA_CHIARE: [&[u8]; 6] = [
        include_bytes!("../../../assets/cedro/chiari/immagini.jpg"),
        include_bytes!("../../../assets/cedro/chiari/pdf.jpg"),
        include_bytes!("../../../assets/cedro/chiari/documenti.jpg"),
        include_bytes!("../../../assets/cedro/chiari/audio.jpg"),
        include_bytes!("../../../assets/cedro/chiari/video.jpg"),
        include_bytes!("../../../assets/cedro/chiari/archivi.jpg"),
    ];
    const DATA: [&[u8]; 6] = [
        include_bytes!("../../../assets/cedro/immagini.jpg"),
        include_bytes!("../../../assets/cedro/pdf.jpg"),
        include_bytes!("../../../assets/cedro/documenti.jpg"),
        include_bytes!("../../../assets/cedro/audio.jpg"),
        include_bytes!("../../../assets/cedro/video.jpg"),
        include_bytes!("../../../assets/cedro/archivi.jpg"),
    ];
    let (cache, data) = if pulito() { (&CHIARE, &DATA_CHIARE) } else { (&IMAGES, &DATA) };
    cache.get_or_init(|| super::labs::leggi_tessere(data)).get(i).cloned().flatten()
}

/// «Scheda video attiva · Quadro RTX 4000»: si legge una volta, in un altro thread (su Windows chiedere
/// la scheda video può prendere un attimo); finché non c'è la riga non si mostra.
fn gpu_name() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    static ASKED: std::sync::Once = std::sync::Once::new();
    ASKED.call_once(|| {
        std::thread::spawn(|| {
            let on = crate::read_settings().gpu && crate::accel::hardware().gpu.is_some();
            let name = on.then(|| short_gpu(&crate::sysinfo::info().gpu)).filter(|n| !n.is_empty());
            let _ = NAME.set(name);
            GPU_DONE.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    });
    NAME.get().and_then(|n| n.as_deref())
}

/// Vero quando la scheda video è già stata cercata (anche se non c'è o è spenta).
fn gpu_checked() -> bool {
    gpu_name().is_some() || GPU_DONE.load(std::sync::atomic::Ordering::Relaxed)
}

static GPU_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// La riga di stato in alto a destra: a riposo la scheda video pronta (o «Solo processore»); durante
/// un lavoro cosa lo accelera davvero; mentre arriva un componente (yt-dlp, ffmpeg, modelli) il suo nome,
/// quanto manca e una barretta. Si legge da destra, accanto ai pulsanti della finestra.
/// `idle`: anche a riposo (Cedro 4 Labs a riposo dice «Niente esce da questo PC»). Se ha disegnato, dice dove
/// comincia (il bordo sinistro), così gli altri pulsanti della barra non ci finiscono sotto.
pub(super) fn status_line(f: &mut Frame, app: &App, t: &Tint, idle: bool, cy: f32) -> Option<f32> {
    use crate::componenti::Fase;
    let size = 14.5;
    let right = f.w - 3.0 * 46.0 - 24.0;
    let pick = |dark: Rgb, light: Rgb| if t.light { light } else { dark };
    let (blue, amber, coral) = (pick((0x5C, 0xB8, 0xFF), (0x1F, 0x6F, 0xB8)), pick((0xF2, 0xB8, 0x4B), (0x9A, 0x62, 0x00)), pick((0xFF, 0x8A, 0x80), (0xC0, 0x3C, 0x32)));
    enum Mark {
        Dot { live: bool },
        Down,
        Spin,
    }
    let (mark, c, head, tail, bar): (Mark, Rgb, String, String, Option<f32>) = if let Some(s) = crate::componenti::attuale() {
        f.animating = true;
        let name = &s.nome;
        match s.fase {
            Fase::Scarica { fatti, totale } => {
                let mb = |b: u64| (b as f64 / 1_000_000.0).round() as u64;
                let tail = if totale > 0 { format!(" · {} di {} MB", mb(fatti), mb(totale).max(1)) } else if fatti > 0 { format!(" · {} MB", mb(fatti)) } else { String::new() };
                let bar = (totale > 0).then(|| (fatti as f32 / totale as f32).clamp(0.0, 1.0));
                (Mark::Down, blue, crate::i18n::tr(&format!("Scarico {name}")).into_owned(), tail, bar)
            }
            Fase::Aggiorna => (Mark::Spin, amber, crate::i18n::tr(&format!("Aggiorno {name}")).into_owned(), String::new(), None),
            Fase::Errore => (Mark::Dot { live: false }, coral, crate::i18n::tr(&format!("Non ho scaricato {name}")).into_owned(), crate::i18n::tr(" · riprovo al prossimo lavoro").into_owned(), None),
        }
    } else if let Some(u) = app.spia() {
        f.animating = true;
        if u.gpu {
            (Mark::Dot { live: true }, t.brand, crate::i18n::tr("Accelera la scheda video").into_owned(), format!(" · {}", crate::i18n::lit(&u.detail)), None)
        } else {
            (Mark::Dot { live: true }, t.leaf, crate::i18n::tr("Lavora il processore").into_owned(), format!(" · {}", crate::i18n::lit(&u.detail)), None)
        }
    } else if !idle {
        return None;
    } else if let Some(name) = gpu_name() {
        (Mark::Dot { live: false }, t.leaf, crate::i18n::tr("Scheda video attiva").into_owned(), format!(" · {}", crate::i18n::lit(name)), None)
    } else if gpu_checked() {
        let isa = crate::accel::cpu_isa();
        let tail = if isa.is_empty() { String::new() } else { format!(" · {}", crate::i18n::lit(isa)) };
        (Mark::Dot { live: false }, t.leaf, crate::i18n::tr("Solo processore").into_owned(), tail, None)
    } else {
        // La scheda video si cerca in sottofondo: ridisegna finché non c'è la risposta.
        f.animating = true;
        return None;
    };
    let tail = crate::i18n::tr(&tail).into_owned();
    let hw = f.measure(&head, size, SEMI);
    let tw = f.measure(&tail, size, SANS).min(360.0);
    let bw = if bar.is_some() { 110.0 + 12.0 } else { 0.0 };
    let x = right - hw - tw - bw;
    match mark {
        Mark::Dot { live } => {
            if live {
                let k = (f.ms % 1600) as f32 / 1600.0;
                f.p.disc_a(x - 16.0, cy, 4.5 + 7.0 * k, c, 0.42 * (1.0 - k));
            } else {
                f.p.disc_a(x - 16.0, cy, 8.5, c, 0.22);
            }
            f.p.circle(x - 16.0, cy, 4.5, Some(c), None);
        }
        Mark::Down => f.icon(ic::DOWNLOAD, x - 25.0, cy - 9.0, 18.0, c),
        Mark::Spin => f.icon(ic::REFRESH, x - 25.0, cy - 9.0, 18.0, c),
    }
    f.p.text(&head, x, cy - 16.0, hw + 4.0, 32.0, size, SEMI, c, Align::Left);
    f.p.text(&tail, x + hw, cy - 16.0, tw + 4.0, 32.0, size, SANS, t.muted, Align::Left);
    if let Some(p) = bar {
        let bx = x + hw + tw + 12.0;
        f.p.rrect_a(bx, cy - 2.5, 110.0, 5.0, 2.5, t.ink, 0.14);
        if p > 0.0 {
            f.p.rrect(bx, cy - 2.5, (110.0 * p).max(5.0), 5.0, 2.5, Some(c), None);
        }
    }
    Some(x - 25.0)
}

/// Il nome della scheda senza la marca davanti, che nella barra non serve.
fn short_gpu(name: &str) -> String {
    let mut s = name.trim();
    for p in ["NVIDIA ", "AMD ", "Intel(R) ", "Intel ", "ATI "] {
        if let Some(rest) = s.strip_prefix(p) {
            s = rest;
        }
    }
    if s.contains("sconosciuta") {
        return String::new();
    }
    s.chars().take(40).collect()
}

/// I colori della pagina aperta: quello pieno e quello acceso.
pub(super) fn colors(app: &App) -> (Rgb, Rgb) {
    page_colors(app.lab)
}

/// Disegna con i colori della zona scura del file (campi, elenchi, pagine dei PDF).
fn on_stage<T>(f: &mut Frame, body: impl FnOnce(&mut Frame) -> T) -> T {
    let keep = f.pal;
    f.pal = stage_pal();
    let out = body(f);
    f.pal = keep;
    out
}

pub fn draw(f: &mut Frame, app: &App) {
    frame(f, app);
    let rail = rail_w(f);
    let area = (rail, TOP, f.w - rail - PAD, f.h - TOP - PAD);
    if app.lab == Lab::Home {
        home(f, app, area);
        return;
    }
    let sw = side_w(f, area.2);
    let stage = (area.0, area.1, area.2 - sw - PAD, area.3);
    let side = (area.0 + area.2 - sw, area.1, sw, area.3);
    if !matches!(app.lab, Lab::Firma) {
        side_grip(f, (side.0 - PAD, area.1, PAD, area.3));
    }
    match app.lab {
        Lab::Firma => firma(f, app, area),
        Lab::Trascrivi => {
            transcribe_stage(f, app, stage);
            transcribe_panel(f, app, side);
        }
        Lab::Video => {
            video_stage(f, app, stage);
            video_panel(f, app, side);
        }
        _ => {
            convert_stage(f, app, stage);
            convert_panel(f, app, side);
        }
    }
}

/// La larghezza del pannello di destra: quella scelta trascinando il bordo, tenuta entro i limiti.
fn side_w(f: &Frame, area_w: f32) -> f32 {
    let want = f.ui.side_w.unwrap_or(SIDE);
    want.clamp(SIDE_MIN, (area_w - PAD - STAGE_MIN).max(SIDE_MIN))
}

/// Il bordo del pannello: una maniglia che si trascina per allargarlo o stringerlo (la larghezza resta salvata).
fn side_grip(f: &mut Frame, r: R) {
    let t = f.theme.tint();
    let act = Act::SideGrip;
    let hot = f.hovered(&act) || f.ui.drag.as_ref().is_some_and(|d| d.0 == Act::SideGrip);
    let c = if hot { t.ink } else { mix(t.ink, t.frame, 0.7) };
    f.p.rrect(r.0 + r.2 / 2.0 - 2.0, r.1 + r.3 / 2.0 - 30.0, 4.0, 60.0, 2.0, Some(c), None);
    f.hit_kind((r.0 - 4.0, r.1, r.2 + 8.0, r.3), act, crate::ui::core::HitKind::Slider);
}

// ---------------------------------------------------------------------------------------------
// La cornice

pub(super) fn frame(f: &mut Frame, app: &App) {
    let t = f.theme.tint();
    f.p.clear(t.frame);
    f.p.rrect_vgrad(0.0, 0.0, f.w, (f.h * 0.55).round(), 0.0, t.frame_hi, t.frame);
    f.caption((0.0, 0.0, f.w, TOP));
    f.p.symbol(22.0, 16.0, 28.0);
    f.p.text("Cedro", 58.0, 14.0, 140.0, 32.0, 21.0, BOLD, t.ink, Align::Left);
    f.window_controls(f.w, 0.0, 48.0, t.ink, t.frame_hi);
    let right = status_line(f, app, t, true, 30.0).unwrap_or(f.w - 3.0 * 46.0 - 24.0);
    // Annulla e Ripeti, prima della riga di stato: per quel che si vede (come Ctrl+Z e Ctrl+Y).
    super::undo_arrows(f, app, right - 14.0, 30.0, t.ink, mix(t.frame_hi, t.ink, 0.12));
    let mut y = TOP + 4.0;
    for lab in Lab::CEDRO {
        rail_item(f, app, t, y, lab);
        y += 54.0;
    }
    let small = f.ui.rail_small;
    let (toggle_label, toggle_icon) = rail_toggle(small);
    // «Segnala un problema» sopra le voci di fondo: la piastrella corallo si trova subito.
    crate::ui::segnala::rail_item(f, (12.0, f.h - PAD - 180.0, rail_w(f) - 24.0, 44.0), small, t.ink, t.hover, 15.0);
    let items = [(toggle_label, toggle_icon, Act::RailToggle), ("Guida", ic::HELP, Act::OpenGuide), ("Impostazioni", ic::SETTINGS, Act::OpenSettings)];
    for (k, (label, icon, act)) in items.into_iter().enumerate() {
        let r = (12.0, f.h - PAD - 132.0 + k as f32 * 44.0, rail_w(f) - 24.0, 40.0);
        let h = f.hover_t(&act, true);
        let lit = (k == 2 && f.ui.imp.as_ref().is_some_and(|i| i.open)) || (k == 1 && f.ui.guida.as_ref().is_some_and(|g| g.open));
        if lit && pulito() {
            f.p.shadow(r.0, r.1, r.2, r.3, 10.0, 9.0, 0.26, 3.0);
            f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 10.0, WHITE, mix(t.ink, WHITE, 0.94));
            f.p.rrect_line(r.0, r.1, r.2, r.3, 10.0, mix(t.ink, WHITE, 0.8), 1.0, 1.0, None);
        } else if lit {
            f.p.rrect(r.0, r.1, r.2, r.3, 10.0, Some(mix(t.ink, t.frame, 0.86)), Some((mix(t.ink, t.frame, 0.7), 1.0)));
        } else if h > 0.01 {
            f.p.rrect_a(r.0, r.1, r.2, r.3, 10.0, t.hover, 0.07 * h);
        }
        let c = if h > 0.5 || lit { t.ink } else { t.muted };
        if small {
            f.icon(icon, r.0 + (r.2 - 20.0) / 2.0, r.1 + 10.0, 20.0, c);
            rail_tip(f, r, &act, label);
        } else {
            f.icon(icon, r.0 + 14.0, r.1 + 10.0, 20.0, c);
            f.p.text(label, r.0 + 46.0, r.1, r.2 - 52.0, r.3, 15.0, SANS, c, Align::Left);
        }
        f.focus_ring(r, 10.0, &act);
        f.hit(r, act);
    }
}

/// Il lavoro in corso, in percentuale, sulla pagina che l'ha avviato (la voce della barra lo mostra).
fn running_on(app: &App) -> Option<(Lab, f32)> {
    use crate::ui::model::JobKind;
    let job = app.job.as_ref()?;
    let lab = match job.kind {
        JobKind::Download { .. } => Lab::Video,
        JobKind::Transcribe => Lab::Trascrivi,
        JobKind::Convert if app.activity == Activity::Convert && app.kind() == Kind::Pdf => Lab::Pdf,
        JobKind::Convert => Lab::Converti,
    };
    Some((lab, app.progress().unwrap_or(0.0)))
}

/// Una voce della barra: l'icona su una piastrella sfumata del suo colore; quella scelta si accende.
fn rail_item(f: &mut Frame, app: &App, t: &Tint, y: f32, lab: Lab) {
    let (deep, bright) = page_colors(lab);
    let act = Act::Lab(lab);
    let on = app.lab == lab && !f.ui.imp.as_ref().is_some_and(|i| i.open) && !f.ui.guida.as_ref().is_some_and(|g| g.open);
    let small = f.ui.rail_small;
    let r = (12.0, y, rail_w(f) - 24.0, 50.0);
    if on {
        let k = if t.light { 0.80 } else { 0.68 };
        if pulito() {
            super::labs::voce_scelta(f, r, deep, bright);
        } else {
            f.p.rrect(r.0, r.1, r.2, r.3, 12.0, Some(mix(bright, t.frame, k)), Some((mix(bright, t.frame, 0.45), 1.0)));
        }
    } else {
        let h = f.hover_t(&act, true);
        if h > 0.01 {
            f.p.rrect_a(r.0, r.1, r.2, r.3, 12.0, t.hover, 0.07 * h);
        }
    }
    let ts = 34.0;
    let (tx, ty) = (if small { r.0 + (r.2 - ts) / 2.0 } else { r.0 + 8.0 }, y + 8.0);
    f.p.shadow(tx, ty, ts, ts, 10.0, 5.0, 0.3, 2.0);
    f.p.rrect_vgrad(tx, ty, ts, ts, 10.0, bright, deep);
    f.p.rrect_line(tx, ty, ts, ts, 10.0, WHITE, 1.0, 0.22, None);
    f.icon(page_icon(lab), tx + 7.0, ty + 7.0, 20.0, WHITE);
    if small {
        // Ridotta: solo la piastrella; il lavoro in corso è un puntino, il nome compare passandoci sopra.
        if let Some((_, p)) = running_on(app).filter(|(l, _)| *l == lab) {
            f.p.circle(tx + ts - 2.0, ty + 2.0, 6.0, Some(deep), Some((WHITE, 1.5)));
            rail_tip(f, r, &act, &crate::i18n::lit(&format!("{} {}%", crate::i18n::tr_string(lab.cedro_name()), (p * 100.0).round() as u32)));
            f.animating = true;
        } else {
            rail_tip(f, r, &act, lab.cedro_name());
        }
        f.focus_ring(r, 12.0, &act);
        f.hit(r, act);
        return;
    }
    let c = if on { t.sel } else { t.ink };
    let mut lw = r.2 - 62.0;
    if let Some((busy, p)) = running_on(app).filter(|(l, _)| *l == lab) {
        let _ = busy;
        let label = format!("{}%", (p * 100.0).round() as u32);
        let bw = f.measure(&label, 12.5, BOLD) + 14.0;
        let bx = r.0 + r.2 - 10.0 - bw;
        f.p.rrect(bx, y + 15.0, bw, 20.0, 10.0, Some(deep), None);
        f.p.text(&label, bx + 7.0, y + 15.0, bw, 20.0, 12.5, BOLD, WHITE, Align::Left);
        lw -= bw + 8.0;
        f.animating = true;
    }
    f.p.text(&crate::i18n::tr_string(lab.cedro_name()), r.0 + 54.0, y, lw, r.3, 16.0, if on { BOLD } else { SEMI }, c, Align::Left);
    f.focus_ring(r, 12.0, &act);
    f.hit(r, act);
}

// ---------------------------------------------------------------------------------------------
// Inizio

/// Le tessere di «Inizio»: tipo di file, nome, formati, che cosa ci si fa.
const TILES: [(Kind, &str, &str, &str); 6] = [
    (Kind::Image, "Immagini", "PNG, JPEG, WebP, AVIF, TIFF e altri", "Cambia formato, comprimi, leggi il testo"),
    (Kind::Pdf, "PDF", "In Word, Excel, immagini, testo", "Unisci, dividi, pagine, comprimi, OCR"),
    (Kind::Doc, "Documenti e testi", "Word, ODT, RTF, TXT, CSV, JSON", "In PDF, anche PDF/A per l'archivio"),
    (Kind::Audio, "Audio", "MP3, WAV, FLAC, Opus, AIFF", "Converti oppure trascrivi in Word"),
    (Kind::Video, "Video", "MP4, WebM, MOV, MKV, AVI", "Rimpicciolisci, togli l'audio, solo l'audio"),
    (Kind::Archive, "Archivi ZIP", "Converte i file dentro e rifà lo ZIP", "Foto, audio e documenti in un colpo"),
];

fn home(f: &mut Frame, app: &App, area: R) {
    let t = f.theme.tint();
    let x = area.0 + 12.0;
    let w = area.2 - 24.0;
    f.p.text("Trascina qui un file", x, area.1 + 6.0, w, 46.0, 34.0, BOLD, t.ink, Align::Left);
    let sub = "Cedro apre l'attività giusta con il file già dentro. Oppure scegli il tipo, o parti dalle voci a sinistra.";
    f.p.text(sub, x, area.1 + 54.0, w, 26.0, 16.5, SANS, t.muted, Align::Left);
    let gap = 18.0;
    let top = area.1 + 100.0;
    let bottom_h = 64.0;
    let tw = ((w - 2.0 * gap) / 3.0).floor();
    let th = ((area.3 - 100.0 - gap - bottom_h - 24.0) / 2.0).clamp(170.0, 330.0).floor();
    for (i, (kind, name, formats, does)) in TILES.into_iter().enumerate() {
        let deep = kind_color(kind);
        let bright = kind_bright(kind);
        let act = Act::LabGo(Lab::Home, kind_key(kind));
        let h = f.hover_t(&act, true);
        let tx = x + (i % 3) as f32 * (tw + gap);
        let ty = top + (i / 3) as f32 * (th + gap) - 4.0 * h;
        f.p.shadow(tx, ty + 10.0, tw, th - 10.0, 16.0, 14.0 + 6.0 * h, 0.35 + 0.1 * h, 10.0);
        if pulito() {
            super::labs::tessera_chiara(f, (tx, ty, tw, th), tile_image(i).as_ref(), WHITE, bright, 96.0, h);
        } else {
            f.p.rrect(tx, ty, tw, th, 16.0, Some((12, 10, 16)), None);
            if let Some(img) = tile_image(i) {
                f.p.image(&img, tx, ty, tw, th, 16.0, Fit::Cover);
            }
            // La didascalia sfuma nel colore del tipo di file: un velo sempre più pieno, poi il fondo arrotondato.
            let c = mix(deep, (0, 0, 0), 0.08);
            let (g0, g1) = (ty + th * 0.36, ty + th - 16.0);
            f.p.velo(tx, g0, tw, g1 - g0, c, 1.4, 0.96);
            f.p.push_clip(tx, ty + th - 16.0, tw, 16.0);
            f.p.rrect_a(tx, ty + th - 48.0, tw, 48.0, 16.0, c, 0.96);
            f.p.pop_clip();
            f.p.rrect_line(tx, ty, tw, th, 16.0, mix(bright, WHITE, 0.4), 1.0, 0.18 + 0.2 * h, None);
        }
        f.p.text(name, tx + 18.0, ty + th - 84.0, tw - 36.0, 30.0, 23.0, BOLD, se(WHITE, mix(deep, (0, 0, 0), 0.12)), Align::Left);
        f.p.text(formats, tx + 18.0, ty + th - 54.0, tw - 36.0, 20.0, 14.0, SEMI, se(WHITE, t.ink), Align::Left);
        f.p.text(does, tx + 18.0, ty + th - 33.0, tw - 36.0, 20.0, 14.0, SANS, se(mix(WHITE, mix(deep, (0, 0, 0), 0.08), 0.18), t.muted), Align::Left);
        f.focus_ring((tx, ty, tw, th), 16.0, &act);
        f.hit((tx, ty, tw, th), act);
    }
    // Sotto: il link da scaricare e la firma, le due cose che non partono da un file da convertire.
    let by = top + 2.0 * th + gap + 22.0;
    let lw = ((w - gap) * 0.6).floor();
    let box_bg = |f: &mut Frame, r: R, hot: f32| {
        if pulito() {
            f.p.shadow(r.0, r.1, r.2, r.3, 14.0, 10.0 + 4.0 * hot, 0.22, 4.0);
            f.p.rrect(r.0, r.1, r.2, r.3, 14.0, Some(WHITE), None);
        } else {
            f.p.rrect_a(r.0, r.1, r.2, r.3, 14.0, (128, 128, 128), 0.12 + 0.08 * hot);
        }
        f.p.rrect_line(r.0, r.1, r.2, r.3, 14.0, t.line, 1.0, 1.0, None);
    };
    let lr = (x, by, lw, bottom_h);
    box_bg(f, lr, 0.0);
    let (vdeep, vbright) = page_colors(Lab::Video);
    f.p.rrect_vgrad(lr.0 + 12.0, lr.1 + 15.0, 34.0, 34.0, 10.0, vbright, vdeep);
    f.icon(ic::LINK, lr.0 + 19.0, lr.1 + 22.0, 20.0, WHITE);
    let go_w = f.measure("Scarica", 15.0, BOLD) + 30.0;
    let field = (lr.0 + 58.0, lr.1 + 11.0, lr.2 - 58.0 - go_w - 22.0, 42.0);
    let typed = app.youtube.typed.clone();
    if t.light {
        f.field(field, Field::Link(false), &typed, "Incolla un link di YouTube o di un altro sito", 15.5, false);
    } else {
        on_stage(f, |f| f.field(field, Field::Link(false), &typed, "Incolla un link di YouTube o di un altro sito", 15.5, false));
    }
    let go = (lr.0 + lr.2 - 12.0 - go_w, lr.1 + 11.0, go_w, 42.0);
    small_go(f, go, "Scarica", vdeep, Act::LabGo(Lab::Video, "link"), !typed.trim().is_empty());
    let fr = (x + lw + gap, by, w - lw - gap, bottom_h);
    let act = Act::Lab(Lab::Firma);
    let hot = f.hover_t(&act, true);
    box_bg(f, fr, hot);
    let (fdeep, fbright) = page_colors(Lab::Firma);
    f.p.rrect_vgrad(fr.0 + 12.0, fr.1 + 15.0, 34.0, 34.0, 10.0, fbright, fdeep);
    f.icon(ICON_FIRMA, fr.0 + 19.0, fr.1 + 22.0, 20.0, WHITE);
    f.p.text("Firma o verifica un documento", fr.0 + 58.0, fr.1 + 10.0, fr.2 - 70.0, 24.0, 16.0, SEMI, t.ink, Align::Left);
    f.p.text("PDF firmati, .p7m, chiavetta o smart card", fr.0 + 58.0, fr.1 + 33.0, fr.2 - 70.0, 20.0, 13.5, SANS, t.muted, Align::Left);
    f.focus_ring(fr, 14.0, &act);
    f.hit(fr, act);
}

fn kind_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Image => "img",
        Kind::Pdf => "pdf",
        Kind::Doc => "doc",
        Kind::Audio => "aud",
        Kind::Video => "vid",
        _ => "zip",
    }
}

/// Un pulsante pieno piccolo, del colore `c` (Scarica, Aggiungi).
fn small_go(f: &mut Frame, r: R, label: &str, c: Rgb, act: Act, enabled: bool) {
    if enabled {
        let h = f.hover_t(&act, true);
        f.p.shadow(r.0, r.1, r.2, r.3, 10.0, 6.0, 0.25, 3.0);
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 10.0, cima(c, 0.18 + 0.08 * h), c);
        f.focus_ring(r, 10.0, &act);
        f.hit(r, act);
    } else if pulito() {
        let ink = spento(f, r, 10.0, c);
        f.text_c(label, r, 15.0, BOLD, ink);
        return;
    } else {
        f.p.rrect_a(r.0, r.1, r.2, r.3, 10.0, c, 0.45);
    }
    f.text_c(label, r, 15.0, BOLD, WHITE);
}

/// Un pulsante pieno che ancora non si può premere, nel tema pulito: la tinta leggera e la scritta che si legge
/// (non bianco su sbiadito). Restituisce il colore della scritta.
pub(super) fn spento(f: &mut Frame, r: R, rad: f32, c: Rgb) -> Rgb {
    f.p.rrect(r.0, r.1, r.2, r.3, rad, Some(mix(c, WHITE, 0.86)), Some((mix(c, WHITE, 0.72), 1.0)));
    mix(c, WHITE, 0.24)
}

// ---------------------------------------------------------------------------------------------
// La zona del file

/// Il fondo della zona del file: l'alone dell'immagine scelta, o un bagliore del colore della pagina.
fn stage_bg(f: &mut Frame, app: &App, r: R, halo_of: Option<usize>) {
    let t = f.theme.tint();
    if pulito() {
        // Sul chiaro un alone colorato sembra una macchia: il fondo è perla neutro, e i colori sono solo quelli del file.
        f.p.shadow(r.0, r.1, r.2, r.3, 14.0, 14.0, 0.3, 5.0);
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 14.0, perla().0, perla().1);
        f.p.rrect_line(r.0, r.1, r.2, r.3, 14.0, WHITE, 1.5, 0.85, None);
        return;
    }
    f.p.rrect(r.0, r.1, r.2, r.3, 14.0, Some(t.stage), None);
    if let Some(img) = halo_of.and_then(|i| super::labs::halo(app, i)) {
        f.p.image(&img, r.0, r.1, r.2, r.3, 14.0, Fit::Cover);
        // Una pagina bianca abbaglierebbe: più il file è chiaro, più l'alone si spegne.
        f.p.rrect_a(r.0, r.1, r.2, r.3, 14.0, t.stage, 0.36 + 0.5 * img.luma().powf(1.5));
        return;
    }
    let (_, bright) = colors(app);
    let (cx, cy) = (r.0 + r.2 * 0.5, r.1 + r.3 * 0.4);
    let big = r.3.min(r.2) * 0.62;
    f.p.push_clip(r.0, r.1, r.2, r.3);
    f.p.glow(cx, cy, big, bright, 0.3);
    f.p.pop_clip();
}

/// Quanto è largo un pulsante della barra (senza scritta resta l'icona).
fn bar_button_w(f: &Frame, label: &str, primary: bool) -> f32 {
    12.0 + 20.0 + if label.is_empty() { 0.0 } else { 8.0 + f.measure(label, 14.5, if primary { BOLD } else { SEMI }) } + 13.0
}

/// Un pulsante della barra sulla zona scura: vetro chiaro, oppure pieno del colore della pagina.
fn bar_button(f: &mut Frame, x: f32, y: f32, label: &str, icon: &str, act: Act, primary: Option<Rgb>, enabled: bool) -> f32 {
    let w = bar_button_w(f, label, primary.is_some());
    let r = (x, y, w, 38.0);
    let h = if enabled { f.hover_t(&act, true) } else { 0.0 };
    match primary {
        Some(c) if enabled => {
            f.p.shadow(r.0, r.1, r.2, r.3, 10.0, 6.0, 0.3, 3.0);
            f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 10.0, cima(c, 0.2 + 0.08 * h), c);
        }
        _ => vetro(f, r, 10.0, 0.1 + 0.08 * h, h),
    }
    let c = if enabled && (primary.is_some() || !pulito()) { WHITE } else if enabled { stage_ink() } else { se(mix(WHITE, (0, 0, 0), 0.55), mix(stage_muted(), WHITE, 0.45)) };
    f.icon(icon, x + 12.0, y + 9.0, 20.0, c);
    if !label.is_empty() {
        f.p.text(label, x + 40.0, y, w - 44.0, 38.0, 14.5, if primary.is_some() { BOLD } else { SEMI }, c, Align::Left);
    }
    if enabled {
        f.focus_ring(r, 10.0, &act);
        f.hit(r, act);
    }
    w
}

/// Il vetro di un pulsante sulla zona del file: un velo chiaro sullo scuro, una pillola bianca con la sua ombra nel tema pulito.
pub(super) fn vetro(f: &mut Frame, r: R, rad: f32, a: f32, h: f32) {
    if pulito() {
        f.p.shadow(r.0, r.1, r.2, r.3, rad, 7.0 + 3.0 * h, 0.26 + 0.1 * h, 2.5);
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, rad, WHITE, mix(WHITE, velo(), 0.03));
        f.p.rrect_line(r.0, r.1, r.2, r.3, rad, velo(), 1.0, 0.09 + 0.08 * h, None);
    } else {
        f.p.rrect_a(r.0, r.1, r.2, r.3, rad, WHITE, a);
    }
}

/// La voce scelta dentro un binario: bianca piena, con un filo d'ombra nel tema pulito.
pub(super) fn scelta(f: &mut Frame, b: R, rad: f32, c: Rgb) {
    if pulito() {
        f.p.rrect_vgrad(b.0, b.1, b.2, b.3, rad, mix(c, WHITE, 0.72), mix(c, WHITE, 0.82));
        f.p.rrect_line(b.0, b.1, b.2, b.3, rad, mix(c, WHITE, 0.35), 1.0, 0.9, None);
    } else {
        f.p.rrect_a(b.0, b.1, b.2, b.3, rad, WHITE, 0.92);
    }
}

/// Aggiungi file, Cartella, Rimuovi, a sinistra nella barra. `right` è dove cominciano i comandi di destra: se non ci
/// si arriva con le scritte, «Rimuovi» e poi «Cartella» restano con la sola icona, e per ultimo «Aggiungi file».
fn toolbar(f: &mut Frame, app: &App, r: R, list: bool, right: f32) {
    let (deep, _) = colors(app);
    let y = r.1 + 12.0;
    let mut x = r.0 + 14.0;
    let mut labels = ["Aggiungi file", "Cartella", "Rimuovi"];
    for k in [2, 1, 0] {
        let end = x + labels.iter().enumerate().map(|(i, l)| bar_button_w(f, l, i == 0) + 6.0).sum::<f32>();
        if end <= right {
            break;
        }
        labels[k] = "";
    }
    x += bar_button(f, x, y, labels[0], ic::ADD, Act::AddFiles, Some(deep), true) + 6.0;
    x += bar_button(f, x, y, labels[1], ic::FOLDER, Act::AddFolder, None, true) + 6.0;
    let vis = app.visible();
    let sel = app.selected.filter(|i| vis.contains(i)).or(vis.first().copied());
    let remove = if list { Some(Act::RemoveChecked) } else { sel.filter(|&i| app.files[i].state == FileState::Waiting).map(Act::Remove) };
    let enabled = remove.is_some() && !app.busy() && !vis.is_empty();
    bar_button(f, x, y, labels[2], ic::TRASH, remove.unwrap_or(Act::Nothing), None, enabled);
}

const SWITCH_W: f32 = 82.0;

/// File grande | Elenco, a destra nella barra.
fn view_switch(f: &mut Frame, right: f32, y: f32) {
    let list = f.ui.is_open(Fold::ListView);
    let r = (right - SWITCH_W, y, SWITCH_W, 38.0);
    vetro(f, r, 10.0, 0.1, 0.0);
    for (k, (icon, on)) in [(ICON_BIG, !list), (ICON_LIST, list)].into_iter().enumerate() {
        let b = (r.0 + 3.0 + k as f32 * 38.0, r.1 + 3.0, 38.0, 32.0);
        if on {
            scelta(f, b, 8.0, f.pal.primary);
        } else {
            let act = Act::Fold(Fold::ListView);
            let h = f.hover_t(&act, true);
            if h > 0.01 {
                f.p.rrect_a(b.0, b.1, b.2, b.3, 8.0, velo(), va(0.12 * h));
            }
            f.hit(b, act);
        }
        f.icon(icon, b.0 + 10.0, b.1 + 7.0, 18.0, if on { se((0x20, 0x17, 0x29), stage_ink()) } else { se((0xCF, 0xC5, 0xDD), stage_muted()) });
    }
}

/// Niente file: la zona dove lasciarli.
fn empty(f: &mut Frame, app: &App, r: R) {
    let (_, bright) = colors(app);
    let h = f.hover_t(&Act::AddFiles, true);
    if pulito() {
        // Un foglio chiaro con appena il colore della pagina: il riquadro vuoto invita, non è una lastra grigia.
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 14.0, mix(bright, WHITE, 0.97 - 0.04 * h), mix(bright, WHITE, 0.9 - 0.04 * h));
    } else {
        f.p.rrect_a(r.0, r.1, r.2, r.3, 14.0, velo(), va(0.03 + 0.03 * h));
    }
    f.p.rrect_line(r.0, r.1, r.2, r.3, 14.0, se(mix(bright, WHITE, 0.3), bright), 2.0, if pulito() { 0.75 } else { 0.55 }, Some((9.0, 6.0)));
    let cy = r.1 + r.3 / 2.0;
    f.p.disc_a(r.0 + r.2 / 2.0, cy - 64.0, 46.0, bright, 0.22);
    f.p.circle(r.0 + r.2 / 2.0, cy - 64.0, 36.0, Some(bright), None);
    f.icon(ic::DOWNLOAD, r.0 + r.2 / 2.0 - 20.0, cy - 84.0, 40.0, WHITE);
    f.p.text("Trascina qui i file oppure fai clic", r.0, cy, r.2, 32.0, 23.0, SEMI, stage_ink(), Align::Center);
    let accepts = match app.lab {
        Lab::Trascrivi => "Audio e video: MP3, WAV, M4A, OGG, FLAC, MP4, MKV, MOV…".to_string(),
        Lab::Pdf => "PDF: da convertire, unire, dividere, sistemare o comprimere".to_string(),
        _ => {
            let cat = &conversioni::CATEGORIES[app.category];
            format!("{} · {}", cat.hint, cat.accepts)
        }
    };
    let lines = f.p.wrap_lines(&accepts, 16.0, SANS, r.2 - 80.0, 3);
    for (k, line) in lines.iter().enumerate() {
        f.p.text(line, r.0 + 40.0, cy + 40.0 + k as f32 * 23.0, r.2 - 80.0, 23.0, 16.0, SANS, stage_muted(), Align::Center);
    }
    f.focus_ring(r, 14.0, &Act::AddFiles);
    f.hit(r, Act::AddFiles);
}

/// La striscia in fondo: le etichette dei tipi in coda (con quanti sono), le miniature, «Aggiungi», il conteggio.
fn strip(f: &mut Frame, app: &App, r: R, vis: &[usize], sel: Option<usize>, kinds: bool, count: &str) {
    let (_, bright) = colors(app);
    let (tw, th, gap) = (86.0, 58.0, 9.0);
    let y = r.1 + (r.3 - th) / 2.0;
    let mut x = r.0 + 16.0;
    if kinds {
        for (ci, cat) in conversioni::CATEGORIES.iter().enumerate() {
            if cat.kind == Kind::Pdf {
                continue;
            }
            let n = app.files.iter().filter(|x| !x.voice_only && x.kind == cat.kind).count();
            if n == 0 && ci != app.category {
                continue;
            }
            let on = ci == app.category;
            let num = n.to_string();
            let nw = f.measure(&num, 14.0, BOLD);
            let lw = f.measure(cat.name, 14.0, BOLD);
            let w = 9.0 + 10.0 + 7.0 + lw + 6.0 + nw + 11.0;
            let b = (x, y + (th - 34.0) / 2.0, w, 34.0);
            let act = Act::Category(ci);
            let h = f.hover_t(&act, !on);
            if on {
                if pulito() {
                    scelta(f, b, 17.0, kind_bright(cat.kind));
                } else {
                    f.p.rrect(b.0, b.1, b.2, b.3, 17.0, Some(WHITE), None);
                }
            } else {
                vetro(f, b, 17.0, 0.08 + 0.08 * h, h);
            }
            f.p.circle(b.0 + 14.0, b.1 + 17.0, 5.0, Some(if on { kind_color(cat.kind) } else { kind_bright(cat.kind) }), None);
            let tc = if on { se((0x20, 0x17, 0x29), stage_ink()) } else { se((0xE9, 0xE2, 0xF2), stage_ink()) };
            f.p.text(cat.name, b.0 + 26.0, b.1, lw + 4.0, b.3, 14.0, BOLD, tc, Align::Left);
            f.p.text(&num, b.0 + 26.0 + lw + 6.0, b.1, nw + 4.0, b.3, 14.0, BOLD, mix(tc, if on || pulito() { WHITE } else { (0, 0, 0) }, 0.3), Align::Left);
            f.focus_ring(b, 17.0, &act);
            f.hit(b, act);
            x += w + 5.0;
        }
        x += 6.0;
    }
    let cw = f.measure(count, 13.5, SEMI);
    let add_w = f.measure("+ Aggiungi", 14.0, SEMI) + 28.0;
    let room = r.0 + r.2 - 16.0 - cw - 14.0 - add_w - gap - x;
    let fit = ((room / (tw + gap)).floor().max(0.0) as usize).min(vis.len());
    let pos = sel.and_then(|s| vis.iter().position(|&v| v == s)).unwrap_or(0);
    let start = if fit > 0 && vis.len() > fit { (pos + 1).saturating_sub(fit).min(vis.len() - fit) } else { 0 };
    for &i in vis.iter().skip(start).take(fit) {
        let file = &app.files[i];
        let on = Some(i) == sel;
        let act = Act::Select(i);
        let h = f.hover_t(&act, !on);
        let ty = y - if on { 2.0 } else { 0.0 };
        f.thumb(app, i, (x, ty, tw, th), 9.0);
        if on {
            f.p.rrect_line(x - 3.0, ty - 3.0, tw + 6.0, th + 6.0, 12.0, bright, 2.5, 1.0, None);
        } else if pulito() {
            // Sul chiaro il velo la farebbe sparire: si vede intera, con un filo intorno.
            f.p.rrect_a(x, ty, tw, th, 9.0, perla().0, 0.12 * (1.0 - h));
            f.p.rrect_line(x, ty, tw, th, 9.0, velo(), 1.0, 0.22 + 0.2 * h, None);
        } else {
            f.p.rrect_a(x, ty, tw, th, 9.0, (9, 7, 12), 0.4 * (1.0 - h));
        }
        f.hit((x, ty, tw, th), act);
        match file.state {
            FileState::Waiting => {}
            FileState::Running => {
                if let Some(p) = file.percent {
                    f.p.rrect(x, ty + th - 5.0, tw * p.clamp(0.0, 1.0), 5.0, 2.0, Some(bright), None);
                }
            }
            _ => {
                f.state_icon(file.state, x + tw - 13.0, ty + 13.0, 9.0);
                if let Some(out) = &file.output {
                    f.hit((x + tw - 26.0, ty, 26.0, 26.0), Act::OpenPath(out.clone()));
                }
            }
        }
        x += tw + gap;
    }
    let add = (x, y, add_w, th);
    let act = Act::AddFiles;
    let h = f.hover_t(&act, true);
    f.p.rrect_a(add.0, add.1, add.2, add.3, 9.0, velo(), va(0.05 + 0.07 * h));
    f.p.rrect_line(add.0, add.1, add.2, add.3, 9.0, velo(), 1.5, 0.3, Some((6.0, 5.0)));
    f.text_c("+ Aggiungi", add, 14.0, SEMI, se((0xE9, 0xE2, 0xF2), stage_ink()));
    f.hit(add, act);
    f.p.text(count, r.0 + r.2 - 16.0 - cw - 4.0, y, cw + 4.0, th, 13.5, SEMI, se(mix(WHITE, (0, 0, 0), 0.25), stage_muted()), Align::Right);
}

/// Il file scelto (o il primo della coda).
fn selected(app: &App) -> Option<usize> {
    let vis = app.visible();
    app.selected.filter(|i| vis.contains(i)).or(vis.first().copied())
}

fn count_line(app: &App, vis: &[usize]) -> String {
    if app.lab == Lab::Pdf {
        let pages: usize = vis.iter().filter_map(|&i| app.page_count(i)).sum();
        let n = vis.len();
        let head = if n == 1 { "1 PDF".to_string() } else { format!("{n} PDF") };
        return match pages {
            0 => head,
            1 => format!("{head} · 1 pagina"),
            _ => format!("{head} · {pages} pagine"),
        };
    }
    if vis.len() == 1 {
        "1 file".into()
    } else {
        format!("{} file", vis.len())
    }
}

// ---------------------------------------------------------------------------------------------
// Converti e PDF

fn convert_stage(f: &mut Frame, app: &App, r: R) {
    let vis = app.visible();
    let sel = selected(app);
    let list = f.ui.is_open(Fold::ListView);
    let pdf = app.lab == Lab::Pdf;
    let mode = if pdf { app.pdf_mode() } else { PdfMode::Convert };
    let halo = sel.filter(|&i| !list && app.files[i].kind == Kind::Image);
    stage_bg(f, app, r, halo);
    let right = r.0 + r.2 - 14.0;
    let tools_w = match (pdf, mode, sel) {
        (true, PdfMode::Pages, Some(i)) => super::pagine::pages_tools_w(f, app, i, 38.0, 14.5),
        (_, PdfMode::Convert | PdfMode::Compress, _) => SWITCH_W,
        _ => 0.0,
    };
    toolbar(f, app, r, list, right - tools_w);
    match (pdf, mode, sel) {
        (true, PdfMode::Pages, Some(i)) => {
            on_stage(f, |f| super::pagine::pages_tools(f, app, i, right, r.1 + 12.0, 38.0, 14.5));
        }
        (_, PdfMode::Convert | PdfMode::Compress, _) => view_switch(f, right, r.1 + 12.0),
        _ => {}
    }
    let c = (r.0 + 16.0, r.1 + BAR, r.2 - 32.0, r.3 - BAR - STRIP);
    match sel {
        None => empty(f, app, c),
        Some(_) if list && matches!(mode, PdfMode::Convert | PdfMode::Compress) => file_list(f, app, c, &vis),
        Some(i) => match mode {
            PdfMode::Merge => on_stage(f, |f| {
                super::scrolled(f, c, Scroll::Queue, |f| super::pagine::merged_strip(f, app, c.0 + 8.0, c.1 + 6.0, c.2 - 16.0, 112.0) + 16.0);
            }),
            PdfMode::Split => on_stage(f, |f| {
                let i = super::pagine::split_file(app).unwrap_or(i);
                super::scrolled(f, c, Scroll::Queue, |f| super::pagine::split_strip(f, app, i, c.0 + 8.0, c.1 + 6.0, c.2 - 16.0, 118.0) + 16.0);
            }),
            PdfMode::Pages => on_stage(f, |f| {
                let i = super::pagine::split_file(app).unwrap_or(i);
                // Quale PDF è sul banco (se ce n'è più d'uno si cambia da qui) e quante pagine sono scelte.
                let sw = 320.0f32.min(c.2 * 0.5);
                f.select((c.0, c.1, sw, 38.0), &app.files[i].name(), None, 14.5, Act::PagesFileMenu);
                super::pagine::pages_count(f, app, i, c.0 + sw + 14.0, c.1, c.2 - sw - 18.0, 38.0, 14.5);
                let body = (c.0, c.1 + 48.0, c.2, c.3 - 48.0);
                let stamped = !conversioni::options_from(&app.values).pdf_edit.stamp.is_empty();
                super::scrolled(f, body, Scroll::Queue, |f| {
                    if stamped {
                        super::pagine::stamp_view(f, app, i, body.0 + 8.0, body.1 + 6.0, body.2 - 16.0, (body.3 - 150.0).clamp(220.0, 410.0), 64.0) + 24.0
                    } else {
                        let pw = 128.0;
                        let per_row = (((body.2 - 16.0 + 38.0) / (pw + 38.0)) as usize).max(1);
                        let used = per_row as f32 * (pw + 38.0) - 38.0;
                        super::pagine::board(f, app, i, body.0 + ((body.2 - used) / 2.0).round(), body.1 + 8.0, used, pw) + 40.0
                    }
                });
            }),
            _ => {
                let cap = app.files[i].kind == Kind::Image;
                let v = (c.0, c.1, c.2, c.3 - if cap { 34.0 } else { 0.0 });
                super::labs::viewer(f, app, i, v);
                if cap {
                    who(f, app, i, (c.0, c.1 + c.3 - 30.0, c.2, 26.0));
                }
            }
        },
    }
    let kinds = !pdf;
    strip(f, app, (r.0, r.1 + r.3 - STRIP, r.2, STRIP), &vis, sel, kinds, &count_line(app, &vis));
}

/// Sotto l'immagine: nome e misure.
fn who(f: &mut Frame, app: &App, i: usize, r: R) {
    let name = app.files[i].name();
    let (size, extra) = super::file_meta(app, i);
    let meta = [extra, size].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    let nw = f.measure(&name, 14.0, SEMI).min(r.2 * 0.6);
    let mw = f.measure(&meta, 14.0, SANS);
    let x = r.0 + (r.2 - nw - 10.0 - mw) / 2.0;
    f.p.text(&name, x, r.1, nw + 2.0, r.3, 14.0, SEMI, stage_ink(), Align::Left);
    f.p.text(&meta, x + nw + 10.0, r.1, mw + 4.0, r.3, 14.0, SANS, stage_muted(), Align::Left);
}

/// L'elenco della coda: spunta, miniatura, nome con lo stato, dimensione, misure, togli.
fn file_list(f: &mut Frame, app: &App, r: R, vis: &[usize]) {
    let (_, bright) = colors(app);
    f.p.rrect_a(r.0, r.1, r.2, r.3, 12.0, se((12, 9, 16), WHITE), if pulito() { 0.94 } else { 0.72 });
    f.p.rrect_line(r.0, r.1, r.2, r.3, 12.0, velo(), 1.0, 0.1, None);
    let head = (r.0, r.1, r.2, 40.0);
    f.p.rrect(head.0, head.1, head.2, head.3, 12.0, Some(se((0x17, 0x12, 0x1E), (0xEF, 0xF3, 0xF9))), None);
    let all = vis.iter().all(|&i| app.files[i].checked);
    on_stage(f, |f| f.checkbox(r.0 + 14.0, r.1 + 10.0, 20.0, all, Some(Act::CheckAll)));
    let extra_head = match app.kind() {
        Kind::Audio | Kind::Video => "Durata",
        Kind::Image => "Risoluzione",
        _ => "Pagine",
    };
    let col_x = r.0 + r.2 - 52.0 - 120.0 - 110.0;
    let name_x = r.0 + 54.0 + 84.0;
    for (label, x) in [("Nome file", name_x), ("Dimensione", col_x), (extra_head, col_x + 110.0)] {
        f.p.text(label, x, head.1, 140.0, head.3, 13.0, BOLD, stage_muted(), Align::Left);
    }
    let body = (r.0 + 1.0, r.1 + 40.0, r.2 - 2.0, r.3 - 41.0);
    let rows = vis.to_vec();
    let rh = 66.0;
    on_stage(f, |f| {
        super::scrolled(f, body, Scroll::Queue, |f| {
            for (n, &i) in rows.iter().enumerate() {
                let y = body.1 + n as f32 * rh;
                if !f.p.shows_y(y, rh) {
                    continue;
                }
                let file = &app.files[i];
                f.p.fill_a(r.0, y, r.2, 1.0, velo(), va(0.08));
                if app.selected == Some(i) {
                    f.p.fill_a(r.0 + 1.0, y + 1.0, r.2 - 2.0, rh - 1.0, bright, 0.16);
                }
                f.hit((r.0, y, r.2, rh), Act::Select(i));
                f.checkbox(r.0 + 14.0, y + (rh - 20.0) / 2.0, 20.0, file.checked, Some(Act::Check(i)));
                f.thumb(app, i, (r.0 + 54.0, y + 9.0, 74.0, 48.0), 6.0);
                super::file_name(f, app, i, name_x, y + 10.0, col_x - name_x - 16.0, 24.0, 15.0, BOLD, stage_ink());
                let (sub, c) = match file.state {
                    FileState::Done => (file.message.clone(), se((0x5B, 0xE0, 0xA3), (0x14, 0x84, 0x5B))),
                    FileState::Failed => (file.message.clone(), se((0xFF, 0x8A, 0x8F), (0xB3, 0x26, 0x1E))),
                    FileState::Waiting => ("In attesa".to_string(), stage_muted()),
                    _ => (file.message.clone(), stage_muted()),
                };
                f.p.text(&sub, name_x, y + 34.0, col_x - name_x - 16.0, 22.0, 13.0, SANS, c, Align::Left);
                let (size, extra) = super::file_meta(app, i);
                f.p.text(&size, col_x, y, 104.0, rh, 14.0, SANS, stage_ink(), Align::Left);
                f.p.text(&extra, col_x + 110.0, y, 118.0, rh, 14.0, SANS, stage_ink(), Align::Left);
                let cx = r.0 + r.2 - 32.0;
                if file.state == FileState::Waiting {
                    let act = Act::Remove(i);
                    if f.hovered(&act) {
                        f.p.disc_a(cx, y + rh / 2.0, 16.0, velo(), va(0.12));
                    }
                    f.icon(ic::CLOSE, cx - 9.0, y + rh / 2.0 - 9.0, 18.0, stage_muted());
                    f.hit((cx - 16.0, y + rh / 2.0 - 16.0, 32.0, 32.0), act);
                } else {
                    f.state_icon(file.state, cx, y + rh / 2.0, 10.0);
                    if let Some(out) = &file.output {
                        f.hit((cx - 16.0, y + rh / 2.0 - 16.0, 32.0, 32.0), Act::OpenPath(out.clone()));
                    }
                }
            }
            rows.len() as f32 * rh + 1.0
        });
    });
}

/// In cima al pannello: il file scelto (o cosa c'è in coda) e Semplice | Completa. Restituisce la y sotto.
fn panel_head(f: &mut Frame, app: &App, r: R, title: Option<(String, String)>) -> f32 {
    let pal = f.pal;
    let (x, w) = (r.0 + 20.0, r.2 - 40.0);
    let mut y = r.1 + 16.0;
    match title {
        Some((name, meta)) => {
            f.text(&name, x, y, w, 26.0, 17.0, BOLD, pal.text);
            y += 26.0;
            y += f.para(&meta, x, y, w, 14.0, SANS, pal.muted, 1.35, 2) + 10.0;
        }
        None => y += super::labs::file_head(f, app, x, y, w) + 2.0,
    }
    super::labs::mode_switch(f, (x, y, w, 40.0));
    y += 40.0 + 12.0;
    f.hline(r.0 + 1.0, y, r.2 - 2.0);
    y + 14.0
}

/// Il pannello chiaro: fondo, e la riga sopra il piede.
fn panel_bg(f: &mut Frame, r: R) {
    let pal = f.pal;
    if pulito() {
        f.p.shadow(r.0, r.1, r.2, r.3, 14.0, 14.0, 0.3, 5.0);
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 14.0, pannello().0, pannello().1);
        f.p.rrect_line(r.0, r.1, r.2, r.3, 14.0, WHITE, 1.5, 0.85, None);
        return;
    }
    f.p.rrect(r.0, r.1, r.2, r.3, 14.0, Some(pal.surface), None);
}

/// Le etichette scritte piccole in grassetto sopra ogni gruppo («Formato», «Qualità»…).
fn label(f: &mut Frame, text: &str, x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    f.text(text, x, y, w, 22.0, 14.0, BOLD, pal.muted);
    26.0
}

/// Una fila di chip che va a capo: ogni chip ha il pallino del suo colore. Restituisce l'altezza.
fn chips(f: &mut Frame, x: f32, y: f32, w: f32, items: &[(String, Rgb, bool, Act)]) -> f32 {
    let pal = f.pal;
    let (h, gap) = (36.0, 7.0);
    let (mut cx, mut cy) = (x, y);
    for (label, c, on, act) in items {
        let lw = f.measure(label, 14.5, SEMI);
        let cw = 12.0 + 10.0 + 7.0 + lw + 13.0;
        if cx + cw > x + w && cx > x {
            cx = x;
            cy += h + gap;
        }
        let b = (cx, cy, cw, h);
        let hot = f.hover_t(act, !*on);
        if *on {
            f.p.rrect(b.0, b.1, b.2, b.3, 18.0, Some(mix(*c, pal.surface, 0.88)), Some((*c, 1.6)));
        } else {
            f.p.rrect(b.0, b.1, b.2, b.3, 18.0, Some(pal.surface), Some((mix(pal.border, *c, 0.5 * hot), 1.3)));
        }
        f.p.circle(b.0 + 17.0, b.1 + h / 2.0, 5.0, Some(*c), None);
        f.p.text(label, b.0 + 29.0, b.1, lw + 4.0, h, 14.5, SEMI, if *on { mix(*c, (0, 0, 0), 0.2) } else { pal.text }, Align::Left);
        f.focus_ring(b, 18.0, act);
        f.hit(b, act.clone());
        cx += cw + gap;
    }
    cy + h - y
}

/// Le chip dei formati e degli strumenti del motore per il tipo scelto, nei colori della loro famiglia.
fn format_chips(app: &App, list: &[Slice]) -> Vec<(String, Rgb, bool, Act)> {
    let kind = app.kind();
    list.iter()
        .filter(|s| !conversioni::is_page_action(kind, s.id))
        .map(|s| {
            let v = app.voce(s.id);
            (v.label.to_string(), v.color, app.action == s.id, Act::Action(s.id))
        })
        .collect()
}

/// Un chip senza pallino: la tinta leggera della sua famiglia, pieno quando è scelto.
fn chips_plain(f: &mut Frame, x: f32, y: f32, w: f32, items: &[(String, Rgb, bool, Act)]) -> f32 {
    let pal = f.pal;
    let (h, gap) = (32.0, 6.0);
    let (mut cx, mut cy) = (x, y);
    for (label, c, on, act) in items {
        let c = f.lift(*c);
        let lw = f.measure(label, 13.5, SEMI);
        let cw = lw + 24.0;
        if cx + cw > x + w && cx > x {
            cx = x;
            cy += h + gap;
        }
        let b = (cx, cy, cw, h);
        let hot = f.hover_t(act, !*on);
        if *on {
            f.p.shadow(b.0, b.1, b.2, b.3, 16.0, 5.0, 0.18, 2.0);
            f.p.rrect(b.0, b.1, b.2, b.3, 16.0, Some(c), Some((c, 1.5)));
        } else {
            f.p.rrect(b.0, b.1, b.2, b.3, 16.0, Some(mix(c, pal.surface, 0.9)), Some((mix(mix(c, pal.surface, 0.78), c, 0.6 * hot), 1.5)));
        }
        let ink = if *on { WHITE } else { mix(c, pal.text, 0.35) };
        f.p.text(label, b.0 + 12.0, b.1, lw + 4.0, h, 13.5, SEMI, ink, Align::Left);
        f.focus_ring(b, 16.0, act);
        f.hit(b, act.clone());
        cx += cw + gap;
    }
    cy + h - y
}

/// I formati a gruppi: a sinistra il nome della famiglia nel suo colore, a destra i suoi chip.
fn family_rows(f: &mut Frame, app: &App, formats: &[&Slice], x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    let kind = app.kind();
    let lw = 116.0;
    let mut order: Vec<&'static str> = Vec::new();
    for s in formats {
        if let Some(n) = voci::family(kind, &app.voce(s.id)) {
            if !order.contains(&n) {
                order.push(n);
            }
        }
    }
    let order_rank = |n: &str| ["Comuni", "Moderni", "Tecnici", "Professionali", "Documento"].iter().position(|m| *m == n).unwrap_or(9);
    order.sort_by_key(|n| order_rank(n));
    let mut cy = y;
    for (k, name) in order.iter().enumerate() {
        let items: Vec<_> = formats
            .iter()
            .filter_map(|s| {
                let v = app.voce(s.id);
                (voci::family(kind, &v) == Some(*name)).then(|| (v.label.to_string(), v.color, app.action == s.id, Act::Action(s.id)))
            })
            .collect();
        let c = f.lift(items.first().map(|i| i.1).unwrap_or(pal.muted));
        if k > 0 {
            f.hline(x, cy - 5.0, w);
        }
        f.p.circle(x + 4.0, cy + 16.0, 4.0, Some(c), None);
        f.p.text(name, x + 16.0, cy, lw - 14.0, 32.0, 12.5, BOLD, c, Align::Left);
        let h = chips_plain(f, x + lw + 6.0, cy, w - lw - 6.0, &items);
        cy += h + 11.0;
    }
    cy - y - 11.0
}

/// La pastiglia con l'icona del colore dello strumento (come nel menu), piena e con un filo di luce.
fn glyph_tile(f: &mut Frame, x: f32, y: f32, s: f32, v: &voci::Voce) {
    let c = f.lift(v.color);
    f.p.rrect_vgrad(x, y, s, s, (s * 0.3).round(), mix(c, WHITE, 0.3), c);
    let isz = (s * 0.58).round();
    let pad = (s - isz) / 2.0;
    if !v.glyph.fill.is_empty() {
        f.p.icon_fill(v.glyph.fill, x + pad, y + pad, isz, mix(WHITE, c, 0.35));
    }
    f.p.icon(v.glyph.stroke, x + pad, y + pad, isz, WHITE);
}

/// Le righe di testo di ogni tessera e l'altezza di ogni riga di tessere (il nome va a capo fino a tre righe).
fn tile_lines(f: &mut Frame, app: &App, tools: &[&Slice], cw: f32) -> (Vec<Vec<String>>, Vec<f32>) {
    let lines: Vec<Vec<String>> = tools.iter().map(|s| f.p.wrap_lines(&crate::i18n::tr(app.voce(s.id).label), 13.5, SEMI, cw - 56.0, 3)).collect();
    let heights = lines.chunks(2).map(|pair| pair.iter().map(|l| (l.len() as f32 * 17.0 + 14.0).max(48.0)).fold(48.0, f32::max)).collect();
    (lines, heights)
}

/// Gli strumenti a tessere, due per riga: icona colorata e nome (anche su più righe).
fn tool_tiles(f: &mut Frame, app: &App, tools: &[&Slice], x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    let gap = 7.0;
    let cw = ((w - gap) / 2.0).floor();
    let (all_lines, heights) = tile_lines(f, app, tools, cw);
    let mut tops = Vec::new();
    let mut acc = y;
    for h in &heights {
        tops.push(acc);
        acc += h + gap;
    }
    for (k, s) in tools.iter().enumerate() {
        let (col, row) = (k % 2, k / 2);
        let h = heights[row];
        let v = app.voce(s.id);
        let on = app.action == s.id;
        let c = f.lift(v.color);
        let b = (x + col as f32 * (cw + gap), tops[row], cw, h);
        let act = Act::Action(s.id);
        let hot = f.hover_t(&act, !on);
        if on {
            f.p.rrect(b.0, b.1, b.2, b.3, 12.0, Some(mix(c, pal.surface, 0.89)), Some((c, 1.6)));
        } else {
            f.p.rrect(b.0, b.1, b.2, b.3, 12.0, Some(pal.surface), Some((mix(pal.border, c, 0.55 * hot), 1.5)));
        }
        glyph_tile(f, b.0 + 9.0, b.1 + (h - 30.0) / 2.0, 30.0, &v);
        let lines = &all_lines[k];
        let top = b.1 + (h - lines.len() as f32 * 17.0) / 2.0;
        for (i, line) in lines.iter().enumerate() {
            f.p.text(line, b.0 + 47.0, top + i as f32 * 17.0, cw - 52.0, 17.0, 13.5, SEMI, pal.text, Align::Left);
        }
        f.focus_ring(b, 12.0, &act);
        f.hit(b, act);
    }
    acc - gap - y
}

/// Il riquadro rosa del laboratorio con i suoi strumenti.
fn lab_box(f: &mut Frame, app: &App, tools: &[&Slice], x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    let c = f.lift(voci::LAB);
    let cw = (((w - 12.0) - 7.0) / 2.0).floor();
    let (_, heights) = tile_lines(f, app, tools, cw);
    let h = 12.0 + 26.0 + heights.iter().sum::<f32>() + 7.0 * (heights.len() as f32 - 1.0) + 12.0;
    f.p.rrect(x - 4.0, y, w + 8.0, h, 14.0, Some(mix(c, pal.surface, 0.93)), Some((mix(c, pal.surface, 0.78), 1.5)));
    f.text("Per il laboratorio", x + 6.0, y + 10.0, w - 12.0, 22.0, 14.0, BOLD, c);
    tool_tiles(f, app, tools, x + 6.0, y + 38.0, w - 12.0);
    h
}

/// La scelta corrente: una scheda con l'icona e le due parole che dicono a cosa serve.
fn chosen_card(f: &mut Frame, app: &App, x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    let v = app.action_voce();
    if v.label.is_empty() {
        return 0.0;
    }
    let c = f.lift(v.color);
    let h = 58.0;
    f.p.rrect(x, y, w, h, 12.0, Some(mix(c, pal.surface, 0.89)), Some((mix(c, pal.surface, 0.55), 1.5)));
    glyph_tile(f, x + 12.0, y + 10.0, 38.0, &v);
    let label = crate::i18n::tr(v.label);
    if v.hint.is_empty() {
        f.p.text(&label, x + 62.0, y, w - 72.0, h, 15.5, BOLD, mix(c, pal.text, 0.4), Align::Left);
    } else {
        f.p.text(&label, x + 62.0, y + 8.0, w - 72.0, 24.0, 15.5, BOLD, mix(c, pal.text, 0.4), Align::Left);
        f.p.text(&crate::i18n::tr(v.hint), x + 62.0, y + 31.0, w - 72.0, 20.0, 13.5, SANS, pal.muted, Align::Left);
    }
    h
}

/// Le scelte pronte di «Semplice»: righe grandi con l'icona colorata. Restituisce l'altezza.
fn simple_rows(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, deep: Rgb) -> f32 {
    let pal = f.pal;
    let mut cy = y;
    let choices = app.simple_choices();
    for c in &choices {
        let v = app.voce(c.id);
        let on = app.action == c.id;
        super::labs::choice_row(f, (x, cy, w, 60.0), &v, c.title, c.note, on, Act::Action(c.id), deep);
        cy += 68.0;
    }
    if !choices.iter().any(|c| app.action == c.id) {
        // Una voce scelta in «Completa» resta valida: lo si dice, invece di cambiarla di nascosto.
        let line = format!("Stai usando una voce scelta in «Completa»: {}.", super::action_title(app, false));
        cy += f.para(&line, x, cy + 4.0, w, 14.0, SANS, pal.muted, 1.4, 3) + 12.0;
    }
    cy - y
}

fn convert_panel(f: &mut Frame, app: &App, r: R) {
    let pal = f.pal;
    let (deep, _) = colors(app);
    panel_bg(f, r);
    let pdf = app.lab == Lab::Pdf;
    let merging = pdf && !f.simple && app.pdf_mode() == PdfMode::Merge;
    let head = merging.then(|| {
        // Quelli spuntati: un PDF tolto dall'unione non si conta più.
        let scelti = app.targets();
        let pages: usize = scelti.iter().filter_map(|&i| app.page_count(i)).sum();
        (format!("{} PDF da unire", scelti.len()), if pages > 0 { format!("{pages} pagine in tutto") } else { String::new() })
    });
    let top = panel_head(f, app, r, head);
    let (x, w) = (r.0 + 20.0, r.2 - 40.0);
    let foot_y = r.1 + r.3 - FOOT;
    let body = (r.0 + 1.0, top - 4.0, r.2 - 2.0, foot_y - top + 4.0);
    let kind = app.kind();
    super::scrolled(f, body, Scroll::Inspector, |f| {
        let mut cy = top;
        if f.simple {
            cy += label(f, if pdf { "Cosa ne faccio" } else { "In cosa lo trasformo" }, x, cy, w);
            cy += simple_rows(f, app, x, cy, w, deep);
            cy += 6.0 + f.para(&super::summary_line(app), x, cy + 6.0, w, 14.0, SANS, pal.muted, 1.4, 4);
            return cy - top + 18.0;
        }
        if pdf {
            cy += label(f, "Cosa vuoi fare", x, cy, w);
            cy += super::pagine::modes(f, app, x, cy, w, 74.0) + 16.0;
            // Le pagine di «Pagine» e «Dividi» stanno grandi al centro: qui non si ripetono.
            if matches!(app.pdf_mode(), PdfMode::Merge | PdfMode::Compress) {
                let h = super::pagine::panel_extras(f, app, x, cy, w, OPT);
                if h > 0.0 {
                    cy += h + OPT.gap;
                }
            } else if app.pdf_mode() == PdfMode::Split && app.visible().len() > 1 {
                cy += f.para("I tagli valgono per il file scelto nella striscia in basso, gli intervalli per gli altri.", x, cy, w, 14.0, SANS, pal.muted, 1.45, 2) + 14.0;
            } else if app.pdf_mode() == PdfMode::Pages {
                cy += f.para("Clic su una pagina per sceglierla, trascina per spostarla. I comandi in alto valgono per la scelta.", x, cy, w, 14.0, SANS, pal.muted, 1.45, 3) + 14.0;
            }
        }
        if !pdf || app.pdf_mode() == PdfMode::Convert {
            let formats: Vec<_> = conversioni::formats(kind).iter().filter(|s| !conversioni::is_page_action(kind, s.id)).collect();
            cy += label(f, &format!("{} · {} formati", if pdf { "Converti in" } else { "Formato" }, formats.len()), x, cy, w);
            if formats.len() > 6 && formats.iter().any(|s| voci::family(kind, &app.voce(s.id)).is_some()) {
                cy += family_rows(f, app, &formats, x, cy, w) + 16.0;
            } else {
                cy += chips(f, x, cy, w, &format_chips(app, conversioni::formats(kind))) + 16.0;
            }
            // Gli strumenti: tessere con l'icona; quelli del laboratorio in un riquadro a parte.
            let (lab, generic): (Vec<_>, Vec<_>) = conversioni::tools(kind).iter().partition(|s| voci::is_lab(&app.voce(s.id)));
            if !generic.is_empty() {
                cy += label(f, "Oppure uno strumento", x, cy, w);
                cy += tool_tiles(f, app, &generic, x, cy, w) + 16.0;
            }
            if !lab.is_empty() {
                cy += lab_box(f, app, &lab, x, cy, w) + 16.0;
            }
            cy += chosen_card(f, app, x, cy, w) + 16.0;
        }
        cy += super::options_panel(f, app, x, cy, w, OPT, false);
        cy - top + 18.0
    });
    panel_foot(f, app, r, deep, true);
}

/// Il piede del pannello: dove salva, se esiste già, il pulsante e la riga di quello che esce.
fn panel_foot(f: &mut Frame, app: &App, r: R, deep: Rgb, exists: bool) {
    let pal = f.pal;
    let (x, w) = (r.0 + 20.0, r.2 - 40.0);
    let foot_y = r.1 + r.3 - FOOT;
    f.hline(r.0 + 1.0, foot_y, r.2 - 2.0);
    // La cartella ha i nomi più lunghi («Accanto all'originale»): prende più spazio di «Se esiste già».
    let (dw, ew) = if exists { (((w - 10.0) * 0.6).round(), w - 10.0 - ((w - 10.0) * 0.6).round()) } else { (w, 0.0) };
    f.text("Cartella di destinazione", x, foot_y + 12.0, dw, 20.0, 13.0, BOLD, pal.muted);
    super::dest_select(f, app, (x, foot_y + 34.0, dw, 40.0), 14.5);
    if exists {
        f.text("Se esiste già", x + dw + 10.0, foot_y + 12.0, ew, 20.0, 13.0, BOLD, pal.muted);
        super::exists_select(f, app, (x + dw + 10.0, foot_y + 34.0, ew, 40.0), 14.5);
    }
    let go = (x, foot_y + 88.0, w, 56.0);
    super::labs::go_button(f, app, go, deep);
    let line_r = (x - 6.0, go.1 + go.3 + 12.0, w + 12.0, 44.0);
    if !super::notice(f, app, line_r, 14.0) {
        if app.busy() || app.finished() {
            super::go_extras(f, app, (go.0, go.1, go.2, go.3 + 4.0), false);
        } else {
            out_line(f, app, (x, go.1 + go.3 + 14.0, w, 40.0));
        }
    }
}

/// «Esce come Foto-mare.webp»: il nome vero di quello che esce, in grassetto.
fn out_line(f: &mut Frame, app: &App, r: R) {
    let pal = f.pal;
    let text = match app.activity {
        Activity::Convert if !(app.kind() == Kind::Pdf && conversioni::is_page_action(app.kind(), &app.action)) => {
            let Some(i) = selected(app) else { return };
            let stem = app.files[i].path.file_stem().and_then(|s| s.to_str()).unwrap_or("file").to_string();
            let (name, ext) = app.example_name();
            let out = name.replace("nomefile", &stem);
            let out = if ext.is_empty() { out } else { format!("{out}.{ext}") };
            let out = crate::i18n::lit(&out);
            match app.todo().len() {
                0 | 1 => format!("Esce come {out}"),
                2 => format!("Esce come {out}, e così l'altro"),
                n => format!("Esce come {out}, e così gli altri {}", n - 1),
            }
        }
        Activity::Transcribe => {
            let Some(i) = selected(app) else { return };
            let stem = app.files[i].path.file_stem().and_then(|s| s.to_str()).unwrap_or("file").to_string();
            let ext = if app.transcribe.format == crate::trascrizione::Format::Word { "docx" } else { "txt" };
            format!("Esce come {}", crate::i18n::lit(&format!("{stem}.{ext}")))
        }
        // In «Semplice» il riassunto sta già sotto le scelte, nel pannello: qui non si ripete.
        Activity::Convert if f.simple => return,
        _ => super::summary_line(app),
    };
    let lines = f.p.wrap_lines(&crate::i18n::tr_string(&text), 14.0, SANS, r.2, 2);
    for (k, line) in lines.iter().enumerate() {
        f.p.text(line, r.0, r.1 + k as f32 * 20.0, r.2, 20.0, 14.0, SANS, pal.muted, Align::Center);
    }
}

// ---------------------------------------------------------------------------------------------
// Trascrivi

fn transcribe_stage(f: &mut Frame, app: &App, r: R) {
    let vis = app.visible();
    let sel = selected(app);
    stage_bg(f, app, r, None);
    // Con un audio, a destra nella barra ci sono le tre viste: i pulsanti di sinistra si fermano prima.
    let right = r.0 + r.2 - 14.0;
    let wave = sel.filter(|&i| super::onda::applies(app, i));
    let icons = 3.0 * (bar_button_w(f, "", false) + 6.0);
    let views_w = if wave.is_some() { super::onda::view_toggle_w(f, r.2 - 28.0 - icons) } else { 0.0 };
    toolbar(f, app, r, false, right - views_w);
    let c = (r.0 + 16.0, r.1 + BAR, r.2 - 32.0, r.3 - BAR - STRIP);
    let Some(i) = sel else {
        empty(f, app, c);
        strip(f, app, (r.0, r.1 + r.3 - STRIP, r.2, STRIP), &vis, sel, false, &count_line(app, &vis));
        return;
    };
    // Un audio con la sua onda: l'onda prende tutto il centro, con i comandi d'ascolto e il testo a scelta.
    if wave.is_some() {
        super::onda::view_toggle(f, app, right, r.1 + 12.0, views_w);
        super::onda::stage(f, app, i, c);
        strip(f, app, (r.0, r.1 + r.3 - STRIP, r.2, STRIP), &vis, sel, false, &count_line(app, &vis));
        return;
    }
    // In alto il file che si ascolta (con play e posizione), sotto il foglio dove compare il testo.
    let wave_h = (c.3 * 0.3).clamp(150.0, 260.0);
    super::documento::media_card(f, app, i, (c.0, c.1, c.2, wave_h));
    let paper = (c.0, c.1 + wave_h + 12.0, c.2, c.3 - wave_h - 12.0);
    paper_box(f, app, paper);
    strip(f, app, (r.0, r.1 + r.3 - STRIP, r.2, STRIP), &vis, sel, false, &count_line(app, &vis));
}

/// Mette insieme le parole di una stessa voce in frasi lunghe al massimo `chars` caratteri (una riga): si spezza
/// dove finisce una frase, quando cambia chi parla o dopo una pausa. La riga tiene l'orario della prima parola.
fn group_phrases(said: &[super::activity::LogLine], chars: usize) -> Vec<super::activity::LogLine> {
    let mut out: Vec<super::activity::LogLine> = Vec::new();
    let mut last_t = f64::MIN;
    for l in said {
        let t = crate::trascrizione::parse_clock(&l.1);
        let join = out.last().is_some_and(|g| {
            g.0 == l.0
                && g.3 == l.3
                && !g.2.ends_with(['.', '?', '!', '…'])
                && g.2.chars().count() + 1 + l.2.chars().count() <= chars
                && t.zip(Some(last_t)).is_none_or(|(t, p)| t - p <= 4.0)
        });
        if join {
            let g = out.last_mut().expect("riga");
            g.2.push(' ');
            g.2.push_str(&l.2);
        } else {
            out.push(l.clone());
        }
        if let Some(t) = t {
            last_t = t;
        }
    }
    out
}

/// Il foglio della trascrizione: le frasi con chi parla mentre arrivano; in fondo lo stato, Rivedi e
/// Riassunto AI quando il testo è pronto.
pub(super) fn paper_box(f: &mut Frame, app: &App, r: R) {
    let pal = f.pal;
    let (deep, _) = colors(app);
    f.p.shadow(r.0, r.1, r.2, r.3, 12.0, 18.0, 0.4, 8.0);
    f.p.rrect(r.0, r.1, r.2, r.3, 12.0, Some(pal.surface), None);
    let st_h = 64.0;
    let text = (r.0, r.1, r.2, r.3 - st_h);
    let lines = super::activity::transcribe_lines(app);
    let said: Vec<_> = lines.iter().filter(|l| l.3.is_some() || l.0 == crate::trascrizione::Tone::Speech).cloned().collect();
    if said.is_empty() {
        let ph = "Il testo compare qui mentre Cedro trascrive, con chi parla. A lavoro finito lo rivedi riascoltando i punti dubbi.";
        f.para(ph, r.0 + 22.0, r.1 + 18.0, r.2 - 44.0, 16.0, SANS, pal.muted, 1.6, 4);
    } else {
        // Le parole arrivano una alla volta: si leggono raggruppate in frasi, quante ne stanno in una riga.
        let chars = (((text.2 - 12.0 - 300.0) / 7.2) as usize).max(30);
        let said = group_phrases(&said, chars);
        // Mentre si riascolta il file che sta trascrivendo, la frase che suona è evidenziata (e seguita se suona).
        let hot = selected(app).filter(|&i| app.files[i].state == FileState::Running).and_then(|i| app.player.as_ref().filter(|p| p.path == app.files[i].path)).and_then(|p| {
            let pos = p.position();
            said.iter().rposition(|l| crate::trascrizione::parse_clock(&l.1).is_some_and(|t| t <= pos + 0.05)).map(|k| (k, p.playing()))
        });
        super::activity::log_box(f, (text.0 + 6.0, text.1 + 6.0, text.2 - 12.0, text.3 - 6.0), &said, hot);
    }
    f.hline(r.0, r.1 + r.3 - st_h, r.2);
    let sy = r.1 + r.3 - st_h;
    let last = lines.last();
    let (key, rest) = match last {
        Some(l) if !l.1.is_empty() => (l.1.clone(), l.2.clone()),
        Some(l) => (String::new(), l.2.clone()),
        None => ("Motore".to_string(), super::activity::model_note(app)),
    };
    let mut x = r.0 + 16.0;
    if !key.is_empty() {
        f.text(&key, x, sy, 200.0, st_h, 13.5, BOLD, deep);
        x += f.measure(&key, 13.5, BOLD) + 8.0;
    }
    // Rivedi e Riassunto AI per il file scelto, se ha una trascrizione: grandi e colorati, si notano subito.
    let mut right_w = 24.0;
    if let Some(i) = selected(app) {
        let file = &app.files[i];
        if matches!(file.state, FileState::Done | FileState::Waiting) && crate::revisione::has(&file.path) {
            let ai_w = if cfg!(target_os = "android") { 0.0 } else { f.measure("Riassunto AI", 15.5, SEMI) + 60.0 };
            let (bh, by) = (44.0, sy + (st_h - 44.0) / 2.0);
            let bx = r.0 + r.2 - 14.0 - ai_w;
            if ai_w > 0.0 {
                super::activity::ai_button(f, (bx, by, ai_w, bh), 15.5, Act::SummaryOpen(i));
            }
            let rw = 124.0;
            f.primary((bx - 10.0 - if ai_w > 0.0 { 0.0 } else { -ai_w } - rw, by, rw, bh), "Rivedi", Some(ic::AUDIO), 15.5, Act::ReviewOpen(i), true);
            right_w = ai_w + rw + 10.0 + 28.0;
        }
    }
    f.text(&rest, x, sy, (r.0 + r.2 - right_w - x).max(40.0), st_h, 13.5, SANS, pal.muted);
}

fn transcribe_panel(f: &mut Frame, app: &App, r: R) {
    let pal = f.pal;
    let (deep, _) = colors(app);
    panel_bg(f, r);
    let top = panel_head(f, app, r, None);
    let (x, w) = (r.0 + 20.0, r.2 - 40.0);
    let foot_y = r.1 + r.3 - FOOT;
    let body = (r.0 + 1.0, top - 4.0, r.2 - 2.0, foot_y - top + 4.0);
    super::scrolled(f, body, Scroll::Inspector, |f| {
        let mut cy = top;
        cy += label(f, "Risultato", x, cy, w);
        let word = app.transcribe.format == crate::trascrizione::Format::Word;
        segmented(f, (x, cy, w, 40.0), &[("Documento Word", word, Act::TrFormat(true)), ("Testo semplice", !word, Act::TrFormat(false))]);
        cy += 40.0 + 20.0;
        cy += label(f, "Precisione", x, cy, w);
        let models = crate::trascrizione::MODELS;
        for (k, m) in models.iter().enumerate() {
            let on = app.transcribe.model.min(models.len() - 1) == k;
            let size = crate::trascrizione::size_text(m.megabytes);
            card_row(f, (x, cy, w, 58.0), m.name, m.note, &size, on, Act::TrModel(k), deep);
            cy += 64.0;
        }
        cy += f.para("Il modello si scarica al primo uso e poi resta sul PC.", x, cy + 2.0, w, 14.0, SANS, pal.muted, 1.4, 2) + 14.0;
        if app.busy() && app.activity == Activity::Transcribe {
            super::activity::transcribe_progress(f, app, (x, cy, w, super::activity::PROGRESS_H_CEDRO));
            cy += super::activity::PROGRESS_H_CEDRO + 14.0;
        }
        cy - top + 18.0
    });
    panel_foot(f, app, r, deep, false);
}

/// Due o tre voci affiancate in un binario (Word | Testo, Video | Solo audio, Firma | Verifica).
fn segmented(f: &mut Frame, r: R, items: &[(&str, bool, Act)]) {
    let pal = f.pal;
    f.p.rrect(r.0, r.1, r.2, r.3, 10.0, Some(pal.alt), None);
    let n = items.len().max(1) as f32;
    let wv = (r.2 - 6.0) / n;
    for (k, (label, on, act)) in items.iter().enumerate() {
        let b = (r.0 + 3.0 + k as f32 * wv, r.1 + 3.0, wv, r.3 - 6.0);
        if *on {
            f.p.shadow(b.0, b.1, b.2, b.3, 8.0, 4.0, 0.14, 1.0);
            f.p.rrect(b.0, b.1, b.2, b.3, 8.0, Some(pal.surface), None);
        }
        let hot = !*on && f.hovered(act);
        f.text_c(label, b, 14.5, SEMI, if *on || hot { pal.text } else { pal.muted });
        f.focus_ring(b, 8.0, act);
        f.hit(b, act.clone());
    }
}

/// Una riga da scegliere con il pallino, il nome, una riga che spiega e a destra un numero (il peso).
#[allow(clippy::too_many_arguments)]
fn card_row(f: &mut Frame, r: R, title: &str, note: &str, right: &str, on: bool, act: Act, c: Rgb) {
    let pal = f.pal;
    let h = f.hover_t(&act, !on);
    if on {
        f.p.rrect(r.0, r.1, r.2, r.3, 12.0, Some(mix(c, pal.surface, 0.91)), Some((c, 1.6)));
    } else {
        f.p.rrect(r.0, r.1, r.2, r.3, 12.0, Some(pal.surface), Some((mix(pal.border, c, 0.5 * h), 1.4)));
    }
    let cy = r.1 + r.3 / 2.0;
    f.p.circle(r.0 + 22.0, cy, 9.0, Some(pal.surface), Some((if on { c } else { pal.border }, 2.0)));
    if on {
        f.p.circle(r.0 + 22.0, cy, 4.5, Some(c), None);
    }
    let rw = if right.is_empty() { 0.0 } else { f.measure(right, 13.5, SEMI) + 16.0 };
    let tw = r.2 - 44.0 - rw - 10.0;
    if note.is_empty() {
        f.text(title, r.0 + 42.0, r.1, tw, r.3, 15.5, SEMI, pal.text);
    } else {
        f.text(title, r.0 + 42.0, r.1 + 8.0, tw, 22.0, 15.5, SEMI, pal.text);
        f.text(note, r.0 + 42.0, r.1 + 30.0, tw, 20.0, 13.0, SANS, pal.muted);
    }
    if rw > 0.0 {
        f.text_r(right, (r.0 + r.2 - rw - 6.0, r.1, rw, r.3), 13.5, SEMI, pal.muted);
    }
    f.focus_ring(r, 12.0, &act);
    f.hit(r, act);
}

// ---------------------------------------------------------------------------------------------
// Video dal web (YouTube e gli altri siti in una pagina sola: il motore riconosce oltre mille siti)

fn video_stage(f: &mut Frame, app: &App, r: R) {
    let l = &app.youtube;
    let (deep, _) = colors(app);
    stage_bg(f, app, r, None);
    let y = r.1 + 12.0;
    let add_w = f.measure("Aggiungi", 14.5, BOLD) + 54.0;
    let field = (r.0 + 14.0, y, r.2 - 28.0 - add_w - 8.0, 46.0);
    let typed = l.typed.clone();
    on_stage(f, |f| f.field(field, Field::Link(false), &typed, "Incolla un link di YouTube, RaiPlay, Vimeo o di un altro sito", 15.5, false));
    let enabled = !typed.trim().is_empty();
    let b = (r.0 + r.2 - 14.0 - add_w, y, add_w, 46.0);
    if enabled {
        let h = f.hover_t(&Act::LinkAdd(false), true);
        f.p.shadow(b.0, b.1, b.2, b.3, 10.0, 6.0, 0.3, 3.0);
        f.p.rrect_vgrad(b.0, b.1, b.2, b.3, 10.0, cima(deep, 0.2 + 0.08 * h), deep);
        f.hit(b, Act::LinkAdd(false));
    } else {
        vetro(f, b, 10.0, 0.1, 0.0);
    }
    let ac = if enabled { WHITE } else { se(WHITE, mix(stage_muted(), WHITE, 0.3)) };
    f.icon(ic::ADD, b.0 + 14.0, b.1 + 13.0, 20.0, ac);
    f.p.text("Aggiungi", b.0 + 40.0, b.1, b.2 - 44.0, b.3, 14.5, BOLD, ac, Align::Left);
    let c = (r.0 + 16.0, r.1 + 74.0, r.2 - 32.0, r.3 - 74.0 - 56.0);
    if l.items.is_empty() {
        let (_, bright) = colors(app);
        let cy = c.1 + c.3 / 2.0;
        f.p.disc_a(c.0 + c.2 / 2.0, cy - 64.0, 46.0, bright, 0.22);
        f.p.circle(c.0 + c.2 / 2.0, cy - 64.0, 36.0, Some(bright), None);
        f.icon(ICON_WEB, c.0 + c.2 / 2.0 - 20.0, cy - 84.0, 40.0, WHITE);
        f.p.text("Nessun link in coda", c.0, cy, c.2, 32.0, 23.0, SEMI, stage_ink(), Align::Center);
        let hint = "Incolla il link di un video o di una playlist: YouTube, RaiPlay, Vimeo, Internet Archive e oltre mille altri siti.";
        let lines = f.p.wrap_lines(hint, 16.0, SANS, c.2 - 80.0, 3);
        for (k, line) in lines.iter().enumerate() {
            f.p.text(line, c.0 + 40.0, cy + 40.0 + k as f32 * 23.0, c.2 - 80.0, 23.0, 16.0, SANS, stage_muted(), Align::Center);
        }
    } else {
        on_stage(f, |f| super::activity::links_list(f, app, l, c, true, true));
    }
    let n = l.items.len();
    let count = match n {
        0 => "Oltre mille siti riconosciuti".to_string(),
        1 => "1 video in coda · oltre mille siti riconosciuti".to_string(),
        n => format!("{n} video in coda · oltre mille siti riconosciuti"),
    };
    f.p.text(&count, r.0 + 18.0, r.1 + r.3 - 48.0, r.2 - 36.0, 36.0, 13.5, SEMI, se(mix(WHITE, (0, 0, 0), 0.25), stage_muted()), Align::Left);
}

fn video_panel(f: &mut Frame, app: &App, r: R) {
    let pal = f.pal;
    let l = &app.youtube;
    let (deep, _) = colors(app);
    panel_bg(f, r);
    let n = l.items.len();
    let head = (if n == 1 { "1 video in coda".to_string() } else { format!("{n} video in coda") }, "Da YouTube o da un altro sito".to_string());
    let top = panel_head(f, app, r, Some(head));
    let (x, w) = (r.0 + 20.0, r.2 - 40.0);
    let foot_y = r.1 + r.3 - FOOT;
    let body = (r.0 + 1.0, top - 4.0, r.2 - 2.0, foot_y - top + 4.0);
    let simple = f.simple;
    super::scrolled(f, body, Scroll::Inspector, |f| {
        let mut cy = top;
        cy += label(f, "Cosa scarico", x, cy, w);
        segmented(f, (x, cy, w, 40.0), &[("Video", !l.audio, Act::LinkAudio(false, false)), ("Solo audio", l.audio, Act::LinkAudio(false, true))]);
        cy += 40.0 + 20.0;
        // Anche nella vista Semplice: senza questi dati la registrazione non si apre.
        if l.wants_webinar() {
            cy += webinar_group(f, l, x, cy, w) + 18.0;
        }
        if simple {
            cy += f.para(&link_summary(l), x, cy, w, 14.0, SANS, pal.muted, 1.4, 3) + 12.0;
            return cy - top + 18.0;
        }
        cy += label(f, "Salva come", x, cy, w);
        let formats: Vec<_> = l.formats().iter().enumerate().map(|(k, s)| (s.to_uppercase(), deep, k == l.format, Act::LinkPick(false, LinkMenu::Format, k))).collect();
        cy += chips_plain(f, x, cy, w, &formats) + 18.0;
        cy += label(f, "Qualità", x, cy, w);
        let qualities = if l.audio { AUDIO_QUALITY } else { VIDEO_QUALITY };
        cy += quality_tiles(f, l, qualities, x, cy, w, deep) + 18.0;
        if !l.audio {
            f.text("Sottotitoli", x, cy, 120.0, 40.0, 15.0, SEMI, pal.text);
            f.select((x + 126.0, cy, w - 126.0, 40.0), SUBTITLES.get(l.subtitles).map(|s| s.0).unwrap_or(""), None, 14.5, Act::LinkMenu(false, LinkMenu::Subtitles));
            cy += 40.0 + 18.0;
        }
        // Gli interruttori in tre gruppi, ognuno con il suo titolo.
        let mut inside: Vec<(&str, &str, bool, LinkFlag)> = vec![("Copertina nel file", "", l.thumbnail, LinkFlag::Thumbnail), ("Capitoli e descrizione nel file", "", l.chapters, LinkFlag::Chapters)];
        if l.audio {
            inside.push(("Livella il volume", "", l.normalize, LinkFlag::Normalize));
        }
        let how = [("Dividi per capitoli", "Un file per capitolo", l.split_chapters, LinkFlag::Split), ("Salta le parti sponsorizzate", "Vale per i link di YouTube", l.skip_sponsors, LinkFlag::Sponsors)];
        let lists = [("Playlist e raccolte: scarica tutto", "", l.playlist, LinkFlag::Playlist), ("Salta i già scaricati", "", l.skip_existing, LinkFlag::SkipExisting)];
        cy += switch_group(f, x, cy, w, "Dentro il file", (30, 138, 85), &inside) + 12.0;
        cy += switch_group(f, x, cy, w, "Come lo salva", (212, 87, 14), &how) + 12.0;
        cy += switch_group(f, x, cy, w, "Playlist e raccolte", (122, 63, 200), &lists);
        cy - top + 18.0
    });
    // Il piede: la cartella dei download (non quella delle conversioni) e il pulsante.
    f.hline(r.0 + 1.0, foot_y, r.2 - 2.0);
    f.text("Cartella di destinazione", x, foot_y + 12.0, w, 20.0, 13.0, BOLD, pal.muted);
    f.select((x, foot_y + 34.0, w, 40.0), &crate::ui::model::short_dir(&l.dest), Some(ic::FOLDER), 14.5, Act::LinkDest(false));
    let go = (x, foot_y + 88.0, w, 56.0);
    link_go(f, app, go, deep);
    if !super::notice(f, app, (x - 6.0, go.1 + go.3 + 12.0, w + 12.0, 44.0), 14.0) {
        let line = if l.note.is_empty() { link_summary(l) } else { l.note.clone() };
        let lines = f.p.wrap_lines(&crate::i18n::tr_string(&line), 14.0, SANS, w, 2);
        for (k, s) in lines.iter().enumerate() {
            f.p.text(s, x, go.1 + go.3 + 14.0 + k as f32 * 20.0, w, 20.0, 14.0, SANS, pal.muted, Align::Center);
        }
    }
}

/// «Video MP4 · Fino a 1080p»: che cosa esce, in breve.
fn link_summary(l: &crate::ui::model::Links) -> String {
    let fmt = l.formats().get(l.format).map(|s| s.to_uppercase()).unwrap_or_default();
    let q = l.qualities().get(l.quality).map(|q| q.0.split(" · ").next().unwrap_or(q.0)).unwrap_or("");
    // Ogni pezzo si traduce da sé: la riga intera non c'è nell'elenco dei testi.
    let what = crate::i18n::tr(if l.audio { "Audio {}" } else { "Video {}" }).replace("{}", &fmt);
    crate::i18n::lit(&format!("{what} · {}", crate::i18n::tr(q)))
}

/// Scarica, oppure Annulla con la barra mentre scarica.
fn link_go(f: &mut Frame, app: &App, r: R, deep: Rgb) {
    let l = &app.youtube;
    let ready = !l.items.is_empty() || !l.typed.trim().is_empty();
    if app.busy() {
        let pal = f.pal;
        f.button(r, "Annulla", Some(ic::CLOSE), 18.0, Act::Cancel);
        if let Some(p) = app.progress() {
            f.p.rrect(r.0, r.1 + r.3 + 8.0, r.2, 5.0, 2.5, Some(pal.border), None);
            f.p.rrect(r.0, r.1 + r.3 + 8.0, r.2 * p.clamp(0.0, 1.0), 5.0, 2.5, Some(deep), None);
        }
        return;
    }
    let n = l.items.len();
    let label = match (n, l.audio) {
        (0, _) => "Scarica".to_string(),
        (1, false) => "Scarica 1 video".to_string(),
        (1, true) => "Scarica 1 audio".to_string(),
        (n, false) => format!("Scarica {n} video"),
        (n, true) => format!("Scarica {n} audio"),
    };
    let act = Act::Start;
    let mut ink = WHITE;
    if ready {
        let h = f.hover_t(&act, true);
        let press = f.press_t(&act, true);
        let b = Frame::pressed_rect(r, press);
        f.p.shadow(b.0, b.1, b.2, b.3, 13.0, 9.0 * (1.0 + 0.3 * h - 0.6 * press), 0.26, 5.0);
        f.p.rrect_vgrad(b.0, b.1, b.2, b.3, 13.0, cima(deep, 0.16 + 0.06 * h), mix(deep, (0, 0, 0), 0.04));
        f.focus_ring(r, 13.0, &act);
        f.hit(r, act);
    } else if pulito() {
        ink = spento(f, r, 13.0, deep);
    } else {
        let pal = f.pal;
        f.p.rrect(r.0, r.1, r.2, r.3, 13.0, Some(mix(deep, pal.surface, 0.6)), None);
    }
    let tw = f.measure(&label, 19.0, BOLD);
    let x = r.0 + (r.2 - tw - 38.0) / 2.0;
    f.icon(ic::DOWNLOAD, x, r.1 + (r.3 - 26.0) / 2.0, 26.0, ink);
    f.p.text(&label, x + 38.0, r.1, tw + 4.0, r.3, 19.0, BOLD, ink, Align::Left);
}

/// La qualità in tessere due per riga: il nome grande e sotto la nota; «consigliata» in evidenza.
fn quality_tiles(f: &mut Frame, l: &crate::ui::model::Links, list: &[(&str, u32)], x: f32, y: f32, w: f32, deep: Rgb) -> f32 {
    let pal = f.pal;
    let c = f.lift(deep);
    let (gap, h) = (7.0, 54.0);
    let cw = ((w - gap) / 2.0).floor();
    let mut end = y;
    for (k, (name, _)) in list.iter().enumerate() {
        let (title, note) = name.split_once(" · ").unwrap_or((name, ""));
        let rec = note.starts_with("consigliat");
        let b = (x + (k % 2) as f32 * (cw + gap), y + (k / 2) as f32 * (h + gap), cw, h);
        end = b.1 + h;
        let on = k == l.quality;
        let act = Act::LinkPick(false, LinkMenu::Quality, k);
        let hot = f.hover_t(&act, !on);
        if on {
            f.p.rrect(b.0, b.1, b.2, b.3, 12.0, Some(mix(c, pal.surface, 0.9)), Some((c, 1.6)));
        } else {
            f.p.rrect(b.0, b.1, b.2, b.3, 12.0, Some(pal.surface), Some((mix(pal.border, c, 0.55 * hot), 1.5)));
        }
        let ink = if on { mix(c, pal.text, 0.35) } else { pal.text };
        let two = !note.is_empty();
        f.p.text(&crate::i18n::tr(title), b.0 + 12.0, b.1 + if two { 7.0 } else { 0.0 }, cw - 20.0, if two { 22.0 } else { h }, 14.5, BOLD, ink, Align::Left);
        if rec {
            let t = crate::i18n::tr("consigliata");
            let tw = f.measure(&t, 11.5, BOLD);
            f.p.rrect(b.0 + 12.0, b.1 + 30.0, tw + 14.0, 17.0, 6.0, Some(c), None);
            f.p.text(&t, b.0 + 19.0, b.1 + 30.0, tw + 4.0, 17.0, 11.5, BOLD, WHITE, Align::Left);
        } else if two {
            f.p.text(&crate::i18n::tr(note), b.0 + 12.0, b.1 + 29.0, cw - 20.0, 18.0, 12.5, SANS, pal.muted, Align::Left);
        }
        f.focus_ring(b, 12.0, &act);
        f.hit(b, act);
    }
    end - y
}

/// Un gruppo di interruttori con il suo titolo su una fascia e le righe dentro un riquadro.
/// Registrazioni GoToWebinar: nome, cognome ed email che l'organizzatore chiede per aprirle.
fn webinar_group(f: &mut Frame, l: &crate::ui::model::Links, x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    let c = f.lift((37, 99, 235));
    let head = 30.0;
    let note = "L'organizzatore chiede chi sei per aprire la registrazione: questi dati li riceve lui. Cedro li ricorda.";
    let lines = f.p.wrap_lines(&crate::i18n::tr(note), 13.0, SANS, w - 28.0, 4);
    let note_h = lines.len() as f32 * 19.0;
    let h = head + 10.0 + note_h + 10.0 + 40.0 + 8.0 + 40.0 + 14.0;
    f.p.rrect(x, y, w, h, 14.0, Some(pal.surface), Some((pal.border, 1.5)));
    f.p.push_clip(x, y, w, head);
    f.p.rrect(x, y, w, h, 14.0, Some(pal.alt), Some((pal.border, 1.5)));
    f.p.pop_clip();
    f.p.circle(x + 16.0, y + head / 2.0, 4.0, Some(c), None);
    f.p.text(&crate::i18n::tr("Registrazioni GoToWebinar").to_uppercase(), x + 28.0, y, w - 40.0, head, 12.5, BOLD, pal.muted, Align::Left);
    f.hline(x, y + head, w);
    let mut cy = y + head + 10.0;
    for (k, line) in lines.iter().enumerate() {
        f.p.text(line, x + 14.0, cy + k as f32 * 19.0, w - 28.0, 19.0, 13.0, SANS, pal.muted, Align::Left);
    }
    cy += note_h + 10.0;
    let half = ((w - 28.0 - 8.0) / 2.0).floor();
    f.field((x + 14.0, cy, half, 40.0), Field::Webinar(0), &l.webinar[0], "Nome", 14.5, false);
    f.field((x + 14.0 + half + 8.0, cy, w - 28.0 - half - 8.0, 40.0), Field::Webinar(1), &l.webinar[1], "Cognome", 14.5, false);
    cy += 48.0;
    f.field((x + 14.0, cy, w - 28.0, 40.0), Field::Webinar(2), &l.webinar[2], "Email", 14.5, false);
    h
}

fn switch_group(f: &mut Frame, x: f32, y: f32, w: f32, title: &str, color: Rgb, rows: &[(&str, &str, bool, LinkFlag)]) -> f32 {
    let pal = f.pal;
    let c = f.lift(color);
    let head = 30.0;
    let body: f32 = rows.iter().map(|r| switch_h(f, r.0, r.1, w - 28.0)).sum();
    let h = head + body;
    f.p.rrect(x, y, w, h, 14.0, Some(pal.surface), Some((pal.border, 1.5)));
    f.p.push_clip(x, y, w, head);
    f.p.rrect(x, y, w, h, 14.0, Some(pal.alt), Some((pal.border, 1.5)));
    f.p.pop_clip();
    f.p.circle(x + 16.0, y + head / 2.0, 4.0, Some(c), None);
    f.p.text(&crate::i18n::tr(title).to_uppercase(), x + 28.0, y, w - 40.0, head, 12.5, BOLD, pal.muted, Align::Left);
    let mut cy = y + head;
    for (t, n, on, which) in rows {
        f.hline(x, cy, w);
        cy += switch_row_ex(f, x + 14.0, cy, w - 28.0, t, n, *on, Act::LinkFlag(false, *which), false);
    }
    h
}

/// Un interruttore con il suo nome e una riga che spiega; `line` dice se sotto ci va il filo.
#[allow(clippy::too_many_arguments)]
fn switch_row_ex(f: &mut Frame, x: f32, y: f32, w: f32, title: &str, note: &str, on: bool, act: Act, line: bool) -> f32 {
    let pal = f.pal;
    let tw = w - 68.0;
    let lines = f.p.wrap_lines(&crate::i18n::tr(title), 15.0, SEMI, tw, 2);
    let h = switch_h(f, title, note, w);
    let text_h = lines.len() as f32 * 20.0;
    let top = if note.is_empty() { y + (h - text_h) / 2.0 } else { y + 6.0 };
    for (i, l) in lines.iter().enumerate() {
        f.p.text(l, x, top + i as f32 * 20.0, tw, 20.0, 15.0, SEMI, pal.text, Align::Left);
    }
    if !note.is_empty() {
        f.text(note, x, top + text_h + 2.0, tw, 20.0, 13.0, SANS, pal.muted);
    }
    f.switch(x + w - 52.0, y + (h - 28.0) / 2.0, 52.0, 28.0, on, act.clone(), None);
    f.hit((x, y, w - 60.0, h), act);
    if line {
        f.p.fill_a(x, y + h, w, 1.0, pal.border, 1.0);
    }
    h + if line { 1.0 } else { 0.0 }
}

/// L'altezza di una riga con interruttore: il titolo può andare a capo su due righe.
fn switch_h(f: &mut Frame, title: &str, note: &str, w: f32) -> f32 {
    let n = f.p.wrap_lines(&crate::i18n::tr(title), 15.0, SEMI, w - 68.0, 2).len().max(1) as f32;
    if note.is_empty() {
        (n * 20.0 + 26.0).max(46.0)
    } else {
        n * 20.0 + 38.0
    }
}

// ---------------------------------------------------------------------------------------------
// Firma

/// Firma e verifica: la pagina di Cedro (documenti, chiavetta, verifica) su una scheda chiara grande
/// quanto la zona di lavoro, come in Cedro 4 Labs.
fn firma(f: &mut Frame, app: &App, area: R) {
    let pal = f.pal;
    f.p.rrect(area.0, area.1, area.2, area.3, 14.0, Some(pal.work), None);
    let (deep, bright) = colors(app);
    // Una fascia del colore della pagina in alto, perché si veda dove si è.
    f.p.push_clip(area.0, area.1, area.2, 6.0);
    f.p.rrect_vgrad(area.0, area.1, area.2, 20.0, 14.0, bright, deep);
    f.p.pop_clip();
    let r = (area.0 + 28.0, area.1 + 22.0, area.2 - 56.0, area.3 - 40.0);
    let _ = ICON_KEY;
    super::firma_page(f, app, r, f.simple);
}
