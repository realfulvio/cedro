//! Il vetrino nel centro di Cedro 4 Labs: le tessere del livello giusto per lo zoom, sotto l'anteprima intera;
//! sopra, in alto a sinistra, la panoramica con lo zoom e, in basso, la barra di scala.

use super::*;
use crate::ui::core::HitKind;
use crate::ui::gfx::Rgb;
use crate::ui::theme::{labs_frame, labs_frame_hi, labs_ink, se, va, velo};
use crate::ui::vetrino::{livello_per, Misure, Vetrino, TESSERA, Z_MAX};

const WHITE: Rgb = (255, 255, 255);
/// Il fondo del vetrino dove non c'è tessuto (il vetro), come nei visori.
const VETRO: Rgb = (0xF2, 0xEE, 0xF1);
/// Lo stesso nei temi puliti: neutro, come il resto del banco (il rosato accanto al petrolio sembra sporco).
const VETRO_PULITO: Rgb = (0xF1, 0xF5, 0xF5);
/// La panoramica: larghezza e altezza del riquadro.
const MAPPA: (f32, f32) = (160.0, 100.0);

/// Le scelte rapide dello zoom: «Intero» e gli ingrandimenti del microscopio (o le proporzioni, se il file
/// non dice a che ingrandimento è stato scansionato). Il valore è lo zoom in punti per pixel pieno.
pub fn preset(m: &Misure) -> Vec<(String, f32)> {
    let mut v = vec![("Intero".to_string(), 0.0)];
    match m.ingr0() {
        Some(i0) => {
            for mag in [5.0f32, 10.0, 20.0, 40.0] {
                if mag / i0 <= Z_MAX + 1e-3 {
                    v.push((format!("{}×", mag as u32), mag / i0));
                }
            }
        }
        None => v.extend([("1:4".to_string(), 0.25), ("1:2".to_string(), 0.5), ("1:1".to_string(), 1.0), ("2:1".to_string(), 2.0)]),
    }
    v
}

/// «2,5×» con la virgola, o la percentuale se l'ingrandimento non si sa.
fn valore(m: &Misure, z: f32) -> String {
    match m.ingr0() {
        Some(i0) => {
            let x = i0 * z;
            let s = if x >= 10.0 { format!("{x:.0}") } else { format!("{x:.1}").trim_end_matches(".0").to_string() };
            format!("{}×", s.replace('.', ","))
        }
        None => format!("{:.0}%", z * 100.0),
    }
}

/// Gli angoli fuori dal riquadro arrotondato, ridipinti col fondo della finestra (le tessere sono quadrate).
fn angoli(f: &mut Frame, r: R, raggio: f32) {
    let k = raggio * 0.5523;
    let h = f.h.max(1.0);
    for (cx, cy, sx, sy) in [(r.0, r.1, 1.0, 1.0), (r.0 + r.2, r.1, -1.0, 1.0), (r.0, r.1 + r.3, 1.0, -1.0), (r.0 + r.2, r.1 + r.3, -1.0, -1.0)] {
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(cx, cy);
        pb.line_to(cx + sx * raggio, cy);
        pb.cubic_to(cx + sx * (raggio - k), cy, cx, cy + sy * (raggio - k), cx, cy + sy * raggio);
        pb.close();
        // Il fondo della finestra sfuma dall'alto a metà altezza.
        let c = mix(labs_frame_hi(), labs_frame(), (cy / (h * 0.5)).clamp(0.0, 1.0));
        if let Some(p) = pb.finish() {
            f.p.fill_path(&p, c, 1.0, false);
        }
    }
}

/// Il vetrino nel riquadro `r`, allo zoom e nel punto scelti.
pub(super) fn vetro(f: &mut Frame, app: &App, i: usize, v: &Vetrino, r: R, zona: R) {
    let Some(m) = v.misure() else { return };
    let (w0, h0) = m.pieno();
    let (z, cx, cy) = {
        let mut vista = v.vista.borrow_mut();
        vista.r = r;
        vista.zona = zona;
        Vetrino::limita(&mut vista, &m);
        (vista.z, vista.cx, vista.cy)
    };
    let (sx, sy) = (zona.0 + zona.2 / 2.0 - cx * z, zona.1 + zona.3 / 2.0 - cy * z);
    f.p.rrect(r.0, r.1, r.2, r.3, 16.0, Some(se(VETRO, VETRO_PULITO)), None);
    f.p.push_clip(r.0, r.1, r.2, r.3);
    let path = &app.files[i].path;
    let dpr = f.p.scale;
    let lv = livello_per(&m, z, dpr);
    // Le tessere visibili di un livello: colonne e righe.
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
    // Ai pixel interi dello schermo: fra una tessera e l'altra non resta una riga di fondo.
    let snap = |v: f32| (v * dpr).round() / dpr;
    let disegna = |f: &mut Frame, tiles: Vec<((usize, u32, u32), crate::ui::gfx::Image)>, k: f32| {
        for ((_, tx, ty), img) in tiles {
            let x = snap(sx + (tx * TESSERA) as f32 * k);
            let y = snap(sy + (ty * TESSERA) as f32 * k);
            let x2 = snap(sx + (tx * TESSERA + img.w) as f32 * k);
            let y2 = snap(sy + (ty * TESSERA + img.h) as f32 * k);
            f.p.image_rect(&img, x, y, x2 - x, y2 - y);
        }
    };
    // Le tessere del livello giusto, chieste prima quelle al centro.
    let giuste = zona(lv).map(|((c0, c1), (r0, r1), k)| {
        let (mx, my) = ((c0 + c1) as f32 / 2.0, (r0 + r1) as f32 / 2.0);
        let mut chieste: Vec<(usize, u32, u32)> = (r0..=r1).flat_map(|ty| (c0..=c1).map(move |tx| (lv, tx, ty))).collect();
        chieste.sort_by(|a, b| {
            let da = (a.1 as f32 - mx).powi(2) + (a.2 as f32 - my).powi(2);
            let db = (b.1 as f32 - mx).powi(2) + (b.2 as f32 - my).powi(2);
            da.total_cmp(&db)
        });
        let pronte = v.tessere(&chieste, &[]);
        (chieste, pronte, k)
    });
    // Dove mancano ancora tessere: lì sotto si vede l'anteprima intera, e sopra le tessere già lette dei livelli
    // più piccoli (più sfocate). Quando ci sono tutte non si disegna niente sotto: a 1:1 l'anteprima e i due livelli
    // sotto, ingranditi alla misura del vetrino, costavano più delle tessere stesse a ogni fotogramma.
    let buco: Option<R> = match &giuste {
        None => Some(r),
        Some((chieste, pronte, k)) => {
            let ci_sono: std::collections::HashSet<(usize, u32, u32)> = pronte.iter().map(|(c, _)| *c).collect();
            let (lw, lh) = m.livelli[lv];
            let mut b: Option<(f32, f32, f32, f32)> = None;
            for &(_, tx, ty) in chieste.iter().filter(|c| !ci_sono.contains(c)) {
                let x = sx + (tx * TESSERA) as f32 * k;
                let y = sy + (ty * TESSERA) as f32 * k;
                let x2 = sx + ((tx + 1) * TESSERA).min(lw) as f32 * k;
                let y2 = sy + ((ty + 1) * TESSERA).min(lh) as f32 * k;
                b = Some(match b {
                    None => (x, y, x2, y2),
                    Some(p) => (p.0.min(x), p.1.min(y), p.2.max(x2), p.3.max(y2)),
                });
            }
            b.map(|(x0, y0, x1, y1)| (x0.floor() - 1.0, y0.floor() - 1.0, x1.ceil() - x0.floor() + 2.0, y1.ceil() - y0.floor() + 2.0))
        }
    };
    if let Some(b) = buco {
        f.p.push_clip(b.0, b.1, b.2, b.3);
        let sotto = app.previews.get(&(path.clone(), 0)).and_then(|o| o.clone()).or_else(|| app.media_of(path).and_then(|m| m.thumb.clone()));
        if let Some(img) = &sotto {
            f.p.image_rect(img, sx, sy, w0 * z, h0 * z);
        }
        for l in ((lv + 1)..m.livelli.len().min(lv + 3)).rev() {
            if let Some((c, rr, k)) = zona(l) {
                let pronte = v.pronte(l, c, rr);
                disegna(f, pronte, k);
            }
        }
        f.p.pop_clip();
    }
    if let Some((_, pronte, k)) = giuste {
        disegna(f, pronte, k);
    }
    // Sopra le tessere le regioni di QuPath (solo le classi accese), che seguono zoom e spostamento.
    if let Some(a) = app.media_of(path).and_then(|m| m.annotazioni.clone()) {
        regioni(f, app, &a, (sx, sy, z), r);
    }
    f.p.pop_clip();
    angoli(f, r, 16.0);
    // Tutto il riquadro si trascina (e la rotella ingrandisce dove sta il mouse).
    f.hit_kind(r, Act::VetPan, HitKind::Slider);
}

/// Sopra il vetrino: la panoramica con lo zoom (in alto a sinistra, sotto la pillola del nome) e la barra
/// di scala in basso a sinistra, appena sopra `fondo`.
pub(super) fn sopra(f: &mut Frame, app: &App, i: usize, v: &Vetrino, r: R, x0: f32, fondo: f32) {
    let Some(m) = v.misure() else { return };
    let vista = *v.vista.borrow();
    let (w0, h0) = m.pieno();
    let (mw, mh) = MAPPA;
    let pad = 5.0;
    let x = x0;
    let y = r.1 + 56.0;
    let card_w = mw + 2.0 * pad;
    let righe = 3.0 * 26.0 + 2.0 * 4.0;
    let card = (x, y, card_w, pad + mh + 5.0 + righe + pad);
    super::labs::pillola(f, card, 12.0);
    // La panoramica: il vetrino intero, e il rettangolo rosso di quello che si sta guardando.
    let map = (x + pad, y + pad, mw, mh);
    f.p.rrect(map.0, map.1, map.2, map.3, 7.0, Some(se(VETRO, VETRO_PULITO)), None);
    let k = (mw / w0).min(mh / h0);
    let (iw, ih) = (w0 * k, h0 * k);
    let img_r = (map.0 + (mw - iw) / 2.0, map.1 + (mh - ih) / 2.0, iw, ih);
    let path = &app.files[i].path;
    let thumb = app.media_of(path).and_then(|m| m.thumb.clone()).or_else(|| app.previews.get(&(path.clone(), 0)).and_then(|o| o.clone()));
    if let Some(img) = &thumb {
        f.p.image(img, img_r.0, img_r.1, img_r.2, img_r.3, 0.0, crate::ui::gfx::Fit::Cover);
    }
    let (hw, hh) = (vista.zona.2 / 2.0 / vista.z.max(1e-6), vista.zona.3 / 2.0 / vista.z.max(1e-6));
    let vx0 = ((vista.cx - hw).max(0.0)) * k;
    let vy0 = ((vista.cy - hh).max(0.0)) * k;
    let vx1 = ((vista.cx + hw).min(w0)) * k;
    let vy1 = ((vista.cy + hh).min(h0)) * k;
    if !vista.intero {
        f.p.push_clip(map.0, map.1, map.2, map.3);
        f.p.rrect_line(img_r.0 + vx0, img_r.1 + vy0, (vx1 - vx0).max(4.0), (vy1 - vy0).max(4.0), 2.0, (0xFF, 0x4F, 0x64), 2.0, 1.0, None);
        f.p.pop_clip();
    }
    let lab = crate::i18n::lit(&crate::i18n::tr_string("Panoramica").to_uppercase());
    let lw = f.measure(&lab, 9.5, BOLD) + 10.0;
    f.p.rrect_a(map.0 + 4.0, map.1 + 4.0, lw, 16.0, 4.0, WHITE, 0.82);
    f.p.text(&lab, map.0 + 4.0, map.1 + 4.0, lw, 16.0, 9.5, BOLD, (0x5A, 0x4A, 0x6C), Align::Center);
    f.hit_kind(img_r, Act::VetMappa, HitKind::Slider);
    super::labs::geom_mappa(img_r);
    // Lo zoom: − valore +, «Intero», poi gli ingrandimenti.
    let mut ry = map.1 + mh + 5.0;
    let (bx, bw) = (map.0, mw);
    let tasto = |f: &mut Frame, b: R, label: &str, size: f32, on: bool, act: Act, forte: bool| {
        let t = f.hover_t(&act, !on);
        if on {
            let (deep, bright) = super::labs::colors(app);
            f.p.rrect_vgrad(b.0, b.1, b.2, b.3, 8.0, bright, mix(bright, deep, 0.35));
        } else {
            f.p.rrect_a(b.0, b.1, b.2, b.3, 8.0, velo(), va(if forte { 0.09 } else { 0.05 } + 0.09 * t));
        }
        f.p.text(&crate::i18n::lit(label), b.0, b.1, b.2, b.3, size, BOLD, if on { se((0x0D, 0x0A, 0x12), WHITE) } else { labs_ink() }, Align::Center);
        f.focus_ring(b, 8.0, &act);
        f.hit(b, act);
    };
    tasto(f, (bx, ry, 30.0, 26.0), "−", 16.0, false, Act::VetZoom(-1), true);
    tasto(f, (bx + bw - 30.0, ry, 30.0, 26.0), "+", 16.0, false, Act::VetZoom(1), true);
    let val = crate::i18n::lit(&valore(&m, vista.z));
    f.p.text(&val, bx + 30.0, ry, bw - 60.0, 26.0, 13.5, BOLD, labs_ink(), Align::Center);
    ry += 30.0;
    let presets = preset(&m);
    let fit = Vetrino::intero(&m, vista.zona);
    tasto(f, (bx, ry, bw, 26.0), &crate::i18n::tr_string(&presets[0].0), 12.5, vista.intero, Act::VetMag(0), false);
    ry += 30.0;
    let rest = presets.len().saturating_sub(1).max(1) as f32;
    let cw = (bw - 3.0 * (rest - 1.0)) / rest;
    for (k, (label, z)) in presets.iter().enumerate().skip(1) {
        let b = (bx + (k - 1) as f32 * (cw + 3.0), ry, cw, 26.0);
        if *z <= fit * 1.001 {
            // Un vetrino piccolo intero è già più grande di così: l'ingrandimento c'è ma non serve.
            f.p.rrect_a(b.0, b.1, b.2, b.3, 8.0, velo(), va(0.03));
            f.p.text(&crate::i18n::lit(label), b.0, b.1, b.2, b.3, 12.5, BOLD, mix(labs_ink(), se((22, 15, 30), WHITE), 0.55), Align::Center);
            continue;
        }
        let on = !vista.intero && (vista.z - z).abs() <= vista.z * 0.01;
        tasto(f, b, label, 12.5, on, Act::VetMag(k as u8), false);
    }
    // La barra di scala, se il file dice quanti micrometri è un pixel.
    if let Some(mpp) = m.mpp.filter(|v| *v > 0.0) {
        let um = mpp / vista.z.max(1e-6);
        let nice = [1.0f32, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0].into_iter().find(|n| n / um >= 90.0).unwrap_or(20000.0);
        let len = (nice / um).round();
        let label = if nice >= 1000.0 { format!("{} mm", nice / 1000.0) } else { format!("{nice} µm") };
        let label = crate::i18n::lit(&label);
        let tw = f.measure(&label, 11.5, BOLD);
        let w = len.max(tw) + 16.0;
        let b = (x0 + 2.0, fondo - 36.0, w, 34.0);
        f.p.shadow(b.0, b.1, b.2, b.3, 9.0, 8.0, 0.25, 3.0);
        f.p.rrect_a(b.0, b.1, b.2, b.3, 9.0, WHITE, 0.82);
        let ink = (0x2A, 0x1F, 0x36);
        f.p.text(&label, b.0 + 8.0, b.1 + 3.0, w - 16.0, 16.0, 11.5, BOLD, ink, Align::Left);
        let (lx, ly) = (b.0 + 8.0, b.1 + 22.0);
        f.p.fill(lx, ly + 3.0, len, 2.0, ink);
        f.p.fill(lx, ly - 2.0, 2.0, 7.0, ink);
        f.p.fill(lx + len - 2.0, ly - 2.0, 2.0, 7.0, ink);
    }
}

/// Le annotazioni di QuPath sul vetrino: i poligoni velati e contornati col colore della classe, le linee e
/// i punti (le mitosi segnate a mano). `t` porta i pixel pieni allo schermo: origine e zoom.
fn regioni(f: &mut Frame, app: &App, a: &crate::qupath::Annotazioni, t: (f32, f32, f32), r: R) {
    use crate::qupath::Forma;
    let (sx, sy, z) = t;
    let porta = |p: &(f64, f64)| (sx + p.0 as f32 * z, sy + p.1 as f32 * z);
    // I contorni restano sottili anche ingrandendo; un'ombra scura sotto li fa leggere sul rosa e sul bianco.
    let lw = 2.0;
    for o in &a.oggetti {
        if app.qp.spente.contains(o.classe_o()) {
            continue;
        }
        let b = o.riquadro();
        let (x0, y0) = porta(&(b.0, b.1));
        let (x1, y1) = porta(&(b.2, b.3));
        // Fuori dal riquadro, o così piccolo che non si vedrebbe: niente.
        if x1 < r.0 - 8.0 || y1 < r.1 - 8.0 || x0 > r.0 + r.2 + 8.0 || y0 > r.1 + r.3 + 8.0 {
            continue;
        }
        let [cr, cg, cb] = o.colore_o();
        let c = (cr, cg, cb);
        match &o.forma {
            Forma::Poligoni(pol) => {
                if (x1 - x0).max(y1 - y0) < 1.5 {
                    f.p.disc_a((x0 + x1) / 2.0, (y0 + y1) / 2.0, 1.5, c, 0.9);
                    continue;
                }
                let mut pb = tiny_skia::PathBuilder::new();
                for anello in pol.iter().flatten() {
                    for (k, p) in anello.iter().enumerate() {
                        let (x, y) = porta(p);
                        if k == 0 {
                            pb.move_to(x, y);
                        } else {
                            pb.line_to(x, y);
                        }
                    }
                    pb.close();
                }
                if let Some(path) = pb.finish() {
                    f.p.fill_path(&path, c, 0.16, true);
                    f.p.stroke_path(&path, (0x1E, 0x14, 0x24), lw + 1.6);
                    f.p.stroke_path(&path, c, lw);
                }
            }
            Forma::Linee(linee) => {
                let mut pb = tiny_skia::PathBuilder::new();
                for l in linee {
                    for (k, p) in l.iter().enumerate() {
                        let (x, y) = porta(p);
                        if k == 0 {
                            pb.move_to(x, y);
                        } else {
                            pb.line_to(x, y);
                        }
                    }
                }
                if let Some(path) = pb.finish() {
                    f.p.stroke_path(&path, (0x1E, 0x14, 0x24), lw + 1.6);
                    f.p.stroke_path(&path, c, lw);
                }
            }
            Forma::Punti(punti) => {
                for p in punti {
                    let (x, y) = porta(p);
                    if x < r.0 - 8.0 || y < r.1 - 8.0 || x > r.0 + r.2 + 8.0 || y > r.1 + r.3 + 8.0 {
                        continue;
                    }
                    f.p.disc_a(x, y, 6.0, (0x1E, 0x14, 0x24), 0.55);
                    f.p.disc_a(x, y, 4.5, c, 0.95);
                    f.p.disc_a(x, y, 1.6, WHITE, 0.9);
                }
            }
        }
    }
}
