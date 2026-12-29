//! Lo que encuentra el buscador del centro: aplicaciones, ventanas, ajustes, cuentas, archivos de todos los discos y la web.
use crate::bus::{post, Msg};
use crate::frases::plain;
use crate::ordenes::{self, Orden};
use crate::state::*;
use std::collections::{HashMap, HashSet};
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Instant;

pub const MODES: [&str; 6] = ["Todo", "Apps", "Ventanas", "Archivos", "Web", "Portapapeles"];
/// Sección del portapapeles.
pub const CLIPS: u8 = 5;
/// Fila que le pasa lo escrito a Claude.
pub const IA: &str = "Pedírselo a Claude";
/// Buscadores: nombre, prefijo para usarlo desde "Todo" y dirección.
pub const WEBS: [(&str, &str, &str); 7] = [
    ("Google", "g", "https://www.google.com/search?q="), ("YouTube", "yt", "https://www.youtube.com/results?search_query="), ("Wikipedia", "wiki", "https://es.wikipedia.org/w/index.php?search="),
    ("Google Maps", "maps", "https://www.google.com/maps/search/"), ("GitHub", "gh", "https://github.com/search?q="), ("Imágenes", "img", "https://www.google.com/search?udm=2&q="), ("Traductor", "tr", "https://translate.google.com/?sl=auto&tl=es&op=translate&text="),
];
const KINDS: [&str; 7] = ["Buscar en Google", "Buscar en YouTube", "Buscar en Wikipedia", "Buscar en Maps", "Buscar en GitHub", "Buscar imágenes", "Traducir al español"];

pub fn esc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
pub fn web(k: usize, q: &str) -> Entry { Entry { name: q.trim().into(), kind: KINDS[k], icon: "web".into(), launch: format!("{}{}", WEBS[k].2, esc(q.trim())) } }
/// "yt gatos" busca gatos en YouTube.
pub fn bang(t: &str) -> Option<(usize, &str)> { let (p, q) = t.split_once(' ')?; let k = WEBS.iter().position(|w| w.1.eq_ignore_ascii_case(p))?; (!q.trim().is_empty()).then_some((k, q.trim())) }
/// Dirección web escrita tal cual. "main.rs" no cuenta: solo terminaciones que casi nunca son un archivo.
pub fn url(t: &str) -> Option<String> {
    let t = t.trim();
    if t.contains(char::is_whitespace) { return None }
    let low = t.to_lowercase();
    if (low.starts_with("https://") || low.starts_with("http://")) && t.len() > 10 { return Some(t.into()) }
    let host = low.split(['/', '?', '#']).next()?;
    let (name, port) = host.split_once(':').map_or((host, ""), |(a, b)| (a, b));
    if !port.chars().all(|c| c.is_ascii_digit()) || host.contains('@') || host.contains('\\') { return None }
    if name == "localhost" || name.parse::<std::net::Ipv4Addr>().is_ok() { return Some(format!("http://{t}")) }
    let (rest, end) = name.rsplit_once('.')?;
    let ok = !rest.is_empty() && name.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'));
    let known = ["com", "es", "org", "net", "io", "dev", "app", "ai", "gg", "tv", "me", "co", "eu", "info", "edu", "gov", "gob", "uk", "fr", "de", "it", "pt", "mx", "ar", "cl", "pe", "us", "cat", "gal", "eus", "xyz", "online", "shop", "store", "blog", "be", "ch", "nl", "cloud", "live", "news", "wiki"];
    (ok && (rest.starts_with("www.") || known.contains(&end))).then(|| format!("https://{t}"))
}

// ───────────── Índice de archivos ─────────────
/// Nombres de archivos y carpetas en dos tiras de texto largas: medio millón cabe en unos pocos megas.
#[derive(Default)]
pub struct Index { dirs: Vec<String>, dir: Vec<u32>, names: String, at: Vec<u32>, low: String, lat: Vec<u32> }
const FOLDER: u32 = 1 << 31;
const MAX: usize = 900_000;
/// Tope por carpeta de primer nivel fuera de tu perfil: una copia de seguridad enorme no debe echar al resto.
const QUOTA: usize = 150_000;
const SKIP: [&str; 16] = ["node_modules", "target", "__pycache__", "site-packages", "venv", "appdata", "windows", "windows.old", "program files", "program files (x86)", "programdata", "recovery", "perflogs", "windowsapps", "steamapps", "$recycle.bin"];
impl Index {
    pub fn len(&self) -> usize { self.dir.len() }
    fn push(&mut self, d: u32, name: &str, folder: bool) {
        self.dir.push(d | if folder { FOLDER } else { 0 });
        self.at.push(self.names.len() as u32); self.names.push_str(name);
        self.lat.push(self.low.len() as u32); self.low.push_str(&plain(name));
    }
    fn cut<'a>(s: &'a str, at: &[u32], i: usize) -> &'a str { &s[at[i] as usize..at.get(i + 1).map_or(s.len(), |e| *e as usize)] }
    fn name(&self, i: usize) -> &str { Self::cut(&self.names, &self.at, i) }
    fn path(&self, i: usize) -> PathBuf { PathBuf::from(&self.dirs[(self.dir[i] & !FOLDER) as usize]).join(self.name(i)) }
    /// Apunta lo que hay en una carpeta y devuelve sus subcarpetas.
    fn read(&mut self, d: &std::path::Path, seen: &mut HashSet<String>) -> Vec<PathBuf> {
        let p = d.to_string_lossy().to_string();
        let mut subs = vec![];
        if !seen.insert(p.to_lowercase()) { return subs }
        let Ok(rd) = std::fs::read_dir(d) else { return subs };
        let id = self.dirs.len() as u32;
        self.dirs.push(p);
        for e in rd.flatten() {
            if self.len() >= MAX { break }
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(['.', '~', '$']) { continue }
            // Ocultos y del sistema, fuera
            if e.metadata().is_ok_and(|m| m.file_attributes() & 6 != 0) { continue }
            let folder = e.file_type().is_ok_and(|t| t.is_dir());
            if folder && SKIP.contains(&name.to_lowercase().as_str()) { continue }
            self.push(id, &name, folder);
            if folder { subs.push(e.path()) }
        }
        subs
    }
    /// Recorre una carpeta y lo que cuelga de ella, primero lo menos profundo, hasta unos `quota` nombres.
    fn walk(&mut self, root: PathBuf, quota: usize, seen: &mut HashSet<String>) {
        let end = self.len() + quota;
        let mut st = std::collections::VecDeque::from([root]);
        while let Some(d) = st.pop_front() { if self.len() >= end.min(MAX) { return } st.extend(self.read(&d, seen)) }
    }
    /// Los mejores para `q`, ya normalizada. `stop` corta si se ha seguido escribiendo.
    pub fn find(&self, q: &str, max: usize, stop: impl Fn() -> bool) -> Vec<(i32, usize)> {
        let words: Vec<&str> = q.split_whitespace().collect();
        if words.is_empty() { return vec![] }
        // Con varias palabras, alguna puede estar en la ruta: "facturas 2025"
        let by_dir: Vec<u32> = if words.len() < 2 { vec![] } else { self.dirs.iter().map(|d| { let d = plain(d); words.iter().enumerate().fold(0, |m, (k, w)| m | (d.contains(w) as u32) << k.min(31)) }).collect() };
        let all = (1u32 << words.len().min(31)) - 1;
        let mut v = vec![];
        for i in 0..self.len() {
            if i % 8192 == 0 && stop() { return vec![] }
            let n = Self::cut(&self.low, &self.lat, i);
            let s = rank(n, q).or_else(|| {
                let d = *by_dir.get((self.dir[i] & !FOLDER) as usize)?;
                let own = words.iter().enumerate().fold(0, |m, (k, w)| m | (n.contains(w) as u32) << k.min(31));
                (own != 0 && own | d == all).then_some(40)
            });
            // Un nombre sin extensión idéntico vale casi como uno idéntico
            if let Some(s) = s { v.push((if s == 5 && n.rsplit_once('.').is_some_and(|x| x.0 == q) { 1 } else { s }, i)) }
        }
        let key = |x: &(i32, usize)| (x.0, self.lat.get(x.1 + 1).map_or(self.low.len() as u32, |e| *e) - self.lat[x.1], x.1);
        if v.len() > max { v.select_nth_unstable_by_key(max, key); v.truncate(max) }
        v.sort_unstable_by_key(key);
        v
    }
}

static INDEX: RwLock<Option<Arc<Index>>> = RwLock::new(None);
static BUSY: AtomicBool = AtomicBool::new(false);
static SEQ: AtomicU32 = AtomicU32::new(0);
static WHEN: RwLock<Option<Instant>> = RwLock::new(None);
/// Cuántos nombres hay y si aún se está recorriendo el disco.
pub fn status() -> (usize, bool) { (INDEX.read().map_or(0, |i| i.as_ref().map_or(0, |i| i.len())), BUSY.load(Relaxed)) }

/// Recorre los discos sin estorbar, si no se ha hecho en los últimos minutos.
pub fn refresh() {
    if WHEN.read().is_ok_and(|w| w.is_some_and(|t| t.elapsed().as_secs() < 600)) || BUSY.swap(true, Relaxed) { return }
    let _ = std::thread::Builder::new().name("archivos".into()).spawn(|| {
        use windows::Win32::System::Threading::*;
        unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN); }
        let (mut x, mut seen) = (Index::default(), HashSet::new());
        let known = crate::shell::user_dirs();
        let first = INDEX.read().is_ok_and(|i| i.is_none());
        for d in known { x.walk(d, MAX, &mut seen) }
        if let Some(h) = std::env::var_os("USERPROFILE") { x.walk(h.into(), MAX, &mut seen) }
        // La primera vez, lo tuyo ya se puede buscar mientras se recorre el resto
        if first { let y = Index { dirs: x.dirs.clone(), dir: x.dir.clone(), names: x.names.clone(), at: x.at.clone(), low: x.low.clone(), lat: x.lat.clone() }; if let Ok(mut i) = INDEX.write() { *i = Some(Arc::new(y)) } post(Msg::Indexed) }
        for d in crate::shell::fixed_drives() { for s in x.read(&d, &mut seen) { x.walk(s, QUOTA, &mut seen) } }
        x.names.shrink_to_fit(); x.low.shrink_to_fit(); x.dir.shrink_to_fit(); x.at.shrink_to_fit(); x.lat.shrink_to_fit();
        if let Ok(mut i) = INDEX.write() { *i = Some(Arc::new(x)) }
        if let Ok(mut w) = WHEN.write() { *w = Some(Instant::now()) }
        BUSY.store(false, Relaxed);
        post(Msg::Indexed);
    });
}

/// Los archivos y carpetas que más se parecen, con si son carpeta. Espera al resultado: no llamar desde la interfaz.
pub fn look(q: &str, max: usize) -> Vec<(String, bool)> {
    refresh();
    // Recién encendido puede no haber lista todavía
    for _ in 0..40 { if INDEX.read().is_ok_and(|i| i.is_some()) { break } std::thread::sleep(std::time::Duration::from_millis(100)) }
    let Some(x) = INDEX.read().ok().and_then(|i| i.clone()) else { return vec![] };
    x.find(q, max * 3, || false).into_iter().map(|h| (x.path(h.1), x.dir[h.1] & FOLDER != 0)).filter(|p| p.0.exists()).take(max).map(|p| (p.0.to_string_lossy().into(), p.1)).collect()
}

/// Pide archivos para lo escrito. La respuesta llega como `Msg::Found` con el mismo número.
pub fn ask(q: &str) -> u32 {
    static TX: OnceLock<Sender<(u32, String)>> = OnceLock::new();
    let n = SEQ.fetch_add(1, Relaxed) + 1;
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<(u32, String)>();
        let _ = std::thread::Builder::new().name("buscar".into()).spawn(move || {
            // Un icono por tipo de archivo: pedir el de cada uno llenaría la memoria
            let mut icons: HashMap<String, String> = HashMap::new();
            while let Ok((n, q)) = rx.recv() {
                let stop = || SEQ.load(Relaxed) != n;
                let Some(x) = INDEX.read().ok().and_then(|i| i.clone()).filter(|_| !stop()) else { continue };
                let hits = x.find(&q, 90, stop);
                let mut out = vec![];
                for (_, i) in hits {
                    if stop() || out.len() >= 60 { break }
                    let p = x.path(i);
                    // Desde el último repaso puede haberse borrado
                    if !p.exists() { continue }
                    let (folder, launch) = (x.dir[i] & FOLDER != 0, p.to_string_lossy().to_string());
                    let ext = if folder { "/".into() } else { p.extension().unwrap_or_default().to_string_lossy().to_lowercase() };
                    let icon = if matches!(ext.as_str(), "exe" | "lnk" | "ico" | "url") { launch.clone() } else { icons.entry(ext).or_insert_with(|| launch.clone()).clone() };
                    out.push(Entry { name: x.name(i).into(), kind: if folder { "Carpeta" } else { "Archivo" }, icon, launch });
                }
                if !stop() { post(Msg::Found(n, out)) }
            }
        });
        tx
    });
    let _ = tx.send((n, q.into()));
    n
}

// ───────────── Resultados ─────────────
impl State {
    /// Rehace la lista del buscador del centro. Con `typed`, lo escrito ha cambiado y se piden archivos nuevos.
    pub fn find(&mut self, typed: bool) {
        let t = self.search.text.trim().to_string();
        let q = plain(&t);
        let m = self.mode;
        if typed {
            self.sel = 0;
            if q.is_empty() { self.found.clear() } else {
                // Los de antes que siguen valiendo se quedan hasta que lleguen los nuevos
                self.found.retain(|e| rank(&plain(&e.name), &q).is_some());
                if matches!(m, 0 | 3) { self.found_seq = ask(&q) }
            }
        }
        let was = self.results.get(self.sel).map(|e| (e.kind, e.launch.clone()));
        let wins = |s: &Self| s.apps.iter().flat_map(|a| a.wins.iter().map(|w| Entry { name: if w.1.is_empty() { a.name.clone() } else { w.1.clone() }, kind: "Ventana", icon: a.icon.clone(), launch: format!("{}|{}", w.0, a.name) })).collect::<Vec<_>>();
        let mut v: Vec<Entry> = vec![];
        let day = self.now.date.num();
        self.orders.clear();
        // Las órdenes van en su propia lista; su fila lleva el número
        let push = |s: &mut Self, v: &mut Vec<Entry>, o: Orden| { let (icon, name, sub) = o.show(s); v.push(Entry { name, kind: "Orden", icon: icon.into(), launch: format!("{}|{sub}", s.orders.len()) }); s.orders.push(o) };
        if m == CLIPS { v = crate::porta::list(&self.clips, &q) }
        else if q.is_empty() {
            if m == 0 {
                if self.off.is_some() { push(self, &mut v, Orden::Cancelar) }
                let mut top: Vec<(f32, &Entry)> = self.all_apps.iter().map(|e| (self.uso.score(&e.launch, day), e)).filter(|e| e.0 >= 1.5).collect();
                top.sort_by(|a, b| b.0.total_cmp(&a.0));
                v.extend(top.into_iter().take(4).map(|e| e.1.clone()))
            }
            if matches!(m, 0 | 2) { v.extend(wins(self)) }
            if m == 0 { let have: HashSet<String> = v.iter().map(|e| e.launch.clone()).collect(); v.extend(self.apps.iter().filter(|a| a.pinned && a.wins.is_empty() && !have.contains(&a.launch)).map(|a| Entry { name: a.name.clone(), kind: "App", icon: a.icon.clone(), launch: a.launch.clone() })) }
            if m == 1 { v.extend(self.all_apps.iter().cloned()); v.sort_by(|a, b| self.uso.score(&b.launch, day).total_cmp(&self.uso.score(&a.launch, day))) }
        } else {
            if m == 0 {
                let o = ordenes::parse(&t, self.now, &self.cfg.modos, self.cfg.modo).or_else(|| {
                    // Lo mismo que se le puede decir de viva voz. Lo que ya se encuentra solo (una app) no se repite
                    let w = q.split_whitespace().next()?;
                    let one = q.split_whitespace().count() < 2;
                    if one || !crate::habla::starts(w) { return None }
                    let mut o = crate::habla::Voc::new(self, self.here).parse(&t)?;
                    Some(if o.len() == 1 { o.remove(0) } else { Orden::Varias(o) })
                });
                if let Some(o) = o { push(self, &mut v, o) }
            }
            if matches!(m, 0 | 4) {
                if let Some(u) = url(&t) { v.push(Entry { name: t.clone(), kind: "Abrir en el navegador", icon: "web".into(), launch: u }) }
                if let Some((k, q)) = bang(&t) { v.push(web(k, q)) }
            }
            if m == 0 && t.chars().any(|c| "+-*/×÷%^".contains(c)) { if let Some(n) = calc(&t) { v.push(Entry { name: fmt_num(n), kind: "Cálculo", icon: "calc".into(), launch: String::new() }) } }
            if matches!(m, 0 | 3) {
                let b = t.as_bytes();
                // Una ruta escrita a mano. Solo de discos: una de red podría dejar esperando
                if b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/') && std::path::Path::new(&t).exists() { v.push(Entry { name: t.clone(), kind: if std::path::Path::new(&t).is_dir() { "Carpeta" } else { "Archivo" }, icon: t.replace('/', "\\"), launch: t.replace('/', "\\") }) }
            }
            let mut hits: Vec<(i32, Entry)> = vec![];
            let mut add = |bonus: i32, e: Entry| if let Some(s) = rank(&plain(&e.name), &q) { hits.push((s + bonus - self.uso.boost(&e.launch, &q, day), e)) };
            if matches!(m, 0 | 1) { for e in &self.all_apps { add(0, e.clone()) } }
            if matches!(m, 0 | 2) { for e in wins(self) { add(2, e) } }
            if m == 0 { for (n, u) in AJUSTES { add(12, Entry { name: n.to_string(), kind: "Ajustes", icon: "ajustes".into(), launch: u.to_string() }) } }
            // Una ventana también se encuentra por el nombre de su app
            if matches!(m, 0 | 2) { for e in wins(self) { let app = plain(e.launch.split_once('|').map_or("", |x| x.1)); if rank(&plain(&e.name), &q).is_none() { if let Some(s) = rank(&app, &q) { hits.push((s + 3, e)) } } } }
            hits.sort_by(|a, b| (a.0, a.1.name.chars().count()).cmp(&(b.0, b.1.name.chars().count())));
            hits.truncate(if m == 0 { 8 } else { 60 });
            v.extend(hits.into_iter().map(|h| h.1));
            if m == 0 {
                let mut extra: Vec<Orden> = self.cfg.modos.iter().enumerate().filter(|(_, x)| q.chars().count() > 1 && rank(&plain(&format!("modo {}", x.name)), &q).is_some()).map(|x| Orden::Modo(x.0)).collect();
                extra.extend(ordenes::hints(&q).into_iter().filter_map(|h| ordenes::parse(h, self.now, &[], None)));
                for o in extra { if !self.orders.contains(&o) { push(self, &mut v, o) } }
            }
            if matches!(m, 0 | 3) { let have: HashSet<String> = v.iter().map(|e| e.launch.clone()).collect(); let mut f: Vec<Entry> = self.found.clone(); f.sort_by_key(|e| -self.uso.boost(&e.launch, &q, day)); v.extend(f.iter().filter(|e| !have.contains(&e.launch)).take(if m == 0 { 20 } else { 60 }).cloned()) }
            if m == 4 { for k in 0..WEBS.len() { v.push(web(k, &t)) } } else if m == 0 { v.push(web(0, &t)) }
            // Una frase que no es ninguna orden: la primera fila es pedírselo a Claude
            if m == 0 && self.cfg.ia && q.split_whitespace().count() > 2 { let at = if self.orders.is_empty() && v.first().is_none_or(|e| !matches!(e.kind, "Ventana" | "App")) { 0 } else { v.len() }; v.insert(at, Entry { name: t.clone(), kind: IA, icon: "o_ia".into(), launch: String::new() }) }
        }
        self.results = v;
        // Si llegan archivos mientras se elige, la elección no se mueve de sitio
        if !typed { if let Some(w) = was { if self.sel > 0 { if let Some(k) = self.results.iter().position(|e| (e.kind, &e.launch) == (w.0, &w.1)) { self.sel = k } } } }
        self.sel = self.sel.min(self.results.len().saturating_sub(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn idx() -> Index {
        let mut x = Index { dirs: vec![r"C:\Yo\Facturas".into(), r"D:\Fotos".into()], ..Default::default() };
        for (d, n, f) in [(0, "Enero 2025.pdf", false), (0, "enero.pdf", false), (1, "Playa enero.jpg", false), (1, "Ñandú y camión.png", false), (1, "2025", true)] { x.push(d, n, f) }
        x
    }
    fn names(q: &str) -> Vec<String> { let x = idx(); x.find(&plain(q), 9, || false).into_iter().map(|h| x.name(h.1).to_string()).collect() }
    #[test] fn archivos() {
        assert_eq!(names("enero"), ["enero.pdf", "Enero 2025.pdf", "Playa enero.jpg"]);
        assert_eq!(names("camion"), ["Ñandú y camión.png"]);
        assert_eq!(names("facturas enero"), ["enero.pdf", "Enero 2025.pdf"]);
        assert!(names("nada de eso").is_empty());
        assert_eq!(idx().path(4), PathBuf::from(r"D:\Fotos\2025"));
        assert!(idx().find("enero", 9, || true).is_empty());
        assert_eq!(idx().find("enero", 1, || false).len(), 1);
    }
    /// Medida con los discos de verdad: cargo test discos -- --ignored --nocapture
    #[test] #[ignore] fn discos() {
        let t = Instant::now(); refresh();
        let mut first = false;
        while status().1 { std::thread::sleep(std::time::Duration::from_millis(50)); if !first && status().0 > 0 { first = true; println!("lo tuyo: {} en {:?}", status().0, t.elapsed()) } }
        let x = INDEX.read().unwrap().clone().unwrap();
        assert!(crate::shell::fixed_drives().iter().all(|d| x.dirs.iter().any(|p| p.starts_with(&*d.to_string_lossy()))));
        println!("todo: {} en {:?}; carpetas {}; {} MB", x.len(), t.elapsed(), x.dirs.len(), (x.names.len() + x.low.len() + x.len() * 12 + x.dirs.iter().map(|d| d.len() + 24).sum::<usize>()) >> 20);
        for q in ["a", "e", "foto", "main rs", "users documents a", "zzzqq"] { let t = Instant::now(); let n = x.find(q, 90, || false).len(); println!("{q:?}: {n} en {:?}", t.elapsed()) }
    }
    #[test] fn direcciones() {
        assert_eq!(url("github.com").as_deref(), Some("https://github.com"));
        assert_eq!(url("https://a.b/c?d=1").as_deref(), Some("https://a.b/c?d=1"));
        assert_eq!(url("localhost:3000/x").as_deref(), Some("http://localhost:3000/x"));
        assert_eq!(url("192.168.1.1").as_deref(), Some("http://192.168.1.1"));
        for t in ["main.rs", "informe.pdf", "hola", "hola que tal.com", "3.5", "file://x", "javascript:alert(1)", "a@b.com", ".com", r"c:\x.com"] { assert_eq!(url(t), None, "{t}") }
    }
    #[test] fn la_web() {
        assert_eq!(web(0, "café & té").launch, "https://www.google.com/search?q=caf%C3%A9%20%26%20t%C3%A9");
        assert_eq!(bang("yt gatos").map(|b| (WEBS[b.0].0, b.1)), Some(("YouTube", "gatos")));
        assert!(bang("yt ").is_none() && bang("yoga gatos").is_none());
    }
    #[test] fn lista() {
        let mut s = State::new(Cfg::default());
        s.all_apps = vec![Entry { name: "Calculadora".into(), kind: "App", icon: String::new(), launch: "calc".into() }];
        s.apps = vec![AppItem { name: "Editor".into(), wins: vec![(7, "calendario.txt".into())], ..Default::default() }];
        s.find(true); assert_eq!(s.results[0].launch, "7|Editor");
        s.search.set("cal"); s.find(true);
        assert_eq!(s.results.iter().map(|e| e.kind).collect::<Vec<_>>(), ["App", "Ventana", "Buscar en Google"]);
        // Llegan archivos con la web elegida: sigue elegida
        s.sel = 2; s.found = vec![Entry { name: "calor.txt".into(), kind: "Archivo", icon: String::new(), launch: r"C:\calor.txt".into() }]; s.find(false);
        assert_eq!((s.results.len(), s.sel), (4, 3));
        s.search.set("editor"); s.find(true); assert_eq!(s.results[0].kind, "Ventana");
        s.search.set("2+2"); s.find(true); assert_eq!(s.results[0].name, "4");
        s.mode = 4; s.search.set("rust"); s.find(true); assert_eq!(s.results.len(), WEBS.len());
    }
}
