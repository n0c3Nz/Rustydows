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
static HELD: AtomicU32 = AtomicU32::new(0);
static USED: AtomicBool = AtomicBool::new(false);
const MARK: usize = 0x71A7A;

pub fn tap(vk: u16) { unsafe {
    let k = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } };
    SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32);
} }
/// Pega en la ventana que tiene el teclado.
pub fn paste() { unsafe {
    let k = |v: VIRTUAL_KEY, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: v, dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } };
    SendInput(&[k(VK_CONTROL, KEYBD_EVENT_FLAGS(0)), k(VK_V, KEYBD_EVENT_FLAGS(0)), k(VK_V, KEYEVENTF_KEYUP), k(VK_CONTROL, KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32);
} }
/// Pulsa una combinación con la tecla Windows (Vista de tareas, Win + P…).
pub fn win_combo(vk: u16) { unsafe {
    let k = |v: u16, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(v), dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } };
    SendInput(&[k(VK_LWIN.0, KEYEVENTF_EXTENDEDKEY), k(vk, KEYBD_EVENT_FLAGS(0)), k(vk, KEYEVENTF_KEYUP), k(VK_LWIN.0, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY)], std::mem::size_of::<INPUT>() as i32);
} }

unsafe extern "system" fn hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    if n == HC_ACTION as i32 {
        let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != MARK {
            let down = w.0 as u32 == WM_KEYDOWN || w.0 as u32 == WM_SYSKEYDOWN;
            let win = k.vkCode == VK_LWIN.0 as u32 || k.vkCode == VK_RWIN.0 as u32;
            if !down { HELD.store(0, Relaxed) }
            if win && down { if !DOWN.swap(true, Relaxed) { USED.store(false, Relaxed) } }
            else if win { if DOWN.swap(false, Relaxed) && !USED.load(Relaxed) && WIN_KEY.load(Relaxed) { tap(0xE8); post(Msg::WinKey) } }
            else if down && DOWN.load(Relaxed) {
                let alt = k.flags.0 & LLKHF_ALTDOWN.0 != 0;
                let modif = matches!(VIRTUAL_KEY(k.vkCode as u16), VK_LMENU | VK_RMENU | VK_MENU | VK_LSHIFT | VK_RSHIFT | VK_LCONTROL | VK_RCONTROL);
                if !modif || !alt { USED.store(true, Relaxed) }
                let c = k.vkCode as u8 as char;
                if alt && !modif && k.vkCode < 128 && (c.is_ascii_digit() || "NTDMCZXO".contains(c)) { tap(0xE8); post(Msg::Hot(c)); return LRESULT(1) }
                let ctrl = GetAsyncKeyState(VK_CONTROL.0 as i32) < 0;
                let first = HELD.swap(k.vkCode, Relaxed) != k.vkCode;
                if ctrl && !alt && c.is_ascii_digit() { if first { tap(0xE8); post(Msg::Snap(c as u8 - b'0')) } return LRESULT(1) }
                let dir = match VIRTUAL_KEY(k.vkCode as u16) { VK_LEFT => Some(Dir::Left), VK_UP => Some(Dir::Up), VK_RIGHT => Some(Dir::Right), VK_DOWN => Some(Dir::Down), _ => None };
                let shift = GetAsyncKeyState(VK_SHIFT.0 as i32) < 0;
                if ARROWS.load(Relaxed) && !alt && !ctrl && !shift {
                    let m = match dir { Some(Dir::Up) => Some(Msg::Grow(true)), Some(Dir::Down) => Some(Msg::Grow(false)), Some(d) => Some(Msg::Dir(d)), None if c == 'Z' && k.vkCode == 0x5A => Some(Msg::Hot('Z')), _ => None };
                    if let Some(m) = m { if first { tap(0xE8); post(m) } return LRESULT(1) }
                }
                // En minúscula, para distinguirlos de los de Win + Alt. Con Mayús no: Win + Mayús + S es la captura
                if PANELS.load(Relaxed) && !alt && !ctrl && !shift && k.vkCode < 128 && "NASQBWH".contains(c) { if first { tap(0xE8); post(Msg::Hot(c.to_ascii_lowercase())) } return LRESULT(1) }
                if let Some(d) = dir.filter(|_| alt && !ctrl) { if first { tap(0xE8); post(Msg::Dir(d)) } return LRESULT(1) }
            }
        }
    }
    CallNextHookEx(None, n, w, l)
} }

pub fn start() {
    let _ = std::thread::Builder::new().name("teclado".into()).spawn(|| unsafe {
        let Ok(_h) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) else { return };
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    });
}
