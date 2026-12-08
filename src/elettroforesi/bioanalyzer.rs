//! Agilent 2100 Bioanalyzer: l'export XML di 2100 Expert. Ogni campione ha il segnale in base64
//! (float a 32 bit), i picchi, le regioni di smear, il RIN e la concentrazione totale; il tempo si
//! allinea sui marker e la dimensione viene dal ladder del chip.

use std::path::Path;

use base64::Engine as _;

use super::{calibra, coefficiente, figlio, numero, testo_di, tr, unita_conc, unita_mol, Acido, Asse, Campione, Corsa, Curva, Marker, Picco, Regione, Strumento};

/// L'XML è di Bioanalyzer: `Chips/Chip` con i segnali.
pub fn e_bioanalyzer(t: &str) -> bool {
    let inizio = super::inizio(t, 16384);
    inizio.contains("<Chips>") && (inizio.contains("<Chip>") || inizio.contains("<Chip ")) && (inizio.contains("<AssayHeader>") || t.contains("<DASignals>"))
}

fn elementi<'a, 'i>(n: roxmltree::Node<'a, 'i>, tag: &'a str) -> impl Iterator<Item = roxmltree::Node<'a, 'i>> + 'a {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == tag)
}

fn nodo<'a, 'i>(n: roxmltree::Node<'a, 'i>, percorso: &str) -> Option<roxmltree::Node<'a, 'i>> {
    let mut cur = n;
    for t in percorso.split('/') {
        cur = figlio(cur, t)?;
    }
    Some(cur)
}

/// Il segnale: tempi (allineati se il file li dà) e fluorescenza.
fn segnale(s: roxmltree::Node) -> Option<(Vec<f64>, Vec<f64>, Vec<f32>)> {
    let canali = nodo(s, "DASignals/DetectorChannels")?;
    let ch = canali.children().find(|c| c.is_element())?;
    let sd = figlio(ch, "SignalData")?;
    let n = numero(&testo_di(sd, "NumberOfSamples"))? as usize;
    let x0 = numero(&testo_di(sd, "XStart")).unwrap_or(0.0);
    let dx = numero(&testo_di(sd, "XStep")).unwrap_or(0.05);
    let raw = testo_di(sd, "ProcessedSignal");
    let b = base64::engine::general_purpose::STANDARD.decode(raw.split_whitespace().collect::<String>()).ok()?;
    let y: Vec<f32> = b.chunks_exact(4).take(n).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    let tempi: Vec<f64> = (0..y.len()).map(|i| x0 + dx * i as f64).collect();
    let (a0, da) = (numero(&testo_di(sd, "XStartAligned")), numero(&testo_di(sd, "XStepAligned")));
    let allineati = match (a0, da) {
        (Some(a0), Some(da)) if da > 0.0 => (0..y.len()).map(|i| a0 + da * i as f64).collect(),
        _ => Vec::new(),
    };
    Some((tempi, allineati, y))
}

pub fn leggi(p: &Path, t: &str) -> Result<Corsa, String> {
    let doc = roxmltree::Document::parse(t).map_err(|e| format!("XML: {e}"))?;
    let root = doc.root_element();
    let chip = nodo(root, "Chips/Chip").ok_or_else(|| tr("Nell'XML manca il chip."))?;
    let classe = testo_di(chip, "AssayHeader/Class");
    if classe.eq_ignore_ascii_case("protein") {
        return Err(tr("Le corse di proteine del Bioanalyzer non si leggono: Cedro legge DNA e RNA."));
    }
    let kit = testo_di(chip, "AssayHeader/Title");
    let info_mol = nodo(chip, "AssayBody/DAAssaySetpoints/DAMAssayInfoMolecular");
    let u_dim = info_mol.map(|n| testo_di(n, "SizeUnit")).filter(|s| !s.is_empty()).unwrap_or_else(|| if classe == "RNA" { "nt".into() } else { "bp".into() });
    let u_conc = unita_conc(&info_mol.map(|n| testo_di(n, "ConcentrationUnit")).unwrap_or_default());
    let acido = if classe.eq_ignore_ascii_case("RNA") { Acido::Rna } else { Acido::Dna };
    let allinea_sup = testo_di(chip, "AssayBody/DASampleSetpoints/DAMAlignment/Channel/AlignUpperMarker").eq_ignore_ascii_case("true");
    // Le regioni di smear del metodo (uguali per tutti i campioni).
    let mut regioni_metodo: Vec<(String, f64, f64)> = Vec::new();
    if let Some(rs) = nodo(chip, "AssayBody/DASampleSetpoints/DAMSmearAnalysis/Channel/RegionsMolecularSetpoints") {
        for r in rs.children().filter(|c| c.is_element()) {
            if let (Some(a), Some(b)) = (numero(&testo_di(r, "StartBasePair")), numero(&testo_di(r, "EndBasePair"))) {
                regioni_metodo.push((testo_di(r, "Number"), a, b));
            }
        }
    }
    let mut corsa = Corsa {
        strumento: Strumento::Bioanalyzer,
        kit: kit.clone(),
        acido,
        u_dim: u_dim.clone(),
        u_mol: unita_mol(&u_conc),
        u_conc,
        campioni: Vec::new(),
        info: Vec::new(),
        file: vec![p.to_path_buf()],
        data: testo_di(chip, "ChipInformation/CreationDate").replace('T', " "),
        software: testo_di(chip, "ChipInformation/CreationSoftware"),
        asse: Asse::Tempo,
        indice: None,
        ladder: Vec::new(),
        note: Vec::new(),
    };
    let samples = nodo(chip, "Files/File/Samples").ok_or_else(|| tr("Nell'XML mancano i campioni."))?;
    // I tempi veri dei campioni, per allineare chi non ha i tempi allineati nel file.
    let mut grezzi: Vec<(Vec<f64>, Vec<(Marker, f64, f64)>)> = Vec::new();
    for s in elementi(samples, "Sample") {
        if !testo_di(s, "HasData").eq_ignore_ascii_case("true") {
            continue;
        }
        let pozzetto = testo_di(s, "WellNumber");
        let nome = testo_di(s, "Name");
        let ladder = testo_di(s, "Category").eq_ignore_ascii_case("Ladder");
        let mut c = Campione { nome: if nome.is_empty() { pozzetto.clone() } else { nome }, pozzetto, ladder, osservazioni: testo_di(s, "ResultFlagCommonLabel"), ..Default::default() };
        let com = testo_di(s, "Comment");
        if !com.is_empty() {
            c.osservazioni = if c.osservazioni.is_empty() { com } else { format!("{} · {com}", c.osservazioni) };
        }
        let res = figlio(s, "DAResultStructures");
        // I marker con il tempo grezzo e quello allineato: servono se il segnale non ha i tempi allineati.
        let mut marcatori: Vec<(Marker, f64, f64)> = Vec::new();
        if let Some(res) = res {
            c.conc = numero(&testo_di(res, "DARConcentration/Channel/TotalConcentration"));
            if let Some(v) = numero(&testo_di(res, "DARRIN/Channel/RIN")) {
                c.qualita.push(("RIN".into(), v));
            }
            if acido == Acido::Rna {
                if let Some(v) = numero(&testo_di(res, "DARFragment/Channel/rRNARatio")).filter(|v| *v > 0.0) {
                    c.qualita.push(("28S/18S".into(), v));
                }
            }
            if let Some(pm) = nodo(res, "DARIntegrator/Channel/PeaksMolecular") {
                for q in elementi(pm, "PeakMolecular") {
                    let o = testo_di(q, "Observations");
                    let mk = match o.as_str() {
                        x if x.contains("Lower Marker") => Marker::Inferiore,
                        x if x.contains("Upper Marker") => Marker::Superiore,
                        _ => Marker::No,
                    };
                    let al = numero(&testo_di(q, "AlignedMigrationTime"));
                    if let (Marker::Inferiore | Marker::Superiore, Some(t), Some(a)) = (mk, numero(&testo_di(q, "MigrationTime")), al) {
                        marcatori.push((mk, t, a));
                    }
                    c.picchi.push(Picco {
                        dimensione: numero(&testo_di(q, "FragmentSize")).filter(|d| *d > 0.0),
                        conc: numero(&testo_di(q, "Concentration")),
                        molarita: numero(&testo_di(q, "Molarity")),
                        percento: numero(&testo_di(q, "PercentTotal")),
                        area: numero(&testo_di(q, "Area")),
                        altezza: numero(&testo_di(q, "Height")),
                        x: al.or_else(|| numero(&testo_di(q, "MigrationTime"))),
                        x_da: numero(&testo_di(q, "AlignedStartTime")).or_else(|| numero(&testo_di(q, "StartTime"))),
                        x_a: numero(&testo_di(q, "AlignedEndTime")).or_else(|| numero(&testo_di(q, "EndTime"))),
                        marker: mk,
                        nota: o,
                        ..Default::default()
                    });
                }
            }
            if let Some(rr) = nodo(res, "DARSmearAnalysis/Channel/RegionsMolecularResults") {
                for r in rr.children().filter(|c| c.is_element()) {
                    let num = testo_di(r, "Number");
                    let metodo = regioni_metodo.iter().find(|m| m.0 == num);
                    let (Some(da), Some(a)) = (metodo.map(|m| m.1).or_else(|| numero(&testo_di(r, "StartBasePair"))), metodo.map(|m| m.2).or_else(|| numero(&testo_di(r, "EndBasePair")))) else { continue };
                    c.regioni.push(Regione {
                        da,
                        a,
                        media: numero(&testo_di(r, "AverageSize")),
                        conc: numero(&testo_di(r, "RegionConcentration")),
                        molarita: numero(&testo_di(r, "RegionMolarity")),
                        percento: numero(&testo_di(r, "PercentTotal")),
                        nota: testo_di(r, "RegionName"),
                        cedro: false,
                    });
                }
            }
        }
        let mut tempi = Vec::new();
        if let Some((t, al, y)) = segnale(s) {
            c.y = y;
            if al.len() == c.y.len() {
                c.x = al;
            }
            tempi = t;
        }
        grezzi.push((tempi, marcatori));
        corsa.campioni.push(c);
    }
    if corsa.campioni.is_empty() {
        return Err(tr("Nell'XML non ci sono campioni con dati."));
    }
    // Chi non ha i tempi allineati: si allinea sui marker come 2100 Expert.
    for (c, (t, m)) in corsa.campioni.iter_mut().zip(grezzi.iter()) {
        if c.x.len() == c.y.len() || t.len() != c.y.len() {
            continue;
        }
        c.x = match allinea(m, allinea_sup) {
            Some((k, o)) => t.iter().map(|&x| x * k + o).collect(),
            None => {
                corsa.note.push(format!("{} {}", tr("Campione senza marker per allineare il tempo, lasciato nel tempo dello strumento:"), c.pozzetto));
                t.clone()
            }
        };
    }
    if corsa.campioni.iter().any(|c| c.qualita.iter().any(|(k, _)| k == "RIN")) {
        corsa.indice = Some("RIN".into());
    }
    // Il ladder.
    let lad = corsa.campioni.iter().find(|c| c.ladder);
    let punti: Vec<(f64, f64)> = lad.map(|l| l.picchi.iter().filter_map(|p| Some((p.x?, p.dimensione?))).collect()).unwrap_or_default();
    match Curva::nuova(&punti) {
        Some(curva) => {
            corsa.ladder = punti.iter().map(|&(x, d)| (d, x)).collect();
            for c in corsa.campioni.iter_mut() {
                calibra(c, &curva, Some);
                coefficiente(c, true);
                for p in c.picchi.iter_mut() {
                    p.da = p.x_da.and_then(|x| curva.dimensione(x));
                    p.a = p.x_a.and_then(|x| curva.dimensione(x));
                }
            }
        }
        None => corsa.note.push(tr("Nel chip non c'è un ladder leggibile: la traccia resta nel tempo, senza dimensioni.")),
    }
    // La scheda «Strumento».
    let mut info: Vec<(String, String)> = vec![(tr("Strumento"), "Agilent 2100 Bioanalyzer".into()), (tr("Kit"), kit), (tr("Tipo"), testo_di(chip, "AssayHeader/SubClass"))];
    info.push((tr("File"), format!("{} {}", super::nome(p), tr("(export XML di 2100 Expert; il .xad nativo non si legge: in Expert «File › Export › XML»)"))));
    if !corsa.software.is_empty() {
        info.push((tr("Software"), format!("2100 Expert {}", corsa.software)));
    }
    for (k, tag) in [("Modello", "Instrument/InstrumentType"), ("Numero di serie", "Instrument/SerialNumber"), ("Firmware", "Instrument/FirmwareVersion"), ("Operatore", "ChipInformation/UserName"), ("Computer", "ChipInformation/ComputerName"), ("Lotto del chip", "ChipInformation/ChipLot"), ("Lotto del kit", "ChipInformation/ReagentKitLot"), ("Note del chip", "ChipInformation/Comment")] {
        info.push((tr(k), testo_di(chip, tag)));
    }
    let n = corsa.campioni.iter().filter(|c| !c.ladder).count();
    info.push((tr("Campioni"), if n < corsa.campioni.len() { format!("{n} + ladder") } else { n.to_string() }));
    if let Some(q) = &corsa.indice {
        info.push((tr("Indice di qualità"), format!("{q}, {}", tr("come calcolato da 2100 Expert"))));
    }
    for (_, a, b) in &regioni_metodo {
        info.push((tr("Regione"), format!("{}–{} {} ({})", super::uscite::intero(*a), super::uscite::intero(*b), u_dim, tr("dal file"))));
    }
    info.push((tr("Data corsa"), corsa.data.clone()));
    info.retain(|(_, v)| !v.trim().is_empty());
    corsa.info = info;
    Ok(corsa)
}

/// Scala e spostamento del tempo dai marker (come bioanalyzeR): con due marker la retta che li porta
/// ai loro tempi allineati, con il solo marker inferiore la scala.
fn allinea(m: &[(Marker, f64, f64)], sup: bool) -> Option<(f64, f64)> {
    let lo = m.iter().find(|x| x.0 == Marker::Inferiore)?;
    if sup {
        let up = m.iter().find(|x| x.0 == Marker::Superiore)?;
        let dt = up.1 - lo.1;
        if dt.abs() < 1e-9 {
            return None;
        }
        let k = (up.2 - lo.2) / dt;
        return Some((k, lo.2 - k * lo.1));
    }
    (lo.1 > 0.0).then(|| (lo.2 / lo.1, 0.0))
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn allineamento_sui_marker() {
        let m = [(Marker::Inferiore, 40.0, 42.0), (Marker::Superiore, 100.0, 110.0)];
        let (k, o) = allinea(&m, true).unwrap();
        assert!((40.0 * k + o - 42.0).abs() < 1e-9 && (100.0 * k + o - 110.0).abs() < 1e-9);
        let (k, o) = allinea(&m[..1], false).unwrap();
        assert!((k - 1.05).abs() < 1e-9 && o == 0.0);
        assert!(allinea(&m[1..], true).is_none());
    }
}
