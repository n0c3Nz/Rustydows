//! Historial del portapapeles. Se guarda cifrado con la cuenta de Windows en `portapapeles`, y nunca sale del PC.
use crate::bus::{com_thread, post, Msg, Px};
use crate::frases::plain;
use crate::state::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Shell::SHCreateMemStream;

/// Algo copiado. Sin texto es una imagen, guardada aparte con su número.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Clip { pub id: u64, pub text: String, pub size: (u32, u32), pub hash: u64, pub when: u64, pub app: String, pub pin: bool }
impl Clip {
    pub fn kind(&self) -> &'static str { if self.size.0 > 0 { "Imagen" } else if link(&self.text) { "Enlace" } else { "Texto" } }
}
fn link(s: &str) -> bool { let t = s.trim(); (t.starts_with("https://") || t.starts_with("http://")) && !t.contains(char::is_whitespace) && t.len() < 2000 }

pub enum Cmd { Read, Save(Vec<Clip>), Drop(Vec<u64>), Put(Box<Clip>, bool) }
static TX: OnceLock<Sender<Cmd>> = OnceLock::new();
pub fn send(c: Cmd) { if let Some(t) = TX.get() { let _ = t.send(c); } }

const TEXTS: usize = 150;
const IMAGES: usize = 30;
/// Texto más largo que se guarda, y cuánto puede ocupar todo junto.
const LONG: usize = 400_000;
const TOTAL: usize = 4_000_000;
/// Gestores de contraseñas: aunque alguno no marque lo que copia, no se guarda.
const KEEPERS: [&str; 14] = ["1password", "bitwarden", "keepass", "keepassxc", "keeweb", "dashlane", "lastpass", "enpass", "nordpass", "protonpass", "proton pass", "roboform", "keeper", "passwordsafe"];
fn keeper(exe: &str) -> bool { let n = exe.to_lowercase(); let n = n.trim_end_matches(".exe"); KEEPERS.iter().any(|k| n == *k || n.starts_with(&format!("{k} ")) || n.starts_with(&format!("{k}-")) || *k == "keeper" && n.starts_with("keeperpassword")) }

fn home() -> PathBuf { let d = dir().join("portapapeles"); let _ = std::fs::create_dir_all(&d); d }
fn image(id: u64) -> PathBuf { home().join(format!("{id}.img")) }
fn secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn hash(b: &[u8]) -> u64 { b.iter().fold(0xcbf2_9ce4_8422_2325, |h, x| (h ^ *x as u64).wrapping_mul(0x0100_0000_01b3)) }

/// Cifra o descifra con la clave de la cuenta de Windows: el archivo copiado a otro PC no se puede leer.
fn seal(b: &[u8], on: bool) -> Option<Vec<u8>> { unsafe {
    use windows::Win32::Security::Cryptography::*;
    let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut o = CRYPT_INTEGER_BLOB::default();
    if on { CryptProtectData(&i, w!("Rustydows"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) } else { CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) }.ok()?;
    let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec();
    let _ = LocalFree(Some(HLOCAL(o.pbData as _)));
    Some(v)
} }
pub fn write(p: &std::path::Path, b: &[u8]) -> bool { let t = p.with_extension("tmp"); seal(b, true).is_some_and(|b| std::fs::write(&t, b).is_ok() && std::fs::rename(&t, p).is_ok()) }
pub fn read_sealed(p: &std::path::Path) -> Option<Vec<u8>> { seal(&std::fs::read(p).ok()?, false) }
pub fn thumb(id: u64) -> Option<Px> { crate::media::decode(&read_sealed(&image(id))?, 160).ok() }

// ───────────── Leer y escribir el portapapeles ─────────────
struct Open;
impl Open { fn new() -> Option<Open> { for _ in 0..12 { if unsafe { OpenClipboard(None) }.is_ok() { return Some(Open) } std::thread::sleep(Duration::from_millis(25)) } None } }
impl Drop for Open { fn drop(&mut self) { unsafe { let _ = CloseClipboard(); } } }
fn format(n: PCWSTR) -> u32 { unsafe { RegisterClipboardFormatW(n) } }
unsafe fn get(f: u32) -> Option<Vec<u8>> { unsafe {
    let g = HGLOBAL(GetClipboardData(f).ok()?.0);
    let n = GlobalSize(g);
    if n == 0 || n > 220 << 20 { return None }
    let p = GlobalLock(g) as *const u8;
    if p.is_null() { return None }
    let v = std::slice::from_raw_parts(p, n).to_vec();
    let _ = GlobalUnlock(g);
    Some(v)
} }
unsafe fn set(f: u32, b: &[u8]) { unsafe {
    let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { return };
    let p = GlobalLock(m) as *mut u8;
    if p.is_null() { return }
    p.copy_from_nonoverlapping(b.as_ptr(), b.len());
    let _ = GlobalUnlock(m);
    let _ = SetClipboardData(f, Some(HANDLE(m.0)));
} }
const UNICODE: u32 = 13;
const DIB: u32 = 8;
fn utf16(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
/// Copia un texto. Con `secret`, avisa a los historiales (el de Windows y este) de que no lo guarden.
pub fn copy(s: &str, secret: bool) { unsafe {
    let Some(_o) = Open::new() else { return };
    let _ = EmptyClipboard();
    set(UNICODE, &utf16(s));
    if secret { set(format(w!("ExcludeClipboardContentFromMonitorProcessing")), &[1, 0, 0, 0]); set(format(w!("CanIncludeInClipboardHistory")), &[0; 4]) }
} }

/// Si se podría dejar como estaba después de usarlo: los archivos que otro programa entrega sobre la marcha, no.
pub fn spare() -> bool { unsafe { IsClipboardFormatAvailable(format(w!("FileGroupDescriptorW"))).is_err() } }
pub fn stamp() -> u32 { unsafe { GetClipboardSequenceNumber() } }
pub fn empty() -> bool { unsafe { CountClipboardFormats() == 0 } }
/// Todo lo que hay copiado, tal cual, para poder dejarlo como estaba. Los formatos que no son memoria corriente los rehace Windows a partir de los demás.
pub fn keep() -> Vec<(u32, Vec<u8>)> { unsafe {
    let Some(_o) = Open::new() else { return vec![] };
    let (mut v, mut f) = (vec![], 0);
    loop {
        f = EnumClipboardFormats(f);
        if f == 0 { return v }
        if !matches!(f, 2 | 3 | 9 | 14 | 0x80..=0x8E | 0x200..=0x3FF) { if let Some(b) = get(f) { v.push((f, b)) } }
    }
} }
/// Lo devuelve a su sitio, sin que los historiales lo apunten otra vez.
pub fn put_back(v: &[(u32, Vec<u8>)]) { unsafe {
    let Some(_o) = Open::new() else { return };
    let _ = EmptyClipboard();
    if v.is_empty() { return }
    for (f, b) in v { set(*f, b) }
    set(format(w!("ExcludeClipboardContentFromMonitorProcessing")), &[1, 0, 0, 0]);
} }

enum Raw { Text(String), Png(Vec<u8>), Dib(Vec<u8>) }
/// Lo que hay copiado, salvo que quien lo copió pida que no se guarde.
fn grab() -> Option<(Raw, String)> { unsafe {
    let _o = Open::new()?;
    for f in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")] { if IsClipboardFormatAvailable(format(f)).is_ok() { return None } }
    let can = format(w!("CanIncludeInClipboardHistory"));
    if IsClipboardFormatAvailable(can).is_ok() && get(can).is_none_or(|v| v.iter().take(4).all(|b| *b == 0)) { return None }
    let mut pid = 0;
    if let Ok(w) = GetClipboardOwner() { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(w, Some(&mut pid)); }
    let exe = if pid == 0 { String::new() } else { crate::shell::pid_exe(pid) };
    let app = std::path::Path::new(&exe).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    if keeper(&app) { return None }
    if let Some(b) = get(UNICODE) {
        let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
        let s = String::from_utf16_lossy(&u);
        if !s.trim().is_empty() { return (s.len() <= LONG).then_some((Raw::Text(s), app)) }
    }
    if let Some(b) = get(format(w!("PNG"))).filter(|b| b.starts_with(b"\x89PNG") && b.len() > 32) { return Some((Raw::Png(b), app)) }
    get(DIB).map(|b| (Raw::Dib(b), app))
} }

/// Un DIB del portapapeles como archivo BMP: solo le falta la cabecera de 14 bytes.
fn bmp(d: &[u8]) -> Option<Vec<u8>> {
    let u32_at = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?));
    let head = u32_at(0)? as usize;
    if !(40..=124).contains(&head) || d.len() < head { return None }
    let (bpp, comp, used) = (u16::from_le_bytes([d[14], d[15]]) as u32, u32_at(16)?, u32_at(32)? as usize);
    let masks = if head == 40 { match comp { 3 => 12, 6 => 16, _ => 0 } } else { 0 };
    let pal = if used > 0 { used.min(256) } else if bpp <= 8 { 1 << bpp } else { 0 } * 4;
    let off = 14 + head + masks + pal;
    let mut v = b"BM".to_vec();
    v.extend(((d.len() + 14) as u32).to_le_bytes()); v.extend([0; 4]); v.extend((off as u32).to_le_bytes()); v.extend(d);
    (off < v.len()).then_some(v)
}
fn factory() -> Result<IWICImagingFactory> { unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) } }
/// Cualquier imagen como PNG sin transparencia.
fn to_png(b: &[u8]) -> Result<Vec<u8>> { unsafe {
    let f = factory()?;
    let s = SHCreateMemStream(Some(b)).ok_or_else(Error::empty)?;
    let fr = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let c = f.CreateFormatConverter()?;
    c.Initialize(&fr, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let out = SHCreateMemStream(None).ok_or_else(Error::empty)?;
    let e = f.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
    e.Initialize(&out, WICBitmapEncoderNoCache)?;
    let mut fe = None;
    e.CreateNewFrame(&mut fe, std::ptr::null_mut())?;
    let fe = fe.ok_or_else(Error::empty)?;
    fe.Initialize(None)?;
    fe.WriteSource(&c, std::ptr::null())?;
    fe.Commit()?; e.Commit()?;
    let mut n = 0u64;
    out.Seek(0, STREAM_SEEK_END, Some(&mut n))?;
    out.Seek(0, STREAM_SEEK_SET, None)?;
    let mut v = vec![0u8; n as usize];
    out.Read(v.as_mut_ptr() as _, n as u32, None).ok()?;
    Ok(v)
} }
fn png_size(b: &[u8]) -> Option<(u32, u32)> { let n = |i: usize| Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?)); Some((n(16)?, n(20)?)) }
/// Para pegar en programas que no entienden PNG: 32 bits, de abajo arriba.
fn to_dib(png: &[u8]) -> Result<Vec<u8>> {
    let (w, h, px) = crate::media::decode(png, u32::MAX)?;
    let mut v = vec![];
    for x in [40u32, w, h, 1 | 32 << 16, 0, w * h * 4, 0, 0, 0, 0] { v.extend(x.to_le_bytes()) }
    for r in px.chunks_exact(w as usize * 4).rev() { v.extend(r) }
    Ok(v)
}

/// Lee lo copiado y, si es una imagen, la deja guardada.
fn take() -> Option<Clip> {
    let (raw, app) = grab()?;
    let mut c = Clip { id: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64, when: secs(), app, ..Default::default() };
    let png = match raw {
        Raw::Text(t) => { c.hash = hash(t.as_bytes()); c.text = t; return Some(c) }
        Raw::Png(b) => b,
        Raw::Dib(b) => to_png(&bmp(&b)?).ok()?,
    };
    c.size = png_size(&png)?;
    c.hash = hash(&png);
    write(&image(c.id), &png).then_some(c)
}
fn put(c: &Clip) -> bool { unsafe {
    let items: Vec<(u32, Vec<u8>)> = if c.size.0 == 0 { vec![(UNICODE, utf16(&c.text))] } else {
        let Some(png) = read_sealed(&image(c.id)) else { return false };
        let Ok(d) = to_dib(&png) else { return false };
        vec![(format(w!("PNG")), png), (DIB, d)]
    };
    let Some(_o) = Open::new() else { return false };
    let _ = EmptyClipboard();
    for (f, b) in items { set(f, &b) }
    true
} }

pub fn start() {
    let (t, r) = channel();
    if TX.set(t).is_err() { return }
    com_thread("portapapeles", false, move || {
        let v: Vec<Clip> = read_sealed(&home().join("indice")).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        // Imágenes que ya no están en la lista
        if let Ok(d) = std::fs::read_dir(home()) { for e in d.flatten() { let p = e.path(); if p.extension().is_some_and(|x| x == "img") && !v.iter().any(|c| Some(c.id.to_string().as_str()) == p.file_stem().and_then(|s| s.to_str())) { let _ = std::fs::remove_file(p); } } }
        post(Msg::Clips(v));
        while let Ok(c) = r.recv() {
            match c {
                // Muchos programas escriben en varios pasos: se lee cuando han acabado
                Cmd::Read => { std::thread::sleep(Duration::from_millis(90)); if let Some(c) = take() { post(Msg::Clip(Box::new(c))) } }
                Cmd::Save(v) => { if let Ok(b) = serde_json::to_vec(&v) { write(&home().join("indice"), &b); } }
                Cmd::Drop(v) => for id in v { let _ = std::fs::remove_file(image(id)); },
                Cmd::Put(c, paste) => { let ok = put(&c); std::thread::sleep(Duration::from_millis(70)); post(Msg::ClipOut(ok, paste)) }
            }
        }
    });
}

// ───────────── Lista ─────────────
/// Añade algo copiado, o lo sube si ya estaba. Devuelve las imágenes que ya no hacen falta.
pub fn add(v: &mut Vec<Clip>, mut c: Clip) -> Vec<u64> {
    let mut gone = vec![];
    if let Some(k) = v.iter().position(|o| o.hash == c.hash && o.size == c.size && o.text == c.text) {
        let o = v.remove(k);
        // Se conserva la imagen que ya estaba guardada
        if c.size.0 > 0 { gone.push(c.id) }
        c = Clip { when: c.when, app: if c.app.is_empty() || c.app.eq_ignore_ascii_case("rustydows") { o.app } else { c.app }, ..o };
    }
    v.insert(0, c);
    let (mut t, mut i, mut sum) = (0, 0, 0);
    v.retain(|c| {
        if c.pin { return true }
        let img = c.size.0 > 0;
        if img { i += 1 } else { t += 1; sum += c.text.len() }
        let ok = if img { i <= IMAGES } else { t <= TEXTS && sum <= TOTAL };
        if !ok && img { gone.push(c.id) }
        ok
    });
    gone
}
pub fn ago(when: u64) -> String { match secs().saturating_sub(when) { s if s < 60 => "ahora".into(), s if s < 3600 => format!("hace {} min", s / 60), s if s < 86400 => format!("hace {} h", s / 3600), s if s < 172_800 => "ayer".into(), s => format!("hace {} días", s / 86400) } }
/// Filas para el buscador: primero lo fijado, y cada grupo por orden de copia.
pub fn list(v: &[Clip], q: &str) -> Vec<Entry> {
    let words: Vec<&str> = q.split_whitespace().collect();
    let ok = |c: &Clip| { if words.is_empty() { return true } let t = plain(&format!("{} {} {}", if c.size.0 > 0 { "imagen captura foto" } else { c.kind() }, c.app, c.text)); words.iter().all(|w| t.contains(w)) };
    let mut o: Vec<&Clip> = v.iter().filter(|c| ok(c)).collect();
    o.sort_by_key(|c| !c.pin);
    o.into_iter().take(120).map(|c| {
        let name = if c.size.0 > 0 { format!("Imagen de {} × {}", c.size.0, c.size.1) } else { c.text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect() };
        let lines = c.text.trim().lines().count();
        let mut sub = vec![ago(c.when)];
        if !c.app.is_empty() { let mut a = c.app.chars(); sub.push(a.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + a.as_str())) }
        if lines > 1 { sub.push(format!("{lines} líneas")) }
        Entry { name, kind: c.kind(), icon: match c.kind() { "Imagen" => format!("clip:{}", c.id), "Enlace" => "c_link".into(), _ => "c_text".into() }, launch: format!("{}|{}", c.id, sub.join(" · ")) }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(id: u64, s: &str) -> Clip { Clip { id, text: s.into(), hash: hash(s.as_bytes()), when: secs(), app: "chrome".into(), ..Default::default() } }
    fn dib() -> Vec<u8> { let mut v = vec![]; for x in [40u32, 3, 2, 1 | 32 << 16, 0, 24, 0, 0, 0, 0] { v.extend(x.to_le_bytes()) } for k in 0..6u8 { v.extend([k * 40, 10, 200, 0]) } v }
    #[test] fn lista() {
        let mut v = vec![];
        for (k, s) in ["uno", "dos", "https://a.es/x", "uno"].iter().enumerate() { add(&mut v, t(k as u64, s)); }
        assert_eq!(v.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["uno", "https://a.es/x", "dos"]);
        v[2].pin = true;
        let l = list(&v, "");
        assert_eq!(l.iter().map(|e| (e.name.as_str(), e.kind)).collect::<Vec<_>>(), [("dos", "Texto"), ("uno", "Texto"), ("https://a.es/x", "Enlace")]);
        assert_eq!(list(&v, "enlace").len(), 1);
        // Lo fijado no caduca
        for k in 0..400 { add(&mut v, t(100 + k, &format!("texto {k}"))); }
        assert_eq!(v.len(), TEXTS + 1);
        assert!(v.iter().any(|c| c.text == "dos"));
        let img = |id| Clip { id, size: (2, 2), hash: id % 50, ..Default::default() };
        let mut v = vec![];
        let gone: Vec<u64> = (0..51).flat_map(|k| add(&mut v, img(k))).collect();
        assert_eq!((v.len(), gone.len()), (IMAGES, 21));
        // La 50 es igual que la 0, que ya había caducado
        assert!(gone.contains(&0) && !gone.contains(&50));
        assert_eq!(add(&mut v, img(100)), [100]);
    }
    #[test] fn contrasenas() {
        for s in ["KeePassXC", "Bitwarden", "1Password", "KeePass", "Keeper", "keeperpasswordmanager", "Proton Pass"] { assert!(keeper(s), "{s}") }
        for s in ["chrome", "Code", "gatekeeper", "bookkeeper", ""] { assert!(!keeper(s), "{s}") }
    }
    #[test] fn imagenes_y_cifrado() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let png = to_png(&bmp(&dib()).unwrap()).unwrap();
        assert_eq!(png_size(&png), Some((3, 2)));
        let d = to_dib(&png).unwrap();
        // Mismos colores, ahora opacos
        assert!(d[40..].chunks_exact(4).zip(dib()[40..].chunks_exact(4)).all(|(a, b)| a[..3] == b[..3] && a[3] == 255));
        assert!(bmp(&[0; 20]).is_none() && bmp(&[40; 60]).is_none());
        let s = seal(b"hola", true).unwrap();
        assert!(!s.windows(4).any(|w| w == b"hola"));
        assert_eq!(seal(&s, false).unwrap(), b"hola");
    }
    /// Con un portapapeles de verdad pero aparte: cada estación de ventanas tiene el suyo, y así no se toca el del usuario.
    #[test] #[ignore] fn portapapeles_aparte() { unsafe {
        use windows::Win32::System::StationsAndDesktops::*;
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let st = CreateWindowStationW(None, 0, 0x37F, None).expect("estación");
        SetProcessWindowStation(st).expect("cambiar de estación");
        assert!(grab().is_none(), "tendría que empezar vacío");
        copy("Hola ñ", false);
        assert!(matches!(grab(), Some((Raw::Text(s), _)) if s == "Hola ñ"));
        copy("731046", true);
        assert!(grab().is_none(), "lo secreto no se guarda");
        { let _o = Open::new(); let _ = EmptyClipboard(); set(UNICODE, &utf16("clave")); set(format(w!("CanIncludeInClipboardHistory")), &[0; 4]) }
        assert!(grab().is_none(), "ni lo que marcan otros programas");
        { let _o = Open::new(); let _ = EmptyClipboard(); set(DIB, &dib()) }
        let c = take().expect("imagen");
        assert_eq!(c.size, (3, 2));
        assert!(put(&c));
        let d = take().expect("la misma imagen");
        assert_eq!(c.hash, d.hash);
        let (w, h, _) = thumb(c.id).unwrap();
        assert_eq!((w, h), (3, 2));
        for id in [c.id, d.id] { std::fs::remove_file(image(id)).unwrap() }
    } }
}
