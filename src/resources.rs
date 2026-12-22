//! One heavy job per process, shared by CLI, wheels and every panel.
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

static BUSY: Mutex<bool> = Mutex::new(false);
static READY: Condvar = Condvar::new();
/// Quanti stanno aspettando il turno in questo momento.
static ASPETTANO: AtomicUsize = AtomicUsize::new(0);
thread_local! { static DEPTH: Cell<usize> = const { Cell::new(0) }; }

// A guard must be released on the acquiring thread (recursive archive conversions).
pub struct JobGuard(std::marker::PhantomData<std::rc::Rc<()>>);

/// Non-blocking admission for an automatic updater: never interrupt active work.
pub fn try_acquire() -> Option<JobGuard> {
    if DEPTH.with(|d| d.get() > 0) {
        return acquire(None);
    }
    let mut busy = match BUSY.try_lock() {
        Ok(g) => g,
        Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return None,
    };
    if *busy {
        return None;
    }
    *busy = true;
    DEPTH.with(|d| d.set(1));
    Some(JobGuard(std::marker::PhantomData))
}

/// Restituisce al sistema la memoria già liberata: su Linux glibc la tiene per sé (divisa fra i thread che
/// l'hanno usata) anche quando non serve più. Dopo i lavori grandi fatti in sottofondo e alla chiusura delle
/// finestre, quando nella tray non resta niente da fare.
pub fn restituisci_memoria() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: malloc_trim non tocca la memoria in uso, solo quella libera dell'allocatore.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Da chiamare per prima cosa all'avvio. glibc alza da sola la soglia oltre cui restituisce la memoria (fino a 64 MB
/// per ogni gruppo di thread): dopo una cartella di foto Cedro ne teneva centinaia di MB senza usarli. Con le soglie
/// ferme i blocchi grandi restano veloci da riusare, e di avanzo ne resta poco.
pub fn prepara_memoria() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: mallopt cambia solo i parametri dell'allocatore; all'avvio c'è un thread solo.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 32 << 20);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 16 << 20);
    }
}

/// Un altro lavoro aspetta che chi ha il turno finisca: chi ne fa tanti in fila (`lotto`) gli può cedere il posto.
pub(crate) fn qualcuno_aspetta() -> bool {
    ASPETTANO.load(Ordering::Relaxed) > 0
}

/// Il turno è già di questo thread.
pub(crate) fn nel_turno() -> bool {
    DEPTH.with(|d| d.get() > 0)
}

/// Esegue `f` come se questo thread avesse il turno: lo usano i thread che lavorano per chi il turno lo tiene
/// davvero, e che li aspetta prima di lasciarlo.
pub(crate) fn dentro_il_turno<T>(f: impl FnOnce() -> T) -> T {
    struct Fuori;
    impl Drop for Fuori {
        fn drop(&mut self) {
            DEPTH.with(|d| d.set(d.get() - 1));
        }
    }
    DEPTH.with(|d| d.set(d.get() + 1));
    let _fuori = Fuori;
    f()
}

/// Un altro lavoro pesante tiene il turno (non questo thread): chi arriva dovrà aspettare.
pub fn busy_elsewhere() -> bool {
    DEPTH.with(|d| d.get() == 0) && *BUSY.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn acquire(cancel: Option<&AtomicBool>) -> Option<JobGuard> {
    if DEPTH.with(|d| d.get() > 0) {
        DEPTH.with(|d| d.set(d.get() + 1));
        return Some(JobGuard(std::marker::PhantomData));
    }
    struct Attesa;
    impl Drop for Attesa {
        fn drop(&mut self) {
            ASPETTANO.fetch_sub(1, Ordering::Relaxed);
        }
    }
    let mut attesa = None;
    let mut busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return None;
        }
        if !*busy {
            break;
        }
        attesa.get_or_insert_with(|| {
            ASPETTANO.fetch_add(1, Ordering::Relaxed);
            Attesa
        });
        busy = READY
            .wait_timeout(busy, Duration::from_millis(100))
            .unwrap_or_else(|e| e.into_inner())
            .0;
    }
    *busy = true;
    DEPTH.with(|d| d.set(1));
    Some(JobGuard(std::marker::PhantomData))
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        let depth = DEPTH.with(|d| {
            let n = d.get() - 1;
            d.set(n);
            n
        });
        if depth == 0 {
            *BUSY.lock().unwrap_or_else(|e| e.into_inner()) = false;
            READY.notify_all();
        }
    }
}

/// Live free physical RAM, never the model's download size or installed RAM.
pub fn available_memory() -> Option<u64> {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut m = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        return GlobalMemoryStatusEx(&mut m).ok().map(|_| m.ullAvailPhys);
    }
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        return text
            .lines()
            .find_map(|l| {
                l.strip_prefix("MemAvailable:")?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
            .map(|kb| kb * 1024);
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    None
}

/// Conservative extra headroom for GPU buffers, including shared-memory iGPUs.
/// This changes the backend only: model and decoding parameters remain identical.
pub fn gpu_headroom(free: Option<u64>, model_bytes: u64) -> bool {
    free.is_none_or(|n| {
        n >= model_bytes
            .saturating_mul(3)
            .saturating_add(512 * 1024 * 1024)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_jobs_and_cancellation() {
        let first = acquire(None).unwrap();
        let nested = acquire(None).unwrap();
        drop(nested);
        let cancelled = AtomicBool::new(true);
        std::thread::scope(|s| {
            s.spawn(|| assert!(acquire(Some(&cancelled)).is_none()))
                .join()
                .unwrap();
        });
        drop(first);
        assert!(acquire(None).is_some());
    }
    #[test]
    fn updater_cannot_enter_during_another_job() {
        let held = acquire(None).unwrap();
        std::thread::spawn(|| assert!(try_acquire().is_none()))
            .join()
            .unwrap();
        assert!(try_acquire().is_some()); // Recursive admission on the owner thread.
        drop(held);
        let cancelled = AtomicBool::new(false);
        assert!(acquire(Some(&cancelled)).is_some());
    }
    #[test]
    fn a_waiting_job_can_cancel_without_releasing_the_owner() {
        let owner = acquire(None).unwrap();
        let cancelled = AtomicBool::new(false);
        std::thread::scope(|s| {
            let waiter = s.spawn(|| acquire(Some(&cancelled)).is_none());
            cancelled.store(true, Ordering::Relaxed);
            assert!(waiter.join().unwrap());
            s.spawn(|| assert!(try_acquire().is_none())).join().unwrap();
        });
        drop(owner);
    }

    #[test]
    fn unwinding_releases_nested_jobs() {
        let owner = acquire(None).unwrap();
        assert!(std::panic::catch_unwind(|| {
            let _nested = acquire(None).unwrap();
            panic!("decoder failed");
        }).is_err());
        std::thread::spawn(|| assert!(try_acquire().is_none())).join().unwrap();
        drop(owner);
        assert!(acquire(None).is_some());
    }

    #[test]
    fn memory_policy_keeps_gpu_when_budget_allows() {
        assert!(gpu_headroom(Some(4 << 30), 574_000_000));
        assert!(!gpu_headroom(Some(1 << 30), 574_000_000));
        assert!(gpu_headroom(None, 574_000_000));
    }
    #[test]
    fn concurrent_surfaces_never_overlap() {
        let active = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..4 {
                let active = &active;
                s.spawn(move || {
                    let _guard = acquire(None).unwrap();
                    assert_eq!(active.fetch_add(1, Ordering::SeqCst), 0);
                    std::thread::sleep(Duration::from_millis(5));
                    assert_eq!(active.fetch_sub(1, Ordering::SeqCst), 1);
                });
            }
        });
    }
}
