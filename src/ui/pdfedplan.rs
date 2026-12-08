//! Lo stato e le regole delle schede nuove dell'editor dei PDF: le pagine (ordine, giro, ritaglio, pagine prese da
//! altri PDF), l'OCR con le parole incerte, le scansioni da raddrizzare, la selezione del testo col trascinamento e
//! i caratteri del file. Il piano delle pagine sta nella lista delle modifiche (`Edit::Pages`, uno solo), così
//! annulla e ripeti valgono anche per lui; quando cambia, le altre modifiche seguono le loro pagine.

use std::sync::Arc;

use super::pdfeditor::PdfEd;
use super::pdfedwork::{FontRow, OcrWord, SplitBy};
use crate::pdfmod::pages::{self, PageRef, Src};
use crate::pdfmod::{Edit, PageSize, Rect};

/// Una parola dell'OCR da controllare: dove sta, com'è stata letta, la correzione proposta e se va bene.
#[derive(Clone, Debug, PartialEq)]
pub struct Unsure {
    pub page: usize,
    pub rect: Rect,
    pub read: String,
    pub fix: String,
    pub ok: bool,
}

/// Il testo scelto col trascinamento: pagina, da dove a dove (punti della pagina dritta).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSel {
    pub page: usize,
    pub from: (f32, f32),
    pub to: (f32, f32),
}

/// Il trascinamento di una pagina nell'organizzatore.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrgDrag {
    pub from: usize,
    pub start: (f32, f32),
    pub at: (f32, f32),
    pub moved: bool,
}

/// Le lingue dell'OCR che si possono scegliere: codice di Tesseract e nome.
pub const OCR_LANGS: [(&str, &str); 5] = [("ita", "Italiano"), ("eng", "Inglese"), ("deu", "Tedesco"), ("fra", "Francese"), ("spa", "Spagnolo")];

/// Lo stato delle schede Pagine e OCR e degli strumenti nuovi del testo.
pub struct Premium {
    /// Le misure delle pagine del file com'era (dritte), e quelle dei PDF aggiunti (nell'ordine della lista dei file).
    pub orig_sizes: Vec<PageSize>,
    pub file_sizes: Vec<Vec<PageSize>>,
    pub file_names: Vec<String>,
    /// Il piano visto l'ultima volta (per accorgersi che è cambiato, anche con annulla).
    pub seen_plan: Option<Vec<PageRef>>,
    pub need_reopen: bool,
    /// Le pagine scelte nell'organizzatore (da 0, come escono) e l'ultima cliccata.
    pub psel: Vec<usize>,
    pub anchor: Option<usize>,
    pub thumb_w: f32,
    pub org: Option<OrgDrag>,
    /// «Inserisci»: cosa (0 vuota, 1 da un PDF, 2 da un'immagine) e dove (0 prima, 1 dopo, 2 in fondo).
    pub ins_what: u8,
    pub ins_where: u8,
    /// Lo scanner: dpi, colore, caricatore; `scanning` mentre la finestra dello scanner è aperta; `scan_at` dove vanno le pagine.
    pub scan_dpi: u32,
    pub scan_color: bool,
    pub scan_feeder: bool,
    pub scanning: bool,
    pub scan_id: u64,
    pub scan_at: usize,
    pub scan_size: (f32, f32),
    /// «Estrai»: le pagine scritte, un file per pagina, toglierle poi da qui.
    pub ext_text: String,
    pub ext_each: bool,
    pub ext_drop: bool,
    pub split: SplitBy,
    pub split_n: usize,
    pub split_mb: u32,
    /// Il ritaglio in mm (sopra, sotto, sinistra, destra) e su quali pagine (0 tutte, 1 questa, 2 le scelte).
    pub crop: [f32; 4],
    pub crop_on: u8,
    pub export_id: u64,
    pub exporting: bool,
    pub margins_id: u64,
    /// L'OCR: lingue, quali pagine (0 le scansioni, 1 tutte, 2 questa), testo modificabile, veloce.
    pub ocr_langs: Vec<&'static str>,
    pub ocr_pages: u8,
    pub ocr_edit: bool,
    pub ocr_fast: bool,
    pub ocr_id: u64,
    pub ocr_busy: Option<(usize, usize)>,
    pub ocr_done: Option<usize>,
    pub unsure: Vec<Unsure>,
    /// Le parole incerte dell'OCR tolto con annulla: tornano se l'OCR torna (ripeti, o annulla di «Annulla tutto»).
    pub unsure_off: Vec<Unsure>,
    /// Le scansioni trovate (e quanto sono storte) per la versione `.0`.
    pub scans: Option<(u64, Vec<(usize, f32)>)>,
    pub scans_asked: u64,
    pub borders: bool,
    pub spots: bool,
    pub deskew_id: u64,
    pub deskewing: bool,
    /// I caratteri del file per la versione `.0`, quello scelto da sostituire, la sostituzione in corso.
    pub fonts: Option<(u64, Vec<FontRow>)>,
    pub fonts_asked: u64,
    pub font_from: Option<String>,
    pub swap_id: u64,
    pub swapping: bool,
    /// Il testo scelto col trascinamento.
    pub tsel: Option<TextSel>,
    /// L'ultimo clic sul testo (per il doppio e il triplo clic): quando, pagina, dove, quanti di fila.
    pub clicks: Option<(std::time::Instant, usize, (f32, f32), u8)>,
}

impl Default for Premium {
    fn default() -> Self {
        Premium {
            orig_sizes: Vec::new(),
            file_sizes: Vec::new(),
            file_names: Vec::new(),
            seen_plan: None,
            need_reopen: false,
            psel: Vec::new(),
            anchor: None,
            thumb_w: 150.0,
            org: None,
            ins_what: 0,
            ins_where: 1,
            ext_text: String::new(),
            ext_each: false,
            ext_drop: false,
            split: SplitBy::Every(1),
            split_n: 1,
            split_mb: 2,
            crop: [0.0; 4],
            crop_on: 0,
            export_id: 0,
            scan_dpi: 300,
            scan_color: true,
            scan_feeder: false,
            scanning: false,
            scan_id: 0,
            scan_at: 0,
            scan_size: (595.0, 842.0),
            exporting: false,
            margins_id: 0,
            ocr_langs: vec!["ita", "eng"],
            ocr_pages: 0,
            ocr_edit: false,
            ocr_fast: false,
            ocr_id: 0,
            ocr_busy: None,
            ocr_done: None,
            unsure: Vec::new(),
            unsure_off: Vec::new(),
            scans: None,
            scans_asked: u64::MAX,
            borders: true,
            spots: true,
            deskew_id: 0,
            deskewing: false,
            fonts: None,
            fonts_asked: u64::MAX,
            font_from: None,
            swap_id: 0,
            swapping: false,
            tsel: None,
            clicks: None,
        }
    }
}

/// Millimetri in punti.
pub fn mm(v: f32) -> f32 {
    v * 72.0 / 25.4
}

impl PdfEd {
    /// Il piano delle pagine com'è adesso (`None` = le pagine del file, nell'ordine).
    pub fn plan(&self) -> Option<&[PageRef]> {
        crate::pdfmod::apply::plan_of(&self.edits).map(|(_, p)| p)
    }

    pub fn plan_files(&self) -> Arc<Vec<Arc<Vec<u8>>>> {
        self.edits
            .iter()
            .find_map(|e| if let Edit::Pages { files, .. } = e { Some(files.clone()) } else { None })
            .unwrap_or_default()
    }

    /// Il piano, anche quando non c'è (una voce per pagina del file).
    pub fn plan_now(&self) -> Vec<PageRef> {
        self.plan().map(|p| p.to_vec()).unwrap_or_else(|| pages::identity(self.pr.orig_sizes.len().max(self.page_count())))
    }

    /// Come esce la pagina `page` (giro e ritaglio): la voce del piano o quella che non cambia niente.
    pub fn view_ref(&self, page: usize) -> PageRef {
        self.plan().and_then(|p| p.get(page)).cloned().unwrap_or_else(|| PageRef::new(Src::Orig(page)))
    }

    /// Vero se la pagina si vede girata o ritagliata (i punti dello schermo non sono quelli delle modifiche).
    pub fn turned(&self, page: usize) -> bool {
        self.plan().and_then(|p| p.get(page)).is_some_and(|r| r.rot.rem_euclid(4) != 0 || r.crop.is_some())
    }

    /// La pagina dritta e intera (dove stanno le modifiche).
    pub fn base_size(&self, page: usize) -> PageSize {
        self.opened.as_ref().and_then(|o| o.sizes.get(page)).copied().unwrap_or(PageSize { w: 595.0, h: 842.0 })
    }

    /// Da un punto della pagina come si vede a uno della pagina dritta e intera.
    pub fn to_base(&self, page: usize, p: (f32, f32)) -> (f32, f32) {
        if !self.turned(page) {
            return p;
        }
        let r = self.view_ref(page);
        let plain = PageRef { rot: 0, crop: None, ..r.clone() };
        pages::mover(&r, &plain, self.base_size(page))(p)
    }

    /// Il contrario di `to_base`.
    pub fn to_view(&self, page: usize, p: (f32, f32)) -> (f32, f32) {
        if !self.turned(page) {
            return p;
        }
        let r = self.view_ref(page);
        let plain = PageRef { rot: 0, crop: None, ..r.clone() };
        pages::mover(&plain, &r, self.base_size(page))(p)
    }

    pub fn rect_to_view(&self, page: usize, r: Rect) -> Rect {
        if !self.turned(page) {
            return r;
        }
        Rect::between(self.to_view(page, (r.x, r.y)), self.to_view(page, (r.right(), r.bottom())))
    }

    /// Le misure delle pagine che escono da un piano.
    fn sizes_for(&self, plan: &[PageRef]) -> Vec<PageSize> {
        plan.iter()
            .map(|r| match r.src {
                Src::Orig(i) => self.pr.orig_sizes.get(i).copied().unwrap_or(PageSize { w: 595.0, h: 842.0 }),
                Src::File(f, p) => self.pr.file_sizes.get(f).and_then(|v| v.get(p)).copied().unwrap_or(PageSize { w: 595.0, h: 842.0 }),
                Src::Blank(w, h) => PageSize { w, h },
            })
            .collect()
    }

    /// Dopo ogni versione: se il piano è cambiato (anche con annulla), le misure e i disegni si rifanno e il file
    /// si rilegge (commenti e campi delle pagine come escono).
    pub fn sync_plan(&mut self) {
        if self.opened.is_none() {
            return;
        }
        if self.pr.orig_sizes.is_empty() {
            self.pr.orig_sizes = self.opened.as_ref().map(|o| o.sizes.clone()).unwrap_or_default();
        }
        let now = self.plan().map(|p| p.to_vec());
        if now == self.pr.seen_plan {
            return;
        }
        let sizes = match &now {
            Some(p) => self.sizes_for(p),
            None => self.pr.orig_sizes.clone(),
        };
        // I disegni delle pagine che non sono più le stesse: si rifanno.
        let old = self.pr.seen_plan.clone().unwrap_or_else(|| pages::identity(self.pr.orig_sizes.len()));
        let new = now.clone().unwrap_or_else(|| pages::identity(self.pr.orig_sizes.len()));
        let same: Vec<bool> = (0..new.len()).map(|i| old.get(i) == new.get(i)).collect();
        let keep = |i: &usize| same.get(*i).copied().unwrap_or(false);
        self.pages.retain(|i, _| keep(i));
        self.thumbs.retain(|i, _| keep(i));
        self.texts.retain(|i, _| keep(i));
        self.asked.clear();
        self.asked_thumb.clear();
        self.asked_text.clear();
        if let Some(o) = self.opened.as_mut() {
            o.sizes = sizes;
        }
        let n = self.page_count();
        self.pr.psel.retain(|p| *p < n);
        self.pr.seen_plan = now;
        self.pr.need_reopen = true;
    }

    /// Un piano nuovo. `origin[j]` = da quale pagina di adesso viene la pagina `j` (le copie ne prendono le
    /// modifiche, le pagine tolte le perdono). `files` = la lista dei PDF aggiunti (anche più lunga di prima).
    pub fn set_plan(&mut self, plan: Vec<PageRef>, origin: &[Option<usize>], files: Arc<Vec<Arc<Vec<u8>>>>) {
        let mut out: Vec<Edit> = Vec::new();
        let plain = files.is_empty() && plan == pages::identity(self.pr.orig_sizes.len());
        if !plain {
            out.push(Edit::Pages { files, pages: plan });
        }
        for e in &self.edits {
            match e {
                Edit::Pages { .. } => {}
                _ => match e.page() {
                    None => out.push(e.clone()),
                    Some(p) => {
                        for (j, o) in origin.iter().enumerate() {
                            if *o == Some(p) {
                                let mut c = e.clone();
                                set_page(&mut c, j);
                                out.push(c);
                            }
                        }
                    }
                },
            }
        }
        // Le parole incerte seguono le loro pagine (le copie no: si controllano sull'originale).
        let follow = |list: &[Unsure]| -> Vec<Unsure> {
            list.iter().filter_map(|u| origin.iter().position(|o| *o == Some(u.page)).map(|j| Unsure { page: j, ..u.clone() })).collect()
        };
        self.pr.unsure = follow(&self.pr.unsure);
        self.pr.unsure_off = follow(&self.pr.unsure_off);
        self.selected_image = None;
        self.commit(out);
        self.sync_plan();
    }

    /// Gira le pagine `which` di `q` quarti di giro (in senso orario).
    pub fn rotate_pages(&mut self, which: &[usize], q: i32) {
        let mut plan = self.plan_now();
        for &p in which {
            if let Some(r) = plan.get_mut(p) {
                let base = self.base_size(p);
                // Il ritaglio gira con la pagina.
                if let Some(c) = r.crop {
                    let s = pages::size_of(base, &PageRef { crop: None, ..r.clone() });
                    r.crop = Some(pages::turn_rect(c, s.w, s.h, q));
                }
                r.rot = (r.rot + q).rem_euclid(4);
            }
        }
        let origin: Vec<Option<usize>> = (0..plan.len()).map(Some).collect();
        let files = self.plan_files();
        self.set_plan(plan, &origin, files);
    }

    /// Toglie le pagine `which` (ne resta almeno una).
    pub fn delete_pages(&mut self, which: &[usize]) -> bool {
        let plan = self.plan_now();
        if which.len() >= plan.len() {
            return false;
        }
        let mut new = Vec::new();
        let mut origin = Vec::new();
        for (i, r) in plan.into_iter().enumerate() {
            if !which.contains(&i) {
                new.push(r);
                origin.push(Some(i));
            }
        }
        let files = self.plan_files();
        self.pr.psel.clear();
        self.set_plan(new, &origin, files);
        true
    }

    /// Duplica le pagine `which`: ogni copia subito dopo la sua pagina.
    pub fn duplicate_pages(&mut self, which: &[usize]) {
        let plan = self.plan_now();
        let mut new = Vec::new();
        let mut origin = Vec::new();
        for (i, r) in plan.into_iter().enumerate() {
            new.push(r.clone());
            origin.push(Some(i));
            if which.contains(&i) {
                new.push(r);
                origin.push(Some(i));
            }
        }
        let files = self.plan_files();
        self.set_plan(new, &origin, files);
    }

    /// Sposta le pagine `which` prima della pagina `to` (`to` = quante sono: in fondo).
    pub fn move_pages(&mut self, which: &[usize], to: usize) {
        let plan = self.plan_now();
        let mut moving: Vec<usize> = which.to_vec();
        moving.sort_unstable();
        let rest: Vec<usize> = (0..plan.len()).filter(|i| !moving.contains(i)).collect();
        let at = rest.iter().position(|i| *i >= to).unwrap_or(rest.len());
        let mut order: Vec<usize> = rest[..at].to_vec();
        order.extend(&moving);
        order.extend(&rest[at..]);
        if order.iter().copied().eq(0..plan.len()) {
            return;
        }
        let new: Vec<PageRef> = order.iter().map(|i| plan[*i].clone()).collect();
        let origin: Vec<Option<usize>> = order.iter().map(|i| Some(*i)).collect();
        self.pr.psel = (at..at + moving.len()).collect();
        let files = self.plan_files();
        self.set_plan(new, &origin, files);
    }

    /// Inserisce pagine nuove (vuote o da un altro PDF) alla posizione `at`.
    /// Una pagina scansionata: grande quanto il foglio vero (pixel e dpi), con la scansione che la riempie.
    pub fn insert_scan(&mut self, at: usize, jpeg: Arc<Vec<u8>>, w: u32, h: u32, dpi: u32) {
        let k = 72.0 / dpi.max(50) as f32;
        let (pw, ph) = ((w as f32 * k).clamp(36.0, 14400.0), (h as f32 * k).clamp(36.0, 14400.0));
        self.insert_pages(at, vec![PageRef::new(Src::Blank(pw, ph))], None);
        self.push(Edit::Image { page: at, rect: Rect::new(0.0, 0.0, pw, ph), data: jpeg });
    }

    pub fn insert_pages(&mut self, at: usize, add: Vec<PageRef>, file: Option<(Arc<Vec<u8>>, Vec<PageSize>, String)>) {
        let plan = self.plan_now();
        let mut files: Vec<Arc<Vec<u8>>> = self.plan_files().to_vec();
        let mut add = add;
        if let Some((bytes, sizes, name)) = file {
            let f = files.len();
            files.push(bytes);
            while self.pr.file_sizes.len() < f {
                self.pr.file_sizes.push(Vec::new());
                self.pr.file_names.push(String::new());
            }
            self.pr.file_sizes.truncate(f);
            self.pr.file_names.truncate(f);
            self.pr.file_sizes.push(sizes);
            self.pr.file_names.push(name);
            for r in add.iter_mut() {
                if let Src::File(_, p) = r.src {
                    r.src = Src::File(f, p);
                }
            }
        }
        let at = at.min(plan.len());
        let mut new: Vec<PageRef> = plan[..at].to_vec();
        let mut origin: Vec<Option<usize>> = (0..at).map(Some).collect();
        let k = add.len();
        new.extend(add);
        origin.extend(std::iter::repeat_n(None, k));
        new.extend(plan[at..].iter().cloned());
        origin.extend((at..plan.len()).map(Some));
        self.pr.psel = (at..at + k).collect();
        self.set_plan(new, &origin, Arc::new(files));
    }

    /// Mette (o toglie, con tutti i margini a zero) il ritaglio sulle pagine `which`: i margini in punti della
    /// pagina come si vede, misurati dalla pagina intera.
    pub fn crop_pages(&mut self, which: &[usize], margins: [f32; 4]) {
        let mut plan = self.plan_now();
        for &p in which {
            let Some(r) = plan.get_mut(p) else { continue };
            let full = pages::size_of(self.base_size(p), &PageRef { crop: None, ..r.clone() });
            let [t, b, l, rr] = margins;
            r.crop = if t + b + l + rr <= 0.01 {
                None
            } else {
                let w = (full.w - l - rr).max(36.0);
                let h = (full.h - t - b).max(36.0);
                Some(Rect::new(l.min(full.w - 36.0).max(0.0), t.min(full.h - 36.0).max(0.0), w, h))
            };
        }
        let origin: Vec<Option<usize>> = (0..plan.len()).map(Some).collect();
        let files = self.plan_files();
        self.set_plan(plan, &origin, files);
    }

    /// Il ritaglio dato dai riquadri del contenuto (in punti della pagina dritta).
    pub fn crop_to_boxes(&mut self, boxes: &[(usize, Rect)]) {
        let mut plan = self.plan_now();
        for (p, b) in boxes {
            let Some(r) = plan.get_mut(*p) else { continue };
            let base = self.base_size(*p);
            let turned = pages::turn_rect(*b, base.w, base.h, r.rot);
            r.crop = Some(turned);
        }
        let origin: Vec<Option<usize>> = (0..plan.len()).map(Some).collect();
        let files = self.plan_files();
        self.set_plan(plan, &origin, files);
    }

    /// Le pagine su cui lavora «Ritaglia»: tutte, quella che si vede o quelle scelte.
    pub fn crop_targets(&self) -> Vec<usize> {
        match self.pr.crop_on {
            1 => vec![self.lay.borrow().cur],
            2 if !self.pr.psel.is_empty() => self.pr.psel.clone(),
            _ => (0..self.page_count()).collect(),
        }
    }

    /// Le parole incerte ancora da controllare.
    /// Dopo ogni versione (anche annulla e ripeti): restano nell'elenco solo le parole incerte che l'OCR ha ancora
    /// nel file, col testo che hanno adesso; le altre si mettono da parte e tornano se torna l'OCR.
    pub(super) fn sync_unsure(&mut self) {
        if self.pr.unsure.is_empty() && self.pr.unsure_off.is_empty() {
            return;
        }
        let now = |u: &Unsure| -> Option<String> {
            self.edits.iter().find_map(|e| match e {
                Edit::OcrText { page, words, .. } if *page == u.page => words.iter().find(|w| w.0 == u.rect).map(|w| w.1.clone()),
                _ => None,
            })
        };
        let mut all = std::mem::take(&mut self.pr.unsure);
        all.append(&mut self.pr.unsure_off);
        let (mut on, mut off): (Vec<Unsure>, Vec<Unsure>) = (Vec::new(), Vec::new());
        for mut u in all {
            // La stessa parola due volte (l'OCR rifatto sulla pagina): vale la prima, cioè la più nuova.
            if on.iter().chain(off.iter()).any(|o: &Unsure| o.page == u.page && o.rect == u.rect) {
                continue;
            }
            match now(&u) {
                Some(text) => {
                    if text != u.read {
                        // La correzione è stata annullata (o ripetuta): la parola torna com'è nel file.
                        u.ok = u.ok && text == u.fix.trim();
                        u.fix = text.clone();
                        u.read = text;
                    }
                    on.push(u);
                }
                None => off.push(u),
            }
        }
        self.pr.unsure = on;
        self.pr.unsure_off = off;
    }

    pub fn unsure_left(&self) -> usize {
        self.pr.unsure.iter().filter(|u| !u.ok).count()
    }

    /// Mette nel file il testo dell'OCR di alcune pagine (una modifica per pagina; quella di prima si sostituisce).
    pub fn put_ocr(&mut self, pages: Vec<(usize, Vec<OcrWord>)>) -> usize {
        let visible = self.pr.ocr_edit;
        let mut v: Vec<Edit> = self.edits.clone();
        let mut unsure: Vec<Unsure> = self.pr.unsure.iter().filter(|u| !pages.iter().any(|(p, _)| *p == u.page)).cloned().collect();
        let mut n = 0;
        for (page, words) in pages {
            v.retain(|e| !matches!(e, Edit::OcrText { page: p, .. } if *p == page));
            if words.is_empty() {
                continue;
            }
            n += words.len();
            for w in words.iter().filter(|w| w.sure < super::pdfedocr::UNSURE) {
                unsure.push(Unsure { page, rect: w.rect, read: w.text.clone(), fix: w.text.clone(), ok: false });
            }
            let list: Vec<(Rect, String)> = words.into_iter().map(|w| (w.rect, w.text)).collect();
            v.push(Edit::OcrText { page, words: Arc::new(list), visible });
        }
        self.pr.unsure = unsure;
        self.commit(v);
        n
    }

    /// Corregge una parola dell'OCR nella pagina (e la segna controllata).
    pub fn fix_unsure(&mut self, i: usize) {
        let Some(u) = self.pr.unsure.get(i).cloned() else { return };
        if u.fix != u.read && !u.fix.trim().is_empty() {
            let mut v = self.edits.clone();
            for e in v.iter_mut() {
                if let Edit::OcrText { page, words, .. } = e {
                    if *page == u.page {
                        let mut list = words.to_vec();
                        for w in list.iter_mut() {
                            if w.0 == u.rect && w.1 == u.read {
                                w.1 = u.fix.trim().to_string();
                            }
                        }
                        *words = Arc::new(list);
                    }
                }
            }
            self.commit(v);
            if let Some(x) = self.pr.unsure.get_mut(i) {
                x.read = x.fix.trim().to_string();
            }
        }
        if let Some(x) = self.pr.unsure.get_mut(i) {
            x.ok = true;
        }
    }

    /// Le parole incerte che contano ancora (la loro pagina ha ancora il testo dell'OCR).
    pub fn unsure_live(&self) -> impl Iterator<Item = (usize, &Unsure)> {
        self.pr.unsure.iter().enumerate().filter(|(_, u)| self.edits.iter().any(|e| matches!(e, Edit::OcrText { page, .. } if *page == u.page)))
    }

    /// Il testo scelto col trascinamento: i riquadri delle parole e il testo.
    pub fn tsel_words(&self) -> Option<(usize, Vec<Rect>, String)> {
        let s = self.pr.tsel?;
        let tp = self.text_of(s.page)?;
        let a = self.word_near(s.page, s.from.0, s.from.1)?;
        let b = self.word_near(s.page, s.to.0, s.to.1)?;
        let (a, b) = (a.min(b), a.max(b));
        let words = tp.words.get(a..=b)?;
        let mut text = String::new();
        let mut last_y = None;
        for w in words {
            if let Some(y) = last_y {
                text.push(if (w.rect.y - y as f32).abs() > w.rect.h * 0.6 { '\n' } else { ' ' });
            }
            text.push_str(&w.text);
            last_y = Some(w.rect.y);
        }
        Some((s.page, words.iter().map(|w| w.rect).collect(), text))
    }
}

/// Cambia la pagina di una modifica.
fn set_page(e: &mut Edit, to: usize) {
    match e {
        Edit::Mark { page, .. }
        | Edit::Note { page, .. }
        | Edit::Pen { page, .. }
        | Edit::Stamp { page, .. }
        | Edit::Shape { page, .. }
        | Edit::Image { page, .. }
        | Edit::ExistingImage { page, .. }
        | Edit::AddText { page, .. }
        | Edit::EditText { page, .. }
        | Edit::NewField { page, .. }
        | Edit::Redact { page, .. }
        | Edit::DeleteAnnot { page, .. }
        | Edit::OcrText { page, .. }
        | Edit::PageImage { page, .. } => *page = to,
        Edit::FieldValue { .. } | Edit::Pages { .. } => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdfmod::Opened;

    fn ed(n: usize) -> PdfEd {
        let mut ed = PdfEd::new(std::path::Path::new("/tmp/x.pdf"));
        let sizes = vec![PageSize { w: 600.0, h: 800.0 }; n];
        ed.opened = Some(Opened { sizes, comments: Vec::new(), hidden: Default::default(), fields: Vec::new() });
        ed.sync_plan();
        ed
    }

    #[test]
    fn edits_follow_their_pages() {
        let mut e = ed(3);
        e.push(Edit::Note { page: 2, x: 10.0, y: 10.0, text: "x".into(), color: [0, 0, 0] });
        e.move_pages(&[2], 0);
        assert!(matches!(e.edits.iter().find(|x| matches!(x, Edit::Note { .. })), Some(Edit::Note { page: 0, .. })));
        e.duplicate_pages(&[0]);
        assert_eq!(e.edits.iter().filter(|x| matches!(x, Edit::Note { .. })).count(), 2);
        assert_eq!(e.page_count(), 4);
        e.delete_pages(&[0, 1]);
        assert_eq!(e.edits.iter().filter(|x| matches!(x, Edit::Note { .. })).count(), 0);
        assert_eq!(e.page_count(), 2);
        e.undo();
        e.sync_plan();
        assert_eq!(e.page_count(), 4);
    }

    #[test]
    fn turned_points_go_back_and_forth() {
        let mut e = ed(1);
        e.rotate_pages(&[0], 1);
        assert_eq!(e.size_of(0), (800.0, 600.0));
        let p = (100.0, 50.0);
        let v = e.to_view(0, p);
        let b = e.to_base(0, v);
        assert!((b.0 - p.0).abs() < 0.01 && (b.1 - p.1).abs() < 0.01);
        // Tre giri in più: si torna dritti e il piano sparisce.
        e.rotate_pages(&[0], 3);
        assert!(e.plan().is_none());
    }

    #[test]
    fn undoing_back_to_the_start_leaves_nothing_unsaved() {
        let mut e = ed(1);
        assert_eq!(e.unsaved(), 0);
        e.push(Edit::Note { page: 0, x: 10.0, y: 10.0, text: "x".into(), color: [0, 0, 0] });
        assert!(e.unsaved() > 0);
        e.undo();
        assert_eq!(e.unsaved(), 0);
        e.redo();
        assert!(e.unsaved() > 0);
    }

    #[test]
    fn uncertain_words_follow_undo_and_redo() {
        use super::super::pdfedwork::OcrWord;
        let mut e = ed(2);
        let w = |x: f32, t: &str, sure: f32| OcrWord { rect: Rect::new(x, 10.0, 40.0, 12.0), text: t.into(), sure };
        e.put_ocr(vec![(0, vec![w(10.0, "Comune", 95.0), w(60.0, "Bondcno", 40.0)])]);
        assert_eq!(e.unsure_left(), 1);
        // Correggere la parola è una modifica: annulla la rimette com'era e la riporta fra quelle da controllare.
        e.pr.unsure[0].fix = "Bondeno".into();
        e.fix_unsure(0);
        assert_eq!(e.unsure_left(), 0);
        e.undo();
        assert_eq!(e.unsure_left(), 1);
        assert_eq!(e.pr.unsure[0].read, "Bondcno");
        // Annullato l'OCR, le parole incerte spariscono (e il numero sulla scheda); ripeti le riporta.
        e.undo();
        assert!(e.edits.is_empty());
        assert_eq!(e.unsure_left(), 0);
        e.redo();
        assert_eq!(e.unsure_left(), 1);
        // «Annulla tutto» e poi Ctrl+Z: tornano anche loro.
        e.undo_all();
        assert_eq!(e.unsure_left(), 0);
        assert_eq!(e.unsaved(), 0);
        e.undo();
        assert_eq!(e.unsure_left(), 1);
        // L'OCR rifatto sulla stessa pagina non le raddoppia.
        e.undo();
        e.put_ocr(vec![(0, vec![w(60.0, "Bondcno", 40.0)])]);
        assert_eq!(e.pr.unsure.len() + e.pr.unsure_off.len(), 1);
    }

    #[test]
    fn undo_all_brings_back_the_pages_as_they_were() {
        let mut e = ed(3);
        e.rotate_pages(&[1], 1);
        e.delete_pages(&[0]);
        e.sync_plan();
        assert_eq!(e.page_count(), 2);
        assert_eq!(e.undo_all(), 1);
        e.sync_plan();
        assert_eq!(e.page_count(), 3);
        assert!(e.plan().is_none());
        assert_eq!(e.unsaved(), 0);
        e.undo();
        e.sync_plan();
        assert_eq!(e.page_count(), 2);
    }
}
