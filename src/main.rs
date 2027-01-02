#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]
#[cfg(debug_assertions)] mod pila;
mod actualiza; mod burbuja; mod rutinas; mod navega; mod encargos; mod alterna; mod app; mod audio; mod bus; mod busca; mod latido; mod centro; mod goxlr; mod habla; mod apodos; mod guia; mod consola; mod ia; mod ollama; mod ajustes; mod prepara; mod oreja; mod directo; mod gesto; mod discord; mod llamada; mod manos; mod mando; mod corre; mod carril; mod laya; mod llano; mod vida; mod spoti; mod voz; mod instala; mod menu; mod modos; mod ordenes; mod uso; mod porta; mod musica; mod prof; mod demo; mod fx; mod gfx; mod glass; mod hook; mod icons; mod media; mod melt; mod ambient; mod frases; mod walls; mod notif; mod overlay; mod panels; mod shell; mod state; mod sysinfo; mod taskbar; mod tray; mod ui; mod zones;

use app::App;
use std::cell::RefCell;
use std::io::Write;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

/// Ejecuta sobre la app si no está ya en uso (las llamadas de Windows pueden reentrar).
fn with<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }

fn xy(l: LPARAM) -> (i32, i32) { (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32) }

unsafe extern "system" fn bar_proc(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
    let on = |f: &mut dyn FnMut(&mut App, usize)| { with(|a| if let Some(b) = a.bar_of(w) { f(a, b) }); LRESULT(0) };
    let (x, y) = xy(lp);
    match m {
        WM_MOUSEMOVE => on(&mut |a, b| a.mouse_move(b, x, y)),
        0x02A3 => on(&mut |a, b| a.mouse_leave(b)),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => on(&mut |a, b| a.down(b, x, y)),
        WM_LBUTTONUP => on(&mut |a, b| a.up(b, x, y, 0)),
        WM_RBUTTONUP => on(&mut |a, b| a.up(b, x, y, 1)),
        WM_MBUTTONUP => on(&mut |a, b| a.up(b, x, y, 2)),
        WM_MOUSEWHEEL => { let d = (wp.0 >> 16) as i16 as f32 / 120.0; let mut p = windows::Win32::Foundation::POINT { x: lp.0 as i16 as i32, y: (lp.0 >> 16) as i16 as i32 }; let _ = windows::Win32::Graphics::Gdi::ScreenToClient(w, &mut p); on(&mut |a, b| a.wheel(b, p.x, p.y, d)) }
        WM_MOUSEACTIVATE => { let open = with(|a| a.open_panel().is_some()).unwrap_or(false); LRESULT(if open { MA_ACTIVATE } else { MA_NOACTIVATE } as isize) }
        WM_KEYDOWN => { if with(|a| a.key(VIRTUAL_KEY(wp.0 as u16))).unwrap_or(false) { let mut q = MSG::default(); let _ = PeekMessageW(&mut q, Some(w), WM_CHAR, WM_CHAR, PM_REMOVE); } LRESULT(0) }
        WM_CHAR => {
            thread_local!(static HI: std::cell::Cell<u16> = const { std::cell::Cell::new(0) });
            let u = wp.0 as u16;
            if (0xD800..0xDC00).contains(&u) { HI.set(u) } else if let Some(Ok(c)) = char::decode_utf16([HI.take(), u].into_iter().filter(|v| *v != 0)).last() { with(|a| a.char(c)); }
            LRESULT(0)
        }
        WM_SETCURSOR => { let _ = SetCursor(LoadCursorW(None, IDC_ARROW).ok()); LRESULT(1) }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => { let _ = windows::Win32::Graphics::Gdi::ValidateRect(Some(w), None); LRESULT(0) }
        // Con el teclado en nuestra ventana, Alt abriría un menú que no existe y Alt + F4 se llevaría la barra
        WM_SYSCOMMAND if wp.0 & 0xFFF0 == SC_KEYMENU as usize => LRESULT(0),
        WM_CLOSE => LRESULT(0),
        _ => DefWindowProcW(w, m, wp, lp),
    }
} }

/// Nuestro Alt + Tab: solo atiende al ratón; el teclado lo lleva el gancho.
unsafe extern "system" fn alt_proc(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
    match m {
        WM_LBUTTONUP => { let (x, y) = xy(lp); with(|a| a.alt_click(x, y)); LRESULT(0) }
        WM_MOUSEMOVE => { let p = xy(lp); with(|a| a.alt_over(Some(p))); LRESULT(0) }
        0x02A3 => { with(|a| a.alt_over(None)); LRESULT(0) }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => { let _ = windows::Win32::Graphics::Gdi::ValidateRect(Some(w), None); LRESULT(0) }
        // Con el teclado en nuestra ventana, Alt abriría un menú que no existe y Alt + F4 se llevaría la barra
        WM_SYSCOMMAND if wp.0 & 0xFFF0 == SC_KEYMENU as usize => LRESULT(0),
        WM_CLOSE => LRESULT(0),
        _ => DefWindowProcW(w, m, wp, lp),
    }
} }

/// Ventana del centro: buscador y chuleta.
unsafe extern "system" fn mid_proc(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
    let (x, y) = xy(lp);
    let mouse = |kind: u8| { with(|a| a.mid_mouse(kind, x, y)); LRESULT(0) };
    match m {
        WM_MOUSEMOVE => mouse(0),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => mouse(1),
        WM_LBUTTONUP => mouse(2),
        WM_RBUTTONUP => mouse(4),
        0x02A3 => { with(|a| a.mid_mouse(3, -1, -1)); LRESULT(0) }
        WM_MOUSEWHEEL => { let d = (wp.0 >> 16) as i16 as f32 / 120.0; with(|a| a.mid_wheel(d)); LRESULT(0) }
        WM_MOUSEACTIVATE => LRESULT(MA_ACTIVATE as isize),
        // Avisa ella misma: Windows no cuenta los cambios entre ventanas propias
        WM_ACTIVATE => { if wp.0 & 0xFFFF == 0 { bus::post(bus::Msg::MidOut) } LRESULT(0) }
        WM_KEYDOWN | WM_CHAR | WM_SETCURSOR | WM_ERASEBKGND | WM_PAINT => bar_proc(w, m, wp, lp),
        // Con el teclado en nuestra ventana, Alt abriría un menú que no existe y Alt + F4 se llevaría la barra
        WM_SYSCOMMAND if wp.0 & 0xFFF0 == SC_KEYMENU as usize => LRESULT(0),
        WM_CLOSE => LRESULT(0),
        _ => DefWindowProcW(w, m, wp, lp),
    }
} }

/// Burbuja de avisos: ni toma el teclado ni saca al juego de delante.
unsafe extern "system" fn bub_proc(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
    match m {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONUP | WM_RBUTTONUP => { with(|a| a.bub_click(m == WM_RBUTTONUP)); LRESULT(0) }
        WM_CLOSE => LRESULT(0),
        _ => DefWindowProcW(w, m, wp, lp),
    }
} }

unsafe extern "system" fn main_proc(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
    match m {
        bus::WM_BUS => { with(|a| a.drain()); LRESULT(0) }
        WM_TIMER => { if wp.0 == 9 { let _ = KillTimer(Some(w), 9); with(|a| a.make_bars()); } else { with(|a| a.timer(wp.0)); } LRESULT(0) }
        WM_CLIPBOARDUPDATE => { with(|a| a.copied()); LRESULT(0) }
        WM_HOTKEY => { with(|a| a.tile_here()); LRESULT(0) }
        // Los cambios de pantalla llegan a ráfagas: se rehace una sola vez al calmarse
        WM_DISPLAYCHANGE => { SetTimer(Some(w), 9, 400, None); LRESULT(0) }
        WM_QUERYENDSESSION => { with(|a| a.save_session()); LRESULT(1) }
        WM_CLOSE => { PostQuitMessage(0); LRESULT(0) }
        _ => {
            thread_local!(static TC: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
            // El Explorador se ha reiniciado: su barra vuelve a aparecer
            if TC.with(|t| *t) == m && !KEEP.load(std::sync::atomic::Ordering::Relaxed) { let b = taskbar::main_bar(); if BARRA.swap(b, std::sync::atomic::Ordering::Relaxed) != b { taskbar::hide(true); SetTimer(Some(w), 9, 1500, None); } }
            DefWindowProcW(w, m, wp, lp)
        }
    }
} }
static BARRA: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static KEEP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

unsafe extern "system" fn on_event(_: HWINEVENTHOOK, e: u32, w: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj != 0 || child != 0 { return }
    if e == EVENT_SYSTEM_MOVESIZESTART || e == EVENT_SYSTEM_MOVESIZEEND { return bus::post(bus::Msg::Move(w.0 as isize, e == EVENT_SYSTEM_MOVESIZESTART)) }
    if e == EVENT_SYSTEM_FOREGROUND { bus::post(bus::Msg::Foreground(w.0 as isize)) }
    if (e == EVENT_OBJECT_DESTROY || e == EVENT_OBJECT_HIDE) && fx::watched(w.0 as isize) { bus::post(bus::Msg::Gone(w.0 as isize)) }
    if e == EVENT_SYSTEM_MINIMIZESTART || e == EVENT_SYSTEM_MINIMIZEEND { return bus::post(bus::Msg::Iconic(w.0 as isize, e == EVENT_SYSTEM_MINIMIZESTART)) }
    // Solo interesan las ventanas de primer nivel
    if e != EVENT_OBJECT_DESTROY && unsafe { GetAncestor(w, GA_ROOT) } != w { return }
    if (e == EVENT_OBJECT_SHOW || e == EVENT_OBJECT_UNCLOAKED) && taskbar::is_banner(w) { return bus::post(bus::Msg::Banner) }
    if e == EVENT_OBJECT_SHOW && shell::is_task(w) { bus::post(bus::Msg::Shown(w.0 as isize)) }
    if e == EVENT_OBJECT_DESTROY || shell::is_task(w) || e == EVENT_OBJECT_HIDE || e == EVENT_OBJECT_CLOAKED || e == EVENT_SYSTEM_FOREGROUND {
        thread_local!(static LAST: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) });
        // Como mucho un aviso cada 60 ms; el temporizador recoge el último
        if LAST.get().is_none_or(|t| t.elapsed().as_millis() > 60) { LAST.set(Some(std::time::Instant::now())); bus::post(bus::Msg::Windows) }
    }
}

pub fn log(s: &str) { if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(state::dir().join("errores.txt")) { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; let _ = writeln!(f, "{}-{:02}-{:02} {:02}:{:02}:{:02} {s}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond); } }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let flag = |n: &str| args.iter().position(|a| a == n);
    std::panic::set_hook(Box::new(|i| log(&format!("{i}"))));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if let Some(i) = flag("--vigia") { return taskbar::guard(args[i + 1].parse().unwrap_or(0), args[i + 2].parse().unwrap_or(0)) }
        if let Some(i) = flag("--manos") { return ia::relay(args.get(i + 1).map_or("", |s| s)) }
        if flag("--fondo").is_some() { if let Err(e) = walls::run() { log(&format!("fondo: {e:?}")) } return }
        if flag("--laya").is_some() { return laya::casa() }
        if flag("--restaurar").is_some() { return taskbar::restore(0) }
        if let Some(i) = flag("--shot") { let _ = std::fs::create_dir_all(&args[i + 1]); if let Err(e) = demo::shots(&args[i + 1]) { eprintln!("{e:?}"); std::process::exit(1) } return }
        #[cfg(debug_assertions)]
        if flag("--llamada-falsa").is_some() { return llamada::fake() }
        #[cfg(debug_assertions)]
        if flag("--bandeja").is_some() { return demo::tray_log() }
        #[cfg(debug_assertions)]
        if flag("--franja").is_some() { return demo::strip() }
        if flag("--cerrar").is_some() { std::process::exit(!instala::close() as i32) }
        // El instalador es este mismo programa con otro nombre
        if flag("--instalar").is_some() || flag("--desinstalar").is_some() || (flag("--junto").is_none() && std::env::current_exe().is_ok_and(|e| instala::is_setup(&e))) { std::process::exit(instala::run(&args)) }
        // --junto: prueba la barra sin ocultar la de Windows; puede convivir con otra ya abierta
        let keep = flag("--junto").is_some();
        if !keep && FindWindowW(w!("RustydowsMain"), None).is_ok() { return }
        KEEP.store(keep, std::sync::atomic::Ordering::Relaxed);
        if let Err(e) = run(keep, flag("--segundos").and_then(|i| args[i + 1].parse().ok()), flag("--panel").map(|i| args[i + 1].clone())) { log(&format!("arranque: {e:?}")) }
    }
}

unsafe fn run(keep: bool, secs: Option<u32>, panel: Option<String>) -> Result<()> { unsafe {
    let inst: HINSTANCE = GetModuleHandleW(None)?.into();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(main_proc), hInstance: inst, hIcon: LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default(), lpszClassName: w!("RustydowsMain"), ..Default::default() });
    RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(bar_proc), hInstance: inst, lpszClassName: w!("RustydowsBar"), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
    RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(mid_proc), hInstance: inst, lpszClassName: w!("RustydowsCentro"), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(alt_proc), hInstance: inst, lpszClassName: w!("RustydowsAlterna"), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
    unsafe extern "system" fn plain(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe { DefWindowProcW(w, m, wp, lp) } }
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: inst, lpszClassName: w!("RustydowsZonas"), ..Default::default() });
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(bub_proc), hInstance: inst, lpszClassName: w!("RustydowsBurbuja"), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
    let main = CreateWindowExW(WS_EX_TOOLWINDOW, w!("RustydowsMain"), w!("Rustydows"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst), None)?;
    let old = taskbar::state();
    if !keep || (cfg!(debug_assertions) && std::env::var("RUSTY_VUELTA").is_ok()) {
        // El guardián arranca antes de tocar nada
        use std::os::windows::process::CommandExt;
        std::process::Command::new(std::env::current_exe().map_err(|_| Error::from(E_FAIL))?).args(["--vigia", &GetCurrentProcessId().to_string(), &old.to_string()]).creation_flags(0x0800_0000).spawn().map_err(|_| Error::from(E_FAIL))?;
        if !keep { BARRA.store(taskbar::main_bar(), std::sync::atomic::Ordering::Relaxed); taskbar::hide(true) }
    }
    let app = App::new(main, inst, keep)?;
    APP.with(|a| *a.borrow_mut() = Some(app));
    if !keep { tray::start(inst) }
    hook::start();
    let _ = RegisterHotKey(Some(main), 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'G' as u32);
    let ev = |a, b| SetWinEventHook(a, b, None, Some(on_event), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
    let hooks = [ev(EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND), ev(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), ev(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND), ev(EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE), ev(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE), ev(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED)];
    with(|a| a.drain());
    let t0 = std::time::Instant::now();
    if secs.is_some() { SetTimer(Some(main), 8, 250, None); }
    #[cfg(debug_assertions)]
    if panel.as_deref() == Some("Centro") { with(|a| a.hot('q')); }
    if let Some(p) = panel { if let Some(p) = ui::P::ALL.into_iter().find(|x| format!("{x:?}") == p) { with(|a| a.open_panel_on(0, p)); } }
    let mut m = MSG::default();
    #[cfg(debug_assertions)] pila::watch();
    latido::watch(main.0 as isize);
    if std::env::args().any(|a| a == "--vuelta") { with(|a| a.back()); }
    'l: loop {
        latido::busy(None);
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message == WM_QUIT { break 'l } latido::busy(Some(m.message)); let _ = TranslateMessage(&m); DispatchMessageW(&m); }
        if secs.is_some_and(|s| t0.elapsed().as_secs() >= s as u64) { break }
        // Con la gráfica llena por un juego, se espera a la imagen anterior sin dejar de atender al teclado y al ratón
        match with(|a| if !a.animating() { None } else { let ev = a.held(); if ev.is_none() { a.render() } Some(ev) }) {
            Some(Some(None)) => {}
            Some(Some(Some(ev))) => { latido::rest(); MsgWaitForMultipleObjects(Some(&[ev]), false, 100, QS_ALLINPUT); }
            _ => { latido::rest(); let _ = WaitMessage(); }
        }
    }
    for h in hooks { let _ = UnhookWinEvent(h); }
    if secs.is_some() { with(|a| println!("fotogramas: {}  bandeja: {}  barra original oculta: {}  avisos: {}  apps: {}  archivos: {}", a.frames, a.st.tray.len(), taskbar::hidden(), a.st.notifs.len(), a.st.all_apps.len(), a.st.files.len())); }
    if let Some(mut a) = APP.with(|a| a.borrow_mut().take()) { a.shutdown() }
    if !keep { tray::stop(); taskbar::restore(old) }
    Ok(())
} }
