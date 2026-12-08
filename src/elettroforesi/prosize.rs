//! Agilent Fragment Analyzer e Femto Pulse: i CSV che esporta ProSize, letti insieme («… Electropherogram.csv»
//! con il tempo di ogni punto, «Peak Table», «Smear Analysis Result», «Size Calibration» e «Quality
//! Table»), oppure lo ZIP che li contiene. La dimensione viene dalla calibrazione del ladder.

use std::io::Read;
use std::path::{Path, PathBuf};

use super::{calibra, coefficiente, numero, tr, unita_mol, Acido, Asse, Campione, Corsa, Curva, Marker, Picco, Regione, Strumento};

const ELETTRO: &str = " Electropherogram.csv";
const PICCHI: &str = " Peak Table.csv";
const SMEAR: &str = " Smear Analysis Result.csv";
const CALIBRAZIONE: &str = " Size Calibration.csv";
const QUALITA: &str = " Quality Table.csv";

/// Le tabelle di una corsa, come testo.
#[derive(Default)]
struct Tabelle {
    elettro: String,
    picchi: Option<String>,
    smear: Option<String>,
    calibrazione: Option<String>,
    qualita: Option<String>,
}

/// Lo ZIP contiene l'elettroferogramma di ProSize.
pub fn zip_ha_elettroferogramma(p: &Path) -> bool {
    let Ok(f) = std::fs::File::open(p) else { return false };
    let Ok(z) = zip::ZipArchive::new(f) else { return false };
    let c = z.file_names().filter_map(|n| n.ok()).any(|n| n.ends_with(ELETTRO));
    c
}

/// Gli altri file accanto all'elettroferogramma.
pub fn leggi(p: &Path) -> Result<Corsa, String> {
    let nome = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let senza = nome.strip_suffix(".gz").unwrap_or(nome);
    let radice = senza.strip_suffix(ELETTRO).or_else(|| senza.strip_suffix(&ELETTRO.to_lowercase())).unwrap_or(senza.trim_end_matches(".csv"));
    let dir = p.parent().unwrap_or(Path::new("."));
    let mut file = vec![p.to_path_buf()];
    let mut accanto = |s: &str| -> Option<String> {
        let q = [format!("{radice}{s}"), format!("{radice}{s}.gz")].into_iter().map(|n| dir.join(n)).find(|q| q.is_file())?;
        let t = super::testo(&super::leggi_file(&q).ok()?);
        file.push(q);
        Some(t)
    };
    let t = Tabelle { elettro: super::testo(&super::leggi_file(p)?), picchi: accanto(PICCHI), smear: accanto(SMEAR), calibrazione: accanto(CALIBRAZIONE), qualita: accanto(QUALITA) };
    leggi_tabelle(t, file, p)
}

/// Lo ZIP di ProSize con i CSV dentro.
pub fn leggi_zip(p: &Path) -> Result<Corsa, String> {
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("ZIP: {e}"))?;
    let nomi: Vec<String> = z.file_names().filter_map(|n| n.ok()).map(|n| n.into_owned()).collect();
    let el = nomi.iter().find(|n| n.ends_with(ELETTRO)).cloned().ok_or_else(|| tr("Nello ZIP non c'è l'elettroferogramma di ProSize (… Electropherogram.csv)."))?;
    let radice = el[..el.len() - ELETTRO.len()].to_string();
    let mut leggi_voce = |n: &str| -> Option<String> {
        let mut e = z.by_name(n).ok()?;
        let mut b = Vec::new();
        e.by_ref().take(256 << 20).read_to_end(&mut b).ok()?;
        Some(super::testo(&b))
    };
    let elettro = leggi_voce(&el).ok_or_else(|| tr("L'elettroferogramma nello ZIP non si legge."))?;
    let t = Tabelle {
        elettro,
        picchi: leggi_voce(&format!("{radice}{PICCHI}")),
        smear: leggi_voce(&format!("{radice}{SMEAR}")),
        calibrazione: leggi_voce(&format!("{radice}{CALIBRAZIONE}")),
        qualita: leggi_voce(&format!("{radice}{QUALITA}")),
    };
    leggi_tabelle(t, vec![p.to_path_buf()], p)
}

/// Le righe del CSV con la testa.
fn tabella(t: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let mut r = crate::textconv::parse_csv(t, ',');
    if r.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let testa = r.remove(0).into_iter().map(|h| h.trim().to_string()).collect();
    r.retain(|x| x.iter().any(|c| !c.trim().is_empty()));
    (testa, r)
}

fn col(testa: &[String], f: impl Fn(&str) -> bool) -> Option<usize> {
    testa.iter().position(|h| f(h))
}

fn cella<'a>(r: &'a [String], i: Option<usize>) -> &'a str {
    i.and_then(|i| r.get(i)).map(|s| s.trim()).unwrap_or("")
}

/// Il pozzetto: ProSize a volte lascia i due punti nel pozzetto se il nome è vuoto.
fn pozzetto(s: &str) -> String {
    s.trim().trim_end_matches(':').trim().to_string()
}

fn e_conc(h: &str) -> bool {
    matches!(h.to_ascii_lowercase().as_str(), "ng/ul" | "pg/ul")
}

fn e_mol(h: &str) -> bool {
    matches!(h.to_ascii_lowercase().as_str(), "nmole/l" | "pmole/l")
}

/// Gli indici di qualità di ProSize.
const INDICI: [&str; 4] = ["RQN", "GQN", "DQN", "RIN"];
const ALTRE: [&str; 3] = ["28S/18S", "% RNA Contamination", "% microRNA"];

fn leggi_tabelle(t: Tabelle, file: Vec<PathBuf>, p: &Path) -> Result<Corsa, String> {
    let (testa, righe) = tabella(&t.elettro);
    if testa.first().map(|h| h.as_str()) != Some("Time (sec)") {
        if testa.first().is_some_and(|h| h.starts_with("Size")) {
            return Err(tr("L'elettroferogramma è esportato in dimensioni: in ProSize esportalo con i tempi («Time (sec)»), insieme alle altre tabelle."));
        }
        return Err(tr("Non è un elettroferogramma di ProSize."));
    }
    let mut campioni: Vec<Campione> = Vec::new();
    let mut colonne: Vec<usize> = Vec::new();
    for (k, h) in testa.iter().enumerate().skip(1) {
        if h.is_empty() {
            continue;
        }
        let (w, n) = match h.split_once(':') {
            Some((w, n)) => (pozzetto(w), n.trim().to_string()),
            None => (pozzetto(h), String::new()),
        };
        campioni.push(Campione { nome: if n.is_empty() { w.clone() } else { n }, pozzetto: w, ..Default::default() });
        colonne.push(k);
    }
    if campioni.is_empty() {
        return Err(tr("L'elettroferogramma non ha campioni."));
    }
    let tempi: Vec<f64> = righe.iter().map(|r| numero(cella(r, Some(0))).unwrap_or(f64::NAN)).collect();
    for (c, &k) in campioni.iter_mut().zip(&colonne) {
        let mut x = Vec::with_capacity(righe.len());
        let mut y = Vec::with_capacity(righe.len());
        for (r, &tm) in righe.iter().zip(&tempi) {
            if tm.is_nan() {
                continue;
            }
            x.push(tm);
            y.push(numero(cella(r, Some(k))).unwrap_or(0.0) as f32);
        }
        c.x = x;
        c.y = y;
    }
    let indice_di = |cs: &[Campione], w: &str| cs.iter().position(|c| c.pozzetto == w);
    let mut u_dim = String::new();
    let mut u_conc = String::new();
    let mut note = Vec::new();
    // I picchi.
    match &t.picchi {
        Some(tp) => {
            let (h, rr) = tabella(tp);
            if h.iter().any(|x| x.is_empty()) {
                note.push(tr("La tabella dei picchi non è nel formato «Alternate» di ProSize: esportala così per avere i picchi."));
            } else {
                let c_w = col(&h, |x| x == "Well");
                let c_size = col(&h, |x| x.starts_with("Size ("));
                let c_pct = col(&h, |x| x.starts_with("% (Conc.)"));
                let c_conc = col(&h, e_conc);
                let c_mol = col(&h, e_mol);
                let c_rfu = col(&h, |x| x == "RFU");
                let c_da = col(&h, |x| x.starts_with("From ("));
                let c_a = col(&h, |x| x.starts_with("To ("));
                let c_tot = col(&h, |x| x.starts_with("Total Conc."));
                if let Some(i) = c_size {
                    u_dim = h[i].trim_start_matches("Size (").trim_end_matches(')').to_string();
                }
                if let Some(i) = c_conc {
                    u_conc = super::unita_conc(&h[i]);
                }
                let q_col: Vec<(String, usize)> = INDICI.iter().filter_map(|q| col(&h, |x| x == *q).map(|i| (q.to_string(), i))).collect();
                // I marker non hanno la percentuale: il primo per dimensione è l'inferiore, il secondo il superiore.
                let mut misure_marker: Vec<f64> = rr.iter().filter(|r| cella(r, c_pct).is_empty()).filter_map(|r| numero(cella(r, c_size))).collect();
                misure_marker.sort_by(|a, b| a.total_cmp(b));
                misure_marker.dedup();
                for r in &rr {
                    let Some(i) = indice_di(&campioni, &pozzetto(cella(r, c_w))) else { continue };
                    let conc = numero(cella(r, c_conc));
                    let pct_testo = cella(r, c_pct);
                    // ProSize scrive i picchi scartati senza concentrazione o con «NaN».
                    if conc.is_none() || pct_testo.eq_ignore_ascii_case("nan") {
                        continue;
                    }
                    let dim = numero(cella(r, c_size));
                    let mk = if pct_testo.is_empty() {
                        match (dim, misure_marker.first(), misure_marker.get(1)) {
                            (Some(d), Some(&a), _) if d == a => Marker::Inferiore,
                            (Some(d), _, Some(&b)) if d == b => Marker::Superiore,
                            _ => Marker::Inferiore,
                        }
                    } else {
                        Marker::No
                    };
                    let c = &mut campioni[i];
                    c.picchi.push(Picco {
                        dimensione: dim,
                        da: numero(cella(r, c_da)),
                        a: numero(cella(r, c_a)),
                        conc,
                        molarita: numero(cella(r, c_mol)),
                        percento: numero(pct_testo),
                        altezza: numero(cella(r, c_rfu)),
                        marker: mk,
                        nota: match mk {
                            Marker::Inferiore => "Lower Marker".into(),
                            Marker::Superiore => "Upper Marker".into(),
                            Marker::No => String::new(),
                        },
                        ..Default::default()
                    });
                    if c.conc.is_none() {
                        c.conc = numero(cella(r, c_tot));
                    }
                    for (q, k) in &q_col {
                        if let Some(v) = numero(cella(r, Some(*k))) {
                            if !c.qualita.iter().any(|(n, _)| n == q) {
                                c.qualita.push((q.clone(), v));
                            }
                        }
                    }
                }
            }
        }
        None => note.push(tr("Manca la tabella dei picchi di ProSize («… Peak Table.csv») accanto all'elettroferogramma.")),
    }
    // Le regioni di smear.
    if let Some(ts) = &t.smear {
        let (h, rr) = tabella(ts);
        let c_w = col(&h, |x| x == "Well");
        let c_range = col(&h, |x| x == "Range");
        let c_conc = col(&h, e_conc);
        let c_mol = col(&h, e_mol);
        let c_pct = col(&h, |x| x == "% Total");
        let c_avg = col(&h, |x| x.starts_with("Avg. Size"));
        let c_cv = col(&h, |x| x == "%CV");
        let q_col: Vec<(String, usize)> = INDICI.iter().filter_map(|q| col(&h, |x| x == *q).map(|i| (q.to_string(), i))).collect();
        if u_conc.is_empty() {
            if let Some(i) = c_conc {
                u_conc = super::unita_conc(&h[i]);
            }
        }
        for r in &rr {
            let range = cella(r, c_range);
            if range.is_empty() {
                continue;
            }
            let Some(i) = indice_di(&campioni, &pozzetto(cella(r, c_w))) else { continue };
            // «150 bp to 5500 bp».
            let parti: Vec<&str> = range.split(" to ").collect();
            let num = |s: &str| numero(s.split_whitespace().next().unwrap_or(""));
            let (Some(da), Some(a)) = (parti.first().and_then(|s| num(s)), parti.get(1).and_then(|s| num(s))) else { continue };
            if u_dim.is_empty() {
                u_dim = range.rsplit(' ').next().unwrap_or("bp").to_string();
            }
            let cv = cella(r, c_cv);
            let c = &mut campioni[i];
            c.regioni.push(Regione {
                da,
                a,
                media: numero(cella(r, c_avg)),
                conc: numero(cella(r, c_conc)),
                molarita: numero(cella(r, c_mol)),
                percento: numero(cella(r, c_pct)),
                nota: if cv.is_empty() { String::new() } else { format!("CV {cv} %") },
                cedro: false,
            });
            for (q, k) in &q_col {
                if let Some(v) = numero(cella(r, Some(*k))) {
                    if !c.qualita.iter().any(|(n, _)| n == q) {
                        c.qualita.push((q.clone(), v));
                    }
                }
            }
        }
    }
    // La tabella di qualità.
    if let Some(tq) = &t.qualita {
        let (h, rr) = tabella(tq);
        let c_w = col(&h, |x| x == "Well");
        let c_conc = col(&h, |x| x.starts_with("Conc.") || x.starts_with("Total conc."));
        for r in &rr {
            let Some(i) = indice_di(&campioni, &pozzetto(cella(r, c_w))) else { continue };
            let c = &mut campioni[i];
            if c.conc.is_none() {
                c.conc = numero(cella(r, c_conc));
            }
            for q in INDICI.iter().chain(ALTRE.iter()) {
                if let Some(v) = col(&h, |x| x == *q).and_then(|k| numero(cella(r, Some(k)))) {
                    if !c.qualita.iter().any(|(n, _)| n == q) {
                        c.qualita.push((q.to_string(), v));
                    }
                }
            }
        }
    }
    if u_dim.is_empty() {
        u_dim = "bp".into();
    }
    if u_conc.is_empty() {
        u_conc = "ng/µl".into();
    }
    let acido = if u_dim == "nt" { Acido::Rna } else { Acido::Dna };
    let kit = kit_dal_percorso(p);
    let femto = kit.starts_with("FP-");
    let mut corsa = Corsa {
        strumento: Strumento::FragmentAnalyzer,
        kit: kit.clone(),
        acido,
        u_dim: u_dim.clone(),
        u_mol: unita_mol(&u_conc),
        u_conc,
        campioni,
        info: Vec::new(),
        file,
        data: data_dal_nome(p),
        software: "ProSize".into(),
        asse: Asse::Tempo,
        indice: None,
        ladder: Vec::new(),
        note,
    };
    corsa.indice = INDICI.iter().find(|q| corsa.campioni.iter().any(|c| c.qualita.iter().any(|(n, _)| n == *q))).map(|q| q.to_string());
    // La calibrazione del ladder: dimensione e tempo.
    let cal: Vec<(f64, f64)> = t
        .calibrazione
        .as_deref()
        .map(|tc| {
            let (_, rr) = tabella(tc);
            rr.iter().filter_map(|r| Some((numero(cella(r, Some(0)))?, numero(cella(r, Some(1)))?))).collect()
        })
        .unwrap_or_default();
    if cal.is_empty() {
        corsa.note.push(tr("Manca la calibrazione del ladder («… Size Calibration.csv»): la traccia resta nel tempo, senza dimensioni."));
    }
    // Il ladder è il campione con i picchi alle dimensioni della calibrazione.
    let misure: Vec<f64> = cal.iter().map(|c| c.0).collect();
    let mut ladder: Option<usize> = None;
    for (i, c) in corsa.campioni.iter().enumerate() {
        let d: Vec<f64> = c.picchi.iter().filter_map(|p| p.dimensione).collect();
        if !misure.is_empty() && d.len() == misure.len() && d.iter().zip(&misure).all(|(a, b)| (a - b).abs() < 0.5) {
            ladder = Some(i);
        }
    }
    if ladder.is_none() {
        ladder = corsa.campioni.iter().position(|c| c.nome.to_lowercase().contains("ladder"));
    }
    if let Some(i) = ladder {
        corsa.campioni[i].ladder = true;
    }
    if let Some(curva) = Curva::nuova(&cal.iter().map(|&(d, t)| (t, d)).collect::<Vec<_>>()) {
        corsa.ladder = cal.clone();
        for c in corsa.campioni.iter_mut() {
            calibra(c, &curva, Some);
            for p in c.picchi.iter_mut() {
                p.x = p.dimensione.map(|d| curva.inversa(d));
                p.x_da = p.da.map(|d| curva.inversa(d));
                p.x_a = p.a.map(|d| curva.inversa(d));
            }
            coefficiente(c, true);
        }
    }
    // La scheda «Strumento».
    let mut info: Vec<(String, String)> = vec![(tr("Strumento"), if femto { "Agilent Femto Pulse".into() } else { "Agilent Fragment Analyzer".into() }), (tr("Kit"), kit)];
    info.push((tr("File letti insieme"), lista_file(&corsa, p)));
    info.push((tr("Software"), "ProSize".into()));
    let n = corsa.campioni.iter().filter(|c| !c.ladder).count();
    info.push((tr("Campioni"), if n < corsa.campioni.len() { format!("{n} + ladder") } else { n.to_string() }));
    if let Some(q) = &corsa.indice {
        info.push((tr("Indice di qualità"), format!("{q}, {}", tr("come calcolato da ProSize"))));
    }
    if let Some(r) = corsa.campioni.iter().flat_map(|c| c.regioni.iter()).next() {
        info.push((tr("Regione"), format!("{}–{} {} ({})", super::uscite::intero(r.da), super::uscite::intero(r.a), u_dim, tr("dal file"))));
    }
    if !corsa.data.is_empty() {
        info.push((tr("Data corsa"), corsa.data.clone()));
    }
    info.retain(|(_, v)| !v.is_empty());
    corsa.info = info;
    Ok(corsa)
}

fn lista_file(corsa: &Corsa, p: &Path) -> String {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        return format!("{} ({})", super::nome(p), tr("ZIP di ProSize"));
    }
    corsa.file.iter().map(|f| super::nome(f)).collect::<Vec<_>>().join(", ")
}

/// Il kit dal nome della cartella o dello ZIP («DNF-474 HS NGS (1-6000)»).
fn kit_dal_percorso(p: &Path) -> String {
    for a in p.ancestors().take(4) {
        let n = a.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let n = n.strip_suffix(".zip").unwrap_or(n);
        if (n.starts_with("DNF-") || n.starts_with("FP-")) && n.len() > 4 {
            return n.to_string();
        }
    }
    String::new()
}

/// ProSize mette la data nel nome: «2019 06 26 16H 38M Electropherogram.csv».
fn data_dal_nome(p: &Path) -> String {
    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let n = n.strip_suffix(".gz").unwrap_or(n);
    let radice = n.strip_suffix(ELETTRO).unwrap_or(n);
    let t: Vec<&str> = radice.split(' ').collect();
    if t.len() >= 5 && t[0].len() == 4 && t[0].chars().all(|c| c.is_ascii_digit()) && t[3].ends_with('H') && t[4].ends_with('M') {
        return format!("{}/{}/{} {}:{}", t[2], t[1], t[0], t[3].trim_end_matches('H'), t[4].trim_end_matches('M'));
    }
    String::new()
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn data_e_kit_dal_nome() {
        assert_eq!(data_dal_nome(Path::new("/x/2019 06 26 16H 38M Electropherogram.csv")), "26/06/2019 16:38");
        assert_eq!(kit_dal_percorso(Path::new("/d/DNF-474 HS NGS (1-6000)/run.zip")), "DNF-474 HS NGS (1-6000)");
    }
}
