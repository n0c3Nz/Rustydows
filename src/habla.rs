//! Lo que se le puede pedir a la barra hablando o escribiendo: «modo directo y abre discord y spotify en mosaico en la pantalla 2».
//! La gramática del reconocedor y el intérprete salen de las mismas listas: lo que se puede oír se sabe hacer.
use crate::frases::{number, plain};
use crate::ordenes::{self, Orden};
use crate::state::*;
use crate::ui::P;

/// Una app de la que se habla.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Quien { pub name: String, pub icon: String, pub launch: String, pub exe: String, pub aumid: String }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Donde { Todas, Una(usize) }
/// Cómo se colocan las apps que se abren.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Como { pub tile: bool, pub layout: Option<usize>, pub at: Option<Donde>, pub max: bool, /** En esa parte de la pantalla. */ pub zone: Option<[f32; 4]> }

/// Lo que se puede nombrar: cada cosa con sus formas de decirla.
#[derive(Default)]
pub struct Voc { modos: Vec<Vec<String>>, layouts: Vec<Vec<String>>, walls: Vec<Vec<String>>, apps: Vec<(Vec<String>, Quien)>, screens: Vec<(String, bool)>, here: usize, put: Option<usize>, now: Now, raw: Vec<crate::modos::Modo>, /** En conversación y con el modo libre: también lo que se hace en la ventana de delante. */ pub manos: bool, /** En conversación: nadie dice cuándo ha acabado. */ pub charla: bool }

/// Paneles que se abren por su nombre.
const PANELS: [(&str, P); 15] = [("ajustes de la barra", P::Ajustes), ("calendario", P::Calendar), ("panel del día", P::Dash), ("notas", P::Notes), ("avisos", P::Notifs), ("notificaciones", P::Notifs), ("centro de control", P::Control), ("herramientas", P::Tools), ("aspecto", P::Look), ("fondos", P::Walls), ("plantillas", P::Zones), ("modos", P::Modos), ("actualizaciones", P::Update), ("la llamada", P::Call), ("conexión con discord", P::CallLink)];
pub fn panel_of(n: &str) -> Option<P> { PANELS.iter().find(|x| plain(x.0) == plain(n)).map(|x| x.1) }
pub fn panel(p: P) -> &'static str { PANELS.iter().find(|x| x.1 == p).map_or("", |x| x.0) }
/// Palabras inglesas tal y como se dicen en español: el reconocedor lee todo con las reglas del español.
const SOUNDS: [(&str, &str); 58] = [("steam", "estim"), ("spotify", "espotifai"), ("discord", "discor"), ("chrome", "crom"), ("google", "gúguel"), ("youtube", "yutub"), ("studio", "estudio"), ("code", "coud"), ("blitz", "blits"), ("claude", "clod"), ("teams", "tims"), ("edge", "ech"), ("outlook", "autluk"), ("word", "guord"), ("powerpoint", "páuerpoint"), ("minecraft", "maincraf"), ("launcher", "lóncher"), ("league", "lig"), ("legends", "léyends"), ("riot", "ráyot"), ("hytale", "jáiteil"), ("epic", "épic"), ("games", "gueims"), ("game", "gueim"), ("store", "estor"), ("firefox", "fáyerfox"), ("docker", "dóquer"), ("desktop", "désctop"), ("unity", "yúniti"), ("tailscale", "teilsqueil"), ("github", "guitjab"), ("twitch", "tuich"), ("paint", "peint"), ("hub", "jab"), ("working", "guorkin"), ("work", "guork"), ("gaming", "gueimin"), ("stream", "estrim"), ("streaming", "estrimin"), ("coding", "coudin"), ("music", "miúsic"), ("xbox", "ecsbox"), ("power", "páuer"), ("curse", "kers"), ("forge", "forch"), ("office", "ofis"), ("writer", "ráiter"), ("onedrive", "uandraif"), ("drive", "draif"), ("workstation", "guorksteishon"), ("player", "pléyer"), ("center", "sénter"), ("connect", "conéct"), ("wallet", "guálet"), ("terminal", "terminal"), ("app", "ap"), ("chill", "chil"), ("ai", "ei ai")];
/// Otros nombres que la gente usa.
const NICKS: [(&str, &[&str]); 12] = [("league of legends", &["lol", "el lol", "tft", "te efe te", "teamfight tactics"]), ("riot client", &["riot", "cliente de riot"]), ("visual studio code", &["code", "uve ese code"]), ("obs studio", &["obs", "o be ese"]), ("explorador de archivos", &["explorador", "archivos"]), ("navegador opera", &["opera", "navegador"]), ("opera gx", &["opera", "navegador"]), ("chatgpt", &["chat ge pe te", "chat gpt"]), ("bloc de notas", &["bloc"]), ("administrador de tareas", &["tareas"]), ("configuracion", &["ajustes", "ajustes de windows"]), ("google chrome", &["navegador"])];
const JUNK: [&str; 26] = ["uninstall", "desinstalar", "documentation", "manual", "faq", "release notes", "homepage", "license", "sample ", "tools for", "command prompt", "kali-linux", "support center", "visite ", "acerca de", "revision history", "module docs", "report a problem", "example", "help", "developer powershell", "update", "actualizacion", "wow)", "x86", "(32"];
const VENDORS: [&str; 9] = ["microsoft", "google", "nvidia", "oracle", "razer", "samsung", "vmware", "adobe", "windows"];

/// ¿Empieza así alguna orden? Para no mirar todo lo demás en cada tecla.
pub fn starts(w: &str) -> bool { ["abre", "abreme", "abrir", "lanza", "inicia", "pon", "ponme", "ponnos", "poner", "activa", "desactiva", "cambia", "usa", "aplica", "modo", "plantilla", "mosaico", "fondo", "cierra", "cerrar", "silencia", "mutea", "sube", "baja", "cuelga", "sal", "quita", "quitame", "minimiza", "ordena", "organiza", "todo", "pausa", "para", "siguiente", "cancion", "pasa", "deja", "dejalo", "reproduce", "anade", "anademe", "mete"].contains(&w) }
fn letter(c: char) -> &'static str { match c { 'a' => "a", 'b' => "be", 'c' => "ce", 'd' => "de", 'e' => "e", 'f' => "efe", 'g' => "ge", 'h' => "hache", 'i' => "i", 'j' => "jota", 'k' => "ca", 'l' => "ele", 'm' => "eme", 'n' => "ene", 'o' => "o", 'p' => "pe", 'q' => "cu", 'r' => "erre", 's' => "ese", 't' => "te", 'u' => "u", 'v' => "uve", 'w' => "uve doble", 'x' => "equis", 'y' => "i griega", 'z' => "zeta", _ => "" } }
/// Las formas de decir un nombre: como se escribe, como suena y sin la marca de delante.
fn says(name: &str) -> Vec<String> {
    let cut = name.split(['(', ':']).next().unwrap_or(name);
    // «ChatGPT» son dos palabras
    let mut s = String::new();
    let c: Vec<char> = cut.chars().collect();
    for (k, x) in c.iter().enumerate() {
        if k > 0 && x.is_uppercase() && c[k - 1].is_lowercase() { s.push(' ') }
        s.push(if x.is_alphanumeric() { *x } else { ' ' });
    }
    let w: Vec<&str> = s.split_whitespace().enumerate().filter(|(k, w)| *k == 0 || !w.chars().any(|c| c.is_ascii_digit())).map(|x| x.1).collect();
    if w.is_empty() { return vec![] }
    let how = |w: &[&str]| -> [String; 2] {
        let low: Vec<String> = w.iter().map(|x| x.to_lowercase()).collect();
        let snd: Vec<String> = w.iter().zip(&low).map(|(x, l)| {
            if let Some(s) = SOUNDS.iter().find(|s| s.0 == plain(l)) { return s.1.to_string() }
            // Las siglas se deletrean
            if x.len() > 1 && x.len() < 5 && x.chars().all(|c| c.is_ascii_uppercase()) { return x.to_lowercase().chars().map(letter).collect::<Vec<_>>().join(" ") }
            l.clone()
        }).collect();
        [low.join(" "), snd.join(" ")]
    };
    let mut v: Vec<String> = how(&w).into();
    v.push(plain(cut.trim()).split_whitespace().collect::<Vec<_>>().join(" "));
    if w.len() > 1 && VENDORS.contains(&w[0].to_lowercase().as_str()) { v.extend(how(&w[1..])) }
    let p = plain(&w.join(" "));
    for (n, a) in NICKS { if plain(name) == n || p == n { v.extend(a.iter().map(|a| a.to_string())) } }
    let mut out: Vec<String> = vec![];
    for x in v { let ok = !x.is_empty() && x.chars().all(|c| c.is_alphanumeric() || c == ' '); if ok && !out.iter().any(|o| o == &x) { out.push(x) } }
    out
}
fn tens(w: &str) -> Option<i64> { Some(match w { "treinta" => 30, "cuarenta" => 40, "cincuenta" => 50, "sesenta" => 60, "setenta" => 70, "ochenta" => 80, "noventa" => 90, _ => return None }) }
/// Minúsculas, sin acentos ni signos, y los números en cifras.
pub fn words(s: &str) -> Vec<String> {
    let s: String = plain(s).chars().map(|c| if c.is_alphanumeric() || matches!(c, ':' | '%') { c.to_string() } else if c == ',' { " y ".into() } else { " ".into() }).collect();
    let w: Vec<&str> = s.split_whitespace().collect();
    let (mut v, mut k) = (vec![], 0);
    while k < w.len() {
        let x = w[k];
        if let Some(t) = tens(x) {
            // «sesenta y un temporizador» son dos cosas; «treinta y un minutos», una
            let two = matches!(w.get(k + 2), Some(&("un" | "una"))) && !w.get(k + 3).is_some_and(|n| ["minuto", "segundo", "hora", "por"].iter().any(|u| n.starts_with(u)));
            if w.get(k + 1) == Some(&"y") && !two { if let Some(u) = w.get(k + 2).and_then(|u| number(u)).filter(|u| (1..10).contains(u)) { v.push((t + u).to_string()); k += 3; continue } }
            v.push(t.to_string());
        } else if x == "cien" { v.push("100".into()) }
        else if let Some(n) = number(x).filter(|_| !matches!(x, "un" | "una" | "one" | "two" | "ten")) { v.push(n.to_string()) }
        else { v.push(x.into()) }
        k += 1;
    }
    v
}

/// Verbos con los que se suele empezar: ayudan al dictado.
const VERBS: [&str; 22] = ["abre", "ábreme", "ábrelo", "cierra", "ciérrame", "pon", "ponme", "quita", "quítame", "busca", "búscame", "prepárame", "recuérdame", "avísame", "apúntame", "dime", "mueve", "sube", "baja", "deja", "sí", "no"];
impl Voc {
    pub fn now(&self) -> Now { self.now }
    /// En el mismo tipo de conversación que `v`.
    pub fn como(mut self, v: &Voc) -> Voc { self.charla = v.charla; self.manos = v.manos; self }
    fn only<T>(s: &str, f: impl Fn(&mut Cur) -> Option<T>) -> Option<T> { let w = words(s); let w: Vec<&str> = w.iter().map(|s| s.as_str()).collect(); let mut c = Cur(&w); while c.any(&["el", "la", "los", "las"]) {} let r = f(&mut c)?; c.end().then_some(r) }
    /// Cada cosa por su nombre, escrito como sea.
    pub fn quien(&self, s: &str) -> Option<Quien> {
        Self::only(s, |c| self.app(c)).or_else(|| {
            // «Opera» vale por «Opera GX» si no hay otra que se llame así
            let q = plain(s); if q.chars().count() < 3 { return None }
            let v: Vec<&Quien> = self.apps.iter().map(|a| &a.1).filter(|a| { let n = plain(&a.name); n.split_whitespace().collect::<Vec<_>>().windows(q.split_whitespace().count().max(1)).any(|w| w.join(" ") == q) }).collect();
            if v.len() == 1 { Some(v[0].clone()) } else { None }
        })
    }
    /// ¿Es el nombre de algo de aquí?
    /// Las apps que se nombran en una frase cualquiera, sin repetir.
    pub fn nombradas(&self, s: &str) -> Vec<Quien> {
        const NO: [&str; 14] = ["musica", "sonido", "volumen", "audio", "pantalla", "ventana", "cancion", "monitor", "mitad", "lado", "windows", "modo", "grande", "derecha"];
        let w = words(s);
        let w: Vec<&str> = w.iter().map(|s| s.as_str()).collect();
        let (mut v, mut k): (Vec<Quien>, usize) = (vec![], 0);
        while k < w.len() {
            let mut c = Cur(&w[k..]);
            let q = if NO.contains(&w[k]) { None } else { self.app(&mut c).or_else(|| if w[k].len() > 3 { self.quien(w[k]) } else { None }) };
            k += (w.len() - k - c.0.len()).max(1);
            if let Some(q) = q { if !v.contains(&q) { v.push(q) } }
        }
        v
    }
    pub fn sabe(&self, s: &str) -> bool { Self::only(s, |c| self.app(c)).is_some() || self.modo(s).is_some() || self.plantilla(s).is_some() || self.fondo(s).is_some() || panel_of(s).is_some() }
    pub fn like(&self, s: &str) -> Vec<String> { let q = plain(s); let w: Vec<&str> = q.split_whitespace().filter(|w| w.len() > 2).collect(); self.apps.iter().filter(|a| { let n = plain(&a.1.name); w.iter().any(|w| n.contains(w)) }).map(|a| a.1.name.clone()).take(6).collect() }
    pub fn plantilla(&self, s: &str) -> Option<usize> { Self::only(s, |c| { c.any(&["plantilla"]); c.name(&self.layouts) }) }
    pub fn modo(&self, s: &str) -> Option<usize> { Self::only(s, |c| { c.any(&["modo"]); c.name(&self.modos) }) }
    pub fn fondo(&self, s: &str) -> Option<usize> { Self::only(s, |c| { c.any(&["fondo"]); c.name(&self.walls) }) }
    pub fn donde(&self, s: &str) -> Option<Donde> { Self::only(s, |c| self.place(c)).or_else(|| Self::only(&format!("pantalla {s}"), |c| self.place(c))).or_else(|| Self::only(&format!("{s} pantalla"), |c| self.place(c))) }
    /// Apps que conviene contarle a Claude: las de la barra y las que más se usan.
    pub fn some(&self, n: usize) -> Vec<&str> { self.apps.iter().take(n).map(|a| a.1.name.as_str()).collect() }
    fn names(&self) -> Vec<String> { let mut v: Vec<String> = self.apps.iter().take(40).flat_map(|a| a.0.iter().take(2).cloned()).chain(self.modos.iter().flatten().map(|m| format!("modo {m}"))).chain(self.layouts.iter().flatten().cloned()).filter(|s| s.chars().count() > 2 && !s.chars().any(|c| c.is_ascii_digit())).collect(); v.sort(); v.dedup(); v }
    /// Gramática para hablar libre: el dictado de Windows, ayudado con los nombres de aquí.
    pub fn libre(&self) -> String {
        let alt = |v: Vec<String>| { let mut x = String::new(); G::Alt(v.into_iter().map(G::Word).collect()).xml(&mut x); x };
        let d = "<ruleref uri=\"grammar:dictation\" type=\"application/srgs+xml\"/>";
        format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<grammar version=\"1.0\" xml:lang=\"es-ES\" root=\"r\" mode=\"voice\" xmlns=\"http://www.w3.org/2001/06/grammar\">\n<rule id=\"r\" scope=\"public\"><item repeat=\"0-1\">{}</item><item repeat=\"1-16\"><one-of><item><ruleref uri=\"#n\"/></item><item>{d}</item></one-of></item></rule><rule id=\"n\">{}</rule></grammar>", alt(VERBS.map(String::from).to_vec()), alt(self.names()))
    }
    /// Los nombres oídos «en español» vuelven a como se escriben: «espotifai» es Spotify.
    pub fn real(&self, t: &str) -> String {
        let mut o = format!(" {t} ");
        let mut v: Vec<(&String, &str)> = self.apps.iter().take(40).flat_map(|a| a.0.iter().map(|s| (s, a.1.name.as_str()))).filter(|x| x.0.chars().count() > 3 && plain(x.0) != plain(x.1)).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.0.len()));
        for (s, n) in v { if SOUNDS.iter().any(|w| s.split(' ').any(|p| p == w.1)) { o = o.replace(&format!(" {s} "), &format!(" {n} ")) } }
        o.trim().into()
    }
    /// `here`: la pantalla en la que se está.
    pub fn new(st: &State, here: usize) -> Voc {
        let mut apps: Vec<(Vec<String>, Quien)> = vec![];
        let mut seen: std::collections::HashSet<Vec<String>> = Default::default();
        let mut add = |name: &str, q: Quien| {
            let v: Vec<String> = says(name).into_iter().filter(|s| seen.insert(words(s))).collect();
            if !v.is_empty() { apps.push((v, q)) }
        };
        // Primero lo que está en la barra, que es lo que manda si dos se llaman igual
        for a in &st.apps { if !a.launch.is_empty() { add(&a.name, Quien { name: a.name.clone(), icon: a.icon.clone(), launch: a.launch.clone(), exe: a.exe.clone(), aumid: a.aumid.clone() }) } }
        let day = st.now.date.num();
        let mut rest: Vec<&Entry> = st.all_apps.iter().filter(|e| { let n = plain(&e.name); n.len() < 40 && !JUNK.iter().any(|j| n.contains(j)) }).collect();
        rest.sort_by(|a, b| st.uso.score(&b.launch, day).total_cmp(&st.uso.score(&a.launch, day)));
        for e in rest.into_iter().take(260) { add(&e.name, Quien { name: e.name.clone(), icon: e.icon.clone(), launch: e.launch.clone(), ..Default::default() }) }
        let c = &st.cfg;
        // Lo aprendido al corregir manda sobre los nombres de siempre
        for a in c.apodos.iter().filter(|_| c.ia_aprende) {
            let Some(k) = apps.iter().position(|x| x.1.launch == a.launch).or_else(|| apps.iter().position(|x| x.1.name == a.app)) else { continue };
            let d = words(&a.dicho);
            for x in &mut apps { x.0.retain(|s| words(s) != d) }
            apps[k].0.push(a.dicho.clone())
        }
        Voc { modos: c.modos.iter().map(|m| says(&m.name)).collect(), layouts: c.layouts.iter().map(|l| says(&l.name)).collect(), walls: crate::walls::NAMES.iter().map(|n| says(n)).collect(), apps, screens: st.screens.iter().map(|s| (s.n.clone(), s.main)).collect(), here, put: c.modo, now: st.now, raw: c.modos.clone(), manos: false, charla: false }
    }
    /// Entiende una frase entera, con una o varias órdenes.
    pub fn parse(&self, text: &str) -> Option<Vec<Orden>> {
        // Con una guía a la vista, «siguiente» es el paso: lo enseña Claude
        if crate::guia::sigue(&[text]) { return None }
        // Lo que apunta texto libre se queda con sus mayúsculas y sus «y»
        if let Some(o) = ordenes::parse(text, self.now, &self.raw, self.put) { return Some(vec![o]) }
        if self.manos { if let Some((q, e)) = crate::gesto::busca(text) { return Some(vec![Orden::Busca(q, e)]) } }
        let w = words(text);
        let w: Vec<&str> = w.iter().map(|s| s.as_str()).collect();
        let mut t = &w[..];
        while let Some(x) = t.first() { if matches!(*x, "oye" | "rustydows" | "vale" | "venga") { t = &t[1..] } else { break } }
        self.many(t)
    }
    fn many(&self, t: &[&str]) -> Option<Vec<Orden>> {
        let mut t = t;
        while t.first().is_some_and(|w| matches!(*w, "y" | "luego" | "despues" | "tambien")) { t = &t[1..] }
        while t.len() > 1 && t.last().is_some_and(|w| matches!(*w, "porfa" | "y")) || t.len() > 2 && t.ends_with(&["por", "favor"]) { t = &t[..t.len() - if t.ends_with(&["favor"]) { 2 } else { 1 }] }
        if t.is_empty() { return None }
        if let Some(o) = self.one(t) { return Some(vec![o]) }
        for k in (1..t.len() - 1).rev().filter(|k| t[*k] == "y") {
            if let (Some(a), Some(b)) = (self.one(&t[..k]), self.many(&t[k + 1..])) { return Some([vec![a], b].concat()) }
        }
        None
    }
    fn one(&self, t: &[&str]) -> Option<Orden> {
        use Orden::*;
        let all = t.join(" ");
        match all.as_str() {
            "silenciame" | "muteame" | "silencia el micro" | "silencia el microfono" | "mutea el micro" | "cierra el micro" | "apaga el micro" => return Some(Micro(true)),
            "activa el micro" | "abre el micro" | "enciende el micro" | "desmuteame" | "quitame el silencio" => return Some(Micro(false)),
            "ensordeceme" | "silencia discord" | "mutea discord" | "silencia la llamada" => return Some(Sordo(true)),
            "activa discord" | "desmutea discord" | "quita el silencio de discord" | "activa la llamada" => return Some(Sordo(false)),
            "cuelga" | "cuelga la llamada" | "sal de la llamada" | "salte de la llamada" => return Some(Cuelga),
            "pausa" | "pausa la musica" | "para la musica" | "pausa el video" | "para el video" | "pausalo" | "pon pausa" | "dale a pausa" => return Some(Suena(0)),
            "sigue" | "reanuda" | "pon musica" | "pon la musica" | "reanuda la musica" | "dale al play" | "sigue el video" | "sigue con el video" | "reanuda el video" | "quita la pausa" => return Some(Suena(1)),
            "siguiente" | "siguiente cancion" | "pasa la cancion" | "pasa de cancion" | "otra cancion" | "siguiente video" | "video siguiente" | "pon el siguiente video" | "pon el video siguiente" | "pasa al siguiente video" | "pasa de video" => return Some(Suena(2)),
            "anterior" | "cancion anterior" | "pon la anterior" | "vuelve a la anterior" | "video anterior" | "pon el video anterior" | "vuelve al video anterior" => return Some(Suena(3)),
            "minimiza todo" | "minimizalo todo" | "ensename el escritorio" | "muestra el escritorio" | "escritorio" => return Some(Escritorio),
            "deshaz" | "deshacer" | "dejalo como estaba" | "deja las ventanas como estaban" => return Some(Deshacer),
            "ordena las ventanas" | "organiza las ventanas" | "todo en mosaico" | "ponlo todo en mosaico" => return Some(Mosaico(None)),
            "quita el modo" | "quitame el modo" | "sal del modo" | "desactiva el modo" => return Some(SinModo),
            "cancela" | "cancelalo" => return Some(Cancelar),
            _ => {}
        }
        if self.manos { if let Some(g) = crate::gesto::Gesto::parse(t) { return Some(Mano(g)) } }
        if let Some(o) = crate::llano::antes(t) { return Some(o) }
        if let Some(p) = crate::spoti::Pide::parse(t) { return Some(Spoti(p)) }
        self.fijo(t, &all).or_else(|| crate::llano::entiende(t, self))
    }
    /// Las órdenes de siempre, con sus palabras justas.
    fn fijo(&self, t: &[&str], all: &str) -> Option<Orden> {
        use Orden::*;
        let mut c = Cur(t);
        if c.any(&["sube", "subele", "aumenta"]) { return self.volume(c, 1) }
        if c.any(&["baja", "bajale", "reduce"]) { return self.volume(c, -1) }
        if c.any(&["cierra", "cerrar", "cierrame"]) { let v = self.list(&mut c, None)?; return c.end().then_some(Cerrar(v)) }
        if c.any(&["silencia", "mutea"]) { let v = self.list(&mut c, None)?; return (c.end() && v.len() == 1).then(|| Calla(v[0].clone(), true)) }
        let put = c.any(&["ponme", "ponnos", "pon", "poner", "activa", "activar", "cambia", "quiero", "usa", "aplica", "pasa"]);
        let open = !put && c.any(&["abre", "abreme", "abrir", "abrenos", "lanza", "inicia"]);
        while c.any(&["a", "al", "en", "el", "la", "los", "las", "un", "una"]) {}
        if !open {
            if c.any(&["modo"]) { if let Some(k) = c.name(&self.modos) { return c.end().then_some(Modo(k)) } return ordenes::parse(&format!("modo {}", c.0.join(" ")), self.now, &[], self.put) }
            if c.any(&["plantilla", "distribucion"]) { let k = c.name(&self.layouts)?; let at = self.place(&mut c); return c.end().then_some(Plantilla(k, at)) }
            if c.any(&["mosaico"]) { let at = self.place(&mut c); return c.end().then_some(Mosaico(at)) }
            if c.any(&["fondo"]) {
                c.any(&["de pantalla", "de"]);
                if c.any(&["windows"]) { return c.end().then_some(Fondo(0)) }
                let k = c.name(&self.walls)?; return c.end().then_some(Fondo(k as u8 + 1))
            }
        }
        if open || put { if let Some((_, p)) = PANELS.iter().find(|p| c.0.join(" ") == words(p.0).join(" ").trim_start_matches("la ")) { return Some(Panel(*p)) } }
        if open || put {
            let mut how = Como::default();
            if let Some(v) = self.list(&mut c, Some(&mut how)) { if c.end() { return Some(Abrir(v, how)) } }
        }
        // Temporizador, volumen, apagar dentro de un rato…
        while c.any(&["a", "al", "en", "el", "la", "un", "una"]) {}
        ordenes::parse(&if open { all.to_string() } else { c.0.join(" ") }, self.now, &[], self.put)
    }
    /// «sube el volumen», «baja spotify un poco», «sube discord al 80».
    fn volume(&self, mut c: Cur, sign: i8) -> Option<Orden> {
        c.any(&["el", "la"]);
        let whole = c.any(&["volumen", "musica"]);
        if whole { c.any(&["de", "a"]); }
        let who = self.app(&mut c);
        if !whole && who.is_none() { return None }
        if c.any(&["al", "a"]) {
            let n: u8 = c.0.first()?.trim_end_matches('%').parse().ok().filter(|n| *n <= 100)?;
            c.0 = &c.0[1..]; c.any(&["por ciento", "%"]);
            return c.end().then(|| who.map_or(Orden::Volumen(n), |q| Orden::VolApp(q, None, n)))
        }
        let by = if c.any(&["un poco", "un poquito"]) { 5 } else if c.any(&["mucho", "bastante"]) { 25 } else { 10 } * sign;
        c.end().then(|| who.map_or(Orden::Sube(by), |q| Orden::VolApp(q, Some(by), 0)))
    }
    /// Una pantalla nombrada al principio, y cuántas palabras ocupa.
    pub fn sitio(&self, t: &[&str]) -> Option<(Donde, usize)> { let mut c = Cur(t); let d = self.place(&mut c)?; Some((d, t.len() - c.0.len())) }
    /// Una app nombrada al principio, y cuántas palabras ocupa.
    pub fn programa(&self, t: &[&str]) -> Option<(Quien, usize)> { let mut c = Cur(t); let q = self.app(&mut c)?; Some((q, t.len() - c.0.len())) }
    fn app(&self, c: &mut Cur) -> Option<Quien> {
        let mut best: Option<(usize, &Quien)> = None;
        for (v, q) in &self.apps { for s in v { let n = c.starts(&words(s)); if n > best.map_or(0, |b| b.0) { best = Some((n, q)) } } }
        // «El otro Discord», después de abrir el que no era
        let Some((n, q)) = best else { let (q, n) = crate::apodos::otra(c.0, self.apps.iter().map(|a| &a.1))?; c.0 = &c.0[n..]; return Some(q) };
        c.0 = &c.0[n..];
        Some(q.clone())
    }
    /// Una o varias apps y, con `how`, cómo se colocan.
    fn list(&self, c: &mut Cur, mut how: Option<&mut Como>) -> Option<Vec<Quien>> {
        let mut v: Vec<Quien> = vec![];
        loop {
            if let Some(h) = how.as_deref_mut().filter(|_| !v.is_empty()) {
                if c.any(&["en modo mosaico", "en mosaico", "mosaico", "lado a lado"]) { h.tile = true; continue }
                if c.any(&["maximizado", "maximizada", "en grande"]) { h.max = true; continue }
                if c.any(&["con la plantilla", "en la plantilla", "con plantilla", "plantilla"]) { h.layout = Some(c.name(&self.layouts)?); continue }
                if let Some(p) = self.place(c) { h.at = Some(p); continue }
                // «en la otra pantalla a la derecha»
                if h.at.is_some() { if let Some(z) = [(&["a la izquierda", "en la izquierda", "en la mitad izquierda"][..], [0.0, 0.0, 0.5, 1.0]), (&["a la derecha", "en la derecha", "en la mitad derecha"][..], [0.5, 0.0, 0.5, 1.0]), (&["arriba"][..], [0.0, 0.0, 1.0, 0.5]), (&["abajo"][..], [0.0, 0.5, 1.0, 0.5])].into_iter().find(|z| c.any(z.0)) { h.zone = Some(z.1); continue } }
            }
            let back = c.0;
            while c.any(&["y", "el", "la", "tambien"]) {}
            match self.app(c) { Some(q) => if !v.contains(&q) { v.push(q) }, None => { c.0 = back; break } }
        }
        (!v.is_empty()).then_some(v)
    }
    /// «en la pantalla 2», «en la otra pantalla», «en todas las pantallas». Si no dice ninguna que exista, no se mueve.
    fn place(&self, c: &mut Cur) -> Option<Donde> {
        let back = c.0;
        c.any(&["en", "a", "para"]);
        if c.any(&["todas las pantallas", "las 2 pantallas", "ambas pantallas", "cada pantalla", "todas"]) { return Some(Donde::Todas) }
        c.any(&["la", "el"]);
        let last = self.screens.len().checked_sub(1);
        let main = self.screens.iter().position(|s| s.1);
        let k = if c.any(&["otra pantalla", "otro monitor", "otra"]) { (0..self.screens.len()).find(|k| *k != self.here) }
            else if c.any(&["esta pantalla", "este monitor"]) { Some(self.here) }
            else if c.any(&["principal"]) { main }
            else if c.any(&["pantalla", "monitor"]) {
                c.any(&["de la", "de"]);
                if c.any(&["principal"]) { main } else if c.any(&["izquierda"]) { last.map(|_| 0) } else if c.any(&["derecha"]) { last } else if c.any(&["secundaria"]) { (0..self.screens.len()).find(|k| Some(*k) != main) }
                else { let n = c.0.first().copied().unwrap_or(""); let k = self.screens.iter().position(|s| s.0 == n); if k.is_some() { c.0 = &c.0[1..] } k }
            } else { None };
        match k.filter(|k| *k < self.screens.len()) { Some(k) => Some(Donde::Una(k)), None => { c.0 = back; None } }
    }

    /// La gramática para el reconocedor, en SRGS.
    pub fn grammar(&self) -> String {
        let mut x = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<grammar version=\"1.0\" xml:lang=\"es-ES\" root=\"todo\" mode=\"voice\" xmlns=\"http://www.w3.org/2001/06/grammar\">\n");
        for (n, g) in self.rules() { x += &format!("<rule id=\"{n}\"{}>", if n == "todo" { " scope=\"public\"" } else { "" }); g.xml(&mut x); x += "</rule>\n" }
        x + "</grammar>"
    }
    fn rules(&self) -> Vec<(&'static str, G)> {
        let alt = |v: Vec<String>| G::Alt(v.into_iter().map(G::Word).collect());
        let flat = |v: &[Vec<String>]| v.iter().flatten().cloned().collect::<Vec<_>>();
        let nums: Vec<String> = ["uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve"].iter().take(9).map(|s| s.to_string()).collect();
        let mut scr: Vec<String> = self.screens.iter().filter_map(|s| s.0.parse::<usize>().ok()).filter_map(|n| nums.get(n.wrapping_sub(1)).cloned()).collect();
        scr.extend(["principal", "izquierda", "derecha", "de la izquierda", "de la derecha"].map(String::from));
        if self.screens.len() > 1 { scr.push("secundaria".into()) }
        let mut all: Vec<&str> = vec!["en todas las pantallas", "en las dos pantallas", "en esta pantalla", "en la pantalla <num_pantalla>"];
        if self.screens.len() > 1 { all.push("en la otra pantalla") }
        let mut one: Vec<&str> = vec![
            "(silénciame|silencia el micro|mutea el micro|apaga el micro|activa el micro|enciende el micro|quítame el silencio)", "(ensordéceme|silencia discord|silencia la llamada|activa la llamada|activa discord)", "(cuelga|cuelga la llamada|sal de la llamada)",
            "(pausa|pausa la música|para la música|sigue|reanuda|pon música|pon la música|siguiente|siguiente canción|pasa la canción|canción anterior)", "(minimiza todo|enséñame el escritorio|deshaz|déjalo como estaba)",
            "(ordena las ventanas|todo en mosaico|ponlo todo en mosaico|pon mosaico <donde>)", "(quita el modo|sal del modo|modo ahorro|modo equilibrado|modo rendimiento|bloquea el pc)",
            "(sube|baja) (el volumen|<app>) [un poco|mucho|al <cifra>]", "volumen al <cifra>", "[pon] [un] temporizador de <num> (minutos|segundos)", "avísame en <num> minutos", "(apaga|reinicia) el pc en <num> minutos", "cancela",
            "(abre|ábreme|lanza|pon) <apps>", "cierra [el|la] <app> [y [el|la] <app>]", "silencia <app>", "(abre|enséñame|pon) (el|la|las|los) <panel>", "<pon> fondo <fondo>", "<pon> fondo de windows"];
        one.retain(|s| !s.contains("enséñame|pon) (el"));
        one.push("(abre|ábreme) [el|la|las|los] <panel>");
        if !self.modos.is_empty() { one.push("[<pon>] modo <modo>") }
        if !self.layouts.is_empty() { one.push("[<pon>] plantilla <plantilla> [<donde>]") }
        let mut n: Vec<String> = (1..=30).filter_map(spell).collect();
        n.extend([35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100].into_iter().filter_map(spell));
        let mut v = vec![
            ("todo", G::read("<una> [y [luego|después] <una>] [y [luego|después] <una>]")),
            ("una", G::Alt(one.iter().map(|s| G::read(s)).collect())),
            ("pon", G::read("(pon|ponme|ponnos|activa|cambia|quiero|usa) [el|la|en|al]")),
            ("donde", G::Alt(all.iter().map(|s| G::read(s)).collect())), ("num_pantalla", alt(scr)), ("cifra", alt(n[1..].to_vec())), ("num", alt(n)),
            ("apps", G::read(if self.layouts.is_empty() { "[el|la] <app> [[y] [el|la] <app>] [[y] <app>] [[y] <app>] [en mosaico|en modo mosaico] [<donde>]" } else { "[el|la] <app> [[y] [el|la] <app>] [[y] <app>] [[y] <app>] [en mosaico|en modo mosaico|con la plantilla <plantilla>] [<donde>]" })),
            ("app", alt(if self.apps.is_empty() { vec!["discord".into()] } else { self.apps.iter().flat_map(|a| a.0.clone()).collect() })),
            ("panel", alt(PANELS.iter().map(|p| p.0.to_string()).collect())), ("fondo", alt(flat(&self.walls)))];
        if !self.modos.is_empty() { v.push(("modo", alt(flat(&self.modos)))) }
        if !self.layouts.is_empty() { v.push(("plantilla", alt(flat(&self.layouts)))) }
        v
    }
}
fn spell(n: i64) -> Option<String> {
    if n == 100 { return Some("cien".into()) }
    if n == 1 { return Some("un".into()) }
    if n <= 29 { return crate::frases::NUMS.get(n as usize).map(|s| s.to_string()) }
    let t = ["treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"].get((n / 10 - 3) as usize)?;
    Some(if n % 10 == 0 { t.to_string() } else { format!("{t} y {}", crate::frases::NUMS[(n % 10) as usize]) })
}

/// Lo que queda por leer de una frase.
struct Cur<'a>(&'a [&'a str]);
impl Cur<'_> {
    fn end(&self) -> bool { self.0.is_empty() }
    fn starts(&self, w: &[String]) -> usize { if !w.is_empty() && self.0.len() >= w.len() && w.iter().zip(self.0).all(|(a, b)| a == b) { w.len() } else { 0 } }
    /// Se salta la primera de estas que venga ahora.
    fn any(&mut self, v: &[&str]) -> bool {
        for s in v { let n = s.split(' ').count(); if self.0.len() >= n && s.split(' ').zip(self.0).all(|(a, b)| a == *b) { self.0 = &self.0[n..]; return true } }
        false
    }
    fn name(&mut self, v: &[Vec<String>]) -> Option<usize> {
        let (n, k) = v.iter().enumerate().flat_map(|(k, v)| v.iter().map(move |s| (s, k))).map(|(s, k)| (self.starts(&words(s)), k)).filter(|x| x.0 > 0).max_by_key(|x| (x.0, std::cmp::Reverse(x.1)))?;
        self.0 = &self.0[n..];
        Some(k)
    }
}

/// Un trozo de gramática: «(a|b)» uno de ellos, «[a]» puede faltar, «<regla>» otra regla.
#[derive(Debug)]
enum G { Word(String), Seq(Vec<G>), Alt(Vec<G>), Opt(Box<G>), Rule(String) }
impl G {
    fn read(s: &str) -> G { let c: Vec<char> = s.chars().collect(); let mut k = 0; G::alt(&c, &mut k) }
    fn alt(c: &[char], k: &mut usize) -> G {
        let (mut v, mut seq, mut w) = (vec![], vec![], String::new());
        let flush = |w: &mut String, seq: &mut Vec<G>| { let t = w.trim(); if !t.is_empty() { seq.push(G::Word(t.into())) } w.clear() };
        while *k < c.len() {
            let x = c[*k]; *k += 1;
            match x {
                '(' => { flush(&mut w, &mut seq); seq.push(G::alt(c, k)) }
                '[' => { flush(&mut w, &mut seq); seq.push(G::Opt(Box::new(G::alt(c, k)))) }
                ')' | ']' => break,
                '<' => { flush(&mut w, &mut seq); let n: String = c[*k..].iter().take_while(|x| **x != '>').collect(); *k += n.chars().count() + 1; seq.push(G::Rule(n)) }
                '|' => { flush(&mut w, &mut seq); v.push(G::Seq(std::mem::take(&mut seq))) }
                x => w.push(x),
            }
        }
        flush(&mut w, &mut seq);
        v.push(G::Seq(seq));
        if v.len() == 1 { v.pop().unwrap() } else { G::Alt(v) }
    }
    fn xml(&self, o: &mut String) {
        match self {
            G::Word(w) => { *o += w; *o += " " }
            G::Seq(v) => for g in v { g.xml(o) },
            G::Alt(v) => { *o += "<one-of>"; for g in v { *o += "<item>"; g.xml(o); *o += "</item>" } *o += "</one-of>" }
            G::Opt(g) => { *o += "<item repeat=\"0-1\">"; g.xml(o); *o += "</item>" }
            G::Rule(n) => *o += &format!("<ruleref uri=\"#{n}\"/>"),
        }
    }
    /// Una frase cualquiera de las que admite.
    #[cfg(test)]
    fn sample(&self, rules: &[(&'static str, G)], rnd: &mut dyn FnMut(usize) -> usize, o: &mut Vec<String>) {
        match self {
            G::Word(w) => o.push(w.clone()),
            G::Seq(v) => for g in v { g.sample(rules, rnd, o) },
            G::Alt(v) => v[rnd(v.len())].sample(rules, rnd, o),
            G::Opt(g) => if rnd(2) == 0 { g.sample(rules, rnd, o) },
            G::Rule(n) => rules.iter().find(|r| r.0 == n).unwrap_or_else(|| panic!("falta la regla {n}")).1.sample(rules, rnd, o),
        }
    }
}

/// Para probar sin la barra: el mismo vocabulario con cosas inventadas.
#[cfg(any(test, debug_assertions))]
pub fn sample() -> Voc { Voc::new(&inventado(), 1) }
#[cfg(any(test, debug_assertions))]
pub fn inventado() -> State {
    let mut st = State::new(Cfg::default());
    let list = std::env::var("RUSTY_LISTA").ok().and_then(|f| std::fs::read_to_string(f).ok());
    let app = |n: &str| Entry { name: n.into(), kind: "App", icon: String::new(), launch: format!("app:{n}") };
    st.all_apps = ["Discord", "Spotify", "Steam", "Navegador Opera", "Google Chrome", "Visual Studio Code", "OBS Studio", "Obsidian", "Claude", "ChatGPT", "Bloc de notas", "Explorador de archivos", "Calculadora", "Blitz", "Unity", "Unity Hub", "League of Legends", "Uninstall Recuva"].map(app).to_vec();
    if let Some(l) = &list { st.all_apps = l.lines().filter(|l| !l.trim().is_empty()).map(|l| app(l.trim().trim_start_matches('\u{feff}'))).collect() }
    st.screens = [("2", false), ("1", true)].map(|(n, main)| Screen { n: n.into(), main, ..Default::default() }).to_vec();
    st.cfg.modos[3].name = "AI Working".into();
    st
}

#[cfg(test)]
mod tests {
    use super::*;
    use Orden::*;
    fn p(s: &str) -> Option<Vec<Orden>> { sample().parse(s) }
    fn names(o: &Orden) -> (Vec<String>, Como) { match o { Abrir(v, c) => (v.iter().map(|q| q.name.clone()).collect(), *c), o => panic!("{o:?}") } }
    #[test] fn frases_sueltas() {
        for (s, o) in [("pon el modo jugar", Modo(0)), ("Ponme en modo directo.", Modo(1)), ("modo ei ai guorkin", Modo(3)), ("modo ahorro", Energia(0)), ("quita el modo", SinModo),
            ("pon la plantilla mitades en la pantalla dos", Plantilla(0, Some(Donde::Una(0)))), ("plantilla tres columnas", Plantilla(2, None)), ("plantilla dos tercios en la principal", Plantilla(5, Some(Donde::Una(1)))), ("pon la plantilla principal y dos en todas las pantallas", Plantilla(1, Some(Donde::Todas))),
            ("pon mosaico en la otra pantalla", Mosaico(Some(Donde::Una(0)))), ("sube el volumen", Sube(10)), ("baja el volumen un poco", Sube(-5)), ("volumen al treinta y cinco", Volumen(35)), ("sube el volumen al ochenta", Volumen(80)),
            ("pon un temporizador de diez minutos", Tempo(600)), ("avísame en veinte minutos", Tempo(1200)), ("apaga el pc en cuarenta y cinco minutos", Apagar(2700)), ("silénciame", Micro(true)), ("activa el micro", Micro(false)), ("cuelga", Cuelga),
            ("siguiente canción", Suena(2)), ("pon fondo aurora", Fondo(4)), ("abre el calendario", Panel(P::Calendar)), ("minimiza todo", Escritorio)] {
            assert_eq!(p(s), Some(vec![o]), "{s}");
        }
        for s in ["", "hola", "me voy a comer un bocadillo", "abre", "abre patata", "pon la plantilla rara", "cierra", "sube", "plantilla mitades en la pantalla 7"] { assert_eq!(p(s), None, "{s}") }
    }
    #[test] fn abrir_apps() {
        let v = p("abre discord y spotify en mosaico").unwrap();
        assert_eq!(names(&v[0]), (vec!["Discord".into(), "Spotify".into()], Como { tile: true, ..Default::default() }));
        let v = p("Abre Opera, Steam y Visual Studio Code en modo mosaico en la pantalla 1").unwrap();
        assert_eq!(names(&v[0]), (vec!["Navegador Opera".into(), "Steam".into(), "Visual Studio Code".into()], Como { tile: true, at: Some(Donde::Una(1)), ..Default::default() }));
        assert_eq!(names(&p("abre estim y discor").unwrap()[0]).0, ["Steam", "Discord"]);
        assert_eq!(names(&p("abre unity hub").unwrap()[0]).0, ["Unity Hub"]);
        assert_eq!(names(&p("abre chat ge pe te con la plantilla mitades en la pantalla izquierda").unwrap()[0]).1, Como { layout: Some(0), at: Some(Donde::Una(0)), ..Default::default() });
        assert_eq!(p("abre recuva"), None);
    }
    /// Lo mismo, escrito en el buscador.
    #[test] fn escribirlo() {
        let mut st = State::new(Cfg::default());
        st.all_apps = ["Discord", "Spotify"].map(|n| Entry { name: n.into(), kind: "App", icon: String::new(), launch: n.into() }).to_vec();
        st.screens = vec![Screen { n: "1".into(), main: true, ..Default::default() }];
        st.search.set("abre discord y spotify en mosaico y modo jugar"); st.find(true);
        assert!(st.results[0].kind == "Orden" && matches!(&st.orders[0], Varias(v) if v.len() == 2), "{:?}", st.orders);
        st.search.set("pon"); st.find(true);
        assert!(!st.orders.iter().any(|o| matches!(o, Abrir(..))));
        let t = std::time::Instant::now(); let v = Voc::new(&st, 0); v.parse("pon la plantilla mitades"); assert!(t.elapsed().as_millis() < 40);
    }
    #[test] fn varias_a_la_vez() {
        let v = p("ponme el modo directo y baja discord un poco y avísame en veinte minutos").unwrap();
        assert!(matches!(&v[..], [Modo(1), VolApp(q, Some(-5), _), Tempo(1200)] if q.name == "Discord"), "{v:?}");
        let v = p("abre discord y spotify en mosaico en la pantalla dos y luego pon la plantilla mitades en la pantalla uno").unwrap();
        assert!(matches!(&v[..], [Abrir(a, _), Plantilla(0, Some(Donde::Una(1)))] if a.len() == 2), "{v:?}");
        // Una mitad que no se entiende no deja la otra a medias
        assert_eq!(p("pon el modo jugar y haz una tortilla"), None);
    }
    #[test] fn cifra_y_un() {
        assert!(matches!(&p("volumen al sesenta y un temporizador de ocho segundos").unwrap()[..], [Volumen(60), Tempo(8)]));
        assert!(matches!(&p("avísame en treinta y un minutos").unwrap()[..], [Tempo(1860)]));
    }
    /// Todo lo que el reconocedor puede oír, el intérprete lo sabe hacer.
    #[test] fn la_gramatica_se_entiende() {
        let v = sample();
        let rules = v.rules();
        let mut s = 7u64;
        let mut rnd = |n: usize| { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((s >> 33) as usize) % n };
        for name in ["una", "todo"] { for _ in 0..6000 {
            let mut o = vec![];
            rules.iter().find(|r| r.0 == name).unwrap().1.sample(&rules, &mut rnd, &mut o);
            let t = o.join(" ");
            assert!(v.parse(&t).is_some(), "no entiende «{t}»");
        } }
        let g = v.grammar();
        assert!(!g.contains("uninstall") && !g.contains('&'));
    }
}
