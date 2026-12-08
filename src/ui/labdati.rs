//! Cedro 4 Labs, «Analizza citometria» e «Leggi sequenze»: lo stato delle due pagine e quello che
//! fanno i loro comandi. Le scelte valgono per tutti i file in coda (gli assi e i gate si ritrovano
//! per nome del parametro); si disegnano in `views/citometria.rs` e `views/sequenze.rs`.

use std::sync::Arc;

use super::core::R;
use super::model::{App, Lab};
use crate::citometria::{self, Asse, Fcs, Gate, Scala};
use crate::elettroforesi::{self as el, Corsa};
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

/// Le schede sopra una corsa di elettroforesi.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum VistaElet {
    Elettroferogramma,
    Gel,
    Picchi,
    Campioni,
    Strumento,
}

impl VistaElet {
    pub const TUTTE: [VistaElet; 5] = [VistaElet::Elettroferogramma, VistaElet::Gel, VistaElet::Picchi, VistaElet::Campioni, VistaElet::Strumento];

    pub fn nome(self) -> &'static str {
        match self {
            VistaElet::Elettroferogramma => "Elettroferogramma",
            VistaElet::Gel => "Gel",
            VistaElet::Picchi => "Picchi",
            VistaElet::Campioni => "Campioni",
            VistaElet::Strumento => "Strumento",
        }
    }
}

/// Le uscite di una corsa di elettroforesi.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum EsceElet {
    Excel,
    Pdf,
    Png,
    Csv,
    Asm,
}

/// I comandi della pagina dell'elettroforesi.
#[derive(Clone, PartialEq, Debug)]
pub enum EletAct {
    Vista(VistaElet),
    /// Il campione che si guarda (indice nella corsa).
    Campione(usize),
    Sovrapponi,
    Esce(EsceElet),
    /// L'asse orizzontale in dimensione (true) o nel tempo di migrazione.
    AsseDimensione(bool),
    /// Nel PDF i campioni sovrapposti (true) o uno per pagina.
    PdfSovrapposti(bool),
    Marker,
    GelAccanto,
    SegnaSotto,
    Dimero,
    Controlla,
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
    /// Annulla (`true`) o ripeti l'ultimo gate disegnato o tolto.
    Annulla(bool),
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
    /// Annulla e ripeti dei gate: com'erano prima (e quale si guardava) e quelli annullati.
    pub storia: (Vec<(Vec<Gate>, Option<usize>)>, Vec<(Vec<Gate>, Option<usize>)>),
}

impl Default for Cito {
    fn default() -> Cito {
        Cito { scelte: citometria::Scelte::default(), vista: VistaCito::Dot, hist: String::new(), mostra: None, trascina: None, storia: (Vec::new(), Vec::new()) }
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

/// Le annotazioni di QuPath sui vetrini: che cosa esce in più (misure, ritagli, GeoJSON, regioni
/// dentro l'OME-TIFF) e le classi spente (quelle che non si usano).
#[derive(Clone, Debug)]
pub struct Qp {
    pub uscite: [bool; 4],
    pub spente: std::collections::BTreeSet<String>,
}

impl Default for Qp {
    fn default() -> Qp {
        Qp { uscite: [true, false, false, false], spente: Default::default() }
    }
}

/// I comandi delle annotazioni di QuPath.
#[derive(Clone, PartialEq, Debug)]
pub enum QpAct {
    /// 0 misure, 1 ritagli, 2 GeoJSON, 3 regioni dentro l'OME-TIFF.
    Uscita(u8),
    Classe(String),
    /// Sceglie a mano il .geojson del vetrino in evidenza.
    Abbina,
    /// Toglie l'abbinamento fatto a mano.
    Separa,
}

/// Lo stato dell'elettroforesi: le scelte comuni a tutte le corse e il campione che si guarda.
#[derive(Clone, Debug)]
pub struct Elet {
    pub scelte: el::Scelte,
    pub vista: VistaElet,
    /// Il campione che si guarda (indice nella corsa) e la corsa a cui si riferisce: un'altra corsa riparte dal primo.
    pub campione: usize,
    pub file: Option<std::path::PathBuf>,
    /// Tutti i campioni sovrapposti nell'elettroferogramma.
    pub sovrapponi: bool,
    /// Quello che si è scritto nei campi: la regione («200–700») e le soglie (verde da, giallo da).
    pub testo_regione: String,
    pub testo_verde: String,
    pub testo_giallo: String,
}

impl Default for Elet {
    fn default() -> Elet {
        let scelte = el::Scelte::default();
        let (v, g) = scelte.soglie;
        Elet { scelte, vista: VistaElet::Elettroferogramma, campione: 0, file: None, sovrapponi: false, testo_regione: String::new(), testo_verde: numero_breve(v), testo_giallo: numero_breve(g) }
    }
}

fn numero_breve(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}").replace('.', ",")
    }
}

fn leggi_numero(t: &str) -> Option<f64> {
    let t = t.trim().replace(' ', "");
    // «7,5» e «7.5» sono sette e mezzo; «1.000» e «1.000,5» hanno il punto delle migliaia.
    let t = if t.contains(',') {
        t.replace('.', "").replace(',', ".")
    } else if t.contains('.') && t.split('.').skip(1).all(|g| g.len() == 3) {
        t.replace('.', "")
    } else {
        t
    };
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// «200–700», «200-700», «200 a 700»: la regione, con il più piccolo per primo. Vuoto o sbagliato: nessuna.
pub fn leggi_regione(t: &str) -> Option<(f64, f64)> {
    let t = t.trim().trim_end_matches(|c: char| c.is_alphabetic() || c.is_whitespace());
    let parti: Vec<&str> = t.split(['–', '-', '—', '/', ';']).map(str::trim).filter(|p| !p.is_empty()).collect();
    let parti: Vec<&str> = if parti.len() == 2 { parti } else { t.split(" a ").map(str::trim).filter(|p| !p.is_empty()).collect() };
    let [a, b] = parti[..] else { return None };
    let (a, b) = (leggi_numero(a.trim_end_matches(|c: char| c.is_alphabetic() || c.is_whitespace()))?, leggi_numero(b)?);
    (a > 0.0 && b > 0.0 && a != b).then(|| (a.min(b), a.max(b)))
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

    /// Le classi accese da passare al motore (None: tutte).
    pub fn qp_classi(&self) -> Option<Vec<String>> {
        if self.qp.spente.is_empty() {
            return None;
        }
        let mut v: Vec<String> = Vec::new();
        for f in &self.files {
            if let Some(a) = self.media_of(&f.path).and_then(|m| m.annotazioni.as_ref()) {
                for c in a.classi(None) {
                    if !self.qp.spente.contains(&c.nome) && !v.contains(&c.nome) {
                        v.push(c.nome);
                    }
                }
            }
        }
        // Tutte spente: una classe che non c'è, così non esce niente invece di tutto.
        if v.is_empty() {
            v.push("\u{0}".into());
        }
        Some(v)
    }

    /// Il vetrino in evidenza, con le sue annotazioni se ne ha.
    pub fn qp_vetrino(&self) -> Option<(usize, Option<Arc<crate::qupath::Annotazioni>>)> {
        let vis = self.visible();
        let i = self.selected.filter(|i| vis.contains(i)).or(vis.first().copied())?;
        let m = self.media_of(&self.files[i].path)?;
        m.slide.as_ref()?;
        Some((i, m.annotazioni.clone()))
    }

    pub fn qp_act(&mut self, a: QpAct) {
        match a {
            QpAct::Uscita(k) => {
                if let Some(u) = self.qp.uscite.get_mut(k as usize) {
                    *u = !*u;
                }
            }
            QpAct::Classe(c) => {
                if !self.qp.spente.remove(&c) {
                    self.qp.spente.insert(c);
                }
            }
            QpAct::Abbina => {}
            QpAct::Separa => {
                if let Some((i, _)) = self.qp_vetrino() {
                    let p = self.files[i].path.clone();
                    crate::qupath::separa(&p);
                    self.loader.request(&p);
                }
            }
        }
    }

    /// I .geojson arrivati con i file: ognuno va al vetrino con lo stesso nome, o a quello in evidenza
    /// (o all'unico in coda). Restituisce quanti se ne sono abbinati.
    pub fn qp_abbina_file(&mut self, geo: &[std::path::PathBuf]) -> usize {
        let vetrini: Vec<std::path::PathBuf> = self.files.iter().filter(|f| self.media_of(&f.path).is_some_and(|m| m.slide.is_some()) || crate::svs::is_slide(&f.path)).map(|f| f.path.clone()).collect();
        let scelto = self.qp_vetrino().map(|(i, _)| self.files[i].path.clone()).or_else(|| (vetrini.len() == 1).then(|| vetrini[0].clone()));
        let mut n = 0;
        for g in geo {
            let radice = |p: &std::path::Path| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default().split('.').next().unwrap_or("").to_string();
            let per_nome = vetrini.iter().find(|v| radice(v) == radice(g)).cloned();
            let Some(v) = per_nome.or_else(|| scelto.clone()) else { continue };
            crate::qupath::abbina(&v, g);
            self.loader.request(&v);
            n += 1;
        }
        if n < geo.len() {
            self.notice = Some(super::model::Notice { text: "Le annotazioni di QuPath vanno con un vetrino: aggiungi prima il vetrino, poi il .geojson.".into(), error: false });
        }
        n
    }

    /// Il file in evidenza, se è una corsa di elettroforesi letta e la pagina è «Converti dati e piastre».
    pub fn elet_corrente(&self) -> Option<(usize, Arc<Corsa>)> {
        if self.lab != Lab::Dati {
            return None;
        }
        let vis = self.visible();
        let i = self.selected.filter(|i| vis.contains(i)).or(vis.first().copied())?;
        Some((i, self.media_of(&self.files[i].path)?.elettroforesi.clone()?))
    }

    /// Il file è una corsa di elettroforesi già letta (esce con le uscite dell'elettroforesi).
    pub fn elet_di(&self, p: &std::path::Path) -> bool {
        self.media_of(p).is_some_and(|m| m.elettroforesi.is_some())
    }

    /// Il campione che si guarda nella corsa in evidenza: il primo vero se è un'altra corsa.
    pub fn elet_campione(&self, i: usize, c: &Corsa) -> usize {
        let primo = c.veri().next().map(|(k, _)| k).unwrap_or(0);
        if self.elet.file.as_ref() != Some(&self.files[i].path) || self.elet.campione >= c.campioni.len() {
            return primo;
        }
        self.elet.campione
    }

    /// Vero se nella corsa in evidenza si guardano tutti i campioni sovrapposti.
    pub fn elet_sovrapposti(&self) -> bool {
        self.elet.sovrapponi && self.elet_corrente().is_some_and(|(i, _)| self.elet.file.as_ref() == Some(&self.files[i].path))
    }

    /// Le scelte dell'elettroforesi come partono verso il motore: il PNG è quello che si guarda.
    pub fn elet_scelte(&self) -> el::Scelte {
        let mut s = self.elet.scelte.clone();
        s.regione = leggi_regione(&self.elet.testo_regione);
        let (v0, g0) = el::Scelte::default().soglie;
        let v = leggi_numero(&self.elet.testo_verde).unwrap_or(v0);
        let g = leggi_numero(&self.elet.testo_giallo).unwrap_or(g0);
        s.soglie = (v.max(g), v.min(g));
        s.png_gel = self.elet.vista == VistaElet::Gel;
        s.png_campione = match (self.elet_corrente(), self.elet.vista) {
            (Some((i, c)), VistaElet::Gel) => Some(self.elet_campione(i, &c)),
            (Some((i, c)), _) if !self.elet_sovrapposti() => Some(self.elet_campione(i, &c)),
            _ => None,
        };
        s
    }

    pub fn elet_act(&mut self, a: EletAct) {
        let s = &mut self.elet.scelte;
        match a {
            EletAct::Vista(v) => self.elet.vista = v,
            EletAct::Campione(k) => {
                self.elet.campione = k;
                self.elet.sovrapponi = false;
                self.elet.file = self.elet_corrente().map(|(i, _)| self.files[i].path.clone());
            }
            EletAct::Sovrapponi => {
                let prima = self.elet_sovrapposti();
                // «Sovrapponi tutti» vale per la corsa in evidenza: passando a un'altra si torna al campione solo.
                if let Some((i, c)) = self.elet_corrente() {
                    self.elet.campione = self.elet_campione(i, &c);
                    self.elet.file = Some(self.files[i].path.clone());
                }
                self.elet.sovrapponi = !prima;
            }
            EletAct::Esce(u) => match u {
                EsceElet::Excel => s.excel = !s.excel,
                EsceElet::Pdf => s.pdf = !s.pdf,
                EsceElet::Png => s.png = !s.png,
                EsceElet::Csv => s.csv = !s.csv,
                EsceElet::Asm => s.asm = !s.asm,
            },
            EletAct::AsseDimensione(on) => s.asse_dimensione = on,
            EletAct::PdfSovrapposti(on) => s.sovrapposti = on,
            EletAct::Marker => s.marker = !s.marker,
            EletAct::GelAccanto => s.gel_accanto = !s.gel_accanto,
            EletAct::SegnaSotto => s.segna_sotto = !s.segna_sotto,
            EletAct::Dimero => s.dimero = !s.dimero,
            EletAct::Controlla => s.controlla = !s.controlla,
        }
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
        self.cito_salva();
        self.cito.scelte.gate.push(g);
    }

    /// Prima di cambiare i gate: com'erano, per «Annulla» (il «Ripeti» si svuota).
    fn cito_salva(&mut self) {
        let c = &mut self.cito;
        c.storia.0.push((c.scelte.gate.clone(), c.mostra));
        if c.storia.0.len() > 200 {
            c.storia.0.remove(0);
        }
        c.storia.1.clear();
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
                self.cito_salva();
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
            CitoAct::Annulla(back) => {
                let c = &mut self.cito;
                let (from, to) = if back { (&mut c.storia.0, &mut c.storia.1) } else { (&mut c.storia.1, &mut c.storia.0) };
                if let Some((gate, mostra)) = from.pop() {
                    to.push((std::mem::replace(&mut c.scelte.gate, gate), c.mostra));
                    c.mostra = mostra.filter(|&m| m < c.scelte.gate.len());
                }
            }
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
            Lab::Dati if self.elet_corrente().is_some() => format!("{:?}", self.elet_scelte()),
            _ => String::new(),
        }
    }
}

/// La scala dell'asse scelta, per i pulsanti.
pub fn scale() -> [(Scala, &'static str); 2] {
    [(Scala::Logaritmica, "Logaritmica"), (Scala::Biesponenziale, "Biesponenziale")]
}

#[cfg(test)]
mod prove {
    use super::leggi_regione;

    #[test]
    fn la_regione_scritta_a_mano() {
        assert_eq!(leggi_regione("200–700"), Some((200.0, 700.0)));
        assert_eq!(leggi_regione("700 - 200 bp"), Some((200.0, 700.0)));
        assert_eq!(leggi_regione("1.000-5.000"), Some((1000.0, 5000.0)));
        assert_eq!(leggi_regione("150 a 5500"), Some((150.0, 5500.0)));
        assert_eq!(leggi_regione(""), None);
        assert_eq!(leggi_regione("200"), None);
        assert_eq!(super::leggi_numero("7.5"), Some(7.5));
        assert_eq!(super::leggi_numero("7,5"), Some(7.5));
        assert_eq!(super::leggi_numero("10.000"), Some(10000.0));
    }
}
