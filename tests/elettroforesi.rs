//! Le corse di elettroforesi Agilent (TapeStation, Bioanalyzer, Fragment Analyzer).
//!
//! La prima prova costruisce una corsa TapeStation finta (XML e CSV del segnale) e controlla dimensioni,
//! regioni, uscite e raggruppamento. La seconda legge i file d'esempio pubblici di bioanalyzeR (Foley,
//! licenza MIT), che non stanno nel repository: si prova con
//! `CEDRO_BIOANALYZER=/percorso/di/bioanalyzeR/inst/extdata cargo test --release --test elettroforesi`.

use std::path::{Path, PathBuf};

use cedro::elettroforesi::{self, uscite, Marker, Scelte};

fn cartella(n: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cedro-elettroforesi-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Un picco gaussiano alla distanza `d` (0-1).
fn gauss(x: f64, d: f64, alto: f64, largo: f64) -> f64 {
    alto * (-((x - d) / largo).powi(2) / 2.0).exp()
}

/// Il ladder D1000 finto: dimensione e distanza (le piccole vanno più lontano).
const LADDER: [(f64, f64); 6] = [(25.0, 0.85), (100.0, 0.66), (200.0, 0.55), (500.0, 0.42), (1000.0, 0.31), (1500.0, 0.25)];

fn picco_xml(size: f64, dist: f64, conc: f64, oss: &str) -> String {
    format!(
        "<Peak><Area>1.0</Area><CalibratedQuantity>{conc}</CalibratedQuantity><Comment></Comment><FromMW>{}</FromMW><FromPercent>{:.1}</FromPercent><Height>500</Height><Molarity>1</Molarity><Size>{size}</Size><Observations>{oss}</Observations><PercentOfTotal>-</PercentOfTotal><RunDistance>{:.1}</RunDistance><ToMW>{}</ToMW><ToPercent>{:.1}</ToPercent></Peak>",
        size * 0.9,
        (dist - 0.015) * 100.0,
        dist * 100.0,
        size * 1.1,
        (dist + 0.015) * 100.0
    )
}

fn corsa_finta(d: &Path) -> PathBuf {
    let mut ladder = String::new();
    for (k, &(s, x)) in LADDER.iter().enumerate() {
        let oss = if k == 0 { "Lower Marker" } else if k == LADDER.len() - 1 { "Upper Marker" } else { "" };
        ladder += &picco_xml(s, x, if k == 0 || k == LADDER.len() - 1 { 5.0 } else { 2.0 }, oss);
    }
    // Il campione: marker spostati di poco (la corsia corre un po' più lenta) e una libreria a 300 bp
    // più un dimero a 128 bp.
    let sh = 0.01;
    let campione = format!(
        "{}{}{}{}",
        picco_xml(25.0, 0.85 - sh, 5.0, "Lower Marker"),
        picco_xml(128.0, 0.62 - sh, 0.8, ""),
        picco_xml(300.0, 0.49 - sh, 10.0, ""),
        picco_xml(1500.0, 0.25 - sh, 5.0, "Upper Marker")
    );
    let xml = format!(
        "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<File><FileInformation><FileName>C:\\finta.D1000</FileName><Assay>D1000</Assay><RunEndDate>18-Sep-2020 6:29 AM</RunEndDate></FileInformation>\
<ScreenTapes><ScreenTape><ScreenTapeID>T1</ScreenTapeID><ElectrophoresisTemp>26.9</ElectrophoresisTemp><Environment><Experimenter>Prova</Experimenter><InstrumentSerialNumber>DE0001</InstrumentSerialNumber><Computer>PC</Computer><AnalysisVersion>5.1</AnalysisVersion></Environment></ScreenTape></ScreenTapes>\
<Assay><Units><ConcentrationUnit>ng/µl</ConcentrationUnit><MolarityUnit>nmol/l</MolarityUnit><MolecularWeightUnit>bp</MolecularWeightUnit></Units></Assay>\
<Samples><Sample><WellNumber>A1</WellNumber><Comment>Ladder</Comment><Observations>Ladder</Observations><ScreenTapeID>T1</ScreenTapeID><Peaks>{ladder}</Peaks></Sample>\
<Sample><WellNumber>B1</WellNumber><Comment>Lib-01</Comment><Concentration>10.8</Concentration><Observations></Observations><ScreenTapeID>T1</ScreenTapeID><Peaks>{campione}</Peaks>\
<Regions><Region><From>200</From><To>700</To><AverageSize>310</AverageSize><Concentration>9.9</Concentration><Molarity>50</Molarity><PercentOfTotal>90</PercentOfTotal><Comment></Comment></Region></Regions></Sample></Samples></File>"
    );
    let p = d.join("finta.xml");
    std::fs::write(&p, xml).unwrap();
    // Il CSV: 900 righe dall'alto del gel (distanza 1) in giù.
    let n = 900;
    let mut csv = String::from("A1: Ladder,B1: Lib-01\n");
    for i in 0..n {
        let x = (n - i) as f64 / n as f64;
        let mut l = 0.0;
        for &(_, dx) in &LADDER {
            l += gauss(x, dx, 400.0, 0.004);
        }
        let s = gauss(x, 0.85 - sh, 400.0, 0.004) + gauss(x, 0.25 - sh, 400.0, 0.004) + gauss(x, 0.49 - sh, 300.0, 0.012) + gauss(x, 0.62 - sh, 60.0, 0.004);
        csv += &format!("{l:.4},{s:.4}\n");
    }
    std::fs::write(d.join("finta_Electropherogram.csv"), csv).unwrap();
    p
}

#[test]
fn una_corsa_tapestation_finta() {
    let d = cartella("finta");
    let xml = corsa_finta(&d);
    let csv = d.join("finta_Electropherogram.csv");
    assert!(elettroforesi::e_elettroforesi(&xml));
    assert!(!elettroforesi::e_elettroforesi(&csv));
    // In coda il CSV lascia il posto al suo XML.
    assert_eq!(elettroforesi::raggruppa(vec![csv.clone(), xml.clone()]), vec![xml.clone()]);
    assert_eq!(elettroforesi::raggruppa(vec![csv.clone()]), vec![xml.clone()]);
    let c = elettroforesi::leggi(&xml).unwrap();
    assert_eq!(c.strumento, elettroforesi::Strumento::TapeStation);
    assert_eq!((c.kit.as_str(), c.u_dim.as_str(), c.u_conc.as_str(), c.u_mol.as_str()), ("D1000", "bp", "ng/µl", "nmol/l"));
    assert_eq!(c.campioni.len(), 2);
    assert!(c.campioni[0].ladder && !c.campioni[1].ladder);
    assert_eq!(c.file.len(), 2, "{:?}", c.note);
    let s = &c.campioni[1];
    assert_eq!(s.y.len(), 900);
    // Il picco a 300 bp della traccia cade a 300 bp anche se la corsia corre più lenta del ladder:
    // la distanza si normalizza sui marker.
    let (imax, _) = s.y.iter().enumerate().filter(|(i, _)| s.dim[*i] > 200.0 && s.dim[*i] < 700.0).max_by(|a, b| a.1.total_cmp(b.1)).unwrap();
    assert!((s.dim[imax] - 300.0).abs() < 12.0, "{}", s.dim[imax]);
    assert!(s.coeff.is_some());
    assert_eq!(s.picchi.iter().filter(|p| p.marker != Marker::No).count(), 2);
    // Il dimero degli adattatori a 128 bp (sopra il 5 %).
    let sc = Scelte::default();
    assert!(elettroforesi::avvisi(s, &c, &sc).iter().any(|a| a.contains("dimero")), "{:?}", elettroforesi::avvisi(s, &c, &sc));
    // La regione scelta a mano: la libreria intera, media vicino a 300.
    let r = elettroforesi::regione(s, &c, 200.0, 700.0);
    assert!(r.cedro && r.conc.unwrap() > 0.0 && (r.media.unwrap() - 300.0).abs() < 25.0, "{r:?}");
    assert!(r.percento.unwrap() > 60.0, "{r:?}");
    // Le uscite.
    let sc = Scelte { regione: Some((200.0, 700.0)), ..Scelte::default() };
    uscite::excel(&c, &sc, &d.join("finta.xlsx"), "abc").unwrap();
    assert!(std::fs::metadata(d.join("finta.xlsx")).unwrap().len() > 3000);
    let pdf = uscite::pdf(&c, &sc, "finta.xml").unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // Le pagine sono disegnate, ma le scritte ci sono anche come testo: si selezionano e si cercano.
    let doc = lopdf::Document::load_mem(&pdf).unwrap();
    let testo = doc.extract_text(&[1]).unwrap();
    assert!(testo.contains("Pozzetto") && testo.contains("finta.xml"), "{testo}");
    let png = uscite::png(&c, &Scelte { png_gel: true, ..sc.clone() }).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    let png = uscite::png(&c, &Scelte { png_campione: Some(1), ..sc.clone() }).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    let t = uscite::csv(&c, ';');
    assert_eq!(t.lines().count(), 1 + 1800);
    let a = uscite::asm(&c, &sc, "finta.xml", "finta.asm.json");
    cedro::strumenti::asm::controlla(&a).unwrap();
    assert_eq!(a["$asm.manifest"], uscite::MANIFEST);
    let doc = &a["electrophoresis aggregate document"]["electrophoresis document"][0]["measurement aggregate document"]["measurement document"];
    assert_eq!(doc.as_array().unwrap().len(), 2);
    assert_eq!(doc[0]["measurement time"], "2020-09-18T06:29:00");
    let _ = std::fs::remove_dir_all(&d);
}

/// Gli export compressi in gzip (come gli esempi di Agilent): si riconoscono, si raggruppano e si leggono.
#[test]
fn una_corsa_compressa_in_gzip() {
    use std::io::Write;
    let d = cartella("gzip");
    let xml = corsa_finta(&d);
    let csv = d.join("finta_Electropherogram.csv");
    let gz = |p: &Path| {
        let q = PathBuf::from(format!("{}.gz", p.display()));
        let mut e = flate2::write::GzEncoder::new(std::fs::File::create(&q).unwrap(), flate2::Compression::default());
        e.write_all(&std::fs::read(p).unwrap()).unwrap();
        e.finish().unwrap();
        std::fs::remove_file(p).unwrap();
        q
    };
    let (xml, csv) = (gz(&xml), gz(&csv));
    assert!(elettroforesi::e_elettroforesi(&xml));
    assert_eq!(elettroforesi::raggruppa(vec![csv.clone(), xml.clone()]), vec![xml.clone()]);
    let c = elettroforesi::leggi(&xml).unwrap();
    assert_eq!(c.campioni.len(), 2);
    assert_eq!(c.file.len(), 2, "{:?}", c.note);
    assert_eq!(c.campioni[1].y.len(), 900);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn senza_il_csv_restano_le_tabelle() {
    let d = cartella("senzacsv");
    let xml = corsa_finta(&d);
    std::fs::remove_file(d.join("finta_Electropherogram.csv")).unwrap();
    let c = elettroforesi::leggi(&xml).unwrap();
    assert!(!c.ha_traccia());
    assert!(c.note.iter().any(|n| n.contains("CSV")), "{:?}", c.note);
    assert_eq!(c.campioni[1].regioni.len(), 1);
    assert!(uscite::pdf(&c, &Scelte::default(), "finta.xml").unwrap().starts_with(b"%PDF"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn i_nativi_chiusi_spiegano_come_esportare() {
    let e = elettroforesi::leggi(Path::new("/x/corsa.xad")).unwrap_err();
    assert!(e.contains("XML"), "{e}");
    let e = elettroforesi::leggi(Path::new("/x/corsa.D1000")).unwrap_err();
    assert!(e.contains("Export"), "{e}");
}

fn bioanalyzer_r() -> Option<PathBuf> {
    std::env::var_os("CEDRO_BIOANALYZER").map(PathBuf::from).filter(|p| p.is_dir())
}

fn file_in(d: &Path, fine: &str) -> Vec<PathBuf> {
    let mut v = Vec::new();
    let mut pila = vec![d.to_path_buf()];
    while let Some(x) = pila.pop() {
        for e in std::fs::read_dir(&x).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                pila.push(p);
            } else if p.to_string_lossy().ends_with(fine) {
                v.push(p);
            }
        }
    }
    v.sort();
    v
}

/// Ogni corsa d'esempio di bioanalyzeR si legge, il ladder dà dimensioni monotone, i marker tornano alla
/// loro dimensione e le regioni ricalcolate da Cedro stanno vicine a quelle del software Agilent.
#[test]
fn i_file_di_bioanalyzer_r() {
    let Some(base) = bioanalyzer_r() else {
        eprintln!("CEDRO_BIOANALYZER non impostata: prova saltata");
        return;
    };
    let out = cartella("bioanalyzer-r");
    let mut corse = Vec::new();
    for p in file_in(&base.join("tapestation"), ".xml.gz").into_iter().chain(file_in(&base.join("bioanalyzer"), ".xml.gz")).chain(file_in(&base.join("fragmentanalyzer"), ".zip")).chain(file_in(&base.join("femtopulse"), ".zip")) {
        assert!(elettroforesi::e_elettroforesi(&p), "{}", p.display());
        corse.push(p);
    }
    assert!(corse.len() > 40, "{}", corse.len());
    let mut confronti = 0;
    let mut scarti: Vec<f64> = Vec::new();
    for p in &corse {
        let c = match elettroforesi::leggi(p) {
            Ok(c) => c,
            Err(e) => panic!("{}: {e}", p.display()),
        };
        let nome = p.file_name().unwrap().to_string_lossy().to_string();
        assert!(!c.campioni.is_empty(), "{nome}");
        assert!(c.ha_traccia(), "{nome}: {:?}", c.note);
        assert!(!c.ladder.is_empty(), "{nome}: {:?}", c.note);
        for s in &c.campioni {
            // Le dimensioni, dove ci sono, vanno in un verso solo.
            let d: Vec<f64> = s.dim.iter().copied().filter(|x| x.is_finite()).collect();
            assert!(d.len() > 10, "{nome} {}: {:?}", s.pozzetto, c.note);
            let cresce = d.last() > d.first();
            assert!(d.windows(2).all(|w| if cresce { w[1] >= w[0] - 1e-6 } else { w[1] <= w[0] + 1e-6 }), "{nome} {}", s.pozzetto);
            for g in s.regioni.iter().filter(|g| g.conc.is_some_and(|x| x > 0.0)) {
                let r = elettroforesi::regione(s, &c, g.da, g.a);
                if let (Some(a), Some(b)) = (r.conc, g.conc) {
                    if b > 0.0 && a > 0.0 {
                        confronti += 1;
                        scarti.push((a / b).ln().abs());
                    }
                }
            }
        }
        let sc = Scelte { asm: true, png: true, csv: true, ..Scelte::default() };
        let a = uscite::asm(&c, &sc, &nome, "x.asm.json");
        cedro::strumenti::asm::controlla(&a).unwrap_or_else(|e| panic!("{nome}: {e}"));
        let pdf = uscite::pdf(&c, &sc, &nome).unwrap();
        uscite::excel(&c, &sc, &out.join(format!("{nome}.xlsx")), "x").unwrap();
        std::fs::write(out.join(format!("{nome}.pdf")), pdf).unwrap();
        std::fs::write(out.join(format!("{nome}.png")), uscite::png(&c, &sc).unwrap()).unwrap();
        std::fs::write(out.join(format!("{nome}.asm.json")), serde_json::to_vec_pretty(&a).unwrap()).unwrap();
        eprintln!("{nome}: {} · {} campioni · indice {:?} · note {:?}", c.titolo(), c.campioni.len(), c.indice, c.note);
    }
    scarti.sort_by(|a, b| a.total_cmp(b));
    let mediana = scarti.get(scarti.len() / 2).copied().unwrap_or(0.0);
    eprintln!("regioni confrontate: {confronti}, scarto mediano {:.1} %", (mediana.exp() - 1.0) * 100.0);
    assert!(confronti > 50 && mediana < 0.25_f64.ln_1p(), "{confronti} {mediana}");
    eprintln!("uscite in {}", out.display());
}
