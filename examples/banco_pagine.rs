//! Banco: quanto costa un fotogramma delle pagine di Cedro e di Cedro 4 Labs, e quanti fotogrammi chiede la
//! finestra ferma con il cursore in un campo di testo (prima ne chiedeva uno ogni 62 ms per il lampeggio). Misura
//! anche il primo fotogramma e i fotogrammi mentre si ridimensiona la finestra.
//! `cargo run --release --example banco_pagine -- [larghezza] [altezza] [giri]`

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::ui::core::Act;
use cedro::ui::model::Lab;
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

fn mediana(s: &mut Screen, w: u32, h: u32, giri: usize) -> f64 {
    for _ in 0..3 {
        s.pump();
        let _ = s.render(w, h, 1.0);
    }
    let mut t: Vec<f64> = (0..giri)
        .map(|_| {
            let t0 = Instant::now();
            let _ = s.render(w, h, 1.0);
            t0.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t[t.len() / 2]
}

/// Come `mediana`, ma con la finestra che cambia misura a ogni fotogramma (si trascina il bordo).
fn ridimensionando(s: &mut Screen, w: u32, h: u32, giri: usize) -> f64 {
    let mut t: Vec<f64> = (0..giri)
        .map(|i| {
            // Ogni fotogramma una misura nuova, come trascinando il bordo: niente di già pronto per quella misura.
            let k = i as u32 + 1;
            let t0 = Instant::now();
            let _ = s.render(w - 6 * k, h - 4 * k, 1.0);
            t0.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t[t.len() / 2]
}

/// Quanti fotogrammi chiede la finestra in `secondi` (il timer della finestra gira ogni 40 ms, come su Linux).
fn fotogrammi_chiesti(s: &mut Screen, w: u32, h: u32, secondi: f32) -> usize {
    let t0 = Instant::now();
    let mut n = 0;
    while t0.elapsed().as_secs_f32() < secondi {
        std::thread::sleep(Duration::from_millis(40));
        if s.wants_frame() {
            let _ = s.render(w, h, 1.0);
            n += 1;
        }
    }
    n
}

fn main() {
    let casa = std::env::temp_dir().join(format!("cedro-banco-pagine-{}", std::process::id()));
    std::fs::create_dir_all(&casa).unwrap();
    std::env::set_var("HOME", &casa);
    std::env::set_var("APPDATA", &casa);
    std::env::set_var("XDG_CONFIG_HOME", &casa);
    cedro::i18n::fix();
    cedro::i18n::set(cedro::i18n::Lang::It);
    let a: Vec<String> = std::env::args().collect();
    let w: u32 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(1920);
    let h: u32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1080);
    let giri: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(40);
    let mut plat = Finta;
    println!("fotogramma mediano a {w}×{h} (ms)");
    for tema in [ThemeId::Cedro, ThemeId::WindowsEssenziale, ThemeId::CedroLabs] {
        let t0 = Instant::now();
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(tema, false);
        s.pump();
        let _ = s.render(w, h, 1.0);
        println!("  {:?} primo fotogramma (con l'avvio della schermata): {:.1} ms", tema, t0.elapsed().as_secs_f64() * 1000.0);
        println!("  {:?} ridimensionando la finestra: {:.1} ms", tema, ridimensionando(&mut s, w, h, giri));
        if tema == ThemeId::CedroLabs {
            for lab in [Lab::Home, Lab::Immagini, Lab::Anonimizza, Lab::Figura, Lab::Dati, Lab::Citometria, Lab::Sequenze, Lab::Referti, Lab::Trascrivi, Lab::Converti, Lab::Pdf] {
                s.act(Act::Lab(lab), &mut plat);
                println!("  {:?} {:?}: {:.1}", tema, lab, mediana(&mut s, w, h, giri));
            }
        } else {
            println!("  {:?}: {:.1}", tema, mediana(&mut s, w, h, giri));
        }
        // La finestra ferma con il cursore nel campo di una segnalazione.
        s.apri_segnala();
        for _ in 0..4 {
            let _ = s.render(w, h, 1.0);
        }
        println!("  {:?} segnalazione aperta: {:.1} ms", tema, mediana(&mut s, w, h, giri));
        s.text_input("Il vetrino non si apre e la finestra resta grigia ");
        let n = fotogrammi_chiesti(&mut s, w, h, 3.0);
        println!("  {:?} cursore nell'oggetto, finestra ferma: {n} fotogrammi in 3 s", tema);
    }
}
