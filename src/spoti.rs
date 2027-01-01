//! Spotify: poner una canción, un artista, un disco o una lista por su nombre. Lo hace su propio programa de órdenes
//! (`spotify_cli`, que viene con la app de Windows) con la sesión que ya hay abierta: sin claves ni permisos nuevos.
use crate::frases::plain;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Que { #[default] Algo, Cancion, Artista, Disco, Lista, Favoritas }
/// Lo que se pide. `queue`: detrás de lo que suena, en vez de ahora.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Pide { pub que: Que, pub name: String, pub by: String, /** Altavoz; vacío es este PC. */ pub at: String, pub mix: Option<bool>, pub queue: bool }
impl Pide {
    pub fn label(&self) -> String {
        let n = if self.by.is_empty() { self.name.clone() } else { format!("{} de {}", self.name, self.by) };
        match self.que { Que::Favoritas => "Tus canciones favoritas".into(), _ if self.queue => format!("«{n}» a la cola"), Que::Lista => format!("Lista «{n}»"), Que::Disco => format!("Disco «{n}»"), _ => format!("«{n}»") }
    }
    /// «pon la lista de correr en aleatorio», «ponme algo de estopa», «pon thunderstruck en spotify». Llega en minúsculas y sin acentos.
    pub fn parse(t: &[&str]) -> Option<Pide> {
        // «pon Discord delante de Spotify» habla de ventanas
        if t.len() > 3 && matches!(t[t.len() - 3..], ["delante" | "encima" | "detras" | "debajo", "de", "spotify"]) { return None }
        let all = t.join(" ");
        if let Some(n) = cut(&all, &["anade", "anademe", "mete", "pon", "ponme"]).and_then(|s| { let s = tail(s, &["en spotify", "de spotify"]).unwrap_or(s); tail(s, &["a la cola", "en la cola", "en cola"]) }) {
            let n = cut(n, &["la cancion", "el tema"]).unwrap_or(n);
            return (!n.is_empty() && !n.contains(" y ")).then(|| Pide { que: Que::Cancion, name: n.into(), queue: true, ..Default::default() });
        }
        let mut s = cut(&all, &["ponme", "ponnos", "pon", "poner", "reproduce", "reproduceme", "quiero escuchar", "quiero oir"])?;
        // Con otra orden detrás, que se partan
        let w: Vec<&str> = s.split(' ').collect();
        if w.windows(2).any(|p| matches!(p[0], "y" | "luego") && (crate::habla::starts(p[1]) || matches!(p[1], "luego" | "despues" | "apaga" | "bloquea" | "avisame"))) { return None }
        let mut p = Pide::default();
        let mut here = false;
        loop {
            if let Some(r) = tail(s, &["en aleatorio", "en modo aleatorio", "aleatoriamente", "mezclada", "mezcladas"]) { p.mix = Some(true); s = r }
            else if let Some(r) = tail(s, &["en spotify", "de spotify", "en el spotify"]) { here = true; s = r }
            else { break }
        }
        if ["mis favoritas", "mis canciones favoritas", "mis canciones", "mis me gusta", "las que me gustan", "las canciones que me gustan", "canciones que me gustan", "mi musica"].contains(&s) { p.que = Que::Favoritas; return Some(p) }
        let s = cut(s, &["la", "el", "mi", "una", "un"]).unwrap_or(s);
        let (que, n) = if let Some(r) = cut(s, &["lista de reproduccion", "playlist", "lista"]) { (Que::Lista, cut(r, &["que se llama", "llamada", "de"]).unwrap_or(r)) }
            else if let Some(r) = cut(s, &["cancion que se llama", "cancion"]) { (Que::Cancion, r) }
            else if let Some(r) = cut(s, &["disco", "album"]) { (Que::Disco, r) }
            else if let Some(r) = cut(s, &["algo de", "musica de", "canciones de", "temas de", "temazos de"]) { (Que::Artista, r) }
            else if here { (Que::Algo, s) } else { return None };
        // «… para animarme un poco» cuenta el motivo, no es parte del nombre
        let n = n.match_indices(" para ").find(|(k, _)| n[k + 6..].split(' ').next().is_some_and(|w| ["arme", "erme", "irme", "arnos", "ernos", "irnos"].iter().any(|e| w.len() > 5 && w.ends_with(e)))).map_or(n, |(k, _)| &n[..k]);
        // «la lista de tareas» es otra cosa, y «algo de música» lo que sea
        if n.is_empty() || matches!(n, "musica" | "tareas" | "la compra" | "spotify" | "fondo") || (que == Que::Artista && cut(n, &["fondo", "la", "los"]).is_some_and(|r| r.is_empty() || matches!(r, "tele" | "radio"))) { return None }
        p.que = que; p.name = n.into();
        Some(p)
    }
}
fn cut<'a>(s: &'a str, v: &[&str]) -> Option<&'a str> { v.iter().find_map(|h| { let r = s.strip_prefix(h)?; (r.is_empty() || r.starts_with(' ')).then(|| r.trim_start()) }) }
fn tail<'a>(s: &'a str, v: &[&str]) -> Option<&'a str> { v.iter().find_map(|h| s.strip_suffix(h)?.strip_suffix(' ')) }

// ───────────── El programa de órdenes ─────────────
fn exe(name: &str) -> Option<PathBuf> {
    let d = |v: &str, p: &str| std::env::var_os(v).map(|d| PathBuf::from(d).join(p));
    [d("LOCALAPPDATA", r"Microsoft\WindowsApps"), d("APPDATA", "Spotify")].into_iter().flatten().map(|d| d.join(name)).find(|p| std::fs::symlink_metadata(p).is_ok())
}
pub fn here() -> bool { exe("spotify_cli.exe").is_some() }
/// Una orden, con tope de tiempo: si Spotify se queda colgado, la barra no.
fn run(a: &[&str]) -> Result<String, String> {
    use std::{io::Read, os::windows::process::CommandExt, process::*};
    let e = exe("spotify_cli.exe").ok_or("Este Spotify no se deja manejar. Hace falta la app de Spotify para Windows al día")?;
    let mut c = Command::new(e).args(a).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(0x0800_0000).spawn().map_err(|_| "Spotify no contesta")?;
    let (mut o, mut r) = (c.stdout.take().unwrap(), c.stderr.take().unwrap());
    let o = std::thread::spawn(move || { let mut b = vec![]; let _ = o.read_to_end(&mut b); b });
    let r = std::thread::spawn(move || { let mut b = vec![]; let _ = r.read_to_end(&mut b); b });
    let t = Instant::now();
    let ok = loop { match c.try_wait() { Ok(Some(s)) => break s.success(), Ok(None) if t.elapsed().as_secs() < 12 => std::thread::sleep(Duration::from_millis(15)), _ => { let _ = c.kill(); let _ = c.wait(); return Err("Spotify tarda demasiado en contestar".into()) } } };
    let (o, r) = (o.join().unwrap_or_default(), r.join().unwrap_or_default());
    if ok { Ok(String::from_utf8_lossy(&o).into()) } else { Err(String::from_utf8_lossy(&r).trim().chars().take(160).collect()) }
}
// ───────────── Su volumen ─────────────
pub enum Vol { Read, Set(f32), Step(f32) }
static NOVOL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// ¿Se le puede tocar su propio volumen? Un Spotify antiguo no sabe.
pub fn has_vol() -> bool { !NOVOL.load(std::sync::atomic::Ordering::Relaxed) && here() }
/// El del aparato donde está sonando; si no suena en ninguno, el de este PC.
fn level(d: &Value) -> Option<f32> { let v = d["devices"].as_array()?; let x = v.iter().find(|x| x["is_active"] == true).or_else(|| v.iter().find(|x| x["is_self"] == true))?; Some((x["volume"].as_f64()? / 100.0) as f32) }
/// Cada orden tarda un cuarto de segundo: van por su hilo y de un arrastre solo cuenta lo último.
pub fn vol(c: Vol) {
    use std::sync::{mpsc::*, OnceLock, Mutex};
    static TX: OnceLock<Mutex<Sender<Vol>>> = OnceLock::new();
    let t = TX.get_or_init(|| { let (t, r) = channel(); std::thread::spawn(move || vol_run(r)); Mutex::new(t) });
    if let Ok(t) = t.lock() { let _ = t.send(c); }
}
fn vol_run(rx: std::sync::mpsc::Receiver<Vol>) {
    let post = |v, show| crate::bus::post(crate::bus::Msg::MusVol(v, show));
    let mut now: Option<(f32, Instant)> = None;
    while let Ok(c) = rx.recv() {
        let (set, step, read) = sum(std::iter::once(c).chain(rx.try_iter()));
        let set = match (set, step) {
            (Some(v), _) => Some(v),
            (None, d) if d != 0.0 => { if now.is_none_or(|n| n.1.elapsed().as_secs() > 5) { now = ask(&["devices"]).ok().and_then(|d| level(&d)).map(|v| (v, Instant::now())) } now.map(|n| (n.0 + d).clamp(0.0, 1.0)) }
            _ => None,
        };
        if let Some(v) = set {
            if step != 0.0 { post(v, true) }
            now = Some((v, Instant::now()));
            if run(&["volume", &format!("{v:.2}")]).is_err_and(|e| { let e = e.to_lowercase(); e.contains("usage") || e.contains("unknown") || e.contains("unrecognized") }) { NOVOL.store(true, std::sync::atomic::Ordering::Relaxed) }
        } else if read { now = ask(&["devices"]).ok().and_then(|d| level(&d)).map(|v| (v, Instant::now())); if let Some(n) = now { post(n.0, false) } }
    }
}
/// Junta lo que se haya acumulado: a dónde ponerlo, cuánto moverlo y si hay que leerlo.
fn sum(v: impl Iterator<Item = Vol>) -> (Option<f32>, f32, bool) {
    let (mut set, mut step, mut read): (Option<f32>, f32, bool) = (None, 0.0, false);
    for c in v { match c { Vol::Read => read = true, Vol::Set(v) => { set = Some(v.clamp(0.0, 1.0)); step = 0.0 } Vol::Step(d) => match &mut set { Some(v) => *v = (*v + d).clamp(0.0, 1.0), None => step += d } } }
    (set, step, read)
}
fn ask(a: &[&str]) -> Result<Value, String> { let mut v = a.to_vec(); v.extend(["--format", "json"]); serde_json::from_str(&run(&v)?).map_err(|_| "Spotify ha contestado algo raro".into()) }
/// Abierto y con la sesión iniciada. Si está cerrado lo abre minimizado y le espera.
fn wake() -> Result<bool, String> {
    let on = || ask(&["status"]).ok().map(|v| v["logged_in"] == true);
    match on() { Some(true) => return Ok(false), Some(false) => return Err("En Spotify no hay ninguna sesión iniciada. Ábrelo y entra con tu cuenta".into()), None => {} }
    if !here() { run(&[])?; }
    let e = exe("Spotify.exe").ok_or("No encuentro Spotify")?;
    std::process::Command::new(e).arg("--minimized").spawn().map_err(|_| "Spotify no se abre")?;
    let t = Instant::now();
    while t.elapsed().as_secs() < 20 { std::thread::sleep(Duration::from_millis(400)); if on() == Some(true) { return Ok(true) } }
    Err("Spotify no termina de abrirse, o no tiene la sesión iniciada".into())
}

// ───────────── Encontrar lo que se pide ─────────────
fn words(s: &str) -> Vec<String> { plain(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() }
/// Lo que se parecen dos nombres, de 0 a 100. Los adornos (emojis, signos, artículos) no cuentan.
fn like(ask: &str, name: &str) -> u32 {
    let small = |w: &String| !matches!(w.as_str(), "de" | "la" | "el" | "los" | "las" | "mi" | "lista" | "playlist" | "the" | "y");
    let (a, b) = (words(ask), words(name));
    if a.is_empty() || b.is_empty() { return 0 }
    if a == b || a.concat() == b.concat() { return 100 }
    let (a, b): (Vec<String>, Vec<String>) = (a.into_iter().filter(small).collect(), b.into_iter().filter(small).collect());
    if a.is_empty() || b.is_empty() { return 0 }
    if a == b { return 97 }
    // Con una letra de más o de menos, que el oído falla
    let same = |x: &String, y: &String| x == y || (x.chars().count() > 3 && near(x, y));
    let hit = a.iter().filter(|x| b.iter().any(|y| same(x, y))).count();
    if hit == a.len() { return 90 - (b.len() - hit.min(b.len())).min(20) as u32 }
    (hit * 60 / a.len().max(b.len())) as u32
}
/// Como mucho una letra distinta (dos en palabras largas).
fn near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let max = if a.len().max(b.len()) > 7 { 2 } else { 1 };
    if a.len().abs_diff(b.len()) > max { return false }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() { let mut prev = row[0]; row[0] = i + 1; for (j, y) in b.iter().enumerate() { let v = (prev + (x != y) as usize).min(row[j] + 1).min(row[j + 1] + 1); prev = row[j + 1]; row[j + 1] = v } }
    row[b.len()] <= max
}
struct Cosa { uri: String, name: String, by: String }
fn things(v: &Value) -> Vec<Cosa> {
    let s = |x: &Value| x.as_str().unwrap_or("").to_string();
    v.as_array().into_iter().flatten().map(|x| Cosa { uri: s(&x["uri"]), name: s(&x["name"]), by: x["artists"].as_array().filter(|a| !a.is_empty()).map_or(s(&x["author"]), |a| a.iter().filter_map(|a| a.as_str()).collect::<Vec<_>>().join(", ")) }).filter(|c| c.uri.starts_with("spotify:")).collect()
}
fn search(q: &str, kind: &str) -> Result<Value, String> { let mut a = vec!["search", q, "--limit", "8"]; if !kind.is_empty() { a.extend(["--type", kind]) } ask(&a) }
/// Las listas de la persona: las suyas y las que sigue.
fn lists() -> Result<Vec<Cosa>, String> { Ok(things(&ask(&["library", "list", "--type", "playlist", "--limit", "400"])?["items"])) }
fn best(ask: &str, v: Vec<Cosa>) -> Option<(u32, Cosa)> { v.into_iter().map(|c| (like(ask, &c.name), c)).fold(None, |b: Option<(u32, Cosa)>, x| if b.as_ref().is_none_or(|b| x.0 > b.0) { Some(x) } else { b }) }
fn pick(p: &Pide) -> Result<(Cosa, Que), String> {
    let none = || format!("En Spotify no sale nada con {}", p.label());
    let by = |v: Vec<Cosa>| { let k = if p.by.is_empty() { 0 } else { v.iter().position(|c| like(&p.by, &c.by) >= 60).unwrap_or(0) }; v.into_iter().nth(k) };
    let q = format!("{} {}", p.name, p.by); let q = q.trim();
    let cat = |k: &str, kind: &str| -> Result<Vec<Cosa>, String> { Ok(things(&search(q, kind)?[k])) };
    Ok(match p.que {
        Que::Favoritas => { let u = ask(&["me"])?["username"].as_str().unwrap_or("").to_string(); if u.is_empty() { return Err("Spotify no dice de quién es la cuenta".into()) } (Cosa { uri: format!("spotify:user:{u}:collection"), name: "Tus canciones favoritas".into(), by: String::new() }, p.que) }
        // Primero las suyas; una pública solo si ninguna se parece
        Que::Lista => match best(&p.name, lists()?) { Some((n, c)) if n >= 60 => (c, p.que), _ => (cat("playlists", "playlist")?.into_iter().next().ok_or_else(none)?, p.que) },
        Que::Artista => (cat("artists", "artist")?.into_iter().next().ok_or_else(none)?, p.que),
        Que::Disco => (by(cat("albums", "album")?).ok_or_else(none)?, p.que),
        Que::Cancion => (by(cat("tracks", "track")?).ok_or_else(none)?, p.que),
        Que::Algo => {
            if let Some((_, c)) = best(&p.name, lists()?).filter(|b| b.0 >= 90) { return Ok((c, Que::Lista)) }
            let v = search(q, "")?;
            let first = v["categories_order"].as_array().into_iter().flatten().filter_map(|c| c.as_str()).chain(["tracks", "artists", "albums", "playlists"]).find_map(|k| Some((things(&v[k]).into_iter().next()?, match k { "tracks" => Que::Cancion, "artists" => Que::Artista, "albums" => Que::Disco, "playlists" => Que::Lista, _ => return None })));
            first.ok_or_else(none)?
        }
    })
}
/// Lo busca y lo pone. Devuelve lo que ha puesto de verdad, que puede no ser lo que se dijo. Tarda un par de segundos: en su propio hilo.
pub fn put(p: &Pide) -> Result<String, String> {
    let fresh = wake()?;
    let (c, que) = pick(p)?;
    let show = if c.by.is_empty() || matches!(que, Que::Lista | Que::Artista) { c.name.clone() } else { format!("{} — {}", c.name, c.by) };
    if p.queue { if que != Que::Cancion { return Err("A la cola solo se añaden canciones sueltas".into()) } return run(&["queue", "add", &c.uri]).map(|_| format!("{show}, en la cola")).map_err(|e| bad(&e)) }
    let d = ask(&["devices"]).unwrap_or(json!({}));
    let v: Vec<(&str, &str, bool)> = d["devices"].as_array().into_iter().flatten().filter_map(|x| Some((x["device_id"].as_str()?, x["name"].as_str()?, x["is_self"] == true))).collect();
    let at = if p.at.is_empty() { v.iter().find(|x| x.2) } else {
        Some(v.iter().map(|x| (like(&p.at, x.1), x)).max_by_key(|x| x.0).filter(|x| x.0 >= 60).ok_or_else(|| { let mut n: Vec<&str> = v.iter().map(|x| x.1).collect(); n.dedup(); format!("No veo ese altavoz. Hay: {}", n.join(", ")) })?.1)
    };
    let mut a = vec!["play", c.uri.as_str()];
    if let Some(x) = at { a.extend(["--device", x.0]) }
    if let Some(m) = p.mix { let _ = run(&["shuffle", if m { "on" } else { "off" }]); }
    let t = Instant::now();
    // Recién abierto tarda un poco en dejarse
    loop { match run(&a) { Ok(_) => break, Err(_) if fresh && t.elapsed().as_secs() < 8 => std::thread::sleep(Duration::from_millis(700)), Err(e) => return Err(bad(&e)) } }
    if let Some(m) = p.mix { let _ = run(&["shuffle", if m { "on" } else { "off" }]); }
    Ok(match at { Some(x) if !p.at.is_empty() => format!("{show}, en {}", x.1), _ => show })
}
// ───────────── Para las rutinas ─────────────
pub fn my_lists() -> Vec<(String, String)> { lists().unwrap_or_default().into_iter().take(200).map(|c| (c.uri, c.name)).collect() }
fn context() -> Option<String> { let v = ask(&["now-playing"]).ok()?; let c = &v["currently_playing"]; (c["is_playing"] == true).then(|| c["context_description"].as_str().unwrap_or("").trim().to_string()).filter(|s| !s.is_empty()) }
/// La lista suya que está sonando.
pub fn now_list() -> Option<(String, String)> { let c = context()?; let c = c.rsplit(": ").next().unwrap_or(&c).to_string(); best(&c, lists().ok()?).filter(|b| b.0 >= 97).map(|b| (b.1.uri, b.1.name)) }
/// Pone una lista guardada. Si ya está sonando, no la empieza de nuevo.
pub fn put_list(l: &(String, String)) -> Result<(), String> {
    let fresh = wake()?;
    if !fresh && context().is_some_and(|c| like(&l.1, c.rsplit(": ").next().unwrap_or(&c)) >= 97) { return Ok(()) }
    let d = ask(&["devices"]).unwrap_or(json!({}));
    let me = d["devices"].as_array().into_iter().flatten().find(|x| x["is_self"] == true).and_then(|x| x["device_id"].as_str()).map(String::from);
    let mut a = vec!["play", l.0.as_str()];
    if let Some(m) = &me { a.extend(["--device", m]) }
    let t = Instant::now();
    loop { match run(&a) { Ok(_) => return Ok(()), Err(_) if fresh && t.elapsed().as_secs() < 8 => std::thread::sleep(Duration::from_millis(700)), Err(e) => return Err(bad(&e)) } }
}
fn bad(e: &str) -> String { if e.to_lowercase().contains("premium") { "Spotify solo deja elegir canciones con Premium".into() } else { "Spotify no ha querido ponerlo. Puede hacer falta Premium".into() } }
/// Para Claude: qué listas hay y qué altavoces.
pub fn all() -> Result<String, String> {
    wake()?;
    let l: Vec<String> = lists()?.into_iter().take(150).map(|c| c.name).collect();
    let d = ask(&["devices"]).unwrap_or(json!({}));
    let mut n: Vec<&str> = d["devices"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str()).collect(); n.sort(); n.dedup();
    Ok(format!("Sus listas:\n{}\nAltavoces: {}", l.join("\n"), n.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &str) -> Option<(Que, String)> { let s = plain(s); Pide::parse(&s.split(' ').collect::<Vec<_>>()).map(|p| (p.que, p.name)) }
    #[test] fn frases() {
        for (s, q, n) in [("pon la canción bohemian rhapsody de queen", Que::Cancion, "bohemian rhapsody de queen"), ("ponme algo de estopa", Que::Artista, "estopa"), ("pon música de rosalía", Que::Artista, "rosalia"), ("ponme algo de estopa para animarme un poco", Que::Artista, "estopa"), ("pon la canción para siempre", Que::Cancion, "para siempre"), ("pon la canción flores para maria", Que::Cancion, "flores para maria"), ("pon mi lista de correr", Que::Lista, "correr"), ("reproduce la playlist chill", Que::Lista, "chill"), ("pon la lista de reproducción verano 2026", Que::Lista, "verano 2026"),
            ("pon mis favoritas", Que::Favoritas, ""), ("pon las canciones que me gustan en spotify", Que::Favoritas, ""), ("pon el disco thriller", Que::Disco, "thriller"), ("pon thunderstruck en spotify", Que::Algo, "thunderstruck"), ("pon la lista chill en aleatorio en spotify", Que::Lista, "chill"), ("pon la canción tú y yo", Que::Cancion, "tu y yo")] { assert_eq!(p(s), Some((q, n.into())), "{s}") }
        for s in ["pon la plantilla mitades", "pon spotify", "pon algo tranquilo", "abre la lista chill", "pon la lista", "pon algo de música", "pon la lista chill y abre discord", "pon la lista de tareas", "pon spotify en la pantalla 2", "la lista chill"] { assert_eq!(p(s), None, "{s}") }
        assert_eq!(Pide::parse(&["pon", "la", "lista", "chill", "en", "aleatorio"]).unwrap().mix, Some(true));
        let c = Pide::parse(&["anade", "la", "cancion", "thunderstruck", "a", "la", "cola"]).unwrap(); assert!(c.queue && c.name == "thunderstruck" && c.que == Que::Cancion);
        assert!(Pide::parse(&["anade", "leche", "a", "la", "compra"]).is_none() && Pide::parse(&["anade", "a", "la", "cola"]).is_none());
    }
    #[test] fn volumen() {
        assert_eq!(sum([Vol::Set(0.2), Vol::Read, Vol::Set(0.5), Vol::Step(0.1)].into_iter()), (Some(0.6), 0.0, true));
        assert_eq!(sum([Vol::Step(0.25), Vol::Step(0.25)].into_iter()), (None, 0.5, false));
        let d = json!({"devices": [{"is_self": true, "is_active": false, "volume": 100}, {"is_self": false, "is_active": true, "volume": 16}]});
        assert!((level(&d).unwrap() - 0.16).abs() < 0.001);
        assert_eq!(level(&json!({"devices": [{"is_self": true, "volume": 80}, {"is_self": false, "is_active": false, "volume": 16}]})), Some(0.8));
    }
    /// Con el Spotify de verdad: lo baja un poco y lo deja como estaba.
    #[test] #[ignore] fn volumen_de_verdad() {
        let read = || ask(&["devices"]).ok().and_then(|d| level(&d)).unwrap();
        let was = read(); let to = if was > 0.5 { was - 0.1 } else { was + 0.1 };
        let t = Instant::now(); vol(Vol::Set(to)); std::thread::sleep(Duration::from_millis(1500)); let got = read();
        vol(Vol::Set(was)); std::thread::sleep(Duration::from_millis(1500)); let back = read();
        println!("estaba {was}, pedido {to}, puesto {got}, al volver {back}, {:?}", t.elapsed());
        assert!((got - to).abs() < 0.03 && (back - was).abs() < 0.03);
    }
    #[test] fn parecidos() {
        let v = ["Correr 🏃 2026", "mezclita_chill.flac", "Chill", "Para estudiar", "vintage/ cozy  halloween 🎃"];
        let b = |s: &str| best(s, v.iter().map(|n| Cosa { uri: String::new(), name: n.to_string(), by: String::new() }).collect()).filter(|b| b.0 >= 60).map(|b| b.1.name);
        assert_eq!(b("chill").as_deref(), Some("Chill")); assert_eq!(b("correr").as_deref(), Some("Correr 🏃 2026")); assert_eq!(b("la de estudiar").as_deref(), Some("Para estudiar"));
        assert_eq!(b("mezclita chill").as_deref(), Some("mezclita_chill.flac")); assert_eq!(b("vintage halowen").as_deref(), Some("vintage/ cozy  halloween 🎃")); assert_eq!(b("heavy metal"), None);
    }
    /// Con el Spotify de verdad, sin poner nada: solo busca. Los nombres de las listas no se enseñan.
    #[test] #[ignore] fn busca_de_verdad() {
        let t = Instant::now();
        println!("abierto: {:?}", wake());
        for (q, n, b) in [(Que::Cancion, "bohemian rhapsody", "queen"), (Que::Artista, "estopa", ""), (Que::Disco, "thriller", "michael jackson"), (Que::Algo, "thunderstruck", ""), (Que::Algo, "rosalia", "")] { let c = pick(&Pide { que: q, name: n.into(), by: b.into(), ..Default::default() }).unwrap(); println!("{n}: {} — {} {:?} {}", c.0.name, c.0.by, c.1, c.0.uri) }
        let l = lists().unwrap();
        let ok = l.iter().filter(|c| best(&plain(&c.name), lists_copy(&l)).is_some_and(|b| b.1.uri == c.uri || b.1.name == c.name)).count();
        println!("listas {} · se encuentran por su nombre {ok} · {} ms", l.len(), t.elapsed().as_millis());
        assert!(pick(&Pide { que: Que::Favoritas, ..Default::default() }).unwrap().0.uri.ends_with(":collection"));
    }
    fn lists_copy(l: &[Cosa]) -> Vec<Cosa> { l.iter().map(|c| Cosa { uri: c.uri.clone(), name: c.name.clone(), by: c.by.clone() }).collect() }
    /// Pone de verdad, sin sonido, y lo deja como estaba. Solo si no hay nada sonando.
    #[test] #[ignore] fn pone_de_verdad() {
        let now = || { let n = ask(&["now-playing"]).unwrap_or(json!({})); let c = &n["currently_playing"]; (c["uri"].as_str().unwrap_or("").to_string(), c["description"].as_str().unwrap_or("").to_string(), c["is_playing"] == true) };
        let was = now();
        assert!(!was.2, "está sonando algo: no se toca");
        run(&["volume", "0"]).unwrap();
        let mut bad = vec![];
        for (t, want) in [("pon la cancion bohemian rhapsody de queen", "Queen"), ("pon algo de estopa", "Estopa"), ("pon mis canciones favoritas", "")] {
            let t0 = Instant::now();
            let r = put(&Pide::parse(&t.split(' ').collect::<Vec<_>>()).unwrap());
            std::thread::sleep(Duration::from_millis(900));
            let n = now();
            println!("{t}: {r:?} en {} ms · suena {} · bien {}", t0.elapsed().as_millis() - 900, n.2, n.1.contains(want));
            if r.is_err() || !n.2 || !n.1.contains(want) { bad.push(t) }
        }
        if !was.0.is_empty() { let _ = run(&["play", &was.0]); std::thread::sleep(Duration::from_millis(500)); }
        let _ = run(&["pause"]); std::thread::sleep(Duration::from_millis(400));
        run(&["volume", "1.0"]).unwrap();
        println!("al acabar: misma canción {} · sonando {}", now().0 == was.0, now().2);
        assert!(bad.is_empty(), "{bad:?}");
    }
}
