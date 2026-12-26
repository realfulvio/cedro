//! Un lotto di file lavorato a più mani: una cartella di foto (o di PDF da comprimere) si converte su più processori
//! insieme invece che un file alla volta. Il turno (`resources`) resta uno solo: le mani lavorano dentro il turno di
//! chi ha chiesto il lotto, e se un altro lavoro (la ruota, una trascrizione) aspetta, il lotto finisce i file che ha
//! in mano e gli cede il posto.
//!
//! I risultati sono quelli di sempre: i file con lo stesso nome (`foto.jpg` e `foto.heic`) vanno uno dopo l'altro, in
//! ordine, perché si contendono lo stesso nome di uscita; una foto enorme, un vetrino o una pila di microscopia si
//! lavorano da soli; e la memoria libera decide quanti file si tengono aperti.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};

use crate::engine::{Exists, Kind, Options};
use crate::resources;

/// Quante mani al massimo: oltre, il disco e la memoria contano più dei processori.
const MANI: usize = 8;

/// Quanti file insieme su questo computer: un processore resta alla finestra. Sul telefono uno alla volta.
fn mani() -> usize {
    if cfg!(target_os = "android") {
        return 1;
    }
    match std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) {
        n @ 0..=2 => n.max(1),
        n => (n - 1).min(MANI),
    }
}

/// Vero se file di questo tipo, con quest'azione e queste scelte, si possono lavorare insieme: lavori che usano un
/// processore solo e scrivono un file ciascuno. Con «Chiedi» le domande arrivano una alla volta, e un modello di nome
/// senza il nome del file numera le copie nell'ordine della coda: lì si resta in fila.
pub fn insieme(kind: Kind, action: &str, quanti: usize, opts: &Options) -> bool {
    quanti > 1
        && mani() > 1
        && opts.exists != Exists::Ask
        && opts.name_template.as_deref().map(str::trim).is_none_or(|t| t.is_empty() || t.contains("%nome%") || t.contains("%name%"))
        && match kind {
            Kind::Image => matches!(action, "png" | "jpeg" | "jpg" | "webp" | "bmp" | "gif" | "tiff" | "tif" | "half" | "gray" | "rot90" | "compress" | "strip"),
            Kind::Pdf => action == "compress",
            _ => false,
        }
}

/// Quanta memoria può volere un file mentre lo si lavora (byte, a stima larga). `u64::MAX`: da solo.
fn peso(path: &Path) -> u64 {
    let file = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    match crate::engine::kind_of(path) {
        // Il PDF letto, i suoi oggetti, quello nuovo e un'immagine grande aperta.
        Kind::Pdf => file * 5 + (256 << 20),
        Kind::Image => {
            if crate::svs::is_slide(path) || crate::microscopia::is_stack(path) {
                return u64::MAX;
            }
            match crate::imgfmt::sniff_file(path) {
                // Le misure stanno nella testata; per ogni punto l'originale, la copia di lavoro e quella ridotta.
                Some("png" | "jpg" | "gif" | "webp" | "bmp" | "tiff" | "qoi") => match crate::imgfmt::reader(path).ok().and_then(|r| r.into_dimensions().ok()) {
                    // Una testata rovinata può dire miliardi di punti per lato: la stima si ferma al massimo, non riparte da zero.
                    Some((w, h)) => (w as u64 * h as u64).saturating_mul(16).saturating_add(file),
                    None => u64::MAX,
                },
                Some("heic" | "avif" | "jxl") => file * 60 + (300 << 20),
                _ => u64::MAX,
            }
        }
        _ => u64::MAX,
    }
}

struct Resto {
    /// I file ancora da fare, a gruppi: dentro un gruppo si va in ordine.
    gruppi: VecDeque<Vec<usize>>,
    /// Memoria stimata dei gruppi in mano.
    aperti: u64,
}

struct Lotto<'a> {
    paths: &'a [PathBuf],
    resto: Mutex<Resto>,
    libero: Condvar,
    tetto: u64,
}

impl Lotto<'_> {
    fn nuovo<'a>(paths: &'a [PathBuf], dest: Option<&Path>, tetto: u64) -> Lotto<'a> {
        let mut posto: HashMap<(Option<&Path>, String), usize> = HashMap::new();
        let mut gruppi: VecDeque<Vec<usize>> = VecDeque::new();
        for (i, p) in paths.iter().enumerate() {
            let cartella = if dest.is_some() { None } else { p.parent() };
            let g = *posto.entry((cartella, crate::engine::stem(p).to_lowercase())).or_insert_with(|| {
                gruppi.push_back(Vec::new());
                gruppi.len() - 1
            });
            gruppi[g].push(i);
        }
        Lotto { paths, resto: Mutex::new(Resto { gruppi, aperti: 0 }), libero: Condvar::new(), tetto }
    }

    /// Il prossimo gruppo, quando c'è memoria per lavorarlo; `None` se sono finiti o c'è da fermarsi.
    fn prossimo(&self, fermo: &dyn Fn() -> bool) -> Option<(Vec<usize>, u64)> {
        let mut g = self.resto.lock().unwrap_or_else(|e| e.into_inner());
        let mut quanto = None;
        loop {
            if fermo() {
                return None;
            }
            let primo = g.gruppi.front()?;
            // Il primo gruppo può cambiare mentre si aspetta: il peso vale per quello che si è guardato.
            let q = match quanto {
                Some((chi, q)) if chi == primo[0] => q,
                _ => {
                    let q = primo.iter().map(|&i| peso(&self.paths[i])).max().unwrap_or(0).min(self.tetto);
                    quanto = Some((primo[0], q));
                    q
                }
            };
            if g.aperti == 0 || g.aperti + q <= self.tetto {
                g.aperti += q;
                return Some((g.gruppi.pop_front()?, q));
            }
            g = self.libero.wait_timeout(g, std::time::Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    fn mano(&self, cancel: &AtomicBool, cede: bool, uno: &(dyn Fn(usize) + Sync)) {
        let annullato = || cancel.load(Ordering::Relaxed);
        let mut fatti = 0;
        // Ogni mano fa almeno un gruppo a giro: anche con qualcuno sempre in attesa, il lotto va avanti.
        while let Some((gruppo, q)) = self.prossimo(&|| annullato() || (cede && fatti > 0 && resources::qualcuno_aspetta())) {
            let _reso = Reso { lotto: self, q };
            for (k, &i) in gruppo.iter().enumerate() {
                if annullato() {
                    let mut g = self.resto.lock().unwrap_or_else(|e| e.into_inner());
                    g.gruppi.push_front(gruppo[k..].to_vec());
                    return;
                }
                uno(i);
            }
            fatti += 1;
        }
    }
}

/// Restituisce la memoria del gruppo anche se il lavoro va in panico.
struct Reso<'a, 'b> {
    lotto: &'a Lotto<'b>,
    q: u64,
}

impl Drop for Reso<'_, '_> {
    fn drop(&mut self) {
        self.lotto.resto.lock().unwrap_or_else(|e| e.into_inner()).aperti -= self.q;
        self.lotto.libero.notify_all();
    }
}

/// Lavora i file `paths` su più processori: `uno(i)` fa il file `i` e gira in un thread qualunque, già dentro il turno.
/// `dest` è la cartella di uscita (`None` = accanto a ciascun file). Ritorna gli indici rimasti da fare, in ordine,
/// se `cancel` ha fermato il lavoro.
pub fn esegui(paths: &[PathBuf], dest: Option<&Path>, cancel: &AtomicBool, uno: &(dyn Fn(usize) + Sync)) -> Vec<usize> {
    let tetto = (resources::available_memory().unwrap_or(4 << 30) / 2).max(256 << 20);
    esegui_con(paths, dest, cancel, uno, mani(), tetto)
}

fn esegui_con(paths: &[PathBuf], dest: Option<&Path>, cancel: &AtomicBool, uno: &(dyn Fn(usize) + Sync), mani: usize, tetto: u64) -> Vec<usize> {
    let lotto = Lotto::nuovo(paths, dest, tetto);
    // Se il turno è già di questo thread (la ruota lo tiene per tutto il lavoro) non c'è niente da cedere.
    let cede = !resources::nel_turno();
    loop {
        let Some(turno) = resources::acquire(Some(cancel)) else { break };
        let quanti = lotto.resto.lock().unwrap_or_else(|e| e.into_inner()).gruppi.len().min(mani);
        std::thread::scope(|s| {
            for _ in 0..quanti {
                s.spawn(|| resources::dentro_il_turno(|| lotto.mano(cancel, cede, uno)));
            }
        });
        drop(turno);
        if cancel.load(Ordering::Relaxed) || lotto.resto.lock().unwrap_or_else(|e| e.into_inner()).gruppi.is_empty() {
            break;
        }
        // Chi aspetta il turno guarda ogni decimo di secondo: gli si lascia il tempo di prenderlo.
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    // Le mani sono finite: la memoria che glibc tiene da parte per ciascuna torna al sistema.
    resources::restituisci_memoria();
    let mut resto: Vec<usize> = lotto.resto.into_inner().unwrap_or_else(|e| e.into_inner()).gruppi.into_iter().flatten().collect();
    resto.sort_unstable();
    resto
}

/// Il lavoro della ruota in corso, quando si può fermare: quanti file sono finiti e quanti sono.
static RUOTA: Mutex<Option<(usize, usize)>> = Mutex::new(None);
static FERMA_RUOTA: AtomicBool = AtomicBool::new(false);

fn ruota() -> std::sync::MutexGuard<'static, Option<(usize, usize)>> {
    RUOTA.lock().unwrap_or_else(|e| e.into_inner())
}

/// Quanti file finiti su quanti, se la ruota sta lavorando su più file e nessuno l'ha già fermata.
pub fn ruota_in_corso() -> Option<(usize, usize)> {
    ruota().filter(|_| !FERMA_RUOTA.load(Ordering::Relaxed))
}

/// «Annulla» dalla linea, dalla notifica o dal menu dell'icona: i file cominciati finiscono, gli altri restano come sono.
/// Falso se non c'è niente da fermare.
pub fn ferma_ruota() -> bool {
    // Sotto lo stesso blocco di chi comincia e finisce: un clic in ritardo non ferma il lavoro dopo.
    let g = ruota();
    if g.is_some() {
        FERMA_RUOTA.store(true, Ordering::Relaxed);
    }
    g.is_some()
}

/// La ruota: gli stessi file con le scelte delle impostazioni. `passo` dice quale file comincia o finisce e quanti
/// sono già finiti: con più mani, contare solo gli inizi lascerebbe la barra ferma sui primi. I risultati tornano
/// nell'ordine dei file; `None` è un file che «Annulla» ha lasciato com'era.
pub fn converti(paths: &[PathBuf], action: &str, quality: u8, accanto: bool, passo: &(dyn Fn(usize, usize) + Sync)) -> Vec<Option<Result<crate::engine::Output, String>>> {
    {
        let mut g = ruota();
        FERMA_RUOTA.store(false, Ordering::Relaxed);
        *g = (paths.len() > 1).then_some((0, paths.len()));
    }
    let fatti = std::sync::atomic::AtomicUsize::new(0);
    let esiti: Mutex<Vec<Option<Result<crate::engine::Output, String>>>> = Mutex::new(paths.iter().map(|_| None).collect());
    let uno = |i: usize| {
        passo(i, fatti.load(Ordering::Relaxed));
        let path = &paths[i];
        // «Salva accanto all'originale» spuntato nella ruota vale per questo lavoro e basta.
        let dir = if accanto { path.parent() } else { None };
        // Un panic su un file diventa un errore: gli altri vanno avanti e il lavoro finisce comunque.
        let esito = crate::ui::model::guarded(|| crate::engine::perform_into(path, action, quality, dir).map_err(|e| e.0));
        esiti.lock().unwrap_or_else(|e| e.into_inner())[i] = Some(esito);
        let n = fatti.fetch_add(1, Ordering::Relaxed) + 1;
        if let Some(g) = ruota().as_mut() {
            g.0 = g.0.max(n);
        }
        passo(i, n);
    };
    let kind = paths.first().map(|p| crate::engine::kind_of(p)).unwrap_or(Kind::Other);
    if insieme(kind, action, paths.len(), &Options::default()) {
        // Dove si salva lo decidono le impostazioni: si raggruppa per il solo nome, che basta sempre.
        esegui(paths, Some(Path::new("")), &FERMA_RUOTA, &uno);
    } else {
        (0..paths.len()).take_while(|_| !FERMA_RUOTA.load(Ordering::Relaxed)).for_each(uno);
    }
    *ruota() = None;
    esiti.into_inner().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    fn cartella(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("cedro-lotto-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn foto(dir: &Path, nome: &str, lato: u32, tinta: u8) -> PathBuf {
        let p = dir.join(nome);
        image::RgbImage::from_fn(lato, lato, |x, y| image::Rgb([tinta, x as u8, y as u8])).save(&p).unwrap();
        p
    }

    #[test]
    fn una_testata_con_misure_assurde_pesa_tantissimo() {
        // PNG che dichiara 2.147.483.647 punti per lato: il conto traboccava e il file sembrava leggerissimo.
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\x7f\xff\xff\xff\x7f\xff\xff\xff\x08\x02\0\0\0".to_vec();
        let mut crc = flate2::Crc::new();
        crc.update(&b[12..]);
        b.extend_from_slice(&crc.sum().to_be_bytes());
        b.extend_from_slice(b"\0\0\0\0IDAT\x35\xaf\x06\x1e");
        let p = std::env::temp_dir().join(format!("cedro-lotto-peso-{}.png", std::process::id()));
        std::fs::write(&p, b).unwrap();
        assert!(peso(&p) > 1 << 60);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn piu_mani_fanno_tutti_i_file_una_volta_sola() {
        let d = cartella("tutti");
        let paths: Vec<PathBuf> = (0..40).map(|i| foto(&d, &format!("{i:02}.png"), 32, i as u8)).collect();
        let (insieme, massimo) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let volte: Vec<AtomicUsize> = (0..40).map(|_| AtomicUsize::new(0)).collect();
        let resto = esegui_con(&paths, None, &AtomicBool::new(false), &|i| {
            // Dentro una mano il turno è già preso: il motore non resta ad aspettare se stesso.
            let _t = resources::acquire(None).unwrap();
            let ora = insieme.fetch_add(1, Ordering::SeqCst) + 1;
            massimo.fetch_max(ora, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(5));
            insieme.fetch_sub(1, Ordering::SeqCst);
            volte[i].fetch_add(1, Ordering::SeqCst);
        }, 4, 1 << 30);
        assert!(resto.is_empty());
        assert!(volte.iter().all(|v| v.load(Ordering::SeqCst) == 1));
        assert!((2..=4).contains(&massimo.load(Ordering::SeqCst)), "mani insieme: {massimo:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_memoria_tiene_in_fila_le_foto_grandi() {
        let d = cartella("memoria");
        let paths: Vec<PathBuf> = (0..6).map(|i| foto(&d, &format!("{i}.png"), 256, i)).collect();
        // Una foto da 256×256 pesa un milione di byte: in un tetto così piccolo ce ne sta una.
        let (insieme, massimo) = (AtomicUsize::new(0), AtomicUsize::new(0));
        esegui_con(&paths, None, &AtomicBool::new(false), &|_| {
            massimo.fetch_max(insieme.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(3));
            insieme.fetch_sub(1, Ordering::SeqCst);
        }, 4, 1_500_000);
        assert_eq!(massimo.load(Ordering::SeqCst), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn annullare_lascia_gli_altri_da_fare() {
        let d = cartella("annulla");
        let paths: Vec<PathBuf> = (0..30).map(|i| foto(&d, &format!("{i:02}.png"), 16, i)).collect();
        let (cancel, fatti) = (AtomicBool::new(false), AtomicUsize::new(0));
        let resto = esegui_con(&paths, None, &cancel, &|_| {
            if fatti.fetch_add(1, Ordering::SeqCst) == 5 {
                cancel.store(true, Ordering::SeqCst);
            }
        }, 3, 1 << 30);
        assert_eq!(resto.len() + fatti.load(Ordering::SeqCst), 30);
        assert!(!resto.is_empty() && resto.windows(2).all(|w| w[0] < w[1]));
        // Annullato prima di cominciare: tutti da fare.
        assert_eq!(esegui_con(&paths, None, &cancel, &|_| panic!("non doveva partire"), 3, 1 << 30).len(), 30);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_ruota_si_ferma_e_la_volta_dopo_riparte() {
        let d = cartella("ruota");
        let paths: Vec<PathBuf> = (0..40).map(|i| foto(&d, &format!("{i:02}.png"), 64, i)).collect();
        assert!(!ferma_ruota(), "niente in corso, niente da fermare");
        let _turno = resources::acquire(None).unwrap();
        // «zip» va un file alla volta, «jpeg» su più processori: si fermano tutti e due.
        for action in ["zip", "jpeg"] {
            let esiti = converti(&paths, action, 85, true, &|_, fatti| {
                if fatti == 3 {
                    assert!(ferma_ruota());
                }
            });
            let fatti = esiti.iter().flatten().count();
            assert!(fatti >= 3 && fatti < 40, "{action}: {fatti}");
            assert!(esiti.iter().flatten().all(|e| e.is_ok()));
            assert!(ruota_in_corso().is_none());
        }
        assert!(converti(&paths[..2], "jpeg", 85, true, &|_, _| {}).iter().all(|e| matches!(e, Some(Ok(_)))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_altro_lavoro_non_aspetta_la_fine_del_lotto() {
        let d = cartella("cede");
        let paths: Vec<PathBuf> = (0..60).map(|i| foto(&d, &format!("{i:02}.png"), 16, i)).collect();
        let (fatti, entrato) = (AtomicUsize::new(0), AtomicUsize::new(usize::MAX));
        std::thread::scope(|s| {
            s.spawn(|| {
                esegui_con(&paths, None, &AtomicBool::new(false), &|_| {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    fatti.fetch_add(1, Ordering::SeqCst);
                }, 2, 1 << 30);
            });
            s.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let _t = resources::acquire(None).unwrap();
                entrato.store(fatti.load(Ordering::SeqCst), Ordering::SeqCst);
            });
        });
        assert_eq!(fatti.load(Ordering::SeqCst), 60);
        assert!(entrato.load(Ordering::SeqCst) < 60, "l'altro lavoro è entrato solo alla fine");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn stesso_nome_in_ordine_e_stessi_file_di_sempre() {
        let d = cartella("nomi");
        // Tre formati con lo stesso nome (si contendono «a.jpg») e altri file intorno.
        let mut paths = vec![foto(&d, "a.png", 64, 10), foto(&d, "a.bmp", 64, 20), foto(&d, "a.tiff", 64, 30)];
        for i in 0..12 {
            paths.push(foto(&d, &format!("b{i}.png"), 48 + i, 100));
        }
        let fai = |dir: &Path, a_piu_mani: bool| -> Vec<(String, Vec<u8>)> {
            std::fs::create_dir_all(dir).unwrap();
            let uno = |i: usize| {
                crate::conversioni::convert_one_out(&paths[i], "jpeg", 85, Some(dir), &Options::default()).unwrap();
            };
            if a_piu_mani {
                assert!(esegui_con(&paths, Some(dir), &AtomicBool::new(false), &uno, 4, 1 << 30).is_empty());
            } else {
                (0..paths.len()).for_each(uno);
            }
            let mut v: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap())).collect();
            v.sort();
            v
        };
        let (in_fila, insieme) = (fai(&d.join("fila"), false), fai(&d.join("insieme"), true));
        assert_eq!(in_fila.len(), 15);
        assert!(in_fila == insieme, "nomi o contenuti diversi");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn quando_si_resta_in_fila() {
        let o = Options::default();
        assert_eq!(insieme(Kind::Image, "png", 2, &o), mani() > 1);
        assert!(!insieme(Kind::Image, "png", 1, &o));
        assert!(!insieme(Kind::Image, "pdf", 9, &o));
        assert!(!insieme(Kind::Audio, "mp3", 9, &o));
        assert!(!insieme(Kind::Image, "png", 9, &Options { exists: Exists::Ask, ..Options::default() }));
        assert!(!insieme(Kind::Image, "png", 9, &Options { name_template: Some("scansione".into()), ..Options::default() }));
        assert_eq!(insieme(Kind::Image, "png", 9, &Options { name_template: Some("%data%_%nome%".into()), ..Options::default() }), mani() > 1);
    }
}
