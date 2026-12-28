//! Bandeja del sistema: una ventana puente recibe los iconos y los reenvía a la del Explorador.
use crate::bus::{post, Msg, Px};
use crate::state::TrayIcon;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Op { pub msg: u32, pub flags: u32, pub icon: TrayIcon, pub px: Option<Px> }
static HWND_: AtomicIsize = AtomicIsize::new(0);
static SEQ: AtomicU32 = AtomicU32::new(0);
/// Dónde está la barra, para las apps que preguntan la posición de su icono.
pub static POS: AtomicU32 = AtomicU32::new(0);

pub fn start(inst: HINSTANCE) { bridge(inst, true) }
pub fn bridge(inst: HINSTANCE, announce: bool) { unsafe {
    let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
    RegisterClassW(&wc);
    let n = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("TrayNotifyWnd"), ..Default::default() };
    RegisterClassW(&n);
    if let Ok(w) = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), None, WS_POPUP | WS_CLIPCHILDREN, 0, 0, 0, 0, None, None, Some(inst), None) {
        let _ = CreateWindowExW(Default::default(), w!("TrayNotifyWnd"), None, WS_CHILD, 0, 0, 0, 0, Some(w), None, Some(inst), None);
        HWND_.store(w.0 as isize, Ordering::SeqCst);
        raise();
        // Las apps vuelven a registrar sus iconos al oír esto
        if announce { let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0)); }
    }
} }
/// Debe seguir por encima de la original para que las apps la encuentren primero.
pub fn raise() { unsafe { let w = HWND(HWND_.load(Ordering::SeqCst) as _); if !w.is_invalid() { let _ = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }
/// Hace algo con la barra original por delante de la puente.
pub fn aside<T>(f: impl FnOnce() -> T) -> T { unsafe {
    let w = HWND(HWND_.load(Ordering::SeqCst) as _);
    if !w.is_invalid() { let _ = SetWindowPos(w, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
    let r = f();
    raise();
    r
} }
pub fn stop() { unsafe { let w = HWND(HWND_.swap(0, Ordering::SeqCst) as _); if !w.is_invalid() { let _ = DestroyWindow(w); } } }

fn u32at(b: &[u8], o: usize) -> u32 { b.get(o..o + 4).map_or(0, |s| u32::from_le_bytes(s.try_into().unwrap())) }

unsafe extern "system" fn proc(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
    if m == WM_COPYDATA {
        if let Some(c) = (lp.0 as *const COPYDATASTRUCT).as_ref() {
            if !c.lpData.is_null() && c.dwData == 1 {
                let ok = parse(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize));
                let r = forward(m, wp, lp);
                return ok.map_or(r, |ok| LRESULT(ok as isize))
            }
            if c.dwData == 3 && c.cbData >= 8 { let p = POS.load(Ordering::Relaxed); let b = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize); return LRESULT(if u32at(b, 4) == 1 { p as isize } else { (24 << 16) | 24 }) }
        }
        return forward(m, wp, lp);
    }
    if m == WM_TIMER || m == WM_CLOSE || m == WM_QUERYENDSESSION { return DefWindowProcW(w, m, wp, lp) }
    // Órdenes que otras apps mandan a la barra (minimizar todo, etc.)
    if m == WM_COMMAND || m >= WM_USER && m < 0xC000 { return forward(m, wp, lp) }
    DefWindowProcW(w, m, wp, lp)
} }
unsafe fn forward(m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT { unsafe {
    let mut r = 0usize;
    if let Some(t) = crate::taskbar::bars().first() { SendMessageTimeoutW(*t, m, wp, lp, SMTO_ABORTIFHUNG, 2000, Some(&mut r)); }
    LRESULT(r as isize)
} }

/// De qué icono se trata: por su GUID si lo tiene o, si no, por su ventana y su número.
type Key = (u128, isize, u32);
fn key(t: &TrayIcon) -> Key { if t.guid != 0 { (t.guid, 0, 0) } else { (0, t.hwnd, t.uid) } }
/// Los iconos de los que ya se sabe a dónde mandar los clics.
static KNOWN: std::sync::Mutex<Vec<Key>> = std::sync::Mutex::new(vec![]);
/// Lo que se contesta a la app. La barra original ya tiene sus iconos, así que ella diría que sí a un cambio en uno que aquí
/// aún no se conoce y la app no volvería a presentarse: con un «no» lo añade entero, con el mensaje al que van los clics.
fn answer(known: &mut Vec<Key>, msg: u32, flags: u32, t: &TrayIcon) -> Option<bool> {
    let k = key(t);
    let have = known.contains(&k);
    match msg {
        0 | 1 if flags & NIF_MESSAGE.0 != 0 => { if !have { known.push(k) } Some(true) }
        0 => Some(true),
        1 | 4 => (!have).then_some(false),
        2 => { known.retain(|x| *x != k); have.then_some(true) }
        _ => None,
    }
}
pub fn forget(t: &TrayIcon) { if let Ok(mut k) = KNOWN.lock() { let i = key(t); k.retain(|x| *x != i) } }
/// NOTIFYICONDATA de 32 bits tal como viaja entre procesos.
unsafe fn parse(b: &[u8]) -> Option<bool> { unsafe {
    if u32at(b, 0) != 0x34753423 { return None }
    let msg = u32at(b, 4);
    let n = &b[8..];
    if n.len() < 24 { return None }
    let flags = u32at(n, 12);
    let ws = |o: usize, len: usize| { let v: Vec<u16> = n.get(o..o + len * 2).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&v) };
    let mut t = TrayIcon { hwnd: u32at(n, 4) as i32 as isize, uid: u32at(n, 8), cb: u32at(n, 16), ..Default::default() };
    if flags & NIF_GUID.0 != 0 { t.guid = n.get(936..952).map_or(0, |g| u128::from_le_bytes(g.try_into().unwrap())) }
    if flags & NIF_TIP.0 != 0 { t.tip = ws(24, 128) }
    if flags & NIF_STATE.0 != 0 { t.hidden = u32at(n, 284) & u32at(n, 280) & 1 != 0 }
    if msg == NIM_SETVERSION.0 { t.ver = u32at(n, 800) }
    let mut px = None;
    if flags & NIF_ICON.0 != 0 { px = pixels(HICON(u32at(n, 20) as i32 as isize as _)); t.icon = format!("tray:{}", SEQ.fetch_add(1, Ordering::Relaxed)) }
    let r = KNOWN.lock().ok().and_then(|mut k| answer(&mut k, msg, flags, &t));
    post(Msg::Tray(Op { msg, flags, icon: t, px }));
    r
} }

unsafe fn pixels(i: HICON) -> Option<Px> { unsafe {
    if i.is_invalid() { return None }
    const S: i32 = 32;
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: S, biHeight: -S, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let dc = CreateCompatibleDC(None);
    let mut bits = std::ptr::null_mut();
    let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    let old = SelectObject(dc, bmp.into());
    let ok = DrawIconEx(dc, 0, 0, i, S, S, 0, None, DI_NORMAL).is_ok();
    let _ = GdiFlush();
    let mut v = std::slice::from_raw_parts(bits as *const u8, (S * S * 4) as usize).to_vec();
    SelectObject(dc, old);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(dc);
    // Iconos antiguos sin canal alfa: lo pintado es opaco
    if v.chunks_exact(4).all(|p| p[3] == 0) { for p in v.chunks_exact_mut(4) { if p[0] | p[1] | p[2] != 0 { p[3] = 255 } } }
    else { for p in v.chunks_exact_mut(4) { for k in 0..3 { p[k] = p[k].min(p[3]) } } }
    ok.then_some((S as u32, S as u32, v))
} }

/// Entrega un clic a la app dueña del icono.
pub fn click(t: &TrayIcon, x: i32, y: i32, right: bool, double: bool) { unsafe {
    let w = HWND(t.hwnd as _);
    let mut pid = 0;
    GetWindowThreadProcessId(w, Some(&mut pid));
    let _ = AllowSetForegroundWindow(pid);
    let send = |m: u32| { let (wp, lp) = if t.ver >= 4 { ((x as u16 as usize) | ((y as u16 as usize) << 16), (m as isize) | ((t.uid as isize) << 16)) } else { (t.uid as usize, m as isize) }; let _ = SendNotifyMessageW(w, t.cb, WPARAM(wp), LPARAM(lp)); };
    if right { send(WM_RBUTTONDOWN); send(WM_RBUTTONUP); if t.ver >= 3 { send(WM_CONTEXTMENU) } }
    else if double { send(WM_LBUTTONDBLCLK); send(WM_LBUTTONUP) }
    else { send(WM_LBUTTONDOWN); send(WM_LBUTTONUP); if t.ver >= 3 { send(NIN_SELECT) } }
} }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn respuestas_a_las_apps() {
        let t = TrayIcon { hwnd: 5, uid: 1, ..Default::default() };
        let mut k = vec![];
        // Un cambio en un icono que aún no se conoce: que se presente entero
        assert_eq!(answer(&mut k, 1, 0xae, &t), Some(false));
        assert_eq!(answer(&mut k, 0, 7, &t), Some(true));
        assert_eq!(answer(&mut k, 1, 2, &t), None);
        assert_eq!(answer(&mut k, 2, 0, &t), Some(true));
        assert_eq!(answer(&mut k, 1, 2, &t), Some(false));
        // Con GUID da igual desde qué ventana hable
        let (a, b) = (TrayIcon { guid: 9, hwnd: 1, ..Default::default() }, TrayIcon { guid: 9, hwnd: 2, ..Default::default() });
        assert_eq!(answer(&mut k, 0, 0x27, &a), Some(true));
        assert_eq!(answer(&mut k, 1, 0x22, &b), None);
    }
}
