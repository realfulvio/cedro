//! Sequenze sul telefono: il cromatogramma di una corsa Sanger (AB1, SCF) a quattro colori con la qualità
//! a barre, che scorre con un dito e si allarga con due. Si esporta FASTA, FASTQ o il PNG della traccia con
//! l'azione «sequenze» del motore, o si copia la sequenza negli appunti.

use std::sync::Arc;

use cedro::sequenze::{self, grafico, Sanger, Scelte};
use cedro::ui::gfx::{Align, Painter, Weight};
use cedro::ui::theme::mix;

use super::{colore, intero, BanAz, Cornice, Rgb, BIANCO, ICO_COPIA, ICO_IMG, ICO_SALVA, ICO_SEQ, TESTA};
use crate::ui::{App, Azione, Forma, R};

const FONDO: Rgb = (0x0E, 0x0A, 0x14);
const MUTO: Rgb = (0x9F, 0x93, 0xB4);
const Q_BUONA: Rgb = (0x3D, 0xCB, 0x8A);
const Q_MEDIA: Rgb = (0xF2, 0xC0, 0x4B);
const Q_BASSA: Rgb = (0xFF, 0x6B, 0x78);

/// I colori delle basi sul fondo scuro (come l'anteprima: G chiaro invece che nero).
fn colore_base(b: u8) -> Rgb {
    match b.to_ascii_uppercase() {
        b'A' => (0x3D, 0xCB, 0x8A),
        b'C' => (0x4C, 0x9B, 0xF5),
        b'G' => (0xE8, 0xE2, 0xF0),
        b'T' | b'U' => (0xFF, 0x6B, 0x78),
        _ => MUTO,
    }
}

#[derive(Default)]
pub struct StatoSeq {
    /// Il primo campione mostrato e quanti campioni stanno nella larghezza.
    pub inizio: f64,
    pub larghi: f64,
    /// Il tratto buono (sopra Q20) e la scala verticale.
    pub taglio: (usize, usize),
    pub alto: f64,
    trascina: Option<(f32, f64, bool)>,
    pizzico: Option<(f32, f64, f64, f64)>,
}

impl StatoSeq {
    pub fn prepara(&mut self, s: &Sanger) {
        self.taglio = s.taglio(sequenze::SOGLIA_Q20);
        self.alto = grafico::altezza(s, self.taglio);
        // Come l'anteprima: ventidue basi nella larghezza, dall'inizio della corsa.
        let n = s.len().min(22);
        self.inizio = grafico::bordo(s, 0);
        self.larghi = (grafico::bordo(s, n) - self.inizio).max(20.0);
        self.trascina = None;
        self.pizzico = None;
    }

    pub fn scelte(&self, uscita: u8) -> Scelte {
        Scelte { fasta: uscita == 0, fastq: uscita == 1, png: uscita == 2, ..Default::default() }
    }

    fn limita(&mut self, s: &Sanger) {
        let tot = s.campioni().max(1) as f64;
        self.larghi = self.larghi.clamp(40.0, tot.max(40.0));
        self.inizio = self.inizio.clamp(0.0, (tot - self.larghi).max(0.0));
    }

    pub fn giu(&mut self, x: f32) {
        self.trascina = Some((x, self.inizio, false));
    }

    pub fn muovi(&mut self, s: &Sanger, x: f32, area: R) -> bool {
        if self.pizzico.is_some() {
            return true;
        }
        let Some((x0, i0, mosso)) = self.trascina else { return false };
        if !mosso && (x - x0).abs() < 6.0 {
            return true;
        }
        let per_punto = self.larghi / (area.2 - 16.0).max(1.0) as f64;
        self.inizio = i0 - (x - x0) as f64 * per_punto;
        self.trascina = Some((x0, i0, true));
        self.limita(s);
        true
    }

    pub fn su(&mut self) -> bool {
        let fatto = self.trascina.take().is_some() | self.pizzico.is_some();
        fatto
    }

    /// Due dita: la distanza orizzontale allarga o stringe, il punto in mezzo resta sotto le dita.
    pub fn pizzico(&mut self, s: &Sanger, a: (f32, f32), b: (f32, f32), fine: bool, area: R) {
        if fine {
            self.pizzico = None;
            self.trascina = None;
            return;
        }
        let d = (a.0 - b.0).abs().max(30.0);
        let m = (a.0 + b.0) / 2.0;
        let per_punto = self.larghi / (area.2 - 16.0).max(1.0) as f64;
        match self.pizzico {
            None => {
                let sotto = self.inizio + (m - area.0 - 8.0) as f64 * per_punto;
                self.pizzico = Some((d, self.larghi, sotto, (m - area.0 - 8.0) as f64));
                self.trascina = None;
            }
            Some((d0, l0, sotto, _)) => {
                self.larghi = l0 * (d0 / d) as f64;
                self.limita(s);
                let per_punto = self.larghi / (area.2 - 16.0).max(1.0) as f64;
                self.inizio = sotto - (m - area.0 - 8.0) as f64 * per_punto;
                self.limita(s);
            }
        }
    }
}

impl App {
    pub(super) fn disegna_seq(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        let (nome, sotto) = match self.banco.as_ref().and_then(|b| b.aperto.as_ref()) {
            Some(a) => {
                let s = match self.banco.as_ref().and_then(|b| b.sanger()) {
                    Some(s) => {
                        let t = self.banco.as_ref().map(|b| b.seq.taglio).unwrap_or((0, 0));
                        let chi = [s.formato.as_str(), s.strumento.as_str()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
                        let buone = format!("{} {}", intero(t.1.saturating_sub(t.0)), cedro::i18n::tr("basi buone"));
                        if chi.is_empty() { buone } else { format!("{chi} · {buone}") }
                    }
                    None => cedro::i18n::tr_string("Sequenza"),
                };
                (a.nome.clone(), s)
            }
            None => ("Sequenze".to_string(), String::new()),
        };
        self.testata(p, w, k, &nome, &sotto, true);
        if self.attesa_o_errore(p, w, h, k, colore::SEQ) {
            return;
        }
        let Some(s) = self.banco.as_ref().and_then(|b| b.sanger()) else { return };
        let pw = w - 16.0;
        let ph = 11.0 + 48.0 + 9.0 + 62.0 + 9.0 + 50.0 + 11.0;
        let py = h - ph - 8.0;
        let area = (8.0, TESTA + 2.0, w - 16.0, (py - 8.0 - TESTA - 2.0).max(140.0));
        if let Some(b) = self.banco.as_mut() {
            b.area = area;
        }
        p.rrect(area.0, area.1, area.2, area.3, 17.0, Some(FONDO), Some((k.line, 1.0)));
        self.cromatogramma(p, &s, area);
        // Il pannello.
        self.pannello_chiaro(p, k, (8.0, py, pw, ph));
        let (x, iw) = (8.0 + 11.0, pw - 22.0);
        let mut yy = py + 11.0;
        let (taglio, uscita) = self.banco.as_ref().map(|b| (b.seq.taglio, b.uscita)).unwrap_or(((0, 0), 0));
        let q = if s.ha_qualita { format!("Q{}", s.qualita_media(taglio.0, taglio.1).round() as u32) } else { "—".into() };
        let buone = format!("{} / {}", intero(taglio.1.saturating_sub(taglio.0)), intero(s.len()));
        yy += self.coppia_valori(p, k, x, yy, iw, ("Qualità media", &q), ("Basi buone", &buone)) + 9.0;
        yy += self.tessere_uscita(p, k, x, yy, iw, &[(ICO_SEQ, "FASTA", "sequenza"), (ICO_SEQ, "FASTQ", "con qualità"), (ICO_IMG, "PNG", "traccia"), (ICO_COPIA, "Copia", "sequenza")], uscita, colore::SEQ) + 9.0;
        let (cta, ico) = match uscita {
            0 => ("Salva il FASTA", ICO_SALVA),
            1 => ("Salva il FASTQ", ICO_SALVA),
            2 => ("Salva il PNG", ICO_SALVA),
            _ => ("Copia la sequenza", ICO_COPIA),
        };
        self.pulsante_grande(p, x, yy, iw, cta, ico, colore::SEQ.0);
    }

    fn cromatogramma(&mut self, p: &mut Painter, s: &Arc<Sanger>, area: R) {
        let Some(b) = self.banco.as_mut() else { return };
        b.seq.limita(s);
        let st = &b.seq;
        let (c0, larghi, taglio, alto) = (st.inizio, st.larghi, st.taglio, st.alto.max(1.0));
        let n = s.len();
        let x0 = area.0 + 8.0;
        let cw = area.2 - 16.0;
        let xc = |cmp: f64| x0 + ((cmp - c0) / larghi) as f32 * cw;
        // Le basi visibili: quelle con il picco dentro la finestra.
        let prima = s.picchi.iter().position(|&pk| pk as f64 >= c0).unwrap_or(n);
        let dopo = s.picchi.iter().position(|&pk| pk as f64 > c0 + larghi).unwrap_or(n);
        p.text("Cromatogramma", area.0 + 11.0, area.1 + 8.0, area.2 * 0.5, 20.0, 13.5, Weight::Bold, BIANCO, Align::Left);
        let quali = if dopo > prima { format!("{} {}–{} {} {}", cedro::i18n::tr("basi"), prima + 1, dopo, cedro::i18n::tr("di"), intero(n)) } else { String::new() };
        p.text(&cedro::i18n::lit(&quali), area.0 + area.2 * 0.4, area.1 + 8.0, area.2 * 0.6 - 11.0, 20.0, 12.0, Weight::Bold, (0xD9, 0xD0, 0xE6), Align::Right);
        let yb = area.1 + 36.0;
        let hq = if s.ha_qualita { 20.0 } else { 0.0 };
        let yq = yb + 26.0;
        let tt = yq + hq + 10.0;
        let fondo = area.1 + area.3 - 42.0;
        let ht = (fondo - tt).max(30.0);
        p.push_clip(area.0 + 1.0, area.1 + 30.0, area.2 - 2.0, area.3 - 31.0);
        // Le estremità sotto Q20, in grigio.
        for (ga, gb) in [(0usize, taglio.0.min(n)), (taglio.1.max(taglio.0).min(n), n)] {
            if gb > ga {
                let (xa, xb) = (xc(grafico::bordo(s, ga)), xc(grafico::bordo(s, gb)));
                if xb > area.0 && xa < area.0 + area.2 {
                    p.fill_a(xa, area.1 + 30.0, xb - xa, area.3, BIANCO, 0.05);
                }
            }
        }
        // Le basi e la qualità a barre.
        let passo = cw / (dopo.saturating_sub(prima).max(1) as f32);
        let lettere = passo >= 9.0;
        for i in prima.saturating_sub(1)..(dopo + 1).min(n) {
            let xp = xc(s.picchi[i] as f64);
            let b = s.basi[i];
            let fuori = i < taglio.0 || i >= taglio.1;
            let col = if fuori { mix(colore_base(b), FONDO, 0.5) } else { colore_base(b) };
            if lettere {
                p.text(&(b as char).to_string(), xp - 10.0, yb, 20.0, 22.0, if passo > 13.0 { 15.0 } else { 12.0 }, Weight::Bold, col, Align::Center);
            }
            if s.ha_qualita {
                let q = *s.qualita.get(i).unwrap_or(&0) as f32;
                let hh = hq * (q.min(50.0) / 50.0).max(0.12);
                let qc = if q >= 30.0 { Q_BUONA } else if q >= 20.0 { Q_MEDIA } else { Q_BASSA };
                let bw = (passo * 0.62).clamp(1.0, 10.0);
                p.rrect(xp - bw / 2.0, yq + hq - hh, bw, hh, (bw * 0.25).min(2.0), Some(qc), None);
            }
            if (i + 1) % 10 == 0 && passo * 10.0 > 40.0 {
                p.text(&(i + 1).to_string(), xp - 20.0, fondo + 3.0, 40.0, 14.0, 9.5, Weight::Semibold, MUTO, Align::Center);
            }
        }
        // Le tracce.
        let ca = c0.floor().max(0.0) as usize;
        let cb = ((c0 + larghi).ceil() as usize + 2).min(s.campioni());
        for kk in [2usize, 0, 1, 3] {
            let t = &s.tracce[kk];
            if t.is_empty() || ca >= cb.min(t.len()) {
                continue;
            }
            let col = colore_base(sequenze::BASI[kk]);
            let mut pb = tiny_skia::PathBuilder::new();
            // Con tanti campioni per punto si prende il massimo di ogni colonna: la traccia non sfarfalla.
            let per_px = (cb - ca) as f32 / cw;
            let passo_c = if per_px > 1.5 { per_px.floor() as usize } else { 1 };
            let mut i = ca;
            let mut primo = true;
            while i < cb.min(t.len()) {
                let fine = (i + passo_c).min(t.len());
                let v = t[i..fine].iter().copied().max().unwrap_or(0) as f64;
                let y = fondo - (v / alto).min(1.0) as f32 * ht;
                let x = xc(i as f64);
                if primo {
                    pb.move_to(x, y);
                    primo = false;
                } else {
                    pb.line_to(x, y);
                }
                i += passo_c;
            }
            if let Some(path) = pb.finish() {
                p.stroke_path(&path, col, 1.6);
            }
        }
        p.pop_clip();
        p.line(area.0 + 8.0, fondo, area.0 + area.2 - 8.0, fondo, (0x3A, 0x2F, 0x4A), 1.0);
        p.text("Scorri con un dito · due dita per allargare", area.0 + 11.0, area.1 + area.3 - 22.0, area.2 - 22.0, 16.0, 11.0, Weight::Semibold, MUTO, Align::Left);
        // Sotto il disegno, la barra di dove si è nella corsa.
        let tot = s.campioni().max(1) as f32;
        let bx = area.0 + area.2 * 0.62;
        let bw = area.2 * 0.38 - 12.0;
        let by = area.1 + area.3 - 15.0;
        p.rrect_a(bx, by, bw, 4.0, 2.0, BIANCO, 0.12);
        p.rrect(bx + bw * (c0 as f32 / tot), by, (bw * (larghi as f32 / tot)).max(6.0), 4.0, 2.0, Some(colore::SEQ.1), None);
        self.colpi.push((Forma::R((area.0, area.1 + 30.0, area.2, area.3 - 30.0)), Azione::Banco(BanAz::Grafico)));
    }
}
