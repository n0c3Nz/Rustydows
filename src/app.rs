//! Une todo: una ventana por monitor, entrada, acciones y mensajes de los hilos.
use crate::prepara;
use crate::{alterna, burbuja, encargos, panels, rutinas};
use crate::audio::Audio;
use crate::bus::*;
use crate::gfx::*;
use crate::state::*;
use crate::ui::*;
use crate::fx::{self, Act, Fx, Shots, Trail};
use crate::glass::Glass;
use crate::melt::Melt;
use crate::walls::{Gallery, Remote};
use crate::overlay::Overlay;
use crate::busca;
use crate::actualiza::Step;
use crate::goxlr;
use crate::menu::{self, Do};
use crate::modos;
use crate::musica;
use crate::porta;
use crate::ordenes::{self, Orden};
use crate::prof::span;
use crate::centro::{Center, Face};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use crate::zones::{self, Dir, I4};
use crate::{actualiza, directo, discord, gesto, habla, ia, oreja, hook, llamada, voz, uso, media, notif, shell, sysinfo, taskbar, tray};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const T_TICK: usize = 1;
pub const T_LEVEL: usize = 2;
pub const T_BLINK: usize = 3;
pub const T_WIN: usize = 4;
pub const T_DRAG: usize = 5;
pub const T_EDGE: usize = 6;
const T_HOLD: usize = 7;
const T_OUT: usize = 8;
const T_VOZ: usize = 9;
const T_FULL: usize = 10;
const T_ALT: usize = 11;
const T_DIR: usize = 12;
const T_ESPERA: usize = 13;
const T_GUIA: usize = 14;
const PREPARADO: &str = "\n\n[Preparado] Va a hablar. Contesta «Listo».";
/// Lo que tarda la barra en irse sobre un juego.
const LEAVE: f64 = 0.15;

/// Una conversación: lo que se va entendiendo, por frases, y lo que está haciendo Claude.
struct Directo {
    /// La frase de ahora, y todo lo que ha escrito el dictado: `base` es dónde empieza la frase.
    v: directo::Vivo, full: Vec<String>, base: usize,
    /// Cuándo llegó la última palabra y cuándo acabó lo último que se hizo.
    at: Instant, idle: Instant, voc: habla::Voc, end: bool, todo: std::collections::VecDeque<directo::Toca>,
    /// Las últimas apps que se abrieron y las ventanas que ya tenían, por si se corrige.
    was: Vec<(habla::Quien, Vec<isize>)>,
    /// Claude está con algo ya decidido. `spec`: se le ha mandado la frase a medias, por adelantar, y aún puede cambiar.
    busy: bool, spec: bool,
    /// Lo decidido ya es la frase entera: no hay que esperar a que se calle para lo que no tiene arreglo.
    closed: bool,
    /// Le ha frenado una corrección, y lo que quedó a medias. `off`: lo mandó parar sin más, y no hay que retomarlo.
    brake: bool, left: Vec<String>, off: bool,
    /// Lo que se le ha mandado de esta frase y cuándo.
    sent: String, sent_at: Option<Instant>, told: bool, did: Vec<String>,
    /// Lo que ha pedido y aún no se hace, porque la persona podría seguir hablando.
    held: std::collections::VecDeque<(String, serde_json::Value, ia::Reply)>,
    /// Su respuesta, que se enseña con las mismas condiciones.
    eco: Option<String>,
    /// Claude está usando el ratón, el teclado o una página: abrir otra cosa se lo quitaría de delante.
    hands: bool,
    /// Veces que se ha oído hablar sin que el dictado escriba nada.
    lost: u32,
    /// Lo que hay en la ventana de delante, mirado al empezar la frase. No sale de aquí si lo que se pide no va de eso.
    view: Option<(Instant, std::sync::mpsc::Receiver<String>)>, seen: String,
    /// Lo último que ha hecho la barra en la ventana de delante: petición, paso y qué se dijo, por si no sale.
    gest: Option<(u32, usize, String)>,
    /// Los ayudantes que se adelantan: el número de la frase, el último trozo que se les ha pasado, lo que proponen y lo que ya se ha hecho en esta frase, cómo se cuenta y si ha sido por ellos. Y de lo anterior, lo último que se dijo y se hizo.
    frase: u32, draft: String, drafts: u32, ideas: Vec<crate::carril::Idea>, gone: Vec<(ia::Haz, String, bool)>, before: Vec<String>, hizo: Vec<String>,
    /// Laya: lo último que se le ha dado a leer, lo que ha entendido y si ya ha hecho algo en esta frase.
    leido: String, entiende: Option<(String, usize)>, sola: bool,
}
const MORE: &str = "No se ha hecho: el usuario ha dicho más. Lo tienes en el mensaje siguiente";
const FRENO: &str = "No se ha hecho: el usuario te ha frenado para corregirte. Lee su mensaje siguiente";
/// Lo que se espera a que diga algo más antes de cerrar el micro. En una llamada, menos: mientras tanto no le oyen.
const SIGO: f32 = 12.0;
const SIGO_LLAMADA: f32 = 6.0;
impl Directo {
    fn new(voc: habla::Voc, busy: bool) -> Directo { Directo { v: Default::default(), full: vec![], base: 0, at: Instant::now(), idle: Instant::now(), voc, end: false, todo: Default::default(), was: vec![], busy, spec: false, closed: busy, brake: false, left: vec![], off: false, sent: String::new(), sent_at: None, told: false, did: vec![], held: Default::default(), eco: None, hands: busy, lost: 0, view: None, seen: String::new(), gest: None, frase: crate::carril::frase(), draft: String::new(), drafts: 0, ideas: vec![], gone: vec![], before: vec![], hizo: vec![], leido: String::new(), entiende: None, sola: false } }
    /// Mira la ventana de delante mientras se habla: si hace falta, Claude ya la tiene y se ahorra una vuelta entera.
    fn look(&mut self, turn: u32) {
        if !crate::manos::on() || self.busy { return }
        let (tx, rx) = std::sync::mpsc::channel();
        self.view = Some((Instant::now(), rx));
        std::thread::spawn(move || { let _ = tx.send(crate::manos::peek(turn)); });
    }
    /// Ha seguido hablando: lo que se había pedido para menos palabras ya no vale.
    fn more(&mut self, why: &str) { self.eco = None; for (_, _, tx) in self.held.drain(..) { let _ = tx.send((true, why.into())); } }
    /// Llega el texto entero otra vez. Devuelve si ha cambiado algo de la frase de ahora.
    fn hear(&mut self, t: &str) -> bool {
        let new: Vec<String> = t.split_whitespace().map(String::from).collect();
        self.base = directo::remap(&self.full, &new, self.base).min(new.len());
        self.full = new;
        let was = directo::flat(&self.v.said());
        self.v.hear(&self.full[self.base..].join(" "));
        was != directo::flat(&self.v.said())
    }
    /// Lo primero de la frase ya está decidido: lo que siga es otra.
    fn cut(&mut self, k: usize) {
        let t = self.v.toks()[..k.min(self.v.toks().len())].join(" ");
        if !t.is_empty() { self.before.push(t); if self.before.len() > 3 { self.before.remove(0); } }
        self.frase = crate::carril::frase();
        self.draft.clear(); self.drafts = 0; self.ideas.clear(); self.gone.clear(); self.leido.clear(); self.entiende = None; self.sola = false;
        self.base = (self.base + k).min(self.full.len());
        self.v = self.v.next_one(&self.full[self.base..]);
        self.sent.clear(); self.spec = false; self.brake = false
    }
    fn quiet(&self) -> (u128, bool) { (self.at.elapsed().as_millis(), voz::CALLADO.load(Relaxed) >= 300) }
    /// Ha acabado la frase: se ha callado, o hace mucho que no sale ninguna palabra aunque haya ruido.
    fn done(&self) -> bool { let (q, hush) = self.quiet(); self.end || hush && q >= 480 || q >= 1500 }
    /// Se le mandó la frase a medias a Claude y al final la ha hecho entera la barra.
    fn sobra(&self) -> bool { self.spec && !self.busy && !self.v.claude && self.v.loose() == 0 && self.todo.is_empty() && self.left.is_empty() && (self.end || self.quiet().0 >= 1200) }
}
/// Se le ha mandado la frase tal y como está y lleva callado bastante más de lo que dura una pausa.
fn hushed(d: &Directo) -> bool { let (q, hush) = d.quiet(); d.spec && d.v.now() == d.sent && (hush && q >= 1200 || q >= 2200) }
fn up(t: &str) -> String { let t = t.trim(); t.chars().next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + &t[c.len_utf8()..]) }
/// No tiene que esperar a que se abra ni se coloque ninguna ventana.
fn alone(o: &Orden) -> bool { matches!(o, Orden::Volumen(_) | Orden::Silencio(_) | Orden::Sube(_) | Orden::VolApp(..) | Orden::Calla(..) | Orden::Suena(_) | Orden::Fondo(_) | Orden::Micro(_) | Orden::Sordo(_)) }

/// Salida de una barra sobre un juego: a la vista, yéndose (la mueve el compositor; aquí no se dibuja) o ya fuera.
#[derive(Clone, Copy, PartialEq)]
enum Out { No, Going, Gone }
pub struct BarWin { pub hwnd: HWND, surf: Surface, pub bar: Bar, pub k: f32, pub mon: RECT, pub hmon: HMONITOR, pub need: bool, tick: bool, live: bool, out: Out, /** Hay algo a pantalla completa delante. */ cover: bool, /** Llamada con el ratón en el borde, y desde cuándo está ahí o se ha ido. */ edge: bool, edge_t: Option<Instant>, rgn: Vec<[i32; 4]>, /** Escondida del todo: ni siquiera hay ventana que enseñar. */ away: bool, track: bool, thumbs: HashMap<isize, (isize, RECT, u8)>, glass: Option<Glass> }
impl BarWin {
    /// Cuánto le falta al ratón para llegar al borde de la barra.
    fn off(&self, p: POINT, top: bool) -> i32 { if top { p.y - self.mon.top } else { self.mon.bottom - 1 - p.y } }
    /// ¿Está el ratón en la franja de la barra?
    fn near(&self, p: POINT, top: bool) -> bool { p.x >= self.mon.left && p.x < self.mon.right && (0..((BAR + 2.0 * MARGIN + 12.0) * self.k) as i32).contains(&self.off(p, top)) }
}
fn spoty(exe: &str) -> bool { exe.to_lowercase().ends_with("\\spotify.exe") }
fn raise(w: HWND) { unsafe { let _ = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
/// Ventana ajena que se está arrastrando. `goal`: monitor, plantilla y zona donde caería ahora.
use crate::llano::Ven;
use crate::overlay::FULL;
const ALL: zones::F4 = [0.0, 0.0, 1.0, 1.0];
struct Moving { w: isize, place: shell::Before, from: I4, zoomed: bool, going: bool, goal: Option<(HMONITOR, usize, usize)> }
/// Cambio de aspecto en marcha. Por cada barra: el fundido y dos lienzos, el de antes y el de ahora.
struct Melting { old: Look, t0: Option<Instant>, style: u8, by: Vec<Option<(Melt, ID2D1Bitmap1, ID2D1Bitmap1)>> }
struct Press { b: usize, x: f32, y: f32, hit: Option<(R, A)>, isl: Option<(Isl, f32)>, moved: bool }

/// Lo que se explica antes de encender el modo libre.
pub const TURBO_AVISO: &str = "Claude irá más deprisa y hará lo que le pidas sin confirmarlo: enviar, publicar, instalar, ejecutar órdenes, cerrar apps o apagar el PC. Solo preguntará antes de pagar, de borrar sin vuelta atrás, de tocar claves o ajustes delicados, o si no se lo has pedido tú. Di «no» o pulsa Escape para frenarlo. ¿Lo enciendo?";
pub const YOLO_AVISO: &str = "Claude no te pedirá permiso para nada: tampoco para comprar, borrar sin vuelta atrás, instalar o cambiar el sistema. Si te oye mal, se equivoca o una página le engaña, lo hará igual y puede no tener arreglo. Di «no» o pulsa Escape para frenarlo. ¿Lo enciendo?";
pub const LIBRE_AVISO: &str = "Claude podrá ver la ventana que use, manejarla con el ratón y el teclado y ejecutar órdenes, con tus sesiones abiertas. Lo que vea va a Anthropic con tu cuenta. Antes de enviar, comprar, borrar o dar permisos preguntará, y Escape lo para todo. Vigílalo: una página puede intentar engañarle. ¿Lo enciendo?";

const HUSHED: &str = "callado.json";
pub struct App {
    pub main: HWND, pub inst: HINSTANCE, g: Gfx, pub st: State, a: Assets, pub bars: Vec<BarWin>, rx: Receiver<Msg>, audio: Option<Audio>,
    media: Sender<media::Cmd>, sys: Sender<sysinfo::Cmd>, notif: Sender<notif::Cmd>, icon: Sender<String>, asked: HashSet<String>,
    ids: HashMap<isize, shell::WinId>, press: Option<Press>, prev_fg: isize, last_frame: Instant, seen: HashSet<u32>, first_notifs: bool,
    dirty_cfg: bool, dirty_note: bool, prev_session: Vec<Placed>, ticks: u32, keep: bool, toast_id: u32, lvl_on: bool, quiet: bool, pub frames: u64,
    /// Órdenes que esperan a que acabe la anterior, desde cuándo se espera, y lo que se le puede decir a la barra ahora.
    queue: std::collections::VecDeque<Orden>, wait: Option<Instant>, /** Las veces seguidas que se le ha dicho a Claude que decida él. */ solo: u8, voc: Option<habla::Voc>, call_fast: bool, /** La barra está escribiendo en Discord: hasta entonces el panel no se cierra al perder el teclado. */ typing: Option<Instant>, hung: bool, /** Discord está callado solo mientras se le habla a la barra. */ hushed: bool,
    /// Claude: número de la petición, a quién contestar cuando estén las ventanas (y su paso) y los marcos encendidos.
    /** Lo que se está diciendo en directo. */ dir: Option<Directo>,
    /** Lo que había hecho la barra al cerrarse la conversación con Claude aún a lo suyo: petición, órdenes y frase. */ antes: (u32, Vec<(ia::Haz, String, bool)>, String),
    ia_n: u32, /** Escucha Claude, no el reconocedor de Windows. */ ear: bool, trust_asked: bool, /** Ya se le ha dicho que se oyen los altavoces. */ altos: bool, /** Está en marcha el reloj de la pantalla completa. */ guard: bool, ia_tx: Option<(ia::Reply, usize)>, halos: Vec<crate::overlay::Halo>, dedo: Option<crate::overlay::Dedo>, /** Lo que la IA está enseñando, por pantalla. */ guias: Vec<crate::guia::Guia>, /** Qué quería aprender. */ guia_ask: String, /** El botón del ratón estaba abajo. */ guia_btn: bool, /** Ha pulsado algo: cuándo mirarlo. */ guia_va: Option<(Instant, crate::guia::Toque)>,
    /// Ventanas que ocupan toda la pantalla: dónde están y qué tamaño tenían (en puntos), para devolvérselo al sacarlas.
    grown: HashMap<isize, (I4, [f32; 2])>,
    mv: Option<Moving>, ov: Option<Overlay>, before: shell::Before,
    /// Las plantillas que había antes de aplicar la última, para que deshacer también las recupere.
    was: Option<HashMap<String, usize>>, tray_menu: bool,
    shots: Shots, fxs: Vec<Fx>, spare: Option<fx::Layer>, trail: Option<Trail>, mute: HashMap<isize, Instant>, pace: u32, melt: Option<Melting>,
    wall: Option<Remote>, gallery: Option<Gallery>, shaders: Vec<(usize, Vec<u8>)>, compiling: bool,
    /// Buscador o chuleta, si están abiertos.
    mid: Option<Center>,
    /// El panel del GoXLR está a la vista.
    gx_on: bool,
    /// Alt + Tab: lo que se ve mientras se mantiene, si ya ha salido, y las ventanas de la última usada a la más antigua.
    alt: Option<alterna::Alterna>, alt_on: bool, /** La ventana anterior, para un toque rápido. */ alt_quick: Option<isize>, first: bool, recent: Vec<isize>,
    /// Efecto con la música en marcha, su último fotograma y a quién se está escuchando.
    music: bool, beat_at: Instant, heard: Option<String>,
    /// Burbujas de aviso, una por pantalla ocupada. El aviso que se le deja a Windows, y desde cuándo.
    burs: Vec<burbuja::Burbuja>, loud: Option<(u32, Instant)>, banned: bool,
    /// Rutinas que se ponen solas: cómo estaba todo hace un segundo, y cuál se puso, por qué y cuánto hace que ya no hay motivo.
    foto: Option<rutinas::Foto>, by: Option<(usize, rutinas::Porque, u8)>,
    enc_n: u32, /** Nota que abre el aviso que hay puesto. */ go_note: Option<std::path::PathBuf>,
}

fn epoch() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn boot_min() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60).saturating_sub(unsafe { GetTickCount64() } / 60000) }
fn now() -> Now { let t = unsafe { GetLocalTime() }; Now { date: Date::new(t.wYear as i32, t.wMonth as u8, t.wDay as u8), h: t.wHour as u8, min: t.wMinute as u8, s: t.wSecond as u8 } }

impl App {
    pub fn new(main: HWND, inst: HINSTANCE, keep: bool) -> Result<App> {
        let g = Gfx::new()?;
        let mut cfg: Cfg = load("ajustes.json").unwrap_or_default();
        for i in [Isl::Apps, Isl::Hub, Isl::Timer, Isl::Status, Isl::Clock] { if !cfg.order.contains(&i) { cfg.order.push(i) } }
        cfg.order.insert(cfg.call_pos.min(cfg.order.len()), Isl::Call);
        { let k = cfg.order.iter().position(|i| *i == Isl::Hub).map_or(0, |k| k + 1); cfg.order.insert(k, Isl::Enc) }
        let mut dirty = false;
        if cfg.pins.is_none() { cfg.pins = Some(shell::import_pins()); dirty = true }
        let mut st = State::new(cfg);
        st.uso = uso::Uso::load();
        st.now = now(); st.cal_day = st.now.date; st.cal_month = Date { d: 1, ..st.now.date };
        st.notes = load_notes();
        if let Some(n) = st.notes.first() { let t = n.text.clone(); st.note_ed.set(&t) }
        st.autostart = shell::autostart(None);
        hook::WIN_KEY.store(st.cfg.win_key, Relaxed);
        hook::PANELS.store(st.cfg.win_panels, Relaxed);
        hook::VOICE.store(st.cfg.voice, Relaxed);
        crate::manos::LIBRE.store(st.cfg.ia && st.cfg.ia_libre, Relaxed);
        crate::manos::TURBO.store(st.cfg.pide() > 0, Relaxed);
        crate::manos::YOLO.store(st.cfg.ia_yolo, Relaxed);
        crate::ollama::PIENSA.store(st.cfg.ia_piensa, Relaxed);
        st.ol_key = crate::ollama::key().is_some();
        hook::ALTTAB.store(st.cfg.alt < 3, Relaxed);
        let rx = init(main);
        let (mt, mr) = channel(); com_thread("musica", false, move || media::run(mr));
        let (s1, sr) = channel(); com_thread("sistema", false, move || sysinfo::run(sr));
        let (n1, nr) = channel(); com_thread("avisos", false, move || notif::run(nr));
        let (i1, ir) = channel::<String>(); com_thread("iconos", true, move || while let Ok(k) = ir.recv() { let p = shell::load_icon(&k); post(Msg::Icon(k, p)) });
        com_thread("indice", true, || { post(Msg::Apps(shell::all_apps())); std::thread::sleep(Duration::from_secs(3)); post(Msg::Files(shell::index_files())) });
        let audio = Audio::new().ok();
        if let Some(a) = &audio { (st.vol, st.mute) = a.get(); st.out_name = a.name.clone() }
        // La sesión anterior solo cuenta si el PC se reinició entre medias
        let prev = load::<(u64, Vec<Placed>)>("sesion.json").filter(|s| s.0.abs_diff(boot_min()) > 3).map(|s| s.1).unwrap_or_default();
        let mut app = App { main, inst, g, st, a: Assets::default(), bars: vec![], rx, audio, media: mt, sys: s1, notif: n1, icon: i1, asked: HashSet::new(), ids: HashMap::new(), press: None, prev_fg: 0, last_frame: Instant::now(), seen: HashSet::new(), first_notifs: true, dirty_cfg: dirty, dirty_note: false, prev_session: prev, ticks: 0, keep, toast_id: 0, lvl_on: false, quiet: false, frames: 0, queue: Default::default(), solo: 0, wait: None, voc: None, call_fast: false, typing: None, hushed: false, hung: false, dir: None, antes: Default::default(), ia_n: 0, ear: false, trust_asked: false, altos: false, guard: false, ia_tx: None, halos: vec![], dedo: None, guias: vec![], guia_ask: String::new(), guia_btn: false, guia_va: None, shots: Shots::default(), fxs: vec![], spare: None, trail: None, mute: HashMap::new(), pace: 1, mid: None, gx_on: false, music: false, beat_at: Instant::now(), heard: None, burs: vec![], loud: None, banned: false, foto: None, by: None, enc_n: 0, go_note: None, alt: None, alt_on: false, alt_quick: None, first: false, recent: vec![], grown: HashMap::new(), melt: None, wall: None, gallery: None, shaders: vec![], compiling: false, mv: None, ov: None, was: None, before: vec![], tray_menu: false };
        // Solo en compilaciones de desarrollo: un icono de bandeja de prueba, "hwnd,uid,mensaje"
        #[cfg(debug_assertions)]
        if let Ok(v) = std::env::var("RUSTY_BANDEJA") { let n: Vec<isize> = v.split(',').filter_map(|x| x.parse().ok()).collect(); if let [h, u, c] = n[..] { app.st.tray.push(TrayIcon { hwnd: h, uid: u as u32, cb: c as u32, tip: "Prueba".into(), icon: "campana".into(), ..Default::default() }) } }
        goxlr::send(goxlr::Cmd::Peek);
        // La copia de pruebas no toca el historial
        if !keep || (cfg!(debug_assertions) && std::env::var("RUSTY_PORTA").is_ok()) { porta::start(); unsafe { let _ = windows::Win32::System::DataExchange::AddClipboardFormatListener(main); } }
        // La copia de pruebas no mira las llamadas, salvo que se le diga cuál
        if !keep || (cfg!(debug_assertions) && std::env::var("RUSTY_LLAMADA").is_ok()) { llamada::start() }
        if !keep || (cfg!(debug_assertions) && std::env::var("RUSTY_DISCORD").is_ok()) { discord::start() }
        app.ear_sync();
        app.live_sync();
        app.refresh_windows();
        app.make_bars();
        app.snap();
        app.wall_sync();
        if !app.prev_session.is_empty() { app.toast(ToastKind::Resume, "", "", "¿Seguir donde lo dejaste?", "", 45) }
        // Recién actualizada: se dice, y se borra el instalador
        if !keep {
            let old = std::mem::replace(&mut app.st.cfg.ver, actualiza::VER.into());
            if old != actualiza::VER { app.dirty_cfg = true; actualiza::tidy(); if !old.is_empty() && app.st.toast.is_none() { app.toast(ToastKind::Info, "o_down", "Rustydows", &format!("Ya tienes la {}", actualiza::VER), "Tus ajustes siguen como estaban", 12) } }
        }
        unsafe { SetTimer(Some(main), T_TICK, 1000, None); }
        Ok(app)
    }

    // ── Ventanas de barra ──
    pub fn make_bars(&mut self) { unsafe {
        let book = self.books();
        for b in self.bars.drain(..) { if book { taskbar::release(b.hwnd) } let _ = DestroyWindow(b.hwnd); }
        unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m); BOOL(1) } }
        // Por encima de 165 Hz basta con dibujar en uno de cada dos refrescos
        let dc = GetDC(None); self.pace = if GetDeviceCaps(Some(dc), VREFRESH) > 165 { 2 } else { 1 }; ReleaseDC(None, dc);
        let mut ms: Vec<HMONITOR> = vec![];
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut ms as *mut _ as isize));
        for m in ms {
            let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(m, &mut i).as_bool() { continue }
            let main = i.dwFlags & 1 != 0;
            if !main && !self.st.cfg.all_monitors { continue }
            // Pruebas: solo en la pantalla secundaria
            #[cfg(debug_assertions)]
            if main && std::env::var("RUSTY_LATERAL").is_ok() { continue }
            let (mut dx, mut dy) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let k = dx as f32 / 96.0;
            let r = i.rcMonitor;
            let (mw, mh) = (r.right - r.left, r.bottom - r.top);
            let w = mw.min((1760.0 * k) as i32);
            let hh = mh.min((760.0 * k) as i32);
            let y = if self.st.cfg.top { r.top } else { r.bottom - hh };
            let Ok(hwnd) = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("RustydowsBar"), w!("Rustydows"), WS_POPUP, r.left + (mw - w) / 2, y, w, hh, None, None, Some(self.inst), None) else { continue };
            let Ok(surf) = Surface::new(&self.g, hwnd, w as u32, hh as u32, dx as f32) else { let _ = DestroyWindow(hwnd); continue };
            if self.books() { taskbar::reserve(hwnd, r, ((BAR + 2.0 * MARGIN) * k) as i32, self.st.cfg.top, true) }
            if main { let y = if self.st.cfg.top { r.top } else { r.bottom - (50.0 * k) as i32 }; tray::POS.store((((r.left + mw / 2) as u16 as u32) | ((y as u16 as u32) << 16)) as u32, Relaxed) }
            self.bars.push(BarWin { hwnd, surf, bar: Bar::new(w as f32 / k, hh as f32 / k), k, mon: r, hmon: m, need: true, tick: false, live: false, out: Out::No, cover: false, edge: false, edge_t: None, rgn: vec![], away: false, track: false, thumbs: HashMap::new(), glass: None });
            if main { let n = self.bars.len(); self.bars.swap(0, n - 1) }
        }
        self.skin();
        self.render();
        for b in &self.bars { let _ = ShowWindow(b.hwnd, SW_SHOWNOACTIVATE); }
    } }

    /// Si Windows ha olvidado la franja de alguna barra, se vuelve a pedir.
    fn rebook(&self) {
        for b in &self.bars { let h = ((BAR + 2.0 * MARGIN) * b.k) as i32; if !taskbar::booked(b.hmon, h, self.st.cfg.top) { taskbar::release(b.hwnd); taskbar::reserve(b.hwnd, b.mon, h, self.st.cfg.top, true) } }
    }
    /// ¿Reserva sitio en el escritorio? La copia de pruebas, solo si se le pide.
    fn books(&self) -> bool { !self.keep || (cfg!(debug_assertions) && std::env::var("RUSTY_RESERVA").is_ok()) }
    pub fn dirty(&mut self) { for b in &mut self.bars { b.need = true } for u in &mut self.burs { u.need = true } if let Some(c) = &mut self.mid { c.need = true } }
    pub fn animating(&self) -> bool { self.burs.iter().any(|u| u.need) || self.bars.iter().any(|b| b.out != Out::Going && (b.need || b.tick)) || self.mid.as_ref().is_some_and(|c| c.need) || (self.alt_on && self.alt.as_ref().is_some_and(|c| c.need)) || self.ov.as_ref().is_some_and(|o| o.need) || !self.halos.is_empty() || self.guias.iter().any(|u| u.need) || self.dedo.as_ref().is_some_and(|d| d.busy()) || self.melt.is_some() || !self.fxs.is_empty() || self.trail.as_ref().is_some_and(|t| t.busy()) }

    /// Aviso por el que hay que esperar si la gráfica sigue con la imagen anterior; con tope, por si nunca contesta.
    /// En plena animación no: ahí conviene dejar ya encargada la imagen siguiente, que si no salen la mitad.
    pub fn held(&self) -> Option<HANDLE> { (!self.g.gate.free() && (self.g.gate.late() || (!self.bars.iter().any(|b| b.live) && self.fxs.is_empty() && self.melt.is_none() && self.last_frame.elapsed().as_millis() < 400))).then(|| self.g.gate.bell()) }
    pub fn render(&mut self) {
        self.hubs();
        for b in &mut self.bars {
            if b.away && b.bar.up() { b.away = false; b.need = true; unsafe { let _ = ShowWindow(b.hwnd, SW_SHOWNA); } raise(b.hwnd) }
            if b.away { b.need = false; b.tick = false }
        }
        let dt = self.last_frame.elapsed().as_secs_f32().min(0.034);
        self.last_frame = Instant::now();
        let mut lost = false;
        let mut pace = if cfg!(debug_assertions) && std::env::var("RUSTY_RITMO").is_ok() { 1 } else { self.pace };
        // Cuánto lleva el cambio de aspecto; al acabar se retira el cristal si ya no hace falta
        let mp = self.melt.as_mut().map(|m| m.t0.get_or_insert_with(Instant::now).elapsed().as_secs_f32() / Melt::secs(m.style));
        if mp.is_some_and(|p| p >= 1.0) { self.melt = None; self.skin() }
        if let (Some(g), Some((b, _))) = (&mut self.gallery, self.bars.iter().enumerate().find_map(|(k, b)| b.bar.panel.map(|p| (k, p)))) { if self.bars[b].need { self.a.walls = g.draw(&self.st.cfg.wall) } }
        // Si lo que va encima se quedó sin sitio, esta vez pasa delante de las barras
        let first = std::mem::take(&mut self.first);
        for (n, b) in self.bars.iter_mut().enumerate().filter(|b| !first && b.1.out != Out::Going && (b.1.need || b.1.tick || self.melt.is_some())) {
            b.tick = false;
            // Solo se mueve el fondo de las islas: basta con su plano
            if !b.need && self.melt.is_none() {
                if let Some(p) = b.surf.back.as_ref().filter(|_| self.g.gate.free() || n > 0) { self.g.begin(&p.1, b.k * 96.0); let _p = span("fondo barra"); b.bar.draw_back(&self.g, &self.st.cfg); lost |= self.g.end().is_err() || p.0.show(0).is_err() }
                continue
            }
            b.bar.split = b.surf.back.is_some() && self.melt.is_none();
            // El primer fotograma tras un reposo no debe dar un salto; en plena animación, si la gráfica va justa, se recupera el tiempo
            let dt = b.bar.last.map_or(0.016, |l| l.elapsed().as_secs_f32().min(if b.live { 0.12 } else { dt.max(0.004) }));
            let snap = b.bar.snap;
            let dpi = b.k * 96.0;
            match self.melt.as_ref().and_then(|m| Some((m.old, m.by.get(n)?.as_ref()?))) {
                Some((old, (m, was, is))) => {
                    // La misma barra viva con los dos aspectos, y el frente entre medias
                    let p = mp.unwrap_or(1.0);
                    let new = self.st.cfg.look();
                    self.st.cfg.wear(old);
                    self.g.begin(was, dpi); b.bar.draw(&self.g, &self.st, &self.a, 0.0); lost |= self.g.end().is_err();
                    self.st.cfg.wear(new);
                    self.g.begin(is, dpi); b.bar.draw(&self.g, &self.st, &self.a, dt); lost |= self.g.end().is_err();
                    // La mezcla se hace en píxeles
                    self.g.begin(&b.surf.target, 96.0);
                    let _ = m.at(p);
                    m.mix(&self.g, 0.0, 0.0, was, Some(is));
                    for (q, rad, _) in &b.bar.panes { m.glow(&self.g, 0.0, 0.0, p, r(q.x * b.k, q.y * b.k, q.w * b.k, q.h * b.k), rad * b.k) }
                    b.need = true;
                }
                None => { let _p = span("dibujar"); self.g.begin(&b.surf.target, dpi); b.need = b.bar.draw(&self.g, &self.st, &self.a, dt) }
            }
            b.live = b.need;
            { let _p = span("cerrar"); lost |= self.g.end().is_err(); }
            if let (Some(p), true) = (&b.surf.back, b.bar.split) { self.g.begin(&p.1, dpi); b.bar.draw_back(&self.g, &self.st.cfg); lost |= self.g.end().is_err() || p.0.show(0).is_err() }
            let _p = span("presentar");
            lost |= b.surf.swap.show(pace).is_err();
            b.need |= b.surf.swap.missed() || b.surf.back.as_ref().is_some_and(|p| p.0.missed());
            if self.melt.is_some() { let _ = b.surf.set_back(&self.g, false); }
            // De vuelta tras un juego: se enseña cuando lo de antes ya no está en pantalla
            if b.out == Out::Gone && b.bar.up() { if snap { b.need = true } else { let _ = b.surf.come_back(); b.out = Out::No } }
            pace = 1;
            self.frames += 1;
            #[cfg(debug_assertions)]
            if std::env::var("RUSTY_CIERRE").is_ok() { eprintln!("F {n} {:.1} {:.1} {:.0} {}", unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } as f64, self.last_frame.elapsed().as_secs_f64() * 1000.0, b.bar.panes.iter().map(|p| p.0.h).fold(0.0f32, f32::max), b.need) }
            let rg: Vec<[i32; 4]> = b.bar.region.iter().map(|q| [((q.x * b.k) as i32).max(0), ((q.y * b.k) as i32).max(0), ((q.x + q.w) * b.k).ceil() as i32, ((q.y + q.h) * b.k).ceil() as i32]).collect();
            if rg != b.rgn { unsafe {
                let t = CreateRectRgn(0, 0, 0, 0);
                for q in &rg { let s = CreateRectRgn(q[0], q[1], q[2], q[3]); CombineRgn(Some(t), Some(t), Some(s), RGN_OR); let _ = DeleteObject(s.into()); }
                SetWindowRgn(b.hwnd, Some(t), false);
            } b.rgn = rg }
            if let Some(l) = &mut b.glass { if l.set(&b.bar.panes, b.k).is_err() { b.glass = None } }
            sync_thumbs(b);
            // Con un juego delante y ya fuera de la vista, la ventana se quita: así nada asoma ni estorba
            if b.cover && !b.need && !b.away && !b.bar.up() && b.out != Out::Going && b.bar.hide.v >= 69.5 && b.bar.only.v >= 69.5 { b.away = true; unsafe { let _ = ShowWindow(b.hwnd, SW_HIDE); } }
        }
        { let (g, st, a) = (&self.g, &self.st, &self.a); self.burs.retain_mut(|u| !u.need || match u.draw(g, st, a) { None => false, Some(ok) => { lost |= !ok; true } }) }
        if !self.halos.is_empty() { let (g, c) = (&self.g, ACCENTS[self.st.cfg.accent as usize % 8]); self.halos.retain_mut(|h| match h.draw(g, c) { None => false, Some(ok) => { lost |= !ok; true } }) }
        { let (g, c) = (&self.g, ACCENTS[self.st.cfg.accent as usize % 8]); for u in self.guias.iter_mut().filter(|u| u.need) { lost |= !u.draw(g, c) } }
        if self.dedo.as_ref().is_some_and(|d| d.busy()) { let (g, c) = (&self.g, ACCENTS[self.st.cfg.accent as usize % 8]); match self.dedo.as_mut().and_then(|d| d.draw(g, c)) { None => self.dedo = None, Some(ok) => lost |= !ok } }
        if let Some(o) = self.ov.as_mut().filter(|o| o.need) { lost |= !o.draw(&self.g, ACCENTS[self.st.cfg.accent as usize % 8]) }
        if let Some(c) = self.mid.as_mut().filter(|c| c.need) { { let t = Instant::now(); lost |= !c.render(&self.g, &self.st, &self.a); if cfg!(debug_assertions) && std::env::var("RUSTY_RITMO").is_ok() { eprintln!("centro {} us", t.elapsed().as_micros()) } } }
        if let Some(c) = self.alt.as_mut().filter(|c| self.alt_on && c.need) { match c.render(&self.g, &self.st, &self.a) { None => { self.alt = None; self.alt_on = false } Some(ok) => lost |= !ok } }
        self.first = !first && (self.mid.as_ref().is_some_and(|c| c.missed()) || self.alt.as_ref().is_some_and(|c| self.alt_on && c.missed()) || self.ov.as_ref().is_some_and(|c| c.missed()));
        #[cfg(debug_assertions)]
        self.map();
        let acc = self.fxcol();
        let mut n = 0;
        while n < self.fxs.len() { let (on, ok) = self.fxs[n].draw(&self.g, acc); lost |= !ok; if on { n += 1 } else { self.spare = self.fxs.remove(n).layer() } }
        if let Some(t) = &mut self.trail { if t.busy() { let (on, ok) = t.draw(&self.g, acc); lost |= !ok; if !on { self.trail = None } } }
        let want: Vec<String> = self.a.want.borrow_mut().drain(..).collect();
        for k in want { if self.asked.insert(k.clone()) { if k.starts_with(discord::PIC) { discord::pic(k) } else { let _ = self.icon.send(k); } } }
        if lost { self.alt = None; self.alt_on = false; self.mid = None; self.gallery = None; self.a.walls.clear(); self.ov = None; self.halos.clear(); self.burs.clear(); self.dedo = None; self.guias.clear(); self.melt = None; self.fxs.clear(); self.spare = None; self.trail = None; self.shots = Shots::default(); for b in &mut self.bars { b.glass = None } if let Ok(g) = Gfx::new() { self.g = g; self.a = Assets::default(); self.asked.clear(); self.make_bars() } }
    }

    // ── Estado que viene de fuera ──
    pub fn refresh_windows(&mut self) {
        self.st.apps = shell::build(self.st.cfg.pins.as_deref().unwrap_or(&[]), &self.st.apps, &mut self.ids, &self.st.all_apps);
        self.dirty();
    }

    pub fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Media(m) => {
                    let mut m = m;
                    if let Some(x) = &mut m { let l = format!("{}{}", shell::APPS, x.app); x.app = self.st.all_apps.iter().find(|e| e.launch.eq_ignore_ascii_case(&l)).map(|e| e.name.clone()).unwrap_or_else(|| x.app.trim_end_matches(".exe").split('!').next_back().unwrap_or("").to_string()) }
                    let same = match (&self.st.media, &m) { (Some(a), Some(b)) => a.title == b.title && a.artist == b.artist && a.playing == b.playing && a.shuffle == b.shuffle && a.repeat == b.repeat && (a.now_pos() - b.now_pos()).abs() < 1.5 && a.dur == b.dur, (None, None) => true, _ => false };
                    let play = m.as_ref().is_some_and(|m| m.playing);
                    if play != self.lvl_on { self.lvl_on = play; unsafe { if play { SetTimer(Some(self.main), T_LEVEL, 50, None); } else { let _ = KillTimer(Some(self.main), T_LEVEL); } } if !play { self.st.levels = [0.08; 4] } }
                    let new = play && self.st.media.as_ref().is_none_or(|o| !o.playing || m.as_ref().is_some_and(|n| n.app != o.app));
                    self.st.media = m;
                    if new { self.follow() }
                    if !same { self.dirty() }
                }
                Msg::Art(p) => { match p { Some((w, h, b)) => { self.st.art_col = media::art_color(w, h, &b); self.a.art = self.g.bitmap(w, h, &b) } None => { self.a.art = None; self.st.art_col = [0.30, 0.30, 0.36] } } self.dirty() }
                Msg::Sys(s) => { let vis = self.st.sys.online != s.online || self.st.sys.wifi != s.wifi || self.st.sys.bat != s.bat || self.open_panel().is_some(); self.st.sys = s; if vis { self.dirty() } }
                Msg::Vol(v, mu, mine) => { if (self.st.vol - v).abs() > 0.001 || self.st.mute != mu { self.st.vol = v; self.st.mute = mu; if !mine && !self.panel_is(&[P::Control, P::Music]) { self.osd(None, v, mu, false) } self.dirty() } }
                Msg::Encargo(id, ev) => self.charged(id, ev),
                Msg::Ollama(n, p, think) => if n == self.st.ol_n { if matches!(p, crate::ollama::Prueba::Bien(_)) && think != self.st.cfg.ia_piensa { self.st.cfg.ia_piensa = think; self.dirty_cfg = true; crate::ollama::PIENSA.store(think, Relaxed); if self.st.ollama() { self.ia_again() } } self.st.ol_test = p; self.dirty() },
                Msg::Listas(v) => { self.st.listas = v; self.dirty() }
                Msg::Learn(n, pages, list) => if let Some(m) = self.st.cfg.modos.iter_mut().find(|m| m.name == n) {
                    for (k, p) in pages { if let Some(a) = m.apps.get_mut(k).filter(|a| a.pages.is_empty()) { a.pages = vec![p] } }
                    if list.is_some() { m.lista = list }
                    let (i, m) = (m.icon, m.clone());
                    self.dirty_cfg = true;
                    if self.st.toast.as_ref().is_some_and(|t| t.app == "Rutinas") { self.toast(ToastKind::Info, &format!("modo{i}"), "Rutinas", &format!("Recordado: {}", m.name), &modos::summary(&self.st, &m), 6) }
                    self.dirty()
                },
                Msg::VolKey(d) => self.vol_key(d),
                Msg::MusVol(v, show) => {
                    self.st.mus_vol = Some(v);
                    if show && !self.panel_is(&[P::Music]) { let i = self.st.apps.iter().find(|a| spoty(&a.exe)).map(|a| a.icon.clone()).unwrap_or_else(|| "o_nota".into()); self.osd(Some(i), v, false, false) }
                    self.dirty()
                }
                Msg::Banner => { self.banner_sync(); let _ = self.notif.send(notif::Cmd::Look); }
                Msg::Icon(k, p) => { let b = p.and_then(|(w, h, b)| self.g.bitmap(w, h, &b)); self.a.icons.insert(k, b); self.dirty() }
                Msg::Apps(v) => { self.st.all_apps = v; self.refresh_windows() }
                Msg::Files(v) => { self.st.files = v; busca::refresh() }
                Msg::Found(n, v) => if n == self.st.found_seq && self.mid_is(Face::Find) { self.st.found = v; self.st.find(false); self.dirty() },
                Msg::Indexed => if self.mid_is(Face::Find) { if !self.st.search.text.trim().is_empty() && matches!(self.st.mode, 0 | 3) { self.st.found_seq = busca::ask(&crate::frases::plain(self.st.search.text.trim())) } self.dirty() },
                Msg::Notifs(v) => self.notifs(v),
                Msg::Tray(o) => self.tray_op(o),
                Msg::WinKey => { if self.panel_is(&[P::Launcher]) { self.close_panel(true) } else { let b = self.cursor_bar(); self.open_panel_on(b, P::Launcher) } }
                Msg::Hot(c) => self.hot(c),
                Msg::Busy(b) => { if b.is_none() { self.wait = None } self.st.busy = b; self.dirty(); self.next(); self.ia_done() }
                Msg::Ready(ws, how, here, lost) => self.ready(ws, how, here, lost),
                Msg::Talk(on) => self.talk(on),
                Msg::Voz(e) => self.voz(e),
                Msg::Ia(e) => self.ia(e),
                Msg::Spoti(r) => match r { Ok(t) => self.toast(ToastKind::Info, "o_nota", "Spotify", &t, "", 4), Err(e) => self.toast(ToastKind::Info, "o_nota", "Spotify", "No he podido ponerlo", &e, 7) },
                Msg::IaStop => if !self.guias.is_empty() && self.st.ia.as_ref().is_none_or(|c| c.end.is_some()) { self.guia_fuera() } else if self.st.ia.as_ref().is_some_and(|c| c.end.is_none()) { self.ia_stop() },
                Msg::Eco(e) => self.eco(e),
                Msg::Discord(e) => self.discord(e),
                Msg::Typed(ok) => self.typed(ok),
                Msg::Windows => unsafe { SetTimer(Some(self.main), T_WIN, 60, None); },
                Msg::Foreground(w) => self.foreground(w),
                Msg::Prep(p, e) => self.prep(p, e),
                Msg::Rel(r, asked) => {
                    let had = self.st.upd.rel.is_some();
                    match r {
                        Ok(Some(l)) => { self.st.upd.rel = Some(l); self.st.upd.step = Step::Found; self.st.upd.tell = !asked }
                        Ok(None) => { self.st.upd.rel = None; self.st.upd.step = Step::Latest }
                        // Si nadie lo ha pedido, no se molesta con un fallo de conexión
                        Err(e) => if asked { self.st.upd.step = if had { Step::Found } else { Step::Fail(e) } }
                    }
                    self.dirty();
                }
                Msg::Down(p) => { self.st.upd.step = Step::Down(p); self.dirty() }
                Msg::Got(r) => { self.upd_got(r); self.dirty() }
                Msg::Gx(n, x, ok) => {
                    if ok.is_some() { self.st.gx_note = ok }
                    if ok == Some(true) { self.st.gx_dirty = false }
                    // Una respuesta anterior a la última pulsación no debe deshacerla en pantalla
                    if n == self.st.gx_seq { if x.as_ref().map(|x| &x.profile) != self.st.gx.as_ref().map(|x| &x.profile) { self.st.gx_dirty = false } self.st.gx = x }
                    if ok.is_some() { if let Some(w) = self.st.gx_want.take() { if self.st.gx.as_ref().is_none_or(|x| x.profile != w) { self.toast(ToastKind::Info, "campana", "GoXLR", "No se ha podido cambiar de perfil", &format!("No ha respondido al pedirle «{w}»"), 8) } } }
                    self.dirty()
                }
                Msg::Clips(v) => { let new = std::mem::take(&mut self.st.clips); self.st.clips = v; for c in new.into_iter().rev() { porta::add(&mut self.st.clips, c); } self.clip_show() }
                Msg::Clip(c) => { let gone = porta::add(&mut self.st.clips, *c); self.clip_save(gone); self.clip_show() }
                Msg::ClipOut(ok, paste) => unsafe {
                    if !ok { self.toast(ToastKind::Info, "c_text", "Portapapeles", "No se ha podido copiar", "Otro programa lo está usando", 5) }
                    else if paste && self.mid.is_none() && self.open_panel().is_none() && GetForegroundWindow().0 as isize == self.prev_fg { hook::paste() }
                    else { self.toast(ToastKind::Info, "c_text", "Portapapeles", "Copiado", "Ya puedes pegarlo", 2) }
                },
                Msg::Laid(v) => self.lay_named(v),
                Msg::MidOut => if self.mid_focus() && self.mid.as_ref().is_some_and(|c| c.hwnd != unsafe { GetForegroundWindow() }) { self.mid_close(false) },
                Msg::Move(w, start) => if start { self.move_start(w) } else { self.move_end() },
                Msg::Tab(2) => self.alt_end(false),
                Msg::Tab(0) => self.alt_end(true),
                Msg::Tab(d @ (3 | 4)) => if let Some(c) = self.alt.as_mut().filter(|c| !c.bye) { self.alt_quick = None; c.side(if d == 3 { 1 } else { -1 }) },
                Msg::Tab(d) => self.alt_step(d as i32),
                Msg::Snap(0) => self.undo(),
                Msg::Snap(n) => { let k = n as usize - 1; let v = if self.st.cfg.zone_all { shell::monitors().into_iter().map(|m| (m, k)).collect() } else { vec![(self.here(), k)] }; self.layouts(v) }
                Msg::Dir(d) => self.nudge(d),
                Msg::Shot => self.shots.grab(&self.g),
                Msg::Shader(k, b) => { if let Some(g) = &mut self.gallery { g.add(k, &b) } self.shaders.push((k, b)); self.dirty() }
                Msg::OwnImage => { self.st.cfg.wall.on = 0; self.dirty_cfg = true; self.wall_sync(); self.dirty() }
                Msg::Cam(t, c) => self.shots.ready(&self.g, t, c),
                Msg::Shown(w) => self.fx_open(w),
                Msg::Iconic(w, start) => if start { self.fx_min(w); if let Some(s) = self.shots.get(w) { s.iconic = true } } else { self.fx_back(w) },
                Msg::Gone(w) => self.fx_gone(w),
                Msg::Grow(up) => unsafe { let w = GetForegroundWindow(); if shell::is_task(w) { let z = IsZoomed(w).as_bool(); if !up || (!z && GetWindowLongPtrW(w, GWL_STYLE) as u32 & WS_MAXIMIZEBOX.0 != 0) { let _ = ShowWindowAsync(w, if up { SW_MAXIMIZE } else if z { SW_RESTORE } else { SW_MINIMIZE }); } } },
            }
        }
    }
    pub fn hot(&mut self, c: char) {
        match c {
            '0' => { let s = std::mem::take(&mut self.prev_session); if !s.is_empty() { self.st.toast = None; shell::restore(s, vec![]) } }
            'q' => self.mid_toggle(Face::Find),
            'h' => self.mid_toggle(Face::Keys),
            '1'..='9' => self.act(0, A::Space(c as usize - '1' as usize), false),
            _ => { let p = match c { 'N' => P::Notes, 'T' => P::Dash, 'D' => P::Calendar, 'M' => P::Notifs, 'Z' => P::Zones, 'X' => P::Goxlr, 'O' => P::Modos, 'n' => P::Notifs, 'a' => P::Control, 's' => P::Launcher, 'b' if !self.st.tray.iter().any(|t| t.shown()) => P::Control, 'b' => P::Tray, 'w' => P::Dash, _ => P::Calc }; if self.panel_is(&[p]) { self.close_panel(true) } else { let b = self.cursor_bar(); self.open_panel_on(b, p) } }
        }
    }
    fn cursor_bar(&self) -> usize { unsafe { let p = shell::cursor(); let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST); self.bars.iter().position(|b| b.hmon == m).unwrap_or(0) } }

    fn foreground(&mut self, w: isize) {
        if self.bars.iter().any(|b| b.hwnd.0 as isize == w) || self.mid.as_ref().is_some_and(|c| c.hwnd.0 as isize == w) { return }
        if w != 0 && self.mid_focus() { self.mid_close(false) }
        #[cfg(debug_assertions)]
        if std::env::var("RUSTY_MAPA").is_ok() && !shell::title(w).starts_with("Prueba") { return }
        // El menú de un icono de la bandeja también toma el foco: el panel se queda detrás, abierto
        if self.tray_menu && w != 0 && self.panel_is(&[P::Tray]) && !shell::is_task(shell::h(w)) && !matches!(shell::class(w).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") { return }
        if shell::is_task(shell::h(w)) { self.recent.retain(|x| *x != w); self.recent.insert(0, w); self.recent.truncate(64) }
        self.st.active = w;
        self.watch(w);
        // Un clic fuera cierra el panel
        // Salvo que se esté aceptando algo de la IA en otra ventana: el panel dice cómo. O que sea la barra quien ha ido a Discord a escribir un mensaje
        if self.open_panel().is_some() && w != 0 && self.typing.is_none_or(|t| Instant::now() > t) && !(self.panel_is(&[P::AjIa]) && self.st.prep.fuera()) { self.close_panel(false) }
        self.check_full();
        self.dirty();
    }
    /// Se esconde en las pantallas donde hay un juego o un vídeo a pantalla completa, aunque se esté trabajando en otra.
    fn check_full(&mut self) { unsafe {
        let mons: Vec<RECT> = self.bars.iter().map(|b| b.mon).collect();
        let full = shell::covered(&mons);
        #[cfg(debug_assertions)]
        let full = if std::env::var("RUSTY_JUEGO").is_ok_and(|p| std::path::Path::new(&p).exists()) { vec![true; full.len()] } else { full };
        for (b, f) in self.bars.iter_mut().zip(full) {
            b.cover = f;
            if !b.cover { b.edge = false; b.edge_t = None }
            // Con un panel abierto no se aparta: al cerrarlo se vuelve a mirar
            let to = if b.cover && b.bar.panel.is_none() && !b.edge { 70.0 } else { 0.0 };
            if b.bar.hide.to != to { b.bar.hide.to = to; b.need = true; if to == 0.0 { raise(b.hwnd) } }
        }
        // Mientras algo ocupe la pantalla se mira más a menudo: salir de ella no siempre avisa
        let on = self.bars.iter().any(|b| b.cover);
        if on != std::mem::replace(&mut self.guard, on) { if on { crate::laya::send(crate::laya::Cmd::Cierra); SetTimer(Some(self.main), T_FULL, 100, None); } else { let _ = KillTimer(Some(self.main), T_FULL); } }
        self.hubs()
    } }
    /// Con algo a pantalla completa, la isla del centro solo sale si se le habla o Claude está en ello. Lo demás, en una burbuja.
    fn hubs(&mut self) { self.bubs(); for b in &mut self.bars {
        let to = if b.bar.hide.to == 0.0 || b.bar.says(&self.st) { 0.0 } else { 70.0 };
        if b.bar.only.to != to { b.bar.only.to = to; b.need = true; if to == 0.0 { raise(b.hwnd) } }
    } }
    fn bubs(&mut self) {
        let hid = |b: &BarWin| b.cover && b.bar.hide.to != 0.0;
        let bars = &self.bars;
        self.burs.retain(|u| bars.iter().any(|b| b.hmon.0 as isize == u.mon && hid(b)));
        if self.st.cfg.bub >= burbuja::NONE || burbuja::what(&self.st).is_none() { return }
        for b in bars.iter().filter(|b| hid(b)) {
            if !self.burs.iter().any(|u| u.mon == b.hmon.0 as isize) { if let Ok(u) = burbuja::Burbuja::new(&self.g, self.inst, b.hmon.0 as isize, b.mon, b.k, self.st.cfg.bub) { self.burs.push(u) } }
        }
    }
    /// Clic en la burbuja: abre lo del aviso o copia el código. Con el derecho se va.
    pub fn bub_click(&mut self, right: bool) {
        if burbuja::what(&self.st) != Some(burbuja::Que::Aviso) { return }
        let code = self.st.toast.as_ref().is_some_and(|t| t.kind == ToastKind::Code);
        self.act(0, if right { A::ToastX } else if code { A::ToastCopy } else { A::ToastGo }, false);
        self.dirty();
    }
    /// Diez veces por segundo y solo con algo a pantalla completa: el ratón quieto en el borde llama a la barra.
    fn covered(&mut self) { unsafe {
        let p = shell::cursor();
        let free = shell::cursor_free();
        let held = GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0;
        let (top, press) = (self.st.cfg.top, self.press.is_some());
        #[cfg(debug_assertions)]
        let front = if std::env::var("RUSTY_JUEGO").is_ok() { FindWindowW(None, w!("Prueba Juego")).unwrap_or_default() } else { GetForegroundWindow() };
        #[cfg(not(debug_assertions))]
        let front = GetForegroundWindow();
        for b in self.bars.iter_mut().filter(|b| b.cover) {
            let was = b.edge;
            let go = if was { !b.near(p, top) && !press && WindowFromPoint(p) != b.hwnd } else { free && !held && b.near(p, top) && b.off(p, top) <= 1 };
            if !go { b.edge_t = None } else if b.edge_t.get_or_insert_with(Instant::now).elapsed().as_millis() >= if was { 400 } else { 180 } { b.edge = !was; b.edge_t = None }
            // Hay juegos que se ponen delante de todo una y otra vez
            if b.bar.up() && shell::above(front, b.hwnd) { raise(b.hwnd) }
        }
        for u in &self.burs { if shell::above(front, u.hwnd) { raise(u.hwnd) } }
        self.check_full()
    } }

    fn notifs(&mut self, v: Vec<Notif>) {
        let fresh: Vec<Notif> = v.iter().filter(|n| !self.seen.contains(&n.id)).cloned().collect();
        self.seen = v.iter().map(|n| n.id).collect();
        self.st.notifs = v;
        // Los que traen botones que hacen falta (alarmas y llamadas) los enseña Windows
        if !self.first_notifs { if let Some(n) = fresh.iter().find(|n| notif::loud(&n.aumid, &format!("{} {}", n.title, n.body))) { self.loud = Some((n.id, Instant::now())) } }
        self.banner_sync();
        if !std::mem::take(&mut self.first_notifs) { if let Some(n) = fresh.first().filter(|n| self.keep || self.loud.is_none_or(|l| l.0 != n.id) || self.bars.iter().any(|b| b.cover)) {
            let icon = if n.aumid.is_empty() { "campana".into() } else { format!("{}{}", shell::APPS, n.aumid) };
            self.toast_id = n.id;
            if let Some(c) = find_code(&format!("{} {}", n.title, n.body)) { self.toast(ToastKind::Code, &icon, &n.app, &c, "", 20) }
            else if self.st.cfg.popups { self.toast(ToastKind::Notif, &icon, &n.app, &n.title, &n.body, 7) }
        } }
        self.dirty();
    }
    /// Con los avisos en la barra, los de Windows no se ven; si no, saldrían dos veces.
    fn banner_sync(&mut self) {
        if self.keep { return }
        if self.loud.is_some_and(|l| l.1.elapsed().as_secs() > 90 || (l.1.elapsed().as_secs() > 2 && !self.seen.contains(&l.0))) { self.loud = None }
        let off = self.st.cfg.popups && self.loud.is_none() && notif::ON.load(Relaxed);
        if off || self.banned { taskbar::banner(off) }
        self.banned = off;
    }
    /// Ha vuelto sola después de un fallo: se dice, para que no parezca que ha pasado algo raro.
    pub fn back(&mut self) { self.toast(ToastKind::Info, "campana", "Rustydows", "He vuelto a abrirme", "Me había quedado parado. Tus ajustes siguen igual.", 8) }
    fn toast(&mut self, kind: ToastKind, icon: &str, app: &str, title: &str, body: &str, secs: u64) { self.go_note = None; let more = if matches!(kind, ToastKind::Notif | ToastKind::Code | ToastKind::Resume) { 0.0 } else { (self.g.para_h(body, crate::ui::TOAST_W, 12.5, 400) - 18.0).max(0.0).ceil() }; self.st.toast = Some(Toast { kind, icon: icon.into(), app: app.into(), title: title.into(), body: body.into(), more, copied: false, until: Instant::now() + Duration::from_secs(secs) }); self.dirty() }
    fn osd(&mut self, icon: Option<String>, value: f32, muted: bool, bright: bool) { self.st.osd = Osd { icon, value, muted, bright, until: Some(Instant::now() + Duration::from_millis(1500)) }; self.dirty() }

    // ── Encargos en segundo plano ──
    fn note_path(&self) -> std::path::PathBuf {
        let n = self.st.now;
        let base = format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", n.date.y, n.date.m, n.date.d, n.h, n.min, n.s);
        let mut path = dir().join("notas").join(format!("{base}.txt"));
        let mut k = 2; while path.exists() || self.st.notes.iter().any(|n| n.path == path) { path = dir().join("notas").join(format!("{base} {k}.txt")); k += 1 }
        path
    }
    fn show_note(&mut self, b: usize, p: Option<std::path::PathBuf>) {
        let Some(i) = p.and_then(|p| self.st.notes.iter().position(|n| n.path == p)) else { return };
        self.open_panel_on(b, P::Notes);
        self.act(b, A::Note(i), false)
    }
    /// Lo pone en marcha. Dice por qué no, si no se puede.
    fn charge(&mut self, t: &str) -> std::result::Result<(), String> {
        if !self.st.cfg.ia { return Err("Enciende Claude en Ajustes > Claude y voz para poder hacer encargos".into()) }
        if self.st.encargos.iter().filter(|e| e.end.is_none()).count() >= encargos::MAX { return Err(format!("Ya hay {} en marcha. Espera a que acabe uno o páralo", encargos::MAX)) }
        self.enc_n += 1;
        self.st.encargos.push(encargos::Encargo::new(self.enc_n, t, &self.st.modelo()));
        encargos::trim(&mut self.st.encargos);
        self.dirty();
        Ok(())
    }
    fn charged(&mut self, id: u32, ev: encargos::Ev) {
        let Some(e) = self.st.encargos.iter_mut().find(|e| e.id == id && e.end.is_none()) else { return };
        match ev {
            encargos::Ev::Paso(t) => { e.step = t; e.n += 1 }
            encargos::Ev::Fin(ok, t) => {
                let ask = e.ask.clone();
                let (title, line) = if ok { encargos::head(&t) } else { ("No ha podido acabar un encargo".into(), t.clone()) };
                let mut path = None;
                if ok {
                    let p = self.note_path();
                    let _ = std::fs::create_dir_all(dir().join("notas"));
                    if std::fs::write(&p, &t).is_ok() {
                        // La nota que se tenga abierta sigue siendo la misma
                        let had = !self.st.notes.is_empty();
                        self.st.notes.insert(0, Note { path: p.clone(), text: t });
                        if had { self.st.note_i += 1 } else { let t = self.st.notes[0].text.clone(); self.st.note_ed.set(&t) }
                        path = Some(p)
                    }
                }
                if let Some(e) = self.st.encargos.iter_mut().find(|e| e.id == id) { e.took = e.at.elapsed().as_secs(); e.end = Some((ok, if ok { line.clone() } else { t_line(&line) }, path.clone())) }
                self.toast(ToastKind::Info, ia::badge(), if ok { "Encargo terminado" } else { "Encargo" }, &title, if line.is_empty() { &ask } else { &line }, 12);
                self.go_note = path
            }
        }
        self.dirty()
    }

    // ── Versiones nuevas ──
    fn upd_look(&mut self, asked: bool) {
        if self.st.upd.busy() { return }
        if asked { self.st.upd.step = Step::Looking }
        self.st.cfg.upd_at = epoch(); self.dirty_cfg = true;
        actualiza::look(asked);
        self.dirty();
    }
    /// Cada tres segundos: si toca mirar, mira; si hay algo que decir y no se está jugando, lo dice.
    fn upd_tick(&mut self) -> bool {
        // La copia de pruebas no sale a internet por su cuenta
        let own = !self.keep || cfg!(debug_assertions) && std::env::var("RUSTY_ACTUALIZA").is_ok();
        if own && self.st.cfg.updates && self.ticks > 60 / if self.keep { 20 } else { 1 } && epoch().abs_diff(self.st.cfg.upd_at) > 86_400 { self.upd_look(false) }
        if !self.st.upd.tell || self.st.toast.is_some() || self.bars.iter().all(|b| b.bar.hide.to != 0.0) || self.panel_is(&[P::Update]) { return false }
        self.st.upd.tell = false;
        if let Some(l) = &self.st.upd.rel { let t = format!("Versión {} lista", l.ver); self.toast(ToastKind::Update, "o_down", "Rustydows", &t, "Se instala sola y tus ajustes se conservan", 60) }
        true
    }
    fn upd_got(&mut self, r: std::result::Result<std::path::PathBuf, String>) {
        let r = r.and_then(|p| {
            self.dirty_cfg = false; save("ajustes.json", &self.st.cfg);
            if self.dirty_note { self.save_note() }
            self.save_session();
            actualiza::backup();
            actualiza::install(&p)
        });
        self.st.upd.step = match r {
            Ok(mut c) => {
                // Si todo va bien, el instalador cierra esta barra. Si acaba y seguimos aquí, es que no ha podido
                let _ = std::thread::Builder::new().name("instala".into()).spawn(move || { let _ = c.wait(); std::thread::sleep(Duration::from_secs(3)); post(Msg::Got(Err("El instalador no ha podido cambiar el programa.".into()))) });
                Step::Installing
            }
            Err(e) => Step::Fail(e),
        };
    }

    fn tray_op(&mut self, o: tray::Op) {
        let i = self.st.tray.iter().position(|t| if o.icon.guid != 0 && t.guid != 0 { t.guid == o.icon.guid } else { t.hwnd == o.icon.hwnd && t.uid == o.icon.uid });
        match o.msg {
            0 | 1 => {
                if let Some((w, h, b)) = &o.px { let b = self.g.bitmap(*w, *h, b); self.a.icons.insert(o.icon.icon.clone(), b); }
                let n = o.icon;
                match i {
                    Some(i) => { let t = &mut self.st.tray[i]; t.hwnd = n.hwnd; if o.flags & 1 != 0 { t.cb = n.cb } if !n.icon.is_empty() { let old = std::mem::replace(&mut t.icon, n.icon); self.a.icons.remove(&old); } if o.flags & 4 != 0 { t.tip = n.tip } if o.flags & 8 != 0 { t.hidden = n.hidden } }
                    None if !n.icon.is_empty() => self.st.tray.push(n),
                    _ => {}
                }
            }
            2 => if let Some(i) = i { let t = self.st.tray.remove(i); self.a.icons.remove(&t.icon); },
            4 => if let Some(i) = i { self.st.tray[i].ver = o.icon.ver },
            _ => return,
        }
        self.dirty();
    }

    // ── Relojes ──
    pub fn timer(&mut self, id: usize) { unsafe {
        let _p = span(match id { T_WIN => "ventanas", T_LEVEL => "nivel", T_EDGE => "reposo", T_TICK => "segundo", _ => "otros" });
        match id {
            T_WIN => { let _ = KillTimer(Some(self.main), T_WIN); self.alt_prune(); self.refresh_windows(); self.check_full() }
            T_FULL => self.covered(),
            T_ALT => { let _ = KillTimer(Some(self.main), T_ALT); self.alt_show() }
            T_ESPERA => self.espera(),
            T_GUIA => self.guia_mira(),
            T_DIR => if self.dir.is_some() { self.direct() } else { let _ = KillTimer(Some(self.main), T_DIR); }
            T_VOZ => { let _ = KillTimer(Some(self.main), T_VOZ); if self.st.voz.as_ref().and_then(|v| v.end).is_some_and(|e| Instant::now() >= e.1) { self.st.voz = None; self.dirty() } }
            T_OUT => { let _ = KillTimer(Some(self.main), T_OUT); for b in self.bars.iter_mut().filter(|b| b.out == Out::Going) { b.out = Out::Gone; b.bar.snap = true; b.need = true } }
            T_HOLD => { let _ = KillTimer(Some(self.main), T_HOLD); self.lift() }
            T_DRAG => { self.trail_tick(); self.drag_tick() }
            // Con música, la barra ya se redibuja sola
            T_EDGE => { if self.music { let dt = self.beat_at.elapsed().as_secs_f32().min(0.1); self.beat_at = Instant::now(); let n = musica::step(dt, self.lvl_on, self.st.cfg.beat, self.st.art_col); if n.on == 0.0 && !self.lvl_on { self.beat_sync() } }
                let show = self.showing(); for b in &mut self.bars { if b.bar.hide.to == 0.0 { if b.surf.back.is_some() { b.tick = true } else if lively(&self.st.cfg) || self.music { b.need = true } b.need |= show && b.bar.panel.is_some() } } if lively(&self.st.cfg) { if let Some(c) = &mut self.mid { c.need = true } } }
            T_BLINK => {
                // Pruebas: la barra le quita el teclado al buscador
                #[cfg(debug_assertions)]
                if self.mid.is_some() && std::env::var("RUSTY_FOCO").is_ok() { let _ = SetForegroundWindow(self.bars[0].hwnd); eprintln!("a la barra: {}", GetForegroundWindow() == self.bars[0].hwnd) }
                if let Some(c) = &mut self.mid { c.i.blink = !c.i.blink; c.need = true } else { for b in &mut self.bars { b.bar.i.blink = !b.bar.i.blink } self.dirty() } }
            T_LEVEL => {
                let p = self.audio.as_ref().map_or(0.0, |a| a.peak()).powf(0.7);
                let t = self.last_frame.elapsed().as_secs_f32() + self.ticks as f32;
                self.quiet = p < 0.002 && self.st.levels.iter().all(|l| *l < 0.03);
                let l = &mut self.st.levels;
                let ph = GetTickCount64() as f32 / 1000.0 + t * 0.0;
                for (k, v) in l.iter_mut().enumerate() { let w = 0.55 + 0.45 * (ph * (7.3 + k as f32 * 2.9) + k as f32 * 1.7).sin(); *v += (p * w - *v) * 0.55 }
                if !self.quiet { for b in &mut self.bars { if b.bar.hide.to == 0.0 { b.need = true } } }
            }
            _ => self.tick(),
        }
    } }
    /// Programa que está poniendo la música.
    fn player(&self) -> String { self.st.media.as_ref().and_then(|m| self.st.apps.iter().find(|a| !a.exe.is_empty() && a.name.eq_ignore_ascii_case(&m.app))).map(|a| a.exe.to_lowercase()).unwrap_or_default() }
    /// Escucha la música solo cuando el efecto se va a ver; al pararse, deja que se apague antes de soltar el reloj.
    fn beat_sync(&mut self) {
        // Pruebas: como si sonara la canción apuntada
        #[cfg(debug_assertions)]
        if std::env::var("RUSTY_PISTA").is_ok() { if self.st.cfg.beat != 0 && !self.music { self.music = true; self.beat(); self.dirty() } return }
        let see = self.st.cfg.beat != 0 && self.bars.iter().any(|b| b.bar.hide.to == 0.0);
        let want = (see && self.lvl_on).then(|| self.player());
        if want != self.heard { self.heard = want.clone(); musica::listen(want) }
        let on = see && (self.lvl_on || musica::get().on > 0.0);
        if !on { musica::set(musica::Beat::default()) }
        if on != std::mem::replace(&mut self.music, on) { self.beat_at = Instant::now(); self.beat(); self.dirty() }
    }
    fn follow(&mut self) {
        if self.st.media.is_none() { return }
        let exe = self.player();
        if let Some(a) = &mut self.audio { a.follow(|p| !exe.is_empty() && shell::pid_exe(p).to_lowercase() == exe) }
    }
    fn tick(&mut self) {
        // Pruebas: se queda parada de verdad, una vez, cuando aparece ese archivo
        #[cfg(debug_assertions)]
        if let Some(f) = std::env::var("RUSTY_PARON").ok().filter(|f| std::path::Path::new(f).exists()) { let _ = std::fs::remove_file(f); let _p = span("parón de prueba"); loop { std::thread::park() } }
        // Pruebas: un aviso de mentira cuando aparece ese archivo
        #[cfg(debug_assertions)]
        if let Some(f) = std::env::var("RUSTY_AVISO").ok().filter(|f| std::path::Path::new(f).exists()) { let _ = std::fs::remove_file(f); self.toast(ToastKind::Notif, "campana", "Prueba", "Maya", "¿Seguimos quedando a las 12:30?", 3) }
        // Pruebas: habla sola con los archivos de sonido de la lista, y solo conoce las apps que se le digan
        #[cfg(debug_assertions)]
        if self.ticks == 6 && std::env::var("RUSTY_PREPARA").is_ok() { self.open_panel_on(0, P::AjIa) }
        #[cfg(debug_assertions)]
        if self.ticks == 10 { if let Ok(v) = std::env::var("RUSTY_PREPARA") { self.act(0, if v == "laya" { A::PrepGo(prepara::Paso::Laya as u8) } else { A::PrepAll }, false) } }
        #[cfg(debug_assertions)]
        if let Ok(v) = std::env::var("RUSTY_PIDE") { if self.st.ia.as_ref().is_none_or(|c| c.end.is_some()) && self.ticks > 6 { let k = self.ia_n as usize; if let Some(t) = v.split(';').nth(k) { let t = t.to_string();
            // «q:» lo escribe en el buscador del centro y pulsa Intro
            if let Some(q) = t.strip_prefix("q:") { self.ia_n += 1; self.mid_open(Face::Find); self.st.search.set(q); self.st.find(false); eprintln!("filas: {:?}", self.st.results.iter().take(3).map(|e| (e.kind, e.name.clone())).collect::<Vec<_>>()); self.mid_go(0, 0); return }
            if k == 0 && self.st.ia.is_none() { ia::send(ia::Cmd::Warm(self.st.modelo(), false)) } self.ia_ask(&t, &[t.clone()]) } } }
        // Pruebas: a los tantos segundos elige otro modelo, como en Ajustes: «3:1;5:2». El 9 es como cambiar los permisos
        #[cfg(debug_assertions)]
        if let Ok(v) = std::env::var("RUSTY_MODELO") { for k in v.split(';').filter_map(|x| x.split_once(':')).filter(|x| x.0.parse() == Ok(self.ticks)).filter_map(|x| x.1.parse().ok()).collect::<Vec<_>>() { eprintln!("charla: cambia al modelo {k}"); if k == 9 { self.ia_again() } else { self.act(0, A::IaModel(k), false) } } }
        if std::env::var("RUSTY_VOZ").is_ok_and(|v| self.st.voz.is_none() && self.wait.is_none() && self.queue.is_empty() && self.st.ia.as_ref().is_none_or(|c| c.end.is_some() || c.q.is_some()) && self.ticks % 4 == 3 && { static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); N.fetch_add(1, Relaxed) < v.split(';').count() }) { self.talk(true) }
        self.ticks = self.ticks.wrapping_add(1);
        if let Some(c) = &mut self.alt { c.prune(); let none = c.items.is_empty();
            // Si Windows se ha quedado con la tecla (al bloquear la pantalla, por ejemplo), no se queda puesto
            if none || (std::env::var("RUSTY_LATERAL").is_err() && hook::SWITCH.load(Relaxed) && unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } >= 0) { hook::SWITCH.store(false, Relaxed); self.alt_end(false) } }
        #[cfg(debug_assertions)]
        if let Some(f) = std::env::var("RUSTY_TAB").ok() { if let Ok(t) = std::fs::read_to_string(&f) { let _ = std::fs::remove_file(f); for x in t.split_whitespace() { if let Some(e) = x.strip_prefix('e').and_then(|e| e.parse().ok()) { self.act(0, A::AltTab(e), false) } else if x == "p" { self.open_panel_on(0, P::Look) } else if let Some(k) = x.strip_prefix(['x', 'c', 'f']).and_then(|k| k.parse().ok()) {
            // El ratón sobre la X de esa ventana, y con «c» también el clic
            if let Some((h, p)) = self.alt.as_ref().and_then(|c| Some((c.hwnd, if x.starts_with('f') { c.arrow_px(k)? } else { c.cross_px(k)? }))) { let l = LPARAM((p.1 << 16 | p.0) as isize); unsafe { let _ = PostMessageW(Some(h), WM_MOUSEMOVE, WPARAM(0), l); if !x.starts_with('x') { let _ = PostMessageW(Some(h), WM_LBUTTONUP, WPARAM(0), l); } } } else { eprintln!("sin X {k}") }
        } else if let Ok(d) = x.parse() { post(Msg::Tab(d)) } } } }
        crate::latido::step("segundo: música");
        if self.lvl_on && self.ticks % 4 == 0 { self.follow() }
        self.beat_sync();
        let n = now();
        let mut ch = n.min != self.st.now.min || n.date != self.st.now.date;
        if n.date != self.st.now.date && self.st.cal_day == self.st.now.date { self.st.cal_day = n.date; self.st.cal_month = Date { d: 1, ..n.date } }
        self.st.now = n;
        crate::latido::step("segundo: barra de Windows");
        if !self.keep { taskbar::hide(false); if self.ticks % 5 == 0 { tray::raise(); self.rebook(); if self.st.cfg.wall.on != 0 { self.wall_sync() } if self.st.cfg.only_ours && taskbar::snap_on() { self.snap() } } }
        if self.g.gate.retry() { ch = true; if let Some(c) = &mut self.alt { c.need = true } if let Some(o) = &mut self.ov { o.need = true } }
        let act = self.st.active; self.shots.place(act);
        crate::latido::step("segundo: sonido");
        if self.ticks % 30 == 0 { self.mute.retain(|_, t| t.elapsed().as_secs() < 3) }
        if self.ticks % 3 == 0 { if let Some(a) = &mut self.audio { if a.refresh() { (self.st.vol, self.st.mute) = a.get(); self.st.out_name = a.name.clone(); ch = true } } let k = self.st.tray.len(); self.st.tray.retain(|t| { let ok = unsafe { IsWindow(Some(shell::h(t.hwnd))).as_bool() }; if !ok { tray::forget(t) } ok }); ch |= k != self.st.tray.len(); ch |= self.upd_tick() }
        crate::latido::step("segundo: temporizador y avisos");
        // Temporizador
        if let Some(e) = self.st.timer.end { ch = true; if Instant::now() >= e { let m = self.st.timer.total; let d = self.st.cfg.timer_min * 60; self.st.timer = Timer { total: d, left: d as f64, end: None }; unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK); } self.toast(ToastKind::Info, "reloj", "Temporizador", "Se acabó el tiempo", &format!("Han pasado {}", ordenes::span(m)), 60) } }
        // Apagado programado: avisa un minuto antes. Si el PC estaba dormido a esa hora, ya no se apaga
        if let Some(o) = self.st.off.clone() {
            let t = Instant::now();
            if t >= o.at { self.st.off = None; if t.duration_since(o.at).as_secs() < 90 { self.save_session(); if self.dirty_note { self.save_note() } if self.dirty_cfg { self.dirty_cfg = false; save("ajustes.json", &self.st.cfg) } power(if o.again { "/r" } else { "/s" }) } }
            else if !o.warned && o.at.duration_since(t).as_secs() < 60 { if let Some(x) = &mut self.st.off { x.warned = true } self.toast(ToastKind::Info, "o_power", "Queda un minuto", if o.again { "Se va a reiniciar el PC" } else { "Se va a apagar el PC" }, "Win + Q y «cancelar» para pararlo", 58) }
        }
        // Recordatorios
        let due = self.st.cfg.events.iter_mut().find(|e| e.on(n.date) && !e.rang_on(n.date) && !e.done_on(n.date) && e.time.is_some_and(|t| t <= n.mins() && n.mins() - t < 30));
        if let Some(e) = due { e.ring(n.date); let (t, h) = (e.title.clone(), hhmm(e.time.unwrap())); self.dirty_cfg = true; unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK); } self.toast(ToastKind::Info, "campana", "Recordatorio", &t, &format!("Hoy a las {h}"), 60) }
        if self.st.toast.as_ref().is_some_and(|t| Instant::now() > t.until) { self.st.toast = None; ch = true }
        if self.st.osd.until.is_some_and(|t| Instant::now() > t) { self.st.osd.until = None; ch = true }
        if self.panel_is(&[P::Dash, P::Music, P::Tools]) || self.st.call.is_some() { ch = true }
        self.call_pace();
        // Discord no ha devuelto el mensaje: se deja escrito y se dice
        if self.st.chat.at.is_some_and(|t| t.elapsed().as_secs() > 7) { self.st.chat.at = None; self.st.chat.note = "No sé si ha salido: míralo en Discord".into(); ch = true }
        if self.wait.is_some_and(|t| t.elapsed().as_secs() > 60) { self.wait = None; self.next(); self.ia_done() }
        ch |= self.ia_tick();
        if self.st.voz.as_ref().and_then(|v| v.end).is_some_and(|e| Instant::now() > e.1) { self.st.voz = None; ch = true }
        crate::latido::step("segundo: guardar");
        if self.dirty_cfg { self.dirty_cfg = false; save("ajustes.json", &self.st.cfg) }
        if self.dirty_note { self.save_note(); ch = true }
        if self.ticks % 60 == 0 && self.st.toast.as_ref().is_none_or(|t| t.kind != ToastKind::Resume) { self.save_session() }
        crate::latido::step("segundo: pantalla completa");
        self.check_full();
        if self.ticks % 3 == 0 { self.banner_sync() }
        self.autos();
        hook::VOL.store((!self.keep || (cfg!(debug_assertions) && std::env::var("RUSTY_TECLAVOL").is_ok())) && self.audio.as_ref().is_some_and(|a| a.on()), Relaxed);
        if ch { self.dirty() }
    }
    pub fn save_session(&self) { let mut v = shell::capture(&self.st.apps); for p in &mut v { p.title.clear() } save("sesion.json", &(boot_min(), v)) }
    fn save_note(&mut self) {
        self.dirty_note = false;
        self.st.saved = true;
        if let Some(n) = self.st.notes.get(self.st.note_i) { let _ = std::fs::write(&n.path, &n.text); }
    }

    // ── Paneles ──
    pub fn open_panel(&self) -> Option<(usize, P)> { self.bars.iter().enumerate().find_map(|(k, b)| b.bar.panel.map(|p| (k, p))) }
    fn panel_is(&self, v: &[P]) -> bool { self.open_panel().is_some_and(|p| v.contains(&p.1)) }
    pub fn open_panel_on(&mut self, b: usize, p: P) {
        if self.bars.is_empty() { return }
        self.web_done();
        self.st.ctx = None; self.st.modo_open = false;
        // Al volver de editar una plantilla se sigue en la misma pantalla
        let back = self.panel_is(&[P::Zones, P::ZoneEdit]) && self.bars.get(b).is_some_and(|b| b.bar.panel.is_some());
        self.screens();
        let b = b.min(self.bars.len() - 1);
        let mid = self.mid.is_some();
        self.mid_close(false);
        let was = mid || self.open_panel().is_some();
        for (k, w) in self.bars.iter_mut().enumerate() { let sub = matches!(p, P::Ink | P::InkW) || matches!(w.bar.panel, Some(P::Ink | P::InkW)); w.bar.panel = (k == b).then_some(p); if k == b && w.out == Out::Going { let _ = w.surf.come_back(); w.out = Out::No } if !sub { w.bar.i.scroll.clear() } w.need = true }
        self.shelf(); self.beat();
        self.gx_watch();
        self.st.ask = None;
        self.tray_menu = false;
        if matches!(p, P::Zones | P::ZoneEdit) { if p == P::Zones { let h = self.bars[b].hmon.0 as isize; let was = self.st.zone_to.filter(|_| back); self.st.zone_to = if self.st.cfg.zone_all { None } else { was.or(self.st.screens.iter().position(|s| s.h == h)) } } let (wk, ..) = shell::monitor(self.st.zone_to.and_then(|k| self.st.screens.get(k)).map_or(self.bars[b].hmon, |s| HMONITOR(s.h as _))); self.st.aspect = (wk[2] - wk[0]) as f32 / (wk[3] - wk[1]).max(1) as f32; self.st.can_undo = !self.before.is_empty() }
        self.st.focus = match p { P::Launcher => { self.st.search.set(""); self.st.results.clear(); Some(Field::Search) } P::Notes if !self.st.notes.is_empty() => Some(Field::Note), P::Calendar => Some(Field::Cal), P::CallLink if !matches!(self.st.link, discord::Link::On(_)) => Some(Field::Cid), P::ModoWeb => { self.st.web_at = modos::web_first(&self.st); self.st.web_ed.set(""); self.st.web_at.map(|_| Field::Web) } _ => None };
        if matches!(p, P::AjClaude | P::AjIa) && !self.st.prep.busy() { for p in prepara::PASOS { prepara::mira(p) } }
        if p == P::AjClaude { let m = self.st.cfg.ia_ollama.clone(); self.st.ol_mod_ed.set(&m); self.st.ol_key_ed.set(""); self.st.ol_key = crate::ollama::key().is_some(); if self.st.ol_test == crate::ollama::Prueba::Va { self.st.ol_test = Default::default(); self.st.ol_n += 1 } }
        self.blink();
        if p == P::Music { self.mus_read() }
        // Pruebas: sin quitar el teclado a quien lo tenga
        #[cfg(debug_assertions)]
        if std::env::var("RUSTY_LATERAL").is_ok() { return }
        let hwnd = self.bars[b].hwnd;
        unsafe {
            if !was { self.prev_fg = self.front(); }
            if !SetForegroundWindow(hwnd).as_bool() || GetForegroundWindow() != hwnd { hook::tap(0xE8); let _ = SetForegroundWindow(hwnd); }
            let _ = SetFocus(Some(hwnd));
        }
    }
    /// Guarda el modelo y la clave de Ollama que se hayan escrito.
    fn ol_done(&mut self) {
        if !self.panel_is(&[P::AjClaude]) { return }
        let (m, k) = (crate::ollama::clean_model(&self.st.ol_mod_ed.text), crate::ollama::clean_key(&self.st.ol_key_ed.text));
        let mut new = false;
        if m != self.st.cfg.ia_ollama { self.st.cfg.ia_ollama = m; self.st.cfg.ia_piensa = false; crate::ollama::PIENSA.store(false, Relaxed); self.dirty_cfg = true; new = true }
        if k.len() > 7 {
            self.st.ol_key_ed.set("");
            if self.st.focus == Some(Field::OlKey) { self.st.focus = None }
            if crate::ollama::set_key(Some(&k)) { self.st.ol_key = true; new = true } else { self.st.ol_test = crate::ollama::Prueba::Mal("No se ha podido guardar la clave".into()); return self.dirty() }
            // Se ha pegado desde el portapapeles: que no se quede en el historial
            let gone: Vec<u64> = self.st.clips.iter().filter(|c| c.text.trim() == k).map(|c| c.id).collect();
            if !gone.is_empty() { self.st.clips.retain(|c| !gone.contains(&c.id)); self.clip_save(gone) }
        }
        if new { self.st.ol_n += 1; self.st.ol_test = Default::default(); if self.st.cfg.ia_fuente == 1 { self.ia_again() } self.dirty() }
    }
    /// Lo que se estuviera escribiendo como página de un modo se guarda sin tener que pulsar Intro.
    fn web_done(&mut self) { self.ol_done(); if modos::web_commit(&mut self.st) { self.dirty_cfg = true } }
    /// Lo mismo antes de tocar la página `k`: si la que se escribía se ha quedado vacía, las de detrás suben un puesto.
    fn web_step(&mut self, j: u8, k: u8) -> usize {
        let len = |s: &Self| s.st.med.and_then(|m| s.st.cfg.modos.get(m)).and_then(|m| m.apps.get(j as usize)).map_or(0, |p| p.pages.len());
        let (at, n) = (self.st.web_at, len(self));
        self.web_done();
        k as usize - at.is_some_and(|a| a.0 == j as usize && a.1 < k as usize && len(self) < n) as usize
    }
    pub fn close_panel(&mut self, back: bool) {
        let Some((b, _)) = self.open_panel() else { return };
        self.web_done();
        self.st.ctx = None; self.st.modo_open = false;
        self.bars[b].bar.panel = None;
        self.shelf(); self.beat();
        self.gx_watch();
        self.tray_menu = false;
        self.st.focus = None;
        self.blink();
        if self.dirty_note { self.save_note() }
        unsafe { if back && GetForegroundWindow() == self.bars[b].hwnd && IsWindow(Some(shell::h(self.prev_fg))).as_bool() { let _ = SetForegroundWindow(shell::h(self.prev_fg)); } }
        self.dirty();
        // Con el ratón todavía sobre ella, la barra se queda
        let (p, free, top) = (shell::cursor(), shell::cursor_free(), self.st.cfg.top);
        self.bars[b].edge = free && self.bars[b].near(p, top);
        // Si se vuelve a un juego a pantalla completa, panel y barra se van juntos sin dibujar nada
        self.check_full();
        let w = &mut self.bars[b];
        if !w.bar.up() && w.out == Out::No && w.glass.is_none() && w.thumbs.is_empty() && self.melt.is_none() {
            let secs = if self.st.cfg.anim == 2 { 0.0 } else { LEAVE };
            if w.surf.leave(secs, 26.0 * w.k * if self.st.cfg.top { -1.0 } else { 1.0 }).is_ok() { w.out = Out::Going; unsafe { SetTimer(Some(self.main), T_OUT, (secs * 1000.0) as u32 + 20, None); } }
            #[cfg(debug_assertions)]
            if std::env::var("RUSTY_CIERRE").is_ok() { eprintln!("SALE") }
        }
    }
    /// Pregunta al GoXLR solo cuando hace falta: al abrir las herramientas, y sin parar con su panel a la vista.
    fn gx_watch(&mut self) {
        let on = self.panel_is(&[P::Goxlr]);
        if on != std::mem::replace(&mut self.gx_on, on) { self.st.gx_note = None; goxlr::send(goxlr::Cmd::Watch(on)) }
        if self.panel_is(&[P::Tools, P::Dash, P::Modos]) { goxlr::send(goxlr::Cmd::Peek) }
    }
    fn blink(&mut self) { unsafe { for b in &mut self.bars { b.bar.i.blink = true } if self.st.focus.is_some() { SetTimer(Some(self.main), T_BLINK, 530, None); } else { let _ = KillTimer(Some(self.main), T_BLINK); } } }

    // ── Ratón ──
    pub fn bar_of(&self, w: HWND) -> Option<usize> { self.bars.iter().position(|b| b.hwnd == w) }
    pub fn mouse_move(&mut self, b: usize, px: i32, py: i32) {
        let k = self.bars[b].k;
        let (x, y) = (px as f32 / k, py as f32 / k);
        let w = &mut self.bars[b];
        if !w.track { w.track = true; unsafe { let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: w.hwnd, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); } }
        if w.bar.i.mouse == (x, y) { return }
        w.bar.i.mouse = (x, y);
        w.need = true;
        if w.bar.i.lift.is_some() { self.carry(b, x); return }
        let Some(p) = &mut self.press else { return };
        if p.b != b { return }
        match p.hit {
            Some((q, a)) if slider(a) || matches!(a, A::ZCut(_)) => { self.slide(q, a, x, y); return }
            Some((_, A::Edit(f))) => { self.caret(b, f, x, y, true); return }
            _ => {}
        }
        if !p.moved && ((x - p.x).abs() > 8.0) && self.bars[b].bar.panel.is_none() { if p.isl.is_some() { p.moved = true; self.bars[b].bar.i.hold = None } }
        if p.moved { if let Some((id, off)) = p.isl { self.drag(b, id, x - off) } }
    }
    fn drag(&mut self, b: usize, id: Isl, x: f32) {
        let bar = &mut self.bars[b].bar;
        bar.drag = Some((id, x));
        let v: Vec<(Isl, f32, f32)> = bar.isl.iter().filter(|i| i.shown).map(|i| (i.id, i.x.to, i.w.to)).collect();
        let Some(k) = v.iter().position(|i| i.0 == id) else { return };
        let (l, r) = (x, x + v[k].2);
        let other = if k + 1 < v.len() && r > v[k + 1].1 + v[k + 1].2 / 2.0 + GAP { Some(v[k + 1].0) } else if k > 0 && l < v[k - 1].1 + v[k - 1].2 / 2.0 - GAP { Some(v[k - 1].0) } else { None };
        if let Some(o) = other { let ord = &mut self.st.cfg.order; let (i, j) = (ord.iter().position(|q| *q == id).unwrap(), ord.iter().position(|q| *q == o).unwrap()); let e = ord.remove(i); ord.insert(j, e); if let Some(k) = ord.iter().position(|q| *q == Isl::Call) { self.st.cfg.call_pos = k } self.dirty_cfg = true; self.dirty() }
    }
    /// Han pasado los tres segundos con el botón pulsado: la app se levanta.
    fn lift(&mut self) {
        let Some(p) = &self.press else { return };
        let (b, moved, hit) = (p.b, p.moved, p.hit);
        let Some(w) = self.bars.get_mut(b) else { return };
        let Some((key, _)) = w.bar.i.hold.take() else { return };
        let (x, y) = w.bar.i.mouse;
        if moved || !hit.is_some_and(|h| h.0.has(x, y)) { return }
        w.bar.i.lift = Some((key, 0.0));
        self.carry(b, x);
    }
    /// Lleva la app levantada con el ratón y le va cambiando el sitio. Las ancladas se mueven entre las ancladas y las demás entre las demás.
    fn carry(&mut self, b: usize, x: f32) {
        let test = cfg!(debug_assertions) && std::env::var("RUSTY_LATERAL").is_ok();
        let up = !test && unsafe { GetKeyState(VK_LBUTTON.0 as i32) } >= 0;
        let bar = &mut self.bars[b].bar;
        let isl = bar.isl.iter().find(|i| i.id == Isl::Apps).map_or(0.0, |i| i.x.v);
        let Some((key, cx)) = &mut bar.i.lift else { return };
        let key = key.clone();
        let Some(from) = self.st.apps.iter().position(|a| a.key == key).filter(|_| !up) else { bar.i.lift = None; self.press = None; self.dirty(); return };
        let pinned = self.st.apps[from].pinned;
        // Solo cuentan las que caben a la vista
        let line: Vec<usize> = shown_apps(&self.st, bar.i.maxa).into_iter().enumerate().filter(|(_, k)| self.st.apps[*k].pinned == pinned).map(|(n, _)| n).collect();
        let (Some(lo), Some(hi)) = (line.first(), line.last()) else { return };
        let at = |n: usize| APPS_X + n as f32 * 36.0 + 18.0;
        *cx = (x - isl).clamp(at(*lo) - 8.0, at(*hi) + 8.0);
        let n = (((*cx - APPS_X) / 36.0).floor().max(0.0) as usize).clamp(*lo, *hi);
        let to = shown_apps(&self.st, bar.i.maxa)[n];
        if to != from {
            let e = self.st.apps.remove(from);
            self.st.apps.insert(to, e);
            // Las ancladas van las primeras y en el mismo orden que en los ajustes
            if let (true, Some(p)) = (pinned, &mut self.st.cfg.pins) { if from.max(to) < p.len() { let e = p.remove(from); p.insert(to, e); self.dirty_cfg = true } }
        }
        self.dirty()
    }
    pub fn mouse_leave(&mut self, b: usize) { #[cfg(debug_assertions)] if std::env::var("RUSTY_MAPA").is_ok() { return } let w = &mut self.bars[b]; w.track = false; if self.press.is_none() { w.bar.i.mouse = (-1.0, -1.0); w.need = true } }
    pub fn down(&mut self, b: usize, px: i32, py: i32) {
        if self.bars[b].out != Out::No { return }
        self.mid_close(false);
        let w = &self.bars[b];
        let (x, y) = (px as f32 / w.k, py as f32 / w.k);
        let hit = w.bar.at(x, y);
        let isl = w.bar.isl.iter().filter(|_| !(w.bar.peek.v > 0.0 && w.bar.peek.q.has(x, y))).find(|i| i.shown && x >= i.x.v && x < i.x.v + i.w.v).map(|i| (i.id, x - i.x.v));
        self.press = Some(Press { b, x, y, hit, isl, moved: false });
        unsafe { SetCapture(w.hwnd); }
        // Mantener pulsada una app de la barra permite moverla
        if let (Some((_, A::App(k))), Some((Isl::Apps, _))) = (hit, isl) { if !self.panel_is(&[P::Launcher, P::AppMenu]) { if let Some(a) = self.st.apps.get(k) {
            self.bars[b].bar.i.hold = Some((a.key.clone(), Instant::now()));
            self.bars[b].need = true;
            unsafe { SetTimer(Some(self.main), T_HOLD, (HOLD * 1000.0) as u32, None); }
        } } }
        match hit { Some((q, a)) if slider(a) => self.slide(q, a, x, y), Some((_, A::Edit(f))) if self.bars[b].bar.panel.is_some() => { self.st.focus = Some(f); self.caret(b, f, x, y, false); self.blink() } _ => {} }
    }
    pub fn up(&mut self, b: usize, px: i32, py: i32, kind: u8) {
        if kind == 0 { unsafe { let _ = ReleaseCapture(); } }
        let w = &self.bars[b];
        let (x, y) = (px as f32 / w.k, py as f32 / w.k);
        if kind == 0 {
            let Some(p) = self.press.take() else { return };
            unsafe { let _ = KillTimer(Some(self.main), T_HOLD); }
            self.bars[b].bar.i.hold = None;
            if self.bars[b].bar.i.lift.take().is_some() { self.bars[b].need = true; return }
            self.bars[b].bar.drag = None;
            self.bars[b].need = true;
            if p.moved { return }
            if let (Some((q, a)), true) = (p.hit, p.b == b) { if q.has(x, y) {
                match a { A::CallVol(k) => if let Some(p) = self.st.call.as_ref().and_then(|c| c.sala.as_ref()).and_then(|s| s.people.get(k as usize)) { discord::send(discord::Cmd::Vol(p.id.clone(), p.vol)) }, A::CallAll => {} A::Seek => { let m = self.st.media.as_ref().map_or(0.0, |m| m.dur); let _ = self.media.send(media::Cmd::Seek(((x - q.x) / q.w).clamp(0.0, 1.0) as f64 * m)); } A::Opacity | A::Hue | A::ZGap | A::ZCut(_) | A::Ink(_) | A::AirAmt | A::BeatAmt | A::WallS(_) => {} A::Edit(_) if self.bars[b].bar.panel.is_some() => {} _ => self.act(b, a, false) }
            } }
            return;
        }
        if kind == 1 && self.panel_is(&[P::Launcher]) {
            let a = under(&self.bars[b].bar.i.hits, x, y);
            if matches!(a, Some(A::All(_) | A::Res(_) | A::App(_))) || self.st.ctx.is_some() { return self.ctx_open(a, (x, y)) }
        }
        let w = &self.bars[b];
        match (w.bar.at(x, y).map(|h| h.1), kind) {
            (Some(A::App(k)), 1) => if let Some(a) = self.st.apps.get(k) { self.st.menu_app = a.key.clone(); self.open_panel_on(b, P::AppMenu) },
            (Some(A::App(k)), 2) => if let Some(a) = self.st.apps.get(k) { shell::open(&a.launch) },
            (Some(A::Win(h)), 2) => shell::close(h),
            (Some(A::TaskView), 1) => self.open_panel_on(b, P::Zones),
            (Some(A::Win(_) | A::WinX(_) | A::TileApp(_) | A::None), _) => {}
            (Some(a @ A::TrayI(_)), 1) => self.act(b, a, true),
            (_, 1) if self.bars[b].bar.panel.is_none() => self.open_panel_on(b, P::Ajustes),
            // En el hueco de un panel: su aspecto
            (None | Some(A::Island(_)), 1) if self.bars[b].bar.panel.and_then(panels::fam).is_some() => self.act(b, A::Open(P::Look), false),
            _ => {}
        }
    }
    fn slide(&mut self, q: R, a: A, x: f32, y: f32) {
        // Los que son más altos que anchos suben y bajan
        let mut v = if q.h > q.w * 1.5 { 1.0 - (y - q.y) / q.h } else { (x - q.x) / q.w }.clamp(0.0, 1.0);
        // En el diseño de esferas se gira alrededor del centro
        if (q.w - q.h).abs() < 1.0 && q.w > 80.0 { let t = ((x - q.cx()).atan2(-(y - q.cy())) / std::f32::consts::TAU + 1.0).fract(); v = (((t + 0.375).fract()) / 0.75).clamp(0.0, 1.0); if (t + 0.375).fract() > 0.875 { v = 0.0 } }
        match a {
            A::Vol => { if let Some(d) = &self.audio { d.set(v) } self.st.vol = v; self.st.mute = v < 0.005 }
            A::MusVol => self.mus_put(v),
            A::Bright => { self.st.sys.bright = Some(v); let _ = self.sys.send(sysinfo::Cmd::Bright(v)); }
            A::CallAll => { if let Some(c) = &mut self.st.call { c.eco.vol = v } llamada::send(llamada::Cmd::Vol(v)) }
            A::CallVol(k) => if let Some(p) = self.st.call.as_mut().and_then(|c| c.sala.as_mut()).and_then(|s| s.people.get_mut(k as usize)) { p.vol = v * 200.0 },
            A::Seek => if let Some(m) = &mut self.st.media { m.pos = v as f64 * m.dur; m.at = Some(Instant::now()) },
            A::ZGap => { self.st.cfg.zone_gap = (v * 32.0).round() as u8; self.dirty_cfg = true }
            A::ZCut(k) => if let (Some((b, _)), Some((_, t))) = (self.open_panel(), &mut self.st.zed) {
                let c = self.bars[b].bar.i.canvas;
                if let Some(z) = t.cuts().get(k) { t.slide(k, if z.columnas { ((x - c.x) / c.w - z.q[0]) / z.q[2] } else { ((y - c.y) / c.h - z.q[1]) / z.q[3] }) }
            },
            A::Hue => { self.st.cfg.hue = v; self.st.cfg.tone = 8; self.dirty_cfg = true }
            A::Opacity => { self.st.cfg.opacity = 0.5 + v * 0.5; self.dirty_cfg = true }
            A::AirAmt => { self.st.cfg.air_amt = v; self.dirty_cfg = true }
            A::BeatAmt => { self.st.cfg.beat_amt = v; self.dirty_cfg = true }
            A::Ink(k) => {
                self.dirty_cfg = true;
                if self.st.ink >= 3 {
                    let i = (self.st.ink as usize - 3) % 5;
                    if let (Some(s), true) = (self.scene(), k < 3) { s.cols[i][k as usize] = v }
                    self.wall_sync()
                } else {
                    let base = crate::walls::hsv_of(accent(&self.st.cfg));
                    let c = self.ink();
                    // Tocar el color lo suelta del acento, partiendo de él
                    if k < 3 && !c.own { c.own = true; [c.h, c.s, c.v] = base }
                    match k { 0 => c.h = v, 1 => c.s = v, 2 => c.v = v, 3 => c.a = v, 4 => c.w = v, _ => c.sp = v }
                }
            }
            A::WallS(k) => { if let Some(s) = self.scene() { match k { 0 => s.speed = v, 1 => s.amount = v, _ => s.light = v.max(0.1) } } self.dirty_cfg = true; self.wall_sync() }
            _ => {}
        }
        self.dirty();
    }
    pub fn wheel(&mut self, b: usize, px: i32, py: i32, delta: f32) {
        let w = &mut self.bars[b];
        let (x, y) = (px as f32 / w.k, py as f32 / w.k);
        w.need = true;
        if let Some(p) = w.bar.panel {
            self.st.ctx = None; self.st.modo_open = false;
            if p == P::Music && self.st.media.is_some() { let v = (self.st.mus_vol.unwrap_or(1.0) + delta * 0.02).clamp(0.0, 1.0); self.mus_put(v); self.dirty(); return }
            if matches!(p, P::Control | P::Music) || p.host() != Isl::Status && w.bar.at(x, y).is_some_and(|h| h.1 == A::Open(P::Control)) { let v = (self.st.vol + delta * 0.02).clamp(0.0, 1.0); if let Some(a) = &self.audio { a.set(v) } return }
            let s = w.bar.i.scroll.entry(p).or_default();
            s.0 = (s.0 - delta * 88.0).clamp(0.0, s.2);
            return;
        }
        // Sobre lo que contesta Claude: se baja el texto, y se queda mientras se lee
        if let Some(c) = &mut self.st.ia { if w.bar.isl.iter().any(|i| i.id == Isl::Hub && i.shown && x >= i.x.v && x < i.x.v + i.w.v && i.h.v > BAR + 20.0) {
            let (goal, at, most) = c.roll.get();
            c.roll.set(((goal - delta * 51.0).clamp(0.0, most), at, most));
            if let Some((_, e)) = &mut c.end { *e = (*e).max(Instant::now() + Duration::from_secs(8)) }
            if let Some(q) = &mut c.q { q.at = Instant::now() }
            return self.dirty()
        } }
        if w.bar.peek.v > 0.0 && w.bar.peek.q.has(x, y) { return }
        // Sobre una app: solo su volumen. En cualquier otra parte: el general.
        if let Some((_, A::App(k))) = w.bar.at(x, y) {
            let Some(app) = self.st.apps.get(k) else { return };
            let (exe, icon) = (app.exe.to_lowercase(), app.icon.clone());
            if spoty(&exe) && crate::spoti::has_vol() { return crate::spoti::vol(crate::spoti::Vol::Step(delta * 0.02)) }
            if let Some(v) = self.audio.as_ref().and_then(|a| a.app(delta * 0.02, |p| !exe.is_empty() && shell::pid_exe(p).to_lowercase() == exe)) { self.osd(Some(icon), v, false, false) }
            return;
        }
        let v = (self.st.vol + delta * 0.02).clamp(0.0, 1.0);
        if let Some(a) = &self.audio { a.set(v) }
        self.st.vol = v;
        self.osd(None, v, false, false);
    }
    /// Las teclas de volumen, de dos en dos como Windows.
    fn vol_key(&mut self, d: i8) {
        let Some(a) = &self.audio else { return };
        let (v, mu) = a.get();
        let (v, mu) = if d == 0 { a.mute(!mu); (v, !mu) } else { let v = ((v * 50.0).round() / 50.0 + d as f32 * 0.02).clamp(0.0, 1.0); a.set(v); a.mute(false); (v, false) };
        self.st.vol = v; self.st.mute = mu;
        if self.panel_is(&[P::Control]) { self.dirty() } else { self.osd(None, v, mu, false) }
    }
    /// Volumen de quien pone la música: el suyo propio si es Spotify; si no, el que Windows le da a esa app.
    fn mus_exe(&self) -> Option<String> { let m = self.st.media.as_ref()?; let p = self.player(); Some(if p.is_empty() && m.app.to_lowercase().contains("spotify") { r"\spotify.exe".into() } else { p }) }
    fn mus_read(&mut self) {
        let Some(e) = self.mus_exe() else { return };
        if spoty(&e) && crate::spoti::has_vol() { return crate::spoti::vol(crate::spoti::Vol::Read) }
        self.st.mus_vol = self.audio.as_ref().and_then(|a| a.app_get(|p| !e.is_empty() && shell::pid_exe(p).to_lowercase() == e));
    }
    fn mus_put(&mut self, v: f32) {
        let Some(e) = self.mus_exe() else { return };
        self.st.mus_vol = Some(v);
        if spoty(&e) && crate::spoti::has_vol() { crate::spoti::vol(crate::spoti::Vol::Set(v)) }
        else if let Some(a) = &self.audio { a.app_put(Ok(v), |p| !e.is_empty() && shell::pid_exe(p).to_lowercase() == e); }
    }
    fn caret(&mut self, b: usize, f: Field, x: f32, y: f32, drag: bool) {
        let Some(q) = self.bars[b].bar.i.fields.iter().find(|q| q.f == f) else { return };
        let i = self.g.hit(&self.st.edit_ref(f).text, x - q.x, y - q.y, q.w, q.size, q.weight, q.multi);
        self.st.edit(f).mv(i, drag || unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0);
        self.bars[b].bar.i.blink = true;
        self.dirty();
    }

    // ── Teclado ──
    pub fn key(&mut self, vk: VIRTUAL_KEY) -> bool {
        if self.mid.is_some() { return self.mid_key(vk) }
        let Some((b, p)) = self.open_panel() else { return false };
        let (ctrl, shift) = unsafe { (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0) };
        self.dirty();
        if let Some(done) = self.ctx_key(b, vk, shift) { return done }
        if self.st.modo_open && vk == VK_ESCAPE { self.st.modo_open = false; return true }
        if vk == VK_ESCAPE { match p { P::Launcher if !self.st.search.text.is_empty() => { self.st.search.set(""); self.st.results.clear() } P::Calendar if !self.st.cal_ed.text.is_empty() => self.st.cal_ed.set(""), P::ModoWeb if self.st.web_at.is_some() => { self.st.web_at = None; self.st.focus = None } _ => self.close_panel(true) } return true }
        if p == P::Launcher && !self.st.results.is_empty() {
            let n = self.st.results.len();
            match vk {
                VK_DOWN => { self.st.sel = (self.st.sel + 1) % n; self.see(b); return true }
                VK_UP => { self.st.sel = (self.st.sel + n - 1) % n; self.see(b); return true }
                VK_RETURN => { self.act(b, A::Res(self.st.sel), false); return true }
                _ => {}
            }
        }
        if p == P::Calc { let c = match vk { VK_BACK => '<', VK_RETURN => '=', VK_DELETE => 'C', _ if ctrl && vk.0 == b'C' as u16 => { if let Some(v) = calc(&self.st.calc) { shell::copy(&fmt_num(v)) } return true } _ => return false }; self.act(b, A::Key(c), false); return true }
        let Some(f) = self.st.focus else { return false };
        self.bars[b].bar.i.blink = true;
        let g = &self.g;
        let line = self.bars[b].bar.i.fields.iter().find(|q| q.f == f).map(|q| (q.w, q.size, q.weight));
        let has_key = self.st.ol_key;
        let e = self.st.edit(f);
        let old = e.text.len();
        match vk {
            VK_UP if f == Field::Note && ctrl => e.par_up(shift),
            VK_DOWN if f == Field::Note && ctrl => e.par_down(shift),
            VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT if f == Field::Note => if let Some((w, s, we)) = line {
                let (x, y, lh) = g.spot(&e.text, e.caret, w, s, we, true);
                let x = e.goal.unwrap_or(x);
                let n = match vk { VK_UP => -1.0, VK_DOWN => 1.0, VK_PRIOR => -10.0, _ => 10.0 };
                let to = y + lh * (0.5 + n);
                // Más allá de la primera o la última línea: al principio o al final
                let t = if to < 0.0 { 0 } else { g.hit(&e.text, x, to, w, s, we, true) };
                e.mv(t, shift);
                e.goal = Some(x)
            },
            VK_TAB if matches!(f, Field::Cid | Field::Sec) => { self.st.focus = Some(if f == Field::Cid { Field::Sec } else { Field::Cid }); self.dirty(); return true }
            VK_TAB if matches!(f, Field::OlMod | Field::OlKey) => { self.st.focus = Some(if f == Field::OlMod && !has_key { Field::OlKey } else { Field::OlMod }); self.dirty(); return true }
            // Lo secreto no se copia
            _ if ctrl && matches!(f, Field::Sec | Field::OlKey) && matches!(vk.0 as u8, b'C' | b'X') => return true,
            VK_RETURN => match f { Field::OlMod if !has_key => { self.st.focus = Some(Field::OlKey); self.dirty(); return true } Field::OlMod | Field::OlKey => { self.act(b, A::OlTest, false); return true } Field::Dm => { self.act(b, A::CallSay, false); return true } Field::Cid => { self.st.focus = Some(Field::Sec); self.dirty(); return true } Field::Sec => { self.act(b, A::CallLink, false); return true } Field::Note => e.insert("\n"), Field::Todo => { self.act(b, A::TodoAdd, false); return true } Field::Cal => { self.act(b, A::EvAdd, false); return true } Field::Zone => { self.act(b, A::ZSave, false); return true } Field::Modo => { self.act(b, A::Back, false); return true } Field::Web => { self.act(b, A::WebOk, false); return true } _ => {} },
            _ => if !write(e, vk, ctrl, shift, f == Field::Note) { return false },
        }
        if e.text.len() != old || (ctrl && matches!(vk.0 as u8, b'V' | b'X' | b'Z' | b'Y')) { self.changed(f) }
        true
    }
    pub fn char(&mut self, c: char) {
        if self.mid.is_some() { if !c.is_control() && self.mid_is(Face::Find) { self.st.search.insert(c.encode_utf8(&mut [0; 4])); self.mid_typed() } return }
        let Some((b, p)) = self.open_panel() else { return };
        if c.is_control() { return }
        if p == P::Calc { let c = match c { '*' | 'x' => '×', '/' => '÷', '-' => '−', '.' => ',', c => c }; if "0123456789+−×÷(),%=^".contains(c) { self.act(b, A::Key(c), false) } return }
        let Some(f) = self.st.focus else { return };
        self.st.edit(f).insert(c.encode_utf8(&mut [0; 4]));
        self.bars[b].bar.i.blink = true;
        self.changed(f);
        self.dirty();
    }
    fn changed(&mut self, f: Field) {
        match f {
            Field::Modo => { let n: String = self.st.modo_ed.text.trim().chars().take(24).collect(); if let Some(m) = self.st.med.and_then(|k| self.st.cfg.modos.get_mut(k)) { m.name = if n.is_empty() { "Modo".into() } else { n }; self.dirty_cfg = true } }
            Field::Search => { self.st.ctx = None; self.st.run_search(); if let Some((b, _)) = self.open_panel() { self.bars[b].bar.i.scroll.remove(&P::Launcher); } }
            Field::OlMod | Field::OlKey => { self.st.ol_n += 1; self.st.ol_test = Default::default() }
            Field::Note => { let t = self.st.note_ed.text.clone(); if let Some(n) = self.st.notes.get_mut(self.st.note_i) { n.text = t; self.dirty_note = true; self.st.saved = false } }
            _ => {}
        }
    }
    fn see(&mut self, b: usize) { let y = self.st.sel as f32 * 44.0; let s = self.bars[b].bar.i.scroll.entry(P::Launcher).or_default(); if y < s.0 { s.0 = y } if y + 44.0 > s.0 + 338.0 { s.0 = y + 44.0 - 338.0 } }

    // ── Acciones ──
    pub fn act(&mut self, b: usize, a: A, right: bool) {
        self.dirty();
        let cfg = |s: &mut Self| s.dirty_cfg = true;
        match a {
            A::None | A::Install | A::Vol | A::MusVol | A::Bright | A::Seek | A::Opacity | A::Hue | A::ZGap | A::ZCut(_) | A::Ink(_) | A::AirAmt | A::BeatAmt | A::WallS(_) | A::Zone(..) => {}
            A::Island(_) => {}
            A::Open(P::Look) if self.open_panel().and_then(|(_, p)| panels::fam(p)).is_some() => { self.st.look_fam = true; self.st.look = self.open_panel().and_then(|(_, p)| panels::fam(p)).unwrap_or(0); let d = self.st.cfg.look_of(panels::FAMS[self.st.look].0); self.open_panel_on(b, P::Look); for x in &mut self.bars { x.bar.i.slide = d as f32 } }
            A::Open(p) => if p == P::Look { self.st.look_fam = false; if self.panel_is(&[p]) { self.close_panel(true) } else { self.open_panel_on(b, p) } } else if self.panel_is(&[p]) { self.close_panel(true) } else { if p == P::Calendar { self.st.cal_day = self.st.now.date; self.st.cal_month = Date { d: 1, ..self.st.now.date } } self.open_panel_on(b, p) },
            A::Edit(Field::Search) => self.open_panel_on(b, P::Launcher),
            A::Edit(_) => {}
            // Aspecto vuelve al panel del que se estaba eligiendo el diseño
            A::Back if self.panel_is(&[P::Ink]) && self.st.ink == 1 => self.open_panel_on(b, P::AjVentanas),
            A::Back if self.panel_is(&[P::Look]) && self.st.look_fam => { let p = panels::FAMS[self.st.look % panels::FAMS.len()].0; self.open_panel_on(b, p) }
            A::Back => match self.open_panel() { Some((b, p)) => match p.parent() { Some(q) => self.open_panel_on(b, q), None => self.close_panel(true) }, None => {} },
            A::App(k) => {
                let Some(app) = self.st.apps.get(k).cloned() else { return };
                let fg = if self.open_panel().is_some() { self.prev_fg } else { self.st.active };
                match app.wins.as_slice() {
                    [] => { self.close_panel(false); self.used(&app.launch, ""); shell::open(&app.launch) }
                    [w] => { self.close_panel(false); if w.0 == fg && unsafe { !IsIconic(shell::h(w.0)).as_bool() } { if !self.fx_min(w.0) { shell::minimize(w.0) } } else { self.raise(w.0) } }
                    _ => if self.panel_is(&[P::AppMenu]) && self.st.menu_app == app.key { self.close_panel(true) } else { self.st.menu_app = app.key; self.open_panel_on(b, P::AppMenu) },
                }
            }
            A::TaskView => { self.close_panel(false); hook::win_combo(VK_TAB.0) }
            A::Prev => { let _ = self.media.send(media::Cmd::Prev); }
            A::Next => { let _ = self.media.send(media::Cmd::Next); }
            A::Play => { if let Some(m) = &mut self.st.media { m.pos = m.now_pos(); m.at = Some(Instant::now()); m.playing = !m.playing } let _ = self.media.send(media::Cmd::Play); }
            A::Shuffle => { let _ = self.media.send(media::Cmd::Shuffle); }
            A::Repeat => { let _ = self.media.send(media::Cmd::Repeat); }
            A::Mute => if let Some(d) = &self.audio { d.mute(!self.st.mute) },
            A::Wifi => match self.st.sys.wifi_on { Some(v) => { self.st.sys.wifi_on = Some(!v); let _ = self.sys.send(sysinfo::Cmd::Wifi(!v)); } None => self.go("ms-settings:network-status") },
            A::Bt => match self.st.sys.bt_on { Some(v) => { self.st.sys.bt_on = Some(!v); let _ = self.sys.send(sysinfo::Cmd::Bt(!v)); } None => self.go("ms-settings:bluetooth") },
            A::Net => self.go(if self.st.sys.wifi { "ms-availablenetworks:" } else { "ms-settings:network-status" }),
            A::Settings => self.go("ms-settings:"),
            A::Tile(t) => match t {
                0 => self.go("ms-settings:network-airplanemode"), 1 => self.go("ms-settings:powersleep"), 2 => self.go("ms-settings:nightlight"),
                3 => self.act(b, A::Mosaic, false),
                4 => self.go("ms-settings:network-mobilehotspot"), 5 => self.go("ms-settings:network-vpn"),
                6 => { self.close_panel(true); hook::win_combo(b'P' as u16) } 7 => { self.close_panel(true); hook::win_combo(b'K' as u16) }
                8 => self.go("ms-screenclip:"), 9 => self.go("ms-screenclip:?type=recording"), 10 => self.go("ms-settings:sound"),
                11 => unsafe { self.close_panel(false); let _ = windows::Win32::System::Shutdown::LockWorkStation(); },
                20 => self.go("ms-settings:bluetooth"), _ => self.go("ms-settings:notifications"),
            },
            A::TimerGo => { let t = &mut self.st.timer; if t.end.is_some() { t.left = t.remaining(); t.end = None } else { t.end = Some(Instant::now() + Duration::from_secs_f64(t.left.max(1.0))) } }
            A::TimerReset => { let t = &mut self.st.timer; t.end = None; t.left = t.total as f64 }
            A::TimerAdj(d) => { let m = (self.st.cfg.timer_min as i32 + d).clamp(5, 180) as u32; self.st.cfg.timer_min = m; self.st.timer = Timer { total: m * 60, left: m as f64 * 60.0, end: None }; cfg(self) }
            A::Todo(k) => if let Some(t) = self.st.cfg.todos.get_mut(k) { t.done = !t.done; cfg(self) },
            A::TodoDel(k) => if k < self.st.cfg.todos.len() { self.st.cfg.todos.remove(k); cfg(self) },
            A::TodoAdd => { let t = self.st.todo_ed.text.trim().to_string(); if !t.is_empty() { self.st.cfg.todos.retain(|t| !t.done || self.st.cfg.anim == 99); self.st.cfg.todos.insert(0, Todo { text: t, done: false }); self.st.todo_ed.set(""); cfg(self) } }
            A::Day(d) => { self.st.cal_day = d; self.st.cal_month = Date { d: 1, ..d }; if !self.panel_is(&[P::Calendar]) { self.open_panel_on(b, P::Calendar) } }
            A::Month(n) => self.st.cal_month = self.st.cal_month.month_add(n),
            A::EvAdd => {
                let p = parse_event(&self.st.cal_ed.text, self.st.now);
                if p.title.is_empty() && p.date.is_none() { return }
                let title = if p.title.is_empty() { "Recordatorio".into() } else { p.title };
                let date = p.date.unwrap_or(self.st.cal_day);
                let id = self.st.cfg.events.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                self.st.cfg.events.push(crate::state::Event { id, title, date, time: p.time, done: false, rang: false, end: p.end, rep: p.rep, ticks: vec![], seen: None });
                self.st.cal_ed.set(""); self.st.cal_day = date; self.st.cal_month = Date { d: 1, ..date }; cfg(self)
            }
            A::EvTick(id) => { let d = self.st.cal_day; if let Some(e) = self.st.cfg.events.iter_mut().find(|e| e.id == id) { e.tick(d); cfg(self) } },
            A::EvDel(id) => { self.st.cfg.events.retain(|e| e.id != id); cfg(self) }
            A::Key(c) => match c {
                'C' => self.st.calc.clear(), '<' => { while self.st.calc.ends_with(' ') { self.st.calc.pop(); } self.st.calc.pop(); while self.st.calc.ends_with(' ') { self.st.calc.pop(); } }
                '=' => if let Some(v) = calc(&self.st.calc) { let r = fmt_num(v); if r != self.st.calc { self.st.tape.push((self.st.calc.clone(), r.clone())); } self.st.calc = r },
                '+' | '−' | '×' | '÷' => { while self.st.calc.ends_with(' ') { self.st.calc.pop(); } if self.st.calc.ends_with(['+', '−', '×', '÷']) { self.st.calc.pop(); } else if !self.st.calc.is_empty() { self.st.calc.push(' ') } self.st.calc.push(c); self.st.calc.push(' ') }
                c => if self.st.calc.chars().count() < 60 { self.st.calc.push(c) },
            },
            A::Route(i, o) => if let Some(x) = &mut self.st.gx {
                let v = &mut x.on[i as usize][o as usize];
                *v = !*v;
                self.st.gx_seq += 1; self.st.gx_dirty = true; self.st.gx_note = None;
                goxlr::send(goxlr::Cmd::Route(self.st.gx_seq, x.serial.clone(), i, o, *v))
            },
            A::RouteSave => if let Some(x) = &self.st.gx { self.st.gx_seq += 1; goxlr::send(goxlr::Cmd::Save(self.st.gx_seq, x.serial.clone())) },
            A::Go(k) => self.mid_go(k, 0),
            A::Mode(k) => { self.st.mode = k; self.mid_typed() }
            A::MidX => self.mid_close(true),
            A::Ctx(k) => self.ctx_do(b, k as usize),
            A::CtxX => self.st.ctx = None,
            A::Keys => self.mid_open(Face::Keys),
            A::Tape(k) => if let Some(t) = self.st.tape.get(k) { self.st.calc = t.1.clone() },
            A::All(k) => if let Some(e) = self.st.all_apps.get(k) { let l = e.launch.clone(); self.close_panel(false); self.used(&l, ""); shell::open(&l) },
            A::Res(k) => if let Some(e) = self.st.results.get(k).cloned() {
                let typed = self.st.search.text.clone();
                self.close_panel(e.icon == "calc");
                if !matches!(e.icon.as_str(), "calc" | "web") { self.used(&e.launch, &typed) }
                match e.icon.as_str() { "calc" => { shell::copy(&e.name); self.toast(ToastKind::Info, "calc", "Copiado", &e.name, "Ya puedes pegarlo", 2) } "web" => { let q: String = e.name.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect(); shell::open(&format!("https://www.google.com/search?q={q}")) } _ => shell::open(&e.launch) }
            },
            A::Ask(k) => if k == 0 { self.close_panel(false); unsafe { let _ = windows::Win32::System::Shutdown::LockWorkStation(); } } else { self.st.ask = Some(k) },
            A::No => self.st.ask = None,
            A::Yes => { let k = self.st.ask.take(); self.close_panel(false); self.save_session(); match k { Some(1) => { std::thread::spawn(|| unsafe { let _ = windows::Win32::System::Power::SetSuspendState(false, false, false); }); } Some(2) => power("/r"), Some(3) => power("/s"), _ => {} } }
            A::Win(w) => { self.close_panel(false); for b in &mut self.bars { b.bar.peek.v = 0.0 } self.raise(w) }
            A::WinX(w) => shell::close(w),
            A::NewWin => { let l = crate::panels::menu_app(&self.st).map(|a| a.launch.clone()); self.close_panel(false); if let Some(l) = l { shell::open(&l) } }
            A::CloseAll => { for w in crate::panels::menu_app(&self.st).map(|a| a.wins.clone()).unwrap_or_default() { shell::close(w.0) } self.close_panel(true) }
            A::PinIt => {
                if let Some(a) = crate::panels::menu_app(&self.st).cloned() {
                    let pins = self.st.cfg.pins.get_or_insert_with(Vec::new);
                    if a.pinned { pins.retain(|p| p.launch != a.launch) } else if !a.launch.is_empty() { pins.push(Pin { name: a.name, launch: a.launch, exe: a.exe, aumid: a.aumid }) }
                    cfg(self); self.close_panel(true); self.refresh_windows()
                }
            }
            A::NotifClear => { let _ = self.notif.send(notif::Cmd::Clear); self.st.notifs.clear() }
            A::NotifX(id) => { let _ = self.notif.send(notif::Cmd::Remove(id)); self.st.notifs.retain(|n| n.id != id) }
            A::NotifGo(k) => if let Some(n) = self.st.notifs.get(k).cloned() { self.close_panel(false); self.open_app(&n.aumid); self.act(b, A::NotifX(n.id), false) },
            A::ToastGo if self.go_note.is_some() => { let p = self.go_note.take(); self.st.toast = None; self.show_note(b, p) }
            A::ToastGo => { let n = self.st.notifs.iter().find(|n| n.id == self.toast_id).cloned(); self.st.toast = None; if let Some(n) = n { self.open_app(&n.aumid); self.act(b, A::NotifX(n.id), false) } }
            A::ToastX => self.st.toast = None,
            A::UpdLook => self.upd_look(true),
            A::UpdNow => { self.open_panel_on(b, P::Update); self.upd_look(true) }
            A::UpdAuto => { self.st.cfg.updates ^= true; self.dirty_cfg = true }
            A::UpdGo => if let Some(l) = self.st.upd.rel.clone().filter(|_| !self.st.upd.busy()) { self.st.toast = None; self.st.upd.step = Step::Down(0.0); actualiza::fetch(l); if !self.panel_is(&[P::Update]) { self.open_panel_on(b, P::Update) } }
            A::ToastCopy => if let Some(t) = &mut self.st.toast { porta::copy(&t.title, true); t.copied = true; t.until = Instant::now() + Duration::from_secs(2) },
            A::ResumeYes => { self.st.toast = None; let s = std::mem::take(&mut self.prev_session); shell::restore(s, vec![]) }
            A::ResumeNo => self.st.toast = None,
            A::EncGo(k) => { let p = self.st.encargos.get(k as usize).and_then(|e| e.end.as_ref()?.2.clone()); self.show_note(b, p) }
            A::EncX(k) => if (k as usize) < self.st.encargos.len() { let e = self.st.encargos.remove(k as usize); e.halt(); if self.st.encargos.is_empty() && self.bars.get(b).is_some_and(|b| b.bar.panel == Some(P::Encargos)) { self.close_panel(false) } self.dirty() },
            A::Note(k) => { if self.dirty_note { self.save_note() } if let Some(n) = self.st.notes.get(k) { let t = n.text.clone(); self.st.note_i = k; self.st.note_ed.set(&t); self.st.focus = Some(Field::Note); self.blink() } }
            A::NoteNew => {
                if self.dirty_note { self.save_note() }
                let path = self.note_path();
                self.st.notes.insert(0, Note { path, text: String::new() });
                self.st.note_i = 0; self.st.note_ed.set(""); self.st.focus = Some(Field::Note); self.blink()
            }
            A::NoteDel => if self.st.note_i < self.st.notes.len() {
                // A la papelera de Windows, no borrado definitivo
                let n = self.st.notes.remove(self.st.note_i); self.dirty_note = false; recycle(&n.path);
                self.st.note_i = self.st.note_i.min(self.st.notes.len().saturating_sub(1));
                let t = self.st.notes.get(self.st.note_i).map_or(String::new(), |n| n.text.clone()); self.st.note_ed.set(&t)
            },
            A::TrayI(k) => if let Some(t) = self.st.tray.get(k).cloned() { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } if right { self.tray_menu = true } else { self.close_panel(false) } tray::click(&t, p.x, p.y, right, false) },
            A::Accent(k) => { let o = self.st.cfg.look(); self.st.cfg.accent = k; cfg(self); self.melt_from(b, o) }
            A::Anim(k) => { self.st.cfg.anim = k; cfg(self) }
            A::Design(d) => { let p = panels::FAMS[self.st.look % panels::FAMS.len()].0; let n = (self.st.cfg.look_of(p) as i8 + d).rem_euclid(panels::DESIGNS.len() as i8) as u8; self.st.cfg.set_look(p, n); cfg(self) }
            A::DesignAt(d) => { self.st.cfg.set_look(panels::FAMS[self.st.look % panels::FAMS.len()].0, d); cfg(self) }
            A::DesignAll => { let d = self.st.cfg.look_of(panels::FAMS[self.st.look % panels::FAMS.len()].0); for f in panels::FAMS { self.st.cfg.set_look(f.0, d) } cfg(self) }
            A::LookOf(k) => self.st.look = k as usize,
            A::AltTab(k) => { self.st.cfg.alt = k; hook::ALTTAB.store(k < 3, Relaxed); cfg(self) }
            A::Disk(c) => { self.close_panel(false); shell::open(&format!("{c}:\\")) }
            A::Popups => { self.st.cfg.popups ^= true; cfg(self); self.banner_sync() }
            A::Bub(k) => { self.st.cfg.bub = k; self.burs.clear(); cfg(self) }
            A::Voice => { self.st.cfg.voice ^= true; hook::VOICE.store(self.st.cfg.voice, Relaxed); cfg(self); self.live_sync() }
            A::CallAll | A::CallVol(_) => {}
            A::CallMic => { let v = !self.st.call.as_ref().is_some_and(|c| c.mic_off); self.call_mic(v) }
            A::CallDeaf => { let v = !self.st.call.as_ref().is_some_and(|c| c.deaf); self.call_deaf(v) }
            A::CallSee => { self.close_panel(false); match llamada::window(&self.st) { Some(w) => self.raise(w), None => if let Some(a) = self.st.apps.iter().find(|a| llamada::is(&a.exe)) { shell::open(&a.launch) } } }
            A::Ia => if self.st.cfg.ia { self.ia_onoff(false) } else if ia::find().is_some() && oreja::trusted() { self.ia_onoff(true) } else { self.st.prep.quiere = true; self.open_panel_on(b, P::AjIa) }
            A::PrepAll => { self.st.prep.hecho.clear(); self.st.prep.auto = true; self.st.prep.quiere = true; self.prep_next() }
            A::PrepGo(k) => if let Some(p) = prepara::PASOS.get(k as usize).copied() {
                if p == prepara::Paso::Micro { if let prepara::Est::Mal(e) = self.st.prep.es(p) { let s = if e.contains("deja") { "ms-settings:privacy-microphone" } else { "ms-settings:sound" }; self.st.prep.est[p as usize] = prepara::Est::Falta("Cuando lo tengas, pulsa y di algo".into()); self.dirty(); return shell::open(s) } }
                self.prep_go(p)
            }
            A::PrepStop => { prepara::para(); self.st.prep.auto = false; self.dirty() }
            // Encenderlo se pregunta: es dejarle ver y tocar lo demás
            A::IaFree => if self.st.cfg.ia_libre { self.free(false) } else if self.st.ia.as_ref().is_none_or(|c| c.end.is_some()) {
                self.close_panel(false);
                self.ia_open("Modo libre");
                self.ia_q(match self.st.cfg.pide() { 0 => LIBRE_AVISO.into(), 1 => LIBRE_AVISO.replace("enviar, comprar", "comprar"), _ => LIBRE_AVISO.replace("Antes de enviar, comprar, borrar o dar permisos preguntará, y Escape lo para todo", "Con el modo YOLO no preguntará nada; Escape lo para todo") }, vec!["Encenderlo".into(), "Ahora no".into()], channel().0, Some(ia::Haz::Libre))
            }
            // Bajar es al momento; para quitar preguntas se avisa antes
            A::IaPide(k) => if k == self.st.cfg.pide() {} else if k < self.st.cfg.pide() { self.pide(k) } else if self.st.ia.as_ref().is_none_or(|c| c.end.is_some()) {
                self.close_panel(false);
                self.ia_open(if k == 1 { "Modo turbo" } else { "Modo YOLO" });
                self.ia_q(if k == 1 { TURBO_AVISO } else { YOLO_AVISO }.into(), vec!["Encenderlo".into(), "Ahora no".into()], channel().0, Some(if k == 1 { ia::Haz::Turbo } else { ia::Haz::Yolo }))
            }
            A::IaModel(k) => if let Some(m) = ia::MODELS.get(k as usize).filter(|m| m.0 != self.st.cfg.ia_modelo) {
                if self.st.ia.as_ref().is_some_and(|c| c.end.is_none()) { self.ia_stop() }
                self.st.cfg.ia_modelo = m.0.into(); cfg(self);
                // En conversación, `live_sync` ya cambia el que hay por el nuevo; pararlo antes arrancaría uno de más
                if self.st.cfg.ia_vivo == 0 { ia::send(ia::Cmd::Stop) }
                self.ear_sync(); self.live_sync(); self.sigue()
            }
            // Con Ollama a medio rellenar sigue contestando Claude
            A::IaFuente(k) => if k != self.st.cfg.ia_fuente {
                if self.st.ia.as_ref().is_some_and(|c| c.end.is_none()) { self.ia_stop() }
                self.ol_done();
                self.st.cfg.ia_fuente = k; cfg(self);
                self.st.focus = (k == 1).then_some(if self.st.cfg.ia_ollama.is_empty() { Some(Field::OlMod) } else if !self.st.ol_key { Some(Field::OlKey) } else { None }).flatten();
                self.blink();
                self.ia_again()
            },
            A::OlSug(k) => if let Some(m) = crate::ollama::SUGIERE.get(k as usize) { self.st.ol_mod_ed.set(m); self.changed(Field::OlMod); if !self.st.ol_key { self.st.focus = Some(Field::OlKey); self.blink() } },
            A::OlTest => {
                self.ol_done();
                if !self.st.ol_key || self.st.cfg.ia_ollama.is_empty() { return }
                self.st.focus = None;
                self.st.ol_n += 1; self.st.ol_test = crate::ollama::Prueba::Va;
                crate::ollama::test(self.st.ol_n, self.st.cfg.ia_ollama.clone())
            }
            A::OlForget => { if crate::ollama::set_key(None) { self.st.ol_key = false; self.st.ol_n += 1; self.st.ol_test = Default::default(); self.ia_again() } }
            A::OlSite => { self.close_panel(false); shell::open("https://ollama.com/settings/keys") }
            A::IaAprende(k) => { if k == 2 { self.st.cfg.apodos.clear() } else { self.st.cfg.ia_aprende = k == 1 } cfg(self) }
            A::IaLaya => { self.st.cfg.ia_laya ^= true; cfg(self); if !self.st.cfg.ia_laya { crate::laya::send(crate::laya::Cmd::Cierra) } }
            A::IaAyuda => { self.st.cfg.ia_ayuda ^= true; cfg(self); if !self.st.cfg.ia_ayuda { crate::carril::send(crate::carril::Cmd::Cierra) } }
            A::IaVivo(k) => if k != self.st.cfg.ia_vivo { self.st.cfg.ia_vivo = k; cfg(self); self.live_sync() },
            A::IaStop => self.ia_stop(),
            A::IaOpt(k) => self.ia_opt(k as usize),
            A::CallHang => self.obey(Orden::Cuelga),
            A::CallHush(k) => if let Some(p) = self.st.call.as_ref().and_then(|c| c.sala.as_ref()).and_then(|s| s.people.get(k as usize)) { discord::send(discord::Cmd::Hush(p.id.clone(), !p.hushed)) },
            A::CallLink => {
                let (id, sec) = (self.st.cid_ed.text.trim().to_string(), self.st.sec_ed.text.trim().to_string());
                if id.len() < 15 || sec.len() < 15 { return }
                // Que el secreto no se quede en el historial de lo copiado
                let gone: Vec<u64> = self.st.clips.iter().filter(|c| c.text.trim() == sec).map(|c| c.id).collect();
                self.st.clips.retain(|c| !gone.contains(&c.id));
                self.clip_save(gone);
                self.st.link = discord::Link::Wait; self.st.sec_ed.set(""); self.st.focus = None; self.blink();
                discord::send(discord::Cmd::Join(id, sec));
                self.dirty()
            }
            A::CallGo(k) => if let Some(s) = self.st.call.as_ref().and_then(|c| c.sala.as_ref()) { if let Some(c) = s.canales.get(k as usize).filter(|c| c.id != s.id) { discord::send(discord::Cmd::Go(c.id.clone())) } },
            A::CallChat => { self.st.chat = llamada::Escribe { wait: true, ..Default::default() }; discord::send(discord::Cmd::Chat); self.dirty() }
            A::CallSay => {
                let t = self.st.dm_ed.text.trim().to_string();
                if t.is_empty() || self.st.chat.busy() { return }
                self.st.chat.note.clear();
                if t.chars().count() > 1900 { self.st.chat.note = "Es demasiado largo para un solo mensaje".into(); return self.dirty() }
                if llamada::window(&self.st).is_none() { self.st.chat.note = "Abre la ventana de Discord para poder escribir".into(); return self.dirty() }
                self.st.chat.at = Some(Instant::now());
                discord::send(discord::Cmd::Say(t)); self.dirty()
            }
            A::CallUnlink => { discord::send(discord::Cmd::Leave); self.dirty() }
            A::CallSite => shell::open("https://discord.com/developers/applications"),
            A::WinPanels => { self.st.cfg.win_panels ^= true; hook::PANELS.store(self.st.cfg.win_panels, Relaxed); cfg(self) }
            A::WinKey => { self.st.cfg.win_key ^= true; hook::WIN_KEY.store(self.st.cfg.win_key, Relaxed); cfg(self) }
            A::Autostart => self.st.autostart = shell::autostart(Some(!self.st.autostart)),
            A::Top(t) => if self.st.cfg.top != t { self.st.cfg.top = t; cfg(self); self.close_panel(true); unsafe { let _ = PostMessageW(Some(self.main), WM_DISPLAYCHANGE, WPARAM(0), LPARAM(0)); } },
            A::Monitors => { self.st.cfg.all_monitors ^= true; cfg(self); self.close_panel(true); unsafe { let _ = PostMessageW(Some(self.main), WM_DISPLAYCHANGE, WPARAM(0), LPARAM(0)); } }
            A::Quit => unsafe { let _ = PostMessageW(Some(self.main), WM_CLOSE, WPARAM(0), LPARAM(0)); },
            A::Space(k) => if let Some(s) = self.st.cfg.spaces.get(k) { let l = s.apps.clone(); self.close_panel(false); shell::restore(l, vec![]) },
            A::SpaceSave => { let mut v = shell::capture(&self.st.apps); for p in &mut v { p.title.clear() } if v.is_empty() || self.st.cfg.spaces.len() >= 6 { return } let n = self.st.cfg.spaces.len() + 1; self.st.cfg.spaces.push(Space { name: format!("Espacio {n}"), apps: v }); cfg(self) }
            A::ClipPin(id) => { if let Some(c) = self.st.clips.iter_mut().find(|c| c.id == id) { c.pin ^= true } self.clip_save(vec![]); self.clip_show() }
            A::ClipDel(id) => { self.st.clips.retain(|c| c.id != id); self.clip_save(vec![id]); self.clip_show() }
            // La primera pulsación pregunta
            A::ClipWipe => if self.st.ask == Some(9) { self.st.ask = None; let gone = self.st.clips.iter().filter(|c| !c.pin).map(|c| c.id).collect(); self.st.clips.retain(|c| c.pin); self.clip_save(gone); self.clip_show() } else { self.st.ask = Some(9) },
            A::Clips => { self.st.cfg.clips ^= true; cfg(self) }
            A::ModoList => self.st.modo_open = !self.st.modo_open,
            A::Modo(k) => { self.st.modo_open = false; let to = if self.st.cfg.modo == Some(k) { None } else { Some(k) }; self.modo(to) }
            A::ModoEdit(k) => if let Some(m) = self.st.cfg.modos.get(k) { let n = m.name.clone(); self.st.med = Some(k); self.st.modo_ed.set(&n); goxlr::send(goxlr::Cmd::Peek); if self.st.listas.is_empty() && crate::spoti::here() { std::thread::spawn(|| post(Msg::Listas(crate::spoti::my_lists()))); } self.open_panel_on(b, P::ModoEdit) },
            A::ModoNew => if self.st.cfg.modos.len() < modos::MAX {
                let k = self.st.cfg.modos.len();
                self.st.cfg.modos.push(modos::Modo { name: format!("Modo {}", k + 1), icon: 7, ..Default::default() });
                cfg(self); self.act(b, A::ModoEdit(k), false); self.st.modo_ed.anchor = 0; self.st.focus = Some(Field::Modo); self.blink()
            },
            A::ModoDel => if let Some(k) = self.st.med.take().filter(|k| *k < self.st.cfg.modos.len()) {
                if self.st.cfg.modo == Some(k) { self.modo(None) }
                self.by = None;
                self.st.cfg.modos.remove(k);
                self.st.cfg.modo = self.st.cfg.modo.map(|m| if m > k { m - 1 } else { m });
                if self.st.cfg.modo_last > k { self.st.cfg.modo_last -= 1 }
                cfg(self); self.open_panel_on(b, P::Modos)
            },
            A::ModoIcon(i) => if let Some(m) = self.st.med.and_then(|k| self.st.cfg.modos.get_mut(k)) { m.icon = i; cfg(self) },
            A::ModoApps(on) => { let mut v: Vec<Placed> = if on { shell::capture_seen(&self.st.apps).into_iter().map(|x| x.1).collect() } else { vec![] }; for p in &mut v { if !modos::browser(p) { p.title.clear() } } if let Some(m) = self.st.med.and_then(|k| self.st.cfg.modos.get_mut(k)) { modos::keep_pages(&m.apps, &mut v); m.apps = v; cfg(self) } }
            A::WebEdit(j, k) => {
                let (j, k) = (j as usize, self.web_step(j, k));
                let Some(p) = self.st.med.and_then(|m| self.st.cfg.modos.get(m)).and_then(|m| m.apps.get(j)) else { return };
                let t = p.pages.get(k).cloned().unwrap_or_default();
                self.st.web_at = Some((j, k.min(p.pages.len()))); self.st.web_ed.set(&t); self.st.web_ed.anchor = 0; self.st.focus = Some(Field::Web); self.blink()
            }
            // Tras una nueva se queda listo para la siguiente
            A::WebOk => { let at = self.st.web_at; let new = at.zip(self.st.med).is_some_and(|((j, k), m)| !self.st.web_ed.text.trim().is_empty() && self.st.cfg.modos.get(m).and_then(|m| m.apps.get(j)).is_some_and(|p| k == p.pages.len() && k + 1 < modos::PAGES)); self.web_done(); self.st.focus = None; if let (true, Some((j, k))) = (new, at) { self.act(b, A::WebEdit(j as u8, k as u8 + 1), false) } }
            A::WebDel(j, k) => { if self.st.web_at == Some((j as usize, k as usize)) { self.st.web_at = None } let k = self.web_step(j, k); self.st.focus = None; if let Some(p) = self.st.med.and_then(|m| self.st.cfg.modos.get_mut(m)).and_then(|m| m.apps.get_mut(j as usize)) { if k < p.pages.len() { p.pages.remove(k); cfg(self) } } }
            A::ModoSet(row, d) => { modos::turn_row(&mut self.st, row, d); cfg(self) }
            A::Auto(row, d) => { rutinas::set(&mut self.st, row, d); cfg(self) }
            // Con varias pantallas el panel se queda abierto, para poder elegir la de otra
            A::Layout(k) => { let v = self.targets(b); if v.len() == 1 && self.st.screens.len() < 2 { self.close_panel(true) } self.layouts(v.into_iter().map(|m| (m, k)).collect()) }
            A::Screen(k) => { self.st.zone_to = Some(k as usize).filter(|k| *k < self.st.screens.len()); self.st.cfg.zone_all = self.st.zone_to.is_none(); if let Some(s) = self.st.zone_to.and_then(|k| self.st.screens.get(k)) { self.st.aspect = s.aspect } cfg(self) }
            A::LayoutNew => { self.st.zed = Some((None, zones::defaults()[0].tree.clone())); self.st.zone_ed.set(&format!("Plantilla {}", self.st.cfg.layouts.len() + 1)); self.st.zone_ed.anchor = 0; self.open_panel_on(b, P::ZoneEdit); self.st.focus = Some(Field::Zone); self.blink() }
            A::LayoutEdit(k) => if let Some(l) = self.st.cfg.layouts.get(k).cloned() { self.st.zed = Some((Some(k), l.tree)); self.st.zone_ed.set(&l.name); self.open_panel_on(b, P::ZoneEdit) },
            A::LayoutDel(k) => if self.st.cfg.layouts.len() > 1 && k < self.st.cfg.layouts.len() {
                self.st.cfg.layouts.remove(k);
                self.was = None;
                for v in self.st.cfg.zone_of.values_mut() { if *v == k { *v = 0 } else if *v > k { *v -= 1 } }
                for m in &mut self.st.cfg.modos { m.drop_layout(k) }
                self.screens(); cfg(self)
            },
            A::ZSplit(k, c) => if let Some((_, t)) = &mut self.st.zed { if t.rects().len() < 12 { t.split(k, c) } },
            A::ZDel(k) => if let Some((_, t)) = &mut self.st.zed { t.remove(k) },
            A::ZSave => if let Some((k, tree)) = self.st.zed.take() {
                let n = self.st.zone_ed.text.trim();
                let l = zones::Layout { name: if n.is_empty() { "Plantilla".into() } else { n.chars().take(24).collect() }, tree };
                match k { Some(k) if k < self.st.cfg.layouts.len() => self.st.cfg.layouts[k] = l, _ => self.st.cfg.layouts.push(l) }
                cfg(self); self.open_panel_on(b, P::Zones)
            },
            A::ZAlways => { self.st.cfg.zones_always ^= true; cfg(self) }
            A::Tone(k) => { let o = self.st.cfg.look(); self.st.cfg.tone = k; cfg(self); self.melt_from(b, o) }
            // Al elegir transición se ve una muestra: de otro aspecto al tuyo
            A::Melt(k) => { self.st.cfg.melt = k; cfg(self); let c = &self.st.cfg; let o = Look { tone: (c.tone + 3) % 8, accent: (c.accent + 5) % 8, ..c.look() }; self.melt_from(b, o) }
            A::Glass(on) => { let o = self.st.cfg.look(); if on != self.st.cfg.glass { self.st.cfg.glass = on; self.st.cfg.opacity = if on { 0.80 } else { 0.985 } } cfg(self); self.melt_from(b, o); self.skin() }
            A::InkOpen(k) => { self.st.ink = k; self.open_panel_on(b, if k >= 3 { P::InkW } else { P::Ink }) }
            A::InkOwn => { let base = crate::walls::hsv_of(accent(&self.st.cfg)); let c = self.ink(); c.own ^= true; if c.own { [c.h, c.s, c.v] = base } cfg(self) }
            A::InkSw(k) => { let v = crate::walls::hsv_of(ACCENTS[k as usize % 8]); let c = self.ink(); c.own = true; [c.h, c.s, c.v] = v; cfg(self) }
            A::Beat(k) => { self.st.cfg.beat = k; cfg(self); self.skin(); self.beat_sync() }
            A::BeatArt(on) => { self.st.cfg.beat_art = on; cfg(self) }
            A::Air(k) => { self.st.cfg.air = k; cfg(self); self.skin() }
            A::Wall(k) => { self.st.cfg.wall.on = k; cfg(self); self.wall_sync() }
            A::WallPal(k) => { if let Some(s) = self.scene() { s.cols = crate::walls::palette(k as usize) } cfg(self); self.wall_sync() }
            A::WallReset => { let k = self.st.cfg.wall.on; self.st.cfg.wall.scenes.remove(&k); cfg(self); self.wall_sync() }
            A::WallFps(k) => { self.st.cfg.wall.fps = k; cfg(self); self.wall_sync() }
            A::WallFine(k) => { self.st.cfg.wall.fine = k; cfg(self); self.wall_sync() }
            A::WallPick => { self.close_panel(false); crate::walls::pick() }
            A::Edge(k) => { let o = self.st.cfg.look(); self.st.cfg.edge = k; cfg(self); self.melt_from(b, o); self.skin() }
            A::FxStep(k, d) => { let f = &mut self.st.cfg.fx[k as usize]; *f = (*f as i32 + d as i32).rem_euclid(fx::NAMES.len() as i32) as u8; cfg(self); self.skin(); self.fx_demo(k) }
            A::FxAll(d) => { let f = (self.st.cfg.fx[0] as i32 + if d == 1 { 1 } else { -1 }).rem_euclid(fx::NAMES.len() as i32) as u8; self.st.cfg.fx = [f; 4]; cfg(self); self.skin(); self.fx_demo(3) }
            A::FxTry(k) => self.fx_demo(k),
            A::OnlyOurs => { self.st.cfg.only_ours ^= true; cfg(self); self.snap() }
            A::Undo => { self.close_panel(true); self.undo() }
            A::Mosaic => { let v = if self.panel_is(&[P::Zones]) { self.targets(b) } else { vec![self.bars[b].hmon] }; self.close_panel(true); self.tile(v) }
            A::TileApp(k) => if let Some(a) = self.st.apps.get(k).cloned() {
                let m = self.bars[b].hmon;
                for b in &mut self.bars { b.bar.peek.v = 0.0 }
                self.close_panel(false);
                let ws: Vec<isize> = a.wins.iter().map(|w| w.0).filter(|w| shell::resizable(*w)).collect();
                let z = zones::mosaic(ws.len());
                self.put(vec![(m, ws.into_iter().zip(z).collect())], true)
            },
            A::SpaceDel(k) => if k < self.st.cfg.spaces.len() { self.st.cfg.spaces.remove(k); cfg(self) },
        }
    }
    pub fn tile_here(&mut self) { let v = if self.st.cfg.zone_all { shell::monitors() } else { vec![self.here()] }; self.tile(v) }

    // ── Colocar ventanas ──
    /// Monitor de la ventana activa; si no hay, el del ratón.
    fn here(&self) -> HMONITOR { unsafe { let f = GetForegroundWindow(); if shell::is_task(f) { shell::on_monitor(f.0 as isize) } else { let mut p = POINT::default(); let _ = GetCursorPos(&mut p); MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST) } } }
    fn zone_of(&self, mon: &str) -> usize { self.st.cfg.zone_of.get(mon).copied().filter(|k| *k < self.st.cfg.layouts.len()).unwrap_or(0) }
    fn gap(&self, k: f32) -> i32 { (self.st.cfg.zone_gap as f32 * k).round() as i32 }
    fn zones_px(&self, m: HMONITOR, t: usize) -> Vec<I4> { let (w, _, k) = shell::monitor(m); let g = self.gap(k); self.st.cfg.layouts[t].tree.rects().into_iter().map(|z| zones::px(z, w, g)).collect() }
    /// Coloca las ventanas de una o varias pantallas; deshacer las devuelve todas de una vez.
    fn put(&mut self, all: Vec<(HMONITOR, Vec<(isize, zones::F4)>)>, front: bool) {
        let v: Vec<(isize, I4)> = all.into_iter().flat_map(|(m, list)| { let (w, _, k) = shell::monitor(m); let g = self.gap(k); list.into_iter().map(move |(h, z)| (h, zones::px(z, w, g))) }).collect();
        if v.is_empty() { return }
        self.before = shell::remember(v.iter().map(|l| l.0)); self.was = None;
        shell::arrange(v, front);
    }
    fn undo(&mut self) { shell::undo(std::mem::take(&mut self.before)); if let Some(z) = self.was.take() { self.st.cfg.zone_of = z; self.dirty_cfg = true } }
    fn tile(&mut self, ms: Vec<HMONITOR>) { let v = ms.into_iter().map(|m| { let mut ws = shell::arrangeable(m); ws.truncate(9); let z = zones::mosaic(ws.len()); (m, ws.into_iter().zip(z).collect()) }).collect(); self.put(v, false) }
    /// Aplica una plantilla: la ventana activa va a la zona mayor y las siguientes, a las demás.
    /// Guarda con un nombre lo que hay a la vista: ventanas, perfil del GoXLR y la lista que suena. Si ya existía, lo pone al día.
    fn learn(&mut self, name: &str) {
        let name = name.trim();
        let mut cs = name.chars();
        let name: String = cs.next().map(|c| c.to_uppercase().collect::<String>() + cs.as_str()).unwrap_or_default();
        let p = |s: &str| crate::frases::plain(s);
        let k = match self.st.cfg.modos.iter().position(|m| p(&m.name) == p(&name)) {
            Some(k) => k,
            None if self.st.cfg.modos.len() >= modos::MAX => return self.toast(ToastKind::Info, "o_x", "Rutinas", "Ya no caben más modos", &format!("Hay {}. Borra uno en Modos y vuelve a pedírmelo", modos::MAX), 7),
            None => { self.st.cfg.modos.push(modos::Modo { icon: rutinas::icon_for(&name), name: name.clone(), ..Default::default() }); self.st.cfg.modos.len() - 1 }
        };
        let (ws, mut v): (Vec<isize>, Vec<Placed>) = shell::capture_seen(&self.st.apps).into_iter().unzip();
        for p in &mut v { if !modos::browser(p) { p.title.clear() } }
        let gx = self.st.gx.as_ref().map(|x| x.profile.clone()).filter(|p| !p.is_empty());
        let m = &mut self.st.cfg.modos[k];
        modos::keep_pages(&m.apps, &mut v);
        m.apps = v.clone();
        if gx.is_some() { m.set.gx = gx }
        let (n, i, m) = (m.name.clone(), m.icon, m.clone());
        self.dirty_cfg = true;
        self.toast(ToastKind::Info, &format!("modo{i}"), "Rutinas", &format!("Recordado: {n}"), &modos::summary(&self.st, &m), 6);
        // Se enseña lo guardado, salvo con un juego delante
        let b = self.cursor_bar();
        if !self.bars.get(b).is_some_and(|b| b.cover) { self.act(b, A::ModoEdit(k), false) }
        com_thread("aprender", false, move || {
            let pages: Vec<(usize, String)> = v.iter().zip(&ws).enumerate().filter(|(_, (p, _))| modos::browser(p) && p.pages.is_empty()).filter_map(|(k, (p, w))| { let u = rutinas::page_of(*w)?; let mut p = p.clone(); p.pages = vec![u.clone()]; shell::own(*w, &p); Some((k, u)) }).collect();
            let list = if crate::spoti::here() { crate::spoti::now_list() } else { None };
            post(Msg::Learn(n, pages, list));
        });
    }
    /// Una vez por segundo: si toca poner una rutina, se pone; si la que se puso sola ya no pinta nada, se quita.
    fn autos(&mut self) {
        let now = rutinas::Foto::take(&self.st);
        let Some(was) = self.foto.replace(now.clone()) else { return };
        if let Some((k, p, n)) = &mut self.by {
            if self.st.cfg.modo != Some(*k) { self.by = None }
            // Un programa que se reinicia no cuenta: se le dan unos segundos
            else if rutinas::over(p, &now) { *n += 1; if *n >= 6 { self.by = None; self.modo(None) } } else { *n = 0 }
        }
        let Some((k, p)) = rutinas::due(&self.st.cfg.modos, &was, &now) else { return };
        if self.st.cfg.modo == Some(k) { return }
        self.modo(Some(k));
        let why = match &p { rutinas::Porque::Hora => format!("Son las {}", hhmm(self.st.now.mins())), rutinas::Porque::Llamada => "Has entrado en una llamada".into(), rutinas::Porque::App(e) => format!("Has abierto {}", self.st.apps.iter().find(|a| a.exe.to_lowercase().ends_with(e.as_str())).map_or(e.as_str(), |a| &a.name)) };
        if let Some(t) = &mut self.st.toast { t.app = why; t.until = Instant::now() + Duration::from_secs(6) }
        self.by = Some((k, p, 0));
    }
    /// Pone un modo, cambia de uno a otro o, con `None`, lo quita y devuelve cada cosa a su sitio.
    fn modo(&mut self, to: Option<usize>) {
        let new = to.and_then(|k| self.st.cfg.modos.get(k)).cloned();
        self.screens();
        if let (Some(k), true) = (to, new.is_some()) { self.st.cfg.modo_last = k }
        if new.is_none() && self.st.cfg.modo.is_none() { return }
        let c = &self.st.cfg;
        let now = modos::Set { gx: self.st.gx.as_ref().map(|x| x.profile.clone()), wall: Some(c.wall.on), air: Some(c.air), popups: Some(c.popups), beat: Some(c.beat) };
        let set = new.as_ref().map(|m| m.set.clone()).unwrap_or_default();
        let (mut ch, before) = modos::step(&now, &c.modo_put, &c.modo_before, &set);
        let old = c.modo.and_then(|k| c.modos.get(k)).map(|m| m.name.clone()).unwrap_or_default();
        let c = &mut self.st.cfg;
        c.modo = to.filter(|_| new.is_some()); c.modo_put = set; c.modo_before = before;
        self.dirty_cfg = true;
        if let Some(p) = ch.popups { self.st.cfg.popups = p }
        if let Some(k) = ch.wall { self.st.cfg.wall.on = k; self.wall_sync() }
        if let Some(k) = ch.air { self.st.cfg.air = k; self.skin() }
        if let Some(k) = ch.beat { self.st.cfg.beat = k; self.skin(); self.beat_sync() }
        // Cambiar de perfil borraría las uniones sin guardar
        let kept = self.st.gx_dirty && ch.gx.is_some();
        if kept { ch.gx = None; self.st.cfg.modo_put.gx = None; self.st.cfg.modo_before.gx = None }
        if let (Some(p), Some(x)) = (ch.gx, &self.st.gx) { let s = x.serial.clone(); self.st.gx_want = Some(p.clone()); self.st.gx_seq += 1; goxlr::send(goxlr::Cmd::Load(self.st.gx_seq, s, p)) }
        let (icon, title, body) = match &new { Some(m) => (format!("modo{}", m.icon), format!("Modo {}", m.name), modos::summary(&self.st, m)), None => ("campana".into(), format!("Modo {old} quitado"), "Todo vuelve a como estaba".into()) };
        self.toast(ToastKind::Info, &icon, "Modos", &title, if kept { "El perfil del GoXLR sigue igual: tiene uniones sin guardar" } else { &body }, if kept { 8 } else { 3 });
        if let Some(l) = new.as_ref().and_then(|m| m.lista.clone()) { std::thread::spawn(move || if let Err(e) = crate::spoti::put_list(&l) { post(Msg::Spoti(Err(e))) }); }
        if let Some(m) = new {
            if !m.apps.is_empty() { self.close_panel(false); let v = m.layouts(&self.st.screens); shell::restore(m.apps, v) }
            else { let v = m.layouts(&self.st.screens); if !v.is_empty() { self.close_panel(true); self.lay_named(v) } }
        }
        self.dirty()
    }
    fn layouts(&mut self, list: Vec<(HMONITOR, usize)>) {
        let mut all: Vec<(HMONITOR, Vec<(isize, zones::F4)>)> = vec![];
        let was = self.st.cfg.zone_of.clone();
        for (m, t) in list {
            let Some(l) = self.st.cfg.layouts.get(t) else { continue };
            let z = l.tree.rects();
            all.push((m, shell::arrangeable(m).into_iter().zip(zones::by_size(&z).into_iter().map(|k| z[k])).collect()));
            self.st.cfg.zone_of.insert(shell::monitor(m).1, t);
            self.dirty_cfg = true;
        }
        let any = all.iter().any(|a| !a.1.is_empty());
        self.put(all, false);
        if any { self.was = Some(was) }
        self.st.can_undo = !self.before.is_empty();
        self.screens();
        self.dirty()
    }
    /// Lo mismo con el nombre de cada pantalla; las que ya no están conectadas se saltan.
    fn lay_named(&mut self, v: Vec<(String, usize)>) { let ms: Vec<_> = shell::monitors().into_iter().map(|m| (shell::monitor(m).1, m)).collect(); self.layouts(v.into_iter().filter_map(|(n, k)| ms.iter().find(|m| m.0 == n).map(|m| (m.1, k))).collect()) }
    /// Pantallas a las que afecta el panel de plantillas.
    fn targets(&self, b: usize) -> Vec<HMONITOR> { match self.st.zone_to { Some(k) => vec![self.st.screens.get(k).map_or(self.bars[b].hmon, |s| HMONITOR(s.h as _))], None => shell::monitors() } }
    /// Pone al día la lista de pantallas y la plantilla de cada una.
    fn screens(&mut self) {
        let mut v: Vec<(I4, Screen)> = shell::monitors().into_iter().map(|m| {
            let (w, name, _) = shell::monitor(m);
            let n = name.trim_start_matches(|c: char| !c.is_ascii_digit()).to_string();
            (w, Screen { h: m.0 as isize, n, main: Self::mon_rect(m)[..2] == [0, 0], aspect: (w[2] - w[0]) as f32 / (w[3] - w[1]).max(1) as f32, zone: self.zone_of(&name), name })
        }).collect();
        v.sort_by_key(|s| (s.0[0], s.0[1]));
        self.st.screens = v.into_iter().map(|s| s.1).collect();
        if self.st.zone_to.is_some_and(|k| k >= self.st.screens.len()) { self.st.zone_to = None }
    }
    /// Lleva la ventana activa a la zona vecina, y de un monitor a otro al llegar al borde.
    fn nudge(&mut self, d: Dir) {
        let w = unsafe { GetForegroundWindow() };
        if !shell::is_task(w) || !shell::resizable(w.0 as isize) { return }
        let w = w.0 as isize;
        let m = shell::on_monitor(w);
        let zs = self.zones_px(m, self.zone_of(&shell::monitor(m).1));
        let cur = shell::frame(w);
        let near = |z: &I4| zones::overlap(cur, *z) + if (z[0] - cur[0]).abs() < 6 && (z[1] - cur[1]).abs() < 6 { 1.0 } else { 0.0 };
        let Some(k) = (0..zs.len()).max_by(|a, b| near(&zs[*a]).total_cmp(&near(&zs[*b]))) else { return };
        let to = if near(&zs[k]) < 0.8 { zones::side(cur, &zs, d).map(|k| zs[k]) } else if let Some(n) = zones::next(zs[k], &zs, d) { Some(zs[n]) } else {
            let ms = shell::monitors();
            let rs: Vec<I4> = ms.iter().map(|m| shell::monitor(*m).0).collect();
            zones::next(shell::monitor(m).0, &rs, d).and_then(|n| { let z = self.zones_px(ms[n], self.zone_of(&shell::monitor(ms[n]).1)); zones::next(cur, &z, d).map(|k| z[k]) })
        };
        if let Some(r) = to { self.before = shell::remember([w]); self.was = None; shell::arrange(vec![(w, r)], false) }
    }
    /// Aplica la elección sobre el organizador de Windows. La copia de pruebas (--junto) no toca el sistema.
    fn snap(&self) {
        let test = cfg!(debug_assertions) && std::env::var("RUSTY_SNAP").is_ok();
        if self.keep && !test { return }
        taskbar::native_snap(if self.st.cfg.only_ours { Some(false) } else { None });
        hook::ARROWS.store(self.st.cfg.only_ours, Relaxed);
    }
    // ── Aspecto y efectos ──
    /// Pone en marcha lo que pide el aspecto elegido: cristal, borde animado y efectos de ventana.
    fn skin(&mut self) { unsafe {
        let c = &self.st.cfg;
        for b in &mut self.bars { if !c.glass { if self.melt.is_none() { b.glass = None } } else if b.glass.is_none() { b.glass = Glass::new(b.hwnd).ok() } b.need = true }
        if self.melt.is_none() { for b in &mut self.bars { let _ = b.surf.set_back(&self.g, backed(c)); } }
        self.beat();
        let c = &self.st.cfg;
        let own = c.fx[0] != 0 || c.fx[1] != 0 || c.fx[3] != 0;
        if !self.keep || (cfg!(debug_assertions) && std::env::var("RUSTY_SNAP").is_ok()) { taskbar::native_anim(if own { Some(false) } else { None }) }
        if c.fx[1] == 0 && c.fx[3] == 0 { self.shots.stop(); self.spare = None } else { let w = GetForegroundWindow().0 as isize; self.watch(w) }
    } }
    /// ¿Hay a la vista un panel con muestras que se mueven?
    fn showing(&self) -> bool { matches!(self.open_panel(), Some((_, P::Walls | P::Ink | P::InkW))) }
    /// El latido de lo que se mueve solo: 24 veces por segundo (30 en las muestras), y solo si hace falta.
    fn beat(&self) { unsafe { if lively(&self.st.cfg) || self.showing() || self.music { SetTimer(Some(self.main), T_EDGE, if self.music { 16 } else if self.showing() { 30 } else { 41 }, None); } else { let _ = KillTimer(Some(self.main), T_EDGE); } } }
    /// Las miniaturas de los fondos solo existen mientras se ven.
    fn shelf(&mut self) {
        if !matches!(self.open_panel(), Some((_, P::Walls | P::InkW))) { self.gallery = None; self.a.walls.clear(); return }
        if self.gallery.is_none() { self.gallery = Gallery::new(&self.g).ok(); if let Some(g) = &mut self.gallery { for (k, b) in &self.shaders { g.add(*k, b) } } }
        if !std::mem::replace(&mut self.compiling, true) { crate::walls::compile_all() }
    }
    fn ink(&mut self) -> &mut Ink { let c = &mut self.st.cfg; match self.st.ink { 0 => &mut c.frame, 1 => &mut c.fxink, _ => &mut c.airink } }
    /// Los ajustes de la escena elegida, listos para cambiar.
    fn scene(&mut self) -> Option<&mut Scene> { let w = &mut self.st.cfg.wall; if w.on == 0 { return None } let s = w.scene(w.on); Some(w.scenes.entry(w.on).or_insert(s)) }
    fn wall_sync(&mut self) { if !self.keep || (cfg!(debug_assertions) && std::env::var("RUSTY_FONDO").is_ok()) { Remote::sync(&mut self.wall, &self.st.cfg.wall) } }
    /// Color de los efectos de ventana.
    fn fxcol(&self) -> Col { self.st.cfg.fxink.col(accent(&self.st.cfg)) }
    /// Funde el aspecto anterior con el actual, empezando por donde está el ratón.
    fn melt_from(&mut self, at: usize, old: Look) {
        let c = &self.st.cfg;
        if c.melt == 0 || c.anim == 2 || old == c.look() { self.melt = None; return self.dirty() }
        let (style, col) = (c.melt.min(3), spark(c, &old));
        let seed = unsafe { GetTickCount64() } as u32;
        let by = self.bars.iter().enumerate().map(|(n, b)| {
            let (w, h) = (b.bar.w, b.bar.h);
            let (mx, my) = b.bar.i.mouse;
            let from = if n == at && mx >= 0.0 { (mx, my) } else { (w / 2.0, if self.st.cfg.top { 30.0 } else { h - 30.0 }) };
            let px = |v: f32| (v * b.k).round() as u32;
            Some((Melt::new(&self.g, w * b.k, h * b.k, (from.0 * b.k, from.1 * b.k), style, col, seed % 9973).ok()?, self.g.canvas(px(w), px(h))?, self.g.canvas(px(w), px(h))?))
        }).collect();
        self.melt = Some(Melting { old, t0: None, style, by });
        self.dirty();
    }
    fn full(&self, m: HMONITOR) -> bool { self.bars.iter().any(|b| b.hmon == m && b.bar.hide.to != 0.0) }
    fn watch(&mut self, w: isize) {
        let f = self.st.cfg.fx;
        if (f[1] == 0 && f[3] == 0) || w == 0 || !shell::is_task(shell::h(w)) || unsafe { IsIconic(shell::h(w)).as_bool() } || self.full(shell::on_monitor(w)) { return }
        self.shots.follow(&self.g, w);
        // La capa se prepara antes de que haga falta, para que el efecto arranque al instante
        let m = Self::mon_rect(shell::on_monitor(w));
        if self.fxs.is_empty() && self.spare.as_ref().is_none_or(|l| l.m != m) { self.spare = fx::Layer::new(&self.g, self.inst, m, None).ok() }
    }
    fn mon_rect(m: HMONITOR) -> I4 { let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() }; unsafe { let _ = GetMonitorInfoW(m, &mut i); } shell::i4(i.rcMonitor) }
    /// Dónde está en la barra el icono de esa ventana, en pantalla.
    fn icon_at(&self, w: isize, m: HMONITOR) -> (i32, i32) {
        let r = Self::mon_rect(m);
        let edge = if self.st.cfg.top { r[1] + 40 } else { r[3] - 40 };
        let k = self.st.apps.iter().position(|a| a.wins.iter().any(|x| x.0 == w));
        let b = self.bars.iter().find(|b| b.hmon == m);
        let (Some(k), Some(b)) = (k, b) else { return ((r[0] + r[2]) / 2, edge) };
        let mut q = RECT::default();
        unsafe { let _ = GetWindowRect(b.hwnd, &mut q); }
        b.bar.i.hits.iter().find(|h| h.1 == A::App(k)).map_or(((r[0] + r[2]) / 2, edge), |h| (q.left + (h.0.cx() * b.k) as i32, q.top + (h.0.cy() * b.k) as i32))
    }
    fn muted(&self, w: isize) -> bool { self.mute.get(&w).is_some_and(|t| t.elapsed().as_millis() < 900) }
    fn fx_run(&mut self, kind: u8, act: Act, w: isize, rect: I4, m: HMONITOR) -> bool {
        if self.fxs.len() >= 4 || self.full(m) { return false }
        let bmp = self.shots.get(w).map(|s| s.bmp.clone());
        let to = self.icon_at(w, m);
        let Ok(f) = Fx::new(&self.g, self.inst, Self::mon_rect(m), kind, act, bmp, rect, to, false, self.spare.take(), self.fxcol()) else { return false };
        self.fxs.push(f);
        true
    }
    fn fx_open(&mut self, w: isize) {
        let k = self.st.cfg.fx[0];
        let f = shell::frame(w);
        if k == 0 || self.muted(w) || !shell::is_task(shell::h(w)) || unsafe { IsIconic(shell::h(w)).as_bool() } || f[2] - f[0] < 200 || f[3] - f[1] < 120 { return }
        self.mute.insert(w, Instant::now());
        self.fx_run(k, Act::Open, w, f, shell::on_monitor(w));
    }
    /// Minimiza con efecto. Devuelve false si no hay efecto o imagen con que hacerlo.
    fn fx_min(&mut self, w: isize) -> bool {
        let k = self.st.cfg.fx[1];
        if k == 0 || self.muted(w) { return false }
        let real = !unsafe { IsIconic(shell::h(w)).as_bool() };
        if real { self.shots.place(w) }
        let Some(s) = self.shots.get(w) else { return false };
        let f = s.rect;
        s.iconic = true;
        let m = unsafe { MonitorFromRect(&RECT { left: f[0], top: f[1], right: f[2], bottom: f[3] }, MONITOR_DEFAULTTONEAREST) };
        if !self.fx_run(k, Act::Min, w, f, m) { return false }
        self.mute.insert(w, Instant::now());
        // Primero la copia en pantalla y después se quita la ventana: así no parpadea
        if real { self.render(); shell::minimize(w) }
        true
    }
    /// Trae una ventana al frente; si estaba minimizada, vuelve desde su icono.
    fn raise(&mut self, w: isize) {
        let k = self.st.cfg.fx[1];
        let f = self.shots.get(w).filter(|s| s.iconic).map(|s| s.rect);
        if let (Some(f), true, true) = (f, k != 0, unsafe { IsIconic(shell::h(w)).as_bool() }) {
            let m = unsafe { MonitorFromRect(&RECT { left: f[0], top: f[1], right: f[2], bottom: f[3] }, MONITOR_DEFAULTTONEAREST) };
            if self.fx_run(k, Act::Restore, w, f, m) { self.mute.insert(w, Instant::now()); self.fxs.last_mut().unwrap().restore = Some(w); return }
        }
        shell::focus(w)
    }
    fn fx_back(&mut self, w: isize) { if let Some(s) = self.shots.get(w) { s.iconic = false } self.fx_open(w) }
    fn fx_gone(&mut self, w: isize) {
        if unsafe { IsWindowVisible(shell::h(w)).as_bool() } { return }
        let k = self.st.cfg.fx[3];
        if let Some(f) = self.shots.get(w).filter(|s| !s.iconic).map(|s| s.rect) {
            let m = unsafe { MonitorFromRect(&RECT { left: f[0], top: f[1], right: f[2], bottom: f[3] }, MONITOR_DEFAULTTONEAREST) };
            if k != 0 { self.fx_run(k, Act::Close, w, f, m); }
        }
        self.shots.forget(w);
    }
    fn trail_start(&mut self, w: isize) {
        let k = self.st.cfg.fx[2];
        self.trail = None;
        if k == 0 { return }
        let m = shell::on_monitor(w);
        self.trail = Trail::new(&self.g, self.inst, m.0 as isize, Self::mon_rect(m), k, Some(w)).ok();
    }
    fn trail_tick(&mut self) {
        let Some(w) = self.mv.as_ref().map(|m| m.w) else { return };
        if self.trail.as_ref().is_some_and(|t| t.isize_mon != shell::on_monitor(w).0 as isize) { self.trail_start(w) }
        if let Some(t) = &mut self.trail { t.at(shell::frame(w)) }
    }
    /// Enseña un efecto con una ventana de mentira, a la izquierda del panel.
    fn fx_demo(&mut self, act: u8) {
        let k = self.st.cfg.fx[act as usize & 3];
        let Some((b, _)) = self.open_panel() else { return };
        if k == 0 { return }
        self.fxs.clear(); self.trail = None;
        let (m, mr, s) = (self.bars[b].hmon, shell::i4(self.bars[b].mon), self.bars[b].k);
        let (w, h) = (((mr[2] - mr[0]) as f32 * 0.26) as i32, ((mr[3] - mr[1]) as f32 * 0.34) as i32);
        let (x, y) = (mr[0] + (mr[2] - mr[0]) * 9 / 100, mr[1] + (mr[3] - mr[1]) * 30 / 100);
        let q = [x, y, x + w, y + h];
        let Some(bmp) = fx::fake(&self.g, ACCENTS[self.st.cfg.accent as usize % 8], w as f32, h as f32) else { return };
        if act == 2 { self.trail = Trail::new(&self.g, self.inst, m.0 as isize, mr, k, None).ok().map(|t| t.demo(bmp, q)); return }
        let to = ((mr[0] + mr[2]) / 2 - (260.0 * s) as i32, if self.st.cfg.top { mr[1] + 40 } else { mr[3] - 40 });
        if let Ok(f) = Fx::new(&self.g, self.inst, mr, k, [Act::Open, Act::Min, Act::Min, Act::Close][act as usize & 3], Some(bmp), q, to, true, self.spare.take(), self.fxcol()) { self.fxs.push(f) }
    }
    fn move_start(&mut self, w: isize) { unsafe {
        let p = shell::cursor();
        if !shell::is_task(shell::h(w)) || !shell::resizable(w) || shell::by_edge(w, p.x, p.y) { return }
        self.trail_start(w);
        self.mv = Some(Moving { w, place: shell::remember([w]), from: shell::frame(w), zoomed: IsZoomed(shell::h(w)).as_bool(), going: false, goal: None });
        SetTimer(Some(self.main), T_DRAG, 15, None);
    } }
    /// Sigue a la ventana: sobre la barra se elige plantilla; con Mayús, zona de la plantilla activa.
    fn drag_tick(&mut self) { unsafe {
        let Some((w, from, zoomed, going)) = self.mv.as_ref().map(|m| (m.w, m.from, m.zoomed, m.going)) else { return };
        if !going {
            let n = shell::frame(w);
            if n == from { return }
            // Con una esquina quieta y otro tamaño, lo que se mueve es un borde
            let sized = n[2] - n[0] != from[2] - from[0] || n[3] - n[1] != from[3] - from[1];
            if sized && !zoomed && [(0, 1), (2, 1), (0, 3), (2, 3)].iter().any(|(a, b)| n[*a] == from[*a] && n[*b] == from[*b]) { return self.move_stop() }
            self.mv.as_mut().unwrap().going = true;
        }
        let p = shell::cursor();
        let m = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let top = self.st.cfg.top;
        let mut goal = None;
        let mut near = false;
        for b in &mut self.bars {
            let edge = if top { p.y - b.mon.top } else { b.mon.bottom - p.y } as f32 / b.k;
            let mut q = RECT::default();
            let _ = GetWindowRect(b.hwnd, &mut q);
            let on = b.hmon == m && b.bar.panel.is_none() && b.bar.hide.to == 0.0 && p.x >= q.left && p.x < q.right && edge < if b.bar.zones { 150.0 } else { 80.0 };
            if on != b.bar.zones { b.bar.zones = on; b.need = true }
            if !on { continue }
            near = true;
            let (x, y) = ((p.x - q.left) as f32 / b.k, (p.y - q.top) as f32 / b.k);
            if b.bar.i.mouse != (x, y) { b.bar.i.mouse = (x, y); b.need = true }
            if let Some((_, A::Zone(t, z))) = b.bar.at(x, y) { goal = Some((m, t as usize, z as usize)) }
        }
        let shift = GetAsyncKeyState(VK_SHIFT.0 as i32) < 0;
        let (work, name, k) = shell::monitor(m);
        let show = shift != self.st.cfg.zones_always;
        if !near && show {
            let t = self.zone_of(&name);
            let f = |v: i32, a: i32, b: i32| ((v - a) as f32 / (b - a).max(1) as f32).clamp(0.0, 0.9999);
            let (x, y) = (f(p.x, work[0], work[2]), f(p.y, work[1], work[3]));
            goal = self.st.cfg.layouts[t].tree.rects().iter().position(|z| x >= z[0] && x < z[0] + z[2] && y >= z[1] && y < z[1] + z[3]).map(|z| (m, t, z));
        }
        // Contra el borde de arriba, ocupar el hueco libre como ventana normal (si el acople de Windows sigue puesto, ya lo hace él)
        if self.st.cfg.only_ours && !shift && (goal.is_none() || !near) && shell::at_top(m, p, k) { goal = Some((m, FULL, 0)) }
        match goal {
            None => self.ov = None,
            Some((_, t, z)) => {
                if self.ov.as_ref().is_none_or(|o| o.mon != m.0 as isize) { self.ov = None; self.ov = Overlay::new(&self.g, self.inst, m.0 as isize, work, k, shell::h(w)).ok() }
                let g = self.gap(k);
                let room = zones::px(ALL, [0, 0, work[2] - work[0], work[3] - work[1]], self.gap(k));
                if let (Some(o), true) = (&mut self.ov, t == FULL) { o.set(t, || vec![room], Some(0)) }
                else if let Some(o) = &mut self.ov { let tree = &self.st.cfg.layouts[t].tree; o.set(t, || tree.rects().into_iter().map(|z| zones::px(z, [0, 0, work[2] - work[0], work[3] - work[1]], g)).collect(), Some(z)) }
            }
        }
        if let Some(v) = &mut self.mv { v.goal = goal }
    } }
    fn move_stop(&mut self) {
        if let Some(t) = &mut self.trail { t.finish() }
        unsafe { let _ = KillTimer(Some(self.main), T_DRAG); }
        self.mv = None;
        self.ov = None;
        for b in &mut self.bars { if b.bar.zones { b.bar.zones = false; b.bar.i.mouse = (-1.0, -1.0); b.need = true } }
    }
    /// Una ventana agrandada que se arrastra fuera recupera su tamaño, con el ratón aún sobre su barra de título.
    fn shrink(&mut self, w: isize) {
        let Some((was, size)) = self.grown.remove(&w) else { return };
        let f = shell::frame(w);
        let scale = |r: I4| shell::monitor(unsafe { MonitorFromRect(&RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] }, MONITOR_DEFAULTTONEAREST) }).2;
        let k = shell::monitor(shell::on_monitor(w)).2;
        // En una pantalla con otra escala, Windows ya la ha cambiado de tamaño en proporción
        let c = k / scale(was);
        let near = |a: i32, b: i32| (a as f32 - b as f32 * c).abs() < 6.0 + 12.0 * (c != 1.0) as u8 as f32;
        if !near(f[2] - f[0], was[2] - was[0]) || !near(f[3] - f[1], was[3] - was[1]) { return }
        let p = shell::cursor();
        let (nw, nh) = ((size[0] * k) as i32, (size[1] * k) as i32);
        if nw < 50 || nh < 50 || nw >= f[2] - f[0] && nh >= f[3] - f[1] { return }
        let x = p.x - ((p.x - f[0]) as f32 / (f[2] - f[0]).max(1) as f32 * nw as f32) as i32;
        shell::arrange(vec![(w, [x, f[1], x + nw, f[1] + nh])], false);
    }
    fn move_end(&mut self) {
        // Con el botón aún pulsado, el arrastre se ha cancelado con Esc
        let held = unsafe { GetAsyncKeyState(if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON }.0 as i32) < 0 };
        if !held { self.drag_tick() }
        let v = self.mv.take().filter(|m| m.going && !held);
        self.move_stop();
        let Some(v) = v else { return };
        let w = v.w;
        let Some((m, t, z)) = v.goal else { return self.shrink(w) };
        if t == FULL {
            let n = v.place.first().map(|p| p.1.rcNormalPosition).unwrap_or_default();
            let (size, k) = if v.zoomed { ([n.right - n.left, n.bottom - n.top], shell::monitor(shell::on_monitor(w)).2) } else { ([v.from[2] - v.from[0], v.from[3] - v.from[1]], shell::monitor(unsafe { MonitorFromRect(&RECT { left: v.from[0], top: v.from[1], right: v.from[2], bottom: v.from[3] }, MONITOR_DEFAULTTONEAREST) }).2) };
            let (work, _, mk) = shell::monitor(m);
            let room = zones::px(ALL, work, self.gap(mk));
            // Si ya venía agrandada, se conserva el tamaño del principio
            let old = self.grown.get(&w).filter(|g| (0..4).all(|i| (g.0[i] - v.from[i]).abs() < 4)).map(|g| g.1).unwrap_or([size[0] as f32 / k, size[1] as f32 / k]);
            self.grown.retain(|w, _| unsafe { IsWindow(Some(shell::h(*w))).as_bool() });
            self.grown.insert(w, (room, old));
            shell::arrange(vec![(w, room)], false);
            self.before = v.place; self.was = None;
            return
        }
        self.grown.remove(&w);
        self.st.cfg.zone_of.insert(shell::monitor(m).1, t);
        self.dirty_cfg = true;
        let r = self.st.cfg.layouts[t].tree.rects()[z];
        self.put(vec![(m, vec![(w, r)])], false)
    }
    fn go(&mut self, s: &str) { self.close_panel(false); shell::open(s) }
    fn open_app(&mut self, aumid: &str) { if aumid.is_empty() { return } match self.st.apps.iter().find(|a| a.aumid.eq_ignore_ascii_case(aumid) && !a.wins.is_empty()) { Some(a) => shell::focus(a.wins[0].0), None => shell::open(&format!("{}{aumid}", shell::APPS)) } }
    pub fn shutdown(&mut self) {
        if self.hushed { self.hush(false); std::thread::sleep(Duration::from_millis(150)) }
        llamada::bye();
        if hook::ARROWS.load(Relaxed) { taskbar::native_snap(None) }
        if !self.keep || std::env::var("RUSTY_SNAP").is_ok() { taskbar::native_anim(None) }
        self.mid = None; self.alt = None; self.shots.stop(); self.fxs.clear(); self.spare = None; self.trail = None; self.wall = None;
        if self.dirty_cfg { save("ajustes.json", &self.st.cfg) }
        if self.dirty_note { self.save_note() }
        self.save_session();
        let book = self.books();
        for b in self.bars.drain(..) { if book { taskbar::release(b.hwnd) } unsafe { let _ = DestroyWindow(b.hwnd); } }
    }
}

/// Lo que ha pasado con una orden, por el aviso que ha dejado: para contárselo a Claude y marcar el paso.
fn verdict(t: Option<Toast>) -> (bool, String) {
    let Some(t) = t.filter(|t| t.kind == ToastKind::Info) else { return (true, "Hecho".into()) };
    // Las tareas y lo del calendario llevan texto del usuario: siempre salen bien
    let bad = !matches!(t.icon.as_str(), "o_todo" | "campana") && (t.title.starts_with("No ") || ["no tiene ventanas abiertas", "no está sonando", "no deja cambiarlo"].iter().any(|e| t.title.ends_with(e)));
    (!bad, if t.body.is_empty() { t.title } else { format!("{}. {}", t.title, t.body) })
}
/// Lo que conviene haber oído bien claro.
/// Cuántas líneas de antes ya no están.
fn lost(old: &str, new: &str) -> usize { old.lines().map(str::trim).filter(|l| !l.is_empty() && !new.contains(l)).count() }
fn hard(o: &Orden) -> bool { matches!(o, Orden::Abrir(..) | Orden::Cerrar(_) | Orden::Cuelga | Orden::Apagar(_) | Orden::Reiniciar(_)) }
fn t_line(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }
fn power(how: &str) { use std::os::windows::process::CommandExt; let _ = std::process::Command::new("shutdown").args([how, "/t", "0"]).creation_flags(0x0800_0000).spawn(); }
fn recycle(p: &std::path::Path) { unsafe {
    use windows::Win32::UI::Shell::*;
    let from: Vec<u16> = p.to_string_lossy().encode_utf16().chain([0, 0]).collect();
    let mut o = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_SILENT.0 | FOF_NOERRORUI.0) as u16, ..Default::default() };
    SHFileOperationW(&mut o);
} }

/// Pone las miniaturas vivas de Windows donde la barra ha dibujado sus huecos.
fn sync_thumbs(b: &mut BarWin) { unsafe {
    use windows::Win32::Graphics::Dwm::*;
    let gone: Vec<isize> = b.thumbs.keys().copied().filter(|w| !b.bar.thumbs.iter().any(|t| t.0 == *w)).collect();
    for w in gone { if let Some(t) = b.thumbs.remove(&w) { let _ = DwmUnregisterThumbnail(t.0); } }
    for (w, q, op) in &b.bar.thumbs {
        if !b.thumbs.contains_key(w) { match DwmRegisterThumbnail(b.hwnd, shell::h(*w)) { Ok(t) => { b.thumbs.insert(*w, (t, RECT::default(), 0)); } Err(_) => continue } }
        let t = b.thumbs.get_mut(w).unwrap();
        let Ok(s) = DwmQueryThumbnailSourceSize(t.0) else { continue };
        if s.cx <= 0 || s.cy <= 0 { continue }
        let f = (q.w * b.k / s.cx as f32).min(q.h * b.k / s.cy as f32);
        let (tw, th) = (s.cx as f32 * f, s.cy as f32 * f);
        let (x, y) = (q.cx() * b.k - tw / 2.0, q.cy() * b.k - th / 2.0);
        let r = RECT { left: x.round() as i32, top: y.round() as i32, right: (x + tw).round() as i32, bottom: (y + th).round() as i32 };
        let o = (op * 255.0) as u8;
        if (t.1, t.2) == (r, o) { continue }
        (t.1, t.2) = (r, o);
        let _ = DwmUpdateThumbnailProperties(t.0, &DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: r, opacity: o, fVisible: true.into(), ..Default::default() });
    }
} }

/// Teclas de escribir comunes a todos los campos. Devuelve false si la tecla no es suya.
fn write(e: &mut Edit, vk: VIRTUAL_KEY, ctrl: bool, shift: bool, multi: bool) -> bool {
    match vk {
        VK_LEFT => e.left(shift, ctrl), VK_RIGHT => e.right(shift, ctrl),
        VK_HOME => { let t = if ctrl { 0 } else { e.line_start() }; e.mv(t, shift) }
        VK_END => { let t = if ctrl { e.text.len() } else { e.line_end() }; e.mv(t, shift) }
        VK_BACK => e.back(ctrl), VK_DELETE => e.del(ctrl),
        _ if ctrl => match vk.0 as u8 {
            b'A' => { e.anchor = 0; e.caret = e.text.len() }
            b'Z' => { e.undo(shift); }
            b'Y' => { e.undo(true); }
            c @ (b'C' | b'X') => { let r = e.sel(); if !r.is_empty() { shell::copy(&e.text[r]); if c == b'X' { e.insert("") } } }
            b'V' => if let Some(t) = shell::paste() { let t = t.replace("\r\n", "\n").replace('\r', "\n"); e.insert(&if multi { t } else { t.replace('\n', " ") }) },
            _ => return false,
        },
        _ => return false,
    }
    true
}

// ───────────── Ventana del centro ─────────────
/// Lo que hay bajo el ratón sin contar el menú del clic derecho.
fn under(hits: &[(R, A)], x: f32, y: f32) -> Option<A> { hits.iter().rev().find(|h| !matches!(h.1, A::Ctx(_) | A::CtxX | A::None) && h.0.has(x, y)).map(|h| h.1) }
// ───────────── Menú del clic derecho en los buscadores ─────────────
impl App {
    /// Solo en desarrollo: dónde está cada botón en el último dibujo, para las pruebas automáticas.
    #[cfg(debug_assertions)]
    fn map(&self) {
        let Ok(f) = std::env::var("RUSTY_MAPA") else { return };
        let (hits, k) = match (&self.mid, self.bars.first()) { (Some(c), _) => (&c.i.hits, c.k), (_, Some(b)) => (&b.bar.i.hits, b.k), _ => return };
        let _ = std::fs::write(f, hits.iter().rev().map(|(q, a)| format!("{a:?}|{}|{}\n", (q.cx() * k) as i32, (q.cy() * k) as i32)).collect::<String>());
    }
    fn ctx_open(&mut self, a: Option<A>, at: (f32, f32)) {
        self.st.ctx = None;
        self.dirty();
        if let Some(c) = &mut self.mid { c.need = true }
        let e = match a {
            Some(A::All(k)) => self.st.all_apps.get(k).cloned(),
            Some(A::Res(k) | A::Go(k)) => { let e = self.st.results.get(k).cloned(); if e.is_some() { self.st.sel = k } e }
            Some(A::App(k)) => self.st.apps.get(k).map(|a| Entry { name: a.name.clone(), kind: "App", icon: a.icon.clone(), launch: a.launch.clone() }),
            _ => None,
        };
        let Some(e) = e else { return };
        let info = menu::info(&e);
        let pinned = self.st.cfg.pins.iter().flatten().any(|p| menu::is_pin(p, &e, &info));
        let rows = menu::rows(&e, &info, pinned);
        if !rows.is_empty() { self.st.ctx = Some(menu::Ctx { e, info, rows, at, sel: None }) }
    }
    /// Teclas con el menú abierto, y la tecla de menú para abrirlo sobre el resultado elegido.
    fn ctx_key(&mut self, b: usize, vk: VIRTUAL_KEY, shift: bool) -> Option<bool> {
        if vk == VK_APPS || vk == VK_F10 && shift {
            let want = [A::Go(self.st.sel), A::Res(self.st.sel)];
            let hits = match &self.mid { Some(c) => &c.i.hits, None => &self.bars[b].bar.i.hits };
            let (q, a) = hits.iter().find(|h| want.contains(&h.1)).copied()?;
            self.ctx_open(Some(a), (q.x + 60.0, q.cy()));
            if let Some(c) = &mut self.st.ctx { c.sel = Some(0) }
            return Some(true);
        }
        let c = self.st.ctx.as_mut()?;
        let n = c.rows.len();
        match vk {
            VK_ESCAPE => self.st.ctx = None,
            VK_DOWN => c.sel = Some(c.sel.map_or(0, |s| (s + 1) % n)),
            VK_UP => c.sel = Some(c.sel.map_or(n - 1, |s| (s + n - 1) % n)),
            VK_RETURN => { let k = c.sel?; self.ctx_do(b, k) }
            _ => return None,
        }
        Some(true)
    }
    fn ctx_do(&mut self, b: usize, k: usize) {
        let Some(c) = self.st.ctx.take() else { return };
        let Some(d) = c.rows.get(k).copied() else { return };
        let (e, i) = (c.e, c.info);
        let leave = |s: &mut Self| if s.mid.is_some() { s.mid_close(false) } else { s.close_panel(false) };
        match d {
            Do::Open => {
                // La lista puede haber cambiado mientras tanto
                let at = self.st.results.iter().position(|x| x.kind == e.kind && x.launch == e.launch && x.name == e.name);
                match at {
                    Some(k) if self.mid.is_some() => self.mid_go(k, 0),
                    Some(k) => self.act(b, A::Res(k), false),
                    None => { leave(self); self.used(&e.launch, ""); shell::open(&e.launch) }
                }
            }
            Do::Admin => { leave(self); self.used(&e.launch, ""); shell::open_admin(&e.launch, &i) }
            Do::Pin | Do::Unpin => {
                let new = menu::pin(&e, &i, &self.st.apps);
                let pins = self.st.cfg.pins.get_or_insert_with(Vec::new);
                if d == Do::Pin { pins.push(new) } else { pins.retain(|p| !menu::is_pin(p, &e, &i)) }
                self.dirty_cfg = true;
                self.refresh_windows();
                if self.mid.is_some() { self.st.find(false) }
            }
            Do::Where => {
                leave(self);
                if std::path::Path::new(&i.target).exists() { shell::reveal(&i.target) } else { self.toast(ToastKind::Info, &e.icon, "Buscador", "Ya no está en su sitio", &i.target, 6) }
            }
            Do::Copy => { leave(self); shell::copy(&e.launch); self.toast(ToastKind::Info, if e.launch.starts_with("http") { "c_link" } else { "c_text" }, "Portapapeles", "Copiado", &e.launch, 3) }
            Do::Uninstall => { leave(self); shell::open("ms-settings:appsfeatures") }
            Do::Close => { if let Some(w) = e.launch.split('|').next().and_then(|w| w.parse().ok()) { shell::close(w) } leave(self) }
        }
        self.dirty();
        if let Some(c) = &mut self.mid { c.need = true }
    }
}
impl App {
    /// Ventana a la que devolver el teclado: si lo tiene la barra, la última de verdad.
    fn front(&self) -> isize { let f = unsafe { GetForegroundWindow() }; if self.bars.iter().any(|b| b.hwnd == f) { self.st.active } else { f.0 as isize } }
    // ── Alt + Tab ──
    fn alt_step(&mut self, by: i32) {
        if let Some(c) = self.alt.as_mut().filter(|c| !c.bye) { self.alt_quick = None; c.step(by); return }
        self.alt = None; self.alt_on = false;
        self.refresh_windows();
        let mut ws = shell::windows();
        ws.sort_by_key(|w| self.recent.iter().position(|x| x == w).unwrap_or(usize::MAX));
        let now = self.front();
        if let Some(k) = ws.iter().position(|w| *w == now) { let w = ws.remove(k); ws.insert(0, w) }
        #[cfg(debug_assertions)]
        if let Ok(t) = std::env::var("RUSTY_ALTERNA") { ws.retain(|w| shell::title(*w).starts_with(&t)) }
        let items: Vec<alterna::Item> = ws.iter().map(|w| {
            let a = self.st.apps.iter().find_map(|a| a.wins.iter().find(|x| x.0 == *w).map(|x| (a, x)));
            #[allow(unused_mut)] let mut app = a.map_or_else(|| format!("w{w}"), |a| a.0.key.clone());
            #[cfg(debug_assertions)] if std::env::var("RUSTY_ALTERNA").is_ok() { app = shell::title(*w).split(' ').take(2).collect() }
            let name = a.map_or_else(|| shell::title(*w), |a| a.0.name.clone());
            #[cfg(debug_assertions)] let name = if std::env::var("RUSTY_ALTERNA").is_ok() { app.clone() } else { name };
            alterna::Item { w: *w, app, more: 1, name, title: a.map_or(String::new(), |a| a.1.1.clone()), icon: a.map_or(String::new(), |a| a.0.icon.clone()), closing: None }
        }).collect();
        if items.is_empty() { hook::SWITCH.store(false, Relaxed); return }
        // Un toque rápido lleva a la ventana de antes, aunque sea de la misma app y en la lista vayan juntas
        self.alt_quick = if by < 0 { None } else if items[0].w == now { items.get(1) } else { items.first() }.map(|i| i.w);
        let m = self.here();
        #[cfg(debug_assertions)]
        let m = if std::env::var("RUSTY_LATERAL").is_ok() { self.bars[0].hmon } else { m };
        let (work, _, k) = shell::monitor(m);
        let Ok(c) = alterna::Alterna::new(&self.g, self.inst, work, k, items, now, by, &self.st.cfg) else { return };
        self.alt = Some(c);
        // Un toque rápido cambia de ventana sin enseñar nada
        unsafe { SetTimer(Some(self.main), T_ALT, 110, None); }
    }
    fn alt_show(&mut self) {
        let Some(c) = &mut self.alt else { return };
        self.alt_on = true;
        c.need = true;
        c.render(&self.g, &self.st, &self.a);
        c.show()
    }
    /// Se ha soltado Alt (`go`: ir a la elegida) o se ha dejado.
    fn alt_end(&mut self, go: bool) {
        unsafe { let _ = KillTimer(Some(self.main), T_ALT); }
        let Some(c) = self.alt.as_mut().filter(|c| !c.bye) else { return };
        let to = self.alt_quick.filter(|_| !self.alt_on).or(c.items.get(c.sel).map(|i| i.w)).filter(|_| go);
        if self.alt_on { c.bye = true; c.need = true } else { self.alt = None }
        let Some(w) = to else { return };
        // Pruebas: sin quitar el teclado a quien lo tenga
        #[cfg(debug_assertions)]
        if std::env::var("RUSTY_LATERAL").is_ok() { eprintln!("alterna: {}", shell::title(w)); if std::env::var("RUSTY_FINGE").is_ok() { self.close_panel(false); self.foreground(w) } return }
        if self.mid.is_some() { self.mid_close(false) }
        self.close_panel(false);
        hook::tap(0xE8);
        self.raise(w);
        // Windows solo deja pasar delante a quien acaba de recibir una tecla
        unsafe { if !IsIconic(shell::h(w)).as_bool() && GetForegroundWindow() != shell::h(w) { hook::tap(0xE8); shell::focus(w) } }
    }
    /// Alguna ventana ha cambiado: se quitan las cerradas y, si no queda ninguna, se acaba.
    fn alt_prune(&mut self) {
        let Some(c) = self.alt.as_mut().filter(|c| !c.bye) else { return };
        c.prune();
        if c.items.is_empty() { hook::SWITCH.store(false, Relaxed); self.alt_end(false) }
    }
    pub fn alt_over(&mut self, p: Option<(i32, i32)>) {
        let Some(c) = &mut self.alt else { return };
        c.over(p);
        if p.is_none() { c.track = false } else if !c.track && !(cfg!(debug_assertions) && std::env::var("RUSTY_LATERAL").is_ok()) { c.track = true; unsafe { let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: c.hwnd, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); } }
    }
    pub fn alt_click(&mut self, x: i32, y: i32) {
        let Some(c) = self.alt.as_mut().filter(|c| !c.bye) else { return };
        // La X cierra esa ventana y la flechita despliega su app; en los dos casos se sigue eligiendo
        match c.press(x, y) { Some(alterna::Boton::Cerrar(k)) => return c.close(k), Some(alterna::Boton::Abrir(k)) => return c.unfold(k), Some(alterna::Boton::Volver) => return c.fold(), None => {} }
        let k = c.at(x, y);
        if let Some(k) = k { c.sel = k }
        hook::SWITCH.store(false, Relaxed);
        self.alt_end(k.is_some())
    }
    fn mid_is(&self, f: Face) -> bool { self.mid.as_ref().is_some_and(|c| c.face == f) }
    /// ¿Se cierra al irse el teclado a otra ventana? En las pruebas sin foco, no.
    fn mid_focus(&self) -> bool { self.mid.is_some() && !(cfg!(debug_assertions) && std::env::var("RUSTY_LATERAL").is_ok() && std::env::var("RUSTY_FOCO").is_err()) }
    fn mid_toggle(&mut self, f: Face) { if self.mid_is(f) { self.mid_close(true) } else { self.mid_open(f) } }
    fn mid_open(&mut self, face: Face) {
        let was = self.mid.is_some() || self.open_panel().is_some();
        if self.mid.is_none() { self.screens(); self.st.here = self.spot() }
        let m = unsafe { match &self.mid { Some(c) => HMONITOR(c.mon as _), None => MonitorFromPoint(shell::cursor(), MONITOR_DEFAULTTONEAREST) } };
        self.close_panel(false);
        let (work, _, k) = shell::monitor(m);
        let Ok(mut c) = Center::new(&self.g, self.inst, m.0 as isize, work, k, face, &self.st) else { return };
        self.st.sure = None; self.st.ask = None;
        if face == Face::Find { self.st.mode = 0; self.st.search.set(""); self.st.found.clear(); self.refresh_windows(); self.st.find(true); self.st.focus = Some(Field::Search); busca::refresh() } else { self.st.focus = None }
        let hwnd = c.hwnd;
        c.render(&self.g, &self.st, &self.a);
        c.need = true;
        self.mid = Some(c);
        self.blink();
        unsafe {
            // Pruebas: sin quitar el teclado a quien lo tenga
            if !self.mid_focus() { let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE); return }
            if !was { self.prev_fg = self.front() }
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            if !SetForegroundWindow(hwnd).as_bool() || GetForegroundWindow() != hwnd { hook::tap(0xE8); let _ = SetForegroundWindow(hwnd); }
            let _ = SetFocus(Some(hwnd));
        }
    }
    /// `back`: devolver el teclado a la ventana de antes.
    fn mid_close(&mut self, back: bool) {
        let Some(c) = self.mid.take() else { return };
        self.st.focus = None;
        self.st.ctx = None;
        self.st.results.clear(); self.st.found.clear(); self.st.search.set("");
        self.blink();
        unsafe { if back && GetForegroundWindow() == c.hwnd && IsWindow(Some(shell::h(self.prev_fg))).as_bool() { let _ = SetForegroundWindow(shell::h(self.prev_fg)); } }
    }
    /// Se ha copiado algo.
    pub fn copied(&self) { if self.st.cfg.clips { porta::send(porta::Cmd::Read) } }
    fn clip_save(&self, gone: Vec<u64>) { if !gone.is_empty() { porta::send(porta::Cmd::Drop(gone)) } porta::send(porta::Cmd::Save(self.st.clips.clone())) }
    fn clip_show(&mut self) { if self.mid_is(Face::Find) && self.st.mode == busca::CLIPS { let k = self.st.sel; self.st.find(false); self.st.sel = k.min(self.st.results.len().saturating_sub(1)) } self.dirty() }
    fn clip_at(&self, k: usize) -> Option<&porta::Clip> { let id = self.st.results.get(k)?.launch.split('|').next()?.parse::<u64>().ok()?; self.st.clips.iter().find(|c| c.id == id) }
    fn used(&mut self, key: &str, typed: &str) { self.st.uso.add(key, typed, self.st.now.date.num()); self.st.uso.save() }
    /// Cumple una orden escrita en el buscador.
    fn order(&mut self, o: Orden) {
        // Apagar pide una segunda pulsación, salvo que se haya escrito entero para más tarde
        let asked = matches!(o, Orden::Apagar(1..) | Orden::Reiniciar(1..)) && ordenes::parse(&self.st.search.text, self.st.now, &[], None).is_some_and(|p| p.same(&o));
        if matches!(o, Orden::Apagar(_) | Orden::Reiniciar(_)) && !asked && !self.st.sure.as_ref().is_some_and(|p| p.same(&o)) { self.st.sure = Some(o); self.st.find(false); return self.dirty() }
        self.mid_close(!matches!(o, Orden::Bloquear | Orden::Suspender | Orden::Abrir(..) | Orden::Panel(_)));
        self.st.sure = None;
        self.obey(o)
    }
    /// Hace una detrás de otra: la siguiente espera a que las ventanas de la anterior estén en su sitio.
    fn next(&mut self) { while self.wait.is_none() { let Some(o) = self.queue.pop_front() else { return }; self.obey(o) } }
    /// Cumple una orden ya confirmada.
    fn obey(&mut self, o: Orden) {
        let say = |s: &mut Self, icon: &str, title: &str, body: &str| s.toast(ToastKind::Info, icon, "Hecho", title, body, 4);
        match o {
            Orden::Apagar(0) => { self.save_session(); power("/s") }
            Orden::Reiniciar(0) => { self.save_session(); power("/r") }
            Orden::Apagar(s) | Orden::Reiniciar(s) => {
                let again = matches!(o, Orden::Reiniciar(_));
                let t = (self.st.now.mins() as u32 * 60 + self.st.now.s as u32 + s) / 60 % 1440;
                let clock = hhmm(t as u16);
                self.st.off = Some(Off { at: Instant::now() + Duration::from_secs(s as u64), again, clock: clock.clone(), warned: s < 90 });
                say(self, if again { "o_again" } else { "o_power" }, &format!("Se {} a las {clock}", if again { "reinicia" } else { "apaga" }), "Win + Q y «cancelar» para pararlo")
            }
            Orden::Cancelar => if let Some(o) = self.st.off.take() { say(self, "o_x", if o.again { "Reinicio cancelado" } else { "Apagado cancelado" }, "El PC sigue encendido") },
            Orden::Suspender => { std::thread::spawn(|| unsafe { let _ = windows::Win32::System::Power::SetSuspendState(false, false, false); }); }
            Orden::Bloquear => unsafe { let _ = windows::Win32::System::Shutdown::LockWorkStation(); },
            Orden::Tempo(s) => { self.st.timer = Timer { total: s, left: s as f64, end: Some(Instant::now() + Duration::from_secs(s as u64)) }; self.dirty() }
            Orden::ParaTempo => { let m = self.st.cfg.timer_min * 60; self.st.timer = Timer { total: m, left: m as f64, end: None }; self.dirty() }
            Orden::Energia(k) => { let ok = ordenes::energy(k); let (_, n, d) = Orden::Energia(k).show(&self.st); if ok { say(self, "o_leaf", &n, &d) } else { self.toast(ToastKind::Info, "o_leaf", "Modo de energía", "Windows no deja cambiarlo", "Este PC no tiene modos de energía", 6) } }
            Orden::Volumen(v) => { let v = v as f32 / 100.0; if let Some(a) = &self.audio { a.set(v) } self.st.vol = v; self.osd(None, v, false, false) }
            Orden::Silencio(on) => { if let Some(a) = &self.audio { a.mute(on) } self.st.mute = on; let v = self.st.vol; self.osd(None, v, on, false) }
            Orden::Modo(k) => { if self.st.cfg.modos.get(k).is_some_and(|m| !m.apps.is_empty()) { self.wait = Some(Instant::now()) } if self.st.cfg.modo != Some(k) || self.wait.is_some() { self.modo(Some(k)) } }
            Orden::Plantilla(k, at) => { let v = self.whither(at); self.layouts(v.into_iter().map(|m| (m, k)).collect()); let (i, n, d) = Orden::Plantilla(k, at).show(&self.st); say(self, i, &n, &d) }
            Orden::Mosaico(at) => { let v = self.whither(at); self.tile(v) }
            Orden::Abrir(v, how) => {
                self.close_panel(false);
                self.screens();
                let here = self.here().0 as usize;
                self.wait = Some(Instant::now());
                shell::gather(v, how, here)
            }
            Orden::Cerrar(v) => {
                let mut n = 0;
                for q in &v { for w in self.app_of(q).map(|a| a.wins.iter().map(|w| w.0).collect::<Vec<_>>()).unwrap_or_default() { shell::close(w); n += 1 } }
                if n == 0 { say(self, "o_x", &format!("{} no tiene ventanas abiertas", v[0].name), "") }
            }
            Orden::Fondo(k) => self.act(0, A::Wall(k), false),
            Orden::Panel(p) => { let b = self.cursor_bar(); self.open_panel_on(b, p) }
            Orden::Escritorio => hook::win_combo(b'D' as u16),
            Orden::Deshacer => self.undo(),
            Orden::Sube(d) => { let v = (self.st.vol + d as f32 / 100.0).clamp(0.0, 1.0); self.obey(Orden::Volumen((v * 100.0).round() as u8)) }
            Orden::VolApp(q, d, v) => {
                let (exe, icon) = (self.exe_of(&q), q.icon.clone());
                let is = |p| !exe.is_empty() && shell::pid_exe(p).to_lowercase() == exe;
                if spoty(&exe) && crate::spoti::has_vol() { crate::spoti::vol(match d { Some(d) => crate::spoti::Vol::Step(d as f32 / 100.0), None => crate::spoti::Vol::Set(v as f32 / 100.0) }); if d.is_none() { self.st.mus_vol = Some(v as f32 / 100.0); self.osd(Some(icon), v as f32 / 100.0, false, false) } return }
                let r = self.audio.as_ref().and_then(|a| match d { Some(d) => a.app(d as f32 / 100.0, is), None => a.app_put(Ok(v as f32 / 100.0), is).then_some(v as f32 / 100.0) });
                match r { Some(v) => self.osd(Some(icon), v, false, false), None => say(self, "o_mute", &format!("{} no está sonando", q.name), "") }
            }
            Orden::Calla(q, on) => { let exe = self.exe_of(&q); let ok = self.audio.as_ref().is_some_and(|a| a.app_put(Err(on), |p| !exe.is_empty() && shell::pid_exe(p).to_lowercase() == exe)); say(self, "o_mute", &if ok { format!("{} {}", q.name, if on { "en silencio" } else { "vuelve a sonar" }) } else { format!("{} no está sonando", q.name) }, "") }
            Orden::Suena(k) => { let on = self.st.media.as_ref().is_some_and(|m| m.playing); if self.st.media.is_none() { say(self, "o_mute", "No hay música abierta", "") } else { match k { 0 if on => self.act(0, A::Play, false), 1 if !on => self.act(0, A::Play, false), 2 => self.act(0, A::Next, false), 3 => self.act(0, A::Prev, false), _ => {} } } }
            Orden::Spoti(p) => { say(self, "o_nota", &p.label(), "Buscándolo en Spotify…"); std::thread::spawn(move || crate::bus::post(Msg::Spoti(crate::spoti::put(&p)))); }
            Orden::Micro(_) | Orden::Sordo(_) | Orden::Cuelga if self.st.call.is_none() => say(self, "o_call", "No estás en una llamada", "Cuando entres en una de Discord lo haré"),
            Orden::Varias(v) => { self.queue.extend(v); self.next() }
            Orden::Micro(off) => self.call_mic(off),
            Orden::Sordo(on) => self.call_deaf(on),
            Orden::Cuelga => if self.st.call.as_ref().is_some_and(|c| c.sala.is_some()) { discord::send(discord::Cmd::Hang) } else { let b = self.cursor_bar(); self.open_panel_on(b, P::CallLink) },
            Orden::SinModo => self.modo(None),
            Orden::Recuerda(n) => self.learn(&n),
            Orden::Encargo(t) => match self.charge(&t) { Ok(()) => self.toast(ToastKind::Info, ia::badge(), "Encargo", "En ello", &t, 4), Err(e) => self.toast(ToastKind::Info, "o_x", "Encargo", "No se puede", &e, 6) },
            Orden::Cuando(k, h, d, v, call, never) => {
                let a: Vec<rutinas::Abre> = v.iter().map(|q| rutinas::Abre { name: q.name.clone(), exe: self.exe_of(q), icon: q.icon.clone() }).filter(|a| !a.exe.is_empty()).collect();
                let Some(m) = self.st.cfg.modos.get_mut(k) else { return };
                if never { m.cuando = Default::default() }
                if h.is_some() { m.cuando.hora = h; m.cuando.dias = d }
                for x in a { if !m.cuando.apps.iter().any(|y| y.exe.eq_ignore_ascii_case(&x.exe)) { m.cuando.apps.push(x) } }
                if let Some(c) = call { m.cuando.llamada = c }
                let (i, n, t) = (m.icon, m.name.clone(), if m.cuando.any() { m.cuando.text() } else { "Solo a mano".into() });
                self.dirty_cfg = true;
                self.toast(ToastKind::Info, &format!("modo{i}"), "Rutinas", &format!("{n} se pone solo"), &t, 5)
            }
            Orden::Actualizar => { let b = self.cursor_bar(); self.act(b, A::UpdNow, false) }
            // Solo salen hablando en directo, y allí se hacen aparte
            Orden::Mano(_) => {}
            Orden::Ven(..) => self.ia_do(ia::Haz::Orden(o), channel().0),
            Orden::Ajuste(k) => shell::open(&format!("ms-settings:{}", crate::llano::AJUSTES[k % crate::llano::AJUSTES.len()].1)),
            Orden::Recorte => shell::open("ms-screenclip:"),
            Orden::Busca(q, e) => if let Ok(ia::Haz::Web(u, _)) = ia::read("web", &serde_json::json!({ "buscar": q, "en": e }), &habla::Voc::new(&self.st, 0), false) { shell::open(&u) },
            Orden::Tarea(t) => { say(self, "o_todo", &t, "Está en tus tareas"); self.st.cfg.todos.insert(0, Todo { text: t, done: false }); self.dirty_cfg = true }
            Orden::Evento(t) => { let (_, n, d) = Orden::Evento(t.clone()).show(&self.st); self.st.cal_ed.set(&t); self.act(0, A::EvAdd, false); say(self, "campana", &n, &d) }
        }
    }
    /// Pantallas de las que habla una orden.
    fn whither(&mut self, at: Option<habla::Donde>) -> Vec<HMONITOR> { self.screens(); match at { Some(habla::Donde::Todas) => shell::monitors(), Some(habla::Donde::Una(k)) => self.st.screens.get(k).map(|s| HMONITOR(s.h as _)).into_iter().collect(), None => vec![self.here()] } }
    fn app_of(&self, q: &habla::Quien) -> Option<&AppItem> {
        let same = |a: &&AppItem| a.launch.eq_ignore_ascii_case(&q.launch) || a.name.eq_ignore_ascii_case(&q.name) || (!q.exe.is_empty() && shell::same_exe(&a.exe, &q.exe));
        self.st.apps.iter().filter(|a| !a.wins.is_empty()).find(same).or_else(|| self.st.apps.iter().find(same))
    }
    fn exe_of(&self, q: &habla::Quien) -> String { self.app_of(q).map(|a| a.exe.clone()).filter(|e| !e.is_empty()).unwrap_or_else(|| q.exe.clone()).to_lowercase() }
    /// Ya están abiertas las apps que se pidieron: se colocan.
    fn ready(&mut self, ws: Vec<isize>, how: habla::Como, here: usize, lost: Vec<String>) {
        if !lost.is_empty() { self.toast(ToastKind::Info, "o_open", "Abrir", &format!("No he podido abrir {}", lost.join(", ")), "", 6) }
        if ws.is_empty() { return }
        // Lo siguiente que escriba Claude va a la que acaba de abrir, aunque no haya podido ponerse delante
        if self.ia_tx.is_some() { self.glow(&ws); crate::manos::aim(ws[0]) }
        if !(how.tile || how.max || how.zone.is_some() || how.layout.is_some() || how.at.is_some()) { for w in ws.iter().rev() { self.raise(*w) } return }
        self.screens();
        let ms = match how.at {
            // Una sola se queda en la pantalla donde está
            None if how.zone.is_some() && ws.len() == 1 => vec![unsafe { MonitorFromWindow(HWND(ws[0] as _), MONITOR_DEFAULTTONEAREST) }],
            None => vec![HMONITOR(here as _)], a => self.whither(a) };
        if ms.is_empty() { return }
        // En varias pantallas se reparten por turnos
        let mut each: Vec<Vec<isize>> = vec![vec![]; ms.len()];
        for (k, w) in ws.iter().enumerate() { each[k % ms.len()].push(*w) }
        let mut all = vec![];
        for (m, ws) in ms.into_iter().zip(each) {
            if ws.is_empty() { continue }
            let z: Vec<zones::F4> = if let Some(z) = how.zone { vec![z; ws.len()] } else if how.max { vec![[0.0, 0.0, 1.0, 1.0]; ws.len()] } else if let Some((k, l)) = how.layout.and_then(|k| Some((k, self.st.cfg.layouts.get(k)?))) {
                let z = l.tree.rects();
                let o = zones::by_size(&z);
                self.st.cfg.zone_of.insert(shell::monitor(m).1, k); self.dirty_cfg = true;
                (0..ws.len()).map(|i| z[o[i.min(o.len() - 1)]]).collect()
            } else { zones::mosaic(ws.len()) };
            all.push((m, ws.into_iter().zip(z).collect()));
        }
        self.put(all, true);
        self.st.can_undo = !self.before.is_empty();
        self.screens();
        self.dirty()
    }

    // ── Hablarle a la barra ──
    /// Puesto de la pantalla en la que se está.
    fn spot(&self) -> usize { let h = self.here().0 as isize; self.st.screens.iter().position(|s| s.h == h).unwrap_or(0) }
    pub fn talk(&mut self, on: bool) {
        // Esperando a que Claude pueda oír: soltar la tecla no cuenta, y otro toque lo deja
        if self.st.voz.as_ref().is_some_and(|v| v.espera.is_some()) { if on { self.st.voz = None; self.dirty() } return }
        if !on { return voz::send(voz::Cmd::End) }
        self.oye(true)
    }
    /// Claude está arrancando (al abrir la barra, por ejemplo): en cuanto pueda oír se abre el micro. Si tarda demasiado, escucha Windows.
    fn espera(&mut self) {
        let Some(t) = self.st.voz.as_ref().and_then(|v| v.espera) else { unsafe { let _ = KillTimer(Some(self.main), T_ESPERA); } return };
        // Ni siquiera está arrancando: no va a llegar
        let no = Instant::now() >= t || !oreja::waking() && t.saturating_duration_since(Instant::now()).as_millis() < 6000;
        if !oreja::ready() && !no { return }
        unsafe { let _ = KillTimer(Some(self.main), T_ESPERA); }
        self.st.voz = None;
        self.oye(false)
    }
    fn oye(&mut self, espera: bool) {
        // Otro toque mientras escucha: se calla. En una conversación, si no hay nada a medio decir, se cierra sin más
        if self.st.voz.as_ref().is_some_and(|v| v.end.is_none()) {
            if self.dir.as_ref().is_some_and(|d| !d.end && !d.full.is_empty() && d.v.toks().is_empty() && d.quiet().0 > 900) { self.hang(); return self.direct() }
            return voz::send(voz::Cmd::Stop)
        }
        self.screens();
        let here = self.spot();
        self.pretend();
        let v = habla::Voc::new(&self.st, here);
        // Sin acabar de prepararla, se enseña lo que falta. La siguiente vez ya no: escucha Windows, que solo entiende lo sencillo
        if self.st.cfg.ia && !oreja::ready() {
            if !self.trust_asked && !self.ready_ia() { self.trust_asked = true; self.st.prep.quiere = true; let b = self.cursor_bar(); return self.open_panel_on(b, P::AjIa) }
            self.ear_sync();
            // Windows entiende mal lo que no es una orden de las suyas: mejor esperar un par de segundos a quien sabe. A una pregunta contesta él
            if espera && self.ready_ia() && self.st.ia.as_ref().is_none_or(|c| c.q.is_none()) {
                #[cfg(debug_assertions)] eprintln!("charla: espera a Claude");
                self.st.voz = Some(voz::Voz { espera: Some(Instant::now() + Duration::from_secs(7)), ..Default::default() });
                unsafe { SetTimer(Some(self.main), T_ESPERA, 50, None); }
                return self.dirty()
            }
        }
        // Lo que se le dice a la barra no se oye en la llamada
        self.hush(true);
        let ia = self.st.cfg.ia;
        let live = ia && self.st.cfg.ia_vivo > 0 && oreja::ready();
        // Vuelve a hablarle mientras trabaja: es la misma conversación, y puede corregirle
        let again = live && ia::busy() && self.st.ia.as_ref().is_some_and(|c| c.end.is_none() && c.q.is_none() && c.chat);
        // Mientras se habla, Claude va arrancando. Si estaba con algo, lo deja, salvo que se le esté contestando
        if ia && !again {
            match &self.st.ia { Some(c) if c.end.is_none() && c.q.is_none() => self.ia_stop(), _ => {} }
            if self.st.ia.as_ref().is_none_or(|c| c.q.is_none()) { self.st.ia = None; if !oreja::ready() || self.st.ollama() && self.st.cfg.ia_vivo == 0 { ia::send(ia::Cmd::Warm(self.st.modelo(), false)) } }
        }
        // A una pregunta de «sí» o «no» contesta el reconocedor de Windows; lo demás lo escucha Claude
        self.ear = ia && oreja::ready() && (self.st.ia.is_none() || again);
        if ia { crate::manos::prepare() }
        self.dir = None;
        let live = live && self.ear;
        #[cfg(debug_assertions)] eprintln!("charla: escucha {}", if self.ear { "Claude" } else { "Windows" });
        // Aunque no se vaya actuando, lo que se dice se ve según se dice
        oreja::LIVE.store(self.ear, Relaxed);
        oreja::CHARLA.store(live, Relaxed);
        if live {
            if again { ia::send(ia::Cmd::Sigue); if let Some(c) = &mut self.st.ia { c.live = true } } else {
                // La primera: es la que antes puede contestar. Con un juego delante la gráfica es suya
                if self.laya_on() { crate::laya::send(crate::laya::Cmd::Abre) }
                crate::manos::chat(self.ia_n + 1);
                let t = self.ia_ctx() + PREPARADO;
                ia::send(ia::Cmd::Prepara(self.live_model(), t));
                // Siempre con el más rápido: solo adelantan lo sencillo, y lo repasa el elegido
                if self.st.cfg.ia_ayuda { crate::carril::send(crate::carril::Cmd::Abre(if self.st.ollama() { self.st.modelo() } else { ia::MODELS[0].0.into() })) }
            }
            let mut voc = habla::Voc::new(&self.st, here);
            voc.manos = crate::manos::on(); voc.charla = true;
            self.dir = Some(Directo::new(voc, again));
            unsafe { SetTimer(Some(self.main), T_DIR, 30, None); }
        }
        if self.ear { voz::send(voz::Cmd::Solo(v.grammar(), Some(v.libre()), live)); oreja::send(oreja::Cmd::Rec) } else { voz::send(voz::Cmd::Go(v.grammar(), (ia && self.ready_ia()).then(|| v.libre()))) }
        self.voc = Some(v);
        self.st.voz = Some(voz::Voz::default());
        self.dirty()
    }
    fn voz(&mut self, e: voz::Ev) {
        // Con una pregunta delante, lo que se diga es la respuesta
        let asked = self.st.ia.as_ref().is_some_and(|c| c.q.is_some());
        let e = match e {
            voz::Ev::Libre(v, guess, c) => {
                let real = |t: &String| self.voc.as_ref().map_or(t.clone(), |x| x.real(t));
                let said: Vec<String> = v.iter().map(real).collect();
                if asked { self.st.voz = None; self.hush(false); self.ia_said(&said); return self.dirty() }
                // Puede ser una orden de las de siempre, dicha de una forma que el dictado coge mejor
                if voz::fantasma(v[0].split_whitespace().count(), voz::TODO).is_some() { return self.voz(voz::sorda()) }
                let easy = v.iter().find(|t| self.voc.as_ref().is_some_and(|x| x.parse(t).is_some())).cloned();
                if let Some(t) = easy { voz::Ev::Done(t, 1.0) }
                else if c >= voz::SURE && v[0].split(' ').count().abs_diff(guess.split(' ').count()) < 2 && self.voc.as_ref().and_then(|x| x.parse(&guess)).is_some_and(|o| !o.iter().any(hard)) { voz::Ev::Done(guess, c) }
                // La voz de Windows, escuchando sin frases fijas, entiende demasiadas cosas mal para pasárselas a Claude si él está a punto de poder oír
                else if oreja::waking() { voz::Ev::Fail("Claude aún se está preparando. Prueba en unos segundos".into()) }
                else { self.st.voz = None; self.hush(false); self.ia_ask(&said[0].clone(), &said); return }
            }
            voz::Ev::Done(t, _) if asked => { self.st.voz = None; self.hush(false); self.ia_said(&[t]); return self.dirty() }
            e => e,
        };
        if self.ear && matches!(e, voz::Ev::Off | voz::Ev::Fail(_)) { self.ear = false; oreja::send(oreja::Cmd::Drop) }
        // En directo, con algo ya hecho, lo que cuenta es lo que se ha ido leyendo
        if self.st.voz.is_some() && matches!(e, voz::Ev::Off | voz::Ev::Fail(_) | voz::Ev::Nothing) { if let Some(d) = &mut self.dir { if d.full.is_empty() && !d.busy { self.dir = None } else { d.end = true; self.st.voz = None; self.hush(false); return self.dirty() } } }
        let Some(z) = &mut self.st.voz else { return };
        if z.end.is_some() { return }
        let close = |s: &mut Self, ok: bool, t: String, ms: u64| { if let Some(z) = &mut s.st.voz { z.text = t; z.since = Instant::now(); z.end = Some((ok, Instant::now() + Duration::from_millis(ms))) } s.hush(false); unsafe { SetTimer(Some(s.main), T_VOZ, ms as u32 + 20, None); } };
        match e {
            voz::Ev::Level(v) => z.lvl = v,
            voz::Ev::Heard(t) => { if let Some(v) = &self.voc { crate::vida::hear(&mut z.words, &t, |w| directo::known(w, v)) } z.text = t }
            // Si no se ve ninguna isla se avisa con un sonido
            voz::Ev::Nothing if self.bars.iter().all(|b| !b.bar.up()) => { unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK); } close(self, false, "No te he entendido".into(), 1700) }
            voz::Ev::Nothing => { let t = self.st.cfg.modos.first().map_or("No te he entendido".into(), |m| format!("No te he entendido. Prueba «modo {}»", m.name.to_lowercase())); close(self, false, t, 2600) }
            voz::Ev::Fail(t) => close(self, false, t, 3500),
            voz::Ev::Libre(..) => {}
            voz::Ev::Quiet => { z.quiet = true; if self.ear { oreja::send(oreja::Cmd::Sent) } }
            voz::Ev::Off => { self.st.voz = None; self.hush(false) }
            voz::Ev::Done(t, c) => {
                let v = self.voc.as_ref().and_then(|v| v.parse(&t)).unwrap_or_default();
                #[cfg(debug_assertions)] eprintln!("voz: «{t}» {c:.2} -> {v:?}");
                let hard = v.iter().any(hard);
                if v.is_empty() || c < if hard { voz::SURER } else { voz::SURE } { close(self, false, if v.is_empty() || c < 0.25 { "No te he entendido".into() } else { format!("No lo he oído claro: {t}") }, 2600) }
                else {
                    let mut n = t.clone(); if let Some(f) = n.get_mut(0..1) { f.make_ascii_uppercase() }
                    close(self, true, n, 1300);
                    for o in &v { if let Orden::Abrir(q, _) = o { if let [q] = &q[..] { self.aprende(&t, q) } } }
                    self.queue.extend(v);
                    self.next()
                }
            }
        }
        self.dirty()
    }

    // ── Claude ──
    /// Enciende un marco en las ventanas que toca.
    fn glow(&mut self, ws: &[isize]) {
        self.halos.clear();
        let mut by: Vec<(HMONITOR, Vec<isize>)> = vec![];
        for w in ws { let m = shell::on_monitor(*w); match by.iter_mut().find(|b| b.0 == m) { Some(b) => b.1.push(*w), None => by.push((m, vec![*w])) } }
        for (m, _) in by { let Some(bar) = self.bars.iter().find(|b| unsafe { MonitorFromWindow(b.hwnd, MONITOR_DEFAULTTONEAREST) } == m).or(self.bars.first()).map(|b| b.hwnd) else { return }; let (work, _, k) = shell::monitor(m); if let Ok(h) = crate::overlay::Halo::new(&self.g, self.inst, bar, work, k, ws.to_vec()) { self.halos.push(h) } }
    }
    /// Pruebas: solo existen las apps que se digan.
    fn pretend(&mut self) { #[cfg(debug_assertions)] if let Ok(v) = std::env::var("RUSTY_APPS") { self.st.apps.retain(|a| v.to_lowercase().contains(&a.exe.to_lowercase()) && !a.exe.is_empty()); self.st.all_apps = v.split(';').filter_map(|x| x.split_once('|')).map(|(n, l)| Entry { name: n.into(), kind: "App", icon: String::new(), launch: l.into() }).collect() } }
    /// Ya se ha pasado por la preparación: está Claude Code y se ha aceptado su carpeta.
    fn ready_ia(&self) -> bool { ia::find().is_some() && oreja::trusted() }
    fn ia_onoff(&mut self, on: bool) {
        self.st.cfg.ia = on;
        crate::manos::LIBRE.store(on && self.st.cfg.ia_libre, Relaxed);
        if !on { if self.st.voz.as_ref().is_some_and(|v| v.espera.is_some()) { self.st.voz = None } self.ia_stop(); self.st.ia = None; ia::send(ia::Cmd::Stop) }
        self.dirty_cfg = true;
        self.ear_sync(); self.live_sync();
        if on { self.toast(ToastKind::Info, "o_ia", "Claude", "Ya puedes pedirle lo que quieras", "Pulsa Win + J y habla. Tu voz y lo que pidas van a Anthropic con tu cuenta de Claude", 12) }
        self.dirty()
    }
    /// Pone en marcha un paso de la preparación.
    fn prep_go(&mut self, p: prepara::Paso) {
        if matches!(self.st.prep.es(p), prepara::Est::Va(..)) { return }
        self.st.prep.hecho.push(p);
        self.st.prep.est[p as usize] = prepara::Est::Va("Un momento…".into(), None);
        prepara::haz(p);
        self.dirty()
    }
    /// Lo siguiente que toque, si se ha pedido todo.
    fn prep_next(&mut self) {
        if self.st.prep.auto { for p in self.st.prep.toca() { self.prep_go(p) } }
        self.dirty()
    }
    /// Un paso de la preparación ha cambiado.
    fn prep(&mut self, p: prepara::Paso, e: prepara::Est) {
        use prepara::{Est, Paso};
        #[cfg(debug_assertions)] eprintln!("prepara {p:?}: {e:?}");
        let (going, busy) = (matches!(e, Est::Va(..)), self.st.prep.busy());
        let ok = matches!(e, Est::Bien(_)) && !matches!(self.st.prep.es(p), Est::Bien(_));
        // Lo que se había mirado antes de empezar no tapa lo que está en marcha
        self.st.prep.est[p as usize] = e;
        if going { return self.dirty() }
        // Con Claude Code recién puesto ya se puede mirar la cuenta, y con la cuenta, la carpeta
        if ok && p == Paso::Claude && !matches!(self.st.prep.es(Paso::Cuenta), Est::Bien(_)) { self.st.prep.est[Paso::Cuenta as usize] = Est::Mira; prepara::mira(Paso::Cuenta) }
        if ok && p == Paso::Carpeta { self.trust_asked = false; self.ear_sync(); self.live_sync() }
        if self.st.prep.mirando() { return self.dirty() }
        if self.st.prep.lista() && self.st.prep.quiere { self.st.prep.quiere = false; if !self.st.cfg.ia { self.ia_onoff(true) } else { self.ear_sync(); self.live_sync() } }
        self.prep_next();
        // Ha acabado, y quizá ya no se está mirando el panel
        if busy && !self.st.prep.busy() && self.st.prep.auto {
            self.st.prep.auto = false;
            if !self.panel_is(&[P::AjIa]) { if self.st.prep.lista() { self.toast(ToastKind::Info, "o_ia", "Claude", "La IA está lista", "Pulsa Win + J y habla. Tu voz y lo que pidas van a Anthropic con tu cuenta de Claude", 12) } else { self.toast(ToastKind::Info, "o_ia", "Claude", "Falta algo para la IA", "Mira qué es en Ajustes > Claude y voz > Preparar la IA", 12) } }
        }
        self.dirty()
    }
    /// Tiene a Claude Code preparado para escuchar, o lo cierra.
    fn ear_sync(&mut self) { if self.keep && !(cfg!(debug_assertions) && std::env::var("RUSTY_CARPETA").is_ok()) { return } oreja::send(oreja::Cmd::Keep((self.st.cfg.ia && self.st.cfg.voice).then(|| self.st.cfg.ia_modelo.clone()))) }
    /// Deja arrancado, o cierra, el Claude que oye en directo.
    fn live_sync(&mut self) {
        if self.keep && !(cfg!(debug_assertions) && std::env::var("RUSTY_CARPETA").is_ok()) { return }
        if self.st.cfg.ia && self.st.cfg.voice && self.st.cfg.ia_vivo > 0 && oreja::trusted() { ia::send(ia::Cmd::Warm(self.live_model(), true)) } else { ia::send(ia::Cmd::Drop) }
    }
    /// Con el micro abierto se le acaba de cambiar el Claude a la conversación: al nuevo hay que contarle de qué va.
    fn sigue(&mut self) {
        if self.dir.as_ref().is_none_or(|d| d.end) { return }
        let t = self.ia_ctx() + PREPARADO;
        ia::send(ia::Cmd::Prepara(self.live_model(), t))
    }
    /// Enciende o apaga el modo libre. Claude Code recibe sus funciones al arrancar: hay que abrirlo otra vez.
    fn free(&mut self, on: bool) {
        self.st.cfg.ia_libre = on; self.dirty_cfg = true;
        crate::manos::LIBRE.store(self.st.cfg.ia && on, Relaxed);
        self.ia_again()
    }
    /// Cuánto pregunta: 0 lo delicado, 1 solo lo grave, 2 nada.
    fn pide(&mut self, k: u8) {
        self.st.cfg.ia_turbo = k > 0; self.st.cfg.ia_yolo = k > 1; self.dirty_cfg = true;
        crate::manos::TURBO.store(k > 0, Relaxed);
        crate::manos::YOLO.store(k > 1, Relaxed);
        self.ia_again()
    }
    fn ia_again(&mut self) {
        crate::carril::send(crate::carril::Cmd::Cierra);
        ia::send(ia::Cmd::Stop);
        oreja::send(oreja::Cmd::Vieja);
        self.ear_sync();
        self.live_sync();
        self.sigue();
        self.dirty()
    }
    /// Pone algo encima de la pantalla: señalando un sitio, o un cuadro suelto.
    fn ensena(&mut self, c: crate::guia::Cartel) {
        if c.texto.is_empty() { return self.guia_fuera() }
        self.guia_va = None;
        if let Some(a) = self.st.ia.as_ref().map(|c| c.ask.clone()).filter(|a| !a.is_empty() && !crate::guia::sigue(&[a])) { self.guia_ask = a }
        if !c.mas { for u in &mut self.guias { u.quita() } }
        let ms: Vec<HMONITOR> = match c.q { Some(q) => vec![unsafe { MonitorFromRect(&RECT { left: q[0], top: q[1], right: q[2], bottom: q[3] }, MONITOR_DEFAULTTONEAREST) }], None => { let v = self.whither(c.pantalla); if v.is_empty() { vec![self.here()] } else { v } } };
        for m in ms {
            if !self.guias.iter().any(|u| u.mon == m.0 as isize) {
                let Some(bar) = self.bars.iter().find(|b| unsafe { MonitorFromWindow(b.hwnd, MONITOR_DEFAULTTONEAREST) } == m).or(self.bars.first()).map(|b| b.hwnd) else { return };
                let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                if !unsafe { GetMonitorInfoW(m, &mut i) }.as_bool() { continue }
                let (work, _, k) = shell::monitor(m);
                match crate::guia::Guia::new(&self.g, self.inst, bar, m.0 as isize, shell::i4(i.rcMonitor), work, k) { Ok(u) => self.guias.push(u), Err(_) => continue }
            }
            if let Some(u) = self.guias.iter_mut().find(|u| u.mon == m.0 as isize) { u.pon(c.clone()) }
        }
        #[cfg(debug_assertions)] eprintln!("guía: {c:?}");
        hook::GUIA.store(true, Relaxed);
        // Lo de antes de señalarlo no cuenta como pulsado
        unsafe { let _ = GetAsyncKeyState(VK_LBUTTON.0 as i32); SetTimer(Some(self.main), T_GUIA, 60, None); }
        self.dirty()
    }
    /// La quita, y «siguiente» vuelve a ser la canción.
    fn guia_fuera(&mut self) { for u in &mut self.guias { u.quita() } crate::guia::acaba(); self.guia_va = None; self.dirty() }
    fn guia_mira(&mut self) {
        let clic = unsafe {
            let s = GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16;
            let (abajo, antes) = (s & 0x8000 != 0, std::mem::replace(&mut self.guia_btn, s & 0x8000 != 0));
            let mut p = POINT::default();
            (!antes && (abajo || s & 1 != 0) && GetCursorPos(&mut p).is_ok()).then_some(p)
        };
        // En las pruebas los clics no son los del ratón de quien esté usando el PC
        #[cfg(debug_assertions)] let clic = match std::env::var("RUSTY_CLIC") { Ok(f) => std::fs::read_to_string(&f).ok().and_then(|t| { let _ = std::fs::remove_file(&f); let (x, y) = t.trim().split_once(',')?; Some(POINT { x: x.parse().ok()?, y: y.parse().ok()? }) }), Err(_) => clic };
        use crate::guia::Toque;
        let mut t = None;
        for u in &mut self.guias { if let Some(x) = u.mira(clic) { if t.is_none() || matches!(x, Toque::Dado(_)) { t = Some(x) } } }
        if let Some(x) = t {
            let faltan: usize = self.guias.iter().map(|u| u.faltan()).sum();
            match &x {
                // Con varias cosas señaladas, cuando no quede ninguna
                Toque::Dado(_) if faltan > 0 => for u in &mut self.guias { u.suelta() },
                // Sin nombre no se puede saber si sigue ahí
                Toque::Otra(n) if n.is_empty() || faltan > 1 => {}
                // Un momento, a que la ventana cambie; si sigue pulsando, se espera a que pare
                _ => if !matches!((&x, &self.guia_va), (Toque::Otra(_), Some((_, Toque::Dado(_))))) { self.guia_va = Some((Instant::now() + Duration::from_millis(if matches!(x, Toque::Dado(_)) { 600 } else { 900 }), x)) }
            }
        }
        if let Some((at, _)) = &self.guia_va {
            let busy = self.st.ia.as_ref().is_some_and(|c| c.q.is_some() || if c.chat { c.busy } else { c.end.is_none() && c.live });
            if at.elapsed().as_secs() > 10 { self.guia_va = None }
            else if Instant::now() >= *at && !busy {
                let n = self.ia_n;
                if let Some((_, t)) = self.guia_va.take() {
                    if let Toque::Otra(name) = &t {
                        // Si lo señalado sigue a la vista no hay nada que recolocar, y Claude ni se entera
                        let (name, t) = (name.clone(), t.clone());
                        std::thread::spawn(move || { let v = crate::manos::vista(n); if !v.is_empty() && !v.contains(&name) { post(Msg::Ia(ia::Ev::Guia(n, t))) } });
                    } else { self.guia_sigue(t) }
                }
            }
        }
        self.guias.retain(|u| !u.vacia());
        if self.guias.is_empty() { hook::GUIA.store(false, Relaxed); unsafe { let _ = KillTimer(Some(self.main), T_GUIA); } }
        if self.guias.iter().any(|u| u.need) { self.dirty() }
    }
    /// Le cuenta a Claude lo que ha pulsado, con la ventana ya mirada. No pasa por `manos::said`: no lo ha dicho la persona, y el nombre de un botón no puede valer como permiso.
    fn guia_sigue(&mut self, t: crate::guia::Toque) {
        let ask = self.guia_ask.clone();
        #[cfg(debug_assertions)] eprintln!("claude: guía, {t:?}");
        if self.st.ia.as_ref().is_some_and(|c| c.chat) {
            if let Some(c) = &mut self.st.ia { c.say.clear(); c.busy = true; c.end = None; c.at = Instant::now(); c.shut = None; c.by_claude() }
            self.turn();
            hook::ESC.store(true, Relaxed);
            let (n, model, fin) = (self.ia_n, self.live_model(), self.dir.is_none());
            if let Some(d) = &mut self.dir { d.busy = true; d.closed = true; d.told = false; d.sent_at = Some(Instant::now()) }
            std::thread::spawn(move || { let v = crate::manos::peek(n); ia::send(ia::Cmd::Dice(n, model, crate::guia::cuenta(&t, &ask, &v))); if fin { ia::send(ia::Cmd::Fin(n)) } });
        } else {
            self.ia_open(&ask);
            self.by_claude();
            let (n, model, c) = (self.ia_n, self.st.modelo(), self.ia_ctx());
            std::thread::spawn(move || { let v = crate::manos::peek(n); ia::send(ia::Cmd::Ask(n, model, format!("{c}\n\n[Petición]\n{}", crate::guia::cuenta(&t, &ask, &v)))) });
        }
        self.dirty()
    }
    /// Lleva el puntero de mentira a ese sitio de la pantalla.
    fn finger(&mut self, q: I4) {
        let m = unsafe { MonitorFromRect(&RECT { left: q[0], top: q[1], right: q[2], bottom: q[3] }, MONITOR_DEFAULTTONEAREST) };
        if self.dedo.as_ref().is_none_or(|d| d.mon != m.0 as isize) {
            let Some(bar) = self.bars.iter().find(|b| unsafe { MonitorFromWindow(b.hwnd, MONITOR_DEFAULTTONEAREST) } == m).or(self.bars.first()).map(|b| b.hwnd) else { return };
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !unsafe { GetMonitorInfoW(m, &mut i) }.as_bool() { return }
            self.dedo = crate::overlay::Dedo::new(&self.g, self.inst, bar, m.0 as isize, shell::i4(i.rcMonitor), shell::monitor(m).2).ok()
        }
        if let Some(d) = &mut self.dedo { d.go(q) }
    }
    /// Lo que Claude ha entendido, antes de que se ponga con ello.
    fn live_model(&self) -> String { if self.st.cfg.ia_vivo == 1 && !self.st.ollama() { ia::MODELS[0].0.into() } else { self.st.modelo() } }
    /// La conversación, un momento más: lo que ya esté claro se hace, lo demás se le pasa a Claude y, si él está con algo, se mira si le corrige.
    fn direct(&mut self) {
        if self.dir.is_none() || self.reply() { return }
        self.chat();
        // Lo claro lo hace la barra al momento, si Claude no está con otra cosa
        if let Some(d) = self.dir.as_mut().filter(|d| !(d.busy && d.hands) && !d.brake) { while let Some(t) = d.v.next(&d.voc, d.at.elapsed().as_millis() as u64, d.end) { d.todo.push_back(t) } }
        loop {
            let busy = self.wait.is_some() || self.ia_tx.is_some() || !self.queue.is_empty() || self.st.ia.as_ref().is_some_and(|c| c.q.is_some());
            let Some(d) = &mut self.dir else { return };
            // Con una ventana a medio abrir se adelanta lo que no depende de ella
            let k = d.todo.iter().position(|t| !busy || match t { directo::Toca::Haz(v, f) => !f && v.iter().all(alone), directo::Toca::Claude(_) => true, _ => false });
            let Some(t) = k.and_then(|k| d.todo.remove(k)) else { break };
            self.touch(t)
        }
        self.read();
        self.ahead();
        self.guess();
        self.ideas();
        self.release();
        self.answer();
        self.wind()
    }
    /// Con una pregunta delante, lo que se diga la contesta.
    fn reply(&mut self) -> bool {
        let Some(c) = self.st.ia.as_ref() else { return false };
        let Some(q) = &c.q else { return false };
        let sure = q.then.is_some();
        let Some(d) = &mut self.dir else { return false };
        // Lo que ya se estaba diciendo cuando salió la pregunta no la contesta
        if d.v.toks().is_empty() || d.at < q.at { return !d.end }
        let t = d.v.said();
        let w: Vec<String> = directo::flat(&t).split(' ').map(String::from).collect();
        let has = |v: &[&str]| w.iter().any(|w| v.contains(&w.as_str()));
        let (no, yes) = (has(&["no"]), has(&["si", "vale", "dale", "claro", "hazlo", "adelante"]));
        if d.quiet().0 < if no || yes { 380 } else { 900 } && !d.end { return true }
        // «No, mejor la otra»: contesta que no y además corrige
        let more = sure && !(yes && !no) && w.iter().filter(|w| *w != "no" && w.len() > 2).count() > 0;
        if !more { let k = d.v.toks().len(); d.cut(k); d.idle = Instant::now() }
        self.unsay();
        self.ia_said(&[t]);
        true
    }
    /// Lo dicho ya está atendido: la cabecera deja de enseñar palabras sueltas.
    fn unsay(&mut self) { let t = self.dir.as_ref().map(|d| d.v.said()).unwrap_or_default(); if let Some(z) = &mut self.st.voz { if t.is_empty() { z.words.clear(); z.text.clear() } } if !t.is_empty() { self.show_words(&t) } }
    /// Lo que no es ningún encargo (parar, despedirse, un «vale») y lo que se dice mientras Claude trabaja.
    fn chat(&mut self) {
        let Some(d) = &mut self.dir else { return };
        let k = d.v.toks().len();
        if k == 0 { let (q, hush) = d.quiet(); if d.busy && hush && q >= 800 { d.closed = true } return }
        let p = d.v.toks().to_vec();
        let (soon, done, busy) = (d.end || d.quiet().0 >= 300, d.done(), d.busy);
        let fresh = !d.v.acted();
        if fresh && soon && directo::adios(&p) { d.cut(k); self.unsay(); return self.hang() }
        if fresh && soon && directo::basta(&p) {
            if busy && !d.brake { self.brake() }
            let Some(d) = &mut self.dir else { return };
            d.more(FRENO); if d.spec { ia::send(ia::Cmd::Calla) }
            d.cut(k); d.busy = false; d.off = true; d.idle = Instant::now();
            if let Some(c) = &mut self.st.ia { c.busy = false; c.tell("Parado. Dime por dónde seguimos") }
            self.unsay();
            return self.dirty()
        }
        if fresh && done && directo::vale(&p) { d.cut(k); return self.unsay() }
        if !busy { return }
        if !d.brake && directo::corrige(&p) { self.brake() }
        let Some(d) = &mut self.dir else { return };
        // Lo ha hecho todo la barra: Claude ni se entera hasta que se le diga algo más
        if d.done() && d.v.used() > 0 && d.v.loose() == 0 && !d.v.claude && !d.brake { d.cut(k); return self.unsay() }
        let Some(k) = (if d.done() { Some(k) } else { d.v.clausula() }) else { return };
        let used = d.v.used();
        let t = p[if d.v.claude || used >= k { 0 } else { used }..k].join(" ");
        // Subir el volumen o pausar no estorba a lo que esté haciendo
        if let Some(v) = d.voc.parse(&t).filter(|v| !d.brake && v.iter().all(alone)) { d.cut(k); self.unsay(); return self.touch(directo::Toca::Haz(v, false)) }
        crate::manos::said(&t);
        self.solo = 0;
        let did = std::mem::take(&mut d.did);
        let mut s = if did.is_empty() { String::new() } else { format!("[La barra ya ha hecho] {}\n", did.join("; ")) };
        let fix = d.brake;
        if fix {
            d.more(FRENO);
            s += &format!("[Corrige] {t}");
            let left = std::mem::take(&mut d.left);
            if !left.is_empty() { s += &format!("\n[Se ha quedado a medias] {}", left.join("; ")) }
        } else { s += &format!("[Además] {t}") }
        #[cfg(debug_assertions)] eprintln!("charla, a los {} ms: {s}", d.quiet().0);
        d.cut(k); d.busy = true; d.closed = true; d.sent_at = Some(Instant::now());
        let model = self.live_model();
        ia::send(if fix { ia::Cmd::Dice(self.ia_n, model, s) } else { ia::Cmd::Suma(self.ia_n, s) });
        if let Some(c) = &mut self.st.ia { c.ask = up(&t); c.busy = true; c.at = Instant::now(); if fix { c.say.clear() } }
        self.unsay();
        self.dirty()
    }
    /// Un encargo suelto para Claude, sin que se haya dicho con esas palabras.
    fn pass(&mut self, t: String) {
        let model = self.live_model();
        let Some(d) = &mut self.dir else { return };
        if d.brake { return }
        crate::manos::said(&t);
        let s = format!("{} {t} (la barra lo ha intentado con el teclado y no ha podido)", if d.busy { "[Además]" } else { "[Dice]" });
        let c = if d.busy { ia::Cmd::Suma(self.ia_n, s) } else { ia::Cmd::Dice(self.ia_n, model, s) };
        d.did.clear(); d.busy = true; d.closed = true; d.sent_at = Some(Instant::now());
        ia::send(c);
        if let Some(c) = &mut self.st.ia { c.busy = true; c.at = Instant::now(); c.by_claude() }
        self.dirty()
    }
    /// «No, por ahí no»: se para en seco, sin esperar a oír el resto. Lo que ya estaba hecho se queda.
    fn brake(&mut self) {
        #[cfg(debug_assertions)] eprintln!("charla: frena, {} ms después de oírlo", self.dir.as_ref().map_or(0, |d| d.quiet().0));
        ia::send(ia::Cmd::Calla);
        self.turn();
        if let Some(d) = &mut self.dedo { d.leave() }
        if self.ia_tx.take().is_some() { self.queue.clear() }
        let mut left = vec![];
        if let Some(c) = &mut self.st.ia { for p in c.pasos.iter_mut().filter(|p| p.ok.is_none()) { p.set(false); left.push(p.text.clone()) } c.at = Instant::now() }
        if let Some(d) = &mut self.dir { left.extend(d.held.iter().map(|h| h.0.clone())); d.more(FRENO); d.left = left; d.off = false; d.brake = true; d.eco = None }
        self.dirty()
    }
    /// Otro número de petición en la misma conversación: lo que aún se estuviera haciendo con el de antes se para solo.
    fn turn(&mut self) {
        let old = self.ia_n;
        self.ia_n += 1;
        crate::manos::carry(old, self.ia_n);
        if let Some(c) = &mut self.st.ia { c.id = self.ia_n }
        ia::begin(self.ia_n)
    }
    /// Lo primero de la frase es de Claude, y se queda con ello.
    fn settle(&mut self, k: usize) {
        let Some(d) = &mut self.dir else { return };
        let t = d.v.toks()[..k.min(d.v.toks().len())].join(" ");
        // Claude aún puede pedir lo que ya se ha hecho de esta frase
        let gone = std::mem::take(&mut d.gone);
        d.cut(k); d.gone = gone; d.busy = true; d.did.clear();
        if let Some(c) = &mut self.st.ia { c.ask = up(&t); c.busy = true; c.by_claude() }
        self.unsay()
    }
    /// Le va mandando a Claude lo dicho en cuanto hay algo que la barra no entiende: cuando se acabe de hablar, ya lo estará haciendo.
    fn guess(&mut self) {
        let Some(d) = &mut self.dir else { return };
        if d.busy || d.v.toks().is_empty() { return }
        // Si al final ha cambiado algo de lo ya hecho, que lo repase él
        if d.end && d.v.odd { d.v.toma() }
        let (n, quiet) = (d.v.loose(), d.quiet().0);
        let part = d.v.clausula();
        let k = part.unwrap_or(d.v.toks().len());
        let all = d.v.toks()[..k].join(" ");
        let flat = if part.is_some() { directo::flat(&all) } else { d.v.now() };
        if part.is_none() && !(d.v.claude || n >= 4 || n >= 3 && quiet >= 250) { return }
        // «Pon Opera en…»: lo que falta lo cambia todo, y si se adelanta se lo inventa
        if part.is_none() && !d.end && !d.v.claude && d.v.medias() { return }
        if flat != d.sent {
            // Lo que queda lo sabe hacer la barra en cuanto se calle: Claude no hace falta
            if part.is_none() && !d.end && !d.v.claude && d.quiet().0 < 1500 && d.voc.parse(&d.v.rest()).is_some_and(|v| directo::sola(&v)) { return }
            // La primera va enseguida; las repetidas esperan a que respire, para no mandarle una por palabra
            if part.is_none() && !d.end && d.spec && (quiet < 180 || d.sent_at.is_some_and(|t| t.elapsed().as_millis() < 250)) { return }
            let first = !d.spec;
            let mut view = String::new();
            if crate::manos::about_here(&all) { if let Some((at, rx)) = &d.view { match rx.try_recv() {
                Ok(t) => { d.view = None; if t != d.seen { d.seen = t.clone(); view = t } }
                // Está al caer: vale más esperar un poco que darle otra vuelta a Claude
                Err(std::sync::mpsc::TryRecvError::Empty) if at.elapsed().as_millis() < 950 => return,
                Err(_) => d.view = None,
            } } }
            self.live_open();
            // Cada frase, su número: los pasos se cuentan desde aquí
            if first { self.turn(); self.solo = 0 }
            crate::manos::said(&all);
            let model = self.live_model();
            let Some(d) = &mut self.dir else { return };
            d.more(MORE);
            d.sent = flat; d.sent_at = Some(Instant::now()); d.spec = true; d.closed = false;
            let mut s = if view.is_empty() { String::new() } else { view.trim_start().to_string() + "\n\n" };
            // Puede que lo de antes ni hubiera empezado: hay que decírselo siempre, o lo haría ahora
            if d.off { s += &format!("[Para] Lo que pidió antes{} ya no lo quiere: olvídalo\n", if d.left.is_empty() { String::new() } else { format!(" ({})", d.left.join("; ")) }) }
            if !d.did.is_empty() { s += &format!("[La barra ya ha hecho] {}\n", d.did.join("; ")) }
            s += &format!("{} {all}", if !d.left.is_empty() && !d.off { "[Corrige]" } else if first { "[Dice]" } else { "[Dice, en vez de lo anterior]" });
            if !d.left.is_empty() && !d.off { s += &format!("\n[Se había quedado a medias] {}", d.left.join("; ")) }
            if let Some(r) = crate::guia::recuerda(&all) { s += &format!("\n{r}") }
            #[cfg(debug_assertions)] eprintln!("directo, a claude a los {quiet} ms: {s}");
            if let Some(c) = &mut self.st.ia { c.say.clear(); c.ask = up(&all) }
            ia::send(ia::Cmd::Dice(self.ia_n, model, s))
        }
        // Ya ha empezado con otra cosa, o hace rato que se ha callado: esta está completa, y lo que siga es otra
        if part.is_some() || self.dir.as_ref().is_some_and(|d| !d.end && hushed(d)) { if let Some(d) = &mut self.dir { d.closed = true; d.left.clear(); d.off = false } self.settle(k) }
    }
    fn laya_on(&self) -> bool { self.st.cfg.ia_laya && crate::laya::here() && !self.bars.iter().any(|b| b.cover) }
    /// Laya lee lo dicho con cada palabra, en la gráfica. Si está segura de algo sencillo, se hace sin esperar a nadie más.
    fn read(&mut self) {
        // Con una pausa por medio la barra se la había pasado a Claude; ya entera, la entiende ella y es más rápida
        if self.wait.is_none() && self.ia_tx.is_none() && self.queue.is_empty() && self.st.ia.as_ref().is_none_or(|c| c.q.is_none()) {
            if let Some(d) = self.dir.as_mut().filter(|d| d.v.claude && !d.busy && !d.brake && !d.end && d.left.is_empty() && d.todo.is_empty() && d.quiet().0 >= directo::YA as u128 && !directo::corrige(d.v.toks())) {
                let (now, mio) = (d.v.now(), d.v.suyo().join(" "));
                if let Some(v) = d.voc.parse(&mio).filter(|v| directo::junta(v)) {
                    let done = v.iter().all(|o| d.gone.iter().any(|g| crate::carril::hecho(&g.0, &ia::Haz::Orden(o.clone()), &now)));
                    d.v.hecha(v.clone());
                    if !done { self.touch(directo::Toca::Haz(v, false)) }
                    return
                }
            }
        }
        let on = self.laya_on();
        let Some(d) = &mut self.dir else { return };
        if !on || d.sola || d.busy || d.brake || d.end || !d.left.is_empty() || !crate::carril::merece(d.v.toks()) || directo::corrige(d.v.toks()) { return }
        let (now, mio) = (d.v.now(), d.v.suyo().join(" "));
        if directo::flat(&mio).split(' ').count() < 2 { return }
        // Lo que sabe la barra ya lo hace ella
        if d.voc.parse(&mio).is_some_and(|v| directo::sola(&v)) { return }
        if now != d.leido { d.leido = now.clone(); crate::laya::send(crate::laya::Cmd::Lee(d.frase, now.clone(), mio.clone())) }
        let Some((_, k)) = d.entiende.clone().filter(|e| e.0 == now) else { return };
        if self.wait.is_some() || self.ia_tx.is_some() || !self.queue.is_empty() || self.st.ia.as_ref().is_some_and(|c| c.q.is_some()) { return }
        let Some(d) = &self.dir else { return };
        if !d.todo.is_empty() { return }
        let open = |q: &habla::Quien| self.app_of(q).is_some_and(|a| !a.wins.is_empty());
        // Lo de la ventana de delante es de quien pueda mirarla
        if crate::manos::on() && crate::manos::about_here(&d.v.said()) && !crate::laya::ajena(k, &mio, &d.voc) { return }
        let Some(h) = crate::laya::haz(k, &mio, &d.voc, open) else { return };
        if crate::laya::espera(&h) && d.quiet().0 < 650 { return }
        let h = if crate::laya::CLASES[k] == "otra" { self.other(h) } else { h };
        let done = d.gone.iter().any(|g| crate::carril::hecho(&g.0, &h, &now));
        #[cfg(debug_assertions)] eprintln!("laya hace a los {} ms de la última palabra: {h:?}{}", d.quiet().0, if done { " (ya estaba)" } else { "" });
        crate::laya::nota(format!("laya: {}, {}", crate::laya::CLASES[k], if done { "ya estaba" } else { "hecho" }));
        if let Some(d) = &mut self.dir { d.sola = true }
        if done { return }
        self.live_open();
        if let Some(c) = &mut self.st.ia { c.by(ia::De::Laya) }
        let (t, g) = (self.tell_haz(&h), self.by_app(h.clone()));
        if let Some(d) = &mut self.dir { d.did.push(t.clone()); d.gone.push((g, t, true)); if let ia::Haz::Orden(o) = &h { d.v.hecha(vec![o.clone()]) } }
        self.ia_do(h, channel().0)
    }
    /// Les pasa a los ayudantes lo dicho hasta ahora, palabra a palabra, si es algo que la barra no entiende.
    fn ahead(&mut self) {
        if !self.st.cfg.ia_ayuda { return }
        let Some(d) = &self.dir else { return };
        if d.busy || d.brake || d.end || !d.left.is_empty() || !crate::carril::merece(d.v.toks()) || directo::corrige(d.v.toks()) || d.v.loose() < 2 && !d.v.claude { return }
        // A media frase solo pueden inventarse lo que falta
        if !d.v.claude && d.v.medias() { return }
        let now = d.v.now();
        let said = d.v.said();
        // En una parrafada sin nada que adelantar dejan de gastar
        if now == d.draft || d.drafts > 14 && d.ideas.iter().all(|i| i.haz.is_empty()) { return }
        // Lo de la ventana de delante hay que mirarlo antes, y lo que sabe la barra ya lo hace ella
        if crate::manos::on() && crate::manos::about_here(&said) || d.voc.parse(&d.v.rest()).is_some_and(|v| directo::sola(&v)) { return }
        let ctx = if d.drafts > 0 { String::new() } else {
            let (before, hizo) = (d.before.join("»; «"), d.hizo.join("; "));
            let mut t = self.ia_ctx();
            if !before.is_empty() { t += &format!("\n[Antes] Ha dicho: «{before}». Hecho ya, no lo repitas: {hizo}") }
            t
        };
        let Some(d) = &mut self.dir else { return };
        d.draft = now.clone(); d.drafts += 1;
        // De lo ya hecho solo se cuenta lo de la barra: si se les dijera lo suyo, lo harían otra vez encima
        let did: Vec<&str> = d.did.iter().filter(|t| !d.gone.iter().any(|g| g.2 && g.1 == **t)).map(|t| t.as_str()).collect();
        let texto = if did.is_empty() { String::new() } else { format!("[La barra ya ha hecho] {}\n", did.join("; ")) } + &format!("[Borrador] {said}");
        d.ideas.push(crate::carril::Idea { n: d.drafts, dicho: now, haz: vec![], fin: false });
        crate::carril::send(crate::carril::Cmd::Trozo { frase: d.frase, n: d.drafts, ctx, texto })
    }
    /// Hace lo que proponen los ayudantes en cuanto hay motivos para fiarse.
    fn ideas(&mut self) {
        if self.wait.is_some() || self.ia_tx.is_some() || !self.queue.is_empty() || self.st.ia.as_ref().is_some_and(|c| c.q.is_some()) { return }
        let Some(d) = &self.dir else { return };
        if d.busy || d.brake || !d.todo.is_empty() || d.ideas.iter().all(|i| i.haz.is_empty()) { return }
        let main = d.held.front().filter(|_| d.spec && d.v.now() == d.sent).map(|h| (h.0.clone(), h.1.clone())).and_then(|(n, a)| self.what(&n, &a));
        let Some(d) = &self.dir else { return };
        let gone: Vec<&ia::Haz> = d.gone.iter().map(|g| &g.0).collect();
        let now = d.v.now();
        let Some(h) = crate::carril::elige(&d.ideas, &now, d.quiet().0, &gone, main.as_ref()) else { return };
        if d.gone.iter().any(|g| !g.2 && crate::carril::de_mas(&g.0, &h, &now)) { return }
        if ia::sure(&h, self.st.cfg.ia_turbo).is_some() { return }
        #[cfg(debug_assertions)] eprintln!("claude carril hace a los {} ms de la última palabra: {h:?}", d.quiet().0);
        self.live_open();
        if let Some(c) = &mut self.st.ia { c.by_claude(); c.de = ia::De::Ayuda }
        let t = self.tell_haz(&h);
        if let Some(d) = &mut self.dir { d.did.push(t.clone()); d.gone.push((h.clone(), t, true)) }
        self.ia_do(h, channel().0)
    }
    /// Lo que pide una función, sin hacerlo.
    fn what(&mut self, name: &str, args: &serde_json::Value) -> Option<ia::Haz> { let voc = habla::Voc::new(&self.st, self.spot()); ia::read(name, args, &voc, self.st.cfg.modo.is_some()).ok().map(|h| self.across(h, args)) }
    /// «La otra pantalla» de una ventana es donde no está, no donde no está el ratón.
    fn across(&self, h: ia::Haz, args: &serde_json::Value) -> ia::Haz { if args["pantalla"].as_str().is_some_and(|p| crate::carril::otra(&directo::flat(p))) { self.other(h) } else { h } }
    fn other(&self, h: ia::Haz) -> ia::Haz {
        let away = |w: isize| { let m = shell::on_monitor(w).0 as isize; self.st.screens.iter().position(|s| s.h != m).map(habla::Donde::Una) };
        match h {
            ia::Haz::Ventana(w, 3, at @ Some(_), z) => ia::Haz::Ventana(w, 3, away(w).or(at), z),
            ia::Haz::Orden(Orden::Ven(None, Ven::Pon(z, at @ Some(_)))) => ia::Haz::Orden(Orden::Ven(None, Ven::Pon(z, away(self.front()).or(at)))),
            ia::Haz::Orden(Orden::Abrir(q, how)) if q.len() == 1 && how.at.is_some() => { let at = self.app_of(&q[0]).and_then(|a| a.wins.first()).and_then(|w| away(w.0)).or(how.at); ia::Haz::Orden(Orden::Abrir(q, habla::Como { at, ..how })) }
            h => h,
        }
    }
    /// Colocar la única ventana de una app es lo mismo que colocar la app.
    fn by_app(&self, h: ia::Haz) -> ia::Haz {
        let one = |w: isize| self.st.apps.iter().find(|a| a.wins.len() == 1 && a.wins[0].0 == w).map(|a| habla::Quien { name: a.name.clone(), ..Default::default() });
        match h {
            ia::Haz::Orden(Orden::Ven(None, Ven::Pon(z, at))) => return one(self.front()).map_or(h, |q| ia::Haz::Orden(Orden::Abrir(vec![q], habla::Como { at, zone: Some(z), ..Default::default() }))),
            ia::Haz::Orden(Orden::Ven(None, v)) => return one(self.front()).map_or(h, |q| ia::Haz::Orden(Orden::Ven(Some(q), v))),
            ia::Haz::Ventana(w, k @ (0 | 1), ..) => return one(w).map_or(h, |q| ia::Haz::Orden(Orden::Ven(Some(q), if k == 0 { Ven::Trae } else { Ven::Mini }))),
            _ => {}
        }
        let ia::Haz::Ventana(w, 3, at, z) = h else { return h };
        match self.st.apps.iter().find(|a| a.wins.len() == 1 && a.wins[0].0 == w) { Some(a) => ia::Haz::Orden(Orden::Abrir(vec![habla::Quien { name: a.name.clone(), ..Default::default() }], habla::Como { at, zone: Some(z), ..Default::default() })), None => h }
    }
    fn tell_haz(&self, h: &ia::Haz) -> String { match h {
        ia::Haz::Orden(o) => { let (_, n, s) = o.show(&self.st); if s.is_empty() { n } else { format!("{n} ({s})") } }
        ia::Haz::Spoti(Some(p)) => format!("Poner «{}» en Spotify", p.name),
        _ => "Colocar esa ventana".into(),
    } }
    /// Si lo que pide Claude ya se ha hecho por adelantado, se le dice y no se repite.
    fn twice(&mut self) -> bool {
        let Some(d) = &self.dir else { return false };
        if d.gone.is_empty() || d.spec && d.v.now() != d.sent { return false }
        let Some((n, a)) = d.held.front().map(|h| (h.0.clone(), h.1.clone())) else { return false };
        // Con la frase ya cerrada, lo dicho es lo último que se le mandó
        let (busy, text) = (d.busy || d.spec, if d.spec { d.v.now() } else { d.before.last().map(|t| directo::flat(t)).unwrap_or_default() });
        let Some(h) = self.what(&n, &a).map(|h| self.by_app(h)) else { return false };
        let Some(d) = &mut self.dir else { return false };
        let Some(did) = crate::carril::repite(&d.gone, &h, &text).filter(|_| busy) else { return false };
        let Some((_, _, tx)) = d.held.pop_front() else { return false };
        #[cfg(debug_assertions)] eprintln!("claude pide lo ya hecho: {h:?}");
        let _ = tx.send((true, did));
        true
    }
    /// Hace lo que ha pedido Claude cuando ya se ha oído bastante.
    fn release(&mut self) {
        loop {
            if self.twice() { continue }
            if self.wait.is_some() || self.ia_tx.is_some() || !self.queue.is_empty() || self.st.ia.as_ref().is_some_and(|c| c.q.is_some()) { return }
            let Some(d) = &mut self.dir else { return };
            let Some((name, args, _)) = d.held.front() else { return };
            // La barra lo ha entendido mientras tanto, o ya se ha dicho otra cosa
            if d.spec && (d.v.now() != d.sent || !d.v.claude && d.v.loose() == 0) { return d.more(MORE) }
            let (quiet, hush) = d.quiet();
            // La barra lo sabe hacer y está a punto: que no lo hagan los dos
            if d.spec && !d.end && quiet < 1500 && !d.v.claude && d.voc.parse(&d.v.rest()).is_some_and(|v| directo::sola(&v)) { return }
            // Está diciendo algo más: puede ser un «no». Se espera a saberlo, pero no eternamente
            if !d.spec && !d.end && quiet < 1500 && (1..4).contains(&d.v.toks().len()) && ia::whole(name, args) != ia::Oido::Pausa { return }
            let ok = d.end || d.closed || match ia::whole(name, args) { ia::Oido::Pausa => !d.spec || quiet >= 400, ia::Oido::Calma => quiet >= 600, ia::Oido::Callado => hush && quiet >= 600 || quiet >= 1500, ia::Oido::Todo => hush && quiet >= 650 || quiet >= 1600 };
            if !ok || !d.todo.is_empty() { return }
            let Some((name, args, tx)) = d.held.pop_front() else { return };
            #[cfg(debug_assertions)] eprintln!("claude hace a los {quiet} ms de la última palabra: {name} {args}");
            if d.spec { d.left.clear(); d.off = false; let k = d.v.toks().len(); self.settle(k) } else { d.busy = true }
            if crate::manos::touches(&name) || matches!(name.as_str(), "web" | "mirar" | "esperar") { if let Some(d) = &mut self.dir { d.hands = true } }
            if let Some(c) = &mut self.st.ia { c.busy = true }
            self.call(name, args, tx)
        }
    }
    /// Enseña lo que ha contestado, si nadie ha dicho nada más.
    fn answer(&mut self) {
        let Some(d) = &mut self.dir else { return };
        if d.eco.is_none() || !d.held.is_empty() { return }
        if d.spec {
            if d.v.now() != d.sent { d.eco = None; return }
            if d.quiet().0 < 450 && !d.end { return }
        }
        let Some(t) = d.eco.take() else { return };
        #[cfg(debug_assertions)] eprintln!("claude contesta a los {} ms de la última palabra: {t}", d.quiet().0);
        if d.spec { d.left.clear(); d.off = false; let k = d.v.toks().len(); self.settle(k) }
        if let Some(d) = &mut self.dir { d.busy = false; d.closed = false; d.hands = false; d.gone.clear(); d.idle = Instant::now() }
        if let Some(c) = &mut self.st.ia { c.busy = false; c.at = Instant::now(); if t.chars().any(char::is_alphanumeric) { c.answer(t.clone()) } }
        self.doubt(&t);
        self.dirty()
    }
    /// Si ha acabado pidiendo permiso por escrito, sale con sus botones; en modo YOLO se le dice que decida él. Dice si era eso.
    fn doubt(&mut self, t: &str) -> bool {
        if !ia::duda(t) { return false }
        if self.st.cfg.ia_yolo { if self.solo >= 2 { return false } let n = self.solo + 1; self.go_on(ia::DECIDE); self.solo = n }
        else { self.ia_q(t.into(), vec!["Sí".into(), "No".into()], channel().0, Some(ia::Haz::Sigue)) }
        true
    }
    /// Claude sigue con lo que preguntaba.
    fn go_on(&mut self, t: &str) {
        let Some(c) = &mut self.st.ia else { return };
        let (ask, q, chat) = (c.ask.clone(), std::mem::take(&mut c.say), c.chat);
        // Sin conversación abierta es otra petición, y tiene que saber de qué iba
        if !chat { return self.ia_ask(&ask, &[format!("{t}. (Antes te pedí «{ask}» y me has contestado «{q}»)")]) }
        c.busy = true; c.end = None; c.at = Instant::now(); c.shut = None; c.by_claude();
        self.turn();
        hook::ESC.store(true, Relaxed);
        let model = self.live_model();
        ia::send(ia::Cmd::Dice(self.ia_n, model, if t.starts_with('[') { t.into() } else { format!("[Dice] {t}") } + &crate::guia::recuerda(t).map_or(String::new(), |r| format!("\n{r}"))));
        match &mut self.dir {
            Some(d) => { d.busy = true; d.closed = true; d.told = false; d.sent_at = Some(Instant::now()) }
            // Con el micro ya cerrado, lo que conteste es el final
            None => ia::send(ia::Cmd::Fin(self.ia_n))
        }
        self.dirty()
    }
    /// Cierra el micro. Lo que esté haciendo Claude sigue.
    fn hang(&mut self) {
        #[cfg(debug_assertions)] eprintln!("charla: micro cerrado");
        self.ear = false;
        oreja::send(oreja::Cmd::Drop); voz::send(voz::Cmd::Fuera);
        self.st.voz = None; self.hush(false);
        if let Some(d) = &mut self.dir { d.end = true }
        self.dirty()
    }
    /// Cuánto queda para cerrar el micro, y el final de la conversación.
    fn wind(&mut self) {
        // Si no se le avisa, acaba haciendo lo que entendió con la frase a medias
        if self.dir.as_ref().is_some_and(|d| d.sobra()) {
            #[cfg(debug_assertions)] eprintln!("claude ya no hace falta: lo ha hecho la barra");
            if let Some(d) = &mut self.dir { d.more(MORE); d.spec = false; d.sent.clear() }
            ia::send(ia::Cmd::Calla);
            self.turn()
        }
        let secs = if self.wired() { SIGO_LLAMADA } else { SIGO };
        let doing = self.wait.is_some() || self.ia_tx.is_some() || !self.queue.is_empty() || self.st.ia.as_ref().is_some_and(|c| c.q.is_some());
        let Some(d) = &mut self.dir else { return };
        // Pruebas: como si pulsara la tecla esos ms después de la última palabra
        #[cfg(debug_assertions)] if !d.end && d.v.used() > 0 && std::env::var("RUSTY_CIERRA").is_ok_and(|n| n.parse().is_ok_and(|n: u128| d.quiet().0 >= n)) { return self.hang() }
        if !d.end {
            let free = !d.busy && !d.spec && !doing && d.held.is_empty() && d.todo.is_empty() && d.v.loose() == 0;
            let (from, none) = (d.at.max(d.idle), d.full.is_empty());
            let shut = (free && d.quiet().0 > 600 && !d.full.is_empty()).then_some((from, secs));
            let new = self.st.ia.as_mut().is_some_and(|c| std::mem::replace(&mut c.shut, shut).is_some() != shut.is_some());
            if new { self.dirty() }
            if shut.is_some() && from.elapsed().as_secs_f32() > secs { return self.hang() }
            // Hay ruido, pero nadie dice nada: no se deja el micro abierto
            if free && none && from.elapsed().as_secs() > 25 { return self.hang() }
            let Some(d) = &mut self.dir else { return };
            // Se le oye hablar y no sale ninguna palabra: el dictado se ha quedado colgado
            if voz::HABLADO.load(Relaxed) > 2200 && d.quiet().0 > 4500 && d.lost < 2 { d.lost += 1; voz::HABLADO.store(0, Relaxed); oreja::send(oreja::Cmd::Otra) }
            // Una casilla larguísima va cada vez más lenta: se vacía cuando nadie habla
            else if d.full.len() > 220 && d.v.toks().is_empty() && !d.spec && d.quiet().0 > 2500 && d.quiet().1 { d.full.clear(); d.base = 0; oreja::send(oreja::Cmd::Otra) }
            return
        }
        if let Some(c) = &mut self.st.ia { c.shut = None }
        if !d.todo.is_empty() { return }
        if d.busy || d.spec {
            if !d.told { d.told = true; ia::send(ia::Cmd::Fin(self.ia_n)); if let Some(c) = &mut self.st.ia { c.live = false } }
            if d.held.is_empty() && d.sent_at.is_none_or(|t| t.elapsed().as_millis() >= 250) {
                // Con el micro cerrado Claude sigue, y tampoco ha de repetir lo de la barra
                let t = if d.spec { d.v.now() } else { d.before.last().map(|t| directo::flat(t)).unwrap_or_default() };
                self.antes = (self.ia_n, std::mem::take(&mut d.gone), t);
                self.dir = None
            }
            return
        }
        if doing { return }
        // No queda nada: lo que haya contestado se lee un momento más
        ia::send(ia::Cmd::Calla); ia::begin(0);
        self.dir = None;
        if let Some(c) = self.st.ia.as_mut().filter(|c| c.live) { let ok = c.pasos.iter().all(|p| p.ok != Some(false)); c.live = false; c.end = Some((ok, Instant::now() + Duration::from_millis(2200))); hook::ESC.store(false, Relaxed) }
        self.dirty()
    }
    /// La isla de lo que se va haciendo, si no está ya.
    fn live_open(&mut self) {
        let s = up(&self.dir.as_ref().map(|d| d.v.said()).unwrap_or_default());
        // Sigue la conversación: lo de la frase anterior deja sitio, si ya había acabado
        let idle = self.dir.as_ref().is_some_and(|d| !d.busy && !d.spec) && self.wait.is_none() && self.ia_tx.is_none() && self.queue.is_empty();
        if let Some(c) = self.st.ia.as_mut().filter(|c| c.live && c.end.is_none()) {
            if idle && !c.say.is_empty() { if let Some(d) = &mut self.dir { d.hizo = c.pasos.iter().rev().take(5).rev().map(|p| p.text.clone()).collect() } c.pasos.clear(); c.say.clear(); c.out.clear(); c.more = 0; c.ask = s }
            c.shut = None;
            return
        }
        self.ia_open(&s);
        if let Some(c) = &mut self.st.ia { c.live = true; c.chat = true; c.busy = false }
        ia::begin(self.ia_n)
    }
    fn touch(&mut self, t: directo::Toca) {
        use directo::Toca::*;
        self.live_open();
        // Esto lo hace la barra. Si Claude está a la vez con otra cosa, sigue saliendo él
        let busy = self.dir.as_ref().is_some_and(|d| d.busy);
        let said = self.dir.as_ref().map(|d| d.v.said()).unwrap_or_default();
        if let Some(c) = self.st.ia.as_mut().filter(|_| !matches!(t, Claude(_))) { if !busy && !said.is_empty() { c.ask = up(&said) } if busy { c.de = ia::De::Barra } else { c.by(ia::De::Barra) } }
        #[cfg(debug_assertions)] eprintln!("directo hace a los {} ms de la última palabra: {}", self.dir.as_ref().map_or(0, |d| d.at.elapsed().as_millis()), directo::show(&t));
        let nobody = || std::sync::mpsc::channel().0;
        match t {
            Claude(_) => {}
            Pon(q, z) => {
                self.refresh_windows();
                match self.app_of(&q).and_then(|a| a.wins.first()).map(|w| w.0) {
                    Some(w) => { self.did(format!("{} colocado", q.name)); self.gone(ia::Haz::Orden(Orden::Abrir(vec![q.clone()], habla::Como { zone: Some(z), ..Default::default() }))); self.ia_do(ia::Haz::Ventana(w, 3, None, z), nobody()) }
                    None => if let Some(c) = &mut self.st.ia { let k = c.step(&q.icon, &format!("{} no tiene ventana abierta", q.name)); c.pasos[k].set(false) }
                }
            }
            Cambia(q, z) => { if let Some(d) = &mut self.dir { d.todo.push_front(Pon(q.clone(), z)); d.todo.push_front(Haz(vec![Orden::Abrir(vec![q], Default::default())], true)) } }
            Haz(v, fix) => {
                if fix { self.regret(&v) }
                let now = self.dir.as_ref().map(|d| d.v.now()).unwrap_or_default();
                for o in v {
                    // «La otra» es donde no está la ventana
                    let o = if crate::carril::otra(&now) { match self.other(ia::Haz::Orden(o.clone())) { ia::Haz::Orden(o) => o, _ => o } } else { o };
                    let (_, n, s) = o.show(&self.st);
                    self.did(if s.is_empty() { n } else { format!("{n} ({s})") });
                    let g = self.by_app(ia::Haz::Orden(o.clone())); self.gone(g);
                    if let Orden::Abrir(q, _) = &o { let was = q.iter().map(|q| (q.clone(), self.app_of(q).map(|a| a.wins.iter().map(|w| w.0).collect()).unwrap_or_default())).collect(); if let Some(d) = &mut self.dir { d.was = was } }
                    if let Orden::Mano(g) = o { self.gesto(g); continue }
                    let h = match o { Orden::Busca(q, e) => match ia::read("web", &serde_json::json!({ "buscar": q, "en": e }), &habla::Voc::new(&self.st, 0), false) { Ok(h) => h, Err(_) => continue }, o => ia::Haz::Orden(o) };
                    // Con otra a medias no se toca su espera
                    if self.wait.is_some() { if let ia::Haz::Orden(o) = h { self.aside(o) } continue }
                    match &h { ia::Haz::Orden(Orden::Cerrar(_)) => self.ia_do(h, nobody()), _ => match ia::sure(&h, self.st.cfg.ia_turbo) { Some(q) => self.ia_q(q, vec!["Sí".into(), "No".into()], nobody(), Some(h)), None => self.ia_do(h, nobody()) } }
                }
            }
        }
    }
    /// Algo en la ventana de delante, o en el navegador si lo de delante no lo es. Lo que no se sepa hacer ahí, para Claude.
    fn gesto(&mut self, g: gesto::Gesto) {
        use gesto::Gesto::*;
        let (icon, text) = g.show();
        let step = |s: &mut Self, ok: Option<bool>| { let k = s.st.ia.as_mut().map_or(0, |c| { let k = c.step(icon, &text); if let Some(ok) = ok { c.pasos[k].set(ok) } k }); s.dirty(); k };
        let front = self.front();
        #[cfg(debug_assertions)]
        if std::env::var("RUSTY_SECO").is_ok() { eprintln!("EN SECO: {g:?}"); step(self, Some(true)); return }
        if let Ventana(k) = g { return self.ia_do(ia::Haz::Ventana(front, k, None, [0.0, 0.0, 1.0, 1.0]), std::sync::mpsc::channel().0) }
        let film = matches!(g, Entera(_) | Subs | Salta(_));
        let ok = |w: &isize| crate::manos::is_web(*w) && !unsafe { IsIconic(shell::h(*w)) }.as_bool() && (!film || gesto::video(&shell::title(*w)));
        let mut ws = shell::windows();
        ws.sort_by_key(|w| self.recent.iter().position(|x| x == w).unwrap_or(usize::MAX));
        let to = Some(front).filter(ok).or_else(|| ws.into_iter().find(ok).filter(|_| film));
        let op = to.and_then(|w| match g { Rueda(n) => Some(crate::manos::Op::Rueda(None, n > 0, n.unsigned_abs())), _ => g.keys(&shell::title(w)).and_then(|(k, n)| crate::manos::combo(k).ok().map(|(v, t)| crate::manos::Op::Tecla(v, t, n))) });
        let (Some(w), Some(op)) = (to, op) else {
            // No hay ningún vídeo: es la ventana que tiene delante
            if let Entera(on) = g { return self.ia_do(ia::Haz::Orden(Orden::Ven(None, Ven::Completa(on))), channel().0) }
            if let Some(d) = &mut self.dir { d.did.pop(); d.v.devuelve() }
            return
        };
        // Ya está como se pide: la misma tecla lo quitaría
        if let Entera(on) = g { let (a, m) = (shell::frame(w), Self::mon_rect(shell::on_monitor(w))); if (a[0] <= m[0] && a[1] <= m[1] && a[2] >= m[2] && a[3] >= m[3]) == on { step(self, Some(true)); return } }
        let k = step(self, None);
        if let Some(d) = &mut self.dir { d.gest = Some((self.ia_n, k, text)) }
        crate::manos::aim(w);
        crate::manos::send(crate::manos::Pide { op, sure: false, turn: self.ia_n, k, tx: std::sync::mpsc::channel().0 })
    }
    /// Lo ha hecho la barra: que los ayudantes, que igual lo leyeron antes, no lo repitan.
    fn gone(&mut self, h: ia::Haz) { if let Some(d) = &mut self.dir { d.gone.push((h, String::new(), false)) } }
    fn did(&mut self, t: String) { if let Some(d) = &mut self.dir { d.did.push(t) } }
    /// Una orden suelta mientras se abre otra cosa.
    fn aside(&mut self, o: Orden) {
        if !alone(&o) { return self.queue.push_back(o) }
        let (icon, text, _) = o.show(&self.st);
        let k = self.st.ia.as_mut().map(|c| c.step(icon, &text));
        #[cfg(debug_assertions)] if std::env::var("RUSTY_SECO").is_ok() { if let (Some(c), Some(k)) = (&mut self.st.ia, k) { c.pasos[k].set(true) } return self.dirty() }
        let was = self.st.toast.take();
        self.obey(o);
        self.st.osd.until = None;
        let (ok, _) = verdict(std::mem::replace(&mut self.st.toast, was));
        if let (Some(c), Some(k)) = (&mut self.st.ia, k) { c.pasos[k].set(ok) }
        self.dirty()
    }
    /// «No, mejor…»: cierra las ventanas que se acababan de abrir por error; las que ya estaban se quedan.
    fn regret(&mut self, new: &[Orden]) {
        self.refresh_windows();
        let was = self.dir.as_mut().map(|d| std::mem::take(&mut d.was)).unwrap_or_default();
        let keep = |q: &habla::Quien| new.iter().any(|o| matches!(o, Orden::Abrir(v, _) if v.contains(q)));
        let gone: Vec<isize> = was.iter().filter(|(q, _)| !keep(q)).flat_map(|(q, old)| self.app_of(q).map(|a| a.wins.iter().map(|w| w.0).filter(|w| !old.contains(w)).collect::<Vec<_>>()).unwrap_or_default()).collect();
        for w in gone { self.ia_do(ia::Haz::Ventana(w, 2, None, [0.0; 4]), std::sync::mpsc::channel().0) }
    }
    fn ia_said_ear(&mut self, t: String, tx: ia::Reply) {
        // Escrito en el buscador: ya está en pantalla
        if self.dir.is_none() && ia::busy() && self.st.ia.as_ref().is_some_and(|c| c.end.is_none()) { let n = self.ia_n; return self.ia_with(&t, n, move |c| { let _ = tx.send(ia::go_on(&c)); }) }
        // Se ha callado mientras tanto
        if !self.ear || self.st.voz.as_ref().is_none_or(|z| z.end.is_some()) { let _ = tx.send(ia::done()); return }
        self.ear = false;
        #[cfg(debug_assertions)] eprintln!("claude oye: «{t}»");
        let n = t.split_whitespace().count();
        if self.dir.is_none() && voz::fantasma(n, voz::TODO).is_some() { let _ = tx.send(ia::done()); voz::send(voz::Cmd::Fuera); return self.voz(voz::sorda()) }
        if let Some(d) = &mut self.dir {
            // Lo último que se ha entendido completa lo que faltara
            if voz::fantasma(n.saturating_sub(d.full.len()), 4000).is_none() { d.hear(&t); }
            d.end = true;
            self.st.voz = None;
            self.hush(false);
            let _ = tx.send(ia::done());
            return self.direct()
        }
        // Una orden de las de siempre la hace la barra al momento
        if self.voc.as_ref().is_some_and(|v| v.parse(&t).is_some()) { let _ = tx.send(ia::done()); return self.voz(voz::Ev::Done(t, 1.0)) }
        self.st.voz = None;
        self.hush(false);
        // Quien oye es siempre Claude Code; si piensa Ollama, se le pasa a él
        if self.st.ollama() { let _ = tx.send(ia::done()); return self.ia_ask(&t, &[t.clone()]) }
        self.ia_open(&t);
        self.by_claude();
        ia::begin(self.ia_n);
        let n = self.ia_n;
        self.ia_with(&t, n, move |c| { let _ = tx.send(ia::go_on(&c)); })
    }
    /// Cómo está el PC y, si pide algo sobre lo que tiene delante, también la ventana. Mirarla tarda: no se hace en el hilo de la barra.
    fn ia_with(&mut self, ask: &str, turn: u32, f: impl FnOnce(String) + Send + 'static) {
        crate::manos::said(ask);
        let c = self.ia_ctx();
        if crate::manos::on() && crate::manos::about_here(ask) { std::thread::spawn(move || { let v = crate::manos::peek(turn); f(c + &v) }); } else { f(c) }
    }
    /// Le pasa a Claude lo que se ha dicho, con lo que necesita saber de cómo está el PC.
    fn ia_ask(&mut self, show: &str, said: &[String]) {
        if oreja::ready() && !self.st.ollama() { self.ia_open(show); self.by_claude(); ia::begin(self.ia_n); return oreja::send(oreja::Cmd::Type(said.join(" / "))) }
        let t = match said { [a] => format!("\n\n[Petición]\n{a}"), v => format!("\n\n[Petición por voz, oída de dos maneras]\n1: {}\n2: {}", v.first().map_or("", |s| s), v.get(1).map_or("", |s| s)) };
        let t = match crate::guia::recuerda(said.first().map_or("", |s| s)) { Some(r) => format!("{t}\n{r}"), None => t };
        self.ia_open(show);
        self.by_claude();
        let (n, m) = (self.ia_n, self.st.modelo());
        self.ia_with(&said.join(" "), n, move |c| {
            let t = c + &t;
            #[cfg(debug_assertions)] eprintln!("claude: {t}");
            ia::send(ia::Cmd::Ask(n, m, t))
        })
    }
    fn ia_ctx(&mut self) -> String {
        self.screens();
        self.pretend();
        let here = self.spot();
        let voc = habla::Voc::new(&self.st, here);
        let st = &self.st;
        let mut t = format!("[Ahora] {} de {} a las {}", st.now.date.largo(), st.now.date.y, hhmm(st.now.mins()));
        let n = st.screens.len();
        t += &format!("\nPantallas, de izquierda a derecha: {}", st.screens.iter().enumerate().map(|(k, s)| format!("{}{}{}{}", s.n, if s.main { " (principal)" } else { "" }, if k == here { " (el usuario está aquí)" } else { "" }, if n > 1 && s.aspect < 1.0 { " (vertical)" } else { "" })).collect::<Vec<_>>().join("; "));
        t += &format!("\nApps abiertas: {}", st.apps.iter().filter(|a| !a.wins.is_empty()).map(|a| if a.wins.len() > 1 { format!("{} ({} ventanas)", a.name, a.wins.len()) } else { a.name.clone() }).collect::<Vec<_>>().join(", "));
        t += &format!("\nOtras apps que tiene (hay más): {}", voc.some(45).into_iter().filter(|n| !st.apps.iter().any(|a| !a.wins.is_empty() && a.name == *n)).collect::<Vec<_>>().join(", "));
        t += &format!("\nModos: {}. Puesto: {}", st.cfg.modos.iter().map(|m| if m.cuando.any() { format!("{} (se pone solo: {})", m.name, m.cuando.text()) } else { m.name.clone() }).collect::<Vec<_>>().join(", "), st.cfg.modo.and_then(|k| st.cfg.modos.get(k)).map_or("ninguno", |m| &m.name));
        t += &format!("\nPlantillas de ventanas: {}", st.cfg.layouts.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(", "));
        t += &format!("\nFondos: windows, {}. Volumen {} %{}", crate::walls::NAMES.join(", "), (st.vol * 100.0).round(), if st.mute { ", en silencio" } else { "" });
        if let Some(m) = &st.media { t += &format!("\n{} en {}: «{}» de {}", if m.playing { "Suena" } else { "En pausa" }, m.app, m.title, m.artist) }
        if st.timer.active() { t += &format!("\nTemporizador en marcha: quedan {}", ordenes::span(st.timer.remaining() as u32)) }
        if let Some(o) = &st.off { t += &format!("\nEl PC está programado para {} a las {}", if o.again { "reiniciarse" } else { "apagarse" }, o.clock) }
        if let Some(c) = &st.call { t += &format!("\nEstá en una llamada de Discord, con el micro {}", if c.mic_off { "cerrado" } else { "abierto" }) }
        t
    }
    /// Abre la isla con lo que se ha pedido.
    fn ia_open(&mut self, show: &str) {
        self.queue.clear(); self.ia_tx = None; self.solo = 0;
        let old = self.ia_n;
        self.ia_n += 1;
        if self.dir.is_some() { crate::manos::carry(old, self.ia_n) }
        self.st.ia = Some(ia::Charla::new(self.ia_n, &up(show)));
        hook::ESC.store(true, Relaxed);
        self.dirty()
    }
    /// Las palabras según llegan. En directo cuentan como entendidas también las que ya se han cumplido.
    fn show_words(&mut self, t: &str) {
        let Some(z) = self.st.voz.as_mut().filter(|z| z.end.is_none()) else { return };
        let did = self.dir.as_ref().map_or(0, |d| d.v.used());
        crate::vida::hear(&mut z.words, t, |w| { let mut v = self.voc.as_ref().map_or(vec![], |x| directo::known(w, x)); for (k, v) in v.iter_mut().enumerate() { *v |= k < did } v })
    }
    fn ia(&mut self, e: ia::Ev) {
        let mine = |s: &Self, n: u32| s.st.ia.as_ref().is_some_and(|c| c.id == n && c.end.is_none());
        match e {
            ia::Ev::Said(t, tx) => return self.ia_said_ear(t, tx),
            // No ha podido: se intenta con el reconocedor de Windows y lo mismo que ya se ha oído
            ia::Ev::Part(t) => {
                let Some(d) = self.dir.as_mut().filter(|d| !d.end) else { self.show_words(&t); return self.dirty() };
                voz::HABLADO.store(0, Relaxed);
                d.lost = 0;
                // Lo de antes lo hizo entero la barra y ha pasado un rato: esto es otra frase
                if !d.busy && (!d.spec || !d.v.claude && d.v.used() > 0) && !d.v.toks().is_empty() && d.v.loose() == 0 && d.todo.is_empty() && d.at.elapsed().as_millis() > if d.spec { 1200 } else { 2000 } { if d.spec { d.more(MORE); d.eco = None; ia::send(ia::Cmd::Calla) } let k = d.v.toks().len(); d.cut(k) }
                let was = d.v.toks().len();
                let new = d.hear(&t);
                let p = d.v.said();
                #[cfg(debug_assertions)] eprintln!("directo: «{p}»");
                if new { d.at = Instant::now(); if d.spec && d.v.now() != d.sent { d.more(MORE) } }
                // Empieza a decir otra cosa: que se vea en cuanto llega
                if was == 0 && new { d.look(self.ia_n) }
                if was == 0 && new && !d.busy && self.st.ia.as_ref().is_some_and(|c| c.live && c.end.is_none()) { self.live_open() }
                self.show_words(&p);
                if let Some(c) = self.st.ia.as_mut().filter(|c| c.live) { c.at = Instant::now(); c.shut = None }
                if let Some(z) = self.st.voz.as_mut().filter(|z| z.end.is_none()) { z.text = p }
                return self.direct()
            }
            // El dictado ha empezado de cero: lo que estuviera a medio decir se da por dicho
            ia::Ev::Nueva => { if let Some(d) = &mut self.dir { d.full.clear(); d.base = 0; if d.v.loose() == 0 { d.v = Default::default() } else { d.full = d.v.toks().to_vec() } } }
            ia::Ev::Deaf if self.dir.as_ref().is_some_and(|d| !d.full.is_empty() || d.busy) => { self.hang(); return self.direct() }
            ia::Ev::Deaf => if self.ear { self.ear = false; voz::send(voz::Cmd::Again) },
            ia::Ev::Mudo => if self.dir.is_some() { self.hang(); return self.direct() } else if self.ear { self.ear = false; voz::send(voz::Cmd::Fuera); self.voz(voz::sorda()) },
            ia::Ev::Falsa(f) => if f == voz::Falsa::Altavoz && !self.altos {
                self.altos = true;
                self.toast(ToastKind::Info, "o_ia", "Claude y voz", "Oigo tus altavoces, no a ti", "No hago caso de lo que suena por ellos. Mientras me hablas, baja el volumen o usa auriculares: te entenderé mejor", 9)
            }
            ia::Ev::Call(n, name, args, tx) if mine(self, n) => {
                if let Some(c) = &mut self.st.ia { c.at = Instant::now() }
                #[cfg(debug_assertions)] eprintln!("claude pide a los {} ms: {name} {args}", self.st.ia.as_ref().map_or(0, |c| c.since.elapsed().as_millis()));
                if let Some(d) = &mut self.dir {
                    // Lo que llega nada más mandarle otra cosa contestaba a menos palabras; y frenado, no se hace nada
                    if d.brake { let _ = tx.send((true, FRENO.into())); return }
                    if d.spec && d.sent_at.is_none_or(|t| t.elapsed().as_millis() < 250) { let _ = tx.send((true, MORE.into())); return }
                    d.held.push_back((name, args, tx));
                    return self.direct()
                }
                if self.antes.0 == n && !self.antes.1.is_empty() {
                    let h = self.what(&name, &args).map(|h| self.by_app(h));
                    if let Some(t) = h.and_then(|h| crate::carril::repite(&self.antes.1, &h, &self.antes.2)) { let _ = tx.send((true, t)); return }
                }
                self.call(name, args, tx)
            }
            ia::Ev::Laya(f, now, k, p) => {
                #[cfg(debug_assertions)] eprintln!("laya {f}: {} {p:.3} · {now}", crate::laya::CLASES[k]);
                crate::laya::nota(format!("laya: {} {p:.3}", crate::laya::CLASES[k]));
                let Some(d) = self.dir.as_mut().filter(|d| d.frase == f && p >= crate::laya::SEGURA) else { return };
                d.entiende = Some((now, k));
                return self.direct()
            }
            ia::Ev::Idea(f, n, what) => {
                let h = what.as_ref().map(|(n, a)| self.what(n, a));
                #[cfg(debug_assertions)] if let Some(h) = &h { eprintln!("claude carril {f}.{n}: {}", h.as_ref().map_or("?".into(), |h| format!("{h:?}").chars().take(150).collect::<String>())) }
                let Some(d) = self.dir.as_mut().filter(|d| d.frase == f) else { return };
                if let Some(i) = d.ideas.iter_mut().find(|i| i.n == n) { match h {
                    Some(Some(h)) => i.haz.push(h),
                    // Pide algo que no se entiende: hasta ahí llega lo que se puede adelantar
                    Some(None) => i.haz.push(ia::Haz::Sigue),
                    None => i.fin = true,
                } }
                return self.direct()
            }
            ia::Ev::Eco(n, t) if mine(self, n) => { if let Some(d) = self.dir.as_mut().filter(|d| d.busy || d.spec) { d.eco = Some(t) } return self.direct() }
            ia::Ev::Hecho(n, k, ok) if mine(self, n) => {
                if let Some(c) = &mut self.st.ia { c.at = Instant::now(); if let Some(p) = c.pasos.get_mut(k) { p.set(ok) } }
                // A la barra no le ha salido: que lo haga Claude, que puede mirar
                if let Some((_, _, t)) = self.dir.as_mut().and_then(|d| if d.gest.as_ref().is_some_and(|g| g.0 == n && g.1 == k) { d.gest.take() } else { None }) { if !ok { self.pass(t) } }
            }
            ia::Ev::Paso(n, k, t) if mine(self, n) => if let Some(p) = self.st.ia.as_mut().and_then(|c| c.pasos.get_mut(k)) { p.text = ia::line(&t) },
            ia::Ev::Sale(n, t) if mine(self, n) => if let Some(c) = &mut self.st.ia { c.at = Instant::now(); c.show(&t) },
            ia::Ev::Punto(n, q) if mine(self, n) => self.finger(q),
            ia::Ev::Guia(n, t) if n == self.ia_n && !self.guias.is_empty() => self.guia_sigue(t),
            ia::Ev::Senal(n, c) if mine(self, n) => self.ensena(*c),
            // Hay que preguntarlo: el paso se apuntará cuando se haga
            ia::Ev::Duda(t, all, p) if mine(self, p.turn) => { if let Some(c) = &mut self.st.ia { c.pasos.truncate(p.k) } self.ia_q(t, if all { vec!["Sí".into(), ia::TODO.into(), "No".into()] } else { vec!["Sí".into(), "No".into()] }, p.tx, Some(ia::Haz::Mano(p.op, true))) }
            ia::Ev::End(n, ok, t) if mine(self, n) => {
                if ok && ia::duda(&t) { if let Some(c) = &mut self.st.ia { c.answer(t.clone()); c.live = false } if self.doubt(&t) { if let Some(d) = &mut self.dedo { d.leave() } return self.dirty() } }
                if let Some(d) = &mut self.dedo { d.leave() }
                // Tiempo para leerlo, y también lo que haya sacado una orden
                let ms = (3200 + t.chars().count() as u64 * 60).clamp(4200, 30000) + self.st.ia.as_ref().map_or(0, |c| c.out.len() as u64 * 900);
                #[cfg(debug_assertions)] eprintln!("claude acaba {ok} en {} ms: {t}", self.st.ia.as_ref().map_or(0, |c| c.since.elapsed().as_millis()));
                if let Some(c) = &mut self.st.ia { if ok { c.answer(t) } else { c.tell(t) } c.q = None; c.end = Some((ok, Instant::now() + Duration::from_millis(ms))) }
                self.ia_tx = None;
                hook::ESC.store(false, Relaxed);
                // Sin nadie que piense no hay conversación: que se quede a la vista el porqué y no se vuelva a intentar con cada palabra
                if !ok && self.dir.is_some() { self.hang(); self.dir = None }
                self.unseen()
            }
            _ => {}
        }
        self.dirty()
    }
    fn by_claude(&mut self) { if let Some(c) = &mut self.st.ia { c.by_claude() } }
    /// Hace algo que ha pedido Claude.
    fn call(&mut self, name: String, args: serde_json::Value, tx: ia::Reply) {
        self.by_claude();
        self.screens();
        self.pretend();
        let voc = habla::Voc::new(&self.st, self.spot());
        match ia::read(&name, &args, &voc, self.st.cfg.modo.is_some()).map(|h| self.across(h, &args)) {
            Err(e) => { let _ = tx.send((false, e)); }
            // En turbo no se pregunta: si no era eso, lo dirá
            Ok(ia::Haz::Preguntar(..)) if self.st.cfg.ia_turbo => { let _ = tx.send((true, "Modo turbo: no preguntes. Elige lo más probable y hazlo; si quería otra cosa, te lo dirá".into())); }
            Ok(ia::Haz::Orden(o @ (Orden::Apagar(0..=29) | Orden::Reiniciar(0..=29)))) if self.st.cfg.ia_yolo || self.st.cfg.ia_turbo && crate::manos::asked(&["apag", "reinici"]) => self.ia_do(ia::Haz::Orden(if matches!(o, Orden::Apagar(_)) { Orden::Apagar(30) } else { Orden::Reiniciar(30) }), tx),
            Ok(ia::Haz::Corre(e, t, false)) => match crate::manos::gate(&t, self.ia_n) {
                Some((q, all)) => self.ia_q(q, if all { vec!["Sí".into(), ia::TODO.into(), "No".into()] } else { vec!["Sí".into(), "No".into()] }, tx, Some(ia::Haz::Corre(e, t, true))),
                None => self.ia_do(ia::Haz::Corre(e, t, true), tx),
            },
            Ok(h) => match ia::sure(&h, self.st.cfg.ia_turbo) { Some(q) => self.ia_q(q, vec!["Sí".into(), "No".into()], tx, Some(h)), None => self.ia_do(h, tx) },
        }
    }
    /// Si no se ve ninguna isla, suena.
    fn unseen(&self) { if self.bars.iter().all(|b| !b.bar.up()) { unsafe { let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK); } } }
    fn ia_q(&mut self, text: String, opts: Vec<String>, tx: ia::Reply, then: Option<ia::Haz>) { if let Some(c) = &mut self.st.ia { c.roll.set(Default::default()); c.q = Some(ia::Pregunta { text, opts, tx, at: Instant::now(), then }) } self.unseen(); self.dirty() }
    fn ia_opt(&mut self, k: usize) {
        let Some(q) = self.st.ia.as_mut().and_then(|c| { c.at = Instant::now(); c.q.take() }) else { return };
        if q.then == Some(ia::Haz::Libre) {
            hook::ESC.store(false, Relaxed);
            if k == 0 { self.free(true) }
            if let Some(c) = &mut self.st.ia { c.tell(if k == 0 { "Encendido. Prueba con «busca en YouTube cómo hacer pan y pon el primer vídeo»" } else { "Vale, sigue apagado" }); c.end = Some((true, Instant::now() + Duration::from_secs(if k == 0 { 9 } else { 3 }))) }
            return self.dirty()
        }
        if q.then == Some(ia::Haz::Sigue) {
            if k == 0 { return self.go_on("Sí, hazlo") }
            hook::ESC.store(false, Relaxed);
            if let Some(d) = &mut self.dir { d.idle = Instant::now() }
            if let Some(c) = &mut self.st.ia { c.tell("Vale, lo dejo"); if self.dir.is_none() { c.end = Some((true, Instant::now() + Duration::from_secs(3))) } }
            return self.dirty()
        }
        if let Some(h @ (ia::Haz::Turbo | ia::Haz::Yolo)) = &q.then {
            let yolo = *h == ia::Haz::Yolo;
            hook::ESC.store(false, Relaxed);
            if k == 0 { self.pide(1 + yolo as u8) }
            if let Some(c) = &mut self.st.ia { c.tell(if k == 0 && yolo { "Encendido. Verás «YOLO» junto al icono de Claude" } else if k == 0 { "Encendido. Verás un rayo junto al icono de Claude" } else { "Vale, sigue apagado" }); c.end = Some((true, Instant::now() + Duration::from_secs(if k == 0 { 6 } else { 3 }))) }
            return self.dirty()
        }
        let all = q.then.is_some() && q.opts.get(k).is_some_and(|o| o == ia::TODO);
        if all { if matches!(q.then, Some(ia::Haz::Corre(..))) { crate::manos::all_orders(self.ia_n) } else { crate::manos::all(self.ia_n) } }
        let k = if all { 0 } else { k };
        // Lo que venía encadenado detrás contaba con esto
        if q.then.is_some() && k != 0 { crate::manos::fail() }
        match (q.then, q.opts.get(k)) {
            (Some(h), _) if k == 0 => self.ia_do(h, q.tx),
            (Some(_), _) => { if let Some(c) = &mut self.st.ia { c.mine("o_x", &format!("{} No", q.text), false) } let _ = q.tx.send((true, "El usuario ha dicho que no. No lo hagas ni vuelvas a pedirlo".into())); }
            (None, Some(o)) => { if let Some(c) = &mut self.st.ia { c.mine("o_ia", o, true) } let _ = q.tx.send((true, format!("Ha elegido: {o}"))); }
            _ => {}
        }
        self.dirty()
    }
    /// Contestar de viva voz a lo que ha preguntado.
    fn ia_said(&mut self, said: &[String]) {
        let Some(q) = self.st.ia.as_ref().and_then(|c| c.q.as_ref()) else { return };
        let v: Vec<String> = said.iter().map(|s| crate::frases::plain(s)).collect();
        let has = |w: &str| v.iter().any(|s| s.split(|c: char| !c.is_alphanumeric()).any(|x| x == w));
        // «Sí, pero hazlo a mano»: se le cuenta entero
        if q.then == Some(ia::Haz::Sigue) && !has("no") && ["si", "vale", "dale", "claro", "hazlo", "adelante"].iter().any(|w| has(w)) { if let Some(c) = &mut self.st.ia { c.q = None } crate::manos::said(&said[0]); return self.go_on(&said[0]) }
        // Para lo delicado hace falta un sí sin ningún no
        if q.then.is_some() { let yes = !has("no") && ["si", "vale", "dale", "claro", "hazlo", "adelante"].iter().any(|w| has(w)); let all = q.opts.iter().position(|o| o == ia::TODO).filter(|_| has("todo")); return self.ia_opt(if !yes { q.opts.len() - 1 } else { all.unwrap_or(0) }) }
        let hit = q.opts.iter().position(|o| { let o = crate::frases::plain(o); v.iter().any(|s| s.contains(&o)) });
        match hit { Some(k) => self.ia_opt(k), None => { if let Some(c) = &mut self.st.ia { c.at = Instant::now(); if let Some(q) = c.q.take() { c.mine("o_mic", &said[0], true); let _ = q.tx.send((true, format!("Ha contestado de viva voz: {}", said.join(" / ")))); } } } }
    }
    /// Abre `q` porque se lo ha pedido hablando. Si estaba corrigiendo, la próxima vez ya sabe a cuál se refiere.
    fn aprende(&mut self, t: &str, q: &habla::Quien) {
        if !self.st.cfg.ia_aprende { return }
        let Some(a) = crate::apodos::abierta(t, q) else { return };
        #[cfg(debug_assertions)] eprintln!("aprendido: «{}» es {}", a.dicho, a.app);
        if self.dir.is_some() { self.did(format!("Recordaré que «{}» es {}", a.dicho, a.app)) }
        crate::apodos::apunta(&mut self.st.cfg.apodos, a);
        self.dirty_cfg = true;
        // El resto de la conversación ya lo sabe
        let voc = habla::Voc::new(&self.st, self.spot());
        if let Some(d) = &mut self.dir { d.voc = voc.como(&d.voc) }
    }
    fn ia_do(&mut self, h: ia::Haz, tx: ia::Reply) {
        use ia::Haz;
        if let Haz::Orden(Orden::Abrir(q, _)) = &h { if let [q] = &q[..] { let t = self.dir.as_ref().map(|d| d.full.join(" ")).filter(|t| !t.is_empty()).unwrap_or_else(crate::manos::last_said); self.aprende(&t, &q.clone()) } }
        // Sin preguntas, apagar deja al menos medio minuto para arrepentirse
        let h = match h { Haz::Orden(Orden::Apagar(0..=29)) if self.st.cfg.ia_yolo => Haz::Orden(Orden::Apagar(30)), Haz::Orden(Orden::Reiniciar(0..=29)) if self.st.cfg.ia_yolo => Haz::Orden(Orden::Reiniciar(30)), h => h };
        // Pruebas en seco: lo que tocaría el PC de verdad solo se apunta
        #[cfg(debug_assertions)]
        if std::env::var("RUSTY_SECO").is_ok() && !{
            let fake = |n: &str| n == "Pizarra" || n == "Cuaderno";
            match &h {
                Haz::Cartel(..) | Haz::Mano(crate::manos::Op::Senala(..), _) | Haz::Ventanas | Haz::Agenda | Haz::Archivos(..) | Haz::Notas(..) | Haz::Preguntar(..) => true,
                Haz::Ventana(w, ..) => self.st.apps.iter().any(|a| fake(&a.name) && a.wins.iter().any(|x| x.0 == *w)),
                Haz::Orden(Orden::Abrir(q, _) | Orden::Cerrar(q)) => q.iter().all(|q| fake(&q.name)),
                Haz::Orden(Orden::Ven(Some(q), _)) => fake(&q.name),
                Haz::Orden(Orden::Tarea(..)) => true,
                Haz::Corre(_, t, _) => crate::mando::judge(t) == crate::mando::Juicio::Sano,
                // Mirar y pulsar sin ratón: solo llega a las ventanas de la prueba
                Haz::Mano(crate::manos::Op::Mirar(..) | crate::manos::Op::Pulsar(Some(_), _, crate::manos::Clic::Normal), _) => std::env::var("RUSTY_MANOS").is_ok(),
                _ => false,
            }
        } {
            eprintln!("EN SECO: {h:?}");
            if let Some(c) = &mut self.st.ia { let k = c.step("o_ia", &format!("{h:?}").chars().take(60).collect::<String>()); c.pasos[k].set(true) }
            let _ = tx.send((true, "Hecho".into()));
            return self.dirty()
        }
        let step = |s: &mut Self, icon: &str, text: &str| s.st.ia.as_mut().map_or(0, |c| c.step(icon, text));
        // Una app que no está abierta: colocarla o traerla es abrirla así
        let h = match h {
            Haz::Orden(Orden::Ven(Some(q), v)) => { self.refresh_windows(); if self.app_of(&q).is_some_and(|a| !a.wins.is_empty()) { Haz::Orden(Orden::Ven(Some(q), v)) } else { match v {
                Ven::Completa(true) | Ven::Grande => Haz::Orden(Orden::Abrir(vec![q], habla::Como { zone: Some(crate::llano::TODA), ..Default::default() })),
                Ven::Pon(z, at) => Haz::Orden(Orden::Abrir(vec![q], habla::Como { zone: Some(z), at, ..Default::default() })),
                Ven::Trae => Haz::Orden(Orden::Abrir(vec![q], Default::default())),
                v => Haz::Orden(Orden::Ven(Some(q), v)),
            } } }
            h => h,
        };
        let (k, ok, t) = match h {
            Haz::Orden(Orden::Ven(q, v)) => {
                let w = match &q { Some(q) => self.app_of(q).and_then(|a| a.wins.first()).map(|w| w.0), None => Some(self.front()).filter(|w| shell::is_task(shell::h(*w))) };
                let (name, icon) = w.and_then(|w| self.st.apps.iter().find(|a| a.wins.iter().any(|x| x.0 == w))).map(|a| (a.name.clone(), a.icon.clone())).or(q.map(|q| (q.name, q.icon))).unwrap_or(("La ventana".into(), String::new()));
                let (i, text) = v.show(&name);
                let k = step(self, if icon.is_empty() { i } else { &icon }, &text);
                match w {
                    None => (k, false, format!("{name} no tiene ninguna ventana abierta")),
                    Some(w) => {
                        let (a, m) = (shell::frame(w), Self::mon_rect(shell::on_monitor(w)));
                        let zoomed = unsafe { IsZoomed(shell::h(w)) }.as_bool();
                        let full = a[0] <= m[0] && a[1] <= m[1] && a[2] >= m[2] && a[3] >= m[3] && !zoomed;
                        let mon = shell::on_monitor(w);
                        let mut ok = "Hecho";
                        match v {
                            Ven::Completa(on) if on == full => ok = "Ya estaba así",
                            // En un vídeo la tecla del vídeo; en el navegador y lo que ya esté a pantalla completa, F11
                            Ven::Completa(on) if crate::manos::on() && (crate::manos::is_web(w) || !on) => {
                                let key = if crate::manos::is_web(w) && gesto::video(&shell::title(w)) { "f" } else { "f11" };
                                if let Ok((v, t)) = crate::manos::combo(key) { crate::manos::aim(w); crate::manos::send(crate::manos::Pide { op: crate::manos::Op::Tecla(v, t, 1), sure: false, turn: self.ia_n, k, tx }); return self.dirty() }
                            }
                            Ven::Completa(true) | Ven::Grande => { self.put(vec![(mon, vec![(w, crate::llano::TODA)])], true); self.glow(&[w]) }
                            Ven::Pon(z, at) => { let mon = if at.is_some() { self.whither(at).into_iter().next() } else { None }.unwrap_or(mon); self.put(vec![(mon, vec![(w, z)])], true); self.glow(&[w]) }
                            Ven::Trae => { crate::manos::aim(w); self.raise(w); self.glow(&[w]) }
                            Ven::Mini => shell::minimize(w), Ven::Cierra => { shell::close(w); ok = "Se le ha pedido que se cierre; puede preguntar si guardar" }
                            Ven::Restaura | Ven::Completa(false) => if zoomed || unsafe { IsIconic(shell::h(w)) }.as_bool() { unsafe { let _ = ShowWindowAsync(shell::h(w), SW_RESTORE); } } else { self.put(vec![(mon, vec![(w, [0.15, 0.08, 0.7, 0.84])])], true) },
                        }
                        (k, true, ok.to_string())
                    }
                }
            }
            Haz::Preguntar(q, o) => return self.ia_q(q, o, tx, None),
            Haz::Libre | Haz::Turbo | Haz::Yolo | Haz::Sigue => return,
            Haz::Corre(e, t, _) => {
                let k = step(self, "o_orden", &t);
                if let Some(c) = &mut self.st.ia { c.out.clear() }
                crate::corre::go(e, t, self.ia_n, k, tx);
                return self.dirty()
            }
            Haz::Mano(op, sure) => {
                let (icon, text) = op.show();
                let k = step(self, icon, &text);
                crate::manos::send(crate::manos::Pide { op, sure, turn: self.ia_n, k, tx });
                return self.dirty()
            }
            Haz::Spoti(p) => {
                let icon = self.st.apps.iter().find(|a| a.name.starts_with("Spotify")).map(|a| a.icon.clone()).or_else(|| self.st.all_apps.iter().find(|a| a.name == "Spotify").map(|a| a.icon.clone())).filter(|i| !i.is_empty()).unwrap_or("o_nota".into());
                let k = step(self, &icon, &p.as_ref().map_or("Mirando tus listas de Spotify".into(), |p| p.label()));
                let n = self.ia_n;
                std::thread::spawn(move || {
                    let r = match &p { Some(p) => crate::spoti::put(p), None => crate::spoti::all() };
                    if let (Ok(t), Some(_)) = (&r, &p) { crate::bus::post(Msg::Ia(ia::Ev::Paso(n, k, t.clone()))) }
                    crate::bus::post(Msg::Ia(ia::Ev::Hecho(n, k, r.is_ok())));
                    let _ = tx.send(match r { Ok(t) => (true, if p.is_some() { format!("Puesto: {t}") } else { t }), Err(e) => (false, e) });
                });
                return self.dirty()
            }
            Haz::Notas(what, name, text, see, sure) => {
                let n = crate::frases::plain(&name);
                let at = |v: &[Note]| if n.is_empty() { (!v.is_empty()).then_some(0) } else { v.iter().position(|x| crate::frases::plain(x.title()) == n).or_else(|| v.iter().position(|x| crate::frases::plain(x.title()).contains(&n))) };
                let hit = at(&self.st.notes);
                let list = |v: &[Note]| if v.is_empty() { "No hay ninguna nota".to_string() } else { format!("Notas: {}", v.iter().take(40).map(|x| format!("«{}»", x.title().chars().take(60).collect::<String>())).collect::<Vec<_>>().join(", ")) };
                if what == ia::Nota::Leer {
                    let k = step(self, "o_nota2", &if name.is_empty() { "Mirando tus notas".into() } else { format!("Leyendo «{name}»") });
                    if see { let b = self.cursor_bar(); self.open_panel_on(b, P::Notes); if let Some(i) = hit { self.act(b, A::Note(i), false) } crate::manos::on_bar() }
                    match hit { Some(i) if !name.is_empty() => (k, true, self.st.notes[i].text.chars().take(12_000).collect()), None if !name.is_empty() => (k, false, format!("No hay ninguna nota «{name}». {}", list(&self.st.notes))), _ => (k, true, list(&self.st.notes)) }
                } else {
                    let i = match (what, hit) {
                        (ia::Nota::Nueva, _) => None, (_, Some(i)) => Some(i),
                        // Añadir sin que haya ninguna es empezar una
                        (ia::Nota::Mas, None) if name.is_empty() => None,
                        _ => { let _ = tx.send((false, format!("No hay ninguna nota «{name}». {}", list(&self.st.notes)))); return }
                    };
                    // Si con el cambio se pierde bastante de lo que había, se pregunta
                    if let (ia::Nota::Cambiar, Some(i), false) = (what, i, sure) { if !self.st.cfg.ia_yolo && lost(&self.st.notes[i].text, &text) > 3 { let q = format!("¿Cambio la nota «{}»? Se quita parte de lo que tenía", self.st.notes[i].title().chars().take(50).collect::<String>()); return self.ia_q(q, vec!["Sí".into(), "No".into()], tx, Some(Haz::Notas(what, name, text, see, true))) } }
                    if self.dirty_note { self.save_note() }
                    let b = self.cursor_bar();
                    let i = i.unwrap_or_else(|| { let f = self.st.focus; self.act(b, A::NoteNew, false); if !see { self.st.focus = f } 0 });
                    let n = &mut self.st.notes[i];
                    if what == ia::Nota::Mas && !n.text.trim().is_empty() { n.text = format!("{}\n{}", n.text.trim_end(), text.trim_end()) } else { n.text = text.trim_end().into() }
                    let (t, title, ok) = (n.text.clone(), n.title().chars().take(40).collect::<String>(), std::fs::write(&n.path, &n.text).is_ok());
                    if i == self.st.note_i { self.st.note_ed.set(&t) }
                    let k = step(self, "o_nota2", &format!("{} «{title}»", match what { ia::Nota::Mas => "Apuntar en", ia::Nota::Cambiar => "Cambiar", _ => "Nota nueva" }));
                    if see { self.open_panel_on(b, P::Notes); self.act(b, A::Note(i), false); crate::manos::on_bar() }
                    (k, ok, if ok { "Guardada".into() } else { "Windows no ha dejado guardarla".into() })
                }
            }
            Haz::Ventanas => {
                let k = step(self, "o_open", "Mirando las ventanas");
                let v: Vec<String> = self.st.apps.iter().flat_map(|a| a.wins.iter().map(|w| { let m = shell::on_monitor(w.0).0 as isize; let s = self.st.screens.iter().find(|s| s.h == m).map_or("?", |s| &s.n); format!("{} | {} | {} | pantalla {s}{}{}", w.0, a.name, w.1.chars().take(90).collect::<String>(), if unsafe { IsIconic(shell::h(w.0)).as_bool() } { " | minimizada" } else { "" }, if w.0 == self.st.active { " | la que está usando" } else { "" }) })).collect();
                (k, true, if v.is_empty() { "No hay ninguna abierta".into() } else { format!("id | app | título | pantalla\n{}", v.join("\n")) })
            }
            Haz::Cartel(c) => {
                let k = step(self, "o_ojo", &if c.texto.is_empty() { "Quitar lo señalado".into() } else { format!("Enseñar: {}", c.texto) });
                let t = if c.texto.is_empty() { "Quitado" } else if c.para.is_empty() || !crate::manos::on() { "Ya se ve" } else { "Ya se ve, pero suelto: no señala nada. Si le estás enseñando a hacer algo en una ventana, pide «mirar» ahora y vuelve a llamar a «indicar» con el número de lo que tiene que pulsar" };
                self.ensena(c);
                (k, true, t.into())
            }
            Haz::Agenda => {
                let k = step(self, "campana", "Mirando tu agenda");
                let (st, mut v) = (&self.st, vec![]);
                for d in 0..14 { let day = st.now.date.add(d); let mut e: Vec<&crate::state::Event> = st.cfg.events.iter().filter(|e| e.on(day) && !e.done_on(day)).collect(); e.sort_by_key(|e| e.time); for e in e.into_iter().take(12) { v.push(format!("{}{}: {}", day.largo(), e.time.map_or(String::new(), |t| format!(" a las {}", hhmm(t))), e.title)) } }
                let todo: Vec<&str> = st.cfg.todos.iter().filter(|t| !t.done).take(30).map(|t| t.text.as_str()).collect();
                (k, true, format!("Calendario:\n{}\nTareas pendientes:\n{}", if v.is_empty() { "nada".into() } else { v.join("\n") }, if todo.is_empty() { "nada".into() } else { todo.join("\n") }))
            }
            Haz::Web(u, label) => { let k = step(self, "web", &label); if u.starts_with("http") { crate::manos::going() } else { crate::manos::aim(-1) } shell::open(&u); (k, true, if crate::manos::on() { "Abierto en su navegador. «mirar» para verlo" } else { "Abierto en su navegador" }.into()) }
            Haz::Archivo(p) => { let n = p.rsplit('\\').next().unwrap_or(&p).to_string(); let k = step(self, "archivo", &format!("Abrir {n}")); if std::path::Path::new(&p).exists() { shell::open(&p); (k, true, "Abierto".into()) } else { (k, false, "Ya no está".into()) } }
            Haz::Archivos(n, c) => {
                let k = step(self, "archivo", &match (n.is_empty(), c.is_empty()) { (true, _) => format!("Mirando {c}"), (_, true) => format!("Buscando «{n}»"), _ => format!("Buscando «{n}» en {c}") });
                if let Some(c) = &mut self.st.ia { c.pasos[k].set(true) }
                self.dirty();
                return ia::files(n, c, tx)
            }
            Haz::Ventana(w, what, at, z) => {
                let Some((name, icon)) = self.st.apps.iter().find(|a| a.wins.iter().any(|x| x.0 == w)).map(|a| (a.name.clone(), a.icon.clone())) else { let _ = tx.send((false, "Esa ventana ya no está. Pide la lista otra vez".into())); return };
                let k = step(self, &icon, &format!("{} {name}", ["Traer", "Minimizar", "Cerrar", "Colocar"][what as usize % 4]));
                match what {
                    0 => { crate::manos::aim(w); self.raise(w); self.glow(&[w]) }
                    1 => shell::minimize(w), 2 => shell::close(w),
                    _ => { let m = if at.is_some() { self.whither(at).into_iter().next() } else { None }.unwrap_or_else(|| shell::on_monitor(w)); self.put(vec![(m, vec![(w, z)])], true); self.glow(&[w]) }
                }
                (k, true, if what == 2 { "Se le ha pedido que se cierre; puede preguntar si guardar" } else { "Hecho" }.into())
            }
            Haz::Orden(Orden::Encargo(t)) => { let k = step(self, "o_ia", &format!("Encargo: {}", t.chars().take(60).collect::<String>())); match self.charge(&t) { Ok(()) => (k, true, "En marcha. Dile que le avisarás cuando acabe".into()), Err(e) => (k, false, e) } }
            Haz::Orden(o) => {
                let (mut icon, mut text, sub) = { let s = o.show(&self.st); (s.0.to_string(), s.1, s.2) };
                match &o {
                    Orden::Abrir(v, _) | Orden::Cerrar(v) if v.len() == 1 && !v[0].icon.is_empty() => icon = v[0].icon.clone(),
                    Orden::Modo(m) => text = format!("Modo {}", self.st.cfg.modos[*m].name),
                    Orden::Apagar(0) => text = "Apagar el PC".into(), Orden::Reiniciar(0) => text = "Reiniciar el PC".into(),
                    _ => {}
                }
                if matches!(o, Orden::Abrir(..) | Orden::Plantilla(..) | Orden::Mosaico(_)) && !sub.is_empty() { text += &format!(" · {}", sub.to_lowercase()) }
                let k = step(self, &icon, &text);
                let tiled = match &o { Orden::Mosaico(at) | Orden::Plantilla(_, at) => self.whither(*at), _ => vec![] };
                // Los avisos de cada orden se los lleva Claude: aquí ya se ve el paso
                if matches!(o, Orden::Abrir(..)) { crate::manos::aim(-1) }
                if matches!(o, Orden::Panel(_)) { crate::manos::on_bar() }
                let was = self.st.toast.take();
                self.obey(o);
                self.st.osd.until = None;
                for m in tiled { let ws = shell::arrangeable(m); if !ws.is_empty() { let h = std::mem::take(&mut self.halos); self.glow(&ws); self.halos.extend(h) } }
                if self.wait.is_some() || !self.queue.is_empty() { self.ia_tx = Some((tx, k)); return self.dirty() }
                let (ok, t) = verdict(std::mem::replace(&mut self.st.toast, was));
                (k, ok, t)
            }
        };
        if let Some(c) = &mut self.st.ia { if let Some(p) = c.pasos.get_mut(k) { p.set(ok) } c.at = Instant::now() }
        let _ = tx.send((ok, t));
        self.dirty()
    }
    /// Ya están las ventanas que se esperaban: se le cuenta cómo ha ido.
    fn ia_done(&mut self) {
        if self.wait.is_some() || !self.queue.is_empty() { return }
        let Some((tx, k)) = self.ia_tx.take() else { return };
        let (ok, t) = verdict(self.st.toast.take_if(|t| t.kind == ToastKind::Info));
        if let Some(c) = &mut self.st.ia { c.at = Instant::now(); if let Some(p) = c.pasos.get_mut(k) { p.set(ok) } }
        let _ = tx.send((ok, t));
        self.dirty()
    }
    /// Para lo que esté haciendo o, si ya ha acabado, quita su respuesta.
    fn ia_stop(&mut self) {
        if self.dir.is_some() { self.hang() }
        self.dir = None;
        let Some(c) = &mut self.st.ia else { return };
        if c.end.is_some() { self.st.ia = None } else {
            ia::send(ia::Cmd::Stop); oreja::send(oreja::Cmd::Stop);
            ia::begin(0);
            if let Some(d) = &mut self.dedo { d.leave() }
            c.q = None; c.tell("Parado. Lo que ya estaba hecho se queda"); c.end = Some((false, Instant::now() + Duration::from_millis(2200)));
            if self.ia_tx.take().is_some() { self.queue.clear() }
            hook::ESC.store(false, Relaxed)
        }
        self.dirty()
    }
    fn ia_tick(&mut self) -> bool {
        let Some(c) = &mut self.st.ia else { return false };
        let t = Instant::now();
        if let Some((_, e)) = c.end { if t > e { self.st.ia = None; return true } return false }
        if c.q.as_ref().is_some_and(|q| q.at.elapsed().as_secs() > 45) { if let Some(q) = c.q.take() { let _ = q.tx.send((false, "No ha contestado: no lo hagas".into())); } c.at = t; return true }
        if c.live && !c.busy { return false }
        if c.q.is_none() && self.wait.is_none() && c.at.elapsed().as_secs() > 60 { self.ia_stop(); if let Some(c) = &mut self.st.ia { c.tell("Claude tarda demasiado. Prueba otra vez") } return true }
        false
    }

    // ── Llamada de Discord ──
    fn wired(&self) -> bool { self.st.call.as_ref().is_some_and(|c| c.sala.is_some()) }
    /// Lo que se le dice a la barra no se oye en la llamada: se le pide a Discord. El silencio por programa de Windows no vale,
    /// porque en los micros calla el aparato entero y la barra se quedaría sorda también.
    fn hush(&mut self, on: bool) {
        let go = if on { !self.hushed && self.wired() && self.st.call.as_ref().is_some_and(|c| !c.mic_off) } else { self.hushed };
        if go { self.hushed = on; save(HUSHED, &on); discord::send(discord::Cmd::Mic(on)) }
    }
    fn call_mic(&mut self, off: bool) { if std::mem::take(&mut self.hushed) { save(HUSHED, &false) } if self.wired() { discord::send(discord::Cmd::Mic(off)) } else { llamada::send(llamada::Cmd::Mic(off)) } if let Some(c) = &mut self.st.call { c.mic_off = off } self.dirty() }
    fn call_deaf(&mut self, on: bool) { if self.wired() { discord::send(discord::Cmd::Deaf(on)) } else { llamada::send(llamada::Cmd::Deaf(on)) } if let Some(c) = &mut self.st.call { c.deaf = on } self.dirty() }
    /// Con el panel de la llamada abierto se miran los niveles más a menudo.
    fn call_pace(&mut self) { let f = self.panel_is(&[P::Call]); if f != std::mem::replace(&mut self.call_fast, f) { llamada::send(llamada::Cmd::Fast(f)); discord::send(discord::Cmd::See(f)) } }
    fn call_end(&mut self) { self.st.call = None; if self.panel_is(&[P::Call]) { self.close_panel(false) } }
    fn eco(&mut self, e: Option<llamada::Eco>) {
        self.call_pace();
        match e {
            None => { self.hung = false; if self.wired() { if let Some(c) = &mut self.st.call { c.heard = false } } else { self.call_end() } }
            Some(e) => {
                // Conectada con Discord, es Discord quien dice cuándo empieza y cuándo acaba
                if self.hung || (self.st.call.is_none() && matches!(self.st.link, discord::Link::On(_))) { return }
                let c = self.st.call.get_or_insert_with(llamada::Call::new);
                c.eco = e; c.heard = true;
            }
        }
        self.dirty()
    }
    fn discord(&mut self, e: discord::Ev) {
        use discord::{Ev, Link};
        match e {
            Ev::Link(l) => { if matches!(l, Link::On(_)) && self.panel_is(&[P::CallLink]) && self.st.link != l { self.st.cid_ed.set("") }
                // Si la barra se cerró de golpe mientras escuchaba, Discord sigue callado: se le devuelve la voz
                if matches!(l, Link::On(_)) && !self.hushed && crate::state::load(HUSHED).unwrap_or(false) { save(HUSHED, &false); discord::send(discord::Cmd::Mic(false)) }
                self.st.link = l
            }
            Ev::Sala(Some(s)) => { self.hung = false; let c = self.st.call.get_or_insert_with(llamada::Call::new); if let Some(p) = s.people.iter().find(|p| p.me) { c.mic_off = p.mic_off || p.deaf; c.deaf = p.deaf } c.sala = Some(s) }
            Ev::Sala(None) => { self.a.icons.retain(|k, _| !k.starts_with(discord::PIC)); self.asked.retain(|k| !k.starts_with(discord::PIC)); if self.wired() || (self.st.call.is_some() && matches!(self.st.link, Link::On(_))) { self.hung = self.st.call.as_ref().is_some_and(|c| c.heard); self.call_end() } }
            Ev::Voz(m, d) => if let Some(c) = &mut self.st.call { c.mic_off = m || d; c.deaf = d },
            Ev::Permiso(r) => self.st.chat = llamada::Escribe { note: r.err().unwrap_or_default(), ..Default::default() },
            Ev::Cerrado => self.toast(ToastKind::Info, "o_call", "Discord", "No puedes entrar en ese canal", "Está lleno o no tienes permiso", 5),
            Ev::Escribe(Some(t)) => match (llamada::window(&self.st), self.open_panel()) {
                (Some(w), Some((b, _))) => {
                    let back = self.bars[b].hwnd.0 as isize;
                    self.typing = Some(Instant::now() + Duration::from_secs(5));
                    // Una barra al principio abriría las órdenes de Discord
                    let t = if t.starts_with('/') { format!("\\{t}") } else { t };
                    let _ = std::thread::Builder::new().name("escribe".into()).spawn(move || { let ok = llamada::type_in(w, &t, back); crate::bus::post(Msg::Typed(ok)) });
                }
                _ => { self.st.chat.at = None; self.st.chat.note = "No se ha enviado: el panel se ha cerrado antes".into() }
            },
            Ev::Escribe(None) => { self.st.chat.at = None; self.st.chat.note = "Discord no ha querido abrir ese chat".into() }
            Ev::Dicho => { if self.st.chat.busy() { self.st.dm_ed.set("") } self.st.chat.at = None; self.st.chat.note.clear() }
        }
        self.dirty()
    }
    fn typed(&mut self, ok: bool) {
        self.typing = Some(Instant::now() + Duration::from_millis(500));
        if self.panel_is(&[P::Call]) { self.st.focus = Some(Field::Dm); self.blink() }
        if !ok { self.st.chat.at = None; self.st.chat.note = "No se ha enviado: ha cambiado la ventana. Prueba otra vez".into() }
        self.dirty()
    }
    fn mid_typed(&mut self) {
        self.st.ctx = None;
        self.st.sure = None; self.st.ask = None;
        self.st.find(true);
        if let Some(c) = &mut self.mid { c.i.scroll.clear(); c.i.blink = true; c.need = true }
    }
    /// Abre un resultado. `how`: 0 normal, 1 enseñarlo en su carpeta.
    fn mid_go(&mut self, k: usize, how: u8) {
        let Some(e) = self.st.results.get(k).cloned() else { return };
        let typed = self.st.search.text.clone();
        match e.kind {
            "Texto" | "Enlace" | "Imagen" if self.st.mode == busca::CLIPS => if let Some(c) = self.clip_at(k).cloned() { self.mid_close(true); porta::send(porta::Cmd::Put(Box::new(c), how == 0)) },
            "Orden" => { let o = e.launch.split('|').next().and_then(|n| n.parse::<usize>().ok()).and_then(|n| self.st.orders.get(n)).cloned(); if let Some(o) = o { self.order(o) } }
            busca::IA => { self.mid_close(false); self.ia_ask(&typed, &[typed.clone()]) }
            "Cálculo" => { self.mid_close(true); shell::copy(&e.name); self.toast(ToastKind::Info, "calc", "Copiado", &e.name, "Ya puedes pegarlo", 2) }
            "Ventana" => { let w = e.launch.split('|').next().and_then(|w| w.parse().ok()).unwrap_or(0); self.raise(w); self.mid_close(false) }
            "Archivo" | "Carpeta" if how == 1 => { shell::reveal(&e.launch); self.mid_close(false) }
            _ => { if matches!(e.kind, "App" | "Ajustes" | "Archivo" | "Carpeta") { self.used(&e.launch, &typed) } shell::open(&e.launch); self.mid_close(false) }
        }
    }
    fn mid_key(&mut self, vk: VIRTUAL_KEY) -> bool {
        let (ctrl, shift) = unsafe { (GetKeyState(VK_CONTROL.0 as i32) < 0, GetKeyState(VK_SHIFT.0 as i32) < 0) };
        if let Some(c) = &mut self.mid { c.need = true }
        if !self.mid_is(Face::Find) { if matches!(vk, VK_ESCAPE | VK_RETURN | VK_SPACE) { self.mid_close(true) } return true }
        if let Some(done) = self.ctx_key(0, vk, shift) { return done }
        let (n, sel) = (self.st.results.len(), self.st.sel);
        let to = match vk {
            VK_ESCAPE => { if self.st.search.text.is_empty() { self.mid_close(true) } else { self.st.search.set(""); self.mid_typed() } return true }
            VK_TAB => { let m = busca::MODES.len() as u8; self.st.mode = (self.st.mode + if shift { m - 1 } else { 1 }) % m; self.mid_typed(); return true }
            VK_D if ctrl && self.st.mode == busca::CLIPS => { if let Some(id) = self.clip_at(sel).map(|c| c.id) { self.act(0, A::ClipPin(id), false) } return true }
            VK_DELETE if shift && self.st.mode == busca::CLIPS => { if let Some(id) = self.clip_at(sel).map(|c| c.id) { self.act(0, A::ClipDel(id), false) } return true }
            VK_RETURN if ctrl => { let t = self.st.search.text.trim().to_string(); if !t.is_empty() { shell::open(&busca::web(0, &t).launch); self.mid_close(false) } return true }
            VK_RETURN => { self.mid_go(sel, shift as u8); return true }
            _ if n == 0 => None,
            VK_DOWN => Some((sel + 1) % n), VK_UP => Some((sel + n - 1) % n),
            VK_NEXT => Some((sel + 8).min(n - 1)), VK_PRIOR => Some(sel.saturating_sub(8)),
            // Como en rofi
            _ if ctrl && matches!(vk.0 as u8, b'N' | b'J') => Some((sel + 1) % n),
            _ if ctrl && matches!(vk.0 as u8, b'P' | b'K') => Some((sel + n - 1) % n),
            _ => None,
        };
        if let Some(s) = to { self.st.sel = s; if let Some(c) = &mut self.mid { c.see(s) } return true }
        let old = self.st.search.text.clone();
        let mine = write(&mut self.st.search, vk, ctrl, shift, false);
        if self.st.search.text != old { self.mid_typed() }
        if let Some(c) = &mut self.mid { c.i.blink = true }
        mine
    }
    /// 0 mover, 1 pulsar, 2 soltar, 3 salir.
    pub fn mid_mouse(&mut self, kind: u8, px: i32, py: i32) {
        let Some(c) = &mut self.mid else { return };
        let (x, y) = if kind == 3 { (-1.0, -1.0) } else { (px as f32 / c.k, py as f32 / c.k) };
        if kind == 3 { c.track = false }
        if kind == 0 && !c.track { c.track = true; unsafe { let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: c.hwnd, dwHoverTime: 0 }; let _ = TrackMouseEvent(&mut t); } }
        if c.i.mouse != (x, y) { c.i.mouse = (x, y); c.need = true }
        let hit = c.at(x, y).map(|h| h.1);
        let caret = |s: &mut Self, drag: bool| { let Some(q) = s.mid.as_ref().and_then(|c| c.i.fields.first()) else { return }; let i = s.g.hit(&s.st.search.text, x - q.x, y - q.y, q.w, q.size, q.weight, false); s.st.search.mv(i, drag) };
        match kind {
            0 if matches!(c.press, Some(A::Edit(_))) => caret(self, true),
            1 => { c.press = hit; unsafe { SetCapture(c.hwnd); } if matches!(hit, Some(A::Edit(_))) { caret(self, unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0) } }
            4 => { let a = under(&c.i.hits, x, y); self.ctx_open(a, (x, y)) }
            2 => { let p = c.press.take(); unsafe { let _ = ReleaseCapture(); } if let Some(a) = p.filter(|a| Some(*a) == hit && !matches!(a, A::Edit(_))) { self.act(0, a, false) } }
            _ => {}
        }
    }
    pub fn mid_wheel(&mut self, d: f32) { self.st.ctx = None; if let Some(c) = &mut self.mid { let s = c.i.scroll.entry(P::Launcher).or_default(); s.0 = (s.0 - d * 100.0).clamp(0.0, s.2); c.need = true } }
}
