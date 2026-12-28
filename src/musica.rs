//! La barra sigue la música: se escucha lo que suena (sin grabar nada), se reparte en graves, medios y agudos y se dibuja.
use crate::ambient::{hash, TAU};
use crate::bus::com_thread;
use crate::gfx::*;
use crate::state::Cfg;
use crate::ui::hue;
use std::cell::{Cell, RefCell};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

pub const NAMES: [&str; 6] = ["Nada", "Ecualizador", "Ondas", "Latido", "Chispas", "Luces"];
pub const N: usize = 24;
const LEN: usize = 2048;

/// Lo que se dibuja en este instante: bandas de grave a agudo, cuánto se nota y la escena acumulada. `g` son graves, medios
/// y agudos medidos entre lo más flojo y lo más fuerte de los últimos segundos: recorren siempre todo su margen.
/// `kicks` son los últimos golpes (edad en segundos y fuerza) y `turn`, cuántos van.
#[derive(Clone, Copy, Default, Debug)]
pub struct Beat { pub b: [f32; N], pub g: [f32; 3], pub lo: [f32; 3], pub hi: [f32; 3], pub kicks: [(f32, f32); 6], pub turn: i32, pub valley: f32, pub on: f32, pub t: f32, pub art: Option<[f32; 3]> }
/// Una chispa en el aire: sitio, altura sobre el borde, velocidad, tamaño y tono.
#[derive(Clone, Copy)]
struct Spark { x: f32, y: f32, vx: f32, vy: f32, z: f32, tone: f32 }
thread_local!(static SPARKS: RefCell<Vec<Spark>> = const { RefCell::new(vec![]) });
thread_local!(static NOW: Cell<Beat> = Cell::new(Beat::default()));
pub fn set(b: Beat) { if b.on == 0.0 { SPARKS.with(|p| p.borrow_mut().clear()) } NOW.with(|n| n.set(b)) }
pub fn get() -> Beat { NOW.with(|n| n.get()) }
thread_local!(static SPAN: Cell<f32> = const { Cell::new(WIDE) });
/// Ancho de la barra que se va a dibujar, para que lo que nace en el centro nazca en el suyo.
pub fn span(w: f32) { SPAN.with(|s| s.set(w)) }

// ───────────── Escuchar ─────────────
static LAST: Mutex<([f32; N], Option<Instant>)> = Mutex::new(([0.0; N], None));
/// Empieza a escuchar la salida donde suena ese programa (o la predeterminada), o deja de hacerlo.
pub fn listen(exe: Option<String>) {
    static TX: OnceLock<Sender<Option<String>>> = OnceLock::new();
    if TX.get().is_none() && exe.is_none() { return }
    let _ = TX.get_or_init(|| { let (t, r) = channel(); com_thread("ritmo", false, move || run(r)); t }).send(exe);
}
/// Avanza un fotograma de `dt` segundos: sube deprisa y baja despacio.
pub fn step(dt: f32, playing: bool, style: u8, art: [f32; 3]) -> Beat {
    let (b, at) = LAST.lock().map(|l| *l).unwrap_or(([0.0; N], None));
    let fresh = playing && at.is_some_and(|t| t.elapsed() < Duration::from_millis(250));
    #[cfg(debug_assertions)]
    let (b, fresh) = {
        static TAPE: OnceLock<(Instant, Vec<[f32; N]>)> = OnceLock::new();
        let t = TAPE.get_or_init(|| (Instant::now(), std::env::var("RUSTY_PISTA").ok().and_then(|p| std::fs::read_to_string(p).ok()).map_or(vec![], |t| t.lines().filter_map(|l| l.split(' ').map(|v| v.parse().unwrap_or(0.0)).collect::<Vec<f32>>().try_into().ok()).collect())));
        if t.1.is_empty() { (b, fresh) } else { (t.1[t.0.elapsed().as_millis() as usize / 16 % t.1.len()], true) }
    };
    let mut n = get();
    n.art = Some(art);
    advance(&mut n, &b, fresh, dt, style);
    set(n);
    n
}
/// Un paso con el espectro `b`; aparte de `step` para poder ensayarlo con música apuntada.
pub fn advance(n: &mut Beat, b: &[f32; N], fresh: bool, dt: f32, style: u8) {
    for k in 0..N { let v = if fresh { b[k] } else { 0.0 }; let up = v > n.b[k]; n.b[k] += (v - n.b[k]) * (1.0 - (-dt * if up { 38.0 } else { 7.5 }).exp()) }
    for (k, (from, to)) in [(0, 5), (5, 14), (14, N)].into_iter().enumerate() {
        let v = if fresh { b[from..to].iter().sum::<f32>() / (to - from) as f32 } else { 0.0 };
        if n.on == 0.0 { (n.lo[k], n.hi[k]) = (v, v) }
        n.lo[k] = if v < n.lo[k] { v } else { n.lo[k] + (v - n.lo[k]) * (dt / 2.5).min(1.0) };
        n.hi[k] = if v > n.hi[k] { v } else { n.hi[k] + (v - n.hi[k]) * (dt / 3.5).min(1.0) };
        let d = ((v - n.lo[k]) / (n.hi[k] - n.lo[k]).max([0.10, 0.06, 0.03][k])).clamp(0.0, 1.0);
        n.g[k] += (d - n.g[k]) * (1.0 - (-dt * if d > n.g[k] { 45.0 } else { 9.0 }).exp());
    }
    // Un golpe: los graves saltan (o los medios, si la canción apenas tiene graves). Se cuenta desde el último valle
    for k in &mut n.kicks { k.0 += dt }
    let v = if n.hi[0] - n.lo[0] > 0.10 { n.g[0] } else { n.g[1] };
    n.valley = n.valley.min(v);
    let kick = fresh && v > 0.40 && v - n.valley > 0.26 && n.kicks[0].0 > 0.20;
    if kick { n.kicks.rotate_right(1); n.kicks[0] = (0.0, v.max(0.55)); n.valley = v; n.turn += 1 }
    let loud = n.b.iter().sum::<f32>() / N as f32;
    let to = if fresh && loud > 0.02 { 1.0 } else { 0.0 };
    n.on += (to - n.on) * (1.0 - (-dt * if to > 0.5 { 5.0 } else { 1.6 }).exp());
    if to == 0.0 && n.on < 0.01 { n.on = 0.0 }
    n.t += dt * (0.7 + 2.6 * n.g[0] + 1.4 * n.g[1]);
    if style == 4 { SPARKS.with(|p| fly(&mut p.borrow_mut(), n, kick, dt)) }
}
/// Lanza chispas nuevas y mueve las que hay, con su gravedad.
fn fly(p: &mut Vec<Spark>, n: &Beat, kick: bool, dt: f32) {
    thread_local!(static SEED: Cell<u32> = const { Cell::new(0x9e37_79b9) });
    let rnd = || SEED.with(|s| { let mut x = s.get(); x ^= x << 13; x ^= x >> 17; x ^= x << 5; s.set(x); (x >> 8) as f32 / 16_777_216.0 });
    for s in p.iter_mut() { s.x += s.vx * dt; s.y += s.vy * dt; s.vy -= 300.0 * dt }
    p.retain(|s| s.y > -4.0);
    let mut add = |x: f32, v: f32, w: f32| if p.len() < 220 { p.push(Spark { x, y: 0.0, vx: w, vy: v, z: 0.8 + 1.1 * rnd(), tone: rnd() }) };
    // En cada golpe, surtidores por toda la barra; entre medias, un goteo con los medios y los agudos
    if kick { for _ in 0..9 { let x = rnd() * WIDE; for _ in 0..9 { let a = rnd() - 0.5; add(x + a * 10.0, 75.0 + 85.0 * rnd() * (0.5 + 0.5 * n.g[0]), a * 130.0) } } }
    let many = dt * n.on * (10.0 + 150.0 * n.g[1] + 110.0 * n.g[2]);
    for _ in 0..many as usize + (rnd() < many.fract()) as usize { let x = rnd() * WIDE; add(x, 50.0 + 85.0 * rnd(), (rnd() - 0.5) * 50.0) }
}

fn run(rx: Receiver<Option<String>>) {
    let mut want: Option<String> = None;
    loop {
        if want.is_none() { match rx.recv() { Ok(w) => want = w, Err(_) => return } }
        while let Ok(w) = rx.try_recv() { want = w }
        let Some(exe) = want.clone() else { continue };
        // Si la salida desaparece o cambia, se busca otra vez
        match hear(&exe, &rx) { Ok(Some(w)) => want = w, Ok(None) => {} Err(_) => match rx.recv_timeout(Duration::from_secs(2)) { Ok(w) => want = w, Err(RecvTimeoutError::Timeout) => {} Err(_) => return } }
    }
}
/// La salida donde más fuerte suena el programa: con un GoXLR cada uno va por la suya.
unsafe fn device(exe: &str) -> Result<IMMDevice> { unsafe {
    let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let mut best: Option<(f32, IMMDevice)> = None;
    if !exe.is_empty() { if let Ok(all) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) { for k in 0..all.GetCount().unwrap_or(0) {
        let Ok(d) = all.Item(k) else { continue };
        let Ok(e) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).and_then(|m| m.GetSessionEnumerator()) else { continue };
        for i in 0..e.GetCount().unwrap_or(0) {
            let Ok(s) = e.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            if !s.GetProcessId().is_ok_and(|p| p != 0 && crate::shell::pid_exe(p).to_lowercase() == exe) { continue }
            let v = s.cast::<IAudioMeterInformation>().and_then(|m| m.GetPeakValue()).unwrap_or(0.0) + if s.GetState().is_ok_and(|s| s == AudioSessionStateActive) { 0.001 } else { 0.0 };
            if best.as_ref().is_none_or(|b| v > b.0) { best = Some((v, d.clone())) }
        }
    } } }
    match best { Some(b) => Ok(b.1), None => en.GetDefaultAudioEndpoint(eRender, eMultimedia) }
} }
/// Escucha hasta que se pida otra cosa (`Some`) o convenga volver a buscar la salida (`None`).
fn hear(exe: &str, rx: &Receiver<Option<String>>) -> Result<Option<Option<String>>> { unsafe {
    let c: IAudioClient = device(exe)?.Activate(CLSCTX_ALL, None)?;
    let f = c.GetMixFormat()?;
    let w = *f;
    let (ch, rate, bits) = (w.nChannels.max(1) as usize, w.nSamplesPerSec as f32, w.wBitsPerSample);
    let ok = c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 1_000_000, 0, f, None);
    CoTaskMemFree(Some(f as _));
    ok?;
    if bits != 32 { return Err(Error::from(windows::Win32::Foundation::E_NOTIMPL)) }
    let cap: IAudioCaptureClient = c.GetService()?;
    c.Start()?;
    let mut buf = vec![0f32; LEN];
    let mut top = 0.12f32;
    let mut quiet = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(16)) { Ok(w) => { let _ = c.Stop(); return Ok(Some(w)) } Err(RecvTimeoutError::Timeout) => {} Err(_) => return Ok(Some(None)) }
        let mut got = false;
        while cap.GetNextPacketSize()? > 0 {
            let (mut p, mut n, mut fl) = (std::ptr::null_mut(), 0, 0);
            cap.GetBuffer(&mut p, &mut n, &mut fl, None, None)?;
            let n = n as usize;
            let silent = fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null();
            let keep = n.min(LEN);
            buf.drain(..keep);
            if silent { buf.resize(LEN, 0.0) } else { let s = std::slice::from_raw_parts(p as *const f32, n * ch); buf.extend(s.chunks_exact(ch).skip(n - keep).map(|c| c.iter().sum::<f32>() / ch as f32)) }
            cap.ReleaseBuffer(n as u32)?;
            got = true;
        }
        if !got { if quiet.elapsed() > Duration::from_secs(6) { let _ = c.Stop(); return Ok(None) } continue }
        let raw = bands(&buf, rate);
        let max = raw.iter().fold(0.0f32, |a, b| a.max(*b));
        if max > 0.004 { quiet = Instant::now() } else if quiet.elapsed() > Duration::from_secs(6) { let _ = c.Stop(); return Ok(None) }
        // El volumen no importa: todo se mide contra lo más fuerte de los últimos segundos
        top = (top * 0.997).max(max).max(0.02);
        let b = raw.map(|v| (v / top).clamp(0.0, 1.0).powf(0.8));
        if let Ok(mut l) = LAST.lock() { *l = (b, Some(Instant::now())) }
    }
} }

/// Fuerza de cada banda, de 40 Hz a 14 kHz en saltos iguales al oído.
fn bands(x: &[f32], rate: f32) -> [f32; N] {
    let n = x.len();
    let mut re: Vec<f32> = x.iter().enumerate().map(|(i, v)| v * (0.5 - 0.5 * (TAU * i as f32 / n as f32).cos())).collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let at = |k: usize| 40.0 * (350.0f32).powf(k as f32 / N as f32) * n as f32 / rate;
    std::array::from_fn(|k| {
        let (a, b) = (at(k), at(k + 1));
        let (i, j) = ((a as usize).max(1), (b.ceil() as usize).max(a as usize + 1).min(n / 2));
        let m = (i..j.max(i + 1)).map(|i| re[i].hypot(im[i])).fold(0.0f32, f32::max) * 4.0 / n as f32;
        // Los agudos llevan mucha menos energía: se compensan para que también bailen
        m * (1.0 + 5.0 * k as f32 / N as f32)
    })
}
/// Transformada rápida de Fourier; la longitud es potencia de dos.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1 } j |= b; if i < j { re.swap(i, j); im.swap(i, j) } }
    let mut len = 2;
    while len <= n {
        let (s, c) = (-TAU / len as f32).sin_cos();
        for i in (0..n).step_by(len) {
            let (mut wr, mut wi) = (1.0f32, 0.0f32);
            for k in i..i + len / 2 {
                let m = k + len / 2;
                let (xr, xi) = (re[m] * wr - im[m] * wi, re[m] * wi + im[m] * wr);
                (re[m], im[m]) = (re[k] - xr, im[k] - xi);
                re[k] += xr; im[k] += xi;
                (wr, wi) = (wr * c - wi * s, wr * s + wi * c);
            }
        }
        len <<= 1;
    }
}

// ───────────── Dibujar ─────────────
/// Ancho de la barra más larga, donde se reparten las chispas.
const WIDE: f32 = 1760.0;
/// Banda de una columna: el espectro va y vuelve a lo largo de la barra, con los graves juntos.
fn band(b: &[f32; N], x: f32, span: f32) -> f32 { let p = (x / span).rem_euclid(2.0); let p = if p > 1.0 { 2.0 - p } else { p } * (N - 1) as f32; let i = (p as usize).min(N - 2); b[i] + (b[i + 1] - b[i]) * (p - i as f32) }
/// Color de la carátula, vivo: los apagados se avivan para que se vean sobre la barra.
fn vivid(c: [f32; 3]) -> Col { let [h, s, _] = crate::walls::hsv_of(Col(c[0], c[1], c[2], 1.0)); if s < 0.10 { Col(0.86, 0.88, 0.92, 1.0) } else { hue(h, s.clamp(0.50, 0.85), 1.0) } }

/// El mismo color, con el tono corrido.
fn shift(c: Col, d: f32) -> Col { let [h, s, v] = crate::walls::hsv_of(c); if s < 0.10 { c } else { hue((h + d).rem_euclid(1.0), s, v) } }
pub fn draw(g: &Gfx, c: &Cfg, q: R, rad: f32, acc: Col) {
    let n = get();
    let big = ((q.h - 60.0) / 120.0).clamp(0.0, 1.0);
    let k = n.on * (1.0 - 0.55 * big) * (0.45 + 0.75 * c.beat_amt);
    if q.w < 6.0 || k < 0.005 { return }
    let col = match n.art { Some(a) if c.beat_art => vivid(a), _ => acc };
    // Los islotes comparten escena; todo nace del borde de la pantalla
    let h = q.h.min(40.0);
    let up = |v: f32| if c.top { q.y + v } else { q.y + q.h - v };
    let amp = 0.55 + 0.75 * c.beat_amt;
    let top = c.top;
    g.push(q, rad, 1.0, None);
    match c.beat {
        1 => {
            let s = 6.0;
            for i in (q.x / s).floor() as i32..=((q.x + q.w) / s).ceil() as i32 {
                let v = (band(&n.b, i as f32 * s, 168.0) * amp).min(1.15) * h * 0.72;
                let x = i as f32 * s;
                let t = 2.0 + v;
                let y = if c.top { q.y } else { q.y + q.h - t };
                // Un color liso y una punta más clara: un degradado por columna costaba diez veces más
                g.rect(r(x, y, 3.6, t), 1.8, col.a((0.40 * k).min(0.7)));
                g.rect(r(x, up(t) - if c.top { 2.4 } else { 0.0 }, 3.6, 2.4), 1.2, col.mix(Col(1.0, 1.0, 1.0, 1.0), 0.45).a((0.55 * k).min(0.8)));
            }
        }
        2 => {
            // Tres cordilleras, una por graves, medios y agudos: suben con su parte y corren hacia los lados
            for j in [2usize, 1, 0] {
                let f = j as f32;
                let (len, go) = ([0.021, 0.034, 0.055][j], [1.9, -2.6, 3.4][j]);
                let top = (3.0 + 40.0 * n.g[j] * [1.0, 0.82, 0.62][j] * amp).min(h * 1.05);
                let pts: Vec<(f32, f32)> = (0..=(q.w / 5.0) as i32 + 1).map(|i| { let x = q.x + i as f32 * 5.0; let w = 0.5 + 0.34 * (x * len + n.t * go).sin() + 0.16 * (x * len * 2.3 - n.t * go * 0.7 + f).sin(); (x, up(1.0 + top * (0.18 + 0.82 * w * w))) }).collect();
                let tint = shift(col, (f - 0.6) * 0.05).mix(Col(1.0, 1.0, 1.0, 1.0), 0.10 * f);
                let mut fill = pts.clone();
                fill.push((q.x + q.w + 5.0, up(-2.0))); fill.push((q.x, up(-2.0)));
                g.poly(&fill, tint.a(0.26 * k)); g.polyline(&pts, 1.7, tint.a((0.80 * k).min(0.95)));
            }
        }
        3 => {
            // Cada golpe sale del centro y recorre la barra hacia los dos lados
            let (b, mid) = (n.g[0] * amp, SPAN.with(|s| s.get()) / 2.0);
            g.grad(q, rad, (0.0, up(0.0)), (0.0, up((8.0 + 30.0 * b).min(q.h))), &[(0.0, col.a(((0.08 + 0.42 * b) * k).min(0.7))), (1.0, col.a(0.0))]);
            for (age, s) in n.kicks {
                let life = 1.0 - age / 0.85;
                if life <= 0.0 || s == 0.0 { continue }
                let (d, tail) = (age * 1300.0, 60.0 + age * 260.0);
                let v = s * life.powf(0.7) * k;
                let lit = col.mix(Col(1.0, 1.0, 1.0, 1.0), 0.35 * life);
                for side in [-1.0, 1.0] {
                    let (a, z) = (mid + side * (d - tail), mid + side * (d + 16.0));
                    if a.max(z) < q.x || a.min(z) > q.x + q.w { continue }
                    g.grad(r(a.min(z), q.y, (z - a).abs(), q.h), 0.0, (a, 0.0), (z, 0.0), &[(0.0, col.a(0.0)), (0.80, lit.a((0.85 * v).min(0.9))), (1.0, col.a(0.0))]);
                }
            }
            g.grad_stroke(q.inset(0.9), rad - 0.9, 1.8, (0.0, up(0.0)), (0.0, up(h)), &[(0.0, col.a(((0.18 + 0.75 * b) * k).min(1.0))), (1.0, col.a(((0.04 + 0.35 * b) * k).min(1.0)))]);
        }
        4 => {
            g.grad(q, rad, (0.0, up(0.0)), (0.0, up(8.0 + 14.0 * n.g[0])), &[(0.0, col.a((0.12 + 0.50 * n.g[0]) * k)), (1.0, col.a(0.0))]);
            SPARKS.with(|p| for s in p.borrow().iter().filter(|s| s.x > q.x - 4.0 && s.x < q.x + q.w + 4.0) {
                let c = shift(col, (s.tone - 0.5) * 0.10).mix(Col(1.0, 1.0, 1.0, 1.0), 0.15 + 0.45 * s.tone);
                // Con estela: se ve hacia dónde va
                g.hair((s.x - s.vx * 0.035, up(s.y - s.vy * 0.035)), (s.x, up(s.y)), s.z * 1.1, c.a((0.45 * k).min(0.7)));
                g.disc(s.x, up(s.y), s.z, c.a((1.1 * k).min(1.0)));
            });
        }
        _ => {
            // Pista de baile: cada panel sigue a graves, medios o agudos y en cada golpe cambia de color y de compañero
            let s = 44.0;
            let mix = (n.kicks[0].0 / 0.10).min(1.0);
            for i in (q.x / s).floor() as i32..=((q.x + q.w) / s).ceil() as i32 {
                for (turn, w) in [(n.turn - 1, 1.0 - mix), (n.turn, mix)] {
                    if w <= 0.0 { continue }
                    let a = hash(i * 7 + 3, turn);
                    let v = (n.g[(hash(i, turn * 5 + 1) * 3.0) as usize % 3] * amp * (0.30 + 0.85 * a)).min(1.0) * w;
                    if v < 0.02 { continue }
                    let c = shift(col, (hash(turn, i * 3 + 11) - 0.5) * 0.34);
                    let b = r(i as f32 * s + 1.5, q.y, s - 3.0, q.h);
                    g.rect(b, 5.0, c.a((0.34 * v * k).min(0.6)));
                    let t = h * (0.25 + 0.65 * v);
                    g.rect(r(b.x, if top { q.y } else { q.y + q.h - t }, b.w, t), 5.0, c.mix(Col(1.0, 1.0, 1.0, 1.0), 0.15).a((0.50 * v * k).min(0.75)));
                }
            }
        }
    }
    g.pop();
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(f: f32) -> usize { let x: Vec<f32> = (0..LEN).map(|i| (TAU * f * i as f32 / 48000.0).sin() * 0.5).collect(); let b = bands(&x, 48000.0); (0..N).max_by(|a, b2| b[*a].total_cmp(&b[*b2])).unwrap() }
    #[test] fn cada_tono_en_su_banda() {
        assert!(tone(60.0) <= 3, "{}", tone(60.0));
        assert!((8..=13).contains(&tone(500.0)), "{}", tone(500.0));
        assert!(tone(8000.0) >= 20, "{}", tone(8000.0));
        assert!(bands(&vec![0.0; LEN], 48000.0).iter().all(|v| *v == 0.0));
    }
    #[test] fn cuenta_los_golpes() {
        // Ocho segundos a 120 por minuto: dieciséis golpes, uno arriba o abajo
        let mut n = Beat::default();
        for f in 0..500 { let t = (f as f32 * 0.032).fract(); let mut b = [0.2; N]; for v in &mut b[..5] { *v = 0.2 + 0.7 * (-t * 7.0).exp() } advance(&mut n, &b, true, 0.016, 0); }
        assert!((15..=17).contains(&n.turn), "{}", n.turn);
        // Un sonido plano no es un ritmo
        let mut n = Beat::default();
        for _ in 0..500 { advance(&mut n, &[0.5; N], true, 0.016, 0); }
        assert!(n.turn <= 1, "{}", n.turn);
    }
    #[test] fn sin_musica_se_apaga() {
        *LAST.lock().unwrap() = ([0.8; N], Some(Instant::now()));
        for _ in 0..60 { step(0.016, true, 4, [0.0; 3]); }
        assert!(get().on > 0.9 && get().b[3] > 0.7);
        for _ in 0..400 { step(0.016, false, 4, [0.0; 3]); }
        assert!(get().on == 0.0 && get().b[3] < 0.01);
    }
    /// Escucha de verdad la salida predeterminada un par de segundos: cargo test se_oye -- --ignored --nocapture
    #[test] #[ignore] fn se_oye() {
        let (t, r) = channel();
        let j = std::thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); hear("", &r).map(|w| w.is_some()) });
        std::thread::sleep(Duration::from_millis(1500));
        let l = *LAST.lock().unwrap();
        let _ = t.send(None);
        println!("{:?} {:?}", j.join().unwrap(), l.0.map(|v| (v * 100.0) as i32));
    }
    /// Apunta ocho segundos de espectro (solo la fuerza de cada banda) para ensayar los efectos: PISTA=fichero
    #[test] #[ignore] fn apunta() {
        let (t, r) = channel();
        let j = std::thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let exe = std::env::var("DE").unwrap_or_default(); hear(&exe, &r).map(|w| w.is_some()) });
        std::thread::sleep(Duration::from_millis(600));
        let mut o = String::new();
        for _ in 0..500 { std::thread::sleep(Duration::from_millis(16)); let l = LAST.lock().unwrap().0; o += &(l.iter().map(|v| format!("{v:.3}")).collect::<Vec<_>>().join(" ") + "\n") }
        let _ = t.send(None); let _ = j.join();
        std::fs::write(std::env::var("PISTA").unwrap(), o).unwrap();
    }
}
