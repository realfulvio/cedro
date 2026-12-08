//! Le proprietà dello strumento in mano, nel foglio chiaro sotto la pagina: le stesse del computer (cosa si
//! mostra per ogni strumento viene da `views::pdfedprops`), con i pezzi rifatti per il dito e i colori chiari
//! dell'anteprima approvata: righe «nome a sinistra, comando a destra», pallini, pillole e interruttori.

use cedro::pdfmod::{form, Align, Color, Edit, FieldKind, FontChoice, MarkKind, ShapeKind};
use cedro::ui::assets as ic;
use cedro::ui::core::{Act, Field, R, BOLD, SANS, SEMI};
use cedro::ui::gfx::{Align as TA, Painter, Weight};
use cedro::ui::pdfedact::{EdAct, EdField};
use cedro::ui::pdfeditor::{PdfEd, Target, Tool, FONTS, INK_COLORS, MARK_COLORS, STAMPS};
use cedro::ui::theme::mix;
use cedro::ui::views::{editor_icons as icons, editor_tool_icon as tool_icon};

pub type Rgb = (u8, u8, u8);

/// Il colore dei titoli sul foglio chiaro (nel codice del computer era il bianco sul pannello scuro).
pub const WHITE: Rgb = (0x1F, 0x1A, 0x26);
/// L'ambra degli avvisi, scurita per leggersi sul chiaro.
pub const AMBER: Rgb = (0xB8, 0x78, 0x0A);
/// Il rosso dei comandi che cancellano (oscura, togli).
const RED: Rgb = (0xD2, 0x2F, 0x3C);

/// I colori del foglio.
#[derive(Clone, Copy)]
pub struct E {
    pub e1: Rgb,
    pub ink: Rgb,
    pub muted: Rgb,
    pub acc: Rgb,
    pub on_acc: Rgb,
    pub ok: Rgb,
}

/// Quello che serve per disegnare il foglio: il pittore, i tocchi registrati e lo stato dei campi.
pub struct Frame<'a, 'b> {
    pub p: &'a mut Painter<'b>,
    /// I tocchi: dove, cosa fa, se è un cursore che si trascina.
    pub hits: Vec<(R, Act, bool)>,
    pub edit: Option<Field>,
    pub caret: usize,
    pub premuto: Option<Act>,
    pub ms: u64,
    pub animating: bool,
}

impl Frame<'_, '_> {
    pub fn hit(&mut self, r: R, act: Act) {
        self.hits.push((r, act, false));
    }
    fn hover_t(&self, act: &Act, enabled: bool) -> f32 {
        if enabled && self.premuto.as_ref() == Some(act) { 1.0 } else { 0.0 }
    }
    fn press_t(&self, act: &Act, enabled: bool) -> f32 {
        self.hover_t(act, enabled)
    }
    fn pressed_rect(r: R, t: f32) -> R {
        let d = 1.5 * t;
        (r.0 + d, r.1 + d, r.2 - 2.0 * d, r.3 - 2.0 * d)
    }
    fn focus_ring(&mut self, _r: R, _rad: f32, _act: &Act) {}
    fn icon(&mut self, d: &str, x: f32, y: f32, size: f32, c: Rgb) {
        self.p.icon(d, x, y, size, c);
    }
    fn para(&mut self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: Weight, c: Rgb, lh: f32, max_lines: usize) -> f32 {
        self.p.text_wrap(s, x, y, w, size, weight, c, size * lh, max_lines)
    }
    fn measure(&self, s: &str, size: f32, weight: Weight) -> f32 {
        self.p.measure(s, size, weight)
    }
    fn spinner(&mut self, cx: f32, cy: f32, r: f32, c: Rgb) {
        self.p.circle(cx, cy, r, None, Some((mix(c, (255, 255, 255), 0.7), r * 0.3)));
        let a = (self.ms % 1000) as f32 / 1000.0 * std::f32::consts::TAU;
        self.p.circle(cx + r * a.cos(), cy + r * a.sin(), r * 0.32, Some(c), None);
        self.animating = true;
    }
    /// Un elenco a tendina: il nome della scelta e la freccetta.
    fn select(&mut self, r: R, label: &str, _icon: Option<&str>, size: f32, act: Act) {
        let on = self.premuto.as_ref() == Some(&act);
        self.p.rrect(r.0, r.1, r.2, r.3, 10.0, Some(if on { (0xEC, 0xE6, 0xF3) } else { (0xF7, 0xF4, 0xFA) }), Some(((0xDD, 0xD5, 0xE6), 1.0)));
        self.p.text(label, r.0 + 12.0, r.1, r.2 - 40.0, r.3, size, SEMI, WHITE, TA::Left);
        self.p.icon("M6 9l6 6 6-6", r.0 + r.2 - 28.0, r.1 + (r.3 - 16.0) / 2.0, 16.0, (0x6D, 0x63, 0x7A));
        self.hit(r, act);
    }
    fn switch(&mut self, x: f32, y: f32, w: f32, h: f32, on: bool, act: Act, on_color: Option<Rgb>) {
        let c = on_color.unwrap_or((0x7E, 0x57, 0xC2));
        self.p.rrect(x, y, w, h, h / 2.0, Some(if on { c } else { (0xD9, 0xD2, 0xE2) }), None);
        let k = h - 6.0;
        self.p.circle(if on { x + w - 3.0 - k / 2.0 } else { x + 3.0 + k / 2.0 }, y + h / 2.0, k / 2.0, Some((255, 255, 255)), None);
        self.hit((x - 6.0, y - 8.0, w + 12.0, h + 16.0), act);
    }
}

/// Dove disegnare i pezzi del corpo: l'inizio, la larghezza e la zona che si vede.
pub struct Flow {
    pub x: f32,
    pub w: f32,
    pub view: R,
}

impl Flow {
    fn vis(&self, y: f32, h: f32) -> bool {
        y + h >= self.view.1 - 4.0 && y <= self.view.1 + self.view.3 + 4.0
    }
    pub fn vis_pub(&self, y: f32, h: f32) -> bool {
        self.vis(y, h)
    }
}

fn rgb(c: Color) -> Rgb {
    (c[0], c[1], c[2])
}

/// Un velo scuro trasparente sopra il foglio chiaro (la voce scelta, il dito che preme).
fn veil(f: &mut Frame, r: R, rad: f32, a: f32) {
    f.p.rrect_a(r.0, r.1, r.2, r.3, rad, (0x5B, 0x3F, 0x86), a * 0.55);
}

fn ghost(f: &mut Frame, r: R, rad: f32, act: Act, on: bool, enabled: bool) {
    let t = f.hover_t(&act, enabled);
    if on {
        veil(f, r, rad, 0.16);
    } else if t > 0.01 {
        veil(f, r, rad, 0.12);
    }
    if enabled {
        f.hit(r, act);
    }
}

/// Il pulsante pieno dell'accento (Cerca, Inserisci, Riconosci).
fn solid(f: &mut Frame, e: E, r: R, label: &str, size: f32, act: Act, enabled: bool) {
    let t = f.press_t(&act, enabled);
    let rr = Frame::pressed_rect(r, t);
    let fill = if enabled { e.acc } else { mix(e.acc, e.e1, 0.6) };
    f.p.rrect(rr.0, rr.1, rr.2, rr.3, 12.0, Some(fill), None);
    f.p.text(label, rr.0 + 8.0, rr.1, rr.2 - 16.0, rr.3, size + 0.5, BOLD, e.on_acc, TA::Center);
    if enabled {
        f.hit(r, act);
    }
}

/// Il pulsante a filo (Sostituisci, Azzera).
fn outline(f: &mut Frame, e: E, r: R, label: &str, size: f32, act: Act, enabled: bool) {
    let t = f.press_t(&act, enabled);
    let rr = Frame::pressed_rect(r, t);
    f.p.rrect(rr.0, rr.1, rr.2, rr.3, 12.0, Some(if t > 0.0 { mix(e.e1, e.acc, 0.10) } else { e.e1 }), Some((if enabled { mix(e.acc, e.e1, 0.35) } else { mix(e.e1, WHITE, 0.14) }, 1.2)));
    f.p.text(label, rr.0 + 6.0, rr.1, rr.2 - 12.0, rr.3, size, BOLD, if enabled { e.acc } else { mix(e.muted, e.e1, 0.4) }, TA::Center);
    if enabled {
        f.hit(r, act);
    }
}

/// Le pillole affiancate (Sinistra | Centro…, Veloce | Accurata).
fn seg(f: &mut Frame, e: E, r: R, items: &[(String, bool, Act)]) {
    let n = items.len().max(1) as f32;
    let gap = 6.0;
    let w = (r.2 - gap * (n - 1.0)) / n;
    let h = r.3.max(38.0);
    for (i, (label, on, act)) in items.iter().enumerate() {
        let cell = (r.0 + i as f32 * (w + gap), r.1 + (r.3 - h) / 2.0, w, h);
        let t = f.press_t(act, true);
        f.p.rrect(cell.0, cell.1, cell.2, cell.3, h / 2.0, Some(if *on { e.acc } else if t > 0.0 { (0xE6, 0xDF, 0xEE) } else { (0xF1, 0xED, 0xF5) }), None);
        let lw = f.measure(label, 13.0, SEMI).max(1.0);
        let size = if lw > cell.2 - 12.0 { (13.0 * (cell.2 - 12.0) / lw).max(10.5) } else { 13.0 };
        f.p.text(label, cell.0 + 4.0, cell.1, cell.2 - 8.0, cell.3, size, SEMI, if *on { e.on_acc } else { WHITE }, TA::Center);
        f.hit(cell, act.clone());
    }
}

/// I pallini dei colori: quello scelto ha l'anello dell'accento. Restituisce l'altezza usata.
fn swatches(f: &mut Frame, e: E, x: f32, y: f32, w: f32, colors: &[Option<Color>], active: Option<Option<Color>>, make: impl Fn(Option<Color>) -> EdAct) -> f32 {
    let (d, gap) = (30.0, 12.0);
    let per_row = (((w + gap) / (d + gap)).floor() as usize).max(1);
    for (i, c) in colors.iter().enumerate() {
        let (cx, cy) = (x + (i % per_row) as f32 * (d + gap) + d / 2.0, y + (i / per_row) as f32 * (d + 12.0) + d / 2.0);
        let act = Act::Ed(make(*c));
        if active == Some(*c) {
            f.p.circle(cx, cy, d / 2.0 + 4.0, None, Some((e.acc, 2.5)));
        }
        match c {
            Some(c) => f.p.circle(cx, cy, d / 2.0, Some(rgb(*c)), Some((mix(rgb(*c), (0, 0, 0), 0.25), 1.0))),
            None => {
                f.p.circle(cx, cy, d / 2.0 - 1.0, None, Some((e.muted, 1.5)));
                f.p.line(cx - 7.0, cy + 7.0, cx + 7.0, cy - 7.0, e.muted, 1.5);
            }
        }
        f.hit((cx - d / 2.0 - 5.0, cy - d / 2.0 - 5.0, d + 10.0, d + 10.0), act);
    }
    let rows = colors.len().div_ceil(per_row).max(1);
    rows as f32 * (d + 12.0) - 12.0
}

/// Il cursore: traccia e pallino dell'accento. Si tocca e si trascina (lo prende `ed_slide`, con 10 di margine).
fn slim(f: &mut Frame, e: E, r: R, frac: f32, act: Act) {
    let cy = r.1 + r.3 / 2.0;
    let frac = frac.clamp(0.0, 1.0);
    let (x0, w) = (r.0 + 10.0, r.2 - 20.0);
    f.p.rrect(x0, cy - 3.0, w, 6.0, 3.0, Some((0xE4, 0xDC, 0xEC)), None);
    f.p.rrect(x0, cy - 3.0, (w * frac).max(6.0), 6.0, 3.0, Some(e.acc), None);
    let kx = x0 + w * frac;
    f.p.circle(kx, cy, 11.0, Some((255, 255, 255)), Some((e.acc, 3.0)));
    f.hits.push(((r.0, r.1 - 8.0, r.2, r.3 + 16.0), act, true));
}

/// Un campo in cui si scrive: il tocco apre la tastiera.
fn input(f: &mut Frame, e: E, r: R, field: EdField, text: &str, placeholder: &str, size: f32, icon: Option<&str>) {
    let editing = f.edit == Some(Field::Ed(field));
    f.p.rrect(r.0, r.1, r.2, r.3, 10.0, Some((0xF7, 0xF4, 0xFA)), Some(if editing { (e.acc, 2.0) } else { ((0xDD, 0xD5, 0xE6), 1.0) }));
    let mut pad = 12.0;
    if let Some(d) = icon {
        f.icon(d, r.0 + 10.0, r.1 + (r.3 - 16.0) / 2.0, 16.0, e.muted);
        pad = 34.0;
    }
    let room = r.2 - pad - 10.0;
    f.p.push_clip(r.0 + 2.0, r.1, r.2 - 4.0, r.3);
    if text.is_empty() && !editing {
        f.p.text(placeholder, r.0 + pad, r.1, room, r.3, size, SANS, e.muted, TA::Left);
    } else {
        let caret_text: String = text.chars().take(f.caret.min(text.chars().count())).collect();
        let caret_x = if editing { f.measure(&cedro::i18n::lit(&caret_text), size, SANS) } else { 0.0 };
        let shift = if caret_x > room { caret_x - room } else { 0.0 };
        let tw = f.measure(&cedro::i18n::lit(text), size, SANS) + 20.0;
        f.p.text(text, r.0 + pad - shift, r.1, tw.max(room), r.3, size, SANS, WHITE, TA::Left);
        if editing && (f.ms / 530) % 2 == 0 {
            f.p.rrect_a(r.0 + pad - shift + caret_x, r.1 + r.3 * 0.22, 1.5, r.3 * 0.56, 0.0, e.acc, 1.0);
        }
    }
    f.p.pop_clip();
    if editing {
        f.animating = true;
    }
    f.hit(r, Act::Edit(Field::Ed(field)));
}

/// Il corpo del foglio per lo strumento in mano: restituisce dove finisce.
pub fn body(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, y: f32) -> f32 {
    tool_panel(f, ed, e, fl, y)
}

/// «Nome» a sinistra e cursore a destra, il valore in fondo (come nell'anteprima: «Dimensione ──○── 11 pt»).
fn slider_row(f: &mut Frame, e: E, fl: &Flow, y: f32, name: &str, value: &str, frac: f32, act: EdAct) -> f32 {
    if fl.vis(y, 44.0) {
        let lw = 96.0f32.min(fl.w * 0.3);
        let vw = 64.0;
        f.p.text(name, fl.x, y, lw, 44.0, 14.0, SEMI, WHITE, TA::Left);
        f.p.text(value, fl.x + fl.w - vw, y, vw, 44.0, 14.0, BOLD, WHITE, TA::Right);
        slim(f, e, (fl.x + lw, y + 8.0, fl.w - lw - vw - 4.0, 28.0), frac, Act::Ed(act));
    }
    y + 50.0
}

/// «Colore» a sinistra e i pallini a destra (vanno a capo se non stanno).
fn colors_block(f: &mut Frame, e: E, fl: &Flow, y: f32, title: &str, list: &[Color], active: Color, make: fn(Color) -> EdAct) -> f32 {
    let lw = 96.0f32.min(fl.w * 0.3);
    if fl.vis(y, 44.0) {
        f.p.text(title, fl.x, y, lw, 44.0, 14.0, SEMI, WHITE, TA::Left);
    }
    let opts: Vec<Option<Color>> = list.iter().map(|c| Some(*c)).collect();
    let h = swatches(f, e, fl.x + lw, y + 7.0, fl.w - lw, &opts, Some(Some(active)), |c| make(c.unwrap_or(active)));
    y + (h + 14.0).max(44.0) + 6.0
}

fn line_c(e: E) -> Rgb {
    mix(e.e1, WHITE, 0.09)
}

const PAD: f32 = 16.0;

fn label(f: &mut Frame, e: E, fl: &Flow, y: f32, text: &str) -> f32 {
    if fl.vis(y, 18.0) {
        f.p.text(text, fl.x, y, fl.w, 18.0, 12.5, BOLD, e.muted, TA::Left);
    }
    y + 24.0
}

/// Un paragrafo che va a capo; restituisce dove finisce (con un po' d'aria sotto).
fn note(f: &mut Frame, fl: &Flow, y: f32, text: &str, size: f32, c: Rgb) -> f32 {
    let h = f.p.wrap_height(text, size, SANS, fl.w, size * 1.4, 0);
    if fl.vis(y, h) {
        f.para(text, fl.x, y, fl.w, size, SANS, c, 1.4, 0);
    }
    y + h + 12.0
}

/// Un riquadro colorato con un titolo e una riga sotto (il carattere del testo, le aree da oscurare…).
fn callout(f: &mut Frame, fl: &Flow, y: f32, tint: Rgb, title: &str, sub: &str) -> f32 {
    let tw = fl.w - 28.0;
    let sh = if sub.is_empty() { 0.0 } else { f.p.wrap_height(sub, 12.5, SANS, tw, 12.5 * 1.4, 0) + 4.0 };
    let h = 12.0 + 20.0 + sh + 10.0;
    if fl.vis(y, h) {
        f.p.rrect_a(fl.x, y, fl.w, h, 9.0, tint, 0.13);
        f.p.rrect(fl.x, y, fl.w, h, 9.0, None, Some((mix(tint, (0, 0, 0), 0.25), 1.0)));
        f.p.rrect(fl.x, y + 8.0, 3.0, h - 16.0, 1.5, Some(tint), None);
        f.p.text(title, fl.x + 14.0, y + 10.0, tw, 22.0, 13.5, BOLD, WHITE, TA::Left);
        if !sub.is_empty() {
            f.para(sub, fl.x + 14.0, y + 34.0, tw, 12.5, SANS, (0x5A, 0x50, 0x66), 1.4, 0);
        }
    }
    y + h + 14.0
}

fn toggle_row(f: &mut Frame, e: E, fl: &Flow, y: f32, title: &str, sub: &str, on: bool, act: EdAct) -> f32 {
    let h = if sub.is_empty() { 40.0 } else { 50.0 };
    if fl.vis(y, h) {
        let act = Act::Ed(act);
        ghost(f, (fl.x - 8.0, y, fl.w + 16.0, h), 8.0, act.clone(), false, true);
        let sw = 44.0;
        let tw = fl.w - sw - 12.0;
        if sub.is_empty() {
            f.p.text(title, fl.x, y, tw, h, 13.5, BOLD, WHITE, TA::Left);
        } else {
            f.p.text(title, fl.x, y + 4.0, tw, 22.0, 13.5, BOLD, WHITE, TA::Left);
            f.p.text(sub, fl.x, y + 26.0, tw, 18.0, 12.0, SANS, e.muted, TA::Left);
        }
        f.switch(fl.x + fl.w - sw, y + (h - 24.0) / 2.0, sw, 24.0, on, act, Some(e.acc));
    }
    y + h + 2.0
}

/// Le scelte a pulsantini (i timbri): un colore davanti al nome; quella scelta ha il bordo dell'accento.
fn chips(f: &mut Frame, e: E, fl: &Flow, mut y: f32, items: &[(String, Rgb, bool, EdAct)], cols: usize) -> f32 {
    let gap = 8.0;
    let w = (fl.w - gap * (cols as f32 - 1.0)) / cols as f32;
    for (i, (name, c, on, act)) in items.iter().enumerate() {
        let (col, row) = (i % cols, i / cols);
        let r = (fl.x + col as f32 * (w + gap), y + row as f32 * 42.0, w, 36.0);
        if !fl.vis(r.1, r.3) {
            continue;
        }
        let act = Act::Ed(act.clone());
        let t = f.hover_t(&act, true);
        veil(f, r, 8.0, if *on { 0.13 } else { 0.05 + 0.05 * t });
        f.p.rrect(r.0, r.1, r.2, r.3, 8.0, None, Some(if *on { (e.acc, 1.5) } else { (mix(e.e1, WHITE, 0.16), 1.0) }));
        f.p.circle(r.0 + 15.0, r.1 + r.3 / 2.0, 6.0, Some(*c), Some((mix(*c, (0, 0, 0), 0.3), 1.0)));
        f.p.text(name, r.0 + 28.0, r.1, r.2 - 34.0, r.3, 12.5, BOLD, if *on { WHITE } else { e.ink }, TA::Left);
        f.focus_ring(r, 8.0, &act);
        f.hit(r, act);
    }
    y += items.len().div_ceil(cols) as f32 * 42.0;
    y + 4.0
}

fn two(fl: &Flow, y: f32, h: f32) -> (R, R) {
    let w = (fl.w - 10.0) / 2.0;
    ((fl.x, y, w, h), (fl.x + w + 10.0, y, w, h))
}

/// Un pulsante pieno di un colore a scelta (oscura, segna).
fn solid_c(f: &mut Frame, e: E, r: R, label: &str, c: Rgb, act: Act, enabled: bool) {
    let t = f.hover_t(&act, enabled);
    let press = f.press_t(&act, enabled);
    let rr = Frame::pressed_rect(r, press);
    let fill = if enabled { mix(c, WHITE, 0.08 * t) } else { mix(c, e.e1, 0.7) };
    f.p.rrect(rr.0, rr.1, rr.2, rr.3, 8.0, Some(fill), None);
    f.p.text(label, rr.0 + 8.0, rr.1, rr.2 - 16.0, rr.3, 13.5, BOLD, if enabled { WHITE } else { mix(e.ink, e.e1, 0.45) }, TA::Center);
    if enabled {
        f.focus_ring(r, 8.0, &act);
        f.hit(r, act);
    }
}

fn tool_head(f: &mut Frame, e: E, fl: &Flow, ed: &PdfEd, y: f32) -> f32 {
    let about = ed.tool.about();
    let tw = fl.w - 50.0;
    let ah = f.p.wrap_height(about, 12.5, SANS, tw, 12.5 * 1.4, 0);
    let h = (26.0 + ah).max(38.0);
    if fl.vis(y, h) {
        let tile = (fl.x, y, 38.0, 38.0);
        f.p.rrect_a(tile.0, tile.1, tile.2, tile.3, 10.0, e.acc, 0.16);
        f.icon(tool_icon(ed.tool), tile.0 + 8.0, tile.1 + 8.0, 22.0, e.acc);
        f.p.text(ed.tool.label(), fl.x + 50.0, y - 1.0, tw, 22.0, 15.5, BOLD, WHITE, TA::Left);
        f.para(about, fl.x + 50.0, y + 22.0, tw, 12.5, SANS, e.muted, 1.4, 0);
    }
    let y = y + h + 10.0;
    if fl.vis(y, 1.0) {
        f.p.fill(fl.x - PAD + 1.0, y, fl.w + 2.0 * PAD, 1.0, line_c(e));
    }
    y + 16.0
}

fn tool_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, y: f32) -> f32 {
    match ed.tool {
        Tool::Select => select_panel(f, ed, e, fl, y),
        Tool::EditText => edit_text_panel(f, ed, e, fl, y),
        Tool::AddText => {
            let y = text_controls(f, ed, e, fl, y);
            note(f, fl, y, "Invio va a capo. Tocca fuori dal riquadro per finire.", 12.5, e.muted)
        }
        Tool::Find => find_panel(f, ed, e, fl, y),
        Tool::Highlight => {
            let y = colors_block(f, e, fl, y, "Colore", &MARK_COLORS, ed.mark, EdAct::Mark);
            note(f, fl, y, "L'evidenziatore segue le parole: su più righe diventa un pezzo per riga, come in Word.", 12.5, e.muted)
        }
        Tool::Underline | Tool::Strike => {
            let eff = if ed.mark == MARK_COLORS[0] { INK_COLORS[2] } else { ed.mark };
            colors_block(f, e, fl, y, "Colore", &INK_COLORS, eff, EdAct::Mark)
        }
        Tool::Note => {
            let y = colors_block(f, e, fl, y, "Colore della nota", &MARK_COLORS, ed.mark, EdAct::Mark);
            note(f, fl, y, "Tocca la pagina e scrivi. «Commenti nel file» raccoglie tutte le note.", 12.5, e.muted)
        }
        Tool::Pen => {
            let y = colors_block(f, e, fl, y, "Colore", &INK_COLORS, ed.ink, EdAct::Ink);
            slider_row(f, e, fl, y, "Spessore", &format!("{} px", ed.width.round()), (ed.width - 1.0) / 15.0, EdAct::WidthSlider)
        }
        Tool::Stamp => stamp_panel(f, ed, e, fl, y),
        Tool::Image => image_panel(f, ed, e, fl, y),
        Tool::SelectImage => image_edit_panel(f, ed, e, fl, y),
        Tool::Rect | Tool::Ellipse => {
            let mut y = colors_block(f, e, fl, y, "Colore della linea", &INK_COLORS, ed.ink, EdAct::Ink);
            y = slider_row(f, e, fl, y, "Spessore", &format!("{} px", ed.width.round()), (ed.width - 1.0) / 15.0, EdAct::WidthSlider);
            y = label(f, e, fl, y + 4.0, "Riempimento");
            let mut opts: Vec<Option<Color>> = vec![None];
            opts.extend(MARK_COLORS.iter().map(|c| Some(*c)));
            let h = swatches(f, e, fl.x + 4.0, y + 4.0, fl.w - 8.0, &opts, Some(ed.fill), EdAct::FillColor);
            y + h + 22.0
        }
        Tool::Line | Tool::Arrow => {
            let y = colors_block(f, e, fl, y, "Colore", &INK_COLORS, ed.ink, EdAct::Ink);
            slider_row(f, e, fl, y, "Spessore", &format!("{} px", ed.width.round()), (ed.width - 1.0) / 15.0, EdAct::WidthSlider)
        }
        Tool::Fill => fill_panel(f, ed, e, fl, y),
        Tool::NewText | Tool::NewCheck | Tool::NewRadio | Tool::NewList | Tool::NewSign => new_field_panel(f, ed, e, fl, y),
        Tool::Area => area_panel(f, ed, e, fl, y),
        Tool::SearchRedact => search_redact_panel(f, ed, e, fl, y),
        Tool::Hidden => hidden_panel(f, ed, e, fl, y),
        Tool::SelectText => select_text_panel(f, ed, e, fl, y),
        Tool::Fonts => fonts_panel(f, ed, e, fl, y),
        Tool::PgOrganize => organize_panel(f, ed, e, fl, y),
        Tool::PgInsert => insert_panel(f, ed, e, fl, y),
        Tool::PgExtract => extract_panel(f, ed, e, fl, y),
        Tool::PgSplit => split_panel(f, ed, e, fl, y),
        Tool::PgMerge => merge_panel(f, ed, e, fl, y),
        Tool::PgCrop => crop_panel(f, ed, e, fl, y),
        Tool::OcrRun => ocr_panel(f, ed, e, fl, y),
        Tool::OcrFix => unsure_panel(f, ed, e, fl, y),
        Tool::Deskew => deskew_panel(f, ed, e, fl, y),
    }
}

/// Cosa è una modifica, per il titolo del pannello quando è scelta.
fn edit_name(e: &Edit) -> (&'static str, &'static str) {
    match e {
        Edit::Mark { kind, .. } => match kind {
            MarkKind::Highlight => ("Evidenziatore", icons::HIGHLIGHT),
            MarkKind::Underline => ("Sottolineato", icons::UNDERLINE),
            MarkKind::Strike => ("Barrato", icons::STRIKE),
        },
        Edit::Note { .. } => ("Nota", icons::NOTE),
        Edit::Pen { .. } => ("Disegno a mano", icons::PENCIL),
        Edit::Stamp { .. } => ("Timbro", icons::STAMP),
        Edit::Shape { kind, .. } => match kind {
            ShapeKind::Rect => ("Rettangolo", icons::RECT),
            ShapeKind::Ellipse => ("Ellisse", icons::ELLIPSE),
            ShapeKind::Line => ("Linea", icons::LINE),
            ShapeKind::Arrow => ("Freccia", icons::ARROW),
        },
        Edit::Image { .. } => ("Immagine", ic::IMAGE),
        Edit::ExistingImage { .. } => ("Immagine modificata", ic::IMAGE),
        Edit::AddText { .. } => ("Testo aggiunto", icons::ADD_TEXT),
        Edit::EditText { .. } => ("Testo modificato", icons::EDIT_TEXT),
        Edit::FieldValue { .. } => ("Campo compilato", icons::FILL),
        Edit::NewField { .. } => ("Campo nuovo", icons::NEW_TEXT),
        Edit::Redact { .. } => ("Area da oscurare", icons::REDACT),
        Edit::DeleteAnnot { .. } => ("Commento tolto", icons::NOTE),
        Edit::Pages { .. } => ("Pagine riordinate", icons::PG_ORG),
        Edit::OcrText { .. } => ("Testo riconosciuto", icons::OCR_RUN),
        Edit::PageImage { .. } => ("Scansione raddrizzata", icons::DESKEW),
    }
}

fn select_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    if let Some(edit) = ed.sel.and_then(|i| ed.edits.get(i)) {
        let (name, icon) = edit_name(edit);
        if fl.vis(y, 36.0) {
            f.p.rrect_a(fl.x, y, 34.0, 34.0, 9.0, WHITE, 0.08);
            f.icon(icon, fl.x + 8.0, y + 8.0, 18.0, e.muted);
            f.p.text(name, fl.x + 46.0, y, fl.w - 46.0, 34.0, 14.0, BOLD, WHITE, TA::Left);
        }
        y += 48.0;
        let list: Option<(&[Color], fn(Color) -> EdAct)> = match edit {
            Edit::Mark { kind: MarkKind::Highlight, .. } | Edit::Note { .. } => Some((&MARK_COLORS, EdAct::Mark)),
            Edit::Mark { .. } => Some((&INK_COLORS, EdAct::Mark)),
            Edit::Pen { .. } | Edit::Shape { .. } | Edit::AddText { .. } => Some((&INK_COLORS, EdAct::Ink)),
            _ => None,
        };
        if let (Some((colors, make)), Some(active)) = (list, ed.sel_color()) {
            y = colors_block(f, e, fl, y, "Colore", colors, active, make);
        }
        if ed.sel_text().is_some() {
            y = label(f, e, fl, y, if matches!(edit, Edit::Stamp { .. }) { "Testo del timbro" } else { "Testo" });
            if fl.vis(y, 38.0) {
                input(f, e, (fl.x, y, fl.w, 38.0), EdField::SelText, &ed.field_text(EdField::SelText), "scrivi qui", 13.5, None);
            }
            y += 50.0;
        }
        if fl.vis(y, 40.0) {
            outline(f, e, (fl.x, y, fl.w, 40.0), "Togli questa modifica", 13.5, Act::Ed(EdAct::Delete), true);
        }
        return note(f, fl, y + 50.0, "Trascinala col dito per spostarla.", 12.5, e.muted);
    }
    if let Some(c) = ed.sel_file.and_then(|id| ed.opened.as_ref().and_then(|o| o.comments.iter().find(|c| c.id == id))) {
        if fl.vis(y, 36.0) {
            f.p.rrect_a(fl.x, y, 34.0, 34.0, 9.0, WHITE, 0.08);
            f.icon(cedro::ui::views::editor_comment_icon(&c.kind), fl.x + 8.0, y + 8.0, 18.0, e.muted);
            f.p.text(&cedro::i18n::lit(&c.kind), fl.x + 46.0, y, fl.w - 46.0, 34.0, 14.0, BOLD, WHITE, TA::Left);
        }
        y += 48.0;
        if !c.author.is_empty() {
            y = note(f, fl, y, &format!("Scritto da {}", cedro::i18n::lit(&c.author)), 12.5, e.muted);
        }
        if !c.text.trim().is_empty() {
            y = note(f, fl, y, &cedro::i18n::lit(c.text.trim()), 13.0, e.ink);
        }
        if fl.vis(y, 40.0) {
            outline(f, e, (fl.x, y, fl.w, 40.0), "Togli questo commento", 13.5, Act::Ed(EdAct::Delete), true);
        }
        return note(f, fl, y + 50.0, "Era già nel file: si toglie dalla copia che salvi, l'originale resta com'è.", 12.5, e.muted);
    }
    let n = ed.edits.len();
    let msg = match n {
        0 => "Non hai ancora aggiunto niente. Scegli uno strumento in alto e lavora sulla pagina.".to_string(),
        1 => "Hai fatto 1 modifica. Tocca una cosa aggiunta per sceglierla.".to_string(),
        n => format!("Hai fatto {n} modifiche. Tocca una cosa aggiunta per sceglierla."),
    };
    note(f, fl, y, &msg, 13.0, e.muted)
}

fn edit_text_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    match ed.text.as_ref() {
        Some(t) if !matches!(t.target, Target::Note | Target::NoteAgain(_)) => {
            let name = if t.font_name.is_empty() { "Carattere del testo".to_string() } else { cedro::i18n::lit(&t.font_name) };
            let title = format!("{name} · {} pt", t.size.round());
            let miss = t.missing();
            if miss.is_empty() {
                y = callout(f, fl, y, e.acc, &title, "Il carattere del documento ha tutte le lettere che servono.");
            } else {
                let list: Vec<String> = miss.iter().take(12).map(|c| c.to_string()).collect();
                y = callout(f, fl, y, AMBER, &title, &format!("Nel carattere del file mancano: {}. Quelle le scrivo con un altro carattere.", list.join(" ")));
            }
            text_controls(f, ed, e, fl, y)
        }
        _ => {
            y = note(f, fl, y, "Tocca un paragrafo della pagina: si scrive lì, il resto non si muove. Invio va a capo, tocca fuori per finire.", 13.0, e.muted);
            note(f, fl, y, "Se il paragrafo è tratteggiato di giallo il suo carattere non si può riscrivere: lo cancelli con «Oscura» e lo rifai con «Aggiungi testo».", 12.5, e.muted)
        }
    }
}

/// Dimensione, colore e (in «Completa») carattere, allineamento, grassetto e corsivo del testo che si scrive.
fn text_controls(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    let t = ed.text.as_ref();
    let size = t.map_or(ed.size, |t| t.size);
    let color = t.map_or(ed.text_ink, |t| t.color);
    let (bold, italic) = t.map_or((ed.bold, ed.italic), |t| (t.bold, t.italic));
    let align = t.map_or(ed.align, |t| t.align);
    let font = t.map_or(&ed.font, |t| &t.font);
    y = slider_row(f, e, fl, y, "Dimensione", &format!("{} pt", size.round()), (size.clamp(6.0, 96.0) - 6.0) / 90.0, EdAct::SizeSlider);
    y = colors_block(f, e, fl, y, "Colore del testo", &INK_COLORS, color, EdAct::Ink);
    if !ed.complete {
        return y;
    }
    y = label(f, e, fl, y, "Carattere");
    if fl.vis(y, 38.0) {
        let name = match font {
            FontChoice::Same => "Quello del file".to_string(),
            FontChoice::Family(n) => cedro::i18n::lit(n),
        };
        f.select((fl.x, y, fl.w, 38.0), &name, None, 13.5, Act::Ed(EdAct::FontMenu));
    }
    y += 52.0;
    y = label(f, e, fl, y, "Allineamento");
    if fl.vis(y, 32.0) {
        let items = vec![
            ("Sinistra".to_string(), align == Align::Left, Act::Ed(EdAct::Align(Align::Left))),
            ("Centro".to_string(), align == Align::Center, Act::Ed(EdAct::Align(Align::Center))),
            ("Destra".to_string(), align == Align::Right, Act::Ed(EdAct::Align(Align::Right))),
            ("Giustificato".to_string(), align == Align::Justify, Act::Ed(EdAct::Align(Align::Justify))),
        ];
        seg(f, e, (fl.x, y, fl.w, 32.0), &items);
    }
    y += 46.0;
    if fl.vis(y, 32.0) {
        let items = vec![("Grassetto".to_string(), bold, Act::Ed(EdAct::Bold)), ("Corsivo".to_string(), italic, Act::Ed(EdAct::Italic))];
        seg(f, e, (fl.x, y, fl.w, 32.0), &items);
    }
    y + 46.0
}

fn find_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = label(f, e, fl, y, "Cerca");
    if fl.vis(y, 38.0) {
        input(f, e, (fl.x, y, fl.w, 38.0), EdField::Find, &ed.find, "una parola, per esempio «importo»", 13.5, Some(ic::SEARCH));
    }
    y += 50.0;
    y = label(f, e, fl, y, "Sostituisci con");
    if fl.vis(y, 38.0) {
        input(f, e, (fl.x, y, fl.w, 38.0), EdField::Replace, &ed.replace, "il testo nuovo", 13.5, None);
    }
    y += 50.0;
    let has = !ed.find.trim().is_empty();
    let n = ed.found.len();
    if fl.vis(y, 40.0) {
        let (a, b) = two(fl, y, 40.0);
        solid(f, e, a, if ed.finding { "Cerco…" } else { "Cerca" }, 13.5, Act::Ed(EdAct::FindRun), has && !ed.finding);
        outline(f, e, b, "Sostituisci", 13.5, Act::Ed(EdAct::ReplaceOne), n > 0);
    }
    y += 50.0;
    if fl.vis(y, 40.0) {
        let all = if ed.find_done && n > 0 { format!("Sostituisci tutte ({n})") } else { "Sostituisci tutte".to_string() };
        outline(f, e, (fl.x, y, fl.w, 40.0), &all, 13.5, Act::Ed(EdAct::ReplaceAll), has && !ed.finding);
    }
    y += 52.0;
    if ed.complete {
        y = toggle_row(f, e, fl, y, "Maiuscole e minuscole", "«Rossi» non trova «rossi»", ed.case, EdAct::Case);
        y = toggle_row(f, e, fl, y, "Solo parole intere", "«casa» non trova «casale»", ed.whole, EdAct::Whole);
        y += 6.0;
    }
    if ed.finding {
        return note(f, fl, y, "Cerco in tutte le pagine…", 13.0, e.muted);
    }
    if !ed.find_done {
        return note(f, fl, y, "Vale per tutte le pagine. Ogni parola sostituita si può annullare.", 12.5, e.muted);
    }
    if n == 0 {
        return note(f, fl, y, "Non ho trovato niente.", 13.0, e.muted);
    }
    // «3 trovate» con le frecce per scorrerle.
    if fl.vis(y, 30.0) {
        f.p.text(&if n == 1 { "1 trovata".to_string() } else { format!("{n} trovate") }, fl.x, y, fl.w - 80.0, 30.0, 13.5, BOLD, WHITE, TA::Left);
        for (i, (icon, d)) in [(icons::PREV, -1), (icons::NEXT, 1)].into_iter().enumerate() {
            let br = (fl.x + fl.w - 68.0 + i as f32 * 36.0, y, 32.0, 30.0);
            let act = Act::Ed(EdAct::FindNext(d));
            ghost(f, br, 7.0, act, false, true);
            f.icon(icon, br.0 + 7.0, br.1 + 5.0, 18.0, e.muted);
        }
    }
    y += 40.0;
    for (i, (p, hit)) in ed.found.iter().enumerate().take(200) {
        let r = (fl.x - 8.0, y, fl.w + 16.0, 36.0);
        if fl.vis(r.1, r.3) {
            let act = Act::Ed(EdAct::FindHit(i));
            ghost(f, r, 7.0, act, i == ed.find_cur, true);
            f.p.text(&format!("pag. {}", p + 1), fl.x, r.1, 54.0, r.3, 12.0, SEMI, e.muted, TA::Left);
            f.p.text(&format!("«{}»", cedro::i18n::lit(&hit.text)), fl.x + 56.0, r.1, fl.w - 56.0, r.3, 13.0, SANS, e.ink, TA::Left);
        }
        y += 38.0;
    }
    if n > 200 {
        y = note(f, fl, y + 4.0, &format!("…e altre {}.", n - 200), 12.5, e.muted);
    }
    y
}

fn stamp_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = label(f, e, fl, y, "Quale timbro");
    let items: Vec<(String, Rgb, bool, EdAct)> = STAMPS.iter().enumerate().map(|(i, (n, c))| (n.to_string(), (c[0], c[1], c[2]), ed.stamp == i, EdAct::StampPick(i))).collect();
    y = chips(f, e, fl, y, &items, 1 + (fl.w > 300.0) as usize);
    if ed.complete {
        y = label(f, e, fl, y + 10.0, "Oppure scrivi il testo");
        if fl.vis(y, 38.0) {
            input(f, e, (fl.x, y, fl.w, 38.0), EdField::StampText, &ed.stamp_text, "per esempio «PAGATO»", 13.5, None);
        }
        y += 52.0;
    }
    note(f, fl, y, "Tocca la pagina per metterlo grande com'è, oppure trascina per scegliere la misura.", 12.5, e.muted)
}

fn image_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = label(f, e, fl, y, "Quale immagine");
    match &ed.image {
        Some((_, w, h)) => y = callout(f, fl, y, e.ok, "Immagine pronta", &format!("{w} × {h} pixel. Tocca la pagina per metterla, o trascina per scegliere dove.")),
        None => y = callout(f, fl, y, e.muted, "Nessuna immagine scelta", "Scegli un PNG o un JPEG: gli altri formati diventano PNG da soli."),
    }
    if fl.vis(y, 42.0) {
        solid(f, e, (fl.x, y, fl.w, 42.0), if ed.image.is_some() { "Scegli un'altra immagine…" } else { "Scegli dalla galleria…" }, 13.5, Act::Ed(EdAct::PickImage), true);
    }
    note(f, fl, y + 54.0, "L'immagine resta com'è, senza stirarsi: si ridimensiona dopo, tenendo le proporzioni.", 12.5, e.muted)
}

/// Un'immagine già nel PDF (0.65 del computer): sostituisci, elimina, posizione e misure in millimetri.
fn image_edit_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    if ed.image_selected().is_none() {
        return note(f, fl, y, "Tocca un'immagine del PDF per spostarla, ridimensionarla, sostituirla o eliminarla.", 13.0, e.muted);
    }
    y = label(f, e, fl, y, "Immagine selezionata");
    if fl.vis(y, 42.0) {
        solid(f, e, (fl.x, y, fl.w, 42.0), "Sostituisci…", 13.5, Act::Ed(EdAct::ReplaceImage), true);
    }
    y += 50.0;
    if fl.vis(y, 42.0) {
        outline(f, e, (fl.x, y, fl.w, 42.0), "Elimina", 13.5, Act::Ed(EdAct::DeleteImage), true);
    }
    y += 54.0;
    for (group, title) in ["Posizione (mm)", "Dimensioni (mm)"].into_iter().enumerate() {
        y = label(f, e, fl, y, title);
        let half = (fl.w - 8.0) / 2.0;
        if fl.vis(y, 67.0) {
            for col in 0..2 {
                let i = group * 2 + col;
                let at = fl.x + col as f32 * (half + 8.0);
                f.p.text(["X", "Y", "Larghezza", "Altezza"][i], at, y, half, 19.0, 12.0, SEMI, e.muted, TA::Left);
                let field = EdField::ImageMm(i as u8);
                input(f, e, (at, y + 22.0, half, 42.0), field, &ed.field_text(field), "", 13.0, None);
            }
        }
        y += 77.0;
    }
    toggle_row(f, e, fl, y, "Mantieni proporzioni", "", ed.image_ratio, EdAct::ImageRatio)
}

fn fill_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    let Some(o) = ed.opened.as_ref() else { return y };
    let list: Vec<(usize, &form::Field)> = o.fields.iter().enumerate().filter(|(_, fld)| !fld.pushbutton).collect();
    if list.is_empty() {
        return note(f, fl, y, "Questo PDF non ha campi da compilare. Nella scheda «Moduli» puoi crearne di nuovi: casella di testo, spunta, scelta, elenco.", 13.0, e.muted);
    }
    let done = list.iter().filter(|(_, fld)| ed.field_filled(fld)).count();
    if fl.vis(y, 24.0) {
        f.p.text("Campi del modulo", fl.x, y, fl.w * 0.6, 22.0, 13.5, BOLD, WHITE, TA::Left);
        f.p.text(&format!("{done} di {} compilati", list.len()), fl.x + fl.w * 0.4, y, fl.w * 0.6, 22.0, 12.5, SEMI, e.muted, TA::Right);
    }
    y += 32.0;
    for (i, fld) in &list {
        let r = (fl.x - 8.0, y, fl.w + 16.0, 36.0);
        if fl.vis(r.1, r.3) {
            let ok = ed.field_filled(fld);
            let act = Act::Ed(EdAct::FieldGo(*i));
            ghost(f, r, 7.0, act, false, true);
            let c = (fl.x + 10.0, y + 18.0);
            if ok {
                f.p.circle(c.0, c.1, 9.0, Some(e.ok), None);
                f.icon(ic::CHECK, c.0 - 6.0, c.1 - 6.0, 12.0, (0x10, 0x2A, 0x20));
            } else {
                f.p.circle(c.0, c.1, 8.5, None, Some((mix(e.e1, WHITE, 0.35), 1.5)));
            }
            f.p.text(&cedro::i18n::lit(&fld.name), fl.x + 28.0, r.1, fl.w - 100.0, r.3, 13.0, SEMI, e.ink, TA::Left);
            f.p.text(if ok { "fatto" } else { "vuoto" }, fl.x + fl.w - 60.0, r.1, 60.0, r.3, 12.0, SEMI, if ok { e.ok } else { e.muted }, TA::Right);
        }
        y += 38.0;
    }
    y += 6.0;
    if fl.vis(y, 40.0) {
        let (a, b) = two(fl, y, 40.0);
        outline(f, e, a, "Prossimo vuoto", 13.0, Act::Ed(EdAct::FieldNext), done < list.len());
        outline(f, e, b, "Svuota tutti", 13.0, Act::Ed(EdAct::FieldsClear), ed.edits.iter().any(|x| matches!(x, Edit::FieldValue { .. })));
    }
    y += 54.0;
    note(f, fl, y, "Tocca un campo della pagina per compilarlo. Sono campi veri del PDF: si compilano anche con altri programmi.", 12.5, e.muted)
}

fn new_field_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    if ed.tool == Tool::NewSign {
        y = callout(f, fl, y, e.acc, "Firma digitale", "Qui si mette il riquadro della firma. Firmare è un'attività a parte («Firma digitale»): il file salvato ci arriva già pronto.");
    } else {
        y = note(f, fl, y, "Trascina sulla pagina per scegliere dove sta e quanto è grande; un clic solo lo mette della misura normale.", 13.0, e.muted);
    }
    let mine: Vec<(&str, usize, FieldKind)> = ed
        .edits
        .iter()
        .filter_map(|x| match x {
            Edit::NewField { name, page, kind, .. } => Some((name.as_str(), *page, *kind)),
            _ => None,
        })
        .collect();
    if mine.is_empty() {
        return note(f, fl, y, "Sono campi veri del PDF (AcroForm): chi apre il file li compila anche con altri programmi. Il nome si dà da solo: «Testo1», «Spunta1»…", 12.5, e.muted);
    }
    y = label(f, e, fl, y, "Campi che hai messo");
    for (name, page, kind) in mine {
        if fl.vis(y, 32.0) {
            let kind_name = match kind {
                FieldKind::Text => "casella",
                FieldKind::Check => "spunta",
                FieldKind::Radio => "scelta",
                FieldKind::List => "elenco",
                FieldKind::Sign => "firma",
            };
            f.p.text(&cedro::i18n::lit(name), fl.x, y, fl.w * 0.55, 30.0, 13.0, SEMI, e.ink, TA::Left);
            f.p.text(&format!("{kind_name} · pag. {}", page + 1), fl.x + fl.w * 0.4, y, fl.w * 0.6, 30.0, 12.0, SANS, e.muted, TA::Right);
        }
        y += 32.0;
    }
    y + 6.0
}

fn area_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    let pend = ed.pending_redacts();
    let done = ed.edits.iter().filter(|x| matches!(x, Edit::Redact { applied: true, .. })).count();
    let title = if pend > 0 {
        if pend == 1 { "1 area da oscurare".to_string() } else { format!("{pend} aree da oscurare") }
    } else if done > 0 {
        if done == 1 { "1 area oscurata".to_string() } else { format!("{done} aree oscurate") }
    } else {
        "Nessuna area scelta".to_string()
    };
    y = callout(f, fl, y, RED, &title, "Finché non premi «Applica» il testo c'è ancora: le aree sono tratteggiate sulla pagina.");
    if fl.vis(y, 44.0) {
        solid_c(f, e, (fl.x, y, fl.w, 44.0), &if pend > 0 { format!("Applica l'oscuramento ({pend})") } else { "Applica l'oscuramento".to_string() }, RED, Act::Ed(EdAct::ApplyRedact), pend > 0);
    }
    y += 54.0;
    if pend > 0 && fl.vis(y, 38.0) {
        outline(f, e, (fl.x, y, fl.w, 38.0), "Togli le aree segnate", 13.0, Act::Ed(EdAct::ClearRedact), true);
        y += 48.0;
    }
    note(f, fl, y + 4.0, "Cancella davvero: toglie dal file il testo e le immagini sotto il riquadro, così non si recuperano né copiando né cercando.", 12.5, e.muted)
}

fn search_redact_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = label(f, e, fl, y, "Cosa cerco");
    for (i, p) in cedro::pdfmod::find::Pattern::ALL.iter().enumerate() {
        let r = (fl.x, y, fl.w, 40.0);
        if fl.vis(r.1, r.3) {
            let marked = ed.marked(*p);
            let busy = ed.pat_which == Some(Some(*p));
            let act = Act::Ed(EdAct::Pattern(i));
            let t = f.hover_t(&act, true);
            veil(f, r, 8.0, if marked.is_some() { 0.13 } else { 0.05 + 0.05 * t });
            f.p.rrect(r.0, r.1, r.2, r.3, 8.0, None, Some(if marked.is_some() { (RED, 1.5) } else { (mix(e.e1, WHITE, 0.16), 1.0) }));
            f.p.text(p.label(), r.0 + 14.0, r.1, r.2 - 100.0, r.3, 13.5, BOLD, WHITE, TA::Left);
            let state = match (marked, busy) {
                (_, true) => "cerco…".to_string(),
                (Some(0), _) => "nessuno".to_string(),
                (Some(n), _) => format!("{n} segnati"),
                (None, _) => "cerca".to_string(),
            };
            f.p.text(&state, r.0 + r.2 - 110.0, r.1, 96.0, r.3, 12.0, SEMI, if marked.is_some_and(|n| n > 0) { RED } else { e.muted }, TA::Right);
            f.focus_ring(r, 8.0, &act);
            f.hit(r, act);
        }
        y += 46.0;
    }
    y = label(f, e, fl, y + 6.0, "Oppure una parola");
    if fl.vis(y, 38.0) {
        let bw = 88.0;
        input(f, e, (fl.x, y, fl.w - bw - 8.0, 38.0), EdField::Free, &ed.free, "per esempio «Rossi»", 13.5, None);
        solid_c(f, e, (fl.x + fl.w - bw, y, bw, 38.0), "Segna", RED, Act::Ed(EdAct::MarkFree), !ed.free.trim().is_empty() && ed.pat_which != Some(None));
    }
    y += 48.0;
    if let Some(n) = ed.free_n {
        y = note(f, fl, y, &if n == 0 { "Non l'ho trovata.".to_string() } else if n == 1 { "Segnata 1 area.".to_string() } else { format!("Segnate {n} aree.") }, 12.5, e.muted);
    }
    let pend = ed.pending_redacts();
    y += 6.0;
    if fl.vis(y, 44.0) {
        solid_c(f, e, (fl.x, y, fl.w, 44.0), &if pend > 0 { format!("Applica l'oscuramento ({pend})") } else { "Applica l'oscuramento".to_string() }, RED, Act::Ed(EdAct::ApplyRedact), pend > 0);
    }
    y += 54.0;
    if pend > 0 && fl.vis(y, 38.0) {
        outline(f, e, (fl.x, y, fl.w, 38.0), "Togli le aree segnate", 13.0, Act::Ed(EdAct::ClearRedact), true);
        y += 48.0;
    }
    note(f, fl, y, "Le parole trovate si segnano da sole sulla pagina. Controlla, poi applica: dopo non si torna indietro nel file salvato.", 12.5, e.muted)
}

fn hidden_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    let Some(o) = ed.opened.as_ref() else { return y };
    let h = &o.hidden;
    y = callout(f, fl, y, e.acc, "Cosa porta con sé questo file", "Letto dal PDF, prima di salvare.");
    let yes = |b: bool| if b { "presenti" } else { "nessuno" };
    let rows: [(&str, String); 7] = [
        ("Autore", if h.author.is_empty() { "—".into() } else { cedro::i18n::lit(&h.author) }),
        ("Titolo", if h.title.is_empty() { "—".into() } else { cedro::i18n::lit(&h.title) }),
        ("Creato con", if h.creator.is_empty() { "—".into() } else { cedro::i18n::lit(&h.creator) }),
        ("Programma PDF", if h.producer.is_empty() { "—".into() } else { cedro::i18n::lit(&h.producer) }),
        ("Dati XMP", yes(h.xmp).to_string()),
        ("Allegati", if h.attachments == 0 { "nessuno".into() } else { h.attachments.to_string() }),
        ("Script", if h.javascript { "presenti".into() } else { "nessuno".into() }),
    ];
    for (k, v) in rows {
        if fl.vis(y, 28.0) {
            f.p.text(k, fl.x, y, fl.w * 0.4, 28.0, 12.5, SEMI, e.muted, TA::Left);
            f.p.text(&v, fl.x + fl.w * 0.38, y, fl.w * 0.62, 28.0, 13.0, BOLD, WHITE, TA::Right);
        }
        y += 30.0;
    }
    y += 6.0;
    toggle_row(f, e, fl, y, "Toglili quando salvo", "autore, programma e dati nascosti", ed.strip, EdAct::Strip)
}

/// Una scelta con titolo e riga sotto (cosa inserisco, cosa ne faccio del testo letto).
fn pick_row(f: &mut Frame, e: E, fl: &Flow, y: f32, title: &str, sub: &str, on: bool, act: EdAct) -> f32 {
    let h = if sub.is_empty() { 40.0 } else { 52.0 };
    if fl.vis(y, h) {
        let r = (fl.x, y, fl.w, h);
        let act = Act::Ed(act);
        let t = f.hover_t(&act, true);
        veil(f, r, 8.0, if on { 0.13 } else { 0.05 + 0.05 * t });
        f.p.rrect(r.0, r.1, r.2, r.3, 8.0, None, Some(if on { (e.acc, 1.5) } else { (mix(e.e1, WHITE, 0.16), 1.0) }));
        f.p.circle(r.0 + 18.0, r.1 + h / 2.0, 7.0, if on { Some(e.acc) } else { None }, Some((if on { e.acc } else { mix(e.e1, WHITE, 0.35) }, 1.5)));
        if on {
            f.p.circle(r.0 + 18.0, r.1 + h / 2.0, 3.0, Some(e.on_acc), None);
        }
        if sub.is_empty() {
            f.p.text(title, r.0 + 34.0, r.1, r.2 - 44.0, h, 13.5, BOLD, WHITE, TA::Left);
        } else {
            f.p.text(title, r.0 + 34.0, r.1 + 7.0, r.2 - 44.0, 20.0, 13.5, BOLD, WHITE, TA::Left);
            f.p.text(sub, r.0 + 34.0, r.1 + 27.0, r.2 - 44.0, 18.0, 12.0, SANS, e.muted, TA::Left);
        }
        f.focus_ring(r, 8.0, &act);
        f.hit(r, act);
    }
    y + h + 8.0
}

/// Una riga «nome … valore».
fn kv(f: &mut Frame, e: E, fl: &Flow, y: f32, k: &str, v: &str) -> f32 {
    if fl.vis(y, 26.0) {
        f.p.text(k, fl.x, y, fl.w * 0.6, 26.0, 12.5, SEMI, e.muted, TA::Left);
        f.p.text(v, fl.x + fl.w * 0.4, y, fl.w * 0.6, 26.0, 13.0, BOLD, WHITE, TA::Right);
    }
    y + 28.0
}

fn big_button(f: &mut Frame, e: E, fl: &Flow, y: f32, text: &str, act: EdAct, enabled: bool) -> f32 {
    if fl.vis(y, 44.0) {
        solid(f, e, (fl.x, y, fl.w, 44.0), text, 14.0, Act::Ed(act), enabled);
    }
    y + 54.0
}

fn line_button(f: &mut Frame, e: E, fl: &Flow, y: f32, text: &str, act: EdAct, enabled: bool) -> f32 {
    if fl.vis(y, 38.0) {
        outline(f, e, (fl.x, y, fl.w, 38.0), text, 13.0, Act::Ed(act), enabled);
    }
    y + 46.0
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

fn select_text_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = note(f, fl, y, "Trascina il dito sulle parole, anche su più righe: la selezione resta e sopra compare la barra con Copia, Evidenzia, Sottolinea, Oscura e Modifica. Due tocchi prendono una parola, tre tutto il paragrafo.", 12.5, e.muted);
    if let Some((_, rects, text)) = ed.tsel_words() {
        let short: String = text.replace('\n', " ").chars().take(70).collect();
        let more = if text.chars().count() > 70 { "…" } else { "" };
        y = callout(f, fl, y, e.acc, &format!("Selezionate {}", plural(rects.len(), "parola", "parole")), &format!("«{}{more}»", cedro::i18n::lit(&short)));
        let (a, b) = two(fl, y, 38.0);
        if fl.vis(y, 38.0) {
            outline(f, e, a, "Copia", 13.0, Act::Ed(EdAct::TselCopy), true);
            outline(f, e, b, "Evidenzia", 13.0, Act::Ed(EdAct::TselMark(MarkKind::Highlight)), true);
        }
        y += 46.0;
        let (a, b) = two(fl, y, 38.0);
        if fl.vis(y, 38.0) {
            outline(f, e, a, "Sottolinea", 13.0, Act::Ed(EdAct::TselMark(MarkKind::Underline)), true);
            outline(f, e, b, "Oscura", 13.0, Act::Ed(EdAct::TselRedact), true);
        }
        y += 46.0;
        let (a, b) = two(fl, y, 38.0);
        if fl.vis(y, 38.0) {
            outline(f, e, a, "Modifica", 13.0, Act::Ed(EdAct::TselEdit), true);
            outline(f, e, b, "Togli la selezione", 13.0, Act::Ed(EdAct::TselClear), true);
        }
        y += 46.0;
    }
    if ed.complete {
        y = note(f, fl, y, "Funziona anche sulle scansioni dopo l'OCR.", 12.5, e.muted);
    }
    y
}

fn fonts_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = label(f, e, fl, y, "Caratteri nel file");
    let Some((_, list)) = ed.pr.fonts.as_ref() else {
        if fl.vis(y, 30.0) {
            f.spinner(fl.x + 12.0, y + 12.0, 9.0, e.acc);
            f.p.text("Leggo i caratteri…", fl.x + 30.0, y, fl.w - 30.0, 24.0, 13.0, SEMI, e.muted, TA::Left);
            f.animating = true;
        }
        return y + 36.0;
    };
    if list.is_empty() {
        return note(f, fl, y, "Questo file non ha testo scritto con caratteri (è fatto solo di immagini): passa dall'OCR.", 12.5, e.muted);
    }
    let from = ed.pr.font_from.clone().unwrap_or_else(|| list[0].name.clone());
    for (i, row) in list.iter().enumerate() {
        let r = (fl.x, y, fl.w, 54.0);
        if fl.vis(r.1, r.3) {
            let on = row.name == from;
            let act = Act::Ed(EdAct::FontRow(i));
            let t = f.hover_t(&act, true);
            veil(f, r, 8.0, if on { 0.13 } else { 0.05 + 0.05 * t });
            f.p.rrect(r.0, r.1, r.2, r.3, 8.0, None, Some(if on { (e.acc, 1.5) } else { (mix(e.e1, WHITE, 0.16), 1.0) }));
            f.p.text(&cedro::i18n::lit(&row.name), r.0 + 12.0, r.1 + 6.0, r.2 - 24.0, 22.0, 13.5, BOLD, WHITE, TA::Left);
            let pages = cedro::pdfmod::pages::ranges_text(&row.pages);
            let emb = match row.embedded {
                2 => "incorporato, tutte le lettere",
                1 => "incorporato, solo le lettere usate",
                _ => "non incorporato",
            };
            f.p.text(&format!("pag. {pages} · {emb}"), r.0 + 12.0, r.1 + 28.0, r.2 - 24.0, 18.0, 12.0, SANS, e.muted, TA::Left);
            f.focus_ring(r, 8.0, &act);
            f.hit(r, act);
        }
        y += 62.0;
    }
    y = label(f, e, fl, y + 4.0, &format!("Sostituisci {} con", cedro::i18n::lit(&from)));
    let items: Vec<(String, Rgb, bool, EdAct)> = FONTS.iter().enumerate().map(|(i, n)| (n.to_string(), e.acc, false, EdAct::FontSub(Some(i)))).collect();
    y = chips(f, e, fl, y, &items, 2);
    if ed.pr.swapping {
        y = note(f, fl, y, "Riscrivo i paragrafi…", 12.5, e.acc);
    }
    note(f, fl, y, "Cambia in tutte le pagine. Le righe si ricompongono da sole: il paragrafo va a capo su più righe e il giustificato resta giustificato. Con «Annulla» torna com'era.", 12.5, e.muted)
}

fn organize_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = note(f, fl, y, "Sopra vedi tutte le pagine. Tocca per sceglierne una, il cerchio in alto a sinistra per sceglierne più di una; tieni premuto e trascina per cambiare l'ordine. Poi usa i pulsanti sopra le pagine.", 12.5, e.muted);
    let tw = ed.pr.thumb_w;
    y = slider_row(f, e, fl, y, "Grandezza delle miniature", &format!("{} px", tw.round()), (tw - 110.0) / 120.0, EdAct::ThumbSlider);
    let plan = ed.plan_now();
    let turned = plan.iter().filter(|r| r.rot.rem_euclid(4) != 0).count();
    let added = plan.iter().filter(|r| !matches!(r.src, cedro::pdfmod::pages::Src::Orig(_))).count();
    let orig = ed.pr.orig_sizes.len();
    let kept: std::collections::HashSet<usize> = plan.iter().filter_map(|r| if let cedro::pdfmod::pages::Src::Orig(i) = r.src { Some(i) } else { None }).collect();
    y = kv(f, e, fl, y + 4.0, "Pagine", &plan.len().to_string());
    y = kv(f, e, fl, y, "Girate", &turned.to_string());
    y = kv(f, e, fl, y, "Aggiunte", &added.to_string());
    y = kv(f, e, fl, y, "Tolte", &orig.saturating_sub(kept.len()).to_string());
    note(f, fl, y + 8.0, "Tutto si annulla con la freccia in alto, e il file di partenza non si tocca.", 12.5, e.muted)
}

fn insert_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = label(f, e, fl, y, "Cosa inserisco");
    let w = ed.pr.ins_what;
    y = pick_row(f, e, fl, y, "Pagina vuota", "della misura di quella scelta", w == 0, EdAct::InsWhat(0));
    y = pick_row(f, e, fl, y, "Da un altro PDF…", "tutte le sue pagine, con commenti e campi", w == 1, EdAct::InsWhat(1));
    y = pick_row(f, e, fl, y, "Da un'immagine…", "JPEG, PNG, HEIC: una per pagina", w == 2, EdAct::InsWhat(2));
    y = label(f, e, fl, y + 4.0, "Dove");
    if fl.vis(y, 32.0) {
        let wh = ed.pr.ins_where;
        let items = vec![
            ("Prima".to_string(), wh == 0, Act::Ed(EdAct::InsWhere(0))),
            ("Dopo".to_string(), wh == 1, Act::Ed(EdAct::InsWhere(1))),
            ("In fondo".to_string(), wh == 2, Act::Ed(EdAct::InsWhere(2))),
        ];
        seg(f, e, (fl.x, y, fl.w, 32.0), &items);
    }
    y += 44.0;
    let hint = match (ed.pr.psel.first(), ed.pr.ins_where) {
        (_, 2) => "In fondo al documento.".to_string(),
        (Some(p), 0) => format!("Prima della pagina {}, quella scelta.", p + 1),
        (Some(_), _) => format!("Dopo la pagina {}, quella scelta.", ed.pr.psel.last().copied().unwrap_or(0) + 1),
        (None, 0) => "Nessuna pagina scelta: va all'inizio.".to_string(),
        (None, _) => "Nessuna pagina scelta: va in fondo.".to_string(),
    };
    y = note(f, fl, y, &hint, 12.5, e.muted);
    let go = match (w, ed.pr.scanning) {
        (3, true) => "Scansiono…",
        (3, false) => "Scansiona",
        _ => "Inserisci",
    };
    big_button(f, e, fl, y, go, EdAct::InsertGo, !(w == 3 && ed.pr.scanning))
}

fn extract_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = label(f, e, fl, y, "Pagine");
    let auto = cedro::pdfmod::pages::ranges_text(&ed.pr.psel);
    if fl.vis(y, 38.0) {
        let ph = if auto.is_empty() { "per esempio «1-2, 5»".to_string() } else { auto.clone() };
        input(f, e, (fl.x, y, fl.w, 38.0), EdField::ExtPages, &ed.pr.ext_text, &ph, 13.5, None);
    }
    y += 48.0;
    let text = if ed.pr.ext_text.trim().is_empty() { auto } else { ed.pr.ext_text.clone() };
    let stem = ed.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let out = match cedro::pdfmod::pages::parse_ranges(&text, ed.page_count()) {
        Ok(list) if ed.pr.ext_each => format!("Escono {}: {} e avanti.", plural(list.len(), "file", "file"), cedro::i18n::lit(&format!("{stem}-p{}.pdf", list.first().map_or(1, |p| p + 1)))),
        Ok(list) => format!("Esce come {}", cedro::i18n::lit(&format!("{stem}-pagine {}.pdf", cedro::pdfmod::pages::ranges_text(&list)))),
        Err(e2) => e2,
    };
    y = note(f, fl, y, &out, 12.5, e.muted);
    y = toggle_row(f, e, fl, y, "Un file per pagina", "", ed.pr.ext_each, EdAct::ExtEach);
    y = toggle_row(f, e, fl, y, "Toglile da questo file", "dopo averle estratte", ed.pr.ext_drop, EdAct::ExtDrop);
    big_button(f, e, fl, y + 8.0, if ed.pr.exporting { "Estraggo…" } else { "Estrai" }, EdAct::ExtractGo, !ed.pr.exporting)
}

fn split_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    use cedro::ui::pdfedwork::SplitBy;
    y = label(f, e, fl, y, "Dividi");
    let by = ed.pr.split;
    y = pick_row(f, e, fl, y, "Ogni tot pagine", "", matches!(by, SplitBy::Every(_)), EdAct::SplitBy(0));
    y = pick_row(f, e, fl, y, "Alle pagine vuote", "le pagine bianche fanno da separatore e si tolgono", by == SplitBy::Blank, EdAct::SplitBy(1));
    y = pick_row(f, e, fl, y, "Ai segnalibri", "un file per capitolo, col suo titolo", by == SplitBy::Bookmarks, EdAct::SplitBy(2));
    let mb = if let SplitBy::Size(v) = by { v } else { ed.pr.split_mb };
    y = pick_row(f, e, fl, y, "Per peso", &format!("file non più grandi di {mb} MB"), matches!(by, SplitBy::Size(_)), EdAct::SplitBy(3));
    match by {
        SplitBy::Every(n) => y = slider_row(f, e, fl, y + 4.0, "Pagine per file", &n.to_string(), (n as f32 - 1.0) / 19.0, EdAct::SplitN),
        SplitBy::Size(mb) => y = slider_row(f, e, fl, y + 4.0, "Massimo per file", &format!("{mb} MB"), (mb as f32 - 1.0) / 49.0, EdAct::SplitMb),
        _ => {}
    }
    let stem = ed.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let parts = match by {
        SplitBy::Every(k) => format!("{} file", ed.page_count().div_ceil(k.max(1))),
        _ => "i file".to_string(),
    };
    let names = cedro::i18n::lit(&format!("{stem}-1.pdf, {stem}-2.pdf…"));
    y = note(f, fl, y, &format!("Le forbici sopra mostrano dove si taglia. Escono {parts}: {names}; l'originale resta com'è."), 12.5, e.muted);
    big_button(f, e, fl, y, if ed.pr.exporting { "Divido…" } else { "Dividi" }, EdAct::SplitGo, !ed.pr.exporting)
}

fn merge_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = note(f, fl, y, "Le pagine dei PDF scelti arrivano in fondo: poi le sposti trascinandole. Commenti e campi restano.", 12.5, e.muted);
    y = big_button(f, e, fl, y, "Scegli i PDF da aggiungere…", EdAct::MergePick, true);
    let names: Vec<&String> = ed.pr.file_names.iter().filter(|n| !n.is_empty()).collect();
    if !names.is_empty() {
        y = label(f, e, fl, y, "Aggiunti");
        for n in names {
            if fl.vis(y, 30.0) {
                f.p.circle(fl.x + 8.0, y + 13.0, 7.0, Some(mix(e.acc, (0, 0, 0), 0.1)), None);
                f.p.text("✓", fl.x + 1.0, y + 1.0, 14.0, 24.0, 10.5, BOLD, e.on_acc, TA::Center);
                f.p.text(&cedro::i18n::lit(n), fl.x + 24.0, y, fl.w - 24.0, 26.0, 13.0, SEMI, WHITE, TA::Left);
            }
            y += 30.0;
        }
    }
    y
}

fn crop_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    y = note(f, fl, y, "Il riquadro tratteggiato sulla pagina è quello che resta. Il contenuto non si cancella: si nasconde, e si può rimettere.", 12.5, e.muted);
    for (k, name) in ["Sopra", "Sotto", "Sinistra", "Destra"].iter().enumerate() {
        let v = ed.pr.crop[k];
        y = slider_row(f, e, fl, y, name, &format!("{} mm", v.round()), v / 60.0, EdAct::CropSlider(k as u8));
    }
    if ed.complete {
        y = label(f, e, fl, y, "Su quali pagine");
        if fl.vis(y, 32.0) {
            let c = ed.pr.crop_on;
            let items = vec![
                ("Tutte".to_string(), c == 0, Act::Ed(EdAct::CropOn(0))),
                ("Questa".to_string(), c == 1, Act::Ed(EdAct::CropOn(1))),
                ("Scelte".to_string(), c == 2, Act::Ed(EdAct::CropOn(2))),
            ];
            seg(f, e, (fl.x, y, fl.w, 32.0), &items);
        }
        y += 44.0;
    }
    let any = ed.pr.crop.iter().any(|v| *v > 0.0);
    y = big_button(f, e, fl, y, "Ritaglia", EdAct::CropApply, any);
    let (a, b) = two(fl, y, 38.0);
    if fl.vis(y, 38.0) {
        outline(f, e, a, "Togli i margini bianchi", 12.5, Act::Ed(EdAct::CropAuto), true);
        outline(f, e, b, "Azzera", 13.0, Act::Ed(EdAct::CropZero), true);
    }
    y + 46.0
}

fn ocr_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    let scans = ed.pr.scans.as_ref().map(|s| s.1.len());
    let left = ed.unsure_left();
    y = match (ed.pr.ocr_done, scans) {
        (Some(n), _) => callout(f, fl, y, (0x3D, 0xCB, 0x8A), &format!("Letto: {}", plural(n, "pagina", "pagine")), &if left > 0 { format!("Il testo c'è: si cerca, si copia, si seleziona. {} da controllare.", plural(left, "parola incerta", "parole incerte")) } else { "Il testo c'è: si cerca, si copia, si seleziona.".to_string() }),
        (None, Some(0)) => callout(f, fl, y, e.acc, "Nessuna scansione", "Le pagine hanno già il loro testo. Per rileggerle lo stesso scegli «Tutte»."),
        (None, Some(n)) => callout(f, fl, y, AMBER, &format!("{} da leggere", if n == 1 { "1 pagina è una scansione".to_string() } else { format!("{n} pagine sono scansioni") }), "Un'immagine: non si cerca e non si copia finché non la leggo."),
        (None, None) => callout(f, fl, y, e.acc, "Guardo le pagine…", ""),
    };
    y = label(f, e, fl, y, "Lingue del documento");
    let items: Vec<(String, Rgb, bool, EdAct)> = cedro::ui::pdfedplan::OCR_LANGS.iter().enumerate().map(|(i, (code, name))| {
        let on = ed.pr.ocr_langs.contains(code);
        (name.to_string(), if on { e.acc } else { mix(e.e1, WHITE, 0.22) }, on, EdAct::OcrLang(i))
    }).collect();
    y = chips(f, e, fl, y, &items, 2);
    y = label(f, e, fl, y + 4.0, "Quali pagine");
    if fl.vis(y, 32.0) {
        let c = ed.pr.ocr_pages;
        let items = vec![
            ("Le scansioni".to_string(), c == 0, Act::Ed(EdAct::OcrPages(0))),
            ("Tutte".to_string(), c == 1, Act::Ed(EdAct::OcrPages(1))),
            ("Questa".to_string(), c == 2, Act::Ed(EdAct::OcrPages(2))),
        ];
        seg(f, e, (fl.x, y, fl.w, 32.0), &items);
    }
    y += 44.0;
    y = label(f, e, fl, y, "Cosa ne faccio");
    y = pick_row(f, e, fl, y, "Testo ricercabile", "la pagina resta l'immagine, il testo va sotto", !ed.pr.ocr_edit, EdAct::OcrOut(false));
    y = pick_row(f, e, fl, y, "Testo modificabile", "diventa testo vero, si cambia come le altre pagine", ed.pr.ocr_edit, EdAct::OcrOut(true));
    if ed.complete {
        y = label(f, e, fl, y + 4.0, "Precisione");
        if fl.vis(y, 32.0) {
            let items = vec![("Veloce".to_string(), ed.pr.ocr_fast, Act::Ed(EdAct::OcrFast(true))), ("Accurata".to_string(), !ed.pr.ocr_fast, Act::Ed(EdAct::OcrFast(false)))];
            seg(f, e, (fl.x, y, fl.w, 32.0), &items);
        }
        y += 44.0;
    }
    match ed.pr.ocr_busy {
        Some((done, total)) => {
            if fl.vis(y, 44.0) {
                f.p.rrect_a(fl.x, y, fl.w, 44.0, 8.0, e.acc, 0.16);
                let frac = if total == 0 { 0.0 } else { done as f32 / total as f32 };
                f.p.rrect(fl.x, y, (fl.w * frac).max(16.0), 44.0, 8.0, Some(mix(e.acc, e.e1, 0.35)), None);
                f.p.text(&format!("Leggo la pagina {} di {total}…", (done + 1).min(total)), fl.x, y, fl.w, 44.0, 13.5, BOLD, WHITE, TA::Center);
                f.animating = true;
            }
            y + 54.0
        }
        None => big_button(f, e, fl, y, if ed.pr.ocr_done.is_some() { "Rileggi" } else { "Riconosci il testo" }, EdAct::OcrGo, true),
    }
}

fn unsure_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    let live: Vec<(usize, &cedro::ui::pdfedplan::Unsure)> = ed.unsure_live().collect();
    if live.is_empty() {
        y = note(f, fl, y, if ed.pr.ocr_done.is_some() { "L'OCR non ha parole incerte: tutto letto bene." } else { "Prima passa da «Riconosci testo»: qui compaiono le parole che l'OCR ha letto male." }, 12.5, e.muted);
        return big_button(f, e, fl, y, "Riconosci il testo", EdAct::OcrGo, ed.pr.ocr_busy.is_none());
    }
    let todo = live.iter().filter(|(_, u)| !u.ok).count();
    if fl.vis(y, 24.0) {
        f.p.text("Parole incerte", fl.x, y, fl.w * 0.6, 22.0, 13.5, BOLD, WHITE, TA::Left);
        f.p.text(&if todo > 0 { format!("{todo} da controllare") } else { "tutte a posto".to_string() }, fl.x + fl.w * 0.4, y, fl.w * 0.6, 22.0, 12.5, SEMI, if todo > 0 { AMBER } else { e.muted }, TA::Right);
    }
    y += 32.0;
    for (i, u) in live {
        let r = (fl.x, y, fl.w, 76.0);
        if fl.vis(r.1, r.3) {
            veil(f, r, 8.0, if u.ok { 0.03 } else { 0.07 });
            f.p.rrect(r.0, r.1, r.2, r.3, 8.0, None, Some((if u.ok { mix(e.e1, WHITE, 0.12) } else { mix(AMBER, e.e1, 0.4) }, 1.0)));
            let go = Act::Ed(EdAct::UnsureGo(i));
            let head = (r.0 + 10.0, r.1 + 6.0, r.2 - 20.0, 22.0);
            f.p.text(&format!("Pag. {} · letto «{}»", u.page + 1, cedro::i18n::lit(&u.read)), head.0, head.1, head.2, head.3, 12.0, SEMI, e.muted, TA::Left);
            f.hit(head, go);
            let bw = 84.0;
            input(f, e, (r.0 + 10.0, r.1 + 32.0, r.2 - bw - 28.0, 34.0), EdField::Unsure(i), &u.fix, "correzione", 13.5, None);
            let b = (r.0 + r.2 - bw - 10.0, r.1 + 32.0, bw, 34.0);
            if u.ok {
                f.p.rrect(b.0, b.1, b.2, b.3, 8.0, Some(mix((0x3D, 0xCB, 0x8A), e.e1, 0.55)), None);
                f.p.text("✓ a posto", b.0, b.1, b.2, b.3, 12.5, BOLD, WHITE, TA::Center);
            } else {
                solid(f, e, b, "Va bene", 12.5, Act::Ed(EdAct::UnsureOk(i)), true);
            }
        }
        y += 84.0;
    }
    y = line_button(f, e, fl, y + 2.0, "Accetta tutte", EdAct::UnsureAll, todo > 0);
    note(f, fl, y, "Sulla pagina sono sottolineate in arancione: tocca una parola per portarla qui.", 12.5, e.muted)
}

fn deskew_panel(f: &mut Frame, ed: &PdfEd, e: E, fl: &Flow, mut y: f32) -> f32 {
    let list = ed.pr.scans.as_ref().map(|s| s.1.clone());
    y = match &list {
        None => callout(f, fl, y, e.acc, "Guardo le pagine…", ""),
        Some(l) if l.is_empty() => callout(f, fl, y, e.acc, "Nessuna scansione", "Le pagine sono testo vero: non c'è niente da raddrizzare."),
        Some(l) => {
            let bent: Vec<&(usize, f32)> = l.iter().filter(|x| x.1.abs() >= 0.15).collect();
            match bent.as_slice() {
                [] => callout(f, fl, y, (0x3D, 0xCB, 0x8A), "Scansioni dritte", "Si possono comunque togliere bordi neri e puntini."),
                [(p, a)] => callout(f, fl, y, AMBER, &format!("Pagina {} storta di {}°", p + 1, deg(*a)), "Lo scanner l'ha presa un po' di traverso."),
                many => callout(f, fl, y, AMBER, &format!("{} pagine storte", many.len()), &format!("La più storta di {}°.", deg(many.iter().map(|x| x.1.abs()).fold(0.0, f32::max)))),
            }
        }
    };
    let can = list.as_ref().is_some_and(|l| !l.is_empty()) && !ed.pr.deskewing;
    y = big_button(f, e, fl, y, if ed.pr.deskewing { "Raddrizzo…" } else { "Raddrizza le pagine" }, EdAct::DeskewGo, can);
    y = toggle_row(f, e, fl, y, "Togli i bordi neri", "attorno alla scansione", ed.pr.borders, EdAct::Borders);
    y = toggle_row(f, e, fl, y, "Togli macchie e puntini", "lascia testo e disegni", ed.pr.spots, EdAct::Spots);
    note(f, fl, y + 6.0, "La pagina diventa l'immagine ripulita: se c'era già il testo dell'OCR, rileggila dopo.", 12.5, e.muted)
}

/// Un angolo con un decimale, con la virgola in italiano.
fn deg(a: f32) -> String {
    let t = format!("{:.1}", a.abs());
    if cedro::i18n::english() { t } else { t.replace('.', ",") }
}
