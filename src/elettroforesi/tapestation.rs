//! Agilent TapeStation: l'XML di TapeStation Analysis (campioni, picchi, regioni, RINe, DIN) e il CSV
//! del segnale accanto («…_Electropherogram.csv», una colonna per corsia, dall'alto del gel in giù).
//! La distanza si normalizza sui marker di ogni corsia e la dimensione viene dal ladder dello stesso
//! ScreenTape, come in bioanalyzeR.

use std::path::{Path, PathBuf};

use super::{calibra, coefficiente, figlio, numero, testo_di, tr, unita_conc, unita_mol, Acido, Asse, Campione, Corsa, Curva, Marker, Picco, Regione, Strumento};

/// L'XML è di TapeStation: radice `File` con `ScreenTapes` e `Samples`.
pub fn e_tapestation(t: &str) -> bool {
    let inizio = super::inizio(t, 8192);
    inizio.contains("<File>") && inizio.contains("<FileInformation>") && (t.contains("<ScreenTapes>") || t.contains("<ScreenTape>")) && t.contains("<Samples>")
}

/// «Ladder» nelle osservazioni, ma non «Ladder run as sample» né «Ladder sizing changed».
fn e_ladder(oss: &str) -> bool {
    let mut resto = oss;
    while let Some(i) = resto.find("Ladder") {
        let dopo = &resto[i + 6..];
        if !dopo.starts_with(" run as sample") && !dopo.starts_with(" sizing changed") {
            return true;
        }
        resto = dopo;
    }
    false
}

fn marker(oss: &str) -> Marker {
    let o = oss.to_ascii_lowercase();
    if o.contains("lower marker") {
        Marker::Inferiore
    } else if o.contains("upper marker") {
        Marker::Superiore
    } else {
        Marker::No
    }
}

/// Il CSV del segnale accanto all'XML.
fn csv_accanto(xml: &Path) -> Option<PathBuf> {
    let dir = xml.parent()?;
    let nome = xml.file_name()?.to_str()?;
    let basso = nome.to_lowercase();
    let radice = if basso.ends_with(".xml.gz") {
        &nome[..nome.len() - 7]
    } else if basso.ends_with(".xml") {
        &nome[..nome.len() - 4]
    } else {
        return None;
    };
    ["_Electropherogram.csv", "_Electropherogram.csv.gz", "_electropherogram.csv"].iter().map(|s| dir.join(format!("{radice}{s}"))).find(|p| p.is_file())
}

/// Le colonne del CSV: (pozzetto, segnale). La prima riga è «A1: Ladder,B1: …».
fn leggi_csv(p: &Path) -> Result<Vec<(String, Vec<f32>)>, String> {
    let t = super::testo(&super::leggi_file(p)?);
    let righe = crate::textconv::parse_csv(&t, ',');
    let Some(testa) = righe.first() else { return Err(tr("Il CSV del segnale è vuoto.")) };
    let mut col: Vec<(String, Vec<f32>)> = testa.iter().map(|h| (h.split(':').next().unwrap_or("").trim().to_string(), Vec::new())).collect();
    for r in &righe[1..] {
        if r.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        for (k, c) in col.iter_mut().enumerate() {
            c.1.push(r.get(k).and_then(|v| super::numero(v)).unwrap_or(0.0) as f32);
        }
    }
    col.retain(|c| !c.0.is_empty() || !c.1.is_empty());
    Ok(col)
}

pub fn leggi(p: &Path, t: &str) -> Result<Corsa, String> {
    let doc = roxmltree::Document::parse(t).map_err(|e| format!("XML: {e}"))?;
    let root = doc.root_element();
    let assay = testo_di(root, "FileInformation/Assay");
    let u_conc = unita_conc(&testo_di(root, "Assay/Units/ConcentrationUnit"));
    let u_dim = match testo_di(root, "Assay/Units/MolecularWeightUnit").as_str() {
        "" => "bp".to_string(),
        u => u.to_string(),
    };
    let rna = assay.contains("RNA");
    let acido = if rna { Acido::Rna } else { Acido::Dna };
    let mut info: Vec<(String, String)> = vec![(tr("Strumento"), "Agilent TapeStation".into()), (tr("Kit"), assay.clone())];
    let mut corsa = Corsa {
        strumento: Strumento::TapeStation,
        kit: assay.clone(),
        acido,
        u_dim: u_dim.clone(),
        u_mol: unita_mol(&u_conc),
        u_conc,
        campioni: Vec::new(),
        info: Vec::new(),
        file: vec![p.to_path_buf()],
        data: testo_di(root, "FileInformation/RunEndDate"),
        software: String::new(),
        asse: Asse::Distanza,
        indice: None,
        ladder: Vec::new(),
        note: Vec::new(),
    };
    // I nastri: data, temperatura, strumento.
    let mut temperatura = String::new();
    if let Some(tapes) = figlio(root, "ScreenTapes") {
        let mut ids = Vec::new();
        for st in tapes.children().filter(|c| c.is_element() && c.tag_name().name() == "ScreenTape") {
            ids.push(testo_di(st, "ScreenTapeID"));
            if temperatura.is_empty() {
                temperatura = testo_di(st, "ElectrophoresisTemp");
            }
            if corsa.software.is_empty() {
                let v = testo_di(st, "Environment/AnalysisVersion");
                if !v.is_empty() {
                    corsa.software = format!("TapeStation Analysis {v}");
                }
                for (k, tag) in [("Numero di serie", "Environment/InstrumentSerialNumber"), ("Operatore", "Environment/Experimenter"), ("Computer", "Environment/Computer"), ("Versione del controller", "Environment/ControllerVersion")] {
                    let v = testo_di(st, tag);
                    if !v.is_empty() {
                        info.push((tr(k), v));
                    }
                }
            }
        }
        if !ids.is_empty() {
            info.push((tr("ScreenTape"), ids.join(", ")));
        }
    }
    if !temperatura.is_empty() {
        info.push((tr("Temperatura dell'elettroforesi"), format!("{temperatura} °C")));
    }
    // I campioni.
    let samples = figlio(root, "Samples").ok_or_else(|| tr("Nell'XML mancano i campioni."))?;
    for s in samples.children().filter(|c| c.is_element() && c.tag_name().name() == "Sample") {
        let pozzetto = testo_di(s, "WellNumber");
        let mut nome = testo_di(s, "Comment");
        let oss = testo_di(s, "Observations");
        let ladder = e_ladder(&oss);
        if nome.is_empty() {
            nome = pozzetto.clone();
        }
        let mut c = Campione { pozzetto, nome, ladder, osservazioni: oss, conc: numero(&testo_di(s, "Concentration")), supporto: testo_di(s, "ScreenTapeID"), ..Default::default() };
        let alert = testo_di(s, "Alert");
        if !alert.is_empty() {
            c.osservazioni = if c.osservazioni.is_empty() { alert } else { format!("{} · {alert}", c.osservazioni) };
        }
        if let Some(v) = numero(&testo_di(s, "RNA/RINe")) {
            c.qualita.push(("RINe".into(), v));
        }
        if let Some(v) = numero(&testo_di(s, "RNA/Ratio28S18SArea")) {
            c.qualita.push(("28S/18S".into(), v));
        }
        if let Some(v) = numero(&testo_di(s, "DIN")) {
            c.qualita.push(("DIN".into(), v));
        }
        if let Some(pk) = figlio(s, "Peaks") {
            for q in pk.children().filter(|c| c.is_element() && c.tag_name().name() == "Peak") {
                let o = testo_di(q, "Observations");
                let com = testo_di(q, "Comment");
                let pct = |t: &str| numero(&testo_di(q, t)).map(|v| v / 100.0);
                c.picchi.push(Picco {
                    dimensione: numero(&testo_di(q, "Size")),
                    da: numero(&testo_di(q, "FromMW")),
                    a: numero(&testo_di(q, "ToMW")),
                    conc: numero(&testo_di(q, "CalibratedQuantity")),
                    molarita: numero(&testo_di(q, "Molarity")),
                    percento: numero(&testo_di(q, "PercentOfTotal")).or_else(|| numero(&testo_di(q, "PercentIntegratedArea"))),
                    area: numero(&testo_di(q, "Area")),
                    altezza: numero(&testo_di(q, "Height")),
                    x: pct("RunDistance"),
                    x_da: pct("FromPercent"),
                    x_a: pct("ToPercent"),
                    marker: marker(&o),
                    nota: [o, com].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "),
                });
            }
        }
        if let Some(rg) = figlio(s, "Regions") {
            for q in rg.children().filter(|c| c.is_element() && c.tag_name().name() == "Region") {
                let (Some(da), Some(a)) = (numero(&testo_di(q, "From")), numero(&testo_di(q, "To"))) else { continue };
                c.regioni.push(Regione {
                    da,
                    a,
                    media: numero(&testo_di(q, "AverageSize")),
                    conc: numero(&testo_di(q, "Concentration")),
                    molarita: numero(&testo_di(q, "Molarity")),
                    percento: numero(&testo_di(q, "PercentOfTotal")),
                    nota: testo_di(q, "Comment"),
                    cedro: false,
                });
            }
        }
        corsa.campioni.push(c);
    }
    if corsa.campioni.is_empty() {
        return Err(tr("Nell'XML non ci sono campioni."));
    }
    let ha = |k: &str| corsa.campioni.iter().any(|c| c.qualita.iter().any(|(n, _)| n == k));
    corsa.indice = if ha("RINe") { Some("RINe".into()) } else if ha("DIN") { Some("DIN".into()) } else { None };
    // Il segnale.
    match csv_accanto(p) {
        Some(csv) => {
            let col = leggi_csv(&csv)?;
            corsa.file.push(csv.clone());
            let n = col.first().map(|c| c.1.len()).unwrap_or(0);
            if n == 760 {
                corsa.note.push(tr("Il CSV sembra «allineato»: per le dimensioni giuste esporta il segnale non allineato."));
            }
            let usate = col.iter().all(|(w, _)| !w.is_empty()) && corsa.campioni.iter().all(|c| col.iter().filter(|(w, _)| *w == c.pozzetto).count() == 1);
            for (i, c) in corsa.campioni.iter_mut().enumerate() {
                let y = if usate { col.iter().find(|(w, _)| *w == c.pozzetto).map(|x| x.1.clone()) } else { col.get(i).map(|x| x.1.clone()) };
                if let Some(y) = y {
                    let n = y.len();
                    c.x = (0..n).map(|k| (n - k) as f64 / n as f64).collect();
                    c.y = y;
                }
            }
        }
        None => corsa.note.push(tr("Manca il CSV del segnale accanto all'XML (…_Electropherogram.csv): ci sono le tabelle ma non la traccia. In TapeStation Analysis esportalo insieme all'XML.")),
    }
    calibra_tutto(&mut corsa);
    info.push((tr("File letti insieme"), corsa.file.iter().map(|f| super::nome(f)).collect::<Vec<_>>().join(" + ")));
    if !corsa.software.is_empty() {
        info.push((tr("Software"), corsa.software.clone()));
    }
    let n = corsa.campioni.iter().filter(|c| !c.ladder).count();
    let l = corsa.campioni.len() - n;
    info.push((tr("Campioni"), if l > 0 { format!("{n} + ladder") } else { n.to_string() }));
    let mk: Vec<String> = corsa.campioni.iter().find(|c| c.ladder).map(|c| c.picchi.iter().filter(|p| p.marker != Marker::No).filter_map(|p| p.dimensione.map(|d| format!("{} {}", if p.marker == Marker::Inferiore { tr("inferiore") } else { tr("superiore") }, super::uscite::intero(d)))).collect()).unwrap_or_default();
    if !mk.is_empty() {
        info.push((tr("Marker"), format!("{} {}", mk.join(", "), u_dim)));
    }
    if let Some(r) = corsa.campioni.iter().flat_map(|c| c.regioni.iter()).next() {
        info.push((tr("Regione"), format!("{}–{} {} ({})", super::uscite::intero(r.da), super::uscite::intero(r.a), u_dim, tr("dal file"))));
    }
    if let Some(q) = &corsa.indice {
        info.push((tr("Indice di qualità"), format!("{q}, {}", tr("come calcolato da TapeStation Analysis"))));
    }
    if !corsa.data.is_empty() {
        info.push((tr("Data corsa"), corsa.data.clone()));
    }
    info.push((tr("Nome nel software"), testo_di(root, "FileInformation/FileName")));
    info.retain(|(_, v)| !v.is_empty());
    corsa.info = info;
    Ok(corsa)
}

/// Normalizza ogni corsia sui suoi marker e la porta a dimensione con il ladder del suo ScreenTape.
fn calibra_tutto(corsa: &mut Corsa) {
    // La distanza relativa: 1 al marker inferiore, 0 al superiore (o all'inizio del gel se il kit non lo ha).
    let ha_superiore = corsa.campioni.iter().any(|c| c.picchi.iter().any(|p| p.marker == Marker::Superiore));
    let marker_di = |c: &Campione| -> Option<(f64, f64)> {
        let lo = c.picchi.iter().find(|p| p.marker == Marker::Inferiore)?.x?;
        let up = if ha_superiore { c.picchi.iter().find(|p| p.marker == Marker::Superiore)?.x? } else { 0.0 };
        (lo - up).abs().gt(&1e-6).then_some((lo, up))
    };
    let rel = |m: (f64, f64), d: f64| (d - m.1) / (m.0 - m.1);
    // Un ladder per nastro.
    let ladder: Vec<(String, Curva, Vec<(f64, f64)>)> = corsa
        .campioni
        .iter()
        .filter(|c| c.ladder)
        .filter_map(|c| {
            let m = marker_di(c)?;
            let punti: Vec<(f64, f64)> = c.picchi.iter().filter_map(|p| Some((rel(m, p.x?), p.dimensione?))).collect();
            let grezzi: Vec<(f64, f64)> = c.picchi.iter().filter_map(|p| Some((p.dimensione?, p.x?))).collect();
            Some((c.supporto.clone(), Curva::nuova(&punti)?, grezzi))
        })
        .collect();
    if ladder.is_empty() {
        if corsa.ha_traccia() {
            corsa.note.push(tr("Nella corsa non c'è un ladder leggibile: la traccia resta in distanza, senza dimensioni."));
        }
        return;
    }
    corsa.ladder = ladder[0].2.clone();
    let mut senza_marker = 0;
    for c in corsa.campioni.iter_mut() {
        let l = ladder.iter().find(|l| l.0 == c.supporto).unwrap_or(&ladder[0]);
        let Some(m) = marker_di(c) else {
            senza_marker += 1;
            continue;
        };
        calibra(c, &l.1, |d| Some(rel(m, d)));
        coefficiente(c, false);
    }
    if senza_marker > 0 && corsa.ha_traccia() {
        corsa.note.push(format!("{} {senza_marker}", tr("Corsie senza marker, rimaste senza dimensioni:")));
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn ladder_nelle_osservazioni() {
        assert!(e_ladder("Ladder"));
        assert!(!e_ladder("Ladder run as sample"));
        assert!(e_ladder("Ladder sizing changed, Ladder"));
        assert!(!e_ladder(""));
    }
}
