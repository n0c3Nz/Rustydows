//! Versiones nuevas: mira la última publicada en GitHub, la descarga, comprueba su suma y se la pasa al instalador.
//! Lo único que sale del PC es la petición a GitHub; no se manda ningún dato.
use crate::bus::{post, Msg};
use crate::gfx::*;
use crate::icons as ic;
use crate::state::*;
use crate::ui::*;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;

pub const VER: &str = env!("CARGO_PKG_VERSION");
const API: &str = "https://api.github.com/repos/n0c3Nz/Rustydows/releases/latest";
const FILES: &str = "https://github.com/n0c3Nz/Rustydows/releases/download/";
const SETUP: &str = "Rustydows-Setup.exe";
const SUMS: &str = "SHA256SUMS.txt";
const PAD: f32 = 12.0;

/// Una versión publicada más nueva que esta.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Rel { pub ver: String, pub notes: Vec<String>, setup: String, sums: String, digest: String, pub size: u64 }
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Step { #[default] Idle, Looking, Latest, Found, Down(f32), Installing, Fail(String) }
#[derive(Clone, Default)]
pub struct Upd { pub step: Step, pub rel: Option<Rel>,
    /// Falta decirlo: si había algo a pantalla completa, se espera a que acabe.
    pub tell: bool }
impl Upd { pub fn busy(&self) -> bool { matches!(self.step, Step::Looking | Step::Down(_) | Step::Installing) } }

fn nums(v: &str) -> Option<[u32; 3]> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let p: Vec<u32> = v.split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    (p.len() == 3).then(|| [p[0], p[1], p[2]])
}
fn newer(a: &str, b: &str) -> bool { matches!((nums(a), nums(b)), (Some(a), Some(b)) if a > b) }
/// Quita las marcas de Markdown de una línea.
fn bare(s: &str) -> String {
    let mut o = String::new();
    let mut s = s.trim();
    // [texto](enlace) → texto
    while let Some(i) = s.find('[') {
        let Some((a, b)) = s[i..].find("](").and_then(|j| s[i + j..].find(')').map(|k| (i + j, i + j + k))) else { break };
        o.push_str(&s[..i]); o.push_str(&s[i + 1..a]); s = &s[b + 1..];
    }
    o.push_str(s);
    o.replace("**", "").replace('`', "")
}
/// Lee la respuesta de GitHub. `None`: no hay nada más nuevo. Solo se aceptan archivos de nuestro repositorio.
fn read(json: &str, have: &str, files: &str) -> std::result::Result<Option<Rel>, String> {
    let odd = || "GitHub ha contestado algo que no se entiende.".to_string();
    let j: serde_json::Value = serde_json::from_str(json).map_err(|_| odd())?;
    let ver = j["tag_name"].as_str().ok_or_else(odd)?.trim_start_matches(['v', 'V']).to_string();
    if nums(&ver).is_none() { return Err(odd()) }
    if !newer(&ver, have) || j["draft"] == true || j["prerelease"] == true { return Ok(None) }
    let file = |n: &str| j["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"] == n)).filter(|a| a["browser_download_url"].as_str().is_some_and(|u| u.starts_with(files)));
    // Recién publicada, los archivos pueden tardar un momento en estar
    let (Some(s), Some(h)) = (file(SETUP), file(SUMS)) else { return Err(format!("La versión {ver} aún no tiene listo su instalador.")) };
    let url = |a: &serde_json::Value| a["browser_download_url"].as_str().unwrap_or("").to_string();
    let notes = j["body"].as_str().unwrap_or("").lines().map(str::trim).filter_map(|l| l.strip_prefix("- ").or(l.strip_prefix("* "))).map(bare).take(6).collect();
    Ok(Some(Rel { ver, notes, setup: url(s), sums: url(h), digest: s["digest"].as_str().unwrap_or("").trim_start_matches("sha256:").to_lowercase(), size: s["size"].as_u64().unwrap_or(0) }))
}
/// La suma que corresponde al instalador dentro de SHA256SUMS.txt.
fn sum_of(t: &str) -> Option<String> {
    t.lines().filter_map(|l| l.split_once(char::is_whitespace)).find(|l| l.1.trim().trim_start_matches('*') == SETUP).map(|l| l.0.to_lowercase()).filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn sha256(b: &[u8]) -> std::result::Result<String, String> { unsafe {
    let mut o = [0u8; 32];
    BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut o).ok().map_err(|e| e.message())?;
    Ok(o.iter().map(|b| format!("{b:02x}")).collect())
} }

struct H(*mut core::ffi::c_void);
impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } } }
/// Descarga una dirección entera, hasta `max` bytes. `tell` recibe lo que lleva.
fn get(url: &str, max: usize, tell: &dyn Fn(usize)) -> std::result::Result<Vec<u8>, String> { ask(url, None, "GitHub", max, tell) }
/// Una imagen pequeña de Discord.
pub fn fetch_small(url: &str) -> std::result::Result<Vec<u8>, String> { ask(url, None, "Discord", 2 << 20, &|_| {}) }
/// Manda un formulario y devuelve la respuesta.
pub fn form(url: &str, body: &str) -> std::result::Result<String, String> { ask(url, Some(body), "Discord", 1 << 20, &|_| {}).map(|b| String::from_utf8_lossy(&b).into()) }
fn ask(url: &str, body: Option<&str>, who: &str, max: usize, tell: &dyn Fn(usize)) -> std::result::Result<Vec<u8>, String> {
    let mut out = vec![];
    flow(url, body, who, &mut |b| {
        out.extend_from_slice(b);
        if out.len() > max { return Err("El archivo es más grande de lo esperado.".into()) }
        tell(out.len());
        Ok(())
    })?;
    Ok(out)
}
/// Un texto corto.
pub fn get_small(url: &str, who: &str) -> std::result::Result<String, String> { ask(url, None, who, 2 << 20, &|_| {}).map(|b| String::from_utf8_lossy(&b).into()) }
/// Descarga algo grande a un archivo, sin tenerlo en memoria, y solo lo deja con su nombre si la suma es la que tiene que ser. `stop` lo corta: entonces el error va vacío.
pub fn get_to(url: &str, who: &str, to: &std::path::Path, sum: &str, size: u64, tell: &dyn Fn(f32), stop: &dyn Fn() -> bool) -> std::result::Result<(), String> {
    use std::io::Write;
    let save = |e: std::io::Error| format!("No se puede guardar: {e}");
    let tmp = to.with_extension("parte");
    let r = (|| {
        let mut f = std::fs::File::create(&tmp).map_err(save)?;
        let mut h = Suma::new()?;
        let (mut n, mut last) = (0u64, 0);
        flow(url, None, who, &mut |b| {
            if stop() { return Err(String::new()) }
            n += b.len() as u64;
            if n > size.max(1) + (1 << 20) { return Err("El archivo es más grande de lo esperado.".into()) }
            f.write_all(b).map_err(save)?;
            h.add(b)?;
            let p = n * 200 / size.max(1);
            if p != last { last = p; tell((n as f32 / size.max(1) as f32).min(1.0)) }
            Ok(())
        })?;
        f.flush().map_err(save)?;
        if h.end()? != sum { return Err("La descarga ha llegado mal. Prueba otra vez.".into()) }
        drop(f);
        let _ = std::fs::remove_file(to);
        std::fs::rename(&tmp, to).map_err(save)
    })();
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r
}
/// SHA-256 a trozos.
struct Suma(BCRYPT_HASH_HANDLE);
impl Suma {
    fn new() -> std::result::Result<Suma, String> { let mut h = BCRYPT_HASH_HANDLE::default(); unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, None, None, 0) }.ok().map_err(|e| e.message())?; Ok(Suma(h)) }
    fn add(&mut self, b: &[u8]) -> std::result::Result<(), String> { unsafe { BCryptHashData(self.0, b, 0) }.ok().map_err(|e| e.message()) }
    fn end(&mut self) -> std::result::Result<String, String> { let mut o = [0u8; 32]; unsafe { BCryptFinishHash(self.0, &mut o, 0) }.ok().map_err(|e| e.message())?; Ok(o.iter().map(|b| format!("{b:02x}")).collect()) }
}
/// Si un archivo de este PC tiene esa suma.
pub fn es(p: &std::path::Path, sum: &str) -> bool {
    use std::io::Read;
    let (Ok(mut f), Ok(mut s)) = (std::fs::File::open(p), Suma::new()) else { return false };
    let mut b = vec![0u8; 1 << 20];
    loop { match f.read(&mut b) { Ok(0) => return s.end().is_ok_and(|r| r == sum), Ok(n) => if s.add(&b[..n]).is_err() { return false }, Err(_) => return false } }
}
impl Drop for Suma { fn drop(&mut self) { unsafe { let _ = BCryptDestroyHash(self.0); } } }
fn flow(url: &str, body: Option<&str>, who: &str, sink: &mut dyn FnMut(&[u8]) -> std::result::Result<(), String>) -> std::result::Result<(), String> { unsafe {
    let no = || format!("No hay conexión con {who}.");
    let (safe, rest) = match url.strip_prefix("https://") { Some(r) => (true, r), None if cfg!(debug_assertions) => (false, url.strip_prefix("http://").ok_or("Dirección no válida.")?), None => return Err("Dirección no válida.".into()) };
    let (host, path) = rest.split_once('/').ok_or("Dirección no válida.")?;
    let (host, port) = match host.split_once(':') { Some((h, p)) => (h, p.parse().map_err(|_| "Dirección no válida.")?), None => (host, if safe { 443 } else { 80 }) };
    let open = |h: *mut core::ffi::c_void| if h.is_null() { Err(no()) } else { Ok(H(h)) };
    let s = open(WinHttpOpen(w!("Rustydows"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
    WinHttpSetTimeouts(s.0, 10_000, 10_000, 15_000, 20_000).map_err(|e| e.message())?;
    let c = open(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
    let q = open(WinHttpOpenRequest(c.0, if body.is_some() { w!("POST") } else { w!("GET") }, &HSTRING::from(format!("/{path}")), None, None, std::ptr::null(), if safe { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
    match body {
        Some(b) => { let h: Vec<u16> = "Content-Type: application/x-www-form-urlencoded".encode_utf16().collect(); WinHttpSendRequest(q.0, Some(&h), Some(b.as_ptr() as _), b.len() as u32, b.len() as u32, 0) }
        None => WinHttpSendRequest(q.0, None, None, 0, 0, 0),
    }.map_err(|_| no())?;
    WinHttpReceiveResponse(q.0, std::ptr::null_mut()).map_err(|_| no())?;
    let (mut code, mut n) = (0u32, 4u32);
    WinHttpQueryHeaders(q.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut()).map_err(|e| e.message())?;
    match code { 200 => {} 400 | 401 if body.is_some() => return Err("Discord no acepta esos datos. Revisa el Client Secret y el Redirect.".into()), 403 | 429 => return Err(format!("{who} pide esperar un rato. Prueba más tarde.")), c => return Err(format!("{who} ha contestado con un error ({c}).")) }
    let mut b = vec![0u8; 64 * 1024];
    loop {
        let mut n = 0;
        WinHttpReadData(q.0, b.as_mut_ptr() as _, b.len() as u32, &mut n).map_err(|_| "Se ha cortado la descarga.".to_string())?;
        if n == 0 { return Ok(()) }
        sink(&b[..n as usize])?;
    }
} }

/// En desarrollo se puede apuntar a otro sitio, para probarlo sin publicar nada.
fn site() -> (String, String) {
    #[cfg(debug_assertions)]
    if let Ok(u) = std::env::var("RUSTY_ACTUALIZA") { return (format!("{u}/latest"), format!("{u}/")) }
    (API.into(), FILES.into())
}
/// Mira si hay versión nueva. `asked`: lo ha pedido quien usa el PC.
pub fn look(asked: bool) {
    let _ = std::thread::Builder::new().name("version".into()).spawn(move || {
        let (api, files) = site();
        let r = get(&api, 2 << 20, &|_| {}).and_then(|b| read(&String::from_utf8_lossy(&b), VER, &files));
        post(Msg::Rel(r, asked));
    });
}
fn download(l: &Rel) -> std::result::Result<PathBuf, String> {
    let sum = sum_of(&String::from_utf8_lossy(&get(&l.sums, 64 << 10, &|_| {})?)).ok_or("Falta la suma del instalador.")?;
    let last = std::cell::Cell::new(0);
    let total = l.size.max(1) as usize;
    let data = get(&l.setup, 200 << 20, &|n| { let p = n * 100 / total; if p != last.get() { last.set(p); post(Msg::Down(n as f32 / total as f32)) } })?;
    let mine = sha256(&data)?;
    if mine != sum || !l.digest.is_empty() && l.digest != mine || !data.starts_with(b"MZ") { return Err("La descarga no coincide con lo publicado.".into()) }
    let d = std::env::temp_dir().join(format!("rustydows-actualiza-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|e| format!("No se puede guardar: {e}"))?;
    let p = d.join(SETUP);
    std::fs::write(&p, &data).map_err(|e| format!("No se puede guardar: {e}"))?;
    Ok(p)
}
pub fn fetch(l: Rel) { let _ = std::thread::Builder::new().name("descarga".into()).spawn(move || post(Msg::Got(download(&l)))); }
/// Borra los instaladores que dejaron las actualizaciones anteriores.
pub fn tidy() {
    let Ok(d) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for f in d.flatten() { if f.file_name().to_string_lossy().starts_with("rustydows-actualiza-") { let _ = std::fs::remove_file(f.path().join(SETUP)); let _ = std::fs::remove_dir(f.path()); } }
}
/// Copia de los ajustes tal y como están ahora, por si la versión nueva hiciera algo raro con ellos.
pub fn backup() {
    let d = dir().join("copias").join(VER);
    if std::fs::create_dir_all(&d).is_err() { return }
    for f in ["ajustes.json", "uso.json"] { let _ = std::fs::copy(dir().join(f), d.join(f)); }
}
/// Abre el instalador, que cierra esta barra, cambia el programa y lo vuelve a abrir.
pub fn install(p: &std::path::Path) -> std::result::Result<std::process::Child, String> {
    std::process::Command::new(p).args(["--instalar", "--silencio"]).spawn().map_err(|e| format!("No se puede abrir el instalador: {e}"))
}

/// Una versión inventada para las capturas.
pub fn sample() -> Rel { Rel { ver: "1.2.0".into(), notes: ["Elige el modo desde el Panel del día", "Clic derecho en todas las apps en segundo plano", "Vista previa en todas las apps abiertas"].map(String::from).to_vec(), size: 3_700_000, ..Default::default() } }
pub fn size(st: &State) -> (f32, f32) {
    let n = st.upd.rel.as_ref().map_or(0, |l| l.notes.len());
    (400.0, 250.0 + if n > 0 { 22.0 + n as f32 * 22.0 } else { 0.0 })
}
pub fn panel(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Actualizaciones");
    let iw = w - 2.0 * PAD;
    let v = &st.upd;
    let q = r(PAD, 54.0, iw, h - 54.0 - 106.0);
    u.card(q);
    let (icon, col, title, text) = match (&v.step, &v.rel) {
        (Step::Looking, _) => (ic::REFRESH_CW, DIM, "Buscando…".to_string(), "Preguntando a GitHub".to_string()),
        (Step::Fail(e), _) => (ic::X, RED, "No ha podido ser".into(), e.clone()),
        (Step::Down(p), Some(l)) => (ic::ARROW_DOWN, u.acc, format!("Descargando la {}", l.ver), format!("{:.0} % de {:.1} MB", (p * 100.0).min(100.0), l.size as f32 / 1048576.0)),
        (Step::Installing, _) => (ic::REFRESH_CW, u.acc, "Instalando…".into(), "La barra se cierra y vuelve sola".into()),
        (_, Some(l)) => (ic::ARROW_DOWN, u.acc, format!("Rustydows {}", l.ver), format!("Tienes la {VER}. Tus ajustes se conservan")),
        (Step::Latest, _) => (ic::CHECK, GREEN, "Estás al día".into(), format!("La {VER} es la última versión")),
        _ => (ic::CHECK, DIM, format!("Rustydows {VER}"), "La versión que tienes puesta".into()),
    };
    g.disc(q.x + 34.0, q.y + 36.0, 19.0, col.a(0.18));
    g.icon(icon, q.x + 34.0, q.y + 36.0, 18.0, col);
    g.text(&title, r(q.x + 66.0, q.y + 15.0, iw - 82.0, 22.0), 15.0, 600, WHITE, 0);
    g.text(&text, r(q.x + 66.0, q.y + 37.0, iw - 78.0, 18.0), 12.5, 400, DIM, 0);
    if let Step::Down(p) = v.step { let b = r(q.x + 16.0, q.y + 68.0, iw - 32.0, 5.0); g.rect(b, 2.5, wa(0.12)); g.rect(r(b.x, b.y, (b.w * p.clamp(0.0, 1.0)).max(5.0), b.h), 2.5, u.acc) }
    if let Some(l) = v.rel.as_ref().filter(|l| !l.notes.is_empty()) {
        let mut y = q.y + 82.0;
        for n in &l.notes { g.disc(q.x + 22.0, y + 11.0, 2.0, u.acc); g.text(n, r(q.x + 34.0, y, iw - 50.0, 22.0), 12.5, 500, WHITE, 0); y += 22.0 }
    }
    let b = r(PAD, h - 100.0, iw, 42.0);
    if v.rel.is_some() && !v.busy() {
        let hv = u.hit(b, A::UpdGo);
        g.rect(b, 21.0, u.acc.mix(WHITE, 0.16 * hv));
        g.text(if matches!(v.step, Step::Fail(_)) { "Volver a intentarlo" } else { "Descargar e instalar" }, b, 13.5, 600, if u.acc.luma() > 0.45 { INK } else { WHITE }, 1);
    } else if v.busy() { g.rect(b, 21.0, wa(CARD)); g.text("Un momento…", b, 13.5, 600, DIM, 1) } else { u.label_btn(b, "Buscar ahora", A::UpdLook) }
    let q = r(PAD, h - 52.0, iw, 42.0);
    u.card(q);
    g.text("Buscar versiones nuevas cada día", r(q.x + 16.0, q.y, iw - 80.0, 42.0), 13.0, 600, WHITE, 0);
    u.switch(q.x + iw - 54.0, q.cy(), st.cfg.updates, A::UpdAuto);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn suma_de_un_archivo() {
        let p = std::env::temp_dir().join(format!("rusty-suma-{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        assert!(es(&p, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") && !es(&p, "00"));
        let _ = std::fs::remove_file(&p);
        assert!(!es(&p, "00"));
    }
    #[test] fn suma_a_trozos() { let b = vec![7u8; 100_000]; let mut h = Suma::new().unwrap(); for c in b.chunks(777) { h.add(c).unwrap() } assert_eq!(h.end().unwrap(), sha256(&b).unwrap()) }
    const F: &str = "https://github.com/n0c3Nz/Rustydows/releases/download/";
    fn json(tag: &str, base: &str) -> String { serde_json::json!({ "tag_name": tag, "draft": false, "prerelease": false, "body": "Hola\n\n- **Modos:** elige con la [flecha](https://a.b/c) y `ya`\n- Otra", "assets": [{ "name": SETUP, "size": 5, "digest": "sha256:AB", "browser_download_url": format!("{base}{tag}/{SETUP}") }, { "name": SUMS, "browser_download_url": format!("{base}{tag}/{SUMS}") }] }).to_string() }
    #[test] fn versiones() {
        for (a, b, y) in [("v1.0.1", "1.0.0", true), ("1.0.10", "1.0.9", true), ("2.0.0", "1.9.9", true), ("1.0.0", "1.0.0", false), ("1.0.0", "1.0.1", false), ("1.1", "1.0.0", false), ("x", "1.0.0", false)] { assert_eq!(newer(a, b), y, "{a} {b}") }
    }
    #[test] fn respuesta_de_github() {
        let l = read(&json("v1.2.0", F), "1.1.0", F).unwrap().unwrap();
        assert_eq!((l.ver.as_str(), l.digest.as_str(), l.size), ("1.2.0", "ab", 5));
        assert_eq!(l.notes, ["Modos: elige con la flecha y ya", "Otra"]);
        assert_eq!(read(&json("v1.2.0", F), "1.2.0", F), Ok(None));
        // De otro sitio, nada
        assert!(read(&json("v1.2.0", "https://github.com/otro/Rustydows/releases/download/"), "1.1.0", F).is_err());
        assert!(read("{}", "1.0.0", F).is_err());
        assert!(read("<html>", "1.0.0", F).is_err());
    }
    #[test] fn sumas() {
        assert_eq!(sha256(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let h = "A".repeat(64);
        assert_eq!(sum_of(&format!("{}  Rustydows-Manual.pdf\n{h}  Rustydows-Setup.exe\n", "b".repeat(64))), Some("a".repeat(64)));
        assert_eq!(sum_of("abc  Rustydows-Setup.exe"), None);
        assert_eq!(sum_of(""), None);
    }
    /// De verdad, por internet: `cargo test -- --ignored version_publicada`
    #[test] #[ignore] fn version_publicada() {
        let b = get(API, 2 << 20, &|_| {}).unwrap();
        let l = read(&String::from_utf8_lossy(&b), "0.0.1", FILES).unwrap().unwrap();
        println!("{l:?}");
        let p = download(&l).unwrap();
        assert!(p.metadata().unwrap().len() == l.size);
        let _ = std::fs::remove_dir_all(p.parent().unwrap());
    }
}
