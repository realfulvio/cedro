//! Le voci di laboratorio sui vetrini (.svs, .ndpi, .mrxs): copia anonima, tessere per l'AI, conta mitotica e
//! consulto. Il lavoro vero sta in `svs_lab`; qui i nomi dei file e i messaggi.

use std::path::Path;

use super::{err, reserve, stem, CedroResult, Options, Output};

/// Le voci che valgono solo per i vetrini.
pub const SOLO_VETRINI: &[&str] = &["svs", "ometiff", "ndpi", "dicomwsi", "tiles", "mitosi", "consult", "qpmisure", "qpritagli", "qpgeojson"];

/// «1 livello», «3 livelli».
fn livelli(n: usize) -> String {
    if n == 1 {
        "1 livello".into()
    } else {
        format!("{n} livelli")
    }
}

/// Le voci che vogliono le annotazioni di QuPath abbinate al vetrino.
pub const CON_ANNOTAZIONI: &[&str] = &["qpmisure", "qpritagli", "qpgeojson"];

/// Le annotazioni di QuPath abbinate al vetrino, solo delle classi scelte.
pub fn annotazioni(path: &Path, opts: &Options) -> Option<Result<crate::qupath::Annotazioni, String>> {
    let g = crate::qupath::abbinate(path)?;
    Some(crate::qupath::leggi(&g).map(|a| match &opts.qp_classes {
        Some(c) => a.filtra(c),
        None => a,
    }))
}

/// `None` se `action` non è una voce dei vetrini (per «strip» solo se il file è un vetrino).
pub fn perform(path: &Path, action: &str, quality: u8, dir: &Path, opts: &Options) -> Option<CedroResult<Output>> {
    let vetrino = crate::svs::is_slide(path);
    if !SOLO_VETRINI.contains(&action) && !(action == "strip" && vetrino) {
        return None;
    }
    if !vetrino {
        return Some(Err(err("serve un vetrino digitale (.svs, .ndpi, .mrxs, .vsi o DICOM WSI)")));
    }
    let report = |p: f32| crate::progress::report(p);
    Some((|| match action {
        "svs" | "ometiff" => {
            // Il vetrino riscritto come vetrino: piramide a tessere JPEG, qualunque fosse lo scanner.
            let s = crate::svs::Slide::open(path).map_err(err)?;
            let (stile, ext, nome) = if action == "svs" { (crate::piramide::Stile::Svs, "svs", "SVS Aperio") } else { (crate::piramide::Stile::OmeTiff, "ome.tiff", "OME-TIFF") };
            let out = reserve(dir, &super::templated_stem(&stem(path)), ext)?;
            // Almeno 90: è un vetrino da diagnosi, già JPEG all'origine; a 82 ogni ricompressione si vedeva (scarto medio 2,8 contro 1,9).
            let scelte = crate::piramide::Scelte { qualita: quality.max(90), etichetta: opts.slide_label, macro_: opts.slide_macro };
            // Le annotazioni di QuPath come regioni OME dentro l'OME-TIFF.
            let regioni = match annotazioni(path, opts) {
                Some(Ok(a)) if stile == crate::piramide::Stile::OmeTiff && opts.qp_roi && !a.oggetti.is_empty() => Some((crate::qupath::ome_roi(&a), a.oggetti.len())),
                _ => None,
            };
            let f = crate::piramide::scrivi_con_roi(&s, path, &out, stile, scelte, regioni.as_ref().map(|r| &r.0), &report).map_err(err)?;
            let (w, h) = f.livelli[0];
            let mut message = format!("{nome} {w}×{h}, {}, {}", livelli(f.livelli.len()), super::size_words(f.byte));
            let con: Vec<&str> = [(f.etichetta, "etichetta"), (f.macro_, "foto del vetrino")].iter().filter(|c| c.0).map(|c| c.1).collect();
            if !con.is_empty() {
                message.push_str(&format!(" · con {}", con.join(" e ")));
            }
            if let Some((_, n)) = regioni {
                message.push_str(&if n == 1 { " · 1 regione di QuPath".to_string() } else { format!(" · {n} regioni di QuPath") });
            }
            Ok(Output { path: out, message })
        }
        a if CON_ANNOTAZIONI.contains(&a) => {
            let a = match annotazioni(path, opts) {
                Some(a) => a.map_err(err)?,
                None => return Err(err("nessuna annotazione di QuPath per questo vetrino: metti in coda il suo .geojson")),
            };
            if a.oggetti.is_empty() {
                return Err(err("le annotazioni di QuPath sono vuote (o nessuna delle classi scelte)"));
            }
            let s = crate::svs::Slide::open(path).map_err(err)?;
            let mpp = s.mpp.filter(|m| *m > 0.0).map(|m| m as f64);
            let nome_vetrino = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match action {
                "qpmisure" => {
                    let out = reserve(dir, &super::templated_stem(&format!("{}-annotazioni", stem(path))), "xlsx")?;
                    let b = crate::qupath::excel(&a, mpp, &nome_vetrino).map_err(err)?;
                    super::write_bytes(&out, &b)?;
                    let unita = if mpp.is_some() { "aree in mm²" } else { "misure in pixel: il vetrino non dice la risoluzione" };
                    Ok(Output { path: out, message: format!("Misure di {} · {unita}", crate::qupath::frase(&a)) })
                }
                "qpgeojson" => {
                    // Lo stesso nome del vetrino: QuPath lo abbina da solo.
                    let out = reserve(dir, &super::templated_stem(&stem(path)), "geojson")?;
                    super::write_bytes(&out, crate::qupath::geojson(&a, mpp, 1.0).as_bytes())?;
                    Ok(Output { path: out, message: format!("GeoJSON per QuPath: {}", crate::qupath::frase(&a)) })
                }
                _ => {
                    let regioni: Vec<(usize, &crate::qupath::Oggetto)> = a.regioni().collect();
                    if regioni.is_empty() {
                        return Err(err("nessuna regione con un'area da ritagliare (solo punti o linee)"));
                    }
                    let base = super::templated_stem(&format!("{}-ritagli", stem(path)));
                    let mut n = 1;
                    let cartella = loop {
                        let c = dir.join(if n == 1 { base.clone() } else { format!("{base} ({n})") });
                        if !c.exists() {
                            break c;
                        }
                        n += 1;
                    };
                    std::fs::create_dir_all(&cartella).map_err(|e| err(e.to_string()))?;
                    let mut primo = None;
                    let mut ridotti = 0;
                    for (k, (i, o)) in regioni.iter().enumerate() {
                        report(k as f32 / regioni.len() as f32);
                        let (img, rid) = crate::qupath::ritaglia(&s, path, o, opts.qp_outline).map_err(|e| err(format!("regione {}: {e}", i + 1)))?;
                        if rid > 1.01 {
                            ridotti += 1;
                        }
                        let nome = format!("{:03}-{}", i + 1, crate::qupath::nome_file(o.classe_o()));
                        let out = cartella.join(format!("{nome}.tif"));
                        super::write_bytes(&out, &crate::qupath::tiff(&img, mpp.map(|m| m * rid)).map_err(err)?)?;
                        primo.get_or_insert(out);
                    }
                    let mut message = if regioni.len() == 1 { "1 ritaglio di una regione di QuPath".to_string() } else { format!("{} ritagli delle regioni di QuPath", regioni.len()) };
                    if ridotti > 0 {
                        message.push_str(&format!(" · {ridotti} troppo grandi per la piena risoluzione, da un livello ridotto"));
                    }
                    Ok(Output { path: primo.unwrap_or(cartella), message })
                }
            }
        }
        "dicomwsi" => {
            // Il vetrino come DICOM WSI: una cartella nuova con un file per livello (più miniatura,
            // etichetta e foto se scelte), come lo vogliono i PACS di patologia, Slim e QuPath.
            let s = crate::svs::Slide::open(path).map_err(err)?;
            let base = super::templated_stem(&format!("{}-dicom", stem(path)));
            let mut n = 1;
            let cartella = loop {
                let nome = if n == 1 { base.clone() } else { format!("{base} ({n})") };
                let c = dir.join(&nome);
                if !c.exists() {
                    break c;
                }
                n += 1;
            };
            let nome = cartella.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let out = cartella.join(format!("{nome}.dcm"));
            let scelte = crate::piramide::Scelte { qualita: quality.max(90), etichetta: opts.slide_label, macro_: opts.slide_macro };
            let f = crate::dicom::wsi::scrivi(&s, path, &out, scelte, &report).map_err(|e| {
                let _ = std::fs::remove_dir(&cartella);
                err(e)
            })?;
            let (w, h) = f.livelli[0];
            let mut message = format!("DICOM WSI {w}×{h}, {} in {} file, {}", livelli(f.livelli.len()), f.file.len(), super::size_words(f.byte));
            let con: Vec<&str> = [(f.etichetta, "etichetta"), (f.macro_, "foto del vetrino")].iter().filter(|c| c.0).map(|c| c.1).collect();
            if !con.is_empty() {
                message.push_str(&format!(" · con {}", con.join(" e ")));
            }
            Ok(Output { path: out, message })
        }
        "ndpi" => {
            // Il vetrino riscritto come Hamamatsu NanoZoomer: un JPEG a intervalli per livello, anche oltre 65.535 pixel.
            let s = crate::svs::Slide::open(path).map_err(err)?;
            let out = reserve(dir, &super::templated_stem(&stem(path)), "ndpi")?;
            let scelte = crate::ndpi_scrivi::Scelte { qualita: quality.max(90), macro_: opts.slide_macro };
            let f = crate::ndpi_scrivi::scrivi(&s, path, &out, scelte, &report).map_err(err)?;
            let (w, h) = f.livelli[0];
            let mut message = format!("NDPI Hamamatsu {w}×{h}, {}, {}", livelli(f.livelli.len()), super::size_words(f.byte));
            if f.macro_ {
                message.push_str(" · con foto del vetrino");
            }
            Ok(Output { path: out, message })
        }
        "strip" => {
            // Il nome del file spesso è quello del paziente o del proprietario: la copia prende il codice del caso.
            let codice = crate::svs_lab::codice_caso(path);
            let ext = crate::svs_lab::estensione(path);
            let out = if ext == "mrxs" || ext == "vsi" || ext == "dcm" {
                // MIRAX e VSI hanno anche la cartella dei dati, il DICOM è una cartella di file: un nome libero per tutti e due.
                let base = super::templated_stem(&format!("{codice}-anonimo"));
                let mut n = 1;
                loop {
                    let nome = if n == 1 { base.clone() } else { format!("{base} ({n})") };
                    let f = if ext == "dcm" { dir.join(&nome).join(format!("{nome}.dcm")) } else { dir.join(format!("{nome}.{ext}")) };
                    let cartella = if ext == "vsi" { crate::vsi::cartella(&f) } else { dir.join(&nome) };
                    if !f.exists() && !cartella.exists() {
                        break f;
                    }
                    n += 1;
                }
            } else {
                reserve(dir, &format!("{codice}-anonimo"), ext)?
            };
            let tolti = crate::svs_lab::copia_anonima(path, &out).map_err(err)?;
            let message = if tolti.is_empty() { format!("Vetrino copiato come {codice}: non c'era niente da togliere") } else { format!("Vetrino anonimo {codice}: tolti {}", tolti.join(", ")) };
            Ok(Output { path: out, message })
        }
        "tiles" => {
            // Anche le tessere e la cartella hanno il codice del caso, non il nome del file.
            let base = super::templated_stem(&crate::svs_lab::codice_caso(path));
            let mut cartella = dir.join(format!("{base}-tessere"));
            let mut n = 2;
            while cartella.exists() {
                cartella = dir.join(format!("{base}-tessere ({n})"));
                n += 1;
            }
            let f = crate::svs_lab::tessere(path, &cartella, &base, &opts.tessere, &report).map_err(err)?;
            let um = f.um_per_px.map(|u| format!(" a {} µm per pixel", format!("{u:.2}").replace('.', ","))).unwrap_or_default();
            let mut message = format!("{} tessere da {} pixel{um}, con l'elenco in tessere.csv", f.scritte, opts.tessere.lato);
            if f.scartate > 0 {
                message.push_str(&format!(" ({} di vetro vuoto lasciate fuori)", f.scartate));
            }
            Ok(Output { path: cartella, message })
        }
        "mitosi" => {
            let out = reserve(dir, &format!("{}-conta-mitotica", stem(path)), "jpg")?;
            let dove = out.with_file_name(format!("{}-dove.jpg", out.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()));
            report(0.1);
            let c = crate::svs_lab::conta_mitotica(path, &out, &dove).map_err(err)?;
            report(1.0);
            let um = format!("{:.2}", c.um_per_px).replace('.', ",");
            Ok(Output {
                path: out,
                message: format!("Zona di 2,37 mm² in 10 campi numerati ({um} µm per pixel), suggerita dove ci sono più nuclei (non dove ci sono più mitosi: Cedro non le conta); la panoramica con la zona è accanto. Verifica la zona al microscopio e conta le mitosi nei 10 campi: è un aiuto, non una diagnosi."),
            })
        }
        "consult" => {
            let codice = crate::svs_lab::codice_caso(path);
            let out = reserve(dir, &format!("{codice}-consulto"), "zip")?;
            let (_, tolti) = crate::svs_lab::consulto(path, &out, &codice, &report).map_err(err)?;
            Ok(Output {
                path: out,
                message: format!("Consulto {codice}: vetrino anonimo (tolti {}), panoramica e scheda da compilare, con le impronte SHA-256", tolti.join(", ")),
            })
        }
        _ => Err(err("voce sconosciuta")),
    })())
}

#[cfg(test)]
mod prove {
    use super::super::{perform_with, Options};
    use std::path::Path;

    #[test]
    fn le_voci_dei_vetrini_dal_motore() {
        let d = std::env::temp_dir().join(format!("cedro-svslab-motore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("Rossi Fido.svs");
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs"), &src).unwrap();
        let out = perform_with(&src, "strip", 80, None, &Options::default()).unwrap();
        let nome = out.path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(nome.starts_with("caso-") && nome.ends_with("-anonimo.svs") && !nome.contains("Rossi") && out.message.starts_with("Vetrino anonimo caso-"), "{nome} {}", out.message);
        let o = Options { tessere: crate::svs_lab::Tessere { lato: 64, ingrandimento: 0, ..Default::default() }, ..Options::default() };
        let out = perform_with(&src, "tiles", 80, None, &o).unwrap();
        assert!(out.path.is_dir() && out.path.join("tessere.csv").exists(), "{}", out.message);
        // Né la cartella né le tessere hanno il nome del file.
        assert!(!out.path.to_string_lossy().contains("Rossi"), "{}", out.path.display());
        let csv = std::fs::read_to_string(out.path.join("tessere.csv")).unwrap();
        assert!(!csv.contains("Rossi") && csv.lines().nth(1).is_some_and(|l| l.starts_with("caso-")), "{csv}");
        let out = perform_with(&src, "consult", 80, None, &Options::default()).unwrap();
        let nome = out.path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(nome.starts_with("caso-") && nome.ends_with("-consulto.zip") && !nome.contains("Rossi"), "{nome}");
        let v = crate::pacchetto::verifica(&out.path, &|_| {}).unwrap();
        assert!(v.tutto_bene() && v.integri == 3, "{v:?}");
        // Il vetrino riscritto come vetrino: SVS e OME-TIFF, con il nome dell'originale.
        let out = perform_with(&src, "svs", 82, None, &Options::default()).unwrap();
        assert!(out.path.extension().is_some_and(|e| e == "svs") && out.message.starts_with("SVS Aperio") && out.message.contains("livell"), "{}", out.message);
        assert!(crate::svs::is_slide(&out.path));
        let out = perform_with(&src, "ometiff", 82, None, &Options::default()).unwrap();
        assert!(out.path.to_string_lossy().ends_with(".ome.tiff") && out.message.starts_with("OME-TIFF"), "{}", out.message);
        let out = perform_with(&src, "ndpi", 82, None, &Options::default()).unwrap();
        assert!(out.path.extension().is_some_and(|e| e == "ndpi") && out.message.starts_with("NDPI Hamamatsu"), "{}", out.message);
        assert!(crate::svs::Slide::open(&out.path).is_ok_and(|s| s.vendor == crate::svs::Vendor::Hamamatsu), "{}", out.path.display());
        // Un'immagine qualsiasi non è un vetrino.
        let png = d.join("foto.png");
        image::RgbImage::new(4, 4).save(&png).unwrap();
        assert!(perform_with(&png, "mitosi", 80, None, &Options::default()).err().is_some_and(|e| e.0.contains("vetrino")));
        assert!(perform_with(&png, "svs", 80, None, &Options::default()).err().is_some_and(|e| e.0.contains("vetrino")));
        assert!(perform_with(&png, "ndpi", 80, None, &Options::default()).err().is_some_and(|e| e.0.contains("vetrino")));
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn caso_nei_gruppi_mirax_e_tessere_con_collisioni() {
        let dir=std::env::temp_dir().join(format!("cedro-caso-gruppi-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        let src=crate::mrxs::prove::mirax_finto(&dir,2,2,64,64,0);
        let prima=crate::mrxs::open(&src).unwrap().read_level(&src,0).unwrap();
        let opts=crate::caso::opzioni(Some("V-2026-0457"),Options{
            tessere:crate::svs_lab::Tessere{lato:32,ingrandimento:0,solo_tessuto:false,..Default::default()},
            ..Default::default()
        });
        let outdir=dir.join("risultati");std::fs::create_dir_all(&outdir).unwrap();
        let first=perform_with(&src,"strip",82,Some(&outdir),&opts).unwrap().path;
        let second=perform_with(&src,"strip",82,Some(&outdir),&opts).unwrap().path;
        assert_ne!(first,second);
        for out in [&first,&second] {
            let name=out.file_name().unwrap().to_string_lossy();
            assert_eq!(name.matches("V-2026-0457").count(),1);
            assert!(out.with_extension("").join("Slidedat.ini").is_file());
            assert_eq!(crate::mrxs::open(out).unwrap().read_level(out,0).unwrap().as_raw(),prima.as_raw());
        }
        let first=perform_with(&src,"tiles",82,Some(&outdir),&opts).unwrap().path;
        let second=perform_with(&src,"tiles",82,Some(&outdir),&opts).unwrap().path;
        assert_ne!(first,second);
        for out in [&first,&second] {
            assert_eq!(out.file_name().unwrap().to_string_lossy().matches("V-2026-0457").count(),1);
            let csv=std::fs::read_to_string(out.join("tessere.csv")).unwrap();
            assert!(csv.lines().count()>1);
            for row in csv.lines().skip(1) {
                let name=row.split(';').next().unwrap();
                assert_eq!(name.matches("V-2026-0457").count(),1);
                let img=image::open(out.join(name)).unwrap();
                assert_eq!((img.width(),img.height()),(32,32));
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }


    #[test]
    fn le_annotazioni_di_qupath_e_il_dicom_dal_motore() {
        let d = std::env::temp_dir().join(format!("cedro-svslab-qupath-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let src = d.join("caso 7.svs");
        std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/svs/cmu1-pezzo.svs"), &src).unwrap();
        // Senza .geojson le voci delle annotazioni lo dicono.
        let Err(e) = perform_with(&src, "qpmisure", 80, None, &Options::default()) else { panic!("senza geojson non deve riuscire") };
        assert!(e.to_string().contains("geojson"), "{e}");
        let g = r#"{"type":"FeatureCollection","features":[
          {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[50,50],[350,50],[350,250],[50,250],[50,50]]]},"properties":{"objectType":"annotation","classification":{"name":"Tumor","color":[200,0,0]}}},
          {"type":"Feature","geometry":{"type":"Polygon","coordinates":[[[380,300],[460,300],[420,420],[380,300]]]},"properties":{"objectType":"annotation","classification":{"name":"Stroma","color":[0,150,0]}}},
          {"type":"Feature","geometry":{"type":"MultiPoint","coordinates":[[100,100],[150,150]]},"properties":{"objectType":"annotation","classification":{"name":"Mitosi"}}}]}"#;
        std::fs::write(d.join("caso 7.geojson"), g).unwrap();
        let out = perform_with(&src, "qpmisure", 80, None, &Options::default()).unwrap();
        assert!(out.path.extension().is_some_and(|e| e == "xlsx") && out.message.contains("3 oggetti in 3 classi"), "{}", out.message);
        let out = perform_with(&src, "qpgeojson", 80, None, &Options::default()).unwrap();
        assert_eq!(crate::qupath::leggi(&out.path).unwrap().oggetti.len(), 3);
        // Solo le classi accese.
        let solo = Options { qp_classes: Some(vec!["Tumor".into()]), qp_outline: true, ..Options::default() };
        let out = perform_with(&src, "qpritagli", 80, None, &solo).unwrap();
        assert!(out.message.starts_with("1 ritagli"), "{}", out.message);
        let r = image::open(&out.path).unwrap().to_rgb8();
        assert_eq!(r.dimensions(), (300, 200));
        let out = perform_with(&src, "qpritagli", 80, None, &Options { qp_outline: true, ..Options::default() }).unwrap();
        let triangolo = image::open(out.path.parent().unwrap().join("002-Stroma.tif")).unwrap().to_rgb8();
        // Fuori dal contorno del triangolo è bianco.
        assert_eq!(triangolo.get_pixel(2, 115).0, [255, 255, 255]);
        // Le regioni dentro l'OME-TIFF.
        let out = perform_with(&src, "ometiff", 85, None, &Options::default()).unwrap();
        assert!(out.message.contains("3 regioni di QuPath"), "{}", out.message);
        let mut dec = tiff::decoder::Decoder::new(std::fs::File::open(&out.path).unwrap()).unwrap();
        let xml = dec.get_tag_ascii_string(tiff::tags::Tag::ImageDescription).unwrap();
        assert!(xml.contains("</Pixels><ROIRef ID=\"ROI:0\"/><ROIRef ID=\"ROI:1\"/><ROIRef ID=\"ROI:2\"/></Image>") && xml.contains("<Polygon") && xml.ends_with("</ROI></OME>"), "{xml}");
        // Disegnate sul JPEG.
        let png = perform_with(&src, "png", 80, None, &Options { qp_draw: true, slide_level: 0, slide_label: false, slide_macro: false, ..Options::default() }).unwrap();
        let img = image::open(&png.path).unwrap().to_rgb8();
        assert_eq!(img.get_pixel(200, 50).0, [200, 0, 0]);
        // Il vetrino come DICOM WSI, in una cartella sua.
        let out = perform_with(&src, "dicomwsi", 85, None, &Options::default()).unwrap();
        assert!(out.path.extension().is_some_and(|e| e == "dcm") && out.message.starts_with("DICOM WSI"), "{}", out.message);
        assert!(crate::svs::is_slide(&out.path));
        let anon = perform_with(&out.path, "strip", 80, None, &Options::default()).unwrap();
        assert!(anon.path.extension().is_some_and(|e| e == "dcm") && crate::svs::is_slide(&anon.path), "{}", anon.message);
        let _ = std::fs::remove_dir_all(&d);
    }
}
