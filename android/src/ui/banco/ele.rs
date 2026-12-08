//! Elettroforesi sul telefono: le corse Agilent (TapeStation, Bioanalyzer, Fragment Analyzer) lette dal
//! motore del computer (`cedro::elettroforesi`). Quattro schede come nell'anteprima: la traccia del campione
//! (si cambia campione col dito), il gel virtuale (lo stesso disegno del computer, le corsie si toccano),
//! i picchi e i campioni con l'indice di qualità. Si esporta Excel, rapporto PDF o PNG con l'azione
//! «elettroforesi» del motore.

use std::sync::Arc;

use cedro::elettroforesi::{self as el, uscite, Asse, Corsa, Livello, Marker};
use cedro::ui::gfx::{Align, Fit, Image, Painter, Weight};

use super::{colore, icona_grad, BanAz, Cornice, Rgb, BIANCO, ICO_FILE, ICO_GEL, ICO_IMG, ICO_XLS, TESTA};
use crate::ui::{App, Azione, Forma, R};

const FONDO: Rgb = (0x0E, 0x0A, 0x14);
const MUTO: Rgb = (0x9F, 0x93, 0xB4);
const SCRITTA: Rgb = (0xE8, 0xE2, 0xF0);
const TRACCIA: Rgb = (0xF2, 0xC0, 0x4B);
const MARKER: Rgb = (0xFF, 0x7C, 0xB8);
const AMBRA: Rgb = (0xF2, 0xA0, 0x3B);

/// I colori dell'indice di qualità sul fondo scuro e nel pannello chiaro.
fn colore_livello(l: Livello) -> Rgb {
    let c = uscite::colore_qualita(l);
    (c[0], c[1], c[2])
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EleAz {
    /// Guarda questo campione (indice nella corsa).
    Campione(u16),
}

#[derive(Default)]
pub struct StatoEle {
    /// Il campione guardato (indice in `Corsa::campioni`).
    pub scelto: usize,
    /// Le tabelle che scorrono (picchi, campioni).
    pub scorri: f32,
    scorri_max: f32,
    /// Il dito sul riquadro: dove è sceso, lo scorrimento di partenza, se si è mosso.
    trascina: Option<(f32, f32, f32, bool)>,
    /// Il gel disegnato, rifatto solo se cambia qualcosa.
    gel: Option<(String, Image)>,
}

impl StatoEle {
    pub fn prepara(&mut self, c: &Corsa) {
        self.scelto = c.veri().next().map(|(i, _)| i).unwrap_or(0);
        self.scorri = 0.0;
        self.trascina = None;
        self.gel = None;
    }

    /// Le uscite: una alla volta. Il PNG è il gel se si guarda il gel, se no la traccia del campione.
    pub fn scelte(&self, uscita: u8, scheda: u8) -> el::Scelte {
        el::Scelte { excel: uscita == 0, pdf: uscita == 1, png: uscita == 2, png_gel: scheda == 1, png_campione: Some(self.scelto), ..Default::default() }
    }

    /// Il campione dopo o prima di quello guardato (solo i campioni veri, senza ladder).
    fn vicino(&self, c: &Corsa, avanti: bool) -> Option<usize> {
        let v: Vec<usize> = c.veri().map(|(i, _)| i).collect();
        let k = v.iter().position(|&i| i == self.scelto)?;
        if avanti {
            v.get(k + 1).copied()
        } else {
            k.checked_sub(1).and_then(|k| v.get(k).copied())
        }
    }

    pub fn giu(&mut self, x: f32, y: f32) {
        self.trascina = Some((x, y, self.scorri, false));
    }

    /// Sulla traccia il dito di lato cambia campione; sulle tabelle il dito in su e in giù le fa scorrere.
    pub fn muovi(&mut self, c: &Corsa, scheda: u8, x: f32, y: f32) -> bool {
        let Some((x0, y0, s0, mosso)) = self.trascina else { return false };
        if scheda == 0 {
            if (x - x0).abs() > 48.0 {
                if let Some(i) = self.vicino(c, x < x0) {
                    self.scelto = i;
                }
                self.trascina = Some((x, y, s0, true));
            }
            return true;
        }
        if !mosso && (y - y0).abs() < 6.0 {
            return true;
        }
        self.scorri = (s0 - (y - y0)).clamp(0.0, self.scorri_max);
        self.trascina = Some((x0, y0, s0, true));
        true
    }

    /// Vero se il dito ha fatto qualcosa (allora il sollevamento non è un tocco).
    pub fn su(&mut self) -> bool {
        self.trascina.take().is_some_and(|t| t.3)
    }
}

/// Il numero come lo scrive il motore (separatori italiani), o una lineetta.
fn opz(v: Option<f64>) -> String {
    v.map(uscite::dec).unwrap_or_else(|| "–".into())
}

impl App {
    pub(super) fn azione_ele(&mut self, az: EleAz) -> crate::ui::Effetto {
        if let Some(b) = self.banco.as_mut() {
            match az {
                EleAz::Campione(i) => b.ele.scelto = i as usize,
            }
        }
        crate::ui::Effetto::Ridisegna
    }

    pub(super) fn disegna_ele(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        let (nome, sotto) = match self.banco.as_ref().and_then(|b| b.aperto.as_ref()) {
            Some(a) => {
                let s = match self.banco.as_ref().and_then(|b| b.corsa()) {
                    Some(c) => {
                        let n = c.veri().count();
                        format!("{} · {n} {}", c.strumento.nome(), cedro::i18n::tr(if n == 1 { "campione" } else { "campioni" }))
                    }
                    None => cedro::i18n::tr_string("Elettroforesi"),
                };
                (a.nome.clone(), s)
            }
            None => ("Elettroforesi".to_string(), String::new()),
        };
        self.testata(p, w, k, &nome, &sotto, true);
        if self.attesa_o_errore(p, w, h, k, colore::ELE) {
            return;
        }
        let Some(corsa) = self.banco.as_ref().and_then(|b| b.corsa()) else { return };
        let (scheda, uscita, scelto) = self.banco.as_ref().map(|b| (b.scheda, b.uscita, b.ele.scelto)).unwrap_or((0, 0, 0));
        let mut y = TESTA + 2.0;
        y += self.schede(p, 10.0, y, &["Traccia", "Gel", "Picchi", "Campioni"], scheda) + 7.0;
        // Il pannello chiaro in fondo; il riquadro prende il resto.
        let pw = w - 16.0;
        let nota = corsa.note.first().cloned();
        let ha = nota.as_ref().map(|n| super::super::casa::telefono::altezza_a(p, &cedro::i18n::lit(n), 12.0, Weight::Semibold, pw - 22.0 - 40.0, 16.5, 0) + 15.0 + 9.0).unwrap_or(0.0);
        let ph = 11.0 + 52.0 + 9.0 + 62.0 + 9.0 + ha + 50.0 + 11.0;
        let py = h - ph - 8.0;
        let area = (8.0, y, w - 16.0, (py - 8.0 - y).max(140.0));
        if let Some(b) = self.banco.as_mut() {
            b.area = area;
        }
        p.rrect(area.0, area.1, area.2, area.3, 17.0, Some(if scheda == 1 { (0x14, 0x12, 0x1A) } else { FONDO }), Some((k.line, 1.0)));
        if corsa.veri().next().is_none() {
            p.text("Il file non ha campioni.", area.0, area.1, area.2, area.3, 14.0, Weight::Semibold, MUTO, Align::Center);
        } else {
            match scheda {
                0 => self.ele_traccia(p, &corsa, scelto, area),
                1 => self.ele_gel(p, &corsa, scelto, area),
                2 => self.ele_picchi(p, &corsa, scelto, area),
                _ => self.ele_campioni(p, &corsa, scelto, area),
            }
        }
        // Il pannello: lo strumento e il campione, le uscite, l'eventuale nota, il pulsante.
        self.pannello_chiaro(p, k, (8.0, py, pw, ph));
        let (x, iw) = (8.0 + 11.0, pw - 22.0);
        let mut yy = py + 11.0;
        yy += self.riga_strumento(p, k, x, yy, iw, &corsa, scelto) + 9.0;
        let png = if scheda == 1 { "Gel" } else { "PNG" };
        yy += self.tessere_uscita(p, k, x, yy, iw, &[(ICO_XLS, "Excel", "Campioni"), (ICO_FILE, "Rapporto", "PDF"), (ICO_IMG, "Immagine", png)], uscita, colore::ELE) + 9.0;
        if let Some(n) = &nota {
            yy += self.avviso_giallo(p, x, yy, iw, &cedro::i18n::lit(n)) + 9.0;
        }
        let (cta, ico) = match uscita {
            0 => ("Esporta in Excel", ICO_XLS),
            1 => ("Salva il rapporto PDF", ICO_FILE),
            _ if scheda == 1 => ("Salva il gel in PNG", ICO_IMG),
            _ => ("Salva la traccia in PNG", ICO_IMG),
        };
        self.pulsante_grande(p, x, yy, iw, cta, ico, colore::ELE.0);
    }

    /// «Genomic DNA · corsia A1», da dove viene, e a destra l'indice di qualità colorato.
    #[allow(clippy::too_many_arguments)]
    fn riga_strumento(&mut self, p: &mut Painter, k: &Cornice, x: f32, y: f32, w: f32, corsa: &Corsa, scelto: usize) -> f32 {
        let hh = 52.0;
        p.rrect(x, y, w, hh, 11.0, Some(k.p_alt), Some((k.p_line, 1.0)));
        icona_grad(p, x + 9.0, y + 10.0, 32.0, colore::ELE.0, colore::ELE.1, ICO_GEL);
        let c = corsa.campioni.get(scelto);
        let chip = c.and_then(|c| c.indice(corsa.indice.as_deref()).map(|q| (format!("{} {}", corsa.indice.as_deref().unwrap_or(""), uscite::indice_fmt(q)), colore_livello(el::livello(q, el::Scelte::default().soglie)))));
        let cw = chip.as_ref().map(|(t, _)| p.measure(&cedro::i18n::lit(t), 12.5, Weight::Bold) + 20.0).unwrap_or(0.0);
        let tw = w - 50.0 - cw - 14.0;
        let kit = if corsa.kit.is_empty() { corsa.strumento.breve().to_string() } else { corsa.kit.clone() };
        let titolo = match c {
            Some(c) => format!("{kit} · {} {}", cedro::i18n::tr("corsia"), c.pozzetto),
            None => kit,
        };
        let t = p.ellipsize(&cedro::i18n::lit(&titolo), 14.0, Weight::Bold, tw);
        p.text(&cedro::i18n::lit(&t), x + 50.0, y + 7.0, tw, 20.0, 14.0, Weight::Bold, k.p_ink, Align::Left);
        let s = p.ellipsize(&cedro::i18n::tr_string("Riconosciuto dal contenuto del file"), 11.5, Weight::Semibold, tw);
        p.text(&cedro::i18n::lit(&s), x + 50.0, y + 27.0, tw, 17.0, 11.5, Weight::Semibold, k.p_mut, Align::Left);
        if let Some((t, col)) = chip {
            let cx = x + w - cw - 10.0;
            p.rrect(cx, y + 13.0, cw, 26.0, 13.0, Some(col), None);
            p.text(&cedro::i18n::lit(&t), cx, y + 13.0, cw, 26.0, 12.5, Weight::Bold, BIANCO, Align::Center);
        }
        hh
    }

    /// La traccia del campione sul fondo scuro: la fluorescenza in giallo, i marker tratteggiati in rosa.
    fn ele_traccia(&mut self, p: &mut Painter, corsa: &Arc<Corsa>, scelto: usize, area: R) {
        let Some(c) = corsa.campioni.get(scelto) else { return };
        let etichetta = c.etichetta();
        let tw = area.2 * 0.56;
        let t = p.ellipsize(&cedro::i18n::lit(&etichetta), 13.5, Weight::Bold, tw);
        p.text(&cedro::i18n::lit(&t), area.0 + 11.0, area.1 + 8.0, tw, 20.0, 13.5, Weight::Bold, BIANCO, Align::Left);
        let dx = corsa.titolo();
        let d = p.ellipsize(&cedro::i18n::lit(&dx), 11.5, Weight::Semibold, area.2 - tw - 30.0);
        p.text(&cedro::i18n::lit(&d), area.0 + tw + 14.0, area.1 + 8.0, area.2 - tw - 25.0, 20.0, 11.5, Weight::Semibold, MUTO, Align::Right);
        let (l, r) = (area.0 + 12.0, area.0 + area.2 - 12.0);
        let (top, fondo) = (area.1 + 46.0, area.1 + area.3 - 46.0);
        let (pw, ph) = (r - l, (fondo - top).max(30.0));
        if !c.y.is_empty() {
            let ax = uscite::AsseX::per(corsa, true);
            let distanza = corsa.asse == Asse::Distanza;
            let xpx = |v: f64| l + ax.t(v, distanza && !ax.dimensione).clamp(-0.02, 1.02) as f32 * pw;
            let alto = c.massimo(false).max(1e-6) * 1.15;
            let ypx = |v: f64| fondo - (v / alto).clamp(0.0, 1.0) as f32 * ph;
            p.line(l, fondo, r, fondo, (0x3A, 0x2F, 0x4A), 1.0);
            // La traccia: con tanti punti si tiene il più alto di ogni mezzo punto dello schermo.
            let mut pts: Vec<(f32, f32)> = Vec::new();
            for j in 0..c.y.len() {
                let v = if ax.dimensione { c.dim.get(j).copied().filter(|d| d.is_finite()) } else { c.x.get(j).copied() };
                let Some(v) = v else { continue };
                let x = xpx(v);
                if !(l - 1.0..=r + 1.0).contains(&x) {
                    continue;
                }
                let y = ypx(c.y[j] as f64);
                match pts.last_mut() {
                    Some(u) if (u.0 - x).abs() < 0.5 => u.1 = u.1.min(y),
                    _ => pts.push((x, y)),
                }
            }
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
            if pts.len() > 1 {
                let mut riempi = tiny_skia::PathBuilder::new();
                let mut linea = tiny_skia::PathBuilder::new();
                riempi.move_to(pts[0].0, fondo);
                for (i, &(x, y)) in pts.iter().enumerate() {
                    riempi.line_to(x, y);
                    if i == 0 {
                        linea.move_to(x, y);
                    } else {
                        linea.line_to(x, y);
                    }
                }
                riempi.line_to(pts[pts.len() - 1].0, fondo);
                riempi.close();
                p.push_clip(area.0 + 1.0, area.1 + 30.0, area.2 - 2.0, area.3 - 31.0);
                if let Some(path) = riempi.finish() {
                    p.fill_path(&path, TRACCIA, 0.16, false);
                }
                if let Some(path) = linea.finish() {
                    p.stroke_path(&path, TRACCIA, 2.0);
                }
                p.pop_clip();
            }
            // I marker (tratteggiati) e il picco più alto, con le dimensioni.
            let mut scritte: Vec<(f32, f32)> = Vec::new();
            for pk in &c.picchi {
                if pk.marker == Marker::No {
                    continue;
                }
                let Some(dm) = pk.dimensione else { continue };
                let Some(v) = (if ax.dimensione { Some(dm) } else { pk.x }) else { continue };
                let x = xpx(v);
                if !(l..=r).contains(&x) {
                    continue;
                }
                let mut yy = area.1 + 34.0;
                while yy < fondo {
                    p.line(x, yy, x, (yy + 4.0).min(fondo), MARKER, 1.2);
                    yy += 7.0;
                }
                let et = format!("{} {} {}", cedro::i18n::tr(if pk.marker == Marker::Inferiore { "Marker basso" } else { "Marker alto" }), uscite::intero(dm), corsa.u_dim);
                let mw = p.measure(&cedro::i18n::lit(&et), 10.5, Weight::Bold);
                let sx = if pk.marker == Marker::Inferiore { (x + 3.0).min(r - mw) } else { (x - 3.0 - mw).max(l) };
                let sy = if scritte.iter().any(|&(a, b)| sx < b && sx + mw > a) { area.1 + 50.0 } else { area.1 + 32.0 };
                scritte.push((sx, sx + mw));
                p.text(&cedro::i18n::lit(&et), sx, sy, mw + 2.0, 14.0, 10.5, Weight::Bold, MARKER, Align::Left);
            }
            if let Some(pk) = c.picchi.iter().filter(|pk| pk.marker == Marker::No && pk.dimensione.is_some()).max_by(|a, b| a.altezza.unwrap_or(0.0).total_cmp(&b.altezza.unwrap_or(0.0))) {
                let dm = pk.dimensione.unwrap_or(0.0);
                if let Some(v) = if ax.dimensione { Some(dm) } else { pk.x } {
                    let x = xpx(v);
                    let et = format!("{} {}", uscite::intero(dm), corsa.u_dim);
                    let mw = p.measure(&cedro::i18n::lit(&et), 11.0, Weight::Bold);
                    let yv = ypx(c.alla_dimensione(dm).max(0.0)).max(top);
                    let sx = (x - mw / 2.0).clamp(l, r - mw);
                    p.text(&cedro::i18n::lit(&et), sx, yv - 17.0, mw + 2.0, 15.0, 11.0, Weight::Bold, SCRITTA, Align::Left);
                }
            }
            // Le tacche dell'asse, senza che le scritte si tocchino.
            let mut ultima = f32::NEG_INFINITY;
            let mut tacche = ax.tacche();
            if distanza && !ax.dimensione {
                tacche.reverse();
            }
            for tk in tacche {
                let x = xpx(tk);
                let et = if ax.dimensione { uscite::intero(tk) } else { uscite::dec(tk) };
                let mw = p.measure(&cedro::i18n::lit(&et), 10.0, Weight::Bold);
                let sx = (x - mw / 2.0).clamp(l, r - mw);
                if sx < ultima + 8.0 {
                    continue;
                }
                ultima = sx + mw;
                p.line(x, fondo, x, fondo + 3.0, (0x3A, 0x2F, 0x4A), 1.0);
                p.text(&cedro::i18n::lit(&et), sx, fondo + 4.0, mw + 2.0, 14.0, 10.0, Weight::Bold, MUTO, Align::Left);
            }
        } else {
            let msg = "Il file ha solo le tabelle dei picchi: la traccia è in un altro file (per TapeStation il CSV «_Electropherogram» accanto all'XML).";
            super::super::casa::telefono::testo_a(p, msg, area.0 + 16.0, area.1 + area.3 * 0.35, area.2 - 32.0, 13.0, Weight::Semibold, MUTO, 18.0, 0);
        }
        // Sotto: quale campione è, e come si cambia.
        let v: Vec<usize> = corsa.veri().map(|(i, _)| i).collect();
        let pos = v.iter().position(|&i| i == scelto).map(|k| k + 1).unwrap_or(0);
        let piede = format!("{pos} {} {} · {}", cedro::i18n::tr("di"), v.len(), cedro::i18n::tr("scorri di lato per cambiare campione"));
        p.text(&cedro::i18n::lit(&piede), area.0 + 11.0, area.1 + area.3 - 22.0, area.2 - 22.0, 16.0, 11.0, Weight::Semibold, MUTO, Align::Left);
        self.colpi.push((Forma::R((area.0, area.1 + 30.0, area.2, area.3 - 30.0)), Azione::Banco(BanAz::Grafico)));
    }

    /// Il gel virtuale, disegnato dal motore come sul computer; ogni corsia si tocca.
    fn ele_gel(&mut self, p: &mut Painter, corsa: &Arc<Corsa>, scelto: usize, area: R) {
        if !corsa.ha_traccia() {
            let msg = "Il gel si fa dalla traccia, che in questo file non c'è (per TapeStation il CSV «_Electropherogram» accanto all'XML).";
            super::super::casa::telefono::testo_a(p, msg, area.0 + 16.0, area.1 + area.3 * 0.35, area.2 - 32.0, 13.0, Weight::Semibold, MUTO, 18.0, 0);
            return;
        }
        let g = (area.0 + 4.0, area.1 + 6.0, area.2 - 8.0, area.3 - 12.0);
        let corsie = uscite::corsie(corsa);
        let chiave = format!("{:p}|{scelto}|{}|{}|{}", Arc::as_ptr(corsa), g.2, g.3, p.scale);
        let pronta = self.banco.as_ref().and_then(|b| b.ele.gel.as_ref()).is_some_and(|(k, _)| *k == chiave);
        if !pronta {
            let sc = el::Scelte::default();
            let dentro = uscite::gel_svg(corsa, &sc, &corsie, Some(scelto), g.2 as f64, g.3 as f64, false);
            let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" font-family=\"Figtree, Arial, sans-serif\">\n{dentro}</svg>\n", g.2, g.3, g.2, g.3);
            let img = cedro::citometria::grafico::pixmap_da_svg(&svg, p.scale).ok().and_then(|pm| Image::from_rgba(pm.width(), pm.height(), pm.data()));
            if let (Some(b), Some(img)) = (self.banco.as_mut(), img) {
                b.ele.gel = Some((chiave, img));
            }
        }
        if let Some((_, img)) = self.banco.as_ref().and_then(|b| b.ele.gel.as_ref()) {
            p.image(img, g.0, g.1, g.2, g.3, 12.0, Fit::Contain);
        }
        // Le corsie come le mette il motore: 52 punti a sinistra per le dimensioni, 8 a destra.
        let n = corsie.len().max(1) as f32;
        let lw = (g.2 - 52.0 - 8.0) / n;
        for (kk, &i) in corsie.iter().enumerate() {
            if corsa.campioni.get(i).is_some_and(|c| c.ladder) {
                continue;
            }
            self.colpi.push((Forma::R((g.0 + 52.0 + kk as f32 * lw, g.1, lw, g.3)), Azione::Banco(BanAz::Ele(EleAz::Campione(i as u16)))));
        }
    }

    /// I picchi del campione, come li ha trovati il software Agilent.
    fn ele_picchi(&mut self, p: &mut Painter, corsa: &Arc<Corsa>, scelto: usize, area: R) {
        let Some(c) = corsa.campioni.get(scelto) else { return };
        let t = p.ellipsize(&cedro::i18n::lit(&c.etichetta()), 13.5, Weight::Bold, area.2 - 22.0);
        p.text(&cedro::i18n::lit(&t), area.0 + 11.0, area.1 + 8.0, area.2 - 22.0, 20.0, 13.5, Weight::Bold, BIANCO, Align::Left);
        let x0 = area.0 + 10.0;
        let cw = area.2 - 20.0;
        let cols = [cw * 0.17, cw * 0.27, cw * 0.36, cw * 0.2];
        let dim = format!("{} ({})", cedro::i18n::tr("Dim."), corsa.u_dim);
        let conc = format!("{} ({})", cedro::i18n::tr("Conc."), corsa.u_conc);
        intestazione(p, x0, area.1 + 34.0, &cols, &["Picco", &dim, &conc, "%"]);
        let corpo = (area.0, area.1 + 58.0, area.2, area.3 - 58.0);
        let righe: Vec<_> = c.picchi.iter().filter(|pk| pk.dimensione.is_some()).collect();
        let rh = 32.0;
        let tot = righe.len() as f32 * rh;
        let scorri = self.banco.as_mut().map(|b| {
            b.ele.scorri_max = (tot - corpo.3 + 8.0).max(0.0);
            b.ele.scorri = b.ele.scorri.min(b.ele.scorri_max);
            b.ele.scorri
        }).unwrap_or(0.0);
        if righe.is_empty() {
            p.text("Il software non ha trovato picchi in questo campione.", corpo.0, corpo.1 + 10.0, corpo.2, 24.0, 12.5, Weight::Semibold, MUTO, Align::Center);
            return;
        }
        p.push_clip(corpo.0, corpo.1, corpo.2, corpo.3);
        let mut n = 0;
        for (j, pk) in righe.iter().enumerate() {
            let y = corpo.1 + j as f32 * rh - scorri;
            if y + rh < corpo.1 || y > corpo.1 + corpo.3 {
                if pk.marker == Marker::No {
                    n += 1;
                }
                continue;
            }
            p.fill_a(area.0 + 1.0, y, area.2 - 2.0, 1.0, BIANCO, 0.08);
            let dimero = !c.ladder && corsa.acido == el::Acido::Dna && pk.marker == Marker::No && pk.dimensione.is_some_and(|x| (120.0..=150.0).contains(&x)) && pk.percento.unwrap_or(0.0) > 5.0;
            let (nome, col) = match pk.marker {
                Marker::Inferiore => ("LM".to_string(), MARKER),
                Marker::Superiore => ("UM".to_string(), MARKER),
                Marker::No => {
                    n += 1;
                    (n.to_string(), if dimero { AMBRA } else { BIANCO })
                }
            };
            let valori = [nome, pk.dimensione.map(uscite::intero).unwrap_or_else(|| "–".into()), opz(pk.conc), opz(pk.percento)];
            let mut cx = x0;
            for (q, v) in valori.iter().enumerate() {
                let colore = if q == 0 || dimero { col } else if pk.marker != Marker::No { MUTO } else { BIANCO };
                p.text(&cedro::i18n::lit(v), cx, y, cols[q] - 4.0, rh, 12.5, Weight::Semibold, colore, Align::Left);
                cx += cols[q];
            }
        }
        p.pop_clip();
    }

    /// Tutti i campioni con la concentrazione e l'indice di qualità: una riga si tocca per guardarla.
    fn ele_campioni(&mut self, p: &mut Painter, corsa: &Arc<Corsa>, scelto: usize, area: R) {
        let x0 = area.0 + 10.0;
        let cw = area.2 - 20.0;
        let cols = [cw * 0.18, cw * 0.5, cw * 0.32];
        let ultima = corsa.indice.clone().unwrap_or_else(|| format!("{} ({})", cedro::i18n::tr("Conc."), corsa.u_conc));
        intestazione(p, x0, area.1 + 10.0, &cols, &["Corsia", "Campione", &ultima]);
        let corpo = (area.0, area.1 + 34.0, area.2, area.3 - 34.0);
        let rh = 38.0;
        let righe: Vec<(usize, &el::Campione)> = corsa.veri().collect();
        let tot = righe.len() as f32 * rh;
        let scorri = self.banco.as_mut().map(|b| {
            b.ele.scorri_max = (tot - corpo.3 + 8.0).max(0.0);
            b.ele.scorri = b.ele.scorri.min(b.ele.scorri_max);
            b.ele.scorri
        }).unwrap_or(0.0);
        let sc = el::Scelte::default();
        p.push_clip(corpo.0, corpo.1, corpo.2, corpo.3);
        for (j, (i, c)) in righe.iter().enumerate() {
            let y = corpo.1 + j as f32 * rh - scorri;
            if y + rh < corpo.1 || y > corpo.1 + corpo.3 {
                continue;
            }
            let az = Azione::Banco(BanAz::Ele(EleAz::Campione(*i as u16)));
            p.fill_a(area.0 + 1.0, y, area.2 - 2.0, 1.0, BIANCO, 0.08);
            if *i == scelto || self.premuto == Some(az) {
                p.fill_a(area.0 + 1.0, y + 1.0, area.2 - 2.0, rh - 1.0, TRACCIA, if *i == scelto { 0.14 } else { 0.08 });
            }
            p.text(&cedro::i18n::lit(&c.pozzetto), x0, y, cols[0] - 4.0, rh, 12.5, Weight::Bold, BIANCO, Align::Left);
            let nm = if c.nome.is_empty() { "—".to_string() } else { c.nome.clone() };
            let nm = p.ellipsize(&cedro::i18n::lit(&nm), 12.5, Weight::Semibold, cols[1] - 8.0);
            let avvisi = el::avvisi(c, corsa, &sc);
            p.text(&cedro::i18n::lit(&nm), x0 + cols[0], y, cols[1] - 8.0, if avvisi.is_empty() { rh } else { rh - 12.0 }, 12.5, Weight::Semibold, BIANCO, Align::Left);
            if let Some(a) = avvisi.first() {
                let a = p.ellipsize(&cedro::i18n::lit(a), 10.0, Weight::Semibold, cols[1] - 8.0);
                p.text(&cedro::i18n::lit(&a), x0 + cols[0], y + rh - 18.0, cols[1] - 8.0, 14.0, 10.0, Weight::Semibold, AMBRA, Align::Left);
            }
            let cx = x0 + cols[0] + cols[1];
            match c.indice(corsa.indice.as_deref()) {
                Some(q) => {
                    let t = uscite::indice_fmt(q);
                    let tw = p.measure(&cedro::i18n::lit(&t), 12.0, Weight::Bold) + 18.0;
                    p.rrect(cx, y + (rh - 24.0) / 2.0, tw, 24.0, 12.0, Some(colore_livello(el::livello(q, sc.soglie))), None);
                    p.text(&cedro::i18n::lit(&t), cx, y + (rh - 24.0) / 2.0, tw, 24.0, 12.0, Weight::Bold, BIANCO, Align::Center);
                }
                None => p.text(&cedro::i18n::lit(&opz(c.conc)), cx, y, cols[2], rh, 12.5, Weight::Semibold, BIANCO, Align::Left),
            }
            self.colpi.push((Forma::R((area.0, y.max(corpo.1), area.2, rh.min(corpo.1 + corpo.3 - y.max(corpo.1)).max(0.0))), az));
        }
        p.pop_clip();
    }
}

fn intestazione(p: &mut Painter, x: f32, y: f32, cols: &[f32], nomi: &[&str]) {
    let mut cx = x;
    for (w, n) in cols.iter().zip(nomi) {
        // «µ» in maiuscolo diventa la mu greca, che il carattere non ha: resta com'è.
        let t: String = cedro::i18n::tr(n).chars().map(|c| if c == 'µ' { c.to_string() } else { c.to_uppercase().to_string() }).collect();
        let t = p.ellipsize(&cedro::i18n::lit(&t), 10.5, Weight::Bold, w - 4.0);
        p.text(&cedro::i18n::lit(&t), cx, y, *w, 20.0, 10.5, Weight::Bold, MUTO, Align::Left);
        cx += w;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_scelte_seguono_uscita_scheda_e_campione() {
        let mut s = StatoEle::default();
        s.scelto = 3;
        let x = s.scelte(0, 0);
        assert!(x.excel && !x.pdf && !x.png);
        let g = s.scelte(2, 1);
        assert!(g.png && g.png_gel && !g.excel);
        let t = s.scelte(2, 0);
        assert!(t.png && !t.png_gel && t.png_campione == Some(3));
    }
}
