//! Órdenes que se escriben en el buscador: "apagar en 30 min", "temporizador 10", "modo ahorro"…
use crate::habla::{Como, Donde, Quien};
use crate::frases::{number, parse_event, plain};
use crate::state::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Orden {
    /// Apagar o reiniciar dentro de tantos segundos; 0 es ahora mismo.
    Apagar(u32), Reiniciar(u32), Cancelar, Suspender, Bloquear,
    Tempo(u32), ParaTempo, Energia(u8), Volumen(u8), Silencio(bool), Modo(usize), SinModo, Actualizar,
    /** Encargo en segundo plano para otro Claude. */ Encargo(String),
    /// Rutinas: guardar lo que hay a la vista con un nombre, y cuándo se pone sola (hora, días, apps, llamadas y si antes se olvida lo que tuviera).
    Recuerda(String), Cuando(usize, Option<u16>, u8, Vec<Quien>, Option<bool>, bool),
    /// Colocar ventanas, abrir y cerrar apps, fondos y paneles.
    Plantilla(usize, Option<Donde>), Mosaico(Option<Donde>), Abrir(Vec<Quien>, Como), Cerrar(Vec<Quien>), Fondo(u8), Panel(crate::ui::P), Escritorio, Deshacer,
    /// Sonido: subir o bajar, una app (cuánto o a cuánto) y silenciarla, y la música (pausa, sigue, siguiente, anterior).
    Sube(i8), VolApp(Quien, Option<i8>, u8), Calla(Quien, bool), Suena(u8),
    /// Algo de Spotify, por su nombre.
    Spoti(crate::spoti::Pide),
    /// Llamada de Discord.
    Micro(bool), Sordo(bool), Cuelga,
    /// Varias seguidas.
    Varias(Vec<Orden>),
    Tarea(String), Evento(String),
    /** Teclas y gestos en lo que haya delante. */ Mano(crate::gesto::Gesto), /** Buscar algo: qué y dónde. */ Busca(String, &'static str),
    /// Algo con la ventana de una app o, sin ella, con la de delante. Una página de Ajustes de Windows. El recorte de pantalla de Windows.
    Ven(Option<Quien>, crate::llano::Ven), Ajuste(usize), Recorte,
}
use Orden::*;

/// "30 min", "1h30", "2 horas", "media hora", "hora y media", "90 s". Un número suelto son minutos.
fn dur(s: &str) -> Option<u32> {
    let mut t: Vec<String> = vec![];
    for w in s.split(|c: char| c.is_whitespace() || c == ',') {
        let mut cur = String::new();
        for c in w.chars() { if !cur.is_empty() && c.is_ascii_digit() != cur.ends_with(|x: char| x.is_ascii_digit()) { t.push(std::mem::take(&mut cur)) } cur.push(c) }
        if !cur.is_empty() { t.push(cur) }
    }
    let unit = |w: &str| match w { "s" | "seg" | "segs" | "segundo" | "segundos" => Some(1u32), "m" | "min" | "mins" | "minuto" | "minutos" | "'" => Some(60), "h" | "hs" | "hora" | "horas" => Some(3600), _ => None };
    let g = |i: usize| t.get(i).map_or("", |s| s.as_str());
    let (mut i, mut out, mut last) = (0, 0u32, 0u32);
    while i < t.len() {
        match g(i) {
            "y" | "de" | "e" => { i += 1; continue }
            "media" => { if g(i + 1) == "hora" { out += 1800; i += 2 } else if last == 3600 || last == 60 { out += last / 2; i += 1 } else { return None } last = 60; continue }
            "cuarto" if last == 3600 => { out += 900; i += 1; last = 60; continue }
            "hora" if i == 0 => { out += 3600; last = 3600; i += 1; continue }
            _ => {}
        }
        let n = u32::try_from(g(i).parse::<i64>().ok().or_else(|| number(g(i)))?).ok().filter(|n| *n <= 10_000)?;
        i += 1;
        let u = match unit(g(i)) { Some(u) => { i += 1; u } None if last == 3600 || out == 0 => 60, None => return None };
        out = out.checked_add(n.checked_mul(u)?)?;
        last = u;
    }
    (out > 0 && out <= 24 * 3600).then_some(out)
}
fn strip<'a>(s: &'a str, heads: &[&str]) -> Option<&'a str> { heads.iter().find_map(|h| { let r = s.strip_prefix(h)?; (r.is_empty() || r.starts_with(' ')).then(|| r.trim_start()) }) }
/// Cuánto falta para lo que diga "en 30 min" o "a las 23:30". Vacío es ahora.
fn when(s: &str, now: Now) -> Option<u32> {
    let s = strip(s, &["el pc", "el ordenador", "el equipo", "pc", "ordenador", "equipo"]).unwrap_or(s);
    let s = strip(s, &["ahora mismo", "ahora", "ya"]).unwrap_or(s);
    if s.is_empty() { return Some(0) }
    if let Some(d) = strip(s, &["en", "dentro de", "de aqui a"]).and_then(dur) { return Some(d) }
    if s.starts_with("a la") {
        let p = parse_event(&format!("x {s}"), now);
        if !p.title.eq_ignore_ascii_case("x") { return None }
        let t = p.time? as i64;
        let at = |days: i64| days * 1440 + t - now.mins() as i64;
        let m = match p.date { Some(d) if d != now.date => at(d.num() - now.date.num()), _ => at(0) };
        // Una hora que ya ha pasado es la de mañana
        let m = if m <= 0 { m + 1440 } else { m };
        return (m <= 24 * 60).then(|| m as u32 * 60 - now.s as u32);
    }
    None
}

pub fn parse(text: &str, now: Now, modos: &[crate::modos::Modo], put: Option<usize>) -> Option<Orden> {
    let t = plain(text.trim());
    let t = t.trim_end_matches('.');
    if matches!(t, "cancelar" | "cancelar apagado" | "cancelar el apagado" | "cancelar reinicio" | "no apagar" | "cancela apagado") { return Some(Cancelar) }
    if let Some(r) = strip(t, &["apagar", "apaga", "apagado", "shutdown"]) { return when(r, now).map(Apagar) }
    if let Some(r) = strip(t, &["reiniciar", "reinicia", "reinicio", "restart"]) { return when(r, now).map(Reiniciar) }
    match t {
        "suspender" | "suspende" | "dormir" | "suspender el pc" => return Some(Suspender),
        "bloquear" | "bloquea" | "bloquea el pc" | "bloquear el pc" | "bloquear pantalla" => return Some(Bloquear),
        "modo ahorro" | "ahorro" | "ahorro de energia" | "modo ahorro de energia" => return Some(Energia(0)),
        "modo equilibrado" | "modo normal" | "quitar modo ahorro" | "quitar ahorro" => return Some(Energia(1)),
        "modo rendimiento" | "maximo rendimiento" | "modo turbo" => return Some(Energia(2)),
        "silencio" | "silenciar" | "mute" => return Some(Silencio(true)),
        "quitar silencio" | "activar sonido" => return Some(Silencio(false)),
        "parar temporizador" | "quitar temporizador" | "cancelar temporizador" => return Some(ParaTempo),
        "actualizar" | "actualizaciones" | "buscar actualizaciones" | "actualizar rustydows" | "version" => return Some(Actualizar),
        "quitar modo" | "sin modo" => return put.map(|_| SinModo),
        _ => {}
    }
    if let Some(r) = strip(t, &["temporizador", "temporizador de", "timer", "cuenta atras", "avisame en", "avisame dentro de"]) { let r = strip(r, &["de", "en"]).unwrap_or(r); return dur(r).map(Tempo) }
    if let Some(r) = strip(t, &["volumen", "vol"]) { return strip(r, &["al"]).unwrap_or(r).trim_end_matches('%').trim().parse::<u8>().ok().filter(|v| *v <= 100).map(Volumen) }
    for h in ["en segundo plano", "encargate de", "te encargo", "encargo"] { if strip(t, &[h]).is_some_and(|r| r.split(' ').count() >= 2) { return Some(Encargo(text.trim().split_whitespace().skip(h.split(' ').count()).collect::<Vec<_>>().join(" "))) } }
    if let Some(r) = t.strip_suffix(" en segundo plano").filter(|r| r.split(' ').count() >= 2) { return Some(Encargo(text.trim().split_whitespace().take(r.split(' ').count()).collect::<Vec<_>>().join(" "))) }
    if let Some(n) = ["recuerda esto como", "recuerdame esto como", "guarda esto como", "guardame esto como", "aprende esto como", "aprendete esto como", "apunta esto como", "recuerda esta rutina como", "guarda esta rutina como"].iter().find(|h| strip(t, &[h]).is_some_and(|r| !r.is_empty())) {
        let w: Vec<&str> = text.trim().split_whitespace().skip(n.split(' ').count()).collect();
        let w = if w.len() > 1 && matches!(plain(w[0]).as_str(), "modo" | "rutina" | "el" | "la") { &w[1..] } else { &w[..] };
        let n: String = w.join(" ").trim_matches(|c: char| !c.is_alphanumeric()).chars().take(24).collect();
        if !n.is_empty() { return Some(Recuerda(n)) }
    }
    if let Some(r) = strip(t, &["modo"]) { return modos.iter().position(|m| plain(&m.name) == r).map(Modo) }
    // Lo apuntado conserva mayúsculas y acentos
    let rest = |n: usize| text.trim().split_whitespace().skip(n).collect::<Vec<_>>().join(" ");
    if strip(t, &["tarea"]).is_some_and(|r| !r.is_empty()) { return Some(Tarea(rest(1))) }
    if strip(t, &["recuerdame", "recordar", "recordatorio"]).is_some_and(|r| !r.is_empty()) {
        let s = rest(1);
        let p = parse_event(&s, now);
        if (p.date.is_some() || p.time.is_some()) && !p.title.is_empty() { return Some(Evento(s)) }
    }
    None
}

/// "30 min", "1 h 30 min", "45 s".
pub fn span(s: u32) -> String {
    let (h, m, x) = (s / 3600, s / 60 % 60, s % 60);
    [(h, "h"), (m, "min"), (x, "s")].iter().filter(|v| v.0 > 0).map(|v| format!("{} {}", v.0, v.1)).collect::<Vec<_>>().join(" ")
}
fn join(v: &[Quien]) -> String { let n: Vec<&str> = v.iter().map(|q| q.name.as_str()).collect(); match n.split_last() { Some((l, r)) if !r.is_empty() => format!("{} y {l}", r.join(", ")), Some((l, _)) => l.to_string(), None => String::new() } }
fn wher(st: &State, at: Option<Donde>) -> String { match at { Some(Donde::Todas) => "En todas las pantallas".into(), Some(Donde::Una(k)) => st.screens.get(k).map_or(String::new(), |s| format!("En la pantalla {}", s.n)), None => "En la pantalla donde estás".into() } }
fn clock(now: Now, secs: u32) -> String { let m = (now.mins() as u32 * 60 + now.s as u32 + secs) / 60 % 1440; hhmm(m as u16) }

impl Orden {
    /// La misma orden, aunque entre medias haya pasado algún segundo.
    pub fn same(&self, o: &Orden) -> bool { match (self, o) { (Apagar(a), Apagar(b)) | (Reiniciar(a), Reiniciar(b)) => (*a == 0) == (*b == 0) && a.abs_diff(*b) < 61, _ => self == o } }
    /// Icono, nombre y explicación de su fila.
    pub fn show(&self, st: &State) -> (&'static str, String, String) {
        let n = st.now;
        let sure = st.sure.as_ref().is_some_and(|o| o.same(self));
        let power = |icon, what: &str, s: u32| if sure { (icon, format!("Intro otra vez para {}{}", what.to_lowercase(), if s == 0 { String::new() } else { format!(" en {}", span(s)) }), if s == 0 { "Se cierra todo ahora mismo".to_string() } else { format!("Será a las {}", clock(n, s)) }) }
        else if s == 0 { (icon, format!("{what} el PC ahora"), "Te pide confirmarlo".to_string()) } else { (icon, format!("{what} el PC en {}", span(s)), format!("A las {} · «cancelar» lo para", clock(n, s))) };
        match self {
            Apagar(s) => power("o_power", "Apagar", *s),
            Reiniciar(s) => power("o_again", "Reiniciar", *s),
            Cancelar => ("o_x", match &st.off { Some(o) => format!("Cancelar el {}", if o.again { "reinicio" } else { "apagado" }), None => "No hay nada que cancelar".into() }, st.off.as_ref().map_or(String::new(), |o| format!("Estaba puesto para las {}", o.clock))),
            Suspender => ("o_moon", "Suspender el PC".into(), String::new()),
            Bloquear => ("o_lock", "Bloquear el PC".into(), String::new()),
            Tempo(s) => ("reloj", format!("Temporizador de {}", span(*s)), format!("Avisa a las {}", clock(n, *s))),
            ParaTempo => ("reloj", "Quitar el temporizador".into(), String::new()),
            Energia(k) => ("o_leaf", ["Modo ahorro", "Modo equilibrado", "Modo rendimiento"][*k as usize % 3].into(), ["Windows gasta lo menos posible", "Lo normal en Windows", "Windows va a tope"][*k as usize % 3].into()),
            Volumen(v) => ("o_vol", format!("Volumen al {v} %"), String::new()),
            Silencio(on) => ("o_mute", if *on { "Silenciar el PC" } else { "Quitar el silencio" }.into(), String::new()),
            Modo(k) => (["modo0", "modo1", "modo2", "modo3", "modo4", "modo5", "modo6", "modo7"][st.cfg.modos.get(*k).map_or(0, |m| m.icon as usize % 8)], st.cfg.modos.get(*k).map_or(String::new(), |m| if st.cfg.modo == Some(*k) { format!("Quitar el modo {}", m.name) } else { format!("Modo {}", m.name) }), st.cfg.modos.get(*k).map_or(String::new(), |m| if st.cfg.modo == Some(*k) { "Todo vuelve a como estaba".into() } else { crate::modos::summary(st, m) })),
            Actualizar => ("o_again", "Buscar actualizaciones".into(), format!("Tienes la {}", crate::actualiza::VER)),
            Varias(v) => ("o_grid", v.iter().map(|o| o.show(st).1).collect::<Vec<_>>().join(" · "), "Una detrás de otra".into()),
            Plantilla(k, at) => ("o_grid", format!("Plantilla {}", st.cfg.layouts.get(*k).map_or("", |l| &l.name)), wher(st, *at)),
            Mosaico(at) => ("o_grid", "Ventanas en mosaico".into(), wher(st, *at)),
            Abrir(v, c) => ("o_open", format!("Abrir {}", join(v)), { let how = if c.tile { "En mosaico".into() } else if let Some(l) = c.layout.and_then(|k| st.cfg.layouts.get(k)) { format!("Plantilla {}", l.name) } else { String::new() }; let w = if c.at.is_some() { wher(st, c.at) } else { String::new() }; if how.is_empty() || w.is_empty() { how + &w } else { format!("{how} · {w}") } }),
            Cerrar(v) => ("o_x", format!("Cerrar {}", join(v)), String::new()),
            Fondo(k) => ("o_open", if *k == 0 { "El fondo de Windows".into() } else { format!("Fondo {}", crate::walls::NAMES[(*k as usize - 1) % crate::walls::N]) }, String::new()),
            Panel(p) => ("o_open", format!("Abrir {}", crate::habla::panel(*p)), String::new()),
            Escritorio => ("o_open", "Minimizar todo".into(), String::new()), Deshacer => ("o_again", "Dejar las ventanas como estaban".into(), String::new()),
            Sube(d) => ("o_vol", if *d > 0 { "Subir el volumen" } else { "Bajar el volumen" }.into(), String::new()),
            VolApp(q, d, v) => ("o_vol", match d { Some(d) if *d > 0 => format!("Subir {}", q.name), Some(_) => format!("Bajar {}", q.name), None => format!("{} al {v} %", q.name) }, String::new()),
            Calla(q, on) => ("o_mute", format!("{} {}", if *on { "Silenciar" } else { "Oír" }, q.name), String::new()),
            Suena(k) => ("o_vol", ["Pausar la música", "Seguir con la música", "Siguiente canción", "Canción anterior"][*k as usize % 4].into(), String::new()),
            Spoti(p) => ("o_nota", format!("{} {}", if p.queue { "Añadir" } else { "Poner" }, p.label()), "Spotify".into()),
            Micro(off) => ("o_mic", if *off { "Silenciar tu micro" } else { "Activar tu micro" }.into(), "Discord".into()),
            Sordo(on) => ("o_mute", if *on { "Silenciar la llamada" } else { "Oír la llamada" }.into(), "Discord".into()), Cuelga => ("o_x", "Colgar la llamada".into(), "Discord".into()),
            Encargo(t) => ("o_ia", format!("Encargo: {}", t.chars().take(70).collect::<String>()), "Claude lo hace en segundo plano y te lo deja en una nota".into()),
            Recuerda(n) => ("modo7", format!("Recordar esto como «{n}»"), "Las ventanas a la vista, el GoXLR y la lista que suena".into()),
            Cuando(k, h, _, v, c, _) => ("reloj", format!("{} se pone solo", st.cfg.modos.get(*k).map_or("", |m| &m.name)), [h.map(|h| format!("a las {}", hhmm(h))), (!v.is_empty()).then(|| format!("al abrir {}", join(v))), (*c == Some(true)).then(|| "al entrar en una llamada".into())].into_iter().flatten().collect::<Vec<_>>().join(", ")),
            SinModo => ("o_x", "Quitar el modo".into(), "Todo vuelve a como estaba".into()),
            Mano(g) => { let (i, t) = g.show(); (i, t, String::new()) }
            Busca(q, e) => ("web", format!("Buscar «{q}»"), match *e { "google" => "Google", "youtube" => "YouTube", "wikipedia" => "Wikipedia", _ => "Google Maps" }.into()),
            Ven(q, v) => { let (i, t) = v.show(q.as_ref().map_or("La ventana", |q| &q.name)); (i, t, match v { crate::llano::Ven::Pon(_, at @ Some(_)) => wher(st, *at), _ => String::new() }) }
            Ajuste(k) => ("o_open", format!("Ajustes de Windows: {}", crate::llano::AJUSTES[*k % crate::llano::AJUSTES.len()].0), String::new()), Recorte => ("o_open", "Recorte de pantalla".into(), String::new()),
            Tarea(t) => ("o_todo", t.clone(), "Añadir a las tareas".into()),
            Evento(t) => { let p = parse_event(t, n); ("campana", p.title.clone(), format!("Recordatorio · {}{}", p.date.unwrap_or(n.date).largo(), p.time.map_or(String::new(), |h| format!(" a las {}", hhmm(h))))) }
        }
    }
}
/// Ejemplos que se ofrecen cuando lo escrito va camino de una orden.
const HINTS: [&str; 12] = ["apagar en 30 min", "apagar a las 23:30", "apagar", "reiniciar", "suspender", "bloquear", "temporizador 10", "temporizador 25", "modo ahorro", "modo equilibrado", "modo rendimiento", "silencio"];
pub fn hints(q: &str) -> Vec<&'static str> { if q.chars().count() < 3 { return vec![] } HINTS.into_iter().filter(|h| h.starts_with(q) && *h != q).take(3).collect() }

/// Modo de energía de Windows: 0 ahorro, 1 equilibrado, 2 rendimiento. Devuelve si Windows lo ha aceptado.
pub fn energy(k: u8) -> bool { power_mode(Some([0x961cc777_2547_4f9d_8174_7d86181b8a7a, 0, 0xded574b5_45a0_4f42_8737_46345c09c238][k as usize % 3])).is_some() }
/// Lee el modo de energía o, con un valor, lo pone.
fn power_mode(set: Option<u128>) -> Option<u128> { unsafe {
    use windows::core::*;
    use windows::Win32::System::LibraryLoader::*;
    let m = LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
    if let Some(v) = set {
        let f: unsafe extern "system" fn(GUID) -> u32 = std::mem::transmute(GetProcAddress(m, s!("PowerSetActiveOverlayScheme"))?);
        return (f(GUID::from_u128(v)) == 0).then_some(v)
    }
    let f: unsafe extern "system" fn(*mut GUID) -> u32 = std::mem::transmute(GetProcAddress(m, s!("PowerGetActualOverlayScheme"))?);
    let mut g = GUID::default();
    (f(&mut g) == 0).then(|| g.to_u128())
} }

#[cfg(test)]
mod tests {
    use super::*;
    fn now() -> Now { Now { date: Date::new(2026, 12, 23), h: 22, min: 50, s: 0 } }
    fn p(s: &str) -> Option<Orden> { parse(s, now(), &crate::modos::defaults(), Some(0)) }
    #[test] fn duraciones() {
        for (s, v) in [("30 min", 1800), ("10", 600), ("1h", 3600), ("1h30", 5400), ("1 h 30 min", 5400), ("2 horas", 7200), ("media hora", 1800), ("una hora y media", 5400), ("hora y media", 5400), ("90 s", 90), ("dos horas y cuarto", 8100), ("5 minutos", 300), ("1 minuto y medio", 0)] { assert_eq!(dur(s).unwrap_or(0), v, "{s}") }
        for s in ["", "pan", "0", "30 patos", "999 horas"] { assert_eq!(dur(s), None, "{s}") }
    }
    #[test] fn ordenes() {
        for (s, o) in [("apagar en 30 min", Apagar(1800)), ("Apaga el PC dentro de una hora", Apagar(3600)), ("apagar", Apagar(0)), ("apagar a las 23:30", Apagar(2400)), ("apagar a las 22:00", Apagar(1390 * 60)), ("reiniciar ahora", Reiniciar(0)), ("cancelar", Cancelar),
            ("temporizador 10", Tempo(600)), ("temporizador de 1h30", Tempo(5400)), ("timer 90s", Tempo(90)), ("modo ahorro", Energia(0)), ("Quitar modo ahorro", Energia(1)), ("modo jugar", Modo(0)), ("Modo Directo", Modo(1)), ("quitar modo", SinModo), ("Encárgate de comparar tres monitores", Encargo("comparar tres monitores".into())), ("compárame estos monitores en segundo plano", Encargo("compárame estos monitores".into())), ("recuerda esto como «Directo»", Recuerda("Directo".into())), ("Guarda esto como rutina Noche de peli", Recuerda("Noche de peli".into())), ("aprende esto como modo estudio.", Recuerda("estudio".into())), ("Actualizar", Actualizar),
            ("volumen 30", Volumen(30)), ("vol 100%", Volumen(100)), ("silencio", Silencio(true)), ("tarea Comprar pan", Tarea("Comprar pan".into())), ("recuérdame llamar a Ana mañana a las 10", Evento("llamar a Ana mañana a las 10".into()))] { assert_eq!(p(s), Some(o), "{s}") }
        // Lo que se parece a una orden pero no lo es
        for s in ["apagar luces", "apagar en el salón", "temporizador", "volumen", "volumen 300", "modo avión", "tarea", "apagón", "recuérdame quién soy", "reiniciar router", "tareas", "vol"] { assert_eq!(p(s), None, "{s}") }
        assert_eq!(hints("apa"), ["apagar en 30 min", "apagar a las 23:30", "apagar"]);
        assert!(hints("ap").is_empty() && hints("paint").is_empty());
        assert_eq!(span(5400), "1 h 30 min");
    }
    /// Windows acepta el cambio: se vuelve a poner el que ya había.
    #[test] #[ignore] fn energia_de_verdad() { let a = power_mode(None).expect("leer"); assert_eq!(power_mode(Some(a)), Some(a)); assert_eq!(power_mode(None), Some(a)); println!("{a:032x}") }
}
