//! I dati di uno strumento di laboratorio sul telefono, in PNG, sul computer:
//! `cargo run -p cedro-android --example vista_strumenti -- file cartella-uscita` (dalla radice del repository).
use std::path::PathBuf;

use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
use cedro::ui::theme::ThemeId;
use cedro_android::ui::App;

fn foto(app: &mut App, tema: ThemeId, out: &std::path::Path, nome: &str) {
    let (w, h) = (392.0, 800.0);
    let scala = 2.75;
    let mut cache = GlyphCache::new();
    let mut p = Painter::new((w * scala) as u32, (h * scala) as u32, scala, Fonts::for_theme(tema), &mut cache);
    app.disegna(&mut p, w, h);
    p.save_png(&out.join(format!("{nome}.png"))).unwrap();
    println!("{nome}");
}

fn main() {
    let file = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "tests/fixtures/strumenti/Magellan_Pro_7_5_compact_metadata.xlsx".into()));
    let out = PathBuf::from(std::env::args().nth(2).unwrap_or_else(|| "/tmp/vista-strumenti".into()));
    std::fs::create_dir_all(&out).unwrap();
    let tema = ThemeId::Cedro;
    let mut app = App::new(tema);
    app.anim.calmo = true;
    cedro::i18n::set(cedro::i18n::Lang::It);
    app.vai_casa();
    let nome = file.file_name().unwrap().to_string_lossy().into_owned();
    let kind = cedro::kind_of(&file);
    app.aggiungi_coda(vec![(file.clone(), nome, kind)]);
    let dim = std::fs::metadata(&file).unwrap().len();
    let l = cedro::ui::strumenti::leggi(&file, dim);
    println!("lettura: {}", l.as_ref().map(|l| l.nome).unwrap_or("nessuna"));
    app.info_voce(&file, None, None, l);
    app.vista_nav(1);
    foto(&mut app, tema, &out, "01-riconosciuto");
    app.vista_ruoli(&[(6, 10), (7, 10)], 'C');
    foto(&mut app, tema, &out, "02-ruoli");
    app.vista_ruoli_fatto();
    foto(&mut app, tema, &out, "03-dopo-ruoli");
    app.vista_strum_finito();
    foto(&mut app, tema, &out, "04-lavori");
}
