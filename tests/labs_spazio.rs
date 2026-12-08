//! Cedro 4 Labs, «più spazio all'immagine»: la barra a icone che si apre col mouse sopra, il pannello delle
//! opzioni che galleggia (si sposta, si allarga, si riduce, si aggancia, si rimette com'era, si nasconde e
//! si riapre col tasto O), «Solo l'immagine» col tasto Tab e il vetrino con lo zoom vero (rotella, + e −,
//! gli ingrandimenti, la panoramica). Con `CEDRO_PNG_OUT` si salvano le schermate.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::ui::core::Act;
use cedro::ui::model::Lab;
use cedro::ui::screen::{Cursor, Key, Platform, Screen, Surface};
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

const W: u32 = 1536;
const H: u32 = 1024;

fn giro(s: &mut Screen) {
    s.pump();
    let _ = s.render(W, H, 1.0);
}

fn aspetta(s: &mut Screen, secondi: u64, fatto: impl Fn(&Screen) -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secondi) {
        giro(s);
        if fatto(s) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    fatto(s)
}

/// Aspetta che il vetrino abbia letto tutte le tessere che servono.
fn tessere(s: &mut Screen) {
    let t = Instant::now();
    let mut ferme = 0;
    while t.elapsed() < Duration::from_secs(30) && ferme < 5 {
        giro(s);
        if s.app.vetrino.as_ref().is_some_and(|v| !v.occupato()) {
            ferme += 1;
        } else {
            ferme = 0;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn foto(s: &mut Screen, nome: &str) {
    for _ in 0..3 {
        giro(s);
    }
    if let Some(out) = std::env::var_os("CEDRO_PNG_OUT").map(PathBuf::from) {
        std::fs::create_dir_all(&out).unwrap();
        s.render(W, H, 1.0).save_png(&out.join(format!("{nome}.png"))).unwrap();
    }
}

fn clic(s: &mut Screen, plat: &mut Finta, x: f32, y: f32) {
    s.pointer_move(x, y);
    s.pointer_down(x, y);
    s.pointer_up(x, y, plat);
    giro(s);
}

fn trascina(s: &mut Screen, plat: &mut Finta, da: (f32, f32), a: (f32, f32)) {
    s.pointer_move(da.0, da.1);
    s.pointer_down(da.0, da.1);
    for k in 1..=6 {
        let t = k as f32 / 6.0;
        s.pointer_move(da.0 + (a.0 - da.0) * t, da.1 + (a.1 - da.1) * t);
    }
    s.pointer_up(a.0, a.1, plat);
    giro(s);
}

#[test]
fn piu_spazio_all_immagine() {
    let casa = std::env::temp_dir().join(format!("cedro-test-spazio-casa-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&casa);
    std::fs::create_dir_all(&casa).unwrap();
    std::env::set_var("HOME", &casa);
    std::env::set_var("APPDATA", &casa);
    std::env::set_var("XDG_CONFIG_HOME", &casa);
    cedro::i18n::fix();
    cedro::i18n::set(cedro::i18n::Lang::It);
    let dir = std::env::temp_dir().join(format!("cedro-test-spazio-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("Caso 12 HE.svs");
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs"), &src).unwrap();
    // Le annotazioni di QuPath accanto, con lo stesso nome: una regione «Tumor» e due mitosi segnate a mano.
    std::fs::write(
        dir.join("Caso 12 HE.geojson"),
        r#"{"type":"FeatureCollection","features":[
{"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[60,80],[300,60],[380,260],[200,400],[70,300],[60,80]]]},"properties":{"objectType":"annotation","classification":{"name":"Tumor","color":[200,0,0]}}},
{"type":"Feature","geometry":{"type":"MultiPoint","coordinates":[[150,150],[250,200]]},"properties":{"objectType":"annotation","classification":{"name":"Mitosi","color":[0,160,255]}}}
]}"#,
    )
    .unwrap();

    let mut plat = Finta;
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    s.request_appearance(ThemeId::CedroLabs, false);
    s.act(Act::Lab(Lab::Immagini), &mut plat);
    s.drop_files(vec![src.clone()]);
    assert!(aspetta(&mut s, 30, |s| s.app.first_slide().is_some()), "il vetrino non è stato riconosciuto");
    assert!(aspetta(&mut s, 30, |s| s.app.vetrino.as_ref().is_some_and(|v| v.misure().is_some())), "il vetrino non si apre per guardarlo");
    tessere(&mut s);
    assert!(s.app.media_of(&src).is_some_and(|m| m.annotazioni.is_some()), "le annotazioni di QuPath vanno col vetrino");
    foto(&mut s, "spazio-1-vetrino-intero");
    assert!(s.app.vetrino.as_ref().unwrap().vista.borrow().intero);

    // La barra a icone: col mouse sopra, dopo un attimo si apre sopra l'immagine.
    assert!(!s.ui.lab_pin);
    s.pointer_move(30.0, 300.0);
    assert!(s.ui.lab_rail_hover.is_some());
    std::thread::sleep(Duration::from_millis(200));
    foto(&mut s, "spazio-2-barra-aperta");
    s.pointer_move(700.0, 500.0);
    assert!(s.ui.lab_rail_hover.is_none(), "uscito il mouse la barra si chiude");

    // Lo zoom: + al centro, poi 10× dai pulsanti, la rotella, la panoramica.
    let z0 = s.app.vetrino.as_ref().unwrap().vista.borrow().z;
    s.text_input("+");
    giro(&mut s);
    let z1 = s.app.vetrino.as_ref().unwrap().vista.borrow().z;
    assert!(z1 > z0 * 1.4, "+ ingrandisce ({z0} → {z1})");
    s.text_input("-");
    giro(&mut s);
    let z2 = s.app.vetrino.as_ref().unwrap().vista.borrow().z;
    assert!((z2 - z0).abs() < z0 * 0.02, "− torna indietro ({z0} → {z2})");
    let presets = cedro::ui::views::vetrino_preset(&s.app.vetrino.as_ref().unwrap().misure().unwrap());
    assert!(presets.len() >= 2, "{presets:?}");
    let k = presets.len() - 1;
    s.act(Act::VetMag(k as u8), &mut plat);
    giro(&mut s);
    tessere(&mut s);
    foto(&mut s, "spazio-3-vetrino-ingrandito");
    let v = *s.app.vetrino.as_ref().unwrap().vista.borrow();
    assert!(!v.intero);
    // La rotella sul vetrino (a sinistra del pannello) ingrandisce ancora.
    let (mx, my) = (v.r.0 + 300.0, v.r.1 + 400.0);
    s.pointer_move(mx, my);
    assert!(s.wheel(mx, my, -60.0));
    let z3 = s.app.vetrino.as_ref().unwrap().vista.borrow().z;
    assert!(z3 > v.z, "la rotella ingrandisce");
    // Il vetrino di prova è piccolo: si ingrandisce fino in fondo perché resti da spostare.
    for _ in 0..4 {
        s.text_input("+");
    }
    giro(&mut s);
    // Trascinare sposta quello che si guarda.
    let c0 = s.app.vetrino.as_ref().unwrap().vista.borrow().cx;
    trascina(&mut s, &mut plat, (mx, my), (mx + 120.0, my));
    let c1 = s.app.vetrino.as_ref().unwrap().vista.borrow().cx;
    assert!(c1 < c0, "trascinato a destra si guarda più a sinistra ({c0} → {c1})");
    // «Intero» rimette tutto il vetrino.
    s.act(Act::VetMag(0), &mut plat);
    giro(&mut s);
    assert!(s.app.vetrino.as_ref().unwrap().vista.borrow().intero);

    // Il pannello: di base in alto a destra; la barra lo sposta, il bordo sinistro lo allarga.
    let pw = 372.0;
    let px = W as f32 - 12.0 - 12.0 - pw;
    let py = 64.0 + 12.0;
    assert!(s.ui.lab_float.is_none());
    trascina(&mut s, &mut plat, (px + 60.0, py + 18.0), (px - 300.0, py + 80.0));
    let f = s.ui.lab_float.expect("spostato, il pannello ricorda dove sta");
    // Preso a (60, 18) dall'angolo e portato 360 a sinistra e 62 più giù.
    assert!((f.0 - (px - 64.0 - 360.0)).abs() < 2.0 && (f.1 - (12.0 + 62.0)).abs() < 2.0, "{f:?}");
    giro(&mut s);
    let st = cedro::read_settings();
    assert!(!st.lab_float.is_empty(), "la posizione resta nelle impostazioni");
    // Portato in mezzo il pannello galleggia sopra: il vetrino resta intero sotto, non si stringe di lato.
    s.act(Act::VetMag(0), &mut plat);
    giro(&mut s);
    let zona = s.app.vetrino.as_ref().unwrap().vista.borrow().zona;
    assert!(zona.2 > W as f32 - 64.0 - 12.0 - 40.0, "con il pannello in mezzo l'intero usa tutta la larghezza: {zona:?}");
    let (nx, ny) = (64.0 + f.0, 64.0 + f.1);
    // Il bordo si prende anche qualche punto fuori dal pannello, e il puntatore lo dice.
    assert_eq!(s.cursor_at(nx - 5.0, ny + 300.0), Cursor::ResizeEW);
    assert_eq!(s.cursor_at(nx + 60.0, ny + 18.0), Cursor::Move);
    trascina(&mut s, &mut plat, (nx - 5.0, ny + 300.0), (nx - 100.0, ny + 300.0));
    let f2 = s.ui.lab_float.unwrap();
    assert!((f2.2 - (pw + 95.0)).abs() < 2.0, "allargato dal bordo sinistro: {f2:?}");
    foto(&mut s, "spazio-4-pannello-spostato");
    // Rimetti com'era.
    s.act(Act::LabPanReset, &mut plat);
    assert!(s.ui.lab_float.is_none());
    // Ridotto resta il pulsante; agganciato torna la colonna.
    s.act(Act::LabPanMin, &mut plat);
    foto(&mut s, "spazio-5-pannello-ridotto");
    s.act(Act::LabPanMin, &mut plat);
    s.act(Act::LabPanDock, &mut plat);
    foto(&mut s, "spazio-6-pannello-agganciato");
    s.act(Act::LabPanDock, &mut plat);
    assert!(!s.ui.lab_dock);
    // O lo nasconde (resta «Opzioni» e il pulsante), O lo riapre.
    s.text_input("o");
    assert!(s.ui.lab_phide);
    foto(&mut s, "spazio-7-pannello-nascosto");
    s.text_input("o");
    assert!(!s.ui.lab_phide);
    // Tab: solo l'immagine; Esc torna.
    assert!(s.key(Key::Tab, &mut plat));
    assert!(s.ui.lab_solo);
    foto(&mut s, "spazio-8-solo-immagine");
    assert!(s.key(Key::Escape, &mut plat));
    assert!(!s.ui.lab_solo);
    // Tieni aperta: la barra torna colonna e lo resta.
    s.act(Act::LabRailPin, &mut plat);
    assert!(s.ui.lab_pin && cedro::read_settings().lab_pin);
    foto(&mut s, "spazio-9-barra-fissa");
    s.act(Act::LabRailPin, &mut plat);

    // L'elenco a miniature fluttua anche lui.
    s.act(Act::LabMiniature(true), &mut plat);
    foto(&mut s, "spazio-10-miniature");
    s.act(Act::LabMiniature(false), &mut plat);

    // Una foto normale (non un vetrino): niente zoom, il pannello resta sopra.
    let png = dir.join("Western blot.png");
    image::RgbImage::from_fn(900, 600, |x, y| image::Rgb([(x % 255) as u8, (y % 255) as u8, 140])).save(&png).unwrap();
    s.drop_files(vec![png.clone()]);
    let i = s.app.files.iter().position(|f| f.path == png).unwrap();
    s.act(Act::Select(i), &mut plat);
    assert!(aspetta(&mut s, 20, |s| s.app.vetrino.is_none()), "fuori da un vetrino niente zoom");
    foto(&mut s, "spazio-11-foto");
    // «Inizio» con i file: nel pannello che galleggia, che cosa ci si può fare.
    s.act(Act::Lab(Lab::Home), &mut plat);
    foto(&mut s, "spazio-12-inizio");
    // Una tabella: la si vede alla sinistra del pannello, non sotto.
    let csv = dir.join("Piastra 96.csv");
    std::fs::write(&csv, "Campione;OD450\nA1;0,12\nA2;0,34\nA3;0,56\n").unwrap();
    s.act(Act::Lab(Lab::Dati), &mut plat);
    s.drop_files(vec![csv.clone()]);
    let i = s.app.files.iter().position(|f| f.path == csv).unwrap();
    s.act(Act::Select(i), &mut plat);
    foto(&mut s, "spazio-13-tabella");
    let _ = clic;
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&casa);
}
