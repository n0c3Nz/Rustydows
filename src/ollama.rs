//! Ollama como fuente de modelos: su nube entiende lo mismo que la de Anthropic, así que Claude Code habla con ella sin saberlo.
//! La clave se guarda cifrada con la cuenta de Windows, aparte de los ajustes, y solo se manda a ollama.com.
use crate::bus::{post, Msg};
use crate::state::dir;
use serde_json::{json, Value};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Networking::WinHttp::*;

/// Delante del nombre de un modelo: es de Ollama y no de Claude.
pub const PRE: &str = "ollama:";
/// Los ligeros que saben usar funciones: aquí cuenta más la prisa que otra cosa.
pub const SUGIERE: [&str; 4] = ["glm-5.3-flash", "minimax-m3.1-flash", "mimo-v2.6-flash", "deepseek-v4.1-flash"];
/// El modelo elegido no deja apagar el paso de pensar.
pub static PIENSA: AtomicBool = AtomicBool::new(false);
/// Cómo ha ido la prueba: nada, en ello, lo que tarda en pedir la primera acción (ms), contesta pero no usa las funciones, o por qué no.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Prueba { #[default] Nada, Va, Bien(u32), Sin, Mal(String) }

fn file() -> std::path::PathBuf { dir().join("ollama.clave") }
static CLAVE: Mutex<Option<Option<String>>> = Mutex::new(None);
pub fn key() -> Option<String> { CLAVE.lock().ok()?.get_or_insert_with(|| crate::porta::read_sealed(&file()).and_then(|b| String::from_utf8(b).ok()).filter(|k| !k.is_empty())).clone() }
/// Guarda la clave, o la olvida.
pub fn set_key(k: Option<&str>) -> bool {
    let ok = match k { Some(k) => crate::porta::write(&file(), k.as_bytes()), None => !file().exists() || std::fs::remove_file(file()).is_ok() };
    if ok { if let Ok(mut c) = CLAVE.lock() { *c = Some(k.map(Into::into)) } }
    ok
}
/// Una clave copiada con espacios o saltos de línea sigue valiendo.
pub fn clean_key(t: &str) -> String { t.chars().filter(|c| c.is_ascii_graphic()).collect() }
/// Lo que puede llevar el nombre de un modelo.
pub fn clean_model(t: &str) -> String { t.trim().trim_start_matches('-').chars().filter(|c| c.is_ascii_alphanumeric() || "._:/-".contains(*c)).take(80).collect() }
fn site() -> String {
    // Pruebas: un servidor de mentira en este mismo PC
    #[cfg(debug_assertions)] if let Ok(s) = std::env::var("RUSTY_OLLAMA") { return s }
    "https://ollama.com".into()
}
/// Deja a Claude Code hablando con Ollama y con ese modelo para todo. La cuenta de Claude no se usa.
pub fn env(c: &mut Command, model: &str) -> std::result::Result<(), String> {
    let k = key().ok_or("Falta la clave de Ollama. Se pone en Ajustes > Claude y voz")?;
    for (n, _) in std::env::vars_os() { if n.to_string_lossy().to_uppercase().starts_with("ANTHROPIC") { c.env_remove(n); } }
    c.env("ANTHROPIC_BASE_URL", site()).env("ANTHROPIC_AUTH_TOKEN", k).env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");
    // Con una clave mala lo intentaría diez veces, varios minutos y sin decir nada
    c.env("CLAUDE_CODE_MAX_RETRIES", "1").env("API_TIMEOUT_MS", "60000");
    for n in ["ANTHROPIC_MODEL", "ANTHROPIC_SMALL_FAST_MODEL", "ANTHROPIC_DEFAULT_HAIKU_MODEL", "ANTHROPIC_DEFAULT_SONNET_MODEL", "ANTHROPIC_DEFAULT_OPUS_MODEL"] { c.env(n, model); }
    if !PIENSA.load(Relaxed) { c.env("CLAUDE_CODE_EXTRA_BODY", crate::ia::SEGUIDO); }
    Ok(())
}
/// Lo que se cuenta cuando Ollama contesta con un error.
pub fn why(t: &str) -> String {
    let p = crate::frases::plain(t);
    let has = |v: &[&str]| v.iter().any(|k| p.contains(k));
    if has(&["401", "unauthorized", "authenticat", "api key", "login"]) { "Ollama no acepta la clave. Revísala en Ajustes > Claude y voz" }
    else if has(&["403", "subscription", "upgrade", "forbidden"]) { "Tu plan de Ollama no incluye ese modelo" }
    else if has(&["404", "not found", "not exist", "issue with the selected model"]) { "Ollama no tiene ese modelo. Mira que el nombre sea exacto" }
    else if has(&["402", "429", "limit", "credit", "quota"]) { "Has llegado al límite de Ollama. Prueba más tarde o mira tu cuenta" }
    else if has(&["connect", "network", "fetch", "conexion", "timeout"]) { "Ollama no contesta. Mira la conexión a internet" }
    else { "Ollama no ha podido con esto. Prueba otra vez o con otro modelo" }.into()
}

/// Hace la misma petición que hará de verdad (mismas instrucciones y funciones) y mide lo que tarda en pedir la primera acción.
pub fn test(n: u32, model: String) { let _ = std::thread::Builder::new().name("ollama".into()).spawn(move || { let (p, t) = work(&model); post(Msg::Ollama(n, p, t)) }); }
fn body(model: &str, think: bool) -> String {
    let tools: Vec<Value> = crate::ia::tools().as_array().into_iter().flatten().map(|t| json!({ "name": format!("mcp__barra__{}", t["name"].as_str().unwrap_or("")), "description": t["description"], "input_schema": t["inputSchema"] })).collect();
    let mut b = json!({ "model": model, "max_tokens": 1024, "system": crate::ia::how(), "tools": tools, "messages": [{ "role": "user", "content": "[Petición]\nPon el volumen al 30" }] });
    if !think { b["thinking"] = json!({ "type": "disabled" }) }
    b.to_string()
}
fn work(model: &str) -> (Prueba, bool) {
    let Some(k) = key() else { return (Prueba::Mal("Falta la clave".into()), false) };
    let net = match Net::new(&site()) { Ok(n) => n, Err(e) => return (Prueba::Mal(e), false) };
    let mut think = false;
    let mut best = u32::MAX;
    // La primera abre la conexión, que luego se queda abierta: no cuenta si hay otra mejor
    for _ in 0..3 {
        let mut t0 = Instant::now();
        let mut r = net.send("/v1/messages", &k, &body(model, think));
        if !think && r.as_ref().is_ok_and(|(c, t)| *c == 400 && t.to_lowercase().contains("think")) { think = true; t0 = Instant::now(); r = net.send("/v1/messages", &k, &body(model, true)) }
        match r {
            Err(e) => return (Prueba::Mal(e), think),
            Ok((200, t)) => {
                let v: Value = serde_json::from_str(&t).unwrap_or_default();
                if !v["content"].as_array().is_some_and(|c| c.iter().any(|b| b["type"] == "tool_use" && b["name"] == "mcp__barra__volumen")) { return (Prueba::Sin, think) }
                best = best.min(t0.elapsed().as_millis() as u32)
            }
            Ok((c, t)) => return (Prueba::Mal(why(&format!("{c} {}", t.chars().take(400).collect::<String>()))), think),
        }
    }
    (Prueba::Bien(best), think)
}

/// Busca en internet con la cuenta de Ollama.
pub fn search(q: &str) -> std::result::Result<String, String> {
    let k = key().ok_or("Falta la clave de Ollama")?;
    let (c, t) = Net::new(&site())?.send("/api/web_search", &k, &json!({ "query": q.chars().take(300).collect::<String>(), "max_results": 6 }).to_string())?;
    if c != 200 { return Err(format!("{}. También puedes buscar abriendo https://www.bing.com/search?q=", why(&format!("{c} {}", t.chars().take(300).collect::<String>())))) }
    let v: Value = serde_json::from_str(&t).unwrap_or_default();
    let l: Vec<String> = v["results"].as_array().into_iter().flatten().map(|r| format!("{}\n{}\n{}", r["title"].as_str().unwrap_or(""), r["url"].as_str().unwrap_or(""), r["content"].as_str().unwrap_or("").chars().take(700).collect::<String>())).collect();
    Ok(if l.is_empty() { "No ha salido nada".into() } else { l.join("\n\n") })
}

struct H(*mut core::ffi::c_void);
impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } } }
/// Una conexión que se reutiliza, como hace Claude Code.
struct Net { con: H, _ses: H, safe: bool }
impl Net {
    fn new(site: &str) -> std::result::Result<Net, String> { unsafe {
        let no = || "Ollama no contesta. Mira la conexión a internet".to_string();
        let (safe, host) = match site.split_once("://") { Some(("https", h)) => (true, h), Some(("http", h)) if cfg!(debug_assertions) => (false, h), _ => return Err(no()) };
        let (host, port) = match host.trim_end_matches('/').split_once(':') { Some((h, p)) => (h, p.parse().map_err(|_| no())?), None => (host, 443) };
        let s = H(WinHttpOpen(w!("Rustydows"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0));
        if s.0.is_null() { return Err(no()) }
        let _ = WinHttpSetTimeouts(s.0, 10_000, 10_000, 15_000, 45_000);
        // Con la clave dentro no se sigue ningún desvío a otro sitio
        WinHttpSetOption(Some(s.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes())).map_err(|_| no())?;
        let c = H(WinHttpConnect(s.0, &HSTRING::from(host), port, 0));
        if c.0.is_null() { return Err(no()) }
        Ok(Net { con: c, _ses: s, safe })
    } }
    fn send(&self, path: &str, key: &str, body: &str) -> std::result::Result<(u32, String), String> { unsafe {
        let no = |_| "Ollama no contesta. Mira la conexión a internet".to_string();
        let q = H(WinHttpOpenRequest(self.con.0, w!("POST"), &HSTRING::from(path), None, None, std::ptr::null(), if self.safe { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }));
        if q.0.is_null() { return Err(no(())) }
        let h: Vec<u16> = format!("Content-Type: application/json\r\nanthropic-version: 2023-06-01\r\nAuthorization: Bearer {key}").encode_utf16().collect();
        WinHttpSendRequest(q.0, Some(&h), Some(body.as_ptr() as _), body.len() as u32, body.len() as u32, 0).map_err(|_| no(()))?;
        WinHttpReceiveResponse(q.0, std::ptr::null_mut()).map_err(|_| no(()))?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(q.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut()).map_err(|_| no(()))?;
        let (mut out, mut b) = (vec![], vec![0u8; 32 * 1024]);
        loop {
            let mut n = 0;
            WinHttpReadData(q.0, b.as_mut_ptr() as _, b.len() as u32, &mut n).map_err(|_| no(()))?;
            if n == 0 || out.len() > 1 << 20 { return Ok((code, String::from_utf8_lossy(&out).into())) }
            out.extend_from_slice(&b[..n as usize]);
        }
    } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn nombres_y_claves() {
        assert_eq!(clean_model("  --glm-5.3-flash \n"), "glm-5.3-flash");
        assert_eq!(clean_model("gemma4:31b; rm"), "gemma4:31brm");
        assert_eq!(clean_key(" abc.DEF-1 \r\n"), "abc.DEF-1");
        assert!(SUGIERE.iter().all(|m| clean_model(m) == *m));
    }
    #[test] fn errores() {
        assert!(why("API Error: 401 Unauthorized").contains("clave"));
        assert!(why("404 model 'x' not found").contains("no tiene ese modelo"));
        assert!(why("429 weekly limit").contains("límite"));
        assert!(!why("lo que sea").contains("Claude"));
    }
    /// Con un servidor de mentira en RUSTY_OLLAMA.
    #[test] #[ignore] fn prueba_entera() {
        let put = |k: &str| *CLAVE.lock().unwrap() = Some(Some(k.into()));
        put("clave-de-mentira-123");
        let (p, t) = work("glm-5.3-flash"); assert!(matches!(p, Prueba::Bien(ms) if (200..500).contains(&ms)) && !t, "{p:?}");
        let (p, t) = work("piensa"); assert!(matches!(p, Prueba::Bien(_)) && t, "{p:?}");
        assert_eq!(work("charlatan").0, Prueba::Sin);
        assert!(matches!(work("noexiste").0, Prueba::Mal(e) if e.contains("no tiene ese modelo")));
        assert!(matches!(work("desvio").0, Prueba::Mal(_)));
        let t = search("pan").unwrap(); assert!(t.contains("Pan casero") && t.contains("https://ejemplo.es/pan"), "{t}");
        put("otra"); assert!(search("pan").is_err_and(|e| e.contains("clave"))); assert!(matches!(work("glm-5.3-flash").0, Prueba::Mal(e) if e.contains("clave")));
    }
    #[test] fn peticion() {
        let v: Value = serde_json::from_str(&body("m", false)).unwrap();
        assert_eq!(v["thinking"]["type"], "disabled");
        assert!(v["tools"].as_array().unwrap().iter().any(|t| t["name"] == "mcp__barra__volumen" && t["input_schema"]["type"] == "object"));
        assert!(serde_json::from_str::<Value>(&body("m", true)).unwrap().get("thinking").is_none());
    }
}
