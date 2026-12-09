//! Quello che esce da una corsa: l'Excel (Campioni, Picchi, Regioni, Tracce, Strumento), il rapporto
//! PDF (un riepilogo con il gel, poi una pagina per campione o i campioni sovrapposti), il grafico
//! PNG, il CSV lungo (un punto della traccia per riga) e Allotrope (schema electrophoresis di
//! Benchling, come allotropy). I disegni sono SVG, gli stessi per il PDF e il PNG.

use std::fmt::Write as _;
use std::path::Path;

use rust_xlsxwriter::{Format, FormatBorder, Workbook};
use serde_json::{json, Map, Value};

use super::{avvisi, livello, regione, Acido, Asse, Campione, Corsa, Livello, Marker, Regione, Scelte};
use crate::citometria::grafico::{esc, pixmap_da_svg};
use crate::citometria::uscite::cella;

fn tr(s: &str) -> String {
    crate::i18n::tr_string(s)
}

/// Un numero intero all'italiana: 1.500, 25.000.
pub fn intero(v: f64) -> String {
    let n = v.round() as i64;
    // `unsigned_abs`: con un valore enorme negativo `as i64` dà i64::MIN, e `abs` andava in overflow.
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

/// Un numero con le cifre che servono: virgola decimale.
pub fn dec(v: f64) -> String {
    let a = v.abs();
    let s = if a >= 1000.0 {
        return intero(v);
    } else if a >= 100.0 {
        format!("{v:.0}")
    } else if a >= 10.0 {
        format!("{v:.1}")
    } else if a >= 1.0 {
        format!("{v:.2}")
    } else {
        format!("{v:.3}")
    };
    s.replace('.', ",")
}

/// Un indice di qualità (RIN, RINe, DIN, GQN, RQN, DQN) con un decimale, come lo mostra il software Agilent.
pub fn indice_fmt(v: f64) -> String {
    format!("{v:.1}").replace('.', ",")
}

/// Un valore di qualità: gli indici con un decimale, i rapporti e le percentuali come gli altri numeri.
pub fn qualita_fmt(nome: &str, v: f64) -> String {
    if matches!(nome, "RIN" | "RINe" | "DIN" | "GQN" | "RQN" | "DQN" | "eRIN") {
        indice_fmt(v)
    } else {
        dec(v)
    }
}

fn opz(v: Option<f64>) -> String {
    v.map(dec).unwrap_or_else(|| "—".into())
}

/// La regione di un campione: quella scelta a mano (calcolata da Cedro) o la prima del file.
pub fn regione_di(c: &Campione, corsa: &Corsa, sc: &Scelte) -> Option<Regione> {
    match sc.regione {
        Some((a, b)) => Some(regione(c, corsa, a, b)),
        None => c.regioni.first().cloned(),
    }
}

// ───────────────────────────── Excel ─────────────────────────────

pub fn excel(corsa: &Corsa, sc: &Scelte, out: &Path, sha: &str) -> Result<(), String> {
    let x = |r: Result<&mut rust_xlsxwriter::Worksheet, rust_xlsxwriter::XlsxError>| r.map(|_| ()).map_err(|x| x.to_string());
    let mut wb = Workbook::new();
    let titolo = Format::new().set_bold().set_background_color(0xE6F0D2).set_border_bottom(FormatBorder::Thin);
    let rosso = Format::new().set_font_color(0xC8323C).set_bold();
    let giallo = Format::new().set_font_color(0xA66D00).set_bold();
    let verde = Format::new().set_font_color(0x1D7A45).set_bold();
    let grigio = Format::new().set_font_color(0x8A8094);
    let (ud, uc, um) = (corsa.u_dim.as_str(), corsa.u_conc.as_str(), corsa.u_mol.as_str());
    let qn = corsa.indice.clone();
    // Gli altri indici (28S/18S, % RNA Contamination…) che ci sono nella corsa.
    let mut altri: Vec<String> = Vec::new();
    for c in &corsa.campioni {
        for (k, _) in &c.qualita {
            if Some(k) != qn.as_ref() && !altri.contains(k) {
                altri.push(k.clone());
            }
        }
    }
    {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Campioni")).map_err(|e| e.to_string())?;
        let mut teste: Vec<String> = vec![tr("Pozzetto"), tr("Campione"), tr("Ladder"), format!("{} [{uc}]", tr("Concentrazione"))];
        if let Some(q) = &qn {
            teste.push(q.clone());
        }
        teste.extend(altri.iter().cloned());
        let reg = sc.regione.map(|(a, b)| format!("{}–{} {ud}", intero(a), intero(b)));
        let origine = if sc.regione.is_some() { tr("calcolata da Cedro") } else { tr("dal file") };
        teste.extend([
            format!("{} [{ud}]", tr("Regione")),
            format!("{} [{uc}] ({origine})", tr("Conc. della regione")),
            format!("{} [{um}] ({origine})", tr("Molarità della regione")),
            format!("{} [{ud}] ({origine})", tr("Dimensione media")),
            tr("Avvisi"),
            tr("Osservazioni del software"),
        ]);
        for (k, t) in teste.iter().enumerate() {
            x(ws.write_with_format(0, k as u16, cella(t), &titolo))?;
        }
        for (i, c) in corsa.campioni.iter().enumerate() {
            let r = i as u32 + 1;
            let mut k = 0u16;
            x(ws.write(r, k, cella(&c.pozzetto)))?;
            k += 1;
            x(ws.write(r, k, cella(&c.nome)))?;
            k += 1;
            x(ws.write(r, k, if c.ladder { tr("sì") } else { String::new() }))?;
            k += 1;
            if let Some(v) = c.conc {
                x(ws.write(r, k, v))?;
            }
            k += 1;
            if let Some(q) = &qn {
                if let Some(v) = c.indice(Some(q)) {
                    let f = match livello(v, sc.soglie) {
                        Livello::Buono => &verde,
                        Livello::Dubbio => &giallo,
                        Livello::Scarso => &rosso,
                    };
                    if sc.segna_sotto {
                        x(ws.write_with_format(r, k, v, f))?;
                    } else {
                        x(ws.write(r, k, v))?;
                    }
                }
                k += 1;
            }
            for a in &altri {
                if let Some(v) = c.indice(Some(a)) {
                    x(ws.write(r, k, v))?;
                }
                k += 1;
            }
            let rg = if c.ladder { None } else { regione_di(c, corsa, sc) };
            if let Some(rg) = &rg {
                x(ws.write(r, k, reg.clone().unwrap_or_else(|| format!("{}–{}", intero(rg.da), intero(rg.a)))))?;
                for (j, v) in [rg.conc, rg.molarita, rg.media].into_iter().enumerate() {
                    if let Some(v) = v {
                        x(ws.write(r, k + 1 + j as u16, v))?;
                    }
                }
            }
            k += 4;
            let av = if c.ladder { Vec::new() } else { avvisi(c, corsa, sc) };
            if !av.is_empty() {
                x(ws.write_with_format(r, k, cella(&av.join(", ")), &rosso))?;
            }
            k += 1;
            if !c.osservazioni.is_empty() {
                x(ws.write_with_format(r, k, cella(&c.osservazioni), &grigio))?;
            }
        }
        x(ws.set_column_width(1, 34))?;
        let ultima = teste.len() as u16;
        x(ws.set_column_width(ultima - 2, 28))?;
        x(ws.set_column_width(ultima - 1, 34))?;
        ws.set_freeze_panes(1, 2).map_err(|e| e.to_string())?;
    }
    {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Picchi")).map_err(|e| e.to_string())?;
        let teste = [
            tr("Pozzetto"),
            tr("Campione"),
            format!("{} [{ud}]", tr("Dimensione")),
            format!("{} [{ud}]", tr("Da")),
            format!("{} [{ud}]", tr("A")),
            format!("{} [{uc}]", tr("Concentrazione")),
            format!("{} [{um}]", tr("Molarità")),
            tr("% del totale"),
            tr("Altezza"),
            tr("Area"),
            tr("Marker"),
            tr("Note"),
        ];
        for (k, t) in teste.iter().enumerate() {
            x(ws.write_with_format(0, k as u16, cella(t), &titolo))?;
        }
        let mut r = 1u32;
        for c in &corsa.campioni {
            for p in &c.picchi {
                x(ws.write(r, 0, cella(&c.pozzetto)))?;
                x(ws.write(r, 1, cella(&c.nome)))?;
                for (k, v) in [p.dimensione, p.da, p.a, p.conc, p.molarita, p.percento, p.altezza, p.area].into_iter().enumerate() {
                    if let Some(v) = v {
                        x(ws.write(r, 2 + k as u16, v))?;
                    }
                }
                let m = match p.marker {
                    Marker::Inferiore => tr("inferiore"),
                    Marker::Superiore => tr("superiore"),
                    Marker::No => String::new(),
                };
                x(ws.write(r, 10, m))?;
                x(ws.write(r, 11, cella(&p.nota)))?;
                r += 1;
            }
        }
        x(ws.set_column_width(1, 30))?;
        x(ws.set_column_width(11, 30))?;
        ws.set_freeze_panes(1, 2).map_err(|e| e.to_string())?;
    }
    {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Regioni")).map_err(|e| e.to_string())?;
        let teste = [tr("Pozzetto"), tr("Campione"), format!("{} [{ud}]", tr("Da")), format!("{} [{ud}]", tr("A")), format!("{} [{ud}]", tr("Dimensione media")), format!("{} [{uc}]", tr("Concentrazione")), format!("{} [{um}]", tr("Molarità")), tr("% del totale"), tr("Origine"), tr("Note")];
        for (k, t) in teste.iter().enumerate() {
            x(ws.write_with_format(0, k as u16, cella(t), &titolo))?;
        }
        let mut r = 1u32;
        for c in corsa.campioni.iter().filter(|c| !c.ladder) {
            let mut tutte: Vec<Regione> = c.regioni.clone();
            if let Some((a, b)) = sc.regione {
                tutte.push(regione(c, corsa, a, b));
            }
            for g in &tutte {
                x(ws.write(r, 0, cella(&c.pozzetto)))?;
                x(ws.write(r, 1, cella(&c.nome)))?;
                x(ws.write(r, 2, g.da))?;
                x(ws.write(r, 3, g.a))?;
                for (k, v) in [g.media, g.conc, g.molarita, g.percento].into_iter().enumerate() {
                    if let Some(v) = v {
                        x(ws.write(r, 4 + k as u16, v))?;
                    }
                }
                x(ws.write(r, 8, if g.cedro { tr("calcolata da Cedro") } else { tr("dal file") }))?;
                x(ws.write(r, 9, cella(&g.nota)))?;
                r += 1;
            }
        }
        x(ws.set_column_width(1, 30))?;
        x(ws.set_column_width(8, 20))?;
        x(ws.set_column_width(9, 30))?;
    }
    if corsa.ha_traccia() {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Tracce")).map_err(|e| e.to_string())?;
        let ux = asse_nome(corsa);
        let mut k = 0u16;
        for c in &corsa.campioni {
            if c.y.is_empty() {
                continue;
            }
            x(ws.write_with_format(0, k, cella(&format!("{} · {ux}", c.pozzetto)), &titolo))?;
            x(ws.write_with_format(0, k + 1, cella(&format!("{} · {} [{ud}]", c.pozzetto, tr("dimensione"))), &titolo))?;
            x(ws.write_with_format(0, k + 2, cella(&format!("{} · {}", c.pozzetto, tr("fluorescenza"))), &titolo))?;
            for i in 0..c.y.len() {
                let r = i as u32 + 1;
                x(ws.write(r, k, c.x[i]))?;
                if let Some(d) = c.dim.get(i).filter(|d| d.is_finite()) {
                    x(ws.write(r, k + 1, *d))?;
                }
                x(ws.write(r, k + 2, c.y[i] as f64))?;
            }
            k += 3;
        }
        ws.set_freeze_panes(1, 0).map_err(|e| e.to_string())?;
    }
    {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Strumento")).map_err(|e| e.to_string())?;
        x(ws.write_with_format(0, 0, tr("Voce"), &titolo))?;
        x(ws.write_with_format(0, 1, tr("Valore"), &titolo))?;
        let mut r = 1u32;
        let mut righe = corsa.info.clone();
        righe.push((tr("Impronta SHA-256 del file"), sha.to_string()));
        righe.push((tr("Unità"), format!("{ud} · {uc} · {um}")));
        if let Some((a, b)) = sc.regione {
            righe.push((tr("Regione scelta"), format!("{}–{} {ud}, {}", intero(a), intero(b), tr("calcolata da Cedro sulla traccia: dimensione dal ladder, concentrazione dai marker del campione"))));
        }
        if let Some(q) = &qn {
            righe.push((format!("{} {q}", tr("Soglie")), format!("{} {} · {} {}", tr("verde da"), dec(sc.soglie.0), tr("giallo da"), dec(sc.soglie.1))));
        }
        righe.push((tr("Letto con"), format!("Cedro {}", env!("CARGO_PKG_VERSION"))));
        for n in &corsa.note {
            righe.push((tr("Nota"), n.clone()));
        }
        for (k, v) in righe {
            x(ws.write(r, 0, cella(&k)))?;
            x(ws.write(r, 1, cella(&v)))?;
            r += 1;
        }
        x(ws.set_column_width(0, 32))?;
        x(ws.set_column_width(1, 80))?;
    }
    wb.save(out).map_err(|e| e.to_string())
}

/// Il nome dell'asse della corsa nelle tabelle.
fn asse_nome(corsa: &Corsa) -> String {
    match corsa.asse {
        Asse::Tempo => tr("tempo [s]"),
        Asse::Distanza => tr("distanza (0-1)"),
    }
}

// ───────────────────────────── CSV ─────────────────────────────

/// Il CSV lungo: un punto della traccia per riga, con la dimensione dal ladder.
pub fn csv(corsa: &Corsa, sep: char) -> String {
    let mut righe: Vec<Vec<String>> = vec![vec![
        tr("Pozzetto"),
        tr("Campione"),
        if corsa.asse == Asse::Tempo { tr("Tempo [s]") } else { tr("Distanza") },
        format!("{} [{}]", tr("Dimensione"), corsa.u_dim),
        tr("Fluorescenza"),
    ]];
    let num = |v: f64| {
        let s = format!("{v}");
        if sep == ';' {
            s.replace('.', ",")
        } else {
            s
        }
    };
    for c in &corsa.campioni {
        for i in 0..c.y.len() {
            let d = c.dim.get(i).copied().filter(|d| d.is_finite()).map(|d| num((d * 100.0).round() / 100.0)).unwrap_or_default();
            righe.push(vec![c.pozzetto.clone(), c.nome.clone(), num(c.x[i]), d, num(c.y[i] as f64)]);
        }
    }
    crate::textconv::write_csv(&righe, sep)
}

// ───────────────────────────── Allotrope ─────────────────────────────

pub const MANIFEST: &str = "http://purl.allotrope.org/manifests/electrophoresis/BENCHLING/2024/09/electrophoresis.manifest";

fn qv(v: f64, u: &str) -> Value {
    json!({"value": v, "unit": u})
}

/// Allotrope (electrophoresis, BENCHLING 2024/09), come lo scrive allotropy per TapeStation: un
/// documento per campione con i picchi e le regioni; RIN, DIN, concentrazioni nei dati calcolati.
pub fn asm(corsa: &Corsa, sc: &Scelte, file: &str, nome_asm: &str) -> Value {
    let mut id = 0usize;
    let mut nuovo = |pre: &str| {
        id += 1;
        format!("CEDRO_{pre}_{id}")
    };
    let pos_u = if corsa.u_dim == "nt" { "#" } else { "#" };
    let mut calcolati: Vec<Value> = Vec::new();
    let mut misure: Vec<Value> = Vec::new();
    for c in &corsa.campioni {
        let mid = nuovo("MISURA");
        let mut picchi = Vec::new();
        for p in &c.picchi {
            let mut o = Map::new();
            o.insert("identifier".into(), json!(nuovo("PICCO")));
            if let Some(d) = p.dimensione {
                o.insert("peak position".into(), qv(d, pos_u));
            }
            if let Some(d) = p.da {
                o.insert("peak start".into(), qv(d, pos_u));
            }
            if let Some(d) = p.a {
                o.insert("peak end".into(), qv(d, pos_u));
            }
            if let Some(h) = p.altezza.filter(|h| *h != 0.0) {
                o.insert("peak height".into(), qv(h, "RFU"));
            }
            if let Some(a) = p.area.filter(|a| *a != 0.0) {
                o.insert("peak area".into(), qv(a, "(unitless)"));
            }
            if let Some(pc) = p.percento.filter(|a| *a != 0.0) {
                o.insert("relative peak area".into(), qv(pc, "%"));
            }
            let nome = match p.marker {
                Marker::Inferiore => "Lower Marker",
                Marker::Superiore => "Upper Marker",
                Marker::No => "-",
            };
            o.insert("peak name".into(), json!(nome));
            if !p.nota.is_empty() {
                o.insert("comment".into(), json!(p.nota));
            }
            let pid = o["identifier"].as_str().unwrap_or_default().to_string();
            for (nome, v, u) in [("Concentration", p.conc, corsa.u_conc.as_str()), ("Molarity", p.molarita, corsa.u_mol.as_str())] {
                if let Some(v) = v {
                    calcolati.push(json!({
                        "calculated data name": nome,
                        "calculated result": qv(v, &unita_asm(u)),
                        "calculated data identifier": nuovo("CALCOLO"),
                        "data source aggregate document": {"data source document": [{"data source identifier": pid, "data source feature": "peak"}]}
                    }));
                }
            }
            picchi.push(Value::Object(o));
        }
        let mut regioni = Vec::new();
        let mut tutte = c.regioni.clone();
        if let (Some((a, b)), false) = (sc.regione, c.ladder) {
            tutte.push(regione(c, corsa, a, b));
        }
        for g in &tutte {
            let rid = nuovo("REGIONE");
            let mut o = Map::new();
            o.insert("data region identifier".into(), json!(rid));
            o.insert("data region start".into(), qv(g.da, pos_u));
            o.insert("data region end".into(), qv(g.a, pos_u));
            if let Some(pc) = g.percento.filter(|v| *v != 0.0) {
                o.insert("relative data region area".into(), qv(pc, "%"));
            }
            let com = if g.cedro { format!("Cedro: {}", g.nota) } else { g.nota.clone() };
            if !com.is_empty() {
                o.insert("comment".into(), json!(com));
            }
            for (nome, v, u) in [("Concentration", g.conc, corsa.u_conc.as_str()), ("Molarity", g.molarita, corsa.u_mol.as_str()), ("Average Size", g.media, "#")] {
                if let Some(v) = v {
                    calcolati.push(json!({
                        "calculated data name": nome,
                        "calculated result": qv(v, &unita_asm(u)),
                        "calculated data identifier": nuovo("CALCOLO"),
                        "data source aggregate document": {"data source document": [{"data source identifier": rid, "data source feature": "data region"}]}
                    }));
                }
            }
            regioni.push(Value::Object(o));
        }
        let mut pd = Map::new();
        pd.insert("peak list".into(), json!({"peak": picchi}));
        if !regioni.is_empty() {
            pd.insert("data region aggregate document".into(), json!({"data region document": regioni}));
        }
        let mut doc = Map::new();
        doc.insert(
            "device control aggregate document".into(),
            json!({"device control document": [{"device type": "electrophoresis device", "detection type": "fluorescence"}]}),
        );
        let mut sd = Map::new();
        sd.insert("sample identifier".into(), json!(if c.supporto.is_empty() { c.pozzetto.clone() } else { format!("{}_{}", c.supporto, c.pozzetto) }));
        sd.insert("description".into(), json!(c.nome));
        sd.insert("location identifier".into(), json!(c.pozzetto));
        doc.insert("sample document".into(), Value::Object(sd));
        doc.insert("measurement identifier".into(), json!(mid));
        doc.insert("measurement time".into(), json!(data_iso(&corsa.data)));
        doc.insert("processed data aggregate document".into(), json!({"processed data document": [Value::Object(pd)]}));
        if !c.osservazioni.is_empty() && avvisi_errore(c) {
            doc.insert("error aggregate document".into(), json!({"error document": [{"error": c.osservazioni}]}));
        }
        // La concentrazione totale e gli indici di qualità del campione.
        let mut cd: Vec<(String, f64, String)> = Vec::new();
        if let Some(v) = c.conc {
            cd.push(("Concentration".into(), v, unita_asm(&corsa.u_conc)));
        }
        for (k, v) in &c.qualita {
            cd.push((k.clone(), *v, "(unitless)".into()));
        }
        for (nome, v, u) in cd {
            calcolati.push(json!({
                "calculated data name": nome,
                "calculated result": qv(v, &u),
                "calculated data identifier": nuovo("CALCOLO"),
                "data source aggregate document": {"data source document": [{"data source identifier": mid, "data source feature": "sample"}]}
            }));
        }
        misure.push(Value::Object(doc));
    }
    let info = |k: &str| corsa.info.iter().find(|(n, _)| *n == tr(k)).map(|(_, v)| v.clone());
    let mut dev = Map::new();
    dev.insert("product manufacturer".into(), json!("Agilent"));
    dev.insert("brand name".into(), json!(corsa.strumento.breve()));
    if let Some(s) = info("Numero di serie") {
        dev.insert("equipment serial number".into(), json!(s));
    }
    if let Some(s) = info("Modello") {
        dev.insert("model number".into(), json!(s));
    }
    let mut ds = Map::new();
    ds.insert("ASM file identifier".into(), json!(nome_asm));
    ds.insert("data system instance identifier".into(), json!(info("Computer").unwrap_or_else(|| "N/A".into())));
    ds.insert("file name".into(), json!(file));
    ds.insert("UNC path".into(), json!(file));
    ds.insert("software name".into(), json!(corsa.software.split_whitespace().next().filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| corsa.strumento.breve().to_string())));
    if !corsa.software.is_empty() {
        ds.insert("software version".into(), json!(corsa.software));
    }
    ds.insert("ASM converter name".into(), json!(crate::strumenti::asm::CONVERTITORE));
    ds.insert("ASM converter version".into(), json!(env!("CARGO_PKG_VERSION")));
    let mut mad = Map::new();
    mad.insert("measurement document".into(), Value::Array(misure));
    if !corsa.kit.is_empty() {
        mad.insert("analytical method identifier".into(), json!(corsa.kit));
    }
    let mut ed = Map::new();
    ed.insert("analyst".into(), json!(info("Operatore").unwrap_or_else(|| "N/A".into())));
    ed.insert("measurement aggregate document".into(), Value::Object(mad));
    let mut agg = Map::new();
    agg.insert("device system document".into(), Value::Object(dev));
    agg.insert("data system document".into(), Value::Object(ds));
    agg.insert("electrophoresis document".into(), json!([Value::Object(ed)]));
    if !calcolati.is_empty() {
        agg.insert("calculated data aggregate document".into(), json!({"calculated data document": calcolati}));
    }
    json!({"$asm.manifest": MANIFEST, "electrophoresis aggregate document": Value::Object(agg)})
}

fn avvisi_errore(c: &Campione) -> bool {
    let o = c.osservazioni.to_ascii_lowercase();
    o.contains("not detected") || o.contains("error") || o.contains("fail")
}

/// Le unità come le vuole lo schema.
fn unita_asm(u: &str) -> String {
    match u {
        "ng/µl" => "ng/µL".into(),
        "pg/µl" => "pg/µL".into(),
        "nmol/l" => "nmol/L".into(),
        "pmol/l" => "pmol/L".into(),
        "#" => "#".into(),
        x => x.to_string(),
    }
}

/// La data della corsa in ISO 8601, se si capisce («18-Sep-2020 6:29 AM», «2005-12-14 08:03:40»,
/// «26/06/2019 16:38»). Altrimenti la data com'è.
pub fn data_iso(s: &str) -> String {
    let t = s.trim();
    let mesi = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    // «18-Sep-2020 6:29 AM»
    let parti: Vec<&str> = t.split([' ', '-']).filter(|x| !x.is_empty()).collect();
    if parti.len() >= 4 {
        if let (Ok(g), Some(m), Ok(a)) = (parti[0].parse::<u32>(), mesi.iter().position(|x| parti[1].to_ascii_lowercase().starts_with(x)), parti[2].parse::<u32>()) {
            let (mut h, mi) = parti[3].split_once(':').map(|(h, m)| (h.parse::<u32>().unwrap_or(0), m.parse::<u32>().unwrap_or(0))).unwrap_or((0, 0));
            let pm = parti.get(4).is_some_and(|x| x.eq_ignore_ascii_case("pm"));
            if pm && h < 12 {
                h += 12;
            }
            if !pm && parti.get(4).is_some_and(|x| x.eq_ignore_ascii_case("am")) && h == 12 {
                h = 0;
            }
            return format!("{a:04}-{:02}-{g:02}T{h:02}:{mi:02}:00", m + 1);
        }
    }
    // «2005-12-14 08:03:40»
    if t.len() >= 19 && t.as_bytes()[4] == b'-' && t.as_bytes()[7] == b'-' {
        return format!("{}T{}", &t[..10], &t[11..19]);
    }
    // «26/06/2019 16:38»
    if let Some((d, o)) = t.split_once(' ') {
        let p: Vec<&str> = d.split('/').collect();
        if p.len() == 3 && p[2].len() == 4 {
            return format!("{}-{}-{}T{}:00", p[2], p[1], p[0], o);
        }
    }
    if t.is_empty() {
        "1970-01-01T00:00:00".into()
    } else {
        t.to_string()
    }
}

// ───────────────────────────── Disegni ─────────────────────────────

/// I colori dei campioni sovrapposti.
pub const TAVOLOZZA: [[u8; 3]; 12] = [
    [166, 109, 0],
    [0, 114, 178],
    [200, 50, 60],
    [0, 133, 100],
    [121, 63, 203],
    [180, 68, 127],
    [79, 125, 0],
    [14, 124, 134],
    [194, 79, 0],
    [67, 80, 200],
    [95, 107, 122],
    [47, 93, 140],
];

pub fn colore_qualita(l: Livello) -> [u8; 3] {
    match l {
        Livello::Buono => [29, 122, 69],
        Livello::Dubbio => [199, 119, 0],
        Livello::Scarso => [200, 50, 60],
    }
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// L'asse orizzontale: in dimensione (logaritmico) o nel tempo/distanza dello strumento.
#[derive(Clone, Copy, Debug)]
pub struct AsseX {
    pub dimensione: bool,
    pub da: f64,
    pub a: f64,
}

impl AsseX {
    pub fn per(corsa: &Corsa, dimensione: bool) -> AsseX {
        let dimensione = dimensione && !corsa.ladder.is_empty();
        if dimensione {
            let (lo, hi) = corsa.intervallo();
            return AsseX { dimensione, da: lo, a: hi };
        }
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for c in &corsa.campioni {
            for &x in &c.x {
                lo = lo.min(x);
                hi = hi.max(x);
            }
        }
        if !lo.is_finite() || hi <= lo {
            (lo, hi) = (0.0, 1.0);
        }
        AsseX { dimensione, da: lo, a: hi }
    }

    /// Da 0 a 1 lungo l'asse. La distanza di TapeStation cresce verso le dimensioni piccole: si gira.
    pub fn t(&self, v: f64, distanza: bool) -> f64 {
        if self.dimensione {
            (v.max(1e-9).ln() - self.da.ln()) / (self.a.ln() - self.da.ln())
        } else if distanza {
            1.0 - (v - self.da) / (self.a - self.da)
        } else {
            (v - self.da) / (self.a - self.da)
        }
    }

    /// Le tacche: dimensioni tonde, o valori del tempo.
    pub fn tacche(&self) -> Vec<f64> {
        if self.dimensione {
            let mut v = Vec::new();
            // Con estremi assurdi (zero, infinito) il ciclo non finiva più e riempiva la memoria.
            if !(self.da > 0.0 && self.a.is_finite() && self.a > self.da) {
                return v;
            }
            let mut p = 10f64.powf(self.da.log10().floor());
            // Con un estremo piccolissimo (5e-324 da una calibrazione rovinata) la potenza di dieci va a zero e
            // il ciclo non finiva più: la finestra restava bloccata sul grafico.
            while p > 0.0 && p <= self.a * 1.0001 && v.len() < 200 {
                for m in [1.0, 2.0, 5.0] {
                    let x = p * m;
                    if x >= self.da * 0.999 && x <= self.a * 1.001 {
                        v.push(x);
                    }
                }
                p *= 10.0;
            }
            v
        } else {
            let span = self.a - self.da;
            let mut v = Vec::new();
            if !(span.is_finite() && span > 0.0) {
                return v;
            }
            // Oltre 2.000 di ampiezza il passo cresce con le potenze di dieci (prima restava 200 e
            // un file con tempi enormi chiedeva miliardi di tacche).
            let passo = [0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0].into_iter().find(|p| span / p <= 10.0).unwrap_or_else(|| {
                let p10 = 10f64.powf((span / 10.0).log10().floor());
                [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * p10).find(|s| span / s <= 10.0).unwrap_or(10.0 * p10)
            });
            let mut x = (self.da / passo).ceil() * passo;
            while x <= self.a && v.len() < 200 {
                v.push(x);
                x += passo;
            }
            v
        }
    }
}

/// Il valore di un punto sull'asse.
fn punto(c: &Campione, i: usize, ax: &AsseX) -> Option<f64> {
    if ax.dimensione {
        c.dim.get(i).copied().filter(|d| d.is_finite())
    } else {
        c.x.get(i).copied()
    }
}

/// L'elettroferogramma in SVG: un campione (con picchi, marker, regione e indice) o tutti sovrapposti.
#[allow(clippy::too_many_arguments)]
pub fn traccia_svg(corsa: &Corsa, sc: &Scelte, quali: &[usize], w: f64, h: f64, titolo: bool, ax: &AsseX) -> String {
    let mut v = String::new();
    let (l, t, r, b) = (70.0, if titolo { 48.0 } else { 18.0 }, 20.0, 52.0);
    let (pw, ph) = (w - l - r, h - t - b);
    let distanza = corsa.asse == Asse::Distanza;
    let xpx = |x: f64| l + ax.t(x, distanza).clamp(-0.02, 1.02) * pw;
    let _ = write!(v, "<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"#FFFFFF\"/>\n");
    // La scala: il più alto fuori dai marker (con i marker si taglierebbe tutto).
    let mut alto = 0.0f64;
    for &i in quali {
        if let Some(c) = corsa.campioni.get(i) {
            alto = alto.max(c.massimo(false));
        }
    }
    let alto = alto.max(1e-6) * 1.15;
    // Dentro il riquadro: il marker, fuori scala, si ferma in cima e non copre il titolo.
    let ypx = |y: f64| t + ph - (y / alto).clamp(0.0, 1.0) * ph;
    // I valori dell'asse verticale, con un passo tondo (1, 2 o 5 per una potenza di dieci).
    let grezzo = alto / 5.0;
    let p10 = 10f64.powf(grezzo.log10().floor());
    let passo = [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * p10).find(|s| *s >= grezzo).unwrap_or(10.0 * p10);
    let mut yv = 0.0;
    // Con un picco infinito nel CSV il passo era infinito e il ciclo non finiva più.
    let mut tacche_y = 0;
    while yv <= alto * 0.999 && tacche_y < 50 {
        tacche_y += 1;
        let y = ypx(yv);
        if yv > 0.0 {
            let _ = write!(v, "<line x1=\"{l}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\" stroke=\"#F0EBF4\" stroke-width=\"1\"/>\n", l + pw);
        }
        let et = if passo < 1.0 { dec(yv) } else { intero(yv) };
        let _ = write!(v, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"12\" text-anchor=\"end\" fill=\"#4A3D5C\">{et}</text>\n", l - 6.0, y + 4.0);
        yv += passo;
    }
    // La griglia e le tacche.
    for tk in ax.tacche() {
        let x = xpx(tk);
        let _ = write!(v, "<line x1=\"{x:.1}\" y1=\"{t}\" x2=\"{x:.1}\" y2=\"{:.1}\" stroke=\"#E4DCEC\" stroke-width=\"1\"/>\n", t + ph);
        let et = if ax.dimensione { intero(tk) } else { dec(tk) };
        let _ = write!(v, "<text x=\"{x:.1}\" y=\"{:.1}\" font-size=\"13\" text-anchor=\"middle\" fill=\"#4A3D5C\">{et}</text>\n", t + ph + 18.0);
    }
    let nome_x = if ax.dimensione {
        format!("{} [{}]", tr("Dimensione"), corsa.u_dim)
    } else if distanza {
        tr("Distanza sul gel")
    } else {
        tr("Tempo di migrazione [s]")
    };
    let _ = write!(v, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"14\" text-anchor=\"middle\" fill=\"#4A3D5C\">{}</text>\n", l + pw / 2.0, h - 8.0, esc(&nome_x));
    let _ = write!(v, "<text transform=\"translate(15 {:.1}) rotate(-90)\" font-size=\"14\" text-anchor=\"middle\" fill=\"#4A3D5C\">{}</text>\n", t + ph / 2.0, esc(&tr("Fluorescenza [FU]")));
    let _ = write!(v, "<line x1=\"{l}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"#9A8FA8\"/>\n", t + ph, l + pw, t + ph);
    let singolo = quali.len() == 1;
    // La regione (scelta a mano o del file) dietro la traccia.
    if singolo && ax.dimensione {
        if let Some(c) = corsa.campioni.get(quali[0]).filter(|c| !c.ladder) {
            if let Some(g) = regione_di(c, corsa, sc) {
                let (xa, xb) = (xpx(g.da), xpx(g.a));
                let _ = write!(v, "<rect x=\"{:.1}\" y=\"{t}\" width=\"{:.1}\" height=\"{ph:.1}\" fill=\"#A66D00\" fill-opacity=\"0.09\"/>\n", xa.min(xb), (xb - xa).abs());
                let _ = write!(v, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"13\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#A66D00\">{} {}–{} {}</text>\n", (xa + xb) / 2.0, t + 16.0, esc(&tr("regione")), intero(g.da), intero(g.a), corsa.u_dim);
            }
        }
    }
    // Le tracce.
    for (k, &i) in quali.iter().enumerate() {
        let Some(c) = corsa.campioni.get(i) else { continue };
        let col = if singolo { [166, 109, 0] } else { TAVOLOZZA[k % TAVOLOZZA.len()] };
        let mut pts = String::new();
        let mut primo = None;
        let mut ultimo = 0.0;
        let passo = (c.y.len() / 2400).max(1);
        for j in (0..c.y.len()).step_by(passo) {
            let Some(xv) = punto(c, j, ax) else { continue };
            if !sc.marker && c.nel_marker(c.x[j]) {
                continue;
            }
            let x = xpx(xv);
            if !(l - 1.0..=l + pw + 1.0).contains(&x) {
                continue;
            }
            let y = ypx(c.y[j] as f64);
            if primo.is_none() {
                primo = Some(x);
            }
            ultimo = x;
            let _ = write!(pts, "{x:.1},{y:.1} ");
        }
        if pts.is_empty() {
            continue;
        }
        if singolo {
            let base = t + ph;
            let _ = write!(v, "<polygon points=\"{:.1},{base:.1} {pts}{ultimo:.1},{base:.1}\" fill=\"#F2B631\" fill-opacity=\"0.28\"/>\n", primo.unwrap_or(l));
        }
        let _ = write!(v, "<polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linejoin=\"round\"/>\n", hex(col), if singolo { 2.2 } else { 1.6 });
    }
    // I picchi e i marker con le dimensioni (un campione solo).
    if singolo {
        if let Some(c) = corsa.campioni.get(quali[0]) {
            let mut usati: Vec<f64> = Vec::new();
            let mut picchi: Vec<&super::Picco> = c.picchi.iter().filter(|p| p.dimensione.is_some()).collect();
            picchi.sort_by(|a, b| b.altezza.unwrap_or(0.0).total_cmp(&a.altezza.unwrap_or(0.0)));
            for p in picchi.into_iter().take(12) {
                if p.marker != Marker::No && !sc.marker {
                    continue;
                }
                let d = p.dimensione.unwrap_or(0.0);
                let xv = if ax.dimensione { Some(d) } else { p.x };
                let Some(xv) = xv else { continue };
                let x = xpx(xv);
                if !(l..=l + pw).contains(&x) || usati.iter().any(|u| (u - x).abs() < 34.0) {
                    continue;
                }
                usati.push(x);
                let yv = if ax.dimensione { c.alla_dimensione(d) } else { c.alla_dimensione(d).max(0.0) };
                let y = ypx(yv).max(t + 14.0);
                let (et, col) = match p.marker {
                    Marker::Inferiore => (format!("LM {}", intero(d)), "#7A6D8A"),
                    Marker::Superiore => (format!("UM {}", intero(d)), "#7A6D8A"),
                    Marker::No => (format!("{} {}", intero(d), corsa.u_dim), "#30213E"),
                };
                // La scritta resta dentro il riquadro: sul bordo sinistro coprirebbe i valori dell'asse.
                let mezza = et.chars().count() as f64 * 3.6 + 2.0;
                let xt = x.clamp(l + mezza, (l + pw - mezza).max(l + mezza));
                let _ = write!(v, "<text x=\"{xt:.1}\" y=\"{:.1}\" font-size=\"12.5\" font-weight=\"700\" text-anchor=\"middle\" fill=\"{col}\">{}</text>\n", y - 6.0, esc(&et));
            }
            if titolo {
                let _ = write!(v, "<text x=\"{:.1}\" y=\"30\" font-size=\"18\" font-weight=\"800\" fill=\"#30213E\">{}</text>\n", l + 4.0, esc(&c.etichetta()));
                // L'indice di qualità o l'avviso in alto a destra.
                if let Some(q) = c.indice(corsa.indice.as_deref()) {
                    let et = format!("{} {}", corsa.indice.as_deref().unwrap_or(""), indice_fmt(q));
                    let wq = 18.0 + et.chars().count() as f64 * 8.6;
                    let _ = write!(v, "<rect x=\"{:.1}\" y=\"10\" width=\"{wq:.1}\" height=\"26\" rx=\"13\" fill=\"{}\"/><text x=\"{:.1}\" y=\"28\" font-size=\"15\" font-weight=\"800\" text-anchor=\"middle\" fill=\"#FFFFFF\">{}</text>\n", w - r - wq, hex(colore_qualita(livello(q, sc.soglie))), w - r - wq / 2.0, esc(&et));
                } else if let Some(a) = avvisi(c, corsa, sc).first() {
                    let wq = 18.0 + a.chars().count() as f64 * 7.6;
                    let _ = write!(v, "<rect x=\"{:.1}\" y=\"10\" width=\"{wq:.1}\" height=\"26\" rx=\"13\" fill=\"#C77700\"/><text x=\"{:.1}\" y=\"28\" font-size=\"13.5\" font-weight=\"700\" text-anchor=\"middle\" fill=\"#FFFFFF\">{}</text>\n", w - r - wq, w - r - wq / 2.0, esc(a));
                }
            }
        }
    } else if titolo {
        // La legenda dei sovrapposti.
        let mut x = l + 4.0;
        let mut y = 22.0;
        for (k, &i) in quali.iter().enumerate() {
            let Some(c) = corsa.campioni.get(i) else { continue };
            let et = c.pozzetto.clone();
            let wq = 26.0 + et.chars().count() as f64 * 8.0;
            if x + wq > w - r {
                x = l + 4.0;
                y += 18.0;
            }
            let _ = write!(v, "<rect x=\"{x:.1}\" y=\"{:.1}\" width=\"14\" height=\"4\" fill=\"{}\"/><text x=\"{:.1}\" y=\"{y:.1}\" font-size=\"13\" font-weight=\"700\" fill=\"#30213E\">{}</text>\n", y - 6.0, hex(TAVOLOZZA[k % TAVOLOZZA.len()]), x + 18.0, esc(&et));
            x += wq;
        }
    }
    v
}

/// Il gel virtuale: una corsia per campione (il ladder per primo), le dimensioni piccole in basso.
#[allow(clippy::too_many_arguments)]
pub fn gel_svg(corsa: &Corsa, sc: &Scelte, corsie: &[usize], scelto: Option<usize>, w: f64, h: f64, piccolo: bool) -> String {
    let mut v = String::new();
    let _ = write!(v, "<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"#14121A\"/>\n");
    let (t, b) = if piccolo { (22.0, 8.0) } else { (34.0, 30.0) };
    let x0 = if piccolo { 40.0 } else { 52.0 };
    let n = corsie.len().max(1) as f64;
    let lw = (w - x0 - 8.0) / n;
    let ph = h - t - b;
    let ax = AsseX::per(corsa, true);
    let su_dimensione = ax.dimensione;
    let ax = if su_dimensione { ax } else { AsseX::per(corsa, false) };
    let distanza = corsa.asse == Asse::Distanza;
    // y: le dimensioni grandi in alto.
    let ypx = |tt: f64| t + ph - tt * ph;
    // Le dimensioni del ladder a sinistra.
    if su_dimensione {
        let mut prima = f64::NEG_INFINITY;
        let mut tacche: Vec<f64> = corsa.ladder.iter().map(|l| l.0).collect();
        tacche.sort_by(|a, b| b.total_cmp(a));
        for d in tacche {
            let y = ypx(ax.t(d, false));
            if (y - prima).abs() < 13.0 {
                continue;
            }
            prima = y;
            let _ = write!(v, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"11.5\" text-anchor=\"end\" fill=\"#BDB4C9\">{}</text>\n", x0 - 6.0, y + 4.0, intero(d));
        }
    }
    let righe = (ph / 1.5).max(60.0) as usize;
    for (k, &i) in corsie.iter().enumerate() {
        let Some(c) = corsa.campioni.get(i) else { continue };
        let cx = x0 + k as f64 * lw;
        let (xa, wa) = (cx + lw * 0.12, lw * 0.76);
        let _ = write!(v, "<rect x=\"{xa:.1}\" y=\"{t:.1}\" width=\"{wa:.1}\" height=\"{ph:.1}\" fill=\"#E9E5EE\"/>\n");
        // La banda: per ogni riga del gel il segnale più alto che ci cade, scalato sul campione.
        let alto = c.massimo(false).max(1e-6);
        let mut riga = vec![0.0f64; righe];
        let mut toccata = vec![false; righe];
        for j in 0..c.y.len() {
            let Some(xv) = punto(c, j, &ax) else { continue };
            if !sc.marker && c.nel_marker(c.x[j]) {
                continue;
            }
            let tt = ax.t(xv, distanza && !su_dimensione);
            if !(0.0..=1.0).contains(&tt) {
                continue;
            }
            let r = ((1.0 - tt) * (righe - 1) as f64).round() as usize;
            riga[r] = riga[r].max(c.y[j] as f64 / alto);
            toccata[r] = true;
        }
        // Dove le dimensioni grandi si stringono più righe del gel cadono fra due punti del segnale: senza
        // riempirle resterebbero righe chiare dentro la banda. Si riempiono fra le due righe vicine.
        let toccate: Vec<usize> = (0..righe).filter(|&r| toccata[r]).collect();
        for w2 in toccate.windows(2) {
            let (a, b) = (w2[0], w2[1]);
            for r in a + 1..b {
                let f = (r - a) as f64 / (b - a) as f64;
                riga[r] = riga[a] + (riga[b] - riga[a]) * f;
            }
        }
        // Le poche righe in cima e in fondo che nessun punto raggiunge prendono la riga vicina.
        if let (Some(&a), Some(&b)) = (toccate.first(), toccate.last()) {
            for r in a.saturating_sub(3)..a {
                riga[r] = riga[a];
            }
            for r in b + 1..(b + 4).min(righe) {
                riga[r] = riga[b];
            }
        }
        let hr = ph / righe as f64;
        for (r, &a) in riga.iter().enumerate() {
            if a < 0.02 {
                continue;
            }
            // Colore pieno (il chiaro della corsia mescolato con la banda): rettangoli trasparenti che si
            // sovrappongono di poco farebbero righe più scure.
            let m = |chiaro: f64, scuro: f64| (chiaro + (scuro - chiaro) * a.min(1.0)).round() as u8;
            let col = [m(233.0, 20.0), m(229.0, 16.0), m(238.0, 28.0)];
            let _ = write!(v, "<rect x=\"{xa:.1}\" y=\"{:.2}\" width=\"{wa:.1}\" height=\"{:.2}\" fill=\"{}\"/>\n", t + r as f64 * hr, hr + 0.6, hex(col));
        }
        if !piccolo || lw > 18.0 {
            let et = if c.ladder { "L".to_string() } else { c.pozzetto.clone() };
            let col = if Some(i) == scelto { "#F2B631" } else { "#E9E5EE" };
            let _ = write!(v, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"{}\" font-weight=\"700\" text-anchor=\"middle\" fill=\"{col}\">{}</text>\n", cx + lw / 2.0, t - 10.0, if piccolo { 11 } else { 12 }, esc(&et));
        }
        if !piccolo {
            if let Some(q) = c.indice(corsa.indice.as_deref()) {
                let _ = write!(v, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"12\" font-weight=\"700\" text-anchor=\"middle\" fill=\"{}\">{}</text>\n", cx + lw / 2.0, h - 10.0, hex(colore_qualita(livello(q, sc.soglie))), indice_fmt(q));
            }
        }
        if Some(i) == scelto {
            let _ = write!(v, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"none\" stroke=\"#F2B631\" stroke-width=\"2\"/>\n", cx + lw * 0.06, t - 2.0, lw * 0.88, ph + 4.0);
        }
    }
    v
}

/// Le corsie del gel: il ladder per primo, poi i campioni come sono nel file.
pub fn corsie(corsa: &Corsa) -> Vec<usize> {
    let mut v: Vec<usize> = corsa.campioni.iter().enumerate().filter(|(_, c)| c.ladder).map(|(i, _)| i).take(1).collect();
    v.extend(corsa.campioni.iter().enumerate().filter(|(_, c)| !c.ladder).map(|(i, _)| i));
    v
}

fn svg(w: f64, h: f64, dentro: &str) -> String {
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"Figtree, Arial, sans-serif\">\n{dentro}</svg>\n")
}

/// Il PNG: il gel o l'elettroferogramma (un campione o tutti sovrapposti), come si guarda.
pub fn png(corsa: &Corsa, sc: &Scelte) -> Result<Vec<u8>, String> {
    let (w, h) = (1400.0, 760.0);
    let dentro = if sc.png_gel {
        // Il gel esportato non ha il riquadro della corsia scelta nella finestra.
        gel_svg(corsa, sc, &corsie(corsa), None, w, h, false)
    } else {
        let ax = AsseX::per(corsa, sc.asse_dimensione);
        let quali: Vec<usize> = match sc.png_campione {
            Some(i) if i < corsa.campioni.len() => vec![i],
            _ => corsa.veri().map(|(i, _)| i).collect(),
        };
        traccia_svg(corsa, sc, &quali, w, h, true, &ax)
    };
    crate::citometria::grafico::png_da_svg(&svg(w, h, &dentro))
}

/// Una pagina A4 orizzontale (2 unità per punto) in JPEG.
/// Una pagina del rapporto disegnata, con le sue scritte: nel PDF diventano testo che si seleziona e si cerca.
fn pagina_jpeg(dentro: &str) -> Result<((Vec<u8>, u32, u32), Vec<crate::ocr::Line>), String> {
    let s = svg(1684.0, 1190.0, dentro);
    let righe = crate::citometria::grafico::testi_da_svg(&s, 1.04)?;
    let pm = pixmap_da_svg(&s, 1.04)?;
    let (w, h) = (pm.width(), pm.height());
    let rgb: Vec<u8> = pm.data().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let img = image::RgbImage::from_raw(w, h, rgb).ok_or_else(|| "immagine".to_string())?;
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 88).encode_image(&img).map_err(|e| e.to_string())?;
    Ok(((jpeg, w, h), righe))
}

/// Un blocco SVG spostato.
fn sposta(x: f64, y: f64, dentro: &str) -> String {
    format!("<g transform=\"translate({x:.1} {y:.1})\">\n{dentro}</g>\n")
}

/// Una tabella semplice: teste e righe, con le colonne larghe come dice `larghe`.
fn tabella(x: f64, y: f64, larghe: &[f64], teste: &[String], righe: &[Vec<(String, Option<[u8; 3]>)>], max: usize) -> (String, f64) {
    let mut v = String::new();
    let alto = 26.0;
    let tot: f64 = larghe.iter().sum();
    let _ = write!(v, "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{tot:.1}\" height=\"{alto}\" fill=\"#E6F0D2\"/>\n");
    let mut cx = x;
    for (k, t) in teste.iter().enumerate() {
        let _ = write!(v, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"14\" font-weight=\"700\" fill=\"#30213E\">{}</text>\n", cx + 6.0, y + 18.0, esc(t));
        cx += larghe[k];
    }
    let mut yy = y + alto;
    for (n, r) in righe.iter().enumerate() {
        if n >= max {
            let _ = write!(v, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"14\" fill=\"#7A6E88\">{}</text>\n", x + 6.0, yy + 18.0, esc(&format!("… {} {}", righe.len() - max, tr("altre righe nell'Excel"))));
            yy += alto;
            break;
        }
        if n % 2 == 1 {
            let _ = write!(v, "<rect x=\"{x:.1}\" y=\"{yy:.1}\" width=\"{tot:.1}\" height=\"{alto}\" fill=\"#F7F4FA\"/>\n");
        }
        let mut cx = x;
        for (k, (t, col)) in r.iter().enumerate() {
            let (peso, colore) = match col {
                Some(c) => ("700", hex(*c)),
                None => ("400", "#30213E".to_string()),
            };
            let mut t = t.clone();
            let maxc = (larghe.get(k).copied().unwrap_or(100.0) / 7.6) as usize;
            if t.chars().count() > maxc && maxc > 3 {
                t = t.chars().take(maxc - 1).collect::<String>() + "…";
            }
            let _ = write!(v, "<text x=\"{:.1}\" y=\"{:.1}\" font-size=\"14\" font-weight=\"{peso}\" fill=\"{colore}\">{}</text>\n", cx + 6.0, yy + 18.0, esc(&t));
            cx += larghe.get(k).copied().unwrap_or(100.0);
        }
        yy += alto;
    }
    (v, yy)
}

/// Le righe dell'intestazione del rapporto.
fn testata(corsa: &Corsa, nome_file: &str, pagina: usize, pagine: usize) -> String {
    let mut v = String::new();
    let _ = write!(v, "<rect x=\"0\" y=\"0\" width=\"1684\" height=\"1190\" fill=\"#FFFFFF\"/>\n");
    let _ = write!(v, "<text x=\"60\" y=\"58\" font-size=\"28\" font-weight=\"800\" fill=\"#30213E\">{}</text>\n", esc(&corsa.titolo()));
    let mut riga = vec![nome_file.to_string()];
    if !corsa.data.is_empty() {
        riga.push(corsa.data.clone());
    }
    if !corsa.software.is_empty() {
        riga.push(corsa.software.clone());
    }
    let _ = write!(v, "<text x=\"60\" y=\"88\" font-size=\"16\" fill=\"#4A3D5C\">{}</text>\n", esc(&riga.join(" · ")));
    let _ = write!(v, "<text x=\"1624\" y=\"1166\" font-size=\"14\" text-anchor=\"end\" fill=\"#7A6E88\">{pagina} / {pagine}</text>\n");
    let _ = write!(v, "<text x=\"60\" y=\"1166\" font-size=\"14\" fill=\"#7A6E88\">{}</text>\n", esc(&format!("Cedro {} · {}", env!("CARGO_PKG_VERSION"), tr("valori del software Agilent; le regioni scelte a mano sono calcolate da Cedro"))));
    v
}

/// Il rapporto PDF: il riepilogo (gel e tabella dei campioni), poi una pagina per campione o i campioni sovrapposti.
pub fn pdf(corsa: &Corsa, sc: &Scelte, nome_file: &str) -> Result<Vec<u8>, String> {
    let veri: Vec<usize> = corsa.veri().map(|(i, _)| i).collect();
    let tutti: Vec<usize> = if veri.is_empty() { (0..corsa.campioni.len()).collect() } else { veri.clone() };
    let pagine_campioni = if sc.sovrapposti || !corsa.ha_traccia() { usize::from(corsa.ha_traccia()) } else { tutti.len() };
    // Il riepilogo può andare su più pagine se i campioni sono tanti (una 96 pozzetti).
    let per_pagina = 26usize;
    let righe_riep = riepilogo_righe(corsa, sc, &tutti);
    let pagine_riep = righe_riep.len().div_ceil(per_pagina).max(1);
    let totale = pagine_riep + pagine_campioni;
    let mut out = Vec::new();
    let ax = AsseX::per(corsa, sc.asse_dimensione);
    for pr in 0..pagine_riep {
        let mut v = testata(corsa, nome_file, pr + 1, totale);
        let mut y0 = 118.0;
        if pr == 0 && corsa.ha_traccia() {
            let gw = 1564.0;
            let gh = 330.0;
            v += &sposta(60.0, y0, &gel_svg(corsa, sc, &corsie(corsa), None, gw, gh, corsie(corsa).len() > 24));
            y0 += gh + 24.0;
        }
        let (teste, larghe) = riepilogo_teste(corsa, sc);
        let parte: Vec<_> = righe_riep.iter().skip(pr * per_pagina).take(per_pagina).cloned().collect();
        let quante = if pr == 0 && corsa.ha_traccia() { ((1120.0 - y0) / 26.0) as usize - 1 } else { per_pagina };
        let (t, _) = tabella(60.0, y0, &larghe, &teste, &parte, quante.max(4));
        v += &t;
        if pr == 0 && !corsa.note.is_empty() {
            let mut y = 1120.0 - corsa.note.len() as f64 * 20.0;
            for n in &corsa.note {
                let _ = write!(v, "<text x=\"60\" y=\"{y:.1}\" font-size=\"14\" fill=\"#A66D00\">{}</text>\n", esc(n));
                y += 20.0;
            }
        }
        out.push(pagina_jpeg(&v)?);
    }
    if corsa.ha_traccia() {
        if sc.sovrapposti {
            let mut v = testata(corsa, nome_file, pagine_riep + 1, totale);
            v += &sposta(60.0, 118.0, &traccia_svg(corsa, sc, &tutti, 1564.0, 980.0, true, &ax));
            out.push(pagina_jpeg(&v)?);
        } else {
            for (k, &i) in tutti.iter().enumerate() {
                out.push(pagina_jpeg(&pagina_campione(corsa, sc, i, nome_file, pagine_riep + k + 1, totale, &ax))?);
            }
        }
    }
    let (pagine, righe): (Vec<_>, Vec<_>) = out.into_iter().unzip();
    Ok(crate::pdf::pdf_from_jpegs_text(&pagine, &righe))
}

fn riepilogo_teste(corsa: &Corsa, sc: &Scelte) -> (Vec<String>, Vec<f64>) {
    let mut t = vec![tr("Pozzetto"), tr("Campione"), format!("{} [{}]", tr("Conc."), corsa.u_conc)];
    let mut l = vec![110.0, 420.0, 170.0];
    if let Some(q) = &corsa.indice {
        t.push(q.clone());
        l.push(90.0);
    }
    let origine = if sc.regione.is_some() { " (Cedro)" } else { "" };
    t.push(format!("{} [{}]{origine}", tr("Regione"), corsa.u_dim));
    l.push(190.0);
    t.push(format!("{} [{}]", tr("Conc. regione"), corsa.u_conc));
    l.push(170.0);
    t.push(format!("{} [{}]", tr("Media"), corsa.u_dim));
    l.push(120.0);
    t.push(tr("Avvisi"));
    let usato: f64 = l.iter().sum();
    l.push(1564.0 - usato);
    (t, l)
}

fn riepilogo_righe(corsa: &Corsa, sc: &Scelte, quali: &[usize]) -> Vec<Vec<(String, Option<[u8; 3]>)>> {
    let mut out = Vec::new();
    for &i in quali {
        let c = &corsa.campioni[i];
        let mut r = vec![(c.pozzetto.clone(), None), (c.nome.clone(), None), (opz(c.conc), None)];
        if corsa.indice.is_some() {
            r.push(match c.indice(corsa.indice.as_deref()) {
                Some(q) => (indice_fmt(q), Some(colore_qualita(livello(q, sc.soglie)))),
                None => ("—".into(), None),
            });
        }
        match regione_di(c, corsa, sc) {
            Some(g) => {
                r.push((format!("{}–{}", intero(g.da), intero(g.a)), None));
                r.push((opz(g.conc), None));
                r.push((g.media.map(intero).unwrap_or_else(|| "—".into()), None));
            }
            None => r.extend([("—".to_string(), None), ("—".to_string(), None), ("—".to_string(), None)]),
        }
        let av = avvisi(c, corsa, sc);
        r.push((av.join(", "), if av.is_empty() { None } else { Some([200, 50, 60]) }));
        out.push(r);
    }
    out
}

/// La pagina di un campione: la traccia grande, il gel con ladder e campione accanto, i picchi e la qualità.
#[allow(clippy::too_many_arguments)]
fn pagina_campione(corsa: &Corsa, sc: &Scelte, i: usize, nome_file: &str, pagina: usize, pagine: usize, ax: &AsseX) -> String {
    let c = &corsa.campioni[i];
    let mut v = testata(corsa, nome_file, pagina, pagine);
    let gel = sc.gel_accanto;
    let tw = if gel { 1564.0 - 210.0 } else { 1564.0 };
    v += &sposta(60.0, 110.0, &traccia_svg(corsa, sc, &[i], tw, 560.0, true, ax));
    if gel {
        let mut lane: Vec<usize> = corsa.campioni.iter().position(|c| c.ladder).into_iter().collect();
        lane.push(i);
        v += &sposta(60.0 + tw + 20.0, 110.0, &gel_svg(corsa, sc, &lane, Some(i), 190.0, 560.0, true));
    }
    // I picchi.
    let mut teste = vec![format!("{} [{}]", tr("Dimensione"), corsa.u_dim), format!("{} [{}]", tr("Conc."), corsa.u_conc), format!("{} [{}]", tr("Molarità"), corsa.u_mol), tr("% del totale"), tr("Note")];
    let larghe = vec![170.0, 170.0, 190.0, 140.0, 330.0];
    let righe: Vec<Vec<(String, Option<[u8; 3]>)>> = c
        .picchi
        .iter()
        .filter(|p| sc.marker || p.marker == Marker::No)
        .map(|p| {
            let nota = match p.marker {
                Marker::Inferiore => tr("marker inferiore"),
                Marker::Superiore => tr("marker superiore"),
                Marker::No => p.nota.clone(),
            };
            vec![(p.dimensione.map(intero).unwrap_or_else(|| "—".into()), None), (opz(p.conc), None), (opz(p.molarita), None), (opz(p.percento), None), (nota, if p.marker != Marker::No { Some([122, 109, 138]) } else { None })]
        })
        .collect();
    let _ = write!(v, "<text x=\"60\" y=\"708\" font-size=\"18\" font-weight=\"800\" fill=\"#30213E\">{}</text>\n", esc(&tr("Picchi trovati dal software Agilent")));
    let (t, _) = tabella(60.0, 720.0, &larghe, &teste, &righe, 15);
    v += &t;
    teste.clear();
    // A destra: concentrazione, qualità, regione, avvisi.
    let x = 1100.0;
    let mut y = 708.0;
    let _ = write!(v, "<text x=\"{x}\" y=\"{y}\" font-size=\"18\" font-weight=\"800\" fill=\"#30213E\">{}</text>\n", esc(&tr("Campione")));
    y += 32.0;
    let mut voci: Vec<(String, String, Option<[u8; 3]>)> = vec![(tr("Concentrazione"), format!("{} {}", opz(c.conc), corsa.u_conc), None)];
    for (k, q) in &c.qualita {
        let col = (Some(k) == corsa.indice.as_ref()).then(|| colore_qualita(livello(*q, sc.soglie)));
        voci.push((k.clone(), qualita_fmt(k, *q), col));
    }
    for g in c.regioni.iter().cloned().chain(sc.regione.map(|(a, b)| regione(c, corsa, a, b))) {
        let et = format!("{} {}–{} {}{}", tr("Regione"), intero(g.da), intero(g.a), corsa.u_dim, if g.cedro { " (Cedro)" } else { "" });
        voci.push((et, format!("{} {} · {} {} · {} {}", opz(g.conc), corsa.u_conc, opz(g.molarita), corsa.u_mol, tr("media"), g.media.map(intero).unwrap_or_else(|| "—".into())), None));
    }
    for a in avvisi(c, corsa, sc) {
        voci.push((tr("Avviso"), a, Some([200, 50, 60])));
    }
    if !c.osservazioni.is_empty() {
        voci.push((tr("Osservazioni"), c.osservazioni.clone(), None));
    }
    for (k, val, col) in voci.into_iter().take(14) {
        let _ = write!(v, "<text x=\"{x}\" y=\"{y}\" font-size=\"14\" fill=\"#7A6E88\">{}</text>\n", esc(&k));
        let colore = col.map(hex).unwrap_or_else(|| "#30213E".into());
        let mut val = val;
        if val.chars().count() > 70 {
            val = val.chars().take(69).collect::<String>() + "…";
        }
        let _ = write!(v, "<text x=\"{x}\" y=\"{:.1}\" font-size=\"16\" font-weight=\"700\" fill=\"{colore}\">{}</text>\n", y + 20.0, esc(&val));
        y += 46.0;
    }
    v
}

/// Per i test e la finestra: quante dimensioni fra i punti del ladder.
pub fn acido_nome(a: Acido) -> &'static str {
    match a {
        Acido::Dna => "DNA",
        Acido::Rna => "RNA",
    }
}
