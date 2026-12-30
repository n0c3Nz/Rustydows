//! Oculta la barra de Windows y la devuelve siempre, también si el proceso muere.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Barras del Explorador (no la ventana puente de la bandeja, que es nuestra).
pub fn bars() -> Vec<HWND> { unsafe {
    let mut v = vec![];
    for c in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
        let mut last = None;
        while let Ok(w) = FindWindowExW(None, last, c, None) {
            let mut pid = 0;
            GetWindowThreadProcessId(w, Some(&mut pid));
            if pid != GetCurrentProcessId() && crate::shell::pid_exe(pid).to_lowercase().ends_with("\\explorer.exe") { v.push(w) }
            last = Some(w);
        }
    }
    v
} }
fn data() -> APPBARDATA { APPBARDATA { cbSize: std::mem::size_of::<APPBARDATA>() as u32, ..Default::default() } }
/// Windows entrega estas peticiones a la primera `Shell_TrayWnd` que encuentra. Si es nuestra ventana
/// puente, la franja se pierde por el camino: se aparta mientras dura la llamada.
fn ask(m: u32, d: &mut APPBARDATA) -> usize { crate::tray::aside(|| unsafe { SHAppBarMessage(m, d) }) }
pub fn state() -> u32 { ask(ABM_GETSTATE, &mut data()) as u32 }
fn set_state(s: u32) { let mut d = data(); d.hWnd = bars().first().copied().unwrap_or_default(); d.lParam = LPARAM(s as isize); ask(ABM_SETSTATE, &mut d); }

/// Transparencia de la ventana entera: sobrevive a las animaciones del Explorador, que rehacen la región.
unsafe fn alpha(b: HWND, a: u8) { unsafe {
    let ex = GetWindowLongPtrW(b, GWL_EXSTYLE);
    let lay = WS_EX_LAYERED.0 as isize;
    let mut cur = 255u8;
    let known = ex & lay != 0 && GetLayeredWindowAttributes(b, None, Some(&mut cur), None).is_ok();
    if (known && cur == a) || (!known && a == 255) { return }
    if ex & lay == 0 { SetWindowLongPtrW(b, GWL_EXSTYLE, ex | lay); }
    let _ = SetLayeredWindowAttributes(b, COLORREF(0), a, LWA_ALPHA);
} }
/// Windows 11 vuelve a mostrar su barra si se oculta con ShowWindow. En su lugar se le da una
/// región vacía: sigue existiendo, pero ni se pinta ni recibe el ratón.
pub fn hide(first: bool) { unsafe {
    if first { set_state(ABS_AUTOHIDE) }
    for b in bars() {
        let mut r = RECT::default();
        alpha(b, 0);
        if GetWindowRgnBox(b, &mut r) != NULLREGION { SetWindowRgn(b, Some(CreateRectRgn(0, 0, 0, 0)), true); }
    }
} }
/// ¿Tapada del todo? (para las pruebas)
pub fn hidden() -> bool { unsafe { let v = bars(); !v.is_empty() && v.iter().all(|b| { let mut r = RECT::default(); let mut a = 255; let _ = GetLayeredWindowAttributes(*b, None, Some(&mut a), None); a == 0 || GetWindowRgnBox(*b, &mut r) == NULLREGION }) } }
const BANNER: [&str; 3] = ["Notificación nueva", "Nueva notificación", "New notification"];
pub fn is_banner(w: HWND) -> bool { crate::shell::class(w.0 as isize) == "Windows.UI.Core.CoreWindow" && BANNER.contains(&crate::shell::title(w.0 as isize).as_str()) }
/// La ventana donde Windows saca sus avisos. Siempre es la misma, también cuando no hay ninguno.
fn banners() -> Vec<HWND> { unsafe {
    let (mut v, mut last) = (vec![], None);
    while let Ok(w) = FindWindowExW(None, last, w!("Windows.UI.Core.CoreWindow"), None) {
        last = Some(w);
        if !BANNER.contains(&crate::shell::title(w.0 as isize).as_str()) { continue }
        let mut pid = 0;
        GetWindowThreadProcessId(w, Some(&mut pid));
        if crate::shell::pid_exe(pid).to_lowercase().ends_with("\\shellexperiencehost.exe") { v.push(w) }
    }
    v
} }
/// Los avisos de Windows, invisibles o como siempre. No se apagan: siguen llegando y sonando, y de ahí los lee la barra.
pub fn banner(off: bool) { unsafe {
    for b in banners() {
        let mut r = RECT::default();
        if off { alpha(b, 0); if GetWindowRgnBox(b, &mut r) != NULLREGION { SetWindowRgn(b, Some(CreateRectRgn(0, 0, 0, 0)), true); } }
        else {
            let ex = GetWindowLongPtrW(b, GWL_EXSTYLE);
            if ex & WS_EX_LAYERED.0 as isize == 0 { continue }
            alpha(b, 255); SetWindowRgn(b, None, true); SetWindowLongPtrW(b, GWL_EXSTYLE, ex & !(WS_EX_LAYERED.0 as isize));
        }
    }
} }
pub fn restore(old: u32) { unsafe {
    banner(false);
    for b in bars() { alpha(b, 255); SetWindowRgn(b, None, true); let _ = ShowWindow(b, SW_SHOWNA); }
    set_state(old & ABS_AUTOHIDE);
    native_snap(None);
    native_anim(None);
} }
/// Las animaciones de ventana de Windows. También solo en memoria: `None` vuelve a lo guardado por el usuario.
pub fn native_anim(on: Option<bool>) { unsafe {
    let on = on.unwrap_or_else(|| {
        let (mut b, mut n) = ([0u16; 8], 16u32);
        let r = RegGetValueW(HKEY_CURRENT_USER, w!("Control Panel\\Desktop\\WindowMetrics"), w!("MinAnimate"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n));
        r.is_err() || b[0] != b'0' as u16
    });
    let mut a = ANIMATIONINFO { cbSize: std::mem::size_of::<ANIMATIONINFO>() as u32, iMinAnimate: 0 };
    let _ = SystemParametersInfoW(SPI_GETANIMATION, a.cbSize, Some(&mut a as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    if (a.iMinAnimate != 0) != on { a.iMinAnimate = on as i32; let _ = SystemParametersInfoW(SPI_SETANIMATION, a.cbSize, Some(&mut a as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
} }
pub fn snap_on() -> bool { unsafe { let mut v = BOOL(1); let _ = SystemParametersInfoW(SPI_GETWINARRANGING, 0, Some(&mut v as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); v.as_bool() } }
/// El organizador de Windows: acople a los bordes, selector de diseños y Win + flechas.
/// Se cambia solo en memoria, nunca en el registro: `None` vuelve a lo que el usuario tiene guardado,
/// y aunque todo fallara Windows lo recupera al iniciar sesión.
pub fn native_snap(on: Option<bool>) { unsafe {
    let on = on.unwrap_or_else(|| {
        let (mut b, mut n) = ([0u16; 8], 16u32);
        let r = RegGetValueW(HKEY_CURRENT_USER, w!("Control Panel\\Desktop"), w!("WindowArrangementActive"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n));
        r.is_err() || b[0] != b'0' as u16
    });
    if snap_on() != on { let _ = SystemParametersInfoW(SPI_SETWINARRANGING, on as u32, None, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)); }
} }
/// Cambia cuando el Explorador se reinicia.
pub fn main_bar() -> isize { bars().first().map_or(0, |b| b.0 as isize) }

/// Proceso guardián: espera a que muera la barra y repone la de Windows. Si ha muerto por un fallo, la vuelve a abrir;
/// si duró menos de un minuto no, para no entrar en una rueda.
pub fn guard(pid: u32, old: u32) { unsafe {
    let t0 = std::time::Instant::now();
    let mut code = 0;
    if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) { WaitForSingleObject(p, INFINITE); let _ = GetExitCodeProcess(p, &mut code); let _ = CloseHandle(p); }
    let least = if cfg!(debug_assertions) { std::env::var("RUSTY_VIVIDO").ok().and_then(|v| v.parse().ok()) } else { None }.unwrap_or(60);
    let again = crate::latido::crashed(code) && t0.elapsed().as_secs() >= least;
    std::thread::sleep(std::time::Duration::from_millis(150));
    // Si ya hay otro Rustydows en marcha, la barra es suya.
    let test = if cfg!(debug_assertions) { std::env::var("RUSTY_VUELTA").ok() } else { None };
    if test.is_none() { if FindWindowW(w!("RustydowsMain"), None).is_ok() { return } restore(old) }
    if !again { return }
    crate::log(&format!("la barra terminó con {code:#x}: se vuelve a abrir"));
    std::thread::sleep(std::time::Duration::from_millis(600));
    if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).arg("--vuelta").args(test.unwrap_or_default().split_whitespace()).spawn(); }
} }

/// Reserva la franja de la barra para que las ventanas maximizadas no la tapen.
pub fn reserve(w: HWND, mon: RECT, height: i32, top: bool, new: bool) {
    let mut d = data();
    d.hWnd = w;
    d.uCallbackMessage = WM_APP + 2;
    if new { ask(ABM_NEW, &mut d); }
    d.uEdge = if top { ABE_TOP } else { ABE_BOTTOM };
    d.rc = if top { RECT { bottom: mon.top + height, ..mon } } else { RECT { top: mon.bottom - height, ..mon } };
    ask(ABM_SETPOS, &mut d);
}
/// ¿Respeta el escritorio la franja de la barra en esa pantalla?
pub fn booked(m: HMONITOR, height: i32, top: bool) -> bool { unsafe {
    let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(m, &mut i).as_bool() { return true }
    if top { i.rcWork.top >= i.rcMonitor.top + height } else { i.rcWork.bottom <= i.rcMonitor.bottom - height }
} }
pub fn release(w: HWND) { let mut d = data(); d.hWnd = w; ask(ABM_REMOVE, &mut d); }

#[cfg(test)]
mod tests {
    use super::*;
    /// Con la ventana de avisos de verdad: se tapa, se comprueba y se deja como estaba.
    #[test] #[ignore] fn aviso_de_windows() { unsafe {
        let v = banners();
        assert!(!v.is_empty(), "no está la ventana de avisos");
        let ex = |b| GetWindowLongPtrW(b, GWL_EXSTYLE);
        let was: Vec<isize> = v.iter().map(|b| ex(*b)).collect();
        println!("{v:?} {was:x?}");
        banner(true); banner(true);
        for b in &v { let (mut a, mut r) = (9, RECT::default()); assert!(GetLayeredWindowAttributes(*b, None, Some(&mut a), None).is_ok() && a == 0, "alfa {a}"); println!("región {:?}", GetWindowRgnBox(*b, &mut r)); assert!(is_banner(*b)) }
        banner(false);
        assert_eq!(v.iter().map(|b| ex(*b)).collect::<Vec<_>>(), was);
    } }
}
