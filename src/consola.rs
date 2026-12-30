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
pub struct Pantalla { pub text: String, pub n: u64, pub gone: bool, pub grid: Rejilla }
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
                if let Ok(mut t) = to.lock() { t.text += &s; t.grid.feed(&s); t.n += 1; if t.text.len() > KEEP * 2 { let mut k = t.text.len() - KEEP; while !t.text.is_char_boundary(k) { k += 1 } t.text.drain(..k); } }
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

/// Lo que se ve en la consola ahora mismo, letra a letra.
pub struct Rejilla { v: Vec<Vec<char>>, x: usize, y: usize, /** Orden a medio llegar. */ esc: Option<String> }
const ANCHO: usize = 160;
const ALTO: usize = 40;
impl Default for Rejilla { fn default() -> Self { Rejilla { v: vec![vec![' '; ANCHO]; ALTO], x: 0, y: 0, esc: None } } }
impl Rejilla {
    fn down(&mut self) { if self.y + 1 < ALTO { self.y += 1 } else { self.v.remove(0); self.v.push(vec![' '; ANCHO]) } }
    pub fn feed(&mut self, s: &str) {
        for c in s.chars() {
            if let Some(mut e) = self.esc.take() {
                e.push(c);
                // «ESC [ números letra», «ESC ] texto BEL» y las demás, de una letra
                let end = match e.as_bytes()[0] { b'[' => e.len() > 1 && ('@'..='~').contains(&c), b']' | b'P' => c == '\x07' || c == '\\', b'(' | b')' => e.len() > 1, _ => true };
                if end { if e.starts_with('[') { self.order(&e[1..]) } } else { self.esc = Some(e) }
                continue
            }
            match c {
                '\x1b' => self.esc = Some(String::new()), '\r' => self.x = 0, '\n' => self.down(), '\x08' => self.x = self.x.saturating_sub(1),
                c if c.is_control() => {}
                c => { if self.x >= ANCHO { self.x = 0; self.down() } self.v[self.y][self.x] = c; self.x += 1 }
            }
        }
    }
    fn order(&mut self, e: &str) {
        let (a, k) = e.split_at(e.len() - 1);
        let n: Vec<usize> = a.split(';').map(|n| n.parse().unwrap_or(0)).collect();
        let one = n[0].max(1);
        let x = self.x.min(ANCHO - 1);
        match k {
            "H" | "f" => { self.y = one.min(ALTO) - 1; self.x = n.get(1).copied().unwrap_or(1).clamp(1, ANCHO) - 1 }
            "A" => self.y = self.y.saturating_sub(one), "B" => self.y = (self.y + one).min(ALTO - 1), "C" => self.x = (x + one).min(ANCHO - 1), "D" => self.x = x.saturating_sub(one),
            "E" => { self.x = 0; self.y = (self.y + one).min(ALTO - 1) } "F" => { self.x = 0; self.y = self.y.saturating_sub(one) } "G" => self.x = one.min(ANCHO) - 1, "d" => self.y = one.min(ALTO) - 1,
            "K" => { let r = match n[0] { 0 => x..ANCHO, 1 => 0..x + 1, _ => 0..ANCHO }; self.v[self.y][r].fill(' ') }
            "J" => { let r = match n[0] { 0 => { self.v[self.y][x..].fill(' '); self.y + 1..ALTO } 1 => { self.v[self.y][..=x].fill(' '); 0..self.y } _ => 0..ALTO }; for l in &mut self.v[r] { l.fill(' ') } }
            "X" => { let to = (x + one).min(ANCHO); self.v[self.y][x..to].fill(' ') }
            "P" => { let l = &mut self.v[self.y]; let m = one.min(ANCHO - x); l.drain(x..x + m); l.resize(ANCHO, ' ') }
            "@" => { let l = &mut self.v[self.y]; for _ in 0..one.min(ANCHO - x) { l.insert(x, ' ') } l.truncate(ANCHO) }
            "L" => for _ in 0..one.min(ALTO - self.y) { self.v.insert(self.y, vec![' '; ANCHO]); self.v.truncate(ALTO) },
            "M" => for _ in 0..one.min(ALTO - self.y) { self.v.remove(self.y); self.v.push(vec![' '; ANCHO]) },
            _ => {}
        }
    }
    /// Lo escrito en la casilla de Claude Code: va detrás del último «$» que empieza línea.
    pub fn prompt(&self) -> Option<String> {
        let k = self.v.iter().rposition(|l| l[0] == '$' && (l[1] == '\u{a0}' || l[1] == ' '))?;
        let t: String = self.v[k..].iter().map(|l| l.iter().collect::<String>() + " ").collect();
        Some(t[1..].split(|c: char| c.is_whitespace()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "))
    }
}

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
    #[test] fn casilla() {
        let mut g = Rejilla::default();
        // Tal como lo manda Claude Code, partido por cualquier sitio
        for s in ["\x1b[2J\x1b[m\x1b[H[Screen Reader]\r\n\x1b]0;C:\\x\x07effort: medium\r\n$", "\u{a0} abre", " spotify n", "\x08\x1b[", "K"] { g.feed(s) }
        assert_eq!(g.prompt().unwrap(), "abre spotify");
        g.feed("\r$\u{a0} abre Spotify y ponlo     \r\na la izquierda");
        assert_eq!(g.prompt().unwrap(), "abre Spotify y ponlo a la izquierda");
        g.feed("\x1b[?25l\x1b[2;1Haviso\x1b[K\r\n$\u{a0} hola\x1b[K\r\n\x1b[K\x1b[3;8H");
        assert_eq!(g.prompt().unwrap(), "hola");
        for _ in 0..60 { g.feed("\r\nx") }
        assert_eq!(g.prompt(), None)
    }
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
                Ok(ms) => { std::thread::sleep(std::time::Duration::from_millis(ms)); let s = c.out.lock().unwrap().text.clone(); if std::env::var("RUSTY_CRUDO").is_ok() { println!("── {} ms\n{:?}", t.elapsed().as_millis(), &s[at.min(s.len())..]); at = s.len(); continue } println!("── {} ms, pid {}, vivo {}\n{}", t.elapsed().as_millis(), c.pid(), c.alive(), bare(&s[at.min(s.len())..]).lines().map(|l| l.trim_end()).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")); at = s.len() }
                Err(_) => { c.key(&k.replace("\\r", "\r").replace("\\e", "\x1b").replace("\\s", " ")); }
            }
        }
    }
}
