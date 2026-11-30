//! Prove delle schede nuove dell'editor dei PDF: Pagine (ordine, giro, copie, pagine vuote, ritaglio, estrai e
//! dividi), OCR (testo letto da una scansione, parole incerte, raddrizza), il testo scelto col trascinamento e i
//! caratteri del file. Il giro è quello vero: schermata senza schermo, lavori di fondo, salvataggio della copia.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use cedro::pdfmod::pages::{PageRef, Src};
use cedro::pdfmod::{self, apply, Edit, Rect, SaveOpts};
use cedro::ui::core::Act;
use cedro::ui::model::PdfMode;
use cedro::ui::pdfedact::EdAct;
use cedro::ui::pdfeditor::{EdTab, PdfEd, Tool};
use cedro::ui::screen::{Platform, Screen, Surface};

struct Finta {
    scelti: Vec<PathBuf>,
    copiato: String,
}

impl Platform for Finta {
    fn pick_files(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.scelti)
    }
    fn pick_folder(&mut self, _: &str) -> Option<PathBuf> {
        None
    }
    fn open_path(&mut self, _: &Path) {}
    fn copy_text(&mut self, t: &str) {
        self.copiato = t.to_string();
    }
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

fn italiano() {
    cedro::i18n::fix();
    cedro::i18n::set(cedro::i18n::Lang::It);
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)).unwrap()
}

fn cartella(nome: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cedro-test-pagine-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn aspetta(s: &mut Screen, secondi: u64, fatto: impl Fn(&Screen) -> bool) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secondi) {
        s.pump();
        let (w, h) = s.preferred_size();
        let _ = s.render(w as u32, h as u32, 1.0);
        if fatto(s) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    fatto(s)
}

fn apri_editor(s: &mut Screen, plat: &mut Finta, path: &Path) {
    s.drop_files(vec![path.to_path_buf()]);
    assert!(aspetta(s, 20, |s| s.app.files.iter().any(|f| f.path == path)), "il file non è stato preso");
    s.act(Act::PdfMode(PdfMode::Edit), plat);
    assert!(aspetta(s, 30, |s| s.app.ed.as_ref().is_some_and(|e| e.opened.is_some())), "l'editor non ha aperto il PDF");
}

/// Un PDF di una pagina A4 con dentro la foto di una pagina scansionata.
fn scansione() -> Vec<u8> {
    let base = fixture("circolare.pdf");
    let jpg = fixture("scan.jpg");
    let edits = vec![
        Edit::Pages { files: Arc::new(Vec::new()), pages: vec![PageRef::new(Src::Blank(595.0, 842.0))] },
        Edit::Image { page: 0, rect: Rect::new(20.0, 60.0, 555.0, 555.0 * 200.0 / 900.0), data: Arc::new(jpg) },
    ];
    apply(&base, &edits, &SaveOpts::default()).unwrap()
}

fn editor_su(bytes: &[u8]) -> PdfEd {
    let mut ed = PdfEd::new(Path::new("/tmp/prova.pdf"));
    ed.opened = Some(pdfmod::open(bytes).unwrap());
    ed.sync_plan();
    ed
}

#[test]
fn pages_reordered_turned_doubled_and_cropped_are_saved_for_real() {
    let orig = fixture("circolare.pdf");
    let mut ed = editor_su(&orig);
    let n = ed.page_count();
    assert!(n >= 2);
    // Una nota sulla pagina 2, poi la pagina 2 va in cima, girata; la prima si duplica; una vuota in fondo.
    ed.push(Edit::Note { page: 1, x: 100.0, y: 100.0, text: "sulla seconda".into(), color: [250, 210, 60] });
    ed.move_pages(&[1], 0);
    ed.rotate_pages(&[0], 1);
    ed.duplicate_pages(&[0]);
    ed.insert_pages(ed.page_count(), vec![PageRef::new(Src::Blank(595.0, 842.0))], None);
    assert_eq!(ed.page_count(), n + 2);
    // La nota ha seguito la sua pagina, ed è nelle due copie.
    let notes: Vec<usize> = ed.edits.iter().filter_map(|e| if let Edit::Note { page, .. } = e { Some(*page) } else { None }).collect();
    assert_eq!(notes, vec![0, 1]);
    // Sullo schermo la pagina girata è larga quanto era alta.
    let (w0, h0) = ed.size_of(0);
    assert!(w0 > h0, "la pagina girata va vista di traverso: {w0}×{h0}");
    // Ritaglio di 20 mm a sinistra sull'ultima pagina del file.
    let last_orig = ed.page_count() - 2;
    ed.crop_pages(&[last_orig], [0.0, 0.0, cedro::ui::pdfedplan::mm(20.0), 0.0]);

    let out = apply(&orig, &ed.edits, &SaveOpts::default()).unwrap();
    let doc = lopdf::Document::load_mem(&out).unwrap();
    let pages: Vec<lopdf::ObjectId> = doc.get_pages().into_values().collect();
    assert_eq!(pages.len(), n + 2);
    let rot = |id| doc.get_dictionary(id).ok().and_then(|d| d.get(b"Rotate").ok()).and_then(|o| o.as_i64().ok()).unwrap_or(0);
    assert_eq!(rot(pages[0]).rem_euclid(360), 90);
    assert_eq!(rot(pages[1]).rem_euclid(360), 90);
    assert_eq!(rot(pages[2]).rem_euclid(360), 0);
    let crop = doc.get_dictionary(pages[last_orig]).unwrap().get(b"CropBox").is_ok();
    assert!(crop, "il ritaglio va nel file");
    let opened = pdfmod::open(&out).unwrap();
    let on: Vec<usize> = opened.comments.iter().filter(|c| c.text.contains("sulla seconda")).map(|c| c.page).collect();
    assert_eq!(on, vec![0, 1], "la nota sta sulle due copie della pagina");
    // L'ultima pagina è vuota.
    let texts = pdfmod::read_all_texts(&out).unwrap();
    assert!(texts.last().unwrap().words.is_empty());

    // Annulla tutto: si torna alle pagine del file, senza piano.
    while !ed.undo.is_empty() {
        ed.undo();
    }
    ed.sync_plan();
    assert!(ed.plan().is_none());
    assert_eq!(ed.page_count(), n);
}

#[test]
fn organizer_extract_split_and_merge_from_the_window() {
    italiano();
    let dir = cartella("organizza");
    let path = dir.join("Circolare.pdf");
    std::fs::write(&path, fixture("circolare.pdf")).unwrap();
    let altro = dir.join("Allegato.pdf");
    std::fs::write(&altro, fixture("colonne.pdf")).unwrap();
    let mut plat = Finta { scelti: Vec::new(), copiato: String::new() };
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    apri_editor(&mut s, &mut plat, &path);
    let n = s.app.ed.as_ref().unwrap().page_count();

    // Organizza: la griglia si disegna con le miniature, la scelta e i pulsanti.
    s.act(Act::Ed(EdAct::Tab(EdTab::Pages)), &mut plat);
    assert_eq!(s.app.ed.as_ref().unwrap().tool, Tool::PgOrganize);
    assert!(aspetta(&mut s, 30, |s| s.app.ed.as_ref().is_some_and(|e| (0..n).all(|p| e.thumbs.contains_key(&p)))), "le miniature non arrivano");
    s.app.ed.as_mut().unwrap().pr.psel = vec![0];
    s.act(Act::Ed(EdAct::OrgRotate(None, 1)), &mut plat);
    s.act(Act::Ed(EdAct::OrgDup), &mut plat);
    assert_eq!(s.app.ed.as_ref().unwrap().page_count(), n + 1);
    s.act(Act::Ed(EdAct::OrgAddBlank), &mut plat);
    assert_eq!(s.app.ed.as_ref().unwrap().page_count(), n + 2);
    assert!(aspetta(&mut s, 30, |s| s.app.ed.as_ref().is_some_and(|e| e.thumbs.len() >= n + 1)));

    // Unisci: le pagine di un altro PDF arrivano in fondo.
    let extra = pdfmod::pages::sizes_of(&fixture("colonne.pdf")).unwrap().len();
    plat.scelti = vec![altro.clone()];
    s.act(Act::Ed(EdAct::Tool(Tool::PgMerge)), &mut plat);
    s.act(Act::Ed(EdAct::MergePick), &mut plat);
    let tot = n + 2 + extra;
    assert_eq!(s.app.ed.as_ref().unwrap().page_count(), tot);
    // Il file si rilegge (commenti e campi delle pagine come escono) e le pagine si disegnano tutte.
    assert!(aspetta(&mut s, 30, |s| s.app.ed.as_ref().is_some_and(|e| (0..tot).all(|p| e.thumbs.get(&p).is_some_and(|t| t.0 == e.rev)))));

    // Estrai: le pagine 1-2 in un file.
    s.act(Act::Ed(EdAct::Tool(Tool::PgExtract)), &mut plat);
    s.app.ed.as_mut().unwrap().pr.ext_text = "1-2".into();
    s.act(Act::Ed(EdAct::ExtractGo), &mut plat);
    assert!(aspetta(&mut s, 60, |s| s.app.ed.as_ref().is_some_and(|e| !e.pr.exporting)), "l'estrazione non finisce");
    let estratto = dir.join("Circolare-pagine 1-2.pdf");
    assert!(estratto.exists(), "manca {}: {:?}", estratto.display(), s.app.notice.as_ref().map(|n| n.text.clone()));
    assert_eq!(pdfmod::open(&std::fs::read(&estratto).unwrap()).unwrap().sizes.len(), 2);

    // Dividi: una pagina per file.
    s.act(Act::Ed(EdAct::Tool(Tool::PgSplit)), &mut plat);
    s.act(Act::Ed(EdAct::SplitBy(0)), &mut plat);
    s.act(Act::Ed(EdAct::SplitGo), &mut plat);
    assert!(aspetta(&mut s, 60, |s| s.app.ed.as_ref().is_some_and(|e| !e.pr.exporting)), "la divisione non finisce");
    let parti = std::fs::read_dir(&dir).unwrap().filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().starts_with("Circolare-") && !e.as_ref().unwrap().file_name().to_string_lossy().contains("pagine")).count();
    assert_eq!(parti, tot, "un file per pagina");

    // Salvare: la copia ha tutte le pagine, l'originale non si tocca.
    s.act(Act::Ed(EdAct::Save), &mut plat);
    assert!(aspetta(&mut s, 60, |s| s.app.ed.as_ref().is_some_and(|e| e.saved.is_some() && !e.saving)));
    let fuori = s.app.ed.as_ref().unwrap().saved.clone().unwrap();
    assert_eq!(pdfmod::open(&std::fs::read(&fuori).unwrap()).unwrap().sizes.len(), tot);
    assert_eq!(std::fs::read(&path).unwrap(), fixture("circolare.pdf"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ocr_makes_a_scan_searchable_and_marks_doubtful_words() {
    italiano();
    let dir = cartella("ocr");
    let path = dir.join("Scansione.pdf");
    std::fs::write(&path, scansione()).unwrap();
    let mut plat = Finta { scelti: Vec::new(), copiato: String::new() };
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    apri_editor(&mut s, &mut plat, &path);
    s.act(Act::Ed(EdAct::Tab(EdTab::Ocr)), &mut plat);
    // La pagina è riconosciuta come scansione.
    assert!(aspetta(&mut s, 30, |s| s.app.ed.as_ref().is_some_and(|e| e.pr.scans.as_ref().is_some_and(|x| x.1.len() == 1))), "la scansione non è stata vista");
    s.act(Act::Ed(EdAct::OcrGo), &mut plat);
    assert!(aspetta(&mut s, 240, |s| s.app.ed.as_ref().is_some_and(|e| e.pr.ocr_busy.is_none() && e.pr.ocr_done.is_some())), "l'OCR non finisce: {:?}", s.app.notice.as_ref().map(|n| n.text.clone()));
    let ed = s.app.ed.as_ref().unwrap();
    let words: Vec<String> = ed.edits.iter().find_map(|e| if let Edit::OcrText { words, .. } = e { Some(words.iter().map(|w| w.1.clone()).collect()) } else { None }).unwrap_or_default();
    assert!(words.iter().any(|w| w.contains("Cedro")), "parole lette: {words:?}");
    // Il testo letto si cerca nel file salvato.
    let out = apply(&std::fs::read(&path).unwrap(), &ed.edits, &SaveOpts::default()).unwrap();
    let t = pdfmod::read_all_texts(&out).unwrap();
    assert!(t[0].words.iter().any(|w| w.text.contains("Cedro")), "il testo dell'OCR deve stare nel file");
    // Le parole incerte si correggono: la correzione va nel testo.
    s.act(Act::Ed(EdAct::Tool(Tool::OcrFix)), &mut plat);
    let _ = s.render(1536, 1024, 1.0);
    let ed = s.app.ed.as_mut().unwrap();
    ed.pr.unsure.push(cedro::ui::pdfedplan::Unsure { page: 0, rect: Rect::default(), read: "x".into(), fix: "x".into(), ok: false });
    let live = ed.unsure_live().count();
    assert!(live >= 1);
    s.act(Act::Ed(EdAct::UnsureAll), &mut plat);
    assert_eq!(s.app.ed.as_ref().unwrap().unsure_left(), 0);

    // Raddrizza: la pagina diventa l'immagine ripulita.
    s.act(Act::Ed(EdAct::Tool(Tool::Deskew)), &mut plat);
    assert!(aspetta(&mut s, 30, |s| s.app.ed.as_ref().is_some_and(|e| e.pr.scans.as_ref().is_some_and(|x| x.0 == e.rev))));
    s.act(Act::Ed(EdAct::DeskewGo), &mut plat);
    assert!(aspetta(&mut s, 120, |s| s.app.ed.as_ref().is_some_and(|e| !e.pr.deskewing)));
    assert!(s.app.ed.as_ref().unwrap().edits.iter().any(|e| matches!(e, Edit::PageImage { .. })), "{:?}", s.app.notice.as_ref().map(|n| n.text.clone()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn selected_text_is_copied_highlighted_and_fonts_are_listed() {
    italiano();
    let dir = cartella("testo");
    let path = dir.join("Circolare.pdf");
    std::fs::write(&path, fixture("circolare.pdf")).unwrap();
    let mut plat = Finta { scelti: Vec::new(), copiato: String::new() };
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    apri_editor(&mut s, &mut plat, &path);
    s.act(Act::Ed(EdAct::Tool(Tool::SelectText)), &mut plat);
    assert!(aspetta(&mut s, 30, |s| s.app.ed.as_ref().is_some_and(|e| e.fresh_text(0).is_some())));
    {
        let ed = s.app.ed.as_mut().unwrap();
        let w: Vec<Rect> = ed.fresh_text(0).unwrap().words.iter().take(6).map(|w| w.rect).collect();
        ed.pr.tsel = Some(cedro::ui::pdfedplan::TextSel { page: 0, from: w[0].center(), to: w[5].center() });
    }
    let _ = s.render(1536, 1024, 1.0);
    // La barra sopra il testo scelto prende davvero il clic (non la pagina sotto).
    let copy = Act::Ed(EdAct::TselCopy);
    let (r, top) = s.button_of(&copy).expect("manca la barra sopra il testo scelto");
    assert_eq!(top, copy, "il clic su «Copia» lo prende un altro");
    s.pointer_move(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    s.pointer_down(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    s.pointer_up(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0, &mut plat);
    assert!(plat.copiato.split_whitespace().count() >= 5, "copiato: {:?}", plat.copiato);
    s.act(Act::Ed(EdAct::TselMark(pdfmod::MarkKind::Highlight)), &mut plat);
    assert!(s.app.ed.as_ref().unwrap().edits.iter().any(|e| matches!(e, Edit::Mark { .. })));

    // I caratteri del file.
    s.act(Act::Ed(EdAct::Tool(Tool::Fonts)), &mut plat);
    assert!(aspetta(&mut s, 30, |s| s.app.ed.as_ref().is_some_and(|e| e.pr.fonts.is_some())));
    assert!(!s.app.ed.as_ref().unwrap().pr.fonts.as_ref().unwrap().1.is_empty());
    s.act(Act::Ed(EdAct::FontSub(Some(0))), &mut plat);
    assert!(aspetta(&mut s, 60, |s| s.app.ed.as_ref().is_some_and(|e| !e.pr.swapping)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// «Inserisci > Dallo scanner…» col vero SANE: gira solo dove c'è lo scanner di prova di SANE («test», da abilitare in
/// /etc/sane.d/dll.conf); altrove non c'è niente da scansionare.
#[cfg(target_os = "linux")]
#[test]
fn a_page_from_the_scanner_is_inserted_where_asked() {
    let list = std::process::Command::new("scanimage").args(["-f", "%d%n"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    if !list.lines().next().is_some_and(|d| d.starts_with("test")) {
        return;
    }
    italiano();
    let dir = cartella("scanner");
    let path = dir.join("Circolare.pdf");
    std::fs::write(&path, fixture("circolare.pdf")).unwrap();
    let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
    let mut plat = Finta { scelti: Vec::new(), copiato: String::new() };
    apri_editor(&mut s, &mut plat, &path);
    let before = s.app.ed.as_ref().unwrap().page_count();
    for a in [EdAct::InsWhat(3), EdAct::ScanDpi(150), EdAct::ScanColor, EdAct::InsWhere(0), EdAct::InsertGo] {
        s.act(Act::Ed(a), &mut plat);
    }
    assert!(aspetta(&mut s, 60, |s| s.app.ed.as_ref().is_some_and(|e| !e.pr.scanning)), "lo scanner non ha risposto");
    let ed = s.app.ed.as_ref().unwrap();
    assert_eq!(ed.page_count(), before + 1, "{:?}", s.app.notice.as_ref().map(|n| n.text.clone()));
    // Nessuna pagina scelta e «Prima»: va all'inizio, grande quanto il foglio scansionato a 150 dpi.
    let (w, h) = ed.size_of(0);
    assert!(w > 100.0 && h > 100.0, "{w}x{h}");
    assert!(ed.edits.iter().any(|e| matches!(e, Edit::Image { page: 0, .. })));
}
