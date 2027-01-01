//! Hablarle a la barra: el reconocedor de voz de Windows, sin internet, con una gramática hecha de lo que se le puede pedir.
//! El micrófono solo se abre mientras se mantiene Win + J (o tras un toque, hasta que entiende algo).
use crate::bus::{post, Msg};
use crate::state::dir;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::Speech::*;
use windows::Win32::System::Com::*;

/// Escuchar: la gramática de las órdenes y, si luego puede entenderlo Claude, la de hablar libre.
pub enum Cmd { Go(String, Option<String>), End, Stop,
    /// Solo escuchar (y enseñar el volumen): entiende otro. Si no puede, `Again` lo intenta aquí con lo mismo que se ha oído.
    /// Con `true` es una conversación: no se acaba por callarse un momento.
    Solo(String, Option<String>, bool), Again, /** Cerrar el micro ya, sin mirar lo que haya. */ Fuera }
#[derive(Clone, Debug, PartialEq)]
pub enum Ev { Level(f32), Heard(String), Done(String, f32), Nothing, Fail(String), /** Se ha callado a propósito. */ Off, /** Ha terminado de hablar. */ Quiet,
    /// No es ninguna orden: lo que parece que ha dicho (una o dos versiones) y lo más parecido a una orden, con su seguridad.
    Libre(Vec<String>, String, f32) }
/// Lo que se ve en la isla mientras se habla.
#[derive(Clone, Debug)]
pub struct Voz { pub text: String, /** Lo oído hasta ahora, palabra a palabra. */ pub words: Vec<crate::vida::Palabra>, /** Lo fuerte que suena, de 0 a 1. */ pub lvl: f32, /** Ya se ha dejado de hablar. */ pub quiet: bool, /** Hasta cuándo se espera a que Claude pueda oír; el micro aún no está abierto. */ pub espera: Option<Instant>, pub end: Option<(bool, Instant)>, /** Cuándo ha empezado lo que se ve. */ pub since: Instant, pub free: bool }
impl Default for Voz { fn default() -> Self { Voz { text: String::new(), words: vec![], lvl: 0.0, quiet: false, espera: None, end: None, since: Instant::now(), free: false } } }
/// Por debajo de esto no se hace caso; para lo que abre, cierra, cuelga o apaga, hay que oírlo más claro.
pub const SURE: f32 = 0.42;
pub const SURER: f32 = 0.57;

/// Cuánto lleva callada la persona (ms) y cuánto ha hablado desde que el dictado escribió algo.
pub static CALLADO: AtomicU32 = AtomicU32::new(0);
pub static HABLADO: AtomicU32 = AtomicU32::new(0);

static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
pub fn send(c: Cmd) {
    let t = TX.get_or_init(|| { let (t, r) = channel(); crate::bus::com_thread("voz", false, move || run(r)); Mutex::new(t) });
    if let Ok(t) = t.lock() { let _ = t.send(c); }
}

const FLAGS: u64 = 1 << 30 | 1 << 33;

// ───────────── El oído ─────────────
/// Lo que entra por el micrófono, desde que se pulsa la tecla: el reconocedor lo va leyendo cuando está listo y no se pierde el principio.
#[derive(Default)]
struct Buf { q: Vec<u8>, pos: usize, over: bool, end: Option<Instant>, cut: bool, level: f32, top: f32, loud: f32, gain: f32, bad: Option<Error>, name: String, /** Silenciado en Windows. */ shut: bool }
impl Buf { fn who(&self) -> &str { self.name.split(" (").next().filter(|n| !n.is_empty()).unwrap_or("tu micrófono") } }
#[derive(Default)]
struct Oido { b: Mutex<Buf>, c: Condvar, v: Mutex<Voces>, /** Lo fuerte que suenan los altavoces, tramo a tramo. */ alt: Mutex<VecDeque<(Instant, f32)>> }
const RATE: u32 = 16000;
/// Por debajo de `MUTE` no llega nada (micro cerrado); por debajo de `LOW` llega, pero demasiado bajo para fiarse.
const MUTE: f32 = 0.0004;
const LOW: f32 = 0.008;
/// Otro toque antes de esto es «déjalo»; después, «ya está».
const TARDE: u128 = 900;
/// Distingue una voz de un ruido, venga alta o bajita. Una voz se repite entre 80 y 400 veces por segundo; un teclado, un ventilador o un golpe, no.
/// Va en tramos de 25 ms y guarda los últimos ocho segundos: si había voz y lo fuerte que sonaba. Nada de lo dicho.
#[derive(Default)]
pub struct Voces { raw: Vec<f32>, hp: (f32, f32), avg: VecDeque<f32>, last: VecDeque<f32>, hist: VecDeque<(bool, f32, Option<Instant>)>, /** Tramos con voz, los que van y cuál fue el último con voz. */ spoke: u32, n: u32, at: u32 }
const TRAMO: usize = RATE as usize / 40;
impl Voces {
    fn push(&mut self, v: &[i16], now: Option<Instant>) {
        for x in v {
            let x = *x as f32 / 32768.0;
            // Sin el zumbido de abajo ni el soplido de arriba: lo que queda es donde está el tono de la voz
            self.hp.1 = x - self.hp.0 + 0.96 * self.hp.1; self.hp.0 = x;
            if self.avg.len() == 8 { self.avg.pop_front(); }
            self.avg.push_back(self.hp.1);
            self.raw.push(self.avg.iter().sum::<f32>() / 8.0);
            if self.raw.len() == TRAMO * 8 / 5 { self.step(now); self.raw.drain(..TRAMO); }
        }
    }
    fn step(&mut self, now: Option<Instant>) {
        let w = &self.raw;
        let e = (w.iter().map(|x| x * x).sum::<f32>() / w.len() as f32).sqrt();
        if self.last.len() == 80 { self.last.pop_front(); }
        self.last.push_back(e.max(1e-5));
        let floor = self.last.iter().copied().fold(f32::MAX, f32::min);
        let on = e > (floor * 1.4).max(0.0003) && (40..=200).step_by(2).any(|l| {
            let (a, b) = (&w[l..], &w[..w.len() - l]);
            let (mut ab, mut aa, mut bb) = (0.0f32, 1e-9f32, 1e-9f32);
            for (x, y) in a.iter().zip(b) { ab += x * y; aa += x * x; bb += y * y }
            ab > 0.6 * (aa * bb).sqrt()
        });
        self.n += 1;
        if on { self.spoke += 1; self.at = self.n }
        if self.hist.len() == 320 { self.hist.pop_front(); }
        self.hist.push_back((on, e, now))
    }
    fn some(&self) -> bool { self.spoke > 5 }
    /// Lo que lleva sin oírse una voz (ms). Entre sílabas siempre hay huecos pequeños.
    fn still(&self) -> u32 { (self.n - self.at) * 25 }
    /// Cuánta voz ha habido en los últimos `ms`.
    fn since(&self, ms: u32) -> u32 { self.hist.iter().rev().take(ms as usize / 25).filter(|h| h.0).count() as u32 * 25 }
}
/// Cuánto se parecen los subes y bajas del micro a los de los altavoces, de -1 a 1. Van con un retraso que no se sabe: se prueba con varios.
fn eco(mic: &[f32], alt: &[f32]) -> f32 {
    let l = |x: &f32| x.max(3e-4).ln();
    let n = mic.len().min(alt.len()) as i32;
    (-4..=16).map(|d: i32| {
        let v: Vec<(f32, f32)> = (0..n).filter(|k| (0..n).contains(&(k - d))).map(|k| (l(&mic[k as usize]), l(&alt[(k - d) as usize]))).collect();
        let m = v.len().max(1) as f32;
        let (a, b) = (v.iter().map(|x| x.0).sum::<f32>() / m, v.iter().map(|x| x.1).sum::<f32>() / m);
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for (x, y) in &v { ab += (x - a) * (y - b); aa += (x - a).powi(2); bb += (y - b).powi(2) }
        // Un sonido siempre igual no dice nada
        if (aa / m).sqrt() < 0.15 || (bb / m).sqrt() < 0.15 { -1.0 } else { ab / (aa * bb).sqrt() }
    }).fold(-1.0, f32::max)
}
const ECO: f32 = 0.72;
/// Mirar todo lo que se ha oído desde que se abrió el micro, no solo lo último.
pub const TODO: u32 = u32::MAX;
/// Palabras que el dictado ha escrito sin que nadie las diga.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Falsa { Ruido, Altavoz }
/// Si `words` palabras nuevas salidas en los últimos `ms` no las ha podido decir nadie aquí: no había voz, o era la de los altavoces.
/// Es a propósito muy generoso: hablando normal hay más de 100 ms de voz por palabra, y aquí basta con 30.
fn falsa(v: &Voces, alt: &VecDeque<(Instant, f32)>, words: usize, ms: u32) -> Option<Falsa> {
    if words == 0 || v.n < 8 { return None }
    let all = ms == TODO;
    if (if all { v.spoke * 25 } else { v.since(ms) }) < words.min(8) as u32 * 30 { return Some(Falsa::Ruido) }
    // Los últimos tres segundos (o todo), tramo a tramo, con lo que sonaba a la vez
    let m: Vec<(f32, Instant)> = v.hist.iter().rev().take((ms as usize / 25).min(if all { 320 } else { 120 })).rev().filter_map(|h| Some((h.1, h.2?))).collect();
    if m.len() < 40 { return None }
    let s: Vec<f32> = m.iter().map(|(_, t)| alt.iter().rev().find(|a| a.0 <= *t).filter(|a| t.duration_since(a.0).as_millis() < 60).map_or(0.0, |a| a.1)).collect();
    (s.iter().copied().fold(0.0, f32::max) > 0.003 && eco(&m.iter().map(|x| x.0).collect::<Vec<_>>(), &s) > ECO).then_some(Falsa::Altavoz)
}
/// El micro que se está escuchando ahora.
static AHORA: Mutex<Option<Arc<Oido>>> = Mutex::new(None);
/// El dictado no ha sacado ninguna palabra: qué decir, según lo que ha llegado por el micro.
pub fn sorda() -> Ev {
    let Some(o) = AHORA.lock().ok().and_then(|a| a.clone()) else { return Ev::Nothing };
    let some = o.v.lock().is_ok_and(|v| v.some());
    let b = o.lock();
    Oido::weak(&b).unwrap_or_else(|| Ev::Fail(if some { "No he entendido lo que has dicho".into() } else { format!("No he oído ninguna voz por {}", b.who()) }))
}
pub fn fantasma(words: usize, ms: u32) -> Option<Falsa> {
    // Pruebas: se habla de mentira, así que no hay voz que medir. Con `RUSTY_FANTASMA` ninguna palabra la tiene
    #[cfg(debug_assertions)] if std::env::var("RUSTY_DICHO").is_ok() { return std::env::var("RUSTY_FANTASMA").ok().filter(|_| words > 0 && !crate::oreja::just_said()).map(|_| Falsa::Ruido) }
    let o = AHORA.lock().ok()?.clone()?;
    { let b = o.lock(); if b.bad.is_some() || b.top < MUTE { return None } }
    let (v, a) = (o.v.lock().ok()?, o.alt.lock().ok()?);
    falsa(&v, &a, words, ms)
}
impl Oido {
    fn lock(&self) -> std::sync::MutexGuard<'_, Buf> { self.b.lock().unwrap_or_else(|e| e.into_inner()) }
    /// Guarda sonido, subiéndolo si llega bajito.
    fn push(&self, v: &[i16]) {
        if let Ok(mut h) = self.v.lock() { h.push(v, Some(Instant::now())) }
        let mut b = self.lock();
        let p = v.iter().map(|x| (*x as f32 / 32768.0).abs()).fold(0.0, f32::max);
        b.level = p; b.top = b.top.max(p);
        b.loud = if b.gain == 0.0 { 0.08 } else { b.loud * 0.999 }.max(p).max(0.03);
        let to = (0.32 / b.loud).clamp(1.0, 10.0);
        let from = if b.gain == 0.0 { to } else { b.gain };
        for (k, x) in v.iter().enumerate() { let g = from + (to - from) * k as f32 / v.len() as f32; let y = (*x as f32 * g).clamp(-32767.0, 32767.0) as i16; b.q.extend(y.to_le_bytes()) }
        b.gain = to;
        self.c.notify_all()
    }
    /// Ya no se escucha más: un poco de silencio para que cierre la frase, y fin.
    fn close(&self, rate: u32) { let mut b = self.lock(); if !b.over { let n = b.q.len() + rate as usize * 2 * 8 / 10; b.q.resize(n, 0); b.over = true } self.c.notify_all() }
    /// Lo oído al final, para saber por qué no se ha entendido nada: nombre del micro y qué decir de él.
    fn weak(b: &Buf) -> Option<Ev> {
        let n = b.who();
        if b.top < MUTE && b.shut { Some(Ev::Fail(format!("Tienes {n} silenciado en Windows"))) } else if b.top < MUTE { Some(Ev::Fail(format!("No me llega sonido de {n}"))) } else if b.top < LOW { Some(Ev::Fail(format!("Te oigo muy bajito por {n}. Súbele el volumen"))) } else { None }
    }
    /// Volumen para enseñarlo: tal como se le sube al reconocedor, que con un micro bajito parecería que no se oye nada.
    fn shown(&self) -> f32 { let b = self.lock(); (b.level * b.gain.max(1.0)).min(1.0).sqrt() }
    fn finish(&self) { self.lock().end.get_or_insert_with(Instant::now); }
    fn cut(&self) { let mut b = self.lock(); b.cut = true; b.over = true; b.pos = b.q.len(); self.c.notify_all() }
}
/// El reconocedor de Windows en español, si está instalado.
unsafe fn token() -> Result<(ISpObjectToken, &'static str)> { unsafe {
    let cat: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
    cat.SetId(SPCAT_RECOGNIZERS, false)?;
    for (lcid, lang) in [("C0A", "es-ES"), ("40A", "es-ES"), ("80A", "es-MX"), ("540A", "es-US")] {
        let Ok(e) = cat.EnumTokens(&HSTRING::from(format!("Language={lcid}")), None) else { continue };
        let mut t = None;
        if e.Next(1, &mut t, None).is_ok() { if let Some(t) = t { return Ok((t, lang)) } }
    }
    Err(Error::new(HRESULT(0x8004503Au32 as i32), "sin español"))
} }
pub fn en_casa() -> bool { unsafe { token().is_ok() } }
const SIN_PERMISO: &str = "Windows no deja usar el micrófono a las aplicaciones. Actívalo en sus ajustes, también «Permitir que las aplicaciones de escritorio accedan»";
/// Qué micrófono se va a usar, sin abrirlo, o por qué no se puede.
pub fn micro() -> std::result::Result<String, String> { unsafe {
    use windows::Win32::System::Registry::*;
    let deny = |root: HKEY, sub: &str| {
        let (mut b, mut n) = ([0u16; 16], 32u32);
        RegGetValueW(root, &HSTRING::from(format!(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone{sub}")), w!("Value"), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok() && String::from_utf16_lossy(&b).starts_with("Deny")
    };
    if deny(HKEY_LOCAL_MACHINE, "") || deny(HKEY_CURRENT_USER, "") || deny(HKEY_CURRENT_USER, r"\NonPackaged") { return Err(SIN_PERMISO.into()) }
    let none = |_| "No hay ningún micrófono conectado, o Windows lo tiene desactivado".to_string();
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(none)?;
    let d = en.GetDefaultAudioEndpoint(eCapture, eConsole).map_err(none)?;
    let n = d.OpenPropertyStore(STGM_READ).and_then(|p| p.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName)).map(|v| v.to_string()).unwrap_or_default();
    Ok(Buf { name: n, ..Default::default() }.who().to_string())
} }
/// Escucha unos segundos, a petición de quien usa el PC, y dice si se le oye. No guarda nada.
pub fn prueba(tell: &dyn Fn(f32), stop: &dyn Fn() -> bool) -> std::result::Result<String, String> {
    let n = micro()?;
    let o = ear();
    let t = Instant::now();
    let r = loop {
        std::thread::sleep(Duration::from_millis(60));
        if o.lock().bad.is_some() { break Err(SIN_PERMISO.into()) }
        if stop() { break Err(String::new()) }
        tell(o.shown());
        let (said, late) = (o.v.lock().map_or(0, |v| v.spoke), t.elapsed().as_secs() > 7);
        if said > 24 || late {
            let b = o.lock();
            break match Oido::weak(&b) { Some(Ev::Fail(e)) => Err(e), _ if said > 5 => Ok(format!("Te oigo bien por {n}")), _ => Err(format!("Llega sonido de {n}, pero ninguna voz. ¿Es el micro al que hablas?")) }
        }
    };
    o.cut();
    r
}
/// Abre el micrófono predeterminado y lo va guardando hasta que se suelta la tecla.
fn ear() -> Arc<Oido> {
    let o = Arc::new(Oido::default());
    let me = o.clone();
    crate::bus::com_thread("oido", false, move || { if let Err(e) = unsafe { hear(&me) } { me.lock().bad = Some(e) } me.close(RATE) });
    let me = o.clone();
    crate::bus::com_thread("altavoces", false, move || { let _ = unsafe { around(&me) }; });
    if let Ok(mut a) = AHORA.lock() { *a = Some(o.clone()) }
    o
}
/// Lo fuerte que suenan los altavoces mientras se escucha, para no tomar por una orden lo que dice un vídeo. Solo el volumen: no se guarda el sonido.
unsafe fn around(o: &Oido) -> Result<()> { unsafe {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let c: IAudioClient = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
    c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 5_000_000, 0, &wave(RATE), None)?;
    let g: IAudioCaptureClient = c.GetService()?;
    c.Start()?;
    let (mut e, mut k) = (0.0f32, 0);
    while !o.lock().over {
        while g.GetNextPacketSize()? > 0 {
            let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
            g.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
            let quiet = n == 0 || fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
            for i in 0..n as usize {
                if !quiet { let x = *(p as *const i16).add(i) as f32 / 32768.0; e += x * x }
                k += 1;
                if k == TRAMO { if let Ok(mut a) = o.alt.lock() { if a.len() == 320 { a.pop_front(); } a.push_back((Instant::now(), (e / TRAMO as f32).sqrt())) } e = 0.0; k = 0 }
            }
            g.ReleaseBuffer(n)?;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = c.Stop();
    Ok(())
} }
unsafe fn hear(o: &Oido) -> Result<()> { unsafe {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let d = en.GetDefaultAudioEndpoint(eCapture, eConsole)?;
    if let Ok(n) = d.OpenPropertyStore(STGM_READ).and_then(|p| p.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName)) { o.lock().name = n.to_string() }
    let shut = d.Activate::<windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume>(CLSCTX_ALL, None);
    let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
    let f = wave(RATE);
    c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 5_000_000, 0, &f, None)?;
    let g: IAudioCaptureClient = c.GetService()?;
    c.Start()?;
    loop {
        while g.GetNextPacketSize()? > 0 {
            let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0u32, 0u32);
            g.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
            if n > 0 { if fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 { o.push(&vec![0; n as usize]) } else { o.push(std::slice::from_raw_parts(p as *const i16, n as usize)) } }
            g.ReleaseBuffer(n)?;
        }
        // Se suelta la tecla con la última sílaba: se oye un poco más
        { let b = o.lock(); if b.cut || b.end.is_some_and(|t| t.elapsed().as_millis() > 300) { break } }
        std::thread::sleep(Duration::from_millis(10));
    }
    if let Ok(v) = shut { o.lock().shut = v.GetMute().is_ok_and(|m| m.as_bool()) }
    let _ = c.Stop();
    Ok(())
} }
fn wave(rate: u32) -> WAVEFORMATEX { WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 } }
/// Lo oído, en la forma que sabe leer el reconocedor.
#[implement(IStream)]
struct Grifo(Arc<Oido>);
impl ISequentialStream_Impl for Grifo_Impl {
    fn Read(&self, pv: *mut core::ffi::c_void, cb: u32, got: *mut u32) -> HRESULT { unsafe {
        let mut b = self.0.lock();
        while b.q.len() - b.pos < cb as usize && !b.over { b = self.0.c.wait_timeout(b, Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner()).0 }
        let n = (b.q.len() - b.pos).min(cb as usize);
        std::ptr::copy_nonoverlapping(b.q[b.pos..].as_ptr(), pv as *mut u8, n);
        b.pos += n;
        if !got.is_null() { *got = n as u32 }
        windows::Win32::Foundation::S_OK
    } }
    fn Write(&self, _: *const core::ffi::c_void, _: u32, _: *mut u32) -> HRESULT { windows::Win32::Foundation::E_NOTIMPL }
}
impl IStream_Impl for Grifo_Impl {
    fn Seek(&self, _: i64, _: STREAM_SEEK, at: *mut u64) -> Result<()> { if !at.is_null() { unsafe { *at = self.0.lock().pos as u64 } } Ok(()) }
    fn SetSize(&self, _: u64) -> Result<()> { Err(windows::Win32::Foundation::E_NOTIMPL.into()) }
    fn CopyTo(&self, _: Ref<IStream>, _: u64, _: *mut u64, _: *mut u64) -> Result<()> { Err(windows::Win32::Foundation::E_NOTIMPL.into()) }
    fn Commit(&self, _: &STGC) -> Result<()> { Ok(()) }
    fn Revert(&self) -> Result<()> { Ok(()) }
    fn LockRegion(&self, _: u64, _: u64, _: &LOCKTYPE) -> Result<()> { Ok(()) }
    fn UnlockRegion(&self, _: u64, _: u64, _: u32) -> Result<()> { Ok(()) }
    fn Stat(&self, s: *mut STATSTG, _: &STATFLAG) -> Result<()> { if !s.is_null() { unsafe { *s = STATSTG { r#type: STGTY_STREAM.0 as u32, ..Default::default() } } } Ok(()) }
    fn Clone(&self) -> Result<IStream> { Err(windows::Win32::Foundation::E_NOTIMPL.into()) }
}

struct Motor { rec: ISpRecognizer, ctx: ISpRecoContext, gram: ISpRecoGrammar, lang: String, text: String, /** Para hablar libre: la mezclada con nombres y el dictado a secas. */ free: Option<(ISpRecoGrammar, ISpRecoGrammar, String)> }
unsafe fn text(p: PWSTR) -> String { unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s } }
impl Motor {
    /// El reconocedor en español que tenga este Windows: el de España primero.
    unsafe fn new() -> Result<Motor> { unsafe {
        let (token, lang) = token()?;
        let rec: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL)?;
        rec.SetRecognizer(&token)?;
        let ctx = rec.CreateRecoContext()?;
        let want = FLAGS | 1 << SPEI_RECOGNITION.0 | 1 << SPEI_FALSE_RECOGNITION.0 | 1 << SPEI_HYPOTHESIS.0 | 1 << SPEI_END_SR_STREAM.0;
        ctx.SetInterest(want, want)?;
        let gram = ctx.CreateGrammar(1)?;
        Ok(Motor { rec, ctx, gram, lang: lang.into(), text: String::new(), free: None })
    } }
    unsafe fn learn(&mut self, g: &str) -> Result<()> { unsafe {
        if self.text == g { return self.gram.SetRuleState(None, std::ptr::null_mut(), SPRS_ACTIVE) }
        self.load(&self.gram, g)?;
        self.gram.SetRuleState(None, std::ptr::null_mut(), SPRS_ACTIVE)?;
        self.text = g.into();
        Ok(())
    } }
    unsafe fn load(&self, to: &ISpRecoGrammar, g: &str) -> Result<()> { unsafe {
        let f = dir().join("voz.xml");
        std::fs::write(&f, g.replace("es-ES", &self.lang)).map_err(|_| Error::from(windows::Win32::Foundation::E_FAIL))?;
        let r = to.LoadCmdFromFile(&HSTRING::from(f.as_os_str()), SPLO_STATIC);
        let _ = std::fs::remove_file(&f);
        r
    } }
    /// Vuelve a oír lo mismo, ahora sin frases fijas. Da una o dos versiones.
    unsafe fn again(&mut self, g: &str, o: &Oido, rate: u32) -> Result<Vec<String>> { unsafe {
        self.shut();
        if self.free.as_ref().is_none_or(|f| f.2 != g) {
            let (a, b) = match self.free.take() { Some(f) => (f.0, f.1), None => { let (a, b) = (self.ctx.CreateGrammar(2)?, self.ctx.CreateGrammar(3)?); b.LoadDictation(None, SPLO_STATIC)?; (a, b) } };
            self.load(&a, g)?;
            self.free = Some((a, b, g.into()));
        }
        let (a, b, _) = self.free.as_ref().unwrap();
        self.gram.SetRuleState(None, std::ptr::null_mut(), SPRS_INACTIVE)?;
        let mut v: Vec<String> = vec![];
        for k in 0..2 {
            if k == 0 { a.SetRuleState(None, std::ptr::null_mut(), SPRS_ACTIVE)? } else { b.SetDictationState(SPRS_ACTIVE)? }
            let c = Arc::new(Oido::default());
            { let mut b = c.lock(); b.q = o.lock().q.clone(); b.over = true }
            self.open(&c, rate)?;
            let (t0, mut said) = (Instant::now(), String::new());
            'l: while t0.elapsed().as_millis() < 6000 {
                while let Some(e) = self.event() { match e { What::Done(t, _) => { if !said.is_empty() { said.push(' ') } said += t.trim() } What::Over => break 'l, _ => {} } }
                std::thread::sleep(Duration::from_millis(8));
            }
            c.cut(); self.shut();
            if k == 0 { a.SetRuleState(None, std::ptr::null_mut(), SPRS_INACTIVE)? } else { b.SetDictationState(SPRS_INACTIVE)? }
            if !said.is_empty() && !v.iter().any(|x| crate::frases::plain(x) == crate::frases::plain(&said)) { v.push(said) }
        }
        Ok(v)
    } }
    unsafe fn open(&self, o: &Arc<Oido>, rate: u32) -> Result<()> { unsafe {
        let s: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL)?;
        let i: IStream = Grifo(o.clone()).into();
        s.SetBaseStream(&i, &GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c), &wave(rate))?;
        self.rec.SetInput(&s, true)?;
        self.rec.SetRecoState(SPRST_ACTIVE)
    } }
    /// Suelta el micrófono del todo.
    unsafe fn shut(&self) { unsafe {
        let _ = self.rec.SetRecoState(SPRST_INACTIVE_WITH_PURGE);
        let _ = self.rec.SetInput(None, true);
        while self.event().is_some() {}
    } }
    unsafe fn event(&self) -> Option<What> { unsafe {
        let (mut e, mut n) = (SPEVENT::default(), 0u32);
        self.ctx.GetEvents(1, &mut e, &mut n).ok()?;
        if n == 0 { return None }
        let (id, kind) = (SPEVENTENUM(e._bitfield & 0xffff), e._bitfield as u32 >> 16);
        // El resultado llega con una referencia que hay que soltar
        let res = (kind == 2 && e.lParam.0 != 0).then(|| IUnknown::from_raw(e.lParam.0 as _)).and_then(|u| u.cast::<ISpRecoResult>().ok());
        let said = |r: &ISpRecoResult| -> (String, f32) {
            let mut p = PWSTR::null();
            let t = if r.GetText(SPPR_ALL_ELEMENTS.0 as u32, SPPR_ALL_ELEMENTS.0 as u32, false, &mut p, None).is_ok() && !p.is_null() { text(p) } else { String::new() };
            let c = r.GetPhrase().ok().filter(|p| !p.is_null()).map_or(0.0, |p| { let c = (*p).Base.Rule.SREngineConfidence; CoTaskMemFree(Some(p as _)); c });
            (t, c)
        };
        Some(match id {
            SPEI_RECOGNITION => res.map_or(What::Bad, |r| { let (t, c) = said(&r); What::Done(t, c) }),
            SPEI_HYPOTHESIS => res.map_or(What::Other, |r| What::Maybe(said(&r).0)),
            SPEI_FALSE_RECOGNITION => { #[cfg(test)] if let Some(r) = &res { println!("   rechazada: {:?}", said(r)); } What::Bad } SPEI_END_SR_STREAM => What::Over, _ => What::Other,
        })
    } }
}
enum What { Done(String, f32), Maybe(String), Bad, Over, Other }

/// Pruebas: en vez del micrófono, los archivos de una lista, uno cada vez.
#[cfg(debug_assertions)]
fn wav() -> Option<String> {
    static K: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let v = std::env::var("RUSTY_VOZ").ok()?;
    let f: Vec<&str> = v.split(';').collect();
    Some(f[K.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % f.len()].into())
}

/// Pruebas: un archivo de sonido como si fuera el micrófono.
#[cfg(debug_assertions)]
fn from_file(f: &str) -> (Arc<Oido>, u32) {
    let b = std::fs::read(f).unwrap_or_default();
    let rate = b.get(24..28).map_or(RATE, |r| u32::from_le_bytes(r.try_into().unwrap()));
    let k = b.windows(4).position(|w| w == b"data").map_or(b.len(), |k| k + 8);
    let v: Vec<i16> = b[k.min(b.len())..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    let o = Arc::new(Oido::default());
    for c in v.chunks(rate as usize / 100) { o.push(c) }
    o.close(rate);
    (o, rate)
}
fn begin() -> (Arc<Oido>, u32) {
    #[cfg(debug_assertions)] if let Some(f) = wav() { return from_file(&f) }
    (ear(), RATE)
}

/// Escucha una vez, hasta que entiende algo o se acaba el sonido.
/// Con `all`, mientras se mantiene la tecla se sigue escuchando aunque ya haya entendido algo.
unsafe fn listen(m: &Motor, r: &Receiver<Cmd>, o: &Oido, from: Instant, all: bool) -> Ev { unsafe {
    let mut got: Option<(String, f32)> = None;
    let (mut free, mut end, mut some): (bool, Option<Instant>, bool) = (false, None, false);
    let none = || {
        let b = o.lock();
        if let Some(e) = &b.bad { return Ev::Fail(if e.code().0 as u32 == 0x80070005 { "Windows no deja usar el micrófono".into() } else { "No hay ningún micrófono disponible".into() }) }
        Oido::weak(&b).unwrap_or(Ev::Nothing)
    };
    loop {
        post(Msg::Voz(Ev::Level(o.shown())));
        while let Some(e) = m.event() { match e {
            What::Done(t, c) if all && !free => got = Some(match got.take() { None => (t, c), Some(g) => { some = false; (format!("{} {t}", g.0), 0.1) } }),
            What::Done(t, c) => return Ev::Done(t, c),
            What::Maybe(t) => { some = true; let t = match &got { Some(g) => format!("{} {t}", g.0), None => t }; post(Msg::Voz(Ev::Heard(t))) }
            // Un ruido suelto, como el de la tecla, no cuenta: se sigue escuchando
            What::Bad => { if let Some(g) = got.as_mut().filter(|_| some) { g.1 = 0.1 } else if free && some { return none() } some = false }
            What::Over => return got.take().map_or_else(none, |g| Ev::Done(g.0, g.1)),
            What::Other => {}
        } }
        if end.is_none() && from.elapsed().as_secs() >= if free { if all { 12 } else { 8 } } else { 25 } { o.finish(); end = Some(Instant::now()) }
        if end.is_some_and(|t| t.elapsed().as_millis() > 4000) { return got.take().map_or_else(none, |g| Ev::Done(g.0, g.1)) }
        match r.recv_timeout(Duration::from_millis(25)) {
            // Un toque corto: manos libres
            Ok(Cmd::End) if from.elapsed().as_millis() < 380 => free = true,
            Ok(Cmd::End) if !free => { o.finish(); end = Some(Instant::now()) }
            // Otro toque cuando ya se ha hablado es «ya está», no «déjalo»
            Ok(Cmd::Stop) if from.elapsed().as_millis() > TARDE => if end.is_none() { o.finish(); end = Some(Instant::now()) },
            Ok(Cmd::Stop) => return Ev::Off,
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return Ev::Nothing,
        }
    }
} }
/// Escucha hasta que se suelta la tecla o, con manos libres, hasta que se deja de hablar.
fn solo(r: &Receiver<Cmd>, o: &Oido, from: Instant, keep: bool) -> Ev {
    let (mut free, mut end) = (false, false);
    #[cfg(debug_assertions)] let (mut mute, mut said) = (Instant::now(), 0u32);
    // Cuánto se había hablado ya la última vez que se miró
    let mut was = 0;
    let data = |why: &str| { let v = o.v.lock().map_or(0, |v| v.spoke * 25); let b = o.lock(); crate::oreja::measure(format!("{why}; {} ms, pico {:.4}, voz {v} ms, {}", from.elapsed().as_millis(), b.top, b.name)) };
    loop {
        let (over, bad, top) = { let b = o.lock(); (b.over, b.bad.is_some(), b.top) };
        // Pruebas: el archivo dura lo que dura, como si se hablara
        #[cfg(debug_assertions)] let over = over && (std::env::var("RUSTY_DICHO").is_err() || !crate::oreja::LIVE.load(std::sync::atomic::Ordering::Relaxed) || !keep && from.elapsed().as_millis() as usize > o.lock().q.len() / 32);
        // Y hablando de mentira, suena mientras salen las palabras
        post(Msg::Voz(Ev::Level(o.shown())));
        if over {
            data(if bad { "el micro no se abre" } else if top < MUTE { "el micro no da sonido" } else { "grabado" });
            if bad { let b = o.lock(); return Ev::Fail(if b.bad.as_ref().is_some_and(|e| e.code().0 as u32 == 0x80070005) { "Windows no deja usar el micrófono".into() } else { "No hay ningún micrófono disponible".into() }) }
            // Aunque llegue bajito se intenta: quien decide si había palabras es quien lo transcribe
            if top < MUTE { return Oido::weak(&o.lock()).unwrap_or(Ev::Nothing) }
            return Ev::Quiet
        }
        let ms = from.elapsed().as_millis();
        let (some, spoke, still) = o.v.lock().map_or((false, 0, 0), |v| (v.some(), v.spoke * 25, v.still()));
        // Pruebas: hablando de mentira, suena mientras salen las palabras
        #[cfg(debug_assertions)] let (some, spoke, still) = if keep && std::env::var("RUSTY_DICHO").is_ok() { if crate::oreja::just_said() { mute = Instant::now(); said += 25 } (said > 200, said, mute.elapsed().as_millis() as u32) } else { (some, spoke, still) };
        HABLADO.fetch_add(spoke - was, Relaxed); was = spoke;
        CALLADO.store(still, Relaxed);
        // En una conversación larga no se guarda todo lo que se ha oído: solo lo último
        if keep { let mut b = o.lock(); if b.q.len() > 1 << 21 { b.q.drain(..1 << 20); } }
        if !end && ((keep && free && !some && ms > 9000) || !keep && ((free && ((some && still > 1200) || (!some && ms > 8000) || ms > 40_000)) || ms > 90_000)) { o.finish(); end = true }
        match r.recv_timeout(Duration::from_millis(25)) {
            Ok(Cmd::End) if from.elapsed().as_millis() < 380 => free = true,
            Ok(Cmd::End) if !free && !end => { o.finish(); end = true }
            // Con manos libres, otro toque es «ya está»
            Ok(Cmd::Stop) if some && ms > 500 || ms > TARDE => if !end { o.finish(); end = true },
            Ok(Cmd::Stop) => { data("dejado con otro toque"); o.cut(); return Ev::Off }
            Ok(Cmd::Fuera) => { data("conversación acabada"); o.cut(); return Ev::Off }
            Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return Ev::Off,
        }
    }
}
fn run(r: Receiver<Cmd>) { unsafe {
    let mut m: Option<Motor> = None;
    let mut kept: Option<(String, Option<String>, Vec<u8>, u32, f32, String)> = None;
    loop {
        // Tras un rato sin usarse se suelta la memoria del reconocedor
        let c = if m.is_some() { match r.recv_timeout(Duration::from_secs(600)) { Ok(c) => c, Err(RecvTimeoutError::Timeout) => { m = None; continue } Err(_) => return } } else { match r.recv() { Ok(c) => c, Err(_) => return } };
        let from = Instant::now();
        let (g, free, heard) = match c {
            Cmd::Go(g, f) => { kept = None; (g, f, None) }
            Cmd::Solo(g, f, keep) => { CALLADO.store(0, Relaxed); HABLADO.store(0, Relaxed); let (o, rate) = begin(); let e = solo(&r, &o, from, keep); o.cut(); kept = (e == Ev::Quiet).then(|| { let b = o.lock(); (g, f, b.q.clone(), rate, b.top, b.name.clone()) }); post(Msg::Voz(e)); continue }
            Cmd::Again => { let Some((g, f, q, rate, top, name)) = kept.take() else { post(Msg::Voz(Ev::Nothing)); continue }; let o = Arc::new(Oido::default()); { let mut b = o.lock(); b.q = q; b.over = true; b.top = top; b.name = name } (g, f, Some((o, rate))) }
            Cmd::Stop => { kept = None; continue }
            _ => continue,
        };
        // Primero el oído: preparar el reconocedor tarda, y mientras ya se está hablando
        let (o, rate) = heard.unwrap_or_else(begin);
        let ready = (|| { if m.is_none() { m = Some(Motor::new()?) } let x = m.as_mut().unwrap(); x.learn(&g)?; x.open(&o, rate) })();
        #[cfg(debug_assertions)] eprintln!("voz lista en {} ms: {ready:?}", from.elapsed().as_millis());
        let e = match (&ready, &m) {
            (Ok(()), Some(x)) => { let e = listen(x, &r, &o, from, free.is_some()); o.cut(); x.shut(); e }
            (Err(_), Some(x)) => { o.cut(); x.shut(); m = None; Ev::Fail("La voz de Windows no responde. Prueba otra vez".into()) }
            _ => Ev::Fail("Falta la voz en español de Windows".into()),
        };
        o.cut();
        // No ha sonado a ninguna orden: se vuelve a oír sin frases fijas
        let e = match (e, free, &mut m) {
            (e @ (Ev::Nothing | Ev::Done(..)), Some(f), Some(x)) if !matches!(&e, Ev::Done(_, c) if *c >= SURER) => {
                let (g, c) = if let Ev::Done(t, c) = &e { (t.clone(), *c) } else { (String::new(), 0.0) };
                let t0 = Instant::now();
                let v = x.again(&f, &o, rate);
                #[cfg(debug_assertions)] eprintln!("voz libre en {} ms: {v:?}; orden más parecida «{g}» {c:.2}", t0.elapsed().as_millis());
                let _ = t0;
                match v { Ok(v) if !v.is_empty() => Ev::Libre(v, g, c), Ok(_) => e, Err(_) => { x.free = None; e } }
            }
            (e, _, _) => e,
        };
        // Pulsaciones que llegaron tarde
        post(Msg::Voz(e));
    }
} }

#[cfg(test)]
mod tests {
    use super::*;
    /// Una voz de mentira: sílabas de unos 150 ms con su tono y sus pausas, a ese volumen y con ese ruido de fondo. `at`: cuándo se empieza a hablar, en tramos.
    fn sound(peak: f32, noise: f32, at: usize, secs: usize) -> Vec<i16> {
        let mut s = 7u32;
        (0..RATE as usize * secs).map(|i| {
            s ^= s << 13; s ^= s >> 17; s ^= s << 5;
            let n = (s as f32 / u32::MAX as f32 * 2.0 - 1.0) * noise;
            let (k, t) = (i / TRAMO, i as f32 / RATE as f32);
            let y = if k >= at && (k - at) % 9 < 6 { let f = 140.0 + 30.0 * (t * 3.0).sin(); peak * (1..5).map(|h| (std::f32::consts::TAU * f * h as f32 * t).sin() / h as f32).sum::<f32>() / 2.0 } else { 0.0 };
            ((n + y).clamp(-1.0, 1.0) * 32767.0) as i16
        }).collect()
    }
    fn say(peak: f32, noise: f32, at: usize) -> Voces { let mut v = Voces::default(); for c in sound(peak, noise, at, 3).chunks(160) { v.push(c, None) } v }
    #[test] fn voz_bajita() {
        // Alta, normal y muy bajita; empezando enseguida o tras un segundo
        for p in [0.5, 0.1, 0.035, 0.015] { for at in [0, 40] { assert!(say(p, 0.001, at).spoke > 20, "{p} {at}: {}", say(p, 0.001, at).spoke) } }
        assert!(say(0.2, 0.02, 0).spoke > 15);
        // Ruido de fondo solo, bajo o alto: no es voz
        for n in [0.0005, 0.0015, 0.01, 0.05, 0.3] { assert!(say(0.0, n, 0).spoke == 0, "{n}") }
    }
    #[test] fn palabras_que_nadie_ha_dicho() {
        let no = VecDeque::new();
        assert_eq!(falsa(&say(0.0, 0.01, 0), &no, 3, 3000), Some(Falsa::Ruido));
        assert_eq!(falsa(&say(0.2, 0.01, 0), &no, 8, 3000), None);
        assert_eq!(falsa(&say(0.0, 0.01, 0), &no, 0, 3000), None);
        // Golpes de teclado: fuertes, pero sin tono
        let mut v = Voces::default(); let mut x = sound(0.0, 0.5, 0, 3); for (i, y) in x.iter_mut().enumerate() { if i % 3200 > 500 { *y /= 400 } } v.push(&x, None);
        assert_eq!(falsa(&v, &no, 2, 3000), Some(Falsa::Ruido));
    }
    #[test] fn voz_de_los_altavoces() {
        let b = |k: usize, a: usize| if k / a % 3 == 0 { 0.0008 } else { 0.05 + 0.03 * ((k * 7) % 5) as f32 };
        let tv: Vec<f32> = (0..120).map(|k| b(k, 5)).collect();
        // Lo mismo, más bajo y 75 ms después
        let mic: Vec<f32> = (0..120).map(|k| if k < 3 { 0.001 } else { tv[k - 3] * 0.2 + 0.001 }).collect();
        assert!(eco(&mic, &tv) > ECO, "{}", eco(&mic, &tv));
        // Alguien que habla a su ritmo, con la tele en los auriculares o con todo callado
        let yo: Vec<f32> = (0..120).map(|k| b(k + 2, 8)).collect();
        assert!(eco(&yo, &tv) < 0.6, "{}", eco(&yo, &tv));
        assert_eq!(eco(&yo, &vec![0.0; 120]), -1.0);
    }
    /// Con sonidos de verdad: `RUSTY_VOZ=a.wav;b.wav cargo test cuanta_voz -- --ignored --nocapture`.
    #[test] #[ignore] fn cuanta_voz() { for f in std::env::var("RUSTY_VOZ").unwrap().split(';') { let (o, _) = from_file(f); let v = o.v.lock().unwrap(); println!("{:>6} ms de voz en {:>6}  {}", v.spoke * 25, v.n * 25, f.rsplit(['/', '\\']).next().unwrap()) } }
    /// Se puede medir lo que suena. Solo dice si llegan tramos; no abre el micro.
    #[test] #[ignore] fn altavoces() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let o = Arc::new(Oido::default()); let me = o.clone(); let h = std::thread::spawn(move || { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); around(&me) }); std::thread::sleep(Duration::from_millis(1500)); o.cut(); println!("{:?}, {} tramos", h.join().unwrap(), o.alt.lock().unwrap().len()); } }
    /// Con el micro de mentira (un archivo, a su ritmo): otro toque manda lo dicho en vez de tirarlo.
    #[test] fn otro_toque() {
        let run = |peak: f32, stop: u64| {
            let o = Arc::new(Oido::default());
            let (me, t) = (o.clone(), Instant::now());
            std::thread::spawn(move || { let mut k = 0u32; while me.lock().end.is_none() && !me.lock().cut { let l = if k % 22 < 15 { peak } else { 0.0008 }; me.push(&std::array::from_fn::<i16, 160, _>(|i| (l * 32768.0 * (std::f32::consts::TAU * 150.0 * (k * 160 + i as u32) as f32 / RATE as f32).sin()) as i16)); k += 1; std::thread::sleep(Duration::from_millis(10)) } me.close(RATE) });
            let (tx, r) = channel();
            std::thread::spawn(move || { let nap = |ms| std::thread::sleep(Duration::from_millis(ms)); nap(120); let _ = tx.send(Cmd::End); nap(stop - 120); let _ = tx.send(Cmd::Stop); nap(3000) });
            solo(&r, &o, t, false)
        };
        assert_eq!(run(0.02, 1600), Ev::Quiet);
        assert_eq!(run(0.002, 1600), Ev::Quiet);
        assert_eq!(run(0.02, 400), Ev::Off);
        assert!(matches!(run(0.0, 1600), Ev::Quiet | Ev::Fail(_)));
    }
    /// Con la voz de Windows guardada en archivos: `RUSTY_VOZ=a.wav;b.wav cargo test voz -- --ignored --nocapture`.
    #[test] #[ignore] fn escuchar_archivos() { unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let v = crate::habla::sample();
        let mut m = Motor::new().unwrap();
        m.learn(&v.grammar()).unwrap();
        for _ in 0..std::env::var("RUSTY_VOZ").unwrap().split(';').count() {
            let t = Instant::now();
            let (o, rate) = begin(); m.open(&o, rate).unwrap();
            let (_t, r) = channel();
            let e = listen(&m, &r, &o, t, false); o.cut();
            println!("{e:?} en {} ms", t.elapsed().as_millis());
            m.shut();
            if std::env::var("RUSTY_LIBRE").is_ok() { let t = Instant::now(); println!("   libre: {:?} en {} ms", m.again(&v.libre(), &o, rate), t.elapsed().as_millis()); m.learn(&v.grammar()).unwrap() }
        }
    } }
    /// El micrófono de verdad se abre desde el primer momento, llega sonido y se suelta. No guarda ni enseña lo que oye.
    #[test] #[ignore] fn microfono() { unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
        let me = std::process::id();
        let on = |s: &str| println!("{s}: micro en uso por la barra = {}", crate::audio::sessions(&en, eCapture, |p| p == me).iter().any(|s| s.GetState().is_ok_and(|s| s == AudioSessionStateActive)));
        for _ in 0..2 {
            let t = Instant::now(); let o = ear();
            while o.lock().q.is_empty() && t.elapsed().as_secs() < 3 { std::thread::sleep(Duration::from_millis(2)) }
            println!("primer sonido a los {} ms", t.elapsed().as_millis());
            let mut m = Motor::new().unwrap(); m.learn(&crate::habla::sample().grammar()).unwrap(); m.open(&o, RATE).unwrap();
            println!("reconocedor listo a los {} ms", t.elapsed().as_millis());
            let (tx, r) = channel(); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(1500)); let _ = tx.send(Cmd::End); std::thread::sleep(Duration::from_secs(5)) });
            on("escuchando");
            let e = listen(&m, &r, &o, t, false);
            { let b = o.lock(); println!("{} en {} ms; {} ms de sonido, leido {} de {}, {} pico {:.4}, ganancia {:.1}, error {:?}", match e { Ev::Fail(t) => t, Ev::Nothing => "sin orden".into(), _ => "orden".into() }, t.elapsed().as_millis(), b.q.len() / 32, b.pos, b.q.len(), b.name, b.top, b.gain, b.bad) }
            o.cut(); m.shut(); std::thread::sleep(Duration::from_millis(300)); on("al soltar");
        }
    } }
}
