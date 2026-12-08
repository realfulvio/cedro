//! Il lettore dei file ABIF (.ab1, .abi, .fsa) dei sequenziatori Applied Biosystems.
//!
//! Il file ha un indice di voci: ognuna ha un nome di quattro lettere, un numero, un tipo e dove sta.
//! Le basi sono in PBAS, la qualità in PCON, i picchi in PLOC (il 2 è la versione rivista dal
//! basecaller, l'1 quella originale), le tracce analizzate in DATA9–12 nell'ordine scritto in FWO_.

use super::Sanger;

struct Voce {
    nome: [u8; 4],
    numero: i32,
    tipo: i16,
    quanti: i32,
    misura: i32,
    dati: usize,
}

fn be16(b: &[u8], a: usize) -> Option<i16> {
    Some(i16::from_be_bytes([*b.get(a)?, *b.get(a + 1)?]))
}

fn be32(b: &[u8], a: usize) -> Option<i32> {
    Some(i32::from_be_bytes([*b.get(a)?, *b.get(a + 1)?, *b.get(a + 2)?, *b.get(a + 3)?]))
}

fn rotto() -> String {
    crate::i18n::tr_string("Il file AB1 è rovinato.")
}

fn voce(b: &[u8], a: usize) -> Option<Voce> {
    let nome = [*b.get(a)?, *b.get(a + 1)?, *b.get(a + 2)?, *b.get(a + 3)?];
    let numero = be32(b, a + 4)?;
    let tipo = be16(b, a + 8)?;
    let quanti = be32(b, a + 12)?;
    let misura = be32(b, a + 16)?;
    // Fino a 4 byte i dati stanno dentro la voce, al posto dell'indirizzo.
    let dati = if misura <= 4 { a + 20 } else { be32(b, a + 20)? as u32 as usize };
    Some(Voce { nome, numero, tipo, quanti, misura, dati })
}

struct Indice<'a> {
    b: &'a [u8],
    voci: Vec<Voce>,
}

impl<'a> Indice<'a> {
    fn trova(&self, nome: &[u8; 4], numero: i32) -> Option<&Voce> {
        self.voci.iter().find(|v| &v.nome == nome && v.numero == numero)
    }

    fn byte(&self, v: &Voce) -> Option<&'a [u8]> {
        let n = v.misura.max(0) as usize;
        self.b.get(v.dati..v.dati.checked_add(n)?)
    }

    fn testo(&self, nome: &[u8; 4], numero: i32) -> Option<String> {
        let v = self.trova(nome, numero)?;
        let b = self.byte(v)?;
        let t: &[u8] = match v.tipo {
            // pString: il primo byte è la lunghezza.
            18 => b.get(1..1 + (*b.first()? as usize).min(b.len().saturating_sub(1)))?,
            // cString: finisce con lo zero.
            19 => &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())],
            2 => &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())],
            _ => return None,
        };
        let s = match std::str::from_utf8(t) {
            Ok(s) => s.to_string(),
            Err(_) => t.iter().map(|&c| c as char).collect(),
        };
        Some(s.trim().to_string())
    }

    fn byte_grezzi(&self, nome: &[u8; 4], numero: i32) -> Option<Vec<u8>> {
        let v = self.trova(nome, numero)?;
        Some(self.byte(v)?.to_vec())
    }

    fn corti(&self, nome: &[u8; 4], numero: i32) -> Option<Vec<i16>> {
        let v = self.trova(nome, numero)?;
        if v.tipo != 4 {
            return None;
        }
        let b = self.byte(v)?;
        Some(b.chunks_exact(2).map(|c| i16::from_be_bytes([c[0], c[1]])).collect())
    }

    fn data(&self, nome: &[u8; 4], numero: i32) -> Option<String> {
        let v = self.trova(nome, numero)?;
        let b = self.byte(v)?;
        match v.tipo {
            10 if b.len() >= 4 => Some(format!("{:02}/{:02}/{}", b[3], b[2], i16::from_be_bytes([b[0], b[1]]))),
            11 if b.len() >= 3 => Some(format!("{:02}:{:02}:{:02}", b[0], b[1], b[2])),
            _ => None,
        }
    }
}

/// Legge un ABIF dai suoi byte.
pub fn leggi(b: &[u8]) -> Result<Sanger, String> {
    if !b.starts_with(b"ABIF") || b.len() < 34 {
        return Err(rotto());
    }
    let radice = voce(b, 6).ok_or_else(rotto)?;
    let n = radice.quanti.max(0) as usize;
    let inizio = be32(b, 6 + 20).ok_or_else(rotto)? as u32 as usize;
    // Ogni voce è 28 byte dentro il file: un numero di voci rovinato (due miliardi) chiedeva decine di GB
    // di memoria in un colpo solo e Cedro si chiudeva.
    if n > b.len().saturating_sub(inizio) / 28 {
        return Err(rotto());
    }
    let mut voci = Vec::with_capacity(n);
    for i in 0..n {
        match voce(b, inizio + i * 28) {
            Some(v) => voci.push(v),
            None => return Err(rotto()),
        }
    }
    let ix = Indice { b, voci };
    // Le basi riviste (2) se ci sono, altrimenti quelle originali (1).
    let basi = ix.byte_grezzi(b"PBAS", 2).or_else(|| ix.byte_grezzi(b"PBAS", 1)).unwrap_or_default();
    let (qualita, ha_qualita) = match ix.byte_grezzi(b"PCON", 2).or_else(|| ix.byte_grezzi(b"PCON", 1)) {
        // I basecaller vecchi scrivono PCON tutto a zero: non è qualità bassa, è qualità che manca.
        Some(q) => {
            let vera = q.iter().any(|&v| v > 0);
            (q, vera)
        }
        None => (vec![0; basi.len()], false),
    };
    let picchi: Vec<u32> = ix.corti(b"PLOC", 2).or_else(|| ix.corti(b"PLOC", 1)).unwrap_or_default().into_iter().map(|p| p.max(0) as u32).collect();
    // L'ordine delle tracce DATA9..12 (per esempio «GATC»).
    let ordine = ix.testo(b"FWO_", 1).or_else(|| ix.byte_grezzi(b"FWO_", 1).map(|v| String::from_utf8_lossy(&v).to_string())).unwrap_or_else(|| "GATC".into());
    let mut tracce: [Vec<u16>; 4] = Default::default();
    let primi = if ix.trova(b"DATA", 9).is_some() { 9 } else { 1 };
    for (k, c) in ordine.bytes().take(4).enumerate() {
        let Some(t) = ix.corti(b"DATA", primi + k as i32) else { continue };
        let i = match c.to_ascii_uppercase() {
            b'A' => 0,
            b'C' => 1,
            b'G' => 2,
            b'T' => 3,
            _ => continue,
        };
        tracce[i] = t.into_iter().map(|v| v.max(0) as u16).collect();
    }
    let campione = ix.testo(b"SMPL", 1).unwrap_or_default();
    let modello = ix.testo(b"MODL", 1).unwrap_or_default();
    let macchina = ix.testo(b"MCHN", 1).unwrap_or_default();
    let strumento = match (modello.is_empty(), macchina.is_empty()) {
        (false, false) if !macchina.contains(&modello) => format!("{modello} · {macchina}"),
        (false, _) => modello.clone(),
        (true, false) => macchina.clone(),
        _ => String::new(),
    };
    let data = match (ix.data(b"RUND", 1), ix.data(b"RUNT", 1)) {
        (Some(d), Some(t)) => format!("{d} {t}"),
        (Some(d), None) => d,
        _ => String::new(),
    };
    let basecaller = ix.testo(b"SPAC", 2).or_else(|| ix.testo(b"SVER", 2)).unwrap_or_default();
    let mut chiavi = Vec::new();
    let mut metti = |k: &str, v: Option<String>| {
        if let Some(v) = v.filter(|v| !v.is_empty()) {
            chiavi.push((k.to_string(), v));
        }
    };
    metti("Campione", Some(campione.clone()));
    metti("Pozzetto", ix.testo(b"TUBE", 1));
    metti("Capillare", ix.trova(b"LANE", 1).and_then(|v| ix.byte(v)).and_then(|b| be16(b, 0)).map(|n| n.to_string()));
    metti("Sequenziatore", Some(strumento.clone()));
    metti("Data della corsa", Some(data.clone()));
    metti("Polimero", ix.testo(b"SMLt", 1).or_else(|| ix.testo(b"phPY", 1)));
    metti("Tinte", ix.testo(b"DySN", 1));
    metti("File di mobilità", ix.testo(b"PDMF", 2).or_else(|| ix.testo(b"PDMF", 1)));
    metti("Basecaller", ix.testo(b"SVER", 2));
    metti("Protocollo", ix.testo(b"RPrN", 1));
    metti("Commento", ix.testo(b"CMNT", 1));
    metti("Ordine delle tracce", Some(ordine.clone()));
    Ok(Sanger { formato: "AB1".into(), basi, qualita, picchi, tracce, campione, strumento, data, basecaller, chiavi, ha_qualita })
}
