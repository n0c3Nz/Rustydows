//! Solo en desarrollo, con `RUSTY_PILA` (milisegundos): si el hilo de la barra se queda parado más de eso, escribe dónde está.
use crate::latido::BUSY;
use std::sync::atomic::Ordering::Relaxed;
use windows::core::*;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;


unsafe extern "system" fn tab(p: HANDLE, a: u64) -> *mut std::ffi::c_void { unsafe { SymFunctionTableAccess64(p, a) } }
unsafe extern "system" fn base(p: HANDLE, a: u64) -> u64 { unsafe { SymGetModuleBase64(p, a) } }
#[repr(C, align(16))]
struct Ctx(CONTEXT);
pub fn watch() {
    let Some(max) = std::env::var("RUSTY_PILA").ok().and_then(|v| v.parse::<u64>().ok()) else { return };
    let id = unsafe { GetCurrentThreadId() };
    std::thread::spawn(move || unsafe {
        let me = GetCurrentProcess();
        let _ = SymInitializeW(me, None, true);
        let Ok(th) = OpenThread(THREAD_ALL_ACCESS, false, id) else { return };
        let mut seen = 0;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let t = BUSY.load(Relaxed);
            let gone = GetTickCount64().saturating_sub(t);
            if t == 0 || t == seen || gone < max { continue }
            seen = t;
            SuspendThread(th);
            let mut c: Ctx = std::mem::zeroed();
            c.0.ContextFlags = CONTEXT_FLAGS(0x10000B);
            let ok = GetThreadContext(th, &mut c.0).is_ok();
            ResumeThread(th);
            let mut f = STACKFRAME64::default();
            let a = |v| ADDRESS64 { Offset: v, Segment: 0, Mode: AddrModeFlat };
            (f.AddrPC, f.AddrFrame, f.AddrStack) = (a(c.0.Rip), a(c.0.Rbp), a(c.0.Rsp));
            let mut pcs = vec![];
            // Ya suelto: si está parado de verdad, su pila no se mueve
            while ok && pcs.len() < 60 && StackWalk64(0x8664, me, th, &mut f, &mut c.0 as *mut _ as _, None, Some(tab), Some(base), None).as_bool() && f.AddrPC.Offset != 0 { pcs.push(f.AddrPC.Offset) }
            eprintln!("PARADA de {gone} ms");
            for p in pcs {
                let mut b = [0u64; 128];
                let s = b.as_mut_ptr() as *mut SYMBOL_INFOW;
                (*s).SizeOfStruct = size_of::<SYMBOL_INFOW>() as u32; (*s).MaxNameLen = 400;
                let mut d = 0u64;
                if SymFromAddrW(me, p, Some(&mut d), s).is_ok() {
                    let n = PCWSTR((*s).Name.as_ptr()).to_string().unwrap_or_default();
                    let mut l = IMAGEHLP_LINEW64 { SizeOfStruct: size_of::<IMAGEHLP_LINEW64>() as u32, ..Default::default() };
                    let mut k = 0u32;
                    let w = if SymGetLineFromAddrW64(me, p, &mut k, &mut l).is_ok() { format!("{}:{}", l.FileName.to_string().unwrap_or_default().rsplit('\\').next().unwrap_or(""), l.LineNumber) } else { String::new() };
                    eprintln!("   {n}  {w}");
                } else { eprintln!("   {p:x}") }
            }
        }
    });
}
