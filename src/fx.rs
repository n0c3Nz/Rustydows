//! Efectos al abrir, minimizar, mover y cerrar ventanas de otros programas.
//! Windows no deja animar una ventana ajena, así que se anima una copia de su última imagen en una
//! capa transparente por encima. La copia vive solo en memoria y solo si hay un efecto que la use.
use crate::bus::{com_thread, post, Msg};
use crate::gfx::*;
use crate::melt::Melt;
use crate::ui::INK;
use crate::zones::I4;
use std::cell::RefCell;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Instant;
use windows::core::*;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGISurface;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const NAMES: [&str; 9] = ["Las de Windows", "Lámpara", "Elástica", "Televisor", "Píxeles", "Glitch", "Agujero negro", "Fundido suave", "Plasma"];
pub const ACTS: [&str; 4] = ["Al abrir", "Al minimizar", "Al mover", "Al cerrar"];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act { Open, Min, Close, Restore }

thread_local!(static WATCH: RefCell<Vec<isize>> = const { RefCell::new(vec![]) });
/// ¿Tenemos imagen de esta ventana? (para no avisar de cada ventana que se destruye en el sistema)
pub fn watched(w: isize) -> bool { WATCH.with(|v| v.try_borrow().is_ok_and(|v| v.contains(&w))) }

// ───────────── Imagen de la ventana activa ─────────────
// Abrir y sobre todo cerrar una captura es una llamada a otro proceso que puede no volver nunca, así
// que las dos cosas viven en un hilo aparte. La barra solo recoge los fotogramas.
struct Feed { pool: Direct3D11CaptureFramePool, ses: GraphicsCaptureSession, _item: GraphicsCaptureItem }
impl Drop for Feed { fn drop(&mut self) { let _ = self.ses.Close(); let _ = self.pool.Close(); } }
/// Lo que la barra necesita para recoger fotogramas. Todo son objetos sin hilo fijo.
pub struct Cam { w: isize, pool: Direct3D11CaptureFramePool, size: SizeInt32, dev: IDirect3DDevice }
unsafe impl Send for Cam {}
struct Ask { turn: u32, w: isize, dev: Option<IDirect3DDevice> }
unsafe impl Send for Ask {}
pub struct Snap { pub w: isize, pub bmp: ID2D1Bitmap1, tex: ID3D11Texture2D, pub rect: I4, pub iconic: bool }

fn feeder(rx: Receiver<Ask>) {
    let mut feed: Option<Feed> = None;
    let mut n = 0;
    while let Ok(mut a) = rx.recv() {
        // Si se han acumulado cambios de ventana, solo cuenta el último
        while let Ok(b) = rx.try_recv() { a = b }
        n += 1;
        // Solo en compilaciones de desarrollo: simula una captura que no se cierra
        if cfg!(debug_assertions) && n == 2 && std::env::var("RUSTY_ATASCO").is_ok() { println!("captura atascada a propósito"); loop { std::thread::park() } }
        drop(feed.take());
        let Some(dev) = a.dev else { continue };
        let cam = match open_feed(a.w, dev) { Ok((f, c)) => { feed = Some(f); Some(c) } Err(_) => None };
        post(Msg::Cam(a.turn, cam));
    }
}
fn open_feed(w: isize, dev: IDirect3DDevice) -> Result<(Feed, Cam)> { unsafe {
    let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(HWND(w as _))?;
    let size = item.Size()?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&dev, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size)?;
    let ses = pool.CreateCaptureSession(&item)?;
    let f = Feed { pool: pool.clone(), ses, _item: item };
    // Sin marco amarillo ni puntero; si Windows no lo permite, mejor no capturar
    f.ses.SetIsBorderRequired(false)?;
    let _ = f.ses.SetIsCursorCaptureEnabled(false);
    let _ = f.ses.SetMinUpdateInterval(TimeSpan { Duration: 5_000_000 });
    pool.FrameArrived(&TypedEventHandler::new(|_, _| { post(Msg::Shot); Ok(()) }))?;
    f.ses.StartCapture()?;
    Ok((f, Cam { w, pool, size, dev }))
} }

#[derive(Default)]
pub struct Shots { cam: Option<Cam>, want: isize, turn: u32, asked: Option<Instant>, tx: Option<Sender<Ask>>, stuck: u8, pub snaps: Vec<Snap> }
impl Shots {
    /// Sigue a esta ventana. Sin cambios en ella no llega ningún fotograma: en reposo no cuesta nada.
    pub fn follow(&mut self, g: &Gfx, w: isize) {
        if self.want == w { return }
        let Ok(dev) = (unsafe { CreateDirect3D11DeviceFromDXGIDevice(&g.dxgi) }).and_then(|d| d.cast()) else { return };
        self.ask(w, Some(dev));
    }
    fn ask(&mut self, w: isize, dev: Option<IDirect3DDevice>) {
        self.want = w; self.cam = None; self.turn += 1;
        // Un hilo que lleva segundos sin contestar se da por perdido; tras varios, se deja de capturar
        if self.asked.is_some_and(|t| t.elapsed().as_secs() >= 3) { self.tx = None; self.asked = None; self.stuck += 1 }
        if self.stuck > 4 || (dev.is_none() && self.tx.is_none()) { return }
        let tx = self.tx.get_or_insert_with(|| { let (t, r) = channel(); com_thread("captura", false, move || feeder(r)); t });
        if dev.is_some() { self.asked.get_or_insert_with(Instant::now); }
        let _ = tx.send(Ask { turn: self.turn, w, dev });
    }
    /// La captura pedida ya está en marcha (o no ha podido ser).
    pub fn ready(&mut self, g: &Gfx, turn: u32, cam: Option<Cam>) {
        if turn != self.turn { return }
        self.asked = None;
        if cam.is_none() { self.want = 0 }
        self.cam = cam;
        self.grab(g);
    }
    pub fn stop(&mut self) { if self.want != 0 { self.ask(0, None) } self.snaps.clear(); self.watch() }
    fn watch(&self) { WATCH.with(|v| *v.borrow_mut() = self.snaps.iter().map(|s| s.w).collect()) }
    pub fn grab(&mut self, g: &Gfx) {
        let Some(c) = &mut self.cam else { return };
        let mut last = None;
        while let Ok(f) = c.pool.TryGetNextFrame() { last = Some(f) }
        let Some(f) = last else { return };
        let (w, rect) = (c.w, crate::shell::frame(c.w));
        let size = f.ContentSize().unwrap_or_default();
        if size != c.size && size.Width > 0 && size.Height > 0 { c.size = size; drop(f); let _ = c.pool.Recreate(&c.dev, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size); return }
        if unsafe { IsIconic(HWND(w as _)).as_bool() } { return }
        let _ = (|| -> Result<()> { unsafe {
            let src: ID3D11Texture2D = f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()?;
            let mut d = D3D11_TEXTURE2D_DESC::default();
            src.GetDesc(&mut d);
            let ctx = g.d3d.GetImmediateContext()?;
            if let Some(s) = self.snaps.iter_mut().find(|s| s.w == w) {
                let mut o = D3D11_TEXTURE2D_DESC::default();
                s.tex.GetDesc(&mut o);
                if (o.Width, o.Height) == (d.Width, d.Height) { ctx.CopyResource(&s.tex, &src); s.rect = rect; s.iconic = false; return Ok(()) }
            }
            d.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as u32; d.MiscFlags = 0; d.CPUAccessFlags = 0; d.Usage = D3D11_USAGE_DEFAULT;
            let mut t = None;
            g.d3d.CreateTexture2D(&d, None, Some(&mut t))?;
            let tex = t.unwrap();
            ctx.CopyResource(&tex, &src);
            let bmp = g.dc.CreateBitmapFromDxgiSurface(&tex.cast::<IDXGISurface>()?, None)?;
            self.snaps.retain(|s| s.w != w);
            // Basta con la activa y las dos anteriores
            if self.snaps.len() >= 3 { self.snaps.remove(0); }
            self.snaps.push(Snap { w, bmp, tex, rect, iconic: false });
            Ok(())
        } })();
        self.watch();
    }
    /// La ventana puede moverse sin repintarse: su sitio se refresca aparte.
    pub fn place(&mut self, w: isize) { if let Some(s) = self.snaps.iter_mut().find(|s| s.w == w) { if !s.iconic { let f = crate::shell::frame(w); if f[0] > -30000 && f[2] > f[0] { s.rect = f } } } }
    pub fn get(&mut self, w: isize) -> Option<&mut Snap> { self.snaps.iter_mut().find(|s| s.w == w) }
    pub fn forget(&mut self, w: isize) { self.snaps.retain(|s| s.w != w); if self.want == w { self.ask(0, None) } self.watch() }
}

// ───────────── Capa ─────────────
pub struct Layer { hwnd: HWND, surf: Surface, pub m: I4 }
impl Layer {
    pub fn new(g: &Gfx, inst: HINSTANCE, m: I4, under: Option<HWND>) -> Result<Layer> { unsafe {
        let (w, h) = (m[2] - m[0], m[3] - m[1]);
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST, w!("RustydowsZonas"), w!("Rustydows"), WS_POPUP, m[0], m[1], w, h, None, None, Some(inst), None)?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let surf = match Surface::new(g, hwnd, w as u32, h as u32, 96.0) { Ok(s) => s, Err(e) => { let _ = DestroyWindow(hwnd); return Err(e) } };
        let _ = SetWindowPos(hwnd, Some(under.unwrap_or(HWND_TOPMOST)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | if under.is_some() { SWP_SHOWWINDOW } else { SET_WINDOW_POS_FLAGS(0) });
        Ok(Layer { hwnd, surf, m })
    } }
}
impl Drop for Layer { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }

fn hash(n: u32) -> f32 { let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995; x ^= x >> 15; x = x.wrapping_mul(0x85EB_CA6B); x ^= x >> 13; (x & 0xFFFF) as f32 / 65535.0 }
fn smooth(t: f32) -> f32 { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn seg(p: f32, a: f32, b: f32) -> f32 { ((p - a) / (b - a)).clamp(0.0, 1.0) }
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
const NEON: [Col; 5] = [Col::hex(0xFF2E88), Col::hex(0x22E4FF), Col::hex(0xFFE14A), Col::hex(0x8C5BFF), Col::hex(0x3DFFA2)];
const CYAN: Col = Col::hex(0x19F0FF);
const PINK: Col = Col::hex(0xFF1F70);

/// Un efecto en marcha: `q` es la ventana y `to` el icono, en píxeles del monitor.
pub struct Fx { l: Option<Layer>, pub kind: u8, pub act: Act, bmp: Option<ID2D1Bitmap1>, q: R, to: (f32, f32), t0: Option<Instant>, dur: f32, seed: u32, pub restore: Option<isize>, fired: Option<Instant>, demo: bool, melt: Option<Melt> }
impl Fx {
    pub fn new(g: &Gfx, inst: HINSTANCE, mon: I4, kind: u8, act: Act, bmp: Option<ID2D1Bitmap1>, rect: I4, to: (i32, i32), demo: bool, ready: Option<Layer>, acc: Col) -> Result<Fx> {
        let q = r((rect[0] - mon[0]) as f32, (rect[1] - mon[1]) as f32, (rect[2] - rect[0]) as f32, (rect[3] - rect[1]) as f32);
        let dur = match (kind, act) { (1, Act::Min | Act::Restore) => 0.42, (1, _) => 0.24, (2, _) => 0.36, (3, _) => 0.46, (4, _) => 0.75, (5, _) => 0.44, (7, _) => 0.50, _ => 0.70 };
        // El fundido prende por el botón de cerrar, por el lado opuesto al icono o por el centro
        let from = match act { Act::Open => (q.w * 0.5, q.h * 0.5), Act::Close => (q.w - 24.0, 16.0), _ => (q.w * 0.5, if to.1 - mon[1] > (q.cy()) as i32 { 0.0 } else { q.h }) };
        let melt = if kind >= 7 { Some(Melt::new(g, q.w, q.h, from, kind - 6, acc, rect[0] as u32 % 9973)?) } else { None };
        Ok(Fx { l: match ready.filter(|l| l.m == mon) { Some(l) => Some(l), None if inst.is_invalid() => None, None => Some(Layer::new(g, inst, mon, None)?) }, kind, act, bmp, q, to: ((to.0 - mon[0]) as f32, (to.1 - mon[1]) as f32), t0: None, dur, seed: rect[0] as u32 ^ (rect[3] as u32) << 7, restore: None, fired: None, demo, melt })
    }
    /// Dibuja un fotograma. Devuelve (sigue, todo bien).
    pub fn draw(&mut self, g: &Gfx, acc: Col) -> (bool, bool) { unsafe {
        let first = self.t0.is_none();
        let t = self.t0.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        let p = (t / self.dur).min(1.0);
        // Al restaurar, la última imagen espera a que la ventana de verdad esté puesta debajo
        if p >= 1.0 {
            if let Some(w) = self.restore.take() { crate::shell::focus(w); self.fired = Some(Instant::now()) }
            if self.fired.is_none_or(|f| f.elapsed().as_millis() > 110) { return (false, true) }
        }
        let Some(l) = &self.l else { return (false, true) };
        g.begin(&l.surf.target, 96.0);
        self.paint(g, p, acc);
        g.shift(0.0, 0.0);
        let mut ok = g.end().is_ok();
        ok &= l.surf.swap.show(1).is_ok();
        if first { let _ = SetWindowPos(l.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); self.t0 = Some(Instant::now()) }
        (true, ok)
    } }
    /// Devuelve la capa, ya oculta, para el efecto siguiente.
    pub fn layer(self) -> Option<Layer> { let l = self.l; if let Some(l) = &l { unsafe { let _ = ShowWindow(l.hwnd, SW_HIDE); } } l }
    pub fn paint(&self, g: &Gfx, p: f32, acc: Col) { match self.act { Act::Open => self.open(g, p, acc), Act::Close => self.away(g, p, acc, false), Act::Min => self.away(g, p, acc, true), Act::Restore => self.away(g, 1.0 - p, acc, true) } }
    fn piece(&self, g: &Gfx, src: R, dst: R, op: f32) { if let Some(b) = &self.bmp { g.part(b, src, dst, op) } }
    fn whole(&self, g: &Gfx, dst: R, op: f32) { if let Some(b) = &self.bmp { let s = unsafe { b.GetSize() }; g.part(b, r(0.0, 0.0, s.width, s.height), dst, op) } }
    /// Cuadrícula de la ventana: (columna, fila, casilla en pantalla, casilla en la imagen).
    fn cells(&self, across: f32) -> Vec<(u32, R, R)> {
        let q = self.q;
        let c = (q.w / across).max(18.0);
        let (nx, ny) = ((q.w / c).ceil() as u32, (q.h / c).ceil() as u32);
        let (kx, ky) = self.bmp.as_ref().map_or((1.0, 1.0), |b| { let s = unsafe { b.GetSize() }; (s.width / q.w.max(1.0), s.height / q.h.max(1.0)) });
        let mut v = Vec::with_capacity((nx * ny) as usize);
        for y in 0..ny { for x in 0..nx {
            let (px, py) = (x as f32 * c, y as f32 * c);
            let (w, h) = (c.min(q.w - px), c.min(q.h - py));
            v.push((y * nx + x, r(q.x + px, q.y + py, w, h), r(px * kx, py * ky, w * kx, h * ky)));
        } }
        v
    }
    /// La ventana se va: a su icono (`min`) o a ninguna parte. Al revés, es la vuelta.
    fn away(&self, g: &Gfx, p: f32, acc: Col, min: bool) {
        let q = self.q;
        let (cx, cy) = (q.cx(), q.cy());
        let (tx, ty) = if min { self.to } else { (cx, cy) };
        match self.kind {
            1 if min => {
                // Lámpara: tiras que se estrechan hacia el icono mientras bajan
                let Some(b) = &self.bmp else { return };
                let s = unsafe { b.GetSize() };
                let down = ty >= cy;
                let (a, m) = (smooth(p / 0.45), smooth(seg(p, 0.20, 1.0)));
                let n = 90;
                let (near, far) = if down { (q.y + q.h, q.y) } else { (q.y, q.y + q.h) };
                let at = |v: f32| far + (near - far) * v + (ty - far) * m;
                let past = |y: f32| if down { y >= ty } else { y <= ty };
                for k in 0..n {
                    let (v0, v1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                    let (y0, mut y1) = (at(v0), at(v1));
                    if past(y0) { break }
                    if past(y1) { y1 = ty }
                    let e = smooth((y0 - far) / (ty - far)) * a;
                    let (l, rr) = (lerp(q.x, tx - 16.0, e), lerp(q.x + q.w, tx + 16.0, e));
                    let (sy, sh) = if down { (s.height * v0, s.height / n as f32) } else { (s.height * (1.0 - v1), s.height / n as f32) };
                    g.part(b, r(0.0, sy, s.width, sh), r(l, y0.min(y1), rr - l, (y1 - y0).abs() + 0.6), 1.0);
                }
            }
            1 => { let e = smooth(p); self.whole(g, q.inset(q.w * 0.07 * e).off(0.0, 10.0 * e), 1.0 - e) }
            2 => {
                // Elástica: toma impulso, se encoge en arco y deja estela
                for (k, lag) in [0.12, 0.06, 0.0].iter().enumerate() {
                    let t = (p - lag).clamp(0.0, 1.0);
                    let s = if t < 0.22 { 1.0 + 0.035 * (t / 0.22 * std::f32::consts::PI).sin() } else { 1.0 - smooth(seg(t, 0.18, 1.0)) * if min { 0.96 } else { 1.0 } };
                    let e = smooth(seg(t, 0.15, 1.0));
                    let (x, y) = (lerp(cx, tx, e), lerp(cy, ty, e * e));
                    let (w, h) = (q.w * s * (1.0 - 0.25 * (e * std::f32::consts::PI).sin()), q.h * s);
                    let op = if k == 2 { 1.0 - seg(t, 0.86, 1.0) } else if t > 0.2 { 0.16 * (1.0 - t) } else { 0.0 };
                    self.whole(g, r(x - w / 2.0, y - h / 2.0, w, h), op);
                }
                let z = seg(p, 0.78, 1.0);
                if z > 0.0 { g.circle(tx, ty, 10.0 + 46.0 * z, 3.0 * (1.0 - z) + 0.5, acc.dim(1.0 - z)) }
            }
            3 => {
                // Televisor antiguo: se aplasta en una línea, la línea en un punto y se apaga
                let (a, b, c) = (smooth(p / 0.42), smooth(seg(p, 0.40, 0.72)), seg(p, 0.70, 1.0));
                let e = if min { smooth(seg(p, 0.45, 1.0)) } else { 0.0 };
                let (x, y) = (lerp(cx, tx, e), lerp(cy, ty, e));
                let (w, h) = (lerp(q.w * (1.0 + 0.04 * a), 7.0, b), lerp(q.h, 4.0, a));
                let d = r(x - w / 2.0, y - h / 2.0, w, h);
                self.whole(g, d, 1.0 - 0.6 * a);
                g.rect(d, (h / 2.0).min(3.0), WHITE.a(a * a * (1.0 - c)));
                for k in 1..7 { let s = k as f32 * 5.0; g.rect(d.inset(-s), s + 2.0, acc.dim(0.09 * a * (1.0 - c))) }
                if c > 0.0 { g.circle(x, y, 60.0 * c, 2.0, acc.dim(1.0 - c)) }
            }
            4 => for (n, d, s) in self.cells(30.0) {
                // Píxeles: la ventana revienta en bloques que caen o vuelan al icono
                let (h1, h2, h3) = (hash(n ^ self.seed), hash(n * 7 + 1 ^ self.seed), hash(n * 13 + 5 ^ self.seed));
                let from = if min { ((d.cx() - tx).hypot(d.cy() - ty) / (q.w + q.h)).min(1.0) } else { (d.cx() - q.x) / q.w };
                let t = seg(p, 0.38 * from + 0.10 * h1, 0.38 * from + 0.10 * h1 + 0.50);
                let (mut x, mut y, mut k) = (d.cx(), d.cy(), 1.0 - 0.75 * t);
                if min { let e = t * t * (2.0 - t); let w = (t * std::f32::consts::PI).sin() * 90.0; x = lerp(x, tx, e) + (h2 - 0.5) * 2.0 * w; y = lerp(y, ty, e) - h3 * w; k = 1.0 - 0.7 * t }
                else { x += (h2 - 0.35) * 420.0 * t; y += -260.0 * h3 * t + 820.0 * t * t }
                let o = r(x - d.w * k / 2.0, y - d.h * k / 2.0, d.w * k + 0.5, d.h * k + 0.5);
                let fade = 1.0 - seg(t, 0.72, 1.0);
                if t < 1.0 { self.piece(g, s, o, fade); g.rect(o, 0.0, NEON[(n % 5) as usize].a(seg(t, 0.05, 0.45) * 0.85 * fade)) }
            },
            5 => {
                // Glitch: franjas que saltan con los colores separados y se van borrando
                let Some(b) = &self.bmp else { return };
                let s = unsafe { b.GetSize() };
                let beat = (p * self.dur / 0.035) as u32;
                let n = 26u32;
                for k in 0..n {
                    let (h1, h2) = (hash(k * 31 + beat * 97 ^ self.seed), hash(k * 17 ^ self.seed));
                    if p > 0.35 + 0.6 * h2 { continue }
                    let amp = q.w * 0.16 * p * if h1 > 0.45 { 1.0 } else { 0.12 };
                    let dx = (hash(k * 5 + beat * 41) - 0.5) * 2.0 * amp;
                    let (y, h) = (q.h * k as f32 / n as f32, q.h / n as f32);
                    let z = r(lerp(q.x, tx - q.w / 2.0, if min { p * p * 0.5 } else { 0.0 }) + dx, q.y + y, q.w, h + 0.5);
                    let e = 10.0 + 50.0 * p;
                    if h1 > 0.35 { g.rect(z.off(-e, 0.0), 0.0, CYAN.a(0.55 * p.sqrt())); g.rect(z.off(e, 0.0), 0.0, PINK.a(0.55 * p.sqrt())) }
                    g.part(b, r(0.0, s.height * k as f32 / n as f32, s.width, s.height / n as f32), z, 1.0);
                    if h1 > 0.88 { g.rect(z, 0.0, WHITE.a(0.6)) }
                }
            }
            7 | 8 => {
                let (Some(m), Some(b)) = (&self.melt, &self.bmp) else { return };
                let _ = m.at(p);
                // Se acerca un poco al icono mientras se consume
                let e = if min { p * p * 0.10 } else { 0.0 };
                let d = q.off((tx - cx) * e, (ty - cy) * e);
                m.mix(g, d.x, d.y, b, None);
                m.glow(g, d.x, d.y, p, d, 9.0);
            }
            _ => {
                // Agujero negro: todo gira hacia el centro
                let c = q.w.min(q.h);
                let e = smooth(p / 0.3) * (1.0 - seg(p, 0.86, 1.0));
                for (n, d, s) in self.cells(34.0) {
                    let (dx, dy) = (d.cx() - tx, d.cy() - ty);
                    let dist = dx.hypot(dy);
                    let far = (dist / (q.w.hypot(q.h) * if min { 1.0 } else { 0.5 })).min(1.0);
                    let t = seg(p, 0.40 * far, 0.40 * far + 0.52 + 0.06 * hash(n));
                    let e = t * t * t;
                    let (ang, rad) = (dy.atan2(dx) + 4.2 * e, dist * (1.0 - e));
                    let k = 1.0 - 0.85 * e;
                    if t < 1.0 { self.piece(g, s, r(tx + rad * ang.cos() - d.w * k / 2.0, ty + rad * ang.sin() - d.h * k / 2.0, d.w * k + 0.6, d.h * k + 0.6), 1.0 - 0.6 * e) }
                }
                let z = (c * 0.10).clamp(16.0, 70.0) * e;
                for k in (1..6).rev() { g.disc(tx, ty, z + k as f32 * 5.0 * e, NEON[3].a(0.14 * e)) }
                g.disc(tx, ty, z, Col(0.0, 0.0, 0.02, e));
                for k in 0..3 { g.arc(tx, ty, z + 4.0 + k as f32 * 9.0, 2.5, p * (3.0 - k as f32 * 0.6) + k as f32 * 0.33, 0.45, [Col::hex(0xFFB45A), NEON[0], NEON[1]][k as usize].a(0.9 * e)) }
                let f = seg(p, 0.88, 1.0);
                if f > 0.0 { g.circle(tx, ty, z + 130.0 * f, 4.0 * (1.0 - f) + 0.5, WHITE.a(1.0 - f)) }
            }
        }
    }
    /// La ventana ya está en pantalla: el efecto la tapa y la va descubriendo.
    fn open(&self, g: &Gfx, p: f32, acc: Col) {
        let q = self.q;
        if self.demo { self.whole(g, q, 1.0) }
        match self.kind {
            1 => { let e = smooth(p); g.rect(q, 9.0, INK.a(0.55 * (1.0 - e))); for k in 0..4 { g.stroke(q.inset(-(24.0 * e + k as f32 * 3.0)), 10.0 + 24.0 * e, 3.0, acc.dim(0.28 * (1.0 - e))) } }
            2 => for k in 0..3 { let t = seg(p, k as f32 * 0.14, 0.72 + k as f32 * 0.14); let s = 46.0 * (1.0 - (-5.0 * t).exp() * (t * 13.0).cos()) - 20.0; if t > 0.0 && t < 1.0 { g.stroke(q.inset(-s * (k as f32 * 0.4 + 0.6)), 14.0, 5.0 - k as f32, acc.dim(0.75 * (1.0 - t))) } },
            3 => {
                let (a, b) = (smooth(p / 0.32), smooth(seg(p, 0.30, 0.92)));
                let h = q.h / 2.0 * (1.0 - b);
                for (y, e) in [(q.y, q.y + h), (q.y + q.h - h, q.y + q.h - h)] { if h > 0.5 { g.rect(r(q.x, y, q.w, h), 0.0, Col(0.01, 0.01, 0.02, 1.0)); if a >= 1.0 { g.rect(r(q.x, e - 2.0, q.w, 4.0), 0.0, WHITE.a(1.0 - b)); g.rect(r(q.x, e - 12.0, q.w, 24.0), 0.0, acc.dim(0.35 * (1.0 - b))) } } }
                if a < 1.0 { let w = q.w * a; g.rect(r(q.cx() - w / 2.0, q.cy() - 2.0, w, 4.0), 2.0, WHITE); for k in 1..5 { g.rect(r(q.cx() - w / 2.0, q.cy() - 2.0, w, 4.0).inset(-(k as f32) * 4.0), 6.0, acc.dim(0.12)) } }
                let mut y = q.y; while y < q.y + q.h { g.rect(r(q.x, y, q.w, 1.5), 0.0, Col(0.0, 0.0, 0.0, 0.35 * (1.0 - b))); y += 5.0 }
            }
            4 => for (n, d, _) in self.cells(30.0) {
                let (h1, h2) = (hash(n ^ self.seed), hash(n * 7 + 1 ^ self.seed));
                let at = 0.45 * ((d.cx() - q.cx()).hypot(d.cy() - q.cy()) / (q.w.hypot(q.h) * 0.5)) + 0.18 * h1;
                let t = seg(p, at, at + 0.36);
                if t >= 1.0 { continue }
                let k = 1.0 - t * t;
                let c = Col::hex(0x0B0B12).mix(NEON[(n % 5) as usize], (seg(p, at - 0.16, at) + if h2 > 0.93 { 0.5 } else { 0.0 }).min(1.0));
                g.rect(r(d.cx() - d.w * k / 2.0, d.cy() - d.h * k / 2.0 - 90.0 * t * h2, d.w * k + 0.6, d.h * k + 0.6), 0.0, c.a(1.0 - 0.4 * t));
            },
            5 => {
                let beat = (p * self.dur / 0.035) as u32;
                for k in 0..34u32 {
                    let (h1, h2, h3) = (hash(k * 31 + beat * 97 ^ self.seed), hash(k * 17 ^ self.seed), hash(k * 7 + beat * 13));
                    if h2 < p { continue }
                    let z = r(q.x + (h1 - 0.5) * q.w * 0.12, q.y + q.h * k as f32 / 34.0, q.w, q.h / 34.0 + 0.6);
                    g.rect(z, 0.0, if h3 > 0.86 { CYAN } else if h3 > 0.72 { PINK } else if h3 > 0.68 { WHITE } else { Col::hex(0x07070B) });
                }
                let e = 26.0 * (1.0 - p);
                g.stroke(q.off(-e, 0.0), 8.0, 3.0, CYAN.a(1.0 - p)); g.stroke(q.off(e, 0.0), 8.0, 3.0, PINK.a(1.0 - p));
            }
            7 | 8 => {
                let Some(m) = &self.melt else { return };
                let _ = m.at(p);
                g.push(q, 9.0, 1.0, None);
                if self.kind == 7 { g.push(q, 9.0, 0.75, None); m.cover(g, q.x, q.y); g.pop() } else { m.cover(g, q.x, q.y) }
                g.pop();
                m.glow(g, q.x, q.y, p, q, 9.0);
            }
            _ => {
                let (cx, cy, m) = (q.cx(), q.cy(), q.w.hypot(q.h) * 0.56);
                let e = 1.0 - (1.0 - p).powi(3);
                g.push(q, 9.0, 1.0, None);
                // Un anillo de oscuridad que se abre desde el centro
                let w = m * (1.0 - e);
                if w > 1.0 { g.circle(cx, cy, m * e + w / 2.0, w, Col(0.02, 0.0, 0.05, 1.0)) }
                for k in 0..5 { g.circle(cx, cy, m * e + k as f32 * 5.0, 6.0, [NEON[3], NEON[0], Col::hex(0xFFB45A), NEON[1], WHITE][k].a(0.7 * (1.0 - p))) }
                g.pop();
                for n in 0..70u32 { let a = hash(n) * 6.283 + e * 1.6; let d = m * e * (0.75 + 0.5 * hash(n + 99)); g.disc(cx + d * a.cos(), cy + d * a.sin(), 3.5 * (1.0 - p) + 0.5, NEON[(n % 5) as usize].a(1.0 - p)) }
            }
        }
    }
}

// ───────────── Estela al mover ─────────────
struct Bit { x: f32, y: f32, vx: f32, vy: f32, t: f32, life: f32, s: f32, c: Col }
pub struct Trail { l: Layer, mon: I4, pub isize_mon: isize, kind: u8, past: Vec<(R, f32)>, bits: Vec<Bit>, last: Instant, n: u32, drop: Option<f32>, demo: Option<(ID2D1Bitmap1, R, Instant)>, shown: bool }
impl Trail {
    pub fn new(g: &Gfx, inst: HINSTANCE, m: isize, mon: I4, kind: u8, under: Option<isize>) -> Result<Trail> {
        Ok(Trail { l: Layer::new(g, inst, mon, under.map(crate::shell::h))?, mon, isize_mon: m, kind, past: vec![], bits: vec![], last: Instant::now(), n: 0, drop: None, demo: None, shown: under.is_some() })
    }
    /// Muestra: una ventana de mentira que pasea sola.
    pub fn demo(mut self, b: ID2D1Bitmap1, rect: I4) -> Trail { self.demo = Some((b, r((rect[0] - self.mon[0]) as f32, (rect[1] - self.mon[1]) as f32, (rect[2] - rect[0]) as f32, (rect[3] - rect[1]) as f32), Instant::now())); self }
    pub fn at(&mut self, f: I4) { self.push(r((f[0] - self.mon[0]) as f32, (f[1] - self.mon[1]) as f32, (f[2] - f[0]) as f32, (f[3] - f[1]) as f32)) }
    fn push(&mut self, q: R) {
        let old = self.past.last().map(|p| p.0);
        if old == Some(q) { return }
        self.past.push((q, 1.0));
        let Some(o) = old else { return };
        let (dx, dy) = (q.x - o.x, q.y - o.y);
        let v = dx.hypot(dy);
        if matches!(self.kind, 4 | 6 | 8) && self.bits.len() < 500 {
            for _ in 0..(v / 5.0).min(14.0) as u32 + 1 {
                self.n += 1;
                let (h1, h2, h3) = (hash(self.n), hash(self.n * 3 + 1), hash(self.n * 5 + 2));
                // Salen por el lado contrario al movimiento
                let side = h1 < dx.abs() / (dx.abs() + dy.abs()).max(0.01);
                let (x, y) = if side { (if dx > 0.0 { q.x } else { q.x + q.w }, q.y + q.h * h2) } else { (q.x + q.w * h2, if dy > 0.0 { q.y } else { q.y + q.h }) };
                self.bits.push(Bit { x, y, vx: -dx * (4.0 + 9.0 * h3) + (h2 - 0.5) * 160.0, vy: -dy * (4.0 + 9.0 * h3) + (h1 - 0.5) * 160.0, t: 0.0, life: 0.35 + 0.45 * h3, s: 7.0 + 15.0 * h3, c: NEON[(self.n % 5) as usize] });
            }
        }
    }
    pub fn finish(&mut self) { self.drop.get_or_insert(0.0); }
    pub fn draw(&mut self, g: &Gfx, acc: Col) -> (bool, bool) {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let mut top = None;
        if let Some((b, q, t)) = self.demo.clone() {
            let t = t.elapsed().as_secs_f32();
            let q = q.off((t * 5.2).sin() * q.w * 0.42, (t * 3.1).sin() * q.h * 0.16);
            if t > 2.0 { self.finish() } else { self.push(q) }
            top = Some((b, self.past.last().map_or(q, |p| p.0), (1.0 - (t - 2.0).max(0.0) * 4.0).max(0.0)));
        }
        let end = self.past.last().map(|p| p.0);
        let fade = dt * match self.kind { 1 => 5.0, 2 => 3.2, 3 => 4.0, _ => 5.5 };
        let n = self.past.len();
        for (k, p) in self.past.iter_mut().enumerate() { if k + 1 < n { p.1 -= fade } }
        self.past.retain(|p| p.1 > 0.0);
        for b in &mut self.bits { b.t += dt; b.x += b.vx * dt; b.y += b.vy * dt; b.vx *= 1.0 - 2.5 * dt; b.vy *= 1.0 - 2.5 * dt; if self.kind == 4 { b.vy += 620.0 * dt } }
        self.bits.retain(|b| b.t < b.life);
        g.begin(&self.l.surf.target, 96.0);
        let m = self.past.len();
        for (k, (q, a)) in self.past.iter().take(m.saturating_sub(1)).enumerate() {
            let a = *a;
            match self.kind {
                1 | 7 => g.rect(*q, 9.0, acc.dim(0.05 * a)),
                2 => if k % 2 == 0 { g.stroke(q.inset(14.0 * (1.0 - a)), 12.0, 2.5, acc.dim(0.42 * a * a)) },
                3 => if k % 3 == 0 { let c = [Col::hex(0xFF3344), Col::hex(0x33FF77), Col::hex(0x3377FF)][k / 3 % 3]; g.stroke(q.off((k % 5) as f32 * 2.0 - 4.0, 0.0), 6.0, 3.0, c.a(0.6 * a)); let mut y = q.y; while y < q.y + q.h { g.rect(r(q.x, y, q.w, 2.0), 0.0, c.a(0.05 * a)); y += 14.0 } },
                5 => if k % 2 == 0 { let e = 18.0 * (1.2 - a); g.rect(q.off(-e, (hash(k as u32) - 0.5) * 14.0), 4.0, CYAN.a(0.10 * a)); g.rect(q.off(e, (hash(k as u32 + 7) - 0.5) * 14.0), 4.0, PINK.a(0.10 * a)) },
                _ => {}
            }
        }
        // Las chispas del plasma llevan el color de acento
        for b in &self.bits { let b = &Bit { c: if self.kind == 8 { acc } else { b.c }, ..*b }; let k = 1.0 - b.t / b.life; if self.kind == 4 { let s = b.s * (0.4 + 0.6 * k); g.rect(r(b.x - s / 2.0, b.y - s / 2.0, s, s), 0.0, b.c.a(k)) } else { g.disc(b.x, b.y, b.s * 0.9 * k, b.c.a(0.10 * k)); g.disc(b.x, b.y, b.s * 0.28 * k, b.c.mix(WHITE, 0.4).a(k)) } }
        if let (Some(d), Some(q)) = (&mut self.drop, end) { *d += dt / 0.32; let e = 1.0 - (1.0 - d.min(1.0)).powi(3); for k in 0..3 { g.stroke(q.inset(-(8.0 + 30.0 * e + k as f32 * 4.0)), 12.0 + 26.0 * e, 3.0, acc.dim(0.32 * (1.0 - e))) } }
        if let Some((b, q, op)) = top { let s = unsafe { b.GetSize() }; g.part(&b, r(0.0, 0.0, s.width, s.height), q, op) }
        let mut ok = g.end().is_ok();
        unsafe { ok &= self.l.surf.swap.show(1).is_ok(); if !self.shown { self.shown = true; let _ = ShowWindow(self.l.hwnd, SW_SHOWNOACTIVATE); } }
        (self.drop.is_none_or(|d| d < 1.0) || !self.bits.is_empty(), ok)
    }
    /// ¿Hay algo que mover en la capa ahora mismo?
    pub fn busy(&self) -> bool { self.past.len() > 1 || !self.bits.is_empty() || self.drop.is_some() || self.demo.is_some() }
}

/// Ventana de mentira para las muestras del panel.
pub fn fake(g: &Gfx, acc: Col, w: f32, h: f32) -> Option<ID2D1Bitmap1> {
    let b = g.canvas(w as u32, h as u32)?;
    g.begin(&b, 96.0);
    g.rect(r(0.0, 0.0, w, h), 12.0, Col::hex(0x1B1C24));
    g.grad(r(0.0, 0.0, w, h), 12.0, (0.0, 0.0), (w, h), &[(0.0, acc.a(0.55)), (0.6, Col::hex(0x3A2A66).a(0.5)), (1.0, Col::hex(0x101018).a(0.6))]);
    g.rect(r(0.0, 0.0, w, 46.0), 12.0, wa(0.08));
    for (k, c) in [Col::hex(0xFF5F57), Col::hex(0xFEBC2E), Col::hex(0x28C840)].iter().enumerate() { g.disc(26.0 + k as f32 * 24.0, 23.0, 7.0, *c) }
    g.text("Ventana de muestra", r(0.0, 0.0, w, 46.0), 17.0, 600, WHITE, 1);
    for k in 0..4 { g.rect(r(34.0, 84.0 + k as f32 * 44.0, (w - 68.0) * [0.62, 0.9, 0.78, 0.45][k], 20.0), 10.0, wa(0.16)) }
    for k in 0..3 { let c = (w - 68.0 - 32.0) / 3.0; g.rect(r(34.0 + k as f32 * (c + 16.0), 270.0, c, (h - 304.0).max(20.0)), 14.0, [acc, NEON[0], NEON[2]][k].a(0.55)) }
    g.end().ok()?;
    Some(b)
}
