//! Una consola de Windows sin ventana (ConPTY): deja usar Claude Code tal cual, como si alguien tecleara, para aprovechar su dictado.
use std::io::{Read, Write};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Console::*;
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::*;

/// Lo último que ha escrito el programa. `n` cuenta los cambios.
#[derive(Default)]
pub struct Pantalla { pub text: String, pub n: u64, pub gone: bool }
pub struct Consola { pc: HPCON, proc: HANDLE, input: std::fs::File, pub out: Arc<Mutex<Pantalla>> }
unsafe impl Send for Consola {}
const KEEP: usize = 24_000;

/// Un argumento, con las comillas que entiende Windows.
fn quote(a: &str) -> String {
    if !a.is_empty() && !a.contains([' ', '\t', '"']) { return a.into() }
    let (mut o, mut b) = (String::from("\""), 0);
    for c in a.chars() {
        match c { '\\' => b += 1, '"' => { o.extend(std::iter::repeat_n('\\', b + 1)); b = 0 } _ => b = 0 }
        o.push(c);
    }
    o.extend(std::iter::repeat_n('\\', b));
    o.push('"');
    o
}
impl Consola {
    pub fn new(exe: &Path, args: &[&str], cwd: &Path, env: &[(String, String)]) -> Result<Consola> { unsafe {
        let (mut ir, mut iw, mut or, mut ow) = (HANDLE::default(), HANDLE::default(), HANDLE::default(), HANDLE::default());
        CreatePipe(&mut ir, &mut iw, None, 0)?;
        let (ir, iw) = (own(ir), own(iw));
        CreatePipe(&mut or, &mut ow, None, 0)?;
        let (or, ow) = (own(or), own(ow));
        let pc = CreatePseudoConsole(COORD { X: 160, Y: 40 }, raw(&ir), raw(&ow), 0)?;
        drop((ir, ow));
        let mut size = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
        let mut mem = vec![0u64; size.div_ceil(8)];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(mem.as_mut_ptr() as _);
        let started = (|| {
            InitializeProcThreadAttributeList(Some(list), 1, None, &mut size)?;
            UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize, Some(pc.0 as *const _), size_of::<HPCON>(), None, None)?;
            let mut si = STARTUPINFOEXW { lpAttributeList: list, ..Default::default() };
            si.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
            // Que no herede la salida de quien lo arranca
            si.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
            let mut line: Vec<u16> = std::iter::once(exe.to_string_lossy().as_ref()).chain(args.iter().copied()).map(quote).collect::<Vec<_>>().join(" ").encode_utf16().chain([0]).collect();
            let block: Vec<u16> = env.iter().flat_map(|(k, v)| format!("{k}={v}\0").encode_utf16().collect::<Vec<_>>()).chain([0]).collect();
            let mut pi = PROCESS_INFORMATION::default();
            CreateProcessW(&HSTRING::from(exe.as_os_str()), Some(PWSTR(line.as_mut_ptr())), None, None, false, EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT, Some(block.as_ptr() as _), &HSTRING::from(cwd.as_os_str()), &si.StartupInfo, &mut pi)?;
            let _ = CloseHandle(pi.hThread);
            Ok(pi.hProcess)
        })();
        DeleteProcThreadAttributeList(list);
        let proc = match started { Ok(p) => p, Err(e) => { ClosePseudoConsole(pc); return Err(e) } };
        let out = Arc::new(Mutex::new(Pantalla::default()));
        let (to, mut from) = (out.clone(), std::fs::File::from(or));
        let _ = std::thread::Builder::new().name("consola".into()).spawn(move || {
            let mut b = [0u8; 8192];
            let mut left = vec![];
            while let Ok(n) = from.read(&mut b) {
                if n == 0 { break }
                left.extend_from_slice(&b[..n]);
                let ok = std::str::from_utf8(&left).map_or_else(|e| if e.error_len().is_some() { left.len() } else { e.valid_up_to() }, |s| s.len());
                let s: String = String::from_utf8_lossy(&left[..ok]).into();
                left.drain(..ok);
                if let Ok(mut t) = to.lock() { t.text += &s; t.n += 1; if t.text.len() > KEEP * 2 { let mut k = t.text.len() - KEEP; while !t.text.is_char_boundary(k) { k += 1 } t.text.drain(..k); } }
            }
            if let Ok(mut t) = to.lock() { t.gone = true }
        });
        Ok(Consola { pc, proc, input: std::fs::File::from(iw), out })
    } }
    pub fn key(&mut self, s: &str) -> bool { self.input.write_all(s.as_bytes()).and_then(|_| self.input.flush()).is_ok() }
    pub fn alive(&self) -> bool { unsafe { WaitForSingleObject(self.proc, 0) == WAIT_TIMEOUT } }
    pub fn pid(&self) -> u32 { unsafe { GetProcessId(self.proc) } }
}
impl Drop for Consola { fn drop(&mut self) { unsafe {
    let _ = TerminateProcess(self.proc, 0);
    let _ = WaitForSingleObject(self.proc, 2000);
    let _ = CloseHandle(self.proc);
    ClosePseudoConsole(self.pc);
} } }
unsafe fn own(h: HANDLE) -> OwnedHandle { unsafe { OwnedHandle::from_raw_handle(h.0) } }
fn raw(h: &OwnedHandle) -> HANDLE { use std::os::windows::io::AsRawHandle; HANDLE(h.as_raw_handle()) }

/// Quita colores y movimientos del cursor.
pub fn bare(s: &str) -> String {
    let (mut o, mut c) = (String::new(), s.chars().peekable());
    while let Some(x) = c.next() {
        match x {
            '\x1b' => match c.next() {
                Some('[') => { let mut n = String::new(); while let Some(y) = c.next() { if ('@'..='~').contains(&y) { match y { 'C' => o.push(' '), 'H' | 'f' | 'B' | 'E' | 'd' => o.push('\n'), _ => {} } break } n.push(y) } }
                Some(']') => while let Some(y) = c.next() { if y == '\x07' { break } if y == '\x1b' { c.next(); break } },
                _ => {}
            },
            '\r' => {} x => o.push(x),
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn comillas() { assert_eq!([quote("a"), quote("a b"), quote(r#"a"b"#), quote(r"c:\x y\")], ["a", "\"a b\"", "\"a\\\"b\"", "\"c:\\x y\\\\\""].map(String::from)) }
    #[test] fn sin_colores() { assert_eq!(bare("\x1b[31mho\x1b[0mla\x1b[1Cmundo\x1b]0;x\x07!"), "hola mundo!") }
    /// Explorar Claude Code a mano: `RUSTY_TECLAS="3000|/config\r|2000"`. Cada número espera y enseña lo nuevo.
    #[test] #[ignore] fn explora() {
        let v = |k: &str| std::env::var(k).unwrap_or_default();
        let args = v("RUSTY_ARGS"); let args: Vec<&str> = args.split('|').filter(|s| !s.is_empty()).collect();
        let env: Vec<(String, String)> = std::env::vars().filter(|(k, _)| !k.to_uppercase().starts_with("CLAUDE") && !k.starts_with('=')).chain([("CLAUDE_CODE_SKIP_PROMPT_HISTORY".into(), "1".into()), ("DISABLE_AUTOUPDATER".into(), "1".into()), ("CLAUDE_CODE_DISABLE_TERMINAL_TITLE".into(), "1".into())]).collect();
        let t = std::time::Instant::now();
        let mut c = Consola::new(&crate::ia::find().unwrap(), &args, Path::new(&v("RUSTY_DIR")), &env).unwrap();
        let mut at = 0;
        for k in v("RUSTY_TECLAS").split('|') {
            match k.parse::<u64>() {
                Ok(ms) => { std::thread::sleep(std::time::Duration::from_millis(ms)); let s = c.out.lock().unwrap().text.clone(); println!("── {} ms, pid {}, vivo {}\n{}", t.elapsed().as_millis(), c.pid(), c.alive(), bare(&s[at.min(s.len())..]).lines().map(|l| l.trim_end()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")); at = s.len() }
                Err(_) => { c.key(&k.replace("\\r", "\r").replace("\\e", "\x1b").replace("\\s", " ")); }
            }
        }
    }
}
