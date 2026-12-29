//! Modo libre: Claude ve una ventana (sus botones, sus textos o una imagen) y la maneja. Los frenos están aquí y no en él:
//! lo que envía, compra, borra o da permisos espera a que la persona diga que sí, y las contraseñas y la propia barra no se tocan.
#![allow(non_upper_case_globals)]
use crate::bus::{post, Msg};
use crate::frases::plain;
use crate::ia::{Ev, Reply};
use crate::shell;
use crate::zones::I4;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Está encendido el ajuste.
pub static LIBRE: AtomicBool = AtomicBool::new(false);
pub fn on() -> bool { LIBRE.load(Relaxed) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ver { Cosas, Texto, Imagen }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Clic { Normal, Raton, Doble, Derecho, Encima }
#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    Mirar(Option<isize>, Ver, String),
    /// Un número de los que ha visto, o un punto de la última imagen.
    Pulsar(Option<u32>, Option<(i32, i32)>, Clic),
    /// Dónde, qué, borrar antes lo que hay, Intro al acabar.
    Escribir(Option<u32>, String, bool, bool),
    Tecla(Vec<u16>, String, u8),
    /// Dónde, hacia abajo, cuántas veces.
    Rueda(Option<u32>, bool, u8),
    Esperar(u8),
}
impl Op {
    /// Lo que se ve mientras se hace, antes de saber el nombre de lo que toca.
    pub fn show(&self) -> (&'static str, String) {
        let cut = |s: &str| { let t: String = s.chars().take(40).collect(); if t.len() < s.len() { t + "…" } else { t } };
        match self {
            Op::Mirar(_, Ver::Texto, _) => ("o_ojo", "Leyendo la ventana".into()),
            Op::Mirar(_, _, f) if !f.is_empty() => ("o_ojo", format!("Buscando «{}»", cut(f))),
            Op::Mirar(..) => ("o_ojo", "Mirando la ventana".into()),
            Op::Pulsar(..) => ("o_dedo", "Pulsar".into()),
            Op::Escribir(_, t, _, _) => ("o_tecla", format!("Escribir «{}»", cut(t))),
            Op::Tecla(_, n, 1) => ("o_tecla", format!("Pulsar {n}")), Op::Tecla(_, n, k) => ("o_tecla", format!("Pulsar {n} {k} veces")),
            Op::Rueda(_, d, _) => ("o_dedo", if *d { "Bajar por la página" } else { "Subir por la página" }.into()),
            Op::Esperar(s) => ("reloj", format!("Esperar {s} s")),
        }
    }
}
/// Un encargo: la petición y el paso de la isla a los que pertenece. `sure`: la persona ya ha dicho que sí.
pub struct Pide { pub op: Op, pub sure: bool, pub turn: u32, pub k: usize, pub tx: Reply }

static TX: OnceLock<Mutex<Sender<Pide>>> = OnceLock::new();
/// Ventana de la que se está ocupando; 0 es la que esté delante.
static WIN: AtomicIsize = AtomicIsize::new(0);
pub fn aim(w: isize) { WIN.store(w, Relaxed) }
/// La última imagen, que se le manda con la respuesta.
static SHOT: Mutex<Option<String>> = Mutex::new(None);
pub fn picture() -> Option<String> { SHOT.lock().ok().and_then(|mut s| s.take()) }
pub fn send(p: Pide) {
    let t = TX.get_or_init(|| { let (t, r) = channel(); crate::bus::com_thread("manos", false, move || run(r)); Mutex::new(t) });
    if let Ok(t) = t.lock() { let _ = t.send(p); }
}

// ───────────── Lo que no se toca y lo que se pregunta ─────────────
#[derive(PartialEq, Debug)]
enum Trato { Libre, Pregunta, No(&'static str) }
fn exe_name(w: isize) -> String { let mut pid = 0; unsafe { GetWindowThreadProcessId(shell::h(w), Some(&mut pid)); } if pid == std::process::id() { return "\0".into() } shell::pid_exe(pid).rsplit('\\').next().unwrap_or("").to_lowercase().trim_end_matches(".exe").into() }
/// Según el programa.
fn deal(exe: &str) -> Trato {
    // Pruebas: solo existen las ventanas que se digan
    #[cfg(debug_assertions)] if let Ok(v) = std::env::var("RUSTY_APPS") { if !v.to_lowercase().contains(&format!("{exe}.exe")) { return Trato::No("Esa ventana no es de la prueba") } }
    if exe == "\0" || exe == "rustydows" { return Trato::No("La barra no se maneja así: usa sus funciones") }
    if ["1password", "bitwarden", "keepass", "keepassxc", "lastpass", "dashlane", "nordpass", "proton pass", "enpass", "roboform"].iter().any(|k| exe.starts_with(k)) { return Trato::No("Los gestores de contraseñas no se miran ni se tocan. Que lo haga el usuario") }
    if ["consent", "credentialuibroker", "logonui", "lockapp", "sechealthui", "securityhealthsystray"].contains(&exe) { return Trato::No("Las ventanas de seguridad de Windows las tiene que contestar el usuario") }
    // Escribir en una consola es ejecutar programas, y Claude no puede darse permisos a sí mismo sin que se vea
    if ["windowsterminal", "wt", "cmd", "powershell", "powershell_ise", "pwsh", "conhost", "openconsole", "wezterm-gui", "alacritty", "mintty", "bash", "wsl", "ubuntu", "hyper", "putty", "kitty", "tabby", "warp", "python", "node", "regedit", "mmc", "taskmgr", "claude", "code", "cursor", "windsurf"].contains(&exe) { return Trato::Pregunta }
    Trato::Libre
}
const FUERTES: [&str; 62] = ["comprar", "compra", "pagar", "pago", "pay", "buy", "checkout", "order", "pedido", "reservar", "contratar", "apostar", "bet", "suscribirse", "suscribirme", "suscribete", "subscribe", "donar", "donate", "transferir", "transfer", "enviar", "envia", "send", "submit", "publicar", "publica", "post", "postear", "tweet", "twittear", "eliminar", "elimina", "borrar", "borra", "delete", "erase", "vaciar", "confirmar", "confirm", "autorizar", "authorize", "permitir", "allow", "conceder", "grant", "aceptar", "acepto", "accept", "agree", "instalar", "install", "desinstalar", "uninstall", "firmar", "desactivar", "deshabilitar", "disable", "restablecer", "formatear", "llamar", "descargar"];
const FRASES: [&str; 9] = ["cerrar sesion", "log out", "sign out", "logout", "unirse a la llamada", "download", "ejecutar", "run anyway", "keep anyway"];
/// Datos que nunca escribe él: por el nombre del campo o porque el texto es un número de tarjeta.
fn card(field: &str, text: &str) -> bool {
    let p = format!(" {} ", plain(field).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    if ["numero de tarjeta", "numero de la tarjeta", "card number", "cvv", "cvc", "cvv2", "csc", "iban", "numero de cuenta", "account number", "codigo de seguridad", "security code", "codigo de verificacion", "verification code", "one time code", "otp", "caducidad", "expiration date", "expiry", "contrasena", "password", "passcode"].iter().any(|k| p.contains(&format!(" {k} "))) { return true }
    // Trozos de 13 a 19 cifras que cumplen la suma de las tarjetas (Luhn)
    text.split(|c: char| !(c.is_ascii_digit() || c == ' ' || c == '-')).any(|t| {
        let d: Vec<u32> = t.chars().filter_map(|c| c.to_digit(10)).collect();
        (13..=19).contains(&d.len()) && d.iter().rev().enumerate().map(|(i, &x)| if i % 2 == 1 { let y = x * 2; if y > 9 { y - 9 } else { y } } else { x }).sum::<u32>() % 10 == 0
    })
}
/// Un botón que hace algo que no tiene vuelta atrás o que sale de este PC. En un enlace solo cuentan las primeras palabras: puede ser un titular.
fn strong(name: &str, link: bool) -> bool {
    let p = plain(name);
    let w: Vec<&str> = p.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if link && w.len() > 5 { return false }
    w.iter().take(if link { 2 } else { 6 }).any(|w| FUERTES.contains(w)) || FRASES.iter().any(|f| p.starts_with(f))
}
/// Casillas donde Intro solo busca o va a una página.
fn finder(id: &str, exe: &str) -> bool {
    let p = plain(id);
    // En el Explorador y en Ejecutar, la dirección puede ser un programa
    exe != "explorer" && ["buscar", "busca ", "busqueda", "buscador", "search", "direccion", "address", "omnibox", "filtrar", "filter", "url"].iter().any(|k| p.contains(k))
}
/// Direcciones que no son una página: ejecutan código o abren las tripas del navegador.
fn odd(t: &str) -> bool { let t = t.trim().to_lowercase(); ["javascript:", "data:", "file:", "vbscript:", "view-source:", "chrome:", "edge:", "opera:", "brave:", "vivaldi:", "about:", "chrome-extension:", "ms-", "shell:"].iter().any(|k| t.starts_with(k)) }

/// «ctrl+mayus+t» en teclas de Windows. Con la tecla Windows no: abre menús que ejecutan cosas y son de la barra.
pub fn combo(s: &str) -> std::result::Result<(Vec<u16>, String), String> {
    let mut v = vec![];
    let p = plain(s).replace(' ', "");
    let parts: Vec<&str> = if p == "+" { vec!["+"] } else { p.split('+').filter(|x| !x.is_empty()).collect() };
    for x in &parts {
        let k = match *x {
            "ctrl" | "control" => VK_CONTROL, "mayus" | "shift" | "mayusculas" => VK_SHIFT, "alt" => VK_MENU,
            "intro" | "enter" | "return" => VK_RETURN, "esc" | "escape" => VK_ESCAPE, "tab" => VK_TAB, "espacio" | "space" => VK_SPACE, "retroceso" | "backspace" => VK_BACK, "supr" | "suprimir" | "delete" | "del" => VK_DELETE,
            "arriba" | "up" => VK_UP, "abajo" | "down" => VK_DOWN, "izquierda" | "left" => VK_LEFT, "derecha" | "right" => VK_RIGHT, "inicio" | "home" => VK_HOME, "fin" | "end" => VK_END, "repag" | "pageup" => VK_PRIOR, "avpag" | "pagedown" => VK_NEXT,
            "+" | "mas" => VK_OEM_PLUS, "-" | "menos" => VK_OEM_MINUS,
            "win" | "windows" | "super" | "meta" => return Err("Con la tecla Windows no se puede. Usa las funciones de la barra".into()),
            x if x.len() == 1 && x.as_bytes()[0].is_ascii_alphanumeric() => VIRTUAL_KEY(x.as_bytes()[0].to_ascii_uppercase() as u16),
            x => match x.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=12).contains(n)) { Some(n) => VIRTUAL_KEY(VK_F1.0 + n - 1), None => return Err(format!("No conozco la tecla «{x}»")) },
        };
        v.push(k.0);
    }
    let modif = |k: &u16| [VK_CONTROL.0, VK_SHIFT.0, VK_MENU.0].contains(k);
    if v.is_empty() || v.len() > 4 || modif(v.last().unwrap()) || !v[..v.len() - 1].iter().all(modif) { return Err("Escribe la combinación como «ctrl+t» o «intro»".into()) }
    let has = |k: VIRTUAL_KEY| v.contains(&k.0);
    if (has(VK_CONTROL) && has(VK_MENU) && has(VK_DELETE)) || (has(VK_MENU) && has(VK_TAB)) || (has(VK_CONTROL) && has(VK_ESCAPE)) { return Err("Esa combinación es de Windows y no se puede usar".into()) }
    Ok((v, parts.join(" + ")))
}

// ───────────── El hilo ─────────────
type Res<T> = std::result::Result<T, String>;
enum Fin { Bien(String), Mal(String), /** Hay que preguntarlo antes. */ Duda(String) }
impl From<String> for Fin { fn from(s: String) -> Fin { Fin::Mal(s) } }
impl From<&str> for Fin { fn from(s: &str) -> Fin { Fin::Mal(s.into()) } }
struct Cosa { el: IUIAutomationElement, name: String, kind: i32 }
/// Dónde estaba la ventana en la última imagen y cuánto se redujo.
struct Foto { w: isize, at: I4, k: f64 }
struct Manos { ui: IUIAutomation, w: isize, v: HashMap<u32, Cosa>, next: u32, foto: Option<Foto>, last: String }

fn run(r: Receiver<Pide>) {
    let mut me: Option<Manos> = None;
    while let Ok(p) = r.recv() {
        if me.is_none() { me = Manos::new().ok() }
        let f = match &mut me { Some(m) => m.go(&p), None => Fin::Mal("Windows no deja manejar otras ventanas".into()) };
        // Entre medias la persona puede haberlo parado: ya no hay a quién contestar
        match f {
            Fin::Bien(t) => { post(Msg::Ia(Ev::Hecho(p.turn, p.k, true))); let _ = p.tx.send((true, t)); }
            Fin::Mal(t) => { post(Msg::Ia(Ev::Hecho(p.turn, p.k, false))); let _ = p.tx.send((false, t)); }
            Fin::Duda(t) => post(Msg::Ia(Ev::Duda(t, p))),
        }
    }
}
fn nap(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
fn kind(k: i32) -> Option<&'static str> {
    Some(match UIA_CONTROLTYPE_ID(k) {
        UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId => "botón", UIA_HyperlinkControlTypeId => "enlace", UIA_EditControlTypeId => "campo", UIA_ComboBoxControlTypeId => "desplegable", UIA_CheckBoxControlTypeId => "casilla", UIA_RadioButtonControlTypeId => "opción",
        UIA_MenuItemControlTypeId => "menú", UIA_TabItemControlTypeId => "pestaña", UIA_ListItemControlTypeId | UIA_DataItemControlTypeId => "elemento", UIA_TreeItemControlTypeId => "rama", UIA_SliderControlTypeId => "deslizador", UIA_SpinnerControlTypeId => "número", UIA_DocumentControlTypeId => "documento",
        _ => return None,
    })
}
fn rect(r: RECT) -> I4 { [r.left, r.top, r.right, r.bottom] }
fn long(s: &str, n: usize) -> String { let s = s.split_whitespace().collect::<Vec<_>>().join(" "); if s.chars().count() > n { s.chars().take(n - 1).collect::<String>() + "…" } else { s } }

impl Manos {
    fn new() -> Result<Manos> { unsafe {
        let ui: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        // Un programa colgado no puede dejar esto esperando para siempre
        if let Ok(u) = ui.cast::<IUIAutomation2>() { let _ = u.SetConnectionTimeout(2500); let _ = u.SetTransactionTimeout(6000); /* Que pulsar un botón no traiga la ventana delante ni espere dos segundos a conseguirlo */ let _ = u.SetAutoSetFocus(false); }
        Ok(Manos { ui, w: 0, v: HashMap::new(), next: 1, foto: None, last: String::new() })
    } }
    fn alive(p: &Pide) -> Res<()> { if crate::ia::turn() == p.turn { Ok(()) } else { Err("El usuario lo ha parado".into()) } }
    /// La ventana con la que se está. Si ya no existe, la de delante.
    fn window(&mut self, ask: Option<isize>) -> Res<Trato> {
        let good = |w: isize| w != 0 && unsafe { IsWindow(Some(shell::h(w))).as_bool() && IsWindowVisible(shell::h(w)).as_bool() };
        let set = WIN.swap(0, Relaxed);
        let front = || { let f = unsafe { GetForegroundWindow() }.0 as isize; if good(f) && !matches!(deal(&exe_name(f)), Trato::No(_)) { Some(f) } else { shell::windows().into_iter().find(|w| good(*w) && !unsafe { IsIconic(shell::h(*w)) }.as_bool() && !matches!(deal(&exe_name(*w)), Trato::No(_))) } };
        let w = match ask { Some(w) => if good(w) { w } else { return Err("Esa ventana ya no está. Pide la lista con «ventanas»".into()) }, None if good(set) => set, None if set != -1 && good(self.w) => self.w, None => front().ok_or("No hay ninguna ventana abierta")? };
        if w != self.w { self.w = w; self.last.clear() }
        match deal(&exe_name(w)) { Trato::No(t) => { self.w = 0; Err(t.into()) } t => Ok(t) }
    }
    fn app(&self) -> String { let e = exe_name(self.w); let e = match e.as_str() { "msedge" => "Edge", "windowsterminal" => "Terminal", "explorer" => "Explorador", "notepad" => "Bloc de notas", "code" => "Visual Studio Code", "applicationframehost" => return long(&shell::title(self.w), 40), e => e }; let mut c = e.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str()) }

    fn go(&mut self, p: &Pide) -> Fin { self.act(p).unwrap_or_else(|e| e) }
    fn act(&mut self, p: &Pide) -> std::result::Result<Fin, Fin> {
        Self::alive(p)?;
        match &p.op {
            Op::Mirar(w, how, find) => {
                self.window(*w)?;
                self.open_up();
                Ok(Fin::Bien(match how { Ver::Cosas => { let t = self.look(find)?; self.last = t.clone(); t } Ver::Texto => self.read(find)?, Ver::Imagen => self.photo()? }))
            }
            Op::Esperar(s) => { let t = Instant::now(); while t.elapsed().as_secs() < *s as u64 { nap(100); Self::alive(p)? } self.window(None)?; let t = self.look("")?; self.last = t.clone(); Ok(Fin::Bien(t)) }
            Op::Pulsar(Some(n), _, how) => { let t = self.window(None)?; let (el, name, k) = self.get(*n)?; self.press(p, t, el, &name, k, *how) }
            Op::Pulsar(None, Some(at), how) => { let t = self.window(None)?; self.spot(p, t, *at, *how) }
            Op::Pulsar(..) => Err("Falta el número o el punto".into()),
            Op::Escribir(n, text, wipe, enter) => { let t = self.window(None)?; self.write(p, t, *n, text, *wipe, *enter) }
            Op::Tecla(k, name, times) => { let t = self.window(None)?; self.key(p, t, k, name, *times) }
            Op::Rueda(n, down, times) => { self.window(None)?; self.wheel(p, *n, *down, *times) }
        }
    }
    fn get(&self, n: u32) -> Res<(IUIAutomationElement, String, i32)> {
        let c = self.v.get(&n).ok_or("Ese número ya no vale: mira la ventana otra vez")?;
        // Que siga siendo lo mismo que se vio
        let now = unsafe { c.el.CurrentName() }.map_err(|_| "Eso ya no está: mira la ventana otra vez")?.to_string();
        if long(&now, 200) != c.name { return Err("Eso ha cambiado: mira la ventana otra vez".into()) }
        Ok((c.el.clone(), c.name.clone(), c.kind))
    }
    /// Si está minimizada, que se vea.
    fn open_up(&self) { unsafe { if IsIconic(shell::h(self.w)).as_bool() { let _ = ShowWindow(shell::h(self.w), SW_RESTORE); nap(350) } } }

    // ── Ver ──
    fn head(&self) -> String { format!("Ventana {} | {} | «{}»", self.w, self.app(), long(&shell::title(self.w), 120)) }
    fn root(&self) -> Res<IUIAutomationElement> { unsafe { self.ui.ElementFromHandle(shell::h(self.w)) }.map_err(|_| "Esa ventana no se deja mirar (puede ser de administrador)".into()) }
    fn doc(&self) -> Option<IUIAutomationElement> { unsafe {
        let c = self.ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &windows::Win32::System::Variant::VARIANT::from(UIA_DocumentControlTypeId.0)).ok()?;
        let v = self.root().ok()?.FindAll(TreeScope_Descendants, &c).ok()?;
        (0..v.Length().ok()?.min(20)).filter_map(|k| v.GetElement(k).ok()).filter(|e| e.CurrentIsOffscreen().is_ok_and(|o| !o.as_bool())).max_by_key(|e| e.CurrentBoundingRectangle().map_or(0, |r| (r.right - r.left) as i64 * (r.bottom - r.top) as i64))
    } }
    /// Lista de lo que hay: lo que se puede tocar lleva número. Con `find`, solo lo que lo contenga, aunque haya que bajar para verlo.
    fn look(&mut self, find: &str) -> Res<String> {
        let mut out = String::new();
        // Un navegador prepara la página la primera vez que alguien la mira así
        let web = shell::class(self.w).starts_with("Chrome_WidgetWin") || shell::class(self.w).starts_with("Mozilla");
        for k in 0..8 {
            let (t, doc, n) = self.list(find)?;
            out = t;
            if !web || !find.is_empty() || (doc && n > 2) { break }
            if k == 7 { break }
            nap(350)
        }
        Ok(out)
    }
    fn list(&mut self, find: &str) -> Res<(String, bool, usize)> { unsafe {
        use windows::Win32::System::Variant::VARIANT;
        let root = self.root()?;
        let e = |_| "Windows no contesta al mirar esa ventana".to_string();
        let q = self.ui.CreateCacheRequest().map_err(e)?;
        for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_BoundingRectanglePropertyId, UIA_IsEnabledPropertyId, UIA_IsPasswordPropertyId, UIA_HasKeyboardFocusPropertyId, UIA_ValueValuePropertyId, UIA_ToggleToggleStatePropertyId, UIA_SelectionItemIsSelectedPropertyId, UIA_ExpandCollapseExpandCollapseStatePropertyId, UIA_IsOffscreenPropertyId] { q.AddProperty(p).map_err(e)?; }
        let yes = |p, v: bool| self.ui.CreatePropertyCondition(p, &VARIANT::from(v)).map_err(e);
        let mut c = yes(UIA_IsControlElementPropertyId, true)?;
        if find.is_empty() { c = self.ui.CreateAndCondition(&c, &yes(UIA_IsOffscreenPropertyId, false)?).map_err(e)? }
        let v = root.FindAllBuildCache(TreeScope_Descendants, &c, &q).map_err(e)?;
        let f = shell::frame(self.w);
        let want: Vec<String> = plain(find).split_whitespace().map(String::from).collect();
        let (mut o, mut prev, mut nums, mut texts, mut more, mut inner, mut doc) = (String::new(), String::new(), 0, 0, 0, 0, false);
        self.v.clear();
        for k in 0..v.Length().unwrap_or(0) {
            let Ok(el) = v.GetElement(k) else { continue };
            let ty = el.CachedControlType().map_or(0, |t| t.0);
            let r = el.CachedBoundingRectangle().map_or([0; 4], rect);
            if doc { inner += 1 }
            let page = ty == UIA_DocumentControlTypeId.0;
            if page { doc = true }
            if r[2] - r[0] < 3 || r[3] - r[1] < 3 { continue }
            if find.is_empty() && (r[2] <= f[0] || r[3] <= f[1] || r[0] >= f[2] || r[1] >= f[3]) { continue }
            let name = long(&el.CachedName().unwrap_or_default().to_string(), 200);
            let text = ty == UIA_TextControlTypeId.0 || ty == UIA_HeaderControlTypeId.0;
            let get = |p| el.GetCachedPropertyValue(p).ok();
            let secret = el.CachedIsPassword().is_ok_and(|b| b.as_bool());
            let val = if secret { String::new() } else { get(UIA_ValueValuePropertyId).filter(|v| v.vt() == windows::Win32::System::Variant::VT_BSTR).map_or(String::new(), |v| v.to_string()) };
            if !want.is_empty() { let p = plain(&format!("{name} {val}")); if !want.iter().all(|w| p.contains(w.as_str())) { continue } }
            if text {
                // Lo que ya dice el botón de encima no se repite
                if name.is_empty() || prev.contains(&name) { continue }
                if texts >= 110 || o.len() > 9500 { more += 1; continue }
                texts += 1; o += &format!("· {name}\n"); prev = name; continue
            }
            let Some(kd) = kind(ty) else { continue };
            let field = ty == UIA_EditControlTypeId.0 || ty == UIA_ComboBoxControlTypeId.0;
            if page && !el.CachedHasKeyboardFocus().is_ok_and(|b| b.as_bool()) || (name.is_empty() && !field && !page) { continue }
            if nums >= 160 || o.len() > 9500 { more += 1; continue }
            let i4 = |p| get(p).and_then(|v| i32::try_from(&v).ok());
            let mut x = format!("{} {} «{}»", self.next, if secret { "contraseña" } else { kd }, long(&name, 90));
            if field && !val.is_empty() { x += &format!(" = «{}»", long(&val, 120)) }
            match (ty == UIA_CheckBoxControlTypeId.0 || ty == UIA_ButtonControlTypeId.0, i4(UIA_ToggleToggleStatePropertyId)) { (true, Some(1)) => x += " (puesto)", (true, Some(0)) if ty == UIA_CheckBoxControlTypeId.0 => x += " (sin marcar)", _ => {} }
            if get(UIA_SelectionItemIsSelectedPropertyId).and_then(|v| bool::try_from(&v).ok()) == Some(true) { x += " (elegido)" }
            if i4(UIA_ExpandCollapseExpandCollapseStatePropertyId) == Some(1) { x += " (abierto)" }
            if el.CachedHasKeyboardFocus().is_ok_and(|b| b.as_bool()) { x += " (con el teclado)" }
            if !el.CachedIsEnabled().is_ok_and(|b| b.as_bool()) { x += " (desactivado)" }
            if el.CachedIsOffscreen().is_ok_and(|b| b.as_bool()) { x += " (fuera de la vista)" }
            o += &x; o.push('\n');
            prev = name.clone();
            self.v.insert(self.next, Cosa { el, name, kind: ty });
            self.next += 1; nums += 1;
        }
        if more > 0 { o += &format!("(y {more} más: usa «buscar», o baja con «rueda»)\n") }
        if nums + texts == 0 { o += if want.is_empty() { "(no se ve nada con nombre: prueba con una imagen)\n" } else { "(nada con eso)\n" } }
        Ok((format!("{}\n{o}", self.head()), doc, inner))
    } }
    /// El texto seguido de la página o del documento.
    fn read(&mut self, find: &str) -> Res<String> { unsafe {
        let _ = self.look("")?;
        let from = |e: &IUIAutomationElement| e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId).and_then(|p| p.DocumentRange()).and_then(|r| r.GetText(60_000)).map(|t| t.to_string()).ok().filter(|t| t.trim().chars().count() > 2);
        let t = self.doc().as_ref().and_then(&from).or_else(|| self.ui.GetFocusedElement().ok().filter(|e| e.CurrentIsPassword().is_ok_and(|p| !p.as_bool()) && self.owns(e)).as_ref().and_then(&from));
        let Some(t) = t else { return Err("Esta ventana no da su texto seguido. Mira sus elementos o una imagen".into()) };
        let t: Vec<&str> = t.split(['\r', '\n']).map(str::trim).filter(|l| !l.is_empty() && *l != "\u{fffc}").collect();
        let q = plain(find);
        // Con búsqueda, lo que la rodea
        let from = if q.is_empty() { 0 } else { match t.iter().position(|l| plain(l).contains(&q)) { Some(k) => k.saturating_sub(3), None => return Err(format!("En el texto no sale «{find}»")) } };
        let mut o = String::new();
        for l in &t[from..] { if o.len() + l.len() > 12_000 { o += "(sigue: busca una palabra para leer más adelante)\n"; break } o += l; o.push('\n') }
        Ok(format!("{}\n{o}", self.head()))
    } }
    fn photo(&mut self) -> Res<String> {
        let at = shell::frame(self.w);
        let (b, w, h) = snap(self.w, at).ok_or("No se puede sacar una imagen de esa ventana")?;
        if b.chunks_exact(4).all(|p| p[0] | p[1] | p[2] < 4) { return Err("La imagen sale negra: ese programa no se deja mirar".into()) }
        let (j, jw, jh) = jpeg(&b, w, h, 1280).map_err(|_| "No se puede preparar la imagen")?;
        self.foto = Some(Foto { w: self.w, at, k: w as f64 / jw as f64 });
        if let Ok(mut s) = SHOT.lock() { *s = Some(b64(&j)) }
        Ok(format!("{}\nImagen de {jw} x {jh}. Para tocar algo que solo se vea en ella, usa «pulsar» con x e y de esta imagen.", self.head()))
    }

    // ── Tocar ──
    fn owns(&self, e: &IUIAutomationElement) -> bool { let mut pid = 0; unsafe { GetWindowThreadProcessId(shell::h(self.w), Some(&mut pid)); e.CurrentProcessId().is_ok_and(|p| p as u32 == pid) || e.CurrentNativeWindowHandle().is_ok_and(|h| GetAncestor(h, GA_ROOTOWNER) == shell::h(self.w)) } }
    fn say(&self, p: &Pide, t: String) { post(Msg::Ia(Ev::Paso(p.turn, p.k, t))) }
    /// Lleva el puntero de mentira hasta allí, para que se vea lo que va a tocar.
    fn point(&self, p: &Pide, q: I4) -> Res<()> { post(Msg::Ia(Ev::Punto(p.turn, q))); for _ in 0..5 { nap(90); Self::alive(p)? } Ok(()) }
    /// Si la persona está tecleando o con un botón del ratón cogido, se espera.
    fn polite(p: &Pide) -> Res<()> {
        let t = Instant::now();
        while crate::hook::since_key() < 900 || unsafe { [VK_LBUTTON, VK_RBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) } { if t.elapsed().as_secs() > 12 { return Err("El usuario está usando el teclado o el ratón. Déjalo y cuéntaselo".into()) } nap(60); Self::alive(p)? }
        Ok(())
    }
    fn front(&self, p: &Pide) -> Res<()> { Self::polite(p)?; if shell::front(self.w) { nap(80); Ok(()) } else { Err("Windows no deja poner esa ventana delante".into()) } }
    /// Deja que reaccione y cuenta cómo ha quedado.
    fn after(&mut self, p: &Pide, what: &str) -> Res<String> {
        let mut pid = 0; unsafe { GetWindowThreadProcessId(shell::h(self.w), Some(&mut pid)); }
        nap(450);
        let was = std::mem::take(&mut self.last);
        let mut now = String::new();
        for k in 0..5 {
            Self::alive(p)?;
            // Puede haber abierto otra ventana, o cerrado esta
            let f = unsafe { GetForegroundWindow() }.0 as isize;
            let mut q = 0; unsafe { GetWindowThreadProcessId(shell::h(f), Some(&mut q)); }
            let gone = unsafe { !IsWindow(Some(shell::h(self.w))).as_bool() || !IsWindowVisible(shell::h(self.w)).as_bool() };
            if f != self.w && f != 0 && (gone || q == pid) && matches!(deal(&exe_name(f)), Trato::Libre | Trato::Pregunta) { self.w = f }
            else if gone { self.w = 0; return Ok(format!("{what}. La ventana se ha cerrado")) }
            let t = self.look("")?;
            // Hasta que dos miradas seguidas digan lo mismo
            if same(&t, &now) && (!same(&t, &was) || k > 2) { now = t; break }
            now = t; nap(350);
        }
        let quiet = same(&now, &was);
        self.last = now.clone();
        Ok(if quiet { format!("{what}, pero no se ve ningún cambio.\n{now}") } else { format!("{what}. Ahora:\n{now}") })
    }
    fn doubt(&self, p: &Pide, t: Trato, name: &str, link: bool, what: &str) -> std::result::Result<(), Fin> {
        if p.sure || (t == Trato::Libre && !strong(name, link)) { return Ok(()) }
        Err(Fin::Duda(format!("¿{what} «{}» en {}?", long(name, 70), self.app())))
    }
    fn press(&mut self, p: &Pide, t: Trato, el: IUIAutomationElement, name: &str, k: i32, how: Clic) -> std::result::Result<Fin, Fin> { unsafe {
        let what = match how { Clic::Doble => "Doble clic en", Clic::Derecho => "Clic derecho en", Clic::Encima => "Pasar por", _ => "Pulsar" };
        self.say(p, format!("{what} «{}»", long(name, 40)));
        if !el.CurrentIsEnabled().is_ok_and(|b| b.as_bool()) { return Err("Está desactivado: no se puede pulsar".into()) }
        if matches!(how, Clic::Normal | Clic::Raton | Clic::Doble) { self.doubt(p, t, name, k == UIA_HyperlinkControlTypeId.0 || k == UIA_ListItemControlTypeId.0, "Pulso")? }
        if el.CurrentIsOffscreen().is_ok_and(|b| b.as_bool()) { if let Ok(s) = el.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId) { let _ = s.ScrollIntoView(); nap(250) } }
        let q = el.CurrentBoundingRectangle().map(rect).map_err(|_| "Eso ya no está: mira la ventana otra vez")?;
        self.point(p, q)?;
        // Sin mover el ratón de nadie, si el programa lo permite
        let kd = UIA_CONTROLTYPE_ID(k);
        let field = matches!(kd, UIA_EditControlTypeId | UIA_DocumentControlTypeId);
        let done = how == Clic::Normal && if field { false } else {
            (matches!(kd, UIA_CheckBoxControlTypeId) && el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).and_then(|x| x.Toggle()).is_ok())
            || el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).and_then(|x| x.Invoke()).is_ok()
            || el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|x| x.Select()).is_ok()
            || el.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId).and_then(|x| if x.CurrentExpandCollapseState()? == ExpandCollapseState_Expanded { x.Collapse() } else { x.Expand() }).is_ok()
        };
        if !done {
            self.front(p)?;
            let q = el.CurrentBoundingRectangle().map(rect).unwrap_or(q);
            let mut at = POINT::default();
            if !el.GetClickablePoint(&mut at).is_ok_and(|b| b.as_bool()) { at = POINT { x: (q[0] + q[2]) / 2, y: (q[1] + q[3]) / 2 } }
            self.click(at, how)?;
        }
        Ok(Fin::Bien(self.after(p, "Hecho")?))
    } }
    fn spot(&mut self, p: &Pide, t: Trato, at: (i32, i32), how: Clic) -> std::result::Result<Fin, Fin> { unsafe {
        let f = self.foto.as_ref().filter(|f| f.w == self.w && f.at == shell::frame(self.w)).ok_or("Hace falta una imagen reciente de esta ventana: pídela con «mirar»")?;
        let at = POINT { x: f.at[0] + (at.0 as f64 * f.k) as i32, y: f.at[1] + (at.1 as f64 * f.k) as i32 };
        if at.x < f.at[0] || at.y < f.at[1] || at.x >= f.at[2] || at.y >= f.at[3] { return Err("Ese punto cae fuera de la ventana".into()) }
        self.front(p)?;
        // Lo que haya debajo también cuenta: puede ser un botón de los que se preguntan
        let el = self.ui.ElementFromPoint(at).ok().filter(|e| self.owns(e));
        let name = el.as_ref().and_then(|e| e.CurrentName().ok()).map(|n| long(&n.to_string(), 200)).unwrap_or_default();
        let link = el.as_ref().is_some_and(|e| e.CurrentControlType().is_ok_and(|k| !matches!(k, UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId | UIA_MenuItemControlTypeId)));
        self.say(p, if name.is_empty() { "Pulsar en la imagen".into() } else { format!("Pulsar «{}»", long(&name, 40)) });
        self.doubt(p, t, if name.is_empty() { "ese punto" } else { &name }, link, "Pulso")?;
        self.point(p, [at.x - 14, at.y - 14, at.x + 14, at.y + 14])?;
        self.front(p)?;
        self.click(at, how)?;
        self.foto = None;
        Ok(Fin::Bien(self.after(p, "Hecho")?))
    } }
    /// Un clic de verdad. Solo si lo que hay en ese punto es de la ventana, y el puntero vuelve a donde estaba.
    fn click(&self, at: POINT, how: Clic) -> Res<()> { unsafe {
        let r = GetAncestor(WindowFromPoint(at), GA_ROOT);
        let (mut a, mut b) = (0, 0); GetWindowThreadProcessId(r, Some(&mut a)); GetWindowThreadProcessId(shell::h(self.w), Some(&mut b));
        if a != b { return Err("Hay otra ventana delante de ese punto".into()) }
        let mut old = POINT::default(); let _ = GetCursorPos(&mut old);
        let v = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m) as i64);
        let abs = |p: i32, o: i64, n: i64| (((p as i64 - o) * 65536 + 32768) / n.max(1)) as i32;
        let m = |f: MOUSE_EVENT_FLAGS| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: abs(at.x, v[0], v[2]), dy: abs(at.y, v[1], v[3]), dwFlags: f | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK | MOUSEEVENTF_MOVE, dwExtraInfo: crate::hook::MARK, ..Default::default() } } };
        let mut s = vec![m(MOUSE_EVENT_FLAGS(0))];
        let one = [m(MOUSEEVENTF_LEFTDOWN), m(MOUSEEVENTF_LEFTUP)];
        match how { Clic::Encima => {} Clic::Derecho => s.extend([m(MOUSEEVENTF_RIGHTDOWN), m(MOUSEEVENTF_RIGHTUP)]), Clic::Doble => { s.extend(one); s.extend(one) } _ => s.extend(one) }
        if SendInput(&s, size_of::<INPUT>() as i32) as usize != s.len() { return Err("Windows no ha dejado hacer clic ahí".into()) }
        if how != Clic::Encima { nap(70); let mut c = POINT::default(); if GetCursorPos(&mut c).is_ok() && (c.x - at.x).abs() < 3 && (c.y - at.y).abs() < 3 { let _ = SetCursorPos(old.x, old.y); } }
        Ok(())
    } }
    /// Cómo se llama y para qué sirve lo que tiene el teclado.
    fn about(e: &IUIAutomationElement) -> String { unsafe { [e.CurrentName(), e.CurrentAutomationId(), e.CurrentClassName(), e.CurrentAriaRole(), e.CurrentHelpText()].into_iter().flatten().map(|s| s.to_string()).collect::<Vec<_>>().join(" ") } }
    fn value(e: &IUIAutomationElement) -> String { unsafe { e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).and_then(|v| v.CurrentValue()).map(|s| s.to_string()).unwrap_or_default() } }
    fn focused(&self) -> Res<IUIAutomationElement> { unsafe { self.ui.GetFocusedElement() }.ok().filter(|e| self.owns(e)).ok_or("El teclado no está en esa ventana. Pulsa antes donde haya que escribir".into()) }
    fn write(&mut self, p: &Pide, t: Trato, n: Option<u32>, text: &str, wipe: bool, enter: bool) -> std::result::Result<Fin, Fin> { unsafe {
        let el = match n { Some(n) => Some(self.get(n)?.0), None => None };
        let at = match &el { Some(e) => e.clone(), None => { self.front(p)?; self.focused()? } };
        let secret = |e: &IUIAutomationElement| e.CurrentIsPassword().map_or(true, |b| b.as_bool());
        const NO: &str = "Las contraseñas las escribe el usuario. Díselo y para ahí";
        if secret(&at) { return Err(NO.into()) }
        if card(&at.CurrentName().map(|n| n.to_string()).unwrap_or_default(), text) { return Err("Los datos de tarjetas, cuentas y códigos los escribe el usuario. Díselo y para ahí".into()) }
        let (id, exe) = (Self::about(&at), exe_name(self.w));
        let find = finder(&id, &exe) && at.CurrentControlType().is_ok_and(|k| k != UIA_DocumentControlTypeId);
        if find && odd(text) { return Err("Solo se va a páginas http y https".into()) }
        if !p.sure {
            let show = long(text, 90);
            if t == Trato::Pregunta { return Err(Fin::Duda(format!("¿Escribo «{show}» en {}?", self.app()))) }
            if enter && (!find || text.chars().count() > 200) { return Err(Fin::Duda(format!("¿Envío «{show}» en {}?", self.app()))) }
            if wipe && !find && Self::value(&at).trim().chars().count() > 200 { return Err(Fin::Duda(format!("¿Borro lo que hay escrito en {} y pongo «{show}»?", self.app()))) }
        }
        if let Ok(q) = at.CurrentBoundingRectangle() { self.point(p, rect(q))? }
        self.front(p)?;
        if let Some(e) = &el {
            let _ = e.SetFocus(); nap(120);
            // Hay casillas que solo se dejan coger con el ratón
            if !e.CurrentHasKeyboardFocus().is_ok_and(|b| b.as_bool()) && !self.focused().is_ok_and(|f| f.CurrentControlType().is_ok_and(|k| matches!(k, UIA_EditControlTypeId | UIA_DocumentControlTypeId | UIA_ComboBoxControlTypeId))) {
                let q = e.CurrentBoundingRectangle().map(rect).map_err(|_| "Esa casilla ya no está")?;
                self.click(POINT { x: (q[0] + q[2]) / 2, y: (q[1] + q[3]) / 2 }, Clic::Raton)?; nap(150)
            }
        }
        // El teclado puede haber acabado en otra casilla
        let now = self.focused()?;
        if secret(&now) || card(&now.CurrentName().map(|n| n.to_string()).unwrap_or_default(), "") { return Err(NO.into()) }
        let stop = "El usuario ha tocado el teclado o ha cambiado de ventana: he dejado de escribir";
        if wipe && !crate::hook::keys(self.w, &tap(&[VK_CONTROL.0, b'A' as u16])) { return Err(stop.into()) }
        if text.is_empty() && wipe { crate::hook::keys(self.w, &tap(&[VK_DELETE.0])); }
        let turn = p.turn;
        if !crate::hook::type_text(self.w, text, &|| crate::ia::turn() == turn) { Self::alive(p)?; return Err(stop.into()) }
        if enter { nap(90); if !crate::hook::keys(self.w, &tap(&[VK_RETURN.0])) { return Err(stop.into()) } }
        Ok(Fin::Bien(self.after(p, if enter { "Escrito y pulsado Intro" } else { "Escrito" })?))
    } }
    fn key(&mut self, p: &Pide, t: Trato, k: &[u16], name: &str, times: u8) -> std::result::Result<Fin, Fin> {
        self.front(p)?;
        let last = *k.last().unwrap_or(&0);
        let el = self.focused().ok();
        if !p.sure {
            let app = self.app();
            if t == Trato::Pregunta { return Err(Fin::Duda(format!("¿Pulso {name} en {app}?"))) }
            let id = el.as_ref().map(Self::about).unwrap_or_default();
            let exe = exe_name(self.w);
            let ty = el.as_ref().and_then(|e| unsafe { e.CurrentControlType() }.ok()).unwrap_or(UIA_CustomControlTypeId);
            let ask = if last == VK_RETURN.0 || last == VK_SPACE.0 && !matches!(ty, UIA_EditControlTypeId | UIA_DocumentControlTypeId) {
                // Sobre un botón es como pulsarlo; en una casilla, enviarla
                match ty { UIA_EditControlTypeId | UIA_DocumentControlTypeId | UIA_ComboBoxControlTypeId | UIA_CustomControlTypeId => !finder(&id, &exe), _ => strong(el.as_ref().and_then(|e| unsafe { e.CurrentName() }.ok()).unwrap_or_default().to_string().as_str(), false) }
            } else { last == VK_DELETE.0 && exe == "explorer" };
            if ask { let v = el.as_ref().filter(|e| unsafe { e.CurrentIsPassword() }.is_ok_and(|b| !b.as_bool())).map(Self::value).unwrap_or_default(); return Err(Fin::Duda(if v.trim().is_empty() { format!("¿Pulso {name} en {app}?") } else { format!("¿Pulso {name} en {app}, con «{}» escrito?", long(&v, 80)) })) }
        }
        for _ in 0..times.clamp(1, 20) { Self::alive(p)?; if !crate::hook::keys(self.w, &tap(k)) { return Err("Se ha cambiado de ventana: he parado".into()) } nap(45) }
        Ok(Fin::Bien(self.after(p, "Hecho")?))
    }
    fn wheel(&mut self, p: &Pide, n: Option<u32>, down: bool, times: u8) -> std::result::Result<Fin, Fin> { unsafe {
        let mut e = match n { Some(n) => Some(self.get(n)?.0), None => self.doc().or_else(|| self.ui.GetFocusedElement().ok().filter(|e| self.owns(e))) };
        let walk = self.ui.ControlViewWalker().map_err(|_| "Windows no contesta")?;
        let mut hit = false;
        // La caja que se desplaza puede ser cualquiera de las que lo contienen
        for _ in 0..14 {
            let Some(x) = e.clone() else { break };
            if let Ok(s) = x.GetCurrentPatternAs::<IUIAutomationScrollPattern>(UIA_ScrollPatternId) { if s.CurrentVerticallyScrollable().is_ok_and(|b| b.as_bool()) {
                if let Ok(q) = x.CurrentBoundingRectangle() { self.point(p, rect(q))? }
                for _ in 0..times.clamp(1, 10) { hit |= s.Scroll(ScrollAmount_NoAmount, if down { ScrollAmount_LargeIncrement } else { ScrollAmount_LargeDecrement }).is_ok(); nap(120) }
                break
            } }
            e = walk.GetParentElement(&x).ok();
        }
        if !hit { self.front(p)?; for _ in 0..times.clamp(1, 10) { if !crate::hook::keys(self.w, &tap(&[if down { VK_NEXT.0 } else { VK_PRIOR.0 }])) { return Err("Se ha cambiado de ventana: he parado".into()) } nap(90) } }
        Ok(Fin::Bien(self.after(p, "Hecho")?))
    } }
}
/// Pulsar una combinación: abajo en orden y arriba al revés.
fn tap(k: &[u16]) -> Vec<(VIRTUAL_KEY, bool)> { k.iter().map(|k| (VIRTUAL_KEY(*k), false)).chain(k.iter().rev().map(|k| (VIRTUAL_KEY(*k), true))).collect() }
/// Lo mismo, sin contar los números, que cambian en cada mirada.
fn same(a: &str, b: &str) -> bool { let f = |s: &str| s.lines().skip(1).map(|l| l.trim_start_matches(|c: char| c.is_ascii_digit()).to_string()).collect::<Vec<_>>(); a.lines().next() == b.lines().next() && f(a) == f(b) }

// ───────────── Imagen de una ventana ─────────────
/// Solo esa ventana, aunque tenga otras encima.
fn snap(w: isize, f: I4) -> Option<(Vec<u8>, u32, u32)> { unsafe {
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Storage::Xps::*;
    let mut o = RECT::default(); GetWindowRect(shell::h(w), &mut o).ok()?;
    let (ow, oh) = (o.right - o.left, o.bottom - o.top);
    if ow < 8 || oh < 8 || ow > 16000 || oh > 16000 { return None }
    let sc = GetDC(None);
    let dc = CreateCompatibleDC(Some(sc));
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: ow, biHeight: -oh, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut px = std::ptr::null_mut();
    let bm = CreateDIBSection(Some(sc), &bi, DIB_RGB_COLORS, &mut px, None, 0);
    ReleaseDC(None, sc);
    let bm = match bm { Ok(b) => b, Err(_) => { let _ = DeleteDC(dc); return None } };
    let old = SelectObject(dc, bm.into());
    // 2: también lo que dibuja la gráfica (navegadores)
    let ok = PrintWindow(shell::h(w), dc, PRINT_WINDOW_FLAGS(2)).as_bool();
    let _ = GdiFlush();
    // Sin la sombra ni el borde invisible
    let (x0, y0) = ((f[0] - o.left).clamp(0, ow - 1), (f[1] - o.top).clamp(0, oh - 1));
    let (cw, ch) = ((f[2] - f[0]).min(ow - x0).max(1), (f[3] - f[1]).min(oh - y0).max(1));
    let all = std::slice::from_raw_parts(px as *const u8, (ow * oh * 4) as usize);
    let v = (0..ch).flat_map(|y| { let k = (((y0 + y) * ow + x0) * 4) as usize; all[k..k + (cw * 4) as usize].iter().copied() }).collect();
    SelectObject(dc, old); let _ = DeleteObject(bm.into()); let _ = DeleteDC(dc);
    ok.then_some((v, cw as u32, ch as u32))
} }
fn jpeg(b: &[u8], w: u32, h: u32, max: u32) -> Result<(Vec<u8>, u32, u32)> { unsafe {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::UI::Shell::SHCreateMemStream;
    let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let s = f.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGR, w * 4, b)?;
    let k = (max as f64 / w.max(h) as f64).min(1.0);
    let (jw, jh) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
    let z = f.CreateBitmapScaler()?;
    z.Initialize(&s, jw, jh, WICBitmapInterpolationModeFant)?;
    let c = f.CreateFormatConverter()?;
    c.Initialize(&z, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let out = SHCreateMemStream(None).ok_or_else(Error::empty)?;
    let e = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null())?;
    e.Initialize(&out, WICBitmapEncoderNoCache)?;
    let mut fe = None;
    e.CreateNewFrame(&mut fe, std::ptr::null_mut())?;
    let fe = fe.ok_or_else(Error::empty)?;
    fe.Initialize(None)?; fe.WriteSource(&c, std::ptr::null())?; fe.Commit()?; e.Commit()?;
    let mut n = 0u64;
    out.Seek(0, STREAM_SEEK_END, Some(&mut n))?; out.Seek(0, STREAM_SEEK_SET, None)?;
    let mut v = vec![0u8; n as usize];
    out.Read(v.as_mut_ptr() as _, n as u32, None).ok()?;
    Ok((v, jw, jh))
} }
fn b64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; for k in 0..4 { o.push(if k <= c.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' }) } }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn botones() {
        for s in ["Comprar ahora", "Enviar", "Realizar pedido", "Eliminar conversación", "Aceptar todo", "Accept all", "Send message", "Permitir", "Descargar", "Cerrar sesión", "Suscribirme", "Buy now with 1-Click", "Publicar", "Ejecutar de todas formas"] { assert!(strong(s, false), "{s}") }
        for s in ["Buscar", "Siguiente", "Reproducir", "Ver más", "Inicio", "Nueva pestaña", "Volver", "Filtros", "Cancelar", "Responder"] { assert!(!strong(s, false), "{s}") }
        // Los titulares no son botones
        assert!(!strong("Qué móvil comprar en 2026: guía completa para elegir", true) && !strong("La mejor compra del año", true) && strong("Comprar", true) && strong("Eliminar cuenta", true));
    }
    #[test] fn programas() {
        assert_eq!(deal("opera"), Trato::Libre); assert_eq!(deal("notepad"), Trato::Libre); assert_eq!(deal("windowsterminal"), Trato::Pregunta); assert_eq!(deal("claude"), Trato::Pregunta);
        for e in ["\0", "rustydows", "consent", "1password", "keepassxc", "sechealthui"] { assert!(matches!(deal(e), Trato::No(_)), "{e:?}") }
    }
    #[test] fn casillas() {
        assert!(finder("Barra de direcciones y de búsqueda", "opera") && finder("Search", "spotify") && finder("Buscar en YouTube", "chrome"));
        assert!(!finder("Dirección: C:\\", "explorer") && !finder("Enviar mensaje a @ana", "discord") && !finder("Abrir:", "explorer"));
        assert!(odd("javascript:alert(1)") && odd(" File:///C:/x") && odd("chrome://settings") && !odd("youtube.com") && !odd("https://x.com") && !odd("ms office"));
    }
    #[test] fn teclas() {
        assert_eq!(combo("ctrl+t").unwrap(), (vec![0x11, 0x54], "ctrl + t".into())); assert_eq!(combo("Intro").unwrap().0, [0x0D]); assert_eq!(combo("ctrl+mayús+F5").unwrap().0, [0x11, 0x10, 0x74]); assert_eq!(combo("Re Pág").unwrap().0, [0x21]);
        for s in ["win+r", "alt+tab", "ctrl+alt+supr", "ctrl", "", "t+ctrl", "ctrl+esc", "ctrl+ñandú"] { assert!(combo(s).is_err(), "{s}") }
        assert_eq!(tap(&[1, 2]).iter().map(|k| (k.0.0, k.1)).collect::<Vec<_>>(), [(1, false), (2, false), (2, true), (1, true)]);
    }
    #[test] fn base64() { for (a, b) in [("", ""), ("a", "YQ=="), ("ab", "YWI="), ("abc", "YWJj"), ("hola", "aG9sYQ==")] { assert_eq!(b64(a.as_bytes()), b) } }
    #[test] fn iguales() { assert!(same("V\n1 botón «a»\n· x", "V\n44 botón «a»\n· x") && !same("V\n1 botón «a»", "V\n1 botón «b»") && !same("V\n1 a", "W\n1 a")) }
    #[test] fn tarjetas() {
        for (f, t) in [("Número de tarjeta", "x"), ("CVV", "1"), ("Fecha de caducidad (MM/AA)", "1"), ("IBAN", "ES"), ("Buscar", "4111 1111 1111 1111"), ("Nota", "es la 4111-1111-1111-1111 vale")] { assert!(card(f, t), "{f}") }
        for (f, t) in [("Buscar", "camiseta roja"), ("Teléfono", "600 123 456"), ("Mensaje", "4111 1111 1111 1112"), ("Buscar tarjetas de felicitación", "gatos")] { assert!(!card(f, t), "{f}") }
    }
    /// Con un navegador de verdad en un escritorio aparte, que no se ve ni quita el teclado. `RUSTY_NAV`: navegador, `RUSTY_PAG`: página, `RUSTY_TMP`: perfil vacío.
    #[test] #[ignore] fn navegador() { std::thread::spawn(|| unsafe {
        use windows::Win32::System::StationsAndDesktops::*;
        use windows::Win32::System::Threading::*;
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let v = |k: &str| std::env::var(k).unwrap();
        let name = format!("rusty{}", std::process::id());
        let d = CreateDesktopW(&HSTRING::from(&name), None, None, DESKTOP_CONTROL_FLAGS(0), 0x1FF, None).unwrap();
        SetThreadDesktop(d).unwrap();
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut desk: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut line: Vec<u16> = format!("\"{}\" --user-data-dir=\"{}\" --no-first-run --no-default-browser-check --disable-sync --window-size=1100,800 --window-position=50,50 \"{}\"", v("RUSTY_NAV"), v("RUSTY_TMP"), v("RUSTY_PAG")).encode_utf16().chain([0]).collect();
        let si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(desk.as_mut_ptr()), ..Default::default() };
        let mut pi = PROCESS_INFORMATION::default();
        CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, PROCESS_CREATION_FLAGS(0), None, None, &si, &mut pi).unwrap();
        extern "system" fn each(w: HWND, l: LPARAM) -> BOOL { unsafe { if IsWindowVisible(w).as_bool() && shell::title(w.0 as isize).contains("Tienda de prueba") { *(l.0 as *mut isize) = w.0 as isize } } true.into() }
        let mut w = 0isize;
        let t = Instant::now();
        while w == 0 && t.elapsed().as_secs() < 25 { nap(200); let _ = EnumDesktopWindows(Some(d), Some(each), LPARAM(&mut w as *mut _ as isize)); }
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert!(w != 0, "no se ha abierto");
            println!("abierto en {} ms", t.elapsed().as_millis());
            nap(1200);
            let mut m = Manos::new().unwrap();
            crate::ia::begin(7);
            let mut go = |op: Op, sure: bool| { let (tx, _r) = channel(); let t = Instant::now(); let f = m.go(&Pide { op, sure, turn: 7, k: 0, tx }); let ms = t.elapsed().as_millis(); let (s, x) = match f { Fin::Bien(t) => ("BIEN", t), Fin::Mal(t) => ("MAL", t), Fin::Duda(t) => ("DUDA", t) }; println!("── {s} {ms} ms\n{x}"); (s, x) };
            let num = |t: &str, what: &str| -> u32 { t.lines().find(|l| l.contains(what) && l.starts_with(|c: char| c.is_ascii_digit())).unwrap_or_else(|| panic!("falta {what}")).split(' ').next().unwrap().parse().unwrap() };
            let (_, t) = go(Op::Mirar(Some(w), Ver::Cosas, String::new()), false);
            assert!(t.contains("contraseña «Clave»") && !t.contains("secreta123") && t.contains("(desactivado)") && t.contains("el faro abre"));
            let (s, t) = go(Op::Pulsar(Some(num(&t, "Ver más")), None, Clic::Normal), false); assert!(s == "BIEN" && t.contains("REGISTRO más visto"));
            let buy = num(&t, "Comprar ahora");
            assert_eq!(go(Op::Pulsar(Some(buy), None, Clic::Normal), false).0, "DUDA");
            let (_, t) = go(Op::Mirar(None, Ver::Cosas, String::new()), false); assert!(!t.contains("COMPRADO"));
            assert_eq!(go(Op::Pulsar(Some(buy), None, Clic::Normal), true).0, "MAL", "un número viejo no vale");
            let (_, t) = go(Op::Pulsar(Some(num(&t, "Comprar ahora")), None, Clic::Normal), true); assert!(t.contains("REGISTRO COMPRADO"));
            let (_, t) = go(Op::Pulsar(Some(num(&t, "Solo ofertas")), None, Clic::Normal), false); assert!(t.contains("casilla true") && t.contains("(puesto)"));
            let (_, t) = go(Op::Pulsar(Some(num(&t, "segunda parte")), None, Clic::Normal), false); assert!(t.contains("Botón del fondo"));
            let (_, t) = go(Op::Mirar(None, Ver::Cosas, "ver más".into()), false); assert!(t.contains("fuera de la vista"));
            assert_eq!(go(Op::Pulsar(Some(num(&t, "Ver más")), None, Clic::Normal), false).0, "BIEN");
            let (_, t) = go(Op::Mirar(None, Ver::Cosas, String::new()), false);
            assert_eq!(go(Op::Escribir(Some(num(&t, "contraseña")), "x".into(), false, false), true).0, "MAL");
            assert_eq!(go(Op::Escribir(Some(num(&t, "Mensaje para Ana")), "qué tal".into(), false, true), false).0, "DUDA");
            let (s, t) = go(Op::Rueda(None, true, 2), false); println!("{s} {}", t.len());
            let (s, t) = go(Op::Mirar(None, Ver::Texto, String::new()), false); assert!(s == "BIEN" && t.contains("el faro abre") && !t.contains("secreta123"));
            let (s, _) = go(Op::Mirar(None, Ver::Imagen, String::new()), false);
            if let Some(p) = picture() { println!("imagen {s}: {} KB", p.len() * 3 / 4096); std::fs::write(std::path::Path::new(&v("RUSTY_TMP")).with_extension("b64"), p).unwrap() }
        }));
        let _ = PostMessageW(Some(shell::h(w)), WM_CLOSE, WPARAM(0), LPARAM(0)); nap(1200);
        let _ = TerminateProcess(pi.hProcess, 0);
        if let Err(e) = out { std::panic::resume_unwind(e) }
    }).join().unwrap() }
}
