//! Cedro 4 Labs, i vetrini con le annotazioni di QuPath: nel pannello, sotto i formati di «Trasforma in»,
//! le uscite in più (misure, ritagli, GeoJSON, regioni dentro l'OME-TIFF) e le classi da usare; se il
//! vetrino non ne ha, l'invito a trascinare il .geojson. Lo stato sta in `ui/labdati.rs` (`Qp`).

use super::labs::{gruppo, uscita, Segno};
use super::*;
use crate::ui::gfx::Rgb;
use crate::ui::labdati::QpAct;

fn a(x: QpAct) -> Act {
    Act::Qp(x)
}

fn d(s: &str) -> String {
    crate::i18n::lit(s)
}

fn rgb(c: [u8; 3]) -> Rgb {
    (c[0], c[1], c[2])
}

/// Il blocco delle annotazioni per il vetrino in evidenza; 0 se il file non è un vetrino.
pub(super) fn blocco(f: &mut Frame, app: &App, x: f32, y: f32, w: f32, deep: Rgb) -> f32 {
    let Some((i, ann)) = app.qp_vetrino() else { return 0.0 };
    let pal = f.pal;
    let mut cy = y + 6.0;
    let Some(ann) = ann else {
        // Senza annotazioni: l'invito, con il pulsante per sceglierle a mano.
        let h = 76.0;
        f.p.rrect(x, cy, w, h, 12.0, Some(mix((0x6A, 0x4F, 0xB0), pal.surface, 0.92)), Some((mix((0x6A, 0x4F, 0xB0), pal.surface, 0.6), 1.2)));
        let bw = f.measure("Abbina", 14.5, SEMI) + 30.0;
        let tx = x + 64.0;
        f.p.rrect(x + 12.0, cy + 22.0, 40.0, 30.0, 8.0, Some((0x6A, 0x4F, 0xB0)), None);
        f.text_c("GEO", (x + 12.0, cy + 22.0, 40.0, 30.0), 12.5, BOLD, (255, 255, 255));
        f.text("Hai le annotazioni di QuPath?", tx, cy + 12.0, w - 64.0 - bw - 18.0, 24.0, 15.0, BOLD, pal.text);
        f.para(&crate::i18n::tr_string("Trascina il .geojson: misure, ritagli e GeoJSON di ritorno"), tx, cy + 36.0, w - 64.0 - bw - 18.0, 13.5, SANS, pal.muted, 1.3, 2);
        f.button((x + w - bw - 12.0, cy + 20.0, bw, 36.0), "Abbina", None, 14.5, a(QpAct::Abbina));
        return cy + h + 12.0 - y;
    };
    let n = ann.oggetti.len();
    cy += gruppo(f, &d(&format!("{} · {n} {}", crate::i18n::tr_string("Con le annotazioni di QuPath"), crate::i18n::tr_string(if n == 1 { "oggetto" } else { "oggetti" }))), x, cy, w, deep);
    let u = &app.qp.uscite;
    let righe: [(&str, Rgb, &str, &str); 4] = [
        ("XLSX", (0x1D, 0x7A, 0x45), "Misure delle regioni", "classe, area, perimetro, numero di mitosi"),
        ("TIFF", (0x00, 0x72, 0xB2), "Ritagli delle regioni", "un file per regione, a piena risoluzione"),
        ("GEO", (0x6A, 0x4F, 0xB0), "GeoJSON per QuPath", "di nuovo in QuPath sul vetrino salvato"),
        ("ROI", (0x2F, 0x5D, 0x8C), "Dentro l'OME-TIFF", "come regioni OME: le aprono QuPath e Fiji"),
    ];
    for (k, (sg, col, label, hint)) in righe.into_iter().enumerate() {
        cy += uscita(f, x, cy, w, Segno::Sigla(sg, col), label, hint, u[k], true, a(QpAct::Uscita(k as u8)), deep);
    }
    // Le classi: si spengono quelle da non usare (nelle misure, nei ritagli, nel GeoJSON, nei disegni).
    let classi = ann.classi(None);
    if !classi.is_empty() {
        f.text("Classi", x, cy, w, 24.0, 14.0, SEMI, pal.muted);
        cy += 28.0;
        let mut cx = x;
        for c in &classi {
            let t = d(&format!("{} · {}", c.nome, c.oggetti));
            let bw = f.measure(&t, 13.5, SEMI) + 40.0;
            if cx + bw > x + w {
                cx = x;
                cy += 38.0;
            }
            let on = !app.qp.spente.contains(&c.nome);
            let act = a(QpAct::Classe(c.nome.clone()));
            let r = (cx, cy, bw.min(w), 32.0);
            let fondo = if on { mix(rgb(c.colore), pal.surface, 0.82) } else { pal.surface };
            f.p.rrect(r.0, r.1, r.2, r.3, 16.0, Some(fondo), Some((if on { rgb(c.colore) } else { pal.border }, 1.2)));
            f.p.disc_a(r.0 + 16.0, r.1 + 16.0, 6.0, rgb(c.colore), if on { 1.0 } else { 0.3 });
            f.p.text(&t, r.0 + 28.0, r.1, r.2 - 34.0, r.3, 13.5, SEMI, if on { pal.text } else { pal.muted }, Align::Left);
            f.focus_ring(r, 16.0, &act);
            f.hit(r, act);
            cx += bw + 6.0;
        }
        cy += 40.0;
    }
    // Da dove vengono: il file, e se è abbinato a mano si può togliere o cambiare.
    let nome = ann.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let a_mano = crate::qupath::abbinata_a_mano(&app.files[i].path);
    let riga = d(&format!("{nome} · {}", crate::i18n::tr_string(if a_mano { "abbinato a mano" } else { "abbinato per nome al vetrino" })));
    let h = f.para(&riga, x, cy, w, 13.5, SANS, pal.muted, 1.35, 3);
    cy += h + 6.0;
    let cambia = crate::i18n::tr_string("Cambia file");
    let lw = f.measure(&cambia, 14.0, SEMI);
    let act = a(QpAct::Abbina);
    f.p.text(&d(&cambia), x, cy, lw + 4.0, 24.0, 14.0, SEMI, deep, Align::Left);
    f.p.fill(x, cy + 21.0, lw, 1.0, deep);
    f.focus_ring((x - 4.0, cy - 2.0, lw + 8.0, 28.0), 6.0, &act);
    f.hit((x - 4.0, cy - 2.0, lw + 8.0, 28.0), act);
    if !a_mano {
        return cy + 34.0 - y;
    }
    let separa = crate::i18n::tr_string("Non usarle");
    let sw = f.measure(&separa, 14.0, SEMI);
    let sx = x + lw + 24.0;
    let act = a(QpAct::Separa);
    f.p.text(&d(&separa), sx, cy, sw + 4.0, 24.0, 14.0, SEMI, pal.muted, Align::Left);
    f.focus_ring((sx - 4.0, cy - 2.0, sw + 8.0, 28.0), 6.0, &act);
    f.hit((sx - 4.0, cy - 2.0, sw + 8.0, 28.0), act);
    cy += 34.0;
    cy - y
}
