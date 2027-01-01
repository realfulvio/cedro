//! Fotografie della pagina delle Impostazioni senza schermo: ogni sezione, la ricerca, la tendina
//! della lingua, nei temi Cedro e in uno degli altri. `cargo run --example imp_foto -- <cartella>`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::ui::core::Act;
use cedro::ui::impostazioni::ImpAct;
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

/// Disegna finché le animazioni non sono ferme (al massimo un paio di secondi).
fn settle(s: &mut Screen, size: (u32, u32)) {
    let t = Instant::now();
    loop {
        s.pump();
        s.render(size.0, size.1, 1.0);
        if (!s.gliding() && t.elapsed() > Duration::from_millis(700)) || t.elapsed() > Duration::from_secs(3) {
            break;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn main() {
    if std::env::var("LANG_FOTO").is_ok_and(|v| v == "en") {
        cedro::i18n::set(cedro::i18n::Lang::En);
        cedro::i18n::record_misses(true);
    } else {
        cedro::i18n::set(cedro::i18n::Lang::It);
        cedro::i18n::fix();
    }
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "foto-imp".into()));
    std::fs::create_dir_all(&out).unwrap();
    let size = (1440u32, 920u32);
    let mut plat = Finta;
    for theme in [ThemeId::Cedro, ThemeId::CedroNotte, ThemeId::CedroCarta, ThemeId::CedroPulito, ThemeId::CedroLabs, ThemeId::LabsPulito] {
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.simple = false;
        s.render(size.0, size.1, 1.0);
        s.act(Act::OpenSettings, &mut plat);
        // Il tema scelto nella pagina si vede subito su tutta la finestra.
        s.act(Act::Imp(ImpAct::Theme(theme)), &mut plat);
        if theme != ThemeId::Cedro {
            s.act(Act::Imp(ImpAct::Nav(1)), &mut plat);
        }
        // Le miniature dei temi si disegnano in un altro filo: si aspetta che ci siano.
        std::thread::sleep(Duration::from_millis(2500));
        settle(&mut s, size);
        let key = theme.key();
        s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-0-generale.png"))).unwrap();
        if theme != ThemeId::Cedro {
            continue;
        }
        let names = ["generale", "aspetto", "ruota", "salvataggio", "qualita", "ocr", "aggiornamenti", "sistema", "informazioni"];
        for (i, name) in names.iter().enumerate().skip(1) {
            s.act(Act::Imp(ImpAct::Nav(i as u8)), &mut plat);
            settle(&mut s, size);
            s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-{i}-{name}.png"))).unwrap();
        }
        // La ricerca.
        s.act(Act::Imp(ImpAct::Nav(0)), &mut plat);
        if let Some(imp) = s.ui.imp.as_mut() {
            imp.query = "tema".into();
        }
        settle(&mut s, size);
        s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-ricerca.png"))).unwrap();
        // La tendina della lingua, e due modifiche in sospeso.
        if let Some(imp) = s.ui.imp.as_mut() {
            imp.query.clear();
            imp.s.notify = !imp.s.notify;
            imp.s.quality = 60;
        }
        s.act(Act::Imp(ImpAct::Lingua), &mut plat);
        settle(&mut s, size);
        s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-lingua.png"))).unwrap();
        // Esc chiude la tendina, Annulla torna indietro, Esc chiude la pagina.
        s.act(Act::Imp(ImpAct::DropClose), &mut plat);
        s.act(Act::Imp(ImpAct::Cancel), &mut plat);
        assert_eq!(s.ui.imp.as_ref().map(|i| i.changes()), Some(0), "Annulla deve togliere le modifiche");
        s.act(Act::OpenSettings, &mut plat);
        assert!(!s.impostazioni_aperte(), "il pulsante della barra chiude la pagina");
        settle(&mut s, size);
        s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-chiusa.png"))).unwrap();
    }
    for m in cedro::i18n::misses() {
        println!("SENZA TRADUZIONE: {m}");
    }
    println!("foto in {}", out.display());
}
