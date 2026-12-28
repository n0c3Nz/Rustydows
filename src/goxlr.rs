//! Routing del GoXLR a través de GoXLR Utility: su servicio atiende en una tubería local aunque la ventana esté cerrada.
use crate::bus::{post, Msg};
use serde_json::{json, Value};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::OnceLock;
use std::time::Duration;

/// Entradas y salidas en el orden de la app oficial: nombre interno y nombre en pantalla.
pub const INS: [(&str, &str); 8] = [("Microphone", "Micro"), ("Chat", "Chat"), ("Music", "Música"), ("Game", "Juego"), ("Console", "Consola"), ("LineIn", "Line In"), ("System", "Sistema"), ("Samples", "Samples")];
const OUTS: [&str; 6] = ["Headphones", "BroadcastMix", "StreamMix2", "ChatMic", "Sampler", "LineOut"];

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Gx {
    pub serial: String, pub profile: String, pub profiles: Vec<String>,
    /// Salidas que tiene este aparato: posición en `OUTS` y nombre en pantalla.
    pub outs: Vec<(u8, &'static str)>,
    /// `on[entrada][salida]`
    pub on: [[bool; 6]; 8],
}
/// La única unión que el GoXLR no admite: el chat de vuelta al propio chat.
pub fn can(i: u8, o: u8) -> bool { (i, o) != (1, 3) }

pub enum Cmd {
    /// Preguntar una vez; seguir los cambios mientras el panel está a la vista.
    Peek, Watch(bool),
    /// Número de orden, aparato, entrada, salida y valor.
    Route(u32, String, u8, u8, bool),
    Save(u32, String),
    /// Cambiar al perfil de ese nombre.
    Load(u32, String, String),
}
pub fn send(c: Cmd) {
    static TX: OnceLock<Sender<Cmd>> = OnceLock::new();
    let _ = TX.get_or_init(|| { let (tx, rx) = channel(); let _ = std::thread::Builder::new().name("goxlr".into()).spawn(move || run(rx)); tx }).send(c);
}

/// Lo que cuenta el servicio, reducido a lo que se dibuja. `None` si no hay ningún GoXLR conectado.
pub fn parse(v: &Value) -> Option<Gx> {
    let s = v.get("Status")?;
    let (serial, m) = s["mixers"].as_object()?.iter().min_by_key(|m| m.0.clone())?;
    let nums = |v: &Value| v.as_array().map(|a| a.iter().map(|n| n.as_u64().unwrap_or(0)).collect::<Vec<_>>()).unwrap_or_default();
    let mini = m["hardware"]["device_type"] == "Mini";
    // Mismas reglas que la app oficial para saber si hay segunda mezcla y cómo se llama
    let two = nums(&m["hardware"]["versions"]["firmware"]) >= if mini { vec![1, 3, 0, 0] } else { vec![1, 5, 0, 0] };
    let drv = &s["config"]["driver_interface"];
    let (tusb, ver) = (drv["interface"] == "TUSB", nums(&drv["version"]));
    let (vod, new) = (tusb && ver >= vec![5, 13, 0] && ver < vec![5, 68, 0], tusb && ver >= vec![5, 68, 0]);
    let hide = m["settings"]["vod_mode"] == "StreamNoMusic";
    let outs = OUTS.iter().enumerate().filter(|(_, o)| match **o { "StreamMix2" => two && !hide, "Sampler" => !mini || (!two && !hide), _ => true }).map(|(k, o)| (k as u8, match *o {
        "Headphones" => "Auriculares", "BroadcastMix" => if two && (!tusb || new) { "Stream Mix 1" } else { "Stream Mix" }, "StreamMix2" => if vod { "VOD" } else { "Stream Mix 2" }, "ChatMic" => "Chat Mic", "Sampler" => "Sampler", _ => "Line Out",
    })).collect();
    let mut on = [[false; 6]; 8];
    for (i, row) in on.iter_mut().enumerate() { for (o, c) in row.iter_mut().enumerate() { *c = m["router"][INS[i].0][OUTS[o]].as_bool()? } }
    let mut profiles: Vec<String> = s["files"]["profiles"].as_array().map(|a| a.iter().filter_map(|n| n.as_str().map(String::from)).collect()).unwrap_or_default();
    profiles.sort_by_key(|n| n.to_lowercase());
    Some(Gx { profiles, serial: serial.clone(), profile: m["profile_name"].as_str().unwrap_or("").into(), outs, on })
}
fn route(serial: &str, i: u8, o: u8, v: bool) -> Value { json!({ "Command": [serial, { "SetRouter": [INS[i as usize].0, OUTS[o as usize], v] }] }) }

fn open() -> Result<File> {
    let name = std::env::var("RUSTY_GOXLR").ok().filter(|_| cfg!(debug_assertions)).unwrap_or(r"\\.\pipe\@goxlr.socket".into());
    let mut last = Error::from(ErrorKind::NotFound);
    for _ in 0..10 {
        // Solo se identifica: quien atienda la tubería no puede actuar en nombre del usuario
        match std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(0x1_0000).open(&name) {
            Ok(f) => return Ok(f),
            // 231: todas las conexiones ocupadas un momento
            Err(e) if e.raw_os_error() == Some(231) => { last = e; std::thread::sleep(Duration::from_millis(40)) }
            Err(e) => return Err(e),
        }
    }
    Err(last)
}
/// Pregunta y respuesta: la longitud en cuatro bytes y después el JSON.
fn talk(f: &mut (impl Read + Write), v: &Value) -> Result<Value> {
    let b = v.to_string().into_bytes();
    let mut m = (b.len() as u32).to_be_bytes().to_vec();
    m.extend(b);
    f.write_all(&m)?;
    let mut n = [0; 4];
    f.read_exact(&mut n)?;
    let n = u32::from_be_bytes(n) as usize;
    if n > 8 << 20 { return Err(ErrorKind::InvalidData.into()) }
    let mut b = vec![0; n];
    f.read_exact(&mut b)?;
    serde_json::from_slice(&b).map_err(Error::from)
}
/// Con la conexión de antes o, si se ha cortado, con una nueva.
fn say(p: &mut Option<File>, v: &Value) -> Option<Value> {
    for _ in 0..2 {
        if p.is_none() { *p = Some(open().ok()?) }
        match talk(p.as_mut()?, v) { Ok(v) => return Some(v), Err(_) => *p = None }
    }
    None
}

fn run(rx: Receiver<Cmd>) {
    let (mut p, mut watch, mut seq) = (None, false, 0);
    let mut last: Option<(u32, Option<Gx>)> = None;
    loop {
        let c = if watch { match rx.recv_timeout(Duration::from_millis(500)) { Ok(c) => Some(c), Err(RecvTimeoutError::Timeout) => None, Err(_) => return } } else { p = None; let Ok(c) = rx.recv() else { return }; Some(c) };
        let mut note = None;
        match c {
            Some(Cmd::Watch(w)) => { watch = w; if !w { continue } }
            Some(Cmd::Route(n, s, i, o, v)) => { seq = n; if say(&mut p, &route(&s, i, o, v)).is_none_or(|r| r != "Ok") { note = Some(false) } }
            Some(Cmd::Save(n, s)) => { seq = n; note = Some(say(&mut p, &json!({ "Command": [s, { "SaveProfile": [] }] })).is_some_and(|r| r == "Ok")) }
            Some(Cmd::Load(n, s, p2)) => { seq = n; note = Some(say(&mut p, &json!({ "Command": [s, { "LoadProfile": [p2, true] }] })).is_some_and(|r| r == "Ok")) }
            Some(Cmd::Peek) | None => {}
        }
        let now = (seq, say(&mut p, &json!("GetStatus")).as_ref().and_then(parse));
        if note.is_some() || last.as_ref() != Some(&now) { last = Some(now.clone()); post(Msg::Gx(now.0, now.1, note)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn status(kind: &str, fw: [u32; 4], drv: [u32; 3], vod: &str) -> Value {
        let row = |a: bool| json!({ "Headphones": true, "BroadcastMix": a, "ChatMic": false, "Sampler": false, "LineOut": false, "StreamMix2": false });
        let r: serde_json::Map<String, Value> = INS.iter().map(|i| (i.0.to_string(), row(i.0 == "Music"))).collect();
        json!({ "Status": { "config": { "driver_interface": { "interface": "TUSB", "version": [drv[0], drv[1], drv[2], null] } },
            "mixers": { "S0": { "hardware": { "device_type": kind, "versions": { "firmware": fw } }, "router": r, "settings": { "vod_mode": vod }, "profile_name": "Uno" } } } })
    }
    fn outs(v: Value) -> Vec<&'static str> { parse(&v).unwrap().outs.iter().map(|o| o.1).collect() }
    #[test] fn salidas() {
        assert_eq!(outs(status("Full", [1, 4, 3, 110], [5, 12, 0], "Routable")), ["Auriculares", "Stream Mix", "Chat Mic", "Sampler", "Line Out"]);
        assert_eq!(outs(status("Full", [1, 5, 0, 1], [5, 30, 0], "Routable")), ["Auriculares", "Stream Mix", "VOD", "Chat Mic", "Sampler", "Line Out"]);
        assert_eq!(outs(status("Full", [1, 5, 0, 1], [5, 68, 0], "Routable")), ["Auriculares", "Stream Mix 1", "Stream Mix 2", "Chat Mic", "Sampler", "Line Out"]);
        assert_eq!(outs(status("Mini", [1, 3, 0, 1], [5, 68, 0], "StreamNoMusic")), ["Auriculares", "Stream Mix 1", "Chat Mic", "Line Out"]);
    }
    #[test] fn uniones() {
        let g = parse(&status("Full", [1, 4, 3, 110], [5, 12, 0], "Routable")).unwrap();
        assert!(g.on[2][1] && !g.on[3][1] && g.on.iter().all(|r| r[0]) && g.profile == "Uno");
        assert!(!can(1, 3) && can(0, 3));
        assert_eq!(route("S0", 2, 5, true).to_string(), r#"{"Command":["S0",{"SetRouter":["Music","LineOut",true]}]}"#);
        assert_eq!(parse(&json!({ "Status": { "mixers": {} } })), None);
        assert_eq!(parse(&json!({ "Error": "x" })), None);
    }
    /// Contra el servicio de verdad, sin cambiar nada: vuelve a poner una unión como ya estaba.
    #[test] #[ignore] fn de_verdad() {
        let mut p = None;
        let a = parse(&say(&mut p, &json!("GetStatus")).expect("servicio")).expect("goxlr");
        assert_eq!(say(&mut p, &route(&a.serial, 7, 5, a.on[7][5])), Some(json!("Ok")));
        let b = parse(&say(&mut p, &json!("GetStatus")).unwrap()).unwrap();
        assert_eq!(a, b);
        println!("{:?}", b.outs);
    }
}
