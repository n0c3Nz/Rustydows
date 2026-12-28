//! Une todo: una ventana por monitor, entrada, acciones y mensajes de los hilos.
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
use crate::{actualiza, hook, uso, media, notif, shell, sysinfo, taskbar, tray};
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
/// Lo que tarda la barra en irse sobre un juego.
const LEAVE: f64 = 0.15;

/// Salida de una barra sobre un juego: a la vista, yéndose (la mueve el compositor; aquí no se dibuja) o ya fuera.
#[derive(Clone, Copy, PartialEq)]
enum Out { No, Going, Gone }
pub struct BarWin { pub hwnd: HWND, surf: Surface, pub bar: Bar, pub k: f32, pub mon: RECT, pub hmon: HMONITOR, pub need: bool, tick: bool, live: bool, out: Out, rgn: Vec<[i32; 4]>, track: bool, thumbs: HashMap<isize, (isize, RECT, u8)>, glass: Option<Glass> }
/// Ventana ajena que se está arrastrando. `goal`: monitor, plantilla y zona donde caería ahora.
use crate::overlay::FULL;
const ALL: zones::F4 = [0.0, 0.0, 1.0, 1.0];
struct Moving { w: isize, place: shell::Before, from: I4, zoomed: bool, going: bool, goal: Option<(HMONITOR, usize, usize)> }
/// Cambio de aspecto en marcha. Por cada barra: el fundido y dos lienzos, el de antes y el de ahora.
struct Melting { old: Look, t0: Option<Instant>, style: u8, by: Vec<Option<(Melt, ID2D1Bitmap1, ID2D1Bitmap1)>> }
struct Press { b: usize, x: f32, y: f32, hit: Option<(R, A)>, isl: Option<(Isl, f32)>, moved: bool }

pub struct App {
    pub main: HWND, pub inst: HINSTANCE, g: Gfx, pub st: State, a: Assets, pub bars: Vec<BarWin>, rx: Receiver<Msg>, audio: Option<Audio>,
    media: Sender<media::Cmd>, sys: Sender<sysinfo::Cmd>, notif: Sender<notif::Cmd>, icon: Sender<String>, asked: HashSet<String>,
    ids: HashMap<isize, shell::WinId>, press: Option<Press>, prev_fg: isize, last_frame: Instant, seen: HashSet<u32>, first_notifs: bool,
    dirty_cfg: bool, dirty_note: bool, prev_session: Vec<Placed>, ticks: u32, keep: bool, toast_id: u32, lvl_on: bool, quiet: bool, pub frames: u64,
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
    /// Efecto con la música en marcha, su último fotograma y a quién se está escuchando.
    music: bool, beat_at: Instant, heard: Option<String>,
}

fn epoch() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn boot_min() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60).saturating_sub(unsafe { GetTickCount64() } / 60000) }
fn now() -> Now { let t = unsafe { GetLocalTime() }; Now { date: Date::new(t.wYear as i32, t.wMonth as u8, t.wDay as u8), h: t.wHour as u8, min: t.wMinute as u8, s: t.wSecond as u8 } }

impl App {
    pub fn new(main: HWND, inst: HINSTANCE, keep: bool) -> Result<App> {
        let g = Gfx::new()?;
        let mut cfg: Cfg = load("ajustes.json").unwrap_or_default();
        for i in [Isl::Apps, Isl::Hub, Isl::Timer, Isl::Status, Isl::Clock] { if !cfg.order.contains(&i) { cfg.order.push(i) } }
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
        let mut app = App { main, inst, g, st, a: Assets::default(), bars: vec![], rx, audio, media: mt, sys: s1, notif: n1, icon: i1, asked: HashSet::new(), ids: HashMap::new(), press: None, prev_fg: 0, last_frame: Instant::now(), seen: HashSet::new(), first_notifs: true, dirty_cfg: dirty, dirty_note: false, prev_session: prev, ticks: 0, keep, toast_id: 0, lvl_on: false, quiet: false, frames: 0, shots: Shots::default(), fxs: vec![], spare: None, trail: None, mute: HashMap::new(), pace: 1, mid: None, gx_on: false, music: false, beat_at: Instant::now(), heard: None, grown: HashMap::new(), melt: None, wall: None, gallery: None, shaders: vec![], compiling: false, mv: None, ov: None, was: None, before: vec![], tray_menu: false };
        // Solo en compilaciones de desarrollo: un icono de bandeja de prueba, "hwnd,uid,mensaje"
        #[cfg(debug_assertions)]
        if let Ok(v) = std::env::var("RUSTY_BANDEJA") { let n: Vec<isize> = v.split(',').filter_map(|x| x.parse().ok()).collect(); if let [h, u, c] = n[..] { app.st.tray.push(TrayIcon { hwnd: h, uid: u as u32, cb: c as u32, tip: "Prueba".into(), icon: "campana".into(), ..Default::default() }) } }
        goxlr::send(goxlr::Cmd::Peek);
        // La copia de pruebas no toca el historial
        if !keep || (cfg!(debug_assertions) && std::env::var("RUSTY_PORTA").is_ok()) { porta::start(); unsafe { let _ = windows::Win32::System::DataExchange::AddClipboardFormatListener(main); } }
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
            self.bars.push(BarWin { hwnd, surf, bar: Bar::new(w as f32 / k, hh as f32 / k), k, mon: r, hmon: m, need: true, tick: false, live: false, out: Out::No, rgn: vec![], track: false, thumbs: HashMap::new(), glass: None });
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
    pub fn dirty(&mut self) { for b in &mut self.bars { b.need = true } if let Some(c) = &mut self.mid { c.need = true } }
    pub fn animating(&self) -> bool { self.bars.iter().any(|b| b.out != Out::Going && (b.need || b.tick)) || self.mid.as_ref().is_some_and(|c| c.need) || self.ov.as_ref().is_some_and(|o| o.need) || self.melt.is_some() || !self.fxs.is_empty() || self.trail.as_ref().is_some_and(|t| t.busy()) }

    /// Aviso por el que hay que esperar si la gráfica sigue con la imagen anterior; con tope, por si nunca contesta.
    /// En plena animación no: ahí conviene dejar ya encargada la imagen siguiente, que si no salen la mitad.
    pub fn held(&self) -> Option<HANDLE> { (!self.g.gate.free() && !self.bars.iter().any(|b| b.live) && self.fxs.is_empty() && self.melt.is_none() && self.last_frame.elapsed().as_millis() < 400).then(|| self.g.gate.bell()) }
    pub fn render(&mut self) {
        let dt = self.last_frame.elapsed().as_secs_f32().min(0.034);
        self.last_frame = Instant::now();
        let mut lost = false;
        let mut pace = if cfg!(debug_assertions) && std::env::var("RUSTY_RITMO").is_ok() { 1 } else { self.pace };
        // Cuánto lleva el cambio de aspecto; al acabar se retira el cristal si ya no hace falta
        let mp = self.melt.as_mut().map(|m| m.t0.get_or_insert_with(Instant::now).elapsed().as_secs_f32() / Melt::secs(m.style));
        if mp.is_some_and(|p| p >= 1.0) { self.melt = None; self.skin() }
        if let (Some(g), Some((b, _))) = (&mut self.gallery, self.bars.iter().enumerate().find_map(|(k, b)| b.bar.panel.map(|p| (k, p)))) { if self.bars[b].need { self.a.walls = g.draw(&self.st.cfg.wall) } }
        for (n, b) in self.bars.iter_mut().enumerate().filter(|b| b.1.out != Out::Going && (b.1.need || b.1.tick || self.melt.is_some())) {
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
            if self.melt.is_some() { let _ = b.surf.set_back(&self.g, false); }
            // De vuelta tras un juego: se enseña cuando lo de antes ya no está en pantalla
            if b.out == Out::Gone && (b.bar.hide.to == 0.0 || b.bar.panel.is_some()) { if snap { b.need = true } else { let _ = b.surf.come_back(); b.out = Out::No } }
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
        }
        if let Some(o) = self.ov.as_mut().filter(|o| o.need) { lost |= !o.draw(&self.g, ACCENTS[self.st.cfg.accent as usize % 8]) }
        if let Some(c) = self.mid.as_mut().filter(|c| c.need) { { let t = Instant::now(); lost |= !c.render(&self.g, &self.st, &self.a); if cfg!(debug_assertions) && std::env::var("RUSTY_RITMO").is_ok() { eprintln!("centro {} us", t.elapsed().as_micros()) } } }
        #[cfg(debug_assertions)]
        self.map();
        let acc = self.fxcol();
        let mut n = 0;
        while n < self.fxs.len() { let (on, ok) = self.fxs[n].draw(&self.g, acc); lost |= !ok; if on { n += 1 } else { self.spare = self.fxs.remove(n).layer() } }
        if let Some(t) = &mut self.trail { if t.busy() { let (on, ok) = t.draw(&self.g, acc); lost |= !ok; if !on { self.trail = None } } }
        let want: Vec<String> = self.a.want.borrow_mut().drain(..).collect();
        for k in want { if self.asked.insert(k.clone()) { let _ = self.icon.send(k); } }
        if lost { self.mid = None; self.gallery = None; self.a.walls.clear(); self.ov = None; self.melt = None; self.fxs.clear(); self.spare = None; self.trail = None; self.shots = Shots::default(); for b in &mut self.bars { b.glass = None } if let Ok(g) = Gfx::new() { self.g = g; self.a = Assets::default(); self.asked.clear(); self.make_bars() } }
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
                Msg::Icon(k, p) => { let b = p.and_then(|(w, h, b)| self.g.bitmap(w, h, &b)); self.a.icons.insert(k, b); self.dirty() }
                Msg::Apps(v) => { self.st.all_apps = v; self.refresh_windows() }
                Msg::Files(v) => { self.st.files = v; busca::refresh() }
                Msg::Found(n, v) => if n == self.st.found_seq && self.mid_is(Face::Find) { self.st.found = v; self.st.find(false); self.dirty() },
                Msg::Indexed => if self.mid_is(Face::Find) { if !self.st.search.text.trim().is_empty() && matches!(self.st.mode, 0 | 3) { self.st.found_seq = busca::ask(&crate::frases::plain(self.st.search.text.trim())) } self.dirty() },
                Msg::Notifs(v) => self.notifs(v),
                Msg::Tray(o) => self.tray_op(o),
                Msg::WinKey => { if self.panel_is(&[P::Launcher]) { self.close_panel(true) } else { let b = self.cursor_bar(); self.open_panel_on(b, P::Launcher) } }
                Msg::Hot(c) => self.hot(c),
                Msg::Busy(b) => { self.st.busy = b; self.dirty() }
                Msg::Windows => unsafe { SetTimer(Some(self.main), T_WIN, 60, None); },
                Msg::Foreground(w) => self.foreground(w),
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
        self.st.active = w;
        self.watch(w);
        // Un clic fuera cierra el panel
        if self.open_panel().is_some() && w != 0 { self.close_panel(false) }
        self.check_full();
        self.dirty();
    }
    /// Se aparta cuando hay un juego o un vídeo a pantalla completa.
    fn check_full(&mut self) { unsafe {
        let f = GetForegroundWindow();
        let mut r = RECT::default();
        let own = self.bars.iter().any(|b| b.hwnd == f) || self.mid.as_ref().is_some_and(|c| c.hwnd == f);
        let c = shell::class(f.0 as isize);
        let ok = !f.is_invalid() && !own && !matches!(c.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "MultitaskingViewFrame" | "Windows.UI.Core.CoreWindow") && GetWindowRect(f, &mut r).is_ok() && !IsZoomed(f).as_bool() | (GetWindowLongPtrW(f, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0);
        #[cfg(debug_assertions)]
        let (ok, r) = if std::env::var("RUSTY_JUEGO").is_ok_and(|p| std::path::Path::new(&p).exists()) { (true, RECT { left: -99999, top: -99999, right: 99999, bottom: 99999 }) } else { (ok, r) };
        for b in &mut self.bars {
            let m = b.mon;
            // Con un panel abierto no se aparta: al cerrarlo se vuelve a mirar
            let full = ok && b.bar.panel.is_none() && r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom;
            let to = if full { 70.0 } else { 0.0 };
            if b.bar.hide.to != to { b.bar.hide.to = to; b.need = true; if !full { let _ = SetWindowPos(b.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } }
        }
    } }

    fn notifs(&mut self, v: Vec<Notif>) {
        let fresh: Vec<Notif> = v.iter().filter(|n| !self.seen.contains(&n.id)).cloned().collect();
        self.seen = v.iter().map(|n| n.id).collect();
        self.st.notifs = v;
        if !std::mem::take(&mut self.first_notifs) { if let Some(n) = fresh.first() {
            let icon = if n.aumid.is_empty() { "campana".into() } else { format!("{}{}", shell::APPS, n.aumid) };
            self.toast_id = n.id;
            if let Some(c) = find_code(&format!("{} {}", n.title, n.body)) { self.toast(ToastKind::Code, &icon, &n.app, &c, "", 20) }
            else if self.st.cfg.popups { self.toast(ToastKind::Notif, &icon, &n.app, &n.title, &n.body, 7) }
        } }
        self.dirty();
    }
    fn toast(&mut self, kind: ToastKind, icon: &str, app: &str, title: &str, body: &str, secs: u64) { self.st.toast = Some(Toast { kind, icon: icon.into(), app: app.into(), title: title.into(), body: body.into(), copied: false, until: Instant::now() + Duration::from_secs(secs) }); self.dirty() }
    fn osd(&mut self, icon: Option<String>, value: f32, muted: bool, bright: bool) { self.st.osd = Osd { icon, value, muted, bright, until: Some(Instant::now() + Duration::from_millis(1500)) }; self.dirty() }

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
            T_WIN => { let _ = KillTimer(Some(self.main), T_WIN); self.refresh_windows(); self.check_full() }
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
        self.ticks = self.ticks.wrapping_add(1);
        if self.lvl_on && self.ticks % 4 == 0 { self.follow() }
        self.beat_sync();
        let n = now();
        let mut ch = n.min != self.st.now.min || n.date != self.st.now.date;
        if n.date != self.st.now.date && self.st.cal_day == self.st.now.date { self.st.cal_day = n.date; self.st.cal_month = Date { d: 1, ..n.date } }
        self.st.now = n;
        if !self.keep { taskbar::hide(false); if self.ticks % 5 == 0 { tray::raise(); self.rebook(); if self.st.cfg.wall.on != 0 { self.wall_sync() } if self.st.cfg.only_ours && taskbar::snap_on() { self.snap() } } }
        let act = self.st.active; self.shots.place(act);
        if self.ticks % 30 == 0 { self.mute.retain(|_, t| t.elapsed().as_secs() < 3) }
        if self.ticks % 3 == 0 { if let Some(a) = &mut self.audio { if a.refresh() { (self.st.vol, self.st.mute) = a.get(); self.st.out_name = a.name.clone(); ch = true } } let k = self.st.tray.len(); self.st.tray.retain(|t| { let ok = unsafe { IsWindow(Some(shell::h(t.hwnd))).as_bool() }; if !ok { tray::forget(t) } ok }); ch |= k != self.st.tray.len(); ch |= self.upd_tick() }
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
        if self.panel_is(&[P::Dash, P::Music, P::Tools]) { ch = true }
        if self.dirty_cfg { self.dirty_cfg = false; save("ajustes.json", &self.st.cfg) }
        if self.dirty_note { self.save_note(); ch = true }
        if self.ticks % 60 == 0 && self.st.toast.as_ref().is_none_or(|t| t.kind != ToastKind::Resume) { self.save_session() }
        self.check_full();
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
        self.st.focus = match p { P::Launcher => { self.st.search.set(""); self.st.results.clear(); Some(Field::Search) } P::Notes if !self.st.notes.is_empty() => Some(Field::Note), P::Calendar => Some(Field::Cal), P::ModoWeb => { self.st.web_at = modos::web_first(&self.st); self.st.web_ed.set(""); self.st.web_at.map(|_| Field::Web) } _ => None };
        self.blink();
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
    /// Lo que se estuviera escribiendo como página de un modo se guarda sin tener que pulsar Intro.
    fn web_done(&mut self) { if modos::web_commit(&mut self.st) { self.dirty_cfg = true } }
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
        // Si se vuelve a un juego a pantalla completa, panel y barra se van juntos sin dibujar nada
        self.check_full();
        let w = &mut self.bars[b];
        if w.bar.hide.to != 0.0 && w.out == Out::No && w.glass.is_none() && w.thumbs.is_empty() && self.melt.is_none() {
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
        if let Some(o) = other { let ord = &mut self.st.cfg.order; let (i, j) = (ord.iter().position(|q| *q == id).unwrap(), ord.iter().position(|q| *q == o).unwrap()); let e = ord.remove(i); ord.insert(j, e); self.dirty_cfg = true; self.dirty() }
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
                match a { A::Seek => { let m = self.st.media.as_ref().map_or(0.0, |m| m.dur); let _ = self.media.send(media::Cmd::Seek(((x - q.x) / q.w).clamp(0.0, 1.0) as f64 * m)); } A::Opacity | A::Hue | A::ZGap | A::ZCut(_) | A::Ink(_) | A::AirAmt | A::BeatAmt | A::WallS(_) => {} A::Edit(_) if self.bars[b].bar.panel.is_some() => {} _ => self.act(b, a, false) }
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
            (_, 1) if self.bars[b].bar.panel.is_none() => self.open_panel_on(b, P::Look),
            _ => {}
        }
    }
    fn slide(&mut self, q: R, a: A, x: f32, y: f32) {
        let mut v = ((x - q.x) / q.w).clamp(0.0, 1.0);
        // En el diseño de esferas se gira alrededor del centro
        if (q.w - q.h).abs() < 1.0 && q.w > 80.0 { let t = ((x - q.cx()).atan2(-(y - q.cy())) / std::f32::consts::TAU + 1.0).fract(); v = (((t + 0.375).fract()) / 0.75).clamp(0.0, 1.0); if (t + 0.375).fract() > 0.875 { v = 0.0 } }
        match a {
            A::Vol => { if let Some(d) = &self.audio { d.set(v) } self.st.vol = v; self.st.mute = v < 0.005 }
            A::Bright => { self.st.sys.bright = Some(v); let _ = self.sys.send(sysinfo::Cmd::Bright(v)); }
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
            if matches!(p, P::Control | P::Music) || p.host() != Isl::Status && w.bar.at(x, y).is_some_and(|h| h.1 == A::Open(P::Control)) { let v = (self.st.vol + delta * 0.02).clamp(0.0, 1.0); if let Some(a) = &self.audio { a.set(v) } return }
            let s = w.bar.i.scroll.entry(p).or_default();
            s.0 = (s.0 - delta * 88.0).clamp(0.0, s.2);
            return;
        }
        if w.bar.peek.v > 0.0 && w.bar.peek.q.has(x, y) { return }
        // Sobre una app: solo su volumen. En cualquier otra parte: el general.
        if let Some((_, A::App(k))) = w.bar.at(x, y) {
            let Some(app) = self.st.apps.get(k) else { return };
            let (exe, icon) = (app.exe.to_lowercase(), app.icon.clone());
            if let Some(v) = self.audio.as_ref().and_then(|a| a.app(delta * 0.02, |p| !exe.is_empty() && shell::pid_exe(p).to_lowercase() == exe)) { self.osd(Some(icon), v, false, false) }
            return;
        }
        let v = (self.st.vol + delta * 0.02).clamp(0.0, 1.0);
        if let Some(a) = &self.audio { a.set(v) }
        self.st.vol = v;
        self.osd(None, v, false, false);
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
        let e = self.st.edit(f);
        let old = e.text.len();
        match vk {
            VK_UP | VK_DOWN if f == Field::Note => if let Some((w, s, we)) = line {
                let (_, cx, cy, lh) = g.edit(&Edit { anchor: e.caret, ..e.clone() }, 0.0, -90000.0, w, s, we, true, false, false, WHITE, WHITE);
                let t = g.hit(&e.text, cx, cy + if vk == VK_UP { -lh / 2.0 } else { lh * 1.5 }, w, s, we, true);
                e.mv(t, shift)
            },
            VK_RETURN => match f { Field::Note => e.insert("\n"), Field::Todo => { self.act(b, A::TodoAdd, false); return true } Field::Cal => { self.act(b, A::EvAdd, false); return true } Field::Zone => { self.act(b, A::ZSave, false); return true } Field::Modo => { self.act(b, A::Back, false); return true } Field::Web => { self.act(b, A::WebOk, false); return true } _ => {} },
            _ => if !write(e, vk, ctrl, shift, f == Field::Note) { return false },
        }
        if e.text.len() != old || matches!(vk.0 as u8, b'V' | b'X') { self.changed(f) }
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
            A::None | A::Install | A::Vol | A::Bright | A::Seek | A::Opacity | A::Hue | A::ZGap | A::ZCut(_) | A::Ink(_) | A::AirAmt | A::BeatAmt | A::WallS(_) | A::Zone(..) => {}
            A::Island(_) => {}
            A::Open(p) => if self.panel_is(&[p]) { self.close_panel(true) } else { if p == P::Calendar { self.st.cal_day = self.st.now.date; self.st.cal_month = Date { d: 1, ..self.st.now.date } } self.open_panel_on(b, p) },
            A::Edit(Field::Search) => self.open_panel_on(b, P::Launcher),
            A::Edit(_) => {}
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
            A::ToastGo => { let n = self.st.notifs.iter().find(|n| n.id == self.toast_id).cloned(); self.st.toast = None; if let Some(n) = n { self.open_app(&n.aumid); self.act(b, A::NotifX(n.id), false) } }
            A::ToastX => self.st.toast = None,
            A::UpdLook => self.upd_look(true),
            A::UpdAuto => { self.st.cfg.updates ^= true; self.dirty_cfg = true }
            A::UpdGo => if let Some(l) = self.st.upd.rel.clone().filter(|_| !self.st.upd.busy()) { self.st.toast = None; self.st.upd.step = Step::Down(0.0); actualiza::fetch(l); if !self.panel_is(&[P::Update]) { self.open_panel_on(b, P::Update) } }
            A::ToastCopy => if let Some(t) = &mut self.st.toast { porta::copy(&t.title, true); t.copied = true; t.until = Instant::now() + Duration::from_secs(2) },
            A::ResumeYes => { self.st.toast = None; let s = std::mem::take(&mut self.prev_session); shell::restore(s, vec![]) }
            A::ResumeNo => self.st.toast = None,
            A::Note(k) => { if self.dirty_note { self.save_note() } if let Some(n) = self.st.notes.get(k) { let t = n.text.clone(); self.st.note_i = k; self.st.note_ed.set(&t); self.st.focus = Some(Field::Note); self.blink() } }
            A::NoteNew => {
                if self.dirty_note { self.save_note() }
                let n = self.st.now;
                let base = format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", n.date.y, n.date.m, n.date.d, n.h, n.min, n.s);
                let mut path = dir().join("notas").join(format!("{base}.txt"));
                let mut k = 2; while path.exists() || self.st.notes.iter().any(|n| n.path == path) { path = dir().join("notas").join(format!("{base} {k}.txt")); k += 1 }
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
            A::Design(d) => { self.st.cfg.design = (self.st.cfg.design as i8 + d).rem_euclid(3) as u8; cfg(self) }
            A::Popups => { self.st.cfg.popups ^= true; cfg(self) }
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
            A::ModoEdit(k) => if let Some(m) = self.st.cfg.modos.get(k) { let n = m.name.clone(); self.st.med = Some(k); self.st.modo_ed.set(&n); goxlr::send(goxlr::Cmd::Peek); self.open_panel_on(b, P::ModoEdit) },
            A::ModoNew => if self.st.cfg.modos.len() < modos::MAX {
                let k = self.st.cfg.modos.len();
                self.st.cfg.modos.push(modos::Modo { name: format!("Modo {}", k + 1), icon: 7, ..Default::default() });
                cfg(self); self.act(b, A::ModoEdit(k), false); self.st.modo_ed.anchor = 0; self.st.focus = Some(Field::Modo); self.blink()
            },
            A::ModoDel => if let Some(k) = self.st.med.take().filter(|k| *k < self.st.cfg.modos.len()) {
                if self.st.cfg.modo == Some(k) { self.modo(None) }
                self.st.cfg.modos.remove(k);
                self.st.cfg.modo = self.st.cfg.modo.map(|m| if m > k { m - 1 } else { m });
                if self.st.cfg.modo_last > k { self.st.cfg.modo_last -= 1 }
                cfg(self); self.open_panel_on(b, P::Modos)
            },
            A::ModoIcon(i) => if let Some(m) = self.st.med.and_then(|k| self.st.cfg.modos.get_mut(k)) { m.icon = i; cfg(self) },
            A::ModoApps(on) => { let mut v = if on { shell::capture(&self.st.apps) } else { vec![] }; for p in &mut v { if !modos::browser(p) { p.title.clear() } } if let Some(m) = self.st.med.and_then(|k| self.st.cfg.modos.get_mut(k)) { modos::keep_pages(&m.apps, &mut v); m.apps = v; cfg(self) } }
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
        if hook::ARROWS.load(Relaxed) { taskbar::native_snap(None) }
        if !self.keep || std::env::var("RUSTY_SNAP").is_ok() { taskbar::native_anim(None) }
        self.mid = None; self.shots.stop(); self.fxs.clear(); self.spare = None; self.trail = None; self.wall = None;
        if self.dirty_cfg { save("ajustes.json", &self.st.cfg) }
        if self.dirty_note { self.save_note() }
        self.save_session();
        let book = self.books();
        for b in self.bars.drain(..) { if book { taskbar::release(b.hwnd) } unsafe { let _ = DestroyWindow(b.hwnd); } }
    }
}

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
    fn mid_is(&self, f: Face) -> bool { self.mid.as_ref().is_some_and(|c| c.face == f) }
    /// ¿Se cierra al irse el teclado a otra ventana? En las pruebas sin foco, no.
    fn mid_focus(&self) -> bool { self.mid.is_some() && !(cfg!(debug_assertions) && std::env::var("RUSTY_LATERAL").is_ok() && std::env::var("RUSTY_FOCO").is_err()) }
    fn mid_toggle(&mut self, f: Face) { if self.mid_is(f) { self.mid_close(true) } else { self.mid_open(f) } }
    fn mid_open(&mut self, face: Face) {
        let was = self.mid.is_some() || self.open_panel().is_some();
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
        self.mid_close(!matches!(o, Orden::Bloquear | Orden::Suspender));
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
            Orden::Modo(k) => self.act(0, A::Modo(k), false),
            Orden::SinModo => self.modo(None),
            Orden::Actualizar => { let b = self.cursor_bar(); self.open_panel_on(b, P::Update); self.upd_look(true) }
            Orden::Tarea(t) => { say(self, "o_todo", &t, "Está en tus tareas"); self.st.cfg.todos.insert(0, Todo { text: t, done: false }); self.dirty_cfg = true }
            Orden::Evento(t) => { let (_, n, d) = Orden::Evento(t.clone()).show(&self.st); self.st.cal_ed.set(&t); self.act(0, A::EvAdd, false); say(self, "campana", &n, &d) }
        }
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
