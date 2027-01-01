//! Laya: un modelo pequeño que lee la frase en la gráfica, palabra a palabra, y dice en unas centésimas de qué va.
//! No escribe nada: solo elige entre unas pocas órdenes. Es opcional: sin su carpeta junto a los ajustes, la barra va igual que siempre.
//! Lo ejecuta el motor de Windows (Windows ML), en un proceso aparte que solo vive mientras se conversa.
use crate::llano::{Ven, TODA};
use crate::bus::{post, Msg};
use crate::ia::{Ev, Haz};
use crate::ordenes::Orden;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::fs::FileExt;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{Interface, HSTRING};
use windows::Win32::System::Threading::{GetCurrentProcess, SetPriorityClass, SetProcessWorkingSetSize, NORMAL_PRIORITY_CLASS};
use windows::AI::MachineLearning::*;

/// Lo que puede contestar, en el orden en que se le enseñó.
pub const CLASES: [&str; 20] = ["sube", "baja", "silencio", "pausa", "sigue", "siguiente", "anterior", "tempo", "abre", "cierra", "izquierda", "derecha", "otra", "maximiza", "modo", "canta", "web", "nota", "nada", "falta"];
/// Lo segura que tiene que estar para hacerlo a la primera.
pub const SEGURA: f32 = 0.97;
/// Lo que sigue cargada después de la última frase.
const QUEDA: u64 = 90;
/// Con una gráfica más lenta no se adelanta a nadie: mejor no usarla (ms).
const LENTA: u128 = 150;

pub enum Cmd {
    /// Empieza una conversación: que esté lista.
    Abre,
    /// Qué frase es, lo dicho sin adornos y lo que hay que leer.
    Lee(u32, String, String),
    Cierra,
}
/// Para el diagnóstico del dictado: lo último que ha entendido, sin lo dicho.
pub static NOTA: Mutex<String> = Mutex::new(String::new());
pub fn nota(t: String) { if let Ok(mut n) = NOTA.lock() { *n = t } }
/// Cómo le va en este PC. Lo cuenta su proceso al abrirse; hasta entonces no se sabe.
#[derive(Clone, PartialEq, Debug)]
pub enum Sabe { Nada, /** Lo que tarda en decidir, en ms. */ Bien(u32), Lenta(u32), Mal(String) }
static SABE: Mutex<Sabe> = Mutex::new(Sabe::Nada);
pub fn sabe() -> Sabe { SABE.lock().map_or(Sabe::Nada, |s| s.clone()) }
fn sabido(s: Sabe) { if let Ok(mut g) = SABE.lock() { *g = s } }
/// Lo que dice su proceso nada más abrirse, si es eso.
fn parte(l: &str) -> Option<Sabe> {
    let n = |t: &str| t.trim().parse().ok();
    if let Some(t) = l.strip_prefix("si: ") { return n(t).map(Sabe::Bien) }
    let t = l.strip_prefix("no: ")?;
    Some(t.strip_prefix("lenta ").and_then(n).map_or_else(|| Sabe::Mal(t.trim().into()), Sabe::Lenta))
}
/// Si no pudo, al rato se vuelve a intentar: quizá un juego tenía llena la gráfica. Si es que va lenta, no va a cambiar.
fn otra_vez(s: &Sabe, hace: Duration) -> bool { match s { Sabe::Bien(_) => true, Sabe::Lenta(_) => false, _ => hace.as_secs() >= 180 } }
static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
pub fn send(c: Cmd) {
    // Sin haberla usado no hay nada que cerrar
    if matches!(c, Cmd::Cierra) && TX.get().is_none() { return }
    let t = TX.get_or_init(|| { let (t, r) = channel(); let _ = std::thread::Builder::new().name("laya".into()).spawn(move || run(r)); Mutex::new(t) });
    if let Ok(t) = t.lock() { let _ = t.send(c); }
}
fn place() -> PathBuf { crate::state::dir().join("laya") }
/// Está en este PC.
pub fn here() -> bool {
    match HERE.load(Relaxed) { 0 => { let y = FILES.iter().all(|f| place().join(f.0).is_file()); HERE.store(1 + y as u8, Relaxed); y } k => k == 2 }
}
/// Si están los archivos: 0 aún no se ha mirado, 1 no, 2 sí.
static HERE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Lo que se descarga, con su tamaño y su suma. Si se vuelve a entrenar, cambia la etiqueta: las barras de antes siguen con los suyos.
const FILES: [(&str, u64, &str); 2] = [("laya.onnx", 250_310_980, "ab27317986d7efe8f36aaafca49910984f86427529a04166de37801525104f6c"), ("laya.bin", 160_820_464, "3e2702cc86f1981f630d79a1e93474b095cbd3933a402767979871dfae903fe2")];
pub const MEGAS: u64 = (FILES[0].1 + FILES[1].1) / 1_000_000;
fn site() -> String {
    #[cfg(debug_assertions)] if let Ok(u) = std::env::var("RUSTY_LAYA_URL") { return u }
    "https://github.com/n0c3Nz/Rustydows/releases/download/laya-1".into()
}
/// La descarga, si falta algo, y prueba si aquí funciona: el resultado queda en `sabe`.
pub fn baja(tell: &dyn Fn(f32), stop: &dyn Fn() -> bool) -> Result<(), String> {
    let d = place();
    std::fs::create_dir_all(&d).map_err(|e| format!("No se puede guardar: {e}"))?;
    let all: u64 = FILES.iter().map(|f| f.1).sum();
    let trae = || {
        let mut done = 0;
        for (n, size, sum) in FILES {
            // Si se cortó a medias, lo que ya estaba entero no se repite
            if std::fs::metadata(d.join(n)).map_or(0, |m| m.len()) != size { crate::actualiza::get_to(&format!("{}/{n}", site()), "GitHub", &d.join(n), sum, size, &|f| tell(((done as f32 + f * size as f32) / all as f32).min(0.999)), stop)? }
            done += size;
        }
        tell(1.0);
        Ok::<_, String>(())
    };
    trae()?;
    let _ = std::fs::write(d.join("LICENCIA.txt"), LICENCIA);
    HERE.store(2, Relaxed);
    let mut s = prueba().unwrap_or_else(Sabe::Mal);
    // Si no se abre, puede que los archivos se hayan estropeado: los que no estén bien se bajan otra vez
    if matches!(s, Sabe::Mal(_)) {
        let rotos: Vec<_> = FILES.iter().map(|f| (d.join(f.0), f.2)).filter(|(p, s)| !crate::actualiza::es(p, s)).collect();
        if !rotos.is_empty() { for (p, _) in &rotos { let _ = std::fs::remove_file(p); } HERE.store(1, Relaxed); trae()?; HERE.store(2, Relaxed); s = prueba().unwrap_or_else(Sabe::Mal) }
    }
    sabido(s);
    Ok(())
}
const LICENCIA: &str = "Laya es un modelo propio de Rustydows, ajustado a partir de uno publicado con licencia Apache 2.0.\r\nOrigen, cambios y licencia: https://github.com/n0c3Nz/Rustydows/tree/main/herramientas/laya\r\nhttps://www.apache.org/licenses/LICENSE-2.0\r\n";
/// La abre, como al hablar, y espera a que diga cómo le va.
fn prueba() -> Result<Sabe, String> {
    let e = |e: std::io::Error| e.to_string();
    let mut c = Command::new(std::env::current_exe().map_err(e)?).arg("--laya").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn().map_err(e)?;
    crate::ia::tie(&c);
    let o = c.stdout.take();
    let (tx, rx) = channel();
    std::thread::spawn(move || if let Some(s) = o.and_then(|o| BufReader::new(o).lines().map_while(Result::ok).find_map(|l| parte(&l))) { let _ = tx.send(s); });
    let r = rx.recv_timeout(Duration::from_secs(60)).map_err(|e| if e == RecvTimeoutError::Timeout { "no contesta" } else { "se ha cerrado sola" }.to_string());
    let _ = c.kill(); let _ = c.wait();
    r
}

/// El proceso donde vive. Aparte, porque el motor de Windows se queda con cientos de MB aunque se cierre el modelo: así, al acabar, no queda nada.
struct Casa { c: Child, w: ChildStdin, no: Arc<AtomicBool> }
impl Casa {
    /// Con algo de prioridad hasta que esté lista: arranca a la vez que los Claude, y llega tarde si compite con ellos.
    fn new() -> Option<Casa> {
        let mut c = Command::new(std::env::current_exe().ok()?).arg("--laya").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(if cfg!(debug_assertions) { Stdio::inherit() } else { Stdio::null() }).creation_flags(0x0800_0000 | 0x8000).spawn().ok()?;
        crate::ia::tie(&c);
        let (w, o) = (c.stdin.take()?, c.stdout.take()?);
        let no = Arc::new(AtomicBool::new(false));
        let n = no.clone();
        std::thread::spawn(move || for l in BufReader::new(o).lines().map_while(Result::ok) {
            let v: Vec<&str> = l.split('\t').collect();
            match v[..] {
                [f, now, k, p] => if let (Ok(f), Ok(k), Ok(p)) = (f.parse(), k.parse::<usize>(), p.parse()) { if k < CLASES.len() { post(Msg::Ia(Ev::Laya(f, now.into(), k, p))) } },
                _ => if let Some(s) = parte(&l) { n.store(!matches!(s, Sabe::Bien(_)), Relaxed); sabido(s) },
            }
        });
        Some(Casa { c, w, no })
    }
}
impl Drop for Casa { fn drop(&mut self) { let _ = self.c.kill(); let _ = self.c.wait(); } }

fn run(r: Receiver<Cmd>) {
    let mut m: Option<Casa> = None;
    let mut at = Instant::now();
    // Si no puede (sin memoria, gráfica lenta), desde cuándo: no se insiste en cada frase
    let mut off: Option<Instant> = None;
    let fuera = || { if matches!(sabe(), Sabe::Nada | Sabe::Bien(_)) { sabido(Sabe::Mal("se ha cerrado sola".into())) } Some(Instant::now()) };
    loop {
        let c = match r.recv_timeout(Duration::from_secs(if m.is_some() { 10 } else { 3600 })) {
            Ok(c) => c,
            Err(RecvTimeoutError::Timeout) => { if at.elapsed().as_secs() > QUEDA { m = None } continue }
            Err(_) => return,
        };
        if m.as_ref().is_some_and(|m| m.no.load(Relaxed)) { m = None; off = Some(Instant::now()) }
        if matches!(c, Cmd::Abre) && off.is_some_and(|t| otra_vez(&sabe(), t.elapsed())) { off = None }
        match c {
            Cmd::Cierra => m = None,
            _ if off.is_some() => {}
            Cmd::Abre => { nota("laya: abierta, sin leer nada".into()); at = Instant::now(); if m.is_none() { m = Casa::new(); if m.is_none() { off = fuera() } } }
            Cmd::Lee(f, now, t) => {
                at = Instant::now();
                let line = [now, t].map(|s| s.replace(['\t', '\n', '\r'], " ")).join("\t");
                if m.as_mut().is_some_and(|m| writeln!(m.w, "{f}\t{line}").is_err()) { m = None; off = fuera() }
            }
        }
    }
}
/// El otro lado: lee lo que se va diciendo y contesta. Se cierra solo si se cierra la barra.
pub fn casa() {
    let (tx, rx) = channel::<String>();
    std::thread::spawn(move || { for l in std::io::stdin().lines().map_while(Result::ok) { if tx.send(l).is_err() { break } } std::process::exit(0) });
    // En su propio hilo: el principal es de ventanas y el motor no quiere esperar ahí
    let _ = std::thread::spawn(move || if let Err(e) = lee(rx) { println!("no: {}", e.replace(['\t', '\n', '\r'], " ")) }).join();
}
/// Milisegundos desde que se creó este proceso.
#[cfg(debug_assertions)]
fn nacido() -> u64 {
    use windows::Win32::{Foundation::FILETIME, System::{SystemInformation::GetSystemTimeAsFileTime, Threading::GetProcessTimes}};
    let (mut a, mut b, mut c, mut d) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    unsafe { let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut c, &mut d); (n(GetSystemTimeAsFileTime()) - n(a)) / 10_000 }
}
fn lee(rx: Receiver<String>) -> Result<(), String> {
    #[cfg(debug_assertions)] let _t = Instant::now();
    #[cfg(debug_assertions)] eprintln!("laya: el proceso, {} ms", nacido());
    let m = Motor::new(&place())?;
    // Las primeras preparan la gráfica. Cuenta la mejor: a la vez están arrancando otras cosas
    let mut ms = u128::MAX;
    for t in ["hola", "pon la", "sube un poco"] { let a = Instant::now(); m.lee(t)?; ms = ms.min(a.elapsed().as_millis()) }
    #[cfg(debug_assertions)] eprintln!("laya lista en {} ms; tarda {ms} ms", _t.elapsed().as_millis());
    let tope = LENTA;
    #[cfg(debug_assertions)] let tope = std::env::var("RUSTY_LENTA").ok().and_then(|t| t.parse().ok()).unwrap_or(tope);
    if ms > tope { return Err(format!("lenta {ms}")) }
    println!("si: {}", ms.max(1));
    // Ya está todo en la gráfica: lo que se ha leído del disco no hace falta en memoria
    unsafe { let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); let _ = SetPriorityClass(GetCurrentProcess(), NORMAL_PRIORITY_CLASS); }
    while let Ok(mut l) = rx.recv() {
        // Solo importa lo último que se ha dicho
        while let Ok(n) = rx.try_recv() { l = n }
        let mut v = l.splitn(3, '\t');
        let (Some(f), Some(now), Some(t)) = (v.next(), v.next(), v.next()) else { continue };
        if let Some((k, p)) = m.lee(t)? { println!("{f}\t{now}\t{k}\t{p}") }
    }
    Ok(())
}

// ───────────── El modelo ─────────────
const D: usize = 768;
struct Motor { s: LearningModelSession, f: File, fila: u64, largo: usize, fijo: usize, letras: Vec<[u32; 2]>, une: Vec<[u32; 4]>, base: Vec<f32>, fin: Vec<f32> }
impl Drop for Motor { fn drop(&mut self) { let _ = self.s.Close(); } }
impl Motor {
    fn new(p: &std::path::Path) -> Result<Motor, String> {
        let e = |e: windows::core::Error| e.to_string();
        // Abrir la gráfica y leer el modelo son unas décimas cada uno: a la vez, para estar antes
        let red = HSTRING::from(p.join("laya.onnx").as_path());
        let red = std::thread::spawn(move || LearningModel::LoadFromFilePath(&red));
        let d = LearningModelDevice::Create(LearningModelDeviceKind::DirectXHighPerformance);
        let mut f = File::open(p.join("laya.bin")).map_err(|e| e.to_string())?;
        let mut h = [0u8; 32];
        f.read_exact(&mut h).map_err(|e| e.to_string())?;
        let n = |k: usize| u32::from_le_bytes([h[8 + k * 4], h[9 + k * 4], h[10 + k * 4], h[11 + k * 4]]) as usize;
        let (largo, fijo, clases, piezas, une, letras) = (n(0), n(1), n(2), n(3), n(4), n(5));
        let size = f.metadata().map_err(|e| e.to_string())?.len();
        let want = 32 + (letras * 8 + une * 16) as u64 + ((fijo + 1 + piezas) * D * 2) as u64;
        if &h[..8] != b"LAYA0001" || clases != CLASES.len() || largo > 1024 || fijo + 8 > largo || size != want { return Err("no es la Laya de esta barra".into()) }
        let mut b = vec![0u8; letras * 8 + une * 16 + (fijo + 1) * D * 2];
        f.read_exact(&mut b).map_err(|e| e.to_string())?;
        let w: Vec<u32> = b[..letras * 8 + une * 16].chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let base = half(&b[letras * 8 + une * 16..]);
        let (l, d) = (red.join().map_err(|_| "no se puede abrir")?.map_err(e)?, d.map_err(e)?);
        let s = LearningModelSession::CreateFromModelOnDevice(&l, &d).map_err(e)?;
        let _ = l.Close();
        Ok(Motor { s, f, fila: size - (piezas * D * 2) as u64, largo, fijo, letras: w[..letras * 2].chunks_exact(2).map(|c| [c[0], c[1]]).collect(), une: w[letras * 2..].chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect(), fin: base[fijo * D..].to_vec(), base: base[..fijo * D].to_vec() })
    }
    /// Parte el texto en las piezas con las que se le enseñó: junta letras según lo a menudo que van juntas.
    fn trocea(&self, t: &str) -> Vec<u32> {
        let id = |c: char| self.letras.binary_search_by_key(&(c as u32), |l| l[0]).ok().map(|k| self.letras[k][1]);
        let mut out = vec![];
        for w in t.split(' ').filter(|w| !w.is_empty()) {
            let mut v: Vec<u32> = std::iter::once('▁').chain(w.chars()).filter_map(id).collect();
            while let Some((k, m)) = v.windows(2).enumerate().filter_map(|(k, p)| self.une.binary_search_by_key(&[p[0], p[1]], |m| [m[0], m[1]]).ok().map(|m| (k, self.une[m]))).min_by_key(|(k, m)| (m[2], *k)) { v[k] = m[3]; v.remove(k + 1); }
            out.append(&mut v);
        }
        out
    }
    /// De qué va lo dicho y cómo de segura está. Nada si es más largo de lo que lee.
    fn lee(&self, t: &str) -> Result<Option<(usize, f32)>, String> {
        Ok(self.todas(t)?.and_then(|p| p.into_iter().enumerate().max_by(|a, b| a.1.total_cmp(&b.1))))
    }
    fn todas(&self, t: &str) -> Result<Option<Vec<f32>>, String> {
        let v = self.trocea(&limpio(t));
        let n = self.fijo + v.len() + 1;
        if v.is_empty() || n > self.largo { return Ok(None) }
        let mut x = Vec::with_capacity(self.largo * D);
        x.extend_from_slice(&self.base);
        let mut b = [0u8; D * 2];
        for i in v { self.f.seek_read(&mut b, self.fila + i as u64 * (D * 2) as u64).map_err(|e| e.to_string())?; x.append(&mut half(&b)) }
        x.extend_from_slice(&self.fin);
        x.resize(self.largo * D, 0.0);
        let tapa: Vec<f32> = (0..self.largo).map(|k| if k < n { 0.0 } else { -6e4 }).collect();
        self.pasa(&x, &tapa).map(Some).map_err(|e| e.to_string())
    }
    fn pasa(&self, x: &[f32], tapa: &[f32]) -> windows::core::Result<Vec<f32>> {
        let l = self.largo as i64;
        let b = LearningModelBinding::CreateFromSession(&self.s)?;
        b.Bind(&HSTRING::from("entra"), &TensorFloat::CreateFromShapeArrayAndDataArray(&[1, l, D as i64], x)?)?;
        b.Bind(&HSTRING::from("tapa"), &TensorFloat::CreateFromShapeArrayAndDataArray(&[1, 1, 1, l], tapa)?)?;
        let r = self.s.Evaluate(&b, &HSTRING::new())?;
        let v: Vec<f32> = r.Outputs()?.Lookup(&HSTRING::from("sale"))?.cast::<TensorFloat>()?.GetAsVectorView()?.into_iter().collect();
        let top = v.iter().copied().fold(f32::MIN, f32::max);
        let e: Vec<f32> = v.iter().map(|x| (x - top).exp()).collect();
        let sum: f32 = e.iter().sum();
        Ok(e.into_iter().map(|x| x / sum).collect())
    }
}
/// De 16 a 32 bits.
fn half(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(2).map(|c| {
        let h = u16::from_le_bytes([c[0], c[1]]) as u32;
        let (s, e, m) = ((h & 0x8000) << 16, (h >> 10) & 31, h & 0x3ff);
        match e { 0 => { let v = m as f32 / 16_777_216.0; if s != 0 { -v } else { v } } 31 => f32::from_bits(s | 0x7f80_0000 | m << 13), _ => f32::from_bits(s | (e + 112) << 23 | m << 13) }
    }).collect()
}
/// Como se le enseñó a leer: minúsculas, sin acentos ni comas, y la eñe se queda.
fn limpio(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for c in t.to_lowercase().chars() { match c { 'ñ' => o.push('ñ'), 'á' | 'à' => o.push('a'), 'é' | 'è' => o.push('e'), 'í' | 'ï' => o.push('i'), 'ó' | 'ò' => o.push('o'), 'ú' | 'ü' => o.push('u'), 'ç' => o.push('c'), 'a'..='z' | '0'..='9' => o.push(c), _ => o.push(' ') } }
    o.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

// ───────────── Lo que se hace con ello ─────────────
/// Lo que haría la barra con lo que ha entendido. Los nombres y las cantidades los pone la barra: Laya no los sabe.
/// `abierta` dice si esa app tiene alguna ventana.
pub fn haz(k: usize, dicho: &str, voc: &crate::habla::Voc, abierta: impl Fn(&crate::habla::Quien) -> bool) -> Option<Haz> {
    let t = queja(&crate::directo::flat(dicho));
    let w: Vec<&str> = t.split(' ').collect();
    // Con un «no» o un «mejor» por medio, que lo lea entero alguien que sepa
    if w.iter().any(|w| crate::carril::vuelta(w)) { return None }
    let apps = voc.nombradas(dicho);
    // Sin nombrar ninguna app, solo si ha dicho «esto» o «lo»: es la de delante
    let esto = w.iter().any(|w| matches!(*w, "esto" | "esta" | "este" | "lo") || w.len() > 4 && (w.ends_with("lo") || w.ends_with("mela")));
    let pon = |c: crate::habla::Como| match &apps[..] { [q] if abierta(q) => Some(Orden::Abrir(vec![q.clone()], c)), [] if esto => Some(Orden::Ven(None, Ven::Pon(c.zone.unwrap_or(TODA), c.at))), _ => None };
    let has = |v: &[&str]| w.iter().any(|w| v.contains(w));
    let zona = |z: [f32; 4]| crate::habla::Como { zone: Some(z), ..Default::default() };
    let o = match CLASES[k] {
        c @ ("sube" | "baja") => {
            // Lo que no es de este PC, o es el micro
            if has(&["tele", "television", "movil", "telefono", "radio", "alarma", "timbre", "micro", "microfono", "brillo", "limite"]) { return None }
            // Ha dicho a cuánto: eso lo cuenta la barra o Claude
            if !crate::carril::vago(&t) { return None }
            let by = if w.iter().any(|w| matches!(*w, "mucho" | "bastante" | "muchisimo")) { 25 } else { 10 } * if c == "sube" { 1 } else { -1 };
            match &apps[..] { [] => Orden::Sube(by), [q] => Orden::VolApp(q.clone(), Some(by), 0), _ => return None }
        }
        "silencio" if apps.is_empty() => Orden::Silencio(true),
        // «Corta el Discord» no va de música
        "pausa" | "sigue" | "siguiente" | "anterior" if apps.iter().any(|q| !q.name.to_lowercase().contains("spotify")) => return None,
        "pausa" => Orden::Suena(0), "sigue" => Orden::Suena(1), "siguiente" => Orden::Suena(2), "anterior" => Orden::Suena(3),
        // Tiene que haberlo dicho: a media frase, «quita Discord de pantalla…» se le parece
        "izquierda" | "derecha" | "otra" if has(&["quita", "quitame", "sal", "salte"]) => return None,
        "izquierda" if !has(&["izquierda", "izquierdo"]) => return None,
        "derecha" if !has(&["derecha", "derecho"]) => return None,
        "otra" if !has(&["otra", "otro", "segunda", "segundo", "monitor"]) => return None,
        "izquierda" => pon(zona([0.0, 0.0, 0.5, 1.0]))?,
        "derecha" => pon(zona([0.5, 0.0, 0.5, 1.0]))?,
        "maximiza" if has(&["quita", "quitame", "sal", "salte", "mas", "letra", "zoom", "micro", "microfono", "volumen", "sonido", "audio"]) => return None,
        "maximiza" => { let v = if has(&["completa", "entera"]) { Ven::Completa(true) } else { Ven::Grande }; match &apps[..] { [q] => Orden::Ven(Some(q.clone()), v), [] if esto => Orden::Ven(None, v), _ => return None } }
        // Con algo más dentro («y», un sitio, otra cosa que hacer) no es solo abrirla
        "abre" if has(&["y", "pantalla", "completa", "monitor", "otra", "otro", "izquierda", "derecha", "izquierdo", "derecho", "arriba", "abajo", "lado", "mitad", "centro", "quita", "quitame", "grande", "modo", "ajustes", "configuracion", "volumen"]) => return None,
        "abre" => match &apps[..] { [q] => Orden::Abrir(vec![q.clone()], Default::default()), _ => return None },
        // «Quita Spotify» puede ser solo de en medio
        "cierra" if !w.iter().any(|w| w.starts_with("cierr") || w.starts_with("cerr")) => return None,
        "cierra" if has(&["y", "pestana", "ventana", "de", "sesion"]) => return None,
        "cierra" => match &apps[..] { [q] if abierta(q) => Orden::Cerrar(vec![q.clone()]), _ => return None },
        "tempo" => Orden::Tempo(crate::llano::rato(dicho, voc)?),
        "otra" => pon(crate::habla::Como { at: Some(voc.donde("la otra pantalla")?), ..Default::default() })?,
        _ => return None,
    };
    Some(Haz::Orden(o))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn lee_como_se_le_enseno() {
        assert_eq!(limpio("¡Súbele, ÑOÑO! 20 %"), "subele ñoño 20");
        assert_eq!(half(&[0, 0x3c, 0, 0xc0, 0, 0, 1, 0]), [1.0, -2.0, 0.0, 1.0 / 16_777_216.0]);
    }
    #[test] fn lo_que_hace() {
        let v = crate::habla::sample();
        let h = |c: &str, t: &str| match haz(CLASES.iter().position(|x| *x == c).unwrap(), t, &v, |q| q.name != "Steam") { Some(Haz::Orden(o)) => Some(o), None => None, _ => panic!() };
        assert_eq!(h("baja", "ponlo más flojito"), Some(Orden::Sube(-10)));
        assert_eq!(h("sube", "dale bastante más caña"), Some(Orden::Sube(25)));
        // Con una cantidad, un «no» o algo que no sabe hacer, se queda quieta
        for (c, t) in [("baja", "ponlo a veinte"), ("baja", "ponlo flojito no espera"), ("tempo", "avísame en un rato"), ("cierra", "quita Spotify de ahí"), ("nada", "ayer estuve"), ("nota", "colócamelo al lado izquierdo"), ("otra", "quita Discord de pantalla"), ("maximiza", "hazlo más grande")] { assert_eq!(h(c, t), None, "{t}") }
        assert!(matches!(h("izquierda", "colócame el Spotify al lado izquierdo"), Some(Orden::Abrir(q, c)) if q.len() == 1 && q[0].name == "Spotify" && c.zone == Some([0.0, 0.0, 0.5, 1.0])));
        // Sin ventana que mover, o con dos nombres, no se la juega
        assert_eq!(h("izquierda", "colócame el Steam al lado izquierdo"), None);
        assert_eq!(h("izquierda", "colócame el Spotify y el Discord al lado izquierdo"), None);
        assert!(matches!(h("baja", "ponme el Spotify más flojito"), Some(Orden::VolApp(q, Some(-10), 0)) if q.name == "Spotify"));
        assert_eq!(h("izquierda", "colócamelo al lado izquierdo"), Some(Orden::Ven(None, Ven::Pon([0.0, 0.0, 0.5, 1.0], None))));
        assert_eq!(h("sube", "no se oye nada, súbelo"), Some(Orden::Sube(10)));
        assert_eq!(h("tempo", "ponme diez minutos para la pasta"), Some(Orden::Tempo(600)));
        assert!(matches!(h("cierra", "ciérrame ya el Spotify ese"), Some(Orden::Cerrar(_))) && matches!(h("abre", "ábreme el Spotify que lo necesito"), Some(Orden::Abrir(..))) && h("abre", "abre el Spotify y busca algo").is_none());
        assert_eq!(h("pausa", "deja de sonar"), Some(Orden::Suena(0)));
        assert_eq!(h("pausa", "corta el Discord ya"), None);
        assert_eq!(h("pausa", "corta el Spotify"), Some(Orden::Suena(0)));
    }
    /// En qué se va el arranque: RUSTY_LAYA=<carpeta>
    #[test] #[ignore] fn arranque() {
        let Some(p) = std::env::var_os("RUSTY_LAYA").map(PathBuf::from) else { return };
        for _ in 0..3 {
            let mut t = Instant::now();
            let mut paso = |s: &str| { print!("{s} {} · ", t.elapsed().as_millis()); t = Instant::now(); };
            let m = LearningModel::LoadFromFilePath(&HSTRING::from(p.join("laya.onnx").as_path())).unwrap(); paso("modelo");
            let d = LearningModelDevice::Create(LearningModelDeviceKind::DirectXHighPerformance).unwrap(); paso("grafica");
            let s = LearningModelSession::CreateFromModelOnDevice(&m, &d).unwrap(); paso("sesion");
            drop((m, d, s)); paso("cerrar");
            let m = Motor::new(&p).unwrap(); paso("| motor entero");
            for w in ["hola", "pon la", "sube un poco"] { m.lee(w).unwrap(); paso("lee") }
            println!();
        }
    }
    /// La descarga de verdad, de la release (411 MB). Con USERPROFILE en una carpeta vacía: `cargo test laya_publicada -- --ignored --nocapture`
    #[test] #[ignore] fn laya_publicada() {
        assert!(!here(), "cambia USERPROFILE a una carpeta vacía");
        baja(&|_| {}, &|| false).unwrap();
        assert!(here() && FILES.iter().all(|f| place().join(f.0).metadata().unwrap().len() == f.1));
    }
    #[test] fn como_le_va() {
        assert_eq!(parte("si: 6"), Some(Sabe::Bien(6)));
        assert_eq!(parte("no: lenta 212"), Some(Sabe::Lenta(212)));
        assert_eq!(parte("no: sin memoria"), Some(Sabe::Mal("sin memoria".into())));
        assert_eq!(parte("3\tsube\t0\t0.99"), None);
        // Un tropiezo se vuelve a intentar al rato; una gráfica lenta, no, salvo que al probarla haya ido bien
        let (ya, luego) = (Duration::from_secs(5), Duration::from_secs(600));
        assert!(!otra_vez(&Sabe::Mal("x".into()), ya) && otra_vez(&Sabe::Mal("x".into()), luego));
        assert!(!otra_vez(&Sabe::Lenta(212), luego) && otra_vez(&Sabe::Bien(6), ya));
    }
    /// Lo que ocupa en cada fase, para mirarlo desde fuera: espera entre una y otra.
    #[test] #[ignore] fn lo_que_ocupa() {
        let Some(p) = std::env::var_os("RUSTY_LAYA").map(PathBuf::from) else { return };
        let show = |s: &str| {
            std::thread::sleep(Duration::from_millis(1500));
            let c = format!("$p=Get-Process -Id {0};$g=((Get-Counter '\\GPU Process Memory(pid_{0}_*)\\Dedicated Usage' -EA 0).CounterSamples|Measure-Object CookedValue -Sum).Sum;'{{0:N0}} MB RAM, {{1:N0}} propios, {{2:N0}} grafica' -f ($p.WorkingSet64/1MB),($p.PrivateMemorySize64/1MB),($g/1MB)", std::process::id());
            println!("{s}: {}", String::from_utf8_lossy(&std::process::Command::new("powershell").args(["-NoProfile", "-Command", &c]).output().unwrap().stdout).trim());
        };
        show("antes");
        let m = Motor::new(&p).unwrap();
        show("cargada");
        for _ in 0..50 { m.lee("ponme esto un poco más flojito").unwrap(); }
        show("usada");
        drop(m);
        show("quitada");
        let m = Motor::new(&p).unwrap(); m.lee("hola").unwrap(); drop(m);
        show("quitada otra vez");
    }
    /// Contra el modelo de verdad, si está: que conteste lo mismo que donde se le enseñó. RUSTY_LAYA es su carpeta.
    #[test] #[ignore] fn de_verdad() {
        let Some(p) = std::env::var_os("RUSTY_LAYA").map(PathBuf::from) else { return };
        let j: serde_json::Value = serde_json::from_slice(&std::fs::read(p.join("prueba.json")).unwrap()).unwrap();
        let t = Instant::now();
        let m = Motor::new(&p).unwrap();
        m.lee("hola").unwrap();
        println!("lista en {} ms", t.elapsed().as_millis());
        for (f, i) in j["frases"].as_array().unwrap().iter().zip(j["ids"].as_array().unwrap()) { assert_eq!(m.trocea(f.as_str().unwrap()), i.as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u32).collect::<Vec<_>>(), "{f}") }
        let (mut same, mut far, mut ms, mut acts) = (0, 0f32, vec![], 0);
        let r = j["r"].as_array().unwrap();
        for x in r {
            let t = Instant::now();
            let q = m.todas(x["t"].as_str().unwrap()).unwrap().unwrap();
            ms.push(t.elapsed().as_secs_f32() * 1000.0);
            let p: Vec<f32> = x["p"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
            let top = |v: &[f32]| (0..v.len()).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap();
            same += (top(&p) == top(&q)) as usize;
            acts += (top(&p) == top(&q) && (p[top(&p)] >= SEGURA) == (q[top(&q)] >= SEGURA)) as usize;
            far = p.iter().zip(&q).map(|(a, b)| (a - b).abs()).fold(far, f32::max);
        }
        ms.sort_by(f32::total_cmp);
        println!("iguales {same}/{}, misma decisión {acts}, la que más se aparta {far:.3}; ms mediana {:.1}, p90 {:.1}, peor {:.1}", r.len(), ms[ms.len() / 2], ms[ms.len() * 9 / 10], ms[ms.len() - 1]);
        assert!(same * 100 >= r.len() * 99);
    }
}
/// «No se oye» o «no me gusta» no es arrepentirse, y «para la pasta» no es parar.
pub fn queja(t: &str) -> String {
    let mut t = format!("{t} ");
    for x in ["se oye", "se escucha", "oigo", "escucho", "me gusta", "me entero", "me mola"] { t = t.replace(&format!("no {x} "), &format!("{x} ")) }
    for x in ["la", "el", "los", "las", "mi", "que", "un", "una"] { t = t.replace(&format!("para {x} "), &format!("pa {x} ")) }
    t.trim().into()
}
/// Lo que puede seguir con algo que lo cambie, o no tiene vuelta atrás: se espera a que se calle.
pub fn espera(h: &Haz) -> bool { matches!(h, Haz::Orden(Orden::Cerrar(_) | Orden::Tempo(_))) }
/// Suena a algo de la página de delante, pero no va de ella: nombra una app, o es del sonido.
pub fn ajena(k: usize, dicho: &str, voc: &crate::habla::Voc) -> bool {
    let t = crate::directo::flat(dicho);
    let page = t.split(' ').any(|w| matches!(w, "pagina" | "web" | "pestana" | "lista" | "scroll" | "chat" | "texto" | "enlace" | "boton" | "comentarios" | "abajo" | "arriba" | "pulsa" | "clic" | "click" | "primero" | "segundo" | "ultimo" | "mensaje" | "correo"));
    !page && match CLASES[k] { "sube" | "baja" | "pausa" | "tempo" => true, "izquierda" | "derecha" | "otra" | "maximiza" => true, "abre" | "cierra" => voc.nombradas(dicho).len() == 1, _ => false }
}
/// Quién contesta a cada frase de `pruebas/frases.txt`: la barra, Laya o ninguno de los dos. RUSTY_LAYA es la carpeta del modelo; sin ella, solo la barra.
#[cfg(test)]
mod cobertura {
    use super::*;
    use crate::directo::{show, Toca, Vivo};
    #[test] #[ignore] fn cobertura() {
        let m = std::env::var_os("RUSTY_LAYA").map(|p| Motor::new(&PathBuf::from(p)).unwrap());
        let (mut n, mut quien) = (0, [0; 3]);
        for l in std::fs::read_to_string(std::env::var("RUSTY_FRASES").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/pruebas/frases.txt").into())).unwrap().lines() {
            if l.starts_with('#') { println!("{l}"); continue }
            let Some((t, want)) = l.split_once(" | ") else { continue };
            let mut voc = crate::habla::sample(); voc.manos = true; voc.charla = true;
            let (mut v, mut out, mut done) = (Vivo::default(), vec![], false);
            let w: Vec<&str> = t.split(' ').collect();
            let mut k = 1;
            for q in w.iter().map(|_| 60).chain([210, 310, 640, 1300]) {
                v.hear(&w[..k.min(w.len())].join(" ")); k += 1;
                while let Some(t) = v.next(&voc, q, false) { out.push(if matches!(t, Toca::Claude(_)) { "C".into() } else { format!("B {}", show(&t)) }) }
                let mio = v.suyo().join(" ");
                if let Some(m) = m.as_ref().filter(|_| !done && crate::carril::merece(v.toks()) && !crate::directo::corrige(v.toks()) && crate::directo::flat(&mio).split(' ').count() > 1) {
                    if voc.parse(&mio).is_some_and(|v| crate::directo::sola(&v)) { continue }
                    if let Some((c, p)) = m.lee(&mio).unwrap() { if p >= SEGURA { if let Some(h) = haz(c, &mio, &voc, |_| true).filter(|h| (!crate::manos::about_here(&v.said()) || ajena(c, &mio, &voc)) && (!espera(h) || q >= 640)) { done = true; out.push(format!("L {}", crate::laya::breve(&h))); if let Haz::Orden(o) = h { v.hecha(vec![o]) } } } }
                }
            }
            let who = if out.iter().any(|o| o.starts_with('L')) { 1 } else if out.iter().any(|o| o.starts_with('B')) { 0 } else { 2 };
            quien[who] += 1; n += 1;
            println!("{} {t}  →  {}   [{want}]", ["barra ", "laya  ", "CLAUDE"][who], out.join(" · "));
        }
        println!("de {n}: barra {}, Laya {}, Claude {}", quien[0], quien[1], quien[2]);
    }
}
#[cfg(test)]
pub fn breve(h: &Haz) -> String { match h { Haz::Orden(o) => show_orden(o), h => format!("{h:?}") } }
#[cfg(test)]
fn show_orden(o: &Orden) -> String { crate::directo::show(&crate::directo::Toca::Haz(vec![o.clone()], false)) }
