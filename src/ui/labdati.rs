//! Cedro 4 Labs, «Analizza citometria» e «Leggi sequenze»: lo stato delle due pagine e quello che
//! fanno i loro comandi. Le scelte valgono per tutti i file in coda (gli assi e i gate si ritrovano
//! per nome del parametro); si disegnano in `views/citometria.rs` e `views/sequenze.rs`.

use std::sync::Arc;

use super::core::R;
use super::model::{App, Lab};
use crate::citometria::{self, Asse, Fcs, Gate, Scala};
use crate::sequenze::{self, Sanger};

/// Le schede sopra un FCS.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum VistaCito {
    Dot,
    Istogramma,
    Tabella,
}

impl VistaCito {
    pub const TUTTE: [VistaCito; 3] = [VistaCito::Dot, VistaCito::Istogramma, VistaCito::Tabella];

    pub fn nome(self) -> &'static str {
        match self {
            VistaCito::Dot => "Dot plot",
            VistaCito::Istogramma => "Istogramma",
            VistaCito::Tabella => "Tabella",
        }
    }
}

/// Le schede sopra una corsa Sanger.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum VistaSeq {
    Cromatogramma,
    Sequenza,
    Qualita,
}

impl VistaSeq {
    pub const TUTTE: [VistaSeq; 3] = [VistaSeq::Cromatogramma, VistaSeq::Sequenza, VistaSeq::Qualita];

    pub fn nome(self) -> &'static str {
        match self {
            VistaSeq::Cromatogramma => "Cromatogramma",
            VistaSeq::Sequenza => "Sequenza",
            VistaSeq::Qualita => "Qualità",
        }
    }
}

/// Le uscite di un FCS.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum EsceCito {
    Excel,
    Csv,
    Grafico,
    Anonimo,
}

/// Le uscite di una corsa.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum EsceSeq {
    Fasta,
    Fastq,
    Pdf,
    Testo,
    Excel,
}

/// I comandi della pagina della citometria.
#[derive(Clone, PartialEq, Debug)]
pub enum CitoAct {
    Vista(VistaCito),
    /// Apre l'elenco dei parametri: 0 l'asse X, 1 l'asse Y, 2 il parametro dell'istogramma.
    MenuAsse(u8),
    Asse(u8, usize),
    /// Scambia X e Y.
    Scambia,
    Scala(Scala),
    /// Il riquadro del grafico: si preme e si trascina per disegnare un gate (`HitKind::Slider`).
    Piano,
    /// Si guardano gli eventi di un gate (o tutti): i gate nuovi nascono dentro di lui.
    Mostra(Option<usize>),
    TogliGate(usize),
    Esce(EsceCito),
    Compensa,
    /// Escono solo gli eventi del gate che si guarda.
    SoloGate(bool),
}

/// I comandi della pagina delle sequenze.
#[derive(Clone, PartialEq, Debug)]
pub enum SeqAct {
    Vista(VistaSeq),
    Esce(EsceSeq),
    Taglia,
    Inverso,
    /// La striscia di tutta la corsa sotto il cromatogramma: si preme e si trascina (`HitKind::Slider`).
    Panoramica,
    /// Avanti (1) o indietro (-1) di una schermata.
    Passo(i32),
}

/// Lo stato della citometria: le scelte comuni a tutti i file (uscite, assi per nome, gate).
#[derive(Clone, Debug)]
pub struct Cito {
    pub scelte: citometria::Scelte,
    pub vista: VistaCito,
    /// Il parametro dell'istogramma (per nome; vuoto = l'asse X).
    pub hist: String,
    /// Il gate di cui si guardano gli eventi (None = tutti).
    pub mostra: Option<usize>,
    /// Il rettangolo che si sta disegnando: da dove si è partiti a dove si è, in valori veri.
    pub trascina: Option<((f64, f64), (f64, f64))>,
}

impl Default for Cito {
    fn default() -> Cito {
        Cito { scelte: citometria::Scelte::default(), vista: VistaCito::Dot, hist: String::new(), mostra: None, trascina: None }
    }
}

/// Lo stato delle sequenze.
#[derive(Clone, Debug)]
pub struct Seq {
    pub scelte: sequenze::Scelte,
    pub vista: VistaSeq,
    /// Dove sta il centro della finestra sul cromatogramma, da 0 (inizio della corsa) a 1 (fine).
    pub centro: f32,
    /// Il file a cui si riferisce `centro`: un'altra corsa riparte dall'inizio.
    pub file: Option<std::path::PathBuf>,
}

impl Default for Seq {
    fn default() -> Seq {
        Seq { scelte: sequenze::Scelte::default(), vista: VistaSeq::Cromatogramma, centro: 0.0, file: None }
    }
}

/// Quante basi si vedono per schermata sul cromatogramma, in una larghezza `w`.
pub fn basi_per_vista(w: f32) -> usize {
    ((w / 13.0).floor() as usize).max(20)
}

impl App {
    /// Il file in evidenza, se è un FCS letto e la pagina è «Analizza citometria».
    pub fn cito_corrente(&self) -> Option<(usize, Arc<Fcs>)> {
        if self.lab != Lab::Citometria {
            return None;
        }
        let vis = self.visible();
        let i = self.selected.filter(|i| vis.contains(i)).or(vis.first().copied())?;
        Some((i, self.media_of(&self.files[i].path)?.citometria.clone()?))
    }

    /// Il file in evidenza, se è una corsa Sanger letta e la pagina è «Leggi sequenze».
    pub fn seq_corrente(&self) -> Option<(usize, Arc<Sanger>)> {
        if self.lab != Lab::Sequenze {
            return None;
        }
        let vis = self.visible();
        let i = self.selected.filter(|i| vis.contains(i)).or(vis.first().copied())?;
        Some((i, self.media_of(&self.files[i].path)?.sequenza.clone()?))
    }

    /// Le scelte della citometria come partono verso il motore: «solo il gate» vuol dire quello che si guarda.
    pub fn cito_scelte_comuni(&self) -> citometria::Scelte {
        let mut s = self.cito.scelte.clone();
        s.gate_eventi = if s.solo_gate { self.cito.mostra.filter(|&g| g < s.gate.len()) } else { None };
        s.solo_gate = s.gate_eventi.is_some();
        s
    }

    /// Le scelte della citometria per un file: assi e gate ritrovati per nome.
    pub fn cito_scelte_per(&self, f: &Fcs) -> citometria::Scelte {
        self.cito_scelte_comuni().per_file(f)
    }

    /// Il parametro dell'istogramma nel file.
    pub fn cito_hist(&self, f: &Fcs) -> usize {
        let s = self.cito.scelte.per_file(f);
        if self.cito.hist.is_empty() {
            return s.px;
        }
        f.parametri.iter().position(|p| p.nome == self.cito.hist).unwrap_or(s.px)
    }

    /// Il punto del grafico sotto il mouse, in valori veri (`r` è il riquadro del grafico).
    pub fn cito_punto(&self, r: R, x: f32, y: f32) -> Option<(f64, f64)> {
        let (_, f) = self.cito_corrente()?;
        let s = self.cito.scelte.per_file(&f);
        if r.2 <= 0.0 || r.3 <= 0.0 {
            return None;
        }
        let ax = Asse::per(&f, s.px, s.scala);
        let ay = Asse::per(&f, s.py, s.scala);
        let tx = ((x - r.0) / r.2).clamp(0.0, 1.0) as f64;
        let ty = (1.0 - (y - r.1) / r.3).clamp(0.0, 1.0) as f64;
        Some((ax.valore(tx), ay.valore(ty)))
    }

    pub fn cito_premi(&mut self, p: (f64, f64)) {
        self.cito.trascina = Some((p, p));
    }

    pub fn cito_muovi(&mut self, p: (f64, f64)) {
        if let Some((a, _)) = self.cito.trascina {
            self.cito.trascina = Some((a, p));
        }
    }

    /// Lasciato il mouse: se il rettangolo non è un clic fermo diventa un gate (P1, P2… come nei citometri).
    pub fn cito_rilascia(&mut self) {
        let Some((a, b)) = self.cito.trascina.take() else { return };
        let Some((_, f)) = self.cito_corrente() else { return };
        let s = self.cito.scelte.per_file(&f);
        let ax = Asse::per(&f, s.px, s.scala);
        let ay = Asse::per(&f, s.py, s.scala);
        // Un rettangolo più piccolo dell'1% del grafico è un clic, non un gate.
        if (ax.pos(a.0) - ax.pos(b.0)).abs() < 0.01 || (ay.pos(a.1) - ay.pos(b.1)).abs() < 0.01 {
            return;
        }
        let mut n = self.cito.scelte.gate.len() + 1;
        while self.cito.scelte.gate.iter().any(|g| g.nome == format!("P{n}")) {
            n += 1;
        }
        let g = Gate {
            nome: format!("P{n}"),
            px: s.px,
            py: s.py,
            nx: f.parametri[s.px].nome.clone(),
            ny: f.parametri[s.py].nome.clone(),
            x0: a.0.min(b.0),
            x1: a.0.max(b.0),
            y0: a.1.min(b.1),
            y1: a.1.max(b.1),
            dentro: self.cito.mostra,
        };
        self.cito.scelte.gate.push(g);
    }

    pub fn cito_act(&mut self, a: CitoAct) {
        let corrente = self.cito_corrente();
        match a {
            CitoAct::Vista(v) => self.cito.vista = v,
            CitoAct::MenuAsse(_) | CitoAct::Piano => {}
            CitoAct::Asse(k, p) => {
                let Some((_, f)) = corrente else { return };
                let Some(par) = f.parametri.get(p) else { return };
                let s = &mut self.cito.scelte;
                match k {
                    0 => {
                        s.px = p;
                        s.nx = par.nome.clone();
                    }
                    1 => {
                        s.py = p;
                        s.ny = par.nome.clone();
                    }
                    _ => self.cito.hist = par.nome.clone(),
                }
                // Gli assi del file che si guarda restano scritti per nome anche se se ne cambia uno solo.
                let r = self.cito.scelte.per_file(&f);
                let s = &mut self.cito.scelte;
                if s.nx.is_empty() {
                    s.nx = f.parametri[r.px].nome.clone();
                }
                if s.ny.is_empty() {
                    s.ny = f.parametri[r.py].nome.clone();
                }
            }
            CitoAct::Scambia => {
                let Some((_, f)) = corrente else { return };
                let r = self.cito.scelte.per_file(&f);
                let s = &mut self.cito.scelte;
                s.nx = f.parametri[r.py].nome.clone();
                s.ny = f.parametri[r.px].nome.clone();
                (s.px, s.py) = (r.py, r.px);
            }
            CitoAct::Scala(sc) => self.cito.scelte.scala = sc,
            CitoAct::Mostra(g) => self.cito.mostra = g.filter(|&g| g < self.cito.scelte.gate.len()),
            CitoAct::TogliGate(g) => {
                if g >= self.cito.scelte.gate.len() {
                    return;
                }
                // Con lui vanno via i gate disegnati dentro di lui; gli altri si rinumerano.
                let mut via = vec![false; self.cito.scelte.gate.len()];
                via[g] = true;
                for i in 0..via.len() {
                    if let Some(p) = self.cito.scelte.gate[i].dentro {
                        if via[p] {
                            via[i] = true;
                        }
                    }
                }
                let mut nuovo: Vec<Option<usize>> = Vec::new();
                let mut tenuti: Vec<Gate> = Vec::new();
                for (i, gate) in self.cito.scelte.gate.iter().enumerate() {
                    if via[i] {
                        nuovo.push(None);
                    } else {
                        nuovo.push(Some(tenuti.len()));
                        let mut gate = gate.clone();
                        gate.dentro = gate.dentro.and_then(|p| nuovo[p]);
                        tenuti.push(gate);
                    }
                }
                self.cito.scelte.gate = tenuti;
                self.cito.mostra = self.cito.mostra.and_then(|m| nuovo.get(m).copied().flatten());
            }
            CitoAct::Esce(u) => {
                let s = &mut self.cito.scelte;
                match u {
                    EsceCito::Excel => s.excel = !s.excel,
                    EsceCito::Csv => s.csv = !s.csv,
                    EsceCito::Grafico => s.grafico = !s.grafico,
                    EsceCito::Anonimo => s.anonimo = !s.anonimo,
                }
            }
            CitoAct::Compensa => self.cito.scelte.compensa = !self.cito.scelte.compensa,
            CitoAct::SoloGate(on) => self.cito.scelte.solo_gate = on,
        }
    }

    pub fn seq_act(&mut self, a: SeqAct) {
        match a {
            SeqAct::Vista(v) => self.seq.vista = v,
            SeqAct::Esce(u) => {
                let s = &mut self.seq.scelte;
                match u {
                    EsceSeq::Fasta => s.fasta = !s.fasta,
                    EsceSeq::Fastq => s.fastq = !s.fastq,
                    EsceSeq::Pdf => s.pdf = !s.pdf,
                    EsceSeq::Testo => s.testo = !s.testo,
                    EsceSeq::Excel => s.excel = !s.excel,
                }
            }
            SeqAct::Taglia => self.seq.scelte.taglia = !self.seq.scelte.taglia,
            SeqAct::Inverso => self.seq.scelte.inverso = !self.seq.scelte.inverso,
            SeqAct::Panoramica => {}
            SeqAct::Passo(d) => {
                let Some((i, s)) = self.seq_corrente() else { return };
                let n = s.len().max(1) as f32;
                // Una schermata è circa 90 basi: si va avanti di poco meno, così si ritrova dove si era.
                self.seq.centro = (self.seq_centro() + d as f32 * 80.0 / n).clamp(0.0, 1.0);
                self.seq.file = Some(self.files[i].path.clone());
            }
        }
    }

    /// La striscia di tutta la corsa: dove si preme (o si trascina) va il centro della finestra.
    pub fn seq_panoramica(&mut self, frac: f32) {
        self.seq.centro = frac.clamp(0.0, 1.0);
        self.seq.file = self.seq_corrente().map(|(i, _)| self.files[i].path.clone());
    }

    /// Dove sta la finestra sul cromatogramma della corsa che si guarda (all'inizio se è un'altra corsa).
    pub fn seq_centro(&self) -> f32 {
        match self.seq_corrente() {
            Some((i, _)) if self.seq.file.as_ref() == Some(&self.files[i].path) => self.seq.centro,
            _ => 0.0,
        }
    }

    /// Una chiave che cambia quando cambia quello che esce dai file di questa pagina.
    pub fn labdati_chiave(&self) -> String {
        match self.lab {
            Lab::Citometria => format!("{:?}|{:?}", self.cito.scelte, self.cito.mostra),
            Lab::Sequenze => format!("{:?}", self.seq.scelte),
            _ => String::new(),
        }
    }
}

/// La scala dell'asse scelta, per i pulsanti.
pub fn scale() -> [(Scala, &'static str); 2] {
    [(Scala::Logaritmica, "Logaritmica"), (Scala::Biesponenziale, "Biesponenziale")]
}
