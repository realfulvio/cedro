//! I clic delle schede nuove dell'editor dei PDF: Pagine (organizza, inserisci, estrai, dividi, unisci, ritaglia),
//! OCR (riconosci, correggi, raddrizza) e gli strumenti nuovi del testo (selezione, caratteri).

use std::sync::Arc;

use super::model::Notice;
use super::pdfedact::{image_ready, EdAct};
use super::pdfeditor::{Tool, FONTS};
use super::pdfedplan::{mm, OCR_LANGS};
use super::pdfedwork::{Export, Job, SplitBy};
use super::screen::{Platform, Screen};
use crate::pdfmod::pages::{self, PageRef, Src};
use crate::pdfmod::{Edit, PageSize, Rect};

impl Screen {
    fn ed_say(&mut self, text: impl Into<String>, error: bool) {
        self.app.notice = Some(Notice { text: text.into(), error });
    }

    pub(super) fn ed_act_premium(&mut self, a: EdAct, plat: &mut dyn Platform) {
        let exists = self.app.values.exists;
        let dest = self.app.dest.clone();
        let Some(ed) = self.app.ed.as_mut() else { return };
        let n = ed.page_count();
        let chosen = |ed: &super::pdfeditor::PdfEd, one: Option<usize>| one.map(|i| vec![i]).unwrap_or_else(|| ed.pr.psel.clone());
        match a {
            // ------------------------------------------------------------------ Pagine
            EdAct::OrgRotate(one, q) => {
                let which = chosen(ed, one);
                if which.is_empty() {
                    self.ed_say("Scegli prima le pagine da girare (clic sulle pagine).", false);
                } else {
                    ed.rotate_pages(&which, q);
                }
            }
            EdAct::OrgDup => {
                let which = ed.pr.psel.clone();
                if !which.is_empty() {
                    ed.duplicate_pages(&which);
                }
            }
            EdAct::OrgExtract => {
                ed.pr.ext_text = pages::ranges_text(&ed.pr.psel);
                ed.tool = Tool::PgExtract;
            }
            EdAct::OrgDelete(one) => {
                let which = chosen(ed, one);
                if !which.is_empty() && !ed.delete_pages(&which) {
                    self.ed_say("Deve restare almeno una pagina.", true);
                }
            }
            EdAct::OrgAll => {
                ed.pr.psel = if ed.pr.psel.len() == n { Vec::new() } else { (0..n).collect() };
            }
            EdAct::OrgAddBlank => {
                let (w, h) = if n > 0 { ed.size_of(n - 1) } else { (595.0, 842.0) };
                ed.insert_pages(n, vec![PageRef::new(Src::Blank(w, h))], None);
            }
            EdAct::OrgToggle(p) => {
                if let Some(k) = ed.pr.psel.iter().position(|x| *x == p) {
                    ed.pr.psel.remove(k);
                } else {
                    ed.pr.psel.push(p);
                    ed.pr.psel.sort_unstable();
                }
                ed.pr.anchor = Some(p);
            }
            EdAct::InsWhat(v) => ed.pr.ins_what = v,
            EdAct::ScanDpi(v) => ed.pr.scan_dpi = v,
            EdAct::ScanColor => ed.pr.scan_color = !ed.pr.scan_color,
            EdAct::ScanFeeder => ed.pr.scan_feeder = !ed.pr.scan_feeder,
            EdAct::InsWhere(v) => ed.pr.ins_where = v,
            EdAct::InsertGo => self.ed_insert(plat),
            EdAct::ExtEach => ed.pr.ext_each = !ed.pr.ext_each,
            EdAct::ExtDrop => ed.pr.ext_drop = !ed.pr.ext_drop,
            EdAct::ExtractGo => {
                let text = if ed.pr.ext_text.trim().is_empty() { pages::ranges_text(&ed.pr.psel) } else { ed.pr.ext_text.clone() };
                match pages::parse_ranges(&text, n) {
                    Ok(list) => {
                        if ed.pr.ext_drop && list.len() >= n {
                            self.ed_say("Se le togli tutte, qui non resta niente: lascia almeno una pagina o spegni «Toglile da questo file».", true);
                            return;
                        }
                        let id = ed.id();
                        ed.pr.export_id = id;
                        ed.pr.exporting = true;
                        let how = Export::Pages { pages: list, each: ed.pr.ext_each, drop: ed.pr.ext_drop };
                        let (snap, source) = (ed.snap(), ed.path.clone());
                        self.app.edw.other(Job::Export { snap, id, how, source, dir: dest, exists });
                    }
                    Err(e) => self.ed_say(e, true),
                }
            }
            EdAct::SplitBy(v) => {
                ed.pr.split = match v {
                    1 => SplitBy::Blank,
                    2 => SplitBy::Bookmarks,
                    3 => SplitBy::Size(ed.pr.split_mb),
                    _ => SplitBy::Every(ed.pr.split_n),
                }
            }
            EdAct::SplitGo => {
                let id = ed.id();
                ed.pr.export_id = id;
                ed.pr.exporting = true;
                let how = Export::Split(ed.pr.split);
                let (snap, source) = (ed.snap(), ed.path.clone());
                self.app.edw.other(Job::Export { snap, id, how, source, dir: dest, exists });
            }
            EdAct::MergePick => {
                let files: Vec<_> = plat.pick_files().into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))).collect();
                if files.is_empty() {
                    return;
                }
                let mut added = 0;
                for path in files {
                    match self.ed_pdf_pages(&path) {
                        Ok((bytes, sizes, name)) => {
                            let Some(ed) = self.app.ed.as_mut() else { return };
                            let at = ed.page_count();
                            let add: Vec<PageRef> = (0..sizes.len()).map(|p| PageRef::new(Src::File(0, p))).collect();
                            added += add.len();
                            ed.insert_pages(at, add, Some((bytes, sizes, name)));
                        }
                        Err(e) => self.ed_say(e, true),
                    }
                }
                if added > 0 {
                    self.ed_say(format!("Aggiunte in fondo {added} pagine: trascinale per metterle al loro posto."), false);
                }
            }
            EdAct::CropOn(v) => ed.pr.crop_on = v,
            EdAct::CropZero => {
                ed.pr.crop = [0.0; 4];
                let which = ed.crop_targets();
                if which.iter().any(|p| ed.view_ref(*p).crop.is_some()) {
                    ed.crop_pages(&which, [0.0; 4]);
                }
            }
            EdAct::CropApply => {
                let which = ed.crop_targets();
                let m = ed.pr.crop.map(mm);
                ed.crop_pages(&which, m);
                ed.pr.crop = [0.0; 4];
            }
            EdAct::CropAuto => {
                let id = ed.id();
                ed.pr.margins_id = id;
                let pages = ed.crop_targets();
                let snap = ed.snap();
                self.app.edw.other(Job::Margins { snap, id, pages });
            }
            // ------------------------------------------------------------------ OCR
            EdAct::OcrLang(i) => {
                if let Some((code, _)) = OCR_LANGS.get(i) {
                    if let Some(k) = ed.pr.ocr_langs.iter().position(|c| c == code) {
                        if ed.pr.ocr_langs.len() > 1 {
                            ed.pr.ocr_langs.remove(k);
                        }
                    } else {
                        ed.pr.ocr_langs.push(code);
                    }
                }
            }
            EdAct::OcrPages(v) => ed.pr.ocr_pages = v,
            EdAct::OcrOut(b) => ed.pr.ocr_edit = b,
            EdAct::OcrFast(b) => ed.pr.ocr_fast = b,
            EdAct::OcrGo => {
                if ed.pr.ocr_busy.is_some() {
                    return;
                }
                let pages: Vec<usize> = match ed.pr.ocr_pages {
                    1 => (0..n).collect(),
                    2 => vec![ed.lay.borrow().cur],
                    _ => match &ed.pr.scans {
                        Some((_, s)) => s.iter().map(|x| x.0).collect(),
                        None => (0..n).collect(),
                    },
                };
                if pages.is_empty() {
                    self.ed_say("Non ci sono scansioni: il testo delle pagine si cerca e si copia già. Per leggere lo stesso, scegli «Tutte».", false);
                    return;
                }
                let id = ed.id();
                ed.pr.ocr_id = id;
                ed.pr.ocr_busy = Some((0, pages.len()));
                let langs: Vec<String> = ed.pr.ocr_langs.iter().map(|s| s.to_string()).collect();
                let (snap, fast) = (ed.snap(), ed.pr.ocr_fast);
                self.app.edw.other(Job::Ocr { snap, id, pages, langs, fast });
            }
            EdAct::UnsureOk(i) => {
                ed.fix_unsure(i);
                if self.ui.edit == Some(super::core::Field::Ed(super::pdfedact::EdField::Unsure(i))) {
                    self.ui.edit = None;
                }
            }
            EdAct::UnsureAll => {
                let live: Vec<usize> = ed.unsure_live().filter(|(_, u)| !u.ok).map(|(i, _)| i).collect();
                for i in live {
                    ed.fix_unsure(i);
                }
                self.ui.edit = None;
            }
            EdAct::UnsureGo(i) => {
                if let Some(u) = ed.pr.unsure.get(i) {
                    let v = ed.rect_to_view(u.page, u.rect);
                    ed.goto(u.page, v.y);
                }
            }
            EdAct::DeskewGo => {
                let pages: Vec<usize> = match &ed.pr.scans {
                    Some((_, s)) => s.iter().filter(|x| x.1.abs() >= 0.15 || ed.pr.borders || ed.pr.spots).map(|x| x.0).collect(),
                    None => Vec::new(),
                };
                if pages.is_empty() {
                    self.ed_say("Nessuna scansione da raddrizzare.", false);
                    return;
                }
                let id = ed.id();
                ed.pr.deskew_id = id;
                ed.pr.deskewing = true;
                let (snap, borders, spots) = (ed.snap(), ed.pr.borders, ed.pr.spots);
                self.app.edw.other(Job::Deskew { snap, id, pages, borders, spots });
            }
            EdAct::Borders => ed.pr.borders = !ed.pr.borders,
            EdAct::Spots => ed.pr.spots = !ed.pr.spots,
            // ------------------------------------------------------------------ Testo
            EdAct::FontRow(i) => {
                ed.pr.font_from = ed.pr.fonts.as_ref().and_then(|f| f.1.get(i)).map(|r| r.name.clone());
            }
            EdAct::FontSub(to) => {
                let Some(from) = ed.pr.font_from.clone().or_else(|| ed.pr.fonts.as_ref().and_then(|f| f.1.first()).map(|r| r.name.clone())) else { return };
                let Some(to) = to else { return };
                let id = ed.id();
                ed.pr.swap_id = id;
                ed.pr.swapping = true;
                let snap = ed.snap();
                self.app.edw.other(Job::FontSwap { snap, id, from, to: FONTS.get(to).map(|s| s.to_string()) });
            }
            EdAct::TselCopy => {
                if let Some((_, _, text)) = ed.tsel_words() {
                    plat.copy_text(&text);
                    self.ed_say("Testo copiato.", false);
                }
            }
            EdAct::TselMark(kind) => {
                if let Some((page, rects, _)) = ed.tsel_words() {
                    let color = match kind {
                        crate::pdfmod::MarkKind::Highlight => super::pdfeditor::MARK_COLORS[0],
                        _ => super::pdfeditor::INK_COLORS[2],
                    };
                    ed.push(Edit::Mark { page, kind, rects: merge_lines(&rects), color, note: String::new() });
                    ed.pr.tsel = None;
                }
            }
            EdAct::TselRedact => {
                if let Some((page, rects, _)) = ed.tsel_words() {
                    let mut v = ed.edits.clone();
                    for r in merge_lines(&rects) {
                        v.push(Edit::Redact { page, rect: r.inflate(1.0), applied: false });
                    }
                    ed.commit(v);
                    ed.pr.tsel = None;
                    self.ed_say("Segnate da oscurare: applica dalla scheda «Oscura».", false);
                }
            }
            EdAct::TselEdit => {
                if let Some((page, rects, _)) = ed.tsel_words() {
                    let (cx, cy) = rects.first().map(|r| r.center()).unwrap_or((0.0, 0.0));
                    ed.pr.tsel = None;
                    ed.tool = Tool::EditText;
                    self.ed_down(page, (cx, cy));
                }
            }
            EdAct::TselClear => ed.pr.tsel = None,
            _ => {}
        }
    }

    /// Un PDF da aggiungere: i byte, le misure delle pagine e il nome.
    fn ed_pdf_pages(&mut self, path: &std::path::Path) -> Result<(Arc<Vec<u8>>, Vec<PageSize>, String), String> {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = crate::input_file::read(path).map_err(|e| format!("{name}: non riesco a leggerlo ({e})"))?;
        let sizes = pages::sizes_of(&bytes).map_err(|e| format!("{name}: {e}"))?;
        Ok((Arc::new(bytes), sizes, name))
    }

    /// «Inserisci»: pagine vuote, da altri PDF o da immagini, prima o dopo la pagina scelta (o in fondo).
    fn ed_insert(&mut self, plat: &mut dyn Platform) {
        let Some(ed) = self.app.ed.as_mut() else { return };
        let n = ed.page_count();
        let near = if ed.pr.psel.is_empty() { None } else { Some((ed.pr.psel[0], *ed.pr.psel.last().unwrap_or(&0))) };
        let at = match (ed.pr.ins_where, near) {
            (0, Some((first, _))) => first,
            (1, Some((_, last))) => last + 1,
            (0, None) => 0,
            _ => n,
        };
        let like = near.map(|(f, _)| f).unwrap_or(n.saturating_sub(1));
        let (w, h) = if n > 0 { ed.size_of(like) } else { (595.0, 842.0) };
        match ed.pr.ins_what {
            1 => {
                let files: Vec<_> = plat.pick_files().into_iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))).collect();
                let mut at = at;
                for path in files {
                    match self.ed_pdf_pages(&path) {
                        Ok((bytes, sizes, name)) => {
                            let Some(ed) = self.app.ed.as_mut() else { return };
                            let add: Vec<PageRef> = (0..sizes.len()).map(|p| PageRef::new(Src::File(0, p))).collect();
                            let k = add.len();
                            ed.insert_pages(at, add, Some((bytes, sizes, name)));
                            at += k;
                        }
                        Err(e) => self.ed_say(e, true),
                    }
                }
            }
            2 => {
                let files = plat.pick_files();
                let mut at = at;
                for path in files {
                    let Ok(bytes) = std::fs::read(&path) else { continue };
                    let Some((data, iw, ih)) = image_ready(&path, bytes) else {
                        self.ed_say(format!("{}: non è un'immagine che so aprire.", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()), true);
                        continue;
                    };
                    let Some(ed) = self.app.ed.as_mut() else { return };
                    // Una pagina della misura delle altre, girata come l'immagine, con l'immagine dentro (margine 18 pt).
                    let (pw, ph) = if (iw > ih) == (w > h) { (w, h) } else { (h, w) };
                    let fit = ((pw - 36.0) / iw as f32).min((ph - 36.0) / ih as f32);
                    let (dw, dh) = (iw as f32 * fit, ih as f32 * fit);
                    let rect = Rect::new((pw - dw) / 2.0, (ph - dh) / 2.0, dw, dh);
                    ed.insert_pages(at, vec![PageRef::new(Src::Blank(pw, ph))], None);
                    ed.push(Edit::Image { page: at, rect, data: Arc::new(data) });
                    at += 1;
                }
            }
            3 => {
                if ed.pr.scanning {
                    return;
                }
                ed.pr.scanning = true;
                ed.pr.scan_id += 1;
                ed.pr.scan_at = at;
                let opts = crate::scanner::Options { dpi: ed.pr.scan_dpi, color: ed.pr.scan_color, feeder: ed.pr.scan_feeder };
                let id = ed.pr.scan_id;
                self.app.edw.scan(id, opts);
            }
            _ => ed.insert_pages(at, vec![PageRef::new(Src::Blank(w, h))], None),
        }
    }
}

/// Le parole scelte unite riga per riga (un rettangolo per riga, come fa l'evidenziatore).
fn merge_lines(rects: &[Rect]) -> Vec<Rect> {
    let mut out: Vec<Rect> = Vec::new();
    for r in rects {
        match out.last_mut() {
            Some(l) if (l.y - r.y).abs() < r.h * 0.5 && r.x >= l.x - 1.0 => *l = l.union(r),
            _ => out.push(*r),
        }
    }
    out
}
