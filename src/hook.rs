//! Teclado global: la tecla Windows y los atajos Win + Alt. Vive en su propio hilo para no frenar nunca la escritura.
use crate::bus::{post, Msg};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use crate::zones::Dir;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static WIN_KEY: AtomicBool = AtomicBool::new(true);
static DOWN: AtomicBool = AtomicBool::new(false);
/// Sin el organizador de Windows, Win + flechas y Win + Z son nuestros.
pub static ARROWS: AtomicBool = AtomicBool::new(false);
/// Win + N, A, S… abren nuestros paneles.
pub static PANELS: AtomicBool = AtomicBool::new(true);
/// Win + J: hablarle a la barra mientras se mantiene.
/// Claude está haciendo algo: Escape lo para (y sigue llegando a quien la espere).
pub static ESC: AtomicBool = AtomicBool::new(false);
/// Hay algo señalado en pantalla: Escape lo quita.
pub static GUIA: AtomicBool = AtomicBool::new(false);
pub static VOICE: AtomicBool = AtomicBool::new(true);
/// Alt + Tab es nuestro, y si se está usando ahora.
pub static ALTTAB: AtomicBool = AtomicBool::new(false);
pub static SWITCH: AtomicBool = AtomicBool::new(false);
/// Las teclas de volumen son nuestras: así Windows no enseña su barrita.
pub static VOL: AtomicBool = AtomicBool::new(false);
static TALK: AtomicBool = AtomicBool::new(false);
static HELD: AtomicU32 = AtomicU32::new(0);
static USED: AtomicBool = AtomicBool::new(false);
pub const MARK: usize = 0x71A7A;
/// Teclas pulsadas por la persona, y cuándo fue la última: mientras teclea, Claude espera.
static KEYS: AtomicU32 = AtomicU32::new(0);
static LAST: AtomicU32 = AtomicU32::new(0);
pub fn since_key() -> u32 { unsafe { windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(LAST.load(Relaxed)) } }

pub fn tap(vk: u16) { unsafe {
    let k = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } };
    SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32);
} }
/// Pega en la ventana que tiene el teclado.
pub fn paste() { unsafe {
    let k = |v: VIRTUAL_KEY, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } };
    SendInput(&[k(VK_CONTROL, KEYBD_EVENT_FLAGS(0)), k(VK_V, KEYBD_EVENT_FLAGS(0)), k(VK_V, KEYEVENTF_KEYUP), k(VK_CONTROL, KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32);
} }
/// Pulsa y suelta teclas, solo si el teclado lo tiene esa ventana.
pub fn keys(w: isize, v: &[(VIRTUAL_KEY, bool)]) -> bool { unsafe {
    if GetForegroundWindow().0 as isize != w { return false }
    let v: Vec<INPUT> = v.iter().map(|(k, up)| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: *k, dwFlags: if *up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, dwExtraInfo: MARK, ..Default::default() } } }).collect();
    SendInput(&v, std::mem::size_of::<INPUT>() as i32) as usize == v.len()
} }
/// Teclea un texto en esa ventana. Al final va un espacio, que cierra las sugerencias de menciones y emojis.
pub fn write(w: isize, s: &str) -> bool { unsafe {
    let s: Vec<u16> = s.encode_utf16().chain([32]).collect();
    for c in s.chunks(24) {
        if GetForegroundWindow().0 as isize != w { return false }
        let v: Vec<INPUT> = c.iter().flat_map(|c| [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP].map(|f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: *c, dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } })).collect();
        if SendInput(&v, std::mem::size_of::<INPUT>() as i32) as usize != v.len() { return false }
        std::thread::sleep(std::time::Duration::from_millis(12));
    }
    true
} }
/// Lo que lleva tecleado la persona.
pub fn typed() -> u32 { KEYS.load(Relaxed) }
/// Teclea un texto tal cual en esa ventana, de letra en letra: hay programas (el Bloc de notas nuevo) que con varias a la vez repiten la última. Se para si se cambia de ventana, si la persona toca el teclado o si `go` dice que no.
/// Los saltos de línea van con Mayús, que en un chat Intro lo enviaría.
pub fn type_text(w: isize, s: &str, go: &dyn Fn() -> bool) -> bool {
    let n = KEYS.load(Relaxed);
    for (k, l) in s.replace('\r', "").replace('\t', "    ").split('\n').enumerate() {
        if k > 0 && !keys(w, &[(VK_SHIFT, false), (VK_RETURN, false), (VK_RETURN, true), (VK_SHIFT, true)]) { return false }
        for c in l.chars() { unsafe {
            let mut b = [0u16; 2];
            let c = c.encode_utf16(&mut b);
            if GetForegroundWindow().0 as isize != w || KEYS.load(Relaxed) != n || !go() { return false }
            let v: Vec<INPUT> = c.iter().flat_map(|c| [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP].map(|f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wScan: *c, dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } })).collect();
            if SendInput(&v, std::mem::size_of::<INPUT>() as i32) as usize != v.len() { return false }
            std::thread::sleep(std::time::Duration::from_millis(9));
        } }
    }
    true
}
/// Pulsa una combinación con la tecla Windows (Vista de tareas, Win + P…).
pub fn win_combo(vk: u16) { unsafe {
    let k = |v: u16, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(v), dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } };
    SendInput(&[k(VK_LWIN.0, KEYEVENTF_EXTENDEDKEY), k(vk, KEYBD_EVENT_FLAGS(0)), k(vk, KEYEVENTF_KEYUP), k(VK_LWIN.0, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)], std::mem::size_of::<INPUT>() as i32);
} }

/// En las pruebas no cuenta el teclado de verdad: quien esté usando el PC puede tener Ctrl pulsado.
fn held(k: VIRTUAL_KEY) -> bool { !cfg!(test) && unsafe { GetAsyncKeyState(k.0 as i32) } < 0 }
unsafe extern "system" fn hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    if n == HC_ACTION as i32 {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != MARK {
            let down = w.0 as u32 == WM_KEYDOWN || w.0 as u32 == WM_SYSKEYDOWN;
            if down { KEYS.fetch_add(1, Relaxed); LAST.store(k.time, Relaxed) }
            let win = k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32;
            if !down { HELD.store(0, Relaxed); if (win || k.vkCode == 0x4A) && TALK.swap(false, Relaxed) { post(Msg::Talk(false)) } }
            if down && k.vkCode == VK_ESCAPE.0 as u32 && (ESC.load(Relaxed) || GUIA.load(Relaxed)) { post(Msg::IaStop) }
            let vk = VIRTUAL_KEY(k.vkCode as u16);
            if VOL.load(Relaxed) { if let Some(d) = match vk { VK_VOLUME_UP => Some(1), VK_VOLUME_DOWN => Some(-1), VK_VOLUME_MUTE => Some(0), _ => None } { if down { let again = HELD.swap(k.vkCode, Relaxed) == k.vkCode; if d != 0 || !again { post(Msg::VolKey(d)) } } return LRESULT(1) } }
            // Alt sigue llegando a la ventana de debajo; el toque de 0xE8 evita que lo tome por «abre tu menú»
            if down && vk == VK_TAB && k.flags.0 & LLKHF_ALTDOWN.0 != 0 && !DOWN.load(Relaxed) && ALTTAB.load(Relaxed) && !held(VK_CONTROL) {
                if !SWITCH.swap(true, Relaxed) { tap(0xE8) }
                post(Msg::Tab(if held(VK_SHIFT) { -1 } else { 1 }));
                return LRESULT(1)
            }
            if SWITCH.load(Relaxed) {
                if !down && matches!(vk, VK_LMENU | VK_RMENU | VK_MENU) { SWITCH.store(false, Relaxed); post(Msg::Tab(0)) }
                if down { let m = match vk { VK_DOWN => 1, VK_UP => -1, VK_RIGHT => 3, VK_LEFT => 4, VK_ESCAPE => 2, _ => 9 }; if m == 2 { SWITCH.store(false, Relaxed) } if m != 9 { post(Msg::Tab(m)); return LRESULT(1) } }
            }
            if win && down { if !DOWN.swap(true, Relaxed) { USED.store(false, Relaxed) } }
            else if win { if DOWN.swap(false, Relaxed) && !USED.load(Relaxed) && WIN_KEY.load(Relaxed) { tap(0xE8); post(Msg::WinKey) } }
            else if down && DOWN.load(Relaxed) {
                let alt = k.flags.0 & LLKHF_ALTDOWN.0 != 0;
                let modif = matches!(VIRTUAL_KEY(k.vkCode as u16), VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_LCONTROL | VK_RCONTROL);
                if !modif || !alt { USED.store(true, Relaxed) }
                let c = k.vkCode as u8 as char;
                if alt && !modif && k.vkCode < 128 && (c.is_ascii_digit() || "NTDMCZXO".contains(c)) { tap(0xE8); post(Msg::Hot(c)); return LRESULT(1) }
                let ctrl = held(VK_CONTROL);
                let first = HELD.swap(k.vkCode, Relaxed) != k.vkCode;
                if ctrl && !alt && c.is_ascii_digit() { if first { tap(0xE8); post(Msg::Snap(c as u8 - b'0')) } return LRESULT(1) }
                let dir = match VIRTUAL_KEY(k.vkCode as u16) { VK_LEFT => Some(Dir::Left), VK_UP => Some(Dir::Up), VK_RIGHT => Some(Dir::Right), VK_DOWN => Some(Dir::Down), _ => None };
                let shift = held(VK_SHIFT);
                if ARROWS.load(Relaxed) && !alt && !ctrl && !shift {
                    let m = match dir { Some(Dir::Up) => Some(Msg::Grow(true)), Some(Dir::Down) => Some(Msg::Grow(false)), Some(d) => Some(Msg::Dir(d)), None if c == 'Z' && k.vkCode == 0x5A => Some(Msg::Hot('Z')), _ => None };
                    if let Some(m) = m { if first { tap(0xE8); post(m) } return LRESULT(1) }
                }
                if k.vkCode == 0x4A && VOICE.load(Relaxed) && !alt && !ctrl && !shift { if !TALK.swap(true, Relaxed) { tap(0xE8); post(Msg::Talk(true)) } return LRESULT(1) }
                // En minúscula, para distinguirlos de los de Win + Alt. Con Mayús no: Win + Mayús + S es la captura
                if PANELS.load(Relaxed) && !alt && !ctrl && !shift && k.vkCode < 128 && "NASQBWH".contains(c) { if first { tap(0xE8); post(Msg::Hot(c.to_ascii_lowercase())) } return LRESULT(1) }
                if let Some(d) = dir.filter(|_| alt && !ctrl) { if first { tap(0xE8); post(Msg::Dir(d)) } return LRESULT(1) }
            }
        }
    }
    CallNextHookEx(None, n, w, l)
} }

#[cfg(test)]
mod tests {
    use super::*;
    fn key(vk: VIRTUAL_KEY, down: bool, alt: bool) -> bool {
        let k = KBDLLHOOKSTRUCT { vkCode: vk.0 as u32, flags: if alt { LLKHF_ALTDOWN } else { KBDLLHOOKSTRUCT_FLAGS(0) }, ..Default::default() };
        unsafe { hook(HC_ACTION as i32, WPARAM(if down { WM_SYSKEYDOWN } else { WM_KEYUP } as usize), LPARAM(&k as *const _ as isize)).0 == 1 }
    }
    #[test] fn volumen() {
        assert!(!key(VK_VOLUME_UP, true, false));
        VOL.store(true, Relaxed);
        for k in [VK_VOLUME_UP, VK_VOLUME_DOWN, VK_VOLUME_MUTE] { assert!(key(k, true, false) && key(k, false, false)) }
        assert!(!key(VK_MEDIA_PLAY_PAUSE, true, false));
        VOL.store(false, Relaxed);
    }
    #[test] fn alt_tab() {
        let on = || SWITCH.load(Relaxed);
        // Apagado, o sin Alt, Tab es de quien lo espere
        ALTTAB.store(false, Relaxed);
        assert!(!key(VK_TAB, true, true) && !on());
        ALTTAB.store(true, Relaxed);
        assert!(!key(VK_TAB, true, false) && !on());
        // Las flechas y Escape solo se toman mientras se está eligiendo
        assert!(!key(VK_RIGHT, true, true) && !key(VK_ESCAPE, true, true));
        assert!(key(VK_TAB, true, true) && on() && key(VK_RIGHT, true, true) && key(VK_TAB, true, true));
        // Alt sí llega a la ventana: si no, se quedaría pulsada para ella
        assert!(!key(VK_LMENU, false, false) && !on());
        assert!(key(VK_TAB, true, true) && key(VK_ESCAPE, true, true) && !on());
        assert!(!key(VK_LMENU, false, false));
    }
}
pub fn start() {
    let _ = std::thread::Builder::new().name("teclado".into()).spawn(|| unsafe {
        let Ok(_h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) else { return };
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    });
}
