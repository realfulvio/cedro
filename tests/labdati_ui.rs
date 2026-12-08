//! Cedro 4 Labs, «Analizza citometria» e «Leggi sequenze»: la finestra senza schermo vero. Si fanno
//! un FCS e una corsa SCF finti (con popolazioni e picchi credibili), si guardano tutte le schede, si
//! disegna un gate, si converte e si ritrovano i file. Con `CEDRO_PNG_OUT` si salvano le schermate.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

use cedro::ui::core::Act;
use cedro::ui::labdati::{CitoAct, EsceCito, EsceSeq, SeqAct, VistaCito, VistaSeq};
use cedro::ui::model::{FileState, Lab};
use cedro::ui::screen::{Key, Platform, Screen, Surface};
use cedro::ui::theme::ThemeId;

mod labdati_finti;
use labdati_finti::{fcs_finto, scf_finto};

struct Finta;

impl Platform for Finta {
    fn pick_files(&mut self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn pick_folder(&mut self, _: &str) -> Option<PathBuf> {
        None
    }
    fn open_path(&mut self, _: &Path) {}
    fn copy_text(&mut self, _: &str) {}
    fn paste_text(&mut self) -> Option<String> {
        None
    }
    fn open_guide(&mut self) {}
    fn open_settings(&mut self) {}
    fn minimize(&mut self) {}
    fn toggle_maximize(&mut self) {}
    fn close(&mut self) {}
    fn open_full(&mut self) {}
}

static UNA_VOLTA: Once = Once::new();

fn ambiente() {
    UNA_VOLTA.call_once(|| {
        let casa = std::env::temp_dir().join(format!("cedro-test-labdati-casa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&casa);
        std::fs::create_dir_all(&casa).unwrap();
        std::env::set_var("HOME", &casa);
        std::env::remove_var("APPDATA");
        cedro::i18n::fix();
        cedro::i18n::set(cedro::i18n::Lang::It);
    });
}

fn cartella(nome: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cedro-test-labdati-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn aspetta(s: &mut Screen, secondi: u64, fatto: impl Fn(&Screen) -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secondi) {
        s.pump();
        let (w, h) = s.preferred_size();
        let _ = s.render(w as u32, h as u32, 1.0);
        if fatto(s) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    fatto(s)
}

fn foto(s: &mut Screen, nome: &str) {
    let (w, h) = s.preferred_size();
    for _ in 0..3 {
        let _ = s.render(w as u32, h as u32, 1.0);
    }
    if let Some(out) = std::env::var_os("CEDRO_PNG_OUT").map(PathBuf::from) {
        std::fs::create_dir_all(&out).unwrap();
        s.render(w as u32, h as u32, 1.0).save_png(&out.join(format!("{nome}.png"))).unwrap();
    }
}

fn schermo() -> Screen {
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    s.request_appearance(ThemeId::CedroLabs, false);
    s
}

fn finito(s: &mut Screen) {
    assert!(aspetta(s, 90, |s| s.app.files.iter().all(|f| f.state == FileState::Done || f.state == FileState::Failed) && !s.app.busy()), "il lavoro non è finito");
}

#[test]
fn citometria_si_guarda_si_gatea_e_si_converte() {
    ambiente();
    let dir = cartella("cito");
    let mut plat = Finta;
    let mut s = schermo();
    s.act(Act::Lab(Lab::Citometria), &mut plat);
    foto(&mut s, "cito-vuota");
    let path = dir.join("Tubo 1 CD3 CD19.fcs");
    std::fs::write(&path, fcs_finto(20000)).unwrap();
    s.drop_files(vec![path.clone()]);
    assert!(aspetta(&mut s, 30, |s| s.app.cito_corrente().is_some()), "il file FCS non è stato letto");
    let (_, f) = s.app.cito_corrente().unwrap();
    assert_eq!(f.eventi, 20000);
    assert!(f.compensato, "la matrice del file si applica per guardare");
    // Il primo dot plot è FSC-A / SSC-A.
    let sc = s.app.cito_scelte_per(&f);
    assert_eq!((f.parametri[sc.px].nome.as_str(), f.parametri[sc.py].nome.as_str()), ("FSC-A", "SSC-A"));
    foto(&mut s, "cito-dot");

    // Un gate sui linfociti, trascinando sul grafico (in valori veri).
    s.app.cito_premi((35000.0, 8000.0));
    s.app.cito_muovi((90000.0, 42000.0));
    foto(&mut s, "cito-trascina");
    s.app.cito_rilascia();
    assert_eq!(s.app.cito.scelte.gate.len(), 1);
    assert_eq!(s.app.cito.scelte.gate[0].nome, "P1");
    // Un clic fermo non fa un gate.
    s.app.cito_premi((50000.0, 20000.0));
    s.app.cito_rilascia();
    assert_eq!(s.app.cito.scelte.gate.len(), 1);
    // Dentro P1, CD3 contro CD19: i T e i B.
    s.act(Act::Cito(CitoAct::Mostra(Some(0))), &mut plat);
    let fitc = f.parametri.iter().position(|p| p.nome == "FITC-A").unwrap();
    let pe = f.parametri.iter().position(|p| p.nome == "PE-A").unwrap();
    s.act(Act::Cito(CitoAct::Asse(0, fitc)), &mut plat);
    s.act(Act::Cito(CitoAct::Asse(1, pe)), &mut plat);
    s.app.cito_premi((2000.0, 10.0));
    s.app.cito_muovi((100000.0, 1500.0));
    s.app.cito_rilascia();
    assert_eq!(s.app.cito.scelte.gate.len(), 2);
    assert_eq!(s.app.cito.scelte.gate[1].dentro, Some(0));
    foto(&mut s, "cito-gate");
    s.act(Act::Cito(CitoAct::Scala(cedro::citometria::Scala::Biesponenziale)), &mut plat);
    foto(&mut s, "cito-biesponenziale");
    s.act(Act::Cito(CitoAct::Vista(VistaCito::Istogramma)), &mut plat);
    foto(&mut s, "cito-istogramma");
    s.act(Act::Cito(CitoAct::Vista(VistaCito::Tabella)), &mut plat);
    foto(&mut s, "cito-tabella");
    s.act(Act::Cito(CitoAct::Scambia), &mut plat);
    let sc = s.app.cito_scelte_per(&f);
    assert_eq!((sc.px, sc.py), (pe, fitc));

    // Si converte: Excel, CSV dei soli eventi del gate T, grafico e copia anonima.
    s.act(Act::Cito(CitoAct::Vista(VistaCito::Dot)), &mut plat);
    s.act(Act::Cito(CitoAct::Mostra(Some(1))), &mut plat);
    for u in [EsceCito::Csv, EsceCito::Grafico, EsceCito::Anonimo] {
        s.act(Act::Cito(CitoAct::Esce(u)), &mut plat);
    }
    s.act(Act::Cito(CitoAct::SoloGate(true)), &mut plat);
    s.act(Act::Start, &mut plat);
    finito(&mut s);
    let fl = &s.app.files[0];
    assert_eq!(fl.state, FileState::Done, "{}", fl.message);
    for nome in ["Tubo 1 CD3 CD19.xlsx", "Tubo 1 CD3 CD19_eventi.csv", "Tubo 1 CD3 CD19_grafico.png", "Tubo 1 CD3 CD19_anonimo.fcs"] {
        assert!(dir.join(nome).is_file(), "manca {nome}");
    }
    // Il CSV ha solo i T dentro P1 (circa il 45% di 20000, meno chi esce dal gate sulla morfologia).
    let csv = std::fs::read_to_string(dir.join("Tubo 1 CD3 CD19_eventi.csv")).unwrap();
    let righe = csv.lines().count() - 1;
    assert!((5000..10000).contains(&righe), "{righe} eventi nel CSV");
    // La copia anonima non ha più il nome del paziente ma ha gli stessi eventi.
    let anon = std::fs::read(dir.join("Tubo 1 CD3 CD19_anonimo.fcs")).unwrap();
    assert!(!String::from_utf8_lossy(&anon).contains("Paziente Prova"));
    assert_eq!(cedro::citometria::fcs::leggi_byte(&anon).unwrap().eventi, 20000);
    foto(&mut s, "cito-fatto");

    // Togliendo P1 va via anche il gate dentro di lui.
    s.act(Act::Cito(CitoAct::TogliGate(0)), &mut plat);
    assert!(s.app.cito.scelte.gate.is_empty());
    assert_eq!(s.app.cito.mostra, None);
    // Annulla li rimette tutti e due (e si torna a guardare quello di prima); Ctrl+Y li ritoglie.
    let _ = s.render(1536, 1024, 1.0);
    let (_, sopra) = s.button_of(&Act::UndoHere(true)).expect("la freccia «Annulla» si vede in alto");
    assert_eq!(sopra, Act::UndoHere(true));
    s.act(Act::UndoHere(true), &mut plat);
    assert_eq!(s.app.cito.scelte.gate.len(), 2);
    assert_eq!(s.app.cito.mostra, Some(1));
    assert!(s.key(Key::Redo, &mut plat));
    assert!(s.app.cito.scelte.gate.is_empty());
    assert!(s.key(Key::Undo, &mut plat));
    assert!(s.key(Key::Undo, &mut plat));
    assert_eq!(s.app.cito.scelte.gate.len(), 1, "un passo indietro ancora: sparisce il gate dentro P1");
    foto(&mut s, "cito-annulla");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sequenze_si_guardano_e_si_convertono() {
    ambiente();
    let dir = cartella("seq");
    let mut plat = Finta;
    let mut s = schermo();
    s.act(Act::Lab(Lab::Sequenze), &mut plat);
    let path = dir.join("Campione 16S.scf");
    std::fs::write(&path, scf_finto()).unwrap();
    s.drop_files(vec![path.clone()]);
    assert!(aspetta(&mut s, 30, |s| s.app.seq_corrente().is_some()), "la corsa non è stata letta");
    let (_, run) = s.app.seq_corrente().unwrap();
    assert_eq!(run.len(), 650);
    let (ta, tb) = run.taglio(cedro::sequenze::SOGLIA_Q20);
    assert!(ta > 5 && tb < 650 && tb > ta + 400, "tratto buono {ta}-{tb}");
    foto(&mut s, "seq-cromatogramma");
    s.act(Act::Seq(SeqAct::Passo(1)), &mut plat);
    assert!(s.app.seq.centro > 0.0);
    s.app.seq_panoramica(0.97);
    foto(&mut s, "seq-cromatogramma-fine");
    s.act(Act::Seq(SeqAct::Inverso), &mut plat);
    s.app.seq_panoramica(0.0);
    foto(&mut s, "seq-inverso");
    s.act(Act::Seq(SeqAct::Inverso), &mut plat);
    s.act(Act::Seq(SeqAct::Vista(VistaSeq::Sequenza)), &mut plat);
    foto(&mut s, "seq-sequenza");
    s.act(Act::Seq(SeqAct::Vista(VistaSeq::Qualita)), &mut plat);
    foto(&mut s, "seq-qualita");

    for u in [EsceSeq::Fastq, EsceSeq::Pdf, EsceSeq::Testo, EsceSeq::Excel] {
        s.act(Act::Seq(SeqAct::Esce(u)), &mut plat);
    }
    s.act(Act::Start, &mut plat);
    finito(&mut s);
    let fl = &s.app.files[0];
    assert_eq!(fl.state, FileState::Done, "{}", fl.message);
    for nome in ["Campione 16S.fasta", "Campione 16S.fastq", "Campione 16S_cromatogramma.pdf", "Campione 16S_sequenza.txt", "Campione 16S.xlsx"] {
        assert!(dir.join(nome).is_file(), "manca {nome}");
    }
    // Il FASTA ha solo il tratto buono.
    let fasta = std::fs::read_to_string(dir.join("Campione 16S.fasta")).unwrap();
    let basi: usize = fasta.lines().skip(1).map(|l| l.trim().len()).sum();
    assert_eq!(basi, tb - ta);
    foto(&mut s, "seq-fatto");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inizio_cerca_i_formati() {
    ambiente();
    let mut plat = Finta;
    let mut s = schermo();
    s.act(Act::Lab(Lab::Home), &mut plat);
    foto(&mut s, "inizio");
    s.app.labs_cerca = "fcs".into();
    foto(&mut s, "inizio-cerca-fcs");
    s.app.labs_cerca = "tecan".into();
    foto(&mut s, "inizio-cerca-tecan");
    s.app.labs_cerca = "zzz".into();
    foto(&mut s, "inizio-cerca-niente");
}
