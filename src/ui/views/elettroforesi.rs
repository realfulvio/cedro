//! Cedro 4 Labs, «Converti dati e piastre» con una corsa di elettroforesi Agilent (TapeStation,
//! Bioanalyzer, Fragment Analyzer): al centro l'elettroferogramma o il gel, i picchi, i campioni e lo
//! strumento; a destra cosa esce e come. Lo stato e i comandi stanno in `ui/labdati.rs`, i grafici sono
//! gli stessi delle uscite (`elettroforesi::uscite`), così il PNG è davvero «come lo vedi».

use std::cell::RefCell;
use std::sync::{Arc, Weak};

use super::labs::{gruppo, interruttore, nota_regola, riga_scelte, scelti, sezione, uscita, Segno};
use super::strumenti::esito;
use super::*;
use crate::elettroforesi::uscite::{self, AsseX};
use crate::elettroforesi::{self as el, Asse, Campione, Corsa, Livello, Marker};
use crate::ui::core::{Field, Scroll};
use crate::ui::gfx::{Fit, Image, Rgb};
use crate::ui::labdati::{EletAct, EsceElet, VistaElet};
use crate::ui::theme::{labs_ink, labs_line, labs_muted, se, va, velo};

const WHITE: Rgb = (255, 255, 255);
const RIGA_ALT: Rgb = (248, 246, 251);
const AMBRA: Rgb = (0xC7, 0x77, 0x00);
const ROSSO: Rgb = (0xC8, 0x32, 0x3C);

fn a(x: EletAct) -> Act {
    Act::Elet(x)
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

fn colore_livello(l: Livello) -> Rgb {
    rgb(uscite::colore_qualita(l))
}

fn opz(v: Option<f64>) -> String {
    v.map(uscite::dec).unwrap_or_else(|| "–".into())
}

// ───────────────────────── i grafici ─────────────────────────

/// L'ultimo elettroferogramma e l'ultimo gel disegnati: si rifanno solo se cambia qualcosa.
#[derive(Default)]
///
/// Le chiavi usano l'indirizzo della corsa letta: ogni voce tiene un `Weak` alla corsa, che ne tiene
/// ferma la memoria; senza, una corsa aperta dopo poteva prenderne l'indirizzo e mostrare il grafico dell'altra.
struct Cache {
    traccia: Option<(String, Weak<Corsa>, Image)>,
    gel: Option<(String, Weak<Corsa>, Image)>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

/// Un SVG delle uscite come immagine, ai pixel veri dello schermo.
fn immagine(svg: &str, scala: f32) -> Option<Image> {
    let pm = crate::citometria::grafico::pixmap_da_svg(svg, scala).ok()?;
    Image::from_rgba(pm.width(), pm.height(), pm.data())
}

fn svg(w: f32, h: f32, dentro: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"Figtree, Arial, sans-serif\">\n{dentro}</svg>\n")
}

fn traccia(f: &Frame, corsa: &Arc<Corsa>, sc: &el::Scelte, quali: &[usize], w: f32, h: f32) -> Option<Image> {
    let chiave = format!("{:p}|{quali:?}|{sc:?}|{w}|{h}|{}", Arc::as_ptr(corsa), f.p.scale);
    if let Some(img) = CACHE.with(|c| c.borrow().traccia.as_ref().filter(|(k, _, _)| *k == chiave).map(|(_, _, i)| i.clone())) {
        return Some(img);
    }
    let ax = AsseX::per(corsa, sc.asse_dimensione);
    let img = immagine(&svg(w, h, &uscite::traccia_svg(corsa, sc, quali, w as f64, h as f64, true, &ax)), f.p.scale)?;
    CACHE.with(|c| c.borrow_mut().traccia = Some((chiave, Arc::downgrade(corsa), img.clone())));
    Some(img)
}

fn gel(f: &Frame, corsa: &Arc<Corsa>, sc: &el::Scelte, corsie: &[usize], scelto: usize, w: f32, h: f32) -> Option<Image> {
    let chiave = format!("{:p}|{scelto}|{sc:?}|{w}|{h}|{}", Arc::as_ptr(corsa), f.p.scale);
    if let Some(img) = CACHE.with(|c| c.borrow().gel.as_ref().filter(|(k, _, _)| *k == chiave).map(|(_, _, i)| i.clone())) {
        return Some(img);
    }
    let img = immagine(&svg(w, h, &uscite::gel_svg(corsa, sc, corsie, Some(scelto), w as f64, h as f64, false)), f.p.scale)?;
    CACHE.with(|c| c.borrow_mut().gel = Some((chiave, Arc::downgrade(corsa), img.clone())));
    Some(img)
}

// ───────────────────────── il centro ─────────────────────────

pub fn stage(f: &mut Frame, app: &App, i: usize, corsa: &Arc<Corsa>, area: R) {
    let vista = app.elet.vista;
    let bar_h = 40.0;
    let labels: Vec<String> = VistaElet::TUTTE.iter().map(|v| v.nome().to_string()).collect();
    let widths: Vec<f32> = labels.iter().map(|t| f.measure(t, 15.0, SEMI) + 32.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 8.0;
    f.p.rrect_a(area.0, area.1, total, bar_h, 20.0, velo(), va(0.08));
    let mut bx = area.0 + 4.0;
    for (k, v) in VistaElet::TUTTE.iter().enumerate() {
        let r = (bx, area.1 + 4.0, widths[k], bar_h - 8.0);
        let act = a(EletAct::Vista(*v));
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
    // Lo strumento e il kit, a destra.
    let chip = d(&corsa.titolo());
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
    if corsa.veri().next().is_none() {
        f.text_c("Il file non ha campioni.", carta, 17.0, SEMI, f.pal.muted);
        return;
    }
    let scelto = app.elet_campione(i, corsa);
    let sc = app.elet_scelte();
    match vista {
        VistaElet::Elettroferogramma | VistaElet::Gel => {
            let righe_h = corsie_h(f, corsa, carta.2, vista == VistaElet::Elettroferogramma);
            let g = (carta.0, carta.1, carta.2, (carta.3 - righe_h - 12.0).max(80.0));
            if vista == VistaElet::Elettroferogramma {
                if !corsa.ha_traccia() {
                    f.text_c("Il file ha solo le tabelle dei picchi: la traccia è in un altro file (per TapeStation il CSV «_Electropherogram» accanto all'XML).", g, 16.0, SEMI, f.pal.muted);
                } else {
                    let quali: Vec<usize> = if app.elet_sovrapposti() { corsa.veri().map(|(k, _)| k).collect() } else { vec![scelto] };
                    if let Some(img) = traccia(f, corsa, &sc, &quali, g.2, g.3) {
                        f.p.image(&img, g.0, g.1, g.2, g.3, 6.0, Fit::Contain);
                    }
                }
            } else {
                gel_vista(f, corsa, &sc, scelto, g);
            }
            corsie_bottoni(f, app, corsa, scelto, (carta.0, g.1 + g.3 + 12.0, carta.2, righe_h), vista == VistaElet::Elettroferogramma);
        }
        VistaElet::Picchi => picchi(f, corsa, &sc, scelto, carta),
        VistaElet::Campioni => campioni(f, corsa, &sc, scelto, carta),
        VistaElet::Strumento => strumento(f, corsa, carta),
    }
}

/// Il gel, con le corsie che si premono per guardare quel campione.
fn gel_vista(f: &mut Frame, corsa: &Arc<Corsa>, sc: &el::Scelte, scelto: usize, g: R) {
    if !corsa.ha_traccia() {
        f.text_c("Senza la traccia del segnale il gel non si può disegnare.", g, 16.0, SEMI, f.pal.muted);
        return;
    }
    let corsie = uscite::corsie(corsa);
    if let Some(img) = gel(f, corsa, sc, &corsie, scelto, g.2, g.3) {
        f.p.image(&img, g.0, g.1, g.2, g.3, 8.0, Fit::Contain);
    }
    // Le corsie come nel disegno: dopo 52 punti per le dimensioni, larghe uguali.
    let x0 = 52.0;
    let lw = (g.2 - x0 - 8.0) / corsie.len().max(1) as f32;
    for (k, &c) in corsie.iter().enumerate() {
        if corsa.campioni.get(c).is_none_or(|c| c.ladder) {
            continue;
        }
        let r = (g.0 + x0 + k as f32 * lw, g.1, lw, g.3);
        let act = a(EletAct::Campione(c));
        if c != scelto && f.hovered(&act) {
            f.p.rrect_a(r.0 + lw * 0.06, r.1 + 30.0, lw * 0.88, r.3 - 58.0, 2.0, (0xF2, 0xB6, 0x31), 0.18);
        }
        f.hit(r, act);
    }
}

/// Le misure di un pulsante di corsia.
fn bottone_w(f: &Frame, c: &Campione) -> f32 {
    (f.measure(&c.pozzetto, 13.5, SEMI) + 22.0).max(40.0)
}

/// Quanto spazio prendono i pulsanti delle corsie (al massimo tre righe; se no frecce e nome).
fn corsie_h(f: &Frame, corsa: &Corsa, w: f32, sovrapponi: bool) -> f32 {
    match righe_corsie(f, corsa, w, sovrapponi) {
        Some(n) => n as f32 * 38.0,
        None => 38.0,
    }
}

fn righe_corsie(f: &Frame, corsa: &Corsa, w: f32, sovrapponi: bool) -> Option<usize> {
    let extra = if sovrapponi { f.measure("Sovrapponi tutti", 13.5, SEMI) + 36.0 } else { f.measure("clic su una corsia per vederla", 13.5, SANS) + 20.0 };
    let mut righe = 1;
    let mut x = 0.0;
    for (_, c) in corsa.veri() {
        let bw = bottone_w(f, c) + 6.0;
        if x + bw > w {
            righe += 1;
            x = 0.0;
        }
        x += bw;
    }
    if x + extra > w {
        righe += 1;
    }
    (righe <= 3).then_some(righe)
}

/// I pulsanti dei campioni sotto il grafico (con il colore della qualità sotto) e «Sovrapponi tutti».
fn corsie_bottoni(f: &mut Frame, app: &App, corsa: &Corsa, scelto: usize, r: R, traccia: bool) {
    let pal = f.pal;
    let (deep, _) = super::labs::colors(app);
    let sovr = traccia && app.elet_sovrapposti();
    let sc = app.elet_scelte();
    let qualita = |c: &Campione| c.indice(corsa.indice.as_deref()).map(|q| colore_livello(el::livello(q, sc.soglie)));
    let veri: Vec<(usize, &Campione)> = corsa.veri().collect();
    let mut x = r.0;
    let mut y = r.1;
    if righe_corsie(f, corsa, r.2, traccia).is_some() {
        for (k, c) in &veri {
            let bw = bottone_w(f, c);
            if x + bw > r.0 + r.2 {
                x = r.0;
                y += 38.0;
            }
            bottone(f, (x, y, bw, 32.0), &c.pozzetto, *k == scelto && !sovr, qualita(c), a(EletAct::Campione(*k)), deep);
            x += bw + 6.0;
        }
    } else {
        // Troppi campioni per i pulsanti: le frecce e il campione che si guarda.
        let pos = veri.iter().position(|(k, _)| *k == scelto).unwrap_or(0);
        for (dir, icon, bx) in [(-1i32, ic::ARROW_LEFT, r.0), (1, ic::ARROW_RIGHT, r.0 + 44.0)] {
            let to = (pos as i32 + dir).clamp(0, veri.len() as i32 - 1) as usize;
            let b = (bx, y, 38.0, 32.0);
            let act = a(EletAct::Campione(veri[to].0));
            if to != pos {
                if f.hovered(&act) {
                    f.p.rrect(b.0, b.1, b.2, b.3, 10.0, Some(pal.alt), None);
                }
                f.icon(icon, b.0 + 7.0, b.1 + 4.0, 24.0, pal.text);
                f.focus_ring(b, 10.0, &act);
                f.hit(b, act);
            } else {
                f.icon(icon, b.0 + 7.0, b.1 + 4.0, 24.0, mix(pal.text, WHITE, 0.7));
            }
        }
        let c = veri[pos].1;
        let t = d(&format!("{} · {}/{}", c.etichetta(), pos + 1, veri.len()));
        f.text(&t, r.0 + 92.0, y, r.2 * 0.6, 32.0, 15.0, SEMI, pal.text);
        x = r.0 + 92.0 + f.measure(&t, 15.0, SEMI) + 16.0;
    }
    // In fondo alla riga: «Sovrapponi tutti» o il suggerimento del gel.
    if traccia {
        let t = tradotto("Sovrapponi tutti");
        let bw = f.measure(&t, 13.5, SEMI) + 30.0;
        if x + bw > r.0 + r.2 {
            x = r.0;
            y += 38.0;
        }
        bottone(f, (x, y, bw, 32.0), &t, sovr, None, a(EletAct::Sovrapponi), deep);
    } else {
        let t = tradotto("clic su una corsia per vederla");
        let tw = f.measure(&t, 13.5, SANS) + 8.0;
        if x + tw > r.0 + r.2 {
            x = r.0;
            y += 38.0;
        }
        f.p.text(&t, x + 6.0, y, tw, 32.0, 13.5, SANS, pal.muted, Align::Left);
    }
}

#[allow(clippy::too_many_arguments)]
fn bottone(f: &mut Frame, b: R, testo: &str, on: bool, sotto: Option<Rgb>, act: Act, deep: Rgb) {
    let pal = f.pal;
    if on {
        f.p.rrect(b.0, b.1, b.2, b.3, 9.0, Some(deep), None);
    } else {
        f.p.rrect(b.0, b.1, b.2, b.3, 9.0, Some(if f.hovered(&act) { pal.alt } else { RIGA_ALT }), Some((pal.border, 1.0)));
    }
    if let Some(c) = sotto {
        f.p.rrect(b.0 + 5.0, b.1 + b.3 - 5.0, b.2 - 10.0, 3.0, 1.5, Some(c), None);
    }
    f.text_c(&d(testo), (b.0, b.1, b.2, b.3 - 2.0), 13.5, SEMI, if on { WHITE } else { pal.text });
    f.focus_ring(b, 9.0, &act);
    f.hit(b, act);
}

/// Una tabella semplice: titoli, righe, colonne a destra per i numeri. Restituisce l'altezza.
#[allow(clippy::too_many_arguments)]
fn tabella(f: &mut Frame, x: f32, y: f32, w: f32, titoli: &[(String, bool)], larghe: &[f32], righe: &[(Vec<(String, Option<Rgb>)>, bool, Option<Act>)]) -> f32 {
    let pal = f.pal;
    let riga_h = 30.0;
    let somma: f32 = larghe.iter().sum();
    let cols: Vec<f32> = larghe.iter().map(|l| l / somma * w).collect();
    let mut cy = y;
    let mut cx = x;
    for (k, (t, destra)) in titoli.iter().enumerate() {
        let al = if *destra { Align::Right } else { Align::Left };
        f.p.text(t, cx + 8.0, cy, cols[k] - 16.0, 26.0, 13.5, SEMI, pal.muted, al);
        cx += cols[k];
    }
    cy += 28.0;
    f.hline(x, cy, w);
    for (n, (celle, evidenza, act)) in righe.iter().enumerate() {
        if *evidenza {
            f.p.fill(x, cy + 1.0, w, riga_h, mix(pal.primary, WHITE, 0.9));
        } else if n % 2 == 1 {
            f.p.fill(x, cy + 1.0, w, riga_h, RIGA_ALT);
        }
        let mut cx = x;
        for (k, (t, col)) in celle.iter().enumerate() {
            let destra = titoli.get(k).is_some_and(|t| t.1);
            let al = if destra { Align::Right } else { Align::Left };
            let peso = if k == 0 || col.is_some() { SEMI } else { SANS };
            f.p.text(t, cx + 8.0, cy + 1.0, cols[k] - 16.0, riga_h, 14.0, peso, col.unwrap_or(pal.text), al);
            cx += cols[k];
        }
        if let Some(act) = act {
            f.hit((x, cy + 1.0, w, riga_h), act.clone());
        }
        cy += riga_h;
    }
    f.hline(x, cy + 1.0, w);
    cy - y + 4.0
}

/// I picchi del campione che si guarda, come li ha trovati il software Agilent.
fn picchi(f: &mut Frame, corsa: &Corsa, sc: &el::Scelte, scelto: usize, r: R) {
    let pal = f.pal;
    let Some(c) = corsa.campioni.get(scelto) else { return };
    let titolo = d(&c.etichetta());
    let tw = f.measure(&titolo, 16.5, BOLD) + 14.0;
    f.text(&titolo, r.0, r.1, tw, 26.0, 16.5, BOLD, pal.text);
    f.text("i picchi trovati dal software Agilent, come sono nel file", r.0 + tw, r.1, r.2 - tw, 26.0, 14.0, SANS, pal.muted);
    let righe_h = corsie_h(f, corsa, r.2, false);
    let area = (r.0, r.1 + 36.0, r.2, r.3 - 36.0 - righe_h - 10.0);
    let titoli = vec![
        (d(&format!("{} [{}]", tradotto("Dimensione"), corsa.u_dim)), true),
        (d(&format!("{} [{}]", tradotto("Da – a"), corsa.u_dim)), true),
        (d(&format!("{} [{}]", tradotto("Conc."), corsa.u_conc)), true),
        (d(&format!("{} [{}]", tradotto("Molarità"), corsa.u_mol)), true),
        (tradotto("% del totale"), true),
        (tradotto("Nota"), false),
    ];
    let mut righe: Vec<(Vec<(String, Option<Rgb>)>, bool, Option<Act>)> = Vec::new();
    for p in &c.picchi {
        if p.marker != Marker::No && !sc.marker {
            continue;
        }
        let dimero = !c.ladder && corsa.acido == el::Acido::Dna && p.marker == Marker::No && p.dimensione.is_some_and(|x| (120.0..=150.0).contains(&x)) && p.percento.unwrap_or(0.0) > 5.0;
        let (nota, col) = match p.marker {
            Marker::Inferiore => (tradotto("marker inferiore"), Some(pal.muted)),
            Marker::Superiore => (tradotto("marker superiore"), Some(pal.muted)),
            Marker::No if dimero && sc.dimero => (tradotto("dimero degli adattatori"), Some(AMBRA)),
            Marker::No => (d(&p.nota), None),
        };
        let da_a = match (p.da, p.a) {
            (Some(x), Some(y)) => d(&format!("{}–{}", uscite::intero(x), uscite::intero(y))),
            _ => "–".into(),
        };
        righe.push((
            vec![(d(&p.dimensione.map(uscite::intero).unwrap_or_else(|| "–".into())), None), (da_a, None), (d(&opz(p.conc)), None), (d(&opz(p.molarita)), None), (d(&opz(p.percento)), None), (nota, col)],
            false,
            None,
        ));
    }
    let larghe = [1.0, 1.3, 1.0, 1.0, 0.9, 1.8];
    super::scrolled(f, area, Scroll::LabDati, |f| {
        if righe.is_empty() {
            f.text("Il software non ha trovato picchi in questo campione.", area.0, area.1 + 8.0, area.2, 26.0, 15.0, SEMI, f.pal.muted);
            return 40.0;
        }
        tabella(f, area.0, area.1, area.2, &titoli, &larghe, &righe) + 10.0
    });
}

/// Tutti i campioni: concentrazione, indice di qualità, regione, avvisi. Una riga si preme per guardarla.
fn campioni(f: &mut Frame, corsa: &Corsa, sc: &el::Scelte, scelto: usize, r: R) {
    let indice = corsa.indice.clone();
    let mut titoli = vec![(tradotto("Pozzetto"), false), (tradotto("Campione"), false), (d(&format!("{} [{}]", tradotto("Conc."), corsa.u_conc)), true)];
    let mut larghe = vec![0.8f32, 1.6, 1.0];
    if let Some(q) = &indice {
        titoli.push((d(q), true));
        larghe.push(0.7);
    }
    let regione = corsa.veri().any(|(_, c)| uscite::regione_di(c, corsa, sc).is_some());
    if regione {
        titoli.push((d(&format!("{} [{}]", tradotto("Regione"), corsa.u_mol)), true));
        titoli.push((d(&format!("{} [{}]", tradotto("Media"), corsa.u_dim)), true));
        larghe.extend([1.2, 0.9]);
    }
    titoli.push((tradotto("Avviso"), false));
    larghe.push(1.9);
    let mut righe: Vec<(Vec<(String, Option<Rgb>)>, bool, Option<Act>)> = Vec::new();
    for (k, c) in corsa.veri() {
        let mut celle = vec![(d(&c.pozzetto), None), (d(&c.nome), None), (d(&opz(c.conc)), None)];
        let q = c.indice(indice.as_deref());
        if indice.is_some() {
            celle.push((d(&q.map(uscite::indice_fmt).unwrap_or_else(|| "–".into())), q.map(|q| colore_livello(el::livello(q, sc.soglie)))));
        }
        if regione {
            let g = uscite::regione_di(c, corsa, sc);
            celle.push((d(&opz(g.as_ref().and_then(|g| g.molarita))), None));
            celle.push((d(&g.as_ref().and_then(|g| g.media).map(uscite::intero).unwrap_or_else(|| "–".into())), None));
        }
        let av = el::avvisi(c, corsa, sc);
        let rosso = q.is_some_and(|q| el::livello(q, sc.soglie) == Livello::Scarso);
        celle.push((d(&av.join(" · ")), (!av.is_empty()).then_some(if rosso { ROSSO } else { AMBRA })));
        righe.push((celle, k == scelto, Some(a(EletAct::Campione(k)))));
    }
    super::scrolled(f, r, Scroll::LabDati, |f| tabella(f, r.0, r.1, r.2, &titoli, &larghe, &righe) + 10.0);
}

/// Lo strumento, il kit, il software, i file letti insieme: le righe del foglio «Strumento».
fn strumento(f: &mut Frame, corsa: &Corsa, body: R) {
    let pal = f.pal;
    let kw = 230.0f32.min(body.2 * 0.4);
    let vw = body.2 - kw - 24.0;
    let mut righe: Vec<(String, String)> = corsa.info.clone();
    for n in &corsa.note {
        righe.push(("Nota".into(), n.clone()));
    }
    super::scrolled(f, body, Scroll::LabDati, |f| {
        let mut y = body.1 + 4.0;
        for (k, v) in &righe {
            let v = d(v);
            let h = f.para(&v, body.0 + kw + 8.0, y + 2.0, vw, 15.0, SANS, pal.text, 1.35, 6).max(24.0);
            f.p.text(&tradotto(k), body.0 + 8.0, y, kw - 8.0, 24.0, 14.5, SEMI, pal.muted, Align::Left);
            y += h + 10.0;
            f.p.fill_a(body.0, y - 5.0, body.2 - 12.0, 1.0, pal.border, 0.7);
        }
        y - body.1 + 8.0
    });
}

// ───────────────────────── il pannello ─────────────────────────

/// Che corsa è, per la testa del pannello: strumento e kit; sotto i file letti, i campioni, l'indice.
pub(super) fn riconosciuto_testo(corsa: &Corsa) -> (String, String) {
    let mut pezzi: Vec<String> = Vec::new();
    let nf = corsa.file.len();
    pezzi.push(match corsa.strumento {
        el::Strumento::TapeStation if nf > 1 => tradotto("XML + CSV del segnale, letti insieme"),
        el::Strumento::TapeStation => tradotto("XML senza il CSV del segnale"),
        el::Strumento::Bioanalyzer => tradotto("export XML di 2100 Expert"),
        el::Strumento::FragmentAnalyzer => d(&format!("{nf} {}", crate::i18n::tr_string(if nf == 1 { "CSV di ProSize" } else { "CSV di ProSize letti insieme" }))),
    });
    let n = corsa.veri().count();
    let ladder = corsa.campioni.iter().any(|c| c.ladder);
    pezzi.push(d(&format!("{n} {}{}", crate::i18n::tr_string(if n == 1 { "campione" } else { "campioni" }), if ladder { format!(" {}", crate::i18n::tr_string("e ladder")) } else { String::new() })));
    if let Some(q) = &corsa.indice {
        pezzi.push(d(q));
    }
    (d(&corsa.titolo()), d(&pezzi.join(" · ")))
}

/// Il corpo del pannello di destra con una corsa: le note, cosa esce, come.
pub fn side_body(f: &mut Frame, app: &App, i: usize, corsa: &Arc<Corsa>, body: R, x: f32, w: f32) {
    let sc = &app.elet.scelte;
    let deep = super::labs::colors(app).0;
    super::scrolled(f, body, Scroll::Inspector, |f| {
        let pal = f.pal;
        let mut cy = body.1 + 16.0;
        let nota = esito(f, app, i, x, cy, w);
        if nota > 0.0 {
            cy += nota + 6.0;
        }
        let n = [sc.excel, sc.pdf, sc.png, sc.csv, sc.asm].iter().filter(|b| **b).count();
        cy += sezione(f, 1, "Trasforma in", &scelti(n), x, cy, w, deep);
        let png_hint = if app.elet.vista == VistaElet::Gel { "il gel, come lo vedi" } else { "l'elettroferogramma, come lo vedi" };
        let righe: [(&str, Rgb, &str, &str, bool, EsceElet); 5] = [
            ("XLSX", (0x1D, 0x7A, 0x45), "Excel", "Campioni, Picchi, Regioni, Tracce, Strumento", sc.excel, EsceElet::Excel),
            ("PDF", (0xC8, 0x32, 0x3C), "Rapporto", "una pagina per campione: traccia, picchi, qualità", sc.pdf, EsceElet::Pdf),
            ("PNG", (0x00, 0x72, 0xB2), "Grafico", png_hint, sc.png, EsceElet::Png),
            ("CSV", (0x5F, 0x6B, 0x7A), "CSV lungo", "un punto della traccia per riga", sc.csv, EsceElet::Csv),
            ("ASM", (0x79, 0x3F, 0xCB), "Allotrope", ".asm.json, per LIMS e archivi", sc.asm, EsceElet::Asm),
        ];
        for (sg, col, label, hint, on, e) in righe {
            cy += uscita(f, x, cy, w, Segno::Sigla(sg, col), label, hint, on, true, a(EletAct::Esce(e)), deep);
        }
        cy += 18.0;
        cy += sezione(f, 2, "Regola", &nota_regola(app), x, cy, w, deep);
        cy += gruppo(f, "Grafici", x, cy, w, deep);
        let tempo = if corsa.asse == Asse::Distanza { "Distanza sul gel" } else { "Tempo di migrazione" };
        let ladder = !corsa.ladder.is_empty();
        cy += riga_scelte(f, x, cy, w, "Asse orizzontale", &[("Dimensione", sc.asse_dimensione && ladder, a(EletAct::AsseDimensione(true))), (tempo, !sc.asse_dimensione || !ladder, a(EletAct::AsseDimensione(false)))]);
        cy += riga_scelte(f, x, cy, w, "Campioni nel PDF", &[("Uno per pagina", !sc.sovrapposti, a(EletAct::PdfSovrapposti(false))), ("Sovrapposti", sc.sovrapposti, a(EletAct::PdfSovrapposti(true)))]);
        cy += interruttore(f, x, cy, w, "Mostra i marker", "marker inferiore e superiore del kit", sc.marker, a(EletAct::Marker), deep);
        cy += interruttore(f, x, cy, w, "Gel accanto alla traccia", "la corsia del campione e il ladder", sc.gel_accanto, a(EletAct::GelAccanto), deep);
        cy += 6.0;
        cy += gruppo(f, "Regione", x, cy, w, deep);
        let lw = (w * 0.4).round();
        f.text("Da – a", x, cy, lw - 8.0, 40.0, 15.0, SEMI, pal.text);
        f.field((x + lw, cy, w - lw, 40.0), Field::Elet(0), &app.elet.testo_regione, &format!("200–700 {}", corsa.u_dim), 14.5, false);
        cy += 46.0;
        let h = f.para(&tradotto("per esempio 200–700 bp: concentrazione e molarità della regione, calcolate da Cedro sulla traccia"), x, cy, w, 13.5, SANS, pal.muted, 1.35, 3);
        cy += h + 14.0;
        if !app.elet.testo_regione.trim().is_empty() && crate::ui::labdati::leggi_regione(&app.elet.testo_regione).is_none() {
            let h = f.para(&tradotto("Scrivi due dimensioni, per esempio 200–700: così la regione non si usa."), x, cy - 6.0, w, 13.5, SEMI, AMBRA, 1.35, 3);
            cy += h + 8.0;
        }
        cy += gruppo(f, "Qualità", x, cy, w, deep);
        if let Some(q) = &corsa.indice {
            f.text(&d(&format!("{} {q}", crate::i18n::tr_string("Soglie"))), x, cy, lw - 8.0, 40.0, 15.0, SEMI, pal.text);
            let fw = (w - lw - 8.0) / 2.0;
            f.p.disc_a(x + lw + 8.0, cy + 20.0, 5.0, colore_livello(Livello::Buono), 1.0);
            f.field((x + lw + 18.0, cy, fw - 18.0, 40.0), Field::Elet(1), &app.elet.testo_verde, "7", 14.5, false);
            f.p.disc_a(x + lw + fw + 16.0, cy + 20.0, 5.0, colore_livello(Livello::Dubbio), 1.0);
            f.field((x + lw + fw + 26.0, cy, fw - 18.0, 40.0), Field::Elet(2), &app.elet.testo_giallo, "5", 14.5, false);
            cy += 46.0;
            let s = app.elet_scelte().soglie;
            let h = f.para(&d(&format!("{} {}, {} {}", crate::i18n::tr_string("verde da"), uscite::dec(s.0), crate::i18n::tr_string("giallo da"), uscite::dec(s.1))), x, cy, w, 13.5, SANS, pal.muted, 1.35, 2);
            cy += h + 14.0;
            cy += interruttore(f, x, cy, w, "Segna i campioni sotto soglia", "in rosso nel rapporto e in Excel", sc.segna_sotto, a(EletAct::SegnaSotto), deep);
        } else {
            cy += interruttore(f, x, cy, w, "Avvisa se c'è il dimero degli adattatori", "picco tra 120 e 150 bp sopra il 5 %", sc.dimero, a(EletAct::Dimero), deep);
        }
        if sc.asm {
            cy += 6.0;
            cy += gruppo(f, "Allotrope", x, cy, w, deep);
            cy += interruttore(f, x, cy, w, "Controlla il file prima di salvarlo", "contro lo schema Allotrope", sc.controlla, a(EletAct::Controlla), deep);
        }
        cy - body.1 + 18.0
    });
}
