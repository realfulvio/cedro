//! Fotografie della pagina Guida senza schermo: ogni capitolo nel tema Cedro, qualche capitolo negli
//! altri temi, la ricerca e una domanda aperta. `cargo run --example guida_foto -- <cartella>`
//! (`LANG_FOTO=en` per l'inglese).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::ui::core::{Act, Field};
use cedro::ui::guida::GuidaAct;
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

/// Disegna finché lo scorrimento è fermo.
fn settle(s: &mut Screen, size: (u32, u32)) {
    let t = Instant::now();
    loop {
        s.pump();
        s.render(size.0, size.1, 1.0);
        if (!s.gliding() && t.elapsed() > Duration::from_millis(800)) || t.elapsed() > Duration::from_secs(3) {
            break;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn main() {
    let en = std::env::var("LANG_FOTO").is_ok_and(|v| v == "en");
    if en {
        cedro::i18n::set(cedro::i18n::Lang::En);
        cedro::i18n::record_misses(true);
    } else {
        cedro::i18n::set(cedro::i18n::Lang::It);
        cedro::i18n::fix();
    }
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "foto-guida".into()));
    std::fs::create_dir_all(&out).unwrap();
    let size = (1440u32, 920u32);
    let mut plat = Finta;
    for theme in [ThemeId::Cedro, ThemeId::CedroNotte, ThemeId::CedroPulito, ThemeId::CedroLabs, ThemeId::LabsPulito, ThemeId::WindowsEssenziale] {
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(theme, false);
        s.simple = false;
        settle(&mut s, size);
        s.act(Act::OpenGuide, &mut plat);
        settle(&mut s, size);
        let key = theme.key();
        s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-00.png"))).unwrap();
        let tutti = theme == ThemeId::Cedro;
        let capitoli: Vec<u8> = if tutti { (0..23).collect() } else { vec![9, 15] };
        for i in capitoli {
            s.act(Act::Guida(GuidaAct::Nav(i)), &mut plat);
            settle(&mut s, size);
            s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-{:02}.png", i + 1))).unwrap();
        }
        if tutti {
            // Una domanda aperta e la ricerca.
            s.act(Act::Guida(GuidaAct::Nav(22)), &mut plat);
            s.act(Act::Guida(GuidaAct::Domanda(0)), &mut plat);
            settle(&mut s, size);
            s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-domanda.png"))).unwrap();
            s.act(Act::Edit(Field::GuidaCerca), &mut plat);
            s.text_input("fcs");
            settle(&mut s, size);
            s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-cerca.png"))).unwrap();
        }
    }
    if en {
        let m = cedro::i18n::misses();
        if !m.is_empty() {
            eprintln!("senza traduzione ({}):", m.len());
            for t in m {
                eprintln!("{t}");
            }
        }
    }
}
