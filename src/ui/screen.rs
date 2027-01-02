//! Una finestra della nuova interfaccia, senza sistema operativo: tiene lo stato, disegna il
//! fotogramma e risponde a mouse, tastiera e file trascinati. Windows e Linux la ospitano e le
//! danno i servizi che solo loro hanno (scegliere file, aprire cartelle, appunti, la finestra).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use super::core::{inside, Act, Field, FieldHist, Fold, Frame, HitKind, LinkFlag, LinkMenu, Menu, Scroll, Swatch, UiState, NEW_VOICE, R};
use super::gfx::{Fonts, GlyphCache, Painter};
use super::model::{Activity, App, Lab, Notice, AUDIO_FORMATS, SUBTITLES, VIDEO_FORMATS};
use super::pdfedact::EdField;
use super::strumenti::StrumAct;
use super::theme::ThemeId;
use super::vetrino::Vetrino;
use super::views;
use crate::conversioni::{self, Control, CATEGORIES, EXISTS_CHOICES};
use crate::trascrizione;

/// Le cose che solo il sistema sa fare.
pub trait Platform {
    fn pick_files(&mut self) -> Vec<PathBuf>;
    fn pick_folder(&mut self, title: &str) -> Option<PathBuf>;
    /// Apre un file o una cartella con il programma di sistema.
    fn open_path(&mut self, path: &Path);
    fn copy_text(&mut self, text: &str);
    fn paste_text(&mut self) -> Option<String>;
    /// I file copiati dal gestore di file (Ctrl+C in Esplora file, Dolphin, Nautilus…).
    fn paste_files(&mut self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn open_guide(&mut self);
    fn open_settings(&mut self);
    fn minimize(&mut self);
    fn toggle_maximize(&mut self);
    fn close(&mut self);
    /// Dalla finestrella compatta al pannello completo.
    fn open_full(&mut self);
    /// Manda un file alla stampante (dove il sistema non sa farlo, lo apre col programma che lo stampa).
    fn print_path(&mut self, path: &Path) {
        self.open_path(path);
    }
}

/// Che finestra è.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    /// La finestra principale del tema.
    Main,
    /// La finestrella che si apre dall'icona vicino all'orologio (Cedro compatto).
    Compact,
    /// Il visualizzatore di un file firmato (doppio clic su un .p7m).
    Viewer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cursor {
    Arrow,
    Hand,
    Text,
    /// Le frecce per allargare (←→), allungare (↑↓) e gli angoli (↙↗, ↖↘); la croce per spostare.
    ResizeEW,
    ResizeNS,
    ResizeNESW,
    ResizeNWSE,
    Move,
}

/// I tasti che contano.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Tab,
    ShiftTab,
    Enter,
    Space,
    Escape,
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Up,
    Down,
    Paste,
    Copy,
    SelectAll,
    Undo,
    Redo,
    /// La Guida, da ovunque.
    F1,
    /// La dettatura dal vivo: F9 pausa e riprende, F10 finisce.
    F9,
    F10,
}

pub struct Screen {
    pub app: App,
    pub ui: UiState,
    pub theme: ThemeId,
    pub simple: bool,
    pub surface: Surface,
    /// Tema e modalità scelti mentre un lavoro era in corso: si applicano alla fine.
    pub pending: Option<(ThemeId, bool)>,
    hits: Vec<super::core::Hit>,
    captions: Vec<R>,
    scrolls: Vec<(R, Scroll, f32)>,
    cache: GlyphCache,
    started: Instant,
    animating: bool,
    gliding: bool,
    /// Si muove qualcosa che va seguito da vicino (animazioni brevi, audio o video che suona): fotogrammi al
    /// ritmo del timer. Altrimenti (rotelline, percentuali di un lavoro) bastano `CALMO` millisecondi.
    vivace: bool,
    /// Il fotogramma chiesto per un'ora precisa (in millisecondi da `started`): il cursore che lampeggia.
    sveglia: Option<u64>,
    /// Quando è finito l'ultimo fotogramma.
    disegnato: Instant,
    focusables: Vec<Act>,
}

/// Il passo dei ridisegni «lenti» (lavori in corso, rotelline): circa 15 al secondo invece di 30. Ogni
/// fotogramma a schermo intero è qualche decina di millisecondi di processore, e durante un lavoro lungo il
/// processore serve al lavoro.
const CALMO: std::time::Duration = std::time::Duration::from_millis(62);

/// Le voci del menu «Formato», con iconcine e suggerimenti, e i titoli dei gruppi.
pub type FormatItems = (Vec<(String, Act)>, Vec<Option<super::voci::Voce>>, Vec<(usize, &'static str)>);

impl Screen {
    pub fn new(surface: Surface, wake: Arc<dyn Fn() + Send + Sync>) -> Screen {
        let s = crate::read_settings();
        let theme = ThemeId::from_key(&s.ui_theme);
        let mut app = App::new(wake);
        if s.simple {
            app.action = app.default_action(true);
        }
        // L'ultima volta Cedro si è chiuso di colpo: la finestra principale chiede se mandare la segnalazione.
        if surface == Surface::Main && !cfg!(test) {
            app.crash = crate::segnala::crash_precedente();
        }
        Screen {
            app,
            ui: UiState {
                side_w: (s.side_w > 0).then_some(s.side_w as f32),
                rail_small: s.rail_small,
                lab_rail_w: (s.lab_rail_w > 0).then_some(s.lab_rail_w as f32),
                lab_side_w: (s.lab_side_w > 0).then_some(s.lab_side_w as f32),
                lab_pin: s.lab_pin,
                lab_dock: s.lab_dock,
                lab_pmin: s.lab_pmin,
                lab_float: views::labs::float_da_testo(&s.lab_float),
                ..UiState::default()
            },
            theme,
            simple: s.simple,
            surface,
            pending: None,
            hits: Vec::new(),
            captions: Vec::new(),
            scrolls: Vec::new(),
            cache: GlyphCache::new(),
            started: Instant::now(),
            animating: false,
            gliding: false,
            vivace: false,
            sveglia: None,
            disegnato: Instant::now(),
            focusables: Vec::new(),
        }
    }

    /// La misura con cui il tema si apre (unità logiche).
    pub fn preferred_size(&self) -> (f32, f32) {
        views::preferred_size(self.theme, self.simple, self.surface)
    }

    pub fn min_size(&self) -> (f32, f32) {
        views::min_size(self.theme, self.surface)
    }

    /// Pixel per unità in una finestra di `w`×`h` pixel: quello voluto, ma abbastanza piccolo perché
    /// ci stia almeno la misura minima della disposizione (su schermi piccoli tutto si rimpicciolisce
    /// invece di sovrapporsi).
    pub fn fit_scale(&self, base: f32, w: f32, h: f32) -> f32 {
        let (mw, mh) = self.min_size();
        base.min(w / mw).min(h / mh).max(0.25)
    }

    /// Disegna il fotogramma in un'immagine di `w`×`h` pixel con `scale` pixel per unità.
    pub fn render(&mut self, w: u32, h: u32, scale: f32) -> Painter<'_> {
        let _aspetto = super::theme::aspetto(self.theme);
        // Cedro 4 Labs non ha «Semplice»: il pannello è uno solo, con tutte le scelte.
        self.app.simple_view = self.simple && !self.theme.is_labs();
        if self.theme.is_labs() {
            self.app.lab_sync();
            self.app.vetrino_sync();
        } else if self.theme.is_cedro() {
            self.app.cedro_sync();
        }
        if !self.theme.is_labs() {
            self.app.vetrino = None;
        }
        if self.app.activity == Activity::Firma && self.surface == Surface::Main {
            super::firma::watch_recent(self.app.wake.clone());
        }
        if self.surface == Surface::Viewer {
            self.want_viewer();
        }
        self.want_preview();
        self.want_page_thumbs();
        if self.app.ed.is_some() {
            self.ed_sync();
        }
        // Pagina avanti/indietro, miniature, riga dei commenti: `PdfEd::goto` lascia dove scorrere, qui si va.
        if let Some(to) = self.app.ed.as_ref().and_then(|e| e.scroll_to.take()) {
            self.ui.scroll.insert(Scroll::EdPage, to);
        }
        if let Some(to) = self.app.review_follow() {
            self.ui.scroll.insert(Scroll::Review, to);
        }
        self.imp_pending();
        if self.surface == Surface::Main {
            self.richiesta_segnala();
        }
        self.segnala_sync();
        self.clamp_scrolls();
        // Nei temi puliti interruttori, spunte e scelte hanno il colore della pagina; Impostazioni, Guida e Lavori quello del marchio.
        let marchio = self.surface != Surface::Main || self.app.lavori_aperti || self.ui.imp.as_ref().is_some_and(|i| i.open) || self.ui.guida.as_ref().is_some_and(|g| g.open);
        super::theme::pagina((!marchio).then_some(self.app.lab));
        let fonts = Fonts::for_theme(self.theme);
        self.cache.trim(scale);
        let painter = Painter::new(w, h, scale, fonts, &mut self.cache);
        let ms = self.started.elapsed().as_millis() as u64;
        self.ui.frame_w = w as f32 / scale;
        self.ui.frame_h = h as f32 / scale;
        let mut f = Frame {
            p: painter,
            hits: Vec::new(),
            captions: Vec::new(),
            scrolls: Vec::new(),
            ui: &self.ui,
            pal: super::theme::tavolozza(self.theme),
            theme: self.theme,
            simple: self.simple && !self.theme.is_labs(),
            w: w as f32 / scale,
            h: h as f32 / scale,
            ms,
            animating: false,
            gliding: false,
            sveglia: None,
            tip: None,
        };
        // «Detta dal vivo»: l'orologio, il volume e l'onda si muovono mentre si registra.
        let dettando = self.app.dett_tick();
        let quadro = self.app.quadro_fermo();
        views::draw(&mut f, &self.app, self.surface);
        // «Segnala un problema» appena aperta: la foto è questo fotogramma, prima della finestrella.
        let foto = self.app.segnala.as_ref().is_some_and(|s| s.fase == super::segnala::Fase::Foto).then(|| super::segnala::foto_da(&f.p.pixmap));
        views::overlays(&mut f, &self.app);
        drop(quadro);
        // L'editor dei PDF chiede al suo thread le pagine, le miniature e il testo che ha visto servire.
        self.app.ed_flush();
        // Il menu a comparsa appare in dissolvenza: si tiene il fotogramma senza menu e lo si
        // rimette sopra, sempre più trasparente (solo nei pochi fotogrammi dell'apertura).
        let menu_key = Act::Nothing;
        let open = f.ui.menu.is_some() as u8 as f32;
        let shown = f.tween(&menu_key, super::anim::Slot::Menu, open, super::anim::HOVER_MS, super::anim::ease_out);
        let under = (open > 0.0 && shown < 0.99).then(|| f.p.pixmap.clone());
        f.menu_overlay();
        if let Some(under) = under {
            let paint = tiny_skia::PixmapPaint { opacity: 1.0 - shown, ..Default::default() };
            f.p.pixmap.draw_pixmap(0, 0, under.as_ref(), &paint, tiny_skia::Transform::identity(), None);
        }
        self.ui.anim.borrow_mut().end_frame();
        self.animating = f.animating || self.app.busy() || dettando;
        self.gliding = f.gliding;
        self.sveglia = f.sveglia;
        self.vivace = f.gliding || (dettando && self.app.dett.fase == super::dett::Fase::Registra) || self.app.player.as_ref().is_some_and(|p| p.playing()) || self.app.review_playing();
        self.disegnato = Instant::now();
        self.hits = std::mem::take(&mut f.hits);
        self.captions = std::mem::take(&mut f.captions);
        self.scrolls = std::mem::take(&mut f.scrolls);
        self.focusables = self.hits.iter().filter(|h| !matches!(h.act, Act::Nothing | Act::MenuPick(_) | Act::Minimize | Act::Maximize | Act::Close)).map(|h| h.act.clone()).collect();
        self.focusables.dedup();
        // Con la finestrella aperta il Tab gira solo tra i suoi comandi.
        if self.app.segnala.is_some() || self.app.crash.is_some() {
            self.focusables.retain(|a| matches!(a, Act::Segnala(_) | Act::Edit(Field::SegnalaOggetto | Field::SegnalaTesto | Field::SegnalaEmail)));
        }
        if let (Some(foto), Some(s)) = (foto, self.app.segnala.as_mut()) {
            s.metti_foto(foto);
            self.animating = true;
            self.vivace = true;
        }
        // Una zona scorsa oltre la fine (file tolti, pagina più corta) va riportata nei limiti:
        // lo fa il prossimo fotogramma, che si chiede subito.
        if self.scrolls.iter().any(|(_, which, max)| self.ui.scroll(*which) > *max) {
            self.animating = true;
            self.vivace = true;
        }
        f.p
    }

    /// Riporta nei limiti le zone scorse oltre la fine nel fotogramma di prima.
    fn clamp_scrolls(&mut self) {
        let mut limits: std::collections::HashMap<Scroll, f32> = Default::default();
        for (_, which, max) in &self.scrolls {
            let e = limits.entry(*which).or_insert(0.0);
            *e = e.max(*max);
        }
        for (which, max) in limits {
            if self.ui.scroll(which) > max {
                self.ui.scroll.insert(which, max);
            }
        }
    }

    /// Il tema «Documento al centro» mostra il file scelto: lo si fa preparare al thread dei file.
    fn want_preview(&mut self) {
        // «Firma documenti», passo 2: la pagina dove va la firma.
        if self.app.activity == Activity::Firma && self.surface == Surface::Main {
            let su = &self.app.firma.sign;
            if su.page == super::firmare::Page::Sign && su.step == 2 {
                if let Some(pdf) = su.first_pdf() {
                    let page = su.box_frac().map(|b| b.0).unwrap_or(su.box_page).min(pdf.pages.len().saturating_sub(1));
                    let path = pdf.path.clone();
                    self.app.want_preview(&path, page);
                }
            }
        }
        // «Rivedi» copre tutta la finestra e ha il suo lettore (l'audio trascritto): non c'è anteprima da
        // preparare e quel lettore non va fermato, altrimenti Play e i tempi non fanno sentire nulla.
        if let Some(r) = self.app.review.as_ref() {
            if self.app.player.as_ref().is_some_and(|p| p.path != r.source) {
                self.app.player = None;
            }
            return;
        }
        if !(matches!(self.theme, ThemeId::DocumentoAlCentro) || self.theme.paged()) || self.surface != Surface::Main || self.app.activity != Activity::Convert {
            // In Trascrivi (Cedro) l'audio del file scelto si riascolta mentre trascrive: il lettore resta finché il file è quello.
            let listening = self.theme.is_cedro()
                && self.app.activity == Activity::Transcribe
                && self.app.player.as_ref().is_some_and(|p| self.app.selected.and_then(|i| self.app.files.get(i)).is_some_and(|f| f.path == p.path));
            if self.surface != Surface::Viewer && !listening {
                self.app.player = None;
            }
            return;
        }
        // Cambiato file (o tolto dalla coda): quello che suonava si ferma.
        let shown = self.app.selected.filter(|i| self.app.visible().contains(i)).and_then(|i| self.app.files.get(i)).map(|f| f.path.clone());
        if self.app.player.as_ref().is_some_and(|p| Some(&p.path) != shown.as_ref()) {
            self.app.player = None;
        }
        let vis = self.app.visible();
        let sel = self.app.selected.filter(|i| vis.contains(i)).or(vis.first().copied());
        self.app.selected = sel;
        if let Some(i) = sel {
            let path = self.app.files[i].path.clone();
            let page = self.app.preview_page;
            self.app.want_preview(&path, page);
        }
    }

    /// Unire e dividere i PDF mostrano le pagine: la striscia del file in evidenza (Dividi) e il file unito (Unisci).
    fn want_page_thumbs(&mut self) {
        let app = &mut self.app;
        if app.activity != Activity::Convert || app.kind() != crate::engine::Kind::Pdf {
            return;
        }
        // «Più piccolo» della Semplificata dice anche lui quanto si risparmia.
        if app.pdf_mode() == super::model::PdfMode::Compress {
            app.want_estimates();
            return;
        }
        if self.simple {
            return;
        }
        match app.pdf_mode() {
            super::model::PdfMode::Split => {
                let Some(i) = app.selected.filter(|i| app.visible().contains(i)).or(app.visible().first().copied()) else { return };
                let Some(n) = app.page_count(i) else { return };
                let path = app.files[i].path.clone();
                app.want_page_thumbs(&path, 0..n.min(super::views::STRIP_MAX));
            }
            super::model::PdfMode::Merge => {
                let mut budget = super::views::MERGED_MAX;
                for i in app.targets() {
                    let Some(n) = app.page_count(i) else { continue };
                    let pages = super::views::merged_pages(app, i, n);
                    let take: Vec<usize> = pages.into_iter().take(budget).collect();
                    budget -= take.len();
                    let path = app.files[i].path.clone();
                    app.want_page_thumbs(&path, take);
                    if budget == 0 {
                        break;
                    }
                }
            }
            super::model::PdfMode::Pages => {
                let Some(i) = super::views::split_file(app) else { return };
                let Some(n) = app.page_count(i) else { return };
                let path = app.files[i].path.clone();
                app.want_page_thumbs(&path, 0..n.min(super::views::BOARD_MAX));
                app.want_stamp_preview(i);
            }
            super::model::PdfMode::Compress => app.want_estimates(),
            super::model::PdfMode::Convert | super::model::PdfMode::Edit => {}
        }
    }

    /// Vero se la finestra va ridisegnata spesso (rotelline, lavori in corso). Il cursore che lampeggia no: chiede
    /// solo i suoi fotogrammi (vedi `wants_frame`).
    pub fn animating(&self) -> bool {
        self.animating
    }

    /// Vero se al giro del timer va disegnato un fotogramma nuovo: subito per le animazioni vive, al passo
    /// `CALMO` per le rotelline e i lavori in corso.
    pub fn wants_frame(&self) -> bool {
        (self.surface == Surface::Main && (super::impostazioni::richiesta() || super::guida::richiesta() || super::segnala::richiesta()))
            || self.animating && (self.vivace || self.disegnato.elapsed() >= CALMO)
            || self.sveglia.is_some_and(|ms| self.started.elapsed().as_millis() as u64 >= ms)
    }

    /// Vero mentre si muove un'animazione breve (mouse sopra, pressione, schede): va ridisegnata
    /// al ritmo dello schermo, non al passo lento delle rotelline.
    pub fn gliding(&self) -> bool {
        self.gliding
    }

    /// Per le prove: dove sta, nell'ultimo disegno, il pulsante che fa `act`, e chi prende davvero un clic al suo centro.
    pub fn button_of(&self, act: &Act) -> Option<(super::core::R, Act)> {
        let r = self.hits.iter().rev().find(|h| &h.act == act)?.r;
        let top = self.hit_at(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)?.act.clone();
        Some((r, top))
    }

    fn hit_at(&self, x: f32, y: f32) -> Option<&super::core::Hit> {
        self.hits.iter().rev().find(|h| inside(h.r, x, y))
    }

    /// Vero se lì si trascina la finestra (la barra del titolo disegnata, fuori dai pulsanti).
    pub fn caption_at(&self, x: f32, y: f32) -> bool {
        self.hit_at(x, y).is_none() && self.captions.iter().any(|r| inside(*r, x, y))
    }

    /// Il pulsante di sistema sotto il punto (per gli effetti di Windows 11 sul pulsante ingrandisci).
    pub fn window_button_at(&self, x: f32, y: f32) -> Option<Act> {
        match self.hit_at(x, y).map(|h| &h.act) {
            Some(a @ (Act::Minimize | Act::Maximize | Act::Close)) => Some(a.clone()),
            _ => None,
        }
    }

    pub fn cursor_at(&self, x: f32, y: f32) -> Cursor {
        // Mentre si trascina un bordo il puntatore resta quello del bordo, anche se esce dalla sua striscia.
        if let Some(d) = &self.ui.drag {
            if let Some(c) = Self::cursor_of(&d.0) {
                return c;
            }
        }
        match self.hit_at(x, y) {
            Some(h) if h.kind == HitKind::Text => Cursor::Text,
            Some(h) if h.act == Act::Nothing => Cursor::Arrow,
            Some(h) => Self::cursor_of(&h.act).unwrap_or(Cursor::Hand),
            None => Cursor::Arrow,
        }
    }

    /// Il puntatore dei bordi e delle maniglie: dice che cosa succede trascinando.
    fn cursor_of(act: &Act) -> Option<Cursor> {
        Some(match act {
            Act::SideGrip | Act::LabRailGrip | Act::LabSideGrip => Cursor::ResizeEW,
            Act::LabPanSize(1 | 2) => Cursor::ResizeEW,
            Act::LabPanSize(4) => Cursor::ResizeNS,
            Act::LabPanSize(5) => Cursor::ResizeNESW,
            Act::LabPanSize(_) => Cursor::ResizeNWSE,
            Act::LabPanMove => Cursor::Move,
            _ => return None,
        })
    }

    /// Il mouse si muove: vero se cambia qualcosa da ridisegnare.
    pub fn pointer_move(&mut self, x: f32, y: f32) -> bool {
        self.ui.mouse = (x, y);
        let barra = self.lab_rail_hover(x, y);
        if let Some((act, r)) = self.ui.drag.clone() {
            if matches!(act, Act::RowDrag(..) | Act::PageDrag(..) | Act::Segnala(super::segnala::SegAct::Copri)) {
                self.ui.drag_y.1 = y;
                self.ui.drag_x.1 = x;
                return true;
            }
            if act == Act::FirmaBox {
                self.box_drag(r, x, y);
                return true;
            }
            if act == Act::LogScroll {
                self.log_drag(r, y);
                return true;
            }
            if let Act::Ed(a) = &act {
                self.ed_drag(a, r, x, y, super::pdfedact::Phase::Move);
                return true;
            }
            if act == Act::Strum(super::strumenti::StrumAct::Piastra) {
                let p = self.strum_pozzetto(r, x, y);
                if let Some(p) = p {
                    self.app.strum_muovi(p);
                }
                // La riga sotto la piastra segue il mouse anche mentre si trascina.
                self.app.strum.sopra = p;
                return true;
            }
            if act == Act::Cito(super::labdati::CitoAct::Piano) {
                if let Some(p) = self.app.cito_punto(r, x, y) {
                    self.app.cito_muovi(p);
                }
                return true;
            }
            if matches!(act, Act::LabPanMove | Act::LabPanSize(_) | Act::VetPan | Act::VetMappa) {
                self.lab_trascina(&act, x, y);
                return true;
            }
            self.slide(&act, r, x);
            return true;
        }
        let hover = self.hit_at(x, y).map(|h| h.act.clone()).filter(|a| *a != Act::Nothing);
        // Il pozzetto sotto il mouse, per la riga sotto la piastra.
        let sopra = match (&hover, self.hit_at(x, y)) {
            (Some(Act::Strum(super::strumenti::StrumAct::Piastra)), Some(h)) => self.strum_pozzetto(h.r, x, y),
            _ => None,
        };
        let mut sopra_cambiato = false;
        if sopra != self.app.strum.sopra {
            self.app.strum.sopra = sopra;
            sopra_cambiato = true;
        }
        let mut moved = false;
        if self.app.ed.is_some() {
            let over = match &hover {
                Some(Act::Ed(super::pdfedact::EdAct::Page(i))) => Some(*i),
                _ => None,
            };
            moved = self.ed_hover(over, x, y);
        }
        if hover != self.ui.hover {
            self.ui.hover = hover;
            return true;
        }
        moved || sopra_cambiato || barra
    }

    /// Cedro 4 Labs: il mouse sulla barra a icone (si apre dopo un attimo) o fuori (si chiude). Vero se cambia.
    fn lab_rail_hover(&mut self, x: f32, y: f32) -> bool {
        use views::labs::{RAIL_MIN, RAIL_OPEN, STATUS, TOP};
        let ferma = !self.theme.is_labs() || self.ui.lab_pin || self.ui.lab_solo || self.ui.drag.is_some() || self.ui.menu.is_some();
        if ferma {
            return self.ui.lab_rail_hover.take().is_some();
        }
        let w = if views::labs::rail_open(&self.ui) { RAIL_OPEN } else { RAIL_MIN };
        let dentro = x >= 0.0 && x < w && y >= TOP && y <= self.ui.frame_h - STATUS;
        match (dentro, self.ui.lab_rail_hover.is_some()) {
            (true, false) => {
                self.ui.lab_rail_hover = Some(Instant::now());
                true
            }
            (false, true) => {
                self.ui.lab_rail_hover = None;
                true
            }
            _ => false,
        }
    }

    /// Cedro 4 Labs: il pannello che si sposta o si allarga, il vetrino che si trascina, la panoramica.
    fn lab_trascina(&mut self, act: &Act, x: f32, y: f32) {
        use views::labs::{AGGANCIO, FLOAT_H_MIN, FLOAT_W_MAX, PAD, SIDE_MIN};
        if *act == Act::VetMappa {
            self.vet_mappa(x, y);
            return;
        }
        let Some(((x0, y0), (a, b, c, d))) = self.ui.lab_grab else { return };
        let (dx, dy) = (x - x0, y - y0);
        let cen = views::labs::geom().centro;
        let alto = self.ui.lab_float.map(|v| v.3).unwrap_or(0.0);
        match act {
            Act::VetPan => {
                if let Some(v) = &self.app.vetrino {
                    v.centra(a - dx / c.max(1e-6), b - dy / c.max(1e-6));
                }
            }
            Act::LabPanMove => {
                let (mut nx, mut ny) = (a + dx, b + dy);
                let destra = cen.2 - PAD - c;
                if (nx - PAD).abs() < AGGANCIO {
                    nx = PAD;
                }
                if (nx - destra).abs() < AGGANCIO {
                    nx = destra;
                }
                if (ny - PAD).abs() < AGGANCIO {
                    ny = PAD;
                }
                self.ui.lab_float = Some((nx, ny, c, alto));
            }
            Act::LabPanSize(k) => {
                let (mut nx, mut nw, mut nh) = (a, c, alto);
                if k & 1 != 0 {
                    nw = (c - dx).clamp(SIDE_MIN, FLOAT_W_MAX);
                    nx = a + c - nw;
                }
                if k & 2 != 0 {
                    nw = (c + dx).clamp(SIDE_MIN, FLOAT_W_MAX);
                }
                if k & 4 != 0 {
                    nh = (d + dy).max(FLOAT_H_MIN);
                    // Tirato fino in fondo torna «alto fin giù» e segue la finestra.
                    if b + nh >= cen.3 - PAD - 4.0 {
                        nh = 0.0;
                    }
                }
                self.ui.lab_float = Some((nx, b, nw, nh));
            }
            _ => {}
        }
    }

    /// Un clic (o un trascinamento) sulla panoramica: si guarda quel punto del vetrino.
    fn vet_mappa(&mut self, x: f32, y: f32) {
        let Some(r) = views::labs::geom().mappa else { return };
        let Some(v) = &self.app.vetrino else { return };
        let Some(m) = v.misure() else { return };
        let (w0, h0) = m.pieno();
        if r.2 <= 0.0 || r.3 <= 0.0 {
            return;
        }
        let fx = ((x - r.0) / r.2).clamp(0.0, 1.0);
        let fy = ((y - r.1) / r.3).clamp(0.0, 1.0);
        let intero = v.vista.borrow().intero;
        if intero {
            // Da intero, un clic sulla panoramica ingrandisce lì (a 4 volte), come un doppio clic.
            let z = Vetrino::intero(&m, v.vista.borrow().zona) * 4.0;
            v.zoom(z);
        }
        v.centra(fx * w0, fy * h0);
    }

    /// Salva come sta il pannello di Labs (agganciato, ridotto, dove e quanto è grande) e la barra.
    fn lab_salva(&self) {
        let mut st = crate::read_settings();
        st.lab_pin = self.ui.lab_pin;
        st.lab_dock = self.ui.lab_dock;
        st.lab_pmin = self.ui.lab_pmin;
        st.lab_float = views::labs::float_in_testo(self.ui.lab_float);
        st.lab_side_w = self.ui.lab_side_w.map(|w| w.round().clamp(0.0, 2000.0) as u16).unwrap_or(0);
        let _ = crate::write_settings(&st);
    }

    /// I tasti di Labs senza un campo aperto: + e − lo zoom del vetrino, O il pannello delle opzioni.
    fn lab_tasto(&mut self, s: &str) -> bool {
        if !self.theme.is_labs() || !self.lab_spazio() {
            return false;
        }
        match s {
            "+" | "=" | "-" | "−" => {
                let Some(v) = &self.app.vetrino else { return false };
                let r = v.vista.borrow().zona;
                let k = if matches!(s, "+" | "=") { 1.5 } else { 1.0 / 1.5 };
                v.zoom_a(k, r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
                true
            }
            "o" | "O" => {
                self.ui.lab_solo = false;
                if self.ui.lab_dock {
                    self.ui.lab_dock = false;
                    self.ui.lab_phide = true;
                } else {
                    self.ui.lab_phide = !self.ui.lab_phide;
                }
                true
            }
            _ => false,
        }
    }

    /// Vero se in Labs si vede un file al centro con i comandi sopra (non Inizio vuoto, Referti, Trascrivi, Lavori).
    fn lab_spazio(&self) -> bool {
        !self.app.lavori_aperti && !self.app.caso_aperto && !matches!(self.app.lab, Lab::Referti | Lab::Trascrivi) && !(self.app.lab == Lab::Home && self.app.files.is_empty()) && !self.app.visible().is_empty()
    }

    /// Il pozzetto (riga, colonna) sotto il punto, dentro il riquadro dei pozzetti della piastra mostrata.
    fn strum_pozzetto(&self, r: R, x: f32, y: f32) -> Option<(usize, usize)> {
        let (i, l) = self.app.strum_corrente()?;
        let g = self.app.strum_gruppo(&self.app.files[i].path, &l);
        let (righe, colonne) = l.formato(g);
        if r.2 <= 0.0 || r.3 <= 0.0 {
            return None;
        }
        let c = (((x - r.0) / r.2) * colonne as f32).floor().clamp(0.0, colonne as f32 - 1.0) as usize;
        let rr = (((y - r.1) / r.3) * righe as f32).floor().clamp(0.0, righe as f32 - 1.0) as usize;
        Some((rr, c))
    }

    pub fn pointer_leave(&mut self) -> bool {
        let changed = self.ui.hover.is_some() || self.ui.lab_rail_hover.take().is_some();
        self.ui.hover = None;
        changed
    }

    pub fn pointer_down(&mut self, x: f32, y: f32) {
        let hit = self.hit_at(x, y).map(|h| (h.act.clone(), h.kind, h.r));
        self.ui.pressed = hit.as_ref().map(|h| h.0.clone());
        // Doppio clic sul bordo del pannello (o della barra, in Cedro 4 Labs): torna alla larghezza di base.
        if let Some((grip @ (Act::SideGrip | Act::LabRailGrip | Act::LabSideGrip), ..)) = &hit {
            if self.ui.side_click.take().is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(450)) {
                let mut st = crate::read_settings();
                match grip {
                    Act::SideGrip => {
                        self.ui.side_w = None;
                        st.side_w = 0;
                    }
                    Act::LabRailGrip => {
                        self.ui.lab_rail_w = None;
                        self.ui.rail_small = false;
                        st.lab_rail_w = 0;
                        st.rail_small = false;
                    }
                    _ => {
                        self.ui.lab_side_w = None;
                        st.lab_side_w = 0;
                    }
                }
                let _ = crate::write_settings(&st);
                self.ui.pressed = None;
                return;
            }
            self.ui.side_click = Some(Instant::now());
        }
        // Doppio clic sulla barra del pannello di Labs (lo riduce o lo riapre) o sul vetrino (ingrandisce lì).
        if let Some((a @ (Act::LabPanMove | Act::VetPan), ..)) = &hit {
            let doppio = self.ui.lab_click.take().is_some_and(|(b, t)| b == *a && t.elapsed() < std::time::Duration::from_millis(450));
            if doppio {
                if *a == Act::LabPanMove {
                    self.ui.lab_pmin = !self.ui.lab_pmin;
                    self.lab_salva();
                } else if let Some(v) = &self.app.vetrino {
                    v.zoom_a(2.0, x, y);
                }
                self.ui.pressed = None;
                return;
            }
            self.ui.lab_click = Some((a.clone(), Instant::now()));
        }
        if let Some((act, HitKind::Slider, r)) = hit {
            self.ui.drag = Some((act.clone(), r));
            if matches!(act, Act::RowDrag(..) | Act::PageDrag(..) | Act::Segnala(super::segnala::SegAct::Copri)) {
                self.ui.drag_y = (y, y);
                self.ui.drag_x = (x, x);
            } else if act == Act::FirmaBox {
                self.box_drag(r, x, y);
            } else if act == Act::LogScroll {
                self.log_drag(r, y);
            } else if matches!(act, Act::LabRailGrip | Act::LabSideGrip) {
                // Il bordo segue il mouse da dove lo si è preso: premere non lo sposta, e il doppio clic resta sul bordo.
                let bordo = if act == Act::LabRailGrip { r.0 + 7.0 } else { r.0 + 2.0 + views::labs::PAD };
                self.ui.drag_x = (x, bordo);
            } else if matches!(act, Act::LabPanMove | Act::LabPanSize(_)) {
                let g = views::labs::geom();
                if let Some(p) = g.pannello {
                    self.ui.lab_grab = Some(((x, y), (p.0 - g.centro.0, p.1 - g.centro.1, p.2, p.3)));
                }
            } else if act == Act::VetPan {
                if let Some(v) = &self.app.vetrino {
                    let vi = *v.vista.borrow();
                    self.ui.lab_grab = Some(((x, y), (vi.cx, vi.cy, vi.z, 0.0)));
                }
            } else if act == Act::VetMappa {
                self.vet_mappa(x, y);
            } else if let Act::Ed(a) = &act {
                self.ed_drag(a, r, x, y, super::pdfedact::Phase::Down);
            } else if act == Act::Strum(super::strumenti::StrumAct::Piastra) {
                if let Some(p) = self.strum_pozzetto(r, x, y) {
                    self.app.strum_premi(p);
                }
            } else if act == Act::Cito(super::labdati::CitoAct::Piano) {
                if let Some(p) = self.app.cito_punto(r, x, y) {
                    self.app.cito_premi(p);
                }
            } else {
                self.slide(&act, r, x);
            }
        }
    }

    pub fn pointer_up(&mut self, x: f32, y: f32, plat: &mut dyn Platform) {
        if let Some((act, drag_r)) = self.ui.drag.take() {
            if act == Act::Segnala(super::segnala::SegAct::Copri) {
                self.segnala_copri(drag_r, x, y);
                self.ui.pressed = None;
                return;
            }
            if let Act::Ed(a) = &act {
                self.ed_drag(a, drag_r, x, y, super::pdfedact::Phase::Up);
                self.ui.pressed = None;
                return;
            }
            if act == Act::Strum(super::strumenti::StrumAct::Piastra) {
                self.app.strum_rilascia();
                self.ui.pressed = None;
                return;
            }
            if act == Act::Cito(super::labdati::CitoAct::Piano) {
                self.app.cito_rilascia();
                self.ui.pressed = None;
                return;
            }
            if let Act::RowDrag(i, row_h) = act {
                // Lasciata la riga: va al posto più vicino a dove è arrivata (un clic fermo non sposta niente).
                let rows = ((self.ui.drag_y.1 - self.ui.drag_y.0) / row_h.max(1) as f32).round() as i32;
                if rows != 0 {
                    self.app.move_file(i, rows);
                }
                self.ui.pressed = None;
                return;
            }
            if let Act::PageDrag(i, pos, uw, uh, per_row) = act {
                let (dx, dy) = (self.ui.drag_x.1 - self.ui.drag_x.0, self.ui.drag_y.1 - self.ui.drag_y.0);
                self.ui.pressed = None;
                // Un clic fermo sceglie la pagina; trascinata, va al posto più vicino a dove è arrivata.
                if dx.abs() < 6.0 && dy.abs() < 6.0 {
                    self.app.page_click(i, pos);
                } else {
                    let to = super::views::page_drop(pos, dx, dy, uw as f32, uh as f32, per_row as usize);
                    self.app.pages_move(i, pos, to);
                }
                return;
            }
            if act == Act::MediaSeek {
                if let Some(frac) = self.app.media_scrub.take() {
                    self.app.media_seek(frac);
                }
            }
            if act == Act::SideGrip {
                if let Some(w) = self.ui.side_w {
                    let mut st = crate::read_settings();
                    st.side_w = w.round().clamp(0.0, 2000.0) as u16;
                    let _ = crate::write_settings(&st);
                }
            }
            if matches!(act, Act::LabRailGrip | Act::LabSideGrip) {
                let mut st = crate::read_settings();
                st.lab_rail_w = self.ui.lab_rail_w.map(|w| w.round().clamp(0.0, 2000.0) as u16).unwrap_or(0);
                st.lab_side_w = self.ui.lab_side_w.map(|w| w.round().clamp(0.0, 2000.0) as u16).unwrap_or(0);
                st.rail_small = self.ui.rail_small;
                let _ = crate::write_settings(&st);
            }
            if act == Act::ReviewSeek {
                if let Some(frac) = self.app.review_scrub.take() {
                    self.app.review_seek(frac);
                }
            }
            if matches!(act, Act::LabPanMove | Act::LabPanSize(_)) && self.ui.lab_grab.is_some() {
                self.lab_salva();
            }
            self.ui.lab_grab = None;
            self.ui.pressed = None;
            return;
        }
        let pressed = self.ui.pressed.take();
        let hit = self.hit_at(x, y).map(|h| (h.act.clone(), h.kind));
        // Un clic fuori dal menu lo chiude e basta.
        if self.ui.menu.is_some() {
            match &hit {
                Some((Act::MenuPick(i), _)) if pressed == Some(Act::MenuPick(*i)) => {
                    let act = self.ui.menu.take().and_then(|m| m.items.get(*i).map(|it| it.1.clone()));
                    if let Some(a) = act {
                        self.act(a, plat);
                    }
                }
                Some((Act::Nothing, _)) => {}
                _ => self.ui.menu = None,
            }
            return;
        }
        match hit {
            Some((act, kind)) if pressed.as_ref() == Some(&act) => {
                if kind != HitKind::Text {
                    self.ui.edit = None;
                }
                self.act(act, plat);
            }
            None => self.ui.edit = None,
            _ => {}
        }
    }

    /// Tasto destro: sopra un campo di testo si apre il menu classico.
    pub fn context_click(&mut self, x: f32, y: f32) -> bool {
        if self.ui.menu.take().is_some() {
            return true;
        }
        let Some(Act::Edit(field)) = self.hit_at(x, y).filter(|h| h.kind == HitKind::Text).map(|h| h.act.clone()) else { return false };
        if self.ui.edit != Some(field) {
            self.ui.edit = Some(field);
            self.ui.sel_all = false;
            self.ui.caret = self.field_text(field).chars().count();
        }
        let items = vec![
            ("Taglia".to_string(), Act::FieldCut),
            ("Copia".to_string(), Act::FieldCopy),
            ("Incolla".to_string(), Act::FieldPaste),
            ("Elimina".to_string(), Act::FieldClear),
            ("Seleziona tutto".to_string(), Act::FieldSelectAll),
        ];
        self.ui.menu = Some(Menu { anchor: (x, y - 4.0, 0.0, 0.0), items, selected: None, title: None, swatches: Vec::new(), voci: Vec::new(), groups: Vec::new(), plain: false });
        true
    }

    pub fn wheel(&mut self, x: f32, y: f32, dy: f32) -> bool {
        if self.ui.menu.is_some() {
            return false;
        }
        // Sul vetrino di Labs la rotella ingrandisce dove sta il mouse (uno scatto = un quarto in più).
        if self.hit_at(x, y).is_some_and(|h| h.act == Act::VetPan) {
            if let Some(v) = &self.app.vetrino {
                v.zoom_a((-dy / 180.0).exp2(), x, y);
                return true;
            }
        }
        // La Guida copre l'attività: la rotella scorre i capitoli.
        if self.guida_aperta() {
            if let Some((r, _, max)) = self.scrolls_of(Scroll::Guida) {
                if inside(r, x, y) {
                    return self.guida_wheel(dy, max);
                }
            }
        }
        // Nella pagina delle Impostazioni la zona che scorre più piccola sotto il puntatore vince: l'elenco
        // dei componenti sta dentro la pagina (che si registra dopo, quando sa quanto è alta).
        if self.impostazioni_aperte() {
            let inner = self
                .scrolls
                .iter()
                .filter(|(r, _, max)| inside(*r, x, y) && *max > 0.0)
                .min_by(|a, b| (a.0 .2 * a.0 .3).total_cmp(&(b.0 .2 * b.0 .3)))
                .copied();
            if let Some((_, which, max)) = inner {
                if which == Scroll::Imp {
                    return self.imp_wheel(which, dy, max);
                }
                let v = (self.ui.scroll(which) + dy).clamp(0.0, max);
                self.ui.scroll.insert(which, v);
                return true;
            }
        }
        for (r, which, max) in self.scrolls.iter().rev() {
            if inside(*r, x, y) && *max > 0.0 {
                // Il registro conta dal fondo (0 = le righe più nuove): la rotella va al contrario.
                let d = if *which == Scroll::Log { -dy } else { dy };
                let v = (self.ui.scroll(*which) + d).clamp(0.0, *max);
                self.ui.scroll.insert(*which, v);
                return true;
            }
        }
        false
    }

    pub fn drag_over(&mut self, on: bool) -> bool {
        let changed = self.ui.dropping != on;
        self.ui.dropping = on;
        changed
    }

    pub fn drop_files(&mut self, paths: Vec<PathBuf>) {
        self.ui.dropping = false;
        if self.app.ed.is_some() {
            self.app.notice = Some(Notice { text: "Finisci qui o torna alla scheda PDF prima di aggiungere altri file.".into(), error: false });
            return;
        }
        if self.surface == Surface::Viewer {
            // Sul visualizzatore: il file lasciato si apre in un'altra finestra.
            for p in paths.iter().filter(|p| p.is_file()) {
                if let Err(e) = super::firma::launch_viewer(p) {
                    self.notify(&e, true);
                }
            }
            return;
        }
        if self.app.activity == Activity::Firma && self.app.review.is_none() {
            self.firma_files(paths);
            return;
        }
        self.add_files(paths);
    }

    /// Apre questo file nel visualizzatore (la finestra `Surface::Viewer`).
    pub fn open_viewer(&mut self, path: PathBuf) {
        let wake = self.app.wake.clone();
        self.app.firma.open_viewer(path, wake);
    }

    fn add_files(&mut self, paths: Vec<PathBuf>) {
        let simple = self.simple;
        let added = self.app.add_files(paths, simple);
        // Il Cedro di partenza: un file lasciato su «Inizio» apre la pagina che gli serve, con il file dentro.
        if added > 0 && self.theme.is_cedro() && self.app.lab == super::model::Lab::Home {
            self.app.lab = super::model::Lab::Converti;
            self.app.cedro_sync();
        }
        // Cedro 4 Labs fa lo stesso: un FCS va in «Analizza citometria», un AB1 in «Leggi sequenze» e così via.
        if added > 0 && self.theme.is_labs() && self.app.lab == super::model::Lab::Home {
            if self.app.kind() == crate::engine::Kind::Text {
                // «Converti dati e piastre» con la sua voce (Excel): con la voce di partenza dei testi (PDF, TXT)
                // il file finirebbe in «Converti file», dove una corsa di elettroforesi o uno ZIP non si leggono.
                self.app.set_lab(super::model::Lab::Dati, simple);
            } else {
                self.app.lab = super::model::Lab::Immagini;
                self.app.lab_sync();
            }
        }
    }

    /// Applica gli eventi dei lavori; vero se c'è da ridisegnare.
    pub fn pump(&mut self) -> bool {
        let was_busy = self.app.busy();
        let changed = self.app.pump();
        if was_busy && !self.app.busy() {
            if let Some((theme, simple)) = self.pending.take() {
                self.set_appearance(theme, simple);
            }
        }
        changed
    }

    /// La finestra sta per chiudersi (X, Alt-F4). Vero se va fermata: l'editor dei PDF ha modifiche non salvate
    /// (chiede prima: salva, butta o resta) o sta ancora salvando (si chiude appena ha finito).
    pub fn close_guard(&mut self) -> bool {
        self.ed_sync();
        let Some(ed) = self.app.ed.as_mut() else { return false };
        if ed.saving {
            ed.leave_after_save = Some(None);
            ed.leave_close = true;
            return true;
        }
        if ed.unsaved() == 0 {
            return false;
        }
        ed.leave_lab = None;
        ed.leave = Some(None);
        ed.leave_close = true;
        true
    }

    /// Finito il giro dell'editor aperto dalla X della finestra: la piattaforma deve chiudere adesso.
    pub fn take_close(&mut self) -> bool {
        std::mem::take(&mut self.app.close_wanted)
    }

    /// Tema e modalità nuovi (dalle Impostazioni). Durante un lavoro si aspetta che finisca.
    pub fn request_appearance(&mut self, theme: ThemeId, simple: bool) {
        if self.app.busy() {
            self.pending = Some((theme, simple));
        } else {
            self.set_appearance(theme, simple);
        }
    }

    /// Rilegge tema e modalità dal file delle impostazioni (le ha cambiate la pagina Aspetto).
    pub fn reload_appearance(&mut self) {
        // Con le Impostazioni aperte il tema è quello che si sta provando: non tornare indietro.
        if self.impostazioni_aperte() {
            return;
        }
        let s = crate::read_settings();
        let theme = ThemeId::from_key(&s.ui_theme);
        if theme != self.theme || s.simple != self.simple {
            self.request_appearance(theme, s.simple);
        }
    }

    pub(super) fn scrolls_of(&self, which: Scroll) -> Option<(R, Scroll, f32)> {
        self.scrolls.iter().rev().find(|s| s.1 == which).copied()
    }

    pub(super) fn set_appearance(&mut self, theme: ThemeId, simple: bool) {
        let was_simple = self.simple;
        self.theme = theme;
        self.simple = simple;
        self.ui.menu = None;
        // Il tema può non avere l'attività in corso (Cedro 4 Labs non ha YouTube né i video dal web).
        if !theme.activities().contains(&self.app.activity) {
            self.app.activity = Activity::Convert;
            self.app.selected = self.app.visible().first().copied();
        }
        // In Semplificata la scelta deve stare tra quelle proposte; le opzioni scelte restano.
        if simple && !was_simple && !self.app.simple_choices().iter().any(|f| f.id == self.app.action) {
            let keep = conversioni::formats(self.app.kind()).iter().chain(conversioni::tools(self.app.kind())).any(|s| s.id == self.app.action);
            if !keep {
                self.app.action = self.app.default_action(true);
            }
        }
    }

    /// Il riquadro della firma trascinato sulla pagina: il centro dove sta il puntatore, senza uscire dal foglio.
    fn box_drag(&mut self, r: R, x: f32, y: f32) {
        let su = &mut self.app.firma.sign;
        let (hw, hh) = match su.box_frac() {
            Some((_, b)) => ((b[2] - b[0]) / 2.0, (b[3] - b[1]) / 2.0),
            None => (0.17, 0.04),
        };
        let cx = ((x - r.0) / r.2.max(1.0)).clamp(hw.min(0.5), (1.0 - hw).max(0.5));
        let cy = ((y - r.1) / r.3.max(1.0)).clamp(hh.min(0.5), (1.0 - hh).max(0.5));
        su.box_center = (cx, cy);
    }

    /// Il testo che si trascrive trascinato dalla sua barra (lo scorrimento conta dal fondo: 0 = fine).
    fn log_drag(&mut self, r: R, y: f32) {
        let Some((body, _, max)) = self.scrolls.iter().find(|s| s.1 == Scroll::Log).copied() else { return };
        if max <= 0.0 {
            return;
        }
        let thumb = (r.3 * body.3 / (max + body.3)).max(36.0).min(r.3);
        let t = ((y - r.1 - thumb / 2.0) / (r.3 - thumb).max(1.0)).clamp(0.0, 1.0);
        self.ui.scroll.insert(Scroll::Log, (1.0 - t) * max);
    }

    fn slide(&mut self, act: &Act, r: R, x: f32) {
        let frac = ((x - r.0 - 10.0) / (r.2 - 20.0)).clamp(0.0, 1.0);
        match act {
            Act::Imp(super::impostazioni::ImpAct::Quality) => self.imp_slide(frac),
            Act::Quality => self.app.quality = (40.0 + frac * 55.0).round() as u8,
            Act::MediaSeek => self.app.media_scrub = Some(frac),
            Act::ReviewSeek => self.app.review_scrub = Some(frac),
            Act::MediaVolume => self.app.set_play_volume(frac),
            Act::SideGrip => self.ui.side_w = Some((self.ui.frame_w - views::SIDE_RIGHT - x).max(0.0)),
            Act::LabRailGrip => {
                let bordo = self.ui.drag_x.1 + x - self.ui.drag_x.0;
                self.ui.rail_small = false;
                self.ui.lab_rail_w = Some(bordo.clamp(views::labs::RAIL_MIN, views::labs::RAIL_MAX));
            }
            Act::LabSideGrip => {
                let bordo = self.ui.drag_x.1 + x - self.ui.drag_x.0;
                self.ui.lab_side_w = Some((self.ui.frame_w - views::labs::PAD - bordo).clamp(views::labs::SIDE_MIN, views::labs::SIDE_MAX));
            }
            Act::Seq(super::labdati::SeqAct::Panoramica) if r.2 > 0.0 => self.app.seq_panoramica((x - r.0) / r.2),
            Act::OptSlider(opt) => {
                if let Some(def) = self.app.option_defs().into_iter().find(|d| d.opt == *opt) {
                    if let Control::Range { min, max, .. } = def.control {
                        let v = min as f32 + frac * (max - min) as f32;
                        self.app.values.set(def, v.round() as u32);
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn open_menu(&mut self, items: Vec<(String, Act)>, selected: Option<usize>, anchor_act: &Act) {
        let anchor = self.hits.iter().rev().find(|h| &h.act == anchor_act).map(|h| h.r).unwrap_or((0.0, 0.0, 200.0, 40.0));
        self.ui.menu = Some(Menu { anchor, items, selected, title: None, swatches: Vec::new(), voci: Vec::new(), groups: Vec::new(), plain: false });
    }

    /// Un menu con un titolo e un pallino colorato per voce (chi dice una frase, a chi unire una voce).
    pub(super) fn open_swatch_menu(&mut self, title: &str, items: Vec<(String, Act, Swatch)>, selected: Option<usize>, anchor_act: &Act) {
        let anchor = self.hits.iter().rev().find(|h| &h.act == anchor_act).map(|h| h.r).unwrap_or((0.0, 0.0, 200.0, 40.0));
        let swatches = items.iter().map(|i| i.2).collect();
        let items = items.into_iter().map(|(l, a, _)| (l, a)).collect();
        self.ui.menu = Some(Menu { anchor, items, selected, title: Some(title.to_string()), swatches, voci: Vec::new(), groups: Vec::new(), plain: false });
    }

    /// Le voci del menu «Formato»: i formati, poi gli strumenti della categoria, ognuna con la sua
    /// iconcina colorata e il suggerimento; e i titoli dei due gruppi quando ci sono gli strumenti.
    pub fn action_items(&self) -> FormatItems {
        use super::voci;
        let kind = self.app.kind();
        let mut items: Vec<(String, Act)> = Vec::new();
        let mut rich = Vec::new();
        let mut groups = Vec::new();
        if self.simple {
            for f in self.app.simple_choices() {
                let mut v = self.app.voce(f.id);
                v.label = f.title;
                v.hint = f.note;
                items.push((f.title.to_string(), Act::Action(f.id)));
                rich.push(Some(v));
            }
        } else {
            let tools = self.app.tools();
            if !tools.is_empty() {
                groups.push((0, "Converti in"));
            }
            for s in conversioni::formats(kind) {
                let v = self.app.voce(s.id);
                items.push((v.label.to_string(), Act::Action(s.id)));
                rich.push(Some(v));
            }
            if !tools.is_empty() {
                groups.push((items.len(), voci::tools_heading(kind)));
            }
            for s in &tools {
                let v = self.app.voce(s.id);
                items.push((v.label.to_string(), Act::Action(s.id)));
                rich.push(Some(v));
            }
        }
        (items, rich, groups)
    }

    /// Esegue l'azione di un clic.
    pub fn act(&mut self, act: Act, plat: &mut dyn Platform) {
        if self.app.ed.is_some() {
            if let Act::Ed(a) = act {
                self.ed_act(a, plat);
                return;
            }
            if self.ed_guard(&act) {
                return;
            }
        }
        if act == Act::PdfMode(super::model::PdfMode::Edit) {
            self.ed_start(plat);
            return;
        }
        if let Act::Imp(a) = act {
            self.imp_act(a, plat);
            return;
        }
        if let Act::Guida(a) = act {
            self.guida_act(a, plat);
            return;
        }
        if let Act::Segnala(a) = act {
            // Dalla finestrella compatta: la segnalazione si fa nella finestra principale.
            if self.surface != Surface::Main && a == super::segnala::SegAct::Apri {
                super::segnala::chiedi();
                plat.open_full();
                return;
            }
            self.segnala_act(a, plat);
            return;
        }
        if matches!(act, Act::Activity(_) | Act::Lab(_) | Act::LabGo(..)) && self.impostazioni_aperte() {
            self.chiudi_impostazioni();
        }
        if matches!(act, Act::Activity(_) | Act::Lab(_) | Act::LabGo(..) | Act::OpenSettings) && self.guida_aperta() {
            self.chiudi_guida();
        }
        let simple = self.simple;
        let app = &mut self.app;
        match act {
            Act::Nothing | Act::MenuPick(_) | Act::Imp(_) | Act::Guida(_) | Act::Segnala(_) => {}
            Act::Activity(a) => {
                app.activity = a;
                if a == Activity::Transcribe || a == Activity::Convert {
                    app.selected = app.visible().first().copied();
                }
                if a == Activity::Firma && !app.firma.sign.scanned_once {
                    let wake = app.wake.clone();
                    app.firma.sign.scan(wake);
                }
            }
            Act::Lab(lab) => {
                // Il Cedro di partenza: l'avviso («Fatto: 3 file.») resta sulla pagina che ha fatto il lavoro.
                // Anche in Cedro 4 Labs: l'avviso di un lavoro finito non resta sul comando dopo.
                if (self.theme.is_cedro() || self.theme.is_labs()) && lab != app.lab && app.job.is_none() {
                    app.notice = None;
                }
                app.set_lab(lab, simple);
                // Il Cedro di partenza ha i PDF in una pagina loro: «Converti» parte dagli altri file.
                if self.theme.is_cedro() && lab == super::model::Lab::Converti && app.kind() == crate::engine::Kind::Pdf {
                    app.cedro_leave_pdf(simple);
                }
                if self.theme.is_cedro() && lab == super::model::Lab::Pdf {
                    app.cedro_back_to_pdf();
                }
            }
            Act::LabGo(super::model::Lab::Video, _) => {
                if self.theme.is_cedro() {
                    app.notice = None;
                }
                // «Inizio»: il link incollato va nella pagina dei video, pronto da scaricare.
                app.set_lab(super::model::Lab::Video, simple);
                app.add_typed_links(false);
            }
            Act::LabGo(super::model::Lab::Home, _) => {
                if self.theme.is_cedro() {
                    app.notice = None;
                }
                // Le tessere di Inizio: si sceglie il file, poi la scheda dice che cosa ci si può fare.
                let files = plat.pick_files();
                // Annullato il dialogo: niente da dire.
                if !files.is_empty() {
                    self.add_files(files);
                }
            }
            Act::LabGo(lab, id) => {
                app.set_lab(lab, simple);
                if lab == super::model::Lab::Pdf && conversioni::is_page_action(app.kind(), id) {
                    let mode = match id {
                        "merge" => super::model::PdfMode::Merge,
                        "split" => super::model::PdfMode::Split,
                        "compress" => super::model::PdfMode::Compress,
                        _ => super::model::PdfMode::Pages,
                    };
                    app.set_pdf_mode(mode, simple);
                } else if app.activity == Activity::Convert {
                    app.set_action(id);
                }
            }
            Act::ActivityMenu => {
                let items = Activity::ALL.iter().map(|a| (a.name().to_string(), Act::Activity(*a))).collect();
                let sel = Activity::ALL.iter().position(|a| *a == app.activity);
                self.open_menu(items, sel, &Act::ActivityMenu);
            }
            Act::Category(i) => {
                app.activity = Activity::Convert;
                app.set_category(i, simple);
            }
            Act::Action(id) => app.set_action(id),
            Act::Strum(StrumAct::CambiaStrumento) => {
                let (items, sel) = super::views::strumenti_profili(&self.app);
                self.open_menu(items, sel, &Act::Strum(StrumAct::CambiaStrumento));
            }
            Act::Strum(a) => app.strum_act(a),
            Act::Cito(super::labdati::CitoAct::MenuAsse(k)) => {
                let (items, sel) = super::views::citometria::menu_asse(&self.app, k);
                self.open_menu(items, sel, &Act::Cito(super::labdati::CitoAct::MenuAsse(k)));
            }
            Act::Cito(a) => app.cito_act(a),
            Act::Seq(a) => app.seq_act(a),
            Act::Elet(a) => app.elet_act(a),
            Act::Qp(super::labdati::QpAct::Abbina) => {
                // Il .geojson esportato da QuPath, per il vetrino in evidenza.
                if let Some((i, _)) = app.qp_vetrino() {
                    let vetrino = app.files[i].path.clone();
                    if let Some(g) = plat.pick_files().into_iter().find(|p| crate::qupath::is_geojson(p)) {
                        crate::qupath::abbina(&vetrino, &g);
                        app.loader.request(&vetrino);
                    }
                }
            }
            Act::Qp(a) => app.qp_act(a),
            Act::LabsCercaVia => {
                app.labs_cerca.clear();
                self.ui.edit = Some(Field::LabsCerca);
                self.ui.caret = 0;
            }
            Act::PdfMode(mode) => app.set_pdf_mode(mode, simple),
            Act::MoveFile(i, d) => app.move_file(i, d),
            Act::RowDrag(..) | Act::PageDrag(..) => {}
            Act::PagesRotate(i, dir) => self.app.pages_rotate(i, dir),
            Act::PagesRemove(i) => self.app.pages_remove(i),
            Act::PagesExtract(i) => self.app.pages_extract(i),
            Act::PagesAll(i) => self.app.page_select_all(i),
            Act::PagesReset(i) => self.app.pages_reset(i),
            Act::UndoHere(back) => {
                self.app.undo_here(back);
            }
            Act::PagesFileMenu => {
                let vis = self.app.visible();
                let items = vis.iter().map(|&i| (self.app.files[i].name(), Act::Select(i))).collect();
                let sel = super::views::split_file(&self.app).and_then(|s| vis.iter().position(|&v| v == s));
                self.open_menu(items, sel, &Act::PagesFileMenu);
            }
            Act::StampPick(i, pos) => {
                if let Some(b) = self.app.board(i) {
                    self.app.stamp_page = b.pages[..pos.min(b.pages.len())].iter().filter(|p| !p.2).count();
                    if let Some(b) = self.app.boards.get_mut(&self.app.files[i].path) {
                        b.sel = vec![pos];
                    } else {
                        let mut nb = b.clone();
                        nb.sel = vec![pos];
                        let path = self.app.files[i].path.clone();
                        self.app.boards.insert(path, nb);
                    }
                }
            }
            Act::Cut(i, after) => app.toggle_cut(i, after),
            Act::FormatMenu => {
                let (items, voci, groups) = self.action_items();
                let sel = items.iter().position(|(_, a)| matches!(a, Act::Action(id) if *id == self.app.action));
                self.open_menu(items, sel, &Act::FormatMenu);
                if let Some(m) = self.ui.menu.as_mut() {
                    m.voci = voci;
                    m.groups = groups;
                }
            }
            Act::AddFiles => {
                let files = plat.pick_files();
                self.add_files(files);
            }
            Act::AddFolder => {
                if let Some(dir) = plat.pick_folder("Cartella con i file da convertire") {
                    self.add_files(vec![dir]);
                }
            }
            Act::AddMenu => {
                let items = vec![("Aggiungi file…".to_string(), Act::AddFiles), ("Aggiungi una cartella…".to_string(), Act::AddFolder)];
                self.open_menu(items, None, &Act::AddMenu);
            }
            Act::Remove(i) => app.remove(i),
            Act::RemoveChecked => app.remove_checked(),
            Act::Check(i) => app.toggle_checked(i),
            Act::CheckAll => app.toggle_all(),
            Act::Select(i) => {
                if app.selected != Some(i) {
                    app.selected = Some(i);
                    app.preview_page = 0;
                    app.stamp_page = 0;
                }
            }
            Act::OptSwitch(opt) => {
                if let Some(def) = app.option_defs().into_iter().find(|d| d.opt == opt) {
                    let v = app.values.get(def);
                    app.values.set(def, if v == 0 { 1 } else { 0 });
                }
            }
            Act::OptMenu(opt) => {
                if let Some(def) = app.option_defs().into_iter().find(|d| d.opt == opt) {
                    if let Control::Choice(choices) = def.control {
                        let cur = app.values.get(def);
                        let items = choices.iter().map(|c| (c.label.to_string(), Act::OptPick(opt, c.value))).collect();
                        let sel = choices.iter().position(|c| c.value == cur);
                        self.open_menu(items, sel, &Act::OptMenu(opt));
                        // L'iconcina dell'opzione resta sul pulsante; nel menu, due parole per valore.
                        if let (Some(m), Some(icon)) = (self.ui.menu.as_mut(), super::voci::opzione(opt)) {
                            m.voci = choices.iter().map(|c| Some(super::voci::Voce { label: c.label, hint: super::voci::suggerimento(opt, c.value), ..icon })).collect();
                            m.plain = true;
                        }
                    }
                }
            }
            Act::OptPick(opt, v) => {
                if let Some(def) = app.option_defs().into_iter().find(|d| d.opt == opt) {
                    app.values.set(def, v);
                }
                // Un altro modo di dividere: i tagli della striscia valgono solo per gli intervalli.
                if opt == crate::conversioni::Opt::SplitHow && v != 2 {
                    app.cuts.clear();
                }
            }
            Act::OptSlider(_) | Act::Quality | Act::MediaSeek | Act::MediaVolume | Act::SideGrip | Act::LabRailGrip | Act::LabSideGrip | Act::LabPanMove | Act::LabPanSize(_) | Act::VetPan | Act::VetMappa | Act::LogScroll | Act::ReviewSeek => {}
            Act::MediaSkip(d) => app.media_skip(d),
            Act::MediaPhrase(d) => app.media_phrase(d),
            Act::MediaSpeed(k) => app.set_play_speed(k),
            Act::TrView(v) => app.tr_view = v.min(2),
            Act::ReviewOpen(i) => app.review_open(i),
            Act::ReviewClose => app.review_close(),
            Act::ReviewPlay => app.review_toggle(),
            Act::ReviewSkip(d) => app.review_skip(d),
            Act::ReviewRow(i) => app.review_row_play(i),
            Act::ReviewPick(i) => {
                if let Some(r) = app.review.as_mut() {
                    r.sel = Some(i);
                }
            }
            Act::ReviewFlag(i) => app.review_go_flag(i),
            Act::ReviewFix(i) => {
                if let Some(r) = app.review.as_mut() {
                    r.push_undo();
                    r.fix(i);
                    let at = r.flags.get(i).and_then(|f| f.segs.first().copied());
                    r.sel = at.or(r.sel);
                    r.step_flag(1);
                }
            }
            Act::ReviewDismiss(i) => {
                if let Some(r) = app.review.as_mut() {
                    r.dismissed.insert(i);
                    r.step_flag(1);
                }
            }
            Act::ReviewFixAll => {
                if let Some(r) = app.review.as_mut() {
                    r.push_undo();
                    r.fix_repeats();
                    r.step_flag(1);
                }
            }
            Act::ReviewStep(d) => app.review_step(d),
            Act::ReviewUndo => {
                if let Some(r) = app.review.as_mut() {
                    r.undo();
                }
            }
            Act::ReviewRedo => {
                if let Some(r) = app.review.as_mut() {
                    r.redo();
                }
            }
            Act::ReviewDelete(i) => {
                if let Some(r) = app.review.as_mut() {
                    r.push_undo();
                    if let Some(row) = r.rows.get_mut(i) {
                        row.removed = !row.removed;
                    }
                }
            }
            Act::ReviewFollow => {
                if let Some(r) = app.review.as_mut() {
                    r.follow = !r.follow;
                    r.followed = None;
                }
            }
            Act::ReviewOnly => {
                if let Some(r) = app.review.as_mut() {
                    r.only_flagged = !r.only_flagged;
                }
                self.ui.scroll.insert(Scroll::Review, 0.0);
            }
            Act::ReviewFormat(i) => {
                if let Some(r) = app.review.as_mut() {
                    r.format = i;
                }
            }
            Act::ReviewSave => app.review_save(),
            Act::ReviewTab(t) => {
                if let Some(r) = app.review.as_mut() {
                    r.tab = t.min(2);
                }
            }
            Act::SummaryOpen(i) => app.summary_open(i),
            Act::SummaryStart => app.summary_start(),
            Act::SummaryCancel => app.summary_cancel(),
            Act::SummaryCopy => {
                if let Some(s) = app.review.as_ref().and_then(|r| r.summary_sections()) {
                    plat.copy_text(&s.plain());
                    if let Some(r) = app.review.as_mut() {
                        r.summary_copied = true;
                    }
                }
            }
            Act::SummaryTodo(k) => app.summary_toggle_todo(k),
            Act::SummaryOnTop => {
                if let Some(r) = app.review.as_mut().filter(|r| r.summary.is_some()) {
                    r.summary_on_top = !r.summary_on_top;
                }
            }
            Act::ReviewWriteVoices => {
                if let Some(r) = app.review.as_mut() {
                    r.write_voices = !r.write_voices;
                }
            }
            Act::ReviewSpeakerMenu(row) => {
                let Some(r) = app.review.as_ref() else { return };
                let cur = r.rows.get(row).and_then(|x| x.speaker);
                let mut items: Vec<(String, Act, Swatch)> =
                    (0..r.names.len() as u8).map(|v| (crate::i18n::lit(&r.name(v)), Act::ReviewSpeaker(row, v), Swatch::Color(super::theme::voice(self.theme, v as usize)))).collect();
                items.push(("Voce nuova".to_string(), Act::ReviewSpeaker(row, NEW_VOICE), Swatch::New));
                let sel = cur.map(|v| v as usize);
                self.open_swatch_menu("Chi dice questa frase?", items, sel, &Act::ReviewSpeakerMenu(row));
            }
            Act::ReviewSpeaker(row, v) => {
                if let Some(r) = app.review.as_mut() {
                    r.push_undo();
                    r.set_speaker(row, v);
                    r.sel = Some(row);
                }
            }
            Act::ReviewVoicePlay(v) => {
                if let Some(row) = app.review.as_ref().and_then(|r| r.voice_sample(v)) {
                    app.review_row_play(row);
                }
            }
            Act::ReviewMergeMenu(from) => {
                let Some(r) = app.review.as_ref() else { return };
                let items: Vec<(String, Act, Swatch)> = r
                    .live_voices()
                    .into_iter()
                    .filter(|v| *v != from)
                    .map(|v| (crate::i18n::lit(&r.name(v)), Act::ReviewMerge(from, v), Swatch::Color(super::theme::voice(self.theme, v as usize))))
                    .collect();
                if !items.is_empty() {
                    let title = format!("Unisci «{}» a…", crate::i18n::lit(&r.name(from)));
                    self.open_swatch_menu(&title, items, None, &Act::ReviewMergeMenu(from));
                }
            }
            Act::ReviewMerge(from, into) => {
                if let Some(r) = app.review.as_mut() {
                    r.push_undo();
                    r.merge(from, into);
                }
            }
            Act::VoicesPick(n) => app.transcribe.speakers = n.min(trascrizione::MAX_VOICES as u8),
            Act::VoicesGlossary => {
                app.transcribe.glossario_vet = !app.transcribe.glossario_vet;
                let mut st = crate::read_settings();
                st.glossario_vet = app.transcribe.glossario_vet;
                let _ = crate::settings::write_settings(&st);
            }
            Act::DettTab(vivo) => {
                if vivo {
                    app.dett_apri();
                } else {
                    app.dett.vivo = false;
                }
                self.ui.edit = None;
            }
            Act::DettaOra(referto) => {
                if app.lavori_aperti {
                    app.lavori_aperti = false;
                }
                app.set_lab(super::model::Lab::Trascrivi, simple);
                app.dett_apri();
                app.dett.da_referti = referto;
            }
            Act::DettRegistra => app.dett_registra(),
            Act::DettPausa => app.dett_pausa(),
            Act::DettFine => app.dett_fine(),
            Act::DettVai => app.dett_vai(),
            Act::DettNuovo => app.dett_nuovo(),
            Act::DettRiprendi => app.dett_riprendi(),
            Act::DettButta => app.dett_butta_interrotto(),
            Act::DettParola(id, k) => {
                app.dett_parola(id, k);
                if app.dett.parola.is_some() {
                    self.ui.edit = Some(Field::DettParola);
                    self.ui.caret = app.dett.correzione.chars().count();
                    self.ui.sel_all = true;
                }
            }
            Act::DettCorreggi => {
                app.dett_correggi();
                self.ui.edit = None;
            }
            Act::DettRicorda => app.dett.ricorda = !app.dett.ricorda,
            Act::DettChiudiParola => {
                app.dett.parola = None;
                self.ui.edit = None;
            }
            Act::DettSezione(i) => app.dett_sezione(i),
            Act::DettUscita(k) => {
                let s = &mut app.dett.scelte;
                match k {
                    0 => s.word = !s.word,
                    1 => s.testo = !s.testo,
                    _ => s.audio = !s.audio,
                }
                // Almeno un'uscita resta scelta.
                if !(s.word || s.testo || s.audio) {
                    match k {
                        0 => s.word = true,
                        1 => s.testo = true,
                        _ => s.audio = true,
                    }
                }
                app.dett_scelte();
            }
            Act::DettLingua(i) => {
                app.dett.scelte.lingua = i.min(crate::dettato::LINGUE.len() - 1);
                app.dett_scelte();
            }
            Act::DettRipassata(i) => {
                app.dett.scelte.ripassata = i.min(crate::dettato::RIPASSATE.len() - 1);
                app.dett_scelte();
            }
            Act::DettFormatoAudio(i) => {
                app.dett.scelte.formato_audio = i.min(crate::dettato::FORMATI_AUDIO.len() - 1);
                app.dett_scelte();
            }
            Act::DettTerminiMenu => {
                let items = crate::dettato::TERMINI.iter().enumerate().map(|(i, t)| (crate::i18n::tr_string(t), Act::DettTermini(i))).collect();
                let sel = Some(app.dett.scelte.termini);
                self.open_menu(items, sel, &Act::DettTerminiMenu);
            }
            Act::DettTermini(i) => {
                app.dett.scelte.termini = i.min(crate::dettato::TERMINI.len() - 1);
                app.dett_scelte();
            }
            Act::DettModelloMenu => {
                let items = crate::dettato::MODELLI.iter().enumerate().map(|(i, m)| (crate::i18n::tr_string(m.nome), Act::DettModello(i))).collect();
                let sel = Some(app.dett.scelte.modello);
                self.open_menu(items, sel, &Act::DettModelloMenu);
            }
            Act::DettModello(i) => app.dett_modello(i.min(crate::dettato::MODELLI.len() - 1)),
            Act::DettMicMenu => {
                app.dett.microfoni = crate::dettato::microfoni();
                let mut items = vec![(crate::i18n::tr_string("Quello predefinito del sistema"), Act::DettMic(usize::MAX))];
                items.extend(app.dett.microfoni.iter().enumerate().map(|(i, m)| (crate::i18n::lit(m), Act::DettMic(i))));
                let sel = app.dett.microfoni.iter().position(|m| *m == app.dett.scelte.microfono).map(|i| i + 1).or(Some(0));
                self.open_menu(items, sel, &Act::DettMicMenu);
            }
            Act::DettMic(i) => {
                app.dett.scelte.microfono = app.dett.microfoni.get(i).cloned().unwrap_or_default();
                app.dett_scelte();
                if app.dett.sessione.is_some() {
                    app.dett_avviso("Il microfono nuovo vale dal prossimo dettato");
                }
            }
            Act::DettProva => {
                if app.dett.sessione.is_none() || !app.dett.attivo() {
                    app.dett.prova = if app.dett.prova.is_some() { None } else { Some(crate::dettato::Ascolto::avvia(&app.dett.scelte.microfono, 12)) };
                }
            }
            Act::DettComandi => {
                app.dett.scelte.comandi = !app.dett.scelte.comandi;
                app.dett_scelte();
            }
            Act::DettCursore => {
                app.dett.scelte.cursore = !app.dett.scelte.cursore;
                app.dett_scelte();
            }
            Act::DettPausaAuto => {
                app.dett.scelte.pausa_auto = !app.dett.scelte.pausa_auto;
                app.dett_scelte();
            }
            Act::DettDestMenu => {
                let def = crate::dettato::cartella_predefinita();
                let mut items = vec![(def.display().to_string(), Act::DettDestPredefinita), ("Scegli una cartella…".to_string(), Act::DestPick)];
                if let Some(d) = &app.dest {
                    items.insert(1, (d.display().to_string(), Act::Nothing));
                }
                let sel = Some(if app.dest.is_some() { 1 } else { 0 });
                self.open_menu(items, sel, &Act::DettDestMenu);
            }
            Act::DettDestPredefinita => app.dest = None,
            Act::DettManda(k) => app.dett_manda(k),
            Act::DettApri => {
                if let Some(p) = app.dett.salvati.first() {
                    plat.open_path(p);
                }
            }
            Act::DettDimentica(i) => {
                if let Some(p) = app.dett.mie.get(i).cloned() {
                    if let Ok(m) = crate::dettato::dimentica(&p.giusta) {
                        app.dett.mie = m;
                        app.dett_scelte();
                    }
                }
            }
            Act::CasoApri => app.caso_apri(),
            Act::LabMiniature(on) => app.lab_miniature = on,
            Act::CasoOk => {
                app.caso_conferma();
                self.ui.edit = None;
            }
            Act::CasoTogli => {
                app.caso_togli();
                self.ui.edit = None;
            }
            Act::CasoChiudi => {
                app.caso_aperto = false;
                self.ui.edit = None;
            }
            Act::LavoriApri => {
                app.lavori_aperti = !app.lavori_aperti;
                app.lavori_esportato = None;
                app.caso_aperto = false;
                app.quaderno_copiato = None;
            }
            Act::QuadernoUltimo => {
                if let Some(l) = app.lavori.last() {
                    plat.copy_text(&l.per_quaderno());
                    app.lavoro_appena_copiato = true;
                }
            }
            Act::LavoriEsporta => app.lavori_esporta(),
            Act::Quaderno(i) => {
                if let Some(l) = crate::caso::di_oggi(&app.lavori).get(i) {
                    plat.copy_text(&l.per_quaderno());
                    app.quaderno_copiato = Some(i);
                }
            }
            Act::VoicesGo => app.voices_go(),
            Act::VoicesCancel => app.transcribe.asking = false,
            Act::MediaPlay => app.media_toggle(),
            Act::Edit(field) => {
                // Una correzione si annulla in un colpo solo: l'undo si prende quando si entra nella frase.
                if let (Field::Review(i), Some(r)) = (field, app.review.as_mut()) {
                    if self.ui.edit != Some(field) {
                        r.push_undo();
                    }
                    r.sel = Some(i);
                }
                if let (Field::VoiceName(_), Some(r)) = (field, app.review.as_mut()) {
                    if self.ui.edit != Some(field) {
                        r.push_undo();
                    }
                }
                self.ui.edit = Some(field);
                self.ui.sel_all = false;
                self.ui.caret = self.field_text(field).chars().count();
            }
            Act::FieldCopy | Act::FieldCut | Act::FieldClear | Act::FieldPaste | Act::FieldSelectAll => {
                if let Some(field) = self.ui.edit {
                    let text = self.field_text(field);
                    match act {
                        Act::FieldCopy if !secret(field) => plat.copy_text(&text),
                        Act::FieldCut => {
                            if !secret(field) {
                                plat.copy_text(&text);
                            }
                            self.set_field_text(field, String::new());
                            self.ui.caret = 0;
                        }
                        Act::FieldClear => {
                            self.set_field_text(field, String::new());
                            self.ui.caret = 0;
                        }
                        Act::FieldPaste => {
                            if let Some(t) = plat.paste_text() {
                                self.text_input(&t.replace(['\r', '\n'], " "));
                            }
                        }
                        _ => {
                            self.ui.sel_all = true;
                            self.ui.caret = text.chars().count();
                        }
                    }
                    if !matches!(act, Act::FieldSelectAll) {
                        self.ui.sel_all = false;
                    }
                }
            }
            Act::DestMenu => {
                let mut items = vec![("Accanto all'originale".to_string(), Act::DestSame), ("Scegli una cartella…".to_string(), Act::DestPick)];
                if let Some(d) = &app.dest {
                    items.insert(1, (d.display().to_string(), Act::Nothing));
                }
                let sel = Some(if app.dest.is_some() { 1 } else { 0 });
                self.open_menu(items, sel, &Act::DestMenu);
            }
            Act::DestSame => app.dest = None,
            Act::DestPick => {
                if let Some(dir) = plat.pick_folder("Cartella di destinazione") {
                    app.dest = Some(dir);
                }
            }
            Act::ExistsMenu => {
                let items = EXISTS_CHOICES.iter().enumerate().map(|(i, (l, _))| (l.to_string(), Act::ExistsPick(i))).collect();
                let sel = EXISTS_CHOICES.iter().position(|(_, e)| *e == app.values.exists);
                self.open_menu(items, sel, &Act::ExistsMenu);
                if let Some(m) = self.ui.menu.as_mut() {
                    m.voci = EXISTS_CHOICES.iter().map(|(l, e)| Some(super::voci::Voce { label: l, hint: super::voci::suggerimento_esiste(*e), ..super::voci::esiste() })).collect();
                    m.plain = true;
                }
            }
            Act::ExistsPick(i) => {
                if let Some((_, e)) = EXISTS_CHOICES.get(i) {
                    app.values.exists = *e;
                }
            }
            Act::Start => {
                if self.ui.edit.is_some() {
                    self.ui.edit = None;
                }
                match app.result_path().filter(|_| app.finished()) {
                    Some(p) => plat.open_path(&p),
                    None => app.start(),
                }
            }
            Act::Restart => app.restart(),
            Act::Cancel => app.cancel(),
            Act::Fold(fold) => {
                if !self.ui.open.remove(&fold) {
                    self.ui.open.insert(fold);
                }
            }
            Act::SetSimple(on) => {
                let theme = self.theme;
                self.set_appearance(theme, on);
                let mut s = crate::read_settings();
                s.simple = on;
                let _ = crate::write_settings(&s);
            }
            Act::ResetRecommended => app.reset_recommended(),
            Act::RailToggle => {
                // Cedro 4 Labs: una barra stretta a sole icone perché trascinata torna larga come di base.
                if self.theme.is_labs() && !self.ui.rail_small && self.ui.lab_rail_w.is_some_and(|w| w < views::labs::RAIL_ICONS) {
                    self.ui.lab_rail_w = None;
                    self.ui.rail_small = true;
                }
                self.ui.rail_small = !self.ui.rail_small;
                let mut s = crate::read_settings();
                s.rail_small = self.ui.rail_small;
                let _ = crate::write_settings(&s);
            }
            Act::LabRailPin => {
                self.ui.lab_pin = !self.ui.lab_pin;
                self.ui.lab_rail_hover = None;
                self.lab_salva();
            }
            Act::LabSolo => {
                self.ui.lab_solo = !self.ui.lab_solo;
                self.ui.lab_rail_hover = None;
            }
            Act::LabPanMin => {
                self.ui.lab_pmin = !self.ui.lab_pmin;
                self.lab_salva();
            }
            Act::LabPanDock => {
                self.ui.lab_dock = !self.ui.lab_dock;
                self.ui.lab_pmin = false;
                self.lab_salva();
            }
            Act::LabPanReset => {
                self.ui.lab_float = None;
                self.ui.lab_side_w = None;
                self.ui.lab_pmin = false;
                self.ui.lab_dock = false;
                self.ui.lab_phide = false;
                self.lab_salva();
            }
            Act::LabPanHide => self.ui.lab_phide = true,
            Act::LabPanShow => {
                self.ui.lab_phide = false;
                self.ui.lab_solo = false;
            }
            Act::VetZoom(d) => {
                if let Some(v) = &self.app.vetrino {
                    let r = v.vista.borrow().zona;
                    v.zoom_a(if d > 0 { 1.5 } else { 1.0 / 1.5 }, r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
                }
            }
            Act::VetMag(k) => {
                if let Some(v) = &self.app.vetrino {
                    if let Some(m) = v.misure() {
                        if let Some((_, z)) = views::vetrino_preset(&m).get(k as usize) {
                            v.zoom(*z);
                        }
                    }
                }
            }
            Act::OpenGuide => {
                if self.surface == Surface::Main {
                    self.guida_tasto();
                } else {
                    plat.open_guide();
                }
            }
            Act::OpenSettings => {
                if self.surface == Surface::Main {
                    if self.impostazioni_aperte() {
                        self.chiudi_impostazioni();
                    } else {
                        self.apri_impostazioni();
                    }
                } else {
                    plat.open_settings();
                }
            }
            Act::OpenPath(p) => plat.open_path(&p),
            Act::Minimize => plat.minimize(),
            Act::Maximize => plat.toggle_maximize(),
            Act::Close => plat.close(),
            Act::Step(n) => self.ui.step = n.min(2),
            Act::Next => self.ui.step = (self.ui.step + 1).min(2),
            Act::Back => self.ui.step = self.ui.step.saturating_sub(1),
            Act::LinkAdd(web) => app.add_typed_links(web),
            Act::LinkRemove(web, i) => {
                if !app.busy() {
                    let l = app.links_mut(web);
                    if i < l.items.len() {
                        l.items.remove(i);
                    }
                }
            }
            Act::LinkAudio(web, audio) => app.links_mut(web).set_audio(audio),
            Act::LinkMenu(web, which) => {
                let l = app.links(web);
                let (items, sel): (Vec<(String, Act)>, usize) = match which {
                    LinkMenu::Quality => (l.qualities().iter().enumerate().map(|(i, q)| (q.0.to_string(), Act::LinkPick(web, which, i))).collect(), l.quality),
                    LinkMenu::Format => (l.formats().iter().enumerate().map(|(i, f)| (f.to_uppercase(), Act::LinkPick(web, which, i))).collect(), l.format),
                    LinkMenu::Subtitles => (SUBTITLES.iter().enumerate().map(|(i, s)| (s.0.to_string(), Act::LinkPick(web, which, i))).collect(), l.subtitles),
                };
                self.open_menu(items, Some(sel), &Act::LinkMenu(web, which));
            }
            Act::LinkPick(web, which, i) => {
                let l = app.links_mut(web);
                match which {
                    LinkMenu::Quality => l.quality = i.min(l.qualities().len() - 1),
                    LinkMenu::Format => l.format = i.min(if l.audio { AUDIO_FORMATS.len() } else { VIDEO_FORMATS.len() } - 1),
                    LinkMenu::Subtitles => l.subtitles = i.min(SUBTITLES.len() - 1),
                }
            }
            Act::LinkFlag(web, flag) => {
                let l = app.links_mut(web);
                let slot = match flag {
                    LinkFlag::Thumbnail => &mut l.thumbnail,
                    LinkFlag::Chapters => &mut l.chapters,
                    LinkFlag::Split => &mut l.split_chapters,
                    LinkFlag::Sponsors => &mut l.skip_sponsors,
                    LinkFlag::Normalize => &mut l.normalize,
                    LinkFlag::Playlist => &mut l.playlist,
                    LinkFlag::SkipExisting => &mut l.skip_existing,
                };
                *slot = !*slot;
            }
            Act::LinkDest(web) => {
                if let Some(dir) = plat.pick_folder("Dove salvare i download") {
                    app.links_mut(web).dest = dir;
                }
            }
            Act::CopyLog => {
                let text = match app.activity {
                    Activity::YouTube => app.youtube.log.clone(),
                    Activity::Web => app.web.log.clone(),
                    _ => app
                        .transcribe
                        .log
                        .iter()
                        .map(|l| {
                            let text = match l.speaker {
                                Some(v) => format!("{}: {}", trascrizione::speaker_name(v as usize), l.text),
                                None => l.text.clone(),
                            };
                            if l.key.is_empty() { text } else { format!("{} {text}", l.key) }
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                };
                plat.copy_text(&text);
            }
            Act::TrFormat(word) => app.transcribe.format = if word { trascrizione::Format::Word } else { trascrizione::Format::Text },
            Act::TrModelMenu => {
                let items = trascrizione::MODELS
                    .iter()
                    .enumerate()
                    .map(|(i, m)| (format!("{} · {} · {}", m.name, m.note, trascrizione::size_text(m.megabytes)), Act::TrModel(i)))
                    .collect();
                let sel = Some(app.transcribe.model);
                self.open_menu(items, sel, &Act::TrModelMenu);
            }
            Act::TrModel(i) => app.transcribe.model = i.min(trascrizione::MODELS.len() - 1),
            Act::PagePrev => app.preview_page = app.preview_page.saturating_sub(1),
            Act::PageNext => {
                let max = app.selected.and_then(|i| app.page_count(i)).unwrap_or(1);
                app.preview_page = (app.preview_page + 1).min(max.saturating_sub(1));
            }
            Act::CompactTab(t) => {
                self.ui.compact_tab = t;
                app.activity = match t {
                    1 => Activity::Web,
                    2 => Activity::Transcribe,
                    _ => Activity::Convert,
                };
            }
            Act::OpenFull => plat.open_full(),
            Act::Theme(t) => {
                let simple = self.simple;
                self.request_appearance(t, simple);
            }
            Act::Answer(choice) => app.answer(choice),
            Act::DismissNotice => app.notice = None,
            a @ (Act::FirmaAdd
            | Act::FirmaAddFolder
            | Act::FirmaOpen(_)
            | Act::FirmaRemove(_)
            | Act::FirmaClear
            | Act::FirmaRecent(_)
            | Act::FirmaReport
            | Act::FirmaExtract
            | Act::FirmaSetting(_)
            | Act::FirmaTrust) => self.firma_act(a, plat),
            a @ (Act::FirmaPage(_)
            | Act::FirmaStep(_)
            | Act::FirmaSignAdd
            | Act::FirmaSignAddFolder
            | Act::FirmaSignRemove(_)
            | Act::FirmaScan
            | Act::FirmaDevice(_)
            | Act::FirmaFormat(_)
            | Act::FirmaPlace(_)
            | Act::FirmaBox
            | Act::FirmaBoxPage(_)
            | Act::FirmaMore
            | Act::FirmaDest(_)
            | Act::FirmaExisting(_)
            | Act::FirmaGo
            | Act::FirmaDoneFolder
            | Act::FirmaDoneView
            | Act::FirmaInfoClose
            | Act::FirmaDlg(_)
            | Act::FirmaDlgGo
            | Act::FirmaDlgClose
            | Act::FirmaCertView(_)
            | Act::FirmaCertRevoca(_)
            | Act::FirmaCertSave(_)
            | Act::FirmaOpt(_)
            | Act::FirmaFormatMenu
            | Act::FirmaImageMenu
            | Act::FirmaCornerMenu
            | Act::FirmaDriver
            | Act::FirmaMenuPick(..)) => self.sign_act(a, plat),
            a @ (Act::VwSave
            | Act::VwOpenWith
            | Act::VwPrint
            | Act::VwZoom(_)
            | Act::VwReport
            | Act::VwPanel
            | Act::VwSigner(_)
            | Act::VwTech(_)
            | Act::VwAt(_)
            | Act::VwAtApply
            | Act::VwPage(_)
            | Act::VwRevision(_)
            | Act::VwRevisionOff
            | Act::VwOriginal) => self.viewer_act(a, plat),
            Act::Ed(a) => self.ed_act(a, plat),
        }
    }

    /// File scelti o lasciati sulla «Firma digitale»: uno solo si apre nel visualizzatore, di più si
    /// verificano insieme.
    fn firma_files(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let wake = self.app.wake.clone();
        // Dentro «Firma documenti» i file lasciati si aggiungono a quelli da firmare.
        let su = &mut self.app.firma.sign;
        if su.page == super::firmare::Page::Sign && su.step < 4 && self.app.firma.items.is_empty() {
            if !su.running {
                su.step = 1;
                su.add(paths);
            }
            return;
        }
        // Sull'inizio: quelli già firmati (e le cartelle) si verificano, gli altri si preparano per la firma.
        if su.page == super::firmare::Page::Home && self.app.firma.items.is_empty() {
            let (signed, plain): (Vec<PathBuf>, Vec<PathBuf>) = paths.into_iter().partition(|p| p.is_dir() || super::firmare::is_signed(p));
            if !plain.is_empty() {
                su.start(plain, wake);
            }
            if signed.is_empty() {
                return;
            }
            return self.verify_files(signed);
        }
        self.verify_files(paths)
    }

    fn verify_files(&mut self, paths: Vec<PathBuf>) {
        if paths.len() == 1 && paths[0].is_file() && self.app.firma.items.is_empty() {
            if let Err(e) = super::firma::launch_viewer(&paths[0]) {
                self.notify(&e, true);
            }
            return;
        }
        let wake = self.app.wake.clone();
        self.app.firma.add(paths, wake);
    }

    fn firma_act(&mut self, act: Act, plat: &mut dyn Platform) {
        let wake = self.app.wake.clone();
        match act {
            Act::FirmaAdd => {
                let files = plat.pick_files();
                self.firma_files(files);
            }
            Act::FirmaAddFolder => {
                if let Some(d) = plat.pick_folder("Scegli la cartella con i file firmati") {
                    let before = self.app.firma.items.len();
                    self.app.firma.add(vec![d], wake);
                    if self.app.firma.items.len() == before {
                        self.notify("In quella cartella non ci sono file firmati.", false);
                    }
                }
            }
            Act::FirmaOpen(i) => {
                if let Some(it) = self.app.firma.items.get(i) {
                    if let Err(e) = super::firma::launch_viewer(&it.path.clone()) {
                        self.notify(&e, true);
                    }
                }
            }
            Act::FirmaRemove(i) => {
                if i < self.app.firma.items.len() {
                    self.app.firma.items.remove(i);
                }
            }
            Act::FirmaClear => self.app.firma.items.clear(),
            Act::FirmaRecent(k) => {
                if let Some(r) = self.app.firma.recent.get(k) {
                    let p = r.path.clone();
                    if !p.exists() {
                        self.notify("Il file non c'è più: è stato spostato o cancellato.", true);
                    } else if let Err(e) = super::firma::launch_viewer(&p) {
                        self.notify(&e, true);
                    }
                }
            }
            Act::FirmaReport => {
                let reports: Vec<std::sync::Arc<crate::firma::Report>> = self.app.firma.items.iter().filter_map(|i| i.report.clone()).collect();
                let Some(first) = self.app.firma.items.first().map(|i| i.path.clone()) else { return };
                let refs: Vec<&crate::firma::Report> = reports.iter().map(|r| r.as_ref()).collect();
                match crate::firma::rapporto::pdf(&refs).and_then(|data| super::firma::save_beside(&first, "Rapporto di verifica delle firme.pdf", &data)) {
                    Ok(p) => {
                        self.notify(&format!("Rapporto salvato: {}", p.display()), false);
                        plat.open_path(&p);
                    }
                    Err(e) => self.notify(&e, true),
                }
            }
            Act::FirmaExtract => {
                let mut saved = 0;
                let mut errors = Vec::new();
                for it in &self.app.firma.items {
                    let Some(r) = &it.report else { continue };
                    if r.doc.is_empty() || it.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
                        continue;
                    }
                    match super::firma::save_beside(&it.path, &r.doc_name, &r.doc) {
                        Ok(_) => saved += 1,
                        Err(e) => errors.push(e),
                    }
                }
                if let Some(e) = errors.first() {
                    self.notify(e, true);
                } else if saved == 0 {
                    self.notify("Non c'è nessun documento da estrarre: i PDF firmati sono già il documento.", false);
                } else {
                    let t = if saved == 1 { "Estratto 1 documento, accanto al suo file firmato.".to_string() } else { format!("Estratti {saved} documenti, ognuno accanto al suo file firmato.") };
                    self.notify(&t, false);
                }
            }
            Act::FirmaSetting(k) => {
                let mut s = crate::read_settings();
                match k {
                    0 => s.firma_assoc = !s.firma_assoc,
                    1 => s.firma_pdf = !s.firma_pdf,
                    _ => s.firma_online = !s.firma_online,
                }
                let _ = crate::write_settings(&s);
                self.app.firma.opts = (s.firma_assoc, s.firma_pdf, s.firma_online);
                if k < 2 {
                    if let Err(e) = crate::associa::apply(s.firma_assoc, s.firma_pdf) {
                        self.notify(&e, true);
                    }
                }
            }
            Act::FirmaTrust => self.app.firma.update_trust(wake),
            _ => {}
        }
    }

    /// «Firma documenti», «Chiavetta e certificati» e «Opzioni della firma».
    fn sign_act(&mut self, act: Act, plat: &mut dyn Platform) {
        use super::firmare::Page;
        let wake = self.app.wake.clone();
        match act {
            Act::FirmaPage(k) => {
                let su = &mut self.app.firma.sign;
                match k {
                    0 => su.home(),
                    1 => su.start(Vec::new(), wake),
                    2 => {
                        su.page = Page::Devices;
                        su.info = None;
                        su.dialog = None;
                        if !su.scanned_once {
                            su.scan(wake);
                        }
                    }
                    _ => {
                        su.page = Page::Options;
                        su.s = crate::read_settings();
                    }
                }
                self.ui.edit = None;
                self.ui.scroll.insert(Scroll::FirmaSign, 0.0);
            }
            Act::FirmaStep(n) => {
                let su = &mut self.app.firma.sign;
                if su.running {
                    return;
                }
                let ok = match n {
                    1 => true,
                    2 => !su.files.is_empty(),
                    _ => !su.files.is_empty() && su.can_sign(),
                };
                if ok {
                    if su.step == 4 {
                        su.files.clear();
                    }
                    su.step = n;
                    su.error = None;
                    su.plan();
                    self.ui.edit = if n == 3 { Some(Field::FirmaPin) } else { None };
                    self.ui.caret = su.pin.chars().count();
                    self.ui.scroll.insert(Scroll::FirmaSign, 0.0);
                }
            }
            Act::FirmaSignAdd => {
                let files = plat.pick_files();
                if !files.is_empty() {
                    let su = &mut self.app.firma.sign;
                    if su.page == Page::Sign && su.step < 4 {
                        su.add(files);
                    } else {
                        su.start(files, wake);
                    }
                }
            }
            Act::FirmaSignAddFolder => {
                if let Some(d) = plat.pick_folder("Cartella con i file da firmare") {
                    let su = &mut self.app.firma.sign;
                    let before = su.files.len();
                    su.add(vec![d]);
                    if su.files.len() == before {
                        self.notify("In quella cartella non ci sono file da aggiungere.", false);
                    }
                }
            }
            Act::FirmaSignRemove(i) => self.app.firma.sign.remove(i),
            Act::FirmaScan => self.app.firma.sign.scan(wake),
            Act::FirmaDevice(i) => {
                let su = &mut self.app.firma.sign;
                if i < su.devices.len() && !su.running {
                    su.device = i;
                    su.pin.clear();
                    su.error = None;
                }
            }
            Act::FirmaFormat(k) => {
                let su = &mut self.app.firma.sign;
                su.s.firma_format = k.min(2);
                su.save_settings();
                su.plan();
            }
            Act::FirmaPlace(k) => {
                let su = &mut self.app.firma.sign;
                if k < 2 && !su.s.firma_visible {
                    su.s.firma_visible = true;
                    su.save_settings();
                }
                if k == 1 && su.place != 1 {
                    // Si parte da dove sarebbe andata da sola (sopra le firme che ci sono già), non da
                    // dove era stata trascinata un'altra volta.
                    su.place = 0;
                    if let Some((page, b)) = su.box_frac() {
                        su.box_page = page;
                        su.box_center = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
                    }
                }
                su.place = k.min(2);
            }
            Act::FirmaBox => {}
            Act::FirmaBoxPage(d) => {
                let su = &mut self.app.firma.sign;
                let n = su.first_pdf().map(|p| p.pages.len()).unwrap_or(1).max(1);
                let cur = su.box_page.min(n - 1) as i32;
                su.box_page = (cur + d).clamp(0, n as i32 - 1) as usize;
            }
            Act::FirmaMore => {
                let su = &mut self.app.firma.sign;
                su.more = !su.more;
            }
            Act::FirmaDest(k) => {
                if k == 0 {
                    self.app.firma.sign.s.firma_dir.clear();
                } else if let Some(d) = plat.pick_folder("Dove salvo i file firmati") {
                    self.app.firma.sign.s.firma_dir = d.to_string_lossy().into_owned();
                }
                let su = &mut self.app.firma.sign;
                su.save_settings();
                su.plan();
            }
            Act::FirmaExisting(k) => {
                let su = &mut self.app.firma.sign;
                su.s.firma_existing = k.min(2);
                su.save_settings();
                su.plan();
            }
            Act::FirmaGo => {
                let su = &mut self.app.firma.sign;
                if su.page == Page::Sign && su.step == 3 && !su.running {
                    self.ui.edit = None;
                    su.sign(wake);
                }
            }
            Act::FirmaDoneFolder => {
                if let Some(d) = self.app.firma.sign.files.iter().find(|f| matches!(f.state, super::firmare::State::Done { .. })).and_then(|f| f.out.parent().map(Path::to_path_buf)) {
                    plat.open_path(&d);
                }
            }
            Act::FirmaDoneView => {
                if let Some(p) = self.app.firma.sign.files.iter().find(|f| matches!(f.state, super::firmare::State::Done { .. })).map(|f| f.out.clone()) {
                    if let Err(e) = super::firma::launch_viewer(&p) {
                        self.notify(&e, true);
                    }
                }
            }
            Act::FirmaInfoClose => self.app.firma.sign.info = None,
            Act::FirmaDlg(k) => {
                let su = &mut self.app.firma.sign;
                su.info = None;
                su.dialog = Some(super::firmare::PinDialog { kind: k.min(2), old: String::new(), new: String::new(), again: String::new(), error: None, busy: false });
                self.ui.edit = Some(Field::FirmaDlg(0));
                self.ui.caret = 0;
            }
            Act::FirmaDlgGo => {
                self.ui.edit = None;
                self.app.firma.sign.run_dialog(wake);
            }
            Act::FirmaDlgClose => {
                self.ui.edit = None;
                let su = &mut self.app.firma.sign;
                if !su.dialog.as_ref().is_some_and(|d| d.busy) {
                    su.dialog = None;
                }
            }
            Act::FirmaCertView(k) | Act::FirmaCertSave(k) => {
                let Some(c) = self.app.firma.sign.device().and_then(|d| d.certs.get(k)).cloned() else { return };
                let name = format!("{}.cer", crate::pdfpages::safe_name(&c.cert.subject.person()));
                if matches!(act, Act::FirmaCertSave(_)) {
                    if let Some(dir) = plat.pick_folder("Dove salvo il certificato") {
                        let p = dir.join(&name);
                        match std::fs::write(&p, &c.der) {
                            Ok(()) => self.notify(&format!("Certificato salvato: {}", p.display()), false),
                            Err(e) => self.notify(&format!("Non riesco a salvare il certificato: {e}"), true),
                        }
                    }
                } else {
                    match crate::engine::private_temp_dir("cedro-cert").and_then(|d| {
                        let p = d.join(&name);
                        std::fs::write(&p, &c.der).map(|_| p).map_err(|e| e.to_string())
                    }) {
                        Ok(p) => plat.open_path(&p),
                        Err(e) => self.notify(&format!("Non riesco a mostrare il certificato: {e}"), true),
                    }
                }
            }
            Act::FirmaCertRevoca(k) => self.app.firma.sign.check_revocation(k, wake),
            Act::FirmaOpt(k) => {
                let su = &mut self.app.firma.sign;
                match k {
                    0 => su.s.firma_keep_pin = !su.s.firma_keep_pin,
                    1 => su.s.firma_visible = !su.s.firma_visible,
                    _ => su.s.firma_remind = !su.s.firma_remind,
                }
                su.save_settings();
                su.plan();
            }
            Act::FirmaFormatMenu => {
                let items = ["Automatico: PDF in PDF firmato, gli altri in .p7m", "Tutto in .p7m", "Tutto in PDF firmato"].iter().enumerate().map(|(k, t)| (t.to_string(), Act::FirmaMenuPick(0, k as u8))).collect();
                let sel = Some(self.app.firma.sign.s.firma_format.min(2) as usize);
                self.open_menu(items, sel, &Act::FirmaFormatMenu);
            }
            Act::FirmaImageMenu => {
                let has = !self.app.firma.sign.s.firma_image.trim().is_empty();
                let items = vec![("Niente".to_string(), Act::FirmaMenuPick(1, 0)), ("Scegli un'immagine (PNG o JPG)…".to_string(), Act::FirmaMenuPick(1, 1))];
                self.open_menu(items, Some(has as usize), &Act::FirmaImageMenu);
            }
            Act::FirmaCornerMenu => {
                let items = ["Ultima pagina, in basso a destra", "Ultima pagina, in basso a sinistra", "Prima pagina, in basso a destra"].iter().enumerate().map(|(k, t)| (t.to_string(), Act::FirmaMenuPick(2, k as u8))).collect();
                let sel = Some(self.app.firma.sign.s.firma_corner.min(2) as usize);
                self.open_menu(items, sel, &Act::FirmaCornerMenu);
            }
            Act::FirmaDriver => {
                if self.app.firma.sign.s.firma_driver.trim().is_empty() {
                    let Some(p) = plat.pick_files().into_iter().next() else { return };
                    self.app.firma.sign.s.firma_driver = p.to_string_lossy().into_owned();
                } else {
                    self.app.firma.sign.s.firma_driver.clear();
                }
                let su = &mut self.app.firma.sign;
                su.save_settings();
                su.scan(wake);
            }
            Act::FirmaMenuPick(menu, k) => {
                match (menu, k) {
                    (0, k) => self.app.firma.sign.s.firma_format = k.min(2),
                    (1, 0) => self.app.firma.sign.s.firma_image.clear(),
                    (1, _) => {
                        let Some(p) = plat.pick_files().into_iter().next() else { return };
                        let ok = image::open(&p).is_ok();
                        if !ok {
                            self.notify("Questa non è un'immagine che so leggere: scegli un PNG o un JPG.", true);
                            return;
                        }
                        self.app.firma.sign.s.firma_image = p.to_string_lossy().into_owned();
                    }
                    (_, k) => self.app.firma.sign.s.firma_corner = k.min(2),
                }
                let su = &mut self.app.firma.sign;
                su.save_settings();
                su.plan();
            }
            _ => {}
        }
    }

    fn firma_at_apply(&mut self) {
        let wake = self.app.wake.clone();
        let Some(v) = self.app.firma.viewer.as_mut() else { return };
        match super::firma::parse_day(&v.at_text) {
            Some(t) => {
                v.at_error = false;
                self.ui.edit = None;
                self.app.firma.reverify(crate::firma::At::Custom(t), None, wake);
            }
            None => v.at_error = true,
        }
    }

    fn viewer_act(&mut self, act: Act, plat: &mut dyn Platform) {
        let wake = self.app.wake.clone();
        let Some(v) = self.app.firma.viewer.as_mut() else { return };
        let shown = v.revision.as_ref().map(|r| r.1.clone()).or(v.doc_path.clone());
        match act {
            Act::VwSave => {
                let Some(rep) = v.report.clone() else { return };
                let (name, data): (String, Vec<u8>) = match &v.revision {
                    Some((i, _)) => {
                        let stem = std::path::Path::new(&rep.doc_name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        (format!("{stem} (versione firmata).pdf"), rep.signed_revision(*i).unwrap_or_default().to_vec())
                    }
                    None => (rep.doc_name.clone(), rep.doc.clone()),
                };
                let signed = v.path.clone();
                match super::firma::save_beside(&signed, &name, &data) {
                    Ok(p) => {
                        let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        self.notify(&format!("Salvato «{n}» nella cartella del file firmato."), false);
                    }
                    Err(e) => self.notify(&e, true),
                }
            }
            Act::VwOpenWith => {
                if let Some(p) = shown {
                    plat.open_path(&p);
                }
            }
            Act::VwPrint => {
                if let Some(p) = shown {
                    plat.print_path(&p);
                }
            }
            Act::VwZoom(d) => {
                const STEPS: [f32; 8] = [0.5, 0.67, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0];
                let k = STEPS.iter().position(|z| (z - v.zoom).abs() < 0.01).unwrap_or(3) as i32;
                v.zoom = STEPS[(k + d).clamp(0, STEPS.len() as i32 - 1) as usize];
            }
            Act::VwReport => {
                let Some(rep) = v.report.clone() else { return };
                let stem = v.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let signed = v.path.clone();
                match crate::firma::rapporto::pdf(&[rep.as_ref()]).and_then(|d| super::firma::save_beside(&signed, &format!("{stem} - rapporto di verifica.pdf"), &d)) {
                    Ok(p) => {
                        // Si dice dove sta: se il lettore PDF non parte, il file si ritrova lo stesso.
                        self.notify(&format!("Rapporto salvato: {}", p.display()), false);
                        plat.open_path(&p);
                    }
                    Err(e) => self.notify(&e, true),
                }
            }
            Act::VwPanel => v.panel = !v.panel,
            Act::VwSigner(i) => {
                if !v.open.remove(&i) {
                    v.open.insert(i);
                    // Si porta la pagina sul riquadro della firma visibile.
                    let place = v.report.as_ref().and_then(|r| r.signers.get(i)).and_then(|s| s.place.clone()).filter(|p| p.visible);
                    if let Some(n) = place.as_ref().and_then(|p| p.page) {
                        let n = n.saturating_sub(1) as usize;
                        let changed = v.page != n;
                        v.page = n;
                        // Le misure dell'ultimo disegno: contenuto = pagina + 2 × 28 di margine.
                        let target = match (place.and_then(|p| p.rect), self.scrolls.iter().find(|x| x.1 == Scroll::FirmaDoc)) {
                            (Some(rc), Some((r, _, max))) if *max > 0.0 => {
                                let ph = max + r.3 - 56.0;
                                (28.0 + rc[1] * ph - r.3 * 0.3).clamp(0.0, *max)
                            }
                            _ => 0.0,
                        };
                        if changed || target > 0.0 {
                            self.ui.scroll.insert(Scroll::FirmaDoc, target);
                        }
                    }
                }
            }
            Act::VwTech(i) => {
                if !v.tech.remove(&i) {
                    v.tech.insert(i);
                }
            }
            Act::VwAt(k) => match k {
                0 => {
                    v.at_error = false;
                    self.app.firma.reverify(crate::firma::At::Now, None, wake);
                }
                1 => {
                    v.at_error = false;
                    self.app.firma.reverify(crate::firma::At::Signing, None, wake);
                }
                _ => {
                    if v.at_text.is_empty() {
                        v.at_text = crate::firma::date(crate::firma::now());
                    }
                    let t = v.at_text.chars().count();
                    self.ui.edit = Some(Field::FirmaDate);
                    self.ui.sel_all = true;
                    self.ui.caret = t;
                }
            },
            Act::VwAtApply => self.firma_at_apply(),
            Act::VwPage(i) => {
                v.page = i;
                self.ui.scroll.insert(Scroll::FirmaDoc, 0.0);
            }
            Act::VwRevision(i) => {
                let Some(rep) = v.report.clone() else { return };
                if let Some(data) = rep.signed_revision(i) {
                    let stem = std::path::Path::new(&rep.doc_name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "documento".into());
                    if let Some(p) = super::firma::write_temp(&format!("{stem} (versione firmata).pdf"), data) {
                        v.revision = Some((i, p));
                        v.page = 0;
                        self.ui.scroll.insert(Scroll::FirmaDoc, 0.0);
                    }
                }
            }
            Act::VwRevisionOff => {
                v.revision = None;
                v.page = 0;
            }
            Act::VwOriginal => {
                let files = plat.pick_files();
                let Some(p) = files.into_iter().next() else { return };
                match std::fs::read(&p) {
                    Ok(data) => {
                        let at = self.app.firma.viewer.as_ref().map(|v| v.at).unwrap_or(crate::firma::At::Now);
                        self.app.firma.reverify(at, Some(data), wake);
                    }
                    Err(e) => self.notify(&format!("Non riesco a leggere il file: {e}"), true),
                }
            }
            _ => {}
        }
    }

    /// Il visualizzatore chiede le informazioni, la pagina e le miniature del documento mostrato.
    fn want_viewer(&mut self) {
        let Some(v) = self.app.firma.viewer.as_ref() else { return };
        let Some(path) = v.revision.as_ref().map(|r| r.1.clone()).or(v.doc_path.clone()) else { return };
        let page = v.page;
        self.app.want_media(&path);
        self.app.want_preview(&path, page);
        if crate::engine::kind_of(&path) == crate::engine::Kind::Pdf {
            if let Some(n) = self.app.media_of(&path).and_then(|m| m.pages) {
                self.app.want_page_thumbs(&path, 0..n.min(400));
            }
        }
    }

    fn field_text(&self, field: Field) -> String {
        match field {
            Field::Opt(opt) => self.app.option_defs().into_iter().find(|d| d.opt == opt).map(|d| self.app.values.text(d).to_string()).unwrap_or_default(),
            Field::Link(web) => self.app.links(web).typed.clone(),
            Field::FilePages(i) => self.app.files.get(i).map(|f| f.pages.clone()).unwrap_or_default(),
            Field::Review(i) => self.app.review.as_ref().and_then(|r| r.rows.get(i)).map(|r| r.text.clone()).unwrap_or_default(),
            Field::VoiceName(v) => self.app.review.as_ref().and_then(|r| r.names.get(v as usize)).cloned().unwrap_or_default(),
            Field::ImpCerca => self.ui.imp.as_ref().map(|i| i.query.clone()).unwrap_or_default(),
            Field::GuidaCerca => self.ui.guida.as_ref().map(|g| g.query.clone()).unwrap_or_default(),
            Field::ImpCrediti => self.ui.imp.as_ref().map(|i| i.credits_q.clone()).unwrap_or_default(),
            Field::LabsCerca => self.app.labs_cerca.clone(),
            Field::Webinar(k) => self.app.youtube.webinar.get(k as usize).cloned().unwrap_or_default(),
            Field::Elet(0) => self.app.elet.testo_regione.clone(),
            Field::Elet(1) => self.app.elet.testo_verde.clone(),
            Field::Elet(_) => self.app.elet.testo_giallo.clone(),
            Field::CasoCodice => self.app.caso_bozza.0.clone(),
            Field::DettParola => self.app.dett.correzione.clone(),
            Field::CasoNota => self.app.caso_bozza.1.clone(),
            Field::SegnalaOggetto => self.app.segnala.as_ref().map(|s| s.oggetto.clone()).unwrap_or_default(),
            Field::SegnalaTesto => self.app.segnala.as_ref().map(|s| s.testo.clone()).unwrap_or_default(),
            Field::SegnalaEmail => self.app.segnala.as_ref().map(|s| s.email.clone()).unwrap_or_default(),
            Field::Ed(f) => self.app.ed.as_ref().map(|e| e.field_text(f)).unwrap_or_default(),
            Field::FirmaDate => self.app.firma.viewer.as_ref().map(|v| v.at_text.clone()).unwrap_or_default(),
            Field::FirmaPin => self.app.firma.sign.pin.clone(),
            Field::FirmaReason => self.app.firma.sign.s.firma_reason.clone(),
            Field::FirmaLocation => self.app.firma.sign.s.firma_location.clone(),
            Field::FirmaSuffix => self.app.firma.sign.s.firma_suffix.clone(),
            Field::FirmaDlg(k) => self
                .app
                .firma
                .sign
                .dialog
                .as_ref()
                .map(|d| match k {
                    0 => d.old.clone(),
                    1 => d.new.clone(),
                    _ => d.again.clone(),
                })
                .unwrap_or_default(),
        }
    }

    /// Cambia il testo di un campo e, se è quello in cui si scrive, si ricorda com'era (per Ctrl+Z).
    fn set_field_text(&mut self, field: Field, text: String) {
        if self.ui.edit == Some(field) {
            let old = self.field_text(field);
            if old != text {
                self.remember_field(field, old, &text);
            }
        }
        self.set_field_text_raw(field, text);
    }

    /// Un passo per Ctrl+Z: le lettere scritte (o cancellate) di fila fanno un passo solo, fino a uno spazio o a una
    /// pausa; incollare, svuotare o cambiare più lettere insieme è un passo a sé.
    fn remember_field(&mut self, field: Field, old: String, new: &str) {
        let (a, b) = (old.chars().count(), new.chars().count());
        let small = a.abs_diff(b) == 1;
        let space = |t: &str| t.chars().filter(|c| c.is_whitespace() || matches!(c, '.' | ',' | ';' | ':' | '!' | '?')).count();
        let boundary = b > a && space(new) > space(&old);
        let caret = self.ui.caret.min(a);
        let h = self.ui.field_hist.get_or_insert_with(|| FieldHist { field, undo: Vec::new(), redo: Vec::new(), at: None, small: false });
        if h.field != field {
            *h = FieldHist { field, undo: Vec::new(), redo: Vec::new(), at: None, small: false };
        }
        let recent = h.at.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(1200));
        if !(small && h.small && recent && !boundary) || h.undo.is_empty() {
            h.undo.push((old, caret));
            if h.undo.len() > 200 {
                h.undo.remove(0);
            }
        }
        h.redo.clear();
        h.at = Some(Instant::now());
        h.small = small;
    }

    /// Ctrl+Z (`back`) o Ctrl+Y nel campo in cui si scrive. Vero se c'era qualcosa da annullare o ripetere.
    fn field_undo(&mut self, field: Field, back: bool) -> bool {
        let now = self.field_text(field);
        let Some(h) = self.ui.field_hist.as_mut().filter(|h| h.field == field) else { return false };
        let Some((text, caret)) = (if back { h.undo.pop() } else { h.redo.pop() }) else { return false };
        let here = (now, self.ui.caret);
        if back {
            h.redo.push(here);
        } else {
            h.undo.push(here);
        }
        h.at = None;
        h.small = false;
        let len = text.chars().count();
        self.set_field_text_raw(field, text);
        self.ui.caret = caret.min(len);
        self.ui.sel_all = false;
        true
    }

    fn set_field_text_raw(&mut self, field: Field, text: String) {
        match field {
            Field::LabsCerca => self.app.labs_cerca = text,
            Field::Elet(0) => self.app.elet.testo_regione = text,
            Field::Elet(1) => self.app.elet.testo_verde = text,
            Field::Elet(_) => self.app.elet.testo_giallo = text,
            Field::GuidaCerca => {
                if let Some(g) = self.ui.guida.as_mut() {
                    if g.query != text {
                        g.query = text;
                        self.ui.scroll.insert(Scroll::Guida, 0.0);
                    }
                }
            }
            Field::ImpCerca => {
                // Cambia la ricerca: la pagina riparte dall'inizio (i risultati possono essere pochi).
                if let Some(i) = self.ui.imp.as_mut() {
                    if i.query != text {
                        i.query = text;
                        self.ui.scroll.insert(Scroll::Imp, 0.0);
                    }
                }
            }
            Field::ImpCrediti => {
                if let Some(i) = self.ui.imp.as_mut() {
                    if i.credits_q != text {
                        i.credits_q = text;
                        self.ui.scroll.insert(Scroll::ImpCrediti, 0.0);
                    }
                }
            }
            Field::Opt(opt) => {
                if let Some(def) = self.app.option_defs().into_iter().find(|d| d.opt == opt) {
                    self.app.values.set_text(def, &text);
                }
                if opt == crate::conversioni::Opt::SplitRanges {
                    self.app.ranges_typed();
                }
            }
            Field::Link(web) => self.app.links_mut(web).typed = text,
            Field::Webinar(k) => {
                let l = &mut self.app.youtube;
                if let Some(v) = l.webinar.get_mut(k as usize) {
                    if *v != text {
                        *v = text;
                        l.save_webinar();
                    }
                }
            }
            Field::FilePages(i) => {
                if let Some(f) = self.app.files.get_mut(i) {
                    f.pages = text;
                }
            }
            Field::Review(i) => {
                if let Some(row) = self.app.review.as_mut().and_then(|r| r.rows.get_mut(i)) {
                    row.text = text;
                }
            }
            Field::VoiceName(v) => {
                if let Some(name) = self.app.review.as_mut().and_then(|r| r.names.get_mut(v as usize)) {
                    *name = text;
                }
            }
            Field::CasoCodice => self.app.caso_bozza.0 = text,
            Field::DettParola => self.app.dett.correzione = text,
            Field::CasoNota => self.app.caso_bozza.1 = text,
            Field::SegnalaOggetto | Field::SegnalaTesto | Field::SegnalaEmail => {
                if let Some(s) = self.app.segnala.as_mut() {
                    match field {
                        Field::SegnalaOggetto => s.oggetto = text.chars().take(200).collect(),
                        Field::SegnalaTesto => s.testo = text.chars().take(20_000).collect(),
                        _ => s.email = text.chars().take(200).collect(),
                    }
                }
            }
            Field::Ed(f) => {
                if let Some(ed) = self.app.ed.as_mut() {
                    ed.set_field_text(f, text);
                }
            }
            Field::FirmaDate => {
                if let Some(v) = self.app.firma.viewer.as_mut() {
                    v.at_text = text;
                    v.at_error = false;
                }
            }
            Field::FirmaPin => {
                let su = &mut self.app.firma.sign;
                su.pin = text;
                su.error = None;
            }
            Field::FirmaReason | Field::FirmaLocation | Field::FirmaSuffix => {
                let su = &mut self.app.firma.sign;
                match field {
                    Field::FirmaReason => su.s.firma_reason = text,
                    Field::FirmaLocation => su.s.firma_location = text,
                    _ => su.s.firma_suffix = text.trim().to_string(),
                }
                su.save_settings();
                su.plan();
            }
            Field::FirmaDlg(k) => {
                if let Some(d) = self.app.firma.sign.dialog.as_mut() {
                    match k {
                        0 => d.old = text,
                        1 => d.new = text,
                        _ => d.again = text,
                    }
                    d.error = None;
                }
            }
        }
    }

    /// Cedro 4 Labs, i file sotto l'anteprima: Spazio spunta la riga, Ctrl+A le sceglie tutte, le frecce
    /// passano alla riga prima o dopo (e l'elenco scorre fin lì). Come in Esplora file.
    fn lab_list_key(&mut self, key: Key) -> bool {
        if !self.theme.is_labs() || self.app.caso_aperto || self.app.lavori_aperti || self.app.ed.is_some() {
            return false;
        }
        if matches!(self.app.lab, Lab::Home | Lab::Referti | Lab::Trascrivi) || self.app.activity != Activity::Convert {
            return false;
        }
        // Con il fuoco su un pulsante (Tab), lo Spazio preme il pulsante.
        if key == Key::Space && self.ui.focus_act.as_ref().is_some_and(|a| !matches!(a, Act::Select(_) | Act::Check(_))) {
            return false;
        }
        let vis = self.app.visible();
        let Some(&first) = vis.first() else { return false };
        let cur = self.app.selected.filter(|i| vis.contains(i)).unwrap_or(first);
        let pos = vis.iter().position(|&v| v == cur).unwrap_or(0);
        match key {
            Key::Space => self.app.files[cur].checked = !self.app.files[cur].checked,
            Key::SelectAll => {
                for &i in &vis {
                    self.app.files[i].checked = true;
                }
            }
            Key::Up | Key::Down => {
                let to = if key == Key::Down { (pos + 1).min(vis.len() - 1) } else { pos.saturating_sub(1) };
                if self.app.selected != Some(vis[to]) {
                    self.app.selected = Some(vis[to]);
                    self.app.preview_page = 0;
                    self.app.stamp_page = 0;
                }
                self.lab_list_in_vista(to);
            }
            _ => return false,
        }
        self.animating = true;
        true
    }

    /// Fa scorrere l'elenco dei file di Labs fin dove si vede la riga `pos` (misure del fotogramma di prima).
    fn lab_list_in_vista(&mut self, pos: usize) {
        let Some((r, _, _)) = self.scrolls.iter().find(|(_, w, _)| *w == Scroll::Queue).copied() else { return };
        let rh = crate::ui::views::labs::LIST_ROW;
        let (top, bottom) = (pos as f32 * rh, (pos + 1) as f32 * rh);
        let off = self.ui.scroll(Scroll::Queue);
        let to = if top < off { top } else if bottom > off + r.3 { bottom - r.3 } else { return };
        self.ui.scroll.insert(Scroll::Queue, to.max(0.0));
    }

    /// Un testo scritto (o incollato) nel campo con il cursore.
    pub fn text_input(&mut self, s: &str) {
        // Con la finestrella aperta le lettere non arrivano ai comandi da tastiera che stanno sotto.
        if self.ui.edit.is_none() && self.segnala_aperta() {
            return;
        }
        if self.ui.edit.is_none() && self.lab_tasto(s) {
            return;
        }
        // Su Linux lo Spazio arriva come testo: senza un campo aperto, in Labs spunta la riga dell'elenco.
        if self.ui.edit.is_none() && s == " " {
            self.lab_list_key(Key::Space);
            return;
        }
        let Some(field) = self.ui.edit else { return };
        // Scrivere chiude il menu del tasto destro, come nei campi del sistema.
        self.ui.menu = None;
        if std::mem::take(&mut self.ui.sel_all) {
            self.set_field_text(field, String::new());
            self.ui.caret = 0;
        }
        let mut chars: Vec<char> = self.field_text(field).chars().collect();
        let at = self.ui.caret.min(chars.len());
        // Nel testo che si scrive dentro la pagina (e nei campi a più righe) l'a capo resta.
        let lines = matches!(field, Field::Ed(EdField::Text) | Field::SegnalaTesto) || (matches!(field, Field::Ed(EdField::FieldText)) && self.app.ed.as_ref().and_then(|e| e.field.as_ref()).is_some_and(|f| f.multiline));
        let ins: Vec<char> = s.chars().filter(|c| !c.is_control() || (lines && *c == '\n')).collect();
        let n = ins.len();
        chars.splice(at..at, ins);
        self.ui.caret = at + n;
        self.set_field_text(field, chars.into_iter().collect());
    }

    /// Un tasto. Vero se è stato usato.
    pub fn key(&mut self, key: Key, plat: &mut dyn Platform) -> bool {
        // Tab che chiude un campo passa al comando dopo: non fa sparire i pannelli di Labs.
        let da_campo = self.ui.edit.is_some();
        // Con un menu aperto (anche quello di un campo) le frecce e Esc vanno al menu.
        if let Some(m) = self.ui.menu.as_mut() {
            match key {
                Key::Up | Key::Down => {
                    let n = m.items.len();
                    m.selected = Some(match m.selected {
                        None => 0,
                        Some(cur) if key == Key::Down => (cur + 1).min(n.saturating_sub(1)),
                        Some(cur) => cur.saturating_sub(1),
                    });
                    return true;
                }
                Key::Escape => {
                    self.ui.menu = None;
                    return true;
                }
                _ => {}
            }
        }
        // F1 da ovunque: apre la Guida (o la chiude), anche dentro un campo.
        if key == Key::F1 {
            self.ui.menu = None;
            self.act(Act::OpenGuide, plat);
            return true;
        }
        // «Detta dal vivo»: F9 pausa e riprende, F10 finisce (anche i pedali e i microfoni da dettatura che mandano tasti).
        if matches!(key, Key::F9 | Key::F10) {
            if self.theme.is_labs() && self.app.lab == super::model::Lab::Trascrivi && self.app.dett.vivo && !self.app.lavori_aperti {
                self.ui.edit = None;
                self.app.dett.parola = None;
                if key == Key::F9 {
                    self.app.dett_f9();
                } else {
                    self.app.dett_fine();
                }
                return true;
            }
            return false;
        }
        if key == Key::Escape && self.app.dett.parola.is_some() {
            self.app.dett.parola = None;
            self.ui.edit = None;
            return true;
        }
        if self.app.ed.is_some() && self.ed_key(key) {
            return true;
        }
        if let Some(field) = self.ui.edit {
            if self.ui.sel_all {
                match key {
                    Key::Left | Key::Home => {
                        self.ui.sel_all = false;
                        self.ui.caret = 0;
                        return true;
                    }
                    Key::Right | Key::End => {
                        self.ui.sel_all = false;
                        return true;
                    }
                    Key::Backspace | Key::Delete => {
                        self.ui.sel_all = false;
                        self.set_field_text(field, String::new());
                        self.ui.caret = 0;
                        return true;
                    }
                    _ => {}
                }
            }
            let mut chars: Vec<char> = self.field_text(field).chars().collect();
            let at = self.ui.caret.min(chars.len());
            match key {
                Key::Backspace if at > 0 => {
                    chars.remove(at - 1);
                    self.ui.caret = at - 1;
                }
                Key::Delete if at < chars.len() => {
                    chars.remove(at);
                }
                Key::Left => self.ui.caret = at.saturating_sub(1),
                Key::Right => self.ui.caret = (at + 1).min(chars.len()),
                Key::Home => self.ui.caret = 0,
                Key::End => self.ui.caret = chars.len(),
                Key::Paste => {
                    if let Some(t) = plat.paste_text() {
                        let one_line = if matches!(field, Field::Ed(EdField::Text) | Field::SegnalaTesto) { t.replace("\r\n", "\n").replace('\r', "\n") } else { t.replace(['\r', '\n'], " ") };
                        self.text_input(&one_line);
                    }
                    return true;
                }
                Key::Copy => {
                    if !secret(field) {
                        plat.copy_text(&chars.iter().collect::<String>());
                    }
                    return true;
                }
                Key::SelectAll => {
                    self.ui.caret = chars.len();
                    self.ui.sel_all = true;
                    return true;
                }
                // Dentro un campo Ctrl+Z e Ctrl+Y valgono per quel che si è scritto lì.
                Key::Undo | Key::Redo => {
                    self.field_undo(field, key == Key::Undo);
                    return true;
                }
                // Nel testo della segnalazione Invio va a capo; nell'oggetto passa al testo.
                Key::Enter if field == Field::SegnalaTesto => {
                    chars.insert(at, '\n');
                    self.ui.caret = at + 1;
                }
                Key::Enter if field == Field::SegnalaOggetto => {
                    self.ui.edit = Some(Field::SegnalaTesto);
                    self.ui.caret = self.field_text(Field::SegnalaTesto).chars().count();
                    return true;
                }
                Key::Enter => {
                    self.ui.edit = None;
                    if let Field::Link(web) = field {
                        self.app.add_typed_links(web);
                    }
                    if field == Field::FirmaDate {
                        self.firma_at_apply();
                    }
                    if field == Field::FirmaPin {
                        self.act(Act::FirmaGo, plat);
                    }
                    if matches!(field, Field::FirmaDlg(_)) {
                        self.act(Act::FirmaDlgGo, plat);
                    }
                    if matches!(field, Field::CasoCodice | Field::CasoNota) {
                        self.act(Act::CasoOk, plat);
                    }
                    if field == Field::DettParola {
                        self.act(Act::DettCorreggi, plat);
                    }
                    return true;
                }
                Key::Escape | Key::Tab | Key::ShiftTab => {
                    // Esc in una ricerca delle Impostazioni la svuota subito (e la pagina torna in cima).
                    if key == Key::Escape && matches!(field, Field::ImpCerca | Field::ImpCrediti | Field::LabsCerca | Field::GuidaCerca) && !self.field_text(field).is_empty() {
                        self.set_field_text(field, String::new());
                        self.ui.caret = 0;
                        self.ui.sel_all = false;
                        return true;
                    }
                    self.ui.edit = None;
                    // Nella Guida, Esc sulla ricerca già vuota chiude subito la pagina (non serve un Esc in più).
                    if key == Key::Escape && field == Field::GuidaCerca {
                        self.guida_escape();
                        return true;
                    }
                    if key == Key::Escape {
                        return true;
                    }
                }
                _ => return true,
            }
            if !matches!(key, Key::Tab | Key::ShiftTab) {
                self.set_field_text(field, chars.into_iter().collect());
                return true;
            }
        }
        // La finestrella della segnalazione prende tutti i tasti: Tab gira tra i suoi comandi, Esc la chiude.
        if self.segnala_aperta() {
            match key {
                Key::Escape => {
                    self.segnala_escape(plat);
                    return true;
                }
                Key::Tab | Key::ShiftTab => {}
                Key::Enter | Key::Space => {
                    if let Some(a) = self.ui.focus_act.clone().filter(|a| matches!(a, Act::Segnala(_) | Act::Edit(_))) {
                        self.act(a, plat);
                    }
                    return true;
                }
                _ => return true,
            }
        }
        if key == Key::Escape && self.guida_escape() {
            return true;
        }
        if key == Key::Escape && self.imp_escape() {
            return true;
        }
        // Ctrl+Z e Ctrl+Y fuori dai campi: come le frecce in alto a destra, per quel che si vede (Rivedi, le
        // pagine, i gate, l'elenco dei file).
        if matches!(key, Key::Undo | Key::Redo) && self.ui.edit.is_none() {
            self.app.undo_here(key == Key::Undo);
            return true;
        }
        if self.lab_list_key(key) {
            return true;
        }
        match key {
            Key::Escape => {
                if self.ui.menu.take().is_some() {
                    return true;
                }
                if self.theme.is_labs() && std::mem::take(&mut self.ui.lab_solo) {
                    return true;
                }
                if self.app.ask.is_some() {
                    self.app.answer(crate::engine::ExistsChoice::KeepBoth);
                    return true;
                }
                if std::mem::take(&mut self.app.transcribe.asking) {
                    return true;
                }
                if std::mem::take(&mut self.app.caso_aperto) {
                    return true;
                }
                if self.app.notice.take().is_some() {
                    return true;
                }
                false
            }
            // In Labs, con un file al centro e senza un comando scelto da tastiera, Tab = solo l'immagine (e ritorno).
            Key::Tab if !da_campo && self.theme.is_labs() && self.ui.focus_act.is_none() && self.lab_spazio() => {
                self.ui.lab_solo = !self.ui.lab_solo;
                self.ui.lab_rail_hover = None;
                true
            }
            Key::Tab | Key::ShiftTab => {
                let n = self.focusables.len();
                if n == 0 {
                    return false;
                }
                let cur = self.ui.focus_act.as_ref().and_then(|a| self.focusables.iter().position(|b| b == a));
                let next = match (cur, key) {
                    (None, Key::Tab) => 0,
                    (None, _) => n - 1,
                    (Some(i), Key::Tab) => (i + 1) % n,
                    (Some(i), _) => (i + n - 1) % n,
                };
                self.ui.focus_act = Some(self.focusables[next].clone());
                true
            }
            Key::Enter if self.app.transcribe.asking && !matches!(self.ui.focus_act, Some(Act::VoicesPick(_) | Act::VoicesCancel)) => {
                // Nella finestrella Invio vuol dire Trascrivi.
                self.app.voices_go();
                true
            }
            Key::Enter | Key::Space => {
                if let Some(a) = self.ui.focus_act.clone() {
                    self.act(a, plat);
                    return true;
                }
                false
            }
            Key::Up | Key::Down => {
                if let Some(m) = self.ui.menu.as_mut() {
                    let n = m.items.len();
                    let cur = m.selected.unwrap_or(0);
                    m.selected = Some(if key == Key::Down { (cur + 1).min(n.saturating_sub(1)) } else { cur.saturating_sub(1) });
                    return true;
                }
                false
            }
            Key::Paste => {
                // I file copiati da Esplora file, Dolphin o Nautilus entrano come quelli trascinati; se negli appunti c'è
                // un testo, sono i percorsi dei file scritti uno per riga o i link della scheda giusta.
                let files = plat.paste_files();
                if !files.is_empty() {
                    self.drop_files(files);
                } else if let Some(t) = plat.paste_text() {
                    match self.app.activity {
                        Activity::YouTube | Activity::Web => {
                            let web = self.app.activity == Activity::Web;
                            self.app.links_mut(web).add(&t);
                        }
                        _ => {
                            let paths: Vec<PathBuf> = t.lines().map(|l| PathBuf::from(l.trim().trim_matches('"'))).filter(|p| p.exists()).collect();
                            if !paths.is_empty() {
                                self.drop_files(paths);
                            }
                        }
                    }
                }
                true
            }
            _ => false,
        }
    }

    /// Un menu aperto da tastiera: Invio sceglie la voce evidenziata.
    pub fn menu_enter(&mut self, plat: &mut dyn Platform) -> bool {
        if let Some(m) = self.ui.menu.take() {
            if let Some(a) = m.selected.and_then(|i| m.items.get(i)).map(|it| it.1.clone()) {
                self.act(a, plat);
            }
            return true;
        }
        false
    }

    /// Un avviso da far vedere (per esempio un file che non si apre).
    pub fn notify(&mut self, text: &str, error: bool) {
        self.app.notice = Some(Notice { text: text.into(), error });
    }

    /// Le categorie (per gli host che vogliono sapere dove sono i file).
    pub fn categories() -> &'static [conversioni::Category] {
        CATEGORIES
    }

    pub fn is_open(&self, f: Fold) -> bool {
        self.ui.is_open(f)
    }
}

/// I campi del PIN e del PUK: non si copiano negli appunti.
fn secret(field: Field) -> bool {
    matches!(field, Field::FirmaPin | Field::FirmaDlg(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        clip: String,
        files: Vec<PathBuf>,
    }

    impl Platform for Fake {
        fn pick_files(&mut self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn pick_folder(&mut self, _: &str) -> Option<PathBuf> {
            None
        }
        fn open_path(&mut self, _: &Path) {}
        fn copy_text(&mut self, text: &str) {
            self.clip = text.to_string();
        }
        fn paste_text(&mut self) -> Option<String> {
            (!self.clip.is_empty()).then(|| self.clip.clone())
        }
        fn paste_files(&mut self) -> Vec<PathBuf> {
            self.files.clone()
        }
        fn open_guide(&mut self) {}
        fn open_settings(&mut self) {}
        fn minimize(&mut self) {}
        fn toggle_maximize(&mut self) {}
        fn close(&mut self) {}
        fn open_full(&mut self) {}
    }

    /// Ctrl+V dei file copiati da Esplora file o da Dolphin: negli appunti ci sono i file, non il loro percorso
    /// scritto. Entrano in coda come quelli trascinati; dentro un campo Ctrl+V resta del testo.
    #[test]
    fn ctrl_v_mette_in_coda_i_file_copiati() {
        use super::super::model::Lab;
        let dir = crate::engine::private_temp_dir("cedro-prova-incolla").unwrap();
        let files: Vec<PathBuf> = ["Festa.png", "Mercato.png"].iter().map(|n| dir.join(n)).collect();
        for p in &files {
            image::RgbImage::new(8, 8).save(p).unwrap();
        }
        let mut plat = Fake { files: files.clone(), ..Fake::default() };
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(ThemeId::Cedro, false);
        assert!(s.app.lab == Lab::Home);
        assert!(s.key(Key::Paste, &mut plat));
        assert_eq!(s.app.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), files);
        assert!(s.app.lab == Lab::Converti, "da «Inizio» si va alla pagina del file, come trascinandolo");

        // Gli stessi file come percorsi scritti («Copia come percorso») vanno ancora bene.
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        let mut scritti = Fake { clip: files.iter().map(|p| format!("\"{}\"", p.display())).collect::<Vec<_>>().join("\r\n"), ..Fake::default() };
        assert!(s.key(Key::Paste, &mut scritti));
        assert_eq!(s.app.files.len(), 2);

        // In un campo si incolla il testo, e i file restano fuori.
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(ThemeId::WindowsEssenziale, false);
        s.app.activity = Activity::Web;
        s.ui.edit = Some(Field::Link(true));
        plat.clip = "https://example.org/video".into();
        assert!(s.key(Key::Paste, &mut plat));
        assert_eq!(s.field_text(Field::Link(true)), "https://example.org/video");
        assert!(s.app.files.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// La Guida: F1 apre e chiude; con la ricerca attiva il primo Esc la svuota, il secondo chiude.
    #[test]
    fn guida_f1_ricerca_esc() {
        let mut plat = Fake::default();
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.ui.calm = true;
        let _ = s.render(1440, 920, 1.0);
        s.key(Key::F1, &mut plat);
        assert!(s.guida_aperta());
        let _ = s.render(1440, 920, 1.0);
        s.key(Key::F1, &mut plat);
        assert!(!s.guida_aperta());
        s.act(Act::OpenGuide, &mut plat);
        assert!(s.guida_aperta());
        s.act(Act::Edit(Field::GuidaCerca), &mut plat);
        s.text_input("fcs");
        assert_eq!(s.field_text(Field::GuidaCerca), "fcs");
        s.key(Key::Escape, &mut plat);
        assert!(s.guida_aperta());
        assert!(s.field_text(Field::GuidaCerca).is_empty());
        s.key(Key::Escape, &mut plat);
        assert!(!s.guida_aperta());
    }

    /// Cedro 4 Labs, l'elenco dei file sotto l'anteprima: Spazio spunta la riga in evidenza, Ctrl+A le
    /// sceglie tutte (senza mai toglierle), le frecce passano di riga; il pulsante dice il verbo del comando.
    #[test]
    fn impostazioni_rotella_ricerca_esc() {
        use crate::ui::impostazioni::ImpAct;
        let mut plat = Fake::default();
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.ui.calm = true;
        let _ = s.render(1440, 920, 1.0);
        s.act(Act::OpenSettings, &mut plat);
        assert!(s.impostazioni_aperte());
        let _ = s.render(1440, 920, 1.0);
        s.act(Act::Imp(ImpAct::Nav(8)), &mut plat);
        for _ in 0..3 {
            let _ = s.render(1440, 920, 1.0);
        }
        // La rotella sopra l'elenco dei componenti scorre l'elenco, non la pagina.
        let (r, _, max) = s.scrolls_of(Scroll::ImpCrediti).unwrap_or_else(|| panic!("elenco dei componenti: {:?} imp={}", s.scrolls, s.ui.scroll(Scroll::Imp)));
        assert!(max > 0.0);
        let page = s.ui.scroll(Scroll::Imp);
        assert!(s.wheel(r.0 + r.2 / 2.0, r.1 + r.3 / 2.0, 60.0));
        assert_eq!(s.ui.scroll(Scroll::ImpCrediti), 60.0);
        assert_eq!(s.ui.scroll(Scroll::Imp), page);
        // La ricerca riporta la pagina in cima; Esc nel campo la svuota al primo colpo.
        s.ui.edit = Some(Field::ImpCerca);
        s.set_field_text(Field::ImpCerca, "tema".into());
        assert_eq!(s.ui.scroll(Scroll::Imp), 0.0);
        assert!(s.key(Key::Escape, &mut plat));
        assert!(s.ui.imp.as_ref().unwrap().query.is_empty());
        assert!(s.impostazioni_aperte());
        // Senza modifiche, Esc fuori dai campi chiude la pagina.
        s.ui.edit = None;
        assert!(s.key(Key::Escape, &mut plat));
        assert!(!s.impostazioni_aperte());
    }

    #[test]
    fn labs_elenco_come_esplora_file() {
        let dir = crate::engine::private_temp_dir("cedro-prova-labs-elenco").unwrap();
        let files: Vec<PathBuf> = (1..=3).map(|k| dir.join(format!("vetrino_{k}.png"))).collect();
        for p in &files {
            image::RgbImage::new(8, 8).save(p).unwrap();
        }
        let mut plat = Fake::default();
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(ThemeId::CedroLabs, false);
        s.drop_files(files.clone());
        s.act(Act::Lab(Lab::Immagini), &mut plat);
        let _ = s.render(1400, 900, 1.0);
        let vis = s.app.visible();
        assert_eq!(vis.len(), 3);
        assert!(vis.iter().all(|&i| s.app.files[i].checked));
        s.app.selected = Some(vis[0]);
        // La freccia giù porta alla seconda riga, lo Spazio la toglie dal lavoro.
        assert!(s.key(Key::Down, &mut plat));
        assert_eq!(s.app.selected, Some(vis[1]));
        assert!(s.key(Key::Space, &mut plat));
        assert!(!s.app.files[vis[1]].checked);
        assert_eq!(s.app.targets().len(), 2);
        // Su Linux lo Spazio arriva come testo: fa lo stesso.
        s.text_input(" ");
        assert!(s.app.files[vis[1]].checked);
        s.text_input(" ");
        assert!(crate::ui::views::labs::go_label_labs(&s.app).contains("Salva 2 file in"));
        // Ctrl+A le sceglie tutte, anche se sono già tutte scelte.
        assert!(s.key(Key::SelectAll, &mut plat));
        assert!(s.key(Key::SelectAll, &mut plat));
        assert!(vis.iter().all(|&i| s.app.files[i].checked));
        assert!(s.key(Key::Up, &mut plat));
        assert_eq!(s.app.selected, Some(vis[0]));
        s.act(Act::Lab(Lab::Anonimizza), &mut plat);
        let _ = s.render(1400, 900, 1.0);
        assert!(crate::ui::views::labs::go_label_labs(&s.app).starts_with("Togli i nomi da"));
        // «Miniature» torna alla striscia, «Elenco» alla tabella.
        s.act(Act::LabMiniature(true), &mut plat);
        let _ = s.render(1400, 900, 1.0);
        assert!(s.hits.iter().any(|h| h.act == Act::LabMiniature(false)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// «Firma documenti», «Chiavetta e certificati» e «Opzioni»: si disegnano in tutti i temi, i passi
    /// vanno avanti solo quando possono e il riquadro della firma si trascina. Con CEDRO_UI_SHOTS=cartella
    /// salva le schermate (per confrontarle con l'anteprima approvata).
    #[test]
    fn firma_sign_pages_draw() {
        use crate::firma::pkcs11::{DevCert, DevKind, Device, PinState};
        use super::super::firmare::{Page, State};
        let dir = crate::engine::private_temp_dir("cedro-prova-firma-ui").unwrap();
        let pdf = dir.join("Determina_412_2026.pdf");
        std::fs::write(&pdf, crate::firma::pades_firma::tests::blank_pdf(false)).unwrap();
        let doc = dir.join("Lettera_risposta_prot_8841.txt");
        std::fs::write(&doc, "Gentile signora, in risposta alla sua richiesta…").unwrap();
        let key = p256::ecdsa::SigningKey::from_bytes(&[7u8; 32].into()).unwrap();
        let der = crate::firma::firmare::self_signed("MARIO ROSSI", &key);
        let cert = crate::firma::cert::Cert::parse(&der).unwrap();
        let dev = Device {
            driver: PathBuf::from("libbit4xpki.so"),
            slot: 0,
            kind: DevKind::UsbKey,
            label: "ArubaKey".into(),
            manufacturer: "bit4id".into(),
            model: "Aruba Key".into(),
            serial: "1234".into(),
            reader: "bit4id miniLector".into(),
            certs: vec![DevCert { der, cert, id: vec![1], label: "Firma".into(), has_key: true, signing: true }],
            pin: PinState { min_len: 5, max_len: 8, ..Default::default() },
        };
        let shots = std::env::var_os("CEDRO_UI_SHOTS").map(PathBuf::from);
        let mut plat = Fake::default();
        // Un clic sul controllo, se è disegnato nella finestra (se no è sotto: si fa l'azione).
        let click = |s: &mut Screen, act: &Act, plat: &mut Fake| {
            let _ = s.render(1440, 940, 1.0);
            if !s.hits.iter().any(|h| &h.act == act) {
                // Sotto: si scorre in fondo alla pagina.
                s.ui.scroll.insert(Scroll::FirmaSign, 10_000.0);
                let _ = s.render(1440, 940, 1.0);
                let _ = s.render(1440, 940, 1.0);
            }
            match s.hits.iter().rev().find(|h| &h.act == act).map(|h| h.r) {
                Some(r) if r.1 + r.3 / 2.0 < 930.0 => {
                    let (x, y) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
                    s.pointer_down(x, y);
                    s.pointer_up(x, y, plat);
                }
                Some(_) => s.act(act.clone(), plat),
                None => panic!("non disegnato: {act:?}"),
            }
        };
        for theme in super::super::theme::THEMES {
            let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
            s.request_appearance(theme, false);
            s.app.activity = Activity::Firma;
            let su = &mut s.app.firma.sign;
            su.scanned_once = true;
            su.devices = vec![dev.clone()];
            let shot = |s: &mut Screen, name: &str| {
                let (w, h) = (1440u32, 940u32);
                let p = s.render(w, h, 1.0);
                if let Some(d) = &shots {
                    p.save_png(&d.join(format!("{theme:?}-{name}.png"))).unwrap();
                }
            };
            shot(&mut s, "0-inizio");
            click(&mut s, &Act::FirmaPage(1), &mut plat);
            assert_eq!(s.app.firma.sign.page, Page::Sign);
            // Senza file non si va avanti (il pulsante è spento, e anche l'azione non fa niente).
            s.act(Act::FirmaStep(2), &mut plat);
            assert_eq!(s.app.firma.sign.step, 1);
            s.drop_files(vec![pdf.clone(), doc.clone()]);
            assert_eq!(s.app.firma.sign.files.len(), 2);
            shot(&mut s, "1-file");
            click(&mut s, &Act::FirmaStep(2), &mut plat);
            assert_eq!(s.app.firma.sign.step, 2);
            // Prima che arrivi l'anteprima della pagina si aspetta un poco (la prepara un thread).
            for _ in 0..50 {
                let _ = s.render(1440, 940, 1.0);
                s.pump();
                if s.app.previews.get(&(pdf.clone(), 0)).is_some_and(|i| i.is_some()) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            shot(&mut s, "2-come");
            click(&mut s, &Act::FirmaPlace(1), &mut plat);
            let _ = s.render(1440, 940, 1.0);
            let r = s.hits.iter().find(|h| h.act == Act::FirmaBox).map(|h| h.r).expect("la pagina si trascina");
            s.pointer_down(r.0 + r.2 * 0.3, r.1 + r.3 * 0.2);
            s.pointer_move(r.0 + r.2 * 0.4, r.1 + r.3 * 0.25);
            s.pointer_up(r.0 + r.2 * 0.4, r.1 + r.3 * 0.25, &mut plat);
            let (cx, cy) = s.app.firma.sign.box_center;
            assert!((cx - 0.4).abs() < 0.01 && (cy - 0.25).abs() < 0.01, "{cx} {cy}");
            shot(&mut s, "2-come-trascinata");
            click(&mut s, &Act::FirmaMore, &mut plat);
            shot(&mut s, "2-altre-opzioni");
            click(&mut s, &Act::FirmaStep(3), &mut plat);
            assert_eq!(s.app.firma.sign.step, 3);
            assert_eq!(s.ui.edit, Some(Field::FirmaPin));
            s.text_input("12345");
            assert_eq!(s.app.firma.sign.pin, "12345");
            // Il PIN non va negli appunti.
            s.key(Key::Copy, &mut plat);
            assert!(plat.clip.is_empty());
            shot(&mut s, "3-pin");
            {
                let su = &mut s.app.firma.sign;
                su.pin.clear();
                for f in &mut su.files {
                    f.state = State::Done { at: crate::firma::now(), signers: vec!["MARIO ROSSI".into()] };
                }
                su.step = 4;
            }
            shot(&mut s, "4-fatto");
            click(&mut s, &Act::FirmaPage(0), &mut plat);
            assert!(s.app.firma.sign.files.is_empty());
            click(&mut s, &Act::FirmaPage(2), &mut plat);
            shot(&mut s, "5-chiavetta");
            click(&mut s, &Act::FirmaDlg(0), &mut plat);
            shot(&mut s, "5-cambia-pin");
            click(&mut s, &Act::FirmaDlgClose, &mut plat);
            click(&mut s, &Act::FirmaPage(0), &mut plat);
            click(&mut s, &Act::FirmaPage(3), &mut plat);
            shot(&mut s, "6-opzioni");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Il Cedro di partenza: l'avviso resta sulla pagina che ha fatto il lavoro e, tornando su «PDF»
    /// da «Converti», si ritrova la voce lasciata (Unisci), non quella di partenza.
    #[test]
    fn cedro_pages_keep_their_own_notice_and_pdf_choice() {
        use super::super::model::{Lab, Notice};
        let dir = crate::engine::private_temp_dir("cedro-prova-pagine").unwrap();
        let pdf = dir.join("Circolare.pdf");
        std::fs::write(&pdf, crate::firma::pades_firma::tests::blank_pdf(false)).unwrap();
        let jpg = dir.join("Foto.jpg");
        image::RgbImage::from_pixel(64, 48, image::Rgb([200, 120, 60])).save(&jpg).unwrap();
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(ThemeId::Cedro, false);
        s.drop_files(vec![pdf, jpg]);
        let mut plat = Fake::default();
        s.act(Act::Lab(Lab::Pdf), &mut plat);
        assert_eq!(s.app.kind(), crate::engine::Kind::Pdf);
        s.app.set_action("merge");
        s.app.notice = Some(Notice { text: "Fatto: 2 file.".into(), error: false });
        s.act(Act::Lab(Lab::Converti), &mut plat);
        assert!(s.app.notice.is_none(), "l'avviso non deve seguire sulle altre pagine");
        assert_ne!(s.app.kind(), crate::engine::Kind::Pdf);
        s.act(Act::Lab(Lab::Pdf), &mut plat);
        assert_eq!(s.app.action, "merge");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn centre_of(s: &Screen, act: &Act) -> (f32, f32) {
        let r = s.hits.iter().rev().find(|h| &h.act == act).map(|h| h.r).expect("controllo disegnato");
        (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0)
    }

    fn click(s: &mut Screen, act: &Act, plat: &mut Fake) {
        let (w, h) = s.preferred_size();
        let _ = s.render(w as u32, h as u32, 1.0);
        let (x, y) = centre_of(s, act);
        s.pointer_down(x, y);
        s.pointer_up(x, y, plat);
    }

    fn right(s: &mut Screen, x: f32, y: f32) -> bool {
        let (w, h) = s.preferred_size();
        let _ = s.render(w as u32, h as u32, 1.0);
        s.context_click(x, y)
    }

    #[test]
    fn right_click_menu_in_the_link_field() {
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(ThemeId::WindowsEssenziale, false);
        s.app.activity = Activity::YouTube;
        let mut plat = Fake { clip: "https://vimeo.com/76979871".into(), ..Fake::default() };
        let field = Act::Edit(Field::Link(false));
        let (w, h) = s.preferred_size();
        let _ = s.render(w as u32, h as u32, 1.0);
        let (x, y) = centre_of(&s, &field);
        assert!(right(&mut s, x, y));
        let labels: Vec<&str> = s.ui.menu.as_ref().unwrap().items.iter().map(|i| i.0.as_str()).collect();
        assert_eq!(labels, ["Taglia", "Copia", "Incolla", "Elimina", "Seleziona tutto"]);
        // Incolla: il link di un sito che non è YouTube entra nel campo e poi in coda.
        click(&mut s, &Act::MenuPick(2), &mut plat);
        assert!(s.ui.menu.is_none());
        assert_eq!(s.app.youtube.typed, "https://vimeo.com/76979871");
        s.app.add_typed_links(false);
        assert_eq!(s.app.youtube.items.len(), 1);
        assert!(s.app.youtube.typed.is_empty());

        // Seleziona tutto, poi scrivere sostituisce; Taglia svuota e copia.
        s.app.youtube.typed = "abc".into();
        assert!(right(&mut s, x, y));
        click(&mut s, &Act::MenuPick(4), &mut plat);
        assert!(s.ui.sel_all);
        s.text_input("x");
        assert_eq!(s.app.youtube.typed, "x");
        assert!(right(&mut s, x, y));
        click(&mut s, &Act::MenuPick(0), &mut plat);
        assert_eq!(plat.clip, "x");
        assert!(s.app.youtube.typed.is_empty());

        // Da tastiera: la freccia sceglie la prima voce, Esc chiude il menu e il campo resta attivo.
        assert!(right(&mut s, x, y));
        assert!(s.key(Key::Down, &mut plat));
        assert_eq!(s.ui.menu.as_ref().unwrap().selected, Some(0));
        assert!(s.key(Key::Escape, &mut plat));
        assert!(s.ui.menu.is_none());
        assert_eq!(s.ui.edit, Some(Field::Link(false)));
    }

    #[test]
    fn review_play_keeps_playing_across_frames() {
        use crate::trascrizione::Segment;
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.request_appearance(ThemeId::WindowsEssenziale, false);
        s.app.activity = Activity::Transcribe;
        let segments = vec![Segment { t0: 0, t1: 500, text: "Buongiorno.".into(), speaker: None }, Segment { t0: 600, t1: 1100, text: "Arrivederci.".into(), speaker: None }];
        s.app.review = Some(crate::ui::review::Review::new(Path::new("/tmp/cedro-non-c-e.wav"), 12.0, "it".into(), segments, Vec::new(), None));
        let mut plat = Fake::default();
        // Il tempo di una frase la fa sentire da lì: il lettore resta acceso anche dopo altri fotogrammi.
        click(&mut s, &Act::ReviewRow(1), &mut plat);
        let (w, h) = s.preferred_size();
        let _ = s.render(w as u32, h as u32, 1.0);
        let _ = s.render(w as u32, h as u32, 1.0);
        assert!(s.app.review_playing());
        assert!(s.app.review_position() >= 6.0);
        // Play mette in pausa, e la pausa resta.
        click(&mut s, &Act::ReviewPlay, &mut plat);
        let _ = s.render(w as u32, h as u32, 1.0);
        assert!(!s.app.review_playing());
        assert!(s.app.player.is_some());
    }

    #[test]
    fn a_wrong_link_shows_an_error() {
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.app.activity = Activity::YouTube;
        s.app.youtube.typed = "ciao".into();
        s.app.add_typed_links(false);
        assert!(s.app.youtube.items.is_empty());
        assert!(s.app.notice.as_ref().is_some_and(|n| n.error));
    }

    /// Un link GoToWebinar fa comparire nel pannello i campi nome, cognome ed email (anche in Semplice).
    #[test]
    fn un_link_gotowebinar_chiede_nome_ed_email() {
        for simple in [false, true] {
            let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
            s.app.activity = Activity::YouTube;
            s.simple = simple;
            s.app.youtube.typed = "https://register.gotowebinar.com/recording/4084886197783011336".into();
            s.app.add_typed_links(false);
            assert_eq!(s.app.youtube.items.len(), 1);
            assert!(s.app.youtube.wants_webinar());
            {
                let p = s.render(1440, 940, 1.0);
                if let Some(d) = std::env::var_os("CEDRO_UI_SHOTS") {
                    p.save_png(&PathBuf::from(d).join(format!("gotowebinar-{}.png", if simple { "semplice" } else { "completa" }))).unwrap();
                }
            }
            assert!(s.hits.iter().any(|h| h.act == Act::Edit(Field::Webinar(2))), "manca il campo dell'email");
        }
    }

    /// Prova a mano: `CEDRO_UI_FILES=a.docx:b.xlsx CEDRO_UI_SHOTS=cartella cargo test --lib foto_ufficio -- --ignored`
    /// apre ogni file nella finestra come se fosse trascinato e salva la schermata con la sua anteprima.
    #[test]
    #[ignore]
    fn foto_ufficio() {
        let (Some(files), Some(dir)) = (std::env::var_os("CEDRO_UI_FILES"), std::env::var_os("CEDRO_UI_SHOTS")) else { return };
        let dir = PathBuf::from(dir);
        for f in std::env::split_paths(&files) {
            let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
            s.drop_files(vec![f.clone()]);
            for _ in 0..100 {
                let _ = s.render(1440, 940, 1.0);
                s.pump();
                if s.app.previews.iter().any(|((p, _), i)| p == &f && i.is_some()) || s.app.previews_failed.iter().any(|(p, _)| p == &f) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let _ = s.render(1440, 940, 1.0);
            let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            s.render(1440, 940, 1.0).save_png(&dir.join(format!("{name}.png"))).unwrap();
        }
    }

    #[test]
    fn il_cursore_che_lampeggia_chiede_solo_i_suoi_fotogrammi() {
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.apri_segnala();
        s.text_input("Il vetrino non si apre");
        // Finite le animazioni d'apertura e la ricerca della scheda video in sottofondo (sui server della CI
        // senza scheda può durare qualche secondo) resta solo il cursore nel campo: la finestra deve fermarsi.
        let t = std::time::Instant::now();
        loop {
            let _ = s.render(900, 600, 1.0);
            if !s.animating() {
                break;
            }
            assert!(t.elapsed() < std::time::Duration::from_secs(20), "il cursore da solo non deve tenere la finestra in animazione");
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // Il prossimo fotogramma è chiesto per l'istante in cui il cursore si accende o si spegne (ogni 530 ms).
        let sveglia = s.sveglia.expect("il cursore chiede il fotogramma in cui cambia");
        assert_eq!(sveglia % 530, 0);
        let ora = s.started.elapsed().as_millis() as u64;
        let vuole = s.wants_frame();
        let dopo = s.started.elapsed().as_millis() as u64;
        assert!(vuole == (ora >= sveglia) || vuole == (dopo >= sveglia), "sveglia {sveglia}, ora {ora}");
        std::thread::sleep(std::time::Duration::from_millis(sveglia.saturating_sub(ora) + 10));
        assert!(s.wants_frame(), "al cambio del cursore il fotogramma serve");
    }

    #[test]
    fn durante_un_lavoro_i_fotogrammi_vanno_al_passo_lento() {
        use super::super::model::{Job, JobKind};
        let mut s = Screen::new(Surface::Main, Arc::new(|| {}));
        s.app.job = Some(Job { kind: JobKind::Convert, total: 1, done: 0, failed: 0, cancel: Arc::new(std::sync::atomic::AtomicBool::new(false)), key: Arc::from(""), targets: vec![], part: 0.3, in_corso: Vec::new(), fermabile: false, fermati: 0 });
        let _ = s.render(900, 600, 1.0);
        assert!(s.animating());
        // Appena disegnato: il prossimo aspetta il passo lento, non il timer da 33 ms.
        assert!(!s.wants_frame());
        std::thread::sleep(CALMO + std::time::Duration::from_millis(5));
        assert!(s.wants_frame());
        // Finito il lavoro e ridisegnato, se niente si muove non si ridisegna più.
        s.app.job = None;
        let _ = s.render(900, 600, 1.0);
        std::thread::sleep(CALMO + std::time::Duration::from_millis(5));
        assert_eq!(s.wants_frame(), s.animating());
    }
}
