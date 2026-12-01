//! Finestre Guida e scelta della vista su GNOME e Plasma (le Impostazioni sono una pagina di `cedro::ui`), con i colori del Comune di Bondeno.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use cedro::guida;
use cedro::wheelgeom::WHEEL;
use cedro::wheelgfx;
use cedro::read_settings;
use gtk4::cairo::{Context, FontSlant, FontWeight, ImageSurface};
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{Application, CssProvider, DrawingArea, HeaderBar, Window, STYLE_PROVIDER_PRIORITY_APPLICATION};


const CSS: &str = "\
headerbar.cedro-head { background: #005E8E; color: #ffffff; box-shadow: none; }\
headerbar.cedro-head .title, headerbar.cedro-head button, headerbar.cedro-head label { color: #ffffff; }\
window.cedro-panel { background: #ffffff; color: #191919; }\
window.cedro-panel label { color: #191919; }\
window.cedro-panel label.cedro-muted { color: #455A64; font-size: 90%; }\
window.cedro-panel label.cedro-h { font-size: 155%; font-weight: bold; }\
window.cedro-panel label.cedro-rt { font-weight: bold; }\
window.cedro-panel button.suggested-action { background: #005E8E; color: #ffffff; }\
window.cedro-panel button.suggested-action label { color: #ffffff; }\
window.cedro-panel frame > label { color: #005E8E; font-weight: bold; }\
window.cedro-panel separator { background: #E5E5E5; min-height: 1px; }\
window.cedro-panel list.cedro-nav { background: #F3F5F7; padding: 10px 0; }\
window.cedro-panel list.cedro-nav row { background: transparent; padding: 5px 10px; margin: 1px 8px; border-radius: 8px; }\
window.cedro-panel list.cedro-nav row:hover { background: rgba(0,0,0,0.04); }\
window.cedro-panel list.cedro-nav row:selected { background: #ffffff; box-shadow: inset 3px 0 0 #005E8E; }\
window.cedro-panel list.cedro-nav row:selected label { font-weight: bold; }\
window.cedro-panel box.cedro-side { background: #F3F5F7; }\
window.cedro-panel box.cedro-middle { background: #F3F5F7; }\
window.cedro-panel box.cedro-card { background: #ffffff; border: 1px solid #E9ECEF; border-radius: 12px; box-shadow: 0 2px 10px rgba(0,0,0,0.08); margin: 12px 14px 12px 6px; }\
window.cedro-panel box.cedro-side list.cedro-nav { border-right: none; padding-top: 4px; }\
window.cedro-panel box.cedro-ente { margin: 14px 14px 4px; padding-bottom: 12px; border-bottom: 1px solid #E5E5E5; }\
window.cedro-panel label.cedro-ente-nome { color: #005E8E; font-weight: bold; }\
window.cedro-panel box.cedro-ente-about { background: #F2F7FB; border: 1px solid #D4E3EE; border-radius: 6px; padding: 8px 12px; margin-top: 14px; }\
window.cedro-panel box.cedro-foot { background: #F3F5F7; border-top: 1px solid #E5E5E5; padding: 12px 18px; }\
window.cedro-panel button.cedro-sec { background: #F3F5F7; background-image: none; border: 1px solid #E5E5E5; border-radius: 5px; padding: 5px 14px; box-shadow: none; }\
window.cedro-panel box.cedro-foot button.cedro-sec { background: #ffffff; }\
window.cedro-panel button.cedro-pri { background: #005E8E; background-image: linear-gradient(to bottom, ACC_TOP, ACC_BOTTOM); border: 1px solid ACC_BOTTOM; border-radius: 6px; padding: 5px 22px; box-shadow: 0 2px 6px rgba(0,0,0,0.2), inset 0 1px rgba(255,255,255,0.14); }\
window.cedro-panel button.cedro-pri:hover { background-image: linear-gradient(to bottom, ACC_HOT_TOP, ACC_HOT_BOTTOM); }\
window.cedro-panel button.cedro-pri label { color: #ffffff; font-weight: bold; }\
window.cedro-panel switch.cedro-sw { background: #ffffff; background-image: none; border: 1px solid #455A64; border-radius: 10px; min-width: 40px; min-height: 20px; box-shadow: none; }\
window.cedro-panel switch.cedro-sw:checked { background: #005E8E; border-color: #005E8E; }\
window.cedro-panel switch.cedro-sw slider { background: #455A64; background-image: none; border: none; border-radius: 50%; min-width: 12px; min-height: 12px; margin: 3px; box-shadow: none; }\
window.cedro-panel switch.cedro-sw:checked slider { background: #ffffff; }\
window.cedro-panel switch.cedro-sw label { font-size: 0; min-width: 0; }\
window.cedro-panel label.cedro-cap { color: #455A64; font-weight: bold; font-size: 85%; }\
window.cedro-panel label.cedro-isa { font-family: monospace; font-weight: bold; padding: 3px 10px; border-radius: 12px; background: #E6F2EA; color: #1B5E20; }\
window.cedro-panel label.cedro-isa-off { background: #F3F5F7; color: #8A96A0; }\
window.cedro-panel label.cedro-tag { font-weight: bold; font-size: 90%; padding: 2px 9px; border-radius: 4px; background: #E6F2EA; color: #1B5E20; }\
window.cedro-panel label.cedro-tag-off { background: #F3F5F7; color: #455A64; }\
window.cedro-panel switch.cedro-sw:disabled { opacity: 0.45; }\
window.cedro-panel entry.cedro-search { background: #ffffff; border: 1px solid #d6dee5; border-radius: 6px; padding: 5px 10px; box-shadow: none; }\
window.cedro-panel list.cedro-credits { background: transparent; }\
window.cedro-panel list.cedro-credits row { background: transparent; border-bottom: 1px solid #E5E5E5; padding: 0; }\
window.cedro-panel label.cedro-license { font-family: monospace; font-size: 80%; background: #F3F5F7; border-radius: 5px; padding: 8px; color: #455A64; }\
window.cedro-panel label.cedro-soon { font-size: 75%; font-weight: bold; padding: 1px 6px; border-radius: 4px; background: #E6EEFF; color: #005E8E; }";

/// Il foglio di stile nei colori del tema: quelli scritti sono del Comune di Bondeno.
/// In più: la sfumatura del pulsante «Salva» e il colore di ogni sezione (fondo e linea della scelta).
fn css() -> String {
    use cedro::ui::theme::mix;
    let t = cedro::tema::attivo();
    let hex = |c: (u8, u8, u8)| format!("#{:02X}{:02X}{:02X}", c.0, c.1, c.2);
    let base = if cedro::edizione::bondeno() {
        CSS.to_string()
    } else {
        CSS.replace("#005E8E", &hex(t.acc)).replace("#455A64", &hex(t.mute)).replace("#F3F5F7", &hex(t.surf)).replace("#E5E5E5", &hex(t.line)).replace("#191919", &hex(t.fg))
    };
    let acc = if cedro::edizione::bondeno() { (0x00, 0x5E, 0x8E) } else { t.acc };
    let mut css = base
        .replace("ACC_HOT_TOP", &hex(mix(acc, (255, 255, 255), 0.04)))
        .replace("ACC_HOT_BOTTOM", &hex(mix(acc, (0, 0, 0), 0.2)))
        .replace("ACC_TOP", &hex(mix(acc, (255, 255, 255), 0.16)))
        .replace("ACC_BOTTOM", &hex(mix(acc, (0, 0, 0), 0.06)));
    for (i, name) in NAV_ORDER.iter().enumerate() {
        let c = cedro::ui::sezioni::look(name).1;
        css.push_str(&format!(
            "window.cedro-panel list.cedro-nav row.cedro-sez-{i}:selected {{ background: {}; box-shadow: inset 3px 0 0 {}; }}",
            hex(mix(c, (255, 255, 255), 0.88)),
            hex(c)
        ));
    }
    css
}

/// Le schede nell'ordine in cui si vedono («Aspetto» è la seconda).
const NAV_ORDER: [&str; 9] = ["Generale", "Aspetto", "Ruota", "Salvataggio", "Qualità", "OCR", "Aggiornamenti", "Sistema", "Informazioni"];

fn style() {
    let Some(display) = gtk4::gdk::Display::default() else {
        return;
    };
    let provider = CssProvider::new();
    provider.load_from_string(&css());
    gtk4::style_context_add_provider_for_display(&display, &provider, STYLE_PROVIDER_PRIORITY_APPLICATION);
    // Il carattere segue il tema (Titillium Web con quello del Comune).
    crate::linux_font::apply();
}

pub(crate) fn titled(app: &Application, title: &str, width: i32, height: i32) -> Window {
    style();
    let window = Window::builder()
        .application(app)
        .title(t(title))
        .default_width(width)
        .default_height(height)
        .resizable(false)
        .build();
    window.add_css_class("cedro-panel");
    let bar = HeaderBar::new();
    bar.add_css_class("cedro-head");
    window.set_titlebar(Some(&bar));
    window
}

/// Il testo nella lingua dell'interfaccia.
fn t(s: &str) -> String {
    cedro::i18n::tr(s).into_owned()
}



/// Il disegno della Guida su cairo: le primitive di `cedro::guida`.
struct CairoCanvas<'a> {
    cr: &'a Context,
    cache: &'a mut Vec<((usize, i32), ImageSurface)>,
}

fn set_font(cr: &Context, size: f64, bold: bool) {
    cr.select_font_face(cedro::tema::attivo().font, FontSlant::Normal, if bold { FontWeight::Bold } else { FontWeight::Normal });
    cr.set_font_size(size);
}

fn rgb(cr: &Context, c: (u8, u8, u8)) {
    cr.set_source_rgb(c.0 as f64 / 255.0, c.1 as f64 / 255.0, c.2 as f64 / 255.0);
}

fn rounded(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, std::f64::consts::FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
    cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
    cr.close_path();
}

impl guida::Canvas for CairoCanvas<'_> {
    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, c: guida::Rgb) {
        rgb(self.cr, c);
        self.cr.rectangle(x as f64, y as f64, w as f64, h as f64);
        let _ = self.cr.fill();
    }

    fn round(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, fill: Option<guida::Rgb>, line: Option<guida::Rgb>) {
        let cr = self.cr;
        // Il bordo sta dentro il riquadro, come su Windows.
        let (x, y, w, h) = (x as f64 + 0.5, y as f64 + 0.5, w as f64 - 1.0, h as f64 - 1.0);
        rounded(cr, x, y, w, h, radius as f64);
        if let Some(c) = fill {
            rgb(cr, c);
            let _ = cr.fill_preserve();
        }
        if let Some(c) = line {
            rgb(cr, c);
            cr.set_line_width(1.0);
            let _ = cr.stroke_preserve();
        }
        cr.new_path();
    }

    fn text(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32, size: f32, bold: bool, c: guida::Rgb, align: guida::Align, wrap: bool) {
        let s = &*cedro::i18n::tr(s);
        let cr = self.cr;
        set_font(cr, size as f64, bold);
        rgb(cr, c);
        let (x, y, w, h) = (x as f64, y as f64, w as f64, h as f64);
        let line_h = size as f64 * 1.3;
        let mut lines: Vec<String> = Vec::new();
        if wrap {
            let mut cur = String::new();
            for word in s.split(' ') {
                let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if !cur.is_empty() && cr.text_extents(&next).map(|e| e.x_advance() > w).unwrap_or(false) {
                    lines.push(std::mem::take(&mut cur));
                    cur = word.to_string();
                } else {
                    cur = next;
                }
            }
            lines.push(cur);
        } else {
            lines.push(s.to_string());
        }
        let fe = cr.font_extents().ok();
        let ascent = fe.map(|f| f.ascent()).unwrap_or(size as f64 * 0.8);
        let descent = fe.map(|f| f.descent()).unwrap_or(size as f64 * 0.2);
        let top = if wrap { y } else { y + (h - (ascent + descent)) / 2.0 };
        for (i, line) in lines.iter().enumerate() {
            let adv = cr.text_extents(line).map(|e| e.x_advance()).unwrap_or(0.0);
            let lx = match align {
                guida::Align::Left => x,
                guida::Align::Center => x + (w - adv) / 2.0,
                guida::Align::Right => x + w - adv,
            };
            cr.move_to(lx, top + ascent + i as f64 * line_h);
            let _ = cr.show_text(line);
        }
    }

    fn text_width(&mut self, s: &str, size: f32, bold: bool) -> f32 {
        let s = &*cedro::i18n::tr(s);
        set_font(self.cr, size as f64, bold);
        self.cr.text_extents(s).map(|e| e.x_advance() as f32).unwrap_or(0.0)
    }

    fn poly(&mut self, pts: &[(f32, f32)], fill: guida::Rgb, line: guida::Rgb) {
        let cr = self.cr;
        for (i, p) in pts.iter().enumerate() {
            if i == 0 {
                cr.move_to(p.0 as f64, p.1 as f64);
            } else {
                cr.line_to(p.0 as f64, p.1 as f64);
            }
        }
        cr.close_path();
        rgb(cr, fill);
        let _ = cr.fill_preserve();
        rgb(cr, line);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    }

    fn clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let _ = self.cr.save();
        self.cr.rectangle(x as f64, y as f64, w as f64, h as f64);
        self.cr.clip();
    }

    fn unclip(&mut self) {
        let _ = self.cr.restore();
    }

    fn wheel(&mut self, n: usize, hover: i32, cx: f32, cy: f32, size: f32, alpha: f32) {
        let key = (n, hover);
        if !self.cache.iter().any(|(k, _)| *k == key) {
            if let Some(img) = wheel_image(n, hover, 1) {
                self.cache.push((key, img));
            }
        }
        let Some((_, img)) = self.cache.iter().find(|(k, _)| *k == key) else { return };
        let k = size as f64 / WHEEL as f64;
        let _ = self.cr.save();
        self.cr.translate(cx as f64 - size as f64 / 2.0, cy as f64 - size as f64 / 2.0);
        self.cr.scale(k, k);
        let _ = self.cr.set_source_surface(img, 0.0, 0.0);
        let _ = self.cr.paint_with_alpha(alpha as f64);
        let _ = self.cr.restore();
    }

    fn logo(&mut self, left: f32, baseline: f32, scale: f32, ink: guida::Rgb, accent: guida::Rgb, real: guida::Rgb) {
        let f = |c: guida::Rgb| (c.0 as f64 / 255.0, c.1 as f64 / 255.0, c.2 as f64 / 255.0);
        cedro::logo::draw_cairo(self.cr, left as f64, baseline as f64, scale as f64, true, cedro::logo::Colors { ink: f(ink), accent: f(accent), real: f(real) });
    }

    fn stemma(&mut self, stemma: cedro::edizione::Stemma, x: f32, y: f32, w: f32, h: f32) {
        let key = (1000 + stemma as usize, -1);
        if !self.cache.iter().any(|(k, _)| *k == key) {
            if let Some(img) = crate::linux_firma::stemma_surface(stemma) {
                self.cache.push((key, img));
            }
        }
        let Some((_, img)) = self.cache.iter().find(|(k, _)| *k == key) else { return };
        crate::linux_firma::paint_surface(self.cr, img, x as f64, y as f64, w as f64, h as f64);
    }
}

fn wheel_image(n: usize, hover: i32, scale: u32) -> Option<ImageSurface> {
    let side = WHEEL as i32 * scale as i32;
    let surface = ImageSurface::create_for_data(
        wheelgfx::render_scaled(n, hover, scale),
        gtk4::cairo::Format::ARgb32,
        side,
        side,
        side * 4,
    )
    .ok()?;
    surface.set_device_scale(scale as f64, scale as f64);
    Some(surface)
}

/// Apre la Guida animata, o porta avanti quella già aperta. Il disegno è `cedro::ui::guida`, nei colori
/// e nel carattere del tema scelto.
pub fn open_guide(app: &Application) {
    use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
    use cedro::ui::guida::{Guida, Out, H, W};
    use cedro::ui::screen::Key;

    for window in app.windows() {
        if window.title().is_some_and(|name| name == t("Guida di Cedro")) {
            window.present();
            return;
        }
    }
    let theme = cedro::ui::theme::ThemeId::from_key(&read_settings().ui_theme);
    let window = titled(app, "Guida di Cedro", W as i32, H as i32);
    window.set_resizable(false);
    let area = DrawingArea::new();
    area.set_content_width(W as i32);
    area.set_content_height(H as i32);
    area.set_focusable(true);
    let started = Instant::now();
    let now = move || started.elapsed().as_millis() as u64;
    let guida = Rc::new(RefCell::new(Guida::new(theme, 0)));
    let cache = Rc::new(RefCell::new(GlyphCache::new()));
    {
        let (guida, cache) = (guida.clone(), cache.clone());
        area.set_draw_func(move |a, cr, w, h| {
            let sf = a.scale_factor().max(1);
            let (pw, ph) = (w * sf, h * sf);
            if pw <= 0 || ph <= 0 {
                return;
            }
            let mut cache = cache.borrow_mut();
            let k = pw as f32 / W;
            let mut painter = Painter::new(pw as u32, ph as u32, k, Fonts::for_theme(theme), &mut cache);
            guida.borrow_mut().draw(&mut painter, now());
            let data = painter.bgra();
            if let Ok(img) = ImageSurface::create_for_data(data, gtk4::cairo::Format::ARgb32, pw, ph, pw * 4) {
                cr.scale(1.0 / sf as f64, 1.0 / sf as f64);
                let _ = cr.set_source_surface(&img, 0.0, 0.0);
                let _ = cr.paint();
            }
        });
    }
    let motion = gtk4::EventControllerMotion::new();
    {
        let (g, ar) = (guida.clone(), area.clone());
        motion.connect_motion(move |_, x, y| {
            let mut g = g.borrow_mut();
            g.pointer_move(x as f32 * W / ar.width().max(1) as f32, y as f32 * H / ar.height().max(1) as f32);
            ar.set_cursor_from_name(Some(if g.is_hand() { "pointer" } else { "default" }));
        });
        let g = guida.clone();
        motion.connect_leave(move |_| {
            g.borrow_mut().pointer_leave();
        });
    }
    area.add_controller(motion);
    let click = gtk4::GestureClick::new();
    {
        let (g, ar, win) = (guida.clone(), area.clone(), window.clone());
        click.connect_pressed(move |_, _, x, y| {
            ar.grab_focus();
            let out = g.borrow_mut().pointer_down(x as f32 * W / ar.width().max(1) as f32, y as f32 * H / ar.height().max(1) as f32, now());
            if out == Out::Close {
                win.close();
            }
        });
    }
    area.add_controller(click);
    let keys = gtk4::EventControllerKey::new();
    {
        let (g, win) = (guida.clone(), window.clone());
        keys.connect_key_pressed(move |_, key, _, _| {
            let k = match key {
                gtk4::gdk::Key::Escape => Key::Escape,
                gtk4::gdk::Key::Right => Key::Right,
                gtk4::gdk::Key::Left => Key::Left,
                gtk4::gdk::Key::Down => Key::Down,
                gtk4::gdk::Key::Up => Key::Up,
                gtk4::gdk::Key::Return => Key::Enter,
                gtk4::gdk::Key::space => Key::Space,
                _ => return glib::Propagation::Proceed,
            };
            if g.borrow_mut().key(k, now()) == Out::Close {
                win.close();
            }
            glib::Propagation::Stop
        });
    }
    area.add_controller(keys);
    window.set_child(Some(&area));
    area.grab_focus();
    let weak = area.downgrade();
    glib::timeout_add_local(std::time::Duration::from_millis(33), move || match weak.upgrade() {
        Some(area) => {
            if area.is_mapped() {
                guida.borrow_mut().tick(now());
                area.queue_draw();
            }
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    });
    window.present();
}

/// «Come vuoi usare Cedro?»: le due anteprime animate; si apre al primo avvio.
pub fn open_view_choice(app: &Application) {
    use cedro::vista::{self, Hit};
    let window = titled(app, "Cedro: scegli la vista", vista::W as i32, vista::H as i32);
    let area = DrawingArea::new();
    area.set_content_width(vista::W as i32);
    area.set_content_height(vista::H as i32);
    let started = Instant::now();
    let now = move || started.elapsed().as_millis() as u64;
    let chosen = Rc::new(Cell::new(vista::initial()));
    let cache: Rc<RefCell<Vec<((usize, i32), ImageSurface)>>> = Rc::new(RefCell::new(Vec::new()));
    {
        let chosen = chosen.clone();
        area.set_draw_func(move |_, cr, _, _| {
            let mut cache = cache.borrow_mut();
            let mut canvas = CairoCanvas { cr, cache: &mut cache };
            vista::draw(&mut canvas, chosen.get(), now());
        });
    }
    let done = Rc::new(Cell::new(false));
    let click = gtk4::GestureClick::new();
    {
        let chosen = chosen.clone();
        let window = window.clone();
        let done = done.clone();
        click.connect_released(move |_, _, x, y| match vista::hit(x as f32, y as f32) {
            Some(Hit::Card(c)) => chosen.set(c),
            Some(Hit::Done) => {
                vista::save(chosen.get());
                done.set(true);
                window.close();
            }
            None => {}
        });
    }
    area.add_controller(click);
    // Chiusa senza scegliere: non lo richiediamo a ogni avvio.
    window.connect_close_request(move |_| {
        if !done.get() {
            vista::mark_asked();
        }
        glib::Propagation::Proceed
    });
    window.set_child(Some(&area));
    let weak = area.downgrade();
    glib::timeout_add_local(std::time::Duration::from_millis(33), move || match weak.upgrade() {
        Some(area) => {
            if area.is_mapped() {
                area.queue_draw();
            }
            glib::ControlFlow::Continue
        }
        None => glib::ControlFlow::Break,
    });
    window.present();
}
