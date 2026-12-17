//! La Guida del telefono in PNG, sul computer:
//! `cargo run -p cedro-android --example vista_guida -- cartella-uscita` (dalla radice del repository).
use std::path::PathBuf;

use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
use cedro::ui::theme::ThemeId;
use cedro_android::ui::App;

fn foto(nome: &str, tema: ThemeId, out: &PathBuf, cap: Option<usize>, cerca: &str, faq: Option<usize>, scorri: f32) {
    let mut a = App::new(tema);
    a.anim.calmo = true;
    a.vai_casa();
    a.vista_guida(cap, cerca, faq, scorri);
    let (w, h, scala) = (392.0, 800.0, 2.75);
    let mut cache = GlyphCache::new();
    let mut p = Painter::new((w * scala) as u32, (h * scala) as u32, scala, Fonts::for_theme(tema), &mut cache);
    a.disegna(&mut p, w, h);
    p.save_png(&out.join(format!("{nome}.png"))).unwrap();
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "/tmp/vista-guida".into()));
    std::fs::create_dir_all(&out).unwrap();
    foto("01-elenco", ThemeId::Cedro, &out, None, "", None, 0.0);
    foto("02-elenco-giu", ThemeId::Cedro, &out, None, "", None, 900.0);
    foto("03-cerca", ThemeId::Cedro, &out, None, "vetrin", None, 0.0);
    foto("04-primi-passi", ThemeId::Cedro, &out, Some(0), "", None, 0.0);
    foto("05-vetrini", ThemeId::Cedro, &out, Some(12), "", None, 0.0);
    foto("06-elettroforesi", ThemeId::Cedro, &out, Some(14), "", Some(0), 0.0);
    foto("07-carta", ThemeId::CedroCarta, &out, Some(8), "", Some(0), 0.0);
    foto("08-notte-elenco", ThemeId::CedroNotte, &out, None, "", None, 0.0);
    foto("09-essenziale", ThemeId::WindowsEssenziale, &out, Some(4), "", None, 0.0);
    foto("10-banco-lavoro", ThemeId::BancoDiLavoro, &out, None, "", None, 0.0);
    foto("11-foto-quaderno", ThemeId::Cedro, &out, Some(18), "", None, 0.0);
    foto("12-cerca-vuota", ThemeId::Cedro, &out, None, "zzz", None, 0.0);
}
