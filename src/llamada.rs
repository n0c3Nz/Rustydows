//! La isla de la llamada: aparece sola al entrar en una de Discord. Sin configurar nada sabe si hay llamada, cuánto dura,
//! los niveles y el volumen, y puede cortar el micro y el sonido desde Windows. Conectada con Discord, además, quién está.
use crate::bus::{post, Msg};
use crate::discord::{Canal, Link, Mensaje, Persona, Sala};
use crate::gfx::*;
use crate::icons as ic;
use crate::shell;
use crate::state::*;
use crate::ui::*;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

/// Lo que se sabe por el sonido: volumen, y nivel propio y de los demás.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eco { pub vol: f32, pub me: f32, pub them: f32 }
#[derive(Clone, Debug)]
pub struct Call { pub since: Instant, pub mic_off: bool, pub deaf: bool, pub eco: Eco, pub heard: bool, pub sala: Option<Sala> }
impl Call { pub fn new() -> Call { Call { since: Instant::now(), mic_off: false, deaf: false, eco: Eco { vol: 1.0, ..Default::default() }, heard: false, sala: None } } }
pub enum Cmd { Mic(bool), Deaf(bool), Vol(f32), Fast(bool), Bye(Sender<()>) }

/// ¿Es Discord o uno de sus clientes?
pub fn is(exe: &str) -> bool {
    let n = exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    // Las pruebas nunca tocan el Discord de verdad
    #[cfg(debug_assertions)] return std::env::var("RUSTY_LLAMADA").is_ok_and(|v| v.split(',').any(|v| n == v));
    #[cfg(not(debug_assertions))] matches!(n.as_str(), "discord.exe" | "discordptb.exe" | "discordcanary.exe" | "discorddevelopment.exe" | "vesktop.exe")
}
pub fn window(st: &State) -> Option<isize> { st.apps.iter().filter(|a| is(&a.exe)).flat_map(|a| a.wins.first()).next().map(|w| w.0) }

static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
pub fn send(c: Cmd) { if let Some(t) = TX.get() { if let Ok(t) = t.lock() { let _ = t.send(c); } } }
/// Antes de cerrar: Windows recuerda el silencio de cada app, así que no se puede dejar puesto.
pub fn bye() { if TX.get().is_some() { let (t, r) = channel(); send(Cmd::Bye(t)); let _ = r.recv_timeout(Duration::from_millis(900)); } }
pub fn start() { let (t, r) = channel(); if TX.set(Mutex::new(t)).is_ok() { crate::bus::com_thread("llamada", false, move || run(r)) } }

const FLAG: &str = "silencios.json";
struct Ear { en: IMMDeviceEnumerator, mic: Vec<IAudioSessionControl2>, out: Vec<IAudioSessionControl2>, want: [bool; 2], left: bool }
fn active(v: &[IAudioSessionControl2]) -> bool { v.iter().any(|s| unsafe { s.GetState() }.is_ok_and(|s| s == AudioSessionStateActive)) }
fn level(v: &[IAudioSessionControl2]) -> f32 { v.iter().filter_map(|s| unsafe { s.cast::<IAudioMeterInformation>().ok()?.GetPeakValue().ok() }).fold(0.0, f32::max) }
impl Ear {
    /// Sin llamada basta con los micrófonos: preguntar a todas las salidas cuesta el doble.
    fn look(&mut self, all: bool) {
        let is = |p| is(&shell::pid_exe(p));
        self.mic = crate::audio::sessions(&self.en, eCapture, is);
        self.out = if all { crate::audio::sessions(&self.en, eRender, is) } else { vec![] };
    }
    /// Deja cada silencio como toca. Apunta en disco si queda alguno puesto, por si la barra se cierra de golpe.
    fn apply(&mut self) {
        let w = self.want;
        if w.contains(&true) && !self.left { self.left = true; save(FLAG, &true) }
        let mut all = true;
        for (v, m) in [(&self.mic, w[0]), (&self.out, w[1])] {
            all &= !v.is_empty();
            for s in v { unsafe { if let Ok(x) = s.cast::<ISimpleAudioVolume>() { if x.GetMute().is_ok_and(|n| n.as_bool() != m) { let _ = x.SetMute(m, std::ptr::null()); } } } }
        }
        if !w.contains(&true) && self.left && all { self.left = false; save(FLAG, &false) }
    }
}
fn run(r: Receiver<Cmd>) {
    let Ok(en) = (unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) }) else { return };
    let mut e = Ear { en, mic: vec![], out: vec![], want: [false; 2], left: crate::state::load(FLAG).unwrap_or(false) };
    let (mut on, mut fast) = (false, false);
    let (mut seen, mut quiet, mut looked): (Option<Instant>, Option<Instant>, Instant) = (None, None, Instant::now());
    let mut last = Eco::default();
    e.look(true);
    loop {
        // Micro abierto un momento seguido: hay llamada. Se da por acabada cuando ya no escucha ni suena
        let (mic, out) = (active(&e.mic), active(&e.out));
        if mic { quiet = None; let t = *seen.get_or_insert_with(Instant::now); if !on && t.elapsed().as_millis() > 1200 { on = true; last = Eco { vol: -1.0, ..Default::default() } } }
        else { seen = None; if on && (!out || quiet.is_some_and(|q| q.elapsed().as_secs() > 45)) { if quiet.get_or_insert_with(Instant::now).elapsed().as_secs() >= 4 { on = false; quiet = None; e.want = [false; 2]; post(Msg::Eco(None)) } } else if on { quiet.get_or_insert_with(Instant::now); } }
        // Un silencio que se quedó puesto se quita en cuanto aparece la sesión; durante la llamada, las sesiones nuevas lo heredan
        if on || e.left { e.apply() }
        if on {
            let vol = e.out.iter().filter_map(|s| unsafe { s.cast::<ISimpleAudioVolume>().ok()?.GetMasterVolume().ok() }).next().unwrap_or(1.0);
            let q = |v: f32| if fast { (v * 50.0).round() / 50.0 } else { ((v > 0.02) as u8) as f32 };
            let n = Eco { vol, me: if e.want[0] { 0.0 } else { q(level(&e.mic)) }, them: q(level(&e.out)) };
            if n != last { last = n; post(Msg::Eco(Some(n))) }
        }
        let wait = if on { if fast { 60 } else { 250 } } else if seen.is_some() { 300 } else { 3000 };
        match r.recv_timeout(Duration::from_millis(wait)) {
            Ok(Cmd::Mic(v)) => { e.want[0] = v; e.apply() }
            Ok(Cmd::Deaf(v)) => { e.want[1] = v; e.apply() }
            Ok(Cmd::Vol(v)) => for s in &e.out { unsafe { if let Ok(x) = s.cast::<ISimpleAudioVolume>() { let _ = x.SetMasterVolume(v.clamp(0.0, 1.0), std::ptr::null()); } } },
            Ok(Cmd::Fast(v)) => fast = v,
            Ok(Cmd::Bye(t)) => { e.want = [false; 2]; if e.left { e.look(true); e.apply() } let _ = t.send(()); return }
            Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
        if looked.elapsed().as_millis() > if on { 2000 } else { 2900 } { looked = Instant::now(); e.look(on || e.left || seen.is_some()) }
    }
}

/// Pruebas: hace como que hay una llamada (abre el micro sin guardar nada y suena en silencio) y dice si la han silenciado.
#[cfg(debug_assertions)]
pub fn fake() { unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let go = |way| -> windows::core::Result<(IAudioClient, ISimpleAudioVolume, Option<IAudioRenderClient>, Option<IAudioCaptureClient>)> {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let c: IAudioClient = en.GetDefaultAudioEndpoint(way, eConsole)?.Activate(CLSCTX_ALL, None)?;
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 2_000_000, 0, c.GetMixFormat()?, None)?;
        c.Start()?;
        Ok((c.clone(), c.GetService()?, c.GetService().ok(), c.GetService().ok()))
    };
    let (Ok(m), Ok(o)) = (go(eCapture), go(eRender)) else { return println!("sin sonido") };
    let t = Instant::now();
    let mut last = (false, false, -1.0);
    while t.elapsed().as_secs() < 26 {
        if let (Some(r), Ok(n)) = (&o.2, o.0.GetBufferSize()) { let k = n - o.0.GetCurrentPadding().unwrap_or(n); if k > 0 && r.GetBuffer(k).is_ok() { let _ = r.ReleaseBuffer(k, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32); } }
        if let Some(c) = &m.3 { let (mut p, mut n, mut f) = (std::ptr::null_mut(), 0, 0); while c.GetBuffer(&mut p, &mut n, &mut f, None, None).is_ok() && n > 0 { let _ = c.ReleaseBuffer(n); } }
        let now = (m.1.GetMute().is_ok_and(|x| x.as_bool()), o.1.GetMute().is_ok_and(|x| x.as_bool()), o.1.GetMasterVolume().unwrap_or(0.0));
        if now != last { last = now; println!("{:>5} ms  micro silenciado {}  sonido silenciado {}  volumen {:.2}", t.elapsed().as_millis(), now.0, now.1, now.2) }
        std::thread::sleep(Duration::from_millis(30));
    }
} }

// ───────────── Dibujo ─────────────
pub fn time(c: &Call) -> String { let s = c.since.elapsed().as_secs(); if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
const PIC: f32 = 24.0;
fn linked(st: &State) -> bool { matches!(st.link, Link::On(_)) && st.call.as_ref().is_some_and(|c| c.sala.is_some()) }
fn faces(st: &State) -> Vec<&Persona> { let mut v: Vec<&Persona> = st.call.as_ref().and_then(|c| c.sala.as_ref()).map(|s| s.people.iter().filter(|p| !p.me).collect()).unwrap_or_default(); v.sort_by_key(|p| !p.talking); v.truncate(4); v }
pub fn pill_w(g: &Gfx, st: &State) -> f32 {
    let Some(c) = &st.call else { return BAR };
    34.0 + g.measure(&time(c).replace(|c: char| c.is_ascii_digit(), "0"), 14.0, 600) + 10.0 + faces(st).len() as f32 * (PIC - 5.0) + if faces(st).is_empty() { 0.0 } else { 11.0 } + 34.0
}
/// Un color fijo por persona.
fn hue_of(id: &str) -> Col { hue((id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) as f64 * 0.618_033_988_7 % 1.0) as f32, 0.58, 0.66) }
fn face(u: &Ui, p: &Persona, cx: f32, cy: f32, d: f32) {
    if !u.photo(&p.pic, cx, cy, d) {
        u.g.disc(cx, cy, d / 2.0, hue_of(&p.id));
        let s: String = p.name.chars().find(|c| c.is_alphanumeric()).unwrap_or('?').to_uppercase().collect();
        u.g.text(&s, r(cx - d, cy - d, d * 2.0, d * 2.0), d * 0.46, 600, WHITE, 1);
    }
    if p.talking { u.g.circle(cx, cy, d / 2.0 + 1.0, 2.0, GREEN) }
}
pub fn pill(u: &mut Ui, w: f32) {
    let (g, st) = (u.g, u.st);
    let cy = BAR / 2.0;
    let on = u.hit(r(0.0, 0.0, w, BAR), A::Open(P::Call));
    let Some(c) = &st.call else { return g.icon(ic::PHONE, BAR / 2.0, cy, 16.0, WHITE) };
    let loud = c.eco.them > 0.02 || c.eco.me > 0.02;
    g.icon(ic::PHONE, 20.0, cy, 15.0, if loud { GREEN } else { GREEN.a(0.7 + 0.3 * on) });
    let t = time(c);
    let tw = g.measure(&t.replace(|c: char| c.is_ascii_digit(), "0"), 14.0, 600);
    g.text(&t, r(34.0, 0.0, tw + 4.0, BAR), 14.0, 600, WHITE, 0);
    let mut x = 34.0 + tw + 10.0 + PIC / 2.0;
    for p in faces(st) { face(u, p, x, cy, PIC - 4.0); x += PIC - 5.0 }
    let h = u.hit(r(w - 36.0, 0.0, 34.0, BAR), A::CallMic);
    let off = c.mic_off;
    g.disc(w - 20.0, cy, 14.0, if off { RED.a(0.24 + 0.12 * h) } else { wa(0.08 + 0.10 * h) });
    g.icon(if off { ic::MIC_OFF } else { ic::MIC }, w - 20.0, cy, 15.0, if off { RED } else { WHITE });
}

const W: f32 = 380.0;
/// Alto máximo de la lista de canales, y alto del chat.
const LIST: f32 = 336.0;
const CHAT: f32 = 240.0;
const ROW: f32 = 46.0;
/// Alto de un canal sin contar a quien tiene debajo: con gente dentro lleva una segunda línea con sus nombres.
fn canal_h(c: &Canal, mine: bool, people: usize) -> f32 { if mine { 44.0 + people as f32 * ROW } else if c.people.is_empty() { 44.0 } else { 56.0 } }
/// Los canales del servidor; mientras no se sepan, solo aquel en el que se está.
fn canales(s: &Sala) -> Vec<Canal> { if s.canales.iter().any(|c| c.id == s.id) { s.canales.clone() } else { vec![Canal { id: s.id.clone(), name: s.name.clone(), ..Default::default() }] } }
fn list_h(s: &Sala) -> f32 { canales(s).iter().map(|c| canal_h(c, c.id == s.id, s.people.len())).sum() }
fn body(s: &Sala) -> f32 { if s.direct { s.people.len().clamp(1, 5) as f32 * ROW + 8.0 + CHAT + 56.0 } else { list_h(s).min(LIST) + 10.0 } }
pub fn size(st: &State) -> (f32, f32) {
    let Some(c) = &st.call else { return (W, 150.0) };
    (W, 62.0 + match c.sala.as_ref().filter(|_| linked(st)) { Some(s) => body(s), None => 64.0 } + 58.0 + 84.0 + if linked(st) { 0.0 } else { 62.0 })
}
/// Una persona de la llamada: foto, nombre, y su volumen y silencio si no eres tú.
fn someone(u: &mut Ui, p: &Persona, k: usize, q: R) {
    let g = u.g;
    face(u, p, q.x + 24.0, q.cy(), 28.0);
    let nw = if p.me { q.w - 100.0 } else { 118.0 };
    g.text(&if p.me { format!("{} (tú)", p.name) } else { p.name.clone() }, r(q.x + 48.0, q.y, nw, q.h), 13.5, 600, if p.hushed { DIM } else { WHITE }, 0);
    let mut ix = q.x + 48.0 + nw + 10.0;
    if p.deaf { g.icon(ic::VOLUME_X, ix, q.cy(), 14.0, RED) } else if p.mic_off { g.icon(ic::MIC_OFF, ix, q.cy(), 14.0, RED) }
    ix += 16.0;
    if !p.me {
        u.thin_slider(r(ix, q.cy() - 2.5, q.x + q.w - 44.0 - ix, 5.0), p.vol / 200.0, if p.hushed { DIM } else { WHITE }, A::CallVol(k as u8));
        u.ghost(q.x + q.w - 22.0, q.cy(), 15.0, if p.hushed { ic::VOLUME_X } else { ic::VOLUME_2 }, if p.hushed { RED } else { DIM }, A::CallHush(k as u8));
    }
}
/// Los canales de voz del servidor: el tuyo con su gente y sus volúmenes, y los demás para cambiarse con un clic.
fn rooms(u: &mut Ui, s: &Sala, area: R) {
    let g = u.g;
    let dy = u.scroll(P::Call, area, list_h(s));
    let mut y = area.y - dy;
    for (k, c) in canales(s).iter().enumerate() {
        let mine = c.id == s.id;
        let q = r(area.x, y, area.w, canal_h(c, mine, s.people.len()) - 4.0);
        y += q.h + 4.0;
        if q.y + q.h < area.y || q.y > area.y + area.h { continue }
        if mine {
            u.card(q);
            g.icon(ic::VOLUME_2, q.x + 22.0, q.y + 20.0, 15.0, GREEN);
            g.text(&c.name, r(q.x + 42.0, q.y, q.w - 110.0, 40.0), 13.5, 600, GREEN, 0);
            if c.limit > 0 { g.text(&format!("{}/{}", s.people.len(), c.limit), r(q.x + q.w - 62.0, q.y, 48.0, 40.0), 12.0, 600, DIM, 2) }
            for (n, p) in s.people.iter().enumerate() { someone(u, p, n, r(q.x, q.y + 38.0 + n as f32 * ROW, q.w, 42.0)) }
            continue
        }
        let full = c.limit > 0 && c.people.len() >= c.limit as usize;
        let hv = u.hit(q, A::CallGo(k as u8));
        g.rect(q, 16.0, wa(0.07 * hv));
        let col = if full { DIM } else { WHITE.a(0.72 + 0.28 * hv) };
        let some = !c.people.is_empty();
        let shown = c.people.len().min(4);
        let side = if some { 22.0 + 17.0 * shown as f32 } else { 14.0 } + if c.limit > 0 { 40.0 } else { 0.0 };
        let side = side.max(74.0 * hv);
        g.icon(if full { ic::LOCK } else { ic::VOLUME_2 }, q.x + 22.0, q.cy(), 15.0, if full { DIM } else { DIM.mix(WHITE, hv) });
        g.text(&c.name, r(q.x + 42.0, if some { q.y + 6.0 } else { q.y }, q.w - 48.0 - side, if some { 22.0 } else { q.h }), 13.5, 600, col, 0);
        if some { g.text(&c.people.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "), r(q.x + 42.0, q.y + 26.0, q.w - 48.0 - side, 18.0), 12.0, 500, DIM, 0) }
        // Al pasar por encima, lo que pasará al pulsar ocupa el sitio de las fotos
        if hv > 0.5 { g.text(if full { "Lleno" } else { "Entrar" }, r(q.x + q.w - 84.0, q.y, 70.0, q.h), 12.5, 600, if full { DIM } else { GREEN }, 2); continue }
        let mut x = q.x + q.w - 14.0;
        if c.limit > 0 { g.text(&format!("{}/{}", c.people.len(), c.limit), r(x - 40.0, q.y, 40.0, q.h), 12.0, 600, DIM, 2); x -= 44.0 }
        for p in c.people.iter().take(shown).rev() { face(u, p, x - 11.0, q.cy(), 22.0); x -= 17.0 }
    }
    u.scroll_end();
    rail(g, area, list_h(s), dy, 5.0)
}
/// La rayita que dice que hay más por encima o por debajo.
fn rail(g: &Gfx, q: R, all: f32, dy: f32, out: f32) { if all > q.h + 1.0 { let h = (q.h * q.h / all).max(24.0); g.rect(r(q.x + q.w - 3.0 + out, q.y + (q.h - h) * dy / (all - q.h), 3.0, h), 1.5, wa(0.22)) } }
/// Si se junta con el anterior por ser de la misma persona y seguido.
fn joined(a: Option<&Mensaje>, b: &Mensaje) -> bool { a.is_some_and(|a| a.who == b.who && b.when().saturating_sub(a.when()) < 300) }
fn chat(u: &mut Ui, s: &Sala, q: R) {
    let g = u.g;
    u.card(q);
    let st = u.st;
    let Some(v) = &s.chat else {
        g.icon(ic::MESSAGE_SQUARE, q.cx(), q.y + 50.0, 24.0, DIM);
        g.text("El chat de esta llamada, aquí", r(q.x, q.y + 74.0, q.w, 22.0), 14.0, 600, WHITE, 1);
        let t = if st.chat.wait { "Acepta el permiso en la ventana de Discord" } else if !st.chat.note.is_empty() { st.chat.note.as_str() } else { "Discord te pedirá permiso una vez" };
        g.text(t, r(q.x + 10.0, q.y + 96.0, q.w - 20.0, 20.0), 12.5, 500, if !st.chat.wait && !st.chat.note.is_empty() { ORANGE } else { DIM }, 1);
        if !st.chat.wait { u.label_btn(r(q.cx() - 80.0, q.y + 132.0, 160.0, 36.0), "Dar permiso", A::CallChat) }
        return
    };
    if v.is_empty() { return g.text("Todavía no hay mensajes", q, 12.5, 500, DIM, 1) }
    let tw = q.w - 62.0;
    let hs: Vec<(bool, f32, f32)> = v.iter().enumerate().map(|(k, m)| { let j = joined(k.checked_sub(1).map(|k| &v[k]), m); let t = if m.text.is_empty() { 0.0 } else { g.para_h(&m.text, tw, 13.0, 500) }; (j, t, t + if m.file.is_empty() { 0.0 } else { 20.0 } + if j { 3.0 } else { 29.0 }) }).collect();
    let area = q.inset(6.0);
    let all = hs.iter().map(|h| h.2).sum::<f32>() + 8.0;
    // Se queda abajo del todo, donde llegan los nuevos, salvo que se haya subido a leer
    { let e = u.i.scroll.entry(P::Call).or_default(); let (was, now) = (e.2, (all - area.h).max(0.0)); if e.0 >= was - 2.0 && now != was { e.0 = now; if was == 0.0 { e.1 = now } } }
    let dy = u.scroll(P::Call, area, all);
    let mut y = area.y - dy;
    for (m, (j, t, h)) in v.iter().zip(hs) {
        let y0 = y; y += h;
        if y < area.y || y0 > area.y + area.h { continue }
        let mut ty = y0 + 3.0;
        if !j {
            ty += 26.0;
            face(u, &Persona { id: m.who.clone(), name: m.name.clone(), pic: m.pic.clone(), ..Default::default() }, area.x + 20.0, y0 + 24.0, 28.0);
            let nw = g.measure(&m.name, 12.5, 600).min(tw - 60.0);
            g.text(&m.name, r(area.x + 42.0, y0 + 10.0, nw + 2.0, 18.0), 12.5, 600, if m.me { u.acc.mix(WHITE, 0.35) } else { WHITE }, 0);
            g.text(&hour(m.when()), r(area.x + 50.0 + nw, y0 + 10.0, 60.0, 18.0), 11.0, 500, DIM, 0);
        }
        if t > 0.0 { g.para(&m.text, area.x + 42.0, ty, tw, 13.0, 500, wa(0.90)); }
        if !m.file.is_empty() { let fy = ty + t + 10.0; g.icon(if [".png", ".jpg", ".jpeg", ".gif", ".webp"].iter().any(|e| m.file.to_lowercase().contains(e)) { ic::IMAGE } else { ic::FILE_TEXT }, area.x + 49.0, fy, 13.0, DIM); g.text(&m.file, r(area.x + 62.0, fy - 9.0, tw - 22.0, 18.0), 12.0, 500, DIM, 0) }
    }
    u.scroll_end();
    rail(g, area, all, dy, 0.0)
}
/// Hora local de un instante en segundos desde 1970.
fn hour(s: u64) -> String { unsafe {
    use windows::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::*};
    let t = (s + 11_644_473_600) * 10_000_000;
    let (f, mut u, mut l) = (FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, SYSTEMTIME::default(), SYSTEMTIME::default());
    if FileTimeToSystemTime(&f, &mut u).is_ok() && SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_ok() { format!("{}:{:02}", l.wHour, l.wMinute) } else { String::new() }
} }
pub fn panel(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    let iw = w - 2.0 * panels_pad();
    let x = panels_pad();
    let Some(c) = &st.call else { g.icon(ic::PHONE, w / 2.0, 52.0, 26.0, DIM); g.text("No hay ninguna llamada", r(0.0, 76.0, w, 22.0), 14.0, 600, WHITE, 1); g.text("Al entrar en una de Discord aparece aquí", r(0.0, 98.0, w, 20.0), 12.5, 400, DIM, 1); return };
    let sala = c.sala.as_ref().filter(|_| linked(st));
    let on = sala.is_some();
    // Una llamada directa no tiene nombre: el de quien está al otro lado
    let title = match sala { Some(s) if !s.server.is_empty() => s.server.clone(), Some(s) if !s.name.is_empty() => s.name.clone(), Some(s) => s.people.iter().filter(|p| !p.me).map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "), None => String::new() };
    let title = if title.is_empty() { "En llamada".to_string() } else { title };
    g.disc(34.0, 31.0, 15.0, GREEN.a(0.18));
    g.icon(ic::PHONE, 34.0, 31.0, 15.0, GREEN);
    g.text(&title, r(58.0, 12.0, w - 150.0, 21.0), 15.0, 600, WHITE, 0);
    let who = match sala { Some(s) if s.people.len() == 1 => "Solo tú, de momento".to_string(), Some(s) => format!("{} personas", s.people.len()), None => "Discord".into() };
    g.text(&match sala { Some(s) if !s.server.is_empty() => format!("{} · {}", s.name, who.to_lowercase()), _ => who }, r(58.0, 32.0, w - 150.0, 18.0), 12.0, 500, DIM, 0);
    g.text(&time(c), r(w - 110.0, 0.0, 90.0, 62.0), 15.0, 600, WHITE, 2);
    let mut y = 62.0;
    match sala {
        Some(s) if s.direct => {
            // Primero los demás: a uno mismo ya lo dicen los botones
            let mut v: Vec<(usize, &Persona)> = s.people.iter().enumerate().collect(); v.sort_by_key(|p| p.1.me);
            for (n, (k, p)) in v.into_iter().take(5).enumerate() { let q = r(x, y + n as f32 * ROW, iw, 42.0); u.card(q); someone(u, p, k, q) }
            y += s.people.len().clamp(1, 5) as f32 * ROW;
            chat(u, s, r(x, y, iw, CHAT));
            let q = r(x, y + CHAT + 6.0, iw, 42.0);
            g.rect(q, 21.0, wa(CARD));
            if s.chat.is_some() {
                if st.focus == Some(Field::Dm) { g.stroke(q.inset(0.75), 20.0, 1.5, u.acc.a(0.8)) }
                u.field(r(q.x + 16.0, q.y, q.w - 62.0, q.h), Field::Dm, "Escribe un mensaje", 13.5, 500);
                let ok = !st.dm_ed.text.trim().is_empty() && !st.chat.busy();
                let hv = if ok { u.hit(r(q.x + q.w - 38.0, q.cy() - 17.0, 34.0, 34.0), A::CallSay) } else { 0.0 };
                g.disc(q.x + q.w - 21.0, q.cy(), 15.0, if ok { u.acc.mix(WHITE, 0.2 * hv) } else { wa(0.08) });
                g.icon(ic::ARROW_UP, q.x + q.w - 21.0, q.cy(), 16.0, if !ok { DIM } else if u.acc.luma() > 0.45 { INK } else { WHITE });
            } else { g.text("Escribe un mensaje", r(q.x + 16.0, q.y, q.w - 32.0, q.h), 13.5, 500, DIM.a(0.4), 0) }
            // Lo que ha pasado con el último mensaje, sobre el chat
            if s.chat.is_some() && !st.chat.note.is_empty() { let n = r(x + 8.0, y + CHAT - 34.0, iw - 16.0, 28.0); g.rect(n, 14.0, Col(0.16, 0.12, 0.08, 1.0)); g.text(&st.chat.note, n.inset(4.0), 12.0, 600, ORANGE, 1) }
            y += CHAT + 64.0;
        }
        Some(s) => { let h = list_h(s).min(LIST); rooms(u, s, r(x, y, iw, h)); y += h + 10.0 }
        None => {
            for (k, (n, v, off)) in [("Tú", c.eco.me, c.mic_off), ("Ellos", c.eco.them, c.deaf)].into_iter().enumerate() {
                let q = r(x + k as f32 * (iw + 8.0) / 2.0, y, (iw - 8.0) / 2.0, 52.0);
                u.card(q);
                g.text(n, r(q.x + 14.0, q.y, 50.0, q.h), 13.0, 600, WHITE, 0);
                let b = r(q.x + 62.0, q.cy() - 3.0, q.w - 78.0, 6.0);
                g.rect(b, 3.0, wa(0.14));
                if off { g.text("en silencio", r(b.x, q.y + 28.0, b.w, 18.0), 11.0, 500, RED, 0) } else if v > 0.01 { g.rect(r(b.x, b.y, (b.w * v.powf(0.6)).clamp(6.0, b.w), b.h), 3.0, GREEN) }
            }
            y += 64.0;
        }
    }
    let q = r(x, y, iw, 48.0);
    u.card(q);
    g.icon(ic::VOLUME_2, q.x + 24.0, q.cy(), 16.0, WHITE);
    u.thin_slider(r(q.x + 46.0, q.cy() - 3.0, q.w - 104.0, 6.0), c.eco.vol, WHITE, A::CallAll);
    g.text(&format!("{}", (c.eco.vol * 100.0).round()), r(q.x + q.w - 50.0, q.y, 34.0, q.h), 13.0, 600, WHITE, 2);
    y += 58.0;
    let mut b: Vec<(&'static [&'static str], &str, A, Option<Col>)> = vec![(if c.mic_off { ic::MIC_OFF } else { ic::MIC }, if c.mic_off { "Activar" } else { "Silenciarme" }, A::CallMic, c.mic_off.then_some(RED)), (if c.deaf { ic::VOLUME_X } else { ic::HEADPHONES }, if c.deaf { "Oír" } else { "No oír" }, A::CallDeaf, c.deaf.then_some(RED)), (ic::EXPAND, "Ir a Discord", A::CallSee, None)];
    if on { b.push((ic::PHONE, "Colgar", A::CallHang, Some(RED))) }
    let bw = (iw - 8.0 * (b.len() - 1) as f32) / b.len() as f32;
    for (k, (i, s, a, col)) in b.into_iter().enumerate() {
        let q = r(x + k as f32 * (bw + 8.0), y, bw, 72.0);
        let hv = u.hit(q, a);
        g.rect(q, 16.0, match col { Some(c) => c.a(0.20 + 0.10 * hv), None => wa(CARD + 0.07 * hv) });
        g.icon(i, q.cx(), q.y + 27.0, 20.0, col.unwrap_or(WHITE));
        g.text(s, r(q.x, q.y + 44.0, q.w, 20.0), 12.0, 600, WHITE, 1);
    }
    if !on {
        let q = r(x, h - 62.0, iw, 50.0);
        let ask = !matches!(st.link, Link::Wait | Link::Ask | Link::On(_));
        u.btn(q, 16.0, CARD, A::Open(P::CallLink));
        g.text(match &st.link { Link::Wait | Link::Ask => "Conectando con Discord…", Link::On(_) => "Discord conectado: esperando la sala", _ => "Conectar con Discord" }, r(q.x + 16.0, q.y + if ask { 6.0 } else { 0.0 }, q.w - 44.0, if ask { 20.0 } else { q.h }), 13.0, 600, WHITE, 0);
        if ask { g.text("Para ver los canales, el chat y quién habla", r(q.x + 16.0, q.y + 25.0, q.w - 44.0, 18.0), 12.0, 500, DIM, 0) }
        g.icon(ic::CHEVRON_RIGHT, q.x + q.w - 22.0, q.cy(), 15.0, DIM);
    }
}

// ───────────── Escribir en Discord ─────────────
/// Cómo va lo del chat: pidiendo permiso, enviando algo (desde cuándo) y lo último que ha salido mal.
#[derive(Clone, Debug, Default)]
pub struct Escribe { pub wait: bool, pub at: Option<Instant>, pub note: String }
impl Escribe { pub fn busy(&self) -> bool { self.at.is_some() } }
/// Discord no deja enviar mensajes a otros programas, así que se escribe en su ventana como lo haría la persona: se trae un momento,
/// se teclea, se pulsa Intro y se vuelve a donde se estaba. Si en algún paso no es Discord quien tiene el teclado, se para.
pub fn type_in(w: isize, text: &str, back: isize) -> bool { unsafe {
    use windows::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*};
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    let nap = |n| std::thread::sleep(Duration::from_millis(n));
    let front = shell::front;
    // El Intro con el que se ha mandado no puede acabar también en Discord
    let t = Instant::now();
    while [VK_RETURN, VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_LBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) { if t.elapsed().as_millis() > 1500 { return false } nap(10) }
    let small = IsIconic(shell::h(w)).as_bool();
    if small { let _ = ShowWindow(shell::h(w), SW_RESTORE); nap(250) }
    let mut ok = front(w);
    if ok {
        nap(120);
        // Un borrador a medias se aparta y luego se devuelve a su sitio
        let (old, n) = (crate::porta::keep(), GetClipboardSequenceNumber());
        ok = crate::hook::keys(w, &[(VK_CONTROL, false), (VK_A, false), (VK_A, true), (VK_X, false), (VK_X, true), (VK_CONTROL, true)]);
        let t = Instant::now();
        while GetClipboardSequenceNumber() == n && t.elapsed().as_millis() < 180 { nap(10) }
        let draft = GetClipboardSequenceNumber() != n;
        if draft { nap(30) }
        ok = ok && crate::hook::write(w, text);
        nap(80);
        // Si se ha cambiado de ventana a medias, no se envía nada
        ok = ok && crate::hook::keys(w, &[(VK_RETURN, false), (VK_RETURN, true)]);
        nap(120);
        if draft { crate::hook::keys(w, &[(VK_CONTROL, false), (VK_V, false), (VK_V, true), (VK_CONTROL, true)]); nap(150); crate::porta::put_back(&old) }
    }
    if GetForegroundWindow() == shell::h(w) { front(back); }
    if small { shell::minimize(w) }
    ok
} }

fn panels_pad() -> f32 { 12.0 }

pub fn link_size(st: &State) -> (f32, f32) { (420.0, if matches!(st.link, Link::On(_)) { 190.0 } else { 430.0 }) }
/// Conectar con Discord: los pasos y las dos casillas.
pub fn link_panel(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Conectar con Discord");
    let (x, iw) = (16.0, w - 32.0);
    if let Link::On(n) = &st.link {
        g.icon(ic::CHECK, 36.0, 84.0, 20.0, GREEN);
        g.text(&format!("Conectado como {n}"), r(58.0, 72.0, iw - 50.0, 24.0), 14.0, 600, WHITE, 0);
        g.para("En las llamadas verás quién habla, los canales de voz del servidor y el chat, y podrás colgar desde la barra.", x + 4.0, 104.0, iw - 8.0, 12.5, 400, DIM);
        return u.label_btn(r(x, h - 48.0, iw, 36.0), "Desconectar", A::CallUnlink);
    }
    g.para("Discord solo deja ver quién habla a una aplicación tuya. Crearla es gratis y se hace una vez:", x + 4.0, 56.0, iw - 8.0, 12.5, 400, DIM);
    let mut y = 98.0;
    for (k, s) in ["Abre el portal y crea una con New Application.", "En OAuth2 → Redirects añade http://localhost", "Copia aquí su Client ID y su Client Secret."].iter().enumerate() {
        g.disc(x + 14.0, y + 12.0, 10.0, wa(0.12));
        g.text(&(k + 1).to_string(), r(x + 4.0, y + 2.0, 20.0, 20.0), 11.5, 600, WHITE, 1);
        g.text(s, r(x + 34.0, y, iw - 36.0, 24.0), 13.0, 500, WHITE, 0);
        y += 28.0;
    }
    y += 6.0;
    u.label_btn(r(x, y, iw, 34.0), "Abrir el portal de Discord", A::CallSite);
    y += 44.0;
    for (f, hint) in [(Field::Cid, "Client ID"), (Field::Sec, "Client Secret")] {
        let q = r(x, y, iw, 40.0);
        g.rect(q, 14.0, wa(CARD));
        if st.focus == Some(f) { g.stroke(q.inset(0.75), 13.0, 1.5, u.acc.a(0.8)) }
        u.field(r(q.x + 14.0, q.y, q.w - 28.0, q.h), f, hint, 13.5, 500);
        y += 46.0;
    }
    let (s, c) = match &st.link { Link::Fail(e) => (e.as_str(), RED), Link::Ask => ("Acepta el permiso en la ventana de Discord", u.acc), Link::Wait => ("Conectando…", DIM), _ => ("Se guardan cifrados y solo en este PC", DIM) };
    g.text(s, r(x + 4.0, y, iw - 8.0, 22.0), 12.0, 500, c, 0);
    let q = r(x, h - 50.0, iw, 38.0);
    let ok = st.cid_ed.text.trim().len() > 14 && st.sec_ed.text.trim().len() > 14;
    let hv = if ok { u.hit(q, A::CallLink) } else { 0.0 };
    g.rect(q, 19.0, if ok { u.acc.mix(WHITE, 0.15 * hv) } else { wa(0.06) });
    g.text("Conectar", q, 13.5, 600, if !ok { DIM } else if u.acc.luma() > 0.45 { INK } else { WHITE }, 1);
}
