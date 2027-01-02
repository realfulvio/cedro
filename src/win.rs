use cedro::{
    append_log, kind_of, mode_from_vk, read_quality, read_settings, same_kind_paths, update, Kind, Mode,
    Settings,
    Slice,
};
use cedro::ui::gfx::{Fonts, GlyphCache};
use cedro::ui::wheel::{Effect, WheelUi};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;
use windows::{
    core::{Interface, *},
    Win32::Foundation::*,
    Win32::Graphics::Gdi::*,
    Win32::System::Com::*,
    Win32::System::DataExchange::*,
    Win32::System::LibraryLoader::GetModuleHandleW,
    Win32::System::Memory::*,
    Win32::System::Ole::*,
    Win32::System::Registry::*,
    Win32::System::SystemServices::MODIFIERKEYS_FLAGS,
    Win32::System::Threading::{CreateMutexW, GetCurrentThreadId},
    Win32::System::Variant::VARIANT,
    Win32::UI::Accessibility::{
        SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK, CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationSelectionItemPattern, IUIAutomationTreeWalker,
        IUIAutomationValuePattern, TreeScope_Descendants, UIA_DataItemControlTypeId, UIA_ListItemControlTypeId, UIA_SelectionItemPatternId, UIA_ValuePatternId,
    },
    Win32::UI::HiDpi::*,
    Win32::UI::Input::KeyboardAndMouse::*,
    Win32::UI::Shell::*,
    Win32::UI::WindowsAndMessaging::*,
};

const WM_TRAY: u32 = WM_APP + 1;
const WM_APP_INPUT: u32 = WM_APP + 2;
const WM_APP_DROP: u32 = WM_APP + 3;
const WM_APP_RCLICK: u32 = WM_APP + 4;
const WM_APP_UPDATE: u32 = WM_APP + 5;
/// Dal collegamento sul desktop (`cedro.exe apri`): mostra la finestra di Cedro.
const WM_APP_OPEN: u32 = WM_APP + 6;
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

static RDOWN: AtomicBool = AtomicBool::new(false);
static EAT_RIGHT: AtomicBool = AtomicBool::new(false);
static RMODE: AtomicU32 = AtomicU32::new(1);
static HMSG: AtomicIsize = AtomicIsize::new(0);
/// `cedro impostazioni` e `cedro guida`: la finestra si apre su quella pagina (1 Impostazioni, 2 Guida).
static OPEN_PAGE: AtomicUsize = AtomicUsize::new(0);
static CUR_X: AtomicI32 = AtomicI32::new(0);
static CUR_Y: AtomicI32 = AtomicI32::new(0);
// Bit 0 Shift, bit 1 Ctrl, bit 2 Alt: i tasti che aprono la ruota.
static KEYS: AtomicU8 = AtomicU8::new(0b111);
// Apre la ruota anche nelle finestre Apri/Salva (classe #32770).
static DIALOGS: AtomicBool = AtomicBool::new(true);
// Gli agganci a tastiera e mouse di tutto il sistema: ci sono solo con la ruota accesa (0 = nessuno).
static HOOK_KB: AtomicIsize = AtomicIsize::new(0);
static HOOK_MOUSE: AtomicIsize = AtomicIsize::new(0);
static UPDATE: Mutex<Option<UpdateNews>> = Mutex::new(None);
/// Il messaggio «TaskbarCreated»: Esplora file è ripartito e l'icona va rimessa.
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

enum UpdateNews {
    Found { release: update::Release, manual: bool },
    Note(String),
}

struct Session {
    msg: HWND,
    wheel: HWND,
    anchor_x: i32,
    anchor_y: i32,
    mode: Mode,
    hover: i32,
    paths: Vec<PathBuf>,
    down: bool,
    down_x: i32,
    down_y: i32,
    dragging: bool,
    rdown: bool,
    rx: i32,
    ry: i32,
    rmoved: bool,
    chord: bool,
    armed: bool,
    quality: u8,
    icon: HICON,
    target: Option<IDropTarget>,
    /// La ruota della versione standard (vuota in quella del Comune di Bondeno).
    look: Option<WheelUi>,
    org_x: i32,
    org_y: i32,
    scale: f32,
}

thread_local! {
    static SESSION: RefCell<Session> = RefCell::new(Session {
        msg: HWND::default(),
        wheel: HWND::default(),
        anchor_x: 0,
        anchor_y: 0,
        mode: Mode::Convert,
        hover: -1,
        paths: Vec::new(),
        down: false,
        down_x: 0,
        down_y: 0,
        dragging: false,
        rdown: false,
        rx: 0,
        ry: 0,
        rmoved: false,
        chord: false,
        armed: false,
        quality: 82,
        icon: HICON::default(),
        target: None,
        look: None,
        org_x: 0,
        org_y: 0,
        scale: 1.0,
    });
}

/// `open`: partito dal collegamento (`cedro.exe apri`), oltre all'icona vicino all'orologio si vede la finestra.
/// Come `start(true, true)`, ma la finestra si apre sulle Impostazioni (`cedro impostazioni`).
pub fn start_settings() -> std::result::Result<(), String> {
    OPEN_PAGE.store(1, Ordering::Relaxed);
    start(true, true)
}

/// Come `start(true, true)`, ma la finestra si apre sulla Guida (`cedro guida`).
pub fn start_guide() -> std::result::Result<(), String> {
    OPEN_PAGE.store(2, Ordering::Relaxed);
    start(true, true)
}

/// `show_running`: con Cedro già nella tray gli si chiede comunque di mostrare la finestra.
pub fn start(open: bool, show_running: bool) -> std::result::Result<(), String> {
    crate::winfont::load();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        OleInitialize(None).map_err(|e| e.to_string())?;
        let _mutex = CreateMutexW(None, true, w!("Local\\CedroTray")).map_err(|e| e.to_string())?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Cedro è già nella tray: il collegamento gli chiede di mostrare la finestra.
            if open || show_running {
                ask_running_to_open();
            }
            return Ok(());
        }
        let _ = _mutex;

        let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
        let class = w!("CedroMsg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(msg_proc),
            hInstance: instance.into(),
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err("classe finestra non registrata".into());
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("Cedro"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|e| e.to_string())?;
        HMSG.store(hwnd.0 as isize, Ordering::Relaxed);
        SESSION.with(|s| {
            let mut g = s.borrow_mut();
            g.msg = hwnd;
            g.quality = read_quality();
            g.icon = make_icon().unwrap_or(HICON::default());
        });
        TASKBAR_CREATED.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        // All'accesso la barra può non esserci ancora: l'icona arriva con «TaskbarCreated».
        if let Err(e) = add_tray(hwnd) {
            append_log(&format!("icona non aggiunta: {e}"));
        }
        // Versione portable: dopo un aggiornamento toglie il cedro.exe vecchio.
        cedro::portable::cleanup();
        // Dopo un aggiornamento silenzioso: un solo avviso discreto, a cose fatte.
        if let Some(version) = update::take_updated() {
            balloon(&format!("Cedro è stato aggiornato alla {version}."));
        }
        fix_portable_autostart();
        let settings = read_settings();
        apply_settings(&settings);
        if settings.update_check {
            check_updates(false);
        }
        // L'elenco europeo dei certificatori per la «Firma digitale», aggiornato ogni giorno.
        cedro::firma::trust::daily();
        // Il doppio clic sui file firmati (si accende e si spegne nella «Firma digitale»).
        // La portable non toglie i file firmati a un altro Cedro (l'installato) che c'è ancora: cancellata la
        // cartella della portable, il doppio clic sui .p7m resterebbe rotto.
        if cedro::portable::is_portable() && cedro::associa::other_owner() {
            // niente: le associazioni restano a quello installato
        } else if let Err(e) = cedro::associa::apply(settings.firma_assoc, settings.firma_pdf) {
            append_log(&format!("associazioni dei file firmati: {e}"));
        }
        if open {
            let _ = PostMessageW(Some(hwnd), WM_APP_OPEN, WPARAM(OPEN_PAGE.load(Ordering::Relaxed)), LPARAM(0));
        }
        // Cedro resta aperto per giorni: ricontrolla ogni 24 ore se l'opzione è accesa.
        let _ = SetTimer(Some(hwnd), 10, 24 * 60 * 60 * 1000, None);
        // Quando si chiude una finestra di Cedro, a finestre tutte chiuse la tray restituisce la memoria.
        let closed = SetWinEventHook(EVENT_OBJECT_DESTROY, EVENT_OBJECT_DESTROY, None, Some(window_closed), 0, GetCurrentThreadId(), WINEVENT_OUTOFCONTEXT);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        wheel_hooks(false);
        if !closed.is_invalid() {
            let _ = UnhookWinEvent(closed);
        }
        remove_tray(hwnd);
    }
    Ok(())
}

/// Il collegamento sul desktop con Cedro già nella tray: gli passa il permesso di stare in primo piano e
/// gli chiede di mostrare la finestra.
unsafe fn ask_running_to_open() {
    if let Ok(msg) = FindWindowW(w!("CedroMsg"), w!("Cedro")) {
        let mut pid = 0u32;
        GetWindowThreadProcessId(msg, Some(&mut pid));
        if pid != 0 {
            let _ = AllowSetForegroundWindow(pid);
        }
        let _ = PostMessageW(Some(msg), WM_APP_OPEN, WPARAM(OPEN_PAGE.load(Ordering::Relaxed)), LPARAM(0));
    }
}

/// La finestra che si apre con il collegamento (o con un clic sull'icona, se il tema è «Cedro compatto»).
fn open_main_window() {
    if cedro::ui::theme::ThemeId::from_key(&read_settings().ui_theme) == cedro::ui::theme::ThemeId::CedroCompatto {
        crate::ui_win::open_compact();
    } else {
        crate::ui_win::open();
    }
}

/// Timer della pulizia a finestre chiuse.
const TIMER_TRIM: usize = 11;

unsafe extern "system" fn window_closed(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    // L'avviso arriva dopo: la finestra non c'è già più, si guarda solo che sia una finestra.
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    let msg = HWND(HMSG.load(Ordering::Relaxed) as *mut _);
    if !msg.0.is_null() && hwnd != msg {
        // Un attimo dopo, quando Windows ha finito di smontare la finestra (e un'altra non si è già aperta).
        let _ = SetTimer(Some(msg), TIMER_TRIM, 3000, None);
    }
}

/// Vero se questo thread ha ancora una finestra visibile (Conversioni, Impostazioni, Guida, ruota, avanzamento…).
fn any_window_open() -> bool {
    unsafe extern "system" fn visible(hwnd: HWND, found: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd).as_bool() {
            *(found.0 as *mut bool) = true;
            return false.into();
        }
        true.into()
    }
    let mut found = false;
    unsafe {
        let _ = EnumThreadWindows(GetCurrentThreadId(), Some(visible), LPARAM(&mut found as *mut bool as isize));
    }
    found
}

/// A finestre chiuse e senza lavori in corso: via le cache di disegno, il mucchio compattato e le pagine
/// restituite a Windows. Riaprire una finestra le ricarica in pochi millisecondi.
fn trim_memory() {
    if any_window_open() || cedro::resources::busy_elsewhere() {
        return;
    }
    GLYPHS.with(|g| *g.borrow_mut() = GlyphCache::new());
    cedro::ui::preview::release_caches();
    unsafe {
        if let Ok(heap) = windows::Win32::System::Memory::GetProcessHeap() {
            let _ = windows::Win32::System::Memory::HeapCompact(heap, windows::Win32::System::Memory::HEAP_FLAGS(0));
        }
        let _ = windows::Win32::System::Threading::SetProcessWorkingSetSize(windows::Win32::System::Threading::GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

unsafe extern "system" fn kb_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let down = wparam.0 as u32 == WM_KEYDOWN || wparam.0 as u32 == WM_SYSKEYDOWN;
        let hwnd = HWND(HMSG.load(Ordering::Relaxed) as *mut _);
        if down {
            if let Some(mode) = mode_from_vk(info.vkCode).filter(|m| mode_enabled(*m)) {
                if RDOWN.load(Ordering::Relaxed) && !EAT_RIGHT.load(Ordering::Relaxed) {
                    let x = CUR_X.load(Ordering::Relaxed);
                    let y = CUR_Y.load(Ordering::Relaxed);
                    if file_surface(x, y) {
                        EAT_RIGHT.store(true, Ordering::Relaxed);
                        RMODE.store(mode_code(mode), Ordering::Relaxed);
                        let _ = PostMessageW(Some(hwnd), WM_APP_RCLICK, WPARAM(0), LPARAM(0));
                    }
                }
            }
            let _ = PostMessageW(Some(hwnd), WM_APP_INPUT, WPARAM(1), LPARAM(info.vkCode as isize));
        } else {
            let _ = PostMessageW(Some(hwnd), WM_APP_INPUT, WPARAM(2), LPARAM(info.vkCode as isize));
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        CUR_X.store(info.pt.x, Ordering::Relaxed);
        CUR_Y.store(info.pt.y, Ordering::Relaxed);
        let kind = wparam.0 as u32;
        let hwnd = HWND(HMSG.load(Ordering::Relaxed) as *mut _);
        if kind == WM_RBUTTONDOWN {
            RDOWN.store(true, Ordering::Relaxed);
            if let Some(mode) = held_mode() {
                if file_surface(info.pt.x, info.pt.y) {
                    EAT_RIGHT.store(true, Ordering::Relaxed);
                    RMODE.store(mode_code(mode), Ordering::Relaxed);
                    let _ = PostMessageW(Some(hwnd), WM_APP_RCLICK, WPARAM(0), LPARAM(0));
                    return LRESULT(1);
                }
            }
        }
        if kind == WM_RBUTTONUP {
            let eat = EAT_RIGHT.swap(false, Ordering::Relaxed);
            RDOWN.store(false, Ordering::Relaxed);
            let _ = PostMessageW(Some(hwnd), WM_APP_INPUT, WPARAM(3), LPARAM(kind as isize));
            if eat {
                return LRESULT(1);
            }
        }
        if kind == WM_LBUTTONDOWN || kind == WM_LBUTTONUP || kind == WM_MOUSEMOVE {
            let _ = PostMessageW(Some(hwnd), WM_APP_INPUT, WPARAM(3), LPARAM(kind as isize));
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn msg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let taskbar = TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar != 0 && msg == taskbar {
        let _ = add_tray(hwnd);
        return LRESULT(0);
    }
    match msg {
        WM_MEASUREITEM if crate::winmenu::measure(lparam) => LRESULT(1),
        WM_DRAWITEM if crate::winmenu::draw(lparam) => LRESULT(1),
        WM_TRAY => {
            if lparam.0 as u32 == WM_RBUTTONUP || lparam.0 as u32 == WM_CONTEXTMENU {
                show_menu(hwnd);
            } else if lparam.0 as u32 == WM_LBUTTONUP && cedro::ui::theme::ThemeId::from_key(&read_settings().ui_theme) == cedro::ui::theme::ThemeId::CedroCompatto {
                // Con «Cedro compatto» un clic sull'icona apre la finestrella.
                crate::ui_win::open_compact();
            } else if lparam.0 as u32 == WM_LBUTTONDBLCLK {
                // Il doppio clic apre il pannello Conversioni, come la voce del menu.
                crate::ui_win::open();
            }
            LRESULT(0)
        }
        WM_APP_OPEN => {
            if wparam.0 == 1 {
                crate::ui_win::open_settings();
            } else if wparam.0 == 2 {
                crate::ui_win::open_guide();
            } else {
                open_main_window();
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match (wparam.0 & 0xffff) as u32 {
                1 => {
                    let _ = DestroyWindow(hwnd);
                }
                3 => check_updates(true),
                5 => crate::ui_win::open_settings(),
                6 => crate::ui_win::open_guide(),
                7 => crate::ui_win::open(),
                8 => crate::progress_win::ferma(),
                4 => {
                    let on = !autostart_enabled();
                    if let Err(e) = set_autostart(on) {
                        balloon(&format!("Avvio automatico non cambiato: {e}"));
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_APP_INPUT => {
            on_input(wparam.0, lparam.0);
            LRESULT(0)
        }
        WM_APP_DROP => {
            on_drop();
            LRESULT(0)
        }
        WM_APP_RCLICK => {
            on_rclick();
            LRESULT(0)
        }
        WM_APP_UPDATE => {
            on_update(hwnd);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_TRIM {
                let _ = KillTimer(Some(hwnd), TIMER_TRIM);
                trim_memory();
                return LRESULT(0);
            }
            if wparam.0 == 10 {
                if read_settings().update_check {
                    check_updates(false);
                }
                return LRESULT(0);
            }
            let pending = SESSION.with(|s| {
                let g = s.borrow();
                g.paths.is_empty() || !g.armed
            });
            if wparam.0 == 9 && pending {
                close_wheel();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            remove_tray(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn on_input(kind: usize, extra: isize) {
    let x = CUR_X.load(Ordering::Relaxed);
    let y = CUR_Y.load(Ordering::Relaxed);
    if kind == 1 || kind == 2 {
        let vk = extra as u32;
        let down = kind == 1;
        SESSION.with(|s| {
            let mut g = s.borrow_mut();
            if vk == 0x1B && down {
                drop(g);
                close_wheel();
                return;
            }
            if vk == 0x0D && down && g.chord && g.look.as_ref().is_some_and(|u| u.has_file && u.current().is_some()) {
                // Invio esegue la fetta in evidenza, come il pulsante «Converti».
                g.hover = g.look.as_ref().and_then(|u| u.current()).map_or(-1, |i| i as i32);
                drop(g);
                on_drop();
                return;
            }
            if down {
                if let Some(mode) = mode_from_vk(vk).filter(|m| mode_enabled(*m)) {
                    g.mode = mode;
                    let have = !g.wheel.0.is_null();
                    if g.dragging || have {
                        g.armed = true;
                        drop(g);
                        if !have {
                            open_wheel(x, y, mode, Vec::new(), false);
                        } else {
                            refresh_wheel();
                        }
                    }
                }
            }
        });
        return;
    }
    if kind != 3 {
        return;
    }
    let flag = extra as u32;
    let mut act = 0;
    let mut arg = 0u8;
    SESSION.with(|s| {
        let mut g = s.borrow_mut();
        match flag {
            WM_LBUTTONDOWN if g.chord && !g.wheel.0.is_null() && g.look.is_some() => {
                // La ruota nuova ha anche i dettagli da toccare: la sua pagina dice cosa fare.
                let (lx, ly) = ((x - g.org_x) as f32 / g.scale, (y - g.org_y) as f32 / g.scale);
                match g.look.as_mut().map(|u| u.press(lx, ly)).unwrap_or(Effect::Close) {
                    Effect::Commit(i) => {
                        g.hover = i as i32;
                        act = 1;
                    }
                    Effect::Close => act = 2,
                    Effect::Redraw => act = 3,
                    Effect::OpenFull => act = 4,
                    Effect::Mode(m) => {
                        act = 5;
                        arg = m;
                    }
                    Effect::Simple(on) => {
                        act = 6;
                        arg = on as u8;
                    }
                    Effect::None => {}
                }
            }
            WM_LBUTTONDOWN if g.chord && !g.wheel.0.is_null() => {
                act = if g.hover >= 0 { 1 } else { 2 };
            }
            WM_LBUTTONDOWN => {
                g.down = true;
                g.dragging = false;
                g.down_x = x;
                g.down_y = y;
            }
            WM_MOUSEMOVE => {
                if g.rdown {
                    let dist = ((x - g.rx) as i64).pow(2) + ((y - g.ry) as i64).pow(2);
                    if dist > 64 {
                        g.rmoved = true;
                    }
                }
                if g.down {
                    let dist = ((x - g.down_x) as i64).pow(2) + ((y - g.down_y) as i64).pow(2);
                    if dist > 64 {
                        g.dragging = true;
                        if !g.armed {
                            if let Some(mode) = held_mode() {
                                g.mode = mode;
                                g.armed = true;
                                drop(g);
                                open_wheel(x, y, mode, Vec::new(), false);
                                return;
                            }
                        }
                    }
                }
                if !g.wheel.0.is_null() {
                    drop(g);
                    set_hover(x, y);
                }
            }
            WM_LBUTTONUP => {
                if let Some(ui) = g.look.as_mut() {
                    ui.release();
                }
                let chord = g.chord;
                g.down = false;
                g.dragging = false;
                let armed = g.armed && !chord;
                drop(g);
                if armed {
                    unsafe {
                        let hwnd = HWND(HMSG.load(Ordering::Relaxed) as *mut _);
                        let _ = SetTimer(Some(hwnd), 9, 180, None);
                    }
                }
            }
            WM_RBUTTONUP => {
                let commit = g.chord && g.rmoved && g.hover >= 0;
                g.rdown = false;
                g.rmoved = false;
                if commit {
                    act = 1;
                }
            }
            _ => {}
        }
    });
    match act {
        1 => on_drop(),
        2 => close_wheel(),
        3 => refresh_wheel(),
        4 => open_conversions_from_wheel(),
        5 => {
            SESSION.with(|s| s.borrow_mut().mode = mode_from_code(arg as u32 + 1));
            refresh_wheel();
        }
        6 => set_simple_from_wheel(arg != 0),
        _ => {}
    }
}

/// «Apri Conversioni» nella ruota: chiude la ruota e apre la finestra con i file e il formato scelto.
fn open_conversions_from_wheel() {
    let (paths, action) = SESSION.with(|s| {
        let g = s.borrow();
        let kind = g.paths.first().map(|p| kind_of(p)).unwrap_or(Kind::Other);
        let action = g.look.as_ref().and_then(|u| u.current()).and_then(|i| wheel_list(kind, g.mode).get(i).map(|sl| sl.id));
        // Unisci, Dividi e Comprimi (Ctrl) aprono Conversioni già sul pulsante giusto.
        (g.paths.clone(), action.filter(|id| g.mode == Mode::Convert || cedro::conversioni::is_page_action(kind, id)))
    });
    close_wheel();
    crate::ui_win::open_with(paths, action);
}

/// Il selettore Semplificata / Standard della ruota vale per tutto Cedro: lo salva e rifà la ruota.
fn set_simple_from_wheel(on: bool) {
    let mut saved = read_settings();
    saved.simple = on;
    let _ = cedro::write_settings(&saved);
    let (hwnd, sizes) = SESSION.with(|s| {
        let mut g = s.borrow_mut();
        let scale = g.scale;
        let center = (g.anchor_x, g.anchor_y);
        let Some(ui) = g.look.as_mut() else { return (HWND::default(), None) };
        ui.set_simple(on);
        let (w, h, cx, cy) = look_metrics(ui, scale);
        g.org_x = center.0 - cx;
        g.org_y = center.1 - cy;
        (g.wheel, Some((g.org_x, g.org_y, w, h)))
    });
    if let (false, Some((x, y, w, h))) = (hwnd.0.is_null(), sizes) {
        unsafe {
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
        }
        paint_wheel(hwnd);
    }
}

fn held_mode() -> Option<Mode> {
    unsafe {
        if GetAsyncKeyState(VK_SHIFT.0 as i32) < 0 && mode_enabled(Mode::Convert) {
            return Some(Mode::Convert);
        }
        if GetAsyncKeyState(VK_CONTROL.0 as i32) < 0 && mode_enabled(Mode::Tools) {
            return Some(Mode::Tools);
        }
        if GetAsyncKeyState(VK_MENU.0 as i32) < 0 && mode_enabled(Mode::Actions) {
            return Some(Mode::Actions);
        }
    }
    None
}

fn mode_enabled(mode: Mode) -> bool {
    let bit = match mode {
        Mode::Convert => 0b001,
        Mode::Tools => 0b010,
        Mode::Actions => 0b100,
    };
    KEYS.load(Ordering::Relaxed) & bit != 0
}

/// Le impostazioni salvate valgono subito, senza riavviare Cedro.
pub(crate) fn apply_settings(s: &Settings) {
    let mask = (s.key_shift as u8) | (s.key_ctrl as u8) << 1 | (s.key_alt as u8) << 2;
    KEYS.store(mask, Ordering::Relaxed);
    DIALOGS.store(s.dialogs, Ordering::Relaxed);
    wheel_hooks(s.wheel);
    SESSION.with(|session| session.borrow_mut().quality = s.quality);
}

/// Mette o toglie gli agganci a tastiera e mouse che aprono la ruota. Solo nel Cedro dell'icona
/// (quello con la finestra dei messaggi): le Impostazioni aperte da sole non devono agganciarsi a niente.
/// Con la ruota spenta Cedro non vede né tasti né clic: il sistema non passa più da lui.
fn wheel_hooks(on: bool) {
    if HMSG.load(Ordering::Relaxed) == 0 {
        return;
    }
    unsafe {
        let kb = HOOK_KB.load(Ordering::Relaxed);
        let mouse = HOOK_MOUSE.load(Ordering::Relaxed);
        if on && kb == 0 && mouse == 0 {
            match (SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), None, 0), SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0)) {
                (Ok(k), Ok(m)) => {
                    HOOK_KB.store(k.0 as isize, Ordering::Relaxed);
                    HOOK_MOUSE.store(m.0 as isize, Ordering::Relaxed);
                }
                (k, m) => {
                    append_log("ruota: agganci a tastiera e mouse non riusciti");
                    if let Ok(k) = k {
                        let _ = UnhookWindowsHookEx(k);
                    }
                    if let Ok(m) = m {
                        let _ = UnhookWindowsHookEx(m);
                    }
                }
            }
        } else if !on {
            if kb != 0 {
                let _ = UnhookWindowsHookEx(HHOOK(kb as *mut _));
            }
            if mouse != 0 {
                let _ = UnhookWindowsHookEx(HHOOK(mouse as *mut _));
            }
            HOOK_KB.store(0, Ordering::Relaxed);
            HOOK_MOUSE.store(0, Ordering::Relaxed);
            RDOWN.store(false, Ordering::Relaxed);
            EAT_RIGHT.store(false, Ordering::Relaxed);
        }
    }
}

fn mode_code(mode: Mode) -> u32 {
    match mode {
        Mode::Convert => 1,
        Mode::Tools => 2,
        Mode::Actions => 3,
    }
}

fn mode_from_code(n: u32) -> Mode {
    match n {
        2 => Mode::Tools,
        3 => Mode::Actions,
        _ => Mode::Convert,
    }
}

fn on_rclick() {
    let x = CUR_X.load(Ordering::Relaxed);
    let y = CUR_Y.load(Ordering::Relaxed);
    let mode = held_mode().unwrap_or_else(|| mode_from_code(RMODE.load(Ordering::Relaxed)));
    let path = match file_at(x, y) {
        Sotto::File(path) => path,
        Sotto::Uguali(_) => {
            balloon("Più file qui hanno lo stesso nome: fai vedere le estensioni in Esplora file e riprova.");
            return;
        }
        Sotto::Niente => {
            balloon("Nessun file sotto il cursore");
            return;
        }
    };
    SESSION.with(|s| {
        let mut g = s.borrow_mut();
        g.rdown = true;
        g.rx = x;
        g.ry = y;
        g.rmoved = false;
        g.mode = mode;
    });
    open_wheel(x, y, mode, with_selection(x, y, path), true);
}

/// Il file cliccato e gli altri selezionati con lui: come il clic destro di Esplora file, la ruota vale per tutta
/// la selezione se il file ne fa parte, altrimenti per quel file solo. Quello cliccato resta il primo.
fn with_selection(x: i32, y: i32, path: PathBuf) -> Vec<PathBuf> {
    let same = |p: &PathBuf| same_path(p, &path);
    let mut selected = shell_selection(x, y).unwrap_or_default();
    if !selected.iter().any(same) {
        return vec![path];
    }
    selected.retain(|p| !same(p) && p.is_file());
    selected.insert(0, path);
    selected
}

/// I file selezionati nella cartella sotto il cursore: la scheda in vista di una finestra di Esplora file, o il desktop.
fn shell_selection(x: i32, y: i32) -> Option<Vec<PathBuf>> {
    unsafe {
        let hwnd = WindowFromPoint(POINT { x, y });
        let root = GetAncestor(hwnd, GA_ROOT);
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL).ok()?;
        if on_desktop(x, y) {
            let mut found = 0;
            let desktop = windows.FindWindowSW(&VARIANT::from(0i32), &VARIANT::default(), SWC_DESKTOP, &mut found, SWFO_NEEDDISPATCH).ok()?;
            return selection_of(&shell_browser(&desktop)?);
        }
        for i in 0..windows.Count().unwrap_or(0) {
            let Ok(item) = windows.Item(&VARIANT::from(i)) else { continue };
            let Ok(browser) = item.cast::<IWebBrowser2>() else { continue };
            if browser.HWND().map(|h| h.0 as isize).unwrap_or(0) != root.0 as isize {
                continue;
            }
            // Le schede di Windows 11 hanno tutte la stessa finestra: vale solo quella che contiene il punto cliccato.
            let Some(tab) = shell_browser(&item) else { continue };
            let Ok(pane) = tab.GetWindow() else { continue };
            if pane == hwnd || IsChild(pane, hwnd).as_bool() {
                return selection_of(&tab);
            }
        }
    }
    None
}

unsafe fn shell_browser(item: &IDispatch) -> Option<IShellBrowser> {
    item.cast::<IServiceProvider>().ok()?.QueryService(&SID_STopLevelBrowser).ok()
}

unsafe fn selection_of(browser: &IShellBrowser) -> Option<Vec<PathBuf>> {
    let data: IDataObject = browser.QueryActiveShellView().ok()?.GetItemObject(SVGIO_SELECTION).ok()?;
    paths_from(&data).ok()
}

fn file_surface(x: i32, y: i32) -> bool {
    unsafe {
        let hwnd = WindowFromPoint(POINT { x, y });
        if hwnd.0.is_null() {
            return false;
        }
        let root = GetAncestor(hwnd, GA_ROOT);
        let root_class = window_class(if root.0.is_null() { hwnd } else { root });
        if root_class == "#32770" && !DIALOGS.load(Ordering::Relaxed) {
            return false;
        }
        if matches!(root_class.as_str(), "Progman" | "WorkerW" | "CabinetWClass" | "ExploreWClass") {
            return true;
        }
        let mut h = hwnd;
        for _ in 0..16 {
            let class = window_class(h);
            if class == "SHELLDLL_DefView" || class == "SysListView32" {
                return true;
            }
            if (class == "DirectUIHWND" || class == "DUIViewWndClassName" || class == "Microsoft.UI.Content.DesktopChildSiteBridge")
                && (root_class == "#32770" || root_class == "CabinetWClass" || root_class == "ExploreWClass")
            {
                return true;
            }
            let parent = GetAncestor(h, GA_PARENT);
            if parent.0.is_null() || parent == h {
                break;
            }
            h = parent;
        }
        false
    }
}

fn on_desktop(x: i32, y: i32) -> bool {
    unsafe {
        let hwnd = WindowFromPoint(POINT { x, y });
        if hwnd.0.is_null() {
            return false;
        }
        let root = GetAncestor(hwnd, GA_ROOT);
        let class = window_class(if root.0.is_null() { hwnd } else { root });
        matches!(class.as_str(), "Progman" | "WorkerW")
    }
}

fn window_class(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut buf);
        if n <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

/// Il file sotto il cursore: uno, oppure più file che si leggono uguali (estensioni nascoste).
enum Sotto {
    File(PathBuf),
    Uguali(Vec<PathBuf>),
    Niente,
}

fn file_at(x: i32, y: i32) -> Sotto {
    unsafe { file_under(x, y).unwrap_or(Sotto::Niente) }
}

unsafe fn file_under(x: i32, y: i32) -> Option<Sotto> {
    let auto: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
    let walker = auto.ControlViewWalker().ok()?;
    let first = auto.ElementFromPoint(POINT { x, y }).ok()?;
    let mut el = first.clone();
    let mut names = Vec::new();
    for _ in 0..12 {
        if let Ok(name) = el.CurrentName() {
            let text = name.to_string();
            if !text.is_empty() {
                names.push(text);
            }
        }
        if let Ok(value) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
            if let Ok(current) = value.CurrentValue() {
                let text = current.to_string();
                if !text.is_empty() {
                    names.push(text);
                }
            }
        }
        match walker.GetParentElement(&el) {
            Ok(parent) => el = parent,
            Err(_) => break,
        }
    }
    match resolve_names(x, y, &names) {
        Sotto::Niente => {}
        Sotto::Uguali(same) => return Some(which_of(&auto, &walker, &first, x, y, same)),
        found => return Some(found),
    }
    // Overlay trasparenti a schermo intero (NVIDIA, Xbox Game Bar...) rubano ElementFromPoint:
    // si ricomincia dalla finestra che Windows indica sotto il cursore, che li salta.
    let inner = element_from_window(&auto, WindowFromPoint(POINT { x, y }), x, y)?;
    let name = inner.CurrentName().ok()?.to_string();
    Some(match resolve_names(x, y, &[name]) {
        Sotto::Uguali(same) => which_of(&auto, &walker, &inner, x, y, same),
        found => found,
    })
}

/// Più file si leggono uguali: quale di questi è la voce sotto il cursore lo sa solo Esplora file. Si sceglie la
/// voce, come fa il suo clic destro, e gli si chiede che file è. Nelle finestre Apri e Salva, che non lo dicono,
/// resta la colonna «Tipo».
unsafe fn which_of(auto: &IUIAutomation, walker: &IUIAutomationTreeWalker, el: &IUIAutomationElement, x: i32, y: i32, same: Vec<PathBuf>) -> Sotto {
    // Fuori dalle voci (lo spazio vuoto di una cartella che si chiama come due suoi file) non c'è nessun file.
    let Some(item) = list_item(walker, el) else { return Sotto::Niente };
    match picked_of(&item, x, y, &same).or_else(|| by_type(auto, &item, &same)) {
        Some(path) => Sotto::File(path),
        None => Sotto::Uguali(same),
    }
}

/// La voce dell'elenco che contiene l'elemento sotto il cursore (il nome, l'icona o una colonna).
unsafe fn list_item(walker: &IUIAutomationTreeWalker, el: &IUIAutomationElement) -> Option<IUIAutomationElement> {
    let mut el = el.clone();
    for _ in 0..6 {
        if el.CurrentControlType().is_ok_and(|t| t == UIA_ListItemControlTypeId || t == UIA_DataItemControlTypeId) {
            return Some(el);
        }
        el = walker.GetParentElement(&el).ok()?;
    }
    None
}

/// Il file della voce, letto dalla selezione di Esplora file (o del desktop).
unsafe fn picked_of(item: &IUIAutomationElement, x: i32, y: i32, same: &[PathBuf]) -> Option<PathBuf> {
    let pattern: IUIAutomationSelectionItemPattern = item.GetCurrentPatternAs(UIA_SelectionItemPatternId).ok()?;
    let selected = || -> Vec<PathBuf> {
        let all = shell_selection(x, y).unwrap_or_default();
        same.iter().filter(|p| all.iter().any(|q| same_path(p, q))).cloned().collect()
    };
    if !pattern.CurrentIsSelected().ok()?.as_bool() {
        pattern.Select().ok()?;
        return wait_for(|| only(selected()));
    }
    let before = selected();
    if before.len() < 2 {
        return only(before);
    }
    // Sono scelti tutti: si toglie per un attimo la voce cliccata, si guarda chi manca e la si rimette.
    pattern.RemoveFromSelection().ok()?;
    let path = wait_for(|| {
        let now = selected();
        only(before.iter().filter(|p| !now.contains(p)).cloned().collect())
    });
    let _ = pattern.AddToSelection();
    wait_for(|| (selected().len() == before.len()).then_some(()));
    path
}

/// Il solo file che si legge così e ha il tipo scritto nella riga (le colonne della vista Dettagli).
unsafe fn by_type(auto: &IUIAutomation, item: &IUIAutomationElement, same: &[PathBuf]) -> Option<PathBuf> {
    let cells = item.FindAll(TreeScope_Descendants, &auto.CreateTrueCondition().ok()?).ok()?;
    let mut texts = Vec::new();
    for i in 0..cells.Length().unwrap_or(0).min(60) {
        let Ok(cell) = cells.GetElement(i) else { continue };
        texts.extend(cell.CurrentName().ok().map(|n| n.to_string()));
        if let Ok(value) = cell.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
            texts.extend(value.CurrentValue().ok().map(|v| v.to_string()));
        }
    }
    only(same.iter().filter(|p| shell_text(p, SHGFI_TYPENAME).is_some_and(|t| texts.iter().any(|x| x.trim() == t))).cloned().collect())
}

/// Come Esplora file scrive il nome del file (SHGFI_DISPLAYNAME) o il suo tipo (SHGFI_TYPENAME).
fn shell_text(path: &std::path::Path, what: SHGFI_FLAGS) -> Option<String> {
    unsafe {
        let mut info = SHFILEINFOW::default();
        let name = HSTRING::from(path.as_os_str());
        if SHGetFileInfoW(&name, Default::default(), Some(&mut info), std::mem::size_of::<SHFILEINFOW>() as u32, what) == 0 {
            return None;
        }
        // La struttura è impacchettata su Windows a 32 bit: si copia prima di leggerla.
        let text = if what == SHGFI_TYPENAME { info.szTypeName.to_vec() } else { info.szDisplayName.to_vec() };
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        Some(String::from_utf16_lossy(&text[..end])).filter(|t| !t.is_empty())
    }
}

fn only(mut paths: Vec<PathBuf>) -> Option<PathBuf> {
    if paths.len() == 1 { paths.pop() } else { None }
}

fn same_path(a: &std::path::Path, b: &std::path::Path) -> bool {
    a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// Esplora file è un altro programma: la selezione nuova può arrivare un attimo dopo.
fn wait_for<T>(ready: impl Fn() -> Option<T>) -> Option<T> {
    for _ in 0..10 {
        if let Some(v) = ready() {
            return Some(v);
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    None
}

// L'elemento più piccolo della finestra che contiene il punto: la voce del file sotto il cursore.
fn element_from_window(auto: &IUIAutomation, hwnd: HWND, x: i32, y: i32) -> Option<IUIAutomationElement> {
    unsafe {
        if hwnd.0.is_null() {
            return None;
        }
        let root = auto.ElementFromHandle(hwnd).ok()?;
        let all = root.FindAll(TreeScope_Descendants, &auto.CreateTrueCondition().ok()?).ok()?;
        let mut best: Option<(i64, IUIAutomationElement)> = None;
        for i in 0..all.Length().unwrap_or(0).min(5000) {
            let Ok(el) = all.GetElement(i) else { continue };
            let Ok(r) = el.CurrentBoundingRectangle() else { continue };
            if x < r.left || x >= r.right || y < r.top || y >= r.bottom {
                continue;
            }
            let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
            if best.as_ref().map_or(true, |(a, _)| area < *a) {
                best = Some((area, el));
            }
        }
        best.map(|(_, el)| el)
    }
}

fn resolve_names(x: i32, y: i32, names: &[String]) -> Sotto {
    for name in names {
        let text = name.trim().trim_matches('"');
        let path = PathBuf::from(text);
        if path.is_file() {
            return Sotto::File(path);
        }
    }
    let mut dirs = Vec::new();
    dirs.extend(shell_dir(x, y));
    for name in names {
        if let Some(dir) = address_dir(name) {
            dirs.push(dir);
        }
    }
    let found = first_match(&dirs, names);
    if !matches!(found, Sotto::Niente) || !on_desktop(x, y) {
        return found;
    }
    let mut desks = Vec::new();
    if let Some(dir) = known_folder(&FOLDERID_Desktop) {
        desks.push(dir);
    }
    if let Some(dir) = known_folder(&FOLDERID_PublicDesktop) {
        desks.push(dir);
    }
    first_match(&desks, names)
}

// La cartella aperta nella finestra di Esplora file sotto il cursore: quella della scheda in vista, oppure (se non si
// capisce quale sia) di tutte le schede.
// IShellWindows funziona tra processi: Esplora file non gira dentro Cedro.
fn shell_dir(x: i32, y: i32) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    unsafe {
        let hwnd = WindowFromPoint(POINT { x, y });
        if hwnd.0.is_null() {
            return dirs;
        }
        let root = GetAncestor(hwnd, GA_ROOT);
        let root = if root.0.is_null() { hwnd } else { root };
        let Ok(windows): windows::core::Result<IShellWindows> = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) else {
            return dirs;
        };
        let count = windows.Count().unwrap_or(0);
        for i in 0..count {
            let Ok(item) = windows.Item(&VARIANT::from(i)) else { continue };
            let Ok(browser) = item.cast::<IWebBrowser2>() else { continue };
            if browser.HWND().map(|h| h.0 as isize).unwrap_or(0) != root.0 as isize {
                continue;
            }
            let Some(dir) = browser.LocationURL().ok().and_then(|url| path_from_file_url(&url.to_string())).filter(|d| d.is_dir()) else { continue };
            if shell_browser(&item).and_then(|tab| tab.GetWindow().ok()).is_some_and(|pane| pane == hwnd || IsChild(pane, hwnd).as_bool()) {
                return vec![dir];
            }
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

fn path_from_file_url(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let (host, path) = match rest.strip_prefix('/') {
        Some(local) => ("", local),
        None => rest.split_once('/').unwrap_or((rest, "")),
    };
    let mut bytes = Vec::with_capacity(path.len());
    let raw = path.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            if let Some(v) = std::str::from_utf8(&raw[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                bytes.push(v);
                i += 3;
                continue;
            }
        }
        bytes.push(if raw[i] == b'/' { b'\\' } else { raw[i] });
        i += 1;
    }
    let text = String::from_utf8(bytes).ok()?;
    Some(PathBuf::from(if host.is_empty() { text } else { format!(r"\\{host}\{text}") }))
}

fn address_dir(name: &str) -> Option<PathBuf> {
    let text = name.trim();
    if let Some((_, rest)) = text.split_once(": ") {
        let path = PathBuf::from(rest.trim());
        if path.is_dir() {
            return Some(path);
        }
    }
    let path = PathBuf::from(text);
    if text.contains('\\') && path.is_dir() {
        return Some(path);
    }
    None
}

/// Il primo nome, dal più vicino al cursore, che vale per un file di quelle cartelle.
fn first_match(dirs: &[PathBuf], names: &[String]) -> Sotto {
    for name in names {
        let label = name.trim();
        if label.is_empty() || label.len() > 240 || label.contains('\\') || label.contains('/') || label.contains(':') {
            continue;
        }
        let mut found: Vec<PathBuf> = Vec::new();
        for dir in dirs {
            for path in cedro::sotto_cursore::candidati(dir, label, |p| shell_text(p, SHGFI_DISPLAYNAME)) {
                if !found.iter().any(|f| same_path(f, &path)) {
                    found.push(path);
                }
            }
        }
        match found.len() {
            0 => {}
            1 => return Sotto::File(found.remove(0)),
            _ => return Sotto::Uguali(found),
        }
    }
    Sotto::Niente
}

fn known_folder(id: &windows_core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let text = p.to_string().ok()?;
        CoTaskMemFree(Some(p.0 as *const _));
        Some(PathBuf::from(text))
    }
}

/// Pixel per unità della tavola della ruota: densità dello schermo per lo zoom dell'interfaccia.
fn wheel_scale() -> f32 {
    unsafe { GetDpiForSystem() as f32 / 96.0 * cedro::ui::ZOOM }
}

/// Le fette del file e del modo, nell'ordine in cui si vedono.
fn wheel_list(kind: Kind, mode: Mode) -> Vec<Slice> {
    cedro::ui::wheel::list(kind, mode)
}

thread_local! {
    static GLYPHS: RefCell<GlyphCache> = RefCell::new(GlyphCache::new());
}

/// L'anteprima del file, preparata da un altro thread: aspetta qui finché la ruota non la prende.
static THUMB: Mutex<Option<(PathBuf, cedro::ui::gfx::Image)>> = Mutex::new(None);
const WM_WHEEL_THUMB: u32 = WM_APP + 40;

/// L'aspetto della ruota per i file e il modo dati, con le impostazioni di ora.
fn new_look(paths: &[PathBuf], mode: Mode) -> WheelUi {
    let s = read_settings();
    let kind = paths.first().map(|p| kind_of(p)).unwrap_or(Kind::Other);
    let mut ui = WheelUi::new(kind, mode_code(mode) as u8 - 1, s.simple);
    ui.modes_on = [s.key_shift, s.key_ctrl, s.key_alt];
    ui.quality = s.quality;
    ui.beside = if s.dest == cedro::Dest::Same { cedro::ui::wheel::Beside::Locked } else { cedro::ui::wheel::Beside::Off };
    ui.dest_note = match s.dest {
        cedro::Dest::Same => "Copia accanto all'originale".to_string(),
        cedro::Dest::Sub => "Copia nella cartella «Cedro»".to_string(),
        cedro::Dest::Fixed => {
            let name = std::path::Path::new(s.dest_dir.trim()).file_name().and_then(|n| n.to_str()).unwrap_or("la cartella scelta").to_string();
            format!("Copia in {name}")
        }
    };
    set_look_file(&mut ui, paths);
    ui
}

fn set_look_file(ui: &mut WheelUi, paths: &[PathBuf]) {
    let Some(first) = paths.first() else { return };
    ui.has_file = true;
    ui.files = same_kind_paths(paths).len();
    ui.name = if paths.len() > 1 { format!("{} (+{})", cedro::ui::wheel::file_name_of(first), paths.len() - 1) } else { cedro::ui::wheel::file_name_of(first) };
}

/// Prepara in un thread la miniatura del primo file e avverte la ruota quando è pronta.
fn load_thumb(wheel: HWND, paths: &[PathBuf]) {
    let Some(first) = paths.first().cloned() else { return };
    let raw = wheel.0 as isize;
    std::thread::spawn(move || {
        if let Some(img) = cedro::ui::media::thumb_of(&first, 420) {
            *THUMB.lock().unwrap_or_else(|e| e.into_inner()) = Some((first, img));
            unsafe {
                let _ = PostMessageW(Some(HWND(raw as *mut _)), WM_WHEEL_THUMB, WPARAM(0), LPARAM(0));
            }
        }
    });
}

/// Misure in pixel della ruota nuova: (larghezza, altezza, centro x, centro y).
fn look_metrics(ui: &WheelUi, scale: f32) -> (i32, i32, i32, i32) {
    let (w, h) = ui.size();
    let (cx, cy) = ui.center();
    ((w * scale).ceil() as i32, (h * scale).ceil() as i32, (cx * scale).round() as i32, (cy * scale).round() as i32)
}

fn open_wheel(x: i32, y: i32, mode: Mode, paths: Vec<PathBuf>, chord: bool) {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("CedroWheel");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wheel_proc),
            hInstance: instance.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let scale = wheel_scale();
        let look = new_look(&paths, mode);
        let (ww, wh, cxp, cyp) = look_metrics(&look, scale);
        let (left, top) = clamp_origin(x - cxp, y - cyp, ww, wh);
        let hwnd = match CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
            class,
            w!("Cedro"),
            WS_POPUP,
            left,
            top,
            ww,
            wh,
            None,
            None,
            Some(instance.into()),
            None,
        ) {
            Ok(hwnd) => hwnd,
            Err(e) => {
                append_log(&format!("ruota non aperta: {e}"));
                return;
            }
        };
        let target: IDropTarget = CedroDrop { hwnd: hwnd.0 as isize }.into();
        SESSION.with(|s| {
            let mut g = s.borrow_mut();
            g.wheel = hwnd;
            g.anchor_x = left + cxp;
            g.anchor_y = top + cyp;
            g.org_x = left;
            g.org_y = top;
            g.scale = scale;
            g.look = Some(look);
            g.mode = mode;
            g.hover = -1;
            g.paths = paths.clone();
            g.chord = chord;
            g.armed = true;
            g.target = Some(target.clone());
        });
        if let Err(e) = RegisterDragDrop(hwnd, &target) {
            append_log(&format!("drop non registrato: {e}"));
        }
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        load_thumb(hwnd, &paths);
        paint_wheel(hwnd);
    }
}

fn clamp_origin(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let x = x.clamp(vx, (vx + vw - w).max(vx));
        let y = y.clamp(vy, (vy + vh - h).max(vy));
        (x, y)
    }
}

fn refresh_wheel() {
    SESSION.with(|s| {
        let mut g = s.borrow_mut();
        let hwnd = g.wheel;
        if hwnd.0.is_null() {
            return;
        }
        // Un modo nuovo (Shift, Ctrl, Alt) o i file arrivati dopo: la ruota rifà le sue fette.
        let kind = g.paths.first().map(|p| kind_of(p)).unwrap_or(Kind::Other);
        let (code, paths) = (mode_code(g.mode) as u8 - 1, g.paths.clone());
        if let Some(ui) = g.look.as_mut() {
            ui.set_kind_mode(kind, code);
            set_look_file(ui, &paths);
        }
        drop(g);
        paint_wheel(hwnd);
    });
}

fn close_wheel() {
    let (hwnd, target_hwnd) = SESSION.with(|s| {
        let mut g = s.borrow_mut();
        let hwnd = g.wheel;
        g.wheel = HWND::default();
        g.armed = false;
        g.chord = false;
        g.rdown = false;
        g.rmoved = false;
        g.paths.clear();
        g.hover = -1;
        g.target = None;
        g.look = None;
        (hwnd, hwnd)
    });
    if target_hwnd.0.is_null() {
        return;
    }
    unsafe {
        let msg = HWND(HMSG.load(Ordering::Relaxed) as *mut _);
        let _ = KillTimer(Some(msg), 9);
        let _ = RevokeDragDrop(hwnd);
        let _ = DestroyWindow(hwnd);
    }
}

fn on_drop() {
    let job = SESSION.with(|s| {
        let g = s.borrow();
        let quality = g.look.as_ref().map_or(g.quality, |u| u.quality);
        let beside = g.look.as_ref().is_some_and(|u| u.beside == cedro::ui::wheel::Beside::On);
        (g.paths.clone(), g.hover, g.mode, quality, beside)
    });
    let (all, hover, mode, quality, beside) = job;
    close_wheel();
    if all.is_empty() || hover < 0 {
        return;
    }
    let kind = kind_of(&all[0]);
    let list = wheel_list(kind, mode);
    let Some(&slice) = list.get(hover as usize) else {
        return;
    };
    if slice.id == "none" {
        balloon("Niente da fare su questo file");
        return;
    }
    if slice.id == "path" {
        let text = all.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\r\n");
        copy_text(&text);
        balloon(&text);
        return;
    }
    // Le conversioni girano fuori da questo thread, che ospita gli hook globali e le finestre:
    // tenerlo occupato bloccherebbe mouse e tastiera di tutto il sistema, e Windows staccherebbe gli hook.
    std::thread::spawn(move || {
        // Un lavoro alla volta, come prima: il secondo aspetta che finisca il primo.
        let _turn = cedro::resources::acquire(None).expect("uncancellable wheel job");
        // Lo stesso COM del thread del vassoio: ShellExecuteW lo vuole per aprire Esplora file sul file giusto.
        let com = unsafe { OleInitialize(None) }.is_ok();
        run_wheel_job(&all, slice, quality, beside);
        if com {
            unsafe { OleUninitialize() };
        }
    });
}


/// Il lavoro scelto sulla ruota, file per file, con la linea di avanzamento e il fumetto finale.
fn run_wheel_job(all: &[PathBuf], slice: Slice, quality: u8, beside: bool) {
    let paths = if matches!(slice.id, "dup" | "zip" | "pack") { all.to_vec() } else { same_kind_paths(all) };
    let skipped = all.len().saturating_sub(paths.len());
    let mut notes = Vec::new();
    let mut last_out = None;
    let mut failed = None;
    let mut resto = 0;
    let mut falliti = 0;
    let name = |p: &std::path::Path| p.file_name().and_then(|s| s.to_str()).unwrap_or("file").to_string();
    let name = move |p: &std::path::Path| cedro::i18n::lit(&name(p));
    let progress_label = |i: usize, p: &std::path::Path| {
        if paths.len() == 1 {
            format!("{} → {}", name(p), slice.label)
        } else {
            format!("{} di {} · {}", i + 1, paths.len(), name(p))
        }
    };
    if matches!(slice.id, "merge" | "figure" | "pack") {
        crate::progress_win::start(1, &format!("{} file → {}", paths.len(), slice.label));
    } else if let Some(first) = paths.first() {
        crate::progress_win::start(paths.len(), &progress_label(0, first));
    }
    if matches!(slice.id, "merge" | "figure" | "pack") {
        // Unire e la figura sono un lavoro solo: tutti i file in uno, nell'ordine dei nomi.
        let out_dir = if beside { paths.first().and_then(|p| p.parent()) } else { None };
        let one = |paths: &[PathBuf]| match slice.id {
            "figure" => cedro::figure_paths(paths, out_dir),
            "pack" => cedro::package_paths(paths, out_dir),
            _ => cedro::merge_paths(paths, out_dir),
        };
        match cedro::ui::model::guarded(|| one(&paths).map_err(|e| e.0)) {
            Ok(out) => {
                notes.push(format!("{} · {}", name(&out.path), out.message));
            crate::progress_win::produced(&out.path);
                last_out = Some(out.path);
            }
            Err(e) => {
                failed.get_or_insert_with(|| e.clone());
                notes.push(e);
            }
        }
    } else {
        // Le foto vanno su più processori insieme: la linea conta quelle finite.
        for esito in cedro::lotto::converti(&paths, slice.id, quality, beside, &|i, fatti| crate::progress_win::step(fatti, &progress_label(fatti.min(paths.len() - 1), &paths[i]))) {
            match esito {
                Some(Ok(out)) => {
                    notes.push(format!("{} · {}", name(&out.path), out.message));
                    crate::progress_win::produced(&out.path);
                    last_out = Some(out.path);
                }
                // «Annulla» premuto prima di arrivarci: il file resta com'è.
                None => resto += 1,
                Some(Err(e)) => {
                    falliti += 1;
                    failed.get_or_insert_with(|| e.clone());
                    notes.push(e);
                }
            }
        }
    }
    let fermato = (resto > 0).then(|| cedro::ui::model::testo_fermato(paths.len() - resto - falliti, resto, falliti));
    match &failed {
        _ if fermato.is_some() => crate::progress_win::fermato(paths.len() - resto, fermato.as_deref().unwrap_or_default()),
        Some(e) => crate::progress_win::finish(false, &format!("Errore · {e}")),
        None if paths.len() == 1 => crate::progress_win::finish(true, &format!("✓ Fatto · {}", last_out.as_deref().map(name).unwrap_or_default())),
        None => crate::progress_win::finish(true, &format!("✓ Fatto · {} file in {}", paths.len(), slice.label)),
    }
    // Prima dell'elenco: il fumetto è corto e in fondo l'avviso non si vedrebbe.
    let avviso = match skipped {
        0 => String::new(),
        1 => "\n1 file di altro tipo lasciato stare".to_string(),
        n => format!("\n{n} file di altro tipo lasciati stare"),
    };
    let summary = if let Some(f) = &fermato {
        format!("{f}{avviso}\n{}", notes.join("\n")).trim_end().to_string()
    } else if notes.len() == 1 {
        format!("{}{avviso}", notes.remove(0))
    } else {
        format!("{} file{avviso}\n{}", notes.len(), notes.join("\n"))
    };
    append_log(&summary);
    let settings = read_settings();
    if settings.notify {
        // Il fumetto sta nello stesso angolo della linea verde e la coprirebbe: prima la linea, poi il fumetto.
        if settings.progress && (failed.is_none() || fermato.is_some()) {
            std::thread::sleep(crate::progress_win::quanto_resta(fermato.is_some()) + std::time::Duration::from_millis(300));
        }
        balloon(&summary);
    }
    if let (true, Some(out)) = (settings.reveal, last_out) {
        reveal_in_explorer(&out);
    }
}

/// Apre Esplora file sulla cartella del file nuovo, con il file selezionato.
fn reveal_in_explorer(path: &std::path::Path) {
    let args = HSTRING::from(format!("/select,\"{}\"", path.display()));
    unsafe {
        ShellExecuteW(None, w!("open"), w!("explorer.exe"), &args, None, SW_SHOWNORMAL);
    }
}

unsafe extern "system" fn wheel_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_PAINT {
        paint_wheel(hwnd);
        let _ = ValidateRect(Some(hwnd), None);
        return LRESULT(0);
    }
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    if msg == WM_WHEEL_THUMB {
        let ready = THUMB.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some((path, img)) = ready {
            SESSION.with(|s| {
                let mut g = s.borrow_mut();
                if g.paths.first() == Some(&path) {
                    if let Some(ui) = g.look.as_mut() {
                        ui.thumb = Some(img);
                    }
                }
            });
            paint_wheel(hwnd);
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// Disegna la ruota nuova e la mostra sulla finestra a strati.
fn paint_wheel_look(hwnd: HWND) {
    let frame = SESSION.with(|s| {
        let g = s.borrow();
        let ui = g.look.as_ref()?;
        let (pw, ph, _, _) = look_metrics(ui, g.scale);
        GLYPHS.with(|cache| {
            let mut cache = cache.borrow_mut();
            let mut p = cedro::ui::gfx::Painter::new(pw as u32, ph as u32, g.scale, Fonts::current(), &mut cache);
            ui.draw(&mut p);
            Some((p.bgra(), pw, ph))
        })
    });
    let Some((bgra, pw, ph)) = frame else { return };
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: pw,
            biHeight: -ph,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        if let Ok(bmp) = CreateDIBSection(Some(screen), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
            let old = SelectObject(mem, bmp.into());
            let size = SIZE { cx: pw, cy: ph };
            let origin = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
            let _ = UpdateLayeredWindow(hwnd, Some(screen), None, Some(&size), Some(mem), Some(&origin), COLORREF(0), Some(&blend), ULW_ALPHA);
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
        }
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
    }
}

fn paint_wheel(hwnd: HWND) {
    paint_wheel_look(hwnd);
}

fn set_hover(x: i32, y: i32) {
    SESSION.with(|s| {
        let mut g = s.borrow_mut();
        if g.wheel.0.is_null() {
            return;
        }
        let (lx, ly) = ((x - g.org_x) as f32 / g.scale, (y - g.org_y) as f32 / g.scale);
        let changed = g.look.as_mut().is_some_and(|u| u.pointer_move(lx, ly));
        g.hover = g.look.as_ref().map_or(-1, |u| u.hover);
        if changed {
            let hwnd = g.wheel;
            drop(g);
            paint_wheel(hwnd);
        }
    });
}

fn remember_paths(paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    SESSION.with(|s| {
        let mut g = s.borrow_mut();
        if g.paths.is_empty() {
            g.paths = paths.clone();
            let hwnd = g.wheel;
            drop(g);
            load_thumb(hwnd, &paths);
            refresh_wheel();
        }
    });
}

#[implement(IDropTarget)]
struct CedroDrop {
    hwnd: isize,
}

impl IDropTarget_Impl for CedroDrop_Impl {
    fn DragEnter(
        &self,
        pdataobj: Ref<IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        unsafe { *pdweffect = DROPEFFECT_COPY };
        if let Some(data) = pdataobj.as_ref() {
            if let Ok(paths) = paths_from(data) {
                remember_paths(paths);
            }
        }
        set_hover(pt.x, pt.y);
        Ok(())
    }

    fn DragOver(&self, _grfkeystate: MODIFIERKEYS_FLAGS, pt: &POINTL, pdweffect: *mut DROPEFFECT) -> Result<()> {
        unsafe { *pdweffect = DROPEFFECT_COPY };
        set_hover(pt.x, pt.y);
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Ref<IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        unsafe { *pdweffect = DROPEFFECT_COPY };
        if let Some(data) = pdataobj.as_ref() {
            if let Ok(paths) = paths_from(data) {
                remember_paths(paths);
            }
        }
        set_hover(pt.x, pt.y);
        let hwnd = HWND(HMSG.load(Ordering::Relaxed) as *mut _);
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_APP_DROP, WPARAM(0), LPARAM(self.hwnd));
        }
        Ok(())
    }
}

fn paths_from(data: &IDataObject) -> std::result::Result<Vec<PathBuf>, windows::core::Error> {
    unsafe {
        let format = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        let mut medium = data.GetData(&format)?;
        let hdrop = HDROP(medium.u.hGlobal.0);
        let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
        let mut paths = Vec::new();
        for i in 0..count {
            let len = DragQueryFileW(hdrop, i, None) as usize;
            let mut buf = vec![0u16; len + 1];
            DragQueryFileW(hdrop, i, Some(&mut buf));
            if let Some(0) = buf.last() {
                buf.pop();
            }
            paths.push(PathBuf::from(String::from_utf16_lossy(&buf)));
        }
        ReleaseStgMedium(&mut medium);
        Ok(paths)
    }
}

pub(crate) fn copy_text(text: &str) {
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        wide.push(0);
        let bytes = wide.len() * 2;
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, bytes) {
            let p = GlobalLock(h);
            let given = !p.is_null() && {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p as *mut u16, wide.len());
                let _ = GlobalUnlock(h);
                SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(h.0))).is_ok()
            };
            // La memoria passa al sistema solo se SetClipboardData riesce.
            if !given {
                let _ = GlobalFree(Some(h));
            }
        }
        let _ = CloseClipboard();
    }
}

fn balloon(text: &str) {
    unsafe {
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = HWND(HMSG.load(Ordering::Relaxed) as *mut _);
        nid.uID = 1;
        nid.uFlags = NIF_INFO;
        nid.dwInfoFlags = NIIF_INFO;
        copy_wide(&mut nid.szInfoTitle, "Cedro");
        copy_wide(&mut nid.szInfo, &cedro::i18n::tr_righe(text).chars().take(180).collect::<String>());
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn add_tray(hwnd: HWND) -> std::result::Result<(), String> {
    unsafe {
        let icon = SESSION.with(|s| s.borrow().icon);
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = icon;
        copy_wide(&mut nid.szTip, "Cedro");
        Shell_NotifyIconW(NIM_ADD, &nid).ok().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Chiude questo Cedro (la tray e le finestre): serve all'aggiornamento della versione portable, che si riapre da sola.
pub(crate) fn quit_tray() {
    unsafe {
        let hwnd = HWND(HMSG.load(Ordering::Relaxed) as *mut _);
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

fn remove_tray(hwnd: HWND) {
    unsafe {
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_menu(hwnd: HWND) {
    unsafe {
        let Some(mut menu) = crate::winmenu::Menu::new() else { return };
        menu.header(&format!("Cedro {}", update::CURRENT));
        if let Some((fatti, totale)) = cedro::lotto::ruota_in_corso() {
            menu.stop(8, &format!("Ferma la conversione ({fatti} di {totale})"));
        }
        menu.separator();
        menu.item(7, "Conversioni…", false);
        menu.item(5, "Impostazioni…", false);
        menu.item(6, "Guida…", false);
        menu.item(3, "Controlla aggiornamenti", false);
        menu.item(4, "Avvio automatico", autostart_enabled());
        menu.separator();
        menu.item(1, "Esci", false);
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        menu.show(hwnd, pt.x, pt.y);
    }
}

/// Vero se c'è un altro Cedro in esecuzione oltre a questo (una conversione in corso): l'installatore lo chiuderebbe.
/// Vero se si può scrivere nella cartella di cedro.exe: falso quando è installato per tutti gli utenti.
fn install_dir_writable() -> bool {
    let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.to_path_buf())) else { return true };
    let probe = dir.join(format!(".cedro-scrivibile-{}", std::process::id()));
    match std::fs::File::create(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(e) => e.kind() != std::io::ErrorKind::PermissionDenied,
    }
}

fn other_cedro_running() -> bool {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq cedro.exe", "/FO", "CSV", "/NH"])
        .creation_flags(0x0800_0000)
        .output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().matches("cedro.exe").count() > 1)
}

/// Dal menu risponde sempre. In automatico (avvio, ogni 24 ore) lavora in silenzio e a priorità bassa:
/// aspetta che il computer abbia finito di avviarsi, installa senza finestre e avvisa solo a cose fatte.
pub(crate) fn check_updates(manual: bool) {
    std::thread::spawn(move || {
        if !manual {
            update::background_priority();
            std::thread::sleep(std::time::Duration::from_secs(120));
        }
        // Un aggiornamento sta già scaricando: niente secondo download, dal menu si dice a che punto è.
        if let Some(stato) = update::avanzamento() {
            if manual {
                post_update(UpdateNews::Note(stato));
            }
            return;
        }
        let news = match update::check() {
            Ok(Some(release)) if manual => UpdateNews::Found { release, manual },
            // Cedro installato per tutti gli utenti (in Programmi): l'installatore chiederebbe i permessi di
            // amministratore, quindi niente aggiornamento silenzioso: si chiede come dal menu (e «No» salta la versione).
            Ok(Some(release)) if !install_dir_writable() => UpdateNews::Found { release, manual: false },
            Ok(Some(release)) => {
                // Mai in mezzo a una conversione (di un altro Cedro o della ruota di questo): riprova fra qualche minuto.
                // Il blocco resta preso fino al lancio dell'installatore, così non ne parte una nuova nel frattempo.
                for _ in 0..13 {
                    if !other_cedro_running() {
                        if let Some(_idle) = cedro::resources::try_acquire() {
                            if let Err(e) = crate::cli::install_silent(&release) {
                                append_log(&format!("aggiornamento: {e}"));
                            } else {
                                // L'installatore chiude questo Cedro fra poco: fino ad allora nessuna conversione nuova.
                                // (La versione portable si riapre già da sola: qui non si arriva.)
                                std::thread::sleep(std::time::Duration::from_secs(60));
                            }
                            return;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_secs(300));
                }
                return;
            }
            Ok(_) if manual => UpdateNews::Note(format!("Hai già l'ultima versione ({}).", update::CURRENT)),
            Err(e) if manual => UpdateNews::Note(e),
            Err(e) => {
                append_log(&format!("aggiornamenti: {e}"));
                return;
            }
            Ok(_) => return,
        };
        post_update(news);
    });
}

fn post_update(news: UpdateNews) {
    if let Ok(mut slot) = UPDATE.lock() {
        *slot = Some(news);
    }
    unsafe {
        let hwnd = HWND(HMSG.load(Ordering::Relaxed) as *mut _);
        let _ = PostMessageW(Some(hwnd), WM_APP_UPDATE, WPARAM(0), LPARAM(0));
    }
}

fn on_update(hwnd: HWND) {
    let Some(news) = UPDATE.lock().ok().and_then(|mut slot| slot.take()) else { return };
    let (release, manual) = match news {
        UpdateNews::Note(text) => return balloon(&text),
        UpdateNews::Found { release, manual } => (release, manual),
    };
    let text = format!(
        "È disponibile Cedro {}. Hai la {}.\n\nVuoi aggiornare adesso?",
        release.version,
        update::CURRENT
    );
    let wide: Vec<u16> = cedro::i18n::tr(&text).encode_utf16().chain(std::iter::once(0)).collect();
    let answer = unsafe {
        let _ = SetForegroundWindow(hwnd);
        MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()), w!("Cedro"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND)
    };
    if answer != IDYES {
        if !manual {
            update::skip(&release.version);
        }
        return;
    }
    if let Some(stato) = update::avanzamento() {
        return balloon(&stato);
    }
    balloon(&format!("Scarico Cedro {}…", release.version));
    std::thread::spawn(move || {
        // Detto sì, niente procedura guidata: lo stesso aggiornamento silenzioso dell'automatico.
        // L'installatore chiude Cedro, lo riapre, e il Cedro nuovo avvisa con una notifica.
        if let Err(e) = crate::cli::install_silent(&release) {
            append_log(&format!("aggiornamento: {e}"));
            post_update(UpdateNews::Note(format!("Aggiornamento non riuscito: {e}")));
        }
    });
}

/// Portable con l'avvio automatico scritto da una versione di prima (senza `tray`): con la regola nuova
/// all'accesso aprirebbe la finestra. Si corregge la voce, solo se è proprio quella di questo cedro.exe.
fn fix_portable_autostart() {
    if !cedro::portable::is_portable() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let mut buf = vec![0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let ok = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, w!("Cedro"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)).is_ok()
    };
    if !ok {
        return;
    }
    let n = (len as usize / 2).saturating_sub(1).min(buf.len());
    let value = String::from_utf16_lossy(&buf[..n]);
    if value.trim().eq_ignore_ascii_case(&format!("\"{}\"", exe.display())) {
        let _ = set_autostart(true);
    }
}

pub(crate) fn autostart_enabled() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, w!("Cedro"), RRF_RT_REG_SZ, None, None, None).is_ok() }
}

/// La stessa voce che scrive l'installatore quando si spunta l'avvio con Windows.
pub(crate) fn set_autostart(on: bool) -> std::result::Result<(), String> {
    unsafe {
        let result = if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            // La portable senza argomenti apre la finestra: all'accesso le si chiede di restare nella tray.
            let args = if cedro::portable::is_portable() { " tray" } else { "" };
            let value: Vec<u16> =
                format!("\"{}\"{args}", exe.display()).encode_utf16().chain(std::iter::once(0)).collect();
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                w!("Cedro"),
                REG_SZ.0,
                Some(value.as_ptr() as *const _),
                (value.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, w!("Cedro"))
        };
        result.ok().map_err(|e| e.to_string())
    }
}

fn copy_wide(dest: &mut [u16], text: &str) {
    dest.fill(0);
    for (i, unit) in text.encode_utf16().take(dest.len().saturating_sub(1)).enumerate() {
        dest[i] = unit;
    }
}

/// L'icona dell'area di notifica: la stessa dell'exe (prima risorsa), alla misura che Windows chiede per la barra.
fn make_icon() -> windows::core::Result<HICON> {
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let (w, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        let icon = LoadImageW(Some(instance), PCWSTR(1usize as *const u16), IMAGE_ICON, w, h, LR_DEFAULTCOLOR)?;
        Ok(HICON(icon.0))
    }
}
