//! Le azioni di Cedro 4 Labs «citometria» e «sequenze»: leggono un FCS o una corsa Sanger (AB1, SCF)
//! e scrivono le uscite scelte nel pannello. I nomi dei file nuovi seguono le regole di sempre.

use super::strumenti_out::{metti_esito, Esito};
use super::*;
use crate::strumenti::scelte::Nota;

fn impronta(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn nome_file(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Il titolo resta in italiano (lo traduce la finestra), il testo è già tradotto e non si ritraduce.
fn nota(titolo: &str, testo: String) -> Nota {
    Nota { titolo: titolo.to_string(), testo: crate::i18n::lit(&testo), attenzione: true }
}

/// Un FCS: l'Excel (statistiche, gate, eventi, strumento), il CSV degli eventi, il dot plot in PNG e la copia anonima.
pub(super) fn citometria(path: &Path, dir: &Path, opts: &Options) -> CedroResult<Output> {
    let s0 = &opts.citometria;
    if !(s0.excel || s0.csv || s0.grafico || s0.anonimo) {
        return Err(err("scegli almeno un'uscita"));
    }
    let b = crate::input_file::read(path).map_err(|e| err(e.to_string()))?;
    crate::progress::report(0.05);
    let mut f = crate::citometria::fcs::leggi_byte(&b).map_err(err)?;
    if s0.compensa {
        f.compensa().map_err(err)?;
    }
    let s = s0.per_file(&f);
    let base = stem(path);
    let x_out = if s.excel { Some(reserve(dir, &base, "xlsx")?) } else { None };
    let c_out = if s.csv { Some(reserve(dir, &format!("{base}_eventi"), "csv")?) } else { None };
    let g_out = if s.grafico { Some(reserve(dir, &format!("{base}_grafico"), "png")?) } else { None };
    let a_out = if s.anonimo { Some(reserve(dir, &format!("{base}_anonimo"), "fcs")?) } else { None };
    crate::progress::report(0.2);
    let sha = impronta(&b);
    let nome = nome_file(path);
    let mut scritti: Vec<PathBuf> = Vec::new();
    let mut parti: Vec<&str> = Vec::new();
    let mut note: Vec<Nota> = Vec::new();
    if let Some(p) = &x_out {
        let n = crate::citometria::uscite::excel(&f, &s, p, &nome, &sha).map_err(err)?;
        note.extend(n.into_iter().map(|t| nota("Da controllare", t)));
        scritti.push(p.clone());
        parti.push("Excel");
    }
    crate::progress::report(0.55);
    if let Some(p) = &c_out {
        crate::citometria::uscite::csv(&f, &s, p).map_err(err)?;
        scritti.push(p.clone());
        parti.push("CSV");
    }
    crate::progress::report(0.75);
    if let Some(p) = &g_out {
        let titolo = format!("{nome} · {} / {}", f.parametri[s.px].etichetta(), f.parametri[s.py].etichetta());
        let png = crate::citometria::grafico::png_da_svg(&crate::citometria::uscite::svg(&f, &s, &titolo)).map_err(err)?;
        write_bytes(p, &png)?;
        scritti.push(p.clone());
        parti.push("grafico");
    }
    if let Some(p) = &a_out {
        let (copia, tolte) = crate::citometria::fcs::copia_anonima(&b).map_err(err)?;
        write_bytes(p, &copia)?;
        scritti.push(p.clone());
        parti.push("copia anonima");
        if !tolte.is_empty() {
            note.push(Nota { titolo: "Copia anonima".into(), testo: crate::i18n::lit(&format!("{} {}", crate::i18n::tr_string("Tolte dalla copia:"), tolte.join(", "))), attenzione: false });
        }
    }
    let Some(primo) = scritti.first().cloned() else { return Err(err("niente da scrivere")) };
    let cit = f.citometro();
    let strumento = [f.versione.clone(), cit].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    metti_esito(Esito { strumento, origine: (nome, sha), altri: scritti[1..].to_vec(), note });
    let message = format!("{} {} · {} {} → {}", f.eventi, if f.eventi == 1 { "evento" } else { "eventi" }, f.np(), "parametri", parti.join(" + "));
    Ok(Output { path: primo, message })
}

/// Una corsa Sanger: FASTA, FASTQ, il cromatogramma in PDF, il riassunto in testo e la qualità in Excel.
pub(super) fn sequenze(path: &Path, dir: &Path, opts: &Options) -> CedroResult<Output> {
    let sc = &opts.sequenze;
    if !(sc.fasta || sc.fastq || sc.pdf || sc.testo || sc.excel || sc.png) {
        return Err(err("scegli almeno un'uscita"));
    }
    let b = crate::input_file::read(path).map_err(|e| err(e.to_string()))?;
    let s = crate::sequenze::leggi_byte(&b).map_err(err)?;
    if s.is_empty() {
        return Err(err("il file non ha basi lette"));
    }
    if sc.taglia && (sc.fasta || sc.fastq) {
        let (a, b) = s.taglio(crate::sequenze::SOGLIA_Q20);
        if b <= a {
            return Err(err("la corsa è tutta sotto Q20: togli «Taglia le estremità» per avere la sequenza intera"));
        }
    }
    let base = stem(path);
    let fa = if sc.fasta { Some(reserve(dir, &base, "fasta")?) } else { None };
    let fq = if sc.fastq { Some(reserve(dir, &base, "fastq")?) } else { None };
    let pd = if sc.pdf { Some(reserve(dir, &format!("{base}_cromatogramma"), "pdf")?) } else { None };
    let tx = if sc.testo { Some(reserve(dir, &format!("{base}_sequenza"), "txt")?) } else { None };
    let xl = if sc.excel { Some(reserve(dir, &base, "xlsx")?) } else { None };
    let pn = if sc.png { Some(reserve(dir, &format!("{base}_cromatogramma"), "png")?) } else { None };
    let sha = impronta(&b);
    let nome = nome_file(path);
    let mut scritti: Vec<PathBuf> = Vec::new();
    let mut parti: Vec<&str> = Vec::new();
    let mut note: Vec<Nota> = Vec::new();
    if let Some(p) = &fa {
        write_bytes(p, crate::sequenze::uscite::fasta(&s, sc, &nome).as_bytes())?;
        scritti.push(p.clone());
        parti.push("FASTA");
    }
    if let Some(p) = &fq {
        match crate::sequenze::uscite::fastq(&s, sc, &nome) {
            Ok(t) => {
                write_bytes(p, t.as_bytes())?;
                scritti.push(p.clone());
                parti.push("FASTQ");
            }
            Err(e) => {
                let _ = fs::remove_file(p);
                note.push(nota("FASTQ non scritto", e));
            }
        }
    }
    crate::progress::report(0.3);
    if let Some(p) = &pd {
        write_bytes(p, &crate::sequenze::uscite::pdf(&s, sc, &nome).map_err(err)?)?;
        scritti.push(p.clone());
        parti.push("PDF");
    }
    crate::progress::report(0.8);
    if let Some(p) = &tx {
        write_bytes(p, crate::sequenze::uscite::testo(&s, sc, &nome).as_bytes())?;
        scritti.push(p.clone());
        parti.push("testo");
    }
    if let Some(p) = &xl {
        crate::sequenze::uscite::excel(&s, sc, p, &nome, &sha).map_err(err)?;
        scritti.push(p.clone());
        parti.push("Excel");
    }
    if let Some(p) = &pn {
        write_bytes(p, &crate::sequenze::uscite::png(&s, sc, &nome).map_err(err)?)?;
        scritti.push(p.clone());
        parti.push("PNG");
    }
    let Some(primo) = scritti.first().cloned() else { return Err(err(note.first().map(|n| n.testo.clone()).unwrap_or_else(|| "niente da scrivere".into()))) };
    let (p, _) = crate::sequenze::prepara(&s, sc);
    let strumento = [s.formato.clone(), s.strumento.clone()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    metti_esito(Esito { strumento, origine: (nome, sha), altri: scritti[1..].to_vec(), note });
    let message = format!("{} basi → {}", p.len(), parti.join(" + "));
    Ok(Output { path: primo, message })
}

/// La «Foto per il quaderno» dal telefono: girata, ritagliata, con caso e data, senza dati nascosti.
pub(super) fn quaderno(path: &Path, dir: &Path, opts: &Options) -> CedroResult<Output> {
    let s = &opts.quaderno;
    let b = crate::input_file::read(path).map_err(|e| err(e.to_string()))?;
    crate::progress::report(0.1);
    let sha = impronta(&b);
    drop(b);
    let (jpeg, frase) = crate::quaderno::prepara(path, s).map_err(err)?;
    crate::progress::report(0.8);
    let tipo: String = s.tipo.chars().filter(|c| c.is_alphanumeric()).take(20).collect();
    let base = if tipo.is_empty() { stem(path) } else { format!("{}_{tipo}", stem(path)) };
    let out = reserve(dir, &base, "jpg")?;
    write_bytes(&out, &jpeg)?;
    let nome = nome_file(path);
    let mut note = Vec::new();
    if !s.scritta.trim().is_empty() {
        note.push(Nota { titolo: "Sulla foto".into(), testo: crate::i18n::lit(s.scritta.trim()), attenzione: false });
    }
    note.push(Nota { titolo: "Impronta della foto salvata".into(), testo: crate::i18n::lit(&impronta(&jpeg)), attenzione: false });
    metti_esito(Esito { strumento: crate::i18n::tr_string("Foto per il quaderno"), origine: (nome, sha), altri: vec![], note });
    Ok(Output { path: out, message: format!("{} · {frase}", crate::i18n::tr("Foto per il quaderno")) })
}

/// «Salva da questo vetrino» dal telefono: la vista, un'area in TIFF o la figura con la barra di scala.
/// Le regioni di QuPath, se si vogliono, sono quelle accanto al vetrino (le classi spente stanno in `qp_classes`).
pub(super) fn vetrino_vista(path: &Path, dir: &Path, opts: &Options) -> CedroResult<Output> {
    if !crate::svs::is_slide(path) {
        return Err(err("serve un vetrino digitale (.svs, .ndpi, .mrxs, .vsi o DICOM WSI)"));
    }
    let s = &opts.vetrino_vista;
    crate::progress::report(0.05);
    let regioni = if s.regioni {
        match super::svslab_out::annotazioni(path, opts) {
            Some(r) => Some(r.map_err(err)?),
            None => None,
        }
    } else {
        None
    };
    let u = crate::vetrino_vista::prepara(path, s, regioni.as_ref()).map_err(err)?;
    crate::progress::report(0.9);
    let out = reserve(dir, &format!("{}_{}", stem(path), u.nome), u.ext)?;
    write_bytes(&out, &u.bytes)?;
    let nome = nome_file(path);
    let salvato = impronta(&u.bytes);
    let note = vec![Nota { titolo: "Impronta del file salvato".into(), testo: crate::i18n::lit(&salvato), attenzione: false }];
    metti_esito(Esito { strumento: crate::i18n::tr_string("Salva da questo vetrino"), origine: (nome, salvato), altri: vec![], note });
    Ok(Output { path: out, message: format!("{} · {}", crate::i18n::tr(match u.nome { "area" => "Area del vetrino", "figura" => "Figura del vetrino", _ => "Vista del vetrino" }), u.frase) })
}

/// «Detta il referto» dal telefono: dalla bozza del dettato il Word o il testo, dall'audio registrato il FLAC.
/// Prima della conferma il nome finisce in «_bozza».
pub(super) fn dettato(path: &Path, dir: &Path, opts: &Options) -> CedroResult<Output> {
    let u = &opts.dettato;
    let mut base = crate::dettato::nome_base(u.caso.as_deref());
    if u.bozza {
        base.push_str("_bozza");
    }
    crate::progress::report(0.1);
    let (out, cosa) = if u.formato == 2 {
        let out = reserve(dir, &base, "flac")?;
        crate::audio::to_flac(path, &out, opts).map_err(err)?;
        (out, "audio FLAC")
    } else {
        let b = crate::dettato::uscita_bytes(path, u).map_err(err)?;
        let (ext, cosa) = if u.formato == 1 { ("txt", "testo") } else { ("docx", "Word") };
        let out = reserve(dir, &base, ext)?;
        write_bytes(&out, &b)?;
        (out, cosa)
    };
    crate::progress::report(0.9);
    let salvato = std::fs::read(&out).map(|b| impronta(&b)).unwrap_or_default();
    let mut note = Vec::new();
    if u.bozza {
        note.push(Nota { titolo: "Bozza".into(), testo: crate::i18n::tr_string("Il referto non è ancora confermato: rileggilo prima di mandarlo."), attenzione: true });
    }
    note.push(Nota { titolo: "Impronta del file salvato".into(), testo: crate::i18n::lit(&salvato), attenzione: false });
    metti_esito(Esito { strumento: crate::i18n::tr_string("Detta il referto"), origine: (nome_file(&out), salvato), altri: vec![], note });
    Ok(Output { path: out, message: format!("{} · {}", crate::i18n::tr("Referto dettato"), crate::i18n::tr(cosa)) })
}

/// Una corsa di elettroforesi Agilent (TapeStation, Bioanalyzer, Fragment Analyzer): l'Excel, il rapporto
/// in PDF, il grafico in PNG, il CSV lungo della traccia e l'Allotrope. I file letti insieme (l'XML e il
/// CSV del segnale, i CSV di ProSize) entrano tutti nel lavoro.
pub(super) fn elettroforesi(path: &Path, dir: &Path, opts: &Options) -> CedroResult<Output> {
    use crate::elettroforesi::{self as el, uscite};
    let sc = &opts.elettroforesi;
    if !sc.esce_qualcosa() {
        return Err(err("scegli almeno un'uscita"));
    }
    let corsa = el::leggi(path).map_err(err)?;
    crate::progress::report(0.15);
    let b = crate::input_file::read(path).map_err(|e| err(e.to_string()))?;
    let sha = impronta(&b);
    let nome = nome_file(path);
    // «2026-12-05_lib-NGS_Electropherogram.csv» si chiama come la corsa, non come il CSV.
    let base = {
        // «corsa.xml.gz» si chiama «corsa», come «corsa.xml».
        let s = stem(path);
        let s = if crate::engine::extension(path).eq_ignore_ascii_case("gz") {
            let basso = s.to_ascii_lowercase();
            [".xml", ".csv", ".zip"].iter().find(|e| basso.ends_with(*e)).map(|e| s[..s.len() - e.len()].to_string()).unwrap_or(s)
        } else {
            s
        };
        let s = s.strip_suffix(".csv").unwrap_or(&s).to_string();
        ["_Electropherogram", " Electropherogram", "_electropherogram"].iter().find_map(|suf| s.strip_suffix(suf)).map(str::to_string).unwrap_or(s)
    };
    let xl = if sc.excel { Some(reserve(dir, &base, "xlsx")?) } else { None };
    let pd = if sc.pdf { Some(reserve(dir, &format!("{base}_rapporto"), "pdf")?) } else { None };
    let pn = if sc.png { Some(reserve(dir, &format!("{base}_{}", if sc.png_gel { "gel" } else { "elettroferogramma" }), "png")?) } else { None };
    let cs = if sc.csv { Some(reserve(dir, &format!("{base}_tracce"), "csv")?) } else { None };
    // «corsa-2.asm.json» se c'è già, non «corsa.asm-2.json».
    let am = if sc.asm { Some(reserve(dir, &base, "asm.json")?) } else { None };
    let mut scritti: Vec<PathBuf> = Vec::new();
    let mut parti: Vec<&str> = Vec::new();
    let mut note: Vec<Nota> = Vec::new();
    if let Some(p) = &xl {
        uscite::excel(&corsa, sc, p, &sha).map_err(err)?;
        scritti.push(p.clone());
        parti.push("Excel");
    }
    crate::progress::report(0.35);
    if let Some(p) = &pd {
        write_bytes(p, &uscite::pdf(&corsa, sc, &nome).map_err(err)?)?;
        scritti.push(p.clone());
        parti.push("PDF");
    }
    crate::progress::report(0.7);
    if let Some(p) = &pn {
        write_bytes(p, &uscite::png(&corsa, sc).map_err(err)?)?;
        scritti.push(p.clone());
        parti.push("grafico");
    }
    if let Some(p) = &cs {
        let sep = if crate::i18n::english() { ',' } else { ';' };
        write_bytes(p, uscite::csv(&corsa, sep).as_bytes())?;
        scritti.push(p.clone());
        parti.push("CSV");
    }
    crate::progress::report(0.85);
    if let Some(p) = &am {
        let nome_asm = nome_file(p);
        let v = uscite::asm(&corsa, sc, &nome, &nome_asm);
        let ok = if sc.controlla {
            match crate::strumenti::asm::controlla(&v) {
                Ok(()) => true,
                Err(e) => {
                    note.push(nota("Allotrope non salvato", format!("{} {e}", crate::i18n::tr_string("Il controllo dello schema non è passato:"))));
                    false
                }
            }
        } else {
            true
        };
        if ok {
            write_bytes(p, &serde_json::to_vec_pretty(&v).map_err(|e| err(e.to_string()))?)?;
            scritti.push(p.clone());
            parti.push("Allotrope");
        } else {
            let _ = fs::remove_file(p);
        }
    }
    // Gli avvisi dei campioni (qualità sotto soglia, dimero degli adattatori), uno per riga.
    let righe: Vec<String> = corsa.veri().flat_map(|(_, c)| el::avvisi(c, &corsa, sc).into_iter().map(move |a| format!("{}: {a}", c.etichetta()))).collect();
    if !righe.is_empty() {
        note.push(nota("Da controllare", righe.join("\n")));
    }
    for n in &corsa.note {
        note.push(Nota { titolo: "Lettura".into(), testo: crate::i18n::lit(n), attenzione: false });
    }
    let Some(primo) = scritti.first().cloned() else { return Err(err(note.first().map(|n| n.testo.clone()).unwrap_or_else(|| "niente da scrivere".into()))) };
    let strumento = corsa.titolo();
    metti_esito(Esito { strumento, origine: (nome, sha), altri: scritti[1..].to_vec(), note });
    let n = corsa.veri().count();
    let message = format!("{n} {} → {}", if n == 1 { "campione" } else { "campioni" }, parti.join(" + "));
    Ok(Output { path: primo, message })
}
