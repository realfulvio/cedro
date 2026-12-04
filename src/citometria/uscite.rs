//! Quello che esce da un FCS: l'Excel (Statistiche, Gate, Eventi, Strumento), il CSV degli eventi,
//! il grafico e la copia senza i dati del paziente.

use std::io::Write;
use std::path::Path;

use rust_xlsxwriter::{Format, Workbook};

use super::{appartenenza, statistica, Fcs, Scelte};

/// Excel ha al più 1 048 576 righe: con la riga dei titoli restano queste per gli eventi.
pub const RIGHE_EXCEL: usize = 1_048_575;

fn tr(s: &str) -> String {
    crate::i18n::tr_string(s)
}

/// Gli eventi che escono: tutti, o solo quelli del gate scelto.
pub fn eventi_scelti(f: &Fcs, s: &Scelte, dentro: &[Vec<bool>]) -> Vec<usize> {
    match (s.solo_gate, s.gate_eventi.and_then(|g| dentro.get(g))) {
        (true, Some(v)) => (0..f.eventi).filter(|&e| v[e]).collect(),
        _ => (0..f.eventi).collect(),
    }
}

/// Una cella di Excel tiene al più 32.767 caratteri: le chiavi lunghissime di alcuni citometri (Miltenyi) si accorciano.
pub(crate) fn cella(v: &str) -> String {
    const MAX: usize = 32_000;
    if v.chars().count() <= MAX {
        return v.to_string();
    }
    let mut t: String = v.chars().take(MAX).collect();
    t.push('…');
    t
}

/// L'Excel. Ritorna le note da mostrare (eventi tagliati…).
pub fn excel(f: &Fcs, s: &Scelte, out: &Path, nome_file: &str, sha: &str) -> Result<Vec<String>, String> {
    let dentro = appartenenza(f, &s.gate);
    let mut note = Vec::new();
    let mut wb = Workbook::new();
    let titolo = Format::new().set_bold().set_background_color(0xEDE8F4).set_border_bottom(rust_xlsxwriter::FormatBorder::Thin);
    let num = Format::new().set_num_format("#,##0.00");
    let intero = Format::new().set_num_format("#,##0");
    let pc = Format::new().set_num_format("0.00");
    let x = |r: Result<&mut rust_xlsxwriter::Worksheet, rust_xlsxwriter::XlsxError>| r.map(|_| ()).map_err(|x| x.to_string());

    // Statistiche: una riga per insieme (tutti, poi ogni gate) e parametro.
    {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Statistiche")).map_err(|x| x.to_string())?;
        let teste = ["Insieme", "Parametro", "Marcatore", "Eventi", "% del totale", "% del padre", "Valore medio", "Mediana", "CV %", "Minimo", "Massimo"];
        for (c, t) in teste.iter().enumerate() {
            x(ws.write_with_format(0, c as u16, tr(t), &titolo))?;
        }
        let mut r = 1u32;
        let mut insiemi: Vec<(String, Option<&[bool]>, usize)> = vec![(tr("Tutti gli eventi"), None, f.eventi)];
        for (i, g) in s.gate.iter().enumerate() {
            let padre = g.dentro.and_then(|p| dentro.get(p)).map(|v| v.iter().filter(|&&b| b).count()).unwrap_or(f.eventi);
            insiemi.push((g.nome.clone(), Some(dentro[i].as_slice()), padre));
        }
        for (nome, sel, padre) in &insiemi {
            for p in 0..f.np() {
                let st = statistica(f, p, *sel);
                let par = &f.parametri[p];
                x(ws.write(r, 0, nome.as_str()))?;
                x(ws.write(r, 1, par.nome.as_str()))?;
                x(ws.write(r, 2, par.marcatore.as_str()))?;
                x(ws.write_with_format(r, 3, st.eventi as f64, &intero))?;
                x(ws.write_with_format(r, 4, 100.0 * st.eventi as f64 / f.eventi.max(1) as f64, &pc))?;
                x(ws.write_with_format(r, 5, 100.0 * st.eventi as f64 / (*padre).max(1) as f64, &pc))?;
                if st.eventi > 0 {
                    x(ws.write_with_format(r, 6, st.media, &num))?;
                    x(ws.write_with_format(r, 7, st.mediana, &num))?;
                    x(ws.write_with_format(r, 8, st.cv, &pc))?;
                    x(ws.write_with_format(r, 9, st.min, &num))?;
                    x(ws.write_with_format(r, 10, st.max, &num))?;
                }
                r += 1;
            }
        }
        x(ws.set_column_width(0, 22))?;
        x(ws.set_column_width(1, 16))?;
        x(ws.set_column_width(2, 16))?;
        x(ws.set_freeze_panes(1, 0))?;
        x(ws.autofilter(0, 0, r.saturating_sub(1), (teste.len() - 1) as u16))?;
    }

    // Gate: come sono fatti e quanti eventi hanno.
    {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Gate")).map_err(|x| x.to_string())?;
        let teste = ["Gate", "Dentro a", "Parametro X", "X da", "X a", "Parametro Y", "Y da", "Y a", "Eventi", "% del totale"];
        for (c, t) in teste.iter().enumerate() {
            x(ws.write_with_format(0, c as u16, tr(t), &titolo))?;
        }
        if s.gate.is_empty() {
            x(ws.write(1, 0, tr("Nessun gate disegnato: le statistiche sono su tutti gli eventi.")))?;
        }
        for (i, g) in s.gate.iter().enumerate() {
            let r = i as u32 + 1;
            let n = dentro[i].iter().filter(|&&b| b).count();
            x(ws.write(r, 0, g.nome.as_str()))?;
            x(ws.write(r, 1, g.dentro.and_then(|p| s.gate.get(p)).map(|p| p.nome.clone()).unwrap_or_else(|| tr("Tutti gli eventi"))))?;
            x(ws.write(r, 2, f.parametri[g.px].etichetta()))?;
            x(ws.write_with_format(r, 3, g.x0, &num))?;
            x(ws.write_with_format(r, 4, g.x1, &num))?;
            x(ws.write(r, 5, f.parametri[g.py].etichetta()))?;
            x(ws.write_with_format(r, 6, g.y0, &num))?;
            x(ws.write_with_format(r, 7, g.y1, &num))?;
            x(ws.write_with_format(r, 8, n as f64, &intero))?;
            x(ws.write_with_format(r, 9, 100.0 * n as f64 / f.eventi.max(1) as f64, &pc))?;
        }
        x(ws.set_column_width(0, 18))?;
        x(ws.set_column_width(1, 18))?;
        x(ws.set_column_width(2, 22))?;
        x(ws.set_column_width(5, 22))?;
    }

    // Strumento: le chiavi del file e la sua impronta.
    {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Strumento")).map_err(|x| x.to_string())?;
        x(ws.write_with_format(0, 0, tr("Chiave"), &titolo))?;
        x(ws.write_with_format(0, 1, tr("Valore"), &titolo))?;
        let mut r = 1u32;
        let mut riga = |k: &str, v: &str| -> Result<(), String> {
            x(ws.write(r, 0, cella(k)))?;
            x(ws.write(r, 1, cella(v)))?;
            r += 1;
            Ok(())
        };
        riga(&tr("Nome del file"), nome_file)?;
        riga(&tr("Impronta SHA-256"), sha)?;
        riga(&tr("Versione"), &f.versione)?;
        riga(&tr("Eventi"), &f.eventi.to_string())?;
        riga(&tr("Compensazione"), &if f.compensato { format!("{} ({})", tr("applicata"), f.compensazione.as_ref().map(|c| c.chiave.as_str()).unwrap_or("")) } else if f.compensazione.is_some() { tr("nel file, non applicata") } else { tr("nessuna matrice nel file") })?;
        for (k, v) in &f.chiavi {
            if s.anonimo && super::fcs::chiave_personale(k) {
                continue;
            }
            riga(k, v)?;
        }
        x(ws.set_column_width(0, 26))?;
        x(ws.set_column_width(1, 60))?;
    }

    // Eventi: per ultimo e a memoria costante, perché può essere grande.
    {
        let scelti = eventi_scelti(f, s, &dentro);
        let ws = wb.add_worksheet_with_constant_memory().map_err(|x| x.to_string())?;
        ws.set_name(tr("Eventi")).map_err(|x| x.to_string())?;
        for p in 0..f.np() {
            x(ws.write_with_format(0, p as u16, f.parametri[p].etichetta(), &titolo))?;
        }
        for (gi, g) in s.gate.iter().enumerate() {
            x(ws.write_with_format(0, (f.np() + gi) as u16, format!("{} {}", tr("In"), g.nome), &titolo))?;
        }
        let quanti = scelti.len().min(RIGHE_EXCEL);
        if scelti.len() > RIGHE_EXCEL {
            note.push(format!("{} {} {}", tr("Excel tiene al più"), RIGHE_EXCEL, tr("eventi: gli altri sono nel CSV.")));
        }
        for (r, &ev) in scelti.iter().take(quanti).enumerate() {
            let r = r as u32 + 1;
            for p in 0..f.np() {
                x(ws.write(r, p as u16, f.v(ev, p) as f64))?;
            }
            for gi in 0..s.gate.len() {
                x(ws.write(r, (f.np() + gi) as u16, if dentro[gi][ev] { 1.0 } else { 0.0 }))?;
            }
        }
    }
    wb.save(out).map_err(|e| e.to_string())?;
    Ok(note)
}

/// Il CSV degli eventi: virgola tra i campi e punto decimale, come lo leggono R, Python e FlowJo.
pub fn csv(f: &Fcs, s: &Scelte, out: &Path) -> Result<(), String> {
    let dentro = appartenenza(f, &s.gate);
    let scelti = eventi_scelti(f, s, &dentro);
    let file = std::fs::File::create(out).map_err(|e| e.to_string())?;
    let mut w = std::io::BufWriter::new(file);
    let q = |t: &str| if t.contains([',', '"', '\n']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t.to_string() };
    let mut testa: Vec<String> = f.parametri.iter().map(|p| q(&p.etichetta())).collect();
    for g in &s.gate {
        testa.push(q(&format!("{} {}", tr("In"), g.nome)));
    }
    writeln!(w, "{}", testa.join(",")).map_err(|e| e.to_string())?;
    let mut riga = String::new();
    for &ev in &scelti {
        riga.clear();
        for p in 0..f.np() {
            if p > 0 {
                riga.push(',');
            }
            riga.push_str(&format!("{}", f.v(ev, p)));
        }
        for gi in 0..s.gate.len() {
            riga.push_str(if dentro[gi][ev] { ",1" } else { ",0" });
        }
        riga.push('\n');
        w.write_all(riga.as_bytes()).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())
}

/// Il dot plot scelto, in SVG.
pub fn svg(f: &Fcs, s: &Scelte, titolo: &str) -> String {
    let dentro = appartenenza(f, &s.gate);
    let ax = super::Asse::per(f, s.px, s.scala);
    let ay = super::Asse::per(f, s.py, s.scala);
    // Si disegnano gli eventi del gate genitore dell'ultimo gate su questi assi, se c'è.
    let padre = s.gate.iter().rev().find(|g| g.px == s.px && g.py == s.py).and_then(|g| g.dentro);
    let sel = padre.and_then(|p| dentro.get(p)).map(|v| v.as_slice());
    super::grafico::svg_dot(f, s.px, s.py, &ax, &ay, &s.gate, &dentro, sel, titolo)
}

#[cfg(test)]
mod prove {
    use super::*;
    use crate::citometria::{fcs, Gate};

    fn finto() -> Fcs {
        fcs::leggi_byte(&fcs::prove_finte::finto()).unwrap()
    }

    #[test]
    fn assi_mai_scelti_partono_da_fsc_e_ssc() {
        let f = finto();
        let s = Scelte::default().per_file(&f);
        assert_eq!((s.px, s.py), crate::citometria::assi_iniziali(&f));
        assert_ne!(s.px, s.py);
    }

    #[test]
    fn cella_taglia_i_testi_oltre_il_limite_di_excel() {
        assert_eq!(cella("breve"), "breve");
        let lungo = "è".repeat(40_000);
        let t = cella(&lungo);
        assert_eq!(t.chars().count(), 32_001);
        assert!(t.ends_with('…'));
    }

    #[test]
    fn excel_csv_e_grafico() {
        let f = finto();
        let dir = std::env::temp_dir().join(format!("cedro-fcs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Scelte::default();
        s.gate.push(Gate { nome: "Alti".into(), px: 0, py: 1, nx: String::new(), ny: String::new(), x0: 150.0, x1: 500.0, y0: 0.0, y1: 100.0, dentro: None });
        let note = excel(&f, &s, &dir.join("a.xlsx"), "a.fcs", "00").unwrap();
        assert!(note.is_empty());
        assert!(std::fs::metadata(dir.join("a.xlsx")).unwrap().len() > 3000);
        csv(&f, &s, &dir.join("a.csv")).unwrap();
        let t = std::fs::read_to_string(dir.join("a.csv")).unwrap();
        let righe: Vec<&str> = t.lines().collect();
        assert_eq!(righe.len(), 5);
        assert!(righe[0].ends_with("In Alti"), "{}", righe[0]);
        // Eventi 1 (200, 10) e 3 (400, 50) sono nel gate; 2 (300, 0) anche (y = 0 è dentro).
        assert!(righe[2].ends_with(",1") && righe[3].ends_with(",1") && righe[1].ends_with(",0"));
        let sv = svg(&f, &s, "prova");
        assert!(sv.contains("Alti"));
        let png = crate::citometria::grafico::png_da_svg(&sv).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
