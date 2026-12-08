//! Quello che esce da una corsa Sanger: FASTA, FASTQ, il riassunto in testo, la qualità base per
//! base in Excel e il cromatogramma in PDF.

use std::path::Path;

use rust_xlsxwriter::{Format, Workbook};

use super::{prepara, Sanger, Scelte, SOGLIA_Q20};

fn tr(s: &str) -> String {
    crate::i18n::tr_string(s)
}

/// Il nome della sequenza nelle intestazioni FASTA/FASTQ: il campione, o il nome del file; senza spazi.
pub fn identificativo(s: &Sanger, nome_file: &str) -> String {
    let base = if s.campione.trim().is_empty() { Path::new(nome_file).file_stem().and_then(|x| x.to_str()).unwrap_or("sequenza").to_string() } else { s.campione.trim().to_string() };
    let id: String = base.chars().map(|c| if c.is_whitespace() || c == '>' || c == '@' { '_' } else { c }).collect();
    if id.is_empty() {
        "sequenza".into()
    } else {
        id
    }
}

/// La descrizione dopo il nome: lunghezza, tratto tenuto (contato da 1, nella corsa intera), verso.
/// In inglese, come la leggono i programmi di bioinformatica.
fn descrizione(s: &Sanger, sc: &Scelte, inizio: usize, lungo: usize) -> String {
    let mut d = format!("len={lungo}");
    if sc.taglia && s.ha_qualita {
        d += &format!(" trim={}-{} (Mott Q20)", inizio + 1, inizio + lungo);
    }
    if sc.inverso {
        d += " reverse_complement";
    }
    d
}

/// Il FASTA (60 basi per riga).
pub fn fasta(s: &Sanger, sc: &Scelte, nome_file: &str) -> String {
    let (p, a) = prepara(s, sc);
    let mut out = format!(">{} {}\n", identificativo(s, nome_file), descrizione(s, sc, a, p.len()));
    for riga in p.basi.chunks(60) {
        out += &String::from_utf8_lossy(riga);
        out.push('\n');
    }
    out
}

/// Il FASTQ (qualità Phred+33). Senza qualità nel file non si può fare.
pub fn fastq(s: &Sanger, sc: &Scelte, nome_file: &str) -> Result<String, String> {
    if !s.ha_qualita {
        return Err(tr("Il file non ha la qualità delle basi: il FASTQ non si può fare."));
    }
    let (p, a) = prepara(s, sc);
    let q: String = p.qualita.iter().map(|&q| (q.min(93) + 33) as char).collect();
    Ok(format!("@{} {}\n{}\n+\n{}\n", identificativo(s, nome_file), descrizione(s, sc, a, p.len()), String::from_utf8_lossy(&p.basi), q))
}

/// Le righe del riassunto: servono al testo, al PDF e all'Excel.
pub fn riassunto(s: &Sanger, nome_file: &str) -> Vec<(String, String)> {
    let mut v = vec![(tr("Nome del file"), nome_file.to_string()), (tr("Formato"), s.formato.clone())];
    for (k, x) in &s.chiavi {
        // Le sigle dei commenti SCF (NAME, MACH…) sono del file: restano come sono.
        let voce = if k.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) { k.clone() } else { tr(k) };
        v.push((voce, x.clone()));
    }
    v.push((tr("Lunghezza"), format!("{} {}", s.len(), tr("basi"))));
    if s.ha_qualita {
        let (a, b) = s.taglio(SOGLIA_Q20);
        if b > a {
            v.push((tr("Tratto buono (Q20)"), format!("{}–{} ({} {})", a + 1, b, b - a, tr("basi"))));
            v.push((tr("Qualità media del tratto buono"), format!("{:.1}", s.qualita_media(a, b)).replace('.', ",")));
        } else {
            v.push((tr("Tratto buono (Q20)"), tr("nessuno: la corsa è tutta sotto Q20")));
        }
        v.push((tr("Qualità media"), format!("{:.1}", s.qualita_media(0, s.len())).replace('.', ",")));
        v.push((tr("Basi sotto Q20"), s.sotto(20).to_string()));
    } else {
        v.push((tr("Qualità"), tr("il file non la scrive")));
    }
    v
}

/// Il riassunto in testo, con la sequenza a blocchi di 10 come nei file GenBank.
pub fn testo(s: &Sanger, sc: &Scelte, nome_file: &str) -> String {
    let (p, a) = prepara(s, sc);
    let mut out = String::new();
    for (k, v) in riassunto(s, nome_file) {
        out += &format!("{k}: {v}\n");
    }
    let mut uscita = Vec::new();
    if sc.taglia && s.ha_qualita {
        uscita.push(format!("{} {}–{}", tr("tagliata a"), a + 1, a + p.len()));
    } else {
        uscita.push(tr("intera"));
    }
    if sc.inverso {
        uscita.push(tr("complemento inverso"));
    }
    out += &format!("{}: {}\n\n", tr("Sequenza"), uscita.join(", "));
    for (i, riga) in p.basi.chunks(60).enumerate() {
        out += &format!("{:>9}", i * 60 + 1);
        for blocco in riga.chunks(10) {
            out.push(' ');
            out += &String::from_utf8_lossy(blocco).to_ascii_lowercase();
        }
        out.push('\n');
    }
    out
}

/// Le righe d'intestazione del PDF.
fn info_pdf(s: &Sanger, nome_file: &str, sc: &Scelte) -> Vec<String> {
    let mut righe = Vec::new();
    let mut prima = vec![nome_file.to_string()];
    if !s.strumento.is_empty() {
        prima.push(s.strumento.clone());
    }
    if !s.data.is_empty() {
        prima.push(s.data.clone());
    }
    righe.push(prima.join("  ·  "));
    let mut seconda = vec![format!("{} {}", s.len(), tr("basi"))];
    if s.ha_qualita {
        let (a, b) = s.taglio(SOGLIA_Q20);
        if b > a {
            seconda.push(format!("{} {}–{}", tr("tratto buono (Q20)"), a + 1, b));
            seconda.push(format!("{} {:.1}", tr("qualità media"), s.qualita_media(a, b)).replace('.', ","));
        }
        seconda.push(tr("in grigio le estremità sotto Q20"));
    }
    if sc.inverso {
        seconda.push(tr("complemento inverso"));
    }
    righe.push(seconda.join("  ·  "));
    righe
}

/// Il cromatogramma in PDF: la corsa intera, con le estremità tagliate in grigio.
pub fn pdf(s: &Sanger, sc: &Scelte, nome_file: &str) -> Result<Vec<u8>, String> {
    let n = s.len();
    let (a, b) = if s.ha_qualita { s.taglio(SOGLIA_Q20) } else { (0, n) };
    let (corsa, taglio) = if sc.inverso { (s.complemento_inverso(), (n - b, n - a)) } else { (s.clone(), (a, b)) };
    let titolo = if s.campione.trim().is_empty() { nome_file.to_string() } else { s.campione.trim().to_string() };
    super::grafico::pdf(&corsa, taglio, &titolo, &info_pdf(s, nome_file, sc))
}

/// Il cromatogramma in PNG: la prima pagina del PDF (le prime 400 basi), col doppio dei punti.
pub fn png(s: &Sanger, sc: &Scelte, nome_file: &str) -> Result<Vec<u8>, String> {
    let n = s.len();
    let (a, b) = if s.ha_qualita { s.taglio(SOGLIA_Q20) } else { (0, n) };
    let (corsa, taglio) = if sc.inverso { (s.complemento_inverso(), (n - b, n - a)) } else { (s.clone(), (a, b)) };
    let titolo = if s.campione.trim().is_empty() { nome_file.to_string() } else { s.campione.trim().to_string() };
    let pagine = super::grafico::pagine_svg(&corsa, taglio, &titolo, &info_pdf(s, nome_file, sc));
    let prima = pagine.first().ok_or_else(|| crate::i18n::tr_string("il file non ha basi lette"))?;
    crate::citometria::grafico::png_da_svg(prima)
}

/// L'Excel: la corsa (riassunto) e una riga per base con qualità e segnali.
pub fn excel(s: &Sanger, sc: &Scelte, out: &Path, nome_file: &str, sha: &str) -> Result<(), String> {
    let x = |r: Result<&mut rust_xlsxwriter::Worksheet, rust_xlsxwriter::XlsxError>| r.map(|_| ()).map_err(|x| x.to_string());
    let mut wb = Workbook::new();
    let titolo = Format::new().set_bold().set_background_color(0xE6F0D2).set_border_bottom(rust_xlsxwriter::FormatBorder::Thin);
    let grigio = Format::new().set_font_color(0x8A8094);
    let n = s.len();
    let (a, b) = if s.ha_qualita { s.taglio(SOGLIA_Q20) } else { (0, n) };
    let corsa = if sc.inverso { s.complemento_inverso() } else { s.clone() };
    let (a, b) = if sc.inverso { (n - b, n - a) } else { (a, b) };
    {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Corsa")).map_err(|x| x.to_string())?;
        x(ws.write_with_format(0, 0, tr("Voce"), &titolo))?;
        x(ws.write_with_format(0, 1, tr("Valore"), &titolo))?;
        let mut r = 1u32;
        let mut righe = riassunto(s, nome_file);
        righe.insert(1, (tr("Impronta SHA-256"), sha.to_string()));
        if sc.inverso {
            righe.push((tr("Sequenza"), tr("complemento inverso")));
        }
        for (k, v) in righe {
            x(ws.write(r, 0, crate::citometria::uscite::cella(&k)))?;
            x(ws.write(r, 1, crate::citometria::uscite::cella(&v)))?;
            r += 1;
        }
        x(ws.set_column_width(0, 30))?;
        x(ws.set_column_width(1, 60))?;
    }
    {
        let ws = wb.add_worksheet();
        ws.set_name(tr("Basi")).map_err(|x| x.to_string())?;
        let teste = ["Posizione", "Base", "Qualità", "Nel tratto buono", "Picco (punto della traccia)", "Segnale A", "Segnale C", "Segnale G", "Segnale T"];
        for (c, t) in teste.iter().enumerate() {
            x(ws.write_with_format(0, c as u16, tr(t), &titolo))?;
        }
        let si = tr("sì");
        let no = tr("no");
        for i in 0..n {
            let r = i as u32 + 1;
            let buono = i >= a && i < b;
            let f = if buono { None } else { Some(&grigio) };
            let scrivi_n = |ws: &mut rust_xlsxwriter::Worksheet, c: u16, v: f64| -> Result<(), String> {
                match f {
                    Some(g) => x(ws.write_with_format(r, c, v, g)),
                    None => x(ws.write(r, c, v)),
                }
            };
            scrivi_n(ws, 0, (i + 1) as f64)?;
            let base = (corsa.basi[i] as char).to_string();
            match f {
                Some(g) => x(ws.write_with_format(r, 1, base, g))?,
                None => x(ws.write(r, 1, base))?,
            }
            if corsa.ha_qualita {
                scrivi_n(ws, 2, *corsa.qualita.get(i).unwrap_or(&0) as f64)?;
            }
            x(ws.write(r, 3, if buono { si.as_str() } else { no.as_str() }))?;
            if let Some(&p) = corsa.picchi.get(i) {
                scrivi_n(ws, 4, p as f64)?;
                for k in 0..4 {
                    if let Some(&v) = corsa.tracce[k].get(p as usize) {
                        scrivi_n(ws, 5 + k as u16, v as f64)?;
                    }
                }
            }
        }
        x(ws.set_column_width(3, 16))?;
        x(ws.set_column_width(4, 26))?;
        x(ws.set_freeze_panes(1, 0))?;
    }
    wb.save(out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod prove {
    use super::*;

    pub fn finta() -> Sanger {
        // 30 basi con picchi ogni 10 punti, qualità bassa ai bordi.
        let basi = b"ACGTACGTACGTACGTACGTACGTACGTAC".to_vec();
        let n = basi.len();
        let mut qualita = vec![40u8; n];
        for q in qualita.iter_mut().take(3) {
            *q = 5;
        }
        for q in qualita.iter_mut().skip(n - 4) {
            *q = 6;
        }
        let picchi: Vec<u32> = (0..n as u32).map(|i| 5 + i * 10).collect();
        let mut tracce: [Vec<u16>; 4] = Default::default();
        for t in tracce.iter_mut() {
            *t = vec![10; n * 10 + 10];
        }
        for (i, &c) in basi.iter().enumerate() {
            let k = super::super::BASI.iter().position(|&b| b == c).unwrap();
            tracce[k][picchi[i] as usize] = 900;
        }
        Sanger { formato: "AB1".into(), basi, qualita, picchi, tracce, campione: "prova 1".into(), ha_qualita: true, ..Default::default() }
    }

    #[test]
    fn fasta_fastq_testo() {
        let s = finta();
        let sc = Scelte { taglia: false, ..Default::default() };
        let f = fasta(&s, &sc, "x.ab1");
        assert!(f.starts_with(">prova_1 len=30\nACGT"), "{f}");
        let q = fastq(&s, &sc, "x.ab1").unwrap();
        let righe: Vec<&str> = q.lines().collect();
        assert_eq!(righe[3].len(), 30);
        assert_eq!(righe[3].as_bytes()[0], b'&');
        assert_eq!(righe[3].as_bytes()[10], b'I');
        let sc = Scelte { taglia: true, inverso: true, ..Default::default() };
        let t = testo(&s, &sc, "x.ab1");
        assert!(t.contains("complemento inverso"), "{t}");
        let f = fasta(&s, &sc, "x.ab1");
        assert!(f.contains("trim=") && f.contains("reverse_complement"), "{f}");
    }

    #[test]
    fn excel_e_pdf() {
        let s = finta();
        let dir = std::env::temp_dir().join(format!("cedro-seq-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sc = Scelte { inverso: true, ..Default::default() };
        excel(&s, &sc, &dir.join("a.xlsx"), "a.ab1", "00").unwrap();
        assert!(std::fs::metadata(dir.join("a.xlsx")).unwrap().len() > 3000);
        let p = pdf(&s, &sc, "a.ab1").unwrap();
        assert!(p.starts_with(b"%PDF"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn png_della_traccia() {
        // Il PNG del cromatogramma che il telefono salva dal banco: la prima pagina del PDF.
        let b = png(&finta(), &Scelte::default(), "a.ab1").unwrap();
        assert!(b.starts_with(b"\x89PNG"));
    }
}
