//! Cedro 4 Labs, «Analizza citometria»: al centro il dot plot a densità con i gate disegnati a mano
//! (o l'istogramma, o la tabella delle popolazioni), a destra cosa si è letto e cosa esce. Lo stato
//! e i comandi stanno in `ui/labdati.rs`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use super::strumenti::{esito, num, riga_spunta, segmento};
use super::*;
use crate::citometria::{self, grafico, Asse, Fcs, Scelte, Statistica};
use crate::ui::core::{HitKind, Scroll};
use crate::ui::gfx::{Fit, Image, Rgb};
use crate::ui::labdati::{scale, CitoAct, EsceCito, VistaCito};
use crate::ui::theme::{LABS_INK, LABS_STAGE};

const WHITE: Rgb = (255, 255, 255);

fn a(x: CitoAct) -> Act {
    Act::Cito(x)
}

/// Un testo che viene dal file: non si traduce.
fn d(s: &str) -> String {
    crate::i18n::lit(s)
}

fn tradotto(s: &str) -> String {
    crate::i18n::lit(&crate::i18n::tr_string(s))
}

/// «12.345» (o «12,345» in inglese).
fn intero(n: usize) -> String {
    let s = n.to_string();
    let sep = if crate::i18n::english() { ',' } else { '.' };
    let mut out = String::new();
    for (k, c) in s.chars().enumerate() {
        if k > 0 && (s.len() - k) % 3 == 0 {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

fn valore(v: f64) -> String {
    let m = v.abs();
    let dec = if m >= 1000.0 {
        0
    } else if m >= 10.0 {
        1
    } else {
        2
    };
    num(v, dec)
}

fn percento(n: usize, tot: usize) -> String {
    if tot == 0 {
        return "–".into();
    }
    format!("{}%", num(100.0 * n as f64 / tot as f64, 1))
}

// ───────────────────────── cose calcolate una volta sola ─────────────────────────

/// Chi sta in ogni gate, la densità del dot plot, l'istogramma e le statistiche: si rifanno solo se
/// cambia il file o una scelta che li tocca.
#[derive(Default)]
struct Cache {
    dentro: Option<(String, Rc<Vec<Vec<bool>>>)>,
    dens: Option<(String, Image)>,
    hist: Option<(String, Rc<Vec<u32>>)>,
    stat: Option<(String, Rc<Vec<Statistica>>)>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

fn chiave_gate(fcs: &Arc<Fcs>, s: &Scelte) -> String {
    format!("{:p}|{:?}", Arc::as_ptr(fcs), s.gate)
}

/// Quali eventi stanno in ogni gate (con i gate genitori).
fn dentro(fcs: &Arc<Fcs>, s: &Scelte) -> Rc<Vec<Vec<bool>>> {
    let k = chiave_gate(fcs, s);
    if let Some(v) = CACHE.with(|c| c.borrow().dentro.as_ref().filter(|(ck, _)| *ck == k).map(|(_, v)| v.clone())) {
        return v;
    }
    let v = Rc::new(citometria::appartenenza(fcs, &s.gate));
    CACHE.with(|c| c.borrow_mut().dentro = Some((k, v.clone())));
    v
}

fn scelti<'a>(dentro: &'a [Vec<bool>], mostra: Option<usize>) -> Option<&'a [bool]> {
    mostra.and_then(|g| dentro.get(g)).map(|v| v.as_slice())
}

fn densita(fcs: &Arc<Fcs>, s: &Scelte, mostra: Option<usize>, lato: usize) -> Option<Image> {
    let k = format!("{}|{}|{}|{:?}|{mostra:?}|{lato}", chiave_gate(fcs, s), s.px, s.py, s.scala);
    if let Some(img) = CACHE.with(|c| c.borrow().dens.as_ref().filter(|(ck, _)| *ck == k).map(|(_, v)| v.clone())) {
        return Some(img);
    }
    let dn = dentro(fcs, s);
    let ax = Asse::per(fcs, s.px, s.scala);
    let ay = Asse::per(fcs, s.py, s.scala);
    let rgba = grafico::densita(fcs, s.px, s.py, &ax, &ay, scelti(&dn, mostra), lato);
    let img = Image::from_rgba(lato as u32, lato as u32, &rgba)?;
    CACHE.with(|c| c.borrow_mut().dens = Some((k, img.clone())));
    Some(img)
}

fn istogramma(fcs: &Arc<Fcs>, s: &Scelte, p: usize, mostra: Option<usize>, barre: usize) -> Rc<Vec<u32>> {
    let k = format!("{}|{p}|{:?}|{mostra:?}|{barre}", chiave_gate(fcs, s), s.scala);
    if let Some(v) = CACHE.with(|c| c.borrow().hist.as_ref().filter(|(ck, _)| *ck == k).map(|(_, v)| v.clone())) {
        return v;
    }
    let dn = dentro(fcs, s);
    let ax = Asse::per(fcs, p, s.scala);
    let v = Rc::new(grafico::istogramma(fcs, p, &ax, scelti(&dn, mostra), barre));
    CACHE.with(|c| c.borrow_mut().hist = Some((k, v.clone())));
    v
}

/// Le statistiche di tutti i parametri sugli eventi che si guardano.
fn statistiche(fcs: &Arc<Fcs>, s: &Scelte, mostra: Option<usize>) -> Rc<Vec<Statistica>> {
    let k = format!("{}|{mostra:?}", chiave_gate(fcs, s));
    if let Some(v) = CACHE.with(|c| c.borrow().stat.as_ref().filter(|(ck, _)| *ck == k).map(|(_, v)| v.clone())) {
        return v;
    }
    let dn = dentro(fcs, s);
    let v: Rc<Vec<Statistica>> = Rc::new((0..fcs.np()).map(|p| citometria::statistica(fcs, p, scelti(&dn, mostra))).collect());
    CACHE.with(|c| c.borrow_mut().stat = Some((k, v.clone())));
    v
}

/// Quanti eventi ci sono in una popolazione (None = tutti).
fn conta(fcs: &Fcs, dn: &[Vec<bool>], g: Option<usize>) -> usize {
    match g.and_then(|g| dn.get(g)) {
        Some(v) => v.iter().filter(|&&x| x).count(),
        None => fcs.eventi,
    }
}

/// Il colore di un gate sul grafico e nell'elenco.
pub(super) fn colore_gate(i: usize) -> Rgb {
    const C: [Rgb; 6] = [(0x1F, 0x1A, 0x26), (0xB0, 0x2E, 0x6E), (0x2E, 0x6B, 0x3C), (0x8A, 0x4B, 0x00), (0x3A, 0x3F, 0xA8), (0x6E, 0x3A, 0x8C)];
    C[i % C.len()]
}

/// L'elenco dei parametri per il menu di un asse.
pub fn menu_asse(app: &App, k: u8) -> (Vec<(String, Act)>, Option<usize>) {
    let Some((_, fcs)) = app.cito_corrente() else { return (Vec::new(), None) };
    let s = app.cito_scelte_per(&fcs);
    let attuale = match k {
        0 => s.px,
        1 => s.py,
        _ => app.cito_hist(&fcs),
    };
    let items = fcs.parametri.iter().enumerate().map(|(i, p)| (d(&p.etichetta()), a(CitoAct::Asse(k, i)))).collect();
    (items, Some(attuale))
}

// ───────────────────────── il centro ─────────────────────────

/// Il centro: le schede e, su un foglio bianco, il grafico o la tabella.
pub fn stage(f: &mut Frame, app: &App, fcs: &Arc<Fcs>, area: R) {
    let vista = app.cito.vista;
    let bar_h = 40.0;
    let labels: Vec<String> = VistaCito::TUTTE.iter().map(|v| v.nome().to_string()).collect();
    let widths: Vec<f32> = labels.iter().map(|t| f.measure(t, 15.0, SEMI) + 32.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 8.0;
    f.p.rrect_a(area.0, area.1, total, bar_h, 20.0, WHITE, 0.08);
    let mut bx = area.0 + 4.0;
    for (k, v) in VistaCito::TUTTE.iter().enumerate() {
        let r = (bx, area.1 + 4.0, widths[k], bar_h - 8.0);
        let act = a(CitoAct::Vista(*v));
        let on = *v == vista;
        if on {
            f.p.rrect(r.0, r.1, r.2, r.3, 16.0, Some((246, 242, 252)), None);
        } else if f.hovered(&act) {
            f.p.rrect_a(r.0, r.1, r.2, r.3, 16.0, WHITE, 0.1);
        }
        f.text_c(&labels[k], r, 15.0, SEMI, if on { LABS_STAGE } else { LABS_INK });
        f.focus_ring(r, 16.0, &act);
        f.hit(r, act);
        bx += widths[k];
    }
    // Il file, a destra: versione, citometro, eventi.
    let cit = fcs.citometro();
    let chip = d(&[fcs.versione.clone(), cit, format!("{} {}", intero(fcs.eventi), tradotto("eventi"))].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "));
    let cw = (f.measure(&chip, 14.5, SEMI) + 28.0).min(area.2 - total - 16.0);
    if cw > 120.0 {
        let r = (area.0 + area.2 - cw, area.1 + 4.0, cw, bar_h - 8.0);
        f.p.rrect_line(r.0, r.1, r.2, r.3, 16.0, crate::ui::theme::LABS_LINE, 1.5, 1.0, None);
        f.text_c(&chip, (r.0 + 12.0, r.1, r.2 - 24.0, r.3), 14.5, SEMI, crate::ui::theme::LABS_MUTED);
    }
    let body = (area.0, area.1 + bar_h + 12.0, area.2, area.3 - bar_h - 12.0);
    f.p.shadow(body.0, body.1, body.2, body.3, 14.0, 10.0, 0.3, 4.0);
    f.p.rrect(body.0, body.1, body.2, body.3, 14.0, Some(WHITE), None);
    let carta = (body.0 + 18.0, body.1 + 16.0, body.2 - 36.0, body.3 - 28.0);
    let s = app.cito_scelte_per(fcs);
    match vista {
        VistaCito::Dot => dot(f, app, fcs, &s, carta),
        VistaCito::Istogramma => isto(f, app, fcs, &s, carta),
        VistaCito::Tabella => tabella(f, app, fcs, &s, carta),
    }
}

/// La riga dei comandi sopra il grafico: gli assi a sinistra, la scala a destra.
fn comandi(f: &mut Frame, fcs: &Fcs, s: &Scelte, assi: &[(u8, &str, usize)], scambia: bool, r: R) {
    let pal = f.pal;
    let mut x = r.0;
    let seg_w = 300.0f32.min(r.2 * 0.4);
    let spazio = r.2 - seg_w - 16.0 - if scambia { 46.0 } else { 0.0 };
    let per = (spazio / assi.len() as f32).min(300.0);
    for (k, (quale, nome, p)) in assi.iter().enumerate() {
        let lw = f.measure(nome, 15.0, SEMI) + 10.0;
        f.text(nome, x, r.1, lw, r.3, 15.0, SEMI, pal.muted);
        let label = d(&fcs.parametri[*p].etichetta());
        f.select((x + lw, r.1, per - lw - 10.0, r.3), &label, None, 15.0, a(CitoAct::MenuAsse(*quale)));
        x += per;
        if scambia && k == 0 {
            let b = (x - 4.0, r.1 + 2.0, 36.0, r.3 - 4.0);
            let act = a(CitoAct::Scambia);
            if f.hovered(&act) {
                f.p.rrect(b.0, b.1, b.2, b.3, 9.0, Some(pal.alt), None);
            }
            f.icon(ic::ARROW_LEFT, b.0 + 1.0, b.1 + 2.0, 17.0, pal.text);
            f.icon(ic::ARROW_RIGHT, b.0 + 17.0, b.1 + 12.0, 17.0, pal.text);
            f.focus_ring(b, 9.0, &act);
            f.hit(b, act);
            x += 46.0;
        }
    }
    // FSC, SSC e tempo stanno sempre in scala lineare: con soli assi così la scelta non cambierebbe niente.
    if assi.iter().all(|(_, _, i)| fcs.parametri.get(*i).is_none_or(|p| p.lineare())) {
        f.p.text("Scala lineare: dimensione e granularità", r.0 + r.2 - seg_w, r.1, seg_w, r.3, 14.0, SANS, pal.muted, Align::Right);
        return;
    }
    let voci: Vec<(&str, bool, Act)> = scale().iter().map(|(sc, t)| (*t, s.scala == *sc, a(CitoAct::Scala(*sc)))).collect();
    segmento(f, (r.0 + r.2 - seg_w, r.1, seg_w, r.3), &voci);
}

/// Le tacche di un asse: lungo il bordo del grafico, con i numeri.
fn tacche_x(f: &mut Frame, ax: &Asse, pr: R) {
    let pal = f.pal;
    for (t, lab) in ax.tacche() {
        if !(-0.001..=1.001).contains(&t) {
            continue;
        }
        let x = pr.0 + t as f32 * pr.2;
        f.p.fill(x, pr.1 + pr.3, 1.0, 5.0, pal.muted);
        f.text_c(&d(&lab), (x - 40.0, pr.1 + pr.3 + 6.0, 80.0, 20.0), 13.0, SANS, pal.muted);
    }
}

fn tacche_y(f: &mut Frame, ay: &Asse, pr: R) {
    let pal = f.pal;
    for (t, lab) in ay.tacche() {
        if !(-0.001..=1.001).contains(&t) {
            continue;
        }
        let y = pr.1 + pr.3 - t as f32 * pr.3;
        f.p.fill(pr.0 - 5.0, y, 5.0, 1.0, pal.muted);
        f.p.text(&d(&lab), pr.0 - 58.0, y - 10.0, 50.0, 20.0, 13.0, SANS, pal.muted, Align::Right);
    }
}

fn dot(f: &mut Frame, app: &App, fcs: &Arc<Fcs>, s: &Scelte, r: R) {
    let pal = f.pal;
    let (deep, _) = super::labs::colors(app);
    comandi(f, fcs, s, &[(0, "X", s.px), (1, "Y", s.py)], true, (r.0, r.1, r.2, 38.0));
    let mostra = app.cito.mostra;
    let dn = dentro(fcs, s);
    // La popolazione che si guarda e quanti eventi ha.
    let tot = conta(fcs, &dn, mostra);
    let nome_pop = match mostra.and_then(|g| s.gate.get(g)) {
        Some(g) => d(&g.nome),
        None => tradotto("Tutti gli eventi"),
    };
    let riga = d(&format!("{nome_pop} · {} {}", intero(tot), tradotto(if tot == 1 { "evento" } else { "eventi" })));
    f.text(&riga, r.0, r.1 + 46.0, r.2, 22.0, 14.5, SEMI, pal.text);
    // Il grafico è quadrato, come in tutti i programmi dei citometri.
    let top = r.1 + 76.0;
    let sotto = 54.0;
    let sinistra = 64.0;
    let lato = (r.3 - (top - r.1) - sotto).min(r.2 - sinistra - 12.0).max(60.0);
    let pr = (r.0 + sinistra + ((r.2 - sinistra - lato) / 2.0).max(0.0), top, lato, lato);
    f.p.fill(pr.0, pr.1, pr.2, pr.3, (250, 249, 252));
    let ax = Asse::per(fcs, s.px, s.scala);
    let ay = Asse::per(fcs, s.py, s.scala);
    let px_lato = ((lato * f.p.scale) / 2.0).clamp(128.0, 384.0) as usize;
    if let Some(img) = densita(fcs, s, mostra, px_lato) {
        f.p.image(&img, pr.0, pr.1, pr.2, pr.3, 0.0, Fit::Cover);
    }
    f.p.rrect_line(pr.0, pr.1, pr.2, pr.3, 0.0, pal.muted, 1.0, 0.8, None);
    tacche_x(f, &ax, pr);
    tacche_y(f, &ay, pr);
    // I gate disegnati su questi assi, dentro la popolazione che si guarda.
    f.p.push_clip(pr.0 - 1.0, pr.1 - 1.0, pr.2 + 2.0, pr.3 + 2.0);
    let rect_di = |x0: f64, x1: f64, y0: f64, y1: f64| -> R {
        let (a0, a1) = (ax.pos(x0).clamp(-0.02, 1.02) as f32, ax.pos(x1).clamp(-0.02, 1.02) as f32);
        let (b0, b1) = (ay.pos(y0).clamp(-0.02, 1.02) as f32, ay.pos(y1).clamp(-0.02, 1.02) as f32);
        (pr.0 + a0 * pr.2, pr.1 + pr.3 - b1 * pr.3, (a1 - a0) * pr.2, (b1 - b0) * pr.3)
    };
    let mut etichette: Vec<(R, String, Rgb)> = Vec::new();
    for (i, g) in s.gate.iter().enumerate() {
        if g.dentro != mostra || g.px != s.px || g.py != s.py {
            continue;
        }
        let gr = rect_di(g.x0, g.x1, g.y0, g.y1);
        let c = colore_gate(i);
        f.p.rrect_line(gr.0, gr.1, gr.2, gr.3, 2.0, c, 2.0, 1.0, None);
        let n = conta(fcs, &dn, Some(i));
        etichette.push((gr, d(&format!("{} {}", g.nome, percento(n, tot))), c));
    }
    if let Some((p0, p1)) = app.cito.trascina {
        let gr = rect_di(p0.0.min(p1.0), p0.0.max(p1.0), p0.1.min(p1.1), p0.1.max(p1.1));
        f.p.rrect_a(gr.0, gr.1, gr.2, gr.3, 2.0, deep, 0.12);
        f.p.rrect_line(gr.0, gr.1, gr.2, gr.3, 2.0, deep, 2.0, 1.0, Some((6.0, 4.0)));
    }
    f.p.pop_clip();
    // Il nome e la percentuale del gate in un'etichetta bianca, appena sopra l'angolo.
    for (gr, t, c) in etichette {
        let w = f.measure(&t, 13.5, BOLD) + 14.0;
        let lx = gr.0.clamp(pr.0, pr.0 + pr.2 - w);
        let ly = (gr.1 - 24.0).max(pr.1 + 2.0);
        f.p.rrect(lx, ly, w, 21.0, 6.0, Some(WHITE), Some((c, 1.2)));
        f.text_c(&t, (lx, ly, w, 21.0), 13.5, BOLD, c);
    }
    f.hit_kind(pr, a(CitoAct::Piano), HitKind::Slider);
    let suggerimento = if s.gate.is_empty() { "Trascina sul grafico per disegnare un gate." } else { "Trascina sul grafico per un altro gate; nel pannello scegli quale guardare." };
    f.text_c(suggerimento, (r.0, pr.1 + pr.3 + 28.0, r.2, 22.0), 14.0, SANS, pal.muted);
}

fn isto(f: &mut Frame, app: &App, fcs: &Arc<Fcs>, s: &Scelte, r: R) {
    let pal = f.pal;
    let (deep, bright) = super::labs::colors(app);
    let p = app.cito_hist(fcs);
    comandi(f, fcs, s, &[(2, "Parametro", p)], false, (r.0, r.1, r.2, 38.0));
    let mostra = app.cito.mostra;
    let st = statistiche(fcs, s, mostra);
    let sp = st.get(p).cloned().unwrap_or_default();
    let nome_pop = match mostra.and_then(|g| s.gate.get(g)) {
        Some(g) => d(&g.nome),
        None => tradotto("Tutti gli eventi"),
    };
    let riga = d(&format!(
        "{nome_pop} · {} {} · {} {} · {} {} · CV {}%",
        intero(sp.eventi),
        tradotto("eventi"),
        tradotto("media"),
        valore(sp.media),
        tradotto("mediana"),
        valore(sp.mediana),
        num(sp.cv, 1)
    ));
    f.text(&riga, r.0, r.1 + 46.0, r.2, 22.0, 14.5, SEMI, pal.text);
    let pr = (r.0 + 64.0, r.1 + 84.0, r.2 - 76.0, r.3 - 84.0 - 34.0);
    if pr.2 < 40.0 || pr.3 < 40.0 {
        return;
    }
    let barre = ((pr.2 / 3.0) as usize).clamp(64, 256);
    let h = istogramma(fcs, s, p, mostra, barre);
    let max = h.iter().copied().max().unwrap_or(0).max(1) as f32;
    f.p.fill(pr.0, pr.1, pr.2, pr.3, (250, 249, 252));
    let bw = pr.2 / barre as f32;
    for (k, &c) in h.iter().enumerate() {
        if c == 0 {
            continue;
        }
        let hh = c as f32 / max * (pr.3 - 6.0);
        f.p.fill(pr.0 + k as f32 * bw, pr.1 + pr.3 - hh, bw.max(1.0) + 0.3, hh, mix(bright, deep, 0.35));
    }
    f.p.line(pr.0, pr.1 + pr.3, pr.0 + pr.2, pr.1 + pr.3, pal.muted, 1.0);
    f.p.line(pr.0, pr.1, pr.0, pr.1 + pr.3, pal.muted, 1.0);
    let ax = Asse::per(fcs, p, s.scala);
    tacche_x(f, &ax, pr);
    // I conteggi a sinistra: zero e il massimo.
    for (t, v) in [(0.0f32, 0u32), (1.0, max as u32)] {
        let y = pr.1 + pr.3 - t * (pr.3 - 6.0);
        f.p.text(&d(&intero(v as usize)), pr.0 - 60.0, y - 10.0, 52.0, 20.0, 13.0, SANS, pal.muted, Align::Right);
    }
}

fn tabella(f: &mut Frame, app: &App, fcs: &Arc<Fcs>, s: &Scelte, r: R) {
    let pal = f.pal;
    let dn = dentro(fcs, s);
    let mostra = app.cito.mostra;
    let st = statistiche(fcs, s, mostra);
    let off = f.ui.scroll(Scroll::LabDati);
    let _ = off;
    super::scrolled(f, r, Scroll::LabDati, |f| {
        let mut y = r.1;
        let riga_h = 30.0;
        // Le popolazioni.
        f.text("Popolazioni", r.0, y, r.2, 26.0, 16.5, BOLD, pal.text);
        y += 32.0;
        let col = [0.0f32, 0.34, 0.6, 0.8];
        let titoli = ["Popolazione", "Eventi", "% del padre", "% del totale"];
        for (k, t) in titoli.iter().enumerate() {
            let x = r.0 + col[k] * r.2;
            if k == 0 {
                f.text(t, x + 8.0, y, r.2 * 0.34 - 8.0, 24.0, 14.0, SEMI, pal.muted);
            } else {
                f.p.text(&tradotto(t), x, y, r.2 * 0.18, 24.0, 14.0, SEMI, pal.muted, Align::Right);
            }
        }
        y += 26.0;
        f.hline(r.0, y, r.2);
        let mut righe: Vec<(String, usize, usize, Option<usize>, usize)> = vec![(tradotto("Tutti gli eventi"), fcs.eventi, fcs.eventi, None, 0)];
        // In ordine di albero: ogni gate sotto il suo padre.
        fn figli(s: &Scelte, padre: Option<usize>, liv: usize, out: &mut Vec<(usize, usize)>) {
            for (i, g) in s.gate.iter().enumerate() {
                if g.dentro == padre {
                    out.push((i, liv));
                    figli(s, Some(i), liv + 1, out);
                }
            }
        }
        let mut albero = Vec::new();
        figli(s, None, 1, &mut albero);
        for (i, liv) in albero {
            let g = &s.gate[i];
            let n = conta(fcs, &dn, Some(i));
            let padre = conta(fcs, &dn, g.dentro);
            righe.push((g.nome.clone(), n, padre, Some(i), liv));
        }
        for (k, (nome, n, padre, gi, liv)) in righe.iter().enumerate() {
            if *gi == mostra {
                f.p.fill(r.0, y + 1.0, r.2, riga_h, mix(pal.primary, WHITE, 0.9));
            } else if k % 2 == 1 {
                f.p.fill(r.0, y + 1.0, r.2, riga_h, (248, 246, 251));
            }
            let x0 = r.0 + 8.0 + *liv as f32 * 18.0;
            if let Some(g) = gi {
                f.p.disc_a(x0 + 5.0, y + 1.0 + riga_h / 2.0, 5.0, colore_gate(*g), 1.0);
            }
            let tx = x0 + if gi.is_some() { 16.0 } else { 0.0 };
            f.text(&d(nome), tx, y + 1.0, r.0 + col[1] * r.2 - tx, riga_h, 14.5, SEMI, pal.text);
            let vals = [d(&intero(*n)), if gi.is_some() { d(&percento(*n, *padre)) } else { "–".into() }, d(&percento(*n, fcs.eventi))];
            for (c, v) in vals.iter().enumerate() {
                let x = r.0 + col[c + 1] * r.2;
                f.p.text(v, x, y + 1.0, r.2 * 0.18, riga_h, 14.5, SANS, pal.text, Align::Right);
            }
            let act = a(CitoAct::Mostra(*gi));
            f.hit((r.0, y + 1.0, r.2, riga_h), act);
            y += riga_h;
        }
        f.hline(r.0, y + 1.0, r.2);
        y += 26.0;
        // I parametri della popolazione che si guarda.
        let nome_pop = match mostra.and_then(|g| s.gate.get(g)) {
            Some(g) => d(&g.nome),
            None => tradotto("Tutti gli eventi"),
        };
        f.text(&d(&format!("{} · {nome_pop}", tradotto("Parametri"))), r.0, y, r.2, 26.0, 16.5, BOLD, pal.text);
        y += 32.0;
        let col = [0.0f32, 0.26, 0.48, 0.64, 0.82];
        let titoli = ["Parametro", "Marcatore", "Valore medio", "Mediana", "CV"];
        for (k, t) in titoli.iter().enumerate() {
            let x = r.0 + col[k] * r.2;
            if k < 2 {
                f.text(t, x + 8.0, y, r.2 * 0.22, 24.0, 14.0, SEMI, pal.muted);
            } else {
                f.p.text(&tradotto(t), x, y, r.2 * 0.16, 24.0, 14.0, SEMI, pal.muted, Align::Right);
            }
        }
        y += 26.0;
        f.hline(r.0, y, r.2);
        for (p, par) in fcs.parametri.iter().enumerate() {
            if p % 2 == 1 {
                f.p.fill(r.0, y + 1.0, r.2, riga_h, (248, 246, 251));
            }
            let sp = st.get(p).cloned().unwrap_or_default();
            f.text(&d(&par.nome), r.0 + 8.0, y + 1.0, r.2 * 0.25, riga_h, 14.5, SEMI, pal.text);
            f.text(&d(&par.marcatore), r.0 + col[1] * r.2 + 8.0, y + 1.0, r.2 * 0.21, riga_h, 14.5, SANS, pal.muted);
            let vals = [d(&valore(sp.media)), d(&valore(sp.mediana)), d(&format!("{}%", num(sp.cv, 1)))];
            for (c, v) in vals.iter().enumerate() {
                f.p.text(v, r.0 + col[c + 2] * r.2, y + 1.0, r.2 * 0.16, riga_h, 14.5, SANS, pal.text, Align::Right);
            }
            y += riga_h;
        }
        f.hline(r.0, y + 1.0, r.2);
        y - r.1 + 20.0
    });
}

// ───────────────────────── il pannello ─────────────────────────

/// Il riquadro «riconosciuto»: che file è, quanti eventi e parametri, se ha la compensazione.
fn riconosciuto(f: &mut Frame, fcs: &Fcs, x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    let cit = fcs.citometro();
    let titolo = d(&if cit.is_empty() { fcs.versione.clone() } else { format!("{} · {cit}", fcs.versione) });
    let mut pezzi = vec![
        format!("{} {}", intero(fcs.eventi), tradotto(if fcs.eventi == 1 { "evento" } else { "eventi" })),
        format!("{} {}", fcs.np(), tradotto("parametri")),
    ];
    pezzi.push(tradotto(if fcs.compensazione.is_some() { "matrice di compensazione nel file" } else { "senza matrice di compensazione" }));
    if fcs.insiemi > 1 {
        pezzi.push(tradotto("più insiemi di dati: si legge il primo"));
    }
    let riga = d(&pezzi.join(" · "));
    let lines = f.p.wrap_lines(&riga, 14.0, SANS, w - 28.0, 4).len().max(1);
    let h = 12.0 + 28.0 + lines as f32 * 19.0 + 12.0;
    f.p.rrect(x, y, w, h, 12.0, Some(mix(pal.ok, pal.surface, 0.9)), Some((mix(pal.ok, pal.surface, 0.5), 1.5)));
    f.p.disc_a(x + 24.0, y + 25.0, 11.0, pal.ok, 0.18);
    f.icon(ic::CHECK, x + 15.0, y + 16.0, 18.0, pal.ok);
    f.text(&titolo, x + 44.0, y + 12.0, w - 56.0, 26.0, 16.5, BOLD, pal.text);
    f.para(&riga, x + 14.0, y + 42.0, w - 28.0, 14.0, SANS, pal.muted, 1.35, 4);
    h
}

/// «Salvataggio»: dove vanno i file e cosa fare se esistono già (come nelle altre pagine).
pub(super) fn salvataggio(f: &mut Frame, app: &App, x: f32, y: f32, w: f32) -> f32 {
    let pal = f.pal;
    let mut cy = y;
    f.text("Salvataggio", x, cy, w, 24.0, 15.0, SEMI, pal.muted);
    cy += 32.0;
    f.text("Cartella", x, cy, 110.0, 42.0, 15.0, SEMI, pal.text);
    super::dest_select(f, app, (x + 116.0, cy, w - 116.0, 42.0), 15.0);
    cy += 48.0;
    cy += f.para(&super::dest_note(app), x, cy, w, 14.0, SANS, pal.muted, 1.4, 3) + 14.0;
    f.text("Se esiste già", x, cy, 110.0, 42.0, 15.0, SEMI, pal.text);
    super::exists_select(f, app, (x + 116.0, cy, w - 116.0, 42.0), 15.0);
    cy += 48.0;
    cy += f.para(&app.exists_example(), x, cy, w, 14.0, SANS, pal.muted, 1.4, 2);
    cy - y
}

/// Il corpo del pannello di destra con un FCS: il file, le note, cosa esce, i gate, dove si salva.
pub fn side_body(f: &mut Frame, app: &App, i: usize, fcs: &Arc<Fcs>, body: R, x: f32, w: f32) {
    let pal = f.pal;
    let s = app.cito_scelte_per(fcs);
    let sc = &app.cito.scelte;
    super::scrolled(f, body, Scroll::Inspector, |f| {
        let mut cy = body.1 + 2.0;
        cy += riconosciuto(f, fcs, x, cy, w) + 12.0;
        let nota = esito(f, app, i, x, cy, w);
        if nota > 0.0 {
            cy += nota + 4.0;
        }
        f.text("Esce in", x, cy, w, 24.0, 15.0, SEMI, pal.muted);
        cy += 30.0;
        cy += riga_spunta(f, x, cy, w, "Excel", "statistiche, gate, eventi e strumento", sc.excel, a(CitoAct::Esce(EsceCito::Excel)));
        cy += riga_spunta(f, x, cy, w, "CSV", "un evento per riga", sc.csv, a(CitoAct::Esce(EsceCito::Csv)));
        cy += riga_spunta(f, x, cy, w, "Grafico (PNG)", "il dot plot con i gate, come lo vedi", sc.grafico, a(CitoAct::Esce(EsceCito::Grafico)));
        cy += riga_spunta(f, x, cy, w, "Copia anonima (FCS)", "senza nome del paziente, date e operatore", sc.anonimo, a(CitoAct::Esce(EsceCito::Anonimo)));
        f.hline(x, cy + 4.0, w);
        cy += 18.0;
        f.text("Eventi", x, cy, w, 24.0, 15.0, SEMI, pal.muted);
        cy += 30.0;
        let ce_gate = app.cito.mostra.is_some();
        let solo = sc.solo_gate && ce_gate;
        segmento(f, (x, cy, w, 38.0), &[("Tutti", !solo, a(CitoAct::SoloGate(false))), ("Solo il gate che guardi", solo, a(CitoAct::SoloGate(true)))]);
        cy += 44.0;
        if sc.solo_gate && !ce_gate {
            cy += f.para("Scegli qui sotto il gate da guardare: escono i suoi eventi.", x, cy, w, 14.0, SANS, pal.muted, 1.4, 2) + 6.0;
        }
        if fcs.compensazione.is_some() {
            cy += riga_spunta(f, x, cy + 4.0, w, "Compensa con la matrice del file", "$SPILLOVER, come l'ha salvata il citometro", sc.compensa, a(CitoAct::Compensa)) + 4.0;
        }
        f.hline(x, cy + 4.0, w);
        cy += 18.0;
        // I gate: chi si guarda, chi si toglie.
        f.text("Gate", x, cy, w, 24.0, 15.0, SEMI, pal.muted);
        cy += 30.0;
        let dn = dentro(fcs, &s);
        let mut voci: Vec<(Option<usize>, String, String, usize)> = vec![(None, tradotto("Tutti gli eventi"), d(&intero(fcs.eventi)), 0)];
        fn figli(s: &Scelte, padre: Option<usize>, liv: usize, out: &mut Vec<(usize, usize)>) {
            for (i, g) in s.gate.iter().enumerate() {
                if g.dentro == padre {
                    out.push((i, liv));
                    figli(s, Some(i), liv + 1, out);
                }
            }
        }
        let mut albero = Vec::new();
        figli(&s, None, 1, &mut albero);
        for (g, liv) in albero {
            let n = conta(fcs, &dn, Some(g));
            let padre = conta(fcs, &dn, s.gate[g].dentro);
            voci.push((Some(g), d(&s.gate[g].nome), d(&percento(n, padre)), liv));
        }
        // Gli indici dei gate del file seguono quelli delle scelte comuni solo se non ne è caduto nessuno.
        let stessi = s.gate.len() == sc.gate.len();
        for (g, nome, val, liv) in voci {
            let on = g == app.cito.mostra;
            let r = (x, cy, w, 36.0);
            let act = a(CitoAct::Mostra(g));
            if on {
                f.p.rrect(r.0, r.1, r.2, r.3, 9.0, Some(mix(pal.primary, pal.surface, 0.88)), Some((mix(pal.primary, pal.surface, 0.5), 1.2)));
            } else if f.hovered(&act) {
                f.p.rrect(r.0, r.1, r.2, r.3, 9.0, Some(pal.alt), None);
            }
            let x0 = x + 10.0 + (liv.saturating_sub(1)) as f32 * 16.0;
            match g {
                Some(gi) => f.p.disc_a(x0 + 6.0, cy + 18.0, 6.0, colore_gate(gi), 1.0),
                None => f.p.disc_a(x0 + 6.0, cy + 18.0, 6.0, pal.muted, 0.5),
            }
            let vw = f.measure(&val, 14.5, SEMI) + 6.0;
            let fine = x + w - if g.is_some() && stessi { 40.0 } else { 10.0 };
            f.text(&nome, x0 + 20.0, cy, fine - vw - x0 - 26.0, 36.0, 15.0, SEMI, pal.text);
            f.p.text(&val, fine - vw, cy, vw, 36.0, 14.5, SEMI, pal.muted, Align::Right);
            f.focus_ring(r, 9.0, &act);
            f.hit(r, act);
            if let (Some(gi), true) = (g, stessi) {
                let b = (x + w - 34.0, cy + 4.0, 28.0, 28.0);
                let via = a(CitoAct::TogliGate(gi));
                if f.hovered(&via) {
                    f.p.rrect(b.0, b.1, b.2, b.3, 8.0, Some(mix(pal.bad, pal.surface, 0.85)), None);
                }
                f.icon(ic::CLOSE, b.0 + 5.0, b.1 + 5.0, 18.0, if f.hovered(&via) { pal.bad } else { pal.muted });
                f.focus_ring(b, 8.0, &via);
                f.hit(b, via);
            }
            cy += 40.0;
        }
        if s.gate.len() < sc.gate.len() {
            cy += f.para("Questo file non ha i parametri di qualche gate: per lui quei gate non contano.", x, cy + 2.0, w, 14.0, SANS, pal.muted, 1.4, 3) + 8.0;
        }
        cy += f.para("I gate si disegnano trascinando sul dot plot e valgono per tutti i file in coda.", x, cy + 2.0, w, 14.0, SANS, pal.muted, 1.4, 3) + 12.0;
        f.hline(x, cy, w);
        cy += 16.0;
        cy += salvataggio(f, app, x, cy, w);
        cy - body.1 + 18.0
    });
}
