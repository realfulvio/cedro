//! Cedro 4 Labs sul telefono, «da banco» (anteprima approvata l'8/12/2026): non una copia del computer,
//! ma un banco di laboratorio da tasca. Dalla tessera larga in Inizio si arriva al **Banco**, otto tessere con
//! i colori delle pagine di Labs; ognuna apre una schermata a tutto schermo col suo colore. Qui si guarda col
//! dito (trascina, pizzico) e si esporta col motore di sempre (`cedro::citometria`, `cedro::sequenze`):
//! le uscite sono quelle del computer, le scrive il processo lavoro. «Manda al PC» è il menu Condividi di
//! Android. Le cose pesanti (vetrini interi in SVS, lotti lunghi) restano sul computer, e il telefono lo dice.
//!
//! I file si leggono in un thread (mai nel disegno): la schermata mostra «sto leggendo» finché non arrivano.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use cedro::citometria::Fcs;
use cedro::elettroforesi::Corsa;
use cedro::sequenze::Sanger;
use cedro::ui::gfx::{Align, Painter, Weight};
use cedro::ui::theme::mix;

use super::casa::telefono::testo_a;
use super::{App, Azione, Effetto, Forma, Scheda, Sorgente, R};

pub mod cito;
pub mod detta;
pub mod ele;
pub mod foto;
pub mod seq;
pub mod vet;

pub(super) type Rgb = (u8, u8, u8);

pub const BIANCO: Rgb = (255, 255, 255);

// Le icone dell'anteprima (stesso disegno a tratto 24×24 del kit).
pub const ICO_LAB: &str = "M9 3h6M10 3v6l-5.5 9.5A2 2 0 0 0 6.2 21h11.6a2 2 0 0 0 1.7-2.5L14 9V3M7.5 15h9";
pub const ICO_VET: &str = "M8 3h4v8H8zM10 11v3M6.5 21h11M8 17.5A5 5 0 0 0 17 13M9 21v-3";
pub const ICO_PIASTRA: &str = "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h.01M11 14h.01M15 14h.01M19 10h.01M19 14h.01";
pub const ICO_GEL: &str = "M4 5h16v14H4zM8 8v4M12 8v7M16 8v5";
pub const ICO_CITO: &str = "M4 4v16h16M8 15h.01M11 11h.01M14 13h.01M16 8h.01M9 9h.01M13 16h.01M18 12h.01";
pub const ICO_SEQ: &str = "M7 3c0 6 10 6 10 12s-10 6-10 6M17 3c0 6-10 6-10 12M8.5 7h7M8.5 17h7";
pub const ICO_MIC: &str = "M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5 11a7 7 0 0 0 14 0M12 18v3";
pub const ICO_CAM: &str = "M4 7h3l2-3h6l2 3h3v12H4zM12 17a3.5 3.5 0 1 0 0-7a3.5 3.5 0 1 0 0 7z";
pub const ICO_NASCOSTO: &str = "M3 3l18 18M10.6 5.2A9.8 9.8 0 0 1 12 5c6 0 10 7 10 7a17 17 0 0 1-3.3 4M6.6 6.6C3.9 8.4 2 12 2 12s4 7 10 7a9.6 9.6 0 0 0 5.4-1.6";
pub const ICO_PC: &str = "M4 5h16v11H4zM2 20h20M9 16v4M15 16v4";
pub const ICO_INDIETRO: &str = "M15 5l-7 7 7 7";
pub const ICO_DESTRA: &str = "M9 6l6 6-6 6";
pub const ICO_OROLOGIO: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM12 7v5l3 2";
pub const ICO_REGOLA: &str = "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5";
pub const ICO_CONDIVIDI: &str = "M6 12a2.5 2.5 0 1 0 0 .01M18 6a2.5 2.5 0 1 0 0 .01M18 18a2.5 2.5 0 1 0 0 .01M8.2 10.9l7.6-3.8M8.2 13.1l7.6 3.8";
pub const ICO_INFO: &str = "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0zM12 11v6M12 7.5h.01";
pub const ICO_SPUNTA: &str = "M5 12.5l4.5 4.5L19 7.5";
pub const ICO_GIU: &str = "M6 9l6 6 6-6";
pub const ICO_SALVA: &str = "M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6";
pub const ICO_XLS: &str = "M4 4h16v16H4zM4 10h16M4 15h16M10 4v16";
pub const ICO_IMG: &str = "M4 5h16v14H4zM4 15l4.5-4.5 4 4 2.5-2.5 5 5M15 9.5h.01";
pub const ICO_COPIA: &str = "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1";
pub const ICO_PIU: &str = "M12 5v14M5 12h14";
pub const ICO_X: &str = "M6 6l12 12M18 6L6 18";
/// Annulla e Ripeti: le frecce che girano, come sul computer.
pub const ICO_ANNULLA: &str = "M9 7L4 12l5 5M4 12h11a5 5 0 0 1 0 10h-2";
pub const ICO_RIPETI: &str = "M15 7l5 5-5 5M20 12H9a5 5 0 0 0 0 10h2";
pub const ICO_FILE: &str = "M6 3h8l4 4v14H6zM14 3v5h4";

/// Il colore di ogni schermata (pieno e acceso), come le pagine di Labs sul computer.
pub mod colore {
    use super::Rgb;
    pub const LAB: (Rgb, Rgb) = ((0x0F, 0x7F, 0x7A), (0x2F, 0xC1, 0xB5));
    pub const VET: (Rgb, Rgb) = ((0x25, 0x63, 0xB8), (0x4C, 0x9B, 0xF5));
    pub const ELE: (Rgb, Rgb) = ((0xB8, 0x86, 0x0B), (0xF2, 0xC0, 0x4B));
    pub const CIT: (Rgb, Rgb) = ((0x4B, 0x5B, 0xD6), (0x8C, 0x9C, 0xFF));
    pub const SEQ: (Rgb, Rgb) = ((0x4F, 0x8F, 0x1C), (0xA6, 0xDB, 0x4B));
    pub const DET: (Rgb, Rgb) = ((0xD4, 0x57, 0x0E), (0xFF, 0x8A, 0x3D));
    pub const FOT: (Rgb, Rgb) = ((0xB8, 0x32, 0x7A), (0xFF, 0x7C, 0xB8));
    pub const ANO: (Rgb, Rgb) = ((0xD4, 0x57, 0x0E), (0xFF, 0x9A, 0x55));
}

/// Le otto tessere del banco: icona, colori, titolo, due parole sotto.
pub const TESSERE: [(&str, (Rgb, Rgb), &str, &str); 8] = [
    (ICO_VET, colore::VET, "Vetrini", "Apri, zoom, salva una vista"),
    (ICO_PIASTRA, colore::ELE, "Dati e piastre", "34 strumenti, ruoli dei pozzetti"),
    (ICO_GEL, colore::ELE, "Elettroforesi", "TapeStation, Bioanalyzer"),
    (ICO_CITO, colore::CIT, "Citometria", "FCS, gate, statistiche"),
    (ICO_SEQ, colore::SEQ, "Sequenze", "AB1/SCF, cromatogramma"),
    (ICO_MIC, colore::DET, "Detta il referto", "Dal vivo, col microfono"),
    (ICO_CAM, colore::FOT, "Foto per il quaderno", "Gel, piastre, vetrini"),
    (ICO_NASCOSTO, colore::ANO, "Togli i nomi", "Foto, PDF, vetrini"),
];

/// Le schermate del banco.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vista {
    Banco,
    Cito,
    Seq,
    /// Elettroforesi Agilent: traccia, gel, picchi, campioni.
    Ele,
    /// Il visore dei vetrini a tutto schermo.
    Vet,
    /// «Togli i nomi»: cosa fa già il telefono e cosa resta al computer.
    Ano,
    /// Una funzione del banco che arriva con il prossimo passo (lo dice, senza vicoli ciechi).
    Presto(u8),
    /// «Foto per il quaderno»: il mirino, poi la foto scattata da preparare.
    Foto,
    FotoFatta,
    /// «Detta il referto»: si detta dal vivo, poi il referto dettato da confermare e salvare.
    Detta,
    DettaFatta,
}

/// I tocchi del banco.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BanAz {
    /// La tessera «Cedro 4 Labs» in Inizio: apre il banco.
    Apri,
    /// Una delle otto tessere.
    Tessera(u8),
    /// «Cambia» sulla riga del caso.
    Caso,
    Indietro,
    Lavori,
    Impostazioni,
    /// Il file aperto nel menu Condividi di Android («Manda al PC»).
    Condividi,
    /// Scegli un altro file (dalla schermata vuota o dall'errore).
    Scegli,
    /// Le schede sopra il grafico.
    Scheda(u8),
    /// Le uscite (una alla volta: il pulsante grande dice quale).
    Uscita(u8),
    /// Il pulsante grande in fondo.
    Vai,
    /// Il riquadro del grafico: si trascina, si pizzica.
    Grafico,
    /// La foto per il quaderno: i suoi comandi.
    Foto(foto::FotAz),
    /// La citometria: i suoi comandi.
    Cito(cito::CitAz),
    /// L'elettroforesi: il campione da guardare.
    Ele(ele::EleAz),
    /// Il visore dei vetrini: i suoi comandi.
    Vet(vet::VetAz),
    /// Il dettato: i suoi comandi.
    Detta(detta::DetAz),
    /// Chiude il foglio che sale dal basso.
    ChiudiFoglio,
    /// L'avviso in basso: apre i Lavori.
    Avviso,
}

/// Un file letto, pronto da guardare.
#[derive(Clone)]
pub enum Dato {
    Fcs(Arc<Fcs>),
    Sanger(Arc<Sanger>),
    Corsa(Arc<Corsa>),
    /// Il vetrino si legge nel visore, a tessere: qui non c'è niente da tenere.
    Vet,
}

/// Il file aperto: dove sta, il nome da mostrare, e quello che se ne è letto.
pub struct Aperto {
    pub path: PathBuf,
    pub nome: String,
    pub dato: Option<Result<Dato, String>>,
    arrivo: Arc<Mutex<Option<Result<Dato, String>>>>,
}

pub struct Banco {
    pub vista: Vista,
    /// Si è arrivati direttamente a una schermata (da «Condividi» o dagli ultimi file): «indietro» non passa dal banco.
    pub diretto: bool,
    pub aperto: Option<Aperto>,
    /// La schermata che aspetta il file dal selettore di Android.
    pub attesa: Option<Vista>,
    /// Il banco resta sotto i Lavori o le Impostazioni aperti da qui: tornando si ritrova com'era.
    pub nascosto: bool,
    pub scheda: u8,
    pub uscita: u8,
    pub cito: cito::StatoCito,
    pub seq: seq::StatoSeq,
    pub ele: ele::StatoEle,
    pub vet: vet::StatoVet,
    pub foto: foto::StatoFoto,
    pub detta: detta::StatoDetta,
    /// L'avviso in fondo (lavoro partito, sequenza copiata), con l'istante in cui è comparso.
    pub avviso: Option<(String, std::time::Instant)>,
    /// Il riquadro del grafico nell'ultimo fotogramma (per trascinare e pizzicare).
    pub area: R,
}

impl Banco {
    fn nuovo() -> Banco {
        Banco { vista: Vista::Banco, diretto: false, aperto: None, attesa: None, nascosto: false, scheda: 0, uscita: 0, cito: Default::default(), seq: Default::default(), ele: Default::default(), vet: Default::default(), foto: Default::default(), detta: Default::default(), avviso: None, area: (0.0, 0.0, 0.0, 0.0) }
    }

    pub fn fcs(&self) -> Option<Arc<Fcs>> {
        match self.aperto.as_ref()?.dato.as_ref()? {
            Ok(Dato::Fcs(f)) => Some(f.clone()),
            _ => None,
        }
    }

    pub fn corsa(&self) -> Option<Arc<Corsa>> {
        match self.aperto.as_ref()?.dato.as_ref()? {
            Ok(Dato::Corsa(c)) => Some(c.clone()),
            _ => None,
        }
    }

    pub fn sanger(&self) -> Option<Arc<Sanger>> {
        match self.aperto.as_ref()?.dato.as_ref()? {
            Ok(Dato::Sanger(s)) => Some(s.clone()),
            _ => None,
        }
    }
}

/// La schermata giusta per un file di laboratorio (None = non è un file del banco).
pub fn vista_di(path: &Path) -> Option<Vista> {
    match cedro::kind_of(path) {
        cedro::Kind::Citometria => Some(Vista::Cito),
        cedro::Kind::Sequenza => Some(Vista::Seq),
        // Le corse Agilent si riconoscono dal contenuto; i file chiusi dello strumento aprono la schermata che dice cosa fare.
        _ if cedro::elettroforesi::e_elettroforesi(path) || cedro::elettroforesi::nativo_chiuso(path).is_some() => Some(Vista::Ele),
        // I vetrini digitali (SVS, NDPI, MRXS, DICOM WSI) si guardano nel visore.
        _ if (crate::labs::laboratorio(path) || cedro::kind_of(path) == cedro::Kind::Image) && cedro::svs::is_slide(path) => Some(Vista::Vet),
        _ => None,
    }
}

/// Legge il file come lo legge la finestra del computer (FCS compensato se ha la matrice).
fn leggi(path: &Path, vista: Vista) -> Result<Dato, String> {
    match vista {
        Vista::Cito => cedro::citometria::apri(path).map(|f| Dato::Fcs(Arc::new(f))),
        Vista::Seq => {
            let s = cedro::sequenze::leggi(path)?;
            if s.is_empty() {
                return Err(cedro::i18n::tr_string("Il file non ha basi lette."));
            }
            Ok(Dato::Sanger(Arc::new(s)))
        }
        Vista::Ele => {
            let c = cedro::elettroforesi::leggi(path)?;
            if c.campioni.is_empty() {
                return Err(cedro::i18n::tr_string("Il file non ha campioni."));
            }
            Ok(Dato::Corsa(Arc::new(c)))
        }
        Vista::Vet => Ok(Dato::Vet),
        _ => Err(cedro::i18n::tr_string("Il banco non apre questo tipo di file.")),
    }
}

/// I colori della cornice: quelli della tinta, o quelli del tema per i temi di prima.
#[derive(Clone, Copy)]
pub struct Cornice {
    pub frame: Rgb,
    pub frame_hi: Rgb,
    pub line: Rgb,
    pub ink: Rgb,
    pub muted: Rgb,
    pub hover: Rgb,
    pub light: bool,
    pub p_sf: Rgb,
    pub p_alt: Rgb,
    pub p_ink: Rgb,
    pub p_mut: Rgb,
    pub p_line: Rgb,
}

/// L'altezza della testata delle schermate (nome del file, sotto due parole, a destra i comandi).
pub const TESTA: f32 = 56.0;

impl App {
    pub(super) fn cornice(&self) -> Cornice {
        let q = super::tinte::pannello(self.tema);
        if self.tema.is_cedro() {
            let t = self.tema.tint();
            Cornice { frame: t.frame, frame_hi: t.frame_hi, line: t.line, ink: t.ink, muted: t.muted, hover: t.hover, light: t.light, p_sf: q.sf, p_alt: q.alt, p_ink: q.ink, p_mut: q.mut_, p_line: q.line }
        } else {
            let p = self.pal();
            let scuro = super::tinte::scuro(self.tema);
            Cornice { frame: p.bg, frame_hi: p.alt, line: p.border, ink: p.text, muted: p.muted, hover: if scuro { BIANCO } else { (0x3C, 0x1E, 0x5A) }, light: !scuro, p_sf: q.sf, p_alt: q.alt, p_ink: q.ink, p_mut: q.mut_, p_line: q.line }
        }
    }

    /// Il banco è aperto e si vede.
    pub fn banco_visibile(&self) -> bool {
        self.banco.as_ref().is_some_and(|b| !b.nascosto)
    }

    /// Apre il banco dalla tessera di Inizio.
    pub(super) fn apri_banco_vuoto(&mut self) {
        let mut b = self.banco.take().unwrap_or_else(|| Box::new(Banco::nuovo()));
        b.vista = Vista::Banco;
        b.diretto = false;
        b.nascosto = false;
        self.banco = Some(b);
        self.campo = None;
    }

    /// Apre un file di laboratorio nella sua schermata (da «Condividi», dagli ultimi file o dal selettore).
    /// Vero se il file è uno di quelli del banco.
    pub fn apri_banco(&mut self, path: PathBuf, nome: String) -> bool {
        // Dentro il visore un file di annotazioni QuPath si abbina al vetrino aperto.
        if self.banco_vetrino_aperto() && cedro::qupath::is_geojson(&path) {
            return self.vet_geojson(path);
        }
        let attesa = self.banco.as_ref().and_then(|b| b.attesa);
        let Some(vista) = vista_di(&path).or(attesa.filter(|v| matches!(v, Vista::Cito | Vista::Seq | Vista::Ele | Vista::Vet))) else { return false };
        let diretto = !self.banco.as_ref().is_some_and(|b| !b.nascosto && (b.vista == Vista::Banco || b.attesa.is_some()));
        let mut b = self.banco.take().unwrap_or_else(|| Box::new(Banco::nuovo()));
        b.vista = vista;
        b.diretto = diretto && b.attesa.is_none();
        b.attesa = None;
        b.nascosto = false;
        b.scheda = 0;
        b.uscita = 0;
        b.avviso = None;
        b.cito = Default::default();
        b.seq = Default::default();
        b.ele = Default::default();
        b.vet = if vista == Vista::Vet { vet::StatoVet::apri(&path, self.sveglia.clone()) } else { Default::default() };
        let arrivo: Arc<Mutex<Option<Result<Dato, String>>>> = Arc::new(Mutex::new(None));
        let (a, p, sveglia) = (arrivo.clone(), path.clone(), self.sveglia.clone());
        // Un FCS da milioni di eventi o un vetrino non si leggono nel disegno.
        let _ = std::thread::Builder::new().name("banco".into()).spawn(move || {
            let r = std::panic::catch_unwind(|| leggi(&p, vista)).unwrap_or_else(|_| Err(cedro::i18n::tr_string("Il file non si legge.")));
            *a.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
            sveglia();
        });
        b.aperto = Some(Aperto { path, nome, dato: None, arrivo });
        self.banco = Some(b);
        self.campo = None;
        true
    }

    /// Prende il file letto dal thread, se è arrivato (fuori dal disegno vero e proprio).
    fn banco_ricevi(&mut self) {
        let Some(b) = self.banco.as_mut() else { return };
        let Some(a) = b.aperto.as_mut() else { return };
        if a.dato.is_some() {
            return;
        }
        let r = a.arrivo.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(r) = r {
            a.dato = Some(r);
            if let Some(f) = b.fcs() {
                b.cito.prepara(&f);
            }
            if let Some(s) = b.sanger() {
                b.seq.prepara(&s);
            }
            if let Some(c) = b.corsa() {
                b.ele.prepara(&c);
            }
        }
    }

    /// Il tasto indietro dentro il banco. Vero se l'ha usato.
    pub(super) fn indietro_banco(&mut self) -> bool {
        let Some(b) = self.banco.as_mut() else { return false };
        if b.nascosto {
            return false;
        }
        if b.cito.foglio.is_some() {
            b.cito.foglio = None;
            return true;
        }
        if b.vista == Vista::Vet {
            // Il foglio «Salva» si chiude, poi il riquadro dell'area, poi le schede Etichetta e Dati.
            if b.vet.foglio {
                b.vet.foglio = false;
                return true;
            }
            if b.vet.scegli_area {
                b.vet.scegli_area = false;
                b.vet.area_sel = None;
                return true;
            }
            if b.vet.scheda != 0 {
                b.vet.scheda = 0;
                return true;
            }
        }
        if b.vista == Vista::FotoFatta {
            // Si torna al mirino per rifare la foto; quella di prima resta solo se è già nei Lavori.
            b.vista = Vista::Foto;
            b.foto.foto = None;
        } else if b.vista == Vista::DettaFatta {
            // Si torna a dettare: «Registra» dopo «Fine» continua lo stesso referto.
            b.vista = Vista::Detta;
        } else if b.vista == Vista::Detta {
            // Il dettato resta nel banco (in pausa): rientrando nella tessera si ritrova.
            b.detta.pausa_fuori();
            b.vista = Vista::Banco;
        } else if b.vista == Vista::Banco || b.diretto {
            self.banco = None;
        } else {
            // Il visore chiuso lascia la memoria: le tessere e il thread del vetrino se ne vanno.
            b.vet = Default::default();
            b.vista = Vista::Banco;
        }
        self.scorri = 0.0;
        true
    }

    /// Lavori o Impostazioni chiusi: se erano stati aperti dal banco, il banco torna com'era.
    pub(super) fn torna_al_banco(&mut self) -> bool {
        match self.banco.as_mut() {
            Some(b) if b.nascosto => {
                b.nascosto = false;
                true
            }
            _ => false,
        }
    }

    pub(super) fn azione_banco(&mut self, az: BanAz) -> Effetto {
        if az == BanAz::Apri {
            self.apri_banco_vuoto();
            self.scorri = 0.0;
            return Effetto::Ridisegna;
        }
        let Some(b) = self.banco.as_mut() else { return Effetto::Niente };
        match az {
            BanAz::Tessera(i) => {
                b.scheda = 0;
                b.uscita = 0;
                match i {
                    // Dati e piastre: la pagina del Laboratorio della 0.64, che riconosce già i 34 strumenti.
                    1 => {
                        self.banco = None;
                        return self.azione_casa(super::casa::CasaAz::Nav(6));
                    }
                    0 | 2..=4 => {
                        let v = match i {
                            0 => Vista::Vet,
                            2 => Vista::Ele,
                            3 => Vista::Cito,
                            _ => Vista::Seq,
                        };
                        let gia = b.aperto.as_ref().is_some_and(|a| vista_di(&a.path) == Some(v));
                        if gia {
                            b.vista = v;
                            b.diretto = false;
                        } else {
                            b.attesa = Some(v);
                            return Effetto::Scegli(Sorgente::Banco);
                        }
                    }
                    5 => {
                        b.vista = if b.detta.fase == detta::Fase::Finito && !b.detta.doc.vuoto() { Vista::DettaFatta } else { Vista::Detta };
                        b.detta.errore = None;
                    }
                    6 => {
                        b.vista = Vista::Foto;
                        b.foto.errore = None;
                    }
                    7 => b.vista = Vista::Ano,
                    k => b.vista = Vista::Presto(k),
                }
                self.scorri = 0.0;
            }
            BanAz::Caso => return self.azione_labs(super::labs::LabAz::Caso),
            BanAz::Indietro => {
                self.indietro_banco();
                if self.banco.is_none() {
                    self.torna_alla_guida();
                }
            }
            BanAz::Lavori | BanAz::Avviso => {
                b.nascosto = true;
                b.avviso = None;
                self.casa_aperta = true;
                self.sopra = Some(Scheda::Lavori);
                self.scorri = 0.0;
            }
            BanAz::Impostazioni => {
                b.nascosto = true;
                return self.azione_casa(super::casa::CasaAz::Impostazioni);
            }
            BanAz::Condividi => {
                if let Some(a) = &b.aperto {
                    return Effetto::Condividi(a.path.clone());
                }
            }
            BanAz::Scegli => {
                b.attesa = Some(b.vista);
                return Effetto::Scegli(Sorgente::Banco);
            }
            BanAz::Scheda(k) => {
                b.scheda = k;
                b.cito.foglio = None;
                b.ele.scorri = 0.0;
            }
            BanAz::Uscita(k) => b.uscita = k,
            BanAz::Vai => return self.banco_vai(),
            BanAz::Grafico => {}
            BanAz::Cito(c) => return self.azione_cito(c),
            BanAz::Ele(e) => return self.azione_ele(e),
            BanAz::Vet(v) => return self.azione_vet(v),
            BanAz::Foto(f) => return self.azione_foto(f),
            BanAz::Detta(d) => return self.azione_detta(d),
            BanAz::ChiudiFoglio => b.cito.foglio = None,
            BanAz::Apri => {}
        }
        Effetto::Ridisegna
    }

    /// Il pulsante grande: esporta col motore, come «Converti» del computer.
    fn banco_vai(&mut self) -> Effetto {
        if self.banco.as_ref().is_some_and(|b| b.vista == Vista::FotoFatta) {
            return self.foto_salva();
        }
        if self.banco.as_ref().is_some_and(|b| b.vista == Vista::DettaFatta) {
            return self.detta_salva(true, false);
        }
        let Some(b) = self.banco.as_ref() else { return Effetto::Niente };
        let Some(a) = b.aperto.as_ref() else { return Effetto::Niente };
        let (path, nome) = (a.path.clone(), a.nome.clone());
        let (azione, etichetta, opts): (&'static str, &str, cedro::Options) = match b.vista {
            Vista::Cito => {
                let Some(f) = b.fcs() else { return Effetto::Niente };
                let s = b.cito.scelte_uscita(&f, b.uscita);
                let et = ["Statistiche in Excel", "Grafico in PNG", "Eventi in CSV"][b.uscita.min(2) as usize];
                ("citometria", et, cedro::Options { citometria: s, ..Default::default() })
            }
            Vista::Seq => {
                let Some(s) = b.sanger() else { return Effetto::Niente };
                if b.uscita == 3 {
                    // «Copia»: la sequenza negli appunti, come la scrive il FASTA (senza intestazione).
                    let sc = b.seq.scelte(0);
                    let (pz, _) = cedro::sequenze::prepara(&s, &sc);
                    let testo = String::from_utf8_lossy(&pz.basi).into_owned();
                    let n = pz.len();
                    if let Some(b) = self.banco.as_mut() {
                        b.avviso = Some((format!("{} {n} {}", cedro::i18n::tr("Copiate"), cedro::i18n::tr("basi negli appunti")), std::time::Instant::now()));
                    }
                    return Effetto::Copia(testo);
                }
                let sc = b.seq.scelte(b.uscita);
                let et = ["Sequenza in FASTA", "Sequenza in FASTQ", "Cromatogramma in PNG"][b.uscita.min(2) as usize];
                ("sequenze", et, cedro::Options { sequenze: sc, ..Default::default() })
            }
            Vista::Ele => {
                if b.corsa().is_none() {
                    return Effetto::Niente;
                }
                let sc = b.ele.scelte(b.uscita, b.scheda);
                let et = match b.uscita {
                    0 => "Campioni in Excel",
                    1 => "Rapporto in PDF",
                    _ if b.scheda == 1 => "Gel in PNG",
                    _ => "Traccia in PNG",
                };
                ("elettroforesi", et, cedro::Options { elettroforesi: sc, ..Default::default() })
            }
            _ => return Effetto::Niente,
        };
        self.banco_lavoro(path, nome, azione, etichetta, opts)
    }

    /// Fa partire un lavoro sul file aperto nel banco: il banco resta aperto, il lavoro va nei Lavori e un avviso lo dice.
    pub(super) fn banco_lavoro(&mut self, path: PathBuf, nome: String, azione: &'static str, etichetta: &str, opts: cedro::Options) -> Effetto {
        let dim = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let prima = (self.file.take(), self.kind, self.sopra, self.casa_aperta, self.scheda);
        self.file = Some(super::Archivio { path: path.clone(), nome, dim });
        self.kind = cedro::kind_of(&path);
        let e = self.avvia_con(azione, etichetta, true, Some(Box::new(opts)), Vec::new());
        (self.file, self.kind, self.sopra, self.casa_aperta, self.scheda) = prima;
        if let Some(b) = self.banco.as_mut() {
            b.avviso = Some((cedro::i18n::tr_string("Lavoro partito: lo trovi nei Lavori, con Apri e Condividi."), std::time::Instant::now()));
        }
        e
    }

    // ------------------------------------------------------------------ disegno

    pub(super) fn pagina_banco(&mut self, p: &mut Painter, w: f32, h: f32) {
        self.banco_ricevi();
        let k = self.cornice();
        p.clear(k.frame);
        p.glow(w * 0.0, 0.0, w * 1.3, k.frame_hi, 1.0);
        let Some(vista) = self.banco.as_ref().map(|b| b.vista) else { return };
        match vista {
            Vista::Banco => self.disegna_banco(p, w, h, &k),
            Vista::Cito => self.disegna_cito(p, w, h, &k),
            Vista::Seq => self.disegna_seq(p, w, h, &k),
            Vista::Ele => self.disegna_ele(p, w, h, &k),
            Vista::Vet => self.disegna_vet(p, w, h, &k),
            Vista::Ano => self.disegna_ano(p, w, h, &k),
            Vista::Presto(i) => self.disegna_presto(p, w, h, &k, i),
            Vista::Foto => self.disegna_foto(p, w, h, &k),
            Vista::FotoFatta => self.disegna_foto_fatta(p, w, h, &k),
            Vista::Detta => self.disegna_detta(p, w, h, &k),
            Vista::DettaFatta => self.disegna_detta_fatta(p, w, h, &k),
        }
        self.disegna_avviso(p, w, h, &k);
    }

    /// Il pulsante tondo della testata (Lavori, Impostazioni, Condividi).
    pub(super) fn tasto_tondo(&mut self, p: &mut Painter, k: &Cornice, cx: f32, cy: f32, r: f32, icona: &str, az: Azione, numero: usize) {
        let prem = self.premuto == Some(az);
        p.circle(cx, cy, r, None, None);
        p.disc_a(cx, cy, r, k.hover, if prem { 0.18 } else { 0.08 });
        p.icon(icona, cx - 11.0, cy - 11.0, 22.0, k.ink);
        if numero > 0 {
            p.circle(cx + r - 4.0, cy - r + 4.0, 8.5, Some((0xFF, 0x8A, 0x3D)), None);
            p.text(&numero.to_string(), cx + r - 13.0, cy - r - 5.0, 18.0, 18.0, 11.0, Weight::Bold, (0x20, 0x10, 0x06), Align::Center);
        }
        self.colpi.push((Forma::R((cx - 24.0, cy - 24.0, 48.0, 48.0)), az));
    }

    /// Le frecce Annulla e Ripeti in alto a destra (centri in `cx` e `cx + 44`): grigie e senza tocco quando
    /// non c'è niente da annullare o da ripetere.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn frecce_tonde(&mut self, p: &mut Painter, k: &Cornice, cx: f32, cy: f32, puo: (bool, bool), az: (Azione, Azione)) {
        for (j, (icona, on, a)) in [(ICO_ANNULLA, puo.0, az.0), (ICO_RIPETI, puo.1, az.1)].into_iter().enumerate() {
            let x = cx + j as f32 * 44.0;
            if on && self.premuto == Some(a) {
                p.disc_a(x, cy, 19.0, k.hover, 0.18);
            }
            p.icon(icona, x - 11.0, cy - 11.0, 22.0, if on { k.ink } else { mix(k.ink, k.frame, 0.62) });
            if on {
                self.colpi.push((Forma::R((x - 22.0, cy - 24.0, 44.0, 48.0)), a));
            }
        }
    }

    /// La testata delle schermate: freccia, titolo con due parole sotto, e a destra il tasto Condividi.
    pub(super) fn testata(&mut self, p: &mut Painter, w: f32, k: &Cornice, titolo: &str, sotto: &str, condividi: bool) {
        self.testata_con(p, w, k, titolo, sotto, condividi, 0.0);
    }

    /// Come `testata`, con `largo` punti in più tenuti liberi a destra (il pulsante «Salva» del visore).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn testata_con(&mut self, p: &mut Painter, w: f32, k: &Cornice, titolo: &str, sotto: &str, condividi: bool, largo: f32) {
        let prem = self.premuto == Some(Azione::Banco(BanAz::Indietro));
        let destra = if condividi { 52.0 } else { 8.0 } + largo;
        if prem {
            p.rrect_a(4.0, 6.0, w - destra - 8.0, TESTA - 12.0, 12.0, k.hover, 0.10);
        }
        p.icon(ICO_INDIETRO, 8.0, (TESTA - 24.0) / 2.0, 24.0, k.ink);
        let tw = w - destra - 44.0;
        let t = p.ellipsize(titolo, 16.5, Weight::Bold, tw);
        if sotto.is_empty() {
            p.text(&t, 36.0, 0.0, tw, TESTA, 16.5, Weight::Bold, k.ink, Align::Left);
        } else {
            p.text(&cedro::i18n::lit(&t), 36.0, 8.0, tw, 22.0, 16.5, Weight::Bold, k.ink, Align::Left);
            let s = p.ellipsize(sotto, 11.5, Weight::Semibold, tw);
            p.text(&cedro::i18n::lit(&s), 36.0, 29.0, tw, 17.0, 11.5, Weight::Semibold, k.muted, Align::Left);
        }
        self.colpi.push((Forma::R((0.0, 0.0, w - destra, TESTA)), Azione::Banco(BanAz::Indietro)));
        if condividi {
            self.tasto_tondo(p, k, w - 28.0, TESTA / 2.0, 18.0, ICO_CONDIVIDI, Azione::Banco(BanAz::Condividi), 0);
        }
    }

    /// Il banco: la riga del caso, le otto tessere e in fondo cosa resta sul computer.
    fn disegna_banco(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        // Testata: «‹ Laboratorio», Lavori e Impostazioni.
        let prem = self.premuto == Some(Azione::Banco(BanAz::Indietro));
        if prem {
            p.rrect_a(6.0, 8.0, 160.0, 40.0, 12.0, k.hover, 0.10);
        }
        p.icon(ICO_INDIETRO, 10.0, (TESTA - 24.0) / 2.0, 24.0, k.ink);
        p.text("Laboratorio", 38.0, 0.0, w - 190.0, TESTA, 19.0, Weight::Bold, k.ink, Align::Left);
        self.colpi.push((Forma::R((0.0, 0.0, w - 150.0, TESTA)), Azione::Banco(BanAz::Indietro)));
        // «Segnala un problema» prima di Lavori e Impostazioni, come nella finestra principale.
        self.piastrella_segnala(p, w - 141.0, (TESTA - 40.0) / 2.0, 40.0, k.frame);
        let attivi = self.lavori.iter().filter(|l| l.stato == super::Stato::InCorso).count();
        self.tasto_tondo(p, k, w - 74.0, TESTA / 2.0, 19.0, ICO_OROLOGIO, Azione::Banco(BanAz::Lavori), attivi);
        self.tasto_tondo(p, k, w - 28.0, TESTA / 2.0, 19.0, ICO_REGOLA, Azione::Banco(BanAz::Impostazioni), 0);
        let x = 10.0;
        let cw = w - 20.0;
        let vista = (0.0, TESTA, w, h - TESTA);
        p.push_clip(vista.0, vista.1, vista.2, vista.3);
        let mut y = TESTA + 2.0 - self.scorri;
        // La riga del caso (lo stesso caso dei Lavori e del quaderno).
        {
            let rh = 46.0;
            p.rrect_a(x, y, cw, rh, 12.0, k.hover, 0.08);
            p.rrect_line(x, y, cw, rh, 12.0, k.line, 1.0, 1.0, None);
            p.icon(ICO_LAB, x + 10.0, y + (rh - 20.0) / 2.0, 20.0, colore::LAB.1);
            let (testo, sotto, bottone) = match &self.labs.caso {
                Some(c) => (format!("{} {}", cedro::i18n::tr("Caso"), c.code), if c.note.trim().is_empty() { String::new() } else { format!("· {}", c.note.lines().next().unwrap_or("")) }, "Cambia"),
                None => (cedro::i18n::tr_string("Nessun caso"), cedro::i18n::tr_string("· file senza codice"), "Scegli"),
            };
            let bw = p.measure(bottone, 13.5, Weight::Bold) + 26.0;
            let tx = x + 38.0;
            let tw = cw - 38.0 - bw - 16.0;
            let lt = p.measure(&cedro::i18n::lit(&testo), 13.0, Weight::Bold).min(tw);
            let t1 = p.ellipsize(&cedro::i18n::lit(&testo), 13.0, Weight::Bold, tw);
            p.text(&cedro::i18n::lit(&t1), tx, y, tw, rh, 13.0, Weight::Bold, k.ink, Align::Left);
            if lt + 20.0 < tw && !sotto.is_empty() {
                let t2 = p.ellipsize(&cedro::i18n::lit(&sotto), 13.0, Weight::Semibold, tw - lt - 6.0);
                p.text(&cedro::i18n::lit(&t2), tx + lt + 6.0, y, tw - lt - 6.0, rh, 13.0, Weight::Semibold, k.muted, Align::Left);
            }
            let bx = x + cw - bw - 7.0;
            let (c, cb) = colore::LAB;
            let premuto = self.premuto == Some(Azione::Banco(BanAz::Caso));
            p.rrect_vgrad(bx, y + 7.0, bw, rh - 14.0, 9.0, mix(c, BIANCO, if premuto { 0.05 } else { 0.16 }), c);
            let _ = cb;
            p.text(bottone, bx, y + 7.0, bw, rh - 14.0, 13.5, Weight::Bold, BIANCO, Align::Center);
            self.colpo((x, y, cw, rh), Azione::Banco(BanAz::Caso), vista);
            y += rh + 9.0;
        }
        // Le otto tessere, due per riga.
        let gap = 8.0;
        let tw = (cw - gap) / 2.0;
        let mut righe_h = [0.0f32; 4];
        for (i, (_, _, titolo, sotto)) in TESSERE.iter().enumerate() {
            let hh = 11.0 + 32.0 + 7.0 + super::casa::telefono::altezza_a(p, titolo, 14.5, Weight::Bold, tw - 22.0, 17.0, 2) + 3.0 + super::casa::telefono::altezza_a(p, sotto, 11.5, Weight::Semibold, tw - 22.0, 14.5, 3) + 10.0;
            righe_h[i / 2] = righe_h[i / 2].max(hh.max(96.0));
        }
        for (i, (icona, (c, cb), titolo, sotto)) in TESSERE.iter().enumerate() {
            let (col, riga) = (i % 2, i / 2);
            let tx = x + col as f32 * (tw + gap);
            let ty = y + righe_h[..riga].iter().sum::<f32>() + riga as f32 * gap;
            let th = righe_h[riga];
            let az = Azione::Banco(BanAz::Tessera(i as u8));
            let base = (0x12, 0x0D, 0x18);
            p.shadow_pieno(tx, ty, tw, th, 15.0, 8.0, 0.25, 6.0);
            p.rrect_vgrad(tx, ty, tw, th, 15.0, mix(base, *c, 0.46), mix(base, *c, 0.14));
            p.rrect_line(tx, ty, tw, th, 15.0, *cb, 1.0, 0.38, None);
            p.rrect_line(tx + 1.0, ty + 1.0, tw - 2.0, th - 2.0, 14.0, BIANCO, 1.0, 0.08, None);
            if self.premuto == Some(az) {
                p.rrect_a(tx, ty, tw, th, 15.0, BIANCO, 0.12);
            }
            icona_grad(p, tx + 11.0, ty + 11.0, 32.0, *c, *cb, icona);
            let mut yy = ty + 11.0 + 32.0 + 7.0;
            yy += testo_a(p, titolo, tx + 11.0, yy, tw - 22.0, 14.5, Weight::Bold, BIANCO, 17.0, 2) + 3.0;
            testo_a(p, sotto, tx + 11.0, yy, tw - 22.0, 11.5, Weight::Semibold, (0xE3, 0xDA, 0xF0), 14.5, 3);
            self.colpo((tx, ty, tw, th), az, vista);
        }
        y += righe_h.iter().sum::<f32>() + 3.0 * gap + 12.0;
        // Cosa resta sul computer.
        y += self.riquadro_pc(p, k, x, y, cw, "Resta sul computer:", "salvare un vetrino intero in SVS o OME-TIFF, i vetrini da decine di GB, i lotti lunghi. Sul telefono Cedro ti dice cosa fare.", ICO_PC, colore::LAB.1) + 12.0;
        p.pop_clip();
        let oltre = y + self.scorri - (vista.1 + vista.3);
        self.scorri_max = oltre.max(0.0);
        self.scorri = self.scorri.min(self.scorri_max);
    }

    /// Il riquadro scuro con l'icona del computer: «Resta sul computer: …». Restituisce l'altezza.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn riquadro_pc(&mut self, p: &mut Painter, k: &Cornice, x: f32, y: f32, w: f32, grassetto: &str, testo: &str, icona: &str, c: Rgb) -> f32 {
        let tw = w - 22.0 - 28.0;
        let corpo = format!("{} {}", cedro::i18n::tr(grassetto), cedro::i18n::tr(testo));
        let hh = super::casa::telefono::altezza_a(p, &cedro::i18n::lit(&corpo), 12.5, Weight::Semibold, tw, 17.0, 0) + 20.0;
        p.rrect_a(x, y, w, hh, 13.0, BIANCO, 0.05);
        p.rrect_line(x, y, w, hh, 13.0, k.line, 1.0, 1.0, None);
        p.icon(icona, x + 11.0, y + 10.0, 20.0, c);
        // Il pezzo in grassetto e il resto nello stesso paragrafo: il grassetto è la prima riga a sé se non ci sta.
        let g = cedro::i18n::tr(grassetto);
        let lg = p.measure(&cedro::i18n::lit(&g), 12.5, Weight::Bold);
        if lg + 40.0 < tw {
            p.text(&cedro::i18n::lit(&g), x + 39.0, y + 10.0, lg + 2.0, 17.0, 12.5, Weight::Bold, k.ink, Align::Left);
            // La prima riga del resto parte dopo il grassetto, le altre a capo normale.
            let resto = cedro::i18n::tr(testo);
            let prima_w = tw - lg - 5.0;
            let parole: Vec<&str> = resto.split(' ').collect();
            let mut prima = String::new();
            let mut n = 0;
            for (i, pa) in parole.iter().enumerate() {
                let prova = if prima.is_empty() { pa.to_string() } else { format!("{prima} {pa}") };
                if p.measure(&cedro::i18n::lit(&prova), 12.5, Weight::Semibold) > prima_w {
                    break;
                }
                prima = prova;
                n = i + 1;
            }
            p.text(&cedro::i18n::lit(&prima), x + 39.0 + lg + 5.0, y + 10.0, prima_w, 17.0, 12.5, Weight::Semibold, k.muted, Align::Left);
            let dopo = parole[n..].join(" ");
            let h2 = p.text_wrap(&cedro::i18n::lit(&dopo), x + 39.0, y + 27.0, tw, 12.5, Weight::Semibold, k.muted, 17.0, 0);
            return (h2 + 37.0).max(hh);
        }
        testo_a(p, &cedro::i18n::lit(&corpo), x + 39.0, y + 10.0, tw, 12.5, Weight::Semibold, k.muted, 17.0, 0);
        hh
    }

    /// «Togli i nomi»: già nell'app per foto, PDF e Word; per i vetrini serve il computer.
    fn disegna_ano(&mut self, p: &mut Painter, w: f32, _h: f32, k: &Cornice) {
        self.testata(p, w, k, "Togli i nomi", "", false);
        let x = 16.0;
        let cw = w - 32.0;
        let mut y = TESTA + 6.0;
        y += testo_a(p, "Togli i nomi", x, y, cw, 19.0, Weight::Bold, k.ink, 24.0, 0) + 4.0;
        y += testo_a(p, "Già nell'app per foto, PDF e Word. Per i vetrini serve il computer (riscrive il file).", x, y, cw, 13.5, Weight::Regular, k.muted, 19.0, 0) + 14.0;
        y += self.riquadro_pc(p, k, x - 6.0, y, cw + 12.0, "Sul telefono:", "foto (GPS e dati nascosti), PDF e Word (autori, commenti). Si sceglie il file in Converti o PDF, poi «Togli GPS e dati nascosti».", ICO_SPUNTA, colore::ANO.1) + 10.0;
        self.riquadro_pc(p, k, x - 6.0, y, cw + 12.0, "Sul computer:", "la copia anonima dei vetrini SVS, NDPI e MRXS, dei DICOM e dei file FCS, con l'impronta di ogni file.", ICO_PC, colore::ANO.1);
    }

    /// Una funzione che arriva con il prossimo passo: lo dice in chiaro, e dice cosa c'è intanto.
    fn disegna_presto(&mut self, p: &mut Painter, w: f32, _h: f32, k: &Cornice, i: u8) {
        let (icona, (c, cb), titolo, _) = TESSERE[(i as usize).min(7)];
        self.testata(p, w, k, titolo, "", false);
        let x = 16.0;
        let cw = w - 32.0;
        let mut y = TESTA + 14.0;
        icona_grad(p, x, y, 46.0, c, cb, icona);
        y += 60.0;
        let (a, b) = match i {
            0 => ("In arrivo con la prossima versione", "Il visore dei vetrini a tutto schermo, con pizzico, panoramica, barra di scala e annotazioni di QuPath. Intanto i vetrini si convertono in «Dati e piastre» › Laboratorio."),
            2 => ("In arrivo con la prossima versione", "Traccia, gel, picchi e campioni di TapeStation, Bioanalyzer e Fragment Analyzer, con l'esportazione in Excel, PDF e PNG."),
            5 => ("In arrivo con la prossima versione", "La dettatura dal vivo col microfono. Intanto si registra e si trascrive in Trascrivi, con i termini dei referti."),
            _ => ("In arrivo con la prossima versione", "Le foto di gel, piastre e vetrini con caso e data sull'immagine, GPS tolto e impronta nei Lavori."),
        };
        y += testo_a(p, a, x, y, cw, 17.0, Weight::Bold, k.ink, 22.0, 0) + 6.0;
        testo_a(p, b, x, y, cw, 13.5, Weight::Regular, k.muted, 19.0, 0);
    }

    /// L'avviso in fondo: compare per qualche secondo, toccandolo si va ai Lavori.
    fn disegna_avviso(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice) {
        let Some(b) = self.banco.as_mut() else { return };
        let Some((testo, quando)) = b.avviso.clone() else { return };
        if quando.elapsed().as_secs_f32() > 5.0 && !self.anim.calmo {
            b.avviso = None;
            return;
        }
        let x = 14.0;
        let cw = w - 28.0;
        let hh = super::casa::telefono::altezza_a(p, &testo, 13.0, Weight::Semibold, cw - 52.0, 18.0, 0) + 22.0;
        let y = h - hh - 16.0;
        p.shadow_pieno(x, y, cw, hh, 13.0, 14.0, 0.45, 6.0);
        p.rrect(x, y, cw, hh, 13.0, Some((0x14, 0x7A, 0x52)), None);
        p.icon(ICO_SPUNTA, x + 12.0, y + (hh - 20.0) / 2.0, 20.0, BIANCO);
        testo_a(p, &testo, x + 40.0, y + 11.0, cw - 52.0, 13.0, Weight::Semibold, BIANCO, 18.0, 0);
        let _ = k;
        self.colpi.push((Forma::R((x, y, cw, hh)), Azione::Banco(BanAz::Avviso)));
    }

    // ------------------------------------------------------------------ pezzi comuni alle schermate

    /// Il pannello chiaro in fondo (con l'ombra verso l'alto).
    pub(super) fn pannello_chiaro(&self, p: &mut Painter, k: &Cornice, r: R) {
        p.shadow_pieno(r.0, r.1, r.2, r.3, 17.0, 16.0, 0.5, -6.0);
        p.rrect(r.0, r.1, r.2, r.3, 17.0, Some(k.p_sf), None);
    }

    /// Le schede sopra il grafico (pillole bianche su vetro).
    pub(super) fn schede(&mut self, p: &mut Painter, x: f32, y: f32, nomi: &[&str], scelta: u8) -> f32 {
        let mut cx = x;
        for (i, n) in nomi.iter().enumerate() {
            let w = p.measure(n, 12.5, Weight::Bold) + 22.0;
            let on = i as u8 == scelta;
            let az = Azione::Banco(BanAz::Scheda(i as u8));
            if on {
                p.rrect(cx, y, w, 30.0, 15.0, Some(BIANCO), None);
            } else {
                p.rrect_a(cx, y, w, 30.0, 15.0, BIANCO, if self.premuto == Some(az) { 0.18 } else { 0.10 });
            }
            p.text(n, cx, y, w, 30.0, 12.5, Weight::Bold, if on { (0x20, 0x17, 0x29) } else { (0xE6, 0xDE, 0xF1) }, Align::Center);
            self.colpi.push((Forma::R((cx, y - 9.0, w, 48.0)), az));
            cx += w + 5.0;
        }
        30.0
    }

    /// Due riquadri affiancati «etichetta / valore grande».
    pub(super) fn coppia_valori(&self, p: &mut Painter, k: &Cornice, x: f32, y: f32, w: f32, a: (&str, &str), b: (&str, &str)) -> f32 {
        let cw = (w - 6.0) / 2.0;
        for (i, (et, val)) in [a, b].into_iter().enumerate() {
            let cx = x + i as f32 * (cw + 6.0);
            p.rrect(cx, y, cw, 48.0, 10.0, Some(k.p_alt), Some((k.p_line, 1.0)));
            let e = p.ellipsize(et, 11.5, Weight::Semibold, cw - 18.0);
            p.text(&e, cx + 9.0, y + 5.0, cw - 18.0, 16.0, 11.5, Weight::Semibold, k.p_mut, Align::Left);
            let v = p.ellipsize(&cedro::i18n::lit(val), 16.0, Weight::Bold, cw - 18.0);
            p.text(&cedro::i18n::lit(&v), cx + 9.0, y + 22.0, cw - 18.0, 22.0, 16.0, Weight::Bold, k.p_ink, Align::Left);
        }
        48.0
    }

    /// Le tessere delle uscite («fm»): icona, nome, due parole sotto. Una scelta alla volta.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tessere_uscita(&mut self, p: &mut Painter, k: &Cornice, x: f32, y: f32, w: f32, voci: &[(&str, &str, &str)], scelta: u8, c: (Rgb, Rgb)) -> f32 {
        let n = voci.len().max(1) as f32;
        let cw = (w - 6.0 * (n - 1.0)) / n;
        let hh = 62.0;
        for (i, (icona, nome, sotto)) in voci.iter().enumerate() {
            let cx = x + i as f32 * (cw + 6.0);
            let on = i as u8 == scelta;
            let az = Azione::Banco(BanAz::Uscita(i as u8));
            let fondo = if on { mix(k.p_sf, c.1, 0.2) } else if self.premuto == Some(az) { mix(k.p_alt, c.1, 0.12) } else { k.p_alt };
            p.rrect(cx, y, cw, hh, 11.0, Some(fondo), Some(if on { (c.0, 2.0) } else { (k.p_line, 1.0) }));
            icona_grad(p, cx + (cw - 24.0) / 2.0, y + 7.0, 24.0, c.0, c.1, icona);
            let nm = p.ellipsize(nome, 12.5, Weight::Bold, cw - 4.0);
            p.text(&nm, cx, y + 33.0, cw, 15.0, 12.5, Weight::Bold, k.p_ink, Align::Center);
            if !sotto.is_empty() {
                let st = p.ellipsize(sotto, 10.5, Weight::Semibold, cw - 4.0);
                p.text(&st, cx, y + 47.0, cw, 12.0, 10.5, Weight::Semibold, k.p_mut, Align::Center);
            }
            self.colpi.push((Forma::R((cx, y, cw, hh)), az));
        }
        hh
    }

    /// Il riquadro giallo «Sul telefono si guarda e si esporta…».
    pub(super) fn avviso_giallo(&self, p: &mut Painter, x: f32, y: f32, w: f32, testo: &str) -> f32 {
        let hh = super::casa::telefono::altezza_a(p, testo, 12.0, Weight::Semibold, w - 40.0, 16.5, 0) + 15.0;
        p.rrect(x, y, w, hh, 10.0, Some((0xFF, 0xF4, 0xD9)), Some(((0xF0, 0xD4, 0x8A), 1.0)));
        p.icon(ICO_INFO, x + 9.0, y + 8.0, 17.0, (0x5A, 0x41, 0x00));
        testo_a(p, testo, x + 32.0, y + 7.5, w - 40.0, 12.0, Weight::Semibold, (0x5A, 0x41, 0x00), 16.5, 0);
        hh
    }

    /// Il pulsante grande in fondo, sfumato col colore della schermata.
    pub(super) fn pulsante_grande(&mut self, p: &mut Painter, x: f32, y: f32, w: f32, testo: &str, icona: &str, c: Rgb) -> f32 {
        let hh = 50.0;
        let az = Azione::Banco(BanAz::Vai);
        let prem = self.premuto == Some(az);
        p.shadow_pieno(x, y, w, hh, 14.0, 10.0, 0.35, 8.0);
        p.rrect_vgrad(x, y, w, hh, 14.0, mix(c, BIANCO, if prem { 0.06 } else { 0.18 }), if prem { mix(c, (0, 0, 0), 0.12) } else { c });
        let tw = p.measure(testo, 16.0, Weight::Bold);
        let tot = tw + 30.0;
        let sx = x + (w - tot).max(0.0) / 2.0;
        p.icon(icona, sx, y + (hh - 20.0) / 2.0, 20.0, BIANCO);
        p.text(testo, sx + 30.0, y, w - (sx - x) - 30.0, hh, 16.0, Weight::Bold, BIANCO, Align::Left);
        self.colpi.push((Forma::R((x, y, w, hh)), az));
        hh
    }

    /// La schermata mentre il file si legge, o se non si è letto.
    pub(super) fn attesa_o_errore(&mut self, p: &mut Painter, w: f32, h: f32, k: &Cornice, c: (Rgb, Rgb)) -> bool {
        let Some(b) = self.banco.as_ref() else { return true };
        let Some(a) = b.aperto.as_ref() else { return true };
        match &a.dato {
            Some(Ok(_)) => false,
            None => {
                p.text("Sto leggendo il file…", 0.0, h * 0.42, w, 26.0, 15.0, Weight::Semibold, k.muted, Align::Center);
                true
            }
            Some(Err(e)) => {
                let e = e.clone();
                let x = 20.0;
                let mut y = h * 0.3;
                icona_grad(p, w / 2.0 - 23.0, y, 46.0, c.0, c.1, ICO_INFO);
                y += 62.0;
                y += testo_a(p, "Questo file non si apre", x, y, w - 40.0, 17.0, Weight::Bold, k.ink, 22.0, 0) + 6.0;
                y += testo_a(p, &cedro::i18n::lit(&e), x, y, w - 40.0, 13.5, Weight::Regular, k.muted, 19.0, 0) + 18.0;
                let bw = w - 40.0;
                let az = Azione::Banco(BanAz::Scegli);
                p.rrect(x, y, bw, 48.0, 13.0, Some(mix(k.frame, BIANCO, if self.premuto == Some(az) { 0.16 } else { 0.08 })), Some((k.line, 1.0)));
                p.text("Scegli un altro file", x, y, bw, 48.0, 14.5, Weight::Bold, k.ink, Align::Center);
                self.colpi.push((Forma::R((x, y, bw, 48.0)), az));
                true
            }
        }
    }

    // ------------------------------------------------------------------ tocchi a più dita e trascinamenti

    /// Il dito giù dentro il banco: il grafico lo prende (gate, scorrimento) prima dei pulsanti.
    pub(super) fn banco_giu(&mut self, x: f32, y: f32) -> bool {
        if self.banco.as_ref().is_some_and(|b| !b.nascosto && b.vista == Vista::FotoFatta) {
            return self.foto_giu(x, y);
        }
        if self.banco.as_ref().is_some_and(|b| !b.nascosto && b.vista == Vista::DettaFatta) {
            return self.detta_giu(x, y);
        }
        let Some(b) = self.banco.as_mut() else { return false };
        if b.nascosto || !Forma::R(b.area).dentro(x, y) {
            return false;
        }
        match b.vista {
            Vista::Vet => b.vet.giu(x, y),
            Vista::Cito if b.scheda == 0 && b.cito.foglio.is_none() => b.cito.giu(x, y, b.area),
            Vista::Seq => {
                b.seq.giu(x);
                true
            }
            // Sulla traccia si cambia campione; sulle tabelle si scorre, ma una riga toccata senza muovere il
            // dito resta un tocco; il gel lascia i tocchi alle corsie.
            Vista::Ele if b.scheda != 1 && b.corsa().is_some() => {
                b.ele.giu(x, y);
                b.scheda == 0
            }
            _ => false,
        }
    }

    pub(super) fn banco_muovi(&mut self, x: f32, y: f32) -> bool {
        if self.banco.as_ref().is_some_and(|b| b.vista == Vista::FotoFatta) {
            return self.foto_muovi(x, y);
        }
        if self.banco.as_ref().is_some_and(|b| b.vista == Vista::DettaFatta) {
            return self.detta_muovi(x, y);
        }
        let Some(b) = self.banco.as_mut() else { return false };
        let area = b.area;
        match b.vista {
            Vista::Vet => b.vet.muovi(x, y),
            Vista::Cito => {
                let Some(f) = b.fcs() else { return false };
                b.cito.muovi(&f, x, y, area)
            }
            Vista::Seq => {
                let Some(s) = b.sanger() else { return false };
                b.seq.muovi(&s, x, area)
            }
            Vista::Ele => {
                let Some(c) = b.corsa() else { return false };
                let scheda = b.scheda;
                b.ele.muovi(&c, scheda, x, y)
            }
            _ => false,
        }
    }

    pub(super) fn banco_su(&mut self) -> bool {
        let Some(b) = self.banco.as_mut() else { return false };
        let a = b.cito.su();
        let c = b.seq.su() | b.ele.su() | b.vet.su();
        let f = self.foto_su();
        let d = self.detta_su();
        a || c || f || d
    }

    /// Due dita sul grafico: per la sequenza allargano e stringono il cromatogramma.
    pub fn banco_pizzico(&mut self, a: (f32, f32), bb: (f32, f32), fine: bool) -> Effetto {
        let (ml, mt, _, _) = self.margini;
        let (a, bb) = ((a.0 - ml, a.1 - mt), (bb.0 - ml, bb.1 - mt));
        let Some(b) = self.banco.as_mut() else { return Effetto::Niente };
        if b.vista == Vista::Vet {
            b.vet.pizzico(a, bb, fine);
            return Effetto::Ridisegna;
        }
        if b.vista == Vista::Seq {
            if let Some(s) = b.sanger() {
                b.seq.pizzico(&s, a, bb, fine, b.area);
                return Effetto::Ridisegna;
            }
        }
        Effetto::Niente
    }

    /// Il visore dei vetrini è aperto (un file di annotazioni si abbina al vetrino che si guarda).
    pub fn banco_vetrino_aperto(&self) -> bool {
        self.banco.as_ref().is_some_and(|b| !b.nascosto && b.vista == Vista::Vet)
    }

    /// Il vetrino è arrivato insieme al suo GeoJSON: le regioni si vedono subito, senza il tocco su «Annotazioni».
    pub fn banco_accendi_annotazioni(&mut self) {
        if let Some(b) = self.banco.as_mut().filter(|b| !b.nascosto && b.vista == Vista::Vet) {
            b.vet.ann = true;
        }
    }

    /// Il visore dei vetrini aspetta tessere, miniatura o annotazioni: va ridisegnato a ogni fotogramma.
    pub fn banco_in_attesa(&self) -> bool {
        self.banco.as_ref().is_some_and(|b| !b.nascosto && b.vista == Vista::Vet && b.vet.in_attesa())
    }

    /// Il banco vuole due dita (il cromatogramma).
    pub fn banco_due_dita(&self) -> bool {
        !self.seg.aperto && self.banco.as_ref().is_some_and(|b| !b.nascosto && ((b.vista == Vista::Seq && b.sanger().is_some()) || (b.vista == Vista::Vet && b.vet.vuole_due_dita())))
    }
}

/// L'icona a gradiente (`.ic` dell'anteprima): piastrella con l'icona bianca.
pub fn icona_grad(p: &mut Painter, x: f32, y: f32, s: f32, c: Rgb, cb: Rgb, icona: &str) {
    let r = (s * 0.3).round();
    p.shadow_pieno(x, y, s, s, r, s * 0.18, 0.28, s * 0.14);
    p.rrect_vgrad(x, y, s, s, r, cb, c);
    p.rrect_line(x, y, s, s, r, BIANCO, 1.0, 0.25, None);
    let k = (s * 0.58).round();
    p.icon(icona, x + (s - k) / 2.0, y + (s - k) / 2.0, k, BIANCO);
}

/// Un numero intero all'italiana (18.730).
pub fn intero(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Una percentuale con una cifra decimale e la virgola (62,4 %).
pub fn percento(n: usize, tot: usize) -> String {
    if tot == 0 {
        return "—".into();
    }
    format!("{:.1} %", 100.0 * n as f64 / tot as f64).replace('.', ",")
}

// Per gli esempi che disegnano le schermate sul computer (android/examples/vista_banco.rs).
impl App {
    pub fn vista_banco(&mut self, az: BanAz) -> Effetto {
        self.azione_banco(az)
    }

    /// Il file aperto nel banco è stato letto (bene o male).
    pub fn banco_pronto(&self) -> bool {
        self.banco.as_ref().and_then(|b| b.aperto.as_ref()).is_some_and(|a| a.dato.is_some() || a.arrivo.lock().map(|g| g.is_some()).unwrap_or(false))
    }
}
