//! Dejar la IA lista sin saber de terminales: mira qué falta, lo descarga, abre lo que tiene que aceptar la persona y lo dice con palabras.
//! Entrar con la cuenta y fiarse de la carpeta lo hace siempre ella: la barra solo abre la ventana y espera.
use crate::actualiza::{get_to, get_small};
use crate::bus::{post, Msg};
use crate::gfx::*;
use crate::icons as ic;
use crate::ia;
use crate::ui::*;
use std::io::{BufRead, BufReader};
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Paso { Claude, Cuenta, Carpeta, Laya, Voz, Micro }
pub const PASOS: [Paso; 6] = [Paso::Claude, Paso::Cuenta, Paso::Carpeta, Paso::Laya, Paso::Voz, Paso::Micro];
use Paso::*;
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Est { /** Aún se está mirando. */ #[default] Mira, Bien(String), Falta(String), /** En marcha, y cuánto lleva si se sabe. */ Va(String, Option<f32>), Mal(String), /** Está, pero aquí no sirve: no hay nada que instalar. */ Ojo(String) }
#[derive(Clone, Default)]
pub struct Prep { pub est: [Est; 6], /** Seguir solo con lo siguiente. */ pub auto: bool, /** Encender la IA en cuanto esté. */ pub quiere: bool, /** Lo que ya se ha intentado esta vez. */ pub hecho: Vec<Paso> }
impl Prep {
    pub fn es(&self, p: Paso) -> &Est { &self.est[p as usize] }
    fn bien(&self, p: Paso) -> bool { matches!(self.es(p), Est::Bien(_)) }
    fn va(&self, p: Paso) -> bool { matches!(self.es(p), Est::Va(..)) }
    /// Sin esto no hay IA. Lo demás solo la mejora.
    pub fn lista(&self) -> bool { [Claude, Cuenta, Carpeta].iter().all(|p| self.bien(*p)) }
    pub fn mirando(&self) -> bool { [Claude, Cuenta, Carpeta, Laya, Voz].iter().any(|p| *self.es(*p) == Est::Mira) }
    pub fn busy(&self) -> bool { PASOS.iter().any(|p| self.va(*p)) }
    /// Hay que hacer algo en otra ventana, y el panel dice qué.
    pub fn fuera(&self) -> bool { [Cuenta, Carpeta, Voz].iter().any(|p| self.va(*p)) }
    fn falta(&self, p: Paso) -> bool { matches!(self.es(p), Est::Falta(_) | Est::Mal(_)) }
    pub fn algo(&self) -> bool { [Claude, Cuenta, Carpeta, Laya, Voz].iter().any(|p| self.falta(*p)) }
    /// Lo que toca poner en marcha ahora. Lo imprescindible va en fila, porque cada cosa necesita la anterior; Laya se descarga mientras tanto.
    pub fn toca(&self) -> Vec<Paso> {
        let can = |p: Paso| self.falta(p) && !self.hecho.contains(&p);
        let mut v = vec![];
        if can(Laya) { v.push(Laya) }
        match [Claude, Cuenta, Carpeta].into_iter().find(|p| !self.bien(*p)) {
            Some(p) => if can(p) { v.push(p) },
            // Windows pide permiso de administrador: lo último, y sin nada más por medio
            None => if can(Voz) && !self.va(Laya) && !v.contains(&Laya) { v.push(Voz) },
        }
        v
    }
}

/// Cada vez que se para o se empieza de nuevo, lo que estuviera esperando lo deja.
static VEZ: AtomicU32 = AtomicU32::new(0);
pub fn para() { VEZ.fetch_add(1, Relaxed); }
fn say(p: Paso, e: Est) { post(Msg::Prep(p, e)) }

// ───────────── Mirar ─────────────
/// Por debajo de esta, el dictado se corta a los quince segundos o no está.
const MINIMA: [u32; 3] = [2, 1, 332];
fn nums(s: &str) -> Option<[u32; 3]> { let v: Vec<u32> = s.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).take(3).filter_map(|x| x.parse().ok()).collect(); v.try_into().ok() }
/// Claude Code sin ventana y sin lo que haya puesto la barra en el entorno.
fn claude(args: &[&str]) -> Option<Command> { let mut c = Command::new(ia::find()?); ia::clean_env(&mut c); c.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000); Some(c) }
fn ver_claude() -> Est {
    if ia::find().is_none() { return Est::Falta("Es quien entiende y quien te oye. Se descarga de Anthropic: unos 330 MB".into()) }
    match claude(&["--version"]).and_then(|mut c| c.output().ok()).and_then(|o| nums(&String::from_utf8_lossy(&o.stdout))) {
        Some(v) if v >= MINIMA => Est::Bien(format!("Versión {}.{}.{}", v[0], v[1], v[2])),
        Some(v) => Est::Falta(format!("Tienes la {}.{}.{} y el dictado necesita una más nueva", v[0], v[1], v[2])),
        None => Est::Mal("Está instalado, pero no arranca. Vuelve a instalarlo".into()),
    }
}
/// Lo que contesta `claude auth status --json`. No se guarda ni se enseña de quién es la cuenta.
fn cuenta(t: &str) -> Est {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(t) else { return Est::Falta(ENTRA.into()) };
    if v["loggedIn"] != true { return Est::Falta(ENTRA.into()) }
    match v["authMethod"].as_str() { Some("claude.ai") | None => Est::Bien("Has entrado con tu cuenta".into()), _ => Est::Falta("Has entrado con una clave de API, y con ella Claude no puede oírte. Entra con una cuenta de claude.ai".into()) }
}
pub const ENTRA: &str = "Se abre el navegador para que entres. Hace falta un plan de pago de Claude: el gratuito no lo incluye";
fn ver_cuenta() -> Est { claude(&["auth", "status", "--json"]).and_then(|mut c| c.output().ok()).map_or(Est::Falta(ENTRA.into()), |o| cuenta(&String::from_utf8_lossy(&o.stdout))) }
pub const NEGRA: &str = "En la ventana negra que se ha abierto: si pregunta por colores u otra cosa, Intro. Cuando salga «Trust this folder?», flecha abajo hasta «Yes, I trust this folder» e Intro. Se cierra sola";
pub const FIATE: &str = "Claude pregunta una vez si te fías de la carpeta donde trabaja. Lo tienes que aceptar tú";
fn ver_carpeta() -> Est { if crate::oreja::trusted() { Est::Bien("Aceptada".into()) } else { Est::Falta(FIATE.into()) } }
/// Cómo le va a Laya en este PC, no solo si está.
pub fn va_laya(s: crate::laya::Sabe) -> Est {
    use crate::laya::Sabe;
    match s {
        Sabe::Nada => Est::Bien("Descargada. Aún no se ha usado desde que se abrió la barra".into()),
        Sabe::Bien(ms) => Est::Bien(format!("Funciona: en tu gráfica decide en {ms} ms")),
        Sabe::Lenta(ms) => Est::Ojo(format!("Tu gráfica tarda {ms} ms y es demasiado: no se usa. Lo suyo lo hace la IA")),
        Sabe::Mal(e) => Est::Ojo(format!("No ha podido abrirse en tu gráfica ({e}). Cierra lo que la esté usando y vuelve a probarla")),
    }
}
fn ver_laya() -> Est { if crate::laya::here() { va_laya(crate::laya::sabe()) } else { Est::Falta(format!("Opcional. Hace lo sencillo al instante, sin salir de tu PC. {} MB", crate::laya::MEGAS)) } }
fn ver_voz() -> Est { if crate::voz::en_casa() { Est::Bien("Instalada".into()) } else { Est::Falta("Para contestar «sí» o «no» y para cuando no haya internet. Windows te pedirá permiso".into()) } }
fn ver_micro() -> Est { match crate::voz::micro() { Ok(n) => Est::Falta(format!("Se usará {n}. Pulsa y di algo para ver si te oye")), Err(e) => Est::Mal(e) } }
/// Mira cómo está un paso, en otro hilo.
pub fn mira(p: Paso) { let _ = std::thread::Builder::new().name("prepara".into()).spawn(move || { crate::bus::com(); say(p, match p { Claude => ver_claude(), Cuenta => ver_cuenta(), Carpeta => ver_carpeta(), Laya => ver_laya(), Voz => ver_voz(), Micro => ver_micro() }) }); }

// ───────────── Hacer ─────────────
pub fn haz(p: Paso) {
    let n = VEZ.load(Relaxed);
    let _ = std::thread::Builder::new().name("prepara".into()).spawn(move || {
        crate::bus::com();
        let e = match p { Claude => instala(n), Cuenta => entra(n), Carpeta => acepta(n),
            // Lo que se dice al acabar es cómo le va: lo mira `mira`
            Laya => crate::laya::baja(&|f| say(Laya, if f < 1.0 { Est::Va(format!("Descargando… {:.0} %", f * 100.0), Some(f)) } else { Est::Va("Probándola en tu gráfica…".into(), None) }), &|| VEZ.load(Relaxed) != n).and(Err(String::new())),
            Voz => voz(), Micro => crate::voz::prueba(&|l| say(Micro, Est::Va("Di algo, como si hablaras conmigo…".into(), Some(l))), &|| VEZ.load(Relaxed) != n) };
        match e { Ok(t) => say(p, Est::Bien(t)), Err(e) if e.is_empty() => mira(p), Err(e) => say(p, Est::Mal(e)) }
    });
}
type R1 = Result<String, String>;
fn site() -> String {
    #[cfg(debug_assertions)] if let Ok(u) = std::env::var("RUSTY_CLAUDE") { return u }
    "https://downloads.claude.ai/claude-code-releases".into()
}
/// Lo mismo que hace el instalador oficial (claude.ai/install.ps1): la última versión, su suma, y que se instale ella.
fn instala(n: u32) -> R1 {
    say(Claude, Est::Va("Buscando la última versión…".into(), None));
    let (v, sum, size) = oficial(&site())?;
    let d = std::env::temp_dir().join(format!("rustydows-claude-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).map_err(|e| format!("No se puede guardar: {e}"))?;
    let exe = d.join("claude.exe");
    let r = (|| {
        get_to(&format!("{}/{v}/win32-x64/claude.exe", site()), "Anthropic", &exe, &sum, size, &|f| say(Claude, Est::Va(format!("Descargando la {v}… {:.0} %", f * 100.0), Some(f))), &|| VEZ.load(Relaxed) != n)?;
        say(Claude, Est::Va("Instalando…".into(), None));
        let mut c = Command::new(&exe);
        ia::clean_env(&mut c);
        let ok = c.env_remove("DISABLE_AUTOUPDATER").args(["install", "latest"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_0000).status().map_err(|e| format!("No se puede abrir: {e}"))?.success();
        if !ok || ia::find().is_none() { return Err("No se ha podido instalar. Prueba otra vez o mira claude.com/claude-code".into()) }
        match ver_claude() { Est::Bien(t) => Ok(t), Est::Mal(e) | Est::Falta(e) => Err(e), _ => Err("No arranca".into()) }
    })();
    for _ in 0..10 { if std::fs::remove_dir_all(&d).is_ok() { break } std::thread::sleep(Duration::from_millis(300)) }
    r
}
/// Versión, suma y tamaño del programa oficial.
fn oficial(site: &str) -> Result<(String, String, u64), String> {
    let odd = || "Anthropic ha contestado algo que no se entiende. Prueba más tarde".to_string();
    let v = get_small(&format!("{site}/latest"), "Anthropic")?.trim().to_string();
    // Lo que no sea una versión no entra en la dirección
    if nums(&v).is_none() || !v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') { return Err(odd()) }
    let m: serde_json::Value = serde_json::from_str(&get_small(&format!("{site}/{v}/manifest.json"), "Anthropic")?).map_err(|_| odd())?;
    let p = &m["platforms"]["win32-x64"];
    Ok((v, p["checksum"].as_str().filter(|s| s.len() == 64).ok_or_else(odd)?.to_lowercase(), p["size"].as_u64().unwrap_or(0)))
}
fn entra(n: u32) -> R1 {
    say(Cuenta, Est::Va("Abriendo el navegador…".into(), None));
    let mut c = claude(&["auth", "login", "--claudeai"]).ok_or("Falta Claude Code")?;
    let mut c = c.spawn().map_err(|e| format!("No se puede abrir: {e}"))?;
    ia::tie(&c);
    if let Some(o) = c.stdout.take() { std::thread::spawn(move || for _ in BufReader::new(o).lines() {}); }
    say(Cuenta, Est::Va("Entra con tu cuenta en el navegador y pulsa «Autorizar». Aquí me entero solo; no hay que copiar nada".into(), None));
    let t = Instant::now();
    loop {
        if let Ok(Some(_)) = c.try_wait() { return match ver_cuenta() { Est::Bien(t) => Ok(t), Est::Falta(e) if e != ENTRA => Err(e), _ => Err("No se ha llegado a entrar. Prueba otra vez".into()) } }
        if VEZ.load(Relaxed) != n || t.elapsed().as_secs() > 900 { let _ = c.kill(); let _ = c.wait(); return Err(String::new()) }
        std::thread::sleep(Duration::from_millis(400))
    }
}
fn shut(c: &mut std::process::Child) { let _ = c.kill(); let _ = c.wait(); }
fn acepta(n: u32) -> R1 {
    let mut c = crate::oreja::ask_trust().ok_or("No se puede abrir Claude Code")?;
    say(Carpeta, Est::Va(NEGRA.into(), None));
    loop {
        if crate::oreja::trusted() {
            std::thread::sleep(Duration::from_millis(700));
            shut(&mut c);
            return Ok("Aceptada".into())
        }
        if let Ok(Some(_)) = c.try_wait() { std::thread::sleep(Duration::from_millis(300)); return if crate::oreja::trusted() { Ok("Aceptada".into()) } else { Err("Se ha cerrado sin aceptar. Ojo: viene marcado «No». Baja con la flecha hasta «Yes, I trust this folder»".into()) } }
        if VEZ.load(Relaxed) != n { shut(&mut c); return Err(String::new()) }
        std::thread::sleep(Duration::from_millis(500))
    }
}
/// La voz en español de Windows: la instala él, con su permiso de administrador.
fn voz() -> R1 {
    say(Voz, Est::Va("Di que sí a la ventana de Windows. Puede tardar unos minutos".into(), None));
    crate::shell::admin("powershell.exe", "-NoProfile -WindowStyle Hidden -Command \"foreach($n in 'Language.Basic~~~es-ES~0.0.1.0','Language.TextToSpeech~~~es-ES~0.0.1.0','Language.Speech~~~es-ES~0.0.1.0'){Add-WindowsCapability -Online -Name $n}\"")?;
    if crate::voz::en_casa() { Ok("Instalada".into()) } else { Err("No se ha podido instalar. Está en Configuración > Hora e idioma > Idioma > Español > Opciones > Voz".into()) }
}

// ───────────── Verlo ─────────────
const PAD: f32 = 12.0;
fn name(p: Paso) -> &'static str { match p { Claude => "Claude Code", Cuenta => "Tu cuenta de Claude", Carpeta => "Permiso de su carpeta", Laya => "Laya", Voz => "Voz en español de Windows", Micro => "Tu micrófono" } }
fn verb(p: Paso, e: &Est) -> &'static str { match (p, e) { (Claude, Est::Falta(t)) if t.starts_with("Tienes") => "Actualizar", (Claude | Voz, _) => "Instalar", (Cuenta, _) => "Entrar", (Carpeta, _) => "Abrir", (Laya, Est::Bien(_) | Est::Ojo(_)) => "Probar", (Laya, _) => "Descargar", (Micro, Est::Mal(_)) => "Abrir ajustes", (Micro, _) => "Probar" } }
/// Una línea para el menú de Ajustes.
pub fn resumen(p: &Prep) -> String {
    if p.busy() { "En marcha…".into() } else if p.mirando() { "Mirando qué falta…".into() } else if !p.lista() { "Faltan cosas para que funcione".into() } else if p.algo() { "Funciona; hay extras sin instalar".into() } else { "Todo listo".into() }
}
pub fn panel(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    let p = &st.prep;
    u.head("Preparar la IA");
    let iw = w - 2.0 * PAD;
    let area = r(0.0, 54.0, w, h - 54.0 - 62.0);
    let content = u.i.scroll.get(&P::AjIa).map_or(1e4, |s| s.2 + area.h);
    let dy = u.scroll(P::AjIa, area, content);
    let mut y = 54.0 - dy;
    for s in PASOS {
        if s == Laya || s == Claude { g.text(if s == Claude { "Imprescindible" } else { "Para que vaya mejor" }, r(PAD + 8.0, y, iw, 18.0), 12.0, 600, DIM, 0); y += 24.0 }
        let e = p.es(s);
        let (icon, col, t) = match e { Est::Mira => (ic::REFRESH_CW, DIM, "Mirando…"), Est::Bien(t) => (ic::CHECK, GREEN, t.as_str()), Est::Falta(t) => (ic::ARROW_DOWN, WHITE, t.as_str()), Est::Va(t, _) => (ic::REFRESH_CW, u.acc, t.as_str()), Est::Mal(t) | Est::Ojo(t) => (ic::X, ORANGE, t.as_str()) };
        // Cada cosa necesita la de antes: hasta entonces no hay botón
        let wait = s == Cuenta && !p.bien(Claude) || s == Carpeta && !(p.bien(Claude) && p.bien(Cuenta));
        let b = matches!(e, Est::Falta(_) | Est::Mal(_)) && !wait || matches!(s, Micro | Laya) && matches!(e, Est::Bien(_) | Est::Ojo(_));
        let tw = iw - 56.0 - if b { 112.0 } else { 16.0 };
        let ph = g.para_h(t, tw, 12.0, 500);
        let bar = if let Est::Va(_, Some(_)) = e { 12.0 } else { 0.0 };
        let q = r(PAD, y, iw, (36.0 + ph + bar).max(54.0));
        u.card(q);
        g.disc(q.x + 28.0, q.y + 27.0, 15.0, col.a(0.16));
        g.icon(if matches!(e, Est::Falta(_)) { match s { Micro => ic::MIC, Cuenta => ic::LOCK, Carpeta => ic::FOLDER, Voz => ic::AUDIO_LINES, _ => icon } } else { icon }, q.x + 28.0, q.y + 27.0, 14.0, if wait { DIM } else { col });
        g.text(name(s), r(q.x + 54.0, q.y + 9.0, tw, 19.0), 13.5, 600, if wait { DIM } else { WHITE }, 0);
        g.para(t, q.x + 54.0, q.y + 28.0, tw, 12.0, 500, if matches!(e, Est::Mal(_) | Est::Ojo(_)) { ORANGE } else { DIM });
        if let Est::Va(_, Some(f)) = e { let l = r(q.x + 54.0, q.y + q.h - 13.0, tw, 4.0); g.rect(l, 2.0, wa(0.12)); g.rect(r(l.x, l.y, (l.w * f.clamp(0.0, 1.0)).max(4.0), l.h), 2.0, u.acc) }
        if b { u.label_btn(r(q.x + iw - 104.0, q.y + 11.0, 92.0, 32.0), verb(s, e), A::PrepGo(s as u8)) }
        y += q.h + 6.0;
    }
    y += 4.0 + g.para("Cuando le hablas, tu voz y lo que pidas van a Anthropic con tu cuenta. Lo que decide Laya no sale de tu PC", PAD + 8.0, y + 2.0, iw - 16.0, 12.0, 500, DIM);
    u.scroll_len(P::AjIa, area, y + 4.0 + dy - area.y);
    u.scroll_end();
    let q = r(PAD, h - 54.0, iw, 42.0);
    if p.busy() { u.label_btn(q, "Parar", A::PrepStop) } else if p.mirando() { u.card(q); g.text("Un momento…", q, 13.5, 600, DIM, 1) } else if p.algo() {
        let hv = u.hit(q, A::PrepAll);
        g.rect(q, 21.0, u.acc.mix(WHITE, 0.16 * hv));
        g.text(if p.lista() { "Instalar lo que falta" } else { "Prepararlo todo" }, q, 13.5, 600, if u.acc.luma() > 0.45 { INK } else { WHITE }, 1);
    } else { u.card(q); g.text("Todo listo. Pulsa Win + J y habla", q, 13.5, 600, GREEN, 1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn con(v: [u8; 6]) -> Prep { Prep { est: v.map(|k| match k { 0 => Est::Mira, 1 => Est::Bien(String::new()), 2 => Est::Falta(String::new()), 3 => Est::Va(String::new(), None), _ => Est::Mal(String::new()) }), auto: true, ..Default::default() } }
    /// Descargar e instalar contra un servidor de prueba: `RUSTY_CLAUDE=http://… RUSTY_LAYA_URL=http://…`, con USERPROFILE en una carpeta vacía.
    #[test] #[ignore] fn descargas() {
        println!("claude: {:?}", instala(VEZ.load(Relaxed)));
        let n = std::cell::Cell::new(0);
        println!("laya cortada: {:?}", crate::laya::baja(&|_| n.set(n.get() + 1), &|| n.get() > 20));
        println!("sin restos: {:?}", std::fs::read_dir(crate::state::dir().join("laya")).map(|d| d.flatten().map(|f| f.file_name()).collect::<Vec<_>>()));
    }
    #[test] fn en_orden() {
        // Nada puesto: Laya se descarga a la vez que Claude; la cuenta espera
        assert_eq!(con([2, 2, 2, 2, 2, 2]).toca(), [Laya, Claude]);
        assert_eq!(con([3, 2, 2, 3, 2, 2]).toca(), []);
        assert_eq!(con([1, 2, 2, 3, 2, 2]).toca(), [Cuenta]);
        assert_eq!(con([1, 1, 2, 3, 2, 2]).toca(), [Carpeta]);
        // Lo que pide permiso de administrador, cuando ya no hay nada en marcha
        assert_eq!(con([1, 1, 1, 3, 2, 2]).toca(), []);
        assert_eq!(con([1, 1, 1, 1, 2, 2]).toca(), [Voz]);
        assert_eq!(con([1, 1, 1, 1, 1, 2]).toca(), []);
        // Lo que ya ha fallado no se repite solo
        let mut p = con([4, 2, 2, 1, 2, 2]); p.hecho = vec![Claude]; assert_eq!(p.toca(), []);
        assert!(con([1, 1, 1, 2, 2, 2]).lista() && !con([1, 1, 2, 1, 1, 1]).lista());
    }
    #[test] fn versiones() { assert_eq!(nums("2.1.353 (Claude Code)"), Some([2, 1, 353])); assert_eq!(nums("2.0"), None); assert!(nums("2.1.332").unwrap() >= MINIMA && nums("2.1.9").unwrap() < MINIMA) }
    #[test] fn cuentas() {
        assert!(matches!(cuenta(r#"{"loggedIn":true,"authMethod":"claude.ai"}"#), Est::Bien(_)));
        assert_eq!(cuenta(r#"{"loggedIn":false,"authMethod":"none"}"#), Est::Falta(ENTRA.into()));
        assert!(matches!(cuenta(r#"{"loggedIn":true,"authMethod":"api_key"}"#), Est::Falta(t) if t.contains("clave")));
        assert_eq!(cuenta("error"), Est::Falta(ENTRA.into()));
    }
}
