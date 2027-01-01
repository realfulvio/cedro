//! Fotografie di «Segnala un problema» senza schermo: il fumetto in ogni tema, la finestrella, la foto con
//! una parte coperta, il registro, gli esiti e la domanda dopo una chiusura improvvisa.
//! `cargo run --example segnala_foto -- <cartella>`

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::segnala::{Crash, Esito};
use cedro::ui::core::Act;
use cedro::ui::screen::{Platform, Screen, Surface};
use cedro::ui::segnala::{Fase, SegAct};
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

fn settle(s: &mut Screen, size: (u32, u32)) {
    let t = Instant::now();
    let mut n = 0;
    loop {
        s.pump();
        s.render(size.0, size.1, 1.0);
        n += 1;
        if n >= 4 && ((!s.gliding() && t.elapsed() > Duration::from_millis(500)) || t.elapsed() > Duration::from_secs(4)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn main() {
    cedro::i18n::set(cedro::i18n::Lang::It);
    cedro::i18n::fix();
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "foto-segnala".into()));
    std::fs::create_dir_all(&out).unwrap();
    let mut plat = Finta;
    let temi = [
        ThemeId::Cedro,
        ThemeId::CedroNotte,
        ThemeId::CedroPulito,
        ThemeId::CedroLabs,
        ThemeId::LabsPulito,
        ThemeId::WindowsEssenziale,
        ThemeId::PercorsoGuidato,
        ThemeId::CedroCompatto,
        ThemeId::BancoDiLavoro,
        ThemeId::DocumentoAlCentro,
    ];
    for theme in temi {
        let size = if theme == ThemeId::CedroCompatto { (480u32, 900u32) } else { (1440u32, 920u32) };
        let key = theme.key();
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(theme, false);
        s.simple = false;
        settle(&mut s, size);
        s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-0-fumetto.png"))).unwrap();
        // Dove sta il fumetto, e se un clic lo prende davvero.
        match s.button_of(&Act::Segnala(SegAct::Apri)) {
            Some((r, top)) => println!("{key}: fumetto a {r:?}, clic preso da {top:?}"),
            None => println!("{key}: FUMETTO MANCANTE"),
        }
        s.act(Act::Segnala(SegAct::Apri), &mut plat);
        settle(&mut s, size);
        println!("  dopo l'apertura: campo {:?}, fase {:?}", s.ui.edit, s.app.segnala.as_ref().map(|x| x.fase.clone()));
        s.text_input("Il PDF non si apre");
        println!("  oggetto: {:?}", s.app.segnala.as_ref().map(|x| x.oggetto.clone()));
        s.act(Act::Edit(cedro::ui::core::Field::SegnalaTesto), &mut plat);
        s.text_input("Ho aperto il referto di ieri e Cedro mostra una pagina bianca.\nCon Acrobat si apre.");
        settle(&mut s, size);
        s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-1-finestrella.png"))).unwrap();
        if theme == ThemeId::Cedro || theme == ThemeId::CedroLabs || theme.pulito() {
            s.act(Act::Segnala(SegAct::Guarda(0)), &mut plat);
            settle(&mut s, size);
            if let Some(seg) = s.app.segnala.as_mut() {
                seg.coperte.push([0.05, 0.1, 0.3, 0.08]);
            }
            s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-2-foto.png"))).unwrap();
            s.act(Act::Segnala(SegAct::ChiudiGuarda), &mut plat);
            s.act(Act::Segnala(SegAct::Guarda(1)), &mut plat);
            settle(&mut s, size);
            s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-3-registro.png"))).unwrap();
            s.act(Act::Segnala(SegAct::ChiudiGuarda), &mut plat);
            for (i, e) in [Esito::Mandata("R-7KQ2MX".into()), Esito::InCoda("R-7KQ2MX".into()), Esito::Rifiutata("troppe segnalazioni in poco tempo".into())].into_iter().enumerate() {
                if let Some(seg) = s.app.segnala.as_mut() {
                    seg.fase = Fase::Fatto(e);
                }
                settle(&mut s, size);
                s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-4-esito{i}.png"))).unwrap();
            }
            s.act(Act::Segnala(SegAct::Chiudi), &mut plat);
            s.app.crash = Some(Crash { quando: 1_765_450_000, thread: "main".into(), dove: "src/ui/preview.rs:812".into(), cosa: "index out of bounds".into() });
            settle(&mut s, size);
            s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-5-crash.png"))).unwrap();
            s.act(Act::Segnala(SegAct::CrashGuarda), &mut plat);
            settle(&mut s, size);
            s.render(size.0, size.1, 1.0).save_png(&out.join(format!("{key}-6-crash-pronta.png"))).unwrap();
        }
    }
}
