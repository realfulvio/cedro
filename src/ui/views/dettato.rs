//! Cedro 4 Labs, «Trascrivi e riassumi», scheda «Detta dal vivo»: al centro, sul fondo scuro, i comandi del
//! registratore (Registra, Pausa, Fine, l'orologio, il volume e l'onda) e il foglio che si scrive mentre si parla;
//! a destra il pannello di sempre, con i tre blocchi e il piede fermo.

use std::time::Instant;

use super::labs::{gruppo, interruttore, riga_scelte, sezione, uscita, Segno};
use super::*;
use crate::dettato::{self, Stato, FORMATI_AUDIO, LINGUE, MODELLI, RIPASSATE, TERMINI};
use crate::ui::core::Scroll;
use crate::ui::dett::{Fase, ACCESE};
use crate::ui::gfx::Rgb;
use crate::ui::model::Lab;
use crate::ui::theme::{cima, lab_colors, labs_ink, labs_muted, labs_stage, pulito, se, va, velo};

const WHITE: Rgb = (255, 255, 255);
const ICON_PAUSA: &str = "M9 5v14M15 5v14";
const ICON_FINE: &str = "M8 6h8a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-8a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2z";
const ICON_SALVA: &str = "M5 3h11l3 3v15H5z M8 3v6h8V3 M8 21v-7h8v7";
/// I colori del foglio (fuori dal tema: è un foglio di Word).
const INCHIOSTRO: Rgb = (0x1D, 0x16, 0x26);
const GRIGIO: Rgb = (0x9B, 0x91, 0xA8);
const VIOLA: Rgb = (0x7B, 0x4F, 0xC9);
const LILLA: Rgb = (0xA9, 0x82, 0xEE);
const VERDE: Rgb = (0x2F, 0xA6, 0x6E);
const GIALLO: Rgb = (0xFF, 0xE5, 0x8A);
const ROSSO: (Rgb, Rgb) = ((0xFF, 0x6B, 0x6B), (0xC6, 0x28, 0x28));
const OCRA: (Rgb, Rgb) = ((0xFF, 0xC9, 0x4D), (0xC9, 0x8A, 0x00));
const PRUGNA: (Rgb, Rgb) = ((0x5B, 0x4D, 0x70), (0x33, 0x28, 0x4A));

fn lt(s: &str) -> String {
    crate::i18n::lit(s)
}

fn orologio(secondi: f64) -> String {
    let s = secondi.max(0.0) as u64;
    lt(&format!("{:02}:{:02}", s / 60, s % 60))
}

/// Il microfono manda solo silenzio esatto: di solito Windows non lo lascia usare.
const MUTO: &str = "Arriva solo silenzio: controlla che Windows lasci usare il microfono alle app (Impostazioni > Privacy > Microfono) o scegli un altro microfono.";

fn nome_microfono(app: &App) -> String {
    if app.dett.scelte.microfono.is_empty() {
        crate::i18n::tr_string("microfono predefinito")
    } else {
        lt(&app.dett.scelte.microfono)
    }
}

/// Le due schede di «Trascrivi e riassumi»: «Da un file audio» e «Detta dal vivo» (NUOVO).
/// `scuro`: sul fondo scuro della scheda dal vivo. Restituisce la larghezza.
pub(super) fn schede(f: &mut Frame, app: &App, x: f32, y: f32, scuro: bool) -> f32 {
    let pal = f.pal;
    let (deep, _) = lab_colors(Lab::Trascrivi);
    let voci = [("Da un file audio", false), ("Detta dal vivo", true)];
    let nuovo = "NUOVO";
    let nw = f.measure(nuovo, 10.0, BOLD) + 12.0;
    let larghe: Vec<f32> = voci.iter().map(|(l, v)| f.measure(l, 15.0, SEMI) + 34.0 + if *v { nw + 6.0 } else { 0.0 }).collect();
    let w = larghe.iter().sum::<f32>() + 6.0;
    let h = 40.0;
    let fondo = if scuro { se((0x0C, 0x08, 0x12), WHITE) } else { pal.alt };
    f.p.rrect(x, y, w, h, 11.0, Some(fondo), if scuro { Some((se((0x3A, 0x30, 0x48), labs_muted()), 1.0)) } else { None });
    let mut bx = x + 3.0;
    for ((label, vivo), bw) in voci.iter().zip(larghe) {
        let on = app.dett.vivo == *vivo;
        let act = Act::DettTab(*vivo);
        let b = (bx, y + 3.0, bw, h - 6.0);
        let t = f.hover_t(&act, !on);
        if on {
            f.p.shadow(b.0, b.1, b.2, b.3, 8.0, 4.0, 0.2, 1.0);
            f.p.rrect(b.0, b.1, b.2, b.3, 8.0, Some(if scuro { WHITE } else { pal.surface }), None);
        } else if t > 0.0 {
            f.p.rrect_a(b.0, b.1, b.2, b.3, 8.0, if scuro { WHITE } else { pal.surface }, 0.12 * t);
        }
        let c = if on {
            if scuro {
                INCHIOSTRO
            } else {
                pal.text
            }
        } else if scuro {
            labs_muted()
        } else {
            pal.muted
        };
        f.text(label, b.0 + 17.0, b.1, b.2, b.3, 15.0, SEMI, c);
        if *vivo {
            let lw = f.measure(label, 15.0, SEMI);
            let (nx, ny) = (b.0 + 17.0 + lw + 6.0, b.1 + (b.3 - 18.0) / 2.0);
            f.p.rrect(nx, ny, nw, 18.0, 6.0, Some(se((0xFF, 0xD4, 0x3B), (0xFB, 0xEC, 0xBE))), None);
            f.p.text(nuovo, nx, ny, nw, 18.0, 10.0, BOLD, se((0x3A, 0x26, 0x00), (0x80, 0x58, 0x00)), Align::Center);
        }
        f.focus_ring(b, 8.0, &act);
        f.hit(b, act);
        bx += bw;
    }
    let _ = deep;
    w
}

/// La pagina intera: il centro scuro con il registratore e il foglio, il pannello a destra.
pub(super) fn draw(f: &mut Frame, app: &App, stage: R, panel: R) {
    centro(f, app, stage);
    pannello(f, app, panel);
}

fn pulsante(f: &mut Frame, r: R, label: &str, icon: Option<&str>, colori: (Rgb, Rgb), testo: Rgb, act: Act, attivo: bool, acceso: bool) {
    let t = f.hover_t(&act, attivo);
    let a = if attivo || acceso { 1.0 } else { 0.38 };
    if attivo || acceso {
        f.p.shadow(r.0, r.1, r.2, r.3, r.3 / 2.0, 8.0 + 3.0 * t, 0.4, 3.0);
    }
    let (top, bot) = colori;
    let top = mix(top, WHITE, 0.08 * t);
    if a < 1.0 {
        f.p.rrect_a(r.0, r.1, r.2, r.3, r.3 / 2.0, mix(top, bot, 0.5), a);
    } else {
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, r.3 / 2.0, top, bot);
        f.p.rrect_line(r.0, r.1, r.2, r.3, r.3 / 2.0, WHITE, 1.0, 0.25, None);
    }
    if acceso {
        // Mentre registra il pulsante pulsa piano.
        let k = ((f.ms as f32 / 1600.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5) * 0.25;
        f.p.rrect_line(r.0 - 4.0, r.1 - 4.0, r.2 + 8.0, r.3 + 8.0, r.3 / 2.0 + 4.0, top, 4.0, k, None);
    }
    let c = if a < 1.0 { mix(testo, labs_stage(), 0.35) } else { testo };
    let lw = f.measure(label, 16.0, BOLD);
    let iw = 30.0;
    let x = r.0 + (r.2 - lw - iw) / 2.0;
    match icon {
        Some(i) => f.icon(i, x, r.1 + (r.3 - 20.0) / 2.0, 20.0, c),
        None => {
            // Il pallino della registrazione: lampeggia mentre registra.
            let on = !acceso || (f.ms / 500) % 2 == 0;
            f.p.disc_a(x + 9.0, r.1 + r.3 / 2.0, 11.0, velo(), va(0.3));
            if on {
                f.p.circle(x + 9.0, r.1 + r.3 / 2.0, 8.0, Some(WHITE), None);
            }
        }
    }
    f.text(label, x + iw, r.1, lw + 16.0, r.3, 16.0, BOLD, c);
    f.focus_ring(r, r.3 / 2.0, &act);
    if attivo {
        f.hit(r, act);
    }
}

fn centro(f: &mut Frame, app: &App, r: R) {
    let d = &app.dett;
    let (deep, bright) = lab_colors(Lab::Trascrivi);
    if pulito() {
        let (su, giu) = crate::ui::theme::perla();
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 16.0, su, giu);
    } else {
        f.p.rrect(r.0, r.1, r.2, r.3, 16.0, Some(labs_stage()), None);
        f.p.rrect_vgrad(r.0, r.1, r.2, r.3, 16.0, mix(bright, labs_stage(), 0.82), mix(bright, labs_stage(), 0.95));
    }
    let (x, w) = (r.0 + 18.0, r.2 - 36.0);
    let mut y = r.1 + 16.0;
    // In alto: le schede e il microfono.
    let sw = schede(f, app, x, y, true);
    let chip = lt(&format!("{} · 16 kHz", crate::i18n::tr_string(&format!("Microfono: {}", nome_microfono(app)))));
    let cw = (f.measure(&chip, 14.0, SEMI) + 28.0).min(w - sw - 16.0);
    if cw > 120.0 {
        f.p.rrect_line(x + w - cw, y + 4.0, cw, 32.0, 16.0, crate::ui::theme::labs_line(), 1.5, 1.0, None);
        f.p.text(&chip, x + w - cw + 14.0, y + 4.0, cw - 28.0, 32.0, 14.0, SEMI, labs_muted(), Align::Left);
    }
    y += 52.0;
    // Il registratore.
    let deck = (x, y, w, 118.0);
    f.p.rrect_a(deck.0, deck.1, deck.2, deck.3, 14.0, se((0x0C, 0x08, 0x12), WHITE), 0.72);
    f.p.rrect_line(deck.0, deck.1, deck.2, deck.3, 14.0, WHITE, 1.0, 0.14, None);
    let (bx, by) = (deck.0 + 12.0, deck.1 + 10.0);
    let registra = d.fase == Fase::Registra;
    let rl = match d.fase {
        Fase::Registra => "Registra…",
        Fase::Pausa => "Riprendi",
        Fase::Finito | Fase::Salvato => "Continua",
        _ => "Registra",
    };
    let rw = f.measure(rl, 16.0, BOLD) + 62.0;
    pulsante(f, (bx, by, rw, 48.0), rl, None, ROSSO, WHITE, Act::DettRegistra, !registra && d.fase != Fase::Finisce, registra);
    let pw = f.measure("Pausa", 16.0, BOLD) + 62.0;
    pulsante(f, (bx + rw + 10.0, by, pw, 48.0), "Pausa", Some(ICON_PAUSA), OCRA, (0x2C, 0x1E, 0x00), Act::DettPausa, registra, false);
    let fw = f.measure("Fine", 16.0, BOLD) + 62.0;
    let fine_ok = matches!(d.fase, Fase::Registra | Fase::Pausa);
    pulsante(f, (bx + rw + pw + 20.0, by, fw, 48.0), "Fine", Some(ICON_FINE), PRUGNA, WHITE, Act::DettFine, fine_ok, false);
    // L'orologio.
    let ox = bx + rw + pw + fw + 34.0;
    f.p.text(&orologio(d.secondi), ox, by - 2.0, 110.0, 32.0, 26.0, BOLD, labs_ink(), Align::Left);
    let sotto = match d.fase {
        Fase::Pronto => "pronto",
        Fase::Registra => "● registra",
        Fase::Pausa => "in pausa",
        Fase::Finisce => "finisce…",
        Fase::Finito => "finito",
        Fase::Salvato => "salvato",
    };
    f.text(sotto, ox, by + 28.0, 110.0, 18.0, 12.5, SEMI, if registra { se((0xFF, 0x8A, 0x8A), (0xC6, 0x28, 0x28)) } else { labs_muted() });
    // Il volume, a destra.
    // In pausa la barra va a zero (il microfono è chiuso, l'ultimo volume resterebbe fermo).
    let liv = d.prova.as_ref().map(|p| p.misure.livello().min(1.0)).or(d.sessione.as_ref().filter(|_| registra).map(|s| s.misure.livello())).unwrap_or(0.0);
    let muto = d.prova.as_ref().is_some_and(|p| p.misure.muto()) || (registra && d.sessione.as_ref().is_some_and(|s| s.misure.muto()));
    let vx = deck.0 + deck.2 - 12.0 - 110.0;
    if vx > ox + 100.0 {
        f.text_r("volume del microfono", (vx - 40.0, by + 4.0, 150.0, 18.0), 12.5, SANS, labs_muted());
        f.p.rrect_a(vx + 14.0, by + 26.0, 96.0, 7.0, 3.5, velo(), va(0.12));
        livello(f, vx + 14.0, by + 26.0, 96.0, 7.0, liv);
    }
    // L'onda: gli ultimi volumi, i più vecchi più spenti.
    let wy = deck.1 + 66.0;
    f.p.fill_a(deck.0 + 12.0, wy, deck.2 - 24.0, 1.0, velo(), va(0.1));
    let wr = (deck.0 + 12.0, wy + 6.0, deck.2 - 24.0, 40.0);
    let n = (wr.2 / 4.0) as usize;
    let storia: Vec<f32> = d.sessione.as_ref().and_then(|s| s.misure.onda.lock().ok().map(|o| o.iter().copied().collect())).unwrap_or_default();
    let col = if registra { se((0xFF, 0x8A, 0x8A), (0xC6, 0x28, 0x28)) } else { (0x8E, 0x7F, 0xA4) };
    let parte = storia.len().saturating_sub(n);
    for (i, v) in storia[parte..].iter().enumerate() {
        let k = n - (storia.len() - parte) + i;
        let bh = (v * wr.3 * 0.9).max(2.0);
        f.p.fill_a(wr.0 + k as f32 * 4.0, wr.1 + (wr.3 - bh) / 2.0, 2.5, bh, col, 0.35 + 0.65 * (k as f32 / n as f32));
    }
    if muto {
        // Su due righe: è lungo, e dice dove guardare.
        f.para(MUTO, wr.0 + 8.0, wr.1 + 2.0, wr.2 - 16.0, 13.0, SEMI, se((0xFF, 0xC8, 0x6A), (0x9A, 0x62, 0x00)), 1.3, 2);
    } else if d.fase == Fase::Pronto && d.sessione.is_none() {
        f.text("Il microfono è pronto. Premi «Registra» o F9.", wr.0 + 8.0, wr.1, wr.2, wr.3, 14.0, SEMI, labs_muted());
    } else if d.fase == Fase::Pausa {
        f.text_r("In pausa · F9 per riprendere", (wr.0, wr.1, wr.2 - 8.0, wr.3), 14.0, BOLD, OCRA.0);
    } else if registra && d.gpu.is_none() && !d.stato.is_empty() {
        // Il motore si sta accendendo (la prima volta scarica il modello): la registrazione va già.
        f.text(&lt(&d.stato), wr.0 + 8.0, wr.1, wr.2, wr.3, 13.5, SEMI, labs_muted());
    }
    y += deck.3 + 14.0;
    // Un dettato rimasto a metà, da riprendere.
    if let Some((_, sec, n)) = &d.interrotto {
        let h = 50.0;
        f.p.rrect(x, y, w, h, 12.0, Some((0xFF, 0xF4, 0xD6)), None);
        f.icon(ic::WARNING, x + 14.0, y + 14.0, 22.0, (0x8A, 0x5A, 0x00));
        let t = crate::i18n::tr_string(&format!("C'è un dettato non salvato: {} frasi, {} di audio", n, orologio(*sec)));
        f.text(&lt(&t), x + 46.0, y, w - 320.0, h, 15.0, SEMI, (0x4A, 0x30, 0x00));
        let b1 = f.measure("Riprendi", 15.0, SEMI) + 32.0;
        let b2 = f.measure("Butta via", 15.0, SEMI) + 32.0;
        f.button((x + w - b1 - b2 - 18.0, y + 7.0, b2, 36.0), "Butta via", None, 15.0, Act::DettButta);
        f.primary((x + w - b1 - 8.0, y + 7.0, b1, 36.0), "Riprendi", None, 15.0, Act::DettRiprendi, true);
        y += h + 12.0;
    }
    // In fondo: la legenda e la ripassata.
    let strip_h = 48.0;
    let strip_y = r.1 + r.3 - strip_h;
    f.p.fill_a(r.0, strip_y, r.2, 1.0, velo(), va(0.08));
    legenda(f, app, (x, strip_y, w, strip_h));
    // Il foglio.
    let ph = strip_y - 12.0 - y;
    let pw = w.min(720.0);
    let paper = (x + (w - pw) / 2.0, y, pw, ph);
    foglio(f, app, paper, deep);
    // L'avviso breve.
    if let Some((t, quando)) = &d.avviso {
        let a = (1.0 - (quando.elapsed().as_secs_f32() - 2.2).max(0.0) / 0.4).clamp(0.0, 1.0);
        let tw = f.measure(&lt(t), 14.0, BOLD) + 28.0;
        let tr = (r.0 + (r.2 - tw) / 2.0, deck.1 + deck.3 - 8.0, tw, 34.0);
        f.p.shadow(tr.0, tr.1, tr.2, tr.3, 10.0, 12.0, 0.45 * a, 4.0);
        f.p.rrect_a(tr.0, tr.1, tr.2, tr.3, 10.0, WHITE, a);
        f.p.text(&lt(t), tr.0, tr.1, tr.2, tr.3, 14.0, BOLD, mix(WHITE, (0x30, 0x21, 0x3E), a), Align::Center);
    }
}

fn livello(f: &mut Frame, x: f32, y: f32, w: f32, h: f32, v: f32) {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0 {
        return;
    }
    // Verde, giallo, rosso: tre tratti.
    let tratti = [(0.0, 0.6, (0x45, 0xD3, 0x9A)), (0.6, 0.85, (0xF2, 0xB6, 0x31)), (0.85, 1.0, (0xFF, 0x6B, 0x6B))];
    f.p.push_clip(x, y, w * v, h);
    for (a, b, c) in tratti {
        f.p.fill(x + w * a, y, w * (b - a), h, c);
    }
    f.p.pop_clip();
}

fn legenda(f: &mut Frame, app: &App, r: R) {
    let d = &app.dett;
    let voci: [(&str, u8); 5] = [("mentre parli", 0), ("scritta, in ripassata", 1), ("definitiva", 2), ("corretta dai termini", 3), ("cambiata dalla ripassata", 4)];
    // A destra la ripassata: quante frasi sono definitive.
    let fatte = d.doc.frasi.iter().filter(|f| f.stato == Stato::Definitiva).count();
    let tot = d.doc.frasi.len();
    let (f0, t0) = if d.ripassata.1 > 0 { d.ripassata } else { (fatte, tot) };
    let quanto = if t0 == 0 { crate::i18n::tr_string("nessuna frase") } else { crate::i18n::tr_string(&format!("{f0} di {t0} frasi")) };
    let extra = if d.fase == Fase::Finisce && d.ripassa_dopo && d.ripassata.1 > 0 {
        "ripassa con Massima…"
    } else if d.doc.da_ripassare() > 0 && d.ripassata_pronta {
        "sta ripassando…"
    } else if d.doc.da_ripassare() > 0 && d.ripassa_dopo {
        "a Fine"
    } else if t0 > 0 && f0 == t0 {
        "tutto definitivo"
    } else {
        ""
    };
    let rw_lab = f.measure("Ripassata", 14.0, SANS) + 10.0;
    let rw = rw_lab + 90.0 + 12.0 + f.measure(&lt(&quanto), 14.0, BOLD) + 12.0 + f.measure(extra, 14.0, SANS);
    let rx = r.0 + r.2 - rw;
    f.text("Ripassata", rx, r.1, rw_lab, r.3, 14.0, SANS, labs_muted());
    let (_, bright) = lab_colors(Lab::Trascrivi);
    f.p.rrect_a(rx + rw_lab, r.1 + r.3 / 2.0 - 4.0, 90.0, 8.0, 4.0, velo(), va(0.12));
    if t0 > 0 {
        f.p.rrect_vgrad(rx + rw_lab, r.1 + r.3 / 2.0 - 4.0, 90.0 * f0 as f32 / t0 as f32, 8.0, 4.0, bright, WHITE);
    }
    let qx = rx + rw_lab + 102.0;
    f.p.text(&lt(&quanto), qx, r.1, 200.0, r.3, 14.0, BOLD, labs_ink(), Align::Left);
    let ex = qx + f.measure(&lt(&quanto), 14.0, BOLD) + 12.0;
    f.text(extra, ex, r.1, 200.0, r.3, 14.0, SANS, labs_muted());
    // La legenda, se ci sta (a capo su due righe se serve).
    let room = rx - r.0 - 16.0;
    let mut lx = r.0;
    let mut ly = r.1 + 6.0;
    let riga = 18.0;
    for (label, k) in voci {
        let lw = 26.0 + 6.0 + f.measure(label, 12.5, SANS);
        if lx + lw > r.0 + room {
            if ly > r.1 + 10.0 {
                break;
            }
            lx = r.0;
            ly += riga;
        }
        let cy = ly + riga / 2.0;
        match k {
            0 => f.p.rrect(lx, cy - 6.0, 26.0, 12.0, 3.0, Some(GRIGIO), None),
            1 => puntini(f, lx, cy + 2.0, 26.0, LILLA),
            2 => f.p.rrect(lx, cy - 6.0, 26.0, 12.0, 3.0, Some(WHITE), None),
            3 => f.p.fill(lx, cy + 1.0, 26.0, 2.0, VERDE),
            _ => f.p.rrect(lx, cy - 6.0, 26.0, 12.0, 3.0, Some(GIALLO), None),
        }
        f.text(label, lx + 32.0, ly, lw, riga, 12.5, SANS, labs_muted());
        lx += lw + 14.0;
    }
}

fn puntini(f: &mut Frame, x: f32, y: f32, w: f32, c: Rgb) {
    let mut k = 0.0;
    while k < w {
        f.p.fill(x + k, y, 2.0, 2.0, c);
        k += 4.0;
    }
}

/// Un pezzo da scrivere nel foglio: una parola (con la sua punteggiatura) o un a capo.
struct Pezzo {
    testo: String,
    /// (frase, indice della prima parola) per il clic.
    parola: Option<(u32, usize)>,
    stato: Option<Stato>,
    verde: bool,
    giallo: f32,
    a_capo: bool,
}

fn pezzi_frase(fr: &dettato::Frase, accesa: Option<Instant>) -> Vec<Pezzo> {
    let mut out = Vec::new();
    let mut k = 0usize;
    for (n, riga) in fr.testo.split('\n').enumerate() {
        if n > 0 {
            out.push(Pezzo { testo: String::new(), parola: None, stato: None, verde: false, giallo: 0.0, a_capo: true });
        }
        for tok in riga.split_whitespace() {
            let quante = dettato::parole(tok).len();
            let verde = (k..k + quante).any(|i| fr.verdi.contains(&i));
            let cambiata = (k..k + quante).any(|i| fr.gialle.contains(&i));
            let giallo = match accesa {
                Some(t) if cambiata => {
                    let p = t.elapsed().as_secs_f32() / ACCESE.as_secs_f32();
                    if p < 0.35 {
                        1.0
                    } else {
                        (1.0 - (p - 0.35) / 0.65).max(0.0)
                    }
                }
                _ => 0.0,
            };
            out.push(Pezzo { testo: tok.to_string(), parola: (quante > 0).then_some((fr.id, k)), stato: Some(fr.stato), verde, giallo, a_capo: false });
            k += quante;
        }
    }
    out
}

/// Il foglio: titolo, riga della data, le sezioni del modello con il testo dettato.
fn foglio(f: &mut Frame, app: &App, r: R, deep: Rgb) {
    let d = &app.dett;
    f.p.shadow(r.0, r.1, r.2, r.3, 6.0, 14.0, 0.45, 6.0);
    f.p.rrect(r.0, r.1, r.2, r.3, 6.0, Some(WHITE), None);
    let modello = &MODELLI[d.doc.modello.min(MODELLI.len() - 1)];
    let (px, pw) = (r.0 + 34.0, r.2 - 68.0);
    let size = 15.5f32;
    let lh = (size * 1.62).round();
    let attivo = matches!(d.fase, Fase::Registra | Fase::Pausa);
    // Mentre si registra il foglio segue l'ultima riga; in pausa si scorre a mano.
    let segue = matches!(d.fase, Fase::Registra | Fase::Finisce);
    let corpo = |f: &mut Frame, y0: f32| -> (f32, Option<R>) {
        let mut y = y0 + 26.0;
        f.p.text(modello.titolo, px, y, pw, 28.0, 20.0, BOLD, (0x2A, 0x1F, 0x38), Align::Left);
        y += 30.0;
        let mut meta = crate::i18n::tr_string(&format!("{} · dettato in Cedro 4 Labs", crate::trascrizione::today_text()));
        if let Some(c) = &app.caso {
            meta = format!("{} {} · {meta}", crate::i18n::tr_string("Caso"), c.code);
            if !c.note.is_empty() {
                meta = format!("{meta} · {}", c.note);
            }
        }
        f.p.text(&lt(&meta), px, y, pw, 20.0, 13.0, SANS, (0x7A, 0x6E, 0x89), Align::Left);
        y += 28.0;
        f.p.fill(px, y - 4.0, pw, 1.0, (0xEC, 0xE6, 0xF3));
        y += 6.0;
        let mut popover = None;
        let accese: Vec<(u32, Instant)> = d.accese.clone();
        for (i, nome) in modello.sezioni.iter().enumerate() {
            let qui = i == d.doc.cursore;
            if !nome.is_empty() {
                y += 8.0;
                let up = crate::i18n::tr_string(nome).to_uppercase();
                let act = Act::DettSezione(i);
                let cliccabile = d.scelte.cursore && d.fase != Fase::Registra;
                let nw = f.measure(&lt(&up), 12.5, BOLD);
                f.p.text(&lt(&up), px, y, nw + 4.0, 20.0, 12.5, BOLD, VIOLA, Align::Left);
                if qui && (attivo || d.fase == Fase::Pronto) {
                    let tw = f.measure("qui si scrive", 11.0, SEMI) + 12.0;
                    f.p.rrect(px + nw + 10.0, y + 2.0, tw, 16.0, 6.0, Some(VIOLA), None);
                    f.text("qui si scrive", px + nw + 16.0, y + 2.0, tw, 16.0, 11.0, SEMI, WHITE);
                } else if cliccabile && f.hovered(&act) {
                    f.text("clic: si scrive qui", px + nw + 10.0, y, 200.0, 20.0, 11.5, SEMI, LILLA);
                }
                if cliccabile {
                    f.hit((px - 6.0, y - 2.0, pw + 12.0, 24.0), act);
                }
                y += 22.0;
            }
            let paragrafi = d.doc.paragrafi(i);
            let parziale = if qui { d.parziale.as_deref().filter(|_| d.fase == Fase::Registra) } else { None };
            if paragrafi.is_empty() && parziale.is_none() {
                let vuoto = if i == 0 && d.fase == Fase::Pronto && d.doc.vuoto() { "Premi «Registra» e comincia a parlare." } else { "…" };
                f.text(vuoto, px, y, pw, lh, 14.0, SANS, (0xA6, 0x9B, 0xB4));
                if qui && attivo {
                    let cx = px + if vuoto == "…" { f.measure("…", 14.0, SANS) + 4.0 } else { 0.0 };
                    cursore(f, cx, y + 4.0, lh - 8.0);
                }
                y += lh;
                continue;
            }
            let np = paragrafi.len();
            for (pi, par) in paragrafi.iter().enumerate() {
                let mut pezzi: Vec<Pezzo> = Vec::new();
                for fr in par {
                    let acc = accese.iter().find(|(id, _)| *id == fr.id).map(|a| a.1);
                    pezzi.extend(pezzi_frase(fr, acc));
                }
                // La frase che si sta dicendo va in fondo all'ultimo paragrafo della sezione, in grigio.
                if pi + 1 == np {
                    if let Some(p) = parziale {
                        for tok in p.split_whitespace() {
                            pezzi.push(Pezzo { testo: tok.to_string(), parola: None, stato: None, verde: false, giallo: 0.0, a_capo: false });
                        }
                        pezzi.push(Pezzo { testo: "…".into(), parola: None, stato: None, verde: false, giallo: 0.0, a_capo: false });
                    }
                }
                let (ny, pop) = scrivi(f, app, &pezzi, px, y, pw, size, lh, qui && attivo && pi + 1 == np);
                if pop.is_some() {
                    popover = pop;
                }
                y = ny + 6.0;
            }
            if paragrafi.is_empty() {
                if let Some(p) = parziale {
                    let mut pezzi: Vec<Pezzo> = p.split_whitespace().map(|t| Pezzo { testo: t.to_string(), parola: None, stato: None, verde: false, giallo: 0.0, a_capo: false }).collect();
                    pezzi.push(Pezzo { testo: "…".into(), parola: None, stato: None, verde: false, giallo: 0.0, a_capo: false });
                    let (ny, _) = scrivi(f, app, &pezzi, px, y, pw, size, lh, attivo);
                    y = ny + 6.0;
                }
            }
        }
        (y + 24.0 - y0, popover)
    };
    let inner = (r.0, r.1 + 2.0, r.2, r.3 - 4.0);
    // Prima si misura (senza disegnare fuori dal foglio): serve per seguire l'ultima riga.
    let mut popover = None;
    if segue {
        let from = f.hits.len();
        f.p.push_clip(inner.0, inner.1, inner.2, inner.3);
        // Una passata «a vuoto» fuori dallo schermo per l'altezza.
        f.p.push_clip(0.0, 0.0, 0.0, 0.0);
        let (h, _) = corpo(f, 0.0);
        f.p.pop_clip();
        f.hits.truncate(from);
        let off = (h - inner.3).max(0.0);
        let _ = corpo(f, inner.1 - off);
        f.p.pop_clip();
    } else {
        scrolled(f, inner, Scroll::Dettato, |f| {
            let (h, pop) = corpo(f, inner.1);
            popover = pop.map(|p| (p.0, p.1 - f.ui.scroll(Scroll::Dettato), p.2, p.3));
            h
        });
    }
    let _ = deep;
    if let Some(w) = popover {
        finestrella(f, app, w, r);
    }
}

fn cursore(f: &mut Frame, x: f32, y: f32, h: f32) {
    if (f.ms / 500) % 2 == 0 {
        f.p.fill(x, y, 2.0, h, VIOLA);
    }
}

/// Scrive i pezzi a capo nella larghezza; restituisce la y sotto l'ultima riga e il riquadro della parola
/// cliccata (per la finestrella).
#[allow(clippy::too_many_arguments)]
fn scrivi(f: &mut Frame, app: &App, pezzi: &[Pezzo], x: f32, y: f32, w: f32, size: f32, lh: f32, cur: bool) -> (f32, Option<R>) {
    let d = &app.dett;
    let spazio = f.measure(" ", size, SANS);
    let (mut cx, mut cy) = (x, y);
    let mut pop = None;
    let clic = d.fase != Fase::Registra;
    for p in pezzi {
        if p.a_capo {
            cx = x;
            cy += lh;
            continue;
        }
        let t = lt(&p.testo);
        let tw = f.measure(&t, size, SANS);
        if cx > x && cx + tw > x + w {
            cx = x;
            cy += lh;
        }
        let colore = match p.stato {
            None => GRIGIO,
            Some(_) => INCHIOSTRO,
        };
        if p.giallo > 0.0 {
            f.p.rrect_a(cx - 2.0, cy + 2.0, tw + 4.0, lh - 4.0, 3.0, GIALLO, p.giallo);
        }
        let act = p.parola.map(|(id, k)| Act::DettParola(id, k));
        if let Some(a) = act.as_ref().filter(|_| clic) {
            if f.hovered(a) {
                f.p.rrect(cx - 2.0, cy + 2.0, tw + 4.0, lh - 4.0, 3.0, Some((0xEF, 0xE8, 0xFA)), None);
            }
        }
        let aperta = p.parola.is_some_and(|(id, k)| d.parola.as_ref().is_some_and(|q| q.0 == id && q.1 == k));
        if aperta {
            f.p.rrect(cx - 2.0, cy + 2.0, tw + 4.0, lh - 4.0, 3.0, Some((0xDC, 0xCD, 0xF3)), None);
            pop = Some((cx, cy, tw, lh));
        }
        f.p.text(&t, cx, cy, tw + 2.0, lh, size, SANS, colore, Align::Left);
        if p.stato == Some(Stato::Scritta) {
            puntini(f, cx, cy + lh - 5.0, tw, LILLA);
        }
        if p.verde {
            f.p.fill(cx, cy + lh - 4.0, tw, 2.0, VERDE);
        }
        if let Some(a) = act.filter(|_| clic) {
            f.hit((cx - 2.0, cy, tw + 4.0, lh), a);
        }
        cx += tw + spazio;
    }
    if cur {
        cursore(f, cx, cy + 4.0, lh - 8.0);
    }
    (cy + lh, pop)
}

/// La finestrella per correggere una parola: il campo, «Ricorda», Annulla e Correggi.
fn finestrella(f: &mut Frame, app: &App, w: R, foglio: R) {
    let d = &app.dett;
    let Some((_, _, vecchia)) = &d.parola else { return };
    let (pw, ph) = (300.0, 168.0);
    let x = (w.0 - 20.0).clamp(foglio.0 + 8.0, foglio.0 + foglio.2 - pw - 8.0);
    let mut y = w.1 + w.3 + 6.0;
    if y + ph > foglio.1 + foglio.3 {
        y = (w.1 - ph - 6.0).max(foglio.1 + 4.0);
    }
    f.p.shadow(x, y, pw, ph, 12.0, 18.0, 0.45, 6.0);
    f.p.rrect(x, y, pw, ph, 12.0, Some(WHITE), None);
    f.hit((x, y, pw, ph), Act::Nothing);
    let (cx, cw) = (x + 12.0, pw - 24.0);
    let titolo = crate::i18n::tr_string(&format!("Correggi «{}»", lt(vecchia)));
    f.p.text(&titolo, cx, y + 8.0, cw, 24.0, 14.5, BOLD, (0x30, 0x21, 0x3E), Align::Left);
    f.field((cx, y + 36.0, cw, 38.0), Field::DettParola, &d.correzione, "", 15.0, false);
    // Ricorda: la casella e la scritta.
    let ry = y + 84.0;
    let act = Act::DettRicorda;
    if d.ricorda {
        f.p.rrect(cx, ry + 2.0, 18.0, 18.0, 4.0, Some(VIOLA), None);
        f.icon(ic::CHECK, cx + 2.0, ry + 4.0, 14.0, WHITE);
    } else {
        f.p.rrect(cx, ry + 2.0, 18.0, 18.0, 4.0, Some(WHITE), Some(((0xD9, 0xD1, 0xE6), 1.5)));
    }
    f.text("Ricordala: scrivila sempre così", cx + 26.0, ry, cw - 26.0, 22.0, 13.5, SANS, (0x66, 0x5A, 0x76));
    f.hit((cx - 4.0, ry - 2.0, cw + 8.0, 26.0), act);
    let by = y + ph - 46.0;
    let b2 = f.measure("Correggi", 14.0, BOLD) + 28.0;
    let b1 = f.measure("Annulla", 14.0, BOLD) + 28.0;
    f.button((x + pw - 12.0 - b2 - 8.0 - b1, by, b1, 34.0), "Annulla", None, 14.0, Act::DettChiudiParola);
    let ok = (x + pw - 12.0 - b2, by, b2, 34.0);
    f.p.rrect_vgrad(ok.0, ok.1, ok.2, ok.3, 8.0, LILLA, VIOLA);
    f.text_c("Correggi", ok, 14.0, BOLD, WHITE);
    f.hit(ok, Act::DettCorreggi);
}

// ---------------------------------------------------------------- il pannello

const PIEDE: f32 = 228.0;

fn pannello(f: &mut Frame, app: &App, r: R) {
    let pal = f.pal;
    let d = &app.dett;
    let (deep, bright) = lab_colors(Lab::Trascrivi);
    super::labs::fondo_pannello(f, r);
    let (x, w) = (r.0 + 24.0, r.2 - 48.0);
    let mut y = r.1 + 20.0;
    // In testa: la pagina, il microfono, quanto si è dettato.
    f.p.rrect_vgrad(x, y, 32.0, 32.0, 9.0, bright, deep);
    f.icon(super::labs::lab_icon(Lab::Trascrivi), x + 6.0, y + 6.0, 20.0, WHITE);
    f.text("Detta dal vivo", x + 44.0, y, w - 44.0, 32.0, 20.0, BOLD, pal.text);
    y += 40.0;
    let guasto = d.prova.as_ref().is_some_and(|p| p.guasto());
    let (ok, riga) = if let Some(e) = &d.errore {
        (false, lt(e))
    } else if guasto {
        (false, crate::i18n::tr_string("Il microfono non si apre: controlla le impostazioni audio"))
    } else {
        (true, crate::i18n::tr_string(&format!("Microfono pronto · {}", nome_microfono(app))))
    };
    let pw = f.measure("Prova", 14.0, SEMI);
    if ok {
        f.p.disc_a(x + 10.0, y + 11.0, 9.0, deep, 1.0);
        f.icon(ic::CHECK, x + 3.5, y + 4.5, 13.0, WHITE);
    } else {
        f.icon(ic::WARNING, x, y + 1.0, 20.0, pal.bad);
    }
    let rh = f.para(&riga, x + 26.0, y, w - 26.0 - pw - 12.0, 14.5, BOLD, if ok { pal.text } else { pal.bad }, 1.3, 3);
    if !d.attivo() {
        let act = Act::DettProva;
        let label = if d.prova.is_some() { "Basta" } else { "Prova" };
        let lw = f.measure(label, 14.0, SEMI);
        let lx = x + w - lw;
        f.text(label, lx, y, lw + 4.0, 22.0, 14.0, SEMI, deep);
        f.p.fill(lx, y + 19.0, lw, 1.0, deep);
        f.hit((lx - 4.0, y - 2.0, lw + 8.0, 26.0), act);
    }
    y += rh.max(22.0) + 2.0;
    let parole = d.doc.parole_totali();
    let sub = crate::i18n::tr_string(&format!("Dettato {} · {parole} parole · si salva da solo a ogni frase", orologio(d.secondi)));
    f.text(&lt(&sub), x, y, w, 22.0, 13.5, SANS, pal.muted);
    y += 30.0;
    f.hline(r.0 + 1.0, y, r.2 - 2.0);
    let foot_y = r.1 + r.3 - PIEDE;
    let body = (r.0 + 1.0, y + 1.0, r.2 - 2.0, foot_y - y - 1.0);
    scrolled(f, body, Scroll::Inspector, |f| blocchi(f, app, x, body.1 + 16.0, w, deep) + 34.0);
    piede(f, app, r, foot_y, x, w, deep);
}

fn blocchi(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, deep: Rgb) -> f32 {
    let pal = f.pal;
    let d = &app.dett;
    let s = &d.scelte;
    let mut cy = y;
    // 1 · Trasforma in
    let n = [s.word, s.testo, s.audio].iter().filter(|b| **b).count();
    cy += sezione(f, 1, "Trasforma in", &super::labs::scelti(n), x, cy, w, deep);
    let audio_nota = ["FLAC, senza perdita, circa 1 MB al minuto", "WAV, senza perdita, circa 2 MB al minuto", "MP3, leggero, per mandarlo via mail"][s.formato_audio.min(2)];
    let uscite: [(&str, Rgb, &str, &str, bool); 3] = [
        ("DOCX", (0x2B, 0x57, 0x9A), "Word", "titolo, data e sezioni del modello", s.word),
        ("TXT", (0x5F, 0x6B, 0x7A), "Testo", "testo semplice, senza formattazione", s.testo),
        (FORMATI_AUDIO[s.formato_audio.min(2)], (0xC7, 0x77, 0x00), "Audio", audio_nota, s.audio),
    ];
    for (k, (sig, c, label, hint, on)) in uscite.into_iter().enumerate() {
        cy += uscita(f, x, cy, w, Segno::Sigla(sig, c), label, hint, on, true, Act::DettUscita(k as u8), deep);
    }
    cy += 18.0;
    // 2 · Regola
    cy += sezione(f, 2, "Regola", "", x, cy, w, deep);
    cy += gruppo(f, "Riconoscimento", x, cy, w, deep);
    let lingue: Vec<(&str, bool, Act)> = LINGUE.iter().enumerate().map(|(i, l)| (l.0, s.lingua == i, Act::DettLingua(i))).collect();
    cy += riga_scelte(f, x, cy, w, "Lingua", &lingue);
    let col = (w * 0.4).round();
    f.text("Termini", x, cy, col - 8.0, 38.0, 15.0, SEMI, pal.text);
    f.select((x + col, cy, w - col, 38.0), TERMINI[s.termini.min(TERMINI.len() - 1)], None, 14.5, Act::DettTerminiMenu);
    cy += 48.0;
    let rip: Vec<(&str, bool, Act)> = RIPASSATE.iter().enumerate().map(|(i, l)| (*l, s.ripassata == i, Act::DettRipassata(i))).collect();
    cy += riga_scelte(f, x, cy, w, "Ripassata della frase", &rip);
    let nota_rip = match (s.ripassata, d.gpu) {
        (2, _) => "Resta il testo scritto mentre parli.",
        (_, Some(false)) => "Senza scheda video la ripassata si fa quando premi Fine.",
        (0, _) => "Large-v3 con 8 ipotesi, qualche secondo dopo la frase.",
        _ => "Large-v3 con 5 ipotesi, qualche secondo dopo la frase.",
    };
    cy += f.para(nota_rip, x, cy - 4.0, w, 13.5, SANS, pal.muted, 1.3, 2) + 8.0;
    // Le mie parole.
    let chips: Vec<String> = d.mie.iter().rev().take(8).map(|p| p.giusta.clone()).collect();
    let box_h = 58.0 + if chips.is_empty() { 0.0 } else { 30.0 };
    f.p.rrect(x, cy, w, box_h, 10.0, Some(pal.alt), None);
    let titolo = crate::i18n::tr_string(&format!("Le mie parole: {}", d.mie.len()));
    f.text(&lt(&titolo), x + 10.0, cy + 6.0, w - 20.0, 22.0, 13.5, BOLD, pal.text);
    f.para("clicca una parola nel testo per correggerla e ricordarla", x + 10.0, cy + 28.0, w - 20.0, 13.0, SANS, pal.muted, 1.25, 2);
    if !chips.is_empty() {
        let mut chx = x + 10.0;
        let chy = cy + 56.0;
        for (k, c) in chips.iter().enumerate() {
            let t = lt(c);
            let cw = f.measure(&t, 13.0, SEMI) + 14.0;
            if chx + cw > x + w - 10.0 {
                break;
            }
            let i = d.mie.len() - 1 - k;
            let act = Act::DettDimentica(i);
            let hot = f.hovered(&act);
            f.p.rrect(chx, chy, cw, 22.0, 7.0, Some(pal.surface), Some((if hot { pal.bad } else { pal.border }, 1.0)));
            f.p.text(&t, chx, chy, cw, 22.0, 13.0, SEMI, if hot { pal.bad } else { pal.text }, Align::Center);
            f.hit((chx, chy, cw, 22.0), act);
            chx += cw + 5.0;
        }
    }
    cy += box_h + 14.0;
    cy += gruppo(f, "Dettatura", x, cy, w, deep);
    f.text("Modello", x, cy, col - 8.0, 38.0, 15.0, SEMI, pal.text);
    f.select((x + col, cy, w - col, 38.0), MODELLI[s.modello.min(MODELLI.len() - 1)].nome, None, 14.5, Act::DettModelloMenu);
    cy += 50.0;
    cy += interruttore(f, x, cy, w, "Comandi a voce", "«punto», «a capo», «sezione diagnosi»…", s.comandi, Act::DettComandi, deep);
    cy += interruttore(f, x, cy, w, "Scrive dove c'è il cursore", "in pausa clicca una sezione del foglio, poi riprendi", s.cursore, Act::DettCursore, deep);
    cy += interruttore(f, x, cy, w, "Pausa da sola dopo 2 minuti di silenzio", "se ti dimentichi il microfono acceso", s.pausa_auto, Act::DettPausaAuto, deep);
    cy += 4.0;
    cy += gruppo(f, "Microfono e audio", x, cy, w, deep);
    let mic = if s.microfono.is_empty() { crate::i18n::tr_string("Quello predefinito del sistema") } else { lt(&s.microfono) };
    f.select((x, cy, w, 40.0), &mic, Some(ic::AUDIO), 14.5, Act::DettMicMenu);
    cy += 50.0;
    f.text("Volume", x, cy, 70.0, 20.0, 13.5, SEMI, pal.muted);
    f.p.rrect(x + 70.0, cy + 6.0, w - 70.0, 8.0, 4.0, Some(pal.alt), None);
    let liv = d.sessione.as_ref().map(|s| s.misure.livello()).or(d.prova.as_ref().filter(|p| !p.guasto()).map(|p| p.misure.livello())).unwrap_or(0.0);
    livello(f, x + 70.0, cy + 6.0, w - 70.0, 8.0, liv);
    cy += 30.0;
    let fa: Vec<(&str, bool, Act)> = FORMATI_AUDIO.iter().enumerate().map(|(i, l)| (*l, s.formato_audio == i, Act::DettFormatoAudio(i))).collect();
    cy += riga_scelte(f, x, cy, w, "Audio in", &fa);
    cy += 10.0;
    // 3 · Altre azioni
    cy += sezione(f, 3, "Altre azioni", "", x, cy, w, deep);
    let altre = [
        (Lab::Referti, "Manda a «Firma e manda referti»", "il dettato diventa la bozza da firmare", 1u8),
        (Lab::Trascrivi, "Riassumi", "in poche righe, sempre su questo PC", 2),
        (Lab::Anonimizza, "Togli i nomi", "dal Word prima di mandarlo fuori", 3),
    ];
    for (lab, label, hint, k) in altre {
        let (dp, br) = lab_colors(lab);
        let act = Act::DettManda(k);
        let row = (x, cy, w, 60.0);
        let t = f.hover_t(&act, true);
        f.p.rrect(row.0, row.1, row.2, row.3, 12.0, Some(pal.surface), Some((mix(pal.border, dp, 0.55 * t), 1.5)));
        f.p.rrect_vgrad(x + 12.0, cy + 12.0, 36.0, 36.0, 10.0, br, dp);
        f.icon(super::labs::lab_icon(lab), x + 20.0, cy + 20.0, 20.0, WHITE);
        f.text(label, x + 60.0, cy + 9.0, w - 70.0, 24.0, 15.5, SEMI, pal.text);
        f.text(hint, x + 60.0, cy + 32.0, w - 70.0, 20.0, 13.5, SANS, pal.muted);
        f.focus_ring(row, 12.0, &act);
        f.hit(row, act);
        cy += 68.0;
    }
    cy - y
}

/// Il testo del pulsante grande, se si può premere, e se è rosso (si registra ancora).
fn testo_vai(app: &App) -> (String, bool, bool) {
    let d = &app.dett;
    let nomi: Vec<&str> = [(d.scelte.word, "Word"), (d.scelte.testo, "Testo"), (d.scelte.audio, "Audio")].into_iter().filter(|x| x.0).map(|x| x.1).collect();
    let sig = nomi.join(" + ");
    match d.fase {
        Fase::Pronto => ("Detta qualcosa, poi salva".into(), false, false),
        Fase::Registra | Fase::Pausa => (crate::i18n::tr_string(&format!("Finisci e salva in {sig}")), true, true),
        Fase::Finisce if d.salva_dopo => ("Finisce la ripassata, poi salva…".into(), false, false),
        Fase::Finisce => ("Finisce la ripassata…".into(), false, false),
        Fase::Finito | Fase::Salvato => (crate::i18n::tr_string(&format!("Salva in {sig}")), !d.doc.vuoto(), false),
    }
}

fn piede(f: &mut Frame, app: &App, r: R, foot_y: f32, x: f32, w: f32, deep: Rgb) {
    let pal = f.pal;
    let d = &app.dett;
    f.hline(r.0 + 1.0, foot_y, r.2 - 2.0);
    let mut fy = foot_y + 14.0;
    let col = 104.0f32.min((w * 0.34).round());
    f.icon(ic::FOLDER, x, fy + 11.0, 16.0, pal.muted);
    f.text("Salva in", x + 22.0, fy, col - 22.0, 38.0, 14.0, SEMI, pal.muted);
    let dir = app.dett_dir_uscita();
    let label = lt(&crate::ui::model::short_dir(&dir));
    f.select((x + col, fy, w - col, 38.0), &label, None, 14.5, Act::DettDestMenu);
    fy += 44.0;
    f.text("Se c'è già", x, fy, col, 38.0, 14.0, SEMI, pal.muted);
    let se = if app.values.exists == crate::engine::Exists::Replace { "Sostituisci" } else { "Aggiungi (2)" };
    f.select((x + col, fy, w - col, 38.0), se, None, 14.5, Act::ExistsMenu);
    fy += 52.0;
    let go = (x, fy, w, 58.0);
    let (label, attivo, rosso) = testo_vai(app);
    let act = Act::DettVai;
    let colori = if rosso { ROSSO } else { (cima(deep, 0.16), mix(deep, (0, 0, 0), 0.04)) };
    let mut ink = WHITE;
    if attivo {
        let t = f.hover_t(&act, true);
        let press = f.press_t(&act, true);
        let b = Frame::pressed_rect(go, press);
        f.p.shadow(b.0, b.1, b.2, b.3, 13.0, 9.0 * (1.0 + 0.3 * t - 0.6 * press), 0.26, 5.0);
        f.p.rrect_vgrad(b.0, b.1, b.2, b.3, 13.0, mix(colori.0, WHITE, 0.06 * t), colori.1);
        f.p.rrect_line(b.0, b.1, b.2, b.3, 13.0, WHITE, 1.0, 0.2, None);
    } else if pulito() && d.fase != Fase::Finisce {
        ink = super::cedro::spento(f, go, 13.0, deep);
    } else {
        f.p.rrect(go.0, go.1, go.2, go.3, 13.0, Some(mix(deep, pal.surface, 0.6)), None);
    }
    let size = [19.0f32, 17.5, 16.0, 15.0].into_iter().find(|&sz| f.measure(&label, sz, BOLD) <= go.2 - 38.0 - 28.0).unwrap_or(15.0);
    let tw = f.measure(&label, size, BOLD).min(go.2 - 38.0 - 28.0);
    let lx = go.0 + (go.2 - tw - 38.0) / 2.0;
    if d.fase == Fase::Finisce {
        f.spinner(lx + 12.0, go.1 + go.3 / 2.0, 10.0, WHITE);
    } else {
        f.icon(if rosso { ICON_FINE } else { ICON_SALVA }, lx, go.1 + (go.3 - 26.0) / 2.0, 26.0, ink);
    }
    f.text(&label, lx + 38.0, go.1, tw + 4.0, go.3, size, BOLD, ink);
    f.focus_ring(go, 13.0, &act);
    if attivo {
        f.hit(go, act);
    }
    let sotto = go.1 + go.3 + 10.0;
    if d.fase == Fase::Salvato && !d.salvati.is_empty() {
        let nomi: Vec<String> = d.salvati.iter().filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_string)).collect();
        let t = lt(&format!("{} {}", crate::i18n::tr_string("Fatto:"), nomi.join(", ")));
        // Una riga sola: sotto ci stanno i link anche nella finestra piccola.
        let h = f.para(&t, x, sotto, w, 13.5, SANS, pal.ok, 1.3, 1);
        let ly = sotto + h + 4.0;
        let mut lx = x;
        for (label, act) in [("Apri il Word", Act::DettApri), ("Nuovo dettato", Act::DettNuovo)] {
            if label == "Apri il Word" && !d.salvati.iter().any(|p| p.extension().is_some_and(|e| e == "docx" || e == "txt")) {
                continue;
            }
            let lw = f.measure(label, 13.5, SEMI);
            f.text(label, lx, ly, lw + 4.0, 20.0, 13.5, SEMI, deep);
            f.p.fill(lx, ly + 18.0, lw, 1.0, deep);
            f.hit((lx - 4.0, ly - 2.0, lw + 8.0, 24.0), act);
            lx += lw + 18.0;
        }
    } else {
        let base = crate::ui::dett::Dettato::base(app.caso.as_ref().map(|c| c.code.as_str()));
        let ext = d.estensioni();
        let t = lt(&format!("{} {base}.{}", crate::i18n::tr_string("Salva come"), ext.join(", .")));
        f.para(&t, x, sotto + 2.0, w, 13.5, SANS, pal.muted, 1.3, 2);
    }
}
