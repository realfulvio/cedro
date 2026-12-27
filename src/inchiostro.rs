//! Il poco inchiostro colorato di una scansione in bianco e nero: una firma blu, una sigla, un timbro rosso.
//!
//! Comprimi PDF porta a un bit le pagine di solo testo. Una firma piccola copre meno di un centesimo della pagina, e così
//! diventava nera anche lei. Qui si cerca dove l'inchiostro è colorato davvero, e la pagina si riscrive con una tavolozza
//! di sedici colori: bianco, nero e le tinte di quell'inchiostro. Il testo resta nitido come a un bit e pesa quasi uguale.

/// Differenza fra i canali oltre la quale un punto è di sicuro colorato, non un'ombra o la grana dello scanner.
const TINTA: f32 = 34.0;
/// La stessa, più bassa, per colorare i bordi sfumati di un segno già trovato.
const TINTA_BORDO: f32 = 20.0;
/// Millimetri quadrati di colore che bastano: una sigla a biro ne copre una decina, una spunta quattro o cinque.
const AREA: f32 = 1.5;

/// Una pagina a sedici colori: due punti per byte, righe allineate al byte.
pub struct Pagina {
    pub punti: Vec<u8>,
    /// Sedici colori RGB: il primo è il bianco, il secondo il nero.
    pub tavolozza: Vec<u8>,
}

/// Dove c'è inchiostro colorato, a quadretti.
pub struct Colorato {
    /// Quanto schiarire ogni canale perché la carta diventi bianca.
    carta: [f32; 3],
    lato: usize,
    colonne: usize,
    quadretti: Vec<bool>,
    misure: (usize, usize),
}

fn schiarito(p: &[u8], carta: &[f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|c| (p[c] as f32 * carta[c]).min(255.0))
}

fn luce(p: &[f32; 3]) -> f32 {
    p[0] * 0.3 + p[1] * 0.6 + p[2] * 0.1
}

fn tinta(p: &[f32; 3]) -> f32 {
    p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2])
}

/// Inchiostro nero: scuro, e senza una tinta che si veda (una biro blu scura invece ce l'ha).
fn nero(p: &[f32; 3]) -> bool {
    let buio = 255.0 - luce(p);
    buio > 90.0 && tinta(p) < buio * 0.15
}

/// Cerca l'inchiostro colorato in una scansione RGB larga `w` e alta `h`, con `dpi` punti per pollice.
/// `None` se non ce n'è: la pagina può andare a un bit senza perdere niente.
pub fn cerca(px: &[u8], (w, h): (usize, usize), dpi: f32) -> Option<Colorato> {
    // Il bianco è quello della carta: una pagina ingiallita non è una pagina colorata.
    let (mut somma, mut chiari) = ([0u64; 3], 0u64);
    for p in px.chunks_exact(3).step_by(7) {
        if p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32 >= 2000 {
            chiari += 1;
            (0..3).for_each(|c| somma[c] += p[c] as u64);
        }
    }
    let carta = if chiari == 0 { [1.0; 3] } else { somma.map(|s| 255.0 * chiari as f32 / s.max(1) as f32) };
    // Quadretti di 5 mm; si guarda a finestre di due per due, sovrapposte, così una sigla non si spezza mai a metà.
    let lato = ((dpi * 5.0 / 25.4).round() as usize).max(8);
    let (colonne, righe) = (w.div_ceil(lato), h.div_ceil(lato));
    // Attorno alle lettere nere lo scanner lascia aloni rossi e azzurri: un punto conta solo se è lontano dal nero.
    let alone = ((dpi * 0.25 / 25.4).round() as usize).max(2);
    let vicino_al_nero = |x: usize, y: usize| {
        (y.saturating_sub(alone)..=(y + alone).min(h - 1)).any(|j| {
            let (da, a) = (x.saturating_sub(alone), (x + alone).min(w - 1));
            px[(j * w + da) * 3..(j * w + a + 1) * 3].chunks_exact(3).any(|q| nero(&schiarito(q, &carta)))
        })
    };
    // Per ogni quadretto: quanti punti colorati, la somma delle tinte e quella delle loro forze.
    let mut conti = vec![(0u32, [0f32; 3], 0f32); colonne * righe];
    for (y, riga) in px.chunks_exact(w * 3).enumerate().take(h) {
        for (x, p) in riga.chunks_exact(3).enumerate() {
            let q = schiarito(p, &carta);
            if tinta(&q) > TINTA && !vicino_al_nero(x, y) {
                let media = (q[0] + q[1] + q[2]) / 3.0;
                let v = q.map(|c| c - media);
                let c = &mut conti[y / lato * colonne + x / lato];
                c.0 += 1;
                (0..3).for_each(|k| c.1[k] += v[k]);
                c.2 += (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            }
        }
    }
    let bastano = AREA * (dpi / 25.4).powi(2);
    let mut quadretti = vec![false; colonne * righe];
    let mut trovato = false;
    for r in 0..righe {
        for c in 0..colonne {
            let (mut n, mut v, mut forza) = (0, [0f32; 3], 0f32);
            for (j, i) in [(r, c), (r, c + 1), (r + 1, c), (r + 1, c + 1)] {
                if j < righe && i < colonne {
                    let q = &conti[j * colonne + i];
                    n += q.0;
                    (0..3).for_each(|k| v[k] += q.1[k]);
                    forza += q.2;
                }
            }
            // Gli aloni hanno tinte opposte dai due lati della lettera e si annullano; una firma tira tutta da una parte.
            if n as f32 >= bastano && (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() >= forza * 0.4 {
                trovato = true;
                // Un quadretto in più tutto attorno: le code sottili della firma stanno lì.
                for j in r.saturating_sub(1)..(r + 3).min(righe) {
                    quadretti[j * colonne + c.saturating_sub(1)..j * colonne + (c + 3).min(colonne)].fill(true);
                }
            }
        }
    }
    trovato.then_some(Colorato { carta, lato, colonne, quadretti, misure: (w, h) })
}

impl Colorato {
    /// La stessa pagina, già portata a `w`×`h` punti, a sedici colori.
    pub fn riscrivi(&self, px: &[u8], (w, h): (usize, usize)) -> Pagina {
        // Prima i punti: quelli colorati nei quadretti giusti, tutti gli altri bianchi o neri.
        let mut colori: Vec<(usize, [u8; 3])> = Vec::new();
        let largo = w.div_ceil(2);
        let mut punti = vec![0u8; largo * h];
        for (k, p) in px.chunks_exact(3).take(w * h).enumerate() {
            let (x, y) = (k % w, k / w);
            let q = schiarito(p, &self.carta);
            let quadretto = y * self.misure.1 / h / self.lato * self.colonne + x * self.misure.0 / w / self.lato;
            if self.quadretti[quadretto] && tinta(&q) > TINTA_BORDO && !nero(&q) {
                colori.push((k, q.map(|c| c.round() as u8)));
            } else if p[0] as u32 * 3 + p[1] as u32 * 6 + (p[2] as u32) < 1280 {
                punti[y * largo + x / 2] |= if x % 2 == 0 { 0x10 } else { 0x01 };
            }
        }
        let tinte = tavolozza(colori.iter().map(|c| c.1).collect(), 14);
        for (k, p) in colori {
            let (x, y) = (k % w, k / w);
            let i = piu_vicina(&tinte, &p) as u8 + 2;
            punti[y * largo + x / 2] |= if x % 2 == 0 { i << 4 } else { i };
        }
        let mut tavolozza = vec![255, 255, 255, 0, 0, 0];
        tavolozza.extend(tinte.iter().flatten());
        tavolozza.resize(48, 0);
        Pagina { punti, tavolozza }
    }
}

fn piu_vicina(tinte: &[[u8; 3]], p: &[u8; 3]) -> usize {
    let distanza = |t: &[u8; 3]| (0..3).map(|c| (t[c] as i32 - p[c] as i32).pow(2)).sum::<i32>();
    (0..tinte.len()).min_by_key(|&i| distanza(&tinte[i])).unwrap_or(0)
}

/// Al massimo `quante` tinte che rappresentano i `colori`: si divide ogni volta il gruppo più sparso a metà del suo
/// canale più largo, così anche le poche macchie di un secondo inchiostro hanno la loro tinta.
fn tavolozza(colori: Vec<[u8; 3]>, quante: usize) -> Vec<[u8; 3]> {
    if colori.is_empty() {
        return Vec::new();
    }
    // Il canale più largo di un gruppo: (larghezza, canale, metà).
    let largo = |g: &[[u8; 3]]| {
        (0..3)
            .map(|c| {
                let (da, a) = g.iter().fold((255u8, 0u8), |(da, a), p| (da.min(p[c]), a.max(p[c])));
                (a - da, c, da + (a - da) / 2)
            })
            .max()
            .unwrap_or((0, 0, 0))
    };
    let mut gruppi = vec![(largo(&colori), colori.clone())];
    while gruppi.len() < quante {
        // Un gruppo di pochissimi punti è grana: conta un po' anche quanti sono.
        let peso = |g: &((u8, usize, u8), Vec<[u8; 3]>)| g.0.0 as f32 * (g.1.len() as f32).powf(0.25);
        let Some(i) = (0..gruppi.len()).max_by(|&a, &b| peso(&gruppi[a]).total_cmp(&peso(&gruppi[b]))) else { break };
        if gruppi[i].0.0 < 8 {
            break;
        }
        let ((_, c, meta), g) = gruppi.swap_remove(i);
        let (bassi, alti): (Vec<_>, Vec<_>) = g.into_iter().partition(|p| p[c] <= meta);
        gruppi.push((largo(&bassi), bassi));
        gruppi.push((largo(&alti), alti));
    }
    let mut tinte: Vec<[u8; 3]> = gruppi.iter().map(|(_, g)| [0, 1, 2].map(|c| (g.iter().map(|p| p[c] as u64).sum::<u64>() / g.len().max(1) as u64) as u8)).collect();
    // Qualche passata per spostare ogni tinta in mezzo ai punti che la useranno: il rosso di un timbro non si spegne
    // mescolandosi con i suoi bordi.
    for _ in 0..5 {
        let mut somme = vec![[0u64; 4]; tinte.len()];
        for p in &colori {
            let s = &mut somme[piu_vicina(&tinte, p)];
            (0..3).for_each(|c| s[c] += p[c] as u64);
            s[3] += 1;
        }
        for (t, s) in tinte.iter_mut().zip(&somme).filter(|(_, s)| s[3] > 0) {
            *t = [0, 1, 2].map(|c| (s[c] / s[3]) as u8);
        }
    }
    tinte
}
