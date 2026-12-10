//! Il lettore dei file FCS (Flow Cytometry Standard 2.0, 3.0, 3.1 e 3.2), tutto in Rust.
//!
//! Un FCS ha un'intestazione di 58 byte con gli indirizzi dei segmenti, un segmento TEXT di coppie
//! chiave/valore (quanti parametri, quanti eventi, come sono scritti i numeri, i nomi dei canali, la
//! matrice di compensazione) e un segmento DATA con gli eventi uno dopo l'altro. Qui si legge il
//! primo insieme di dati del file; i valori escono già in scala (`$PnE` per i canali logaritmici dei
//! citometri vecchi) e, se il file ha la matrice, si possono compensare.

use std::collections::HashMap;
use std::path::Path;

/// Un parametro (canale) del citometro.
#[derive(Clone, Debug, PartialEq)]
pub struct Parametro {
    /// Il nome corto (`$PnN`): FSC-A, SSC-A, FITC-A…
    pub nome: String,
    /// Il nome lungo (`$PnS`), di solito il marcatore: CD3, CD19…
    pub marcatore: String,
    /// Il valore più alto possibile (`$PnR`).
    pub range: f64,
    /// I bit di ogni valore (`$PnB`), per i dati interi.
    pub bit: u32,
    /// L'amplificazione logaritmica dei citometri vecchi (`$PnE` = decadi, valore a 0).
    pub decadi: f64,
    pub zero_log: f64,
}

impl Parametro {
    /// Il nome da mostrare: «FITC-A · CD3» o solo «FSC-A».
    pub fn etichetta(&self) -> String {
        if self.marcatore.is_empty() || self.marcatore == self.nome {
            self.nome.clone()
        } else {
            format!("{} · {}", self.nome, self.marcatore)
        }
    }

    /// Dimensione e granularità (FSC, SSC) e il tempo si guardano in scala lineare; le fluorescenze in scala logaritmica.
    pub fn lineare(&self) -> bool {
        let n = self.nome.to_ascii_uppercase();
        if self.decadi > 0.0 {
            return false;
        }
        n.starts_with("FSC") || n.starts_with("SSC") || n.starts_with("FS ") || n.starts_with("SS ") || n == "FS" || n == "SS" || n.contains("TIME") || n.contains("WIDTH") || n.ends_with("-W") || n.starts_with("EVENT")
    }

    /// Il tempo di acquisizione.
    pub fn tempo(&self) -> bool {
        self.nome.eq_ignore_ascii_case("time") || self.nome.to_ascii_uppercase().starts_with("TIME")
    }
}

/// La matrice di compensazione (spillover) del file.
#[derive(Clone, Debug, PartialEq)]
pub struct Compensazione {
    /// Da quale chiave viene ($SPILLOVER, SPILL, $COMP…).
    pub chiave: String,
    /// Gli indici dei parametri a cui si applica, nell'ordine della matrice.
    pub parametri: Vec<usize>,
    /// La matrice n×n per righe: quanto ogni colore finisce negli altri canali.
    pub matrice: Vec<f64>,
}

/// Un file FCS letto.
#[derive(Clone, Debug)]
pub struct Fcs {
    /// «FCS3.1».
    pub versione: String,
    pub parametri: Vec<Parametro>,
    /// Gli eventi: `eventi × parametri` valori per righe, già in scala.
    pub dati: Vec<f32>,
    pub eventi: usize,
    /// Tutte le chiavi del segmento TEXT, nell'ordine del file (i nomi come nel file).
    pub chiavi: Vec<(String, String)>,
    pub compensazione: Option<Compensazione>,
    /// Quanti insiemi di dati ha il file ($NEXTDATA): si legge il primo.
    pub insiemi: usize,
    /// I dati compensati (`compensa`) sono già applicati.
    pub compensato: bool,
    /// Il valore più alto di ogni parametro (0 se sono tutti negativi), per gli assi: calcolato una volta
    /// sola qui invece che a ogni fotogramma scorrendo tutti gli eventi (milioni nei citometri spettrali).
    pub massimi: Vec<f64>,
}

/// Quello che serve per riscrivere il file con un altro TEXT (la copia senza dati personali).
#[derive(Clone, Debug)]
pub struct Grezzo {
    pub chiavi: Vec<(String, String)>,
    pub dati: Vec<u8>,
    pub delim: u8,
}

fn errore(s: &str) -> String {
    crate::i18n::tr_string(s)
}

/// Il file comincia come un FCS.
pub fn e_fcs(testa: &[u8]) -> bool {
    testa.len() >= 10 && testa.starts_with(b"FCS") && testa[3].is_ascii_digit() && testa[4] == b'.' && testa[5].is_ascii_digit()
}

fn numero_header(b: &[u8], a: usize) -> Option<u64> {
    let s = std::str::from_utf8(b.get(a..a + 8)?).ok()?.trim();
    if s.is_empty() {
        return Some(0);
    }
    s.parse().ok()
}

/// Divide il segmento TEXT nelle coppie chiave/valore. Il primo byte è il separatore; un separatore
/// doppio dentro un valore è un separatore vero.
pub fn coppie(text: &[u8]) -> Result<(u8, Vec<(String, String)>), String> {
    let Some(&d) = text.first() else { return Err(errore("Il segmento TEXT del file FCS è vuoto.")) };
    let mut parti: Vec<Vec<u8>> = Vec::new();
    let mut cur = Vec::new();
    let mut i = 1;
    while i < text.len() {
        let c = text[i];
        if c == d {
            if text.get(i + 1) == Some(&d) && !cur.is_empty() {
                // Un separatore raddoppiato è parte del testo; ma due separatori a inizio parola sono un valore vuoto (FCS 2.0 sporchi).
                cur.push(d);
                i += 2;
                continue;
            }
            parti.push(std::mem::take(&mut cur));
            i += 1;
            continue;
        }
        cur.push(c);
        i += 1;
    }
    if !cur.iter().all(|c| c.is_ascii_whitespace() || *c == 0) {
        parti.push(cur);
    }
    let testo = |b: &[u8]| -> String {
        match std::str::from_utf8(b) {
            Ok(s) => s.to_string(),
            // I citometri vecchi scrivono in Latin-1.
            Err(_) => b.iter().map(|&c| c as char).collect(),
        }
    };
    let mut out = Vec::new();
    for c in parti.chunks(2) {
        if c.len() == 2 {
            out.push((testo(&c[0]).trim().to_string(), testo(&c[1]).trim_end_matches('\0').to_string()));
        }
    }
    Ok((d, out))
}

struct Chiavi<'a> {
    m: HashMap<String, &'a str>,
}

impl<'a> Chiavi<'a> {
    fn nuove(v: &'a [(String, String)]) -> Chiavi<'a> {
        let mut m = HashMap::new();
        for (k, x) in v {
            m.entry(k.to_ascii_uppercase()).or_insert(x.as_str());
        }
        Chiavi { m }
    }
    fn get(&self, k: &str) -> Option<&'a str> {
        self.m.get(&k.to_ascii_uppercase()).copied()
    }
    fn num(&self, k: &str) -> Option<f64> {
        self.get(k).and_then(|v| v.trim().parse::<f64>().ok())
    }
}

/// Legge il file `path`.
pub fn leggi(path: &Path) -> Result<Fcs, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", errore("Non riesco a leggere il file")))?;
    leggi_byte(&b)
}

/// Legge un FCS dai suoi byte.
pub fn leggi_byte(b: &[u8]) -> Result<Fcs, String> {
    leggi_con(b, true, false).map(|(f, _)| f)
}

/// Legge il file e tiene anche il TEXT e i byte dei dati com'erano, per riscriverlo.
pub fn leggi_grezzo(b: &[u8]) -> Result<(Fcs, Grezzo), String> {
    leggi_con(b, true, true).map(|(f, g)| (f, g.unwrap_or(Grezzo { chiavi: Vec::new(), dati: Vec::new(), delim: b'/' })))
}

/// I valori come sono nel file, senza la scala `$PnE` (per confrontarli con altri lettori).
pub fn leggi_canali(b: &[u8]) -> Result<Fcs, String> {
    leggi_con(b, false, false).map(|(f, _)| f)
}

/// `grezzo`: tiene anche TEXT e byte dei dati com'erano (solo per riscrivere il file). Prima si facevano
/// sempre e si buttavano: una copia in più di tutti i dati a ogni apertura (un GB per un FCS da un GB).
fn leggi_con(b: &[u8], scala: bool, grezzo: bool) -> Result<(Fcs, Option<Grezzo>), String> {
    if !e_fcs(b) {
        return Err(errore("Non è un file FCS."));
    }
    let versione = String::from_utf8_lossy(&b[..6]).to_string();
    let t0 = numero_header(b, 10).ok_or_else(|| errore("L'intestazione del file FCS è rovinata."))? as usize;
    let t1 = numero_header(b, 18).ok_or_else(|| errore("L'intestazione del file FCS è rovinata."))? as usize;
    let mut d0 = numero_header(b, 26).unwrap_or(0) as usize;
    let mut d1 = numero_header(b, 34).unwrap_or(0) as usize;
    if t0 == 0 || t1 <= t0 || t1 >= b.len() {
        return Err(errore("L'intestazione del file FCS è rovinata."));
    }
    let (delim, mut chiavi) = coppie(&b[t0..=t1])?;
    // Il TEXT supplementare (FCS 3.x) ha altre chiavi.
    {
        let k = Chiavi::nuove(&chiavi);
        if let (Some(s0), Some(s1)) = (k.num("$BEGINSTEXT"), k.num("$ENDSTEXT")) {
            let (s0, s1) = (s0 as usize, s1 as usize);
            // Il TEXT supplementare comincia con lo stesso separatore del TEXT ed è testo: qualche citometro
            // (CyFlow Cube) ci fa puntare un archivio zip, che letto come testo finiva nelle chiavi della copia
            // anonima come byte rovinati (e FlowIO non la riapriva più).
            let testo = |seg: &[u8]| seg.first() == Some(&delim) && !seg.contains(&0);
            if s0 > 0 && s1 > s0 && s1 < b.len() && (s0 > t1 || s1 < t0) && testo(&b[s0..=s1]) {
                if let Ok((_, piu)) = coppie(&b[s0..=s1]) {
                    let gia: std::collections::HashSet<String> = chiavi.iter().map(|(k, _)| k.to_ascii_uppercase()).collect();
                    let nuove: Vec<(String, String)> = piu.into_iter().filter(|(k, _)| !gia.contains(&k.to_ascii_uppercase())).collect();
                    chiavi.extend(nuove);
                }
            }
        }
    }
    let k = Chiavi::nuove(&chiavi);
    // I file grandi hanno gli indirizzi dei dati solo nel TEXT.
    if d0 == 0 || d1 == 0 {
        d0 = k.num("$BEGINDATA").unwrap_or(0.0) as usize;
        d1 = k.num("$ENDDATA").unwrap_or(0.0) as usize;
    }
    let np = k.num("$PAR").ok_or_else(|| errore("Il file FCS non dice quanti parametri ha ($PAR)."))? as usize;
    if np == 0 || np > 10_000 {
        return Err(errore("Il file FCS ha un numero di parametri impossibile."));
    }
    let modo = k.get("$MODE").unwrap_or("L").trim().to_ascii_uppercase();
    if modo != "L" {
        return Err(errore("Il file FCS ha i dati come istogrammi (modo C o U): Cedro legge solo i file a eventi (modo L)."));
    }
    let tipo = k.get("$DATATYPE").unwrap_or("I").trim().to_ascii_uppercase();
    let ordine = k.get("$BYTEORD").unwrap_or("1,2,3,4").replace(' ', "");
    let piccolo = ordine.starts_with('1');
    let mut parametri = Vec::with_capacity(np);
    for i in 1..=np {
        let nome = k.get(&format!("$P{i}N")).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("P{i}"));
        let marcatore = k.get(&format!("$P{i}S")).map(|s| s.trim().to_string()).unwrap_or_default();
        // In ASCII «$PnB = *» vuol dire valori separati da spazi o virgole (0 qui), non 16 caratteri a testa.
        let bit = k.get(&format!("$P{i}B")).and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(match tipo.as_str() {
            "D" => 64,
            "F" => 32,
            "A" => 0,
            _ => 16,
        });
        let range = k.num(&format!("$P{i}R")).unwrap_or(0.0);
        let (mut decadi, mut zero_log) = (0.0, 0.0);
        if let Some(e) = k.get(&format!("$P{i}E")) {
            let mut it = e.split(',').map(|x| x.trim().parse::<f64>().unwrap_or(0.0));
            decadi = it.next().unwrap_or(0.0);
            zero_log = it.next().unwrap_or(0.0);
        }
        // Per i numeri in virgola mobile la scala logaritmica non ha senso: la tolgono anche gli altri programmi.
        if tipo != "I" {
            decadi = 0.0;
        }
        if decadi > 0.0 && zero_log == 0.0 {
            zero_log = 1.0;
        }
        parametri.push(Parametro { nome, marcatore, range, bit, decadi, zero_log });
    }
    let mut eventi = k.num("$TOT").map(|v| v as usize).unwrap_or(0);
    if d1 < d0 || d0 >= b.len() {
        if eventi == 0 {
            d1 = d0.saturating_sub(1);
        } else {
            return Err(errore("Gli indirizzi dei dati del file FCS sono sbagliati."));
        }
    }
    // Alcuni programmi scrivono la fine dei dati un byte oltre il file.
    let fine = d1.saturating_add(1).min(b.len());
    let dati_b: &[u8] = if d0 < fine { &b[d0..fine] } else { &[] };
    let larghezza: usize = match tipo.as_str() {
        "F" => 4 * np,
        "D" => 8 * np,
        "I" => {
            if parametri.iter().any(|p| p.bit % 8 != 0 || p.bit == 0 || p.bit > 64) {
                return Err(errore("Il file FCS usa numeri interi con un numero di bit che non è un multiplo di 8: non è ancora letto."));
            }
            parametri.iter().map(|p| (p.bit / 8) as usize).sum()
        }
        "A" => 0,
        _ => return Err(format!("{} ({tipo})", errore("Il file FCS usa un tipo di dati sconosciuto"))),
    };
    if tipo != "A" {
        let possibili = if larghezza > 0 { dati_b.len() / larghezza } else { 0 };
        if eventi == 0 || eventi > possibili {
            // $TOT manca o promette più di quello che c'è: si leggono gli eventi interi che ci sono.
            eventi = possibili;
        }
    }
    // In ASCII $TOT non è ancora controllato (si conta dopo): un $TOT enorme chiedeva terabyte in un colpo.
    let mut dati = Vec::with_capacity(if tipo == "A" { 0 } else { eventi * np });
    match tipo.as_str() {
        "F" | "D" => {
            let w = if tipo == "F" { 4 } else { 8 };
            for e in 0..eventi {
                for p in 0..np {
                    let a = (e * np + p) * w;
                    let x = &dati_b[a..a + w];
                    let v = if w == 4 {
                        let arr = [x[0], x[1], x[2], x[3]];
                        (if piccolo { f32::from_le_bytes(arr) } else { f32::from_be_bytes(arr) }) as f64
                    } else {
                        let arr = [x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]];
                        if piccolo { f64::from_le_bytes(arr) } else { f64::from_be_bytes(arr) }
                    };
                    dati.push(v as f32);
                }
            }
        }
        "I" => {
            let larg: Vec<usize> = parametri.iter().map(|p| (p.bit / 8) as usize).collect();
            // I bit in più oltre $PnR non sono dati (FCS 3.1): si tolgono con una maschera.
            let maschere: Vec<u64> = parametri
                .iter()
                .map(|p| {
                    let pieno = if p.bit >= 64 { u64::MAX } else { (1u64 << p.bit) - 1 };
                    if p.range >= 1.0 && p.range <= pieno as f64 {
                        let r = p.range.ceil() as u64;
                        let pot = r.next_power_of_two();
                        (pot.saturating_sub(1)).min(pieno)
                    } else {
                        pieno
                    }
                })
                .collect();
            let mut a = 0;
            for _ in 0..eventi {
                for p in 0..np {
                    let w = larg[p];
                    let x = &dati_b[a..a + w];
                    a += w;
                    let mut v: u64 = 0;
                    if piccolo {
                        for (j, &c) in x.iter().enumerate() {
                            v |= (c as u64) << (8 * j);
                        }
                    } else {
                        for &c in x {
                            v = (v << 8) | c as u64;
                        }
                    }
                    v &= maschere[p];
                    let par = &parametri[p];
                    let f = if scala && par.decadi > 0.0 && par.range > 0.0 { par.zero_log * 10f64.powf(par.decadi * v as f64 / par.range) } else { v as f64 };
                    dati.push(f as f32);
                }
            }
        }
        _ => {
            // ASCII: valori a larghezza fissa ($PnB caratteri) o separati da spazi/virgole se $PnB è «*».
            let s = String::from_utf8_lossy(dati_b);
            let fissi = parametri.iter().all(|p| p.bit > 0);
            let mut vals: Vec<f32> = Vec::new();
            if fissi {
                let tutto: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
                let w: usize = parametri.iter().map(|p| p.bit as usize).sum();
                let n = if w > 0 { tutto.len() / w } else { 0 };
                let n = if eventi > 0 { n.min(eventi) } else { n };
                let mut a = 0;
                for _ in 0..n {
                    for p in &parametri {
                        let t = std::str::from_utf8(&tutto[a..a + p.bit as usize]).unwrap_or("0");
                        a += p.bit as usize;
                        vals.push(t.trim().parse::<f64>().unwrap_or(0.0) as f32);
                    }
                }
            } else {
                vals = s.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty()).map(|t| t.parse::<f64>().unwrap_or(0.0) as f32).collect();
            }
            eventi = vals.len() / np;
            vals.truncate(eventi * np);
            dati = vals;
        }
    }
    let compensazione = matrice(&k, &parametri);
    let insiemi = {
        let mut n = 1;
        let mut prossimo = k.num("$NEXTDATA").unwrap_or(0.0) as usize;
        let mut visti = 0;
        // Con l'aritmetica controllata: un $NEXTDATA enorme (1e30) faceva il giro dei numeri e il taglio
        // del file cadeva fuori (panic).
        while prossimo > 0 && prossimo.checked_add(58).is_some_and(|f| f < b.len()) && visti < 1000 {
            n += 1;
            visti += 1;
            let sub = &b[prossimo..];
            let (Some(a), Some(z)) = (numero_header(sub, 10), numero_header(sub, 18)) else { break };
            let (Some(a), Some(z)) = (prossimo.checked_add(a as usize), prossimo.checked_add(z as usize)) else { break };
            if z >= b.len() || z <= a {
                break;
            }
            let Ok((_, c)) = coppie(&b[a..=z]) else { break };
            let kk = Chiavi::nuove(&c);
            let p2 = kk.num("$NEXTDATA").unwrap_or(0.0) as usize;
            if p2 == 0 {
                break;
            }
            let Some(p) = prossimo.checked_add(p2) else { break };
            prossimo = p;
        }
        n
    };
    let grezzo = grezzo.then(|| Grezzo { chiavi: chiavi.clone(), dati: dati_b[..(if tipo == "A" { dati_b.len() } else { (eventi * larghezza).min(dati_b.len()) })].to_vec(), delim });
    let mut f = Fcs { versione, parametri, dati, eventi, chiavi, compensazione, insiemi, compensato: false, massimi: Vec::new() };
    f.calcola_massimi();
    Ok((f, grezzo))
}

/// La matrice di compensazione: $SPILLOVER (3.1), SPILL o $SPILL (FACSDiva), $COMP (2.0).
fn matrice(k: &Chiavi, par: &[Parametro]) -> Option<Compensazione> {
    for chiave in ["$SPILLOVER", "SPILL", "$SPILL", "SPILLOVER", "$COMP", "COMP"] {
        let Some(v) = k.get(chiave) else { continue };
        let parti: Vec<&str> = v.split(',').map(|s| s.trim()).collect();
        let Some(n) = parti.first().and_then(|s| s.parse::<usize>().ok()) else { continue };
        // Conti controllati: un n enorme faceva il giro dei numeri e passava il controllo.
        if n == 0 || n.checked_mul(n).and_then(|q| q.checked_add(n)).and_then(|q| q.checked_add(1)).is_none_or(|t| parti.len() < t) {
            continue;
        }
        let nomi = &parti[1..1 + n];
        let mut idx = Vec::with_capacity(n);
        for nm in nomi {
            // I nomi della matrice sono quelli di $PnN; qualche programma usa $PnS, o il numero del parametro.
            let i = par.iter().position(|p| p.nome == *nm).or_else(|| par.iter().position(|p| p.marcatore == *nm)).or_else(|| par.iter().position(|p| p.nome.eq_ignore_ascii_case(nm))).or_else(|| nm.parse::<usize>().ok().filter(|&j| j >= 1 && j <= par.len()).map(|j| j - 1));
            match i {
                Some(i) => idx.push(i),
                None => break,
            }
        }
        if idx.len() != n {
            continue;
        }
        let m: Vec<f64> = parti[1 + n..1 + n + n * n].iter().map(|s| s.parse::<f64>().unwrap_or(0.0)).collect();
        // Una matrice identità non compensa niente.
        let identita = (0..n).all(|r| (0..n).all(|c| (m[r * n + c] - if r == c { 1.0 } else { 0.0 }).abs() < 1e-12));
        if identita {
            return None;
        }
        return Some(Compensazione { chiave: chiave.to_string(), parametri: idx, matrice: m });
    }
    None
}

/// L'inversa di una matrice n×n (Gauss-Jordan con pivot). `None` se non si inverte.
pub fn inversa(m: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut a = m.to_vec();
    let mut inv: Vec<f64> = (0..n * n).map(|i| if i / n == i % n { 1.0 } else { 0.0 }).collect();
    for c in 0..n {
        let p = (c..n).max_by(|&x, &y| a[x * n + c].abs().partial_cmp(&a[y * n + c].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        if a[p * n + c].abs() < 1e-12 {
            return None;
        }
        if p != c {
            for j in 0..n {
                a.swap(p * n + j, c * n + j);
                inv.swap(p * n + j, c * n + j);
            }
        }
        let d = a[c * n + c];
        for j in 0..n {
            a[c * n + j] /= d;
            inv[c * n + j] /= d;
        }
        for r in 0..n {
            if r != c {
                let f = a[r * n + c];
                if f != 0.0 {
                    for j in 0..n {
                        a[r * n + j] -= f * a[c * n + j];
                        inv[r * n + j] -= f * inv[c * n + j];
                    }
                }
            }
        }
    }
    Some(inv)
}

impl Fcs {
    pub fn np(&self) -> usize {
        self.parametri.len()
    }

    /// Il valore del parametro `p` dell'evento `e`.
    #[inline]
    pub fn v(&self, e: usize, p: usize) -> f32 {
        self.dati[e * self.parametri.len() + p]
    }

    /// Una chiave del TEXT (senza badare a maiuscole e minuscole).
    pub fn chiave(&self, k: &str) -> Option<&str> {
        self.chiavi.iter().find(|(a, _)| a.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str())
    }

    /// Il citometro, come lo scrive il file ($CYT), e il programma.
    pub fn citometro(&self) -> String {
        self.chiave("$CYT").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_default()
    }

    /// Applica la matrice di compensazione: i valori dei canali della matrice diventano `grezzi × S⁻¹`.
    pub fn compensa(&mut self) -> Result<(), String> {
        let Some(c) = self.compensazione.clone() else { return Ok(()) };
        if self.compensato {
            return Ok(());
        }
        let n = c.parametri.len();
        let inv = inversa(&c.matrice, n).ok_or_else(|| errore("La matrice di compensazione del file non si può invertire."))?;
        let np = self.np();
        let mut riga = vec![0f64; n];
        for e in 0..self.eventi {
            let base = e * np;
            for (j, &p) in c.parametri.iter().enumerate() {
                riga[j] = self.dati[base + p] as f64;
            }
            for (col, &p) in c.parametri.iter().enumerate() {
                let mut s = 0.0;
                for (r, &x) in riga.iter().enumerate() {
                    s += x * inv[r * n + col];
                }
                self.dati[base + p] = s as f32;
            }
        }
        self.compensato = true;
        self.calcola_massimi();
        Ok(())
    }

    /// Rifà `massimi` (dopo la lettura e dopo la compensazione), in una passata sola sui dati.
    pub fn calcola_massimi(&mut self) {
        let np = self.np();
        let mut m = vec![0.0f64; np];
        if np > 0 {
            for riga in self.dati.chunks_exact(np).take(self.eventi) {
                // Un valore infinito (un float rovinato) farebbe l'asse infinito: si salta.
                for (x, &v) in m.iter_mut().zip(riga) {
                    if v.is_finite() {
                        *x = x.max(v as f64);
                    }
                }
            }
        }
        self.massimi = m;
    }
}

/// Le chiavi che possono dire di chi è il campione o chi l'ha misurato: nella copia anonima si tolgono.
pub fn chiave_personale(k: &str) -> bool {
    let u = k.to_ascii_uppercase();
    const VIA: &[&str] = &["$SRC", "$FIL", "$PROJ", "$OP", "$SMNO", "$COM", "$EXP", "$INST", "$LAST_MODIFIER", "$PLATENAME", "$PLATEID", "$WELLID", "$CELLS"];
    if VIA.contains(&u.as_str()) {
        return true;
    }
    if u.starts_with('$') {
        return false;
    }
    ["PATIENT", "PAZIENTE", "SUBJECT", "DONOR", "BIRTH", "DOB", "USER", "OPERATOR", "NAME", "OWNER", "PHYSICIAN", "DOCTOR", "MRN", "CASE", "ACCESSION", "COMMENT", "FILENAME", "GUID", "HOSPITAL", "INSTITUTION", "PATH", "TUBE", "SPECIMEN", "SAMPLE", "EXPERIMENT"].iter().any(|w| u.contains(w))
}

/// Riscrive un FCS 3.1 con le chiavi `chiavi` e gli stessi byte dei dati (nessun valore cambia).
pub fn scrivi(chiavi: &[(String, String)], dati: &[u8]) -> Vec<u8> {
    let delim = b'|';
    // Le chiavi degli indirizzi si rifanno; le altre restano.
    let tieni: Vec<&(String, String)> = chiavi.iter().filter(|(k, _)| !matches!(k.to_ascii_uppercase().as_str(), "$BEGINDATA" | "$ENDDATA" | "$BEGINANALYSIS" | "$ENDANALYSIS" | "$BEGINSTEXT" | "$ENDSTEXT" | "$NEXTDATA")).collect();
    let esc = |s: &str| -> String { s.replace('|', "||") };
    let mut corpo = String::new();
    for (k, v) in &tieni {
        // Un valore vuoto non è permesso: diventa uno spazio.
        let v = if v.is_empty() { " ".to_string() } else { esc(v) };
        corpo.push('|');
        corpo.push_str(&esc(k));
        corpo.push('|');
        corpo.push_str(&v);
    }
    // Gli indirizzi dipendono dalla lunghezza del TEXT, che dipende dagli indirizzi: si scrivono a 20 cifre.
    let t0 = 58usize;
    let fisso = |n: usize| format!("{n:020}");
    let coda_len = format!("|$BEGINDATA|{}|$ENDDATA|{}|$BEGINANALYSIS|0|$ENDANALYSIS|0|$BEGINSTEXT|0|$ENDSTEXT|0|$NEXTDATA|0|", fisso(0), fisso(0)).len();
    let t1 = t0 + corpo.len() + coda_len - 1;
    let d0 = t1 + 1;
    let d1 = if dati.is_empty() { d0 } else { d0 + dati.len() - 1 };
    corpo.push_str(&format!("|$BEGINDATA|{}|$ENDDATA|{}|$BEGINANALYSIS|0|$ENDANALYSIS|0|$BEGINSTEXT|0|$ENDSTEXT|0|$NEXTDATA|0|", fisso(d0), fisso(d1)));
    let h = |n: usize| if n > 99_999_999 { format!("{:>8}", 0) } else { format!("{n:>8}") };
    let mut out = Vec::with_capacity(d1 + 16);
    out.extend_from_slice(b"FCS3.1    ");
    out.extend_from_slice(h(t0).as_bytes());
    out.extend_from_slice(h(t1).as_bytes());
    out.extend_from_slice(h(d0).as_bytes());
    out.extend_from_slice(h(d1).as_bytes());
    out.extend_from_slice(format!("{:>8}{:>8}", 0, 0).as_bytes());
    debug_assert_eq!(out.len(), 58);
    let _ = delim;
    out.extend_from_slice(corpo.as_bytes());
    out.extend_from_slice(dati);
    out
}

/// La copia del file senza le chiavi personali: dati identici, TEXT ripulito. Ritorna anche quali chiavi ha tolto.
pub fn copia_anonima(b: &[u8]) -> Result<(Vec<u8>, Vec<String>), String> {
    let (f, g) = leggi_grezzo(b)?;
    let mut tolte = Vec::new();
    let mut chiavi = Vec::new();
    for (k, v) in &g.chiavi {
        if chiave_personale(k) && !v.trim().is_empty() {
            tolte.push(k.clone());
            continue;
        }
        chiavi.push((k.clone(), v.clone()));
    }
    // $TOT deve dire gli eventi davvero scritti.
    for (k, v) in chiavi.iter_mut() {
        if k.eq_ignore_ascii_case("$TOT") {
            *v = f.eventi.to_string();
        }
    }
    Ok((scrivi(&chiavi, &g.dati), tolte))
}

#[cfg(test)]
pub(crate) mod prove_finte {
    use super::*;

    /// Un FCS 3.1 piccolo fatto a mano: 3 parametri in virgola mobile, 4 eventi, una matrice.
    pub fn finto() -> Vec<u8> {
        let mut chiavi: Vec<(String, String)> = vec![
            ("$BYTEORD".into(), "1,2,3,4".into()),
            ("$DATATYPE".into(), "F".into()),
            ("$MODE".into(), "L".into()),
            ("$NEXTDATA".into(), "0".into()),
            ("$PAR".into(), "3".into()),
            ("$TOT".into(), "4".into()),
            ("$CYT".into(), "Prova".into()),
            ("$SRC".into(), "Mario Rossi".into()),
            ("PATIENT ID".into(), "12345".into()),
            ("$SPILLOVER".into(), "2,FL1-A,FL2-A,1,0.1,0.2,1".into()),
        ];
        for (i, n) in ["FSC-A", "FL1-A", "FL2-A"].iter().enumerate() {
            chiavi.push((format!("$P{}N", i + 1), n.to_string()));
            chiavi.push((format!("$P{}B", i + 1), "32".into()));
            chiavi.push((format!("$P{}R", i + 1), "262144".into()));
            chiavi.push((format!("$P{}E", i + 1), "0,0".into()));
        }
        chiavi.push(("$P2S".into(), "CD3".into()));
        let vals: [[f32; 3]; 4] = [[100.0, 1000.0, 200.0], [200.0, 10.0, 5000.0], [300.0, 0.0, 0.0], [400.0, 50.0, 60.0]];
        let mut d = Vec::new();
        for r in vals {
            for v in r {
                d.extend_from_slice(&v.to_le_bytes());
            }
        }
        scrivi(&chiavi, &d)
    }
}

#[cfg(test)]
mod prove {
    use super::prove_finte::finto;
    use super::*;

    #[test]
    fn legge_il_file_scritto() {
        let b = finto();
        let f = leggi_byte(&b).unwrap();
        assert_eq!(f.versione, "FCS3.1");
        assert_eq!(f.eventi, 4);
        assert_eq!(f.np(), 3);
        assert_eq!(f.parametri[1].etichetta(), "FL1-A · CD3");
        assert_eq!(f.v(1, 2), 5000.0);
        assert!(f.parametri[0].lineare());
        assert!(!f.parametri[1].lineare());
        assert_eq!(f.citometro(), "Prova");
        assert_eq!(f.compensazione.as_ref().unwrap().parametri, vec![1, 2]);
    }

    #[test]
    fn compensa_come_spillover_inversa() {
        let mut f = leggi_byte(&finto()).unwrap();
        f.compensa().unwrap();
        // Riga 0: [1000, 200] × inv([[1, .1], [.2, 1]]).
        let det = 1.0 - 0.1 * 0.2;
        let a = (1000.0 * 1.0 + 200.0 * -0.2) / det;
        let b = (1000.0 * -0.1 + 200.0 * 1.0) / det;
        assert!((f.v(0, 1) as f64 - a).abs() < 1e-3, "{}", f.v(0, 1));
        assert!((f.v(0, 2) as f64 - b).abs() < 1e-3, "{}", f.v(0, 2));
        // FSC non è nella matrice e non cambia.
        assert_eq!(f.v(0, 0), 100.0);
    }

    #[test]
    fn un_archivio_al_posto_del_text_supplementare_non_entra_nella_copia() {
        // Come i CyFlow Cube: $BEGINSTEXT punta a uno zip dopo i dati (con dentro un NUL e un «/»).
        let testa_len = 58;
        let text = |s0: usize, s1: usize| format!("/$PAR/1/$TOT/2/$DATATYPE/I/$MODE/L/$BYTEORD/1,2/$P1N/FSC/$P1B/16/$P1R/1024/$BEGINSTEXT/{s0:05}/$ENDSTEXT/{s1:05}/");
        let tl = text(0, 0).len();
        let (t0, t1) = (testa_len, testa_len + tl - 1);
        let (d0, d1) = (t1 + 1, t1 + 4);
        let zip: &[u8] = b"PK\x03\x04\x00\x01/OPERATORE/Mario Rossi/\x00\xff\xfe";
        let (s0, s1) = (d1 + 1, d1 + zip.len());
        let mut b = format!("FCS3.1    {t0:>8}{t1:>8}{d0:>8}{d1:>8}{:>8}{:>8}", 0, 0).into_bytes();
        b.extend_from_slice(text(s0, s1).as_bytes());
        b.extend_from_slice(&[1, 0, 2, 0]);
        b.extend_from_slice(zip);
        let f = leggi_byte(&b).unwrap();
        assert_eq!(f.eventi, 2);
        let (copia, _) = copia_anonima(&b).unwrap();
        assert!(!copia.windows(5).any(|w| w == b"Mario") && !copia.contains(&0xff), "lo zip è finito nel TEXT della copia");
        let g = leggi_byte(&copia).unwrap();
        assert_eq!((g.eventi, g.v(1, 0)), (2, 2.0));
    }

    #[test]
    fn la_copia_anonima_toglie_le_chiavi_personali() {
        let (b, tolte) = copia_anonima(&finto()).unwrap();
        assert!(tolte.contains(&"$SRC".to_string()) && tolte.contains(&"PATIENT ID".to_string()), "{tolte:?}");
        let f = leggi_byte(&b).unwrap();
        assert!(f.chiave("$SRC").is_none() && f.chiave("PATIENT ID").is_none());
        let g = leggi_byte(&finto()).unwrap();
        assert_eq!(f.dati, g.dati);
        assert_eq!(f.chiave("$CYT"), Some("Prova"));
    }

    #[test]
    fn separatore_raddoppiato() {
        let (_, c) = coppie(b"/$A/uno//due/$B/tre/").unwrap();
        assert_eq!(c, vec![("$A".to_string(), "uno/due".to_string()), ("$B".to_string(), "tre".to_string())]);
    }

    fn chiavi_base(tipo: &str, np: usize, tot: &str, b: &str) -> Vec<(String, String)> {
        let mut c: Vec<(String, String)> = vec![
            ("$BYTEORD".into(), "1,2,3,4".into()),
            ("$DATATYPE".into(), tipo.into()),
            ("$MODE".into(), "L".into()),
            ("$PAR".into(), np.to_string()),
            ("$TOT".into(), tot.into()),
        ];
        for i in 1..=np {
            c.push((format!("$P{i}N"), format!("P{i}")));
            c.push((format!("$P{i}B"), b.into()));
            c.push((format!("$P{i}R"), "1024".into()));
        }
        c
    }

    #[test]
    fn ascii_con_asterisco_e_tot_enorme() {
        // «$PnB = *»: valori separati; prima valeva 16 caratteri a testa e i dati uscivano a zero.
        let f = leggi_byte(&scrivi(&chiavi_base("A", 2, "2", "*"), b"1,2 3,4")).unwrap();
        assert_eq!((f.eventi, f.v(1, 1)), (2, 4.0));
        // Un $TOT da mille miliardi in ASCII chiedeva terabyte di memoria prima di contare i valori.
        let f = leggi_byte(&scrivi(&chiavi_base("A", 2, "1000000000000", "*"), b"1,2 3,4")).unwrap();
        assert_eq!(f.eventi, 2);
    }

    #[test]
    fn nextdata_enorme_non_fa_cadere() {
        let mut c = chiavi_base("F", 1, "2", "32");
        c.push(("$NEXTDATA".into(), "1e30".into()));
        let d: Vec<u8> = [1.0f32, 2.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(leggi_byte(&scrivi(&c, &d)).unwrap().eventi, 2);
    }

    #[test]
    fn asse_con_valori_infiniti() {
        use crate::citometria::{Asse, Scala};
        // $PnR «inf» e un evento infinito: le tacche crescevano senza fine fino a finire la memoria.
        let mut c = chiavi_base("F", 2, "3", "32");
        c.retain(|(k, _)| k != "$P1R" && k != "$P2R");
        c.push(("$P1R".into(), "inf".into()));
        c.push(("$P2R".into(), "inf".into()));
        let d: Vec<u8> = [10.0f32, 5.0, f32::INFINITY, f32::INFINITY, 300.0, 7.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let f = leggi_byte(&scrivi(&c, &d)).unwrap();
        for p in 0..2 {
            for sc in [Scala::Logaritmica, Scala::Biesponenziale] {
                let a = Asse::per(&f, p, sc);
                assert!(a.max.is_finite() && a.max >= 300.0 * (p == 0) as u8 as f64, "{a:?}");
                assert!(a.tacche().len() < 60, "{a:?}");
            }
        }
        // Anche un asse costruito a mano con estremi assurdi resta finito.
        for max in [f64::INFINITY, f64::MAX, 1e300] {
            for (lineare, bi) in [(true, false), (false, false), (false, true)] {
                assert!(Asse { lineare, bi, max, min_log: 1.0 }.tacche().len() < 700);
            }
        }
    }

    #[test]
    fn interi_con_scala_log() {
        // Un parametro intero a 16 bit con 4 decadi su 1024 canali: il canale 512 vale 10^2 = 100.
        let chiavi: Vec<(String, String)> = vec![
            ("$BYTEORD".into(), "4,3,2,1".into()),
            ("$DATATYPE".into(), "I".into()),
            ("$MODE".into(), "L".into()),
            ("$PAR".into(), "1".into()),
            ("$TOT".into(), "2".into()),
            ("$P1N".into(), "FL1-H".into()),
            ("$P1B".into(), "16".into()),
            ("$P1R".into(), "1024".into()),
            ("$P1E".into(), "4,0".into()),
        ];
        let d = [0x02u8, 0x00, 0xFC, 0x00]; // 512 e 0xFC00 & 1023 = 0
        let b = scrivi(&chiavi, &d);
        let f = leggi_byte(&b).unwrap();
        assert!((f.v(0, 0) - 100.0).abs() < 1e-3, "{}", f.v(0, 0));
        assert!((f.v(1, 0) - 1.0).abs() < 1e-6);
        let c = leggi_canali(&b).unwrap();
        assert_eq!(c.v(0, 0), 512.0);
    }
}
