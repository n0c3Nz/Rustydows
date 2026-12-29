//! Instalarse y desinstalarse, solo para este usuario y sin pedir permisos de administrador.
//! El instalador es el mismo programa: si el archivo se llama «…Setup.exe» enseña esta ventana.
use crate::gfx::*;
use crate::icons as ic;
use crate::state::*;
use crate::ui::*;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const VER: &str = env!("CARGO_PKG_VERSION");
const URL: &str = "https://github.com/n0c3Nz/Rustydows";
const KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Rustydows");
const DONE: u32 = WM_APP + 1;

fn folder(id: &GUID) -> std::result::Result<PathBuf, String> { unsafe {
    let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(|e| e.message())?;
    let s = p.to_string().map_err(|e| e.to_string());
    CoTaskMemFree(Some(p.0 as _));
    s.map(PathBuf::from)
} }
fn home() -> std::result::Result<PathBuf, String> { Ok(folder(&FOLDERID_LocalAppData)?.join("Programs").join("Rustydows")) }
pub fn exe() -> std::result::Result<PathBuf, String> { Ok(home()?.join("rustydows.exe")) }
fn link() -> std::result::Result<PathBuf, String> { Ok(folder(&FOLDERID_Programs)?.join("Rustydows.lnk")) }

/// ¿Se llama como el instalador? Los navegadores añaden cosas como « (1)» al descargarlo dos veces.
pub fn is_setup(p: &Path) -> bool { p.file_stem().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("setup")) }
fn same(a: &Path, b: &Path) -> bool { a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) }

/// Cierra la barra que haya abierta, como si se cerrara desde sus ajustes: así la de Windows vuelve bien.
pub fn close() -> bool { unsafe {
    let t = Instant::now();
    while let Ok(w) = FindWindowW(w!("RustydowsMain"), None) {
        if t.elapsed() > Duration::from_secs(20) { return false }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        let p = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid);
        let _ = PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0));
        let Ok(p) = p else { std::thread::sleep(Duration::from_millis(300)); continue };
        // Si no responde, su guardián devuelve la barra de Windows
        if WaitForSingleObject(p, 8000) != WAIT_OBJECT_0 { let _ = TerminateProcess(p, 1); WaitForSingleObject(p, 3000); }
        let _ = CloseHandle(p);
    }
    true
} }

fn put(name: PCWSTR, v: &str) -> std::result::Result<(), String> { unsafe {
    let u: Vec<u16> = v.encode_utf16().chain([0]).collect();
    RegSetKeyValueW(HKEY_CURRENT_USER, KEY, name, REG_SZ.0, Some(u.as_ptr() as _), u.len() as u32 * 2).ok().map_err(|e| e.message())
} }
fn put_n(name: PCWSTR, v: u32) { unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, KEY, name, REG_DWORD.0, Some(&v as *const _ as _), 4); } }
fn build() -> u32 { unsafe {
    let (mut b, mut n) = ([0u16; 16], 32u32);
    let _ = RegGetValueW(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), w!("CurrentBuildNumber"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n));
    String::from_utf16_lossy(&b).trim_end_matches('\0').parse().unwrap_or(0)
} }

/// Copia el programa a su sitio, crea el acceso del menú Inicio y lo apunta en «Aplicaciones instaladas».
fn install(auto: bool, open: bool) -> std::result::Result<(), String> {
    let b = build();
    if b != 0 && b < 22000 { return Err("Rustydows es para Windows 11.".into()) }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let to = exe()?;
    let new = to.with_extension("nuevo");
    if !same(&me, &to) {
        // Se escribe aparte antes de cerrar nada: si falta sitio o permiso, la de ahora sigue abierta y entera
        let data = std::fs::read(&me).map_err(|e| format!("No se puede leer el instalador: {e}"))?;
        std::fs::create_dir_all(home()?).map_err(|e| format!("No se puede crear la carpeta: {e}"))?;
        std::fs::write(&new, &data).map_err(|e| { let _ = std::fs::remove_file(&new); format!("No se puede copiar el programa: {e}") })?;
    }
    if !close() { let _ = std::fs::remove_file(&new); return Err("No se ha podido cerrar la versión que está abierta.".into()) }
    if !same(&me, &to) {
        let old = to.with_extension("viejo");
        let _ = std::fs::remove_file(&old);
        let mut r = Ok(());
        for k in 0..40 {
            r = std::fs::rename(&new, &to);
            if r.is_ok() { break }
            // El guardián y el fondo tardan un momento en soltar el archivo; si no lo hacen, se aparta
            if k == 25 { let _ = std::fs::rename(&to, &old); }
            std::thread::sleep(Duration::from_millis(200));
        }
        if let Err(e) = r {
            // Se deja como estaba, y abierta
            let _ = std::fs::remove_file(&new);
            if !to.exists() { let _ = std::fs::rename(&old, &to); }
            if open && to.exists() { launch(&to.display().to_string(), "") }
            return Err(format!("No se puede copiar el programa: {e}"))
        }
    }
    // La letra y los iconos piden que su licencia vaya con el programa
    let _ = std::fs::write(home()?.join("licencias.txt"), concat!(include_str!("../LICENSE"), "\n\n", include_str!("../LICENCIAS.md")));
    let path = to.display().to_string();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message())?;
        let go = || -> Result<()> {
            l.SetPath(&HSTRING::from(&path))?;
            l.SetDescription(w!("Barra de tareas para Windows 11"))?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(link().unwrap_or_default().as_path()), true)
        };
        go().map_err(|e| format!("No se puede crear el acceso directo: {}", e.message()))?;
    }
    put(w!("DisplayName"), "Rustydows")?;
    put(w!("DisplayVersion"), VER)?;
    put(w!("Publisher"), "n0c3Nz")?;
    put(w!("DisplayIcon"), &path)?;
    put(w!("InstallLocation"), &home()?.display().to_string())?;
    put(w!("URLInfoAbout"), URL)?;
    put(w!("UninstallString"), &format!("\"{path}\" --desinstalar"))?;
    put(w!("QuietUninstallString"), &format!("\"{path}\" --desinstalar --silencio"))?;
    put_n(w!("EstimatedSize"), std::fs::metadata(&to).map_or(0, |m| m.len() as u32 / 1024));
    put_n(w!("NoModify"), 1);
    put_n(w!("NoRepair"), 1);
    crate::shell::autostart_at(&path, Some(auto));
    if open { launch(&path, "") }
    Ok(())
}
/// Quita el programa. Los ajustes, las notas y las tareas se quedan en su carpeta.
fn uninstall() -> std::result::Result<(), String> {
    if !close() { return Err("No se ha podido cerrar Rustydows.".into()) }
    crate::shell::autostart(Some(false));
    let _ = std::fs::remove_file(link()?);
    let to = exe()?;
    for k in 0..30 {
        if !to.exists() || std::fs::remove_file(&to).is_ok() { break }
        // Un programa abierto no puede borrarse a sí mismo: se aparta a la carpeta temporal
        if k == 10 { let _ = std::fs::rename(&to, std::env::temp_dir().join(format!("rustydows-{}.viejo", std::process::id()))); }
        std::thread::sleep(Duration::from_millis(100));
    }
    for f in [to.with_extension("viejo"), to.with_extension("nuevo"), home()?.join("licencias.txt")] { let _ = std::fs::remove_file(f); }
    if to.exists() { return Err(format!("No se puede borrar {}", to.display())) }
    // Solo si está vacía
    let _ = std::fs::remove_dir(home()?);
    unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, KEY); }
    Ok(())
}

/// Abre un programa a través del Explorador: así no hereda permisos de administrador ni el entorno de quien instala.
fn launch(path: &str, args: &str) {
    let go = || -> Result<()> { unsafe {
        let ws: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let (none, mut hwnd) = (VARIANT::default(), 0);
        let d = ws.FindWindowSW(&VARIANT::from(CSIDL_DESKTOP as i32), &none, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
        let b: IShellBrowser = d.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let bg: IDispatch = b.QueryActiveShellView()?.GetItemObject(SVGIO_BACKGROUND)?;
        let sh: IShellDispatch2 = bg.cast::<IShellFolderViewDual>()?.Application()?.cast()?;
        sh.ShellExecute(&BSTR::from(path), &VARIANT::from(BSTR::from(args)), &none, &none, &VARIANT::from(SW_SHOWNORMAL.0))
    } };
    if go().is_err() { let _ = std::process::Command::new(path).args(args.split_whitespace()).spawn(); }
}
/// Dentro de una app de la Tienda, lo que se copia y se apunta en el registro solo lo ve esa app.
fn boxed() -> bool { unsafe { let mut n = 0; windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName(&mut n, None) != APPMODEL_ERROR_NO_PACKAGE } }

/// Instala o desinstala según las órdenes. Devuelve el código de salida: 0 si ha ido bien.
pub fn run(args: &[String]) -> i32 {
    let has = |n: &str| args.iter().any(|a| a == n);
    let (off, quiet) = (has("--desinstalar"), has("--silencio"));
    let old = exe().is_ok_and(|e| e.exists());
    // Al actualizar se respeta lo que hubiera elegido
    let auto = if old { crate::shell::autostart(None) } else { true } && !has("--sin-inicio");
    if boxed() && !has("--fuera") {
        let me = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        let t = std::time::SystemTime::now();
        launch(&me, &format!("{} --fuera", args[1..].join(" ")));
        if !quiet { return 0 }
        // Lo hace otro proceso: se espera a ver el resultado
        let done = || if off { !exe().is_ok_and(|e| e.exists()) } else { exe().ok().and_then(|e| e.metadata().ok()?.modified().ok()).is_some_and(|m| m >= t) && (has("--sin-abrir") || unsafe { FindWindowW(w!("RustydowsMain"), None).is_ok() }) };
        for _ in 0..150 { if done() { return 0 } std::thread::sleep(Duration::from_millis(200)) }
        return 1
    }
    if quiet {
        return match if off { uninstall() } else { install(auto, !has("--sin-abrir")) } { Ok(()) => 0, Err(e) => { crate::log(&format!("instalar: {e}")); 1 } }
    }
    match unsafe { window(off, old, auto) } { Ok(()) => 0, Err(e) => { crate::log(&format!("instalar: {e:?}")); 1 } }
}

// ───────────── Ventana ─────────────
#[derive(Clone, PartialEq)]
enum Page { Ask, Busy, Done, Fail(String) }
struct Win { g: Gfx, surf: Surface, st: State, a: Assets, i: Inter, off: bool, old: bool, page: Page, k: f32, t0: Instant, press: Option<A> }
thread_local!(static WIN: RefCell<Option<Win>> = const { RefCell::new(None) });
const W: f32 = 460.0;
const H: f32 = 430.0;
const AIR: f32 = 12.0;

/// Dibuja la ventana. `spin`: segundos que lleva abierta, para el aro de espera.
fn scene(g: &Gfx, st: &State, a: &Assets, i: &mut Inter, off: bool, old: bool, page: &Page, spin: f32, dt: f32) {
    i.hits.clear(); i.fields.clear(); i.dt = dt; i.anim = false;
    let q = r(AIR, AIR, W, H);
    base(g, &st.cfg, q, 28.0);
    g.shift(q.x, q.y);
    let rust = Col::hex(0xF7702B);
    let mut u = Ui { g, st, a, i, ox: q.x, oy: q.y, live: true, acc: rust, clip: None, d: 0 };
    let cx = W / 2.0;
    if *page != Page::Busy { u.ghost(W - 30.0, 30.0, 15.0, ic::X, DIM, A::Quit) }
    if let Some(Some(b)) = a.icons.get("yo") { g.image(b, r(cx - 44.0, 34.0, 88.0, 88.0), 0.0, 1.0) }
    let (title, text) = match page {
        Page::Ask if off => ("Quitar Rustydows".to_string(), "Vuelve la barra de Windows. Tus ajustes, notas y tareas se quedan en la carpeta Rustydows de tu usuario.".to_string()),
        Page::Ask => (if old { "Actualizar Rustydows" } else { "Rustydows" }.into(), format!("Una barra de tareas hecha de islas para Windows 11. Versión {VER}.")),
        Page::Busy => (if off { "Quitando…" } else { "Instalando…" }.into(), "Es un momento.".into()),
        Page::Done if off => ("Listo".into(), "Rustydows ya no está. Si quieres borrar también tus ajustes, elimina la carpeta Rustydows de tu usuario.".into()),
        Page::Done => ("Listo".into(), "Ya la tienes en la pantalla. Pulsa Windows + H para ver todos los atajos.".into()),
        Page::Fail(e) => ("No ha podido ser".into(), e.clone()),
    };
    g.text(&title, r(0.0, 136.0, W, 34.0), 24.0, 650, WHITE, 1);
    // Dos líneas centradas
    let mut lines = vec![String::new()];
    for w in text.split(' ') { let l = lines.last_mut().unwrap(); if !l.is_empty() && g.measure(&format!("{l} {w}"), 13.5, 400) > W - 84.0 { lines.push(w.into()) } else { if !l.is_empty() { l.push(' ') } l.push_str(w) } }
    for (n, l) in lines.iter().take(4).enumerate() { g.text(l, r(24.0, 176.0 + n as f32 * 20.0, W - 48.0, 20.0), 13.5, 400, DIM, 1) }
    match page {
        Page::Ask if !off => {
            let q = r(28.0, 238.0, W - 56.0, 46.0);
            u.card(q);
            g.text("Abrir al iniciar Windows", r(q.x + 18.0, q.y, 280.0, q.h), 13.5, 600, WHITE, 0);
            u.switch(q.x + q.w - 58.0, q.cy(), st.autostart, A::Autostart);
            let q = r(28.0, 292.0, W - 56.0, 46.0);
            u.card(q);
            g.text("La barra de Windows se oculta y vuelve al cerrarla", r(q.x + 18.0, q.y, q.w - 30.0, q.h), 13.5, 600, DIM, 0);
        }
        Page::Busy => { g.circle(cx, 290.0, 20.0, 3.0, wa(0.12)); g.arc(cx, 290.0, 20.0, 3.0, spin * 5.0, 1.6, rust); u.i.anim = true }
        _ => {}
    }
    let label = match page { Page::Ask if off => "Quitar", Page::Ask if old => "Actualizar", Page::Ask => "Instalar", Page::Busy => "", _ => "Vale" };
    if !label.is_empty() {
        let q = r(28.0, H - 76.0, W - 56.0, 48.0);
        let h = u.hit(q, if *page == Page::Ask { A::Install } else { A::Quit });
        g.rect(q, 24.0, if off && *page == Page::Ask { RED.mix(WHITE, 0.15 * h) } else { rust.mix(WHITE, 0.18 * h) });
        g.text(label, q, 15.0, 650, if off && *page == Page::Ask { WHITE } else { INK }, 1);
    }
    g.shift(0.0, 0.0);
}
fn face() -> (State, Option<(u32, u32, Vec<u8>)>) {
    (State::new(Cfg { opacity: 1.0, ..Cfg::default() }), std::env::current_exe().ok().and_then(|e| crate::shell::load_icon(&e.display().to_string())))
}
impl Win {
    fn draw(&mut self, dt: f32) {
        self.g.begin(&self.surf.target, self.k * 96.0);
        scene(&self.g, &self.st, &self.a, &mut self.i, self.off, self.old, &self.page, self.t0.elapsed().as_secs_f32(), dt);
        let _ = self.g.end();
        let _ = self.surf.swap.show_sure(1);
    }
    fn at(&self, x: f32, y: f32) -> Option<A> { self.i.hits.iter().rev().find(|h| h.0.has(x / self.k - 0.0, y / self.k)).map(|h| h.1) }
}

unsafe fn act(w: HWND, a: A) { unsafe {
    let job = WIN.with(|x| { let mut x = x.borrow_mut(); let x = x.as_mut()?; match a {
        A::Autostart => { x.st.autostart = !x.st.autostart; None }
        A::Install if x.page == Page::Ask => { x.page = Page::Busy; Some((x.off, x.st.autostart)) }
        _ => None,
    } });
    if a == A::Quit { let _ = DestroyWindow(w); return }
    if let Some((off, auto)) = job {
        let h = w.0 as isize;
        crate::bus::com_thread("instalar", true, move || {
            let e = if off { uninstall() } else { install(auto, true) };
            let p = Box::into_raw(Box::new(e.err())) as isize;
            let _ = PostMessageW(Some(HWND(h as _)), DONE, WPARAM(0), LPARAM(p));
        });
    }
    SetTimer(Some(w), 1, 15, None);
} }
unsafe extern "system" fn proc(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
    let (x, y) = ((lp.0 as i16) as f32, ((lp.0 >> 16) as i16) as f32);
    let wake = || { SetTimer(Some(w), 1, 15, None); };
    match m {
        // Se arrastra por cualquier sitio que no sea un botón
        WM_NCHITTEST => {
            let mut q = RECT::default();
            let _ = GetWindowRect(w, &mut q);
            let on = WIN.with(|v| v.try_borrow_mut().ok().and_then(|mut v| { let v = v.as_mut()?; let h = v.at(x - q.left as f32, y - q.top as f32); if h.is_none() { v.i.mouse = (-1.0, -1.0) } h })).is_some();
            wake();
            LRESULT(if on { HTCLIENT } else { HTCAPTION } as isize)
        }
        WM_MOUSEMOVE => { WIN.with(|v| if let Some(v) = v.borrow_mut().as_mut() { v.i.mouse = (x / v.k, y / v.k) }); wake(); LRESULT(0) }
        WM_LBUTTONDOWN => { WIN.with(|v| if let Some(v) = v.borrow_mut().as_mut() { v.press = v.at(x, y) }); LRESULT(0) }
        WM_LBUTTONUP => { let a = WIN.with(|v| { let mut v = v.borrow_mut(); let v = v.as_mut()?; let p = v.press.take()?; v.at(x, y).filter(|a| *a == p) }); if let Some(a) = a { act(w, a) } LRESULT(0) }
        WM_KEYDOWN => {
            let page = WIN.with(|v| v.borrow().as_ref().map(|v| v.page.clone()));
            match VIRTUAL_KEY(wp.0 as u16) { VK_RETURN if page == Some(Page::Ask) => act(w, A::Install), VK_RETURN | VK_ESCAPE if page != Some(Page::Busy) => act(w, A::Quit), VK_SPACE if page == Some(Page::Ask) => act(w, A::Autostart), _ => {} }
            LRESULT(0)
        }
        DONE => {
            let e = *Box::from_raw(lp.0 as *mut Option<String>);
            WIN.with(|v| if let Some(v) = v.borrow_mut().as_mut() { v.page = e.map_or(Page::Done, Page::Fail) });
            wake();
            LRESULT(0)
        }
        WM_TIMER => {
            let live = WIN.with(|v| v.borrow_mut().as_mut().is_some_and(|v| { v.draw(0.016); v.i.anim || v.page == Page::Busy }));
            if !live { let _ = KillTimer(Some(w), 1); }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        // A medias no se puede cerrar
        WM_CLOSE => { if WIN.with(|v| v.borrow().as_ref().is_none_or(|v| v.page != Page::Busy)) { let _ = DestroyWindow(w); } LRESULT(0) }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(w, m, wp, lp),
    }
} }
unsafe fn window(off: bool, old: bool, auto: bool) -> Result<()> { unsafe {
    if let Ok(w) = FindWindowW(w!("RustydowsSetup"), None) { let _ = SetForegroundWindow(w); return Ok(()) }
    let inst: HINSTANCE = GetModuleHandleW(None)?.into();
    // 1: el icono que mete build.rs
    let icon = LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("RustydowsSetup"), hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: icon, ..Default::default() });
    let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW, w!("RustydowsSetup"), if off { w!("Quitar Rustydows") } else { w!("Instalar Rustydows") }, WS_POPUP, CW_USEDEFAULT, 0, 10, 10, None, None, Some(inst), None)?;
    let k = GetDpiForWindow(hwnd) as f32 / 96.0;
    let (w, h) = (((W + 2.0 * AIR) * k) as i32, ((H + 2.0 * AIR) * k) as i32);
    // Para probarlo sin molestar: en la pantalla de más a la izquierda y sin quitar el foco
    let aside = std::env::var("RUSTY_LATERAL").is_ok();
    let mut wa = RECT::default();
    let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut wa as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    if let Some(m) = crate::shell::monitors().into_iter().map(|m| crate::shell::monitor(m).0).min_by_key(|m| m[0]).filter(|_| aside) { wa = RECT { left: m[0], top: m[1], right: m[2], bottom: m[3] } }
    let _ = SetWindowPos(hwnd, None, (wa.left + wa.right - w) / 2, (wa.top + wa.bottom - h) / 2, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    let g = Gfx::new()?;
    let surf = Surface::new(&g, hwnd, w as u32, h as u32, 96.0 * k)?;
    let (mut st, ico) = face();
    st.autostart = auto;
    let mut a = Assets::default();
    a.icons.insert("yo".into(), ico.and_then(|(w, h, p)| g.bitmap(w, h, &p)));
    let mut x = Win { g, surf, st, a, i: Inter { mouse: (-1.0, -1.0), ..Default::default() }, off, old, page: Page::Ask, k, t0: Instant::now(), press: None };
    x.draw(0.0);
    WIN.with(|v| *v.borrow_mut() = Some(x));
    let _ = ShowWindow(hwnd, if aside { SW_SHOWNOACTIVATE } else { SW_SHOWNORMAL });
    if !aside { let _ = SetForegroundWindow(hwnd); }
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    WIN.with(|v| v.borrow_mut().take());
    Ok(())
} }
/// Capturas para la documentación.
pub fn shots(g: &Gfx, dir: &str, back: &dyn Fn(f32, f32)) -> Result<()> {
    let (mut st, ico) = face();
    st.autostart = true;
    let mut a = Assets::default();
    a.icons.insert("yo".into(), ico.and_then(|(w, h, p)| g.bitmap(w, h, &p)));
    let (w, h) = (W + 2.0 * AIR, H + 2.0 * AIR);
    for (name, off, page) in [("s_instalar", false, Page::Ask), ("s_listo", false, Page::Done), ("s_quitar", true, Page::Ask)] {
        g.shot((w * 1.5) as u32, (h * 1.5) as u32, 144.0, &format!("{dir}/{name}.bmp"), || { back(w, h); scene(g, &st, &a, &mut Inter { mouse: (-1.0, -1.0), ..Default::default() }, off, false, &page, 0.0, 0.0) })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn nombre_del_instalador() {
        for (n, y) in [("Rustydows-Setup.exe", true), ("rustydows-setup (1).exe", true), ("rustydows.exe", false), ("Rustydows.exe", false)] { assert_eq!(is_setup(Path::new(r"C:\Descargas").join(n).as_path()), y, "{n}") }
        // La carpeta no cuenta
        assert!(!is_setup(Path::new(r"C:\Setup\rustydows.exe")));
        assert!(same(Path::new(r"C:\A\b.EXE"), Path::new(r"c:\a\B.exe")));
    }
}
