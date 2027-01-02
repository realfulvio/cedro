//! Cedro 4 Labs, «Leggi sequenze»: al centro il cromatogramma di una corsa Sanger (AB1, SCF) con la
//! qualità e le estremità tagliate, la sequenza a blocchi o il grafico della qualità; a destra cosa
//! si è letto e cosa esce. Lo stato e i comandi stanno in `ui/labdati.rs`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Weak};

use super::labs::{gruppo, interruttore, nota_regola, scelti, sezione, sigla, uscita, Segno};
use super::strumenti::{esito, num};
use super::*;
use crate::sequenze::{self, grafico, Sanger};
use crate::ui::core::{HitKind, Scroll};
use crate::ui::gfx::{Rgb, Weight};
use crate::ui::labdati::{basi_per_vista, EsceSeq, SeqAct, VistaSeq};
use crate::ui::theme::{labs_ink, labs_line, labs_muted, se, va, velo};

const WHITE: Rgb = (255, 255, 255);
const GRIGIO: Rgb = (0xEC, 0xE8, 0xF1);
const Q_BUONA: Rgb = (0x8C, 0x96, 0xF0);
const Q_BASSA: Rgb = (0xE0, 0xA3, 0xA0);

fn a(x: SeqAct) -> Act {
    Act::Seq(x)
}

fn d(s: &str) -> String {
    crate::i18n::lit(s)
}

fn tradotto(s: &str) -> String {
    crate::i18n::lit(&crate::i18n::tr_string(s))
}

fn rgb(c: [u8; 3]) -> Rgb {
    (c[0], c[1], c[2])
}

/// La corsa come si guarda: girata se si è scelto il complemento inverso, e il tratto buono.
struct Corsa {
    /// Usa l'indirizzo della corsa letta: `_fonte` ne tiene ferma la memoria finché la cache c'è, così
    /// una corsa aperta dopo non può prenderne l'indirizzo e trovarsi il cromatogramma di un'altra.
    chiave: String,
    _fonte: Weak<Sanger>,
    s: Sanger,
    taglio: (usize, usize),
    alto: f64,
}

thread_local! {
    static CACHE: RefCell<Option<Rc<Corsa>>> = const { RefCell::new(None) };
}

fn corsa(app: &App, s: &Arc<Sanger>) -> Rc<Corsa> {
    let sc = &app.seq.scelte;
    let chiave = format!("{:p}|{}|{}", Arc::as_ptr(s), sc.inverso, sc.taglia);
    if let Some(c) = CACHE.with(|c| c.borrow().clone()).filter(|c| c.chiave == chiave) {
        return c;
    }
    let run = if sc.inverso { s.complemento_inverso() } else { (**s).clone() };
    let taglio = if sc.taglia { run.taglio(sequenze::SOGLIA_Q20) } else { (0, run.len()) };
    let alto = grafico::altezza(&run, taglio);
    let c = Rc::new(Corsa { chiave, _fonte: Arc::downgrade(s), s: run, taglio, alto });
    CACHE.with(|x| *x.borrow_mut() = Some(c.clone()));
    c
}

/// Le basi che si vedono sul cromatogramma, da `a` a `b` escluso.
fn finestra(app: &App, n: usize, w: f32) -> (usize, usize) {
    let quante = basi_per_vista(w).min(n.max(1));
    let centro = app.seq_centro() * n as f32;
    let a = (centro - quante as f32 / 2.0).round().clamp(0.0, n.saturating_sub(quante) as f32) as usize;
    (a, (a + quante).min(n))
}

// ───────────────────────── il centro ─────────────────────────

pub fn stage(f: &mut Frame, app: &App, s: &Arc<Sanger>, area: R) {
    let vista = app.seq.vista;
    let bar_h = 40.0;
    let labels: Vec<String> = VistaSeq::TUTTE.iter().map(|v| v.nome().to_string()).collect();
    let widths: Vec<f32> = labels.iter().map(|t| f.measure(t, 15.0, SEMI) + 32.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 8.0;
    f.p.rrect_a(area.0, area.1, total, bar_h, 20.0, velo(), va(0.08));
    let mut bx = area.0 + 4.0;
    for (k, v) in VistaSeq::TUTTE.iter().enumerate() {
        let r = (bx, area.1 + 4.0, widths[k], bar_h - 8.0);
        let act = a(SeqAct::Vista(*v));
        let on = *v == vista;
        if on {
            f.p.rrect(r.0, r.1, r.2, r.3, 16.0, Some(se((246, 242, 252), (255, 255, 255))), None);
        } else if f.hovered(&act) {
            f.p.rrect_a(r.0, r.1, r.2, r.3, 16.0, velo(), va(0.1));
        }
        f.text_c(&labels[k], r, 15.0, SEMI, if on { se(crate::ui::theme::LABS_STAGE, labs_ink()) } else { labs_ink() });
        f.focus_ring(r, 16.0, &act);
        f.hit(r, act);
        bx += widths[k];
    }
    let chip = d(&[s.formato.clone(), s.strumento.clone(), format!("{} {}", s.len(), tradotto("basi"))].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "));
    let cw = (f.measure(&chip, 14.5, SEMI) + 28.0).min(area.2 - total - 16.0);
    if cw > 120.0 {
        let r = (area.0 + area.2 - cw, area.1 + 4.0, cw, bar_h - 8.0);
        f.p.rrect_line(r.0, r.1, r.2, r.3, 16.0, labs_line(), 1.5, 1.0, None);
        f.text_c(&chip, (r.0 + 12.0, r.1, r.2 - 24.0, r.3), 14.5, SEMI, labs_muted());
    }
    let body = (area.0, area.1 + bar_h + 12.0, area.2, area.3 - bar_h - 12.0);
    f.p.shadow(body.0, body.1, body.2, body.3, 14.0, 10.0, 0.3, 4.0);
    f.p.rrect(body.0, body.1, body.2, body.3, 14.0, Some(WHITE), None);
    let carta = (body.0 + 18.0, body.1 + 14.0, body.2 - 36.0, body.3 - 26.0);
    let c = corsa(app, s);
    if c.s.is_empty() {
        f.text_c("Il file non ha basi lette.", carta, 17.0, SEMI, f.pal.muted);
        return;
    }
    match vista {
        VistaSeq::Cromatogramma => cromatogramma(f, app, &c, carta),
        VistaSeq::Sequenza => blocchi(f, &c, carta),
        VistaSeq::Qualita => qualita(f, &c, carta),
    }
}

/// La riga in alto: dove si è nella corsa e il tratto buono.
fn riga_tratto(c: &Corsa) -> String {
    let (ta, tb) = c.taglio;
    if (ta, tb) == (0, c.s.len()) {
        return d(&format!("{} {}", c.s.len(), tradotto("basi")));
    }
    if tb <= ta {
        return tradotto("Nessun tratto sopra Q20: si terrebbe una sequenza vuota.");
    }
    d(&format!("{} {}–{} ({} {}) · {}", tradotto("Tratto buono"), ta + 1, tb, tb - ta, tradotto("basi"), tradotto("in grigio le estremità tagliate sotto Q20")))
}

fn cromatogramma(f: &mut Frame, app: &App, c: &Corsa, r: R) {
    let pal = f.pal;
    let (deep, _) = super::labs::colors(app);
    let s = &c.s;
    let n = s.len();
    f.text(&riga_tratto(c), r.0, r.1, r.2, 26.0, 14.5, SEMI, pal.text);
    // Sotto, la striscia di tutta la corsa con le frecce.
    let nav_h = 46.0;
    let cr = (r.0, r.1 + 36.0, r.2, r.3 - 36.0 - nav_h - 14.0);
    let (ba, bb) = finestra(app, n, cr.2);
    let s0 = grafico::bordo(s, ba);
    let s1 = grafico::bordo(s, bb).max(s0 + 1.0);
    // Un margine ai lati: la prima e l'ultima lettera (e i numeri) non finiscono tagliate a metà.
    let xc = |cmp: f64| cr.0 + 8.0 + ((cmp - s0) / (s1 - s0)) as f32 * (cr.2 - 16.0);
    let hq = if s.ha_qualita { 30.0 } else { 0.0 };
    let (hn, hb) = (18.0, 24.0);
    let tt = cr.1 + hq + hn + hb + 6.0;
    let fondo = cr.1 + cr.3;
    let ht = (fondo - tt).max(30.0);
    f.p.push_clip(cr.0, cr.1, cr.2, cr.3);
    // Le estremità tagliate.
    let (ta, tb) = c.taglio;
    for (ga, gb) in [(0usize, ta.min(n)), (tb.max(ta).min(n), n)] {
        let (ga, gb) = (ga.max(ba), gb.min(bb));
        if gb > ga {
            let (xa, xb) = (xc(grafico::bordo(s, ga)), xc(grafico::bordo(s, gb)));
            f.p.fill(xa, cr.1, xb - xa, cr.3, GRIGIO);
        }
    }
    // La qualità a barre (fino a Q60) con la linea di Q20.
    if s.ha_qualita {
        for i in ba..bb {
            let q = *s.qualita.get(i).unwrap_or(&0) as f32;
            let (xa, xb) = (xc(grafico::bordo(s, i)), xc(grafico::bordo(s, i + 1)));
            let hh = hq * q.min(60.0) / 60.0;
            f.p.fill(xa + 0.6, cr.1 + hq - hh, (xb - xa - 1.2).max(0.5), hh, if q >= 20.0 { Q_BUONA } else { Q_BASSA });
        }
        let y20 = cr.1 + hq - hq * 20.0 / 60.0;
        let mut x = cr.0;
        while x < cr.0 + cr.2 {
            f.p.fill(x, y20 - 0.5, 4.0f32.min(cr.0 + cr.2 - x), 1.0, (0x1E, 0x22, 0x5C));
            x += 7.0;
        }
    }
    // I numeri ogni 10 basi e le basi.
    for i in ba..bb {
        let Some(&p) = s.picchi.get(i) else { break };
        let xp = xc(p as f64);
        if (i + 1) % 10 == 0 {
            let xn = xp.clamp(cr.0 + 14.0, cr.0 + cr.2 - 14.0);
            f.text_c(&d(&(i + 1).to_string()), (xn - 30.0, cr.1 + hq, 60.0, hn), 12.5, SANS, pal.muted);
        }
        let b = s.basi[i];
        let col = if i < ta || i >= tb { mix(rgb(grafico::colore_base(b)), WHITE, 0.45) } else { rgb(grafico::colore_base(b)) };
        f.text_c(&d(&(b as char).to_string()), (xp - 12.0, cr.1 + hq + hn, 24.0, hb), 16.0, BOLD, col);
    }
    // Le tracce.
    let c0 = s0.floor().max(0.0) as usize;
    let c1 = (s1.ceil() as usize + 1).min(s.campioni());
    for k in 0..4 {
        let t = &s.tracce[k];
        if t.is_empty() || c0 >= c1.min(t.len()) {
            continue;
        }
        let mut pb = tiny_skia::PathBuilder::new();
        for cmp in c0..c1.min(t.len()) {
            let y = fondo - (t[cmp] as f64 / c.alto).min(1.0) as f32 * ht;
            let x = xc(cmp as f64);
            if cmp == c0 {
                pb.move_to(x, y);
            } else {
                pb.line_to(x, y);
            }
        }
        if let Some(path) = pb.finish() {
            f.p.stroke_path(&path, rgb(grafico::COLORI[k]), 1.4);
        }
    }
    f.p.pop_clip();
    f.p.line(cr.0, fondo, cr.0 + cr.2, fondo, (0xC9, 0xC1, 0xD3), 1.0);
    // La striscia di tutta la corsa: la qualità, le estremità, e il riquadro di quello che si vede.
    let ny = cr.1 + cr.3 + 14.0;
    let frecce = [(ic::ARROW_LEFT, -1, r.0), (ic::ARROW_RIGHT, 1, r.0 + r.2 - 40.0)];
    for (icon, dir, bx) in frecce {
        let b = (bx, ny + 3.0, 40.0, nav_h - 6.0);
        let act = a(SeqAct::Passo(dir));
        let attiva = if dir < 0 { ba > 0 } else { bb < n };
        if attiva && f.hovered(&act) {
            f.p.rrect(b.0, b.1, b.2, b.3, 10.0, Some(pal.alt), None);
        }
        f.icon(icon, b.0 + 8.0, b.1 + (b.3 - 24.0) / 2.0, 24.0, if attiva { pal.text } else { mix(pal.text, WHITE, 0.7) });
        if attiva {
            f.focus_ring(b, 10.0, &act);
            f.hit(b, act);
        }
    }
    let nr = (r.0 + 50.0, ny, r.2 - 100.0, nav_h);
    f.p.rrect(nr.0, nr.1, nr.2, nr.3, 8.0, Some((248, 246, 251)), Some((pal.border, 1.0)));
    let xn = |i: usize| nr.0 + i as f32 / n as f32 * nr.2;
    if ta > 0 {
        f.p.fill(nr.0, nr.1 + 1.0, xn(ta) - nr.0, nr.3 - 2.0, GRIGIO);
    }
    if tb < n {
        f.p.fill(xn(tb), nr.1 + 1.0, nr.0 + nr.2 - xn(tb), nr.3 - 2.0, GRIGIO);
    }
    if s.ha_qualita {
        // Una barra per pixel circa: la qualità più bassa del gruppo di basi, che è quella che conta.
        let colonne = (nr.2 as usize).max(1);
        for k in 0..colonne {
            let (ia, ib) = (k * n / colonne, ((k + 1) * n / colonne).max(k * n / colonne + 1).min(n));
            if ia >= n {
                break;
            }
            let q = s.qualita[ia..ib.min(s.qualita.len()).max(ia)].iter().copied().min().unwrap_or(0) as f32;
            let hh = (nr.3 - 10.0) * q.min(60.0) / 60.0;
            f.p.fill(nr.0 + k as f32 * nr.2 / colonne as f32, nr.1 + nr.3 - 5.0 - hh, (nr.2 / colonne as f32).max(1.0), hh, if q >= 20.0 { Q_BUONA } else { Q_BASSA });
        }
    }
    let (wa, wb) = (xn(ba), xn(bb));
    f.p.rrect_a(wa, nr.1 + 1.0, (wb - wa).max(4.0), nr.3 - 2.0, 4.0, deep, 0.14);
    f.p.rrect_line(wa, nr.1 + 1.0, (wb - wa).max(4.0), nr.3 - 2.0, 4.0, deep, 2.0, 1.0, None);
    f.hit_kind(nr, a(SeqAct::Panoramica), HitKind::Slider);
}

/// La sequenza a blocchi di 10, con i numeri a sinistra come nei programmi di analisi.
fn blocchi(f: &mut Frame, c: &Corsa, r: R) {
    let pal = f.pal;
    let s = &c.s;
    let n = s.len();
    f.text(&riga_tratto(c), r.0, r.1, r.2, 26.0, 14.5, SEMI, pal.text);
    let area = (r.0, r.1 + 38.0, r.2, r.3 - 38.0);
    let cw = f.measure("ACGT", 16.0, Weight::Mono) / 4.0;
    let num_w = f.measure(&n.to_string(), 14.0, Weight::Mono) + 18.0;
    let blocco = cw * 10.0 + cw * 1.4;
    let per_riga = (((area.2 - num_w - 16.0) / blocco).floor().max(1.0) as usize) * 10;
    let righe = n.div_ceil(per_riga);
    let riga_h = 28.0;
    let (ta, tb) = c.taglio;
    super::scrolled(f, area, Scroll::LabDati, |f| {
        let off = f.ui.scroll(Scroll::LabDati);
        let prima = ((off / riga_h).floor().max(0.0) as usize).min(righe);
        let viste = ((area.3 / riga_h).ceil() as usize + 2).min(righe - prima);
        for rr in prima..prima + viste {
            let y = area.1 + rr as f32 * riga_h;
            let a0 = rr * per_riga;
            f.p.text(&d(&(a0 + 1).to_string()), area.0, y, num_w - 14.0, riga_h, 14.0, Weight::Mono, pal.muted, Align::Right);
            for i in a0..(a0 + per_riga).min(n) {
                let k = i - a0;
                let x = area.0 + num_w + (k / 10) as f32 * blocco + (k % 10) as f32 * cw;
                let fuori = i < ta || i >= tb;
                let q = s.qualita.get(i).copied().unwrap_or(60);
                if fuori {
                    f.p.fill(x, y + 3.0, cw, riga_h - 6.0, GRIGIO);
                } else if s.ha_qualita && q < 20 {
                    f.p.fill(x, y + 3.0, cw, riga_h - 6.0, mix(Q_BASSA, WHITE, 0.45));
                }
                let b = s.basi[i];
                let col = if fuori { mix(rgb(grafico::colore_base(b)), WHITE, 0.5) } else { rgb(grafico::colore_base(b)) };
                f.p.text(&d(&(b as char).to_string()), x, y, cw, riga_h, 16.0, Weight::Mono, col, Align::Center);
            }
        }
        righe as f32 * riga_h + 10.0
    });
}

/// La qualità di tutta la corsa, base per base, con le linee di Q20 e Q30.
fn qualita(f: &mut Frame, c: &Corsa, r: R) {
    let pal = f.pal;
    let s = &c.s;
    let n = s.len();
    if !s.ha_qualita {
        f.text_c("Il file non ha i valori di qualità delle basi.", r, 17.0, SEMI, pal.muted);
        return;
    }
    let (ta, tb) = c.taglio;
    let q20 = s.qualita.iter().filter(|&&q| q >= 20).count();
    let q30 = s.qualita.iter().filter(|&&q| q >= 30).count();
    let pc = |k: usize| format!("{}%", num(100.0 * k as f64 / n.max(1) as f64, 1));
    let mut pezzi = vec![format!("{} {}", n, tradotto("basi")), format!("{} {}", tradotto("Q media"), num(s.qualita_media(0, n), 1)), format!("≥Q20 {}", pc(q20)), format!("≥Q30 {}", pc(q30))];
    if (ta, tb) != (0, n) && tb > ta {
        pezzi.push(format!("{} {}–{}", tradotto("tratto buono"), ta + 1, tb));
    }
    f.text(&d(&pezzi.join(" · ")), r.0, r.1, r.2, 26.0, 14.5, SEMI, pal.text);
    let pr = (r.0 + 44.0, r.1 + 44.0, r.2 - 52.0, r.3 - 44.0 - 30.0);
    if pr.2 < 40.0 || pr.3 < 40.0 {
        return;
    }
    let qmax = 60.0f32;
    let yq = |q: f32| pr.1 + pr.3 - q.min(qmax) / qmax * pr.3;
    let xn = |i: usize| pr.0 + i as f32 / n as f32 * pr.2;
    f.p.fill(pr.0, pr.1, pr.2, pr.3, (250, 249, 252));
    if ta > 0 {
        f.p.fill(pr.0, pr.1, xn(ta) - pr.0, pr.3, GRIGIO);
    }
    if tb < n {
        f.p.fill(xn(tb), pr.1, pr.0 + pr.2 - xn(tb), pr.3, GRIGIO);
    }
    let colonne = (pr.2 as usize).max(1).min(n);
    for k in 0..colonne {
        let (ia, ib) = (k * n / colonne, ((k + 1) * n / colonne).max(k * n / colonne + 1).min(n));
        let fetta = &s.qualita[ia.min(s.qualita.len())..ib.min(s.qualita.len())];
        if fetta.is_empty() {
            continue;
        }
        let q = fetta.iter().map(|&x| x as f32).sum::<f32>() / fetta.len() as f32;
        let x = pr.0 + k as f32 * pr.2 / colonne as f32;
        let w = (pr.2 / colonne as f32 - if colonne < n / 2 { 0.0 } else { 0.6 }).max(0.8);
        f.p.fill(x, yq(q), w, pr.1 + pr.3 - yq(q), if q >= 20.0 { Q_BUONA } else { Q_BASSA });
    }
    // Le soglie sopra le barre: tratteggio scuro su una riga chiara, così si vede anche sopra il blu.
    for (q, col) in [(20.0f32, (0x1E, 0x22, 0x5C)), (30.0, (0x1F, 0x5A, 0x2E))] {
        let y = yq(q);
        f.p.fill_a(pr.0, y - 1.5, pr.2, 3.0, WHITE, 0.7);
        let mut x = pr.0;
        while x < pr.0 + pr.2 {
            f.p.fill(x, y - 0.75, 6.0f32.min(pr.0 + pr.2 - x), 1.5, col);
            x += 10.0;
        }
        f.p.rrect(pr.0 + pr.2 - 44.0, y - 21.0, 40.0, 18.0, 5.0, Some(WHITE), None);
        f.p.text(&d(&format!("Q{}", q as u32)), pr.0 + pr.2 - 44.0, y - 21.0, 40.0, 18.0, 12.5, BOLD, col, Align::Center);
    }
    for q in [0u32, 20, 40, 60] {
        let y = yq(q as f32);
        f.p.text(&d(&q.to_string()), pr.0 - 40.0, y - 9.0, 32.0, 18.0, 13.0, SANS, pal.muted, Align::Right);
    }
    f.p.line(pr.0, pr.1 + pr.3, pr.0 + pr.2, pr.1 + pr.3, pal.muted, 1.0);
    let passo = if n > 1200 { 200 } else if n > 500 { 100 } else { 50 };
    let mut i = passo;
    while i <= n {
        let x = xn(i);
        f.p.fill(x, pr.1 + pr.3, 1.0, 5.0, pal.muted);
        f.text_c(&d(&i.to_string()), (x - 30.0, pr.1 + pr.3 + 6.0, 60.0, 20.0), 13.0, SANS, pal.muted);
        i += passo;
    }
}

// ───────────────────────── il pannello ─────────────────────────

/// Che corsa è, per la testa del pannello: il formato e lo strumento; sotto campione, basi, qualità.
pub(super) fn riconosciuto_testo(s: &Sanger) -> (String, String) {
    let titolo = d(&[s.formato.clone(), s.strumento.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "));
    let mut pezzi: Vec<String> = Vec::new();
    if !s.campione.is_empty() {
        pezzi.push(format!("{} {}", tradotto("campione"), s.campione));
    }
    pezzi.push(format!("{} {}", s.len(), tradotto("basi")));
    if s.ha_qualita {
        pezzi.push(format!("{} {}", tradotto("qualità media"), num(s.qualita_media(0, s.len()), 1)));
    } else {
        pezzi.push(tradotto("senza qualità"));
    }
    if !s.data.is_empty() {
        pezzi.push(s.data.clone());
    }
    if !s.basecaller.is_empty() {
        pezzi.push(s.basecaller.clone());
    }
    (titolo, d(&pezzi.join(" · ")))
}

/// Il corpo del pannello di destra con una corsa: il file, le note, cosa esce, come, dove si salva.
pub fn side_body(f: &mut Frame, app: &App, i: usize, s: &Arc<Sanger>, body: R, x: f32, w: f32) {
    let sc = &app.seq.scelte;
    let deep = super::labs::colors(app).0;
    super::scrolled(f, body, Scroll::Inspector, |f| {
        let mut cy = body.1 + 16.0;
        let nota = esito(f, app, i, x, cy, w);
        if nota > 0.0 {
            cy += nota + 6.0;
        }
        let n = [sc.fasta, sc.fastq, sc.pdf, sc.testo, sc.excel].iter().filter(|b| **b).count();
        cy += sezione(f, 1, "Trasforma in", &scelti(n), x, cy, w, deep);
        let fq = if s.ha_qualita { "con la qualità di ogni base (Phred+33)" } else { "il file non ha la qualità: non si può fare" };
        let righe: [(&str, &str, &str, bool, EsceSeq); 5] = [
            ("FASTA", "FASTA", "la sequenza, 60 basi per riga", sc.fasta, EsceSeq::Fasta),
            ("FASTQ", "FASTQ", fq, sc.fastq, EsceSeq::Fastq),
            ("PDF", "Cromatogramma", "le tracce con basi e qualità, su A4", sc.pdf, EsceSeq::Pdf),
            ("TXT", "Testo", "a blocchi di 10 con i numeri", sc.testo, EsceSeq::Testo),
            ("XLSX", "Excel", "una riga per base, con qualità e picco", sc.excel, EsceSeq::Excel),
        ];
        for (sg, label, hint, on, e) in righe {
            let c = match sg {
                "FASTA" => (0x4F, 0x7D, 0x00),
                "FASTQ" => (0x2E, 0x7D, 0x6B),
                _ => sigla(&sg.to_ascii_lowercase()).map(|p| p.1).unwrap_or(deep),
            };
            cy += uscita(f, x, cy, w, Segno::Sigla(sg, c), label, hint, on, true, a(SeqAct::Esce(e)), deep);
        }
        cy += 18.0;
        cy += sezione(f, 2, "Regola", &nota_regola(app), x, cy, w, deep);
        cy += gruppo(f, "Sequenza", x, cy, w, deep);
        let taglio_hint = if !s.ha_qualita {
            tradotto("il file non ha la qualità: si tiene tutto")
        } else {
            let run = if sc.inverso { s.complemento_inverso() } else { (**s).clone() };
            let (ta, tb) = run.taglio(sequenze::SOGLIA_Q20);
            if tb > ta {
                d(&format!("{} {}–{} {} {}", tradotto("si tengono le basi"), ta + 1, tb, tradotto("di"), run.len()))
            } else {
                tradotto("nessun tratto sopra Q20")
            }
        };
        cy += interruttore(f, x, cy, w, "Taglia le estremità sotto Q20", &taglio_hint, sc.taglia, a(SeqAct::Taglia), deep);
        cy += interruttore(f, x, cy, w, "Complemento inverso", "per leggere il filamento opposto", sc.inverso, a(SeqAct::Inverso), deep);
        cy - body.1 + 18.0
    });
}
