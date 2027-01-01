//! Las islas de la barra: medidas, transición y píldoras. Los paneles están en `panels.rs`.
use crate::gfx::*;
use crate::icons as ic;
use crate::panels;
use crate::state::*;
use crate::zones::Zone;
use std::collections::HashMap;
use std::time::Instant;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

pub const BAR: f32 = 40.0;
pub const MARGIN: f32 = 8.0;
pub const GAP: f32 = 8.0;
/// Segundos que hay que mantener pulsada una app para poder moverla.
pub const HOLD: f32 = 3.0;
/// Donde empieza la primera app dentro de su isla.
pub const APPS_X: f32 = 6.0 + 36.0 * 3.0 + 13.0;
pub const INK: Col = Col::hex(0x0A0A0D);
pub const DIM: Col = Col::hex(0x9C9CA5);
pub const ORANGE: Col = Col::hex(0xFF9F0A);
pub const GREEN: Col = Col::hex(0x30D158);
pub const RED: Col = Col::hex(0xFF5B52);
pub const ACCENTS: [Col; 8] = [Col::hex(0x4CC2FF), Col::hex(0x3DDC97), Col::hex(0xC6F135), Col::hex(0xFFD21F), Col::hex(0xFF8F7A), Col::hex(0xB79CFF), Col::hex(0xFF9F0A), Col::hex(0xF2F2F5)];
/// Fondos de la barra: todos lo bastante oscuros para que el texto blanco se lea.
pub const TONES: [(&str, Col); 8] = [("Tinta", INK), ("Grafito", Col::hex(0x24262C)), ("Medianoche", Col::hex(0x0C1A3E)), ("Ciruela", Col::hex(0x2B1240)), ("Vino", Col::hex(0x3D0F20)), ("Bosque", Col::hex(0x0B3125)), ("Océano", Col::hex(0x063B47)), ("Cacao", Col::hex(0x38210F))];
pub const EDGES: [&str; 6] = ["Ninguno", "Neón", "Arcoíris", "Aurora", "Retro", "Línea"];
pub fn hue(h: f32, s: f32, v: f32) -> Col { let f = |n: f32| { let k = (n + h.rem_euclid(1.0) * 6.0) % 6.0; v - v * s * k.min(4.0 - k).clamp(0.0, 1.0) }; Col(f(5.0), f(3.0), f(1.0), 1.0) }
pub fn tone(c: &Cfg) -> Col { TONES.get(c.tone as usize).map_or_else(|| hue(c.hue, 0.78, 0.30), |t| t.1) }
/// Color con el que brilla la transición: el del fondo nuevo si tiene color propio; si no, el de acento.
pub fn spark(c: &Cfg, old: &Look) -> Col {
    let t = tone(c);
    let (hi, lo) = (t.0.max(t.1).max(t.2), t.0.min(t.1).min(t.2));
    if c.accent == old.accent && hi - lo > 0.10 { let k = |v: f32| ((v - lo) / (hi - lo)).powf(0.8); Col(k(t.0), k(t.1), k(t.2), 1.0).mix(WHITE, 0.14) } else { ACCENTS[c.accent as usize % 8] }
}
fn clock() -> f32 { (unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } % 3_600_000) as f32 / 1000.0 }
/// Reloj que avanza a la velocidad elegida: cambiarla no hace saltar la animación.
fn phase(k: usize, rate: f32) -> f32 {
    thread_local!(static T: std::cell::RefCell<[(f32, f32); 2]> = const { std::cell::RefCell::new([(0.0, 0.0); 2]) });
    let now = clock();
    T.with(|t| { let t = &mut t.borrow_mut()[k]; t.1 += (now - t.0).clamp(0.0, 0.2) * rate; t.0 = now; t.1 })
}
/// ¿La barra tiene algo que se mueve solo?
pub fn lively(c: &Cfg) -> bool { (matches!(c.edge, 2 | 3) && c.anim != 2) || c.air != 0 }
/// ¿Necesita la barra un plano de atrás? También mientras espera a que suene música.
pub fn backed(c: &Cfg) -> bool { lively(c) || c.beat != 0 }
pub fn accent(c: &Cfg) -> Col { ACCENTS[c.accent as usize % 8] }
/// Fondo común de islas y miniaturas: sombra, color, cristal, efecto de reposo y borde.
pub fn base(g: &Gfx, c: &Cfg, q: R, rad: f32) {
    // Sombra corta para despegarla del fondo (con cristal se vería a través)
    if !c.glass { for s in 1..4 { g.rect(r(q.x - s as f32, q.y - s as f32 + 1.5, q.w + 2.0 * s as f32, q.h + 2.0 * s as f32), rad + s as f32, Col(0.0, 0.0, 0.0, 0.06)) } }
    let acc = accent(c);
    let a = if c.glass { ((c.opacity - 0.5) * 1.1 + 0.24).clamp(0.20, 0.80) } else { c.opacity.max(0.35) };
    g.rect(q, rad, tone(c).a(a));
    if c.glass { g.grad(q, rad, (0.0, q.y), (0.0, q.y + q.h.min(120.0)), &[(0.0, wa(0.13)), (0.45, wa(0.045)), (1.0, wa(0.015))]) }
    let f = &c.frame;
    let (ink, z) = (f.col(acc), f.wide());
    let t = if c.anim == 2 { 0.0 } else { phase(0, f.rate()) };
    // Con color propio, los bordes de varios colores toman su saturación, su brillo y su tono
    let tint = |h: f32, s: f32, v: f32| if f.own { hue(h, f.s, f.v) } else { hue(h, s, v) };
    if c.edge == 3 {
        let w = |k: f32| 0.5 + 0.5 * (t * 0.55 + k * 2.1).sin();
        let h0 = if f.own { f.h - 0.12 } else { 0.45 };
        let v = f.a;
        g.grad(q, rad, (q.x, q.y), (q.x + q.w, q.y + q.h * 0.6), &[(0.0, tint(h0 + 0.10 * w(0.0), 0.8, 0.95).a((0.12 + 0.24 * w(1.0)) * v)), (0.25 + 0.5 * w(2.0), tint(h0 + 0.17 + 0.12 * w(1.5), 0.75, 1.0).a((0.08 + 0.18 * w(0.4)) * v)), (1.0, tint(h0 + 0.33 + 0.10 * w(2.6), 0.7, 1.0).a((0.12 + 0.24 * w(3.0)) * v))]);
    }
    if c.edge == 4 {
        let mut y = q.y + 2.0;
        while y < q.y + q.h - 1.0 { let d = (q.y + rad - y).max(y - (q.y + q.h - rad)).max(0.0); let x = rad - (rad * rad - d * d).max(0.0).sqrt(); g.rect(r(q.x + x, y, q.w - 2.0 * x, 1.0), 0.0, Col(0.0, 0.0, 0.0, 0.22)); y += 3.0 }
        g.grad(q, rad, (0.0, q.y), (0.0, q.y + q.h), &[(0.0, ink.dim(0.16)), (0.5, ink.dim(0.0)), (1.0, ink.dim(0.10))]);
    }
    if c.air != 0 { crate::ambient::draw(g, c, q, rad, acc, phase(1, c.airink.rate())) }
    if c.beat != 0 { crate::musica::draw(g, c, q, rad, acc) }
    match c.edge {
        1 | 4 => { let s = 2.0 * z; for k in 0..3 { let i = s * 0.5 + k as f32 * 1.6 * z; g.stroke(q.inset(i), (rad - i).max(1.0), s, ink.dim([0.75, 0.26, 0.10][k])) } }
        2 => { let s: Vec<(f32, Col)> = (0..7).map(|k| (k as f32 / 6.0, tint(k as f32 / 6.0 - t * 0.16, 0.72, 1.0).a(f.a))).collect(); g.grad_stroke(q.inset(z), (rad - z).max(1.0), 2.0 * z, (q.x, q.y), (q.x + q.w, q.y + q.h), &s) }
        5 => { let s = 1.4 * z; g.stroke(q.inset(s / 2.0), (rad - s / 2.0).max(1.0), s, ink.dim(0.9)) }
        _ if c.glass => g.grad_stroke(q.inset(0.6), rad - 0.6, 1.2, (0.0, q.y), (0.0, q.y + q.h), &[(0.0, wa(0.42)), (0.5, wa(0.10)), (1.0, wa(0.20))]),
        _ => g.stroke(q.inset(0.5), rad - 0.5, 1.0, wa(0.065)),
    }
}
pub const CARD: f32 = 0.075;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum P { Launcher, AppMenu, Dash, Music, Tools, Calc, Notes, Spaces, Zones, ZoneEdit, Goxlr, Modos, ModoEdit, ModoWeb, ModoAuto, Control, Look, Ink, InkW, Walls, Update, Tray, Notifs, Calendar, Call, CallLink, Encargos, Ajustes, AjBarra, AjVentanas, AjTeclas, AjClaude, AjIa }
impl P {
    pub fn host(self) -> Isl {
        match self {
            P::Launcher | P::AppMenu => Isl::Apps,
            P::Dash | P::Music | P::Tools | P::Calc | P::Notes | P::Spaces | P::Zones | P::ZoneEdit | P::Goxlr | P::Modos | P::ModoEdit | P::ModoWeb | P::ModoAuto => Isl::Hub,
            P::Control | P::Look | P::Ink | P::InkW | P::Walls | P::Update | P::Tray | P::Ajustes | P::AjBarra | P::AjVentanas | P::AjTeclas | P::AjClaude | P::AjIa => Isl::Status,
            P::Notifs | P::Calendar => Isl::Clock,
            P::Call | P::CallLink => Isl::Call,
            P::Encargos => Isl::Enc,
        }
    }
    pub fn parent(self) -> Option<P> {
        match self { P::Music | P::Tools | P::Modos => Some(P::Dash), P::ModoEdit => Some(P::Modos), P::ModoWeb | P::ModoAuto => Some(P::ModoEdit), P::Calc | P::Notes | P::Spaces | P::Zones | P::Goxlr => Some(P::Tools), P::ZoneEdit => Some(P::Zones), P::Ajustes => Some(P::Control), P::Look | P::Walls | P::Update | P::AjBarra | P::AjVentanas | P::AjTeclas | P::AjClaude => Some(P::Ajustes), P::AjIa => Some(P::AjClaude), P::Ink => Some(P::Look), P::InkW => Some(P::Walls), P::Calendar => Some(P::Notifs), P::CallLink => Some(P::Call), _ => None }
    }
    pub const ALL: [P; 33] = [P::Launcher, P::AppMenu, P::Dash, P::Music, P::Tools, P::Calc, P::Notes, P::Spaces, P::Zones, P::ZoneEdit, P::Goxlr, P::Modos, P::ModoEdit, P::ModoWeb, P::ModoAuto, P::Control, P::Look, P::Ink, P::InkW, P::Walls, P::Update, P::Tray, P::Notifs, P::Calendar, P::Call, P::CallLink, P::Encargos, P::Ajustes, P::AjBarra, P::AjVentanas, P::AjTeclas, P::AjClaude, P::AjIa];
}

/// Todo lo que se puede pulsar.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum A {
    None, Open(P), Back, Island(Isl), App(usize), TaskView, Prev, Play, Next, Shuffle, Repeat,
    Vol, Bright, Seek, Opacity, Mute, Wifi, Bt, Net, Tile(u8), TimerGo, TimerReset, TimerAdj(i32),
    Todo(usize), TodoDel(usize), TodoAdd, Edit(Field), Day(Date), Month(i32), EvTick(u64), EvDel(u64), EvAdd,
    Key(char), Tape(usize), Res(usize), All(usize), Ask(u8), Yes, No, Win(isize), WinX(isize), PinIt, NewWin, CloseAll,
    NotifClear, NotifX(u32), NotifGo(usize), ToastCopy, ToastX, ToastGo, ResumeYes, ResumeNo, Note(usize), NoteNew, NoteDel,
    TrayI(usize), Accent(u8), Anim(u8), Top(bool), Design(i8), DesignAt(u8), DesignAll, LookOf(u8), AltTab(u8), Disk(char), Popups, WinKey, WinPanels, Monitors, Autostart, Quit, Space(usize), SpaceSave, SpaceDel(usize), Settings,
    Layout(usize), LayoutEdit(usize), LayoutNew, LayoutDel(usize), ZSplit(usize, bool), ZDel(usize), ZCut(usize), ZSave, ZGap, ZAlways, Screen(u8), Install, OnlyOurs, Tone(u8), Hue, Glass(bool), Edge(u8), FxStep(u8, i8), FxAll(u8), FxTry(u8), Melt(u8), Undo,
    /// Editor de color: abrir uno, seguir al acento, muestra y sus deslizadores. Efecto de reposo. Fondos.
    InkOpen(u8), InkOwn, InkSw(u8), Ink(u8), Air(u8), AirAmt, Beat(u8), BeatAmt, BeatArt(bool), Wall(u8), WallPal(u8), WallS(u8), WallPick, WallFps(u8), WallFine(bool), WallReset, Mosaic, Zone(u8, u8), TileApp(usize),
    /// Ventana del centro: abrir un resultado, sección, cerrar y pasar a la chuleta.
    Go(usize), Mode(u8), MidX, Keys,
    /// GoXLR: unir o separar una entrada y una salida, y guardarlo en su perfil.
    Route(u8, u8), RouteSave,
    /// Modos: poner o quitar uno, editarlo, crear, borrar, icono, apps (guardar las de ahora o ninguna) y opción de una fila.
    Modo(usize), ModoList, ModoEdit(usize), ModoNew, ModoDel, ModoIcon(u8), ModoApps(bool), ModoSet(u8, i8), /** Cuándo se pone solo. */ Auto(u8, i8),
    /// Páginas de una ventana de navegador: escribir una (ventana, puesto), darla por buena y quitarla.
    WebEdit(u8, u8), WebOk, WebDel(u8, u8),
    /// Menú del clic derecho en un buscador: hacer una fila y cerrarlo.
    Ctx(u8), CtxX,
    /// Portapapeles: fijar, borrar, vaciar lo no fijado y guardar o no lo que se copia.
    ClipPin(u64), ClipDel(u64), ClipWipe, Clips,
    /// Versión nueva: buscarla, descargarla e instalarla, y si se busca sola cada día.
    UpdLook, UpdNow, UpdGo, UpdAuto,
    /// Llamada: micro, oír, ir a Discord, colgar, volumen de todo y de cada persona, y conectar con Discord.
    CallMic, CallDeaf, CallSee, CallHang, CallAll, CallVol(u8), CallHush(u8), CallLink, CallUnlink, CallSite, /** Entrar en un canal, pedir permiso para el chat y enviar lo escrito. */ CallGo(u8), CallChat, CallSay, Voice,
    /// Claude: activarlo, pararlo (o quitar lo que ha contestado) y contestar a su pregunta.
    Ia, IaFree, /** Cuánto pregunta: 0 lo delicado, 1 turbo, 2 nada. */ IaPide(u8), IaModel(u8), IaVivo(u8), IaAyuda, IaLaya, /** Aprender al corregir: 0 no, 1 sí, 2 olvidarlo todo. */ IaAprende(u8), /** Preparar la IA: todo, un paso, o parar. */ PrepAll, PrepGo(u8), PrepStop, IaStop, IaOpt(u8),
    /// De quién son los modelos (Claude u Ollama), y lo de Ollama: uno de los sugeridos, probarlo, olvidar la clave y dónde se crea.
    IaFuente(u8), OlSug(u8), OlTest, OlForget, OlSite,
    /// Volumen de quien pone la música, y esquina de la burbuja.
    MusVol, Bub(u8), /** Encargos: abrir su nota, y pararlo o quitarlo. */ EncGo(u8), EncX(u8),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum V { Pill, Osd, Toast, Busy, Zones, Voz, Ia, Panel(P) }

pub struct IslUi { pub id: Isl, pub x: Spring, pub w: Spring, pub h: Spring, pub view: V, pub prev: Option<V>, pub t: f32, pub shown: bool, pub reg: R, fresh: bool }

#[derive(Default)]
pub struct Assets { pub icons: HashMap<String, Option<ID2D1Bitmap1>>, pub art: Option<ID2D1Bitmap1>, pub want: std::cell::RefCell<Vec<String>>, pub walls: Vec<Option<ID2D1Bitmap1>> }

pub struct FieldBox { pub f: Field, pub q: R, pub x: f32, pub y: f32, pub w: f32, pub size: f32, pub weight: i32, pub multi: bool }

/// Interacción de una barra: zonas pulsables del último fotograma y animaciones de hover.
#[derive(Default)]
pub struct Inter { pub hits: Vec<(R, A)>, pub hover: HashMap<A, f32>, pub mouse: (f32, f32), pub fields: Vec<FieldBox>, pub scroll: HashMap<P, (f32, f32, f32)>, pub dt: f32, pub anim: bool, pub blink: bool, pub maxa: usize, /** Claude y la voz: fuerza, avance y color de la onda, y lo que se han corrido las palabras. */ pub amp: f32, pub turn: f32, pub tint: Option<Col>, pub run: f32, pub tip: Option<(String, f32)>, pub peek: Option<(usize, f32)>, pub canvas: R, /** Por dónde va el carrusel de diseños. */ pub slide: f32,
    /// App que se mantiene pulsada, y desde cuándo; app levantada y dónde está su centro; huecos mientras se recolocan.
    pub hold: Option<(String, Instant)>, pub lift: Option<(String, f32)>, pub slots: HashMap<String, Spring> }

/// Miniaturas de las ventanas de una app, al pasar por su icono.
#[derive(Default)]
pub struct Peek { pub key: String, x: f32, pub v: f32, pub q: R, away: Option<Instant> }

pub struct Bar {
    pub w: f32, pub h: f32, pub isl: Vec<IslUi>, pub panel: Option<P>, pub i: Inter, pub hide: Spring, /** Lo mismo que `hide`, pero de la isla del centro: con algo a pantalla completa sale ella sola si tiene algo que decir. */ pub only: Spring, pub drag: Option<(Isl, f32)>, pub last: Option<Instant>,
    tip: (String, f32, f32), tip_at: Option<Instant>, pub region: Vec<R>, pub panes: Vec<(R, f32, f32)>,
    /// Se está arrastrando una ventana hacia la barra.
    pub zones: bool,
    /// El fondo de las islas se dibuja aparte, en el plano de atrás.
    pub split: bool,
    /// El próximo dibujo llega de golpe al reposo.
    pub snap: bool,
    pub peek: Peek, peek_at: Option<Instant>, pub thumbs: Vec<(isize, R, f32)>,
}

pub struct Ui<'a> { pub g: &'a Gfx, pub st: &'a State, pub a: &'a Assets, pub i: &'a mut Inter, pub ox: f32, pub oy: f32, pub live: bool, pub acc: Col, pub clip: Option<R>, /** Diseño con el que se pintan sus piezas: ver `panels::DESIGNS`. */ pub d: u8 }

impl<'a> Ui<'a> {
    /// Color de una pieza grande en los diseños de bloques. Depende de su forma y su columna, no de su altura: al desplazar una lista no cambia.
    fn block(&self, q: R) -> Option<Col> {
        if q.h < 54.0 || q.w < 100.0 { return None }
        let k = ((q.x / 60.0).round() as usize + (q.h / 23.0) as usize) % 4;
        let [h, s, _] = crate::walls::hsv_of(self.acc);
        let c = |d: f32, s: f32, v: f32| hue((h + d).rem_euclid(1.0), s, v);
        Some(if self.d == 5 { [c(0.0, (s * 1.1).min(0.85), 0.46), c(0.5, 0.10, 0.30), c(0.42, 0.55 * s, 0.40), c(0.08, 0.75 * s, 0.40)][k] } else { [c(0.0, 0.70 * s, 0.42), c(0.10, 0.52 * s, 0.38), c(-0.10, 0.50 * s, 0.36), c(0.0, 0.14, 0.28)][k] })
    }
    /// Fondo de una tarjeta o de un botón según el diseño. `a`: lo claro que es.
    pub fn plate(&self, q: R, rad: f32, a: f32) {
        let (g, lift) = (self.g, (a - CARD).max(0.0));
        match self.d {
            1 => { let rad = rad * 1.2; g.rect(q, rad, wa(a * 0.45)); g.grad(q, rad, (q.x, q.y), (q.x + q.w * 0.8, q.y + q.h), &[(0.0, self.acc.a(0.17 + lift)), (1.0, self.acc.a(0.03 + lift * 0.6))]); g.stroke(q.inset(0.5), rad - 0.5, 1.0, self.acc.a(0.20 + lift)) }
            2 => { if lift > 0.0 { g.rect(q, 8.0, wa(lift)) } if q.w > 60.0 { g.rect(r(q.x + 4.0, q.y + q.h - 0.5, q.w - 8.0, 1.0), 0.0, wa(0.16)) } }
            3 => match self.block(q) { Some(c) => g.rect(q, rad * 1.45, c.mix(WHITE, lift)), None => g.rect(q, rad * 1.45, wa(a * 1.3)) },
            4 => { g.rect(q, rad.min(6.0), wa(a * 0.5)); g.stroke(q.inset(0.5), rad.min(5.5), 1.0, wa(0.13 + lift)) }
            5 => match self.block(q) { Some(c) => g.rect(q, 3.0, c.mix(WHITE, lift)), None => g.rect(q, 3.0, wa(a * 1.5)) },
            _ => g.rect(q, rad, wa(a)),
        }
    }
    pub fn hit(&mut self, q: R, a: A) -> f32 {
        if !self.live { return 0.0 }
        let mut z = q.off(self.ox, self.oy);
        if let Some(c) = self.clip {
            let (x2, y2) = ((z.x + z.w).min(c.x + c.w), (z.y + z.h).min(c.y + c.h));
            z.x = z.x.max(c.x); z.y = z.y.max(c.y); z.w = x2 - z.x; z.h = y2 - z.y;
            if z.w <= 0.0 || z.h <= 0.0 { return 0.0 }
        }
        self.i.hits.push((z, a));
        let on = z.has(self.i.mouse.0, self.i.mouse.1);
        let v = self.i.hover.entry(a).or_insert(0.0);
        let to = on as u8 as f32;
        if (*v - to).abs() < 0.01 { *v = to } else { *v += (to - *v) * (1.0 - (-self.i.dt * 20.0).exp()); self.i.anim = true }
        *v
    }
    pub fn card(&self, q: R) { self.plate(q, 18.0, CARD) }
    /// Botón de fondo gris que se aclara al pasar por encima.
    pub fn btn(&mut self, q: R, rad: f32, base: f32, a: A) -> f32 { let h = self.hit(q, a); if self.d == 0 { self.g.rect(q, rad, wa(base + 0.07 * h)) } else { self.plate(q, rad, base + 0.07 * h) } h }
    pub fn label_btn(&mut self, q: R, s: &str, a: A) { self.btn(q, q.h / 2.0, 0.09, a); self.g.text(s, q, 13.0, 600, WHITE, 1) }
    pub fn round_btn(&mut self, cx: f32, cy: f32, rad: f32, icon: &'static [&'static str], a: A) {
        self.btn(r(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, 0.09, a);
        self.g.icon(icon, cx, cy, rad * 0.95, WHITE);
    }
    pub fn ghost(&mut self, cx: f32, cy: f32, size: f32, icon: &'static [&'static str], c: Col, a: A) {
        let k = size * 0.95;
        let h = self.hit(r(cx - k, cy - k, k * 2.0, k * 2.0), a);
        if h > 0.0 { self.g.rect(r(cx - k, cy - k, k * 2.0, k * 2.0), k * 0.6, wa(0.10 * h)) }
        self.g.icon(icon, cx, cy, size, c.mix(WHITE, h));
    }
    pub fn head(&mut self, title: &str) {
        self.ghost(26.0, 28.0, 18.0, ic::CHEVRON_LEFT, WHITE, A::Back);
        self.g.text(title, r(50.0, 14.0, 300.0, 28.0), 16.0, 600, WHITE, 0);
    }
    pub fn app_icon(&self, key: &str, cx: f32, cy: f32, size: f32) {
        let q = r(cx - size / 2.0, cy - size / 2.0, size, size);
        let own: Option<(&'static [&'static str], Col)> = match key { "calc" => Some((ic::CALCULATOR, WHITE)), "web" => Some((ic::GLOBE, WHITE)), "ajustes" => Some((ic::SETTINGS, WHITE)), "reloj" => Some((ic::TIMER, ORANGE)), "campana" => Some((ic::BELL, self.acc)), "archivo" => Some((ic::FILE_TEXT, WHITE)), "" => Some((ic::APP_WINDOW, DIM)),
            "o_power" => Some((ic::POWER, RED)), "o_again" => Some((ic::REFRESH_CW, ORANGE)), "o_x" => Some((ic::X, WHITE)), "o_grid" => Some((ic::LAYOUT_PANEL_TOP, WHITE)), "o_open" => Some((ic::APP_WINDOW, WHITE)), "o_mic" => Some((ic::MIC, WHITE)), "o_ia" => Some((ic::SPARKLES, self.acc)), "o_ojo" => Some((ic::EYE, WHITE)), "o_orden" => Some((ic::TERMINAL, WHITE)), "o_dedo" => Some((ic::POINTER, WHITE)), "o_tecla" => Some((ic::TECLADO, WHITE)), "o_nota" => Some((ic::NOTA, GREEN)), "o_call" => Some((ic::PHONE, GREEN)), "o_down" => Some((ic::ARROW_DOWN, GREEN)), "o_moon" => Some((ic::MOON, WHITE)), "o_lock" => Some((ic::LOCK, WHITE)), "o_leaf" => Some((ic::LEAF, GREEN)), "o_vol" => Some((ic::VOLUME_2, WHITE)), "o_mute" => Some((ic::VOLUME_X, WHITE)), "o_todo" => Some((ic::LIST_CHECKS, GREEN)), "o_nota2" => Some((ic::STICKY_NOTE, ORANGE)), "c_text" => Some((ic::FILE_TEXT, WHITE)), "c_link" => Some((ic::LINK, self.acc)), "c_image" => Some((ic::IMAGE, WHITE)), _ => None };
        let own = own.or_else(|| Some((crate::modos::ICONS[key.strip_prefix("modo")?.parse::<usize>().ok()? % 8], WHITE)));
        if let Some((i, c)) = own { self.g.rect(q, size * 0.28, wa(0.10)); return self.g.icon(i, cx, cy, size * 0.55, c) }
        match self.a.icons.get(key) {
            Some(Some(b)) => self.g.image(b, q, 0.0, 1.0),
            Some(None) => { self.g.rect(q, size * 0.28, wa(0.10)); self.g.icon(ic::APP_WINDOW, cx, cy, size * 0.6, DIM) }
            None => { self.a.want.borrow_mut().push(key.to_string()); self.g.rect(q, size * 0.28, wa(0.06)) }
        }
    }
    /// Foto redonda de alguien de Discord. Mientras no está, `false`.
    pub fn photo(&self, pic: &str, cx: f32, cy: f32, d: f32) -> bool {
        if pic.is_empty() { return false }
        let k = format!("{}{pic}", crate::discord::PIC);
        match self.a.icons.get(&k) {
            Some(Some(b)) => { self.g.image(b, r(cx - d / 2.0, cy - d / 2.0, d, d), d / 2.0, 1.0); true }
            Some(None) => false,
            None => { self.a.want.borrow_mut().push(k); false }
        }
    }
    pub fn art(&self, q: R, rad: f32) {
        match &self.a.art { Some(b) => self.g.image(b, q, rad, 1.0), None => { self.g.rect(q, rad, self.art_col().mix(WHITE, 0.12)); self.g.icon(ic::LIST_MUSIC, q.cx(), q.cy(), q.w.min(q.h) * 0.45, wa(0.8)) } }
    }
    pub fn art_col(&self) -> Col { let c = self.st.art_col; Col(c[0], c[1], c[2], 1.0) }
    /// Versión viva del color de la carátula, legible sobre negro.
    pub fn art_hi(&self) -> Col { let c = self.art_col(); let m = c.0.max(c.1).max(c.2).max(0.05); let k = 1.0 / m; Col(c.0 * k, c.1 * k, c.2 * k, 1.0).mix(WHITE, 0.12) }
    pub fn play(&self, cx: f32, cy: f32, s: f32, c: Col) {
        if self.st.media.as_ref().is_some_and(|m| m.playing) {
            for k in [-1.0, 1.0] { self.g.rect(r(cx + k * s * 0.27 - s * 0.13, cy - s * 0.42, s * 0.26, s * 0.84), s * 0.09, c) }
        } else { self.g.poly(&[(cx - s * 0.26, cy - s * 0.38), (cx + s * 0.40, cy), (cx - s * 0.26, cy + s * 0.38)], c) }
    }
    pub fn skip(&self, cx: f32, cy: f32, s: f32, dir: f32, c: Col) {
        for k in [-0.46, 0.06] { let x = cx + dir * k * s; self.g.poly(&[(x, cy - s * 0.28), (x + dir * s * 0.42, cy), (x, cy + s * 0.28)], c) }
    }
    pub fn bars(&self, x: f32, cy: f32, c: Col) { for (k, v) in self.st.levels.iter().enumerate() { let h = 3.0 + v.clamp(0.0, 1.0) * 13.0; self.g.rect(r(x + k as f32 * 5.0, cy - h / 2.0, 3.0, h), 1.5, c) } }
    pub fn thin_slider(&mut self, q: R, v: f32, c: Col, a: A) {
        let h = self.hit(r(q.x, q.cy() - 10.0, q.w, 20.0), a);
        let t = q.h + 2.0 * h;
        self.g.rect(r(q.x, q.cy() - t / 2.0, q.w, t), t / 2.0, wa(0.22));
        self.g.rect(r(q.x, q.cy() - t / 2.0, (q.w * v.clamp(0.0, 1.0)).max(t), t), t / 2.0, c);
    }
    pub fn field(&mut self, q: R, f: Field, hint: &str, size: f32, weight: i32) {
        let multi = f == Field::Note;
        let on = self.st.focus == Some(f) && self.live;
        let e = self.st.edit_ref(f);
        // Lo secreto se escribe con puntos
        let dots;
        let e = if matches!(f, Field::Sec | Field::OlKey) { let k = |n: usize| e.text[..n].chars().count() * 3; dots = Edit::plain("•".repeat(e.text.chars().count()), k(e.caret), k(e.anchor)); &dots } else { e };
        self.hit(q, A::Edit(f));
        self.g.push(q, 0.0, 1.0, None);
        let (mut x, mut y) = (q.x, if multi { q.y } else { q.y + (q.h - size * 1.21) / 2.0 });
        let cx = if multi { 0.0 } else { self.g.measure(&e.text[..e.caret], size, weight) };
        if cx > q.w - 6.0 { x -= cx - q.w + 6.0 }
        if multi {
            let (h, _, cy, lh) = self.g.edit(e, -9000.0, 0.0, q.w, size, weight, true, false, false, WHITE, WHITE);
            let s = self.i.scroll.entry(P::Notes).or_default();
            s.2 = (h - q.h + 10.0).max(0.0);
            if on && self.i.anim_caret(e.caret, e.text.len()) { let s = self.i.scroll.get_mut(&P::Notes).unwrap(); if cy + lh > s.0 + q.h { s.0 = cy + lh - q.h } if cy < s.0 { s.0 = cy } s.1 = s.0; }
            y -= self.i.scroll[&P::Notes].1;
        }
        if e.text.is_empty() { if multi { self.g.para(hint, x, y, q.w, size, weight, DIM.a(0.7)); } else { self.g.text(hint, r(x + if on { 3.0 } else { 0.0 }, q.y, q.w, q.h), size, weight, DIM.a(0.8), 0) } }
        self.g.edit(e, x, y, q.w, size, weight, multi, on, self.i.blink, WHITE, self.acc.a(0.35));
        self.g.pop();
        if self.live { let (ox, oy) = (self.ox, self.oy); self.i.fields.push(FieldBox { f, q: q.off(ox, oy), x: x + ox, y: y + oy, w: q.w, size, weight, multi }) }
    }
    /// Zona con desplazamiento: devuelve el desfase vertical. Cerrar con `scroll_end`.
    pub fn scroll(&mut self, p: P, q: R, content: f32) -> f32 {
        let s = self.i.scroll.entry(p).or_default();
        s.2 = (content - q.h).max(0.0);
        s.0 = s.0.clamp(0.0, s.2);
        if (s.0 - s.1).abs() < 0.3 { s.1 = s.0 } else { s.1 += (s.0 - s.1) * (1.0 - (-self.i.dt * 18.0).exp()); self.i.anim = true }
        let v = s.1;
        self.g.push(q, 0.0, 1.0, None);
        self.clip = Some(q.off(self.ox, self.oy));
        v
    }
    /// Lo que ha resultado medir de verdad el contenido.
    pub fn scroll_len(&mut self, p: P, q: R, content: f32) { let s = self.i.scroll.entry(p).or_default(); s.2 = (content - q.h).max(0.0); if s.0 > s.2 { s.0 = s.2; self.i.anim = true } }
    pub fn scroll_end(&mut self) { self.g.pop(); self.clip = None }
    pub fn switch(&mut self, x: f32, cy: f32, on: bool, a: A) {
        let h = self.hit(r(x, cy - 12.0, 42.0, 24.0), a);
        self.g.rect(r(x, cy - 12.0, 42.0, 24.0), 12.0, if on { self.acc } else { wa(0.16 + 0.06 * h) });
        self.g.disc(if on { x + 30.0 } else { x + 12.0 }, cy, 9.0, if on && self.acc.luma() > 0.5 { INK } else { WHITE });
    }
}

/// ¿Es un deslizador? (se arrastra en vez de pulsarse)
pub fn slider(a: A) -> bool { matches!(a, A::Vol | A::MusVol | A::Bright | A::Seek | A::Opacity | A::Hue | A::ZGap | A::Ink(_) | A::AirAmt | A::BeatAmt | A::WallS(_) | A::CallAll | A::CallVol(_)) }
thread_local!(static CARET: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) });
impl Inter { pub fn anim_caret(&self, c: usize, l: usize) -> bool { CARET.replace((c, l)) != (c, l) } }

impl Bar {
    pub fn new(w: f32, h: f32) -> Bar { Bar { w, h, isl: vec![], panel: None, i: Inter { mouse: (-1.0, -1.0), ..Default::default() }, hide: Spring::at(0.0), only: Spring::at(0.0), drag: None, snap: false, last: None, tip: Default::default(), tip_at: None, region: vec![], panes: vec![], zones: false, split: false, peek: Peek::default(), peek_at: None, thumbs: vec![] } }

    /// Con algo a pantalla completa, ¿tiene que salir la isla del centro? Los avisos y el volumen van en una burbuja aparte.
    pub fn says(&self, st: &State) -> bool { self.zones || st.voz.is_some() || st.ia.is_some() || st.busy.is_some() }
    /// ¿Se ve la barra, entera o solo la isla del centro?
    pub fn up(&self) -> bool { self.hide.to == 0.0 || self.only.to == 0.0 || self.panel.is_some() }
    fn view(&self, st: &State, id: Isl) -> V {
        if id == Isl::Hub && st.voz.is_some() && !st.ia.as_ref().is_some_and(|c| c.live) { return V::Voz }
        if id == Isl::Hub && st.ia.as_ref().is_some_and(|c| c.q.is_some()) { return V::Ia }
        if let Some(p) = self.panel { if p.host() == id { return V::Panel(p) } }
        if id == Isl::Hub {
            if self.zones { return V::Zones }
            if st.ia.is_some() { return V::Ia }
            if st.busy.is_some() { return V::Busy }
            if st.osd.until.is_some() { return V::Osd }
            if st.toast.is_some() { return V::Toast }
        }
        V::Pill
    }
    fn visible(&self, st: &State, id: Isl) -> bool { match id { Isl::Timer => st.timer.active(), Isl::Call => st.call.is_some() || self.panel.is_some_and(|p| p.host() == id), Isl::Enc => !st.encargos.is_empty() || self.panel.is_some_and(|p| p.host() == id), _ => true } }

    fn size(g: &Gfx, st: &State, id: Isl, v: V, maxh: f32, maxa: usize) -> (f32, f32) {
        match v {
            V::Panel(p) => { let (w, h) = panels::size(p, st); (w, h.min(maxh)) }
            V::Osd => (272.0, BAR),
            V::Voz => (voz_w(g, st), BAR),
            V::Ia => st.ia.as_ref().map_or((272.0, BAR), |c| crate::ia::size(g, c)),
            V::Zones => (12.0 + st.cfg.layouts.len() as f32 * (mini_w(st) + 8.0), 104.0),
            V::Busy => (g.measure(st.busy.as_deref().unwrap_or(""), 13.5, 600) + 60.0, BAR),
            V::Toast => match st.toast.as_ref().map(|t| t.kind) {
                Some(ToastKind::Code) => ((st.toast.as_ref().unwrap().title.chars().count() as f32 * 47.0 + 27.0).max(230.0), 124.0),
                Some(ToastKind::Resume) => (356.0, BAR),
                _ => (360.0, 118.0 + st.toast.as_ref().map_or(0.0, |t| t.more)),
            },
            V::Pill => (match id {
                Isl::Apps => 12.0 + 36.0 * 3.0 + 13.0 + 36.0 * st.apps.len().min(maxa) as f32,
                Isl::Hub => if st.media.is_some() { 272.0 } else { match next_event(st) { Some(s) => 46.0 + g.measure(&s, 13.0, 500).min(200.0), None => 44.0 } },
                Isl::Timer => 40.0 + g.measure(&st.timer.text().replace(|c: char| c.is_ascii_digit(), "0"), 14.0, 600),
                Isl::Status => 14.0 + 30.0 * status_icons(st) as f32 + if st.sys.bat.is_some() { 58.0 } else { 0.0 },
                Isl::Call => crate::llamada::pill_w(g, st),
                Isl::Enc => crate::encargos::pill_w(st),
                Isl::Clock => 28.0 + clock_w(g, st) + if st.notifs.is_empty() { 0.0 } else { 26.0 },
            }, BAR),
        }
    }

    /// El plano de atrás: solo los fondos, con las formas del último dibujo.
    pub fn draw_back(&self, g: &Gfx, c: &Cfg) {
        crate::musica::span(self.w);
        for (q, rad, op) in &self.panes { if *op < 1.0 { g.push(q.inset(-5.0), rad + 5.0, *op, None); base(g, c, *q, *rad); g.pop() } else { base(g, c, *q, *rad) } }
    }
    /// Dibuja la barra entera. Devuelve true si algo sigue en movimiento.
    pub fn draw(&mut self, g: &Gfx, st: &State, a: &Assets, dt: f32) -> bool {
        let mode = if std::mem::take(&mut self.snap) { 2 } else { st.cfg.anim };
        self.i.hits.clear();
        self.i.fields.clear();
        self.i.dt = dt;
        self.i.anim = false;
        self.i.tip = None;
        self.i.peek = None;
        let mut moving = self.hide.step(dt, mode.max(1)) | self.only.step(dt, mode.max(1));
        let maxh = self.h - 2.0 * MARGIN;

        // Islas presentes y tamaño de destino
        for id in &st.cfg.order { if !self.isl.iter().any(|i| i.id == *id) { self.isl.push(IslUi { id: *id, x: Spring::at(self.w / 2.0), w: Spring::at(0.0), h: Spring::at(BAR), view: V::Pill, prev: None, t: 1.0, shown: false, reg: R::default(), fresh: true }) } }
        self.isl.sort_by_key(|i| st.cfg.order.iter().position(|o| *o == i.id));
        // En pantallas estrechas caben menos iconos: se quedan los que tienen ventanas
        let others: f32 = self.isl.iter().filter(|i| i.id != Isl::Apps && self.visible(st, i.id)).map(|i| Self::size(g, st, i.id, V::Pill, maxh, 0).0 + GAP).sum();
        let maxa = (((self.w - others - 141.0) / 36.0) as usize).max(3);
        self.i.maxa = maxa;
        let mut total = -GAP;
        for k in 0..self.isl.len() {
            let id = self.isl[k].id;
            let (v, vis) = (self.view(st, id), self.visible(st, id));
            let (w, h) = Self::size(g, st, id, v, maxh, maxa);
            let i = &mut self.isl[k];
            if i.view != v { i.prev = Some(i.view); i.view = v; i.t = 0.0 }
            if vis && !i.shown { i.fresh = i.w.v <= 1.0 }
            i.shown = vis;
            i.w.to = if vis { w } else { 0.0 };
            i.h.to = h;
            if vis { total += w + GAP }
        }
        // Centrada; si no cabe, manda el panel abierto
        let mut x = (self.w - total) / 2.0;
        if total > self.w - 8.0 {
            x = 4.0;
            let mut l = 0.0;
            for i in self.isl.iter().filter(|i| i.shown) { if matches!(i.view, V::Panel(_)) { x = ((self.w - i.w.to) / 2.0 - l).clamp(self.w - 4.0 - total, 4.0) } l += i.w.to + GAP }
        }
        for i in &mut self.isl {
            i.x.to = x;
            if i.shown { x += i.w.to + GAP }
            if i.fresh { i.x = Spring::at(i.x.to); i.w = Spring::at(if self.last.is_none() { i.w.to } else { 0.0 }); i.h = Spring::at(BAR); i.fresh = false }
            let drag = self.drag.filter(|d| d.0 == i.id);
            if let Some((_, dx)) = drag { i.x.v = dx; i.x.vel = 0.0; moving = true } else { moving |= i.x.step(dt, mode) }
            moving |= i.w.step(dt, mode) | i.h.step(dt, mode);
            if i.t < 1.0 { i.t = if mode == 2 { 1.0 } else { (i.t + dt / 0.30).min(1.0) }; moving = true } else { i.prev = None }
        }
        self.last = Some(Instant::now());

        let acc = ACCENTS[st.cfg.accent as usize % 8];
        self.region.clear();
        self.panes.clear();
        let out = if st.cfg.top { -1.0 } else { 1.0 };
        for k in 0..self.isl.len() {
            let i = &self.isl[k];
            if i.w.v < 1.0 { continue }
            let slide = out * if i.id == Isl::Hub { self.only.v } else { self.hide.v };
            let (w, h) = (i.w.v, i.h.v.clamp(8.0, self.h));
            let y = if st.cfg.top { MARGIN } else { self.h - MARGIN - h } + slide;
            let q = r(i.x.v, y, w, h);
            let rad = (h / 2.0).min(20.0 + ((h - BAR) / 60.0).clamp(0.0, 1.0) * 6.0);
            g.shift(0.0, 0.0);
            if !self.split { base(g, &st.cfg, q, rad) }
            self.panes.push((q, rad, 1.0));

            let (view, prev, t, id, tw, th) = (i.view, i.prev, i.t, i.id, i.w.to, i.h.to);
            let layer = |v: V, vw: f32, vh: f32, op: f32, fade: Option<(f32, f32)>, live: bool, inter: &mut Inter| {
                let ox = q.x + (q.w - vw) / 2.0;
                // Lo de Claude crece hacia abajo: su cabecera va pegada al borde que se mueve
                let oy = if st.cfg.top || v == V::Ia { q.y } else { q.y + q.h - vh };
                g.push(q, rad, op, fade);
                g.shift(ox, oy);
                let mut u = Ui { g, st, a, i: inter, ox, oy, live, acc, clip: None, d: 0 };
                if live { u.i.hits.push((q, A::Island(id))) }
                match v { V::Panel(p) => panels::draw(&mut u, p, vw, vh), V::Toast => toast(&mut u, vw, vh), V::Zones => drop_zones(&mut u), V::Ia => crate::ia::draw(&mut u, vw, vh), _ => pill(&mut u, id, v, vw) }
                g.shift(0.0, 0.0);
                g.pop();
            };
            if let Some(pv) = prev.filter(|_| t < 0.4) { let (pw, ph) = Self::size(g, st, id, pv, maxh, maxa); layer(pv, pw, ph, 1.0 - t / 0.4, None, false, &mut self.i) }
            // Desde una píldora el contenido se revela subiendo; entre paneles, fundido.
            let from_pill = !matches!(prev, Some(V::Panel(_)));
            let fade = (t < 1.0 && from_pill && th > BAR + 1.0).then(|| { let e = 1.0 - (1.0 - t).powi(2); if st.cfg.top { let f = q.y - 80.0 + (th + 100.0) * e; (f, f + 90.0) } else { let f = q.y + q.h + 60.0 - (th + 150.0) * e; (f + 90.0, f) } });
            let op = if fade.is_some() { 1.0 } else { ((t - 0.15) / 0.5).clamp(0.0, 1.0) };
            layer(view, tw, th, op, fade, true, &mut self.i);

            let i = &mut self.isl[k];
            let cur = q.inset(-5.0);
            i.reg = if moving && i.reg.w > 0.0 { union(i.reg, cur) } else { cur };
            self.region.push(i.reg);
        }

        // Etiqueta flotante sobre el icono
        let free = self.panel.is_none() && self.drag.is_none() && !self.zones;
        let peek = self.i.peek.take().filter(|_| free);
        moving |= self.draw_peek(g, st, a, dt, peek, free);
        // La ventana en vivo sale cuando el panel ha terminado de abrirse
        let want = self.i.tip.take().filter(|_| free && self.peek.v < 0.05);
        match want {
            Some((s, x)) => {
                let at = *self.tip_at.get_or_insert_with(Instant::now);
                if at.elapsed().as_millis() > 280 || self.tip.2 > 0.05 { self.tip.0 = s; self.tip.1 = x; self.tip.2 = (self.tip.2 + dt * 9.0).min(1.0); if self.tip.2 < 1.0 { moving = true } } else { moving = true }
            }
            None => { self.tip_at = None; if self.tip.2 > 0.0 { self.tip.2 = (self.tip.2 - dt * 9.0).max(0.0); moving = true } }
        }
        if self.tip.2 > 0.0 {
            let w = g.measure(&self.tip.0, 13.0, 600).min(360.0) + 28.0;
            let rise = (1.0 - self.tip.2) * 6.0;
            let y = if st.cfg.top { MARGIN + BAR + 8.0 - rise } else { self.h - MARGIN - BAR - 40.0 + rise };
            let q = r((self.tip.1 - w / 2.0).clamp(4.0, (self.w - w - 4.0).max(4.0)), y, w, 32.0);
            g.rect(q, 16.0, tone(&st.cfg).a(0.96 * self.tip.2));
            g.text(&self.tip.0, q.inset(12.0).off(0.0, 0.0), 13.0, 600, WHITE.a(self.tip.2), 1);
            self.region.push(r(q.x, y - 8.0, q.w, 48.0));
        }
        moving || self.i.anim
    }

    /// Miniaturas: aparecen tras una pausa corta y aguantan mientras el ratón va del icono a ellas.
    fn draw_peek(&mut self, g: &Gfx, st: &State, a: &Assets, dt: f32, want: Option<(usize, f32)>, free: bool) -> bool {
        self.thumbs.clear();
        let mut moving = false;
        let mut open = false;
        let (mx, my) = self.i.mouse;
        if let Some((k, x)) = want {
            let at = *self.peek_at.get_or_insert_with(Instant::now);
            if self.peek.v > 0.05 || at.elapsed().as_millis() > 320 { self.peek.key = st.apps[k].key.clone(); self.peek.x = x; open = true } else { moving = true }
            self.peek.away = None;
        } else {
            self.peek_at = None;
            if self.peek.v > 0.0 && free {
                // El hueco entre el icono y las miniaturas también cuenta
                let q = self.peek.q;
                let reach = if st.cfg.top { r(q.x, q.y - 14.0, q.w, q.h + 14.0) } else { r(q.x, q.y, q.w, q.h + 14.0) };
                if reach.has(mx, my) { self.peek.away = None; open = true } else if self.peek.away.get_or_insert_with(Instant::now).elapsed().as_millis() < 220 { open = true; moving = true }
            }
        }
        let app = st.apps.iter().enumerate().find(|a| a.1.key == self.peek.key && !a.1.wins.is_empty());
        let to = (open && app.is_some()) as u8 as f32;
        if self.peek.v != to { let s = if free { 8.0 } else { 20.0 } * dt; self.peek.v = if st.cfg.anim == 2 { to } else if to > self.peek.v { (self.peek.v + s).min(1.0) } else { (self.peek.v - s).max(0.0) }; moving = true }
        let (Some((k, app)), true) = (app, self.peek.v > 0.0) else { self.peek.v = 0.0; return moving };
        let e = 1.0 - (1.0 - self.peek.v).powi(3);
        let n = app.wins.len().min(8);
        let cw = ((self.w - 40.0) / n as f32 - 8.0).clamp(96.0, 212.0);
        let th = (cw - 12.0) * 0.60;
        let foot = if n > 1 { 44.0 } else { 0.0 };
        let (w, h) = (12.0 + n as f32 * (cw + 6.0), 12.0 + 32.0 + th + 6.0 + foot);
        let rise = (1.0 - e) * 10.0;
        let y = if st.cfg.top { MARGIN + BAR + 10.0 - rise } else { self.h - MARGIN - BAR - 10.0 - h + rise };
        let q = r((self.peek.x - w / 2.0).clamp(6.0, (self.w - w - 6.0).max(6.0)), y, w, h);
        self.peek.q = q;
        if !st.cfg.glass { for s in 1..5 { g.rect(q.inset(-(s as f32)).off(0.0, 1.5), 22.0 + s as f32, Col(0.0, 0.0, 0.0, 0.06 * e)) } }
        g.push(q, 22.0, e, None);
        if !self.split { base(g, &st.cfg, q, 22.0) }
        self.panes.push((q, 22.0, e));
        g.shift(q.x, q.y);
        let mut u = Ui { g, st, a, i: &mut self.i, ox: q.x, oy: q.y, live: free, acc: ACCENTS[st.cfg.accent as usize % 8], clip: None, d: 0 };
        if free { u.i.hits.push((q, A::None)) }
        for (j, (hw, t)) in app.wins.iter().take(n).enumerate() {
            let c = r(9.0 + j as f32 * (cw + 6.0), 9.0, cw, 32.0 + th);
            let hv = u.hit(c, A::Win(*hw));
            g.rect(c, 14.0, wa(0.045 + 0.08 * hv));
            if *hw == st.active { g.stroke(c.inset(0.75), 13.5, 1.5, u.acc.a(0.85)) }
            g.text(if t.is_empty() { &app.name } else { t }, r(c.x + 10.0, c.y, cw - 36.0, 28.0), 12.0, 600, WHITE, 0);
            u.ghost(c.x + cw - 15.0, c.y + 14.0, 12.0, ic::X, DIM, A::WinX(*hw));
            let z = r(c.x + 6.0, c.y + 28.0, cw - 12.0, th - 2.0);
            g.rect(z, 8.0, wa(0.04));
            u.app_icon(&app.icon, z.cx(), z.cy(), 32.0);
            self.thumbs.push((*hw, z.off(q.x, q.y), e));
        }
        if n > 1 {
            let b = r(9.0, h - 45.0, w - 18.0, 36.0);
            u.btn(b, 13.0, 0.07, A::TileApp(k));
            let s = if w > 330.0 { format!("Mosaico con sus {} ventanas", app.wins.len()) } else { "Mosaico".into() };
            let tw = g.measure(&s, 13.0, 600);
            g.icon(ic::LAYOUT_GRID, b.cx() - tw / 2.0 - 12.0, b.cy(), 15.0, WHITE);
            g.text(&s, r(b.cx() - tw / 2.0 + 4.0, b.y, tw + 4.0, b.h), 13.0, 600, WHITE, 0);
        }
        g.shift(0.0, 0.0);
        g.pop();
        self.region.push(q.inset(-6.0));
        self.region.push(if st.cfg.top { r(q.x, MARGIN + BAR, q.w, 14.0) } else { r(q.x, q.y + q.h, q.w, 14.0) });
        moving
    }

    pub fn at(&self, x: f32, y: f32) -> Option<(R, A)> { self.i.hits.iter().rev().find(|h| h.0.has(x, y)).copied() }
}

pub fn mini_w(st: &State) -> f32 { if st.cfg.layouts.len() > 6 { 92.0 } else { 112.0 } }
/// Plantilla en pequeño. `f` pinta cada zona.
pub fn mini(q: R, tree: &Zone, mut f: impl FnMut(usize, R)) { for (k, z) in tree.rects().into_iter().enumerate() { f(k, r(q.x + q.w * z[0], q.y + q.h * z[1], q.w * z[2], q.h * z[3])) } }
/// Lo que enseña la barra al acercarle una ventana: todas las plantillas, con sus zonas como destino.
fn drop_zones(u: &mut Ui) {
    let (g, st) = (u.g, u.st);
    let mw = mini_w(st);
    for (t, l) in st.cfg.layouts.iter().enumerate() {
        let q = r(10.0 + t as f32 * (mw + 8.0), 10.0, mw, 64.0);
        let mut any = 0.0f32;
        mini(q, &l.tree, |z, c| { let h = u.hit(c, A::Zone(t as u8, z as u8)); any = any.max(h); g.rect(c.inset(1.5), 6.0, wa(0.13).mix(u.acc, h)) });
        g.text(&l.name, r(q.x, 78.0, mw, 18.0), 11.5, 600, DIM.mix(WHITE, any), 1);
    }
}

pub fn shown_apps(st: &State, max: usize) -> Vec<usize> {
    let n = st.apps.len();
    let mut drop = n.saturating_sub(max);
    let mut v: Vec<usize> = (0..n).rev().filter(|k| { if drop > 0 && st.apps[*k].wins.is_empty() { drop -= 1; false } else { true } }).collect();
    v.reverse();
    v.truncate(max);
    v
}
fn union(a: R, b: R) -> R { let (x, y) = (a.x.min(b.x), a.y.min(b.y)); r(x, y, (a.x + a.w).max(b.x + b.w) - x, (a.y + a.h).max(b.y + b.h) - y) }
fn status_icons(st: &State) -> usize { 2 + st.tray.iter().any(|t| t.shown()) as usize + headphones(st) as usize }
pub fn headphones(st: &State) -> bool { let n = st.out_name.to_lowercase(); ["auricular", "headphone", "headset", "casco", "buds", "airpods", "earphone"].iter().any(|k| n.contains(k)) }
fn clock_txt(st: &State) -> (String, String) { (format!("{}:{:02}", st.now.h, st.now.min), format!("{} {}", DIAS[st.now.date.wd()], st.now.date.d)) }
fn clock_w(g: &Gfx, st: &State) -> f32 { let (a, b) = clock_txt(st); g.measure(&a, 14.0, 600) + 9.0 + g.measure(&b, 14.0, 400) }
/// Lo próximo de hoy, para que la isla central diga algo útil cuando no suena música.
fn next_event(st: &State) -> Option<String> {
    st.cfg.events.iter().filter(|e| e.on(st.now.date) && !e.done_on(st.now.date) && e.time.is_some_and(|t| t >= st.now.mins())).min_by_key(|e| e.time).map(|e| format!("{}  {}", e.title, hhmm(e.time.unwrap())))
}
pub fn vol_icon(v: f32, mute: bool) -> &'static [&'static str] { if mute || v < 0.005 { ic::VOLUME_X } else if v < 0.4 { ic::VOLUME_1 } else { ic::VOLUME_2 } }
pub fn net_icon(st: &State) -> &'static [&'static str] { if !st.sys.online { ic::WIFI_OFF } else if st.sys.wifi { ic::WIFI } else { ic::ETHERNET_PORT } }

pub fn battery(g: &Gfx, x: f32, cy: f32, pct: u8, charging: bool) {
    g.rect(r(x, cy - 6.5, 25.0, 13.0), 4.0, wa(0.32));
    let c = if charging { GREEN } else if pct <= 15 { RED } else { WHITE };
    g.rect(r(x, cy - 6.5, (25.0 * pct as f32 / 100.0).max(5.0), 13.0), 4.0, c);
    g.rect(r(x + 26.5, cy - 2.5, 2.0, 5.0), 1.0, wa(0.32));
}

/// Lo que se dice cuando no hay palabras que enseñar.
fn voz_text(st: &State) -> &str { match &st.voz { Some(v) if v.end.is_some() => &v.text, Some(v) if v.espera.is_some() => "Un momento, ya casi puedo oírte…", Some(v) if v.quiet => "Entendiendo…", _ => "Te escucho…" } }
fn voz_w(g: &Gfx, st: &State) -> f32 { match &st.voz { Some(v) if v.end.is_none() && !v.words.is_empty() => crate::vida::words_w(g, &v.words).clamp(60.0, 620.0) + 94.0, Some(v) if v.end.is_some() => g.measure(&v.text, 13.5, 600).clamp(60.0, 620.0) + 60.0, _ => g.measure(voz_text(st), 13.5, 600) + 94.0 } }
fn pill(u: &mut Ui, id: Isl, v: V, w: f32) {
    let g = u.g;
    let st = u.st;
    let c = BAR / 2.0;
    match v {
        V::Osd => {
            let o = &st.osd;
            match &o.icon { Some(k) => u.app_icon(k, 24.0, c, 24.0), None => g.icon(if o.bright { ic::SUN } else { vol_icon(o.value, o.muted) }, 24.0, c, 18.0, WHITE) }
            let bw = w - 48.0 - 54.0;
            g.rect(r(48.0, c - 3.5, bw, 7.0), 3.5, wa(0.2));
            g.rect(r(48.0, c - 3.5, (bw * o.value).max(7.0), 7.0), 3.5, if o.muted { DIM } else { WHITE });
            return g.text(&format!("{}", (o.value * 100.0).round()), r(w - 50.0, 0.0, 34.0, BAR), 14.0, 600, WHITE, 2);
        }
        V::Voz => {
            let Some(z) = &st.voz else { return };
            if let Some((ok, _)) = z.end {
                let t = crate::vida::ease(u, u.st.voz.as_ref().map_or_else(Instant::now, |z| z.since), 0.32);
                if ok { crate::vida::tick(g, 24.0, c, 17.0, t, GREEN) } else { g.icon(ic::X, 24.0, c, 10.0 + 6.0 * t, ORANGE) }
                return g.text(&z.text, r(44.0, 0.0, w - 58.0, BAR), 13.5, 600, WHITE, 0)
            }
            crate::vida::haze(u, w, BAR);
            crate::vida::wave(u, r(14.0, 5.0, 54.0, BAR - 10.0));
            let q = r(78.0, 0.0, w - 94.0, BAR);
            if z.words.is_empty() { g.text(voz_text(st), q, 13.5, 600, DIM, 0) } else { crate::vida::words(u, &z.words, q) }
            return
        }
        V::Busy => { g.circle(24.0, c, 7.0, 2.4, wa(0.25)); g.arc(24.0, c, 7.0, 2.4, 0.0, 0.3, u.acc); return g.text(st.busy.as_deref().unwrap_or(""), r(42.0, 0.0, w - 48.0, BAR), 13.5, 600, WHITE, 0) }
        _ => {}
    }
    match id {
        Isl::Call => crate::llamada::pill(u, w),
        Isl::Enc => crate::encargos::pill(u, w),
        Isl::Apps => {
            let mut x = 6.0;
            let cell = |u: &mut Ui, a: A, x: f32| { let q = r(x + 1.0, 3.0, 34.0, 34.0); let h = u.hit(r(x, 0.0, 36.0, BAR), a); if h > 0.0 { g.rect(q, 11.0, wa(0.11 * h)) } h };
            cell(u, A::Open(P::Launcher), x);
            let blue = if st.cfg.accent == 0 { Col::hex(0x5AB9FF) } else { u.acc };
            for (dx, dy) in [(-9.0, -9.0), (0.8, -9.0), (-9.0, 0.8), (0.8, 0.8)] { g.rect(r(x + 18.0 + dx, c + dy, 8.2, 8.2), 2.2, blue) }
            x += 36.0;
            // La lupa abre el mismo panel con el cursor puesto
            let h = u.hit(r(x, 0.0, 36.0, BAR), A::Edit(Field::Search));
            if h > 0.0 { g.rect(r(x + 1.0, 3.0, 34.0, 34.0), 11.0, wa(0.11 * h)) }
            g.icon(ic::SEARCH, x + 18.0, c, 18.0, WHITE);
            x += 36.0;
            cell(u, A::TaskView, x);
            g.icon(ic::SQUARE_STACK, x + 18.0, c, 18.0, WHITE);
            x += 36.0;
            g.rect(r(x + 6.0, c - 9.0, 1.0, 18.0), 0.5, wa(0.16));
            x += 13.0;
            let lift = u.i.lift.clone();
            let home = x;
            let mut calm = lift.is_none();
            for k in shown_apps(st, u.i.maxa) {
                let app = &st.apps[k];
                let slot = x;
                // Mientras se recoloca una, las demás se deslizan a su sitio
                if lift.is_some() || !u.i.slots.is_empty() {
                    let (live, dt) = (u.live, u.i.dt);
                    let s = u.i.slots.entry(app.key.clone()).or_insert_with(|| Spring::at(x));
                    s.to = x;
                    if live && s.step(dt, st.cfg.anim) { calm = false; u.i.anim = true }
                    x = s.v;
                }
                if let Some(l) = lift.as_ref().filter(|l| l.0 == app.key) {
                    // El hueco donde caerá; ella se dibuja al final, encima de todas
                    g.rect(r(slot + 3.0, 5.0, 30.0, 30.0), 10.0, wa(0.08));
                    u.i.slots.insert(app.key.clone(), Spring { v: l.1 - 18.0, vel: 0.0, to: slot });
                    x = slot + 36.0;
                    continue
                }
                let h = cell(u, A::App(k), x);
                let wait = u.i.hold.as_ref().filter(|h| h.0 == app.key).map_or(0.0, |h| ((h.1.elapsed().as_secs_f32() - 0.35) / (HOLD - 0.35)).clamp(0.0, 1.0));
                u.app_icon(&app.icon, x + 18.0, c - if app.wins.is_empty() { 0.0 } else { 1.0 }, 24.0 - 5.0 * (wait * 4.0).min(1.0));
                if wait > 0.0 { g.arc(x + 18.0, c, 15.5, 2.2, 0.0, wait, u.acc) }
                if u.live && u.i.hold.as_ref().is_some_and(|h| h.0 == app.key) { u.i.anim = true }
                if !app.wins.is_empty() {
                    let on = app.wins.iter().any(|w| w.0 == st.active);
                    let dw = if on { 12.0 } else { 4.0 };
                    g.rect(r(x + 18.0 - dw / 2.0, 34.5, dw, 3.0), 1.5, if on { u.acc } else { wa(0.55) });
                }
                if h > 0.4 && u.live && lift.is_none() && u.i.hold.is_none() { if app.wins.is_empty() { u.i.tip = Some((app.name.clone(), u.ox + x + 18.0)) } else { u.i.peek = Some((k, u.ox + x + 18.0)) } }
                x = slot + 36.0;
            }
            if u.live && calm { u.i.slots.clear() }
            if let Some(app) = lift.as_ref().and_then(|l| st.apps.iter().find(|a| a.key == l.0)) {
                let cx = lift.as_ref().map_or(home, |l| l.1);
                g.rect(r(cx - 19.0, c - 18.0, 38.0, 38.0), 12.0, Col(0.0, 0.0, 0.0, 0.30));
                g.rect(r(cx - 18.0, c - 18.0, 36.0, 36.0), 12.0, u.acc.a(0.30));
                u.app_icon(&app.icon, cx, c, 29.0);
            }
        }
        Isl::Hub => {
            let on = u.hit(r(0.0, 0.0, w, BAR), A::Open(P::Dash));
            let Some(m) = &st.media else {
                g.icon(ic::LAYOUT_GRID, 22.0, c, 17.0, WHITE.a(0.85 + 0.15 * on));
                if let Some(s) = next_event(st) { g.text(&s, r(40.0, 0.0, w - 52.0, BAR), 13.0, 500, WHITE, 0) }
                return;
            };
            u.art(r(5.0, 5.0, 30.0, 30.0), 10.0);
            let end = w - if on > 0.0 { 40.0 + 68.0 * on } else { 40.0 };
            let tw = g.measure(&m.title, 14.0, 600).min(end - 46.0);
            g.text(&m.title, r(46.0, 0.0, tw + 1.0, BAR), 14.0, 600, WHITE, 0);
            if end - 46.0 - tw > 30.0 { g.text(&m.artist, r(54.0 + tw, 0.0, end - 54.0 - tw, BAR), 13.5, 400, DIM.a(1.0 - on), 0) }
            if on < 1.0 { u.bars(w - 34.0, c, u.art_hi().a(1.0 - on)) }
            if on > 0.3 {
                for (k, a) in [A::Prev, A::Play, A::Next].into_iter().enumerate() {
                    let x = w - 90.0 + k as f32 * 32.0;
                    let h = u.hit(r(x - 16.0, 0.0, 32.0, BAR), a);
                    let col = WHITE.a((0.72 + 0.28 * h) * on);
                    match a { A::Play => u.play(x, c, 15.0, col), _ => u.skip(x, c, 15.0, if a == A::Prev { -1.0 } else { 1.0 }, col) }
                }
            }
        }
        Isl::Timer => {
            u.hit(r(0.0, 0.0, w, BAR), A::Open(P::Dash));
            let t = &st.timer;
            g.circle(20.0, c, 7.0, 2.6, ORANGE.a(0.28));
            g.arc(20.0, c, 7.0, 2.6, 0.0, (t.remaining() / t.total.max(1) as f64) as f32, ORANGE);
            g.text(&t.text(), r(33.0, 0.0, w - 34.0, BAR), 14.0, 600, ORANGE, 0);
        }
        Isl::Status => {
            let h = u.hit(r(0.0, 0.0, w, BAR), A::Open(P::Control));
            let mut x = 7.0;
            if st.tray.iter().any(|t| t.shown()) { u.ghost(x + 15.0, c, 15.0, if st.cfg.top { ic::CHEVRON_DOWN } else { ic::CHEVRON_UP }, WHITE.a(0.8), A::Open(P::Tray)); x += 30.0 }
            let col = WHITE.a(0.9 + 0.1 * h);
            g.icon(net_icon(st), x + 15.0, c, 17.0, col); x += 30.0;
            g.icon(vol_icon(st.vol, st.mute), x + 15.0, c, 17.0, col); x += 30.0;
            if headphones(st) { g.icon(ic::HEADPHONES, x + 15.0, c, 17.0, col); x += 30.0 }
            if let Some((p, ch)) = st.sys.bat { battery(g, x + 3.0, c, p, ch); g.text(&p.to_string(), r(x + 36.0, 0.0, 28.0, BAR), 13.5, 600, WHITE, 0) }
        }
        Isl::Clock => {
            u.hit(r(0.0, 0.0, w, BAR), A::Open(P::Notifs));
            let (a, b) = clock_txt(st);
            let tw = g.measure(&a, 14.0, 600);
            g.text(&a, r(14.0, 0.0, tw + 2.0, BAR), 14.0, 600, WHITE, 0);
            g.text(&b, r(23.0 + tw, 0.0, w, BAR), 14.0, 400, DIM, 0);
            if !st.notifs.is_empty() {
                let q = r(w - 32.0, c - 9.0, 22.0, 18.0);
                g.rect(q, 9.0, u.acc);
                g.text(&if st.notifs.len() > 9 { "9+".into() } else { st.notifs.len().to_string() }, q, 11.0, 700, if u.acc.luma() > 0.45 { INK } else { WHITE }, 1);
            }
        }
    }
}

/// Lo que mide de ancho el texto de un aviso.
pub const TOAST_W: f32 = 276.0;
fn toast(u: &mut Ui, w: f32, h: f32) {
    let g = u.g;
    let Some(t) = &u.st.toast else { return };
    match t.kind {
        ToastKind::Code => {
            let ok = if t.copied { Some(GREEN) } else { None };
            let n = t.title.chars().count() as f32;
            let mut x = (w - (n * 47.0 + 5.0)) / 2.0;
            for (k, d) in t.title.chars().enumerate() {
                if k as f32 == (n / 2.0).ceil() { x += 10.0 }
                let q = r(x, 14.0, 42.0, 52.0);
                g.rect(q, 21.0, ok.unwrap_or(wa(0.12)));
                g.text(&d.to_string(), q, 24.0, 700, if ok.is_some() { INK } else { WHITE }, 1);
                x += 47.0;
            }
            g.text(&t.app, r(20.0, 76.0, w - 150.0, 38.0), 14.0, 600, WHITE, 0);
            let q = r(w - 116.0, 77.0, 102.0, 36.0);
            let hv = u.hit(q, A::ToastCopy);
            g.rect(q, 18.0, GREEN.mix(WHITE, 0.15 * hv));
            if t.copied { g.icon(ic::CHECK, q.x + 20.0, q.cy(), 15.0, INK); g.text("Copiado", r(q.x + 14.0, q.y, q.w - 14.0, q.h), 13.5, 600, INK, 1) } else { g.text("Copiar", q, 13.5, 600, INK, 1) }
        }
        ToastKind::Resume => {
            g.icon(ic::ROTATE_CCW, 22.0, 20.0, 16.0, u.acc);
            g.text(&t.title, r(40.0, 0.0, w - 170.0, BAR), 13.5, 600, WHITE, 0);
            let q = r(w - 124.0, 6.0, 56.0, 28.0);
            let hv = u.hit(q, A::ResumeYes);
            g.rect(q, 14.0, u.acc.mix(WHITE, 0.2 * hv));
            g.text("Sí", q, 13.0, 600, if u.acc.luma() > 0.45 { INK } else { WHITE }, 1);
            u.label_btn(r(w - 62.0, 6.0, 56.0, 28.0), "No", A::ResumeNo);
        }
        _ => {
            u.app_icon(&t.icon, 36.0, 36.0, 42.0);
            g.text(&t.app, r(68.0, 10.0, w - 120.0, 16.0), 11.5, 500, DIM, 0);
            g.text(&t.title, r(68.0, 25.0, w - 120.0, 20.0), 14.5, 600, WHITE, 0);
            // Lo que dice la barra se lee entero; de los avisos de otras apps, la primera línea
            if t.kind == ToastKind::Notif { g.text(&t.body.replace('\n', " "), r(68.0, 44.0, w - 90.0, 18.0), 12.5, 400, wa(0.8), 0) } else { g.para(&t.body, 68.0, 44.0, TOAST_W, 12.5, 400, wa(0.8)); }
            u.round_btn(w - 28.0, 28.0, 14.0, ic::X, A::ToastX);
            let y = h - 46.0;
            if t.kind == ToastKind::Notif { let bw = (w - 32.0) / 2.0; u.label_btn(r(12.0, y, bw, 34.0), "Abrir", A::ToastGo); u.label_btn(r(20.0 + bw, y, bw, 34.0), "Descartar", A::ToastX) } else if t.kind == ToastKind::Update { let bw = (w - 32.0) / 2.0; u.label_btn(r(12.0, y, bw, 34.0), "Actualizar", A::UpdGo); u.label_btn(r(20.0 + bw, y, bw, 34.0), "Luego", A::ToastX) } else { u.label_btn(r(12.0, y, w - 24.0, 34.0), "Vale", A::ToastX) }
        }
    }
}
