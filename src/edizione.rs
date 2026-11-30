//! Compatibilità degli asset della vecchia edizione Bondeno, ritirata sul desktop.
//! Le preferenze desktop risolvono sempre un tema del catalogo attuale.
//! Lo stemma è l'originale del sito del Comune (assets/bondeno/FONTE.md): si mostra così com'è, mai ritoccato.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::ui::theme::{ThemeId, THEMES};

static TEMA: AtomicUsize = AtomicUsize::new(0);

/// Il tema scelto in Impostazioni › Aspetto, per il carattere e i disegni che non hanno la finestra a portata di mano.
pub fn tema() -> ThemeId {
    THEMES.get(TEMA.load(Ordering::Relaxed)).copied().unwrap_or(ThemeId::Cedro)
}

/// La vecchia veste non si può riattivare da una chiave ritirata nelle preferenze.
pub fn bondeno() -> bool {
    tema() == ThemeId::Bondeno
}

/// La chiave di `ui_theme` del tema Bondeno.
#[cfg(not(target_os="android"))]
pub const CHIAVE_TEMA: &str = "bondeno";
#[cfg(target_os="android")]
pub const CHIAVE_TEMA: &str = "";

/// Chiamata da `settings` ogni volta che legge o scrive l'impostazione del tema.
pub(crate) fn segui_tema(ui_theme: &str) {
    let tema = ThemeId::from_key(ui_theme);
    TEMA.store(THEMES.iter().position(|t| *t == tema).unwrap_or(0), Ordering::Relaxed);
}

/// Il nome del tema da mostrare accanto alla versione; niente se non è quello di Bondeno.
pub fn nome() -> Option<&'static str> {
    bondeno().then_some(NOME)
}

#[cfg(not(target_os="android"))]
const NOME: &str = "Comune di Bondeno";
#[cfg(target_os="android")]
const NOME: &str = "";

/// L'icona dell'app (menu, area di notifica, Informazioni su Linux): lo Spicchio, con ogni tema.
/// Su Windows la icona sta nell'exe (build.rs la prende da `assets/cedro.ico`).
pub const ICONA: &[u8] = include_bytes!("../assets/icon-256.png");
/// L'icona di Cedro 4 Labs: stessa fetta, petrolio con lo spicchio ambra.
pub const ICONA_LABS: &[u8] = include_bytes!("../assets/brand/labs/icon-256.png");

/// Il simbolo a più misure, dalla più piccola: da 32 px (cinque spicchi in meno, più larghi) a 256 px.
/// Chi lo disegna parte dalla più vicina sopra la misura che serve e la riduce una volta sola, in qualità alta.
pub const SIMBOLO: [&[u8]; 4] = [
    include_bytes!("../assets/brand/icon-32.png"),
    include_bytes!("../assets/brand/icon-64.png"),
    include_bytes!("../assets/brand/icon-128.png"),
    include_bytes!("../assets/icon-256.png"),
];
pub const SIMBOLO_LABS: [&[u8]; 4] = [
    include_bytes!("../assets/brand/labs/icon-32.png"),
    include_bytes!("../assets/brand/labs/icon-64.png"),
    include_bytes!("../assets/brand/labs/icon-128.png"),
    include_bytes!("../assets/brand/labs/icon-256.png"),
];

/// Gli stemmi stanno sempre nel programma e si disegnano solo con il tema Bondeno.
///
/// Solo lo stemma, a colori, su fondo trasparente (PNG 300×300).
#[cfg(not(target_os="android"))]
pub const STEMMA: &[u8] = include_bytes!("../assets/bondeno/Stemma-Comune-di-Bondeno.png");
#[cfg(target_os="android")]
pub const STEMMA: &[u8] = &[];
/// Lo stemma con la scritta «Città di Bondeno» dentro il cerchio, su fondo trasparente.
/// Il PNG del sito ha 50 pixel di margine vuoto per lato: chi lo disegna ritaglia [`SCRITTA_RITAGLIO`].
#[cfg(not(target_os="android"))]
pub const SCRITTA: &[u8] = include_bytes!("../assets/bondeno/Stemma-del-Comune-di-Bondeno-1.png");
#[cfg(target_os="android")]
pub const SCRITTA: &[u8] = &[];
/// Il quadrato utile di [`SCRITTA`]: x, y, lato (il resto è trasparente).
pub const SCRITTA_RITAGLIO: (u32, u32, u32) = (50, 50, 200);
/// Lo stemma con scritta in un cerchio bianco pieno: si legge sulla barra blu della guida.
#[cfg(not(target_os="android"))]
pub const CERCHIO: &[u8] = include_bytes!("../assets/bondeno/Stemma-del-Comune-di-Bondeno-3.png");
#[cfg(target_os="android")]
pub const CERCHIO: &[u8] = &[];

/// Quale dei tre stemmi.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stemma {
    /// Solo lo stemma a colori: menu, piè di pagina, menu dell'icona.
    Solo,
    /// Con la scritta «Città di Bondeno»: Informazioni.
    Scritta,
    /// Con la scritta, nel cerchio bianco: sulla barra blu della guida.
    Cerchio,
}

/// Uno stemma decodificato, pronto da disegnare: pixel BGRA premoltiplicati, riga dopo riga.
/// È il formato di cairo (`ARgb32`) e di GDI+ (`PixelFormat32bppPARGB`) sui processori little-endian.
pub struct Immagine {
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

/// Lo stemma decodificato una volta sola; `None` se il tema Bondeno non è quello in uso, così chi disegna
/// non deve controllare altro.
pub fn immagine(stemma: Stemma) -> Option<&'static Immagine> {
    if bondeno() { carica(stemma) } else { None }
}

/// Lo stemma decodificato, qualunque sia il tema.
pub fn carica(stemma: Stemma) -> Option<&'static Immagine> {
    use std::sync::OnceLock;
    static SOLO: OnceLock<Option<Immagine>> = OnceLock::new();
    static SCRITTA_: OnceLock<Option<Immagine>> = OnceLock::new();
    static CERCHIO_: OnceLock<Option<Immagine>> = OnceLock::new();
    let (cell, png, ritaglio) = match stemma {
        Stemma::Solo => (&SOLO, STEMMA, None),
        Stemma::Scritta => (&SCRITTA_, SCRITTA, Some(SCRITTA_RITAGLIO)),
        Stemma::Cerchio => (&CERCHIO_, CERCHIO, None),
    };
    cell.get_or_init(|| decodifica(png, ritaglio)).as_ref()
}

fn decodifica(png: &[u8], ritaglio: Option<(u32, u32, u32)>) -> Option<Immagine> {
    let mut rgba = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.to_rgba8();
    if let Some((x, y, lato)) = ritaglio {
        rgba = image::imageops::crop_imm(&rgba, x, y, lato, lato).to_image();
    }
    let (w, h) = rgba.dimensions();
    let mut bgra = rgba.into_raw();
    for px in bgra.chunks_exact_mut(4) {
        let a = px[3] as u32;
        let (r, g, b) = (px[0] as u32, px[1] as u32, px[2] as u32);
        px[0] = ((b * a + 127) / 255) as u8;
        px[1] = ((g * a + 127) / 255) as u8;
        px[2] = ((r * a + 127) / 255) as u8;
    }
    Some(Immagine { w, h, bgra })
}

/// «Cedro 0.21.0», più il nome dell'edizione con il tema Bondeno.
pub fn titolo(versione: &str) -> String {
    titolo_con(versione, nome())
}

fn titolo_con(versione: &str, nome: Option<&str>) -> String {
    match nome {
        Some(nome) => format!("Cedro {versione} · {nome}"),
        None => format!("Cedro {versione}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_vecchia_chiave_non_riattiva_l_edizione() {
        segui_tema(" bondeno\n");
        assert!(!bondeno());
        assert_ne!(tema(), ThemeId::Bondeno);
        assert_eq!(nome(), None);
        assert_eq!(titolo("1.2.3"), "Cedro 1.2.3");
        assert_eq!(titolo_con("1.2.3", Some(NOME)), "Cedro 1.2.3 · Comune di Bondeno");
        assert_eq!(titolo_con("1.2.3", None), "Cedro 1.2.3");
    }

    #[test]
    fn gli_stemmi_si_decodificano() {
        for (stemma, lato) in [(Stemma::Solo, 300), (Stemma::Scritta, 200), (Stemma::Cerchio, 300)] {
            let img = carica(stemma).unwrap();
            assert_eq!((img.w, img.h, img.bgra.len()), (lato, lato, (lato * lato * 4) as usize), "{stemma:?}");
            // Premoltiplicato: nessun canale supera l'opacità.
            assert!(img.bgra.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        }
    }
}
