//! Datos de la barra y lógica pura: fechas, calculadora, frases y guardado en disco.
use crate::zones::{Layout, Zone};
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Instant;

// ───────────── Fechas ─────────────
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub struct Date { pub y: i32, pub m: u8, pub d: u8 }

pub const DIAS: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
pub const DIAS_L: [&str; 7] = ["Lunes", "Martes", "Miércoles", "Jueves", "Viernes", "Sábado", "Domingo"];
pub const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];

impl Date {
    pub fn new(y: i32, m: u8, d: u8) -> Self { Date { y, m, d } }
    /// Días desde 1970-01-01.
    pub fn num(self) -> i64 {
        let y = if self.m <= 2 { self.y - 1 } else { self.y } as i64;
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = (self.m as i64 + 9) % 12;
        let doy = (153 * mp + 2) / 5 + self.d as i64 - 1;
        era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
    }
    pub fn from_num(z: i64) -> Self {
        let z = z + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
        Date { y: (yoe + era * 400 + (m <= 2) as i64) as i32, m, d }
    }
    /// 0 = lunes.
    pub fn wd(self) -> usize { (self.num() + 3).rem_euclid(7) as usize }
    pub fn add(self, n: i64) -> Self { Self::from_num(self.num() + n) }
    pub fn month_add(self, n: i32) -> Self {
        let t = self.y * 12 + self.m as i32 - 1 + n;
        Date { y: t.div_euclid(12), m: (t.rem_euclid(12) + 1) as u8, d: 1 }
    }
    pub fn valid(self) -> bool { (1..=12).contains(&self.m) && self.d >= 1 && Self::from_num(self.num()) == self }
    pub fn largo(self) -> String { format!("{}, {} de {}", DIAS_L[self.wd()], self.d, MESES[self.m as usize - 1]) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now { pub date: Date, pub h: u8, pub min: u8, pub s: u8 }
impl Now { pub fn mins(self) -> u16 { self.h as u16 * 60 + self.min as u16 } }
pub fn hhmm(m: u16) -> String { format!("{}:{:02}", m / 60, m % 60) }

pub use crate::frases::{parse_event, plain, Rep};

// ───────────── Calculadora ─────────────
/// Evalúa una expresión. Entiende `15% de 249`, `200 + 10%`, comas decimales, × ÷ ^ y paréntesis.
pub fn calc(src: &str) -> Option<f64> {
    let s = src.to_lowercase().replace(" of ", " × ").replace(" de ", " × ").replace(',', ".");
    let c: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    if c.is_empty() { return None }
    struct P { c: Vec<char>, i: usize }
    impl P {
        fn pk(&self) -> char { *self.c.get(self.i).unwrap_or(&'\0') }
        fn eat(&mut self, o: &[char]) -> Option<char> { let k = self.pk(); if o.contains(&k) { self.i += 1; Some(k) } else { None } }
        fn sum(&mut self, depth: u32) -> Option<f64> {
            let mut a = self.mul(depth)?.0;
            while let Some(o) = self.eat(&['+', '-', '−', '–']) {
                let (b, pct) = self.mul(depth)?;
                let b = if pct { a * b } else { b };
                if o == '+' { a += b } else { a -= b }
            }
            Some(a)
        }
        fn mul(&mut self, d: u32) -> Option<(f64, bool)> {
            let (mut a, mut pct) = self.pow(d)?;
            while let Some(o) = self.eat(&['*', '/', '×', '÷', 'x']) {
                let b = self.pow(d)?.0;
                a = if matches!(o, '*' | '×' | 'x') { a * b } else { a / b };
                pct = false;
            }
            Some((a, pct))
        }
        fn pow(&mut self, d: u32) -> Option<(f64, bool)> {
            let (a, p) = self.atom(d)?;
            if self.eat(&['^']).is_some() { return Some((a.powf(self.pow(d)?.0), false)) }
            Some((a, p))
        }
        fn atom(&mut self, d: u32) -> Option<(f64, bool)> {
            if d > 40 { return None }
            if self.eat(&['-', '−', '–']).is_some() { let (v, p) = self.pow(d + 1)?; return Some((-v, p)) }
            let mut v = if self.eat(&['(']).is_some() {
                let v = self.sum(d + 1)?;
                if self.pk() == '\0' { v } else { self.eat(&[')'])?; v }
            } else {
                let st = self.i;
                while self.pk().is_ascii_digit() || self.pk() == '.' { self.i += 1 }
                self.c[st..self.i].iter().collect::<String>().parse().ok()?
            };
            let mut p = false;
            while self.eat(&['%']).is_some() { v /= 100.0; p = true }
            Some((v, p))
        }
    }
    let mut p = P { c, i: 0 };
    let v = p.sum(0)?;
    (p.i == p.c.len() && v.is_finite()).then_some(v)
}

pub fn fmt_num(v: f64) -> String {
    if v != 0.0 && (v.abs() >= 1e15 || v.abs() < 1e-9) { return format!("{v:e}").replace('.', ",") }
    let digits = (12 - v.abs().max(1.0).log10() as i32).clamp(0, 10) as usize;
    let s = format!("{v:.digits$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" { "0".into() } else { s.replace('.', ",") }
}

/// Busca un código de verificación (4 a 8 cifras) en un aviso.
pub fn find_code(text: &str) -> Option<String> {
    let l = plain(text);
    if !["codigo", "code", "verifica", "otp", "clave", "pin", "acceso", "inicio de sesion", "login"].iter().any(|k| l.contains(k)) { return None }
    let ch: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < ch.len() {
        if ch[i].is_ascii_digit() {
            let st = i;
            let mut d = String::new();
            while i < ch.len() && (ch[i].is_ascii_digit() || (matches!(ch[i], ' ' | '-') && d.len() == 3 && i + 1 < ch.len() && ch[i + 1].is_ascii_digit())) {
                if ch[i].is_ascii_digit() { d.push(ch[i]) }
                i += 1;
            }
            let before = st.checked_sub(1).map(|k| ch[k]);
            let glued = |c: Option<char>| c.is_some_and(|c| c.is_alphabetic() || matches!(c, '/' | ':' | '.' | ',' | '€' | '$' | '+' | '-'));
            let after = ch.get(i).copied();
            let bad_after = after.is_some_and(|c| c.is_alphabetic() || matches!(c, '/' | ':' | '€' | '$' | '%')) || (matches!(after, Some('.' | ',')) && ch.get(i + 1).is_some_and(|c| c.is_ascii_digit()));
            let currency = after == Some(' ') && matches!(ch.get(i + 1), Some('€' | '$' | '%'));
            if (4..=8).contains(&d.len()) && !(glued(before) && before != Some(':') && before != Some('-')) && !bad_after && !currency { return Some(d) }
        } else { i += 1 }
    }
    None
}

// ───────────── Guardado ─────────────
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Todo { pub text: String, pub done: bool }
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Event { pub id: u64, pub title: String, pub date: Date, pub time: Option<u16>, #[serde(default)] pub done: bool, #[serde(default)] pub rang: bool,
    /// Hora de fin y repetición. De lo que se repite se apunta qué días se ha hecho y cuál sonó por última vez.
    #[serde(default)] pub end: Option<u16>, #[serde(default)] pub rep: Rep, #[serde(default)] pub ticks: Vec<Date>, #[serde(default)] pub seen: Option<Date> }
impl Event {
    pub fn on(&self, d: Date) -> bool { self.rep.on(self.date, d) }
    pub fn done_on(&self, d: Date) -> bool { if self.rep == Rep::No { self.done } else { self.ticks.contains(&d) } }
    pub fn tick(&mut self, d: Date) { if self.rep == Rep::No { self.done ^= true } else if let Some(k) = self.ticks.iter().position(|t| *t == d) { self.ticks.remove(k); } else { self.ticks.push(d) } }
    pub fn rang_on(&self, d: Date) -> bool { if self.rep == Rep::No { self.rang } else { self.seen == Some(d) } }
    pub fn ring(&mut self, d: Date) { if self.rep == Rep::No { self.rang = true } else { self.seen = Some(d) } }
    pub fn hours(&self) -> String { match (self.time, self.end) { (Some(a), Some(b)) => format!("{} – {}", hhmm(a), hhmm(b)), (Some(a), None) => hhmm(a), _ => "Todo el día".into() } }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Pin { pub name: String, pub launch: String, pub exe: String, pub aumid: String }
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Placed { pub name: String, pub launch: String, pub exe: String, pub aumid: String, pub rect: [i32; 4], pub max: bool,
    /// Solo en las ventanas de navegador de un modo: las páginas que abre, y lo que se veía en ella al guardarla.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub pages: Vec<String>, #[serde(default, skip_serializing_if = "String::is_empty")] pub title: String }
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Space { pub name: String, pub apps: Vec<Placed> }

fn no_call<S: serde::Serializer>(v: &[Isl], s: S) -> Result<S::Ok, S::Error> { s.collect_seq(v.iter().filter(|i| !matches!(i, Isl::Call | Isl::Enc))) }
#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Debug, Hash)]
pub enum Isl { Apps, Hub, Timer, Status, Clock, #[serde(skip)] Call, /** Encargos en segundo plano. */ #[serde(skip)] Enc }

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Cfg {
    pub accent: u8, pub opacity: f32, pub anim: u8, pub top: bool, pub design: u8, /** Diseño de cada panel que no sea el Centro de control, por su nombre. */ pub looks: HashMap<String, u8>, /** Alt + Tab: carrusel, cinta, lista o el de Windows. */ pub alt: u8, #[serde(serialize_with = "no_call")] pub order: Vec<Isl>,
    pub all_monitors: bool, pub popups: bool, pub win_key: bool, /** Esquina de la burbuja de avisos con un juego delante. */ pub bub: u8,
    /// Win + N, A, S… abren los paneles de Rustydows en vez de los de Windows.
    pub win_panels: bool, pub timer_min: u32,
    /// Hablarle a la barra con Win + J.
    pub voice: bool,
    /// Lo que la barra no entiende se le pasa a Claude Code, y con qué modelo.
    pub ia: bool, pub ia_modelo: String,
    /// Modo libre: Claude puede ver y manejar las demás ventanas.
    pub ia_libre: bool,
    /// Modo turbo: Claude solo pregunta antes de lo que no tiene arreglo.
    pub ia_turbo: bool,
    /// Modo YOLO: no pregunta nada. Incluye el turbo.
    pub ia_yolo: bool,
    /// En directo: actuar mientras aún se habla. 0 no, 1 con el modelo más rápido, 2 con el elegido.
    pub ia_vivo: u8,
    /// Que varios Claude rápidos se adelanten mientras se habla.
    pub ia_ayuda: bool,
    /// Que Laya decida en la gráfica lo más sencillo. Solo cuenta si está en este PC.
    pub ia_laya: bool,
    /// Recordar a qué app se refiere cuando corrige, y lo aprendido hasta ahora.
    pub ia_aprende: bool,
    pub apodos: Vec<crate::apodos::Apodo>,
    /// De quién son los modelos: 0 Claude, 1 Ollama, con cuál y si no deja apagar el pensar. La clave va aparte, cifrada.
    pub ia_fuente: u8, pub ia_ollama: String, pub ia_piensa: bool,
    /// Puesto de la isla de la llamada, que no va en `order`: una versión anterior no sabría leerla.
    pub call_pos: usize,
    pub layouts: Vec<Layout>, pub zone_of: HashMap<String, usize>, pub zone_gap: u8, pub zones_always: bool,
    /// Las plantillas se aplican en todas las pantallas a la vez.
    pub zone_all: bool,
    pub only_ours: bool,
    /// Color de la barra (el último es a medida, con `hue`), cristal, borde y efectos al abrir, minimizar, mover y cerrar.
    pub tone: u8, pub hue: f32, pub glass: bool, pub edge: u8, pub fx: [u8; 4],
    /// Transición al cambiar de aspecto.
    pub melt: u8,
    /// Color de los marcos de la barra y de los efectos de ventana; efecto de reposo y el suyo.
    pub frame: Ink, pub fxink: Ink, pub air: u8, pub air_amt: f32, pub airink: Ink,
    pub wall: Wall,
    pub pins: Option<Vec<Pin>>, pub todos: Vec<Todo>, pub events: Vec<Event>, pub spaces: Vec<Space>,
    /// Modos, el que está puesto, lo que puso y lo que había antes.
    pub modos: Vec<crate::modos::Modo>, pub modo: Option<usize>,
    /// El último que se puso: es el que ofrece el Panel del día cuando no hay ninguno.
    pub modo_last: usize,
    pub modo_put: crate::modos::Set, pub modo_before: crate::modos::Set,
    /// Guardar lo que se copia.
    pub clips: bool,
    /// Buscar versiones nuevas cada día, cuándo se miró (segundos desde 1970) y con qué versión se abrió por última vez.
    pub updates: bool, pub upd_at: u64, pub ver: String,
    /// Efecto con la música, su intensidad y si toma el color de la carátula.
    pub beat: u8, pub beat_amt: f32, pub beat_art: bool,
}
impl Cfg {
    /// Cuánto pregunta Claude: 0 lo delicado, 1 solo lo grave, 2 nada.
    pub fn pide(&self) -> u8 { if self.ia_yolo { 2 } else { self.ia_turbo as u8 } }
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg { accent: 0, opacity: 0.985, anim: 0, top: false, design: 0, looks: HashMap::new(), alt: 0, order: vec![Isl::Apps, Isl::Hub, Isl::Timer, Isl::Status, Isl::Clock], all_monitors: true, popups: true, bub: 0, win_key: true, win_panels: true, timer_min: 25, voice: true, ia: false, ia_libre: false, ia_turbo: false, ia_yolo: false, ia_vivo: 2, ia_ayuda: true, ia_laya: true, ia_aprende: true, apodos: vec![], ia_fuente: 0, ia_ollama: String::new(), ia_piensa: false, ia_modelo: crate::ia::MODEL.into(), call_pos: 2, layouts: crate::zones::defaults(), zone_of: HashMap::new(), zone_gap: 8, zones_always: false, zone_all: false, only_ours: true, tone: 0, hue: 0.62, glass: false, edge: 0, fx: [0; 4], melt: 1, frame: Ink::default(), fxink: Ink::default(), air: 0, air_amt: 0.5, airink: Ink::default(), wall: Wall::default(), pins: None, todos: vec![], events: vec![], spaces: vec![], modos: crate::modos::defaults(), modo: None, modo_last: 0, updates: true, upd_at: 0, ver: String::new(), modo_put: Default::default(), modo_before: Default::default(), clips: true, beat: 0, beat_amt: 0.5, beat_art: true }
    }
}

/// Un color a medida. Sin `own` se usa el de acento. Grosor y velocidad: 0,5 es lo normal.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(default)]
pub struct Ink { pub own: bool, pub h: f32, pub s: f32, pub v: f32, pub a: f32, pub w: f32, pub sp: f32 }
impl Default for Ink { fn default() -> Self { Ink { own: false, h: 0.56, s: 0.70, v: 1.0, a: 1.0, w: 0.5, sp: 0.5 } } }
impl Ink {
    /// Color con su opacidad en el canal alfa.
    pub fn col(&self, acc: crate::gfx::Col) -> crate::gfx::Col { if self.own { crate::ui::hue(self.h, self.s, self.v) } else { acc }.a(self.a) }
    pub fn wide(&self) -> f32 { 0.4 + 1.2 * self.w }
    pub fn rate(&self) -> f32 { 4.0 * self.sp * self.sp }
}
/// Fondo animado: 0 es el de Windows. Cada escena recuerda sus colores.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Wall { pub on: u8, pub scenes: HashMap<u8, Scene>, pub fps: u8, pub fine: bool }
impl Default for Wall { fn default() -> Self { Wall { on: 0, scenes: HashMap::new(), fps: 30, fine: true } } }
impl Wall { pub fn scene(&self, k: u8) -> Scene { self.scenes.get(&k).cloned().unwrap_or_else(|| crate::walls::first(k)) } }
/// Colores (tono, saturación, brillo) y controles de una escena, de 0 a 1.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Scene { pub cols: [[f32; 3]; 5], pub speed: f32, pub amount: f32, pub light: f32 }

/// Lo que la transición de aspecto funde entre lo de antes y lo de ahora.
#[derive(Clone, Copy, PartialEq)]
pub struct Look { pub accent: u8, pub tone: u8, pub hue: f32, pub opacity: f32, pub glass: bool, pub edge: u8 }
impl Cfg {
    pub fn look(&self) -> Look { Look { accent: self.accent, tone: self.tone, hue: self.hue, opacity: self.opacity, glass: self.glass, edge: self.edge } }
    pub fn wear(&mut self, l: Look) { (self.accent, self.tone, self.hue, self.opacity, self.glass, self.edge) = (l.accent, l.tone, l.hue, l.opacity, l.glass, l.edge) }
}

pub fn dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Rustydows");
    let _ = std::fs::create_dir_all(d.join("notas"));
    d
}
pub fn load<T: for<'a> Deserialize<'a>>(name: &str) -> Option<T> {
    let p = dir().join(name);
    let t = std::fs::read_to_string(&p).ok()?;
    match serde_json::from_str(&t) {
        Ok(v) => Some(v),
        // Un fichero dañado se aparta; nunca se pisa.
        Err(_) => { let _ = std::fs::rename(&p, p.with_extension("json.roto")); None }
    }
}
pub fn save<T: Serialize>(name: &str, v: &T) {
    let p = dir().join(name);
    let tmp = p.with_extension("tmp");
    if let Ok(t) = serde_json::to_string_pretty(v) { if std::fs::write(&tmp, t).is_ok() { let _ = std::fs::rename(&tmp, &p); } }
}

#[derive(Clone, Default)]
pub struct Note { pub path: PathBuf, pub text: String }
impl Note { pub fn title(&self) -> &str { self.text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Nota nueva") } }
pub fn load_notes() -> Vec<Note> {
    let mut v: Vec<(std::time::SystemTime, Note)> = std::fs::read_dir(dir().join("notas")).into_iter().flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "txt"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, Note { path: e.path(), text: std::fs::read_to_string(e.path()).ok()?.replace("\r\n", "\n") }))).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|x| x.1).collect()
}

// ───────────── Estado vivo ─────────────
#[derive(Clone, Default, Debug)]
pub struct AppItem { pub key: String, pub name: String, pub icon: String, pub launch: String, pub exe: String, pub aumid: String, pub pinned: bool, pub wins: Vec<(isize, String)> }
#[derive(Clone, Default, Debug)]
pub struct Media { pub title: String, pub artist: String, pub app: String, pub playing: bool, pub pos: f64, pub dur: f64, pub at: Option<Instant>, pub shuffle: bool, pub repeat: bool, pub can_seek: bool }
impl Media { pub fn now_pos(&self) -> f64 { let e = if self.playing { self.at.map_or(0.0, |t| t.elapsed().as_secs_f64()) } else { 0.0 }; (self.pos + e).min(self.dur.max(0.0)) } }
/// Letra, GB libres y parte ocupada.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Disk { pub c: char, pub free: f32, pub used: f32 }
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Sys { pub mem: f32, pub mem_gb: f32, pub cpu: f32, /** Discos internos. */ pub disks: Vec<Disk>, pub bat: Option<(u8, bool)>, pub net: String, pub wifi: bool, pub online: bool, pub wifi_on: Option<bool>, pub bt_on: Option<bool>, pub bright: Option<f32> }
#[derive(Clone, Default, Debug)]
pub struct Notif { pub id: u32, pub app: String, pub aumid: String, pub title: String, pub body: String, pub time: String }
#[derive(Clone, Default, Debug)]
pub struct Entry { pub name: String, pub kind: &'static str, pub icon: String, pub launch: String }
#[derive(Clone, Copy, PartialEq, Debug, Hash, Eq)]
pub enum ToastKind { Info, Code, Resume, Notif, Update }
#[derive(Clone, Debug)]
pub struct Toast { pub kind: ToastKind, pub icon: String, pub app: String, pub title: String, pub body: String, /** Lo que crece para que quepa entero. */ pub more: f32, pub copied: bool, pub until: Instant }
#[derive(Clone, Default)]
pub struct Timer { pub total: u32, pub left: f64, pub end: Option<Instant> }
impl Timer {
    pub fn remaining(&self) -> f64 { self.end.map_or(self.left, |e| e.saturating_duration_since(Instant::now()).as_secs_f64()) }
    pub fn text(&self) -> String { let s = self.remaining().ceil() as u32; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
    pub fn active(&self) -> bool { self.end.is_some() || self.left + 0.5 < self.total as f64 }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Field { Search, Todo, Cal, Note, Zone, Modo, Web, Cid, Sec, /** Mensaje para el chat de la llamada. */ Dm, /** Ollama: modelo y clave. */ OlMod, OlKey }

/// Campo de texto editable. `caret` y `anchor` son índices de byte.
#[derive(Clone, Default, Debug)]
pub struct Edit { pub text: String, pub caret: usize, pub anchor: usize, /** Deshacer y rehacer: texto y cursor. */ past: Vec<(String, usize)>, next: Vec<(String, usize)>, run: Run, /** Columna que se intenta mantener al subir y bajar. */ pub goal: Option<f32> }
/// Lo que se estaba haciendo: una palabra seguida o un borrado seguido se deshacen de una vez.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
enum Run { #[default] None, Type, Cut }
impl Edit {
    pub fn set(&mut self, s: &str) { self.text = s.into(); self.caret = s.len(); self.anchor = s.len(); self.past.clear(); self.next.clear(); self.run = Run::None; self.goal = None }
    pub fn plain(text: String, caret: usize, anchor: usize) -> Edit { Edit { text, caret, anchor, ..Default::default() } }
    pub fn sel(&self) -> std::ops::Range<usize> { self.caret.min(self.anchor)..self.caret.max(self.anchor) }
    pub fn insert(&mut self, s: &str) { let r = self.sel(); if r.is_empty() && s.is_empty() { return } self.mark(s, r.len()); self.text.replace_range(r.clone(), s); self.caret = r.start + s.len(); self.anchor = self.caret }
    fn mark(&mut self, s: &str, cut: usize) {
        let one = s.chars().count() == 1 && cut == 0;
        let run = if one { Run::Type } else if s.is_empty() { Run::Cut } else { Run::None };
        // Cada palabra empieza un tramo nuevo
        let word = one && !s.starts_with(char::is_whitespace) && self.text[..self.caret].ends_with(char::is_whitespace);
        if run == Run::None || run != self.run || word { self.past.push((self.text.clone(), self.sel().end)); if self.past.len() > 200 { self.past.remove(0); } }
        self.run = run; self.next.clear(); self.goal = None;
    }
    /// Deshace, o rehace con `again`.
    pub fn undo(&mut self, again: bool) -> bool {
        let Some((t, c)) = (if again { self.next.pop() } else { self.past.pop() }) else { return false };
        let was = (std::mem::replace(&mut self.text, t), self.caret);
        if again { self.past.push(was) } else { self.next.push(was) }
        self.caret = c.min(self.text.len()); self.anchor = self.caret; self.run = Run::None; self.goal = None;
        true
    }
    /// Principio del párrafo (o del anterior si ya está ahí) y del siguiente.
    pub fn par_up(&mut self, shift: bool) { let s = self.line_start(); let t = if self.caret > s || s == 0 { s } else { self.text[..s - 1].rfind('\n').map_or(0, |k| k + 1) }; self.mv(t, shift) }
    pub fn par_down(&mut self, shift: bool) { let e = self.line_end(); let t = (e + 1).min(self.text.len()); self.mv(t, shift) }
    fn prev(&self, i: usize) -> usize { self.text[..i].char_indices().next_back().map_or(0, |c| c.0) }
    fn next(&self, i: usize) -> usize { self.text[i..].chars().next().map_or(i, |c| i + c.len_utf8()) }
    fn word_l(&self, i: usize) -> usize { let t = self.text[..i].trim_end(); t.rfind(char::is_whitespace).map_or(0, |k| k + t[k..].chars().next().unwrap().len_utf8()) }
    fn word_r(&self, i: usize) -> usize { let t = &self.text[i..]; let s = t.len() - t.trim_start().len(); t[s..].find(char::is_whitespace).map_or(self.text.len(), |k| i + s + k) }
    pub fn mv(&mut self, to: usize, shift: bool) { self.run = Run::None; self.goal = None; self.caret = to; if !shift { self.anchor = to } }
    pub fn left(&mut self, shift: bool, ctrl: bool) { let r = self.sel(); let t = if !shift && !r.is_empty() { r.start } else if ctrl { self.word_l(self.caret) } else { self.prev(self.caret) }; self.mv(t, shift) }
    pub fn right(&mut self, shift: bool, ctrl: bool) { let r = self.sel(); let t = if !shift && !r.is_empty() { r.end } else if ctrl { self.word_r(self.caret) } else { self.next(self.caret) }; self.mv(t, shift) }
    pub fn back(&mut self, ctrl: bool) { if self.sel().is_empty() { self.anchor = if ctrl { self.word_l(self.caret) } else { self.prev(self.caret) } } self.insert("") }
    pub fn del(&mut self, ctrl: bool) { if self.sel().is_empty() { self.anchor = if ctrl { self.word_r(self.caret) } else { self.next(self.caret) } } self.insert("") }
    pub fn line_start(&self) -> usize { self.text[..self.caret].rfind('\n').map_or(0, |k| k + 1) }
    pub fn line_end(&self) -> usize { self.text[self.caret..].find('\n').map_or(self.text.len(), |k| self.caret + k) }
}

/// Apagado o reinicio programado desde el buscador.
#[derive(Clone, Debug)]
pub struct Off { pub at: Instant, pub again: bool, pub clock: String, pub warned: bool }

#[derive(Clone, Default)]
pub struct Osd { pub icon: Option<String>, pub value: f32, pub muted: bool, pub bright: bool, pub until: Option<Instant> }

pub struct State {
    pub cfg: Cfg, pub now: Now, pub apps: Vec<AppItem>, pub active: isize, pub media: Option<Media>, pub art_col: [f32; 3], pub levels: [f32; 4],
    pub vol: f32, /** El de quien pone la música. */ pub mus_vol: Option<f32>, pub encargos: Vec<crate::encargos::Encargo>, /** Sus listas de Spotify, para elegirlas en un modo. */ pub listas: Vec<(String, String)>, pub mute: bool, pub out_name: String, pub sys: Sys, pub timer: Timer, pub notifs: Vec<Notif>, pub toast: Option<Toast>, pub osd: Osd,
    pub search: Edit, pub todo_ed: Edit, pub cal_ed: Edit, pub note_ed: Edit, pub focus: Option<Field>, pub results: Vec<Entry>, pub sel: usize, pub all_apps: Vec<Entry>, pub files: Vec<Entry>,
    pub calc: String, pub tape: Vec<(String, String)>, pub cal_day: Date, pub cal_month: Date, pub notes: Vec<Note>, pub note_i: usize, pub saved: bool,
    /// Menú del clic derecho en un buscador.
    pub ctx: Option<crate::menu::Ctx>,
    /// Lista de modos desplegada en el Panel del día.
    pub modo_open: bool,
    /// Versión nueva y por dónde va.
    pub upd: crate::actualiza::Upd,
    pub ask: Option<u8>, pub menu_app: String, pub tray: Vec<TrayIcon>, pub busy: Option<String>, pub autostart: bool,
    /// Pantallas, de izquierda a derecha, y en cuál se aplican las plantillas (ninguna: en todas). Proporción de esa pantalla; plantilla que se está editando.
    pub screens: Vec<Screen>, pub zone_to: Option<usize>, pub aspect: f32, pub zed: Option<(Option<usize>, Zone)>, pub zone_ed: Edit, pub can_undo: bool,
    /// Qué color se está editando: 0 marcos, 1 efectos de ventana, 2 efecto de reposo, 3 a 7 los del fondo.
    pub ink: u8,
    /// De qué panel se está eligiendo el diseño (su puesto en `panels::FAMS`).
    pub look: usize,
    /// Buscador del centro: sección elegida, archivos encontrados y a qué petición responden.
    pub mode: u8, pub found: Vec<Entry>, pub found_seq: u32,
    /// GoXLR: estado, última orden enviada, cambios sin guardar en su perfil y resultado de la última orden.
    pub gx: Option<crate::goxlr::Gx>, pub gx_seq: u32, pub gx_dirty: bool, pub gx_note: Option<bool>,
    /// Modo que se está editando y su nombre; perfil del GoXLR que se ha pedido.
    pub med: Option<usize>, pub modo_ed: Edit,
    /// Página que se está escribiendo: en qué ventana del modo y en qué puesto.
    pub web_at: Option<(usize, usize)>, pub web_ed: Edit,
    pub gx_want: Option<String>,
    /// Llamada en marcha, la conexión con Discord y sus datos mientras se escriben; lo que se le está diciendo a la barra.
    pub call: Option<crate::llamada::Call>, pub link: crate::discord::Link, pub cid_ed: Edit, pub sec_ed: Edit, pub dm_ed: Edit, pub ol_mod_ed: Edit, pub ol_key_ed: Edit, /** Hay clave de Ollama guardada, cómo ha ido la prueba y cuál es. */ pub ol_key: bool, pub ol_test: crate::ollama::Prueba, /** Lo que falta para poder usar la IA. */ pub prep: crate::prepara::Prep, pub ol_n: u32, /** Aspecto se ha abierto desde el panel que se estaba viendo. */ pub look_fam: bool, pub chat: crate::llamada::Escribe, pub here: usize, pub voz: Option<crate::voz::Voz>,
    /// Lo que está haciendo Claude.
    pub ia: Option<crate::ia::Charla>,
    /// Lo que más se abre; orden que espera confirmación; apagado programado.
    pub uso: crate::uso::Uso, pub sure: Option<crate::ordenes::Orden>, pub orders: Vec<crate::ordenes::Orden>, pub off: Option<Off>, pub clips: Vec<crate::porta::Clip>,
}
#[derive(Clone, Default, Debug)]
pub struct TrayIcon { pub hwnd: isize, pub uid: u32, pub guid: u128, pub cb: u32, pub ver: u32, pub tip: String, pub icon: String, pub hidden: bool }
impl TrayIcon {
    /// Los que se enseñan. El volumen, la red y la batería del Explorador llegan sin mensaje al que mandar los clics, y ya están en el centro de control.
    pub fn shown(&self) -> bool { !self.hidden && !self.icon.is_empty() && !(self.cb == 0 && (self.guid as u32) >> 8 == 0x7820AE) }
}

/// Una pantalla: su nombre para Windows, su número, si es la principal, su proporción y la plantilla que tiene.
#[derive(Clone, Default, Debug)]
pub struct Screen { pub h: isize, pub name: String, pub n: String, pub main: bool, pub aspect: f32, pub zone: usize }

impl State {
    /// ¿Tiene esa plantilla la pantalla elegida? Con todas, tienen que tenerla todas.
    pub fn zone_on(&self, k: usize) -> bool { match self.zone_to { Some(s) => self.screens.get(s).is_some_and(|s| s.zone == k), None => !self.screens.is_empty() && self.screens.iter().all(|s| s.zone == k) } }
    pub fn new(cfg: Cfg) -> Self {
        let t = cfg.timer_min.max(1) * 60;
        State { cfg, ink: 0, look: 0, mode: 0, found: vec![], found_seq: 0, gx: None, gx_seq: 0, gx_dirty: false, gx_note: None, med: None, modo_ed: Edit::default(), web_at: None, web_ed: Edit::default(), gx_want: None, uso: Default::default(), sure: None, orders: vec![], off: None, clips: vec![], now: Now::default(), apps: vec![], active: 0, media: None, art_col: [0.35, 0.22, 0.16], levels: [0.2; 4], vol: 0.0, mus_vol: None, encargos: vec![], listas: vec![], mute: false, out_name: String::new(), sys: Sys::default(),
            timer: Timer { total: t, left: t as f64, end: None }, notifs: vec![], toast: None, osd: Osd::default(), search: Edit::default(), todo_ed: Edit::default(), cal_ed: Edit::default(), note_ed: Edit::default(),
            focus: None, results: vec![], sel: 0, all_apps: vec![], files: vec![], calc: String::new(), tape: vec![], cal_day: Date::default(), cal_month: Date::default(), notes: vec![], note_i: 0, saved: true,
            ctx: None, call: None, link: Default::default(), cid_ed: Edit::default(), sec_ed: Edit::default(), dm_ed: Edit::default(), ol_mod_ed: Edit::default(), ol_key_ed: Edit::default(), ol_key: false, ol_test: Default::default(), prep: Default::default(), ol_n: 0, look_fam: false, chat: Default::default(), here: 0, voz: None, ia: None, modo_open: false, upd: Default::default(), ask: None, menu_app: String::new(), tray: vec![], busy: None, autostart: false, screens: vec![], zone_to: None, aspect: 1.78, zed: None, zone_ed: Edit::default(), can_undo: false }
    }
    /// Contesta Ollama: está elegido y no le falta nada.
    pub fn ollama(&self) -> bool { self.cfg.ia_fuente == 1 && self.ol_key && !self.cfg.ia_ollama.is_empty() }
    /// El modelo que se usa, con su marca delante si es de Ollama.
    pub fn modelo(&self) -> String { if self.ollama() { format!("{}{}", crate::ollama::PRE, self.cfg.ia_ollama) } else { self.cfg.ia_modelo.clone() } }
    pub fn edit(&mut self, f: Field) -> &mut Edit { match f { Field::OlMod => &mut self.ol_mod_ed, Field::OlKey => &mut self.ol_key_ed, Field::Dm => &mut self.dm_ed, Field::Cid => &mut self.cid_ed, Field::Sec => &mut self.sec_ed, Field::Search => &mut self.search, Field::Todo => &mut self.todo_ed, Field::Cal => &mut self.cal_ed, Field::Note => &mut self.note_ed, Field::Zone => &mut self.zone_ed, Field::Modo => &mut self.modo_ed, Field::Web => &mut self.web_ed } }
    pub fn edit_ref(&self, f: Field) -> &Edit { match f { Field::OlMod => &self.ol_mod_ed, Field::OlKey => &self.ol_key_ed, Field::Dm => &self.dm_ed, Field::Cid => &self.cid_ed, Field::Sec => &self.sec_ed, Field::Search => &self.search, Field::Todo => &self.todo_ed, Field::Cal => &self.cal_ed, Field::Note => &self.note_ed, Field::Zone => &self.zone_ed, Field::Modo => &self.modo_ed, Field::Web => &self.web_ed } }

    pub fn run_search(&mut self) {
        let q = plain(self.search.text.trim());
        self.sel = 0;
        self.results.clear();
        if q.is_empty() { return }
        if q.chars().any(|c| "+-*/×÷%^".contains(c)) {
            if let Some(v) = calc(&self.search.text) { self.results.push(Entry { name: fmt_num(v), kind: "Cálculo", icon: "calc".into(), launch: String::new() }) }
        }
        let mut hits: Vec<(i32, Entry)> = vec![];
        let ajustes = AJUSTES.iter().map(|(n, u)| Entry { name: n.to_string(), kind: "Ajustes", icon: "ajustes".into(), launch: u.to_string() });
        for (bonus, e) in self.all_apps.iter().cloned().map(|e| (0, e)).chain(ajustes.map(|e| (12, e))).chain(self.files.iter().cloned().map(|e| (20, e))) {
            if let Some(s) = rank(&plain(&e.name), &q) { hits.push((s + bonus - self.uso.boost(&e.launch, &q, self.now.date.num()), e)) }
        }
        hits.sort_by(|a, b| (a.0, a.1.name.len()).cmp(&(b.0, b.1.name.len())));
        hits.truncate(40);
        self.results.extend(hits.into_iter().map(|h| h.1));
        self.results.push(Entry { name: self.search.text.trim().to_string(), kind: "Buscar en la web", icon: "web".into(), launch: String::new() });
    }
}

pub fn rank(name: &str, q: &str) -> Option<i32> {
    if name == q { return Some(0) }
    if name.starts_with(q) { return Some(5) }
    if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(q)) { return Some(10) }
    if q.len() >= 2 && name.contains(q) { return Some(25) }
    if q.split_whitespace().count() > 1 && q.split_whitespace().all(|w| name.contains(w)) { return Some(30) }
    None
}

pub const AJUSTES: &[(&str, &str)] = &[
    ("Pantalla", "ms-settings:display"), ("Sonido", "ms-settings:sound"), ("Bluetooth y dispositivos", "ms-settings:bluetooth"), ("Red e Internet", "ms-settings:network-status"),
    ("Wi-Fi", "ms-settings:network-wifi"), ("VPN", "ms-settings:network-vpn"), ("Personalización", "ms-settings:personalization"), ("Fondo de pantalla", "ms-settings:personalization-background"),
    ("Aplicaciones instaladas", "ms-settings:appsfeatures"), ("Aplicaciones predeterminadas", "ms-settings:defaultapps"), ("Aplicaciones de inicio", "ms-settings:startupapps"),
    ("Notificaciones", "ms-settings:notifications"), ("Energía y suspensión", "ms-settings:powersleep"), ("Almacenamiento", "ms-settings:storagesense"), ("Windows Update", "ms-settings:windowsupdate"),
    ("Luz nocturna", "ms-settings:nightlight"), ("Ratón", "ms-settings:mousetouchpad"), ("Teclado", "ms-settings:typing"), ("Fecha y hora", "ms-settings:dateandtime"), ("Idioma", "ms-settings:regionlanguage"),
    ("Privacidad y seguridad", "ms-settings:privacy"), ("Acerca de este PC", "ms-settings:about"), ("Accesibilidad", "ms-settings:easeofaccess"), ("Impresoras", "ms-settings:printers"), ("Cuentas", "ms-settings:yourinfo"),
];

#[cfg(test)]
mod tests {
    use super::*;
    fn now() -> Now { Now { date: Date::new(2026, 12, 23), h: 9, min: 41, s: 0 } } // miércoles
    #[test] fn fechas() {
        assert_eq!(now().date.wd(), 2);
        assert_eq!(Date::new(2026, 12, 31).add(1), Date::new(2027, 1, 1));
        assert_eq!(Date::new(2028, 2, 28).add(1), Date::new(2028, 2, 29));
        assert_eq!(Date::new(2026, 1, 15).month_add(-1), Date::new(2025, 12, 1));
        for n in -800000..800000i64 { if n % 97 == 0 { assert_eq!(Date::from_num(n).num(), n) } }
        assert!(!Date::new(2026, 2, 30).valid());
    }
    #[test] fn frases() {
        let p = |s| { let p = parse_event(s, now()); (p.title, p.date.map(|d| (d.m, d.d)), p.time) };
        assert_eq!(p("Dentista mañana 15:00"), ("Dentista".into(), Some((12, 24)), Some(900)));
        assert_eq!(p("Dentist tomorrow 3pm"), ("Dentist".into(), Some((12, 24)), Some(900)));
        assert_eq!(p("Llamar a Ana el viernes a las 10"), ("Llamar a Ana".into(), Some((12, 25)), Some(600)));
        assert_eq!(p("Alquiler 1 de enero"), ("Alquiler".into(), Some((1, 1)), None));
        assert_eq!(p("Pizza en 20 min"), ("Pizza".into(), Some((12, 23)), Some(601)));
        assert_eq!(p("Gimnasio 8:00"), ("Gimnasio".into(), Some((12, 24)), Some(480)));
        assert_eq!(p("Comprar 3 manzanas"), ("Comprar 3 manzanas".into(), None, None));
        assert_eq!(p("Cita pasado mañana 9h"), ("Cita".into(), Some((12, 25)), Some(540)));
        assert_eq!(p("Reunión 31/02"), ("Reunión 31/02".into(), None, None));
    }
    #[test] fn cuentas() {
        let c = |s| calc(s).map(fmt_num);
        assert_eq!(c("15% de 249").as_deref(), Some("37,35"));
        assert_eq!(c("249 × 15%").as_deref(), Some("37,35"));
        assert_eq!(c("37,35 − 7,5").as_deref(), Some("29,85"));
        assert_eq!(c("200 + 10%").as_deref(), Some("220"));
        assert_eq!(c("2+3*4^2").as_deref(), Some("50"));
        assert_eq!(c("(1+2)*-3").as_deref(), Some("-9"));
        assert_eq!(c("0,1+0,2").as_deref(), Some("0,3"));
        assert_eq!(c("(5+5").as_deref(), Some("10"));
        for s in ["", "1/0", "2+", "hola", "3 4 x", "%"] { assert_eq!(calc(s), None, "{s}") }
        assert_eq!(calc(&"(".repeat(5000)), None);
    }
    #[test] fn codigos() {
        assert_eq!(find_code("Tu código de GitHub es 731 046").as_deref(), Some("731046"));
        assert_eq!(find_code("Your verification code: 482913.").as_deref(), Some("482913"));
        assert_eq!(find_code("G-482913 es tu código").as_deref(), Some("482913"));
        assert_eq!(find_code("Quedamos a las 1530 en casa"), None);
        assert_eq!(find_code("Tu código descuento: pedido de 1200 €"), None);
    }
    #[test] fn edicion() {
        let mut e = Edit::default();
        e.insert("año nuevo"); e.back(true); assert_eq!(e.text, "año ");
        e.back(false); e.left(false, false); e.left(false, false); e.back(false); assert_eq!(e.text, "ño");
        e.mv(0, false); e.mv(e.text.len(), true); e.insert("x"); assert_eq!(e.text, "x");
    }
}
#[cfg(test)]
mod edit_tests {
    use super::*;
    fn ed(s: &str) -> Edit { let mut e = Edit::default(); e.set(s); e }
    #[test] fn deshacer() {
        let mut e = ed("hola");
        for c in [" ", "q", "u", "e", " ", "t", "a", "l"] { e.insert(c) }
        assert_eq!(e.text, "hola que tal");
        assert!(e.undo(false)); assert_eq!(e.text, "hola que ");
        assert!(e.undo(false) && e.undo(false)); assert_eq!((e.text.as_str(), e.caret), ("hola", 4));
        assert!(!e.undo(false));
        while e.undo(true) {}
        assert_eq!(e.text, "hola que tal");
        // Un borrado seguido, y pegar encima de lo marcado
        e.back(false); e.back(false); e.back(false);
        assert_eq!(e.text, "hola que "); assert!(e.undo(false)); assert_eq!(e.text, "hola que tal");
        e.anchor = 0; e.insert("Ñu"); assert_eq!(e.text, "Ñu"); assert!(e.undo(false)); assert_eq!(e.text, "hola que tal");
        // Escribir algo nuevo olvida lo rehecho
        e.insert("x"); assert!(!e.undo(true));
    }
    #[test] fn parrafos() {
        let mut e = ed("uno\ndós ñ\n\ntres");
        e.par_up(false); assert_eq!(&e.text[e.caret..], "tres");
        e.par_up(false); assert_eq!(&e.text[e.caret..], "\ntres");
        e.par_up(false); assert_eq!(&e.text[e.caret..], "dós ñ\n\ntres");
        e.par_up(false); e.par_up(false); assert_eq!(e.caret, 0);
        e.par_down(true); assert_eq!(e.sel(), 0..4);
        for _ in 0..9 { e.par_down(false) } assert_eq!(e.caret, e.text.len());
    }
}
