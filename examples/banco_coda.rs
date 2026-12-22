//! Banco: la coda con migliaia di file (una cartella di foto o di PDF lasciata sulla finestra). Quanto costa aggiungerli,
//! un fotogramma con i file in attesa, durante il lavoro e a lavoro finito, e togliere tutto; con i file veri anche
//! quanta memoria tengono le miniature.
//! `cargo run --release --example banco_coda -- [file] [jpg|pdf] [lato della foto]`

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::ui::core::Act;
use cedro::ui::screen::{Platform, Screen, Surface};
use cedro::ui::theme::ThemeId;

struct Finta;
impl Platform for Finta {
    fn pick_files(&mut self) -> Vec<PathBuf> { Vec::new() }
    fn pick_folder(&mut self, _: &str) -> Option<PathBuf> { None }
    fn open_path(&mut self, _: &Path) {}
    fn copy_text(&mut self, _: &str) {}
    fn paste_text(&mut self) -> Option<String> { None }
    fn open_guide(&mut self) {}
    fn open_settings(&mut self) {}
    fn minimize(&mut self) {}
    fn toggle_maximize(&mut self) {}
    fn close(&mut self) {}
    fn open_full(&mut self) {}
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

fn mediana(s: &mut Screen, w: u32, h: u32, giri: usize) -> f64 {
    let mut t: Vec<f64> = (0..giri)
        .map(|_| {
            let t0 = Instant::now();
            s.pump();
            let _ = s.render(w, h, 1.0);
            ms(t0)
        })
        .collect();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t[t.len() / 2]
}

/// Memoria del processo in MB (solo Linux, altrove 0).
fn memoria() -> f64 {
    std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split(' ').nth(1).and_then(|v| v.parse::<f64>().ok())).unwrap_or(0.0) * 4096.0 / 1e6
}

fn main() {
    cedro::resources::prepara_memoria();
    let casa = std::env::temp_dir().join(format!("cedro-banco-coda-{}", std::process::id()));
    let (foto, uscita) = (casa.join("foto"), casa.join("uscita"));
    std::fs::create_dir_all(&foto).unwrap();
    std::fs::create_dir_all(&uscita).unwrap();
    std::env::set_var("HOME", &casa);
    std::env::set_var("APPDATA", &casa);
    std::env::set_var("XDG_CONFIG_HOME", &casa);
    cedro::i18n::fix();
    cedro::i18n::set(cedro::i18n::Lang::It);
    let a: Vec<String> = std::env::args().collect();
    let n: usize = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(2000);
    let pdf = a.get(2).is_some_and(|s| s == "pdf");
    let lato: u32 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(64);
    let (w, h) = (1600, 1000);

    let primo = foto.join("000000.jpg");
    image::RgbImage::from_fn(lato, lato * 3 / 4, |x, y| image::Rgb([(x * 255 / lato) as u8, (y * 200 / lato) as u8, ((x * 7 + y * 13) % 256) as u8])).save(&primo).unwrap();
    let mut primo = primo;
    if pdf {
        let out = cedro::conversioni::convert_one_out(&primo, "pdf", 85, Some(&casa), &cedro::conversioni::options_from(&cedro::conversioni::Values::new())).unwrap().0;
        std::fs::remove_file(&primo).unwrap();
        primo = foto.join("000000.pdf");
        std::fs::rename(out, &primo).unwrap();
    }
    let est = if pdf { "pdf" } else { "jpg" };
    for i in 1..n {
        let _ = std::fs::hard_link(&primo, foto.join(format!("{i:06}.{est}"))).or_else(|_| std::fs::copy(&primo, foto.join(format!("{i:06}.{est}"))).map(|_| ()));
    }

    let mut plat = Finta;
    println!("{n} file {est}, finestra {w}×{h}");
    for tema in [ThemeId::Cedro, ThemeId::CedroLabs, ThemeId::WindowsEssenziale, ThemeId::CedroCompatto, ThemeId::BancoDiLavoro, ThemeId::DocumentoAlCentro, ThemeId::PercorsoGuidato] {
        if std::env::var("TEMA").is_ok_and(|t| t != format!("{tema:?}")) {
            continue;
        }
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(tema, false);
        s.pump();
        let _ = s.render(w, h, 1.0);
        let m0 = memoria();
        let t0 = Instant::now();
        s.drop_files(vec![foto.clone()]);
        let aggiunti = ms(t0);
        let attesa = mediana(&mut s, w, h, 9);
        // Le miniature di tutta la coda.
        let t0 = Instant::now();
        while s.app.media.len() < n && t0.elapsed() < Duration::from_secs(120) {
            s.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
        let (lette, letti_in) = (s.app.media.len(), t0.elapsed().as_secs_f64());
        let ferma = mediana(&mut s, w, h, 9);
        let mem = memoria() - m0;
        s.app.dest = Some(uscita.clone());
        s.app.set_action(if pdf { "compress" } else { "png" });
        let voce = mediana(&mut s, w, h, 5);
        let t0 = Instant::now();
        s.act(Act::Start, &mut plat);
        let parte = ms(t0);
        let (mut fotogrammi, mut peggiore, mut somma) = (0u32, 0f64, 0f64);
        while s.app.busy() && t0.elapsed() < Duration::from_secs(600) {
            std::thread::sleep(Duration::from_millis(40));
            s.pump();
            if s.wants_frame() {
                let t = Instant::now();
                let _ = s.render(w, h, 1.0);
                let t = ms(t);
                fotogrammi += 1;
                peggiore = peggiore.max(t);
                somma += t;
            }
        }
        let lavoro = t0.elapsed().as_secs_f64();
        let finita = mediana(&mut s, w, h, 5);
        let t0 = Instant::now();
        s.app.remove_checked();
        let tolti = ms(t0);
        // Tolti tutti: qualche fotogramma, e la memoria liberata torna al sistema da sola.
        for _ in 0..3 {
            let _ = mediana(&mut s, w, h, 5);
            std::thread::sleep(Duration::from_millis(600));
        }
        let dopo = memoria() - m0;
        println!(
            "  {tema:?}: aggiunti in {aggiunti:.0} ms · fotogramma in attesa {attesa:.1} ms, con le miniature {ferma:.1} ms ({lette} lette in {letti_in:.1} s, +{mem:.0} MB), con la voce scelta {voce:.1} ms · avvio {parte:.0} ms · lavoro {lavoro:.1} s ({fotogrammi} fotogrammi, media {:.1} ms, peggiore {peggiore:.1} ms) · finito {finita:.1} ms · tolti in {tolti:.0} ms, restano +{dopo:.0} MB",
            somma / fotogrammi.max(1) as f64
        );
        for e in std::fs::read_dir(&uscita).unwrap().flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let _ = std::fs::remove_dir_all(&casa);
}
