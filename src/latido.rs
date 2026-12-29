//! Pulso del hilo de la barra. Si se queda parado, lo apunta en `errores.txt` con lo último que estaba haciendo;
//! si no vuelve, termina el programa para que el guardián devuelva la barra de Windows y abra Rustydows otra vez.
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::IsHungAppWindow;

/// Desde cuándo está ocupado; 0, esperando mensajes.
pub static BUSY: AtomicU64 = AtomicU64::new(0);
static MSG: AtomicU32 = AtomicU32::new(0);
static STEP: Mutex<&str> = Mutex::new("nada");
/// Código con el que se termina a sí mismo; como los fallos de Windows, empieza por 0xC.
const CODE: u32 = 0xC000_0194;
const LOOK: u64 = 500;
/// Vueltas de vigilancia, y no horas de reloj: con el PC suspendido el tiempo pasa sin que nadie esté parado.
const NOTE: u32 = 6;
const END: u32 = 24;

pub fn busy(msg: Option<u32>) { if let Some(m) = msg { MSG.store(m, Relaxed) } BUSY.store(unsafe { GetTickCount64() }, Relaxed) }
pub fn rest() { BUSY.store(0, Relaxed) }
pub fn step(n: &'static str) { if let Ok(mut s) = STEP.try_lock() { *s = n } }
/// ¿Acabó por un fallo? Cerrarlo a propósito (salir, el Administrador de tareas, apagar el PC) no cuenta.
pub fn crashed(code: u32) -> bool { code >= 0x8000_0000 || code == 101 }

pub fn watch(main: isize) {
    std::thread::spawn(move || {
        let (mut seen, mut n) = (0, 0);
        loop {
            std::thread::sleep(Duration::from_millis(LOOK));
            let t = BUSY.load(Relaxed);
            if t == 0 || t != seen { seen = t; n = 0; continue }
            // Un menú o un diálogo de Windows atiende él mismo los mensajes: eso no es estar parado
            if !unsafe { IsHungAppWindow(HWND(main as _)).as_bool() } && n + 1 >= END { continue }
            n += 1;
            if n != NOTE && n != END { continue }
            let step = STEP.try_lock().map_or("?", |s| *s);
            crate::log(&format!("parada de {} s; mensaje {:#x}, último paso: {step}{}", n as u64 * LOOK / 1000, MSG.load(Relaxed), if n == END { "; se cierra para volver a abrirse" } else { "" }));
            if n == END { unsafe { let _ = TerminateProcess(GetCurrentProcess(), CODE); } }
        }
    });
}

#[cfg(test)]
mod tests {
    #[test] fn fallos() {
        for c in [0xC000_0005, 0xC000_0409, 0xCFFF_FFFF, super::CODE, 101] { assert!(super::crashed(c), "{c:x}") }
        // Salir, el Administrador de tareas y el cierre de sesión
        for c in [0, 1, 0x4001_0004] { assert!(!super::crashed(c), "{c:x}") }
    }
}
