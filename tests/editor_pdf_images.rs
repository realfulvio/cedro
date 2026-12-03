use cedro::pdfmod::{self, images, Edit, Rect, SaveOpts};
use lopdf::{dictionary, Document, Object, Stream};
use std::sync::Arc;

#[test]
fn selects_moves_replaces_and_saves_from_the_editor() {
    use cedro::ui::{
        core::Act, model::PdfMode, pdfedact::EdAct, pdfeditor::EdTab,
        screen::{Platform, Screen, Surface},
    };
    use std::{path::{Path, PathBuf}, time::{Duration, Instant}};

    struct Picker(Option<PathBuf>);
    impl Platform for Picker {
        fn pick_files(&mut self) -> Vec<PathBuf> { self.0.take().into_iter().collect() }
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
    fn wait(s: &mut Screen, ready: impl Fn(&Screen) -> bool) {
        let start = Instant::now();
        loop {
            s.pump();
            let _ = s.render(1500, 1000, 1.0);
            if ready(s) { break; }
            assert!(start.elapsed() < Duration::from_secs(30), "l'editor non ha risposto");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    let dir = std::env::temp_dir().join(format!("cedro-immagini-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pdf = dir.join("Relazione.pdf");
    let original = fixture();
    std::fs::write(&pdf, &original).unwrap();
    let replacement = dir.join("blu.png");
    image::RgbImage::from_pixel(5, 3, image::Rgb([20, 45, 205])).save(&replacement).unwrap();

    let mut screen = Screen::new(Surface::Main, Arc::new(|| {}));
    let mut platform = Picker(Some(replacement));
    screen.drop_files(vec![pdf.clone()]);
    wait(&mut screen, |s| s.app.files.iter().any(|f| f.path == pdf));
    screen.act(Act::PdfMode(PdfMode::Edit), &mut platform);
    wait(&mut screen, |s| s.app.ed.as_ref().is_some_and(|e| e.opened.is_some()));
    screen.act(Act::Ed(EdAct::Tab(EdTab::Shapes)), &mut platform);
    wait(&mut screen, |s| s.app.ed.as_ref().and_then(|e| e.fresh_text(0)).is_some());
    let initial = {
        let ed = screen.app.ed.as_ref().unwrap();
        ed.fresh_text(0).unwrap().images[1]
    };
    let (x, y, k) = {
        let ed = screen.app.ed.as_ref().unwrap();
        let lay = ed.lay.borrow();
        let r = lay.pages.iter().find(|(p, _)| *p == 0).unwrap().1;
        let (x, y) = initial.rect.center();
        (r.0 + x * lay.k, r.1 + y * lay.k, lay.k)
    };
    screen.pointer_move(x, y);
    screen.pointer_down(x, y);
    screen.pointer_move(x + 12.0 * k, y + 7.0 * k);
    screen.pointer_up(x + 12.0 * k, y + 7.0 * k, &mut platform);
    {
        let (page, moved) = screen.app.ed.as_ref().unwrap().image_selected().unwrap();
        assert_eq!((page, moved.index), (0, initial.index));
        assert!((moved.rect.x - initial.rect.x - 12.0).abs() < 0.02);
        assert!((moved.rect.y - initial.rect.y - 7.0).abs() < 0.02);
    }
    // Subito dopo la modifica, prima che arrivi il testo nuovo: il clic su un'altra immagine la seleziona già.
    {
        let other = screen.app.ed.as_ref().unwrap().text_of(0).unwrap().images[2];
        let (ox, oy) = other.rect.center();
        let (ox, oy) = (x + (ox - initial.rect.center().0) * k, y + (oy - initial.rect.center().1) * k);
        screen.pointer_move(ox, oy);
        screen.pointer_down(ox, oy);
        screen.pointer_up(ox, oy, &mut platform);
        assert_eq!(screen.app.ed.as_ref().unwrap().image_selected().map(|(p, t)| (p, t.index)), Some((0, other.index)));
        // Si torna sull'immagine spostata per sostituirla.
        let (mx, my) = (x + 12.0 * k, y + 7.0 * k);
        screen.pointer_move(mx, my);
        screen.pointer_down(mx, my);
        screen.pointer_up(mx, my, &mut platform);
        assert_eq!(screen.app.ed.as_ref().unwrap().image_selected().map(|(_, t)| t.index), Some(initial.index));
    }
    screen.act(Act::Ed(EdAct::ReplaceImage), &mut platform);
    screen.act(Act::Ed(EdAct::Undo), &mut platform);
    screen.act(Act::Ed(EdAct::Redo), &mut platform);
    let output = dir.join("Relazione-modificato.pdf");
    screen.act(Act::Ed(EdAct::Save), &mut platform);
    wait(&mut screen, |s| s.app.ed.as_ref().is_some_and(|e| e.saved.as_ref() == Some(&output)));
    let saved = std::fs::read(output).unwrap();
    let before = pdfmod::read_text(&original, 0).unwrap();
    let after = pdfmod::read_text(&saved, 0).unwrap();
    assert_ne!(before.images[1].id, after.images[1].id);
    assert_eq!(before.images[0].quad, after.images[0].quad);
    assert_eq!(std::fs::read(pdf).unwrap(), original);
}

fn fixture() -> Vec<u8> {
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let picture = doc.add_object(Stream::new(dictionary! {
        "Type" => "XObject", "Subtype" => "Image", "Width" => 1,
        "Height" => 1, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
    }, vec![255, 0, 0]));
    let mut form_stream = Stream::new(dictionary! {
        "Type" => "XObject", "Subtype" => "Form",
        "BBox" => vec![0.into(), 0.into(), 120.into(), 100.into()],
        "Resources" => dictionary! { "XObject" => dictionary! { "Photo" => picture } },
    }, b"q 50 0 0 30 10 10 cm /Photo Do Q\n".to_vec());
    form_stream.compress().unwrap();
    let form = doc.add_object(form_stream);
    let link = doc.add_object(dictionary! {
        "Type" => "Annot", "Subtype" => "Link", "Rect" => vec![0.into(), 0.into(), 20.into(), 20.into()],
        "A" => dictionary! { "S" => "URI", "URI" => Object::string_literal("https://example.com") },
    });
    let content = doc.add_object(Stream::new(dictionary! {}, b"q 1 0 0 1 5 5 cm /Wrapped Do Q\nq 1 0 0 1 10 80 cm /Wrapped Do Q\nq 30 0 0 20 100 30 cm /Photo Do Q\nBT /F1 12 Tf 25 245 Td (Relazione) Tj ET\n".to_vec()));
    let mut kids = Vec::new();
    for _ in 0..2 {
        kids.push(doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "Contents" => content,
            "Annots" => vec![Object::Reference(link)],
        }).into());
    }
    doc.objects.insert(pages, dictionary! {
        "Type" => "Pages", "Kids" => kids, "Count" => 2,
        "MediaBox" => vec![0.into(), 0.into(), 300.into(), 300.into()],
        "Resources" => dictionary! {
            "XObject" => dictionary! { "Photo" => picture, "Wrapped" => form },
            "Font" => dictionary! { "F1" => dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" } },
        },
    }.into());
    let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", root);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn edits_only_the_selected_occurrence_of_a_shared_image() {
    let original = fixture();
    let before = pdfmod::read_text(&original, 0).unwrap();
    assert_eq!(images::targets(&before).len(), 3);
    assert_eq!(before.images[0].id, before.images[2].id);
    let blue = image::RgbImage::from_pixel(4, 3, image::Rgb([0, 0, 255]));
    let mut replacement = std::io::Cursor::new(Vec::new());
    blue.write_to(&mut replacement, image::ImageFormat::Png).unwrap();
    let rect = Rect::new(25.0, 232.0, 70.0, 38.0);
    let replace = Edit::ExistingImage { page: 0, index: 0, change: Some(images::Change { rect, data: Some(Arc::new(replacement.into_inner())) }) };
    let remove = Edit::ExistingImage { page: 0, index: 2, change: None };
    let after_bytes = pdfmod::apply(&original, &[replace.clone(), remove], &SaveOpts::default()).unwrap();
    let after = pdfmod::read_text(&after_bytes, 0).unwrap();
    assert_eq!(after.images.len(), 2);
    assert_eq!(images::targets(&after)[0].rect, rect);
    assert_ne!(after.images[0].id, before.images[0].id);
    assert_eq!(after.images[1].quad, before.images[1].quad);
    assert_eq!(after.images[1].id, before.images[1].id);
    assert_eq!(after.flat().0, before.flat().0);

    let after_doc = Document::load_mem(&after_bytes).unwrap();
    let second = pdfmod::read_text(&after_bytes, 1).unwrap();
    assert_eq!(second.images.len(), 3);
    for (a, b) in second.images.iter().zip(&before.images) {
        assert_eq!((a.id, a.quad), (b.id, b.quad));
    }
    let page = after_doc.get_pages()[&1];
    let refs = after_doc.get_dictionary(page).unwrap().get(b"Annots").unwrap().as_array().unwrap();
    let link = after_doc.get_dictionary(refs[0].as_reference().unwrap()).unwrap();
    assert_eq!(link.get(b"Subtype").unwrap().as_name().unwrap(), b"Link");
    let undo = pdfmod::apply(&original, &[replace], &SaveOpts::default()).unwrap();
    assert_eq!(pdfmod::read_text(&undo, 0).unwrap().images.len(), 3);
}

#[test]
fn replacement_stands_upright_on_a_rotated_page() {
    // Pagina con /Rotate 90: l'immagine del file appare girata; la sostituta deve stare dritta come la si vede.
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let picture = doc.add_object(Stream::new(dictionary! {
        "Type" => "XObject", "Subtype" => "Image", "Width" => 1,
        "Height" => 1, "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
    }, vec![0, 200, 0]));
    let content = doc.add_object(Stream::new(dictionary! {}, b"q 60 0 0 40 50 100 cm /Photo Do Q\n".to_vec()));
    let page = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages, "Contents" => content, "Rotate" => 90 });
    doc.objects.insert(pages, dictionary! {
        "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
        "MediaBox" => vec![0.into(), 0.into(), 400.into(), 300.into()],
        "Resources" => dictionary! { "XObject" => dictionary! { "Photo" => picture } },
    }.into());
    let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", root);
    let mut original = Vec::new();
    doc.save_to(&mut original).unwrap();

    let before = pdfmod::read_text(&original, 0).unwrap();
    let old = before.images[0].quad;
    assert!((old[1].1 - old[0].1).abs() > (old[1].0 - old[0].0).abs(), "nella vista l'originale è girato");
    let wide = image::RgbImage::from_pixel(4, 3, image::Rgb([0, 0, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    wide.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let rect = Rect::new(80.0, 60.0, 40.0, 30.0);
    let edit = Edit::ExistingImage { page: 0, index: 0, change: Some(images::Change { rect, data: Some(Arc::new(png.into_inner())) }) };
    let saved = pdfmod::apply(&original, &[edit], &SaveOpts::default()).unwrap();
    let q = pdfmod::read_text(&saved, 0).unwrap().images[0].quad;
    // In basso a sinistra, in basso a destra, in alto a destra, in alto a sinistra: dritta nella pagina vista.
    let want = [(rect.x, rect.bottom()), (rect.right(), rect.bottom()), (rect.right(), rect.y), (rect.x, rect.y)];
    for (got, want) in q.iter().zip(want) {
        assert!((got.0 - want.0).abs() < 0.05 && (got.1 - want.1).abs() < 0.05, "{q:?} invece di {want:?}");
    }
    assert_eq!(images::targets(&pdfmod::read_text(&saved, 0).unwrap())[0].rect, rect);
}
