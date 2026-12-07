//! Cedro 4 Labs, «Salva immagini e vetrini» con un vetrino: le righe SVS e OME-TIFF ci sono (prima
//! di JPEG e TIFF), si sceglie SVS, si salva e il file è un vetrino Aperio con i suoi livelli. Con
//! `CEDRO_PNG_OUT` si salvano le schermate.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::ui::core::Act;
use cedro::ui::model::{FileState, Lab};
use cedro::ui::screen::{Platform, Screen, Surface};
use cedro::ui::theme::ThemeId;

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

#[test]
fn un_vetrino_si_salva_in_svs_dalla_pagina_immagini() {
    let casa = std::env::temp_dir().join(format!("cedro-test-vetrini-casa-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&casa);
    std::fs::create_dir_all(&casa).unwrap();
    std::env::set_var("HOME", &casa);
    std::env::remove_var("APPDATA");
    cedro::i18n::fix();
    cedro::i18n::set(cedro::i18n::Lang::It);
    let dir = std::env::temp_dir().join(format!("cedro-test-vetrini-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("Caso 12 HE.svs");
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs"), &src).unwrap();

    let mut plat = Finta;
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    s.request_appearance(ThemeId::CedroLabs, false);
    s.act(Act::Lab(Lab::Immagini), &mut plat);
    s.drop_files(vec![src.clone()]);
    assert!(aspetta(&mut s, 30, |s| s.app.first_slide().is_some()), "il vetrino non è stato riconosciuto");
    // Le voci del vetrino ci sono, l'SVS per primo.
    let tools: Vec<&str> = s.app.tools().iter().map(|t| t.id).collect();
    assert!(tools.contains(&"svs") && tools.contains(&"ometiff"), "{tools:?}");
    foto(&mut s, "vetrino-pannello");
    s.act(Act::Action("svs"), &mut plat);
    assert_eq!(s.app.action, "svs");
    foto(&mut s, "vetrino-svs-scelto");
    s.act(Act::Start, &mut plat);
    assert!(aspetta(&mut s, 90, |s| s.app.files.iter().all(|f| f.state == FileState::Done || f.state == FileState::Failed) && !s.app.busy()), "il lavoro non è finito");
    let f = &s.app.files[0];
    assert_eq!(f.state, FileState::Done, "{}", f.message);
    let out = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).find(|p| p != &src && p.extension().is_some_and(|e| e == "svs")).expect("manca l'SVS");
    assert!(cedro::svs::is_slide(&out), "{}", out.display());
    let v = cedro::svs::Slide::open(&out).unwrap();
    assert_eq!(v.vendor, cedro::svs::Vendor::Aperio);
    foto(&mut s, "vetrino-svs-fatto");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&casa);
}
