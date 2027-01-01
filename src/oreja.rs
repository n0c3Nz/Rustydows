//! El oído de Claude Code: una sesión suya, tal cual, esperando en una consola sin ventana. Win + J hace de su tecla de dictado:
//! él abre el micro y lo transcribe con la cuenta de cada uno, y lo dicho llega a la barra por sus avisos (hooks) antes de que empiece.
use crate::bus::{post, Msg};
use crate::consola::{bare, Consola};
use crate::ia::{self, Ev};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub enum Cmd {
    /// Tenerlo preparado con ese modelo, o cerrarlo.
    Keep(Option<String>),
    /// Han cambiado los permisos o de dónde salen los modelos: el que hay ya no vale, aunque sea del mismo modelo. Detrás va `Keep`.
    Vieja,
    /// Empezar a grabar, mandar lo dicho, tirarlo.
    Rec, Sent, Drop,
    /// En una conversación: empezar otra vez a dictar sin que la persona lo note.
    Otra,
    /// Parar lo que esté haciendo; escribirle algo.
    Stop, Type(String),
}
static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
pub fn send(c: Cmd) {
    let t = TX.get_or_init(|| { let (t, r) = channel(); let _ = std::thread::Builder::new().name("oreja".into()).spawn(move || run(r)); Mutex::new(t) });
    if let Ok(t) = t.lock() { let _ = t.send(c); }
}
/// 0 cerrado, 1 arrancando, 2 listo.
static STATE: AtomicU8 = AtomicU8::new(0);
pub fn ready() -> bool { STATE.load(Relaxed) == 2 }
pub fn waking() -> bool { STATE.load(Relaxed) == 1 }
/// La última que ha conectado con las funciones de la barra, por su tubería: así la de antes no puede dar por lista a la nueva.
static LISTED: Mutex<String> = Mutex::new(String::new());
pub fn listed(pipe: &str) { if let Ok(mut l) = LISTED.lock() { *l = pipe.into() } }
/// Ha llegado lo que se dijo.
pub static HEARD: AtomicBool = AtomicBool::new(false);
/// Ir contando lo que se dice mientras se dice.
pub static LIVE: AtomicBool = AtomicBool::new(false);
/// Es una conversación: si el dictado se para solo, se vuelve a abrir.
pub static CHARLA: AtomicBool = AtomicBool::new(false);

/// Pruebas: en vez de abrir el micro se teclean estas frases, una cada vez. Una vacía es que no ha oído nada.
fn fake() -> Option<String> {
    #[cfg(debug_assertions)] { static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); if let Ok(v) = std::env::var("RUSTY_DICHO") { let v: Vec<&str> = v.split(';').collect(); return Some(v[N.fetch_add(1, Relaxed) / 2 % v.len()].into()) } }
    None
}
fn folder() -> PathBuf {
    #[cfg(debug_assertions)] if let Some(d) = std::env::var_os("RUSTY_CARPETA") { return d.into() }
    ia::place()
}
/// Claude Code pregunta una vez si se confía en la carpeta donde se abre. Eso lo acepta la persona, no la barra.
pub fn trusted() -> bool {
    let f = std::env::var_os("CLAUDE_CONFIG_DIR").map_or_else(ia::home, PathBuf::from).join(".claude.json");
    let Some(v) = std::fs::read_to_string(f).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { return false };
    let d = folder().to_string_lossy().replace('\\', "/").to_lowercase() + "/";
    v["projects"].as_object().is_some_and(|p| p.iter().any(|(k, v)| v["hasTrustDialogAccepted"] == true && d.starts_with(&(k.replace('\\', "/").to_lowercase() + "/"))))
}
/// Abre Claude Code a la vista en su carpeta, para que la persona lo acepte.
pub fn ask_trust() -> Option<std::process::Child> {
    let e = ia::find()?;
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(e);
    for (k, _) in std::env::vars_os() { let n = k.to_string_lossy().to_uppercase(); if n.starts_with("CLAUDE") && n != "CLAUDE_CONFIG_DIR" { c.env_remove(k); } }
    c.env("USERPROFILE", ia::home()).current_dir(folder()).creation_flags(if crate::shell::calm() { 0x0800_0000 } else { 0x10 }).spawn().ok()
}

/// Pruebas: cuándo se ha «dicho» la última palabra.
#[cfg(debug_assertions)] static SAID: Mutex<Option<Instant>> = Mutex::new(None);
#[cfg(debug_assertions)] pub fn just_said() -> bool { SAID.lock().is_ok_and(|s| s.is_some_and(|t| t.elapsed().as_millis() < 330)) }
#[derive(PartialEq)]
enum Fase { Quieta, Oye, /** Desde cuándo se espera lo dicho, y si ya se ha pulsado Intro. */ Espera(Instant, bool) }
struct Oreja { con: Consola, pipe: String, model: String, /** Ya puede oír. */ lista: bool, at: Instant, used: bool, up: Option<Instant>, fase: Fase, mark: usize, mine: bool,
    /** En directo: lo último que se veía escrito, cuándo ha ido llegando cada cosa y, en las pruebas, lo que falta por teclear. */ part: String, seen: Vec<(u128, String)>, typing: Vec<(Instant, String)>, /** Cuándo se miró si se quejaba, y cuántas veces se ha tenido que volver a abrir. */ look: Instant, again: u32, /** Palabras que ya se han dado por buenas, y cuándo. */ words: usize, good: Instant }
impl Drop for Oreja { fn drop(&mut self) { let _ = std::fs::OpenOptions::new().read(true).write(true).open(&self.pipe); } }
impl Oreja {
    fn new(model: &str) -> Result<Oreja, String> {
        let exe = ia::find().ok_or("sin Claude Code")?;
        let (pipe, conf) = ia::pipe(ia::Papel::Oido)?;
        let d = folder();
        let hook = |tool: &str, input: Value| json!([{ "hooks": [{ "type": "mcp_tool", "server": "barra", "tool": tool, "input": input, "timeout": 20 }] }]);
        let set = json!({ "language": "spanish", "voice": { "enabled": true, "mode": "tap" }, "promptSuggestionEnabled": false, "spinnerTipsEnabled": false, "prefersReducedMotion": true,
            "hooks": { "UserPromptSubmit": hook("dicho", json!({ "texto": "${prompt}" })), "Stop": hook("fin", json!({ "texto": "${last_assistant_message}" })), "StopFailure": hook("fallo", json!({ "texto": "${error}" })) } });
        let put = |n: &str, t: &str| { let f = d.join(n); std::fs::write(&f, t).map(|_| f.to_string_lossy().to_string()).map_err(|e| e.to_string()) };
        let (set, conf, how) = (put("oido.json", &set.to_string())?, put("oido-funciones.json", &conf)?, put("ayudante.txt", &ia::how())?);
        let args = ["--ax-screen-reader", "--no-chrome", "--model", model, "--effort", "low", "--tools=", "--strict-mcp-config", "--mcp-config", &conf, "--setting-sources=", "--settings", &set, "--allowedTools", "mcp__barra", "--permission-mode", "dontAsk", "--system-prompt-file", &how];
        let mut env: Vec<(String, String)> = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).filter(|(k, _)| { let n = k.to_uppercase(); !k.is_empty() && !k.starts_with('=') && (!n.starts_with("CLAUDE") || n == "CLAUDE_CONFIG_DIR") && n != "USERPROFILE" }).collect();
        env.extend([("USERPROFILE", ia::home().to_string_lossy().as_ref()), ("ENABLE_TOOL_SEARCH", "false"), ("DISABLE_AUTOUPDATER", "1"), ("CLAUDE_CODE_SKIP_PROMPT_HISTORY", "1"), ("CLAUDE_CODE_DISABLE_TERMINAL_TITLE", "1"), ("CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY", "1")].map(|(k, v)| (k.to_string(), v.to_string())));
        let con = Consola::new(&exe, &args, &d, &env).map_err(|e| e.to_string())?;
        Ok(Oreja { con, pipe, model: model.into(), lista: false, at: Instant::now(), used: false, up: None, fase: Fase::Quieta, mark: 0, mine: false, part: String::new(), seen: vec![], typing: vec![], look: Instant::now(), again: 0, words: 0, good: Instant::now() })
    }
    fn text(&self) -> String { self.con.out.lock().map(|o| o.text.clone()).unwrap_or_default() }
    /// Lo que ha salido desde que se empezó a grabar.
    fn news(&self) -> String { let t = self.text(); let mut k = self.mark.min(t.len()); while !t.is_char_boundary(k) { k += 1 } bare(&t[k..]) }
    fn clean(&mut self) { self.con.key("\x15"); std::thread::sleep(Duration::from_millis(40)); }
        /// Abre el dictado con la casilla vacía.
    fn rec(&mut self) {
        HEARD.store(false, Relaxed);
        self.clean();
        self.mark = self.text().len();
        self.part.clear(); self.words = 0; self.good = Instant::now();
        if self.typing.is_empty() { match fake() {
            None => { self.con.key(" "); }
            // Como si hablara: una palabra cada 280 ms; «|» es una pausa, y «|3000» una de tres segundos
            Some(t) if LIVE.load(Relaxed) => { let mut at = Instant::now() + Duration::from_millis(300); for w in t.split(' ') { if let Some(n) = w.strip_prefix('|') { at += Duration::from_millis(n.parse().unwrap_or(700)); continue } self.typing.push((at, format!("{w} "))); at += Duration::from_millis(280) } }
            Some(_) => {}
        } }
        self.fase = Fase::Oye; self.look = Instant::now(); self.used = true; self.mine = true
    }
    /// Cómo ha ido saliendo el texto, para el diagnóstico.
    fn log(&self) -> String { self.seen.iter().map(|(t, s)| format!("{t:>6} {s}\n")).collect() }
    /// Lo que se va escribiendo en la casilla, en cuanto cambia.
    fn live(&mut self) {
        if !LIVE.load(Relaxed) || self.fase == Fase::Quieta { return }
        while self.typing.first().is_some_and(|w| w.0 <= Instant::now()) { let w = self.typing.remove(0).1;
            // Con «~» delante es una palabra que se inventa el dictado: sale, pero nadie la ha dicho
            #[cfg(debug_assertions)] if !w.starts_with('~') { if let Ok(mut s) = SAID.lock() { *s = Some(Instant::now()) } }
            self.con.key(w.trim_start_matches('~')); }
        let Some(t) = self.con.out.lock().ok().and_then(|o| o.grid.prompt()) else { return };
        if t == self.part || t.is_empty() { return }
        self.seen.push((self.at.elapsed().as_millis(), t.clone()));
        self.part = t.clone();
        // ¿Ha podido decirlo alguien? El texto tarda un par de segundos en salir: se mira desde algo antes de las últimas palabras buenas
        let n = t.split_whitespace().count();
        if let Some(f) = crate::voz::fantasma(n.saturating_sub(self.words), (self.good.elapsed().as_millis() as u32 + 2500).clamp(3000, 8000)) {
            self.seen.push((self.at.elapsed().as_millis(), format!("(nadie lo ha dicho: {f:?})")));
            #[cfg(debug_assertions)] eprintln!("oreja: nadie ha dicho «{t}»: {f:?}");
            post(Msg::Ia(Ev::Falsa(f)));
            // En una conversación se vacía la casilla para que no se pegue a lo siguiente
            if CHARLA.load(Relaxed) && self.fase == Fase::Oye {
                if !(cfg!(debug_assertions) && std::env::var("RUSTY_DICHO").is_ok()) { self.con.key("\x1b"); std::thread::sleep(Duration::from_millis(120)) }
                self.rec();
                post(Msg::Ia(Ev::Nueva))
            }
            return
        }
        self.words = n; self.good = Instant::now();
        post(Msg::Ia(Ev::Part(t)))
    }
    /// Mira si ya ha acabado de arrancar.
    fn arranca(&mut self) {
        if self.lista { return }
        if self.up.is_none() && LISTED.lock().is_ok_and(|l| *l == self.pipe) { self.up = Some(Instant::now()) }
        // Pruebas: como en un PC que va despacio
        #[cfg(debug_assertions)] if std::env::var("RUSTY_TARDA").ok().and_then(|t| t.parse().ok()).is_some_and(|t: u128| self.at.elapsed().as_millis() < t) { return }
        if self.up.is_some_and(|t| t.elapsed().as_millis() > 500) { self.lista = true; #[cfg(debug_assertions)] eprintln!("oreja lista en {} ms ({})", self.at.elapsed().as_millis(), self.model) }
    }
    /// Se ha cerrado, o no acaba de arrancar.
    fn rota(&self) -> bool { !self.con.alive() || !self.lista && self.at.elapsed().as_secs() > 25 }
    fn escribe(&mut self, t: String) {
        if self.at.elapsed().as_millis() < 400 { std::thread::sleep(Duration::from_millis(250)) }
        self.clean();
        // Una sola línea y sin que parezca una orden de Claude Code
        let t: String = t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let t = if t.trim_start().starts_with(['/', '!', '#', '@', '?', '&']) { format!("Petición: {t}") } else { t };
        self.con.key(&t); std::thread::sleep(Duration::from_millis(120)); self.con.key("\r");
        self.at = Instant::now(); self.used = true; self.mine = true
    }
    /// Avanza lo que esté a medias.
    fn step(&mut self) {
        if !self.lista { return self.arranca() }
        self.live();
        // Tras un minuto sin palabras el dictado se para solo. Si se sigue conversando, se vuelve a abrir
        if self.fase == Fase::Oye && CHARLA.load(Relaxed) && self.look.elapsed().as_millis() > 600 {
            self.look = Instant::now();
            if let Some(why) = wrong(&self.news()) {
                self.again += 1;
                note(&format!("{why}; vuelta {}", self.again), &self.log());
                if self.again > 6 || !matches!(why, "dictado cortado" | "no ha oído palabras") { self.fase = Fase::Quieta; self.clean(); return post(Msg::Ia(if mute(why) { Ev::Mudo } else { Ev::Deaf })) }
                self.rec();
                return post(Msg::Ia(Ev::Nueva))
            }
        }
        let Fase::Espera(t, sent) = self.fase else { return };
        if HEARD.swap(false, Relaxed) { self.fase = Fase::Quieta; note(&format!("oído en {} ms", t.elapsed().as_millis()), &self.log()); return }
        let ms = t.elapsed().as_millis();
        let bad = wrong(&self.news());
        if bad.is_some() || ms > 7000 {
            note(bad.unwrap_or("sin respuesta"), &self.news());
            self.fase = Fase::Quieta; self.clean();
            // Si no había palabras, el reconocedor de Windows se las inventaría con el mismo ruido
            return post(Msg::Ia(if bad.is_some_and(mute) { Ev::Mudo } else { Ev::Deaf }))
        }
        // Con menos de tres palabras Claude Code las deja escritas y espera a que se pulse Intro
        if !sent && ms > 1300 { self.con.key("\r"); self.fase = Fase::Espera(t, true) }
    }
}
/// Ha escuchado y no había nada.
fn mute(why: &str) -> bool { matches!(why, "no ha oído palabras" | "el micro no da sonido") }
/// Si el dictado se ha quejado de algo.
fn wrong(t: &str) -> Option<&'static str> {
    let t: String = t.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    [("nospeechdetected", "no ha oído palabras"), ("noaudiodetected", "el micro no da sonido"), ("voiceconnectionfailed", "sin conexión"), ("voicestreamerror", "error del dictado"), ("dictationerror", "error del dictado"), ("voicemodeneeds", "falta la cuenta"), ("voicemodeisntready", "dictado aún sin preparar"), ("voicemodeis", "dictado apagado"), ("voicemodecouldnt", "falta la cuenta"), ("couldntstartrecording", "no puede abrir el micro"), ("couldntrecord", "no puede abrir el micro"), ("dictationstopped", "dictado cortado"), ("voiceinputispaused", "en pausa por fallos"), ("microphoneaccess", "sin permiso del micro"), ("voiceinputisfailing", "en pausa por fallos")].into_iter().find(|x| t.contains(x.0)).map(|x| x.1)
}
/// Diagnóstico: solo si la persona ha creado ese archivo, y solo guarda la última vez.
fn note(what: &str, text: &str) {
    #[cfg(debug_assertions)] eprintln!("oreja: {what}\n{text}");
    if cfg!(test) { return }
    let f = crate::state::dir().join("oido.txt"); if f.exists() { let _ = std::fs::write(f, format!("{what}\n{}\n{}\n{text}", MEASURE.lock().map(|m| m.clone()).unwrap_or_default(), crate::laya::NOTA.lock().map(|m| m.clone()).unwrap_or_default())); }
}
/// Cómo ha llegado el sonido la última vez: solo números y el nombre del micro, nunca lo dicho.
static MEASURE: Mutex<String> = Mutex::new(String::new());
/// La barra ya no oye voz, aunque el dictado aún esté acabando de escribir.
pub static QUIET: AtomicBool = AtomicBool::new(false);
pub fn measure(t: String) { QUIET.store(true, Relaxed); if let Ok(mut m) = MEASURE.lock() { *m = t } note("escuchado por la barra", "") }
/// Qué hacer cuando se pide un modelo. `hay`: el de la que escucha y si ya está lista; `viene`: el de la que está arrancando para relevarla.
#[derive(PartialEq, Debug)]
enum Toca { Nada, /** No hay nadie escuchando: abrirla ya. */ Abre, /** La que escucha sigue mientras arranca la otra. */ Releva, /** Vuelve a valer la que hay. */ Quedate }
fn toca(hay: Option<(&str, bool)>, viene: Option<&str>, want: &str, vieja: bool) -> Toca {
    match hay {
        None => Toca::Abre,
        Some((m, lista)) if m != want || vieja => if !lista { Toca::Abre } else if viene == Some(want) { Toca::Nada } else { Toca::Releva },
        _ => if viene.is_some() { Toca::Quedate } else { Toca::Nada }
    }
}
fn run(r: Receiver<Cmd>) {
    let mut me: Option<Oreja> = None;
    // La que la va a relevar: mientras arranca sigue oyendo la de antes, y no se cambian a media frase
    let mut sig: Option<Oreja> = None;
    let mut vieja = false;
    // Lo que se ha pedido por escrito mientras llega la nueva: lo contesta ella
    let mut cola: Option<String> = None;
    let mut want: Option<String> = None;
    let (mut fails, mut last) = (0u32, Instant::now());
    let abre = |w: &str| if trusted() { Oreja::new(w).ok() } else { None };
    loop {
        if sig.as_ref().is_some_and(|s| s.rota()) { let s = sig.take().unwrap(); note("la nueva no ha arrancado", &bare(&s.text())); fails += 1; last = Instant::now() }
        if sig.as_ref().is_some_and(|s| s.lista) && me.as_ref().is_none_or(|m| m.fase == Fase::Quieta && (!ia::busy() || cola.is_some())) || me.is_none() && sig.is_some() {
            #[cfg(debug_assertions)] eprintln!("oreja: relevo");
            me = sig.take(); vieja = false
        }
        if sig.as_ref().is_none_or(|s| s.at.elapsed().as_secs() > 6) { if let (Some(m), true) = (&mut me, cola.is_some()) { if m.lista { m.escribe(cola.take().unwrap()) } } }
        STATE.store(me.as_ref().map_or(0, |m| 1 + m.lista as u8), Relaxed);
        let hot = sig.is_some() || me.as_ref().is_some_and(|m| !m.lista || m.fase != Fase::Quieta);
        let c = match r.recv_timeout(Duration::from_millis(if hot && LIVE.load(Relaxed) { 20 } else if hot { 50 } else { 3000 })) { Ok(c) => Some(c), Err(RecvTimeoutError::Timeout) => None, Err(_) => return };
        if me.as_ref().is_some_and(|m| m.rota()) {
            let m = me.take().unwrap();
            note("se ha cerrado", &bare(&m.text()));
            if m.mine { ia::end(false, "Claude Code se ha cerrado. Prueba otra vez".into()) }
            if m.fase != Fase::Quieta { post(Msg::Ia(Ev::Deaf)) }
            fails += 1; last = Instant::now();
        }
        let Some(c) = c else {
            if let Some(s) = &mut sig { s.arranca() }
            if let Some(m) = &mut me {
                m.step();
                if m.lista && sig.is_none() && !vieja && Some(&m.model) == want.as_ref() { fails = 0 }
                // Olvida la conversación a los cinco minutos: lo siguiente empieza de cero
                if m.used && m.fase == Fase::Quieta && !ia::busy() && m.at.elapsed().as_secs() > 300 { m.clean(); m.con.key("/clear"); std::thread::sleep(Duration::from_millis(150)); m.con.key("\r"); m.used = false; ia::forget() }
            }
            // Si se cae, vuelve; si falla seguido, cada vez espera más. Si la que falla es la nueva, mientras tanto oye la de antes
            if let (Some(w), None) = (&want, &sig) {
                let t = toca(me.as_ref().map(|m| (m.model.as_str(), m.lista)), None, w, vieja);
                if (t == Toca::Releva || t == Toca::Abre && me.is_none()) && (fails == 0 || last.elapsed().as_secs() > 5 * 4u64.pow(fails.min(4))) {
                    last = Instant::now();
                    let n = abre(w);
                    if n.is_none() { fails = fails.max(1) }
                    if me.is_some() { sig = n } else { me = n; vieja = false }
                }
            }
            continue
        };
        match c {
            Cmd::Vieja => { vieja = me.is_some(); sig = None }
            Cmd::Keep(w) => {
                fails = 0; want = w;
                let Some(w) = &want else {
                    if me.as_ref().is_some_and(|m| m.fase != Fase::Quieta) { post(Msg::Ia(Ev::Deaf)) }
                    me = None; sig = None; cola = None; vieja = false;
                    continue
                };
                match toca(me.as_ref().map(|m| (m.model.as_str(), m.lista)), sig.as_ref().map(|s| s.model.as_str()), w, vieja) {
                    Toca::Abre => { drop((me.take(), sig.take())); me = abre(w); vieja = false }
                    Toca::Releva => { drop(sig.take()); last = Instant::now(); sig = abre(w); if sig.is_none() { fails = 1 } }
                    Toca::Quedate => sig = None,
                    Toca::Nada => {}
                }
            }
            c => {
                let Some(m) = &mut me else { if matches!(c, Cmd::Sent) { post(Msg::Ia(Ev::Deaf)) } continue };
                match c {
                    Cmd::Rec => {
                        if m.at.elapsed().as_millis() < 400 { std::thread::sleep(Duration::from_millis(250)) }
                        m.seen.clear(); m.typing.clear(); m.again = 0; m.at = Instant::now();
                        m.rec()
                    }
                    Cmd::Otra => if m.fase == Fase::Oye { if fake().is_none() { m.con.key("\x1b"); std::thread::sleep(Duration::from_millis(120)) } m.rec(); post(Msg::Ia(Ev::Nueva)) },
                    Cmd::Sent => if m.fase == Fase::Oye { let f = fake(); if LIVE.load(Relaxed) && f.is_some() { for w in std::mem::take(&mut m.typing) { m.con.key(&w.1); } if !m.part.is_empty() { m.con.key(" "); } } else { m.con.key(&f.unwrap_or(" ".into())); } m.fase = Fase::Espera(Instant::now(), false) },
                    Cmd::Drop => if m.fase != Fase::Quieta { m.con.key("\x1b"); m.fase = Fase::Quieta; m.at = Instant::now() },
                    Cmd::Stop => { cola = None; if m.mine { m.con.key("\x1b"); m.mine = false; m.at = Instant::now() } }
                    Cmd::Type(t) => if sig.is_some() { cola = Some(t) } else { m.escribe(t) },
                    Cmd::Keep(_) | Cmd::Vieja => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// Al cambiar de modelo no se queda nunca sin nadie que oiga.
    #[test] fn relevo() {
        use super::{toca, Toca::*};
        let (h, s, o) = ("haiku", "sonnet", "opus");
        assert_eq!(toca(None, None, h, false), Abre);
        assert_eq!(toca(Some((h, true)), None, h, false), Nada);
        // Otro modelo: la de antes sigue oyendo mientras arranca la nueva
        assert_eq!(toca(Some((h, true)), None, s, false), Releva);
        assert_eq!(toca(Some((h, true)), Some(s), s, false), Nada);
        // Cambia otra vez antes de que llegue, y vuelve al primero
        assert_eq!(toca(Some((h, true)), Some(s), o, false), Releva);
        assert_eq!(toca(Some((h, true)), Some(s), h, false), Quedate);
        // Con otros permisos hay que abrirla de nuevo aunque sea el mismo
        assert_eq!(toca(Some((h, true)), None, h, true), Releva);
        // La que hay aún no oye: no se pierde nada por empezar con la buena
        assert_eq!(toca(Some((h, false)), None, s, false), Abre);
    }
    #[test] fn quejas() { assert_eq!(super::wrong("⚠ No speech detected."), Some("no ha oído palabras")); assert_eq!(super::wrong("Couldn't start recording. Check that your microphone is accessible."), Some("no puede abrir el micro")); assert_eq!(super::wrong("Voice mode isn't ready yet"), Some("dictado aún sin preparar")); assert_eq!(super::wrong("$ abre el cuaderno ● REC · tap to send"), None) }
}
