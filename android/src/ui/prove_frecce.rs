//! Prove delle frecce Annulla e Ripeti del telefono (come le due frecce in alto a destra del computer
//! dalla 0.71): Rivedi, gate della citometria, Pagine e Unisci del PDF, «Annulla tutto» dell'editor.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cedro::ui::gfx::{Fonts, GlyphCache, Painter};
use cedro::ui::review::Review;
use cedro::ui::theme::ThemeId;

use super::banco::cito::CitAz;
use super::banco::BanAz;
use super::pdf::{Pagina, PdfAz};
use super::rivedi::RivAz;
use super::{App, Azione, Forma, Tasto};

fn disegna(a: &mut App, cache: &mut GlyphCache, w: f32, h: f32) {
    let mut p = Painter::new(w as u32, h as u32, 1.0, Fonts::for_theme(a.tema), cache);
    a.disegna(&mut p, w, h);
}

/// Il riquadro toccabile di un'azione nell'ultimo disegno.
fn riquadro(a: &App, az: Azione) -> Option<(f32, f32, f32, f32)> {
    a.colpi.iter().find_map(|(f, x)| match f {
        Forma::R(r) if *x == az => Some(*r),
        _ => None,
    })
}

/// Un tocco col dito nel mezzo del riquadro di `az` (deve esserci e rispondere a lui).
fn tocca(a: &mut App, az: Azione) {
    let r = riquadro(a, az).unwrap_or_else(|| panic!("{az:?} non si tocca"));
    let (x, y) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    assert_eq!(a.trova(x, y), Some(az));
    a.tocca_giu(x, y);
    a.tocca_su(x, y);
}

fn cartella(nome: &str) -> PathBuf {
    let d = crate::storage::nuova_cartella(&std::env::temp_dir().join(format!("cedro-prove-{nome}"))).unwrap();
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn rivedi_annulla_e_ripete_la_scrittura_e_le_correzioni() {
    let dir = cartella("rivedi");
    let src = dir.join("referto.wav");
    let rows = vec![
        cedro::trascrizione::Segment { t0: 0, t1: 300, text: "Tre mitosi".into(), speaker: None },
        cedro::trascrizione::Segment { t0: 300, t1: 600, text: "per campo".into(), speaker: None },
    ];
    let mut a = App::new(ThemeId::Cedro);
    a.apri_rivedi_con(Review::new(&src, 6.0, "it".into(), rows, vec![], None), "Referto".into(), 0, None, None);
    let mut cache = GlyphCache::new();
    disegna(&mut a, &mut cache, 392.0, 800.0);
    // Appena aperta: frecce grigie, senza tocco.
    assert!(riquadro(&a, Azione::Riv(RivAz::Freccia(true))).is_none());
    assert!(riquadro(&a, Azione::Riv(RivAz::Freccia(false))).is_none());
    // Le lettere scritte di fila sono un passo solo.
    let rv = a.rivedi.as_mut().unwrap();
    for c in " forti".chars() {
        rv.tasto_frase(0, Tasto::Car(c));
    }
    assert_eq!(rv.r.rows[0].text, "Tre mitosi forti");
    disegna(&mut a, &mut cache, 392.0, 800.0);
    tocca(&mut a, Azione::Riv(RivAz::Freccia(true)));
    assert_eq!(a.rivedi.as_ref().unwrap().r.rows[0].text, "Tre mitosi");
    disegna(&mut a, &mut cache, 392.0, 800.0);
    assert!(riquadro(&a, Azione::Riv(RivAz::Freccia(true))).is_none(), "niente altro da annullare");
    tocca(&mut a, Azione::Riv(RivAz::Freccia(false)));
    assert_eq!(a.rivedi.as_ref().unwrap().r.rows[0].text, "Tre mitosi forti");
    // Dopo un altro comando le lettere fanno un passo nuovo; anche i nomi delle voci si annullano.
    let rv = a.rivedi.as_mut().unwrap();
    rv.fine_scrittura();
    rv.tasto_frase(0, Tasto::Canc);
    rv.tasto_frase(0, Tasto::Canc);
    assert_eq!(rv.r.rows[0].text, "Tre mitosi for");
    rv.freccia(true);
    assert_eq!(rv.r.rows[0].text, "Tre mitosi forti");
    rv.freccia(true);
    assert_eq!(rv.r.rows[0].text, "Tre mitosi");
    // Un nuovo passo svuota il Ripeti, come sul computer.
    rv.tasto_frase(1, Tasto::Car('!'));
    assert!(!rv.r.can_redo());
    // Il Canc su un campo vuoto non fa un passo vuoto.
    rv.r.rows[1].text.clear();
    rv.fine_scrittura();
    let prima = rv.r.can_undo();
    rv.r.undo();
    rv.r.redo();
    rv.tasto_frase(1, Tasto::Canc);
    assert_eq!(rv.r.can_undo(), prima);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pagine_del_pdf_tornano_com_erano_un_passo_alla_volta() {
    let mut a = App::new(ThemeId::Cedro);
    a.file = Some(super::Archivio { path: PathBuf::from("/tmp/cinque.pdf"), nome: "cinque.pdf".into(), dim: 0 });
    a.pdf.pagina = Some(Pagina::Pagine);
    a.pdf.ordine = (1..=5).map(|n| super::pdf::Pag { n, rot: 0, via: false }).collect();
    let stato = |a: &App| a.pdf.ordine.iter().map(|p| (p.n, p.rot, p.via)).collect::<Vec<_>>();
    let iniziale = stato(&a);
    assert!(!a.pdf.puo_annullare(Pagina::Pagine, true));
    // Ruota la 2, togli la 3, sposta la 5 davanti alla 1.
    a.azione_pdf(PdfAz::PaginaTocco(1));
    a.azione_pdf(PdfAz::Strumento(0));
    let girata = stato(&a);
    assert_eq!(girata[1].1, 90);
    a.azione_pdf(PdfAz::PaginaTocco(1));
    a.azione_pdf(PdfAz::PaginaTocco(2));
    a.azione_pdf(PdfAz::Strumento(1));
    let tolta = stato(&a);
    assert!(tolta[2].2);
    a.azione_pdf(PdfAz::PaginaTocco(2));
    a.azione_pdf(PdfAz::PaginaTocco(4));
    a.azione_pdf(PdfAz::Strumento(2));
    a.azione_pdf(PdfAz::PaginaTocco(0));
    let spostata = stato(&a);
    assert_eq!(spostata[0].0, 5);
    // Scegliere le pagine non è un passo: tre passi indietro e si torna all'inizio.
    a.azione_pdf(PdfAz::Freccia(true));
    assert_eq!(stato(&a), tolta);
    a.azione_pdf(PdfAz::Freccia(true));
    assert_eq!(stato(&a), girata);
    a.azione_pdf(PdfAz::Freccia(true));
    assert_eq!(stato(&a), iniziale);
    assert!(!a.pdf.puo_annullare(Pagina::Pagine, true));
    a.azione_pdf(PdfAz::Freccia(false));
    a.azione_pdf(PdfAz::Freccia(false));
    a.azione_pdf(PdfAz::Freccia(false));
    assert_eq!(stato(&a), spostata);
    // Le frecce si vedono e si toccano nella testata di Pagine.
    let mut cache = GlyphCache::new();
    disegna(&mut a, &mut cache, 392.0, 800.0);
    assert!(riquadro(&a, Azione::Pdf(PdfAz::Freccia(false))).is_none(), "niente da ripetere");
    tocca(&mut a, Azione::Pdf(PdfAz::Freccia(true)));
    assert_eq!(stato(&a), tolta);
    // Ruota senza pagine scelte non fa un passo.
    a.pdf.scelte.clear();
    a.azione_pdf(PdfAz::Strumento(0));
    assert_eq!(stato(&a), tolta);
    a.azione_pdf(PdfAz::Freccia(false));
    assert_eq!(stato(&a), spostata);
}

#[test]
fn unisci_un_pdf_tolto_per_sbaglio_torna() {
    let mut a = App::new(ThemeId::Cedro);
    a.pdf.pagina = Some(Pagina::Unisci);
    a.aggiungi_pdf(vec![(PathBuf::from("/tmp/a.pdf"), "a.pdf".into()), (PathBuf::from("/tmp/b.pdf"), "b.pdf".into())]);
    let nomi = |a: &App| a.pdf.unisci.iter().map(|d| d.nome.clone()).collect::<Vec<_>>();
    assert_eq!(nomi(&a), ["a.pdf", "b.pdf"]);
    a.azione_pdf(PdfAz::Togli(0));
    assert_eq!(nomi(&a), ["b.pdf"]);
    a.azione_pdf(PdfAz::Freccia(true));
    assert_eq!(nomi(&a), ["a.pdf", "b.pdf"]);
    // Anche aggiungere si annulla.
    a.azione_pdf(PdfAz::Freccia(true));
    assert!(nomi(&a).is_empty());
    a.azione_pdf(PdfAz::Freccia(false));
    a.azione_pdf(PdfAz::Freccia(false));
    assert_eq!(nomi(&a), ["b.pdf"]);
}

fn fcs_piccolo(path: &Path) {
    let eventi = 600;
    let mut d = Vec::new();
    for i in 0..eventi {
        let (x, y) = if i % 2 == 0 { (100.0 + i as f32, 200.0) } else { (5000.0, 9000.0 + i as f32) };
        d.extend_from_slice(&x.to_le_bytes());
        d.extend_from_slice(&y.to_le_bytes());
    }
    let mut k: Vec<(String, String)> = [("$BYTEORD", "1,2,3,4"), ("$DATATYPE", "F"), ("$MODE", "L"), ("$NEXTDATA", "0"), ("$PAR", "2"), ("$TOT", "600")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    for (i, n) in ["FSC-A", "SSC-A"].iter().enumerate() {
        k.push((format!("$P{}N", i + 1), n.to_string()));
        k.push((format!("$P{}B", i + 1), "32".into()));
        k.push((format!("$P{}R", i + 1), "262144".into()));
        k.push((format!("$P{}E", i + 1), "0,0".into()));
    }
    std::fs::write(path, cedro::citometria::fcs::scrivi(&k, &d)).unwrap();
}

/// Apre un file nel banco e aspetta che il thread l'abbia letto (o abbia detto che non si legge).
fn ed(a: &mut App) -> &mut cedro::ui::pdfeditor::PdfEd {
    a.editor.as_mut().unwrap().s.app.ed.as_mut().unwrap()
}

fn apri_nel_banco(a: &mut App, cache: &mut GlyphCache, path: &Path) {
    assert!(a.apri_banco(path.to_path_buf(), path.file_name().unwrap().to_string_lossy().into_owned()));
    let t = Instant::now();
    while a.banco.as_ref().and_then(|b| b.aperto.as_ref()).is_some_and(|x| x.dato.is_none()) {
        assert!(t.elapsed() < Duration::from_secs(60), "il banco non legge {path:?}");
        disegna(a, cache, 392.0, 800.0);
        std::thread::sleep(Duration::from_millis(5));
    }
    disegna(a, cache, 392.0, 800.0);
}

#[test]
fn gate_della_citometria_si_annullano_e_si_ripetono() {
    let dir = cartella("cito");
    let f = dir.join("prova.fcs");
    fcs_piccolo(&f);
    let mut a = App::new(ThemeId::Cedro);
    let mut cache = GlyphCache::new();
    apri_nel_banco(&mut a, &mut cache, &f);
    let gate = |a: &App| a.banco.as_ref().unwrap().cito.gate.len();
    let cito = |b: bool| Azione::Banco(BanAz::Cito(CitAz::Annulla(b)));
    assert!(riquadro(&a, cito(true)).is_none());
    a.attiva(Azione::Banco(BanAz::Cito(CitAz::NuovoGate)));
    a.attiva(Azione::Banco(BanAz::Cito(CitAz::NuovoGate)));
    assert_eq!(gate(&a), 2);
    let primo = a.banco.as_ref().unwrap().cito.gate[0].clone();
    // Togli il primo: con lui va via anche il secondo se era disegnato dentro di lui (qui no).
    a.banco.as_mut().unwrap().cito.scelto = Some(0);
    a.attiva(Azione::Banco(BanAz::Cito(CitAz::TogliGate)));
    assert_eq!(gate(&a), 1);
    disegna(&mut a, &mut cache, 392.0, 800.0);
    tocca(&mut a, cito(true));
    assert_eq!(gate(&a), 2);
    assert_eq!(a.banco.as_ref().unwrap().cito.gate[0], primo);
    assert_eq!(a.banco.as_ref().unwrap().cito.scelto, Some(0), "torna scelto quello tolto");
    a.attiva(cito(true));
    a.attiva(cito(true));
    assert_eq!(gate(&a), 0);
    assert!(!a.banco.as_ref().unwrap().cito.puo_annullare(true));
    a.attiva(cito(false));
    a.attiva(cito(false));
    a.attiva(cito(false));
    assert_eq!(gate(&a), 1);
    // Un file nuovo riparte senza storia.
    apri_nel_banco(&mut a, &mut cache, &f);
    assert!(!a.banco.as_ref().unwrap().cito.puo_annullare(true));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_pdf_annulla_tutto_dal_foglio_salva_e_la_freccia_lo_rimette() {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/circolare.pdf");
    let mut a = App::new(ThemeId::Cedro);
    a.anim.calmo = true;
    let mut cache = GlyphCache::new();
    a.vai_casa();
    a.vista_editor(&pdf);
    let t = Instant::now();
    while a.editor.as_ref().is_some_and(|e| e.s.app.ed.as_ref().is_none_or(|ed| ed.opened.is_none())) && t.elapsed() < Duration::from_secs(30) {
        let _ = a.editor_poll();
        disegna(&mut a, &mut cache, 392.0, 800.0);
        std::thread::sleep(Duration::from_millis(20));
    }
    ed(&mut a).rotate_pages(&[0], 1);
    ed(&mut a).rotate_pages(&[0], 1);
    assert_eq!(ed(&mut a).edits.len(), 1, "le due girate sono una modifica sola della stessa pagina");
    a.vista_editor_salva();
    disegna(&mut a, &mut cache, 392.0, 800.0);
    // Il foglio Salva ha «Annulla tutto»: un tocco e il PDF torna com'era, il foglio si chiude.
    let atto = a.editor.as_ref().unwrap().atti.iter().position(|(x, _)| *x == cedro::ui::pdfedact::EdAct::UndoAll).expect("Annulla tutto nel foglio Salva");
    tocca(&mut a, Azione::Ed(super::editor::EdAz::Atto(atto as u16)));
    assert!(ed(&mut a).edits.is_empty());
    assert_eq!(ed(&mut a).unsaved(), 0);
    let avviso = a.editor.as_ref().unwrap().s.app.notice.as_ref().map(|n| n.text.clone()).unwrap_or_default();
    assert!(avviso.ends_with("La freccia Annulla la rimette."), "{avviso}");
    assert!(!avviso.contains("Ctrl"));
    ed(&mut a).undo();
    assert_eq!(ed(&mut a).edits.len(), 1);
    // Senza modifiche il foglio non lo propone.
    ed(&mut a).undo_all();
    a.vista_editor_salva();
    disegna(&mut a, &mut cache, 392.0, 800.0);
    assert!(!a.editor.as_ref().unwrap().atti.iter().any(|(x, _)| *x == cedro::ui::pdfedact::EdAct::UndoAll));
}
