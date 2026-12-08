//! Le voci di laboratorio sui vetrini (.svs, .ndpi, .mrxs): copia anonima, tessere per l'AI, conta mitotica e
//! consulto. Il lavoro vero sta in `svs_lab`; qui i nomi dei file e i messaggi.

use std::path::Path;

use super::{err, reserve, stem, CedroResult, Options, Output};

/// Le voci che valgono solo per i vetrini.
pub const SOLO_VETRINI: &[&str] = &["svs", "ometiff", "ndpi", "tiles", "mitosi", "consult"];

/// `None` se `action` non è una voce dei vetrini (per «strip» solo se il file è un vetrino).
pub fn perform(path: &Path, action: &str, quality: u8, dir: &Path, opts: &Options) -> Option<CedroResult<Output>> {
    let vetrino = crate::svs::is_slide(path);
    if !SOLO_VETRINI.contains(&action) && !(action == "strip" && vetrino) {
        return None;
    }
    if !vetrino {
        return Some(Err(err("serve un vetrino digitale (.svs, .ndpi, .mrxs o .vsi)")));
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
            let f = crate::piramide::scrivi(&s, path, &out, stile, scelte, &report).map_err(err)?;
            let (w, h) = f.livelli[0];
            let mut message = format!("{nome} {w}×{h}, {} livelli, {}", f.livelli.len(), super::size_words(f.byte));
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
            let mut message = format!("NDPI Hamamatsu {w}×{h}, {} livelli, {}", f.livelli.len(), super::size_words(f.byte));
            if f.macro_ {
                message.push_str(" · con foto del vetrino");
            }
            Ok(Output { path: out, message })
        }
        "strip" => {
            // Il nome del file spesso è quello del paziente o del proprietario: la copia prende il codice del caso.
            let codice = crate::svs_lab::codice_caso(path);
            let ext = crate::svs_lab::estensione(path);
            let out = if ext == "mrxs" || ext == "vsi" {
                // MIRAX e VSI hanno anche la cartella dei dati: un nome libero per tutti e due.
                let base = super::templated_stem(&format!("{codice}-anonimo"));
                let mut n = 1;
                loop {
                    let nome = if n == 1 { base.clone() } else { format!("{base} ({n})") };
                    let f = dir.join(format!("{nome}.{ext}"));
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

}
