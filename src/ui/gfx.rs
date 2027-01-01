//! Il disegno dell'interfaccia: un pittore in Rust puro (tiny-skia per le forme, skrifa per i
//! caratteri) che riempie un'immagine RGBA. Windows e Linux la copiano sullo schermo così com'è:
//! le finestre sono uguali sui due sistemi e si possono fotografare anche senza schermo.
//! Le misure sono in unità logiche (1 = un pixel a 100%); `scale` le porta ai pixel veri.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::ui::theme::ThemeId;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tiny_skia::{
    FillRule, FilterQuality, LineCap, LineJoin, Mask, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, StrokeDash, Transform,
};

pub type Rgb = (u8, u8, u8);

/// Il peso di un carattere.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Weight {
    Regular,
    Semibold,
    Bold,
    /// Il carattere con le grazie, solo per il contenuto dei documenti (Georgia su Windows).
    Serif,
    SerifBold,
    /// A larghezza fissa, per l'anteprima dei file di testo (Consolas su Windows).
    Mono,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Un file di carattere già letto, con l'indice dentro le raccolte .ttc.
#[derive(Clone)]
pub struct Face {
    data: Arc<dyn AsRef<[u8]> + Send + Sync>,
    index: u32,
}

impl Face {
    pub fn new(data: Vec<u8>, index: u32) -> Option<Face> {
        Face::from_bytes(Arc::new(data), index)
    }

    /// Un carattere incorporato nel programma: si legge da lì, senza copiarlo in memoria.
    pub fn from_static(data: &'static [u8], index: u32) -> Option<Face> {
        Face::from_bytes(Arc::new(data), index)
    }

    fn from_bytes(data: Arc<dyn AsRef<[u8]> + Send + Sync>, index: u32) -> Option<Face> {
        FontRef::from_index((*data).as_ref(), index).ok()?;
        Some(Face { data, index })
    }

    fn font(&self) -> FontRef<'_> {
        FontRef::from_index((*self.data).as_ref(), self.index).expect("controllato in new")
    }
}

/// Un file di carattere mappato in memoria (Windows): le pagine restano quelle del file, condivise con
/// gli altri programmi e restituibili al sistema, invece di una copia privata di qualche MB.
#[cfg(windows)]
struct Mapped {
    view: windows::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS,
    len: usize,
}

#[cfg(windows)]
unsafe impl Send for Mapped {}
#[cfg(windows)]
unsafe impl Sync for Mapped {}

#[cfg(windows)]
impl AsRef<[u8]> for Mapped {
    fn as_ref(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.view.Value as *const u8, self.len) }
    }
}

#[cfg(windows)]
impl Drop for Mapped {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Memory::UnmapViewOfFile(self.view);
        }
    }
}

#[cfg(windows)]
fn map_file(path: &std::path::Path) -> Option<Mapped> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Memory::{CreateFileMappingW, MapViewOfFile, FILE_MAP_READ, PAGE_READONLY};
    let file = std::fs::File::open(path).ok()?;
    let len = usize::try_from(file.metadata().ok()?.len()).ok().filter(|&l| l > 0)?;
    unsafe {
        let mapping = CreateFileMappingW(HANDLE(file.as_raw_handle()), None, PAGE_READONLY, 0, 0, None).ok()?;
        let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
        // La vista tiene viva la mappatura anche dopo aver chiuso le maniglie.
        let _ = CloseHandle(mapping);
        if view.Value.is_null() {
            return None;
        }
        Some(Mapped { view, len })
    }
}

/// I caratteri dell'interfaccia: Segoe UI su Windows, quello di sistema su Linux; il Titillium
/// incorporato copre i segni che mancano e fa da riserva se non si trova niente.
pub struct Fonts {
    faces: HashMap<Weight, Face>,
    fallback: Face,
}

const TITILLIUM: &[u8] = include_bytes!("../../assets/fonts/TitilliumWeb-Regular.ttf");
const TITILLIUM_BOLD: &[u8] = include_bytes!("../../assets/fonts/TitilliumWeb-Bold.ttf");

fn read_face(path: &std::path::Path, index: u32) -> Option<Face> {
    #[cfg(windows)]
    if let Some(mapped) = map_file(path) {
        return Face::from_bytes(Arc::new(mapped), index);
    }
    Face::new(std::fs::read(path).ok()?, index)
}

#[cfg(target_os = "linux")]
fn fc_match(pattern: &str) -> Option<Face> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}\n%{index}", pattern]).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let mut lines = text.lines();
    let file = lines.next()?;
    let index = lines.next().and_then(|i| i.trim().parse().ok()).unwrap_or(0);
    read_face(std::path::Path::new(file), index)
}

// I font del telefono si caricano solo quando il nome di un file ne richiede i glifi.
#[cfg(target_os="android")]
fn android_fallback(ch:char)->Option<&'static Face> {
    static CYRILLIC:OnceLock<Option<Face>>=OnceLock::new();
    static ARABIC:OnceLock<Option<Face>>=OnceLock::new();
    static CJK:OnceLock<Option<Face>>=OnceLock::new();
    let (cell,names):(&OnceLock<Option<Face>>,&[&str])=match ch as u32 {
        0x0400..=0x052f=>(&CYRILLIC,&["Roboto-Regular.ttf","NotoSans-Regular.ttf"]),
        0x0600..=0x08ff|0xfb50..=0xfdff|0xfe70..=0xfeff=>(&ARABIC,&["NotoNaskhArabic-Regular.ttf","NotoSansArabic-Regular.ttf"]),
        0x2e80..=0x9fff|0xac00..=0xd7af|0xf900..=0xfaff|0xff00..=0xffef|0x20000..=0x3134f=>(&CJK,&["NotoSansCJK-Regular.ttc","NotoSansCJKsc-Regular.otf","NotoSansSC-Regular.otf","DroidSansFallback.ttf"]),
        _=>return None,
    };
    cell.get_or_init(||names.iter().find_map(|name|read_face(&std::path::Path::new("/system/fonts").join(name),0))).as_ref()
}

impl Fonts {
    /// Cerca i caratteri del sistema. `CEDRO_UI_FONTS` (cartella con regular.ttf, semibold.ttf,
    /// bold.ttf, serif.ttf) li impone, per le prove e le fotografie.
    pub fn system() -> Fonts {
        let mut faces = HashMap::new();
        if let Some(dir) = std::env::var_os("CEDRO_UI_FONTS") {
            let dir = std::path::PathBuf::from(dir);
            for (w, name) in [(Weight::Regular, "regular.ttf"), (Weight::Semibold, "semibold.ttf"), (Weight::Bold, "bold.ttf"), (Weight::Serif, "serif.ttf"), (Weight::SerifBold, "serif-bold.ttf"), (Weight::Mono, "mono.ttf")] {
                if let Some(f) = read_face(&dir.join(name), 0) {
                    faces.insert(w, f);
                }
            }
        }
        #[cfg(windows)]
        {
            let fonts = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
            for (w, name) in [(Weight::Regular, "segoeui.ttf"), (Weight::Semibold, "seguisb.ttf"), (Weight::Bold, "segoeuib.ttf"), (Weight::Serif, "georgia.ttf"), (Weight::SerifBold, "georgiab.ttf"), (Weight::Mono, "consola.ttf")] {
                if !faces.contains_key(&w) {
                    if let Some(f) = read_face(&fonts.join(name), 0) {
                        faces.insert(w, f);
                    }
                }
            }
        }
        #[cfg(target_os = "linux")]
        {
            for (w, pattern) in [
                (Weight::Regular, "sans-serif:weight=80"),
                (Weight::Semibold, "sans-serif:weight=180"),
                (Weight::Bold, "sans-serif:weight=200"),
                (Weight::Serif, "serif:weight=80"),
                (Weight::SerifBold, "serif:weight=200"),
                (Weight::Mono, "monospace:weight=80"),
            ] {
                if let std::collections::hash_map::Entry::Vacant(e) = faces.entry(w) {
                    if let Some(f) = fc_match(pattern) {
                        e.insert(f);
                    }
                }
            }
        }
        #[cfg(target_os = "android")]
        {
            // Roboto, il carattere del telefono (Medium per i semigrassetti).
            let dir = std::path::Path::new("/system/fonts");
            for (w, name) in [(Weight::Regular, "Roboto-Regular.ttf"), (Weight::Semibold, "Roboto-Medium.ttf"), (Weight::Bold, "Roboto-Bold.ttf"), (Weight::Serif, "NotoSerif-Regular.ttf"), (Weight::SerifBold, "NotoSerif-Bold.ttf"), (Weight::Mono, "DroidSansMono.ttf")] {
                if !faces.contains_key(&w) {
                    if let Some(f) = read_face(&dir.join(name), 0) {
                        faces.insert(w, f);
                    }
                }
            }
        }
        Fonts::with(faces)
    }

    pub fn with(mut faces: HashMap<Weight, Face>) -> Fonts {
        let regular = Face::from_static(TITILLIUM, 0).expect("Titillium incorporato");
        let bold = Face::from_static(TITILLIUM_BOLD, 0).expect("Titillium incorporato");
        faces.entry(Weight::Regular).or_insert_with(|| regular.clone());
        let base = faces[&Weight::Regular].clone();
        faces.entry(Weight::Bold).or_insert_with(|| if Arc::ptr_eq(&base.data, &regular.data) { bold.clone() } else { base.clone() });
        let strong = faces[&Weight::Bold].clone();
        faces.entry(Weight::Semibold).or_insert_with(|| strong.clone());
        faces.entry(Weight::Serif).or_insert_with(|| base.clone());
        let serif = faces[&Weight::Serif].clone();
        faces.entry(Weight::SerifBold).or_insert_with(|| serif.clone());
        faces.entry(Weight::Mono).or_insert_with(|| base.clone());
        Fonts { faces, fallback: regular }
    }

    /// I caratteri di tutto il processo, letti la prima volta che servono.
    pub fn shared() -> &'static Fonts {
        static FONTS: OnceLock<Fonts> = OnceLock::new();
        FONTS.get_or_init(Fonts::system)
    }

    /// I caratteri del tema Bondeno: Titillium Web (come il sito del Comune), con serif di sistema per le pagine.
    pub fn bondeno() -> &'static Fonts {
        static FONTS: OnceLock<Fonts> = OnceLock::new();
        FONTS.get_or_init(|| Fonts::embedded(TITILLIUM, TITILLIUM_BOLD, TITILLIUM_BOLD))
    }

    /// Una famiglia incorporata (regular, semibold, bold); serif e monospazio restano quelli di sistema.
    fn embedded(regular: &'static [u8], semibold: &'static [u8], bold: &'static [u8]) -> Fonts {
        let system = Fonts::shared();
        let face = |b: &'static [u8]| Face::from_static(b, 0).expect("carattere incorporato");
        let mut faces = HashMap::new();
        faces.insert(Weight::Regular, face(regular));
        faces.insert(Weight::Semibold, face(semibold));
        faces.insert(Weight::Bold, face(bold));
        for w in [Weight::Serif, Weight::SerifBold, Weight::Mono] {
            faces.insert(w, system.faces[&w].clone());
        }
        Fonts::with(faces)
    }

    /// Il carattere di ogni tema: Segoe UI (quello di sistema) per Windows essenziale, uno incorporato per gli altri.
    pub fn for_theme(theme: ThemeId) -> &'static Fonts {
        macro_rules! famiglia {
            ($nome:literal) => {{
                static FONTS: OnceLock<Fonts> = OnceLock::new();
                FONTS.get_or_init(|| {
                    Fonts::embedded(
                        include_bytes!(concat!("../../assets/fonts/tema/", $nome, "-regular.ttf")),
                        include_bytes!(concat!("../../assets/fonts/tema/", $nome, "-semibold.ttf")),
                        include_bytes!(concat!("../../assets/fonts/tema/", $nome, "-bold.ttf")),
                    )
                })
            }};
        }
        match theme {
            ThemeId::WindowsEssenziale | ThemeId::CedroLabs | ThemeId::LabsPulito => Fonts::shared(),
            ThemeId::PercorsoGuidato => famiglia!("atkinson"),
            ThemeId::CedroCompatto | ThemeId::Cedro | ThemeId::CedroNotte | ThemeId::CedroBosco | ThemeId::CedroCarta | ThemeId::CedroPulito => famiglia!("figtree"),
            ThemeId::BancoDiLavoro => famiglia!("plex"),
            ThemeId::DocumentoAlCentro => famiglia!("source"),
            ThemeId::Bondeno => Fonts::bondeno(),
        }
    }

    /// I caratteri del tema in uso adesso (`edizione::tema`).
    pub fn current() -> &'static Fonts {
        Fonts::for_theme(crate::edizione::tema())
    }

    /// Il carattere che disegna `ch` con quel peso, e il suo glifo.
    fn glyph(&self, weight: Weight, ch: char) -> (&Face, GlyphId) {
        let face = &self.faces[&weight];
        if let Some(g) = face.font().charmap().map(ch) {
            return (face, g);
        }
        #[cfg(target_os="android")]
        if let Some(face)=android_fallback(ch) {
            if let Some(g)=face.font().charmap().map(ch){return (face,g);}
        }
        let g = self.fallback.font().charmap().map(ch).unwrap_or(GlyphId::new(0));
        (&self.fallback, g)
    }

    fn advance(&self, face: &Face, gid: GlyphId, px: f32) -> f32 {
        face.font().glyph_metrics(Size::new(px), LocationRef::default()).advance_width(gid).unwrap_or(px * 0.5)
    }

    /// Larghezza del testo, in pixel, alla misura `px`.
    pub fn measure(&self, s: &str, px: f32, weight: Weight) -> f32 {
        s.chars().map(|c| {
            let (face, g) = self.glyph(weight, c);
            self.advance(face, g, px)
        }).sum()
    }

    /// Ascendente e discendente (positivi) del carattere principale.
    pub fn extents(&self, px: f32, weight: Weight) -> (f32, f32) {
        let m = self.faces[&weight].font().metrics(Size::new(px), LocationRef::default());
        (m.ascent, -m.descent)
    }
}

/// La misura vera dei testi: i disegni dicono la misura di progetto, qui diventa più grande per leggere
/// meglio (+2 per i testi, +1 dai titoli di 22 in su, che sono già grandi).
pub fn text_size(size: f32) -> f32 {
    if size < 22.0 { size + 2.0 } else { size + 1.0 }
}

struct PathPen(PathBuilder);

impl OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.quad_to(cx0, -cy0, x, -y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.cubic_to(cx0, -cy0, cx1, -cy1, x, -y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

/// Un glifo già disegnato: copertura 0..255, e dove sta rispetto all'origine della riga.
struct Glyph {
    mask: Vec<u8>,
    w: i32,
    h: i32,
    left: i32,
    top: i32,
}

type GlyphKey = (usize, u32, u32, u8);

fn raster_glyph(face: &Face, gid: GlyphId, px: f32, sub: f32) -> Option<Glyph> {
    let font = face.font();
    let outline = font.outline_glyphs().get(gid)?;
    let mut pen = PathPen(PathBuilder::new());
    outline.draw(DrawSettings::unhinted(Size::new(px), LocationRef::default()), &mut pen).ok()?;
    let path = pen.0.finish()?;
    let b = path.bounds();
    let left = (b.left() + sub).floor() as i32 - 1;
    let top = b.top().floor() as i32 - 1;
    let w = ((b.right() + sub).ceil() as i32 + 1 - left).max(1);
    let h = (b.bottom().ceil() as i32 + 1 - top).max(1);
    let mut pm = Pixmap::new(w as u32, h as u32)?;
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::from_translate(sub - left as f32, -top as f32), None);
    let mask = pm.data().chunks_exact(4).map(|p| p[3]).collect();
    Some(Glyph { mask, w, h, left, top })
}

/// Un'immagine decodificata per le miniature e le anteprime (RGBA non premoltiplicato).
#[derive(Clone)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    punti: Punti,
}

/// I pixel di un'immagine: pronti da disegnare, oppure stretti (JPEG se è tutta piena, deflate se ha trasparenze)
/// per le miniature delle code lunghe. Quelli stretti si riaprono solo quando servono: nella cache del disegno
/// resta comunque la copia già ridotta alla misura della finestra.
#[derive(Clone)]
enum Punti {
    Pronti(Arc<Pixmap>),
    Stretti(Arc<Vec<u8>>, bool),
}

impl Image {
    fn di(pm: Pixmap) -> Image {
        Image { w: pm.width(), h: pm.height(), punti: Punti::Pronti(Arc::new(pm)) }
    }

    /// I pixel premoltiplicati (riaperti se erano stretti; vuoti se non si riaprono, che non succede).
    fn pixmap(&self) -> Arc<Pixmap> {
        match &self.punti {
            Punti::Pronti(pm) => pm.clone(),
            Punti::Stretti(dati, jpeg) => Arc::new(self.riapri(dati, *jpeg).unwrap_or_else(|| Pixmap::new(self.w.max(1), self.h.max(1)).expect("dimensioni valide"))),
        }
    }

    fn riapri(&self, dati: &[u8], jpeg: bool) -> Option<Pixmap> {
        let attesi = self.w as usize * self.h as usize * 4;
        let rgba = if jpeg {
            let o = zune_core::options::DecoderOptions::default().jpeg_set_out_colorspace(zune_core::colorspace::ColorSpace::RGBA);
            zune_jpeg::JpegDecoder::new_with_options(zune_core::bytestream::ZCursor::new(dati), o).decode().ok()?
        } else {
            let mut v = Vec::with_capacity(attesi);
            std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(dati), &mut v).ok()?;
            v
        };
        let mut pm = Pixmap::new(self.w, self.h)?;
        (rgba.len() == attesi).then(|| pm.data_mut().copy_from_slice(&rgba))?;
        Some(pm)
    }

    /// Chi è quest'immagine, per la cache del disegno: l'indirizzo dei suoi pixel (vale finché la si tiene).
    fn chi(&self) -> usize {
        match &self.punti {
            Punti::Pronti(pm) => Arc::as_ptr(pm) as usize,
            Punti::Stretti(dati, _) => Arc::as_ptr(dati) as usize,
        }
    }

    /// Quanta memoria tiene.
    pub fn peso(&self) -> usize {
        match &self.punti {
            Punti::Pronti(pm) => pm.data().len(),
            Punti::Stretti(dati, _) => dati.len(),
        }
    }

    /// La stessa immagine che pesa 10–30 volte meno (a vista uguale): si riapre quando la si disegna.
    pub fn stretta(&self) -> Image {
        let Punti::Pronti(pm) = &self.punti else { return self.clone() };
        let data = pm.data();
        let (Ok(w), Ok(h)) = (u16::try_from(self.w), u16::try_from(self.h)) else { return self.clone() };
        let piena = data.chunks_exact(4).all(|p| p[3] == 255);
        let mut out = Vec::new();
        let fatta = if piena {
            jpeg_encoder::Encoder::new(&mut out, 90).encode(data, w, h, jpeg_encoder::ColorType::Rgba).is_ok()
        } else {
            let mut e = flate2::write::DeflateEncoder::new(&mut out, flate2::Compression::fast());
            std::io::Write::write_all(&mut e, data).and_then(|_| e.finish().map(|_| ())).is_ok()
        };
        if !fatta || out.len() >= data.len() {
            return self.clone();
        }
        out.shrink_to_fit();
        Image { w: self.w, h: self.h, punti: Punti::Stretti(Arc::new(out), piena) }
    }

    pub fn from_rgba(w: u32, h: u32, rgba: &[u8]) -> Option<Image> {
        let mut pm = Pixmap::new(w, h)?;
        for (d, s) in pm.data_mut().chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
            let a = s[3] as u32;
            d[0] = (s[0] as u32 * a / 255) as u8;
            d[1] = (s[1] as u32 * a / 255) as u8;
            d[2] = (s[2] as u32 * a / 255) as u8;
            d[3] = s[3];
        }
        Some(Image::di(pm))
    }

    /// L'immagine ridotta a pochi pixel (la media di ogni riquadro): ingrandita torna una macchia
    /// sfumata dei suoi colori, l'alone dietro il file di Cedro 4 Labs.
    /// Quanto è chiara l'immagine nel complesso, da 0 (nera) a 1 (bianca).
    pub fn luma(&self) -> f32 {
        let (mut sum, mut n) = (0u64, 0u64);
        for p in self.pixmap().data().chunks_exact(4).step_by(((self.w * self.h) as usize / 4096).max(1)) {
            sum += (p[0] as u64 * 3 + p[1] as u64 * 6 + p[2] as u64) / 10;
            n += 1;
        }
        sum as f32 / n.max(1) as f32 / 255.0
    }

    /// L'immagine girata di `quarti` quarti di giro in senso orario (la «Foto per il quaderno» del telefono).
    pub fn girata(&self, quarti: u8) -> Option<Image> {
        let (w, h) = (self.w, self.h);
        let q = quarti % 4;
        if q == 0 {
            return Some(self.clone());
        }
        let (nw, nh) = if q == 2 { (w, h) } else { (h, w) };
        let mio = self.pixmap();
        let src = mio.data();
        let mut pm = Pixmap::new(nw, nh)?;
        for (i, d) in pm.data_mut().chunks_exact_mut(4).enumerate() {
            let (u, v) = (i as u32 % nw, i as u32 / nw);
            let (sx, sy) = match q {
                1 => (v, h - 1 - u),
                2 => (w - 1 - u, h - 1 - v),
                _ => (w - 1 - v, u),
            };
            let o = ((sy * w + sx) * 4) as usize;
            d.copy_from_slice(&src[o..o + 4]);
        }
        Some(Image::di(pm))
    }

    /// Gli stessi colori in pastello, per l'alone del tema pulito: ogni punto al massimo della sua luce, poi `k` di bianco.
    pub fn pastello(&self, k: f32) -> Option<Image> {
        let mio = self.pixmap();
        let mut pm = Pixmap::new(self.w, self.h)?;
        for (d, s) in pm.data_mut().chunks_exact_mut(4).zip(mio.data().chunks_exact(4)) {
            let m = s[0].max(s[1]).max(s[2]) as f32;
            // Un punto quasi nero non ha un colore di cui fidarsi: va verso il bianco.
            let fede = (m / 70.0).min(1.0);
            for c in 0..3 {
                let v = s[c] as f32 / m.max(1.0);
                d[c] = ((1.0 - (1.0 - v) * (1.0 - k) * fede) * 255.0).round() as u8;
            }
            d[3] = 255;
        }
        Some(Image::di(pm))
    }

    pub fn tiny(&self, w: u32, h: u32) -> Option<Image> {
        let (sw, sh) = (self.w.max(1), self.h.max(1));
        let mio = self.pixmap();
        let src = mio.data();
        let mut pm = Pixmap::new(w, h)?;
        for (i, d) in pm.data_mut().chunks_exact_mut(4).enumerate() {
            let (cx, cy) = (i as u32 % w, i as u32 / w);
            let (x0, x1) = (cx * sw / w, ((cx + 1) * sw / w).max(cx * sw / w + 1).min(sw));
            let (y0, y1) = (cy * sh / h, ((cy + 1) * sh / h).max(cy * sh / h + 1).min(sh));
            // Un campione ogni tanto basta: è una macchia, non una miniatura.
            let (stepx, stepy) = (((x1 - x0) / 12).max(1), ((y1 - y0) / 12).max(1));
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            let mut y = y0;
            while y < y1 {
                let mut x = x0;
                while x < x1 {
                    let k = ((y * sw + x) * 4) as usize;
                    r += src[k] as u32;
                    g += src[k + 1] as u32;
                    b += src[k + 2] as u32;
                    n += 1;
                    x += stepx;
                }
                y += stepy;
            }
            let n = n.max(1);
            d.copy_from_slice(&[(r / n) as u8, (g / n) as u8, (b / n) as u8, 255]);
        }
        Some(Image::di(pm))
    }

    /// L'immagine girata di `quarters` quarti di giro in senso orario (le pagine ruotate dei PDF).
    pub fn turned(&self, quarters: i32) -> Image {
        let q = quarters.rem_euclid(4);
        if q == 0 {
            return self.clone();
        }
        let (w, h) = (self.w as usize, self.h as usize);
        let (nw, nh) = if q % 2 == 1 { (h, w) } else { (w, h) };
        let Some(mut pm) = Pixmap::new(nw as u32, nh as u32) else { return self.clone() };
        let mio = self.pixmap();
        let src = mio.data();
        let dst = pm.data_mut();
        for y in 0..h {
            for x in 0..w {
                let (nx, ny) = match q {
                    1 => (h - 1 - y, x),
                    2 => (w - 1 - x, h - 1 - y),
                    _ => (y, w - 1 - x),
                };
                let (s, d) = ((y * w + x) * 4, (ny * nw + nx) * 4);
                dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
            }
        }
        Image::di(pm)
    }

    /// Quello che ha disegnato un pittore, così com'è.
    pub fn from_painter(p: Painter) -> Image {
        Image::di(p.pixmap)
    }
}

/// Uno stemma del Comune di Bondeno pronto da disegnare (decodificato una volta sola), qualunque sia il tema:
/// chi disegna decide se mostrarlo.
pub fn stemma(quale: crate::edizione::Stemma) -> Option<&'static Image> {
    use crate::edizione::{Stemma, CERCHIO, SCRITTA, SCRITTA_RITAGLIO, STEMMA};
    static SOLO: OnceLock<Option<Image>> = OnceLock::new();
    static SCRITTA_: OnceLock<Option<Image>> = OnceLock::new();
    static CERCHIO_: OnceLock<Option<Image>> = OnceLock::new();
    let (cell, png, ritaglio) = match quale {
        Stemma::Solo => (&SOLO, STEMMA, None),
        Stemma::Scritta => (&SCRITTA_, SCRITTA, Some(SCRITTA_RITAGLIO)),
        Stemma::Cerchio => (&CERCHIO_, CERCHIO, None),
    };
    cell.get_or_init(|| {
        let mut rgba = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.to_rgba8();
        if let Some((x, y, lato)) = ritaglio {
            rgba = image::imageops::crop_imm(&rgba, x, y, lato, lato).to_image();
        }
        let (w, h) = rgba.dimensions();
        Image::from_rgba(w, h, rgba.as_raw())
    })
    .as_ref()
}

/// Il simbolo (Cedro o Labs) già alla misura in pixel che serve: si parte dal PNG più vicino sopra quella misura
/// e si riduce una volta sola con Lanczos, così i raggi restano nitidi anche a 20-30 px. Una copia per misura.
fn simbolo_png(labs: bool, px: u32) -> Option<&'static Image> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static CACHE: OnceLock<Mutex<HashMap<(bool, u32), Option<&'static Image>>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
    if let Some(r) = cache.get(&(labs, px)) {
        return *r;
    }
    let fonti = if labs { &crate::edizione::SIMBOLO_LABS } else { &crate::edizione::SIMBOLO };
    let img = (|| {
        let bytes = [32u32, 64, 128, 256].iter().zip(fonti.iter()).find(|(l, _)| **l >= px).map(|(_, b)| *b).unwrap_or(fonti[3]);
        let mut rgba = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
        if rgba.width() != px {
            rgba = image::imageops::resize(&rgba, px, px, image::imageops::FilterType::Lanczos3);
        }
        let (w, h) = rgba.dimensions();
        Image::from_rgba(w, h, rgba.as_raw()).map(|i| &*Box::leak(Box::new(i)))
    })();
    cache.insert((labs, px), img);
    img
}

/// Come un'immagine riempie il suo riquadro.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fit {
    /// Copre tutto il riquadro, tagliando quel che avanza.
    Cover,
    /// Sta tutta dentro, con lo spazio vuoto ai lati.
    Contain,
}

/// Il pittore: disegna in unità logiche su un'immagine in pixel.
pub struct Painter<'a> {
    pub pixmap: Pixmap,
    pub scale: f32,
    fonts: &'a Fonts,
    cache: &'a mut GlyphCache,
    clips: Vec<(Rect, std::rc::Rc<Ritaglio>)>,
    /// Spostamento corrente delle coordinate logiche (per le zone che scorrono).
    pub dx: f32,
    pub dy: f32,
    /// Testi più grandi della misura di progetto (`text_size`): sì sul computer; su Android è la scelta «Caratteri».
    pub larger: bool,
    /// Fattore dei caratteri del sistema Android; resta 1 sul desktop.
    pub text_scale: f32,
    /// Snapshot semantico opzionale: testo intero e bounds visibili in pixel.
    pub accessibility_text: Option<Vec<(String,[f32;4])>>,
}

/// Un ritaglio rettangolare e la sua maschera, grande quanto la finestra: si riempie solo se qualcosa la usa (quasi
/// tutto sta dentro il rettangolo e non ne ha bisogno). Prima ogni ritaglio nuovo ne riempiva una: ridimensionando la
/// finestra o scorrendo una pagina erano decine di MB scritti a ogni fotogramma per niente.
struct Ritaglio {
    r: Rect,
    larga: u32,
    alta: u32,
    maschera: std::cell::OnceCell<Mask>,
}

impl std::ops::Deref for Ritaglio {
    type Target = Mask;
    fn deref(&self) -> &Mask {
        self.maschera.get_or_init(|| {
            let mut m = Mask::new(self.larga, self.alta).expect("maschera");
            m.fill_path(&PathBuilder::from_rect(self.r), FillRule::Winding, false, Transform::identity());
            m
        })
    }
}

/// La maschera del ritaglio solo se serve: se il tracciato (allargato di `margine` pixel) sta tutto dentro
/// il rettangolo del ritaglio, niente maschera. Con la maschera tiny-skia passa a una pipeline molto più lenta.
fn maschera_per<'m>(clips: &'m [(Rect, std::rc::Rc<Ritaglio>)], b: Rect, tf: Transform, margine: f32) -> Option<&'m Mask> {
    let (r, m) = clips.last()?;
    match b.transform(tf) {
        Some(d) if d.left() - margine >= r.left() && d.top() - margine >= r.top() && d.right() + margine <= r.right() && d.bottom() + margine <= r.bottom() => None,
        _ => Some(&***m),
    }
}

/// Un'immagine preparata: quale (indirizzo dei pixel), misura in pixel, raggio in pixel, adattamento.
type ChiaveImg = (usize, u32, u32, u32, bool);

/// Un alone (`Painter::glow`): matrice, raggio, alfa, colore e zona in pixel.
type ChiaveAlone = [u32; 11];

/// L'alfa (0..255, già arrotondato come la pipeline di tiny-skia) di ogni pixel di un alone, nella zona
/// `x0..x1` × `y0..y1`; per ogni riga le colonne dove può non essere zero.
struct MappaAlone {
    larga: usize,
    righe: Vec<(u32, u32)>,
    alfa: Vec<u8>,
}

impl MappaAlone {
    /// I conti di `glow_veloce` per ogni pixel. Le righe sono indipendenti: con un alone grande si dividono
    /// fra più core (sul telefono un alone che scorre con la pagina va rifatto a ogni fotogramma).
    #[allow(clippy::too_many_arguments)]
    fn calcola(ts: &Transform, tv: &[f32], fat: &[[f32; 4]], bia: &[[f32; 4]], (pcx, pcy): (f32, f32), raggio: f32, (x0, y0, x1, y1): (i32, i32, i32, i32)) -> MappaAlone {
        let (larga, alte) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let mut righe = vec![(0u32, 0u32); alte];
        let mut alfa = vec![0u8; larga * alte];
        let len = fat.len();
        let (fa, ba): (Vec<f32>, Vec<f32>) = (fat.iter().map(|f| f[3]).collect(), bia.iter().map(|b| b[3]).collect());
        let riga = |k: usize, out: &mut [u8]| -> (u32, u32) {
            let py = y0 + k as i32;
            let y = py as f32 + 0.5;
            let dy = y - pcy;
            if dy.abs() > raggio {
                return (0, 0);
            }
            let mezza = (raggio * raggio - dy * dy).max(0.0).sqrt();
            let a0 = ((pcx - mezza).floor() as i32 - 1).max(x0);
            let a1 = ((pcx + mezza).ceil() as i32 + 1).min(x1);
            if a1 <= a0 {
                return (0, 0);
            }
            let (ry, ny) = (y * ts.kx + ts.tx, y * ts.sy + ts.ty);
            let ny2 = ny * ny;
            // Il tratto (quante tappe da 1 in poi sono ≤ t): lungo la riga t scende e poi risale, quindi basta
            // spostarlo di poco a ogni pixel invece di rifare il confronto con tutte le tappe.
            let mut idx = 0usize;
            for px in a0..a1 {
                let x = px as f32 + 0.5;
                let nx = x * ts.sx + ry;
                let t = (nx * nx + ny2).sqrt().max(0.0).min(1.0);
                while idx + 1 < len && t >= tv[idx + 1] {
                    idx += 1;
                }
                while idx > 0 && t < tv[idx] {
                    idx -= 1;
                }
                out[(px - x0) as usize] = (((t * fa[idx] + ba[idx]) * 255.0 + 0.5) as u16).min(255) as u8;
            }
            ((a0 - x0) as u32, (a1 - x0) as u32)
        };
        let fili = if larga * alte > 150_000 { std::thread::available_parallelism().map(|n| n.get().min(4)).unwrap_or(1) } else { 1 };
        if fili <= 1 || alte < fili {
            for (k, (out, rg)) in alfa.chunks_mut(larga).zip(righe.iter_mut()).enumerate() {
                *rg = riga(k, out);
            }
        } else {
            let passo = alte.div_ceil(fili);
            std::thread::scope(|sc| {
                for (blocco, (alfe, rgs)) in alfa.chunks_mut(passo * larga).zip(righe.chunks_mut(passo)).enumerate() {
                    let riga = &riga;
                    sc.spawn(move || {
                        for (j, (out, rg)) in alfe.chunks_mut(larga).zip(rgs.iter_mut()).enumerate() {
                            *rg = riga(blocco * passo + j, out);
                        }
                    });
                }
            });
        }
        MappaAlone { larga, righe, alfa }
    }
}

/// Il peso massimo delle immagini preparate tenute fra un fotogramma e l'altro.
const IMMAGINI_MAX_BYTE: usize = 96 << 20;

/// I glifi già disegnati: si tiene fra un fotogramma e l'altro.
#[derive(Default)]
pub struct GlyphCache {
    glyphs: HashMap<GlyphKey, Option<Glyph>>,
    /// Le immagini già ridotte e arrotondate alla misura in cui si disegnano, col fotogramma dell'ultimo uso:
    /// ridimensionarle (bicubico) e prepararne la maschera a ogni fotogramma costava più di tutto il resto.
    /// Con l'originale tenuto vivo: finché la voce c'è, il suo indirizzo non può toccare a un'altra immagine.
    immagini: HashMap<ChiaveImg, (Image, Arc<Pixmap>, u64)>,
    /// Per ogni immagine preparata, riga per riga, il tratto tutto pieno (alfa 255) da copiare in blocco.
    pieni: HashMap<ChiaveImg, Arc<Vec<(u32, u32)>>>,
    /// Le maschere dei ritagli rettangolari (una per rettangolo e misura della finestra), riusate fra i fotogrammi.
    maschere: HashMap<(i32, i32, i32, i32, u32, u32), (std::rc::Rc<Ritaglio>, u64)>,
    /// Gli aloni fermi (vedi `Painter::glow_veloce`), con il fotogramma dell'ultimo uso.
    aloni: HashMap<ChiaveAlone, (Arc<MappaAlone>, u64)>,
    /// Gli aloni calcolati e non tenuti, col fotogramma: se uno torna uguale al fotogramma dopo, è fermo e si tiene.
    aloni_visti: HashMap<ChiaveAlone, u64>,
    fotogramma: u64,
    /// La scala dei glifi tenuti.
    scale: f32,
    /// Il foglio del fotogramma prima, da riusare (`Painter::new_riusando`): un foglio nuovo di 10 MB costa
    /// soprattutto la prima scrittura di ogni pagina di memoria, qualche millisecondo a fotogramma sul telefono.
    tela: Option<Pixmap>,
}

impl GlyphCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Da chiamare prima di disegnare a `scale`: a ogni nuova scala (finestra stretta che si ridimensiona,
    /// DPI) nasce una serie nuova di glifi e quelle vecchie non servono più, quindi si ricomincia da capo.
    /// Un tetto largo copre il resto (cambi di tema). Si riempie di nuovo in un fotogramma.
    pub fn trim(&mut self, scale: f32) {
        if self.scale != scale || self.glyphs.len() > 20_000 {
            self.glyphs.clear();
            self.scale = scale;
        }
    }

    /// Restituisce il foglio di un fotogramma finito, per il prossimo `Painter::new_riusando`.
    pub fn ricicla(&mut self, pm: Pixmap) {
        self.tela = Some(pm);
    }

    /// A ogni fotogramma: si dimenticano le immagini e le maschere non usate da un po'.
    fn nuovo_fotogramma(&mut self) {
        self.fotogramma += 1;
        let f = self.fotogramma;
        // Anche a peso: ogni misura nuova (finestra che si ridimensiona, zoom, pagine sfogliate) è una voce
        // fino a 16 MB, e sotto le 48 voci restavano tutte, centinaia di MB mai restituiti.
        let peso = |m: &HashMap<ChiaveImg, (Image, Arc<Pixmap>, u64)>| m.values().map(|(_, pm, _)| pm.data().len()).sum::<usize>();
        if self.immagini.len() > 48 || peso(&self.immagini) > IMMAGINI_MAX_BYTE {
            self.immagini.retain(|_, (_, _, u)| f - *u < 30);
            if peso(&self.immagini) > IMMAGINI_MAX_BYTE {
                self.immagini.retain(|_, (_, _, u)| f - *u <= 1);
            }
        }
        let tenute = &self.immagini;
        self.pieni.retain(|k, _| tenute.contains_key(k));
        // Gli aloni pesano circa un byte per pixel della loro zona: pochi, e solo quelli usati di recente.
        self.aloni.retain(|_, (_, u)| f - *u < 30);
        if self.aloni.len() > 6 {
            self.aloni.retain(|_, (_, u)| f - *u <= 1);
        }
        self.aloni_visti.retain(|_, u| f - *u <= 1);
        // Le maschere sono grandi quanto la finestra: ridimensionandola ne nasce una serie a ogni misura.
        let peso_m = |m: &HashMap<(i32, i32, i32, i32, u32, u32), (std::rc::Rc<Ritaglio>, u64)>| m.values().filter_map(|(mk, _)| mk.maschera.get()).map(|mk| mk.data().len()).sum::<usize>();
        if self.maschere.len() > 16 {
            self.maschere.retain(|_, (_, u)| f - *u < 30);
            if peso_m(&self.maschere) > IMMAGINI_MAX_BYTE {
                self.maschere.retain(|_, (_, u)| f - *u <= 1);
            }
        }
    }
}

/// Il bagliore tondo (sfumatura radiale a 9 tappe) su `pm`, con la trasformazione `tf`.
fn bagliore(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Rgb, a: f32, tf: Transform, m: Option<&Mask>) {
    let stop = |t: f32, k: f32| tiny_skia::GradientStop::new(t, tiny_skia::Color::from_rgba(c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0, (a * k).clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::TRANSPARENT));
    // Una curva morbida (più tappe): senza, si vedrebbe il cerchio dove il colore finisce.
    let stops = (0..=8).map(|i| { let t = i as f32 / 8.0; let k = 1.0 - t * t * (3.0 - 2.0 * t); stop(t, k * k) }).collect();
    let centre = tiny_skia::Point::from_xy(cx, cy);
    let Some(shader) = tiny_skia::RadialGradient::new(centre, 0.0, centre, r.max(0.1), stops, tiny_skia::SpreadMode::Pad, Transform::identity()) else { return };
    if let Some(p) = PathBuilder::from_circle(cx, cy, r.max(0.1)) {
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        pm.fill_path(&p, &paint, FillRule::Winding, tf, m);
    }
}

fn color(c: Rgb, a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c.0, c.1, c.2, (a.clamp(0.0, 1.0) * 255.0).round() as u8);
    p.anti_alias = true;
    p
}

/// L'immagine pronta da copiare: scalata a `dw`×`dh` pixel (`Cover` ritagliata al centro, `Contain` centrata
/// con il vuoto ai lati) e con gli angoli arrotondati di raggio `r` pixel. Si scala con pic-scale (separabile, SIMD,
/// più thread, e quando rimpicciolisce il filtro si allarga invece di saltare dei pixel) e non con il disegno di
/// tiny-skia punto per punto: le sei immagini della pagina iniziale di Cedro pesavano più di 200 ms sul primo
/// fotogramma e su ogni fotogramma mentre si ridimensiona la finestra (ogni misura nuova si rifà da capo).
fn immagine_scalata(img: &Image, dw: u32, dh: u32, r: f32, fit: Fit) -> Option<Pixmap> {
    let (iw, ih) = (img.w as f32, img.h as f32);
    let k = match fit {
        Fit::Cover => (dw as f32 / iw).max(dh as f32 / ih),
        Fit::Contain => (dw as f32 / iw).min(dh as f32 / ih),
    };
    // Un pixel in più dove serve perché l'avanzo sia pari: così la scalata resta centrata sul pixel intero, senza
    // mezzo pixel di spostamento.
    let pari = |s: u32, d: u32| if d.abs_diff(s) % 2 == 1 { s + 1 } else { s };
    let (sw, sh) = (pari(((iw * k).round() as u32).max(1), dw), pari(((ih * k).round() as u32).max(1), dh));
    let scalata = crate::imgfmt::scala_premoltiplicata(img.pixmap().data(), img.w, img.h, sw, sh)?;
    let mut pm = Pixmap::new(dw, dh)?;
    let mut mask = Mask::new(dw, dh)?;
    if let Some(path) = rrect_path(0.0, 0.0, dw as f32, dh as f32, r) {
        mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
    }
    // Dove cade la scalata nel riquadro: con `Cover` sporge (spostamento negativo), con `Contain` resta dentro.
    let (ox, oy) = ((dw as i64 - sw as i64) / 2, (dh as i64 - sh as i64) / 2);
    let (x0, x1) = (ox.max(0) as usize, (ox + sw as i64).min(dw as i64).max(0) as usize);
    let (dwu, swu) = (dw as usize, sw as usize);
    let (m, d) = (mask.data(), pm.data_mut());
    for y in (oy.max(0) as usize)..((oy + sh as i64).min(dh as i64).max(0) as usize) {
        let sy = (y as i64 - oy) as usize;
        for x in x0..x1 {
            let k = m[y * dwu + x] as u32;
            if k == 0 {
                continue;
            }
            let so = (sy * swu + (x as i64 - ox) as usize) * 4;
            let o = (y * dwu + x) * 4;
            let sp = &scalata[so..so + 4];
            if k == 255 {
                d[o..o + 4].copy_from_slice(sp);
            } else {
                for i in 0..4 {
                    d[o + i] = ((sp[i] as u32 * k + 127) / 255) as u8;
                }
            }
        }
    }
    Some(pm)
}

/// `img` stirata sul rettangolo `dest` (in pixel del foglio), solo dove cade `area`: la stessa interpolazione fra i
/// quattro punti vicini di tiny-skia, ma con i numeri interi e le colonne contate una volta sola. Un vetrino a tutta
/// finestra sono due milioni di pixel a fotogramma mentre lo si trascina. Falso se i bordi di `area` non cadono sui
/// pixel interi (lì serve la sfumatura del bordo di tiny-skia).
fn stira(foglio: &mut Pixmap, img: &Pixmap, dest: Rect, area: Rect) -> bool {
    let intero = |v: f32| (v - v.round()).abs() < 0.01;
    if ![area.left(), area.top(), area.right(), area.bottom()].into_iter().all(intero) {
        return false;
    }
    let (x0, y0, x1, y1) = (area.left().round() as usize, area.top().round() as usize, area.right().round() as usize, area.bottom().round() as usize);
    let (iw, ih) = (img.width() as usize, img.height() as usize);
    let pw = foglio.width() as usize;
    if x1 > pw || y1 > foglio.height() as usize || dest.width() <= 0.0 || dest.height() <= 0.0 {
        return false;
    }
    // Per ogni colonna (o riga) i due punti dell'immagine fra cui cade e quanto pesa il secondo (0..=256).
    let vicini = |da: usize, a: usize, inizio: f32, lungo: f32, n: usize| -> Vec<(u32, u32, u32)> {
        let passo = n as f64 / lungo as f64;
        (da..a)
            .map(|p| {
                let u = (p as f64 + 0.5 - inizio as f64) * passo - 0.5;
                let base = u.floor();
                let dentro = |v: f64| v.clamp(0.0, (n - 1) as f64) as u32;
                (dentro(base), dentro(base + 1.0), ((u - base) * 256.0).round() as u32)
            })
            .collect()
    };
    let colonne = vicini(x0, x1, dest.left(), dest.width(), iw);
    let righe = vicini(y0, y1, dest.top(), dest.height(), ih);
    let (src, _) = img.data().as_chunks::<4>();
    let (dst, _) = foglio.data_mut().as_chunks_mut::<4>();
    let largo = x1.saturating_sub(x0);
    // Prima ogni riga dell'immagine si stira in largo (serve a più righe del foglio: si tengono le ultime due), poi
    // le due righe vicine si mescolano in alto.
    let vuota = || (u32::MAX, false, vec![[0u8; 4]; largo]);
    // A grandezza naturale le colonne sono già quelle.
    let uno = colonne.iter().zip(colonne.first().map_or(0, |c| c.0)..).all(|(c, x)| c.2 == 0 && c.0 == x);
    let mut tenute = [vuota(), vuota()];
    let mut mista = vec![[0u8; 4]; largo];
    for (y, &(r0, r1, fy)) in (y0..y1).zip(&righe) {
        if tenute[0].0 != r0 {
            tenute.swap(0, 1);
        }
        for ((quale, piena, riga), r) in tenute.iter_mut().zip([r0, r1]) {
            if *quale != r {
                let da = &src[r as usize * iw..][..iw];
                *piena = if uno && largo > 0 {
                    riga.copy_from_slice(&da[colonne[0].0 as usize..][..largo]);
                    riga.iter().fold(255, |a, p| a & p[3]) == 255
                } else {
                    stira_riga(da, &colonne, riga)
                };
                *quale = r;
            }
        }
        let [(_, piena0, a), (_, piena1, b)] = &tenute;
        let sotto = &mut dst[y * pw + x0..y * pw + x1];
        let (w0, w1) = (256 - fy as u16, fy as u16);
        let mescola = |out: &mut [[u8; 4]]| {
            for ((d, &a), &b) in out.as_flattened_mut().iter_mut().zip(a.as_flattened()).zip(b.as_flattened()) {
                *d = ((a as u16 * w0 + b as u16 * w1 + 128) >> 8) as u8;
            }
        };
        if *piena0 && *piena1 {
            mescola(sotto);
        } else {
            mescola(&mut mista);
            for (d, p) in sotto.iter_mut().zip(&mista) {
                let inv = 255 - p[3] as u32;
                *d = std::array::from_fn(|i| (p[i] as u32 + (d[i] as u32 * inv + 127) / 255).min(255) as u8);
            }
        }
    }
    true
}

/// Una riga dell'immagine portata alle colonne del foglio (per ognuna i due punti vicini e quanto pesa il secondo).
/// Vero se è tutta piena, senza trasparenze.
fn stira_riga(src: &[[u8; 4]], colonne: &[(u32, u32, u32)], out: &mut [[u8; 4]]) -> bool {
    // Un punto come quattro numeri da 16 bit in fila: una moltiplicazione li pesa tutti e quattro.
    let largo = |p: [u8; 4]| -> u64 {
        let v = u32::from_le_bytes(p) as u64;
        let v = (v | (v << 16)) & 0x0000_FFFF_0000_FFFF;
        (v | (v << 8)) & 0x00FF_00FF_00FF_00FF
    };
    let mut piena = 255;
    for (o, &(c0, c1, f)) in out.iter_mut().zip(colonne) {
        // I due pesi fanno 256: ogni somma sta nei suoi 16 bit.
        let s = largo(src[c0 as usize]) * (256 - f) as u64 + largo(src[c1 as usize]) * f as u64;
        let s = ((s + 0x0080_0080_0080_0080) >> 8) & 0x00FF_00FF_00FF_00FF;
        let s = (s | (s >> 8)) & 0x0000_FFFF_0000_FFFF;
        *o = ((s | (s >> 16)) as u32).to_le_bytes();
        piena &= o[3];
    }
    piena == 255
}

/// La sfumatura verticale da `top` (in `y`) a `bottom` (in `y + h`).
fn vgrad_shader(y: f32, h: f32, top: Rgb, bottom: Rgb) -> Option<tiny_skia::Shader<'static>> {
    let stops = vec![
        tiny_skia::GradientStop::new(0.0, tiny_skia::Color::from_rgba8(top.0, top.1, top.2, 255)),
        tiny_skia::GradientStop::new(1.0, tiny_skia::Color::from_rgba8(bottom.0, bottom.1, bottom.2, 255)),
    ];
    tiny_skia::LinearGradient::new(tiny_skia::Point::from_xy(0.0, y), tiny_skia::Point::from_xy(0.0, y + h), stops, tiny_skia::SpreadMode::Pad, Transform::identity())
}

/// Un riquadro con gli angoli arrotondati (raggio limitato a metà del lato corto).
pub fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r == 0.0 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?));
    }
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

impl<'a> Painter<'a> {
    /// Come `new`, ma riusa il foglio restituito con `GlyphCache::ricicla` se ha la stessa misura: il
    /// contenuto è quello del fotogramma prima, quindi va pulito (`clear`) prima di disegnare.
    pub fn new_riusando(w: u32, h: u32, scale: f32, fonts: &'a Fonts, cache: &'a mut GlyphCache) -> Painter<'a> {
        match cache.tela.take() {
            Some(pm) if pm.width() == w.max(1) && pm.height() == h.max(1) => {
                cache.nuovo_fotogramma();
                Painter { pixmap: pm, scale, fonts, cache, clips: Vec::new(), dx: 0.0, dy: 0.0, larger: true, text_scale: 1.0, accessibility_text: None }
            }
            _ => Painter::new(w, h, scale, fonts, cache),
        }
    }

    /// Il foglio disegnato (per restituirlo con `GlyphCache::ricicla`).
    pub fn in_foglio(self) -> Pixmap {
        self.pixmap
    }

    /// Un'immagine nuova di `w`×`h` pixel, con `scale` pixel per unità logica.
    pub fn new(w: u32, h: u32, scale: f32, fonts: &'a Fonts, cache: &'a mut GlyphCache) -> Painter<'a> {
        cache.nuovo_fotogramma();
        Painter { pixmap: Pixmap::new(w.max(1), h.max(1)).expect("dimensioni valide"), scale, fonts, cache, clips: Vec::new(), dx: 0.0, dy: 0.0, larger: true, text_scale: 1.0, accessibility_text: None }
    }

    pub fn fonts(&self) -> &Fonts {
        self.fonts
    }

    /// Cambia i caratteri (per mostrare un testo in quelli di un altro tema) e dà quelli di prima.
    pub fn swap_fonts(&mut self, fonts: &'a Fonts) -> &'a Fonts {
        std::mem::replace(&mut self.fonts, fonts)
    }

    fn tf(&self) -> Transform {
        Transform::from_row(self.scale, 0.0, 0.0, self.scale, self.dx * self.scale, self.dy * self.scale)
    }

    /// Da qui in poi si disegna solo dentro il riquadro (intersecato con quello di prima).
    pub fn push_clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let s = self.scale;
        let (x0, y0) = ((x + self.dx) * s, (y + self.dy) * s);
        let mut r = Rect::from_ltrb(x0.floor(), y0.floor(), (x0 + w * s).ceil(), (y0 + h * s).ceil()).unwrap_or(Rect::from_xywh(0.0, 0.0, 1.0, 1.0).unwrap());
        if let Some((prev, _)) = self.clips.last() {
            r = r.intersect(prev).unwrap_or(Rect::from_xywh(0.0, 0.0, 0.0001, 0.0001).unwrap_or(*prev));
        }
        let (pw, ph) = (self.pixmap.width(), self.pixmap.height());
        let chiave = (r.left() as i32, r.top() as i32, r.right() as i32, r.bottom() as i32, pw, ph);
        let f = self.cache.fotogramma;
        let m = match self.cache.maschere.get_mut(&chiave) {
            Some((m, u)) => {
                *u = f;
                m.clone()
            }
            None => {
                let m = std::rc::Rc::new(Ritaglio { r, larga: pw, alta: ph, maschera: std::cell::OnceCell::new() });
                self.cache.maschere.insert(chiave, (m.clone(), f));
                m
            }
        };
        self.clips.push((r, m));
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn clip_rect(&self) -> (i32, i32, i32, i32) {
        match self.clips.last() {
            Some((r, _)) => (r.left() as i32, r.top() as i32, r.right() as i32, r.bottom() as i32),
            None => (0, 0, self.pixmap.width() as i32, self.pixmap.height() as i32),
        }
    }

    /// Vero se la striscia logica `y`..`y + h` (più un margine per bordi e linee) tocca la zona
    /// ritagliata: le righe di una lista fuori vista si possono saltare.
    pub fn shows_y(&self, y: f32, h: f32) -> bool {
        let (_, cy0, _, cy1) = self.clip_rect();
        let top = (y - 4.0 + self.dy) * self.scale;
        let bottom = (y + h + 4.0 + self.dy) * self.scale;
        bottom >= cy0 as f32 && top <= cy1 as f32
    }

    /// Disegna l'immagine già ridotta e arrotondata (preparata la prima volta e tenuta nella cache):
    /// a ogni fotogramma resta solo una copia con la trasparenza. Falso se non si può (troppo grande).
    #[allow(clippy::too_many_arguments)]
    fn image_pronta(&mut self, img: &Image, x: f32, y: f32, w: f32, h: f32, r: f32, fit: Fit) -> bool {
        let s = self.scale;
        let (dw, dh) = ((w * s).round(), (h * s).round());
        if dw < 1.0 || dh < 1.0 || dw * dh > 4_000_000.0 {
            return false;
        }
        let (ix, iy) = (((x + self.dx) * s).round() as i32, ((y + self.dy) * s).round() as i32);
        let (cx0, cy0, cx1, cy1) = self.clip_rect();
        if ix + dw as i32 <= cx0 || iy + dh as i32 <= cy0 || ix >= cx1 || iy >= cy1 {
            return true;
        }
        let chiave = (img.chi(), dw as u32, dh as u32, (r * s).round() as u32, matches!(fit, Fit::Cover));
        let f = self.cache.fotogramma;
        let pronta = match self.cache.immagini.get_mut(&chiave) {
            Some((_, pm, u)) => {
                *u = f;
                pm.clone()
            }
            None => {
                let Some(pm) = immagine_scalata(img, dw as u32, dh as u32, r * s, fit) else { return false };
                let pm = Arc::new(pm);
                self.cache.immagini.insert(chiave, (img.clone(), pm.clone(), f));
                pm
            }
        };
        // Il tratto pieno di ogni riga (nelle foto quasi tutta la riga, tranne gli angoli arrotondati): lì la copia
        // pixel per pixel copiava comunque i quattro byte, ora si copia il tratto in blocco.
        let pieni = self
            .cache
            .pieni
            .entry(chiave)
            .or_insert_with(|| {
                let sw = pronta.width() as usize;
                Arc::new(
                    pronta
                        .data()
                        .chunks_exact(sw * 4)
                        .map(|riga| {
                            let Some(i0) = riga.chunks_exact(4).position(|p| p[3] == 255) else { return (0, 0) };
                            let n = riga[i0 * 4..].chunks_exact(4).take_while(|p| p[3] == 255).count();
                            (i0 as u32, (i0 + n) as u32)
                        })
                        .collect(),
                )
            })
            .clone();
        // Solo la parte che si vede, copiata a mano (sorgente sopra, premoltiplicata): il ritaglio è un rettangolo.
        // Il ritaglio può uscire dal foglio (zone più grandi della finestra): si taglia anche al foglio.
        let (vx0, vy0) = (ix.max(cx0).max(0), iy.max(cy0).max(0));
        let (vx1, vy1) = ((ix + dw as i32).min(cx1).min(self.pixmap.width() as i32), (iy + dh as i32).min(cy1).min(self.pixmap.height() as i32));
        if vx1 > vx0 && vy1 > vy0 {
            let pw = self.pixmap.width() as usize;
            let sw = pronta.width() as usize;
            let src = pronta.data();
            let dst = self.pixmap.data_mut();
            for y in vy0..vy1 {
                let sy = (y - iy) as usize;
                let so = sy * sw * 4 + (vx0 - ix) as usize * 4;
                let n = (vx1 - vx0) as usize * 4;
                let srow = &src[so..so + n];
                let drow = &mut dst[y as usize * pw * 4 + vx0 as usize * 4..y as usize * pw * 4 + vx0 as usize * 4 + n];
                let mescola = |drow: &mut [u8], srow: &[u8]| {
                    for (d, s4) in drow.chunks_exact_mut(4).zip(srow.chunks_exact(4)) {
                        let sa = s4[3] as u32;
                        if sa == 255 {
                            d.copy_from_slice(s4);
                        } else if sa > 0 {
                            let inv = 255 - sa;
                            for i in 0..4 {
                                d[i] = (s4[i] as u32 + (d[i] as u32 * inv + 127) / 255).min(255) as u8;
                            }
                        }
                    }
                };
                // Il tratto pieno, in coordinate della riga visibile.
                let (o0, o1) = pieni.get(sy).copied().unwrap_or((0, 0));
                let base = (vx0 - ix) as usize;
                let (m0, m1) = ((o0 as usize).max(base).min(base + n / 4) - base, (o1 as usize).max(base).min(base + n / 4) - base);
                if m1 > m0 {
                    mescola(&mut drow[..m0 * 4], &srow[..m0 * 4]);
                    drow[m0 * 4..m1 * 4].copy_from_slice(&srow[m0 * 4..m1 * 4]);
                    mescola(&mut drow[m1 * 4..], &srow[m1 * 4..]);
                } else {
                    mescola(drow, srow);
                }
            }
        }
        true
    }

    /// `rett_pixel` senza la parte dentro i `buchi` (a pixel interi): per ogni buco fino a quattro rettangoli
    /// intorno, poi gli altri buchi si tolgono da quelli. I tagli cadono sui bordi interi dei buchi, quindi la
    /// copertura di ogni pixel disegnato è la stessa del rettangolo intero.
    fn rett_buco(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, buchi: &[(f32, f32, f32, f32)], c: Rgb, a: f32) {
        let Some((&(bx0, by0, bx1, by1), altri)) = buchi.split_first() else { return self.rett_pixel(x0, y0, x1, y1, c, a) };
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        if bx1 <= x0 || bx0 >= x1 || by1 <= y0 || by0 >= y1 {
            return self.rett_buco(x0, y0, x1, y1, altri, c, a);
        }
        let (bx0, by0, bx1, by1) = (bx0.max(x0), by0.max(y0), bx1.min(x1), by1.min(y1));
        self.rett_buco(x0, y0, x1, by0, altri, c, a);
        self.rett_buco(x0, by1, x1, y1, altri, c, a);
        self.rett_buco(x0, by0, bx0, by1, altri, c, a);
        self.rett_buco(bx1, by0, x1, by1, altri, c, a);
    }

    /// Un rettangolo già in pixel, tagliato al ritaglio corrente: niente maschera (il ritaglio è un rettangolo).
    /// I bordi frazionari restano sfumati; quelli interi sono netti, così i pezzi accostati non lasciano righe.
    fn rett_pixel(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: Rgb, a: f32) {
        let (cx0, cy0, cx1, cy1) = self.clip_rect();
        let (x0, y0) = (x0.max(cx0 as f32), y0.max(cy0 as f32));
        let (x1, y1) = (x1.min(cx1 as f32), y1.min(cy1 as f32));
        if x1 <= x0 || y1 <= y0 || a <= 0.0 {
            return;
        }
        // A mano: l'interno a pixel interi si riempie a blocchi (pieno: parole da 32 bit; trasparente: conti
        // interi), solo i bordi frazionari si mescolano con la loro copertura. tiny-skia qui passava dalla
        // pipeline generale con la maschera, molto più lenta.
        let (pw, ph) = (self.pixmap.width() as usize, self.pixmap.height() as usize);
        let a = a.clamp(0.0, 1.0);
        let (ox0, oy0) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
        let (ox1, oy1) = ((x1.ceil().max(0.0) as usize).min(pw), (y1.ceil().max(0.0) as usize).min(ph));
        let (jx0, jy0) = ((x0.ceil().max(0.0) as usize).min(ox1), (y0.ceil().max(0.0) as usize).min(oy1));
        let (jx1, jy1) = ((x1.floor().max(0.0) as usize).max(jx0).min(pw), (y1.floor().max(0.0) as usize).max(jy0).min(ph));
        let data = self.pixmap.data_mut();
        // Le mescole fanno gli stessi conti della pipeline «lowp» di tiny-skia: colore premoltiplicato arrotondato,
        // poi source-over con `(v + 255) >> 8`. Così i pezzi riempiti qui e gli angoli che traccia tiny-skia vengono
        // uguali al bit. Con un arrotondamento diverso, nelle sei velature quasi trasparenti di un'ombra lo scarto
        // di un livello per strato si sommava: sotto il tratto dritto l'ombra veniva più scura che sotto gli angoli,
        // e sul fondo scuro si vedeva il rettangolo con lo scalino dove comincia l'angolo.
        let div255 = |v: u32| (v + 255) >> 8;
        let ka = ((a * 255.0) + 0.5).min(255.0) as u32;
        let inv = 255 - ka;
        let sorg = [(c.0 as u32 * ka + 127) / 255, (c.1 as u32 * ka + 127) / 255, (c.2 as u32 * ka + 127) / 255, ka];
        // I bordi frazionari: la copertura scala prima il colore (come `scale_1_float`), poi source-over.
        let mescola = |d: &mut [u8], copertura: f32| {
            let kc = ((copertura.clamp(0.0, 1.0) * 255.0) + 0.5) as u32;
            if kc == 0 {
                return;
            }
            let s = sorg.map(|v| div255(v * kc));
            let inv = 255 - s[3];
            for (d, s) in d.iter_mut().zip(s) {
                *d = (s + div255(*d as u32 * inv)) as u8;
            }
        };
        let copertura_x = |px: usize| (x1.min(px as f32 + 1.0) - x0.max(px as f32)).clamp(0.0, 1.0);
        let parola = u32::from_ne_bytes([c.0, c.1, c.2, 255]);
        for py in oy0..oy1 {
            let cy = (y1.min(py as f32 + 1.0) - y0.max(py as f32)).clamp(0.0, 1.0);
            let riga = &mut data[py * pw * 4..(py + 1) * pw * 4];
            let interna = py >= jy0 && py < jy1;
            // I bordi a sinistra e a destra (e le righe di bordo, tutte).
            if ka > 0 {
                for px in (ox0..ox1).filter(|&px| !interna || px < jx0 || px >= jx1) {
                    mescola(&mut riga[px * 4..px * 4 + 4], cy * copertura_x(px));
                }
            }
            if !interna || jx1 <= jx0 {
                continue;
            }
            let pezzo = &mut riga[jx0 * 4..jx1 * 4];
            if ka >= 255 {
                // SAFETY: il pezzo è fatto di gruppi interi di 4 byte; `align_to_mut` lascia ai lati quello che non è allineato.
                let (testa, corpo, coda) = unsafe { pezzo.align_to_mut::<u32>() };
                if testa.is_empty() && coda.is_empty() {
                    corpo.fill(parola);
                } else {
                    for d in pezzo.chunks_exact_mut(4) {
                        d.copy_from_slice(&[c.0, c.1, c.2, 255]);
                    }
                }
            } else if ka > 0 {
                // SAFETY: come sopra.
                let (testa, corpo, coda) = unsafe { pezzo.align_to_mut::<u32>() };
                if testa.is_empty() && coda.is_empty() {
                    // Due canali per volta in una parola (rosso e blu, verde e alfa): la velatura a tutto schermo dei
                    // fogli costa la metà. Ogni metà da 16 bit arriva al massimo a 255 × 255 + 255 = 65280: niente
                    // riporti fra i canali, e il conto è lo stesso di `div255` canale per canale.
                    let sorg = u32::from_ne_bytes(sorg.map(|v| v as u8));
                    for d in corpo.iter_mut() {
                        let v = *d;
                        let rb = (((v & 0x00ff_00ff) * inv + 0x00ff_00ff) >> 8) & 0x00ff_00ff;
                        let ga = (((v >> 8) & 0x00ff_00ff) * inv + 0x00ff_00ff) & 0xff00_ff00;
                        *d = sorg.wrapping_add(rb | ga);
                    }
                } else {
                    for d in pezzo.chunks_exact_mut(4) {
                        for (d, s) in d.iter_mut().zip(sorg) {
                            *d = (s + div255(*d as u32 * inv)) as u8;
                        }
                    }
                }
            }
        }
    }

    /// I riquadri grandi senza passare dal tracciato: il centro e i lati sono rettangoli (veloci), solo i
    /// quattro angoli sono tracciati. Su un telefono un fondo a tutto schermo così costa un decimo.
    /// Falso se conviene il tracciato (riquadri piccoli, trasformazioni non semplici).
    #[allow(clippy::too_many_arguments)]
    fn rrect_veloce(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, a: f32) -> bool {
        self.rrect_veloce_buco(x, y, w, h, r, c, a, &[])
    }

    /// Come `rrect_veloce`, lasciando vuoto il rettangolo `buco` (in pixel): per le ombre, che sotto
    /// l'oggetto non si vedono e lì costavano sei riempimenti grandi quanto l'oggetto.
    #[allow(clippy::too_many_arguments)]
    fn rrect_veloce_buco(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, a: f32, buco: &[(f32, f32, f32, f32)]) -> bool {
        let s = self.scale;
        if w <= 0.0 || h <= 0.0 || w * h * s * s < 40_000.0 {
            return false;
        }
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let (x0, y0) = ((x + self.dx) * s, (y + self.dy) * s);
        let (x1, y1) = (x0 + w * s, y0 + h * s);
        let rd = r * s;
        let paint = color(c, a);
        if rd < 0.5 {
            self.rett_buco(x0, y0, x1, y1, buco, c, a);
            return true;
        }
        // I tagli interni sui pixel interi.
        let (xa, xb) = ((x0 + rd).ceil(), (x1 - rd).floor());
        let (ya, yb) = ((y0 + rd).ceil(), (y1 - rd).floor());
        if xb <= xa || yb <= ya {
            return false;
        }
        self.rett_buco(xa, y0, xb, y1, buco, c, a);
        self.rett_buco(x0, ya, xa, yb, buco, c, a);
        self.rett_buco(xb, ya, x1, yb, buco, c, a);
        // Gli angoli: il quarto di riquadro arrotondato dentro ciascun quadratino d'angolo.
        let k = 0.552_284_8 * rd;
        let clips = self.clips.clone();
        let angoli = [
            // (spigolo interno, punto sul lato orizzontale, controllo, punto sul lato verticale)
            ((xa, ya), (xa, y0), (x0 + rd, y0), (x0 + rd - k, y0), (x0, y0 + rd - k), (x0, y0 + rd), (x0, ya)),
            ((xb, ya), (xb, y0), (x1 - rd, y0), (x1 - rd + k, y0), (x1, y0 + rd - k), (x1, y0 + rd), (x1, ya)),
            ((xa, yb), (xa, y1), (x0 + rd, y1), (x0 + rd - k, y1), (x0, y1 - rd + k), (x0, y1 - rd), (x0, yb)),
            ((xb, yb), (xb, y1), (x1 - rd, y1), (x1 - rd + k, y1), (x1, y1 - rd + k), (x1, y1 - rd), (x1, yb)),
        ];
        // I quattro angoli in un tracciato solo: sono zone separate (fra loro ci sono i rettangoli), quindi la
        // copertura di ogni pixel è la stessa di quattro riempimenti, ma tiny-skia prepara la pipeline una volta
        // invece di quattro (nelle ombre, sei strati per riquadro, era la parte più cara).
        let mut pb = PathBuilder::new();
        for (dentro, lato_o, arco0, c1, c2, arco1, lato_v) in angoli {
            pb.move_to(dentro.0, dentro.1);
            pb.line_to(lato_o.0, lato_o.1);
            pb.line_to(arco0.0, arco0.1);
            pb.cubic_to(c1.0, c1.1, c2.0, c2.1, arco1.0, arco1.1);
            pb.line_to(lato_v.0, lato_v.1);
            pb.close();
        }
        if let Some(path) = pb.finish() {
            let m = maschera_per(&clips, path.bounds(), Transform::identity(), 1.0);
            self.pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), m);
        }
        true
    }

    pub fn clear(&mut self, c: Rgb) {
        // Una riga, poi copie in blocco che raddoppiano: molto più veloce del riempimento pixel per pixel
        // (su un telefono 1080×2340 da 4,4 ms a meno di 1).
        let w = self.pixmap.width() as usize * 4;
        let data = self.pixmap.data_mut();
        if data.len() < w || w == 0 {
            return;
        }
        for px in data[..w].chunks_exact_mut(4) {
            px.copy_from_slice(&[c.0, c.1, c.2, 255]);
        }
        let mut fatto = w;
        while fatto < data.len() {
            let n = fatto.min(data.len() - fatto);
            data.copy_within(0..n, fatto);
            fatto += n;
        }
    }

    pub fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb) {
        self.fill_a(x, y, w, h, c, 1.0);
    }

    pub fn fill_a(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32) {
        // Le righe sottili (un pixel o meno) vanno sulla griglia dei pixel: nitide, e tiny-skia con
        // un rettangolo così stretto a metà pixel si ferma su un controllo interno (hairline_aa).
        let s = self.scale;
        let (mut x, mut y, mut w, mut h) = (x, y, w, h);
        if w * s < 1.5 {
            let dx = ((x + self.dx) * s).round();
            x = dx / s - self.dx;
            w = (w * s).round().max(1.0) / s;
        }
        if h * s < 1.5 {
            let dy = ((y + self.dy) * s).round();
            y = dy / s - self.dy;
            h = (h * s).round().max(1.0) / s;
        }
        // In pixel, tagliato al ritaglio rettangolare: niente maschera.
        let (x0, y0) = ((x + self.dx) * s, (y + self.dy) * s);
        if w > 0.0 && h > 0.0 {
            self.rett_pixel(x0, y0, x0 + w * s, y0 + h * s, c, a);
        }
    }

    /// Riquadro arrotondato pieno e/o bordato (il bordo sta dentro il riquadro).
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Option<Rgb>, line: Option<(Rgb, f32)>) {
        if let Some(c) = fill {
            self.rrect_a(x, y, w, h, r, c, 1.0);
        }
        if let Some((c, lw)) = line {
            self.rrect_line(x, y, w, h, r, c, lw, 1.0, None);
        }
    }

    pub fn rrect_a(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, a: f32) {
        if self.rrect_veloce(x, y, w, h, r, c, a) {
            return;
        }
        if let Some(p) = rrect_path(x, y, w, h, r) {
            let tf = self.tf();
            let m = maschera_per(&self.clips, p.bounds(), tf, 1.0);
            self.pixmap.fill_path(&p, &color(c, a), FillRule::Winding, tf, m);
        }
    }

    /// Riquadro arrotondato con una sfumatura verticale (da `top` in alto a `bottom` in basso).
    pub fn rrect_vgrad(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: Rgb, bottom: Rgb) {
        // Senza angoli e grande (il fondo della finestra): riga per riga dello schermo, ogni riga di un colore
        // pieno, invece della sfumatura di tiny-skia punto per punto. Stessi colori (±1), molte volte più veloce.
        let s = self.scale;
        if r * s < 0.5 && w > 0.0 && h > 0.0 && w * h * s * s >= 40_000.0 {
            let (x0, y0) = ((x + self.dx) * s, (y + self.dy) * s);
            let (x1, y1) = (x0 + w * s, y0 + h * s);
            let (_, cy0, _, cy1) = self.clip_rect();
            let first = (y0.floor() as i32).max(cy0);
            let last = (y1.ceil() as i32).min(cy1);
            for py in first..last {
                let t = (((py as f32 + 0.5) - y0) / (y1 - y0)).clamp(0.0, 1.0);
                let ch = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8;
                let c = (ch(top.0, bottom.0), ch(top.1, bottom.1), ch(top.2, bottom.2));
                self.rett_pixel(x0, y0.max(py as f32), x1, y1.min(py as f32 + 1.0), c, 1.0);
            }
            return;
        }
        // Con gli angoli e grande (il fondo del centro di Cedro 4 Labs, che copre quasi tutta la finestra): la
        // sfumatura di tiny-skia solo nelle due fasce con gli angoli; le righe in mezzo, che non toccano gli
        // angoli, a colore pieno come sopra. Le fasce finiscono su un bordo intero di pixel, così non resta
        // nessuna riga di giunta. Era più di metà del tempo di ogni fotogramma delle pagine di Labs.
        if w > 0.0 && h > 0.0 && w * h * s * s >= 40_000.0 {
            let rr = r.min(w / 2.0).min(h / 2.0).max(0.0);
            let (y0, y1) = ((y + self.dy) * s, (y + h + self.dy) * s);
            let (ya, yb) = ((y0 + rr * s).ceil(), (y1 - rr * s).floor());
            if yb - ya >= 8.0 {
                let (ta, tb) = (ya / s - self.dy, yb / s - self.dy);
                self.vgrad_fascia(x, y, w, h, rr, top, bottom, (y, ta), true);
                self.vgrad_fascia(x, y, w, h, rr, top, bottom, (tb, y + h), false);
                let x0 = (x + self.dx) * s;
                let (_, cy0, _, cy1) = self.clip_rect();
                for py in (ya as i32).max(cy0)..(yb as i32).min(cy1) {
                    let t = (((py as f32 + 0.5) - y0) / (y1 - y0)).clamp(0.0, 1.0);
                    let ch = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8;
                    let c = (ch(top.0, bottom.0), ch(top.1, bottom.1), ch(top.2, bottom.2));
                    self.rett_pixel(x0, py as f32, x0 + w * s, py as f32 + 1.0, c, 1.0);
                }
                return;
            }
        }
        let Some(shader) = vgrad_shader(y, h, top, bottom) else {
            return self.rrect_a(x, y, w, h, r, bottom, 1.0);
        };
        if let Some(p) = rrect_path(x, y, w, h, r) {
            let paint = Paint { shader, anti_alias: true, ..Default::default() };
            let tf = self.tf();
            let m = maschera_per(&self.clips, p.bounds(), tf, 1.0);
            self.pixmap.fill_path(&p, &paint, FillRule::Winding, tf, m);
        }
    }

    /// Un velo di `c` che si riempie scendendo, da niente a `pieno`, con la curva `forza`: ogni riga dello schermo ha la
    /// sua trasparenza. Fatto a fasce una sull'altra, dove si toccavano restava una righina.
    #[allow(clippy::too_many_arguments)]
    pub fn velo(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, forza: f32, pieno: f32) {
        let s = self.scale;
        let (x0, y0, y1) = ((x + self.dx) * s, (y + self.dy) * s, (y + h + self.dy) * s);
        // Fino al pixel dove comincia un ritaglio messo sotto (che si allarga ai pixel interi).
        for py in y0.floor() as i32..y1.floor() as i32 {
            let t = ((py as f32 + 0.5 - y0) / (y1 - y0)).clamp(0.0, 1.0);
            self.rett_pixel(x0, py as f32, x0 + w * s, py as f32 + 1.0, c, t.powf(forza) * pieno);
        }
    }

    /// Una fascia (da `fascia.0` a `fascia.1`) del riquadro arrotondato `x, y, w, h` con la sfumatura verticale
    /// del riquadro intero: in alto con i due angoli di sopra, in basso con quelli di sotto.
    #[allow(clippy::too_many_arguments)]
    fn vgrad_fascia(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: Rgb, bottom: Rgb, fascia: (f32, f32), sopra: bool) {
        let (f0, f1) = fascia;
        if f1 <= f0 {
            return;
        }
        let Some(shader) = vgrad_shader(y, h, top, bottom) else { return };
        let k = 0.552_284_8 * r;
        let mut pb = PathBuilder::new();
        if sopra {
            pb.move_to(x + r, f0);
            pb.line_to(x + w - r, f0);
            pb.cubic_to(x + w - r + k, f0, x + w, f0 + r - k, x + w, f0 + r);
            pb.line_to(x + w, f1);
            pb.line_to(x, f1);
            pb.line_to(x, f0 + r);
            pb.cubic_to(x, f0 + r - k, x + r - k, f0, x + r, f0);
        } else {
            pb.move_to(x, f0);
            pb.line_to(x + w, f0);
            pb.line_to(x + w, f1 - r);
            pb.cubic_to(x + w, f1 - r + k, x + w - r + k, f1, x + w - r, f1);
            pb.line_to(x + r, f1);
            pb.cubic_to(x + r - k, f1, x, f1 - r + k, x, f1 - r);
        }
        pb.close();
        if let Some(p) = pb.finish() {
            let paint = Paint { shader, anti_alias: true, ..Default::default() };
            let tf = self.tf();
            let m = maschera_per(&self.clips, p.bounds(), tf, 1.0);
            self.pixmap.fill_path(&p, &paint, FillRule::Winding, tf, m);
        }
    }

    /// Solo il bordo; con `dash` tratteggiato (lunghezza tratto, spazio).
    pub fn rrect_line(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, lw: f32, a: f32, dash: Option<(f32, f32)>) {
        let half = lw / 2.0;
        if let Some(p) = rrect_path(x + half, y + half, w - lw, h - lw, (r - half).max(0.0)) {
            let mut st = Stroke { width: lw, line_join: LineJoin::Round, ..Default::default() };
            if let Some((on, off)) = dash {
                st.dash = StrokeDash::new(vec![on, off], 0.0);
            }
            let tf = self.tf();
            let m = maschera_per(&self.clips, p.bounds(), tf, 8.0);
            self.pixmap.stroke_path(&p, &color(c, a), &st, tf, m);
        }
    }

    /// Ombra morbida sotto un riquadro: strati sempre più larghi e più chiari.
    pub fn shadow(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, spread: f32, a: f32, dy: f32) {
        self.ombra(x, y, w, h, r, spread, a, dy, false);
    }

    /// Come `shadow`, quando subito dopo si disegna un oggetto pieno (opaco) che copre almeno lo stesso riquadro
    /// arrotondato. Sotto un oggetto così ogni pixel coperto del tutto viene riscritto: l'ombra si salta non solo al
    /// centro ma anche nelle due fasce fra gli angoli, che erano la parte più grande di ogni strato. Il fotogramma
    /// finito è lo stesso; non usarla se l'oggetto ha trasparenze o è più piccolo dell'ombra.
    #[allow(clippy::too_many_arguments)]
    pub fn shadow_pieno(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, spread: f32, a: f32, dy: f32) {
        self.ombra(x, y, w, h, r, spread, a, dy, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn ombra(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, spread: f32, a: f32, dy: f32, pieno: bool) {
        let steps = 6;
        // Sotto l'oggetto (che si disegna dopo, pieno) l'ombra non si vede: lì non si riempie.
        let s = self.scale;
        let rr = r.min(w / 2.0).min(h / 2.0).max(0.0);
        let buco = ((x + self.dx + rr) * s, (y + self.dy + rr) * s, (x + self.dx + w - rr) * s, (y + self.dy + h - rr) * s);
        let buco = (buco.0.ceil(), buco.1.ceil(), buco.2.floor(), buco.3.floor());
        let buco = (buco.2 > buco.0 && buco.3 > buco.1).then_some(buco);
        // Con l'oggetto pieno: la croce (fascia verticale e orizzontale fra gli angoli, a pixel interi dentro i bordi).
        let mut buchi: Vec<(f32, f32, f32, f32)> = Vec::new();
        if let (true, Some(b)) = (pieno, buco) {
            let (ox0, oy0, ox1, oy1) = ((x + self.dx) * s, (y + self.dy) * s, (x + self.dx + w) * s, (y + self.dy + h) * s);
            buchi.push((b.0, oy0.ceil(), b.2, oy1.floor()));
            buchi.push((ox0.ceil(), b.1, ox1.floor(), b.3));
        } else if let Some(b) = buco {
            buchi.push(b);
        }
        for i in (1..=steps).rev() {
            let k = i as f32 / steps as f32;
            let g = spread * k;
            let (lx, ly, lw, lh, lr) = (x - g, y - g + dy, w + 2.0 * g, h + 2.0 * g, r + g);
            let chiaro = crate::ui::theme::pulito();
            let al = a / steps as f32 * (1.0 - k * 0.6) * if chiaro { 0.5 } else { 1.0 };
            let oc = if chiaro { (0x1C, 0x33, 0x5C) } else { (0, 0, 0) };
            if !self.rrect_veloce_buco(lx, ly, lw, lh, lr, oc, al, &buchi) {
                self.rrect_a(lx, ly, lw, lh, lr, oc, al);
            }
        }
    }

    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, c: Rgb, lw: f32) {
        let mut pb = PathBuilder::new();
        pb.move_to(x1, y1);
        pb.line_to(x2, y2);
        if let Some(p) = pb.finish() {
            let st = Stroke { width: lw, line_cap: LineCap::Butt, ..Default::default() };
            let tf = self.tf();
            let m = maschera_per(&self.clips, p.bounds(), tf, 8.0);
            self.pixmap.stroke_path(&p, &color(c, 1.0), &st, tf, m);
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, fill: Option<Rgb>, line: Option<(Rgb, f32)>) {
        if r <= 0.0 {
            return;
        }
        let tf = self.tf();
        let m = Rect::from_xywh(cx - r, cy - r, 2.0 * r, 2.0 * r).and_then(|b| maschera_per(&self.clips, b, tf, 1.0));
        if let (Some(c), Some(p)) = (fill, PathBuilder::from_circle(cx, cy, r)) {
            self.pixmap.fill_path(&p, &color(c, 1.0), FillRule::Winding, tf, m);
        }
        if let Some((c, lw)) = line {
            if let Some(p) = PathBuilder::from_circle(cx, cy, (r - lw / 2.0).max(0.1)) {
                let st = Stroke { width: lw, ..Default::default() };
                self.pixmap.stroke_path(&p, &color(c, 1.0), &st, tf, m);
            }
        }
    }

    /// Un bagliore tondo: il colore `c` pieno (opacità `a`) al centro, che sfuma fino a sparire sul bordo `r`.
    pub fn glow(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        // Esatto al bit e veloce (vedi `glow_veloce`); nei casi che non copre, tiny-skia come prima.
        if self.glow_veloce(cx, cy, r, c, a) {
            return;
        }
        let tf = self.tf();
        let b = Rect::from_xywh(cx - r, cy - r, 2.0 * r, 2.0 * r);
        let m = b.and_then(|b| maschera_per(&self.clips, b, tf, 1.0));
        bagliore(&mut self.pixmap, cx, cy, r, c, a, tf, m);
    }

    /// `glow` senza la pipeline di tiny-skia, con lo stesso risultato al bit: stesse tappe e stessa matrice,
    /// poi per ogni pixel gli stessi conti della pipeline «lowp» (raggio in f32, ricerca della tappa,
    /// arrotondamento a u16, premoltiplicazione e source-over con `(v + 255) >> 8`). Si visitano solo i pixel
    /// dove il colore non è già zero: l'alone grande dell'Inizio costava da solo un terzo del fotogramma sul
    /// telefono, per lo più a calcolare un gradiente che lì vale zero. Falso (e si passa da tiny-skia) nei casi
    /// in cui il bordo sfumato del cerchio conterebbe: alone troppo piccolo o colore non nullo fino al bordo.
    fn glow_veloce(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) -> bool {
        let r = r.max(0.1);
        if !(a > 0.0) {
            // Trasparente ovunque: source-over con alfa 0 lascia ogni pixel com'è.
            return a.is_finite();
        }
        // Le tappe di `glow`, come le rende `GradientStop` (colore non premoltiplicato, alfa limitato a 0..1).
        let tappe: Vec<(f32, [f32; 4])> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                let k = 1.0 - t * t * (3.0 - 2.0 * t);
                let k = k * k;
                let col = tiny_skia::Color::from_rgba(c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0, (a * k).clamp(0.0, 1.0)).unwrap_or(tiny_skia::Color::TRANSPARENT);
                (t, [col.red(), col.green(), col.blue(), col.alpha()])
            })
            .collect();
        // Da quale tappa in poi l'alfa arrotondato è zero (l'alfa scende sempre): oltre, niente da fare.
        let zero = |al: f32| al * 255.0 + 0.5 < 1.0;
        let n = tappe.len();
        // Fra due tappe l'alfa è lineare: se è zero (arrotondato) a entrambi i capi, lo è anche in mezzo.
        let mut t_max = 1.0;
        for j in (0..n).rev() {
            if !zero(tappe[j].1[3]) {
                break;
            }
            t_max = tappe[j].0;
        }
        // Il bordo del cerchio (copertura parziale dell'antialias) deve restare dove il colore è già zero.
        let s = self.scale;
        let pr = r * s;
        if !zero(tappe[n - 1].1[3]) || t_max > 0.95 || pr * (1.0 - t_max) < 3.0 {
            return false;
        }
        // Il contesto dello stadio «gradient» come lo prepara `Gradient::push_stages`.
        let first = if tappe[0].1 != tappe[1].1 { 0 } else { 1 };
        let last = if tappe[n - 2].1 != tappe[n - 1].1 { n - 1 } else { n - 2 };
        let (mut tl, mut cl) = tappe[first];
        let (mut tv, mut fat, mut bia) = (vec![0.0f32], vec![[0.0f32; 4]], vec![cl]);
        for i in first..last {
            let (tr, cr) = tappe[i + 1];
            if tl < tr {
                let f: [f32; 4] = std::array::from_fn(|k| (cr[k] - cl[k]) / (tr - tl));
                bia.push(std::array::from_fn(|k| cl[k] - f[k] * tl));
                fat.push(f);
                tv.push(tl.clamp(0.0, 1.0));
            }
            tl = tr;
            cl = cr;
        }
        fat.push([0.0; 4]);
        bia.push(cl);
        tv.push(tl.clamp(0.0, 1.0));
        // La matrice dai pixel allo spazio unitario: come `fill_path` (trasforma lo shader) e `push_stages`.
        let tf = self.tf();
        let shader = if tf.is_identity() { Transform::identity() } else { Transform::identity().post_concat(tf) };
        let Some(inv) = shader.invert() else { return true };
        let ts = inv.post_concat(Transform::from_translate(-cx, -cy).post_scale(1.0 / r, 1.0 / r));
        // Le righe e le colonne dove t < t_max (con due pixel di margine): il conto vero è per pixel.
        let (pcx, pcy) = ((cx + self.dx) * s, (cy + self.dy) * s);
        let raggio = pr * t_max + 2.0;
        let (cx0, cy0, cx1, cy1) = self.clip_rect();
        let (pw, ph) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let (cx0, cy0, cx1, cy1) = (cx0.max(0), cy0.max(0), cx1.min(pw), cy1.min(ph));
        let y0 = ((pcy - raggio).floor() as i32).max(cy0);
        let y1 = ((pcy + raggio).ceil() as i32 + 1).min(cy1);
        // Il colore dell'alone è uno solo (cambia solo l'alfa): in ogni tratto il rosso, il verde e il blu valgono
        // `t * 0 + b`, cioè proprio `b`, e si arrotondano una volta per tratto. La matrice del Painter è solo scala
        // e spostamento: `ny` non dipende da x e si calcola una volta per riga (x * 0 + ny = ny).
        let canali: Vec<[u16; 3]> = bia.iter().map(|b| std::array::from_fn(|k| (b[k].max(0.0).min(1.0) * 255.0 + 0.5) as u16)).collect();
        if ts.kx != 0.0 || ts.ky != 0.0 || fat.iter().any(|f| f[0] != 0.0 || f[1] != 0.0 || f[2] != 0.0) || canali.iter().any(|k| *k != canali[0]) {
            return false;
        }
        let x0 = ((pcx - raggio).floor() as i32 - 1).max(cx0);
        let x1 = ((pcx + raggio).ceil() as i32 + 1).min(cx1);
        if x1 <= x0 || y1 <= y0 {
            return true;
        }
        // L'alfa di ogni pixel dipende solo dalla geometria: l'alone fermo (quello in testata, uguale a ogni
        // fotogramma) si tiene fra un fotogramma e l'altro; quello che si muove (scorre con la pagina) si rifà.
        let bits = |v: f32| v.to_bits();
        let chiave: ChiaveAlone = [bits(ts.sx), bits(ts.tx), bits(ts.sy), bits(ts.ty), bits(r), bits(a), u32::from_le_bytes([c.0, c.1, c.2, 0]), x0 as u32, y0 as u32, x1 as u32, y1 as u32];
        let f = self.cache.fotogramma;
        let mappa = match self.cache.aloni.get_mut(&chiave) {
            Some((m, u)) => {
                *u = f;
                m.clone()
            }
            None => {
                let m = Arc::new(MappaAlone::calcola(&ts, &tv, &fat, &bia, (pcx, pcy), raggio, (x0, y0, x1, y1)));
                // Tenuta solo se la stessa chiave torna al fotogramma dopo: mentre si scorre cambia sempre.
                if self.cache.aloni_visti.get(&chiave).is_some_and(|u| f - *u <= 1) {
                    self.cache.aloni.insert(chiave, (m.clone(), f));
                } else {
                    self.cache.aloni_visti.insert(chiave, f);
                }
                m
            }
        };
        let [cr, cg, cb] = canali[0];
        let pwu = pw as usize;
        let data = self.pixmap.data_mut();
        for (k, &(a0, a1)) in mappa.righe.iter().enumerate() {
            let py = y0 as usize + k;
            let base = k * mappa.larga;
            let riga = &mut data[py * pwu * 4..(py + 1) * pwu * 4];
            for j in a0 as usize..a1 as usize {
                let au = mappa.alfa[base + j] as u16;
                if au == 0 {
                    continue;
                }
                let inv = 255 - au;
                let i = (x0 as usize + j) * 4;
                let d = &mut riga[i..i + 4];
                d[0] = (((cr * au + 255) >> 8) + ((d[0] as u16 * inv + 255) >> 8)) as u8;
                d[1] = (((cg * au + 255) >> 8) + ((d[1] as u16 * inv + 255) >> 8)) as u8;
                d[2] = (((cb * au + 255) >> 8) + ((d[2] as u16 * inv + 255) >> 8)) as u8;
                d[3] = (au + ((d[3] as u16 * inv + 255) >> 8)) as u8;
            }
        }
        true
    }

    pub fn disc_a(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        if let Some(p) = PathBuilder::from_circle(cx, cy, r.max(0.1)) {
            self.fill_path(&p, c, a, false);
        }
    }

    /// Un poligono con gli angoli arrotondati di raggio `r` (il poligono va già rimpicciolito di `r`).
    pub fn round_poly(&mut self, pts: &[(f32, f32)], r: f32, c: Rgb, a: f32) {
        let mut pb = PathBuilder::new();
        for (i, p) in pts.iter().enumerate() {
            if i == 0 {
                pb.move_to(p.0, p.1);
            } else {
                pb.line_to(p.0, p.1);
            }
        }
        pb.close();
        let Some(path) = pb.finish() else { return };
        let tf = self.tf();
        let m = maschera_per(&self.clips, path.bounds(), tf, 1.0);
        self.pixmap.fill_path(&path, &color(c, a), FillRule::Winding, tf, m);
        if r > 0.0 {
            let st = Stroke { width: 2.0 * r, line_join: LineJoin::Round, line_cap: LineCap::Round, ..Default::default() };
            self.pixmap.stroke_path(&path, &color(c, a), &st, tf, m);
        }
    }

    /// Un poligono pieno (punti in unità logiche).
    pub fn poly(&mut self, pts: &[(f32, f32)], c: Rgb, a: f32) {
        let mut pb = PathBuilder::new();
        for (i, p) in pts.iter().enumerate() {
            if i == 0 {
                pb.move_to(p.0, p.1);
            } else {
                pb.line_to(p.0, p.1);
            }
        }
        pb.close();
        if let Some(p) = pb.finish() {
            let tf = self.tf();
            let m = maschera_per(&self.clips, p.bounds(), tf, 1.0);
            self.pixmap.fill_path(&p, &color(c, a), FillRule::Winding, tf, m);
        }
    }

    /// Un tracciato qualunque già costruito, in unità logiche.
    pub fn fill_path(&mut self, p: &tiny_skia::Path, c: Rgb, a: f32, evenodd: bool) {
        let tf = self.tf();
        let m = maschera_per(&self.clips, p.bounds(), tf, 1.0);
        self.pixmap.fill_path(p, &color(c, a), if evenodd { FillRule::EvenOdd } else { FillRule::Winding }, tf, m);
    }

    pub fn stroke_path(&mut self, p: &tiny_skia::Path, c: Rgb, lw: f32) {
        let st = Stroke { width: lw, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let tf = self.tf();
        let m = maschera_per(&self.clips, p.bounds(), tf, 8.0);
        self.pixmap.stroke_path(p, &color(c, 1.0), &st, tf, m);
    }

    /// Un'icona del kit (24×24 a tratto) larga `size`, con l'angolo in alto a sinistra in (x, y).
    pub fn icon(&mut self, d: &str, x: f32, y: f32, size: f32, c: Rgb) {
        let k = size / 24.0;
        let Some(path) = super::svgpath::parse(d) else { return };
        let st = Stroke { width: 1.8, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let tf = self.tf().pre_translate(x, y).pre_scale(k, k);
        let m = maschera_per(&self.clips, path.bounds(), tf, 8.0);
        self.pixmap.stroke_path(&path, &color(c, 1.0), &st, tf, m);
    }

    /// Come `icon`, con il tratto sfumato dall'alto (`top`) al basso (`bottom`) e lo spessore `lw` (le icone
    /// «luminose» della barra dell'editor dei PDF).
    pub fn icon_vgrad(&mut self, d: &str, x: f32, y: f32, size: f32, top: Rgb, bottom: Rgb, lw: f32) {
        let k = size / 24.0;
        let Some(path) = super::svgpath::parse(d) else { return };
        let st = Stroke { width: lw, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let stops = vec![
            tiny_skia::GradientStop::new(0.0, tiny_skia::Color::from_rgba8(top.0, top.1, top.2, 255)),
            tiny_skia::GradientStop::new(1.0, tiny_skia::Color::from_rgba8(bottom.0, bottom.1, bottom.2, 255)),
        ];
        let tf = self.tf().pre_translate(x, y).pre_scale(k, k);
        let m = maschera_per(&self.clips, path.bounds(), tf, 8.0);
        match tiny_skia::LinearGradient::new(tiny_skia::Point::from_xy(0.0, 2.0), tiny_skia::Point::from_xy(0.0, 22.0), stops, tiny_skia::SpreadMode::Pad, Transform::identity()) {
            Some(shader) => {
                let paint = Paint { shader, anti_alias: true, ..Default::default() };
                self.pixmap.stroke_path(&path, &paint, &st, tf, m);
            }
            None => self.pixmap.stroke_path(&path, &color(top, 1.0), &st, tf, m),
        }
    }

    /// Come `icon`, girata di `deg` gradi attorno al suo centro (le icone che si muovono sotto il mouse).
    pub fn icon_turned(&mut self, d: &str, x: f32, y: f32, size: f32, c: Rgb, deg: f32) {
        let k = size / 24.0;
        let Some(path) = super::svgpath::parse(d) else { return };
        let st = Stroke { width: 1.8, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let h = size / 2.0;
        let tf = self.tf().pre_translate(x + h, y + h).pre_concat(Transform::from_rotate(deg)).pre_translate(-h, -h).pre_scale(k, k);
        let m = maschera_per(&self.clips, path.bounds(), tf, 8.0);
        self.pixmap.stroke_path(&path, &color(c, 1.0), &st, tf, m);
    }

    /// Come `icon`, ma la forma è piena (le parti piene delle icone dei formati).
    pub fn icon_fill(&mut self, d: &str, x: f32, y: f32, size: f32, c: Rgb) {
        let k = size / 24.0;
        let Some(path) = super::svgpath::parse(d) else { return };
        let tf = self.tf().pre_translate(x, y).pre_scale(k, k);
        let m = maschera_per(&self.clips, path.bounds(), tf, 1.0);
        self.pixmap.fill_path(&path, &color(c, 0.9), FillRule::Winding, tf, m);
    }

    /// Il simbolo Spicchio (la fetta di cedro con sfumature e lucido), quadrato di lato `size`.
    pub fn symbol(&mut self, x: f32, y: f32, size: f32) {
        self.simbolo(false, x, y, size);
    }

    /// Lo stesso simbolo nei colori di Cedro 4 Labs (petrolio con lo spicchio ambra).
    pub fn symbol_labs(&mut self, x: f32, y: f32, size: f32) {
        self.simbolo(true, x, y, size);
    }

    fn simbolo(&mut self, labs: bool, x: f32, y: f32, size: f32) {
        let px = (size * self.scale).round().max(1.0) as u32;
        if let Some(img) = simbolo_png(labs, px) {
            self.image(img, x, y, size, size, 0.0, Fit::Contain);
        }
    }

    /// Lo stemma del Comune, quadrato di lato `size`.
    pub fn stemma(&mut self, quale: crate::edizione::Stemma, x: f32, y: f32, size: f32) {
        if let Some(img) = stemma(quale) {
            self.image(img, x, y, size, size, 0.0, Fit::Contain);
        }
    }

    /// Il simbolo tutto di un colore (per i fondi scuri o le icone piccole).
    pub fn symbol_mono(&mut self, x: f32, y: f32, size: f32, c: Rgb) {
        self.brand(x, y, size / 512.0, 2, Some(c));
    }

    /// Simbolo e scritta «Cedro», alti `h`; con `word` si cambia il colore della scritta (fondi scuri).
    pub fn lockup(&mut self, x: f32, y: f32, h: f32, word: Option<Rgb>) {
        let k = h / 512.0;
        self.symbol(x, y, h);
        if let Some(&(c, contours)) = super::assets::LOCKUP.get(2) {
            let col = word.unwrap_or(((c >> 16) as u8, (c >> 8) as u8, c as u8));
            self.contours(x, y, k, contours, col);
        }
    }

    /// Larghezza della scritta con il simbolo, alta `h`.
    pub fn lockup_width(h: f32) -> f32 {
        h * 1130.0 / 512.0
    }

    fn brand(&mut self, x: f32, y: f32, k: f32, parts: usize, mono: Option<Rgb>) {
        for &(c, contours) in super::assets::LOCKUP.iter().take(parts) {
            let col = mono.unwrap_or(((c >> 16) as u8, (c >> 8) as u8, c as u8));
            self.contours(x, y, k, contours, col);
        }
    }

    fn contours(&mut self, x: f32, y: f32, k: f32, contours: &[&[f32]], c: Rgb) {
        let mut pb = PathBuilder::new();
        for pts in contours {
            for (i, p) in pts.chunks_exact(2).enumerate() {
                let (px, py) = (x + p[0] * k, y + p[1] * k);
                if i == 0 {
                    pb.move_to(px, py);
                } else {
                    pb.line_to(px, py);
                }
            }
            pb.close();
        }
        if let Some(p) = pb.finish() {
            self.fill_path(&p, c, 1.0, true);
        }
    }

    /// Un'immagine stirata esattamente sul riquadro, senza angoli tondi né copie in cache: le tessere di un
    /// vetrino, che cambiano misura a ogni scatto dello zoom. Rispetta il ritaglio.
    pub fn image_rect(&mut self, img: &Image, x: f32, y: f32, w: f32, h: f32) {
        if img.w == 0 || img.h == 0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let tf = self.tf().pre_translate(x, y).pre_scale(w / img.w as f32, h / img.h as f32);
        // Si riempie solo la parte dell'immagine dentro il ritaglio (rettangolare: dentro, la maschera non serve e
        // tiny-skia resta sulla pipeline veloce). Prima si riempiva tutta l'immagine trasformata con la maschera:
        // la panoramica di un vetrino ingrandita alla misura del vetrino passava su tutta la finestra a ogni
        // fotogramma, e ogni tessera prendeva la pipeline lenta.
        let Some(dest) = Rect::from_xywh(0.0, 0.0, img.w as f32, img.h as f32).and_then(|r| r.transform(tf)) else { return };
        let (cx0, cy0, cx1, cy1) = self.clip_rect();
        let (pw, ph) = (self.pixmap.width() as f32, self.pixmap.height() as f32);
        let Some(area) = Rect::from_ltrb(
            dest.left().max(cx0 as f32).max(0.0),
            dest.top().max(cy0 as f32).max(0.0),
            dest.right().min(cx1 as f32).min(pw),
            dest.bottom().min(cy1 as f32).min(ph),
        ) else {
            return;
        };
        if area.width() <= 0.0 || area.height() <= 0.0 {
            return;
        }
        let pm = img.pixmap();
        if stira(&mut self.pixmap, &pm, dest, area) {
            return;
        }
        let paint = Paint {
            shader: tiny_skia::Pattern::new(pm.as_ref().as_ref(), tiny_skia::SpreadMode::Pad, FilterQuality::Bilinear, 1.0, tf),
            anti_alias: true,
            ..Default::default()
        };
        self.pixmap.fill_rect(area, &paint, Transform::identity(), None);
    }

    /// Un'immagine nel riquadro, con gli angoli arrotondati se `r` > 0.
    pub fn image(&mut self, img: &Image, x: f32, y: f32, w: f32, h: f32, r: f32, fit: Fit) {
        if self.image_pronta(img, x, y, w, h, r, fit) {
            return;
        }
        let (iw, ih) = (img.w as f32, img.h as f32);
        let k = match fit {
            Fit::Cover => (w / iw).max(h / ih),
            Fit::Contain => (w / iw).min(h / ih),
        };
        let (dw, dh) = (iw * k, ih * k);
        let (ox, oy) = (x + (w - dw) / 2.0, y + (h - dh) / 2.0);
        // La maschera: il riquadro (arrotondato) dentro la zona già ritagliata. Fuori dal riquadro
        // resta a zero, quindi il conto con il ritaglio si fa solo lì: il costo segue l'immagine, non la finestra.
        let Some(p) = rrect_path(x, y, w, h, r) else { return };
        let (pw, ph) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let Some(b) = p.bounds().transform(self.tf()) else { return };
        let bx0 = (b.left().floor() as i32 - 1).max(0);
        let by0 = (b.top().floor() as i32 - 1).max(0);
        let bx1 = (b.right().ceil() as i32 + 1).min(pw);
        let by1 = (b.bottom().ceil() as i32 + 1).min(ph);
        // Tutto fuori dalla zona ritagliata: non si vedrebbe niente.
        let (cx0, cy0, cx1, cy1) = self.clip_rect();
        if bx1.min(cx1) <= bx0.max(cx0) || by1.min(cy1) <= by0.max(cy0) {
            return;
        }
        let mut mask = Mask::new(self.pixmap.width(), self.pixmap.height()).expect("maschera");
        mask.fill_path(&p, FillRule::Winding, true, self.tf());
        if let Some((_, clip)) = self.clips.last() {
            let (m, c) = (mask.data_mut(), clip.data());
            for row in by0..by1 {
                let (a, z) = ((row * pw + bx0) as usize, (row * pw + bx1) as usize);
                for (m, c) in m[a..z].iter_mut().zip(&c[a..z]) {
                    *m = ((*m as u16 * *c as u16) / 255) as u8;
                }
            }
        }
        let tf = self.tf().pre_translate(ox, oy).pre_scale(k, k);
        let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
        self.pixmap.draw_pixmap(0, 0, img.pixmap().as_ref().as_ref(), &paint, tf, Some(&mask));
    }

    // ---- Testo ----

    pub fn measure(&self, s: &str, size: f32, weight: Weight) -> f32 {
        self.measure_raw(&crate::i18n::tr(s), size, weight)
    }

    /// La misura vera di un testo di progetto `size`.
    fn ts(&self, size: f32) -> f32 {
        (if self.larger { text_size(size) } else { size }) * self.text_scale
    }

    fn measure_raw(&self, s: &str, size: f32, weight: Weight) -> f32 {
        let size = self.ts(size);
        self.fonts.measure(s, size * self.scale, weight) / self.scale
    }

    /// Il testo accorciato con «…» perché stia in `w`.
    pub fn ellipsize(&self, s: &str, size: f32, weight: Weight, w: f32) -> String {
        self.ellipsize_raw(&crate::i18n::tr(s), size, weight, w)
    }

    fn ellipsize_raw(&self, s: &str, size: f32, weight: Weight, w: f32) -> String {
        if self.measure_raw(s, size, weight) <= w {
            return s.to_string();
        }
        let chars: Vec<char> = s.chars().collect();
        let (mut lo, mut hi) = (0, chars.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let t: String = chars[..mid].iter().collect::<String>() + "…";
            if self.measure_raw(&t, size, weight) <= w {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        chars[..lo].iter().collect::<String>().trim_end().to_string() + "…"
    }

    /// Il corpo con cui un testo TRADOTTO sta in `w`: in tedesco, spagnolo… le frasi sono più lunghe,
    /// quindi si rimpicciolisce un poco (fino a circa tre quarti) prima di tagliare. L'italiano e i testi
    /// dell'utente (nomi di file) restano com'erano.
    pub fn fit_size(&self, s: &str, size: f32, weight: Weight, w: f32) -> f32 {
        let t = crate::i18n::tr(s);
        if t.as_ref() == s || self.measure_raw(&t, size, weight) <= w {
            return size;
        }
        for k in [0.94, 0.88, 0.82, 0.76] {
            if self.measure_raw(&t, size * k, weight) <= w {
                return size * k;
            }
        }
        size * 0.76
    }

    fn accessible_text(&mut self,s:&str,x:f32,y:f32,w:f32,h:f32) {
        if self.accessibility_text.is_none(){return;}
        let (cl,ct,cr,cb)=self.clip_rect();
        let r=[((x+self.dx)*self.scale).max(cl as f32),((y+self.dy)*self.scale).max(ct as f32),((x+w+self.dx)*self.scale).min(cr as f32),((y+h+self.dy)*self.scale).min(cb as f32)];
        if r[2]>r[0]&&r[3]>r[1]&&!s.trim().is_empty(){
            let text=crate::i18n::tr(s).into_owned();
            if let Some(nodes)=&mut self.accessibility_text {nodes.push((text,r));}
        }
    }

    /// Una riga di testo centrata in verticale nel riquadro; troppo lunga, finisce con «…».
    pub fn text(&mut self, s: &str, x: f32, y: f32, w: f32, h: f32, size: f32, weight: Weight, c: Rgb, align: Align) {
        self.accessible_text(s,x,y,w,h);
        let size = self.fit_size(s, size, weight, w.max(1.0));
        let s = self.ellipsize_raw(&crate::i18n::tr(s), size, weight, w.max(1.0));
        let tw = self.measure_raw(&s, size, weight);
        let (asc, desc) = self.fonts.extents(self.ts(size), weight);
        let base = y + (h - (asc + desc)) / 2.0 + asc;
        let lx = match align {
            Align::Left => x,
            Align::Center => x + (w - tw) / 2.0,
            Align::Right => x + w - tw,
        };
        self.text_at(&s, lx, base, size, weight, c);
    }

    /// Testo che va a capo nella larghezza `w`, dall'alto; restituisce l'altezza usata.
    /// Con `max_lines` > 0 l'ultima riga finisce con «…».
    pub fn text_wrap(&mut self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: Weight, c: Rgb, line_h: f32, max_lines: usize) -> f32 {
        let lines = self.wrap_lines(s, size, weight, w, max_lines);
        self.accessible_text(s,x,y,w,lines.len() as f32 * line_h * self.ts(size) / size);
        let (asc, _) = self.fonts.extents(self.ts(size), weight);
        let line_h = line_h * self.ts(size) / size;
        for (i, line) in lines.iter().enumerate() {
            self.text_at(line, x, y + asc + (line_h - self.ts(size) * 1.2) / 2.0 + i as f32 * line_h, size, weight, c);
        }
        lines.len() as f32 * line_h
    }

    /// L'altezza che avrà `text_wrap` con gli stessi valori (anche con i caratteri grandi), per disegnare
    /// il riquadro prima del testo.
    pub fn wrap_height(&self, s: &str, size: f32, weight: Weight, w: f32, line_h: f32, max_lines: usize) -> f32 {
        self.wrap_lines(s, size, weight, w, max_lines).len() as f32 * line_h * self.ts(size) / size
    }

    /// Le righe in cui va a capo un testo (`\n` forza l'a capo).
    pub fn wrap_lines(&self, s: &str, size: f32, weight: Weight, w: f32, max_lines: usize) -> Vec<String> {
        let s = &*crate::i18n::tr(s);
        let mut lines: Vec<String> = Vec::new();
        for para in s.split('\n') {
            let mut cur = String::new();
            for word in para.split(' ') {
                let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if !cur.is_empty() && self.measure_raw(&next, size, weight) > w {
                    lines.push(std::mem::take(&mut cur));
                    cur = word.to_string();
                } else {
                    cur = next;
                }
            }
            lines.push(cur);
        }
        if max_lines > 0 && lines.len() > max_lines {
            let rest = lines[max_lines - 1..].join(" ");
            lines.truncate(max_lines - 1);
            lines.push(self.ellipsize_raw(&rest, size, weight, w));
        }
        lines
    }

    /// Testo con la linea di base in `base`, a partire da `x` (unità logiche).
    pub fn text_at(&mut self, s: &str, x: f32, base: f32, size: f32, weight: Weight, c: Rgb) {
        let size = self.ts(size);
        let s_px = size * self.scale;
        let mut pen = (x + self.dx) * self.scale;
        let base_px = ((base + self.dy) * self.scale).round();
        let (cx0, cy0, cx1, cy1) = self.clip_rect();
        let (pw, ph) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let size_key = (s_px * 4.0).round() as u32;
        // Un'etichetta messa a coordinate assurde (un picco a miliardi di punti in un file rovinato)
        // faceva andare in overflow i conti in pixel: fuori dallo schermo non si disegna.
        const LONTANO: f32 = 1e7;
        if !(base_px.abs() < LONTANO) {
            return;
        }
        for ch in s.chars() {
            let (face, gid) = self.fonts.glyph(weight, ch);
            let adv = self.fonts.advance(face, gid, s_px);
            if !(pen.abs() < LONTANO) {
                if pen > 0.0 || !pen.is_finite() {
                    break;
                }
                pen += adv;
                continue;
            }
            let ix = pen.floor();
            let sub = ((pen - ix) * 4.0).floor() as u8;
            let key: GlyphKey = (Arc::as_ptr(&face.data) as *const () as usize ^ face.index as usize, gid.to_u32(), size_key, sub);
            let glyph = self.cache.glyphs.entry(key).or_insert_with(|| raster_glyph(face, gid, s_px, sub as f32 / 4.0));
            if let Some(g) = glyph {
                let ox = ix as i32 + g.left;
                let oy = base_px as i32 + g.top;
                let data = self.pixmap.data_mut();
                for gy in 0..g.h {
                    let py = oy + gy;
                    if py < cy0.max(0) || py >= cy1.min(ph) {
                        continue;
                    }
                    for gx in 0..g.w {
                        let px = ox + gx;
                        if px < cx0.max(0) || px >= cx1.min(pw) {
                            continue;
                        }
                        let cov = g.mask[(gy * g.w + gx) as usize] as u32;
                        if cov == 0 {
                            continue;
                        }
                        let i = ((py * pw + px) * 4) as usize;
                        let inv = 255 - cov;
                        data[i] = ((c.0 as u32 * cov + data[i] as u32 * inv) / 255) as u8;
                        data[i + 1] = ((c.1 as u32 * cov + data[i + 1] as u32 * inv) / 255) as u8;
                        data[i + 2] = ((c.2 as u32 * cov + data[i + 2] as u32 * inv) / 255) as u8;
                        data[i + 3] = (cov + data[i + 3] as u32 * inv / 255) as u8;
                    }
                }
            }
            pen += adv;
        }
    }

    /// Salva l'immagine in PNG (per le fotografie delle prove).
    pub fn save_png(&self, path: &std::path::Path) -> Result<(), String> {
        let mut rgba = self.pixmap.data().to_vec();
        for px in rgba.chunks_exact_mut(4) {
            let a = px[3] as u32;
            if a > 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = (*c as u32 * 255 / a).min(255) as u8;
                }
            }
        }
        image::save_buffer(path, &rgba, self.pixmap.width(), self.pixmap.height(), image::ColorType::Rgba8).map_err(|e| e.to_string())
    }

    /// I pixel finiti, BGRA premoltiplicati come li vuole Windows. Consuma il pittore: niente copia del fotogramma.
    pub fn bgra(self) -> Vec<u8> {
        let mut out = self.pixmap.take();
        for p in out.as_chunks_mut::<4>().0 {
            *p = [p[2], p[1], p[0], p[3]];
        }
        out
    }

    /// I punti così come sono disegnati (RGBA premoltiplicati), per chi li prende senza scambi.
    pub fn rgba(self) -> Vec<u8> {
        self.pixmap.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::THEMES;

    /// Una foto di prova: sfumature, bordi netti e un po' di trama.
    fn foto(w: u32, h: u32, alfa: bool) -> Image {
        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                let netto = if (x / 16 + y / 16) % 2 == 0 { 200 } else { 40 };
                [(x * 255 / w) as u8, netto, ((x * 7 + y * 3) % 97) as u8 + 60, if alfa { (y * 255 / h) as u8 } else { 255 }]
            })
            .collect();
        Image::from_rgba(w, h, &rgba).unwrap()
    }

    #[test]
    fn la_tessera_stirata_e_quella_di_tiny_skia() {
        for alfa in [false, true] {
            let img = foto(256, 200, alfa);
            let pm = img.pixmap();
            for (x, y, w, h) in [(10.0, 20.0, 256.0, 200.0), (0.0, 0.0, 180.0, 141.0), (-300.0, -200.0, 2000.0, 1562.0), (33.0, 7.0, 411.0, 300.0)] {
                let dest = Rect::from_xywh(x, y, w, h).unwrap();
                let (mut veloce, mut vecchio) = (Pixmap::new(500, 400).unwrap(), Pixmap::new(500, 400).unwrap());
                for p in [&mut veloce, &mut vecchio] {
                    p.fill(tiny_skia::Color::from_rgba8(30, 90, 160, 255));
                }
                let area = Rect::from_ltrb(dest.left().max(0.0), dest.top().max(0.0), dest.right().min(500.0), dest.bottom().min(400.0)).unwrap();
                assert!(stira(&mut veloce, &pm, dest, area));
                let tf = Transform::from_translate(x, y).pre_scale(w / 256.0, h / 200.0);
                let paint = Paint { shader: tiny_skia::Pattern::new(pm.as_ref().as_ref(), tiny_skia::SpreadMode::Pad, FilterQuality::Bilinear, 1.0, tf), anti_alias: true, ..Default::default() };
                vecchio.fill_rect(area, &paint, Transform::identity(), None);
                let (mut max, mut somma) = (0u32, 0u64);
                for (a, b) in veloce.data().iter().zip(vecchio.data()) {
                    let d = a.abs_diff(*b) as u32;
                    max = max.max(d);
                    somma += d as u64;
                }
                let media = somma as f64 / veloce.data().len() as f64;
                assert!(max <= 3 && media < 0.5, "tessera {x},{y} {w}×{h} (alfa {alfa}): differenza massima {max}, media {media:.3}");
            }
            // I bordi a metà pixel restano a tiny-skia, che li sfuma.
            let mut p = Pixmap::new(100, 100).unwrap();
            let r = Rect::from_xywh(10.5, 10.0, 50.0, 50.0).unwrap();
            assert!(!stira(&mut p, &pm, r, r));
        }
    }

    /// Il velo delle didascalie scurisce riga dopo riga: dove si toccavano le fasce restavano righine più scure.
    #[test]
    fn il_velo_scende_senza_righine() {
        let fonts = Fonts::system();
        for scala in [0.85, 1.0, 1.275, 1.5] {
            let mut cache = GlyphCache::new();
            let mut p = Painter::new(120, 400, scala, &fonts, &mut cache);
            p.clear((255, 255, 255));
            p.velo(10.3, 20.4, 60.0, 180.7, (0, 0, 0), 1.4, 0.96);
            let colonna: Vec<u8> = (0..400).map(|y| p.pixmap.data()[(y * 120 + 40) * 4]).collect();
            let fine = ((20.4 + 180.7) * scala).floor() as usize;
            assert!(colonna[..fine].windows(2).all(|w| w[1] <= w[0]), "scala {scala}: {colonna:?}");
            assert!(colonna[fine - 1] < 20 && colonna[fine] == 255, "scala {scala}: in fondo {} e poi {}", colonna[fine - 1], colonna[fine]);
        }
    }

    #[test]
    fn la_miniatura_stretta_pesa_meno_e_si_riapre_uguale() {
        for alfa in [false, true] {
            let img = foto(360, 270, alfa);
            let stretta = img.stretta();
            assert_eq!((stretta.w, stretta.h), (360, 270));
            assert!(stretta.peso() * (if alfa { 1 } else { 4 }) < img.peso(), "alfa {alfa}: {} byte", stretta.peso());
            let (a, b) = (img.pixmap(), stretta.pixmap());
            let somma: u64 = a.data().iter().zip(b.data()).map(|(a, b)| a.abs_diff(*b) as u64).sum();
            let media = somma as f64 / a.data().len() as f64;
            // Con le trasparenze i pixel sono proprio gli stessi; le foto passano da un JPEG al 90%.
            assert!(if alfa { somma == 0 } else { media < 3.0 }, "alfa {alfa}: differenza media {media:.2}");
            // Stringerla due volte non cambia niente, e la cache la riconosce.
            assert_eq!(stretta.stretta().chi(), stretta.chi());
        }
    }

    #[test]
    fn text_is_two_points_bigger_and_titles_one() {
        assert_eq!(text_size(13.0), 15.0);
        assert_eq!(text_size(21.0), 23.0);
        assert_eq!(text_size(34.0), 35.0);
    }

    #[test]
    fn every_theme_has_a_font_that_covers_italian() {
        for theme in THEMES {
            let fonts = Fonts::for_theme(theme);
            for weight in [Weight::Regular, Weight::Semibold, Weight::Bold] {
                let accented = fonts.measure("àèéìòù « » € · … → × –", 18.0, weight);
                assert!(accented > 100.0, "{theme:?} {weight:?}");
                // Se mancasse un segno si userebbe il carattere di riserva: le larghezze tonde lo tradirebbero.
                let (face, g) = fonts.glyph(weight, 'è');
                assert!(face.font().charmap().map('è') == Some(g), "{theme:?} senza «è»");
            }
        }
    }

    #[test]
    fn draws_text_shapes_icons_and_logo() {
        let fonts = Fonts::system();
        let mut cache = GlyphCache::new();
        let mut p = Painter::new(400, 160, 1.0, &fonts, &mut cache);
        p.clear((255, 255, 255));
        p.rrect(10.0, 10.0, 180.0, 44.0, 8.0, Some((0, 94, 142)), None);
        p.text("Converti 3 file", 10.0, 10.0, 180.0, 44.0, 18.0, Weight::Semibold, (255, 255, 255), Align::Center);
        p.icon(crate::ui::assets::FOLDER, 210.0, 20.0, 24.0, (23, 43, 58));
        p.lockup(250.0, 10.0, 40.0, None);
        p.text("Un testo molto lungo che va accorciato", 10.0, 70.0, 150.0, 24.0, 16.0, Weight::Regular, (0, 0, 0), Align::Left);
        let dark = p.pixmap.data().chunks_exact(4).filter(|px| px[0] < 128 && px[1] < 128).count();
        assert!(dark > 500, "si è disegnato poco: {dark}");
        if let Some(dir) = std::env::var_os("CEDRO_UI_SHOTS") {
            p.save_png(&std::path::Path::new(&dir).join("gfx.png")).unwrap();
        }
    }

    /// Il disegno di prima: maschera grande quanto tutto il fotogramma, moltiplicata per il ritaglio.
    fn image_full_mask(p: &mut Painter, img: &Image, x: f32, y: f32, w: f32, h: f32, r: f32, fit: Fit) {
        let (iw, ih) = (img.w as f32, img.h as f32);
        let k = match fit {
            Fit::Cover => (w / iw).max(h / ih),
            Fit::Contain => (w / iw).min(h / ih),
        };
        let (ox, oy) = (x + (w - iw * k) / 2.0, y + (h - ih * k) / 2.0);
        let mut mask = Mask::new(p.pixmap.width(), p.pixmap.height()).unwrap();
        if let Some(path) = rrect_path(x, y, w, h, r) {
            mask.fill_path(&path, FillRule::Winding, true, p.tf());
        }
        if let Some((_, clip)) = p.clips.last() {
            for (m, c) in mask.data_mut().iter_mut().zip(clip.data()) {
                *m = ((*m as u16 * *c as u16) / 255) as u8;
            }
        }
        let tf = p.tf().pre_translate(ox, oy).pre_scale(k, k);
        let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
        p.pixmap.draw_pixmap(0, 0, img.pixmap().as_ref().as_ref(), &paint, tf, Some(&mask));
    }

    #[test]
    fn image_matches_full_frame_mask() {
        let fonts = Fonts::system();
        let rgba: Vec<u8> = (0..64 * 40).flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 6) as u8, 120, if i % 7 == 0 { 200 } else { 255 }]).collect();
        let img = Image::from_rgba(64, 40, &rgba).unwrap();
        let cases = [(10.0, 15.0, 80.0, 60.0, 6.0, Fit::Cover), (-20.0, 40.0, 90.0, 50.0, 4.0, Fit::Contain), (30.0, -30.0, 70.0, 70.0, 0.0, Fit::Cover), (300.0, 10.0, 40.0, 40.0, 5.0, Fit::Cover)];
        for clip in [None, Some((20.0, 25.0, 100.0, 40.0))] {
            for (x, y, w, h, r, fit) in cases {
                let (mut c1, mut c2) = (GlyphCache::new(), GlyphCache::new());
                let mut a = Painter::new(200, 130, 1.5, &fonts, &mut c1);
                let mut b = Painter::new(200, 130, 1.5, &fonts, &mut c2);
                for p in [&mut a, &mut b] {
                    p.clear((240, 240, 240));
                    if let Some((cx, cy, cw, ch)) = clip {
                        p.push_clip(cx, cy, cw, ch);
                    }
                    p.dy = -7.3;
                }
                a.image(&img, x, y, w, h, r, fit);
                image_full_mask(&mut b, &img, x, y, w, h, r, fit);
                // L'immagine ora si prepara una volta sola, già ridotta e arrotondata, e si posa sui pixel
                // interi: rispetto al disegno con la maschera a tutto schermo cambiano solo i bordi di
                // mezzo pixel. Stessa immagine, stesso posto, stesso ritaglio: differenza media minima.
                let diff: u64 = a.pixmap.data().iter().zip(b.pixmap.data()).map(|(p, q)| (*p as i32 - *q as i32).unsigned_abs() as u64).sum();
                let media = diff as f64 / a.pixmap.data().len() as f64;
                assert!(media < 3.0, "immagine diversa: {clip:?} {x} {y} (differenza media {media:.2})");
            }
        }
    }

    #[test]
    fn immagine_con_ritaglio_oltre_il_foglio() {
        // Un ritaglio più grande della finestra (lista più alta della finestra piccola) e un'immagine che
        // esce in basso e a destra: si disegna la parte dentro il foglio, senza uscire dai suoi pixel.
        let fonts = Fonts::system();
        let mut cache = GlyphCache::new();
        let rgba = vec![200u8; 32 * 32 * 4];
        let img = Image::from_rgba(32, 32, &rgba).unwrap();
        let mut p = Painter::new(100, 100, 1.0, &fonts, &mut cache);
        p.clear((255, 255, 255));
        p.push_clip(0.0, 0.0, 300.0, 300.0);
        p.image(&img, 80.0, 80.0, 40.0, 40.0, 0.0, Fit::Cover);
        p.image(&img, 70.0, 10.0, 60.0, 30.0, 4.0, Fit::Contain);
        assert_ne!(&p.pixmap.data()[(99 * 100 + 99) * 4..][..3], &[255, 255, 255]);
    }

    #[test]
    fn le_immagini_preparate_non_crescono_senza_limite() {
        // Venti misure diverse di una pagina grande (finestra che si ridimensiona): 4 MB l'una.
        let mut cache = GlyphCache::new();
        let orig = Image::from_rgba(1, 1, &[0, 0, 0, 255]).unwrap();
        for i in 0..40u32 {
            cache.nuovo_fotogramma();
            let f = cache.fotogramma;
            cache.immagini.insert((0, 1000 + i, 1000, 0, false), (orig.clone(), Arc::new(Pixmap::new(1000 + i, 1000).unwrap()), f));
        }
        cache.nuovo_fotogramma();
        let peso: usize = cache.immagini.values().map(|(_, pm, _)| pm.data().len()).sum();
        assert!(peso <= IMMAGINI_MAX_BYTE, "{} MB tenuti", peso >> 20);
        assert!(!cache.immagini.is_empty(), "quella dell'ultimo fotogramma resta");
    }

    #[test]
    fn riquadri_veloci_come_il_tracciato() {
        // Il riquadro grande fatto a rettangoli e angoli deve venire come il tracciato intero, anche
        // trasparente, con un ritaglio e con l'ombra (che sotto l'oggetto non si disegna).
        let fonts = Fonts::system();
        for (clip, alfa) in [(None, 1.0), (Some((15.0, 12.0, 160.0, 90.0)), 0.45)] {
            let (mut c1, mut c2) = (GlyphCache::new(), GlyphCache::new());
            let mut a = Painter::new(400, 260, 2.0, &fonts, &mut c1);
            let mut b = Painter::new(400, 260, 2.0, &fonts, &mut c2);
            for p in [&mut a, &mut b] {
                p.clear((240, 242, 245));
                if let Some((x, y, w, h)) = clip {
                    p.push_clip(x, y, w, h);
                }
                p.dy = -0.3;
            }
            a.rrect_a(10.3, 8.6, 170.2, 110.7, 18.0, (20, 90, 140), alfa);
            if let Some(path) = rrect_path(10.3, 8.6, 170.2, 110.7, 18.0) {
                let tf = b.tf();
                let m = b.clips.last().map(|(_, m)| Mask::clone(m));
                b.pixmap.fill_path(&path, &color((20, 90, 140), alfa), FillRule::Winding, tf, m.as_ref());
            }
            let peggiore = a.pixmap.data().iter().zip(b.pixmap.data()).map(|(p, q)| (*p as i32 - *q as i32).unsigned_abs()).max().unwrap_or(0);
            assert!(peggiore <= 40, "riquadro diverso: {clip:?} (scarto {peggiore})");
            let diff: u64 = a.pixmap.data().iter().zip(b.pixmap.data()).map(|(p, q)| (*p as i32 - *q as i32).unsigned_abs() as u64).sum();
            assert!((diff as f64 / a.pixmap.data().len() as f64) < 0.5, "riquadro diverso: {clip:?}");
        }
    }

    #[test]
    fn velatura_uguale_al_bit_a_tiny_skia() {
        // Il riempimento a mano dei rettangoli trasparenti (velature, strati delle ombre) deve fare gli stessi
        // conti di tiny-skia, che traccia gli angoli: su ogni fondo e con ogni alfa, anche le quasi trasparenti.
        let fonts = Fonts::system();
        let mut cache = GlyphCache::new();
        let (w, h) = (256u32, 24u32);
        let fondo: Vec<u8> = (0..w * h).flat_map(|i| [(i % w) as u8, (255 - i % w) as u8, ((i % w) * 7 % 256) as u8, 255]).collect();
        for c in [(0, 0, 0), (255, 255, 255), (20, 90, 140), (233, 84, 32)] {
            for a8 in (1..=255u32).step_by(3).chain([254, 255]) {
                let a = a8 as f32 / 255.0;
                let mut p = Painter::new(w, h, 1.0, &fonts, &mut cache);
                p.pixmap.data_mut().copy_from_slice(&fondo);
                p.fill_a(3.0, 2.0, 250.0, 20.0, c, a);
                let mut q = Pixmap::new(w, h).unwrap();
                q.data_mut().copy_from_slice(&fondo);
                q.fill_rect(Rect::from_xywh(3.0, 2.0, 250.0, 20.0).unwrap(), &color(c, a), Transform::identity(), None);
                assert!(p.pixmap.data() == q.data(), "velatura diversa da tiny-skia: colore {c:?}, alfa {a8}");
            }
        }
    }

    #[test]
    fn ombra_senza_scalino_fra_lati_e_angoli() {
        // Una scheda della Guida sul fondo scuro, alla scala del telefono: l'ombra fatta a pezzi (rettangoli a mano
        // e angoli tracciati) deve venire come i sei strati tracciati interi da tiny-skia. Prima sotto il tratto
        // dritto veniva più scura di 6-8 livelli che sotto gli angoli, con lo scalino a vista.
        let fonts = Fonts::system();
        let (fondo, scheda) = ((27, 19, 37), (37, 30, 47));
        let (x, y, w, h, r) = (14.6, 186.9, 363.6, 300.0, 16.0);
        for (spread, a, dy) in [(10.0, 0.35, 4.0), (8.0, 0.3, 3.0), (12.0, 0.4, 6.0)] {
            let (mut c1, mut c2) = (GlyphCache::new(), GlyphCache::new());
            let mut veloce = Painter::new(1080, 1500, 2.75, &fonts, &mut c1);
            let mut tracciata = Painter::new(1080, 1500, 2.75, &fonts, &mut c2);
            for p in [&mut veloce, &mut tracciata] {
                p.clear(fondo);
                p.dy = -12.4;
            }
            veloce.shadow_pieno(x, y, w, h, r, spread, a, dy);
            veloce.rrect_a(x, y, w, h, r, scheda, 1.0);
            let steps = 6;
            for i in (1..=steps).rev() {
                let k = i as f32 / steps as f32;
                let g = spread * k;
                let al = a / steps as f32 * (1.0 - k * 0.6);
                let path = rrect_path(x - g, y - g + dy, w + 2.0 * g, h + 2.0 * g, r + g).unwrap();
                let tf = tracciata.tf();
                tracciata.pixmap.fill_path(&path, &color((0, 0, 0), al), FillRule::Winding, tf, None);
            }
            let path = rrect_path(x, y, w, h, r).unwrap();
            let tf = tracciata.tf();
            tracciata.pixmap.fill_path(&path, &color(scheda, 1.0), FillRule::Winding, tf, None);
            // Fuori dalla scheda (il suo bordo sfumato si calcola in due modi, come in `riquadri_veloci_come_il_tracciato`):
            // l'ombra deve venire come quella tracciata, a meno dei bordi sfumati di ogni strato.
            let (sx0, sy0) = (x * 2.75 - 1.0, (y - 12.4) * 2.75 - 1.0);
            let (sx1, sy1) = ((x + w) * 2.75 + 1.0, (y - 12.4 + h) * 2.75 + 1.0);
            let (mut peggiore, mut diversi, mut tutti) = (0u8, 0usize, 0usize);
            for (i, (pv, pt)) in veloce.pixmap.data().chunks_exact(4).zip(tracciata.pixmap.data().chunks_exact(4)).enumerate() {
                let (px, py) = ((i % 1080) as f32, (i / 1080) as f32);
                if px + 1.0 > sx0 && px < sx1 && py + 1.0 > sy0 && py < sy1 {
                    continue;
                }
                let d = pv.iter().zip(pt).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
                peggiore = peggiore.max(d);
                diversi += (d > 0) as usize;
                tutti += 1;
            }
            assert!(peggiore <= 2, "ombra diversa dal tracciato: scarto {peggiore} (spread {spread}, alfa {a})");
            assert!(diversi * 100 < tutti, "ombra diversa dal tracciato in {diversi} pixel su {tutti} (spread {spread}, alfa {a})");
            // Lo scalino che si vedeva: sotto la scheda, la colonna dove finisce l'angolo e quella dove comincia il
            // tratto dritto devono avere lo stesso colore.
            let xa = ((x + r) * 2.75).ceil() as usize;
            let dati = veloce.pixmap.data();
            for py in (sy1.ceil() as usize)..(((y - 12.4 + h + dy + spread) * 2.75) as usize) {
                let (sx, dx) = ((py * 1080 + xa - 1) * 4, (py * 1080 + xa) * 4);
                let salto = dati[sx..sx + 3].iter().zip(&dati[dx..dx + 3]).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
                assert!(salto <= 1, "scalino di {salto} livelli fra angolo e lato alla riga {py} (spread {spread}, alfa {a})");
            }
        }
    }

    /// L'alone come lo disegnava tiny-skia (il riferimento di `glow_veloce`).
    fn alone_tiny_skia(p: &mut Painter, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        let tf = p.tf();
        let path = PathBuilder::from_circle(cx, cy, r.max(0.1)).unwrap();
        let m = maschera_per(&p.clips, path.bounds(), tf, 1.0).cloned();
        bagliore(&mut p.pixmap, cx, cy, r, c, a, tf, m.as_ref());
    }

    #[test]
    fn alone_veloce_uguale_al_bit_a_tiny_skia() {
        // Scala del telefono e del computer, spostamenti frazionari, ritaglio, centro fuori dal foglio, due volte di
        // seguito (la seconda dalla cache) e su un fondo già disegnato.
        let fonts = Fonts::system();
        for (scala, dx, dy, clip, (cx, cy, r), a) in [
            (2.75, 0.0, 27.0, None, (58.9, 21.0, 490.0), 1.0),
            (2.75, 0.0, 27.0, Some((8.0, 64.3, 360.0, 300.0)), (188.0, 190.7, 259.2), 0.5),
            (1.0, 0.0, 0.0, None, (150.0, 140.0, 100.0), 0.6),
            (1.5, 3.3, -7.1, Some((0.0, 0.0, 200.0, 120.0)), (-20.0, 60.0, 180.0), 0.3),
        ] {
            let (mut c1, mut c2) = (GlyphCache::new(), GlyphCache::new());
            let mut a1 = Painter::new(540, 700, scala, &fonts, &mut c1);
            let mut b1 = Painter::new(540, 700, scala, &fonts, &mut c2);
            for p in [&mut a1, &mut b1] {
                p.clear((20, 18, 26));
                p.rrect(10.0, 30.0, 120.0, 80.0, 12.0, Some((200, 120, 40)), None);
                p.dx = dx;
                p.dy = dy;
                if let Some((x, y, w, h)) = clip {
                    p.push_clip(x, y, w, h);
                }
            }
            for _ in 0..3 {
                assert!(a1.glow_veloce(cx, cy, r, (110, 70, 200), a), "deve usare la via veloce");
                alone_tiny_skia(&mut b1, cx, cy, r, (110, 70, 200), a);
                assert!(a1.pixmap.data() == b1.pixmap.data(), "alone diverso a scala {scala}, raggio {r}");
                a1.cache.nuovo_fotogramma();
            }
        }
    }

    #[test]
    fn shows_y_follows_clip_and_scroll() {
        let fonts = Fonts::system();
        let mut cache = GlyphCache::new();
        let mut p = Painter::new(200, 200, 2.0, &fonts, &mut cache);
        p.push_clip(0.0, 20.0, 100.0, 40.0);
        assert!(p.shows_y(30.0, 10.0));
        assert!(p.shows_y(0.0, 20.0));
        assert!(!p.shows_y(80.0, 10.0));
        assert!(!p.shows_y(-20.0, 10.0));
        p.dy -= 70.0;
        assert!(p.shows_y(100.0, 10.0));
        assert!(!p.shows_y(30.0, 10.0));
    }

    #[test]
    fn bagliore_copiato_uguale_a_quello_disegnato() {
        let fonts = Fonts::system();
        let mut cache = GlyphCache::new();
        let c = (90, 160, 240);
        let mut p = Painter::new(300, 300, 1.0, &fonts, &mut cache);
        p.clear((20, 20, 30));
        p.glow(150.0, 140.0, 100.0, c, 0.6);
        p.glow(150.0, 140.0, 100.0, c, 0.6);
        let mut q = Pixmap::new(300, 300).unwrap();
        q.fill(tiny_skia::Color::from_rgba8(20, 20, 30, 255));
        bagliore(&mut q, 150.0, 140.0, 100.0, c, 0.6, Transform::identity(), None);
        bagliore(&mut q, 150.0, 140.0, 100.0, c, 0.6, Transform::identity(), None);
        // Il secondo alone (uguale, nello stesso fotogramma) è già fermo: resta in cache. Uguale al bit a tiny-skia.
        assert!(p.pixmap.data() == q.data(), "alone diverso da tiny-skia");
        assert_eq!(p.cache.aloni.len(), 1);
    }

    #[test]
    fn fondo_sfumato_veloce_uguale_a_tiny_skia() {
        let fonts = Fonts::system();
        let mut cache = GlyphCache::new();
        let (top, bottom) = ((10, 40, 90), (200, 120, 30));
        let mut p = Painter::new(320, 240, 1.0, &fonts, &mut cache);
        p.clear((0, 0, 0));
        p.rrect_vgrad(0.0, 0.0, 320.0, 240.0, 0.0, top, bottom);
        let stops = vec![
            tiny_skia::GradientStop::new(0.0, tiny_skia::Color::from_rgba8(top.0, top.1, top.2, 255)),
            tiny_skia::GradientStop::new(1.0, tiny_skia::Color::from_rgba8(bottom.0, bottom.1, bottom.2, 255)),
        ];
        let shader = tiny_skia::LinearGradient::new(tiny_skia::Point::from_xy(0.0, 0.0), tiny_skia::Point::from_xy(0.0, 240.0), stops, tiny_skia::SpreadMode::Pad, Transform::identity()).unwrap();
        let mut q = Pixmap::new(320, 240).unwrap();
        q.fill_rect(Rect::from_xywh(0.0, 0.0, 320.0, 240.0).unwrap(), &Paint { shader, ..Default::default() }, Transform::identity(), None);
        let max = p.pixmap.data().iter().zip(q.data()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(max <= 2, "differenza {max}");
    }

    #[test]
    fn immagine_scalata_come_tiny_skia() {
        // Le foto della pagina iniziale: scalate con pic-scale devono venire come col bicubico di tiny-skia di
        // prima (stesso filtro di Mitchell), angoli arrotondati compresi.
        let jpg = image::load_from_memory(include_bytes!("../../assets/cedro/immagini.jpg")).unwrap().to_rgba8();
        let img = Image::from_rgba(jpg.width(), jpg.height(), jpg.as_raw()).unwrap();
        for &(dw, dh, r, fit) in &[(490u32, 330u32, 20.0f32, Fit::Cover), (612, 412, 20.0, Fit::Cover), (300, 300, 0.0, Fit::Contain), (240, 180, 16.0, Fit::Cover), (960, 400, 24.0, Fit::Cover)] {
            let nuova = immagine_scalata(&img, dw, dh, r, fit).unwrap();
            let mut vecchia = Pixmap::new(dw, dh).unwrap();
            let (iw, ih) = (img.w as f32, img.h as f32);
            let k = match fit {
                Fit::Cover => (dw as f32 / iw).max(dh as f32 / ih),
                Fit::Contain => (dw as f32 / iw).min(dh as f32 / ih),
            };
            let tf = Transform::from_translate((dw as f32 - iw * k) / 2.0, (dh as f32 - ih * k) / 2.0).pre_scale(k, k);
            let mut mask = Mask::new(dw, dh).unwrap();
            if let Some(path) = rrect_path(0.0, 0.0, dw as f32, dh as f32, r) {
                mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
            }
            vecchia.draw_pixmap(0, 0, img.pixmap().as_ref().as_ref(), &PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() }, tf, Some(&mask));
            let d: Vec<u32> = nuova.data().iter().zip(vecchia.data()).map(|(a, b)| a.abs_diff(*b) as u32).collect();
            let media = d.iter().sum::<u32>() as f64 / d.len() as f64;
            let mut ordinate = d.clone();
            ordinate.sort_unstable();
            let p99 = ordinate[ordinate.len() * 99 / 100];
            // La trasparenza (angoli arrotondati, e con `Contain` le fasce vuote) uguale; con `Contain` tiny-skia
            // sfuma anche la prima e l'ultima riga dell'immagine, che qui cadono su un pixel intero.
            let alfa = nuova.data().iter().zip(vecchia.data()).skip(3).step_by(4).filter(|(a, b)| a.abs_diff(**b) > 2).count();
            let alfa_ok = if fit == Fit::Cover { alfa == 0 } else { alfa <= 2 * (dw + dh) as usize };
            assert!(media < 1.5 && p99 <= 25 && alfa_ok, "{dw}×{dh} {fit:?}: media {media:.2}, 99° percentile {p99}, trasparenza diversa in {alfa} punti");
        }
    }

    #[test]
    fn fondo_arrotondato_sfumato_veloce_uguale_a_tiny_skia() {
        // Il fondo del centro di Labs: fasce con gli angoli da tiny-skia, righe in mezzo a colore pieno. Deve
        // venire come il riquadro intero di tiny-skia, anche a scale frazionarie, spostato e ritagliato.
        let fonts = Fonts::system();
        let mut cache = GlyphCache::new();
        let (top, bottom) = ((246, 248, 252), (226, 232, 244));
        for &(s, x, y, w, h, r, dx, dy, clip) in &[
            (1.0f32, 12.0f32, 10.0f32, 290.0f32, 210.0f32, 16.0f32, 0.0f32, 0.0f32, None),
            (1.25, 7.3, 5.6, 230.0, 170.0, 16.0, 0.0, 0.0, None),
            (1.5, 3.7, 2.2, 190.0, 140.0, 16.0, 4.5, 3.25, None),
            (1.25, 7.3, 5.6, 230.0, 170.0, 16.0, 2.0, 1.5, Some((20.0f32, 30.0f32, 150.0f32, 100.0f32))),
            (2.0, 4.0, 4.0, 150.0, 110.0, 40.0, 0.0, 0.0, None),
        ] {
            let (pw, ph) = (320u32, 240u32);
            let mut p = Painter::new(pw, ph, s, &fonts, &mut cache);
            p.clear((0, 0, 0));
            p.dx = dx;
            p.dy = dy;
            if let Some((cx, cy, cw, ch)) = clip {
                p.push_clip(cx, cy, cw, ch);
            }
            p.rrect_vgrad(x, y, w, h, r, top, bottom);
            let mut q = Pixmap::new(pw, ph).unwrap();
            q.fill(tiny_skia::Color::BLACK);
            let tf = Transform::from_translate(dx, dy).post_scale(s, s);
            let path = rrect_path(x, y, w, h, r).unwrap();
            let paint = Paint { shader: vgrad_shader(y, h, top, bottom).unwrap(), anti_alias: true, ..Default::default() };
            let m = clip.map(|(cx, cy, cw, ch)| {
                let mut m = Mask::new(pw, ph).unwrap();
                let (x0, y0) = ((cx + dx) * s, (cy + dy) * s);
                let r = Rect::from_ltrb(x0.floor(), y0.floor(), (x0 + cw * s).ceil(), (y0 + ch * s).ceil()).unwrap();
                m.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, false, Transform::identity());
                m
            });
            q.fill_path(&path, &paint, FillRule::Winding, tf, m.as_ref());
            // Sulle due colonne di bordo a sinistra e a destra tiny-skia conta la copertura a quarti di pixel,
            // le righe a colore pieno la contano esatta: lì una differenza fino a un ottavo di pixel è giusta.
            let (bx0, bx1) = (((x + dx) * s).floor() as u32, ((x + w + dx) * s).floor() as u32);
            for (i, (a, b)) in p.pixmap.data().iter().zip(q.data()).enumerate() {
                let (px, py) = ((i / 4) as u32 % pw, (i / 4) as u32 / pw);
                let tolleranza = if px == bx0 || px == bx1 { 34 } else { 2 };
                let d = a.abs_diff(*b);
                assert!(d <= tolleranza, "scala {s}, spostamento {dx},{dy}, ritaglio {clip:?}: differenza {d} nel punto {px},{py}");
            }
        }
    }
}

