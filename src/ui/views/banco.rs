//! Tema 4, «Banco di lavoro»: scuro, attività in alto, categorie a sinistra, tabella dei file con
//! operazione e stato, ispettore a destra e piede con la destinazione e l'avanzamento complessivo.
//! Misure dalla tavola 04 (1536×1024): la tabella si allarga, il resto resta fermo.

use super::*;
use crate::ui::core::Scroll;
use crate::ui::model::FileState;
use crate::ui::gfx::Rgb;

const BAR: f32 = 80.0;
const NAV_W: f32 = 216.0;
const INSP_W: f32 = 462.0;
const FOOT: f32 = 136.0;

fn top_bar(f: &mut Frame, app: &App) {
    let pal = f.pal;
    f.p.fill(0.0, 0.0, f.w, BAR, pal.bg);
    f.caption((0.0, 0.0, f.w, BAR));
    f.hline(0.0, BAR - 1.0, f.w);
    f.brand(20.0, 17.0, 46.0, 30.0, 14.0, None);
    f.vline(188.0, 24.0, 34.0);
    let mut x = 204.0;
    // La linea sotto l'attività scelta scivola dalla vecchia alla nuova (posizione, larghezza, colore).
    let mut lines: Vec<(f32, f32, Rgb)> = Vec::new();
    for a in Activity::ALL {
        let on = app.activity == a;
        let size = if on { 25.0 } else { 18.0 };
        let tw = f.measure(a.name(), size, if on { SEMI } else { SANS });
        let isz = if on { 0.0 } else { 30.0 };
        let w = tw + isz + if on { 0.0 } else { 14.0 } + 34.0;
        let r = (x, 0.0, w, BAR - 1.0);
        let act = Act::Activity(a);
        let t = f.hover_t(&act, !on);
        f.hover_fill(r, 0.0, pal.alt, 0.6 * t);
        let c = if on { pal.text } else { mix(pal.text, pal.muted, 0.35) };
        // Ogni attività ha il suo colore: l'icona e la linea sotto quella scelta.
        let ac = f.act_color(a);
        let mut tx = x + 17.0;
        if !on {
            let ip = f.icon_t(&act, true);
            f.icon_live(a.icon(), tx, 25.0, 30.0, ac, ip);
            tx += isz + 14.0;
        }
        f.text(a.name(), tx, 0.0, tw + 6.0, BAR - 3.0, size, if on { SEMI } else { SANS }, c);
        lines.push((x + 6.0, w - 12.0, ac));
        f.focus_ring(r, 4.0, &act);
        f.hit(r, act);
        x += w + 12.0;
    }
    let cur = Activity::ALL.iter().position(|a| *a == app.activity).unwrap_or(0);
    let at = f.glide(&Act::Activity(Activity::Convert), cur as f32).clamp(0.0, (lines.len() - 1) as f32);
    let (i0, i1) = (at.floor() as usize, at.ceil() as usize);
    let k = at - i0 as f32;
    let (a, b) = (lines[i0], lines[i1]);
    f.p.rrect(a.0 + (b.0 - a.0) * k, BAR - 5.0, a.1 + (b.1 - a.1) * k, 4.0, 2.0, Some(mix(a.2, b.2, k)), None);
    f.window_controls(f.w, 0.0, 48.0, pal.text, pal.alt);
    // Annulla e Ripeti, accanto ai pulsanti della finestra: per quel che si vede (come Ctrl+Z e Ctrl+Y).
    // «Segnala un problema»: la piastrella corallo accanto ai pulsanti della finestra.
    let sx = f.w - 3.0 * 46.0 - 16.0 - 24.0;
    crate::ui::segnala::icon_button(f, sx, 26.0);
    super::undo_arrows(f, app, sx - 34.0, 26.0, pal.text, pal.alt);
}

fn categories(f: &mut Frame, app: &App, bottom: f32) {
    let pal = f.pal;
    f.p.fill(0.0, BAR, NAV_W, bottom - BAR, pal.bg);
    f.vline(NAV_W - 1.0, BAR, bottom - BAR);
    // Il riquadro della categoria scelta scivola dalla vecchia alla nuova prendendone il colore.
    if app.activity == Activity::Convert {
        let cats = &conversioni::CATEGORIES[..conversioni::CATEGORIE_CEDRO];
        let at = f.glide(&Act::Category(usize::MAX), app.category as f32).clamp(0.0, (cats.len() - 1) as f32);
        let (i0, i1) = (at.floor() as usize, at.ceil() as usize);
        let k = at - i0 as f32;
        let kc = mix(f.kind_color(cats[i0].kind), f.kind_color(cats[i1].kind), k);
        let y = BAR + 20.0 + at * 62.0;
        f.p.rrect(-8.0, y, NAV_W - 6.0 + 8.0, 56.0, 8.0, Some(mix(kc, pal.bg, 0.8)), None);
        f.p.rrect(0.0, y + 12.0, 5.0, 32.0, 2.5, Some(kc), None);
    }
    for (i, cat) in conversioni::CATEGORIES.iter().take(conversioni::CATEGORIE_CEDRO).enumerate() {
        let y = BAR + 20.0 + i as f32 * 62.0;
        let on = i == app.category && app.activity == Activity::Convert;
        let act = Act::Category(i);
        let r = (0.0, y, NAV_W - 6.0, 56.0);
        // Ogni tipo di file ha il suo colore: piastrella, fondo e linea della scheda scelta.
        let kc = f.kind_color(cat.kind);
        let t = f.hover_t(&act, !on);
        f.hover_fill((r.0 - 8.0, r.1, r.2 + 8.0, r.3), 8.0, pal.alt, t);
        let lift = crate::ui::anim::back_out(f.icon_t(&act, true)) * 2.0;
        f.tile(20.0, y + 10.0 - lift, 36.0, super::category_icon(cat.kind), kc, on);
        f.text(cat.name, 72.0, y, 118.0, 56.0, 19.0, if on { SEMI } else { SANS }, pal.text);
        let count = app.files.iter().filter(|x| !x.voice_only && x.kind == cat.kind).count();
        if count > 0 && !on {
            f.p.circle(NAV_W - 28.0, y + 28.0, 4.5, Some(kc), None);
        }
        f.focus_ring(r, 8.0, &act);
        f.hit(r, act);
    }
}

fn state_cell(f: &mut Frame, file: &crate::ui::model::FileItem, x: f32, y: f32, h: f32, size: f32) {
    let c = f.state_color(file.state);
    f.state_icon(file.state, x + 17.0, y + h / 2.0, 15.0);
    let word = Frame::state_word(file.state);
    f.text(word, x + 46.0, y, 200.0, h, size, SANS, c);
}

fn table(f: &mut Frame, app: &App, r: R, simple: bool) {
    let pal = f.pal;
    f.card(r, 4.0);
    f.p.fill(r.0 + 1.0, r.1 + 1.0, r.2 - 2.0, 47.0, mix(pal.alt, pal.surface, 0.55));
    let visible = app.visible();
    let all = !visible.is_empty() && visible.iter().all(|&i| app.files[i].checked);
    let stat_w = if simple { 360.0 } else { 232.0 };
    let op_w = if simple { 0.0 } else { 168.0 };
    let col_stat = r.0 + r.2 - stat_w;
    let col_op = col_stat - op_w;
    f.checkbox(r.0 + 14.0, r.1 + 13.0, 22.0, all, Some(Act::CheckAll));
    f.vline(r.0 + 52.0, r.1 + 1.0, 47.0);
    f.text("File", r.0 + 66.0, r.1, 100.0, 48.0, 17.0, SANS, pal.text);
    f.icon("M6 15l6-6 6 6", r.0 + 108.0, r.1 + 12.0, 24.0, pal.text);
    if !simple {
        f.vline(col_op, r.1 + 1.0, 47.0);
        f.text("Operazione", col_op + 16.0, r.1, 140.0, 48.0, 17.0, SANS, pal.text);
    }
    f.vline(col_stat, r.1 + 1.0, 47.0);
    f.text("Stato", col_stat + 16.0, r.1, 140.0, 48.0, 17.0, SANS, pal.text);
    f.hline(r.0, r.1 + 48.0, r.2);
    if visible.is_empty() {
        super::drop_zone(f, app, (r.0 + 24.0, r.1 + 72.0, r.2 - 48.0, (r.3 - 96.0).max(120.0)), true);
        return;
    }
    let rh = if simple { 106.0 } else { 90.0 };
    let body = (r.0 + 1.0, r.1 + 49.0, r.2 - 2.0, r.3 - 50.0);
    let op = if super::is_tool(app) { app.action_label().to_string() } else { super::action_title(app, false) };
    super::scrolled(f, body, Scroll::Queue, |f| {
        for (n, &i) in visible.iter().enumerate() {
            let y = body.1 + n as f32 * rh;
            if !f.p.shows_y(y, rh) {
                continue;
            }
            let file = &app.files[i];
            if file.state == FileState::Running {
                f.p.fill_a(r.0 + 1.0, y, r.2 - 2.0, rh, pal.primary, 0.12);
            } else if app.selected == Some(i) {
                f.p.fill_a(r.0 + 1.0, y, r.2 - 2.0, rh, pal.primary, 0.07);
            }
            f.hit((r.0, y, r.2, rh), Act::Select(i));
            f.hline(r.0, y + rh - 1.0, r.2);
            f.checkbox(r.0 + 14.0, y + rh / 2.0 - 11.0, 22.0, file.checked, Some(Act::Check(i)));
            let (tw, th) = if simple { (106.0, 80.0) } else { (70.0, 62.0) };
            f.thumb(app, i, (r.0 + 64.0, y + (rh - th) / 2.0, tw, th), 4.0);
            let tx = r.0 + 64.0 + tw + 20.0;
            let w = (col_op - tx - 12.0).max(80.0);
            if simple {
                f.text(&file.name(), tx, y, if op_w == 0.0 { col_stat - tx - 12.0 } else { w }, rh, 22.0, SANS, pal.text);
            } else {
                super::file_name(f, app, i, tx, y + 14.0, w, 30.0, 19.0, SANS, pal.text);
                let (size, extra) = super::file_meta(app, i);
                let meta = [size, extra].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  ");
                f.text(&meta, tx, y + 46.0, w, 26.0, 16.0, SANS, pal.muted);
                f.vline(col_op, y, rh);
                f.text(&op, col_op + 16.0, y, op_w - 20.0, rh, 18.0, SANS, pal.text);
            }
            f.row_bar(file, tx, y + rh - 14.0, w, 5.0);
            f.vline(col_stat, y, rh);
            state_cell(f, file, col_stat + 14.0, y, rh, if simple { 22.0 } else { 18.0 });
            if file.state == FileState::Failed || file.state == FileState::Done {
                let note = file.message.clone();
                if !simple && !note.is_empty() {
                    f.text(&note, col_stat + 60.0, y + rh - 30.0, stat_w - 70.0, 22.0, 13.0, SANS, pal.muted);
                }
            }
            if let Some(o) = &file.output {
                f.hit((col_stat, y, stat_w, rh), Act::OpenPath(o.clone()));
            }
        }
        visible.len() as f32 * rh
    });
}

/// L'ispettore: formato, qualità, opzioni e, sotto, gli strumenti della categoria.
fn inspector(f: &mut Frame, app: &App, r: R) {
    let pal = f.pal;
    f.p.fill(r.0, r.1, r.2, r.3, pal.bg);
    f.vline(r.0, r.1, r.3);
    let cat = &conversioni::CATEGORIES[app.category];
    f.tile(r.0 + 26.0, r.1 + 20.0, 42.0, super::category_icon(cat.kind), f.kind_color(cat.kind), true);
    f.text(&format!("Impostazioni {}", cat.name.to_lowercase()), r.0 + 84.0, r.1 + 16.0, r.2 - 100.0, 50.0, 25.0, SEMI, pal.text);
    let body = (r.0 + 1.0, r.1 + 80.0, r.2 - 2.0, r.3 - 90.0);
    let (x, w) = (r.0 + 28.0, r.2 - 56.0);
    super::scrolled(f, body, Scroll::Inspector, |f| {
        let mut y = body.1 + 6.0;
        y += super::options_panel(f, app, x, y, w, OPT_STD, true) + 6.0;
        let tools = app.tools();
        if !tools.is_empty() {
            f.hline(x, y, w);
            y += 22.0;
            let hw = f.measure("Strumenti", 19.0, SEMI).ceil() + 10.0;
            f.text("Strumenti", x, y, hw, 32.0, 19.0, SEMI, pal.text);
            f.text("(al posto della conversione)", x + hw, y + 3.0, w - hw, 28.0, 15.0, SANS, pal.muted);
            y += 44.0;
            let home_id = app.default_action(false);
            let home = conversioni::formats(app.kind()).iter().find(|s| s.id == home_id).map(|s| s.id).unwrap_or("");
            for t in &tools {
                let on = app.action == t.id;
                let act = Act::Action(if on { home } else { t.id });
                f.checkbox(x, y + 2.0, 24.0, on, None);
                f.text(t.label, x + 40.0, y, w - 44.0, 28.0, 17.0, SANS, pal.text);
                f.hit((x - 6.0, y - 4.0, w + 6.0, 36.0), act);
                y += 42.0;
            }
        }
        y - body.1 + 20.0
    });
}

fn footer(f: &mut Frame, app: &App, y: f32, simple: bool) {
    let pal = f.pal;
    f.p.fill(0.0, y, f.w, f.h - y, pal.bg);
    f.hline(0.0, y, f.w);
    let go = (f.w - 24.0 - 252.0, y + 36.0, 252.0, 60.0);
    let (done, total) = app.job.as_ref().map(|j| (j.done, j.total)).unwrap_or((0, app.targets().len()));
    // Avanzamento complessivo: file finiti sul totale, non una stima.
    let prog_w = (go.0 - 30.0 - 24.0 - if simple { 460.0 } else { 0.0 }).clamp(200.0, 360.0);
    let px = if simple { 24.0 } else { go.0 - 30.0 - prog_w };
    if !simple {
        f.vline(px - 18.0, y + 20.0, 76.0);
    }
    let head = if app.busy() || done > 0 { format!("{done} di {total} completati") } else { format!("{total} file pronti") };
    if simple {
        f.text(&head, px, y + 20.0, prog_w, 34.0, 22.0, SANS, pal.text);
    } else {
        f.text("Progresso complessivo", px, y + 20.0, prog_w, 24.0, 16.0, SEMI, pal.text);
        f.text(&head, px, y + 52.0, prog_w, 26.0, 18.0, SANS, pal.text);
    }
    let by = y + if simple { 70.0 } else { 88.0 };
    let bw = prog_w - 56.0;
    f.p.rrect(px, by, bw, 8.0, 4.0, Some(pal.alt), None);
    let p = app.progress().unwrap_or(0.0).clamp(0.0, 1.0);
    f.p.rrect(px, by, (bw * p).max(if p > 0.0 { 8.0 } else { 0.0 }), 8.0, 4.0, Some(pal.primary), None);
    if app.busy() {
        f.text(&format!("{}%", (p * 100.0).round() as u32), px + bw + 14.0, by - 12.0, 52.0, 30.0, 17.0, SANS, pal.text);
    }
    if simple {
        let mx = px + prog_w + 40.0;
        let line = super::summary_line(app);
        f.icon(ic::COPY, mx, y + 52.0, 28.0, pal.muted);
        f.text(&line, mx + 40.0, y + 36.0, go.0 - mx - 60.0, 60.0, 16.0, SANS, pal.text);
    } else {
        // Destinazione e «se esiste già».
        let right = px - 36.0;
        let ex_w = 245.0;
        let ex_x = right - ex_w;
        f.vline(ex_x - 16.0, y + 20.0, 76.0);
        f.text("In caso di file già esistente", ex_x, y + 20.0, ex_w, 24.0, 16.0, SEMI, pal.text);
        super::exists_select(f, app, (ex_x, y + 52.0, ex_w, 44.0), 17.0);
        let dw = ex_x - 34.0 - 24.0;
        f.text("Cartella di destinazione", 24.0, y + 20.0, dw, 24.0, 16.0, SEMI, pal.text);
        let browse = (f.measure("Sfoglia…", 17.0, SANS) + 36.0).ceil().max(112.0);
        super::dest_select(f, app, (24.0, y + 52.0, (dw - browse - 12.0).max(140.0), 44.0), 17.0);
        f.button((24.0 + (dw - browse - 12.0).max(140.0) + 12.0, y + 52.0, browse, 44.0), "Sfoglia…", None, 17.0, Act::DestPick);
    }
    if app.busy() {
        let r = go;
        f.p.rrect(r.0, r.1, r.2, r.3, 6.0, Some(pal.surface), Some((pal.border, 1.0)));
        f.spinner(r.0 + 40.0, r.1 + r.3 / 2.0, 14.0, pal.primary);
        f.text("Conversione in corso", r.0 + 70.0, r.1, r.2 - 76.0, r.3, 18.0, SANS, pal.muted);
    } else {
        let label = super::go_label(app);
        f.primary(go, &label, Some(super::go_icon(app)), 20.0, Act::Start, !app.targets().is_empty());
    }
    super::go_extras(f, app, go, false);
}

pub fn draw(f: &mut Frame, app: &App) {
    let pal = f.pal;
    let simple = f.simple;
    f.p.clear(pal.work);
    top_bar(f, app);
    if app.activity != Activity::Convert {
        let r = (28.0, BAR + 20.0, f.w - 56.0, f.h - BAR - 36.0);
        match app.activity {
            Activity::Transcribe => transcribe_page(f, app, r, simple),
            Activity::Firma => firma_page(f, app, r, simple),
            Activity::YouTube => links_page(f, app, r, false, simple),
            _ => links_page(f, app, r, true, simple),
        }
        return;
    }
    let foot_y = f.h - FOOT;
    if simple {
        let y = BAR + 34.0;
        // Larghezze dal testo tradotto: «Convertir en», «Konvertieren in», «Converter para» sono più lunghi di «Converti in».
        let lw = f.measure("Converti in", 21.0, SANS).ceil() + 14.0;
        let sx = (30.0 + lw).max(164.0);
        f.text("Converti in", 30.0, y + 8.0, lw, 56.0, 21.0, SANS, pal.text);
        let title = super::action_title(app, true);
        f.select_voce((sx, y + 2.0, 264.0, 56.0), &title, app.action_voce(), 19.0, Act::FormatMenu);
        let bx = sx + 264.0 + 18.0;
        f.button((bx, y + 2.0, 230.0, 58.0), "Aggiungi file", Some(ic::ADD), 20.0, Act::AddFiles);
        let nx = bx + 230.0 + 24.0;
        super::notice(f, app, (nx, y + 4.0, (f.w - nx - 450.0).max(120.0), 54.0), 15.0);
        super::essenziale::mode_switch(f, (f.w - 440.0, y - 6.0, 420.0, 62.0));
        let top = y + 100.0;
        table(f, app, (30.0, top, f.w - 60.0, foot_y - top - 30.0), true);
        super::others_link(f, app, 34.0, foot_y - 28.0, 24.0, 15.0);
    } else {
        categories(f, app, foot_y);
        let ix = f.w - INSP_W;
        inspector(f, app, (ix, BAR, INSP_W, foot_y - BAR));
        let cx = NAV_W + 18.0;
        let cw = ix - cx - 14.0;
        let mut x = cx;
        // Larghezze dal testo tradotto: in tedesco o francese «Aggiungi file» è più lungo.
        let bw = |f: &Frame, label: &str, min: f32| (f.measure(label, 17.0, SEMI) + 23.0 + 14.0 + 24.0).ceil().max(min);
        let w1 = bw(f, "Aggiungi file", 165.0);
        f.primary((x, BAR + 22.0, w1, 44.0), "Aggiungi file", Some(ic::ADD), 17.0, Act::AddFiles, true);
        x += w1 + 12.0;
        let w2 = bw(f, "Aggiungi cartella", 192.0);
        f.button((x, BAR + 22.0, w2, 44.0), "Aggiungi cartella", Some(ic::FOLDER), 17.0, Act::AddFolder);
        x += w2 + 12.0;
        let w3 = bw(f, "Rimuovi", 134.0);
        f.button((x, BAR + 22.0, w3, 44.0), "Rimuovi", Some(ic::TRASH), 17.0, Act::RemoveChecked);
        x += w3;
        let n = app.visible().len();
        let count = format!("{n} file nella coda");
        // Il conteggio sta nello spazio rimasto a destra dei pulsanti: con le finestre strette e i testi
        // lunghi (tedesco) si rimpicciolisce invece di finire sopra «Rimuovi».
        let room = (cx + cw - x - 12.0).clamp(0.0, 220.0);
        let count_w = (f.measure(&count, 17.0, SANS) + 16.0).min(room);
        f.text_r(&count, (cx + cw - room, BAR + 22.0, room, 44.0), 17.0, SANS, pal.text);
        super::notice(f, app, (x + 20.0, BAR + 22.0, (cw - (x + 20.0 - cx) - count_w - 8.0).max(0.0), 44.0), 14.0);
        table(f, app, (cx, BAR + 86.0, cw, foot_y - BAR - 86.0 - 18.0), false);
    }
    footer(f, app, foot_y, simple);
}
