//! Gli stemmi del Comune di Bondeno come superfici cairo (per la Guida).

use cedro::edizione::{self, Stemma};
use gtk4::cairo::{Context, Filter, Format, ImageSurface, SurfacePattern};

/// Uno stemma del Comune di Bondeno come superficie cairo; `None` se il tema Bondeno non è in uso.
pub fn stemma_surface(stemma: Stemma) -> Option<ImageSurface> {
    let img = edizione::immagine(stemma)?;
    ImageSurface::create_for_data(img.bgra.clone(), Format::ARgb32, img.w as i32, img.h as i32, img.w as i32 * 4).ok()
}

/// Disegna `img` nel riquadro dato, ricampionata bene.
pub fn paint_surface(cr: &Context, img: &ImageSurface, x: f64, y: f64, w: f64, h: f64) {
    let _ = cr.save();
    cr.translate(x, y);
    cr.scale(w / img.width() as f64, h / img.height() as f64);
    let pattern = SurfacePattern::create(img);
    pattern.set_filter(Filter::Best);
    let _ = cr.set_source(&pattern);
    let _ = cr.paint();
    let _ = cr.restore();
}
