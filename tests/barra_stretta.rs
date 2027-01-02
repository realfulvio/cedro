//! La barra sopra il file nella finestra più piccola, in tutte le lingue: i comandi non si coprono a vicenda.
//! In Trascrivi le tre viste («Solo onda», «Onda e testo», «Solo testo») finivano sopra «Rimuovi».

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::i18n::{self, Lang};
use cedro::ui::core::Act;
use cedro::ui::model::Lab;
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

/// Un secondo di suono vero, così l'onda si legge.
fn wav(path: &Path) {
    let n = 16000u32;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n * 2).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&16000u32.to_le_bytes());
    b.extend_from_slice(&32000u32.to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(n * 2).to_le_bytes());
    for i in 0..n {
        b.extend_from_slice(&(((i as f32 * 0.17).sin() * 9000.0) as i16).to_le_bytes());
    }
    std::fs::write(path, b).unwrap();
}

/// Disegna nella finestra più piccola finché ci sono tutti i comandi.
fn aspetta(s: &mut Screen, acts: &[Act], dove: &str) -> (u32, u32) {
    let (w, h) = s.min_size();
    let t = Instant::now();
    loop {
        s.pump();
        let _ = s.render(w as u32, h as u32, 1.0);
        if acts.iter().all(|a| s.button_of(a).is_some()) {
            break;
        }
        let mancano: Vec<&Act> = acts.iter().filter(|a| s.button_of(a).is_none()).collect();
        assert!(t.elapsed() < Duration::from_secs(20), "{dove}: mancano {mancano:?}");
        std::thread::sleep(Duration::from_millis(15));
    }
    (w as u32, h as u32)
}

/// Nessun comando della barra ne copre un altro.
fn separati(s: &mut Screen, acts: &[Act], dove: &str) {
    let (w, h) = aspetta(s, acts, dove);
    if let Some(out) = std::env::var_os("CEDRO_PNG_OUT").map(PathBuf::from) {
        std::fs::create_dir_all(&out).unwrap();
        s.render(w, h, 1.0).save_png(&out.join(format!("{dove}.png"))).unwrap();
    }
    let r: Vec<_> = acts.iter().map(|a| s.button_of(a).unwrap().0).collect();
    for i in 0..r.len() {
        for j in i + 1..r.len() {
            let (a, b) = (r[i], r[j]);
            let sopra = a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
            assert!(!sopra, "{dove}: {:?} {a:?} e {:?} {b:?} si coprono", acts[i], acts[j]);
        }
    }
}

#[test]
fn i_comandi_della_barra_non_si_coprono() {
    i18n::fix();
    let dir = std::env::temp_dir().join(format!("cedro-prova-barra-stretta-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let audio = dir.join("Consiglio comunale.wav");
    wav(&audio);
    let pdf = dir.join("Circolare.pdf");
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/circolare.pdf"), &pdf).unwrap();
    // Con il pannello di destra com'è di partenza e allargato fin dove si può.
    for (theme, lato) in [(ThemeId::Cedro, None), (ThemeId::CedroPulito, None), (ThemeId::CedroPulito, Some(2000.0))] {
        let largo = if lato.is_some() { "-largo" } else { "" };
        for lang in Lang::ALL {
            i18n::set(lang);
            let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
            s.request_appearance(theme, false);
            s.ui.calm = true;
            s.ui.side_w = lato;
            s.act(Act::Lab(Lab::Trascrivi), &mut Finta);
            s.drop_files(vec![audio.clone()]);
            separati(&mut s, &[Act::AddFiles, Act::AddFolder, Act::Remove(0), Act::TrView(0), Act::TrView(1), Act::TrView(2)], &format!("trascrivi-{}-{lang:?}{largo}", theme.key()));

            let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
            s.request_appearance(theme, false);
            s.ui.calm = true;
            s.ui.side_w = lato;
            s.act(Act::Lab(Lab::Pdf), &mut Finta);
            s.drop_files(vec![pdf.clone()]);
            s.app.set_action("pages");
            // I comandi di «Pagine» si accendono con le pagine scelte.
            aspetta(&mut s, &[Act::PagesAll(0)], "pagine");
            s.act(Act::PagesAll(0), &mut Finta);
            separati(&mut s, &[Act::AddFiles, Act::AddFolder, Act::Remove(0), Act::PagesRotate(0, -1), Act::PagesRotate(0, 1), Act::PagesRemove(0), Act::PagesExtract(0)], &format!("pagine-{}-{lang:?}{largo}", theme.key()));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
