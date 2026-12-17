//! «Segnala un problema» sul telefono in PNG, sul computer:
//! `cargo run -p cedro-android --example vista_segnala -- cartella-uscita` (dalla radice del repository).
use std::path::PathBuf;

use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
use cedro::ui::theme::ThemeId;
use cedro_android::ui::App;

const W: f32 = 392.0;
const H: f32 = 800.0;
const SCALA: f32 = 2.75;

fn disegna(app: &mut App, out: Option<&PathBuf>) -> Vec<u8> {
    let mut cache = GlyphCache::new();
    let mut p = Painter::new((W * SCALA) as u32, (H * SCALA) as u32, SCALA, Fonts::for_theme(app.tema), &mut cache);
    // Il foglio prende l'altezza del corpo misurato al fotogramma prima: come sul telefono, qualche fotogramma.
    for _ in 0..if out.is_some() { 3 } else { 1 } {
        app.disegna(&mut p, W, H);
    }
    if let Some(o) = out {
        p.save_png(o).unwrap();
    }
    p.pixmap.data().to_vec()
}

fn app(tema: ThemeId) -> App {
    let mut a = App::new(tema);
    a.anim.calmo = true;
    a.vai_casa();
    a.info.versione = "0.73.2 (7302)".into();
    a.info.generali = vec![("Telefono".into(), "Xiaomi Mi 9T".into()), ("Android".into(), "11 (API 30)".into()), ("Processore".into(), "Snapdragon 730".into()), ("Memoria".into(), "6 GB (2 GB liberi)".into()), ("Scheda video".into(), "Adreno 618".into())];
    a
}

/// Dalla schermata di partenza `prima` al foglio, poi i passi.
fn foto(nome: &str, tema: ThemeId, out: &PathBuf, prima: impl FnOnce(&mut App), passi: &[&str]) {
    let mut a = app(tema);
    prima(&mut a);
    let px = disegna(&mut a, None);
    for passo in passi {
        let (w, h) = ((W * SCALA) as u32, (H * SCALA) as u32);
        a.vista_segnala(passo, &px, w, h);
    }
    disegna(&mut a, Some(&out.join(format!("{nome}.png"))));
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "/tmp/vista-segnala".into()));
    std::fs::create_dir_all(&out).unwrap();
    foto("01-inizio", ThemeId::Cedro, &out, |_| {}, &[]);
    foto("02-foglio", ThemeId::Cedro, &out, |_| {}, &["apri"]);
    foto("03-scritto", ThemeId::Cedro, &out, |_| {}, &["apri", "scritto"]);
    foto("04-foto", ThemeId::Cedro, &out, |_| {}, &["apri", "foto"]);
    foto("05-registro", ThemeId::Cedro, &out, |_| {}, &["apri", "registro"]);
    foto("06-copri", ThemeId::Cedro, &out, |_| {}, &["apri", "copri"]);
    foto("07-mandata", ThemeId::Cedro, &out, |_| {}, &["apri", "mandata"]);
    foto("08-coda", ThemeId::Cedro, &out, |_| {}, &["apri", "coda"]);
    foto("09-crash", ThemeId::Cedro, &out, |_| {}, &["crash"]);
    foto("10-carta", ThemeId::CedroCarta, &out, |_| {}, &[]);
    foto("11-banco", ThemeId::Cedro, &out, |a| a.vista_segnala("banco", &[], 0, 0), &[]);
    foto("12-impostazioni", ThemeId::Cedro, &out, |a| a.vista_segnala("impostazioni", &[], 0, 0), &[]);
    foto("13-banco-foglio", ThemeId::Cedro, &out, |a| a.vista_segnala("banco", &[], 0, 0), &["apri", "scritto"]);
    for (k, t) in [ThemeId::WindowsEssenziale, ThemeId::PercorsoGuidato, ThemeId::CedroCompatto, ThemeId::BancoDiLavoro, ThemeId::DocumentoAlCentro].into_iter().enumerate() {
        foto(&format!("2{k}-tema"), t, &out, |_| {}, &[]);
    }
}
