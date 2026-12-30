//! Conexión con Discord por su canal local (RPC): quién está en la llamada, quién habla, silenciar de verdad y colgar.
//! Hace falta una aplicación propia en el portal de Discord; sus datos se guardan cifrados con la cuenta de Windows.
use crate::bus::{post, Msg};
use crate::state::dir;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Persona { pub id: String, pub name: String, pub vol: f32, pub mic_off: bool, pub deaf: bool, pub hushed: bool, pub talking: bool, pub me: bool, pub pic: String }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sala { pub id: String, pub name: String, pub people: Vec<Persona>,
    /// Servidor: su identificador, su nombre y sus canales de voz. En una llamada directa va vacío.
    pub guild: String, pub server: String, pub canales: Vec<Canal>,
    /// Es una llamada directa o de grupo, y su chat (`None` mientras no se haya dado permiso para leerlo).
    pub direct: bool, pub chat: Option<Vec<Mensaje>> }
/// Un canal de voz del servidor y quién hay dentro.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Canal { pub id: String, pub name: String, pub pos: i64, /** 0: sin tope. */ pub limit: u32, pub people: Vec<Persona> }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mensaje { pub id: u64, pub who: String, pub name: String, pub pic: String, pub me: bool, pub text: String, /** Lo que lleva adjunto. */ pub file: String }
impl Mensaje {
    /// Segundos desde 1970: van dentro del propio identificador.
    pub fn when(&self) -> u64 { ((self.id >> 22) + 1_420_070_400_000) / 1000 }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Link { #[default] Off, Wait, Ask, On(String), Fail(String) }
#[derive(Clone, Debug, PartialEq)]
pub enum Ev { Link(Link), Sala(Option<Sala>), Voz(bool, bool),
    /// Permiso para leer el chat, dado o no.
    Permiso(Result<(), String>),
    /// No se ha podido entrar en ese canal.
    Cerrado,
    /// Discord ya enseña el chat donde hay que escribir (o no se puede), y el mensaje propio ha salido.
    Escribe(Option<String>), Dicho }
pub enum Cmd { Mic(bool), Deaf(bool), Hang, Vol(String, f32), Hush(String, bool), Join(String, String), Leave, Wake,
    /// El panel está a la vista: se siguen los canales del servidor. Cambiarse a uno.
    See(bool), Go(String),
    /// Pedir permiso para leer el chat; ya está dado, hay que volver a entrar. Preparar Discord para escribir un mensaje.
    Chat, Again, Say(String) }

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Keys { id: String, secret: String, access: String, refresh: String }
fn file() -> std::path::PathBuf { dir().join("discord.bin") }
fn load() -> Option<Keys> { crate::porta::read_sealed(&file()).and_then(|b| serde_json::from_slice(&b).ok()).filter(|k: &Keys| !k.id.is_empty()) }
fn save(k: &Keys) { if cfg!(test) { return } if let Ok(b) = serde_json::to_vec(k) { crate::porta::write(&file(), &b); } }
pub fn known() -> bool { file().exists() }

static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
/// Arranca la conexión si ya se configuró una vez, o al configurarla.
pub fn send(c: Cmd) {
    let t = TX.get_or_init(|| {
        let (t, r) = channel();
        let _ = std::thread::Builder::new().name("discord".into()).spawn(move || run(r));
        Mutex::new(t)
    });
    if let Ok(t) = t.lock() { let _ = t.send(c); }
}
pub fn start() { if known() { send(Cmd::Wake) } }

// ───────────── El canal ─────────────
pub trait Wire { fn put(&mut self, op: u32, v: &Value) -> std::io::Result<()>; fn take(&mut self) -> std::io::Result<Option<(u32, Value)>>; }
struct Pipe { f: std::fs::File, buf: Vec<u8> }
impl Pipe {
    fn open() -> Option<Pipe> {
        #[allow(unused_mut)] let mut base = String::from(r"\\.\pipe\discord-ipc-");
        #[cfg(debug_assertions)] if let Ok(v) = std::env::var("RUSTY_DISCORD") { base = v }
        (0..10).find_map(|k| std::fs::OpenOptions::new().read(true).write(true).open(format!("{base}{k}")).ok()).map(|f| Pipe { f, buf: vec![] })
    }
}
/// Un mensaje completo del principio de lo recibido.
fn frame(b: &mut Vec<u8>) -> std::io::Result<Option<(u32, Value)>> {
    if b.len() < 8 { return Ok(None) }
    let n = |k: usize| u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
    let (op, len) = (n(0), n(4) as usize);
    if len > 8 << 20 { return Err(std::io::ErrorKind::InvalidData.into()) }
    if b.len() < 8 + len { return Ok(None) }
    let v = serde_json::from_slice(&b[8..8 + len]).unwrap_or(Value::Null);
    b.drain(..8 + len);
    Ok(Some((op, v)))
}
impl Wire for Pipe {
    fn put(&mut self, op: u32, v: &Value) -> std::io::Result<()> {
        use std::io::Write;
        let s = v.to_string();
        let mut b = Vec::with_capacity(s.len() + 8);
        b.extend(op.to_le_bytes()); b.extend((s.len() as u32).to_le_bytes()); b.extend(s.as_bytes());
        self.f.write_all(&b)
    }
    fn take(&mut self) -> std::io::Result<Option<(u32, Value)>> {
        use std::io::Read;
        use std::os::windows::io::AsRawHandle;
        // Se mira antes de leer: leer sin nada pendiente bloquearía también las órdenes
        let mut n = 0u32;
        unsafe { windows::Win32::System::Pipes::PeekNamedPipe(windows::Win32::Foundation::HANDLE(self.f.as_raw_handle()), None, 0, None, Some(&mut n), None) }.map_err(|_| std::io::Error::from(std::io::ErrorKind::BrokenPipe))?;
        if n > 0 { let k = self.buf.len(); self.buf.resize(k + n as usize, 0); let m = self.f.read(&mut self.buf[k..])?; self.buf.truncate(k + m) }
        frame(&mut self.buf)
    }
}

// ───────────── La conversación ─────────────
type Post<'a> = &'a dyn Fn(&str) -> Result<String, String>;
const BACK: &str = "http://localhost";
fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
/// Pide a Discord las llaves de la sesión con un código recién dado o con la de renovación.
fn token(k: &mut Keys, code: Option<&str>, net: Post) -> Result<(), String> {
    let who = format!("client_id={}&client_secret={}", enc(&k.id), enc(&k.secret));
    let body = match code { Some(c) => format!("grant_type=authorization_code&code={}&redirect_uri={}&{who}", enc(c), enc(BACK)), None if !k.refresh.is_empty() => format!("grant_type=refresh_token&refresh_token={}&{who}", enc(&k.refresh)), None => return Err("Hay que volver a conectar.".into()) };
    let v: Value = serde_json::from_str(&net(&body)?).map_err(|_| "Discord ha contestado algo raro.".to_string())?;
    let (Some(a), r) = (v["access_token"].as_str(), v["refresh_token"].as_str()) else { return Err("Discord no ha dado acceso.".into()) };
    k.access = a.into(); k.refresh = r.unwrap_or("").into();
    Ok(())
}
/// Lo que se sabe de la llamada. Recibe mensajes y deja en `out` lo que hay que enviar.
#[derive(Default)]
pub struct Talk { /** Permiso para leer mensajes. */ chat: bool, see: bool, turn: usize, last: Option<Instant>, say: Option<String>, sent: Option<String>, keys: Keys, me: String, on: bool, fresh: bool, tried: bool, n: u64, sala: Option<Sala>, out: Vec<Value>, tell: Vec<Ev>, dirty: bool }
fn person(v: &Value, me: &str) -> Persona {
    let (u, s) = (&v["user"], &v["voice_state"]);
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    let b = |v: &Value, k: &str| v[k].as_bool().unwrap_or(false);
    let id = t(&u["id"]);
    let name = [&v["nick"], &u["global_name"], &u["username"]].into_iter().map(t).find(|s| !s.is_empty()).unwrap_or_default();
    let pic = pic_of(&id, u["avatar"].as_str().unwrap_or(""));
    Persona { me: id == me, id, name, vol: v["volume"].as_f64().unwrap_or(100.0) as f32, mic_off: b(s, "mute") || b(s, "self_mute"), deaf: b(s, "deaf") || b(s, "self_deaf"), hushed: b(v, "mute"), talking: false, pic }
}
/// Un mensaje, listo para leerlo: las menciones y los emojis del servidor llegan con su código.
fn message(v: &Value, me: &str) -> Option<Mensaje> {
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    if v["blocked"] == true { return None }
    let u = &v["author"];
    let who = t(&u["id"]);
    let list = |k: &str| v[k].as_array().cloned().unwrap_or_default();
    let mut text = t(&v["content"]);
    for m in list("mentions") { let id = t(&m["id"]); let n = [&m["global_name"], &m["username"]].into_iter().map(t).find(|s| !s.is_empty()).unwrap_or_default(); if !id.is_empty() { for k in ["<@", "<@!"] { text = text.replace(&format!("{k}{id}>"), &format!("@{n}")) } } }
    let text = emojis(&text);
    let files = list("attachments");
    let file = match files.first().map(|f| t(&f["filename"])) { Some(f) if files.len() > 1 => format!("{f} y {} más", files.len() - 1), Some(f) => f, None => String::new() };
    let text = if !text.trim().is_empty() || !file.is_empty() { text.trim().to_string() } else { match v["type"].as_i64() { Some(3) => "Ha empezado una llamada".into(), Some(0 | 19) | None => "(míralo en Discord)".into(), _ => return None } };
    let name = [&v["nick"], &u["global_name"], &u["username"]].into_iter().map(t).find(|s| !s.is_empty()).unwrap_or_default();
    Some(Mensaje { id: v["id"].as_str()?.parse().ok()?, me: who == me, pic: pic_of(&who, u["avatar"].as_str().unwrap_or("")), who, name, text, file })
}
/// `<:risa:123>` se lee `:risa:`.
fn emojis(s: &str) -> String {
    let (mut out, mut s) = (String::new(), s);
    while let Some(a) = s.find('<') {
        out += &s[..a];
        let b = &s[a..];
        let name = b.find('>').and_then(|e| { let mut p = b[1..e].split(':'); let (k, n, id) = (p.next()?, p.next()?, p.next()?); (matches!(k, "" | "a") && p.next().is_none() && !n.is_empty() && !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())).then(|| (n, e)) });
        match name { Some((n, e)) => { out += &format!(":{n}:"); s = &b[e + 1..] } None => { out.push('<'); s = &b[1..] } }
    }
    out + s
}
/// Dirección de la foto de alguien, o de la que Discord pone a quien no tiene. Solo con datos que tengan buena pinta.
fn pic_of(id: &str, hash: &str) -> String {
    let Ok(n) = id.parse::<u64>() else { return String::new() };
    if hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') { return format!("embed/avatars/{}.png", (n >> 22) % 6) }
    format!("avatars/{n}/{hash}.png?size=64")
}
/// Baja una foto. Tarda lo que tarde la red, así que va en su propio hilo.
pub fn pic(key: String) {
    crate::bus::com_thread("foto", false, move || {
        #[allow(unused_mut)] let mut u = "https://cdn.discordapp.com/".to_string();
        #[cfg(debug_assertions)] if let Ok(x) = std::env::var("RUSTY_DISCORD_FOTOS") { u = x }
        let p = key.strip_prefix(PIC).and_then(|k| crate::actualiza::fetch_small(&format!("{u}{k}")).ok()).and_then(|b| crate::media::decode(&b, 96).ok());
        post(Msg::Icon(key, p))
    })
}
pub const PIC: &str = "cara:";
/// Mensajes que se guardan de un chat.
const MAX: usize = 60;
impl Talk {
    /// `fresh`: se acaba de pulsar «Conectar», así que se puede pedir permiso en Discord.
    fn new(keys: Keys, fresh: bool) -> Talk { Talk { keys, fresh, ..Default::default() } }
    fn ask(&mut self, cmd: &str, args: Value, evt: Option<&str>) { self.n += 1; let mut v = json!({ "nonce": format!("{cmd}-{}", self.n), "cmd": cmd, "args": args }); if let Some(e) = evt { v["evt"] = e.into() } self.out.push(v) }
    fn watch(&mut self, id: &str, on: bool) { for e in ["VOICE_STATE_CREATE", "VOICE_STATE_UPDATE", "VOICE_STATE_DELETE", "SPEAKING_START", "SPEAKING_STOP"] { self.ask(if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, json!({ "channel_id": id }), Some(e)) } }
    fn enter(&mut self, v: &Value) {
        let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let mut new = v["id"].as_str().map(|id| Sala { id: id.into(), name: t("name"), guild: t("guild_id"), direct: matches!(v["type"].as_i64(), Some(1 | 3)), people: self.folk(v), ..Default::default() });
        let old = self.sala.take();
        // Dentro del mismo servidor, lo que ya se sabía de sus canales sigue valiendo
        let same = new.as_ref().is_some_and(|n| old.as_ref().is_some_and(|o| o.id == n.id));
        if let (Some(n), Some(o)) = (&mut new, &old) {
            if same { n.chat = o.chat.clone() }
            if n.guild == o.guild && !n.guild.is_empty() {
                n.server = o.server.clone(); n.canales = o.canales.clone();
                if !same { if let Some(c) = n.canales.iter_mut().find(|c| c.id == o.id) { c.people = o.people.iter().filter(|p| !p.me).cloned().collect() } }
            }
        }
        if let Some(n) = &new {
            let (id, guild) = (n.id.clone(), n.guild.clone());
            if !guild.is_empty() && n.server.is_empty() { self.ask("GET_GUILD", json!({ "guild_id": guild }), None) }
            if n.canales.is_empty() { self.rooms(&guild) }
            if n.direct && self.chat && !same { self.ask("GET_CHANNEL", json!({ "channel_id": id }), None); self.follow(&id, true) }
        }
        if let Some(o) = old.as_ref().filter(|o| o.direct && self.chat && !same) { let id = o.id.clone(); self.follow(&id, false) }
        self.sala = old;
        let (a, b) = (self.sala.as_ref().map(|s| s.id.clone()), new.as_ref().map(|s| s.id.clone()));
        if a != b { if let Some(a) = a { self.watch(&a, false) } if let Some(b) = b { self.watch(&b, true) } }
        self.sala = new; self.dirty = true;
    }
    fn folk(&self, v: &Value) -> Vec<Persona> { v["voice_states"].as_array().map(|a| a.iter().map(|p| person(p, &self.me)).collect()).unwrap_or_default() }
    fn follow(&mut self, id: &str, on: bool) { for e in ["MESSAGE_CREATE", "MESSAGE_UPDATE", "MESSAGE_DELETE"] { self.ask(if on { "SUBSCRIBE" } else { "UNSUBSCRIBE" }, json!({ "channel_id": id }), Some(e)) } }
    /// Pide la lista de canales, solo si alguien la está mirando.
    fn rooms(&mut self, guild: &str) { if self.see && !guild.is_empty() { self.ask("GET_CHANNELS", json!({ "guild_id": guild }), None) } }
    /// Con el panel a la vista, pregunta por un canal cada vez quién hay dentro: Discord no avisa de los canales en los que no se está.
    fn tick(&mut self) {
        let Some(s) = self.sala.as_ref().filter(|s| self.see && !s.canales.is_empty()) else { return };
        let gap = (2400 / s.canales.len() as u64).max(160);
        if self.last.is_some_and(|t| (t.elapsed().as_millis() as u64) < gap) { return }
        self.turn = (self.turn + 1) % s.canales.len();
        let id = s.canales[self.turn].id.clone();
        self.last = Some(Instant::now());
        self.ask("GET_CHANNEL", json!({ "channel_id": id }), None)
    }
    /// Lo que se sabe de un canal: su sitio, su tope y su gente; o, si es una llamada directa, sus mensajes.
    fn learn(&mut self, d: &Value) {
        let (id, folk, me) = (d["id"].as_str().unwrap_or(""), self.folk(d), self.me.clone());
        let can = self.chat;
        let Some(s) = &mut self.sala else { return };
        if let Some(k) = s.canales.iter().position(|c| c.id == id) {
            let c = &mut s.canales[k];
            let new = Canal { id: id.into(), name: d["name"].as_str().map_or(c.name.clone(), String::from), pos: d["position"].as_i64().unwrap_or(c.pos), limit: d["user_limit"].as_u64().unwrap_or(0) as u32, people: folk };
            if *c != new { *c = new; s.canales.sort_by_key(|c| c.pos); self.dirty = true }
        } else if s.direct && s.id == id && can {
            let mut v: Vec<Mensaje> = d["messages"].as_array().map(|a| a.iter().filter_map(|m| message(m, &me)).collect()).unwrap_or_default();
            v.sort_by_key(|m| m.id); let n = v.len().saturating_sub(MAX); v.drain(..n);
            s.chat = Some(v); self.dirty = true;
        }
    }
    fn login(&mut self) { let a = self.keys.access.clone(); if a.is_empty() { self.allow() } else { self.ask("AUTHENTICATE", json!({ "access_token": a }), None) } }
    fn allow(&mut self) {
        if !self.fresh { return self.tell.push(Ev::Link(Link::Fail("Hay que volver a conectar.".into()))) }
        self.tell.push(Ev::Link(Link::Ask));
        let id = self.keys.id.clone();
        self.ask("AUTHORIZE", json!({ "client_id": id, "scopes": ["rpc", "rpc.voice.read", "rpc.voice.write", "identify"] }), None)
    }
    fn hear(&mut self, v: &Value, net: Post) {
        let (cmd, evt, d) = (v["cmd"].as_str().unwrap_or(""), v["evt"].as_str().unwrap_or(""), &v["data"]);
        if evt == "ERROR" { match cmd {
            // La sesión caducó: se renueva sola una vez
            "AUTHENTICATE" => { if !std::mem::replace(&mut self.tried, true) && token(&mut self.keys, None, net).is_ok() { save(&self.keys); self.login() } else { self.keys.access.clear(); self.allow() } }
            "AUTHORIZE" => self.tell.push(Ev::Link(Link::Fail(match d["code"].as_i64() { Some(4007) => "Discord no conoce ese Client ID.", Some(5000) => "No se ha dado permiso en Discord.", _ => "Discord no ha dado permiso." }.into()))),
            "SELECT_VOICE_CHANNEL" => self.tell.push(Ev::Cerrado),
            "SELECT_TEXT_CHANNEL" => { self.say = None; self.tell.push(Ev::Escribe(None)) }
            _ => {}
        } return }
        match (cmd, evt) {
            ("DISPATCH", "READY") => self.login(),
            ("AUTHORIZE", _) => { let c = d["code"].as_str().unwrap_or("").to_string(); match token(&mut self.keys, Some(&c), net) { Ok(()) => { self.tried = true; save(&self.keys); self.login() } Err(e) => self.tell.push(Ev::Link(Link::Fail(e))) } }
            ("AUTHENTICATE", _) => {
                self.on = true; self.fresh = false;
                self.chat = d["scopes"].as_array().is_some_and(|a| a.iter().any(|s| s == "messages.read"));
                let u = &d["user"];
                self.me = u["id"].as_str().unwrap_or("").into();
                self.tell.push(Ev::Link(Link::On(u["global_name"].as_str().or(u["username"].as_str()).unwrap_or("").into())));
                for e in ["VOICE_CHANNEL_SELECT", "VOICE_SETTINGS_UPDATE"] { self.ask("SUBSCRIBE", json!({}), Some(e)) }
                self.ask("GET_VOICE_SETTINGS", json!({}), None);
                self.ask("GET_SELECTED_VOICE_CHANNEL", json!({}), None);
            }
            ("GET_SELECTED_VOICE_CHANNEL" | "SELECT_VOICE_CHANNEL", _) => self.enter(d),
            ("GET_GUILD", _) => if let Some(s) = self.sala.as_mut().filter(|s| d["id"] == s.guild.as_str()) { s.server = d["name"].as_str().unwrap_or("").into(); self.dirty = true },
            ("GET_CHANNELS", _) => {
                let v: Vec<Canal> = d["channels"].as_array().map(|a| a.iter().filter(|c| matches!(c["type"].as_i64(), Some(2 | 13))).map(|c| Canal { id: c["id"].as_str().unwrap_or("").into(), name: c["name"].as_str().unwrap_or("").into(), pos: i64::MAX, ..Default::default() }).collect()).unwrap_or_default();
                let Some(s) = &mut self.sala else { return };
                let old = std::mem::take(&mut s.canales);
                s.canales = v.into_iter().map(|c| old.iter().find(|o| o.id == c.id).cloned().unwrap_or(c)).collect();
                s.canales.sort_by_key(|c| c.pos);
                for id in s.canales.iter().map(|c| c.id.clone()).collect::<Vec<_>>() { self.ask("GET_CHANNEL", json!({ "channel_id": id }), None) }
                self.dirty = true;
            }
            ("GET_CHANNEL", _) => self.learn(d),
            ("SELECT_TEXT_CHANNEL", _) => if let Some(t) = self.say.take() { if self.sala.as_ref().is_some_and(|s| d["id"] == s.id.as_str()) { self.sent = Some(t.clone()); self.tell.push(Ev::Escribe(Some(t))) } else { self.tell.push(Ev::Escribe(None)) } },
            ("DISPATCH", e @ ("MESSAGE_CREATE" | "MESSAGE_UPDATE" | "MESSAGE_DELETE")) => {
                let (m, me) = (&d["message"], self.me.clone());
                let Some(v) = self.sala.as_mut().filter(|s| d["channel_id"].is_null() || d["channel_id"] == s.id.as_str()).and_then(|s| s.chat.as_mut()) else { return };
                let id = m["id"].as_str().and_then(|i| i.parse::<u64>().ok()).unwrap_or(0);
                if e == "MESSAGE_DELETE" { v.retain(|x| x.id != id) } else if let Some(n) = message(m, &me) {
                    if e == "MESSAGE_CREATE" && n.me && self.sent.take().is_some() { self.tell.push(Ev::Dicho) }
                    match v.iter_mut().find(|x| x.id == id) { Some(x) => *x = n, None if e == "MESSAGE_CREATE" => { v.push(n); if v.len() > MAX { v.remove(0); } } None => {} }
                }
                self.dirty = true;
            }
            ("DISPATCH", "VOICE_CHANNEL_SELECT") => if d["channel_id"].is_null() { self.enter(&Value::Null) } else { self.ask("GET_SELECTED_VOICE_CHANNEL", json!({}), None) },
            ("GET_VOICE_SETTINGS" | "SET_VOICE_SETTINGS", _) | ("DISPATCH", "VOICE_SETTINGS_UPDATE") => if let Some(m) = d["mute"].as_bool() { self.tell.push(Ev::Voz(m, d["deaf"].as_bool().unwrap_or(false))) },
            ("DISPATCH", e) => {
                let me = self.me.clone();
                let Some(s) = &mut self.sala else { return };
                match e {
                    "VOICE_STATE_CREATE" | "VOICE_STATE_UPDATE" => { let mut p = person(d, &me); if let Some(q) = s.people.iter_mut().find(|q| q.id == p.id) { p.talking = q.talking && !p.mic_off; *q = p } else { s.people.push(p) } }
                    "VOICE_STATE_DELETE" => { let id = d["user"]["id"].as_str().unwrap_or(""); s.people.retain(|p| p.id != id) }
                    "SPEAKING_START" | "SPEAKING_STOP" => { let id = d["user_id"].as_str().unwrap_or(""); if let Some(p) = s.people.iter_mut().find(|p| p.id == id) { p.talking = e == "SPEAKING_START" } }
                    _ => return,
                }
                self.dirty = true;
            }
            _ => {}
        }
    }
    fn order(&mut self, c: Cmd) {
        if !self.on { return }
        match c {
            Cmd::Mic(off) => self.ask("SET_VOICE_SETTINGS", json!({ "mute": off }), None),
            Cmd::Deaf(on) => self.ask("SET_VOICE_SETTINGS", json!({ "deaf": on }), None),
            Cmd::Hang => self.ask("SELECT_VOICE_CHANNEL", json!({ "channel_id": null }), None),
            Cmd::Vol(id, v) => { if let Some(p) = self.sala.as_mut().and_then(|s| s.people.iter_mut().find(|p| p.id == id)) { p.vol = v } self.ask("SET_USER_VOICE_SETTINGS", json!({ "user_id": id, "volume": v.round() as i64 }), None) }
            Cmd::Hush(id, on) => { if let Some(p) = self.sala.as_mut().and_then(|s| s.people.iter_mut().find(|p| p.id == id)) { p.hushed = on; self.dirty = true } self.ask("SET_USER_VOICE_SETTINGS", json!({ "user_id": id, "mute": on }), None) }
            Cmd::See(v) => { self.see = v; if v { let g = self.sala.as_ref().map(|s| s.guild.clone()).unwrap_or_default(); self.rooms(&g) } }
            // `force`: ya se está en otro canal y ha sido la persona quien ha pedido el cambio
            Cmd::Go(id) => self.ask("SELECT_VOICE_CHANNEL", json!({ "channel_id": id, "force": true }), None),
            Cmd::Say(t) => if let Some(id) = self.sala.as_ref().map(|s| s.id.clone()) { self.say = Some(t); self.ask("SELECT_TEXT_CHANNEL", json!({ "channel_id": id }), None) },
            _ => {}
        }
    }
    fn flush(&mut self, w: &mut dyn Wire, tell: &mut dyn FnMut(Ev)) -> std::io::Result<()> {
        for v in self.out.drain(..) { w.put(1, &v)? }
        for e in self.tell.drain(..) { tell(e) }
        if std::mem::take(&mut self.dirty) { tell(Ev::Sala(self.sala.clone())) }
        Ok(())
    }
}
/// Habla con Discord hasta que se corte o lleguen otros datos. Devuelve la orden que la ha parado.
fn session(w: &mut dyn Wire, keys: &Keys, fresh: bool, see: &mut bool, r: &Receiver<Cmd>, net: Post, tell: &mut dyn FnMut(Ev)) -> Option<Cmd> {
    let mut t = Talk::new(keys.clone(), fresh);
    t.see = *see;
    if w.put(0, &json!({ "v": 1, "client_id": keys.id })).is_err() { return None }
    loop {
        loop { match w.take() {
            Ok(Some((1, v))) => { t.hear(&v, net); if t.flush(w, tell).is_err() { return None } }
            Ok(Some((3, v))) => { let _ = w.put(4, &v); }
            // Cierra: casi siempre porque no conoce la aplicación
            Ok(Some((2, v))) => { if !t.on { tell(Ev::Link(Link::Fail(if v["code"] == 4000 { "Discord no conoce ese Client ID." } else { "Discord ha cerrado la conexión." }.into()))) } return None }
            Ok(Some(_)) => {}
            Ok(None) => break,
            Err(_) => return None,
        } }
        match r.recv_timeout(Duration::from_millis(if t.sala.is_some() { 45 } else { 300 })) {
            Ok(c @ (Cmd::Join(..) | Cmd::Leave | Cmd::Again)) => return Some(c),
            // Se pide por otra conexión: esta sigue sirviendo mientras la persona contesta, y si dice que no
            Ok(Cmd::Chat) => { let k = keys.clone(); let _ = std::thread::Builder::new().name("permiso".into()).spawn(move || { let e = grant(k); if e.is_ok() { send(Cmd::Again) } post(Msg::Discord(Ev::Permiso(e))) }); }
            Ok(c) => { if let Cmd::See(v) = &c { *see = *v } t.order(c); if t.flush(w, tell).is_err() { return None } }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => { t.tick(); if t.flush(w, tell).is_err() { return None } }
            Err(_) => return Some(Cmd::Leave),
        }
    }
}
/// Pide en Discord el permiso para leer mensajes, además de los de siempre, y guarda las llaves nuevas. Si no se da, todo sigue como estaba.
fn grant(mut k: Keys) -> Result<(), String> {
    let gone = |_| "Discord ha cerrado la conexión.".to_string();
    // Con la otra conexión recién abierta, Discord puede tardar un momento en atender esta
    let mut p = (0..8).find_map(|k| { if k > 0 { std::thread::sleep(Duration::from_millis(150)) } Pipe::open() }).ok_or("Abre Discord y vuelve a intentarlo.")?;
    p.put(0, &json!({ "v": 1, "client_id": k.id })).map_err(gone)?;
    let t = Instant::now();
    while t.elapsed().as_secs() < 180 {
        match p.take().map_err(gone)? {
            Some((1, v)) if v["evt"] == "READY" => p.put(1, &json!({ "nonce": "chat", "cmd": "AUTHORIZE", "args": { "client_id": k.id, "scopes": ["rpc", "rpc.voice.read", "rpc.voice.write", "identify", "messages.read"] } })).map_err(gone)?,
            Some((1, v)) if v["cmd"] == "AUTHORIZE" => { let Some(c) = v["data"]["code"].as_str().filter(|_| v["evt"] != "ERROR") else { return Err("No se ha dado permiso en Discord.".into()) }; token(&mut k, Some(c), &net)?; save(&k); return Ok(()) }
            Some((3, v)) => p.put(4, &v).map_err(gone)?,
            Some((2, _)) => return Err("Discord ha cerrado la conexión.".into()),
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(40)),
        }
    }
    Err("Discord no ha contestado.".into())
}
fn net(b: &str) -> Result<String, String> { #[allow(unused_mut)] let mut u = "https://discord.com/api/oauth2/token".to_string(); #[cfg(debug_assertions)] if let Ok(x) = std::env::var("RUSTY_DISCORD_WEB") { u = x } crate::actualiza::form(&u, b) }
fn run(r: Receiver<Cmd>) {
    let mut see = false;
    let (mut fresh, mut next): (bool, Option<Cmd>) = (false, None);
    loop {
        match next.take() {
            Some(Cmd::Join(id, secret)) => { save(&Keys { id, secret, ..Default::default() }); fresh = true }
            Some(Cmd::Leave) => { let _ = std::fs::remove_file(file()); post(Msg::Discord(Ev::Sala(None))); post(Msg::Discord(Ev::Link(Link::Off))) }
            _ => {}
        }
        let Some(k) = load() else { match r.recv() { Ok(c) => next = Some(c), Err(_) => return } continue };
        let from = Instant::now();
        let mut bad = false;
        if fresh { post(Msg::Discord(Ev::Link(Link::Wait))) }
        match Pipe::open() {
            Some(mut p) => { next = session(&mut p, &k, fresh, &mut see, &r, &net, &mut |e| { bad |= matches!(e, Ev::Link(Link::Fail(_))); post(Msg::Discord(e)) }); if !matches!(next, Some(Cmd::Again)) { post(Msg::Discord(Ev::Sala(None))) } if next.is_none() && !bad { post(Msg::Discord(Ev::Link(Link::Wait))) } }
            None => if fresh { bad = true; post(Msg::Discord(Ev::Link(Link::Fail("Abre Discord y vuelve a intentarlo.".into())))) },
        }
        fresh = false;
        if next.is_some() { continue }
        // Discord cerrado: se vuelve a mirar de vez en cuando. Si no ha dado permiso, no se insiste
        let wait = Duration::from_secs(if bad { 3600 * 24 } else if from.elapsed().as_secs() > 60 { 5 } else { 20 });
        let t = Instant::now();
        while t.elapsed() < wait { match r.recv_timeout(wait.saturating_sub(t.elapsed())) { Ok(c @ (Cmd::Join(..) | Cmd::Leave | Cmd::Again)) => { next = Some(c); break } Ok(Cmd::See(v)) => see = v, Ok(_) => {} Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break, Err(_) => return } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn who(id: &str, nick: &str) -> Value { json!({ "nick": nick, "volume": 100, "mute": false, "user": { "id": id, "username": "u" }, "voice_state": { "self_mute": false, "self_deaf": false, "mute": false, "deaf": false } }) }
    fn cmds(t: &mut Talk) -> Vec<String> { t.out.drain(..).map(|v| format!("{}{}", v["cmd"].as_str().unwrap(), v["evt"].as_str().map_or(String::new(), |e| format!(" {e}")))).collect() }
    #[test] fn una_llamada_entera() {
        let net = |b: &str| { assert!(b.contains("grant_type=authorization_code&code=abc&redirect_uri=http%3A%2F%2Flocalhost") && b.contains("client_secret=s%26s")); Ok(r#"{"access_token":"T","refresh_token":"R"}"#.to_string()) };
        let mut t = Talk::new(Keys { id: "1".into(), secret: "s&s".into(), ..Default::default() }, true);
        t.hear(&json!({ "cmd": "DISPATCH", "evt": "READY", "data": {} }), &net);
        assert_eq!(cmds(&mut t), ["AUTHORIZE"]);
        t.hear(&json!({ "cmd": "AUTHORIZE", "data": { "code": "abc" } }), &net);
        assert_eq!(t.out[0]["args"]["access_token"], "T"); t.out.clear();
        t.hear(&json!({ "cmd": "AUTHENTICATE", "data": { "user": { "id": "7", "username": "yo" } } }), &net);
        assert_eq!(cmds(&mut t), ["SUBSCRIBE VOICE_CHANNEL_SELECT", "SUBSCRIBE VOICE_SETTINGS_UPDATE", "GET_VOICE_SETTINGS", "GET_SELECTED_VOICE_CHANNEL"]);
        t.hear(&json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": { "id": "c1", "name": "General", "voice_states": [who("7", "Yo"), who("8", "Ana")] } }), &net);
        assert_eq!(cmds(&mut t).len(), 5);
        t.hear(&json!({ "cmd": "DISPATCH", "evt": "SPEAKING_START", "data": { "user_id": "8" } }), &net);
        t.hear(&json!({ "cmd": "DISPATCH", "evt": "VOICE_STATE_CREATE", "data": who("9", "Leo") }), &net);
        let s = t.sala.clone().unwrap();
        assert_eq!(s.people.iter().map(|p| (p.name.as_str(), p.talking, p.me)).collect::<Vec<_>>(), [("Yo", false, true), ("Ana", true, false), ("Leo", false, false)]);
        t.hear(&json!({ "cmd": "DISPATCH", "evt": "VOICE_STATE_DELETE", "data": who("8", "Ana") }), &net);
        assert_eq!(t.sala.as_ref().unwrap().people.len(), 2);
        t.order(Cmd::Hang);
        assert!(t.out[0]["cmd"] == "SELECT_VOICE_CHANNEL" && t.out[0]["args"]["channel_id"].is_null()); t.out.clear();
        t.hear(&json!({ "cmd": "DISPATCH", "evt": "VOICE_CHANNEL_SELECT", "data": { "channel_id": null } }), &net);
        assert!(t.sala.is_none() && cmds(&mut t).iter().all(|c| c.starts_with("UNSUBSCRIBE")));
    }
    /// En un servidor: la lista de canales, quién hay en cada uno y cambiarse sin perder lo que ya se sabía.
    #[test] fn canales() {
        let net = |_: &str| Err("no".to_string());
        let mut t = Talk::new(Keys::default(), false);
        t.me = "7".into(); t.on = true;
        let ch = |id: &str, pos: i64, who: Value| json!({ "id": id, "guild_id": "g", "type": 2, "name": id, "position": pos, "user_limit": 5, "voice_states": who });
        t.hear(&json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": ch("a", 1, json!([who("7", "Yo"), who("8", "Ana")])) }), &net);
        assert!(cmds(&mut t).contains(&"GET_GUILD".to_string()));
        t.tick(); assert!(t.out.is_empty());
        t.order(Cmd::See(true));
        assert_eq!(cmds(&mut t), ["GET_CHANNELS"]);
        t.hear(&json!({ "cmd": "GET_CHANNELS", "data": { "channels": [{ "id": "x", "name": "texto", "type": 0 }, { "id": "a", "name": "a", "type": 2 }, { "id": "b", "name": "b", "type": 2 }] } }), &net);
        assert_eq!(cmds(&mut t), ["GET_CHANNEL", "GET_CHANNEL"]);
        t.hear(&json!({ "cmd": "GET_CHANNEL", "data": ch("a", 1, json!([])) }), &net);
        t.hear(&json!({ "cmd": "GET_CHANNEL", "data": ch("b", 0, json!([who("9", "Leo")])) }), &net);
        let s = t.sala.clone().unwrap();
        assert_eq!(s.canales.iter().map(|c| (c.id.as_str(), c.people.len(), c.limit)).collect::<Vec<_>>(), [("b", 1, 5), ("a", 0, 5)]);
        t.tick(); assert_eq!(cmds(&mut t), ["GET_CHANNEL"]);
        t.order(Cmd::Go("b".into()));
        assert!(t.out[0]["args"] == json!({ "channel_id": "b", "force": true })); t.out.clear();
        t.hear(&json!({ "cmd": "SELECT_VOICE_CHANNEL", "data": ch("b", 0, json!([who("9", "Leo"), who("7", "Yo")])) }), &net);
        let s = t.sala.clone().unwrap();
        assert!(s.id == "b" && s.people.len() == 2 && s.canales.len() == 2 && s.canales[1].people.iter().map(|p| p.name.as_str()).eq(["Ana"]));
        t.hear(&json!({ "cmd": "SELECT_VOICE_CHANNEL", "evt": "ERROR", "data": { "code": 5000 } }), &net);
        assert!(t.tell.contains(&Ev::Cerrado) && t.sala.as_ref().unwrap().id == "b");
    }
    /// En una llamada directa: el chat solo si hay permiso, y el mensaje propio se da por enviado cuando Discord lo devuelve.
    #[test] fn chat() {
        let net = |_: &str| Err("no".to_string());
        let room = json!({ "id": "d", "type": 1, "name": "", "voice_states": [who("7", "Yo"), who("8", "Ana")] });
        let msg = |id: &str, who: &str, s: &str| json!({ "id": id, "content": s, "type": 0, "mentions": [{ "id": "8", "username": "ana" }], "author": { "id": who, "username": "u" } });
        for can in [false, true] {
            let mut t = Talk::new(Keys::default(), false);
            t.hear(&json!({ "cmd": "AUTHENTICATE", "data": { "user": { "id": "7", "username": "yo" }, "scopes": if can { json!(["rpc", "messages.read"]) } else { json!(["rpc"]) } } }), &net);
            t.out.clear(); t.tell.clear();
            t.hear(&json!({ "cmd": "GET_SELECTED_VOICE_CHANNEL", "data": room }), &net);
            let c = cmds(&mut t);
            assert_eq!(c.contains(&"SUBSCRIBE MESSAGE_CREATE".to_string()), can);
            assert!(t.sala.as_ref().unwrap().direct && t.sala.as_ref().unwrap().chat.is_none());
            if !can { continue }
            t.hear(&json!({ "cmd": "GET_CHANNEL", "data": { "id": "d", "type": 1, "messages": [msg("20", "8", "hola <@8> <:risa:55> 1<2"), msg("10", "7", "ey")] } }), &net);
            assert_eq!(t.sala.as_ref().unwrap().chat.as_ref().unwrap().iter().map(|m| (m.text.as_str(), m.me)).collect::<Vec<_>>(), [("ey", true), ("hola @ana :risa: 1<2", false)]);
            t.order(Cmd::Say("voy".into()));
            assert_eq!(cmds(&mut t), ["SELECT_TEXT_CHANNEL"]);
            t.hear(&json!({ "cmd": "SELECT_TEXT_CHANNEL", "data": { "id": "d" } }), &net);
            assert_eq!(t.tell, [Ev::Escribe(Some("voy".into()))]); t.tell.clear();
            t.hear(&json!({ "cmd": "DISPATCH", "evt": "MESSAGE_CREATE", "data": { "channel_id": "otro", "message": msg("30", "7", "voy") } }), &net);
            assert!(t.tell.is_empty());
            t.hear(&json!({ "cmd": "DISPATCH", "evt": "MESSAGE_CREATE", "data": { "channel_id": "d", "message": msg("30", "7", "voy") } }), &net);
            t.hear(&json!({ "cmd": "DISPATCH", "evt": "MESSAGE_DELETE", "data": { "channel_id": "d", "message": { "id": "10" } } }), &net);
            assert_eq!(t.tell, [Ev::Dicho]);
            assert_eq!(t.sala.as_ref().unwrap().chat.as_ref().unwrap().iter().map(|m| m.id).collect::<Vec<_>>(), [20, 30]);
        }
    }
    /// Una sesión caducada se renueva sola, y si no se puede no se molesta con una ventana en Discord.
    #[test] fn renovar() {
        let k = Keys { id: "1".into(), secret: "s".into(), access: "viejo".into(), refresh: "R".into() };
        let bad = json!({ "cmd": "AUTHENTICATE", "evt": "ERROR", "data": { "code": 4009 } });
        let mut t = Talk::new(k.clone(), false);
        t.hear(&bad, &|b| { assert!(b.contains("grant_type=refresh_token")); Ok(r#"{"access_token":"nuevo","refresh_token":"R2"}"#.into()) });
        assert_eq!(t.out[0]["args"]["access_token"], "nuevo");
        let mut t = Talk::new(k, false);
        t.hear(&bad, &|_| Err("no".into()));
        assert!(t.out.is_empty() && matches!(t.tell[..], [Ev::Link(Link::Fail(_))]));
    }
    #[test] fn fotos() {
        assert_eq!(pic_of("80351110224678912", "a_8342729096ea3675"), "avatars/80351110224678912/a_8342729096ea3675.png?size=64");
        assert_eq!(pic_of("80351110224678912", ""), format!("embed/avatars/{}.png", (80351110224678912u64 >> 22) % 6));
        assert!(pic_of("8", "../x").starts_with("embed/") && pic_of("../8", "ab").is_empty());
    }
    #[test] fn trozos() {
        let mut b = vec![1, 0, 0, 0, 2, 0, 0, 0, b'{'];
        assert!(frame(&mut b).unwrap().is_none());
        b.extend(b"}\x01"); assert_eq!(frame(&mut b).unwrap(), Some((1, json!({})))); assert_eq!(b, [1]);
        assert!(frame(&mut vec![1, 0, 0, 0, 255, 255, 255, 255]).is_err());
    }
    /// Pregunta al Discord de verdad, sin cambiar nada, y enseña solo la forma de lo que contesta: ni nombres ni mensajes.
    #[test] #[ignore] fn sonda() {
        let Some(k) = load() else { return println!("sin conectar") };
        let mut p = Pipe::open().expect("Discord cerrado");
        fn wait(p: &mut Pipe, cmd: &str) -> Value { let t = Instant::now(); while t.elapsed().as_secs() < 8 { match p.take() { Ok(Some((1, v))) if v["cmd"] == cmd => return v, Ok(Some((3, v))) => { let _ = p.put(4, &v); } Ok(Some(_)) => {} Ok(None) => std::thread::sleep(Duration::from_millis(10)), Err(e) => panic!("{e}") } } panic!("{cmd}: sin respuesta") }
        fn form(v: &Value) -> String { match v { Value::Object(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{k}:{}", form(v))).collect::<Vec<_>>().join(" ")), Value::Array(a) => format!("[{} x {}]", a.len(), a.first().map_or("-".into(), form)), Value::String(s) => format!("texto{}", s.len()), v => v.to_string() } }
        p.put(0, &json!({ "v": 1, "client_id": k.id })).unwrap(); wait(&mut p, "DISPATCH");
        let mut n = 0;
        let mut ask = |p: &mut Pipe, cmd: &str, args: Value, evt: Option<&str>| { n += 1; let mut v = json!({ "nonce": n.to_string(), "cmd": cmd, "args": args }); if let Some(e) = evt { v["evt"] = e.into() } let t = Instant::now(); p.put(1, &v).unwrap(); let r = wait(p, cmd); (r, t.elapsed().as_millis()) };
        let a = ask(&mut p, "AUTHENTICATE", json!({ "access_token": k.access }), None).0;
        if a["evt"] == "ERROR" { return println!("la sesión no vale: {}", a["data"]["code"]) }
        println!("permisos {}", a["data"]["scopes"]);
        let v = ask(&mut p, "GET_VOICE_SETTINGS", json!({}), None).0;
        println!("ajustes de voz: silenciado {} sordo {}; para hablar: {} {}", v["data"]["mute"], v["data"]["deaf"], v["data"]["mode"]["type"], v["data"]["mode"]["shortcut"]);
        let c = ask(&mut p, "GET_SELECTED_VOICE_CHANNEL", json!({}), None).0;
        println!("sala: {}", form(&c["data"]));
        if c["data"].is_null() { return }
        if let Some(g) = c["data"]["guild_id"].as_str() {
            let (l, ms) = ask(&mut p, "GET_CHANNELS", json!({ "guild_id": g }), None);
            println!("canales en {ms} ms, error {}: {}", l["evt"], form(&l["data"]));
            let v: Vec<&Value> = l["data"]["channels"].as_array().map(|a| a.iter().collect()).unwrap_or_default();
            println!("tipos {:?}", v.iter().map(|c| c["type"].as_i64().unwrap_or(-1)).collect::<Vec<_>>());
            for c in v.iter().filter(|c| c["type"] == 2 || c["type"] == 13).take(12) {
                let (d, ms) = ask(&mut p, "GET_CHANNEL", json!({ "channel_id": c["id"] }), None);
                let (s, _) = ask(&mut p, "SUBSCRIBE", json!({ "channel_id": c["id"] }), Some("VOICE_STATE_CREATE"));
                println!("  voz {ms} ms, error {} {}: sitio {} tope {} gente {} mensajes {} | avisos: {} {}", d["evt"], d["data"]["code"], d["data"]["position"], d["data"]["user_limit"], form(&d["data"]["voice_states"]).chars().take(40).collect::<String>(), form(&d["data"]["messages"]).chars().take(200).collect::<String>(), s["evt"], s["data"]["code"]);
            }
        }
    }
}
