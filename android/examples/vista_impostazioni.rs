//! Le Impostazioni del telefono in PNG, sul computer:
//! `cargo run -p cedro-android --example vista_impostazioni -- cartella-uscita` (dalla radice del repository).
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
    // Un secondo giro: lo scorrimento si ferma al fondo vero.
    let mut p = Painter::new((w * scala) as u32, (h * scala) as u32, scala, Fonts::for_theme(tema), &mut cache);
    app.disegna(&mut p, w, h);
    p.save_png(&out.join(format!("{nome}.png"))).unwrap();
    println!("{nome}");
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "/tmp/vista-impostazioni".into()));
    std::fs::create_dir_all(&out).unwrap();
    for (tema, suff) in [(ThemeId::Cedro, ""), (ThemeId::CedroCarta, "-carta")] {
        let mut app = App::new(tema);
        app.anim.calmo = true;
        cedro::i18n::set(cedro::i18n::Lang::It);
        app.vai_casa();
        app.vista_impostazioni(None, "", 0.0);
        foto(&mut app, tema, &out, &format!("00-elenco{suff}"));
        if !suff.is_empty() {
            app.vista_impostazioni(Some(5), "", 0.0);
            foto(&mut app, tema, &out, &format!("05-trascrizione{suff}"));
            continue;
        }
        app.vista_impostazioni(None, "rete", 0.0);
        foto(&mut app, tema, &out, "00-cerca-rete");
        for k in 0..7u8 {
            app.vista_impostazioni(Some(k), "", 0.0);
            foto(&mut app, tema, &out, &format!("{:02}-sezione", k + 1));
            app.vista_impostazioni(Some(k), "", 10000.0);
            foto(&mut app, tema, &out, &format!("{:02}-sezione-fondo", k + 1));
        }
    }
}
