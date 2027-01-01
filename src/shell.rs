use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::*;

/// Icono grande (BGRA premultiplicado) de un .exe, .lnk o `shell:AppsFolder\…`.
pub fn load_icon(key: &str) -> Option<(u32, u32, Vec<u8>)> { unsafe {
    if let Some(id) = key.strip_prefix("clip:") { return crate::porta::thumb(id.parse().ok()?) }
    let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(key), None).ok()?;
    let bmp = f.GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
    let r = bitmap_bits(bmp);
    let _ = DeleteObject(bmp.into());
    r
} }

pub unsafe fn bitmap_bits(bmp: HBITMAP) -> Option<(u32, u32, Vec<u8>)> { unsafe {
    let mut b = BITMAP::default();
    if GetObjectW(bmp.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _)) == 0 { return None }
    let (w, h) = (b.bmWidth, b.bmHeight.abs());
    if w <= 0 || h <= 0 || w > 1024 || h > 1024 { return None }
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let dc = GetDC(None);
    let ok = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if ok == 0 { return None }
    if px.chunks_exact(4).all(|p| p[3] == 0) { for p in px.chunks_exact_mut(4) { p[3] = 255 } }
    // Algunos iconos llegan sin multiplicar por su transparencia, y se les vería un borde claro
    if px.chunks_exact(4).any(|p| p[..3].iter().any(|c| *c > p[3])) { for p in px.chunks_exact_mut(4) { let a = p[3] as u32; for c in &mut p[..3] { *c = ((*c as u32 * a + 127) / 255) as u8 } } }
    Some((w as u32, h as u32, px))
} }

use crate::bus::{post, Msg};
use crate::zones::I4;
use windows::Win32::UI::HiDpi::*;
use crate::state::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const APPS: &str = "shell:AppsFolder\\";
pub fn h(v: isize) -> HWND { HWND(v as _) }
unsafe fn take(p: PWSTR) -> String { unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s } }

#[derive(Clone, Debug, Default)]
pub struct WinId { pub exe: String, pub aumid: String, pub name: String }

/// Cuándo arrancó un programa.
pub fn born(pid: u32) -> Option<std::time::SystemTime> { unsafe {
    let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut t = [windows::Win32::Foundation::FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    let ok = GetProcessTimes(p, a, b, c, d).is_ok();
    let _ = CloseHandle(p);
    // De 1601 a 1970, en décimas de microsegundo
    let n = ((t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64).checked_sub(116_444_736_000_000_000)?;
    ok.then(|| std::time::UNIX_EPOCH + std::time::Duration::from_nanos(n * 100))
} }
pub fn pid_exe(pid: u32) -> String { unsafe {
    let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let (mut b, mut n) = ([0u16; 1024], 1024u32);
    let s = if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() { String::from_utf16_lossy(&b[..n as usize]) } else { String::new() };
    let _ = CloseHandle(p);
    s
} }
fn pid_aumid(pid: u32) -> String { unsafe {
    let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let (mut b, mut n) = ([0u16; 512], 512u32);
    let ok = GetApplicationUserModelId(p, &mut n, Some(PWSTR(b.as_mut_ptr()))).0 == 0;
    let _ = CloseHandle(p);
    if ok && n > 1 { String::from_utf16_lossy(&b[..n as usize - 1]) } else { String::new() }
} }
fn exe_name(exe: &str) -> String {
    let d = unsafe { SHCreateItemFromParsingName::<_, _, IShellItem2>(&HSTRING::from(exe), None).and_then(|i| i.GetString(&PKEY_FileDescription)).map(|p| take(p)).unwrap_or_default() };
    if !d.trim().is_empty() { return d.trim().into() }
    let s = Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    s[..s.chars().next().map_or(0, |c| c.len_utf8())].to_uppercase() + &s[s.chars().next().map_or(0, |c| c.len_utf8())..]
}
pub fn window_id(w: isize) -> WinId { unsafe {
    let mut pid = 0;
    GetWindowThreadProcessId(h(w), Some(&mut pid));
    let exe = pid_exe(pid);
    let mut aumid = SHGetPropertyStoreForWindow::<IPropertyStore>(h(w)).and_then(|s| s.GetValue(&PKEY_AppUserModel_ID)).map(|v| v.to_string()).unwrap_or_default();
    if aumid.is_empty() { aumid = pid_aumid(pid) }
    let name = if exe.is_empty() { title(w) } else { exe_name(&exe) };
    WinId { exe, aumid, name }
} }
pub fn title(w: isize) -> String { unsafe { let mut b = [0u16; 256]; let n = GetWindowTextW(h(w), &mut b); String::from_utf16_lossy(&b[..n.max(0) as usize]) } }
pub fn class(w: isize) -> String { unsafe { let mut b = [0u16; 128]; let n = GetClassNameW(h(w), &mut b); String::from_utf16_lossy(&b[..n.max(0) as usize]) } }

pub fn is_task(w: HWND) -> bool { unsafe {
    if !IsWindowVisible(w).as_bool() { return false }
    let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
    let app = ex & WS_EX_APPWINDOW.0 != 0;
    if ex & WS_EX_TOOLWINDOW.0 != 0 || (ex & WS_EX_NOACTIVATE.0 != 0 && !app) { return false }
    if !app && GetWindow(w, GW_OWNER).is_ok_and(|o| !o.is_invalid()) { return false }
    let mut c = 0u32;
    if DwmGetWindowAttribute(w, DWMWA_CLOAKED, &mut c as *mut _ as _, 4).is_ok() && c != 0 { return false }
    GetWindowTextLengthW(w) > 0 && !matches!(class(w.0 as isize).as_str(), "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "Shell_TrayWnd")
} }
/// Qué pantallas tienen algo a pantalla completa a la vista, aunque se esté trabajando en otra. Se mira de delante hacia atrás.
pub fn covered(mons: &[RECT]) -> Vec<bool> {
    struct C<'a> { mons: &'a [RECT], out: Vec<Option<bool>>, me: u32, front: HWND }
    unsafe extern "system" fn cb(w: HWND, l: LPARAM) -> BOOL { unsafe {
        let c = &mut *(l.0 as *mut C);
        if c.out.iter().all(|o| o.is_some()) { return BOOL(0) }
        let mut r = RECT::default();
        if !IsWindowVisible(w).as_bool() || IsIconic(w).as_bool() || GetWindowRect(w, &mut r).is_err() { return BOOL(1) }
        // Lo que solo asoma unos puntos en la pantalla de al lado no cuenta
        let over = |m: &RECT| r.right.min(m.right) - r.left.max(m.left) > 60 && r.bottom.min(m.bottom) - r.top.max(m.top) > 60;
        if !c.mons.iter().zip(&c.out).any(|(m, o)| o.is_none() && over(m)) { return BOOL(1) }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        if pid == c.me || ex & WS_EX_TRANSPARENT.0 != 0 { return BOOL(1) }
        let front = w == c.front;
        if !is_task(w) && !(front && !matches!(class(w.0 as isize).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "MultitaskingViewFrame" | "Windows.UI.Core.CoreWindow")) { return BOOL(1) }
        let whole = !IsZoomed(w).as_bool() || GetWindowLongPtrW(w, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0;
        for (m, o) in c.mons.iter().zip(&mut c.out).filter(|(m, o)| o.is_none() && over(m)) {
            if whole && r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom { *o = Some(true) }
            // Un vídeo flotante encima del juego no lo saca de la pantalla completa
            else if front || ex & WS_EX_TOPMOST.0 == 0 { *o = Some(false) }
        }
        BOOL(1)
    } }
    let mut c = C { mons, out: vec![None; mons.len()], me: std::process::id(), front: unsafe { GetForegroundWindow() } };
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut c as *mut _ as isize)); }
    c.out.into_iter().map(|o| o == Some(true)).collect()
}
pub fn windows() -> Vec<isize> {
    unsafe extern "system" fn cb(w: HWND, l: LPARAM) -> BOOL { unsafe { if is_task(w) { (*(l.0 as *mut Vec<isize>)).push(w.0 as isize) } BOOL(1) } }
    let mut v: Vec<isize> = vec![];
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v
}

fn same(a: &str, b: &str) -> bool { !a.is_empty() && a.eq_ignore_ascii_case(b) }
pub fn matches(exe: &str, aumid: &str, id: &WinId) -> bool {
    if !aumid.is_empty() && !id.aumid.is_empty() { return same(aumid, &id.aumid) }
    same_exe(exe, &id.exe) && !id.exe.to_lowercase().ends_with("applicationframehost.exe")
}
/// El mismo programa, aunque `b` esté en una carpeta con su versión dentro de la de `a`: Discord\Discord.exe y Discord\app-1.0\Discord.exe.
pub fn same_exe(a: &str, b: &str) -> bool {
    if same(a, b) { return true }
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (Some((d, f)), Some((e, h))) = (a.rsplit_once('\\'), b.rsplit_once('\\')) else { return false };
    f == h && d.matches('\\').count() > 1 && e.strip_prefix(d).is_some_and(|r| r.starts_with('\\') && r.matches('\\').count() == 1 && r.contains(|c: char| c.is_ascii_digit()))
}

/// Agrupa las ventanas abiertas por aplicación, detrás de las ancladas y sin bailar de sitio.
pub fn build(pins: &[Pin], old: &[AppItem], ids: &mut HashMap<isize, WinId>, all: &[Entry]) -> Vec<AppItem> {
    let ws = windows();
    ids.retain(|k, _| ws.contains(k));
    let mut out: Vec<AppItem> = pins.iter().map(|p| AppItem { key: p.launch.clone(), name: p.name.clone(), icon: crate::panels::icon_key(&p.launch, &p.exe, &p.aumid), launch: p.launch.clone(), exe: p.exe.clone(), aumid: p.aumid.clone(), pinned: true, wins: vec![] }).collect();
    let mut sorted = ws;
    // Orden estable: el de aparición anterior y, para las nuevas, el handle.
    let pos = |w: &isize| old.iter().flat_map(|a| &a.wins).position(|x| x.0 == *w).unwrap_or(usize::MAX);
    sorted.sort_by_key(|w| (pos(w), *w));
    for w in sorted {
        let id = ids.entry(w).or_insert_with(|| window_id(w)).clone();
        let t = title(w);
        if let Some(a) = out.iter_mut().find(|a| matches(&a.exe, &a.aumid, &id)) { if a.exe.is_empty() { a.exe = id.exe } a.wins.push((w, t)); continue }
        let app = (!id.aumid.is_empty()).then(|| format!("{APPS}{}", id.aumid)).and_then(|l| all.iter().find(|e| e.launch.eq_ignore_ascii_case(&l)));
        let launch = app.map_or(id.exe.clone(), |e| e.launch.clone());
        let icon = if app.is_some() { launch.clone() } else { id.exe.clone() };
        out.push(AppItem { key: if id.aumid.is_empty() { id.exe.clone() } else { id.aumid.clone() }, name: app.map_or(id.name.clone(), |e| e.name.clone()), icon, launch, exe: id.exe, aumid: id.aumid, pinned: false, wins: vec![(w, t)] });
    }
    out
}

/// Primera vez: copia las aplicaciones que ya tenías ancladas en Windows.
pub fn import_pins() -> Vec<Pin> { unsafe {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let mut v = vec![];
    for e in std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))) {
        let p = e.path();
        let launch = p.to_string_lossy().to_string();
        let mut name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let Ok(l) = CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER) else { continue };
        if l.cast::<IPersistFile>().and_then(|f| f.Load(&HSTRING::from(&launch), STGM_READ)).is_err() { continue }
        let mut b = [0u16; 1024];
        let mut exe = if l.GetPath(&mut b, std::ptr::null_mut(), 0).is_ok() { String::from_utf16_lossy(&b).trim_end_matches('\0').to_string() } else { String::new() };
        let aumid = l.cast::<IPropertyStore>().and_then(|s| s.GetValue(&PKEY_AppUserModel_ID)).map(|v| v.to_string()).unwrap_or_default();
        if name.eq_ignore_ascii_case("File Explorer") || aumid == "Microsoft.Windows.Explorer" { name = "Explorador de archivos".into(); exe = format!("{}\\explorer.exe", std::env::var("SystemRoot").unwrap_or("C:\\Windows".into())); v.insert(0, Pin { name, launch: exe.clone(), exe, aumid: "Microsoft.Windows.Explorer".into() }); continue }
        v.push(Pin { name, launch, exe, aumid });
    }
    v
} }

pub fn all_apps() -> Vec<Entry> { unsafe {
    let mut v: Vec<Entry> = vec![];
    let _ = (|| -> Result<()> {
        let f: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let e: IEnumShellItems = f.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut it = [None];
            let mut n = 0;
            e.Next(&mut it, Some(&mut n))?;
            let Some(i) = it[0].take().filter(|_| n == 1) else { break };
            let (Ok(a), Ok(b)) = (i.GetDisplayName(SIGDN_NORMALDISPLAY), i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)) else { continue };
            let (name, id) = (take(a), take(b));
            let launch = format!("{APPS}{id}");
            v.push(Entry { name, kind: "App", icon: launch.clone(), launch });
        }
        Ok(())
    })();
    v.sort_by_key(|e| e.name.to_lowercase());
    v.dedup_by(|a, b| a.name == b.name);
    v
} }

/// Escritorio, Documentos, Descargas, Imágenes, Vídeos y Música.
pub fn user_dirs() -> Vec<PathBuf> { [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music].iter().filter_map(|id| unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(|p| PathBuf::from(take(p))) }).collect() }
/// Raíces de los discos internos: ni de red, ni extraíbles.
pub fn fixed_drives() -> Vec<PathBuf> { unsafe {
    use windows::Win32::Storage::FileSystem::*;
    let m = GetLogicalDrives();
    (0..26).filter(|k| m >> k & 1 != 0).map(|k| format!("{}:\\", (b'A' + k as u8) as char)).filter(|d| GetDriveTypeW(&HSTRING::from(d)) == 3).map(PathBuf::from).collect()
} }
/// Abre la carpeta con el archivo ya elegido.
pub fn reveal(path: &str) {
    let p = HSTRING::from(path);
    crate::bus::com_thread("mostrar", true, move || unsafe { let i = ILCreateFromPathW(&p); if !i.is_null() { let _ = SHOpenFolderAndSelectItems(i, None, 0); ILFree(Some(i)); } });
}
/// Índice ligero de nombres: Escritorio, Documentos, Descargas, Imágenes, Vídeos y Música.
pub fn index_files() -> Vec<Entry> {
    let mut out = vec![];
    let mut st: Vec<(PathBuf, u8)> = [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music].iter().filter_map(|id| unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok().map(|p| (PathBuf::from(take(p)), 0)) }).collect();
    while let Some((d, n)) = st.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            if out.len() >= 12000 { return out }
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(['.', '~', '$']) || name.eq_ignore_ascii_case("desktop.ini") || matches!(name.as_str(), "node_modules" | "target" | "__pycache__") { continue }
            let Ok(t) = e.file_type() else { continue };
            let p = e.path().to_string_lossy().to_string();
            if t.is_dir() && n < 3 { st.push((e.path(), n + 1)) }
            out.push(Entry { name, kind: if t.is_dir() { "Carpeta" } else { "Archivo" }, icon: p.clone(), launch: p });
        }
    }
    out
}

pub fn open(what: &str) {
    let w = HSTRING::from(what);
    crate::bus::com_thread("abrir", true, move || unsafe { ShellExecuteW(None, w!("open"), &w, None, None, SW_SHOWNORMAL); });
}
/// Pide permiso de administrador y lo abre. Con argumentos o de la Tienda se abre por su entrada, para no perderlos.
pub fn open_admin(launch: &str, i: &crate::menu::Info) {
    let direct = !i.args && !i.target.is_empty();
    let dir = HSTRING::from(if direct { i.target.rsplit_once('\\').map_or("", |x| x.0) } else { "" });
    let w = HSTRING::from(if direct { i.target.as_str() } else { launch });
    crate::bus::com_thread("administrador", true, move || unsafe { ShellExecuteW(None, w!("runas"), &w, None, &dir, SW_SHOWNORMAL); });
}
/// Ejecuta algo como administrador, con la ventana de permiso de Windows, y espera a que acabe.
pub fn admin(exe: &str, args: &str) -> std::result::Result<(), String> { unsafe {
    let (e, a) = (HSTRING::from(exe), HSTRING::from(args));
    let mut i = SHELLEXECUTEINFOW { cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(e.as_ptr()), lpParameters: PCWSTR(a.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
    if ShellExecuteExW(&mut i).is_err() || i.hProcess.is_invalid() { return Err("Windows no ha recibido el permiso. Prueba otra vez y di que sí".into()) }
    windows::Win32::System::Threading::WaitForSingleObject(i.hProcess, 30 * 60_000);
    let _ = CloseHandle(i.hProcess);
    Ok(())
} }
/// Pruebas: abrir y colocar sin quitarle el teclado a quien esté usando el PC.
pub fn calm() -> bool { cfg!(debug_assertions) && std::env::var("RUSTY_QUIETO").is_ok() }
pub fn focus(w: isize) { if calm() { return } unsafe { if IsIconic(h(w)).as_bool() { let _ = ShowWindowAsync(h(w), SW_RESTORE); } let _ = SetForegroundWindow(h(w)); } }
/// La pone delante y espera a que lo esté.
pub fn front(w: isize) -> bool { if calm() { return true } unsafe {
    let nap = |n| std::thread::sleep(std::time::Duration::from_millis(n));
    if IsIconic(h(w)).as_bool() { let _ = ShowWindow(h(w), SW_RESTORE); nap(250) }
    if GetForegroundWindow() != h(w) {
        if !SetForegroundWindow(h(w)).as_bool() || GetForegroundWindow() != h(w) { crate::hook::tap(0xE8); let _ = SetForegroundWindow(h(w)); }
        let t = std::time::Instant::now();
        while GetForegroundWindow() != h(w) && t.elapsed().as_millis() < 600 { nap(10) }
    }
    GetForegroundWindow() == h(w)
} }
pub fn minimize(w: isize) { unsafe { let _ = ShowWindowAsync(h(w), SW_MINIMIZE); } }
pub fn close(w: isize) { unsafe { let _ = PostMessageW(Some(h(w)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)); } }

/// Área de trabajo, nombre y escala de un monitor.
pub fn monitor(m: HMONITOR) -> (I4, String, f32) { unsafe {
    let mut i = MONITORINFOEXW::default();
    i.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let _ = GetMonitorInfoW(m, &mut i as *mut _ as *mut MONITORINFO);
    let (mut dx, mut dy) = (96, 96);
    let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
    let n = i.szDevice.iter().position(|c| *c == 0).unwrap_or(32);
    (i4(i.monitorInfo.rcWork), String::from_utf16_lossy(&i.szDevice[..n]), dx as f32 / 96.0)
} }
pub fn monitors() -> Vec<HMONITOR> { unsafe {
    unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m); BOOL(1) } }
    let mut v: Vec<HMONITOR> = vec![];
    let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize));
    v
} }
pub fn i4(r: RECT) -> I4 { [r.left, r.top, r.right, r.bottom] }
/// Lo que se ve de la ventana, sin el borde invisible que Windows añade.
pub fn frame(w: isize) -> I4 { unsafe {
    let mut b = RECT::default();
    if DwmGetWindowAttribute(h(w), DWMWA_EXTENDED_FRAME_BOUNDS, &mut b as *mut _ as _, 16).is_err() { let _ = GetWindowRect(h(w), &mut b); }
    i4(b)
} }
pub fn on_monitor(w: isize) -> HMONITOR { unsafe { MonitorFromWindow(h(w), MONITOR_DEFAULTTONEAREST) } }
pub fn resizable(w: isize) -> bool { unsafe { GetWindowLongPtrW(h(w), GWL_STYLE) as u32 & WS_THICKFRAME.0 != 0 } }
/// Ventanas visibles que se pueden colocar en ese monitor, la más reciente primero.
pub fn arrangeable(m: HMONITOR) -> Vec<isize> { windows().into_iter().filter(|w| unsafe { !IsIconic(h(*w)).as_bool() } && on_monitor(*w) == m && resizable(*w))
    // En las pruebas automáticas solo se tocan las ventanas de prueba
    .filter(|w| !cfg!(debug_assertions) || std::env::var("RUSTY_MAPA").is_err() || title(*w).starts_with("Prueba")).collect() }

unsafe fn place(w: isize, r: I4) { unsafe {
    // Si se cambia de tamaño antes de que Windows acabe el arrastre, la app puede quedarse a medio pintar
    for _ in 0..60 { if !dragging(w) { break } std::thread::sleep(std::time::Duration::from_millis(8)); }
    // Una ventana minimizada desde maximizada necesita restaurarse dos veces
    for _ in 0..2 { if IsZoomed(h(w)).as_bool() || IsIconic(h(w)).as_bool() { let _ = ShowWindow(h(w), SW_RESTORE); } }
    // Al cambiar a un monitor con otra escala la ventana se redimensiona sola: se coloca otra vez
    let from = on_monitor(w);
    for _ in 0..2 {
        let mut a = RECT::default();
        let _ = GetWindowRect(h(w), &mut a);
        let b = frame(w);
        let (l, t, rr, bb) = (b[0] - a.left, b[1] - a.top, a.right - b[2], a.bottom - b[3]);
        let _ = SetWindowPos(h(w), None, r[0] - l, r[1] - t, r[2] - r[0] + l + rr, r[3] - r[1] + t + bb, SWP_NOZORDER | SWP_NOACTIVATE);
        if on_monitor(w) == from { break }
    }
} }
/// Coloca cada ventana en su sitio, en un hilo aparte: una app colgada no frena la barra. `front` las trae delante.
pub fn arrange(list: Vec<(isize, I4)>, front: bool) {
    std::thread::spawn(move || unsafe {
        let ok = |w: isize| IsWindow(Some(h(w))).as_bool() && !IsHungAppWindow(h(w)).as_bool();
        for (w, r) in &list { if ok(*w) { place(*w, *r) } }
        if front { raise(&list, ok) }
        settle(list.iter().map(|x| x.0).filter(|w| ok(*w)));
    });
}
unsafe fn raise(list: &[(isize, I4)], ok: impl Fn(isize) -> bool) { unsafe {
    for (w, _) in list.iter().rev().filter(|w| ok(w.0)) {
        if GetWindowLongPtrW(h(*w), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 { continue }
        for z in [HWND_TOPMOST, HWND_NOTOPMOST] { let _ = SetWindowPos(h(*w), Some(z), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    }
    // Pruebas: sin quitar el teclado a quien lo tenga
    if cfg!(debug_assertions) && std::env::var("RUSTY_LATERAL").is_ok() { return }
    if let Some(w) = list.first().filter(|_| !calm()) { let _ = SetForegroundWindow(h(w.0)); }
} }
/// Algunas apps que se dibujan solas con la gráfica (Discord 2, por ejemplo) pierden el cambio de tamaño si llega justo
/// tras pasar a una pantalla con otra escala: siguen pintadas al tamaño viejo y el resto queda en blanco. Pedirles que
/// repinten no sirve; un cambio de un píxel, sí. Se repite por si aún estaban ocupadas y se deja en cuanto alguien las mueve.
unsafe fn settle(ws: impl Iterator<Item = isize>) { unsafe {
    let rect = |w: isize| { let mut r = RECT::default(); let _ = GetWindowRect(h(w), &mut r); r };
    let ws: Vec<(isize, RECT)> = ws.filter(|w| GetWindowLongPtrW(h(*w), GWL_EXSTYLE) as u32 & WS_EX_NOREDIRECTIONBITMAP.0 != 0).map(|w| (w, rect(w))).collect();
    if ws.is_empty() { return }
    let nap = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
    for wait in [90, 250, 600] {
        nap(wait);
        for (w, r) in &ws {
            if rect(*w) != *r || dragging(*w) || IsIconic(h(*w)).as_bool() || IsZoomed(h(*w)).as_bool() || IsHungAppWindow(h(*w)).as_bool() { continue }
            let size = |d: i32| { let _ = SetWindowPos(h(*w), None, 0, 0, r.right - r.left, r.bottom - r.top - d, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE); };
            size(1);
            nap(40);
            size(0);
        }
    }
} }
pub type Before = Vec<(isize, WINDOWPLACEMENT)>;
pub fn remember(ws: impl IntoIterator<Item = isize>) -> Before {
    ws.into_iter().filter_map(|w| { let mut p = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() }; unsafe { GetWindowPlacement(h(w), &mut p) }.ok().map(|_| (w, p)) }).collect()
}
pub fn undo(v: Before) { std::thread::spawn(move || unsafe {
    let ok = |w: isize| IsWindow(Some(h(w))).as_bool() && !IsHungAppWindow(h(w)).as_bool();
    for (w, p) in &v { if ok(*w) { for _ in 0..2 { let _ = SetWindowPlacement(h(*w), p); } } }
    settle(v.iter().map(|x| x.0).filter(|w| ok(*w)));
}); }
/// ¿Lleva la persona el ratón? Los juegos lo esconden o lo encierran en su ventana.
pub fn cursor_free() -> bool { unsafe {
    #[cfg(debug_assertions)]
    if std::env::var("RUSTY_RATON").is_ok() { return true }
    let mut c = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
    let mut r = RECT::default();
    if GetCursorInfo(&mut c).is_err() || c.flags != CURSOR_SHOWING || GetClipCursor(&mut r).is_err() { return false }
    r.right - r.left >= GetSystemMetrics(SM_CXVIRTUALSCREEN) && r.bottom - r.top >= GetSystemMetrics(SM_CYVIRTUALSCREEN)
} }
/// ¿Está `a` por delante de `b`?
pub fn above(a: HWND, b: HWND) -> bool { unsafe {
    if a.is_invalid() || a == b { return false }
    let mut w = b;
    for _ in 0..200 { match GetWindow(w, GW_HWNDPREV) { Ok(p) if p == a => return true, Ok(p) if !p.is_invalid() => w = p, _ => return false } }
    false
} }
/// Dónde está el ratón. En las pruebas automáticas lo dice un archivo, para no mover el de verdad.
pub fn cursor() -> POINT { unsafe {
    #[cfg(debug_assertions)]
    if let Some(v) = std::env::var("RUSTY_RATON").ok().and_then(|f| std::fs::read_to_string(f).ok()) { let n: Vec<i32> = v.trim().split(',').filter_map(|x| x.parse().ok()).collect(); if let [x, y] = n[..] { return POINT { x, y } } }
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    p
} }
pub fn at_top(m: HMONITOR, p: POINT, k: f32) -> bool { unsafe { let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() }; GetMonitorInfoW(m, &mut i).as_bool() && p.y - i.rcMonitor.top < (5.0 * k) as i32 } }
/// ¿Sigue Windows moviendo la ventana?
fn dragging(w: isize) -> bool { unsafe { let mut i = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() }; GetGUIThreadInfo(GetWindowThreadProcessId(h(w), None), &mut i).is_ok() && i.flags.0 & GUI_INMOVESIZE.0 != 0 } }
/// ¿Se ha cogido la ventana por un borde? Entonces cambia de tamaño, no de sitio.
pub fn by_edge(w: isize, x: i32, y: i32) -> bool { unsafe {
    let mut out = 0usize;
    SendMessageTimeoutW(h(w), WM_NCHITTEST, WPARAM(0), LPARAM((((y as u16 as u32) << 16) | x as u16 as u32) as i32 as isize), SMTO_ABORTIFHUNG, 60, Some(&mut out));
    (10..=17).contains(&out)
} }

pub fn capture(apps: &[AppItem]) -> Vec<Placed> { capture_w(apps).into_iter().map(|x| x.1).collect() }
/// Solo lo que se ve: ni lo minimizado ni lo que otra ventana tapa entero.
pub fn capture_seen(apps: &[AppItem]) -> Vec<(isize, Placed)> {
    let z: Vec<isize> = windows().into_iter().filter(|w| unsafe { !IsIconic(h(*w)).as_bool() }).collect();
    let on = crate::rutinas::seen(&z.iter().map(|w| frame(*w)).collect::<Vec<_>>());
    capture_w(apps).into_iter().filter(|(w, _)| z.iter().position(|x| x == w).is_some_and(|k| on[k])).collect()
}
fn capture_w(apps: &[AppItem]) -> Vec<(isize, Placed)> {
    let mut v = vec![];
    for a in apps { for (w, _) in &a.wins { unsafe {
        let mut p = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if a.launch.is_empty() || GetWindowPlacement(h(*w), &mut p).is_err() || p.showCmd == SW_SHOWMINIMIZED.0 as u32 { continue }
        let mut r = RECT::default();
        let _ = GetWindowRect(h(*w), &mut r);
        let mut one = Placed { name: a.name.clone(), launch: a.launch.clone(), exe: a.exe.clone(), aumid: a.aumid.clone(), rect: [r.left, r.top, r.right, r.bottom], max: p.showCmd == SW_SHOWMAXIMIZED.0 as u32, title: title(*w), pages: vec![] };
        // Un navegador anclado puede apuntar a su lanzador, y cada perfil tiene su identificador
        let id = window_id(*w);
        if crate::modos::is_browser(&id.exe, &id.aumid) { one.exe = id.exe; one.aumid = id.aumid }
        v.push((*w, one));
    } } }
    v
}
/// Ventanas abiertas con sus páginas, para no abrirlas otra vez mientras sigan ahí.
static OURS: std::sync::Mutex<Vec<(isize, String)>> = std::sync::Mutex::new(vec![]);
/// Esta ventana ya tiene las páginas de esa: no hace falta abrir otra.
pub fn own(w: isize, p: &Placed) { let mut v = OURS.lock().unwrap_or_else(|e| e.into_inner()); v.retain(|x| x.0 != w); v.push((w, key(p))) }
fn key(p: &Placed) -> String { format!("{} {}", p.exe.to_lowercase(), p.pages.join(" ")) }
/// Abre una ventana nueva del navegador con sus páginas.
fn browse(p: &Placed) { unsafe {
    #[allow(unused_mut)]
    let mut args = crate::modos::args(p);
    // Pruebas: con un perfil aparte, sin tocar el del usuario
    #[cfg(debug_assertions)]
    if let Ok(x) = std::env::var("RUSTY_NAVEGA") { args = format!("{x} {args}") }
    let args = HSTRING::from(args);
    let name = Path::new(&p.exe).file_name().unwrap_or_default().to_string_lossy().to_string();
    // Los de la Tienda no se dejan abrir por su ruta; por su nombre, sí
    for f in [p.exe.as_str(), &name] { if f.contains("WindowsApps") { continue } if ShellExecuteW(None, w!("open"), &HSTRING::from(f), &args, None, SW_SHOWNORMAL).0 as isize > 32 { return } }
} }
/// Abre y coloca un conjunto de apps, una detrás de otra.
/// Al terminar se aplican las plantillas de `then`, cada una en su pantalla.
pub fn restore(list: Vec<Placed>, then: Vec<(String, usize)>) {
    // Pruebas: solo ventanas nuevas, nunca las que el usuario tenga abiertas
    #[cfg(debug_assertions)]
    let list: Vec<Placed> = if std::env::var("RUSTY_LATERAL").is_ok() { list.into_iter().filter(|p| !p.pages.is_empty()).collect() } else { list };
    crate::bus::com_thread("espacio", true, move || {
        let mut used: Vec<isize> = vec![];
        let n = list.len();
        let mut opened: Vec<String> = vec![];
        // Las ventanas que esperan las páginas de otro no valen para quien solo pide el navegador
        let live = windows();
        let mut ours = OURS.lock().unwrap_or_else(|e| e.into_inner());
        ours.retain(|(w, _)| live.contains(w));
        let kept: Vec<isize> = ours.iter().filter(|(_, k)| list.iter().any(|p| !p.pages.is_empty() && *k == key(p))).map(|o| o.0).collect();
        for (k, p) in list.iter().enumerate() {
            post(Msg::Busy(Some(format!("Colocándolo todo  {} de {n}", k + 1))));
            let web = !p.pages.is_empty();
            let find = |used: &[isize]| windows().into_iter().find(|w| !used.contains(w) && (web || !kept.contains(w)) && matches(&p.exe, &p.aumid, &window_id(*w)));
            let mut w = if web { ours.iter().find(|(w, k)| !used.contains(w) && *k == key(p) && matches(&p.exe, &p.aumid, &window_id(*w))).map(|o| o.0) } else { find(&used) };
            if web && w.is_none() {
                let mut old = windows();
                old.extend(&used);
                browse(p);
                let t = Instant::now();
                while w.is_none() && t.elapsed() < Duration::from_secs(15) { std::thread::sleep(Duration::from_millis(100)); w = find(&old) }
                // Si el navegador estaba cerrado puede traer también las ventanas de la última vez: vale la de más arriba
                std::thread::sleep(Duration::from_millis(500));
                w = find(&old).or(w);
                if let Some(w) = w { ours.push((w, key(p))) }
            }
            // Una app que restaura sus propias ventanas no se lanza dos veces.
            if w.is_none() && !web {
                let again = opened.contains(&p.launch);
                if !again { unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(&p.launch), None, None, SW_SHOWNORMAL); } opened.push(p.launch.clone()) }
                let t = Instant::now();
                while w.is_none() && t.elapsed() < Duration::from_secs(if again { 2 } else { 12 }) { std::thread::sleep(Duration::from_millis(150)); w = find(&used) }
                std::thread::sleep(Duration::from_millis(250));
            }
            if let Some(w) = w {
                used.push(w);
                let r = RECT { left: p.rect[0], top: p.rect[1], right: p.rect[2], bottom: p.rect[3] };
                unsafe {
                    if MonitorFromRect(&r, MONITOR_DEFAULTTONULL).is_invalid() { continue }
                    if IsIconic(h(w)).as_bool() || IsZoomed(h(w)).as_bool() { let _ = ShowWindow(h(w), SW_RESTORE); }
                    let put = |f| { let _ = SetWindowPos(h(w), None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | f); };
                    // Al pasar a un monitor con otra escala la ventana cambia sola de tamaño: se coloca otra vez
                    if IsHungAppWindow(h(w)).as_bool() { put(SWP_ASYNCWINDOWPOS) } else { let from = on_monitor(w); put(Default::default()); if on_monitor(w) != from { put(Default::default()) } }
                    if p.max { let _ = ShowWindowAsync(h(w), SW_SHOWMAXIMIZED); }
                }
            }
        }
        if !then.is_empty() { post(Msg::Laid(then)) }
        post(Msg::Busy(None));
    });
}

/// Abre (o busca, si ya lo están) varias apps y, cuando están sus ventanas, avisa para colocarlas.
pub fn gather(list: Vec<crate::habla::Quien>, how: crate::habla::Como, here: usize) {
    crate::bus::com_thread("juntar", true, move || {
        let mut used: Vec<isize> = vec![];
        let n = list.len();
        let mut lost = vec![];
        for (k, q) in list.iter().enumerate() {
            if n > 1 { post(Msg::Busy(Some(format!("Abriendo {}  {} de {n}", q.name, k + 1)))) }
            let (mut exe, mut id) = (q.exe.clone(), q.aumid.clone());
            // De la lista de aplicaciones solo se sabe la entrada: el programa se averigua ahora
            if exe.is_empty() && id.is_empty() {
                let e = Entry { name: q.name.clone(), kind: "App", icon: q.icon.clone(), launch: q.launch.clone() };
                let p = crate::menu::pin(&e, &crate::menu::info(&e), &[]);
                (exe, id) = (p.exe, p.aumid);
            }
            let dir = exe.to_lowercase().rsplit_once('\\').map(|x| format!("{}\\", x.0)).filter(|d| d.matches('\\').count() > 2 && !d.contains("\\windows\\"));
            let old = windows();
            let is = |w: isize| { let i = window_id(w); matches(&exe, &id, &i) || dir.as_ref().is_some_and(|d| i.exe.to_lowercase().starts_with(d)) };
            let mut w = old.iter().copied().find(|w| !used.contains(w) && is(*w));
            if w.is_none() {
                unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(&q.launch), None, None, if calm() { SW_SHOWNOACTIVATE } else { SW_SHOWNORMAL }); }
                let t = Instant::now();
                while w.is_none() && t.elapsed() < Duration::from_secs(15) {
                    std::thread::sleep(Duration::from_millis(60));
                    let new: Vec<isize> = windows().into_iter().filter(|w| !old.contains(w) && !used.contains(w)).collect();
                    // Las que ponen otra ventana de arranque primero (Discord, juegos) acaban en una que se puede cambiar de tamaño
                    w = new.iter().copied().find(|w| is(*w) && resizable(*w)).or_else(|| (t.elapsed().as_secs() > 4).then(|| new.first().copied()).flatten());
                }
            }
            match w { Some(w) => used.push(w), None => lost.push(q.name.clone()) }
        }
        post(Msg::Ready(used, how, here, lost));
        post(Msg::Busy(None));
    });
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
pub fn autostart(set: Option<bool>) -> bool { autostart_at(&std::env::current_exe().unwrap_or_default().display().to_string(), set) }
pub fn autostart_at(exe: &str, set: Option<bool>) -> bool { unsafe {
    use windows::Win32::System::Registry::*;
    match set {
        Some(true) => { let v = format!("\"{exe}\""); let u: Vec<u16> = v.encode_utf16().chain([0]).collect(); let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("Rustydows"), REG_SZ.0, Some(u.as_ptr() as _), u.len() as u32 * 2); }
        Some(false) => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Rustydows")); }
        None => {}
    }
    RegGetValueW(HKEY_CURRENT_USER, RUN, w!("Rustydows"), RRF_RT_REG_SZ, None, None, None).is_ok()
} }

pub fn copy(s: &str) { crate::porta::copy(s, false) }
pub fn paste() -> Option<String> { unsafe {
    use windows::Win32::System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT};
    OpenClipboard(None).ok()?;
    let s = GetClipboardData(CF_UNICODETEXT.0 as u32).ok().and_then(|m| { let g = HGLOBAL(m.0); let p = GlobalLock(g) as *const u16; if p.is_null() { return None } let s = PCWSTR(p).to_string().ok(); let _ = GlobalUnlock(g); s });
    let _ = CloseClipboard();
    s
} }
