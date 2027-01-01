//! L'organizzatore delle pagine (scheda «Pagine»: Organizza, Inserisci, Estrai, Dividi, Unisci): al centro tutte le
//! pagine in griglia, girate come usciranno. Clic per sceglierle, trascinate per spostarle; sopra la barra con
//! Ruota, Duplica, Estrai, Elimina; su ogni pagina i pulsantini per girarla o toglierla. Con «Dividi» le forbici
//! mostrano dove si taglia.

use super::pdfeditor::{forte, icons, E, WHITE};
use crate::pdfmod::pages::Src;
use crate::pdfmod::Edit;
use crate::ui::core::{Act, Frame, HitKind, Scroll, BOLD, R, SEMI};
use crate::ui::gfx::{Align as TA, Fit};
use crate::ui::impostazioni::giu;
use crate::ui::model::App;
use crate::ui::pdfedact::EdAct;
use crate::ui::pdfedwork::SplitBy;
use crate::ui::pdfeditor::{PdfEd, Tool};
use crate::ui::theme::{mix, pulito, se, va, velo};

const BAR: f32 = 54.0;
const GAP: f32 = 26.0;

/// Un pulsante della barra (icona e scritta); restituisce la sua larghezza.
fn bar_button(f: &mut Frame, e: E, x: f32, y: f32, icon: &str, label: &str, act: EdAct, enabled: bool, danger: bool, short: bool) -> f32 {
    let w = if short { 38.0 } else { f.measure(label, 12.5, BOLD) + 44.0 };
    let r = (x, y, w, 34.0);
    let act = Act::Ed(act);
    let t = f.hover_t(&act, enabled);
    let base = if danger { (0xE0, 0x3C, 0x48) } else { velo() };
    if pulito() && enabled {
        f.p.shadow(r.0, r.1, r.2, r.3, 8.0, 5.0, 0.22, 2.0);
        f.p.rrect(r.0, r.1, r.2, r.3, 8.0, Some(WHITE), None);
    }
    f.p.rrect_a(r.0, r.1, r.2, r.3, 8.0, base, va(if enabled { 0.07 + 0.08 * t } else { 0.03 }));
    f.p.rrect(r.0, r.1, r.2, r.3, 8.0, None, Some((mix(e.e1, base, if enabled { 0.25 } else { 0.1 }), 1.0)));
    let c = if !enabled { mix(e.ink, e.e2, 0.5) } else if danger { se((0xFF, 0x9A, 0xA2), (0xB8, 0x26, 0x32)) } else { forte(e) };
    f.p.icon(icon, r.0 + 10.0, r.1 + 8.0, 18.0, c);
    if !short {
        f.p.text(label, r.0 + 34.0, r.1, r.2 - 40.0, r.3, 12.5, BOLD, c, TA::Left);
    }
    if enabled {
        f.focus_ring(r, 8.0, &act);
        f.hit(r, act);
    }
    w
}

/// Un pulsantino tondo sopra una pagina.
fn chip(f: &mut Frame, e: E, x: f32, y: f32, icon: &str, act: EdAct, danger: bool) {
    let act = Act::Ed(act);
    let t = f.hover_t(&act, true);
    // Nei temi puliti la pagina scelta è già rossa come l'editor: il cestino resta bianco col segno rosso, e non si confonde.
    let rosso = (0xC8, 0x32, 0x3C);
    let pieno = danger && (!pulito() || t > 0.5);
    let fill = if pieno { mix(rosso, WHITE, 0.15 * t) } else { se(mix((0x2A, 0x22, 0x3A), (0x4A, 0x3E, 0x66), t), giu(WHITE, 0.7 * t)) };
    f.p.shadow(x, y, 28.0, 28.0, 14.0, 8.0, 0.5, 3.0);
    f.p.circle(x + 14.0, y + 14.0, 14.0, Some(fill), Some((if pieno { mix(fill, WHITE, 0.3) } else { mix(fill, velo(), if pulito() { 0.22 } else { 0.3 }) }, 1.0)));
    f.p.icon(icon, x + 6.0, y + 6.0, 16.0, if pieno { WHITE } else if danger { rosso } else { forte(e) });
    f.hit((x, y, 28.0, 28.0), act);
}

pub(super) fn organizer(f: &mut Frame, app: &App, ed: &PdfEd, e: E, r: R) {
    let n = ed.page_count();
    let ns = ed.pr.psel.len();
    // La barra in alto.
    let bar = (r.0, r.1, r.2, BAR);
    f.p.rrect_vgrad(bar.0, bar.1, bar.2, bar.3, 0.0, se(mix(e.e2, WHITE, 0.06), mix(e.e2, WHITE, 0.6)), se(giu(e.e2, 0.10), mix(e.e2, WHITE, 0.3)));
    f.p.fill(bar.0, bar.1 + BAR - 1.0, bar.2, 1.0, mix(e.e2, velo(), 0.10));
    let title = if ns == 0 { "Clic per scegliere una o più pagine".to_string() } else if ns == 1 { "1 pagina scelta".to_string() } else { format!("{ns} pagine scelte") };
    let by = r.1 + 10.0;
    let all = if ns == n { "Nessuna" } else { "Tutte" };
    // In una zona molto stretta (il telefono) anche il titolo lascia posto ai pulsanti: resta il numero delle scelte.
    let icone = 5.0 * 38.0 + 4.0 * 8.0 + 16.0 + f.measure(all, 12.5, BOLD) + 44.0;
    let title = if 18.0 + f.measure(&title, 13.5, BOLD) + 24.0 + icone > r.2 - 12.0 { if ns == 0 { String::new() } else { ns.to_string() } } else { title };
    f.p.text(&title, r.0 + 18.0, r.1, 260.0, BAR, 13.5, BOLD, forte(e), TA::Left);
    let mut x = r.0 + 18.0 + if title.is_empty() { -6.0 } else { f.measure(&title, 13.5, BOLD) + 24.0 };
    let one = ns > 0;
    let labels = ["Ruota a sinistra", "Ruota a destra", "Duplica", "Estrai", "Elimina", all];
    let full: f32 = labels.iter().map(|l| f.measure(l, 12.5, BOLD) + 44.0).sum::<f32>() + 5.0 * 8.0 + 8.0;
    // Se la zona è stretta restano le icone (la scritta compare nel pannello a destra).
    let short = x + full > r.0 + r.2 - 12.0;
    x += bar_button(f, e, x, by, icons::ROT_L, labels[0], EdAct::OrgRotate(None, 3), one, false, short) + 8.0;
    x += bar_button(f, e, x, by, icons::ROT_R, labels[1], EdAct::OrgRotate(None, 1), one, false, short) + 8.0;
    x += bar_button(f, e, x, by, icons::DUP, labels[2], EdAct::OrgDup, one, false, short) + 8.0;
    x += bar_button(f, e, x, by, icons::PG_EXT, labels[3], EdAct::OrgExtract, one, false, short) + 8.0;
    x += bar_button(f, e, x, by, crate::ui::assets::TRASH, labels[4], EdAct::OrgDelete(None), one && ns < n, true, short) + 16.0;
    let _ = bar_button(f, e, x, by, icons::PG_ORG, all, EdAct::OrgAll, true, false, false);

    // La griglia.
    let cv = (r.0, r.1 + BAR, r.2, r.3 - BAR);
    let tw = ed.pr.thumb_w;
    let cell_w = tw + GAP;
    let cols = (((cv.2 - 2.0 * GAP + GAP) / cell_w).floor() as usize).max(1);
    let left = cv.0 + (cv.2 - (cols as f32 * cell_w - GAP)) / 2.0;
    let box_h = tw * 1.42;
    let row_h = box_h + 40.0;
    let rows = n.div_ceil(cols) + 1;
    let content_h = rows as f32 * row_h + 24.0;
    let off = f.ui.scroll(Scroll::EdPage).clamp(0.0, (content_h - cv.3).max(0.0));
    let from_hits = f.hits.len();
    f.p.push_clip(cv.0, cv.1, cv.2, cv.3);
    let mut cells: Vec<(usize, R)> = Vec::new();
    let mut wanted = Vec::new();
    let cuts: Vec<bool> = match (ed.tool, ed.pr.split) {
        (Tool::PgSplit, SplitBy::Every(k)) => (0..n).map(|i| (i + 1) % k.max(1) == 0 && i + 1 < n).collect(),
        _ => vec![false; n],
    };
    let drag = ed.pr.org.filter(|o| o.moved);
    for p in 0..=n {
        let (row, col) = (p / cols, p % cols);
        let cx = left + col as f32 * cell_w;
        let cy = cv.1 + 18.0 + row as f32 * row_h - off;
        if cy + row_h < cv.1 || cy > cv.1 + cv.3 {
            if p < n {
                cells.push((p, (cx, cy, tw, box_h)));
            }
            continue;
        }
        if p == n {
            // In fondo: «Pagina vuota».
            let act = Act::Ed(EdAct::OrgAddBlank);
            let t = f.hover_t(&act, true);
            let b = (cx, cy, tw, box_h);
            f.p.rrect_a(b.0, b.1, b.2, b.3, 6.0, WHITE, if pulito() { 0.45 + 0.35 * t } else { 0.03 + 0.05 * t });
            f.p.rrect_line(b.0, b.1, b.2, b.3, 6.0, mix(e.e2, velo(), 0.3 + 0.2 * t), 1.5, 1.0, Some((6.0, 5.0)));
            f.p.icon(icons::PLUS, b.0 + b.2 / 2.0 - 14.0, b.1 + b.3 / 2.0 - 24.0, 28.0, mix(e.e2, velo(), 0.7));
            f.p.text("Pagina vuota", b.0, b.1 + b.3 / 2.0 + 10.0, b.2, 22.0, 12.5, BOLD, mix(e.e2, velo(), 0.7), TA::Center);
            f.hit(b, act);
            break;
        }
        let (pw, ph) = ed.size_of(p);
        let (w, h) = if pw >= ph { (tw, tw * ph / pw.max(1.0)) } else { ((box_h * pw / ph.max(1.0)).min(tw), (box_h * pw / ph.max(1.0)).min(tw) * ph / pw.max(1.0)) };
        let img = (cx + (tw - w) / 2.0, cy + (box_h - h) / 2.0, w, h);
        cells.push((p, (cx, cy, tw, box_h)));
        let on = ed.pr.psel.contains(&p);
        let dragged = drag.is_some_and(|o| o.from == p || (ed.pr.psel.contains(&o.from) && on));
        let act = Act::Ed(EdAct::OrgCard(p));
        let hot = f.hovered(&act);
        if on {
            f.p.rrect(cx - 8.0, cy - 8.0, tw + 16.0, box_h + 36.0, 10.0, Some(se(mix(e.e2, e.acc, 0.18), mix(e.acc, WHITE, 0.88))), Some((e.acc, 2.0)));
        } else if hot {
            f.p.rrect_a(cx - 8.0, cy - 8.0, tw + 16.0, box_h + 36.0, 10.0, velo(), va(0.05));
        }
        f.p.shadow(img.0, img.1, img.2, img.3, 2.0, 12.0, 0.6, 5.0);
        f.p.rrect(img.0, img.1, img.2, img.3, 2.0, Some(WHITE), None);
        match ed.thumbs.get(&p) {
            Some((rev, im)) => {
                f.p.image(im, img.0, img.1, img.2, img.3, 2.0, Fit::Contain);
                if *rev != ed.rev {
                    wanted.push(p);
                }
            }
            None => {
                if !matches!(ed.view_ref(p).src, Src::Blank(..)) {
                    f.spinner(img.0 + img.2 / 2.0, img.1 + img.3 / 2.0, 10.0, (0x88, 0x88, 0x99));
                    f.animating = true;
                }
                wanted.push(p);
            }
        }
        if dragged {
            f.p.rrect_a(img.0, img.1, img.2, img.3, 2.0, e.e2, 0.6);
        }
        // Il numero, e da dove viene la pagina.
        let pr = ed.view_ref(p);
        let mut label = (p + 1).to_string();
        let src = match pr.src {
            Src::Blank(..) if ed.edits.iter().any(|x| matches!(x, Edit::Image { page, .. } if *page == p)) => " immagine".to_string(),
            Src::Blank(..) => " vuota".to_string(),
            Src::File(fi, _) => format!(" · {}", crate::i18n::lit(&ed.pr.file_names.get(fi).map(|n| n.trim_end_matches(".pdf").chars().take(14).collect::<String>()).unwrap_or_default())),
            Src::Orig(_) => String::new(),
        };
        label.push_str(&src);
        let deg = pr.rot.rem_euclid(4) * 90;
        if deg != 0 {
            label.push_str(&format!(" · {deg}°"));
        }
        f.p.text(&crate::i18n::lit(&label), cx - 6.0, cy + box_h + 4.0, tw + 12.0, 22.0, 12.5, if on { BOLD } else { SEMI }, if on { forte(e) } else { se((0xCF, 0xC6, 0xDC), e.muted) }, TA::Center);
        f.hit_kind((cx - 8.0, cy - 8.0, tw + 16.0, box_h + 36.0), act, HitKind::Slider);
        // La spunta in alto a sinistra aggiunge o toglie la pagina da quelle scelte (il clic sulla pagina sceglie solo lei).
        if (hot || on || ns > 0) && drag.is_none() {
            let (bx, by) = (img.0 + 6.0, img.1 + 6.0);
            let tact = Act::Ed(EdAct::OrgToggle(p));
            let t = f.hover_t(&tact, true);
            f.p.shadow(bx, by, 24.0, 24.0, 12.0, 6.0, 0.4, 2.0);
            if on {
                f.p.circle(bx + 12.0, by + 12.0, 12.0, Some(e.acc), Some((mix(e.acc, WHITE, 0.4), 1.0)));
                f.p.icon(crate::ui::assets::CHECK, bx + 5.0, by + 5.0, 14.0, WHITE);
            } else {
                f.p.circle(bx + 12.0, by + 12.0, 12.0, Some(se(mix((0x2A, 0x22, 0x3A), (0x4A, 0x3E, 0x66), t), giu(WHITE, 0.7 * t))), Some((mix(e.acc, WHITE, 0.5), 1.5)));
            }
            f.hit((bx, by, 24.0, 24.0), tact);
        }
        if (hot || on) && drag.is_none() {
            let y0 = img.1 + 6.0;
            let x1 = img.0 + img.2 - 6.0;
            chip(f, e, x1 - 92.0, y0, icons::ROT_L, EdAct::OrgRotate(Some(p), 3), false);
            chip(f, e, x1 - 60.0, y0, icons::ROT_R, EdAct::OrgRotate(Some(p), 1), false);
            if n > 1 {
                chip(f, e, x1 - 28.0, y0, crate::ui::assets::TRASH, EdAct::OrgDelete(Some(p)), true);
            }
        }
        if cuts.get(p).copied().unwrap_or(false) {
            let sx = cx + tw + GAP / 2.0;
            f.p.fill(sx - 1.0, cy - 4.0, 2.0, box_h + 8.0, (0xF2, 0xB6, 0x31));
            f.p.circle(sx, cy + box_h / 2.0, 13.0, Some((0xF2, 0xB6, 0x31)), None);
            f.p.icon(icons::CUT, sx - 8.0, cy + box_h / 2.0 - 8.0, 16.0, (0x2A, 0x1E, 0x00));
        }
    }
    // Dove cade la pagina trascinata, e lei che segue il mouse.
    if let Some(o) = drag {
        let to = crate::ui::pdfedact::org_drop_index(&cells, o.at.0, o.at.1);
        let at = if to < n { cells.iter().find(|c| c.0 == to).map(|c| (c.1 .0 - GAP / 2.0, c.1 .1)) } else { cells.last().map(|c| (c.1 .0 + c.1 .2 + GAP / 2.0, c.1 .1)) };
        if let Some((lx, ly)) = at {
            f.p.rrect(lx - 2.0, ly - 6.0, 4.0, box_h + 12.0, 2.0, Some(e.acc), None);
        }
        if let Some(im) = ed.thumbs.get(&o.from) {
            let (pw, ph) = ed.size_of(o.from);
            let w = tw * 0.7;
            let h = w * ph / pw.max(1.0);
            f.p.shadow(o.at.0 - w / 2.0, o.at.1 - h / 2.0, w, h, 2.0, 18.0, 0.7, 8.0);
            f.p.image(&im.1, o.at.0 - w / 2.0, o.at.1 - h / 2.0, w, h, 2.0, Fit::Contain);
            let k = if ed.pr.psel.contains(&o.from) { ed.pr.psel.len() } else { 1 };
            if k > 1 {
                f.p.circle(o.at.0 + w / 2.0, o.at.1 - h / 2.0, 13.0, Some(e.acc), None);
                f.p.text(&k.to_string(), o.at.0 + w / 2.0 - 13.0, o.at.1 - h / 2.0 - 13.0, 26.0, 26.0, 12.5, BOLD, e.on_acc, TA::Center);
            }
        }
        f.animating = true;
    }
    f.p.pop_clip();
    super::pdfeditor::clip_hits(f, from_hits, cv);
    {
        let mut lay = ed.lay.borrow_mut();
        lay.org_cells = cells;
        lay.thumbs.extend(wanted);
        lay.canvas = cv;
        lay.content_h = content_h;
    }
    f.scrollbar(cv, Scroll::EdPage, content_h);
    crate::ui::views::notice(f, app, (cv.0 + 20.0, cv.1 + cv.3 - 62.0, (cv.2 - 40.0).min(720.0), 44.0), 14.0);
}
