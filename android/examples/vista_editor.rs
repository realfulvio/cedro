//! L'editor PDF del telefono in PNG, sul computer:
//! `cargo run -p cedro-android --example vista_editor -- file.pdf cartella-uscita` (dalla radice del repository).
use std::path::PathBuf;
use std::time::{Duration, Instant};

use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
use cedro::ui::pdfedact::EdAct;
use cedro::ui::pdfeditor::{EdTab, Tool};
use cedro::ui::theme::ThemeId;
use cedro_android::ui::App;

const W: f32 = 392.0;
const H: f32 = 800.0;

fn disegna(app: &mut App, cache: &mut GlyphCache, tema: ThemeId, png: Option<&std::path::Path>) {
    let scala = 2.75;
    let mut p = Painter::new((W * scala) as u32, (H * scala) as u32, scala, Fonts::for_theme(tema), cache);
    app.disegna(&mut p, W, H);
    if let Some(f) = png {
        p.save_png(f).unwrap();
    }
}

/// Lascia lavorare il thread delle pagine finché il disegno non si ferma (o al massimo `max`).
fn aspetta(app: &mut App, cache: &mut GlyphCache, tema: ThemeId, max: Duration) {
    let t = Instant::now();
    while t.elapsed() < max {
        let _ = app.editor_poll();
        disegna(app, cache, tema, None);
        if !app.animando() && t.elapsed() > Duration::from_millis(600) {
            break;
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    let _ = app.editor_poll();
}

fn foto(app: &mut App, cache: &mut GlyphCache, tema: ThemeId, out: &std::path::Path, nome: &str) {
    aspetta(app, cache, tema, Duration::from_secs(8));
    disegna(app, cache, tema, Some(&out.join(format!("{nome}.png"))));
    println!("{nome}");
}

fn main() {
    let pdf = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "tests/fixtures/circolare.pdf".into()));
    let out = PathBuf::from(std::env::args().nth(2).unwrap_or_else(|| "/tmp/vista-editor".into()));
    std::fs::create_dir_all(&out).unwrap();
    let tema = ThemeId::Cedro;
    let mut cache = GlyphCache::new();
    let mut app = App::new(tema);
    app.anim.calmo = true;
    cedro::i18n::set(cedro::i18n::Lang::It);
    app.vai_casa();
    app.vista_editor(&pdf);
    foto(&mut app, &mut cache, tema, &out, "01-testo");
    let passi: &[(&str, &[EdAct])] = &[
        ("02-commenti", &[EdAct::Tab(EdTab::Comments)]),
        ("03-penna", &[EdAct::Tool(Tool::Pen)]),
        ("04-forme", &[EdAct::Tab(EdTab::Shapes)]),
        ("05-moduli", &[EdAct::Tab(EdTab::Forms)]),
        ("06-pagine", &[EdAct::Tab(EdTab::Pages)]),
        ("07-ocr", &[EdAct::Tab(EdTab::Ocr)]),
        ("08-oscura", &[EdAct::Tab(EdTab::Redact)]),
    ];
    for (nome, atti) in passi {
        for a in atti.iter() {
            app.vista_editor_atto(a.clone());
        }
        foto(&mut app, &mut cache, tema, &out, nome);
    }
    app.vista_editor_atto(EdAct::Tab(EdTab::Text));
    app.vista_editor_salva();
    foto(&mut app, &mut cache, tema, &out, "10-salva");
}
