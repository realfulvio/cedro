//! «Analizza citometria», «Leggi sequenze» e «Inizio» in inglese: nessun testo deve restare in italiano.
//! La lingua è una sola per tutto il processo, per questo la prova sta in un file a parte.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::i18n::{misses, record_misses, set, Lang};
use cedro::ui::core::Act;
use cedro::ui::labdati::{CitoAct, EsceCito, EsceSeq, SeqAct, VistaCito, VistaSeq};
use cedro::ui::model::{FileState, Lab};
use cedro::ui::screen::{Platform, Screen, Surface};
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

fn disegna(s: &mut Screen) {
    let (w, h) = s.preferred_size();
    for _ in 0..2 {
        let _ = s.render(w as u32, h as u32, 1.0);
    }
}

#[test]
fn nessun_testo_resta_in_italiano() {
    let casa = std::env::temp_dir().join(format!("cedro-test-labdati-en-casa-{}", std::process::id()));
    let dir = std::env::temp_dir().join(format!("cedro-test-labdati-en-{}", std::process::id()));
    for d in [&casa, &dir] {
        let _ = std::fs::remove_dir_all(d);
        std::fs::create_dir_all(d).unwrap();
    }
    std::env::set_var("HOME", &casa);
    std::env::remove_var("APPDATA");
    cedro::i18n::fix();
    set(Lang::En);
    record_misses(true);
    let mut plat = Finta;

    // «Inizio»: le tessere e la ricerca.
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    s.request_appearance(ThemeId::CedroLabs, false);
    s.act(Act::Lab(Lab::Home), &mut plat);
    disegna(&mut s);
    for q in ["fcs", "ab1", "tecan", "zzz"] {
        s.app.labs_cerca = q.into();
        disegna(&mut s);
    }
    s.app.labs_cerca.clear();

    // La citometria.
    s.act(Act::Lab(Lab::Citometria), &mut plat);
    disegna(&mut s);
    let path = dir.join("Tube.fcs");
    std::fs::write(&path, fcs_finto(5000)).unwrap();
    s.drop_files(vec![path.clone()]);
    assert!(aspetta(&mut s, 30, |s| s.app.cito_corrente().is_some()));
    s.app.cito_premi((35000.0, 8000.0));
    s.app.cito_muovi((90000.0, 42000.0));
    disegna(&mut s);
    s.app.cito_rilascia();
    for v in [VistaCito::Dot, VistaCito::Istogramma, VistaCito::Tabella] {
        s.act(Act::Cito(CitoAct::Vista(v)), &mut plat);
        disegna(&mut s);
        s.act(Act::Cito(CitoAct::Mostra(Some(0))), &mut plat);
        disegna(&mut s);
    }
    s.act(Act::Cito(CitoAct::Mostra(None)), &mut plat);
    s.act(Act::Cito(CitoAct::SoloGate(true)), &mut plat);
    disegna(&mut s);
    s.act(Act::Cito(CitoAct::MenuAsse(0)), &mut plat);
    disegna(&mut s);
    s.act(Act::Cito(CitoAct::Mostra(Some(0))), &mut plat);
    for u in [EsceCito::Csv, EsceCito::Grafico, EsceCito::Anonimo] {
        s.act(Act::Cito(CitoAct::Esce(u)), &mut plat);
    }
    s.act(Act::Start, &mut plat);
    assert!(aspetta(&mut s, 60, |s| !s.app.busy() && s.app.files.iter().all(|f| matches!(f.state, FileState::Done | FileState::Failed))));
    assert_eq!(s.app.files[0].state, FileState::Done, "{}", s.app.files[0].message);
    disegna(&mut s);

    // Le sequenze.
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    s.request_appearance(ThemeId::CedroLabs, false);
    s.act(Act::Lab(Lab::Sequenze), &mut plat);
    disegna(&mut s);
    let path = dir.join("Run.scf");
    std::fs::write(&path, scf_finto()).unwrap();
    s.drop_files(vec![path.clone()]);
    assert!(aspetta(&mut s, 30, |s| s.app.seq_corrente().is_some()));
    for v in [VistaSeq::Cromatogramma, VistaSeq::Sequenza, VistaSeq::Qualita] {
        s.act(Act::Seq(SeqAct::Vista(v)), &mut plat);
        disegna(&mut s);
    }
    s.act(Act::Seq(SeqAct::Inverso), &mut plat);
    s.act(Act::Seq(SeqAct::Taglia), &mut plat);
    disegna(&mut s);
    s.act(Act::Seq(SeqAct::Taglia), &mut plat);
    for u in [EsceSeq::Fastq, EsceSeq::Pdf, EsceSeq::Testo, EsceSeq::Excel] {
        s.act(Act::Seq(SeqAct::Esce(u)), &mut plat);
    }
    s.act(Act::Start, &mut plat);
    assert!(aspetta(&mut s, 60, |s| !s.app.busy() && s.app.files.iter().all(|f| matches!(f.state, FileState::Done | FileState::Failed))));
    assert_eq!(s.app.files[0].state, FileState::Done, "{}", s.app.files[0].message);
    disegna(&mut s);

    // Restano senza traduzione solo i nomi uguali in inglese e i testi della cornice (che qui si traducono due volte).
    const UGUALI: [&str; 28] = [
        "CSV", "Cedro", "4 Labs", "Home", "Jobs", "Transcribe and", "Excel", "FASTA", "FASTQ", "X", "Y", "Dot plot", "Gate", "CV", "PDF", "DICOM", "SVS · NDPI · MRXS", "FCS · LMD", "AB1 · SCF", "Q20", "Q30", "Word", "ACGT", "CV %", "Base", "In", "Multiplex", "qPCR",
    ];
    let mancano: Vec<String> = misses()
        .into_iter()
        .filter(|m| m.chars().count() > 1 && !UGUALI.contains(&m.as_str()) && !m.starts_with("+ Case") && !m.starts_with("Convert ") && !m.starts_with("Prepare ") && !m.starts_with("Remove ") && !m.starts_with("Save ") && !m.starts_with("Sign ") && !m.starts_with("Transcribe") && !m.starts_with("Work on") && !m.starts_with("Analyse ") && !m.starts_with("Read ") && !m.starts_with("Example: ") && !e_misura(m))
        .collect();
    fn e_misura(m: &str) -> bool {
        m.split_once(' ').is_some_and(|(n, u)| n.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') && matches!(u, "B" | "KB" | "MB" | "GB"))
    }
    assert!(mancano.is_empty(), "testi rimasti in italiano:\n{}", mancano.join("\n"));
    let _ = std::fs::remove_dir_all(&dir);
}
