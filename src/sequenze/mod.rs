//! Cedro 4 Labs, «Leggi sequenze»: le corse di sequenziamento Sanger. Si leggono i file AB1/ABIF
//! (Applied Biosystems) e SCF (Staden), si guarda il cromatogramma con la qualità di ogni base, si
//! tagliano le estremità scadenti (algoritmo di Mott, come Biopython e i programmi dei sequenziatori)
//! e ne escono FASTA, FASTQ, testo, la qualità in Excel e il cromatogramma in PDF.

pub mod abif;
pub mod grafico;
pub mod scf;
pub mod uscite;

use std::path::Path;

/// Le quattro basi nell'ordine delle tracce.
pub const BASI: [u8; 4] = *b"ACGT";

/// Una corsa Sanger letta.
#[derive(Clone, Debug, Default)]
pub struct Sanger {
    /// «AB1» o «SCF».
    pub formato: String,
    /// Le basi lette (A, C, G, T, N e i codici IUPAC).
    pub basi: Vec<u8>,
    /// La qualità Phred di ogni base (0 se il file non la scrive).
    pub qualita: Vec<u8>,
    /// Dove sta il picco di ogni base nelle tracce.
    pub picchi: Vec<u32>,
    /// Le tracce di A, C, G, T.
    pub tracce: [Vec<u16>; 4],
    pub campione: String,
    /// Il sequenziatore (modello e nome).
    pub strumento: String,
    pub data: String,
    /// Il programma che ha letto le basi.
    pub basecaller: String,
    /// Le altre informazioni del file da mostrare.
    pub chiavi: Vec<(String, String)>,
    /// Il file ha la qualità delle basi.
    pub ha_qualita: bool,
}

/// Il file comincia come un AB1 o un SCF.
pub fn e_sanger(testa: &[u8]) -> bool {
    testa.starts_with(b"ABIF") || testa.starts_with(b".scf")
}

/// Legge un file AB1 o SCF.
pub fn leggi(path: &Path) -> Result<Sanger, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", crate::i18n::tr_string("Non riesco a leggere il file")))?;
    leggi_byte(&b)
}

pub fn leggi_byte(b: &[u8]) -> Result<Sanger, String> {
    if b.starts_with(b"ABIF") {
        abif::leggi(b)
    } else if b.starts_with(b".scf") {
        scf::leggi(b)
    } else {
        Err(crate::i18n::tr_string("Non è un file di sequenziamento AB1 o SCF."))
    }
}

/// La base complementare (anche per i codici IUPAC).
pub fn complementare(c: u8) -> u8 {
    match c {
        b'A' => b'T',
        b'T' | b'U' => b'A',
        b'C' => b'G',
        b'G' => b'C',
        b'R' => b'Y',
        b'Y' => b'R',
        b'K' => b'M',
        b'M' => b'K',
        b'B' => b'V',
        b'V' => b'B',
        b'D' => b'H',
        b'H' => b'D',
        b'a' => b't',
        b't' | b'u' => b'a',
        b'c' => b'g',
        b'g' => b'c',
        x => x,
    }
}

impl Sanger {
    pub fn len(&self) -> usize {
        self.basi.len()
    }

    pub fn is_empty(&self) -> bool {
        self.basi.is_empty()
    }

    /// La lunghezza delle tracce.
    pub fn campioni(&self) -> usize {
        self.tracce.iter().map(|t| t.len()).max().unwrap_or(0)
    }

    /// Il tratto buono secondo Mott: (inizio, fine esclusa). `soglia` è la probabilità d'errore
    /// accettata (0,01 = Q20). Come `_abi_trim` di Biopython, che segue i programmi Applied Biosystems.
    pub fn taglio(&self, soglia: f64) -> (usize, usize) {
        let n = self.qualita.len();
        if !self.ha_qualita || n <= 20 {
            return (0, self.basi.len());
        }
        let punti: Vec<f64> = self.qualita.iter().map(|&q| soglia - 10f64.powf(q as f64 / -10.0)).collect();
        let mut cumul = vec![0.0f64];
        let mut inizio = 0;
        let mut partito = false;
        for (i, &p) in punti.iter().enumerate().skip(1) {
            let s = cumul[cumul.len() - 1] + p;
            if s < 0.0 {
                cumul.push(0.0);
            } else {
                cumul.push(s);
                if !partito {
                    inizio = i;
                    partito = true;
                }
            }
        }
        // Il primo massimo, come `list.index(max(...))`.
        let mut fine = 0;
        let mut best = f64::MIN;
        for (i, &c) in cumul.iter().enumerate() {
            if c > best {
                best = c;
                fine = i;
            }
        }
        if fine <= inizio {
            return (0, 0);
        }
        (inizio, fine)
    }

    /// Il complemento inverso: basi, qualità, picchi e tracce.
    pub fn complemento_inverso(&self) -> Sanger {
        let mut s = self.clone();
        s.basi = self.basi.iter().rev().map(|&c| complementare(c)).collect();
        s.qualita = self.qualita.iter().rev().copied().collect();
        let n = self.campioni() as u32;
        s.picchi = self.picchi.iter().rev().map(|&p| n.saturating_sub(1).saturating_sub(p)).collect();
        // A ↔ T, C ↔ G, e le tracce al contrario.
        let rev = |t: &Vec<u16>| -> Vec<u16> { t.iter().rev().copied().collect() };
        s.tracce = [rev(&self.tracce[3]), rev(&self.tracce[2]), rev(&self.tracce[1]), rev(&self.tracce[0])];
        s
    }

    /// Un pezzo della corsa (le basi da `a` a `b`, le tracce restano intere).
    pub fn pezzo(&self, a: usize, b: usize) -> Sanger {
        let mut s = self.clone();
        let b = b.min(self.basi.len());
        let a = a.min(b);
        s.basi = self.basi[a..b].to_vec();
        s.qualita = self.qualita.get(a..b.min(self.qualita.len())).map(|v| v.to_vec()).unwrap_or_default();
        s.picchi = self.picchi.get(a..b.min(self.picchi.len())).map(|v| v.to_vec()).unwrap_or_default();
        s
    }

    /// La qualità media.
    pub fn qualita_media(&self, a: usize, b: usize) -> f64 {
        let q = &self.qualita[a.min(self.qualita.len())..b.min(self.qualita.len())];
        if q.is_empty() {
            return 0.0;
        }
        q.iter().map(|&x| x as f64).sum::<f64>() / q.len() as f64
    }

    /// Le basi sotto `q`.
    pub fn sotto(&self, q: u8) -> usize {
        self.qualita.iter().filter(|&&x| x < q).count()
    }
}

/// Le scelte di chi converte una corsa.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "android-worker", derive(serde::Serialize, serde::Deserialize))]
pub struct Scelte {
    pub fasta: bool,
    pub fastq: bool,
    pub pdf: bool,
    pub testo: bool,
    pub excel: bool,
    /// La prima pagina del cromatogramma in PNG (il telefono la offre al posto del PDF).
    pub png: bool,
    /// Taglia le estremità sotto Q20.
    pub taglia: bool,
    pub inverso: bool,
}

impl Default for Scelte {
    fn default() -> Scelte {
        Scelte { fasta: true, fastq: false, pdf: false, testo: false, excel: false, png: false, taglia: true, inverso: false }
    }
}

/// La probabilità d'errore di Q20.
pub const SOGLIA_Q20: f64 = 0.01;

/// La corsa come esce: tagliata e girata come chiedono le scelte. Ritorna anche dove comincia il pezzo nella corsa intera.
pub fn prepara(s: &Sanger, sc: &Scelte) -> (Sanger, usize) {
    let (a, b) = if sc.taglia { s.taglio(SOGLIA_Q20) } else { (0, s.len()) };
    let p = s.pezzo(a, b);
    if sc.inverso {
        (p.complemento_inverso(), a)
    } else {
        (p, a)
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn ab1_con_indice_enorme_non_chiude_cedro() {
        // Un indice che promette due miliardi di voci in un file di 200 byte: prima Cedro chiedeva
        // 64 GB di memoria in un colpo e si chiudeva.
        let mut b = vec![0u8; 200];
        b[..4].copy_from_slice(b"ABIF");
        b[6..10].copy_from_slice(b"tdir");
        b[18..22].copy_from_slice(&0x7FFF_FFFFi32.to_be_bytes());
        b[22..26].copy_from_slice(&(0x7FFF_FFFFi32).to_be_bytes());
        b[26..30].copy_from_slice(&128i32.to_be_bytes());
        assert!(leggi_byte(&b).is_err());
    }

    #[test]
    fn complemento_inverso() {
        let s = Sanger { basi: b"AACGTN".to_vec(), qualita: vec![1, 2, 3, 4, 5, 6], picchi: vec![0, 1, 2, 3, 4, 5], tracce: [vec![0; 6], vec![1; 6], vec![2; 6], vec![3; 6]], ha_qualita: true, ..Default::default() };
        let r = s.complemento_inverso();
        assert_eq!(r.basi, b"NACGTT");
        assert_eq!(r.qualita, vec![6, 5, 4, 3, 2, 1]);
        assert_eq!(r.tracce[0][0], 3);
        assert_eq!(r.picchi, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn taglio_di_mott() {
        let mut q = vec![5u8; 10];
        q.extend(vec![40u8; 50]);
        q.extend(vec![4u8; 15]);
        let s = Sanger { basi: vec![b'A'; q.len()], qualita: q, ha_qualita: true, ..Default::default() };
        let (a, b) = s.taglio(0.05);
        // Come Biopython: la fine è l'indice del massimo, escluso.
        assert_eq!((a, b), (10, 59));
    }
}
