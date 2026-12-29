//! Zonas dibujadas sobre la pantalla mientras se arrastra una ventana. No recibe clics ni foco.
use crate::gfx::*;
use crate::ui::INK;
use crate::icons as ic;
use crate::zones::I4;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// En vez de una plantilla: la ventana va a ocupar todo el hueco libre.
pub const FULL: usize = usize::MAX - 1;
pub struct Overlay { hwnd: HWND, surf: Surface, pub mon: isize, pub t: usize, k: f32, zones: Vec<(R, f32)>, hot: Option<usize>, vis: f32, last: Instant, pub need: bool }
impl Overlay {
    pub fn new(g: &Gfx, inst: HINSTANCE, mon: isize, work: I4, k: f32, under: HWND) -> Result<Overlay> { unsafe {
        let (w, h) = (work[2] - work[0], work[3] - work[1]);
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED, w!("RustydowsZonas"), w!("Rustydows"), WS_POPUP, work[0], work[1], w, h, None, None, Some(inst), None)?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let surf = match Surface::new(g, hwnd, w as u32, h as u32, 96.0 * k) { Ok(s) => s, Err(e) => { let _ = DestroyWindow(hwnd); return Err(e) } };
        // Justo debajo de la ventana que se arrastra, para no taparla
        let _ = SetWindowPos(hwnd, Some(under), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        Ok(Overlay { hwnd, surf, mon, t: usize::MAX, k, zones: vec![], hot: None, vis: 0.0, last: Instant::now(), need: true })
    } }
    /// `zones` en píxeles relativos al área de trabajo.
    pub fn set(&mut self, t: usize, zones: impl FnOnce() -> Vec<I4>, hot: Option<usize>) {
        if self.t != t { self.t = t; self.zones = zones().into_iter().map(|z| { let f = |v: i32| v as f32 / self.k; (r(f(z[0]), f(z[1]), f(z[2] - z[0]), f(z[3] - z[1])), 0.0) }).collect(); self.need = true }
        if self.hot != hot { self.hot = hot; self.need = true }
    }
    pub fn draw(&mut self, g: &Gfx, acc: Col) -> bool {
        let dt = self.last.elapsed().as_secs_f32().min(0.034);
        self.last = Instant::now();
        self.vis = (self.vis + dt * 9.0).min(1.0);
        self.need = self.vis < 1.0;
        g.begin(&self.surf.target, self.k * 96.0);
        for (n, (q, a)) in self.zones.iter_mut().enumerate() {
            let to = (self.hot == Some(n)) as u8 as f32;
            if (*a - to).abs() < 0.01 { *a = to } else { *a += (to - *a) * (1.0 - (-dt * 24.0).exp()); self.need = true }
            let q = q.inset(4.0 * (1.0 - *a));
            let tint = if self.t == FULL { 0.22 } else { 0.42 };
            g.rect(q, 14.0, INK.a(0.50).mix(acc.a(tint), *a).a((0.50 - 0.08 * *a) * self.vis));
            g.stroke(q.inset(1.0), 13.0, 2.0, wa(0.30).mix(acc, *a).a((0.30 + 0.70 * *a) * self.vis));
        }
        // Que no parezca la ventana ya ampliada y vacía: se dice qué pasará al soltarla
        if let (true, Some((q, _))) = (self.t == FULL, self.zones.first()) {
            let s = "Suelta para ajustar la ventana";
            let w = g.measure(s, 15.0, 600) + 72.0;
            let b = r(q.cx() - w / 2.0, q.y + q.h - 92.0, w, 48.0);
            g.rect(b, 24.0, INK.a(0.92 * self.vis));
            g.icon(ic::EXPAND, b.x + 28.0, b.cy(), 17.0, acc.a(self.vis));
            g.text(s, r(b.x + 46.0, b.y, w - 60.0, 48.0), 15.0, 600, WHITE.a(self.vis), 0);
        }
        let ok = g.end().is_ok();
        let ok = ok & self.surf.swap.show(1).is_ok();
        self.need |= self.surf.swap.missed();
        ok
    }
    pub fn missed(&self) -> bool { self.surf.swap.missed() }
}
impl Drop for Overlay { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }

/// Marco que se enciende un momento alrededor de las ventanas que ha tocado Claude, para ver cuáles son.
pub struct Halo { hwnd: HWND, surf: Surface, k: f32, org: (i32, i32), ws: Vec<isize>, from: Instant }
impl Halo {
    const SECS: f32 = 1.7;
    /// Por debajo de `bar`, para no cruzar la isla.
    pub fn new(g: &Gfx, inst: HINSTANCE, bar: HWND, work: I4, k: f32, ws: Vec<isize>) -> Result<Halo> { unsafe {
        let (w, h) = (work[2] - work[0], work[3] - work[1]);
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST, w!("RustydowsZonas"), w!("Rustydows"), WS_POPUP, work[0], work[1], w, h, None, None, Some(inst), None)?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let surf = match Surface::new(g, hwnd, w as u32, h as u32, 96.0 * k) { Ok(s) => s, Err(e) => { let _ = DestroyWindow(hwnd); return Err(e) } };
        let _ = SetWindowPos(hwnd, Some(bar), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        Ok(Halo { hwnd, surf, k, org: (work[0], work[1]), ws, from: Instant::now() })
    } }
    /// `None` cuando ya ha terminado; si no, si se ha podido dibujar.
    pub fn draw(&mut self, g: &Gfx, acc: Col) -> Option<bool> {
        let t = self.from.elapsed().as_secs_f32();
        if t > Self::SECS { return None }
        let a = (t / 0.18).min(1.0) * ((Self::SECS - t) / 0.6).clamp(0.0, 1.0);
        g.begin(&self.surf.target, self.k * 96.0);
        for w in &self.ws {
            // Sigue a la ventana mientras se coloca
            if unsafe { !IsWindow(Some(crate::shell::h(*w))).as_bool() || IsIconic(crate::shell::h(*w)).as_bool() } { continue }
            let f = crate::shell::frame(*w);
            let c = |v: i32, o: i32| (v - o) as f32 / self.k;
            let q = r(c(f[0], self.org.0), c(f[1], self.org.1), (f[2] - f[0]) as f32 / self.k, (f[3] - f[1]) as f32 / self.k);
            for s in 0..5 { g.stroke(q.inset(1.5 + s as f32 * 2.0), 9.0, 2.2, acc.a(0.34 * a * (1.0 - s as f32 / 5.0))) }
            g.stroke(q.inset(1.0), 9.0, 2.4, acc.a(0.95 * a));
        }
        let ok = g.end().is_ok();
        Some(ok & self.surf.swap.show(1).is_ok())
    }
}
impl Drop for Halo { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }

/// Puntero de mentira del modo libre: va hasta lo que Claude va a tocar y lo enmarca. El ratón de verdad no se mueve.
pub struct Dedo { hwnd: HWND, surf: Surface, k: f32, org: (i32, i32), pub mon: isize, from: (f32, f32), to: R, t0: Instant, bye: Option<Instant> }
impl Dedo {
    const TRIP: f32 = 0.34;
    pub fn new(g: &Gfx, inst: HINSTANCE, bar: HWND, mon: isize, full: I4, k: f32) -> Result<Dedo> { unsafe {
        let (w, h) = (full[2] - full[0], full[3] - full[1]);
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST, w!("RustydowsZonas"), w!("Rustydows"), WS_POPUP, full[0], full[1], w, h, None, None, Some(inst), None)?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let surf = match Surface::new(g, hwnd, w as u32, h as u32, 96.0 * k) { Ok(s) => s, Err(e) => { let _ = DestroyWindow(hwnd); return Err(e) } };
        let _ = SetWindowPos(hwnd, Some(bar), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let c = (w as f32 / k / 2.0, h as f32 / k * 0.7);
        Ok(Dedo { hwnd, surf, k, org: (full[0], full[1]), mon, from: c, to: r(c.0, c.1, 0.0, 0.0), t0: Instant::now(), bye: None })
    } }
    fn now(&self) -> (f32, f32) { let t = (self.t0.elapsed().as_secs_f32() / Self::TRIP).min(1.0); let e = 1.0 - (1.0 - t).powi(3); (self.from.0 + (self.to.cx() - self.from.0) * e, self.from.1 + (self.to.cy() - self.from.1) * e) }
    pub fn go(&mut self, q: I4) { let f = |v: i32, o: i32| (v - o) as f32 / self.k; self.from = self.now(); self.to = r(f(q[0], self.org.0), f(q[1], self.org.1), (q[2] - q[0]) as f32 / self.k, (q[3] - q[1]) as f32 / self.k); self.t0 = Instant::now(); self.bye = None }
    pub fn leave(&mut self) { self.bye.get_or_insert_with(Instant::now); }
    /// Llegado y quieto no hay nada que dibujar.
    pub fn busy(&self) -> bool { self.bye.is_some() || self.t0.elapsed().as_secs_f32() < 1.5 }
    /// `None` cuando ya se ha ido.
    pub fn draw(&mut self, g: &Gfx, acc: Col) -> Option<bool> {
        let t = self.t0.elapsed().as_secs_f32();
        let a = self.bye.map_or(1.0, |b| 1.0 - b.elapsed().as_secs_f32() / 0.35);
        if a <= 0.0 { return None }
        g.begin(&self.surf.target, self.k * 96.0);
        paint(g, acc, self.now(), self.to, t, Self::TRIP, a);
        let ok = g.end().is_ok();
        Some(ok & self.surf.swap.show(1).is_ok())
    }
}
impl Drop for Dedo { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }
/// El marco de lo que va a tocar, la onda al llegar y la flecha.
pub fn paint(g: &Gfx, acc: Col, (x, y): (f32, f32), to: R, t: f32, trip: f32, a: f32) {
    let on = ((t - trip * 0.6) / 0.15).clamp(0.0, 1.0) * (1.0 - ((t - trip - 0.55) / 0.4).clamp(0.0, 1.0)) * a;
    if on > 0.0 && to.w > 2.0 { let q = to.inset(-4.0); let rad = (q.h / 2.0).min(10.0); g.rect(q, rad, acc.a(0.12 * on)); g.stroke(q, rad, 2.0, acc.a(0.9 * on)) }
    let hit = (t - trip) / 0.45;
    if (0.0..1.0).contains(&hit) { g.circle(x, y, 5.0 + 22.0 * hit, 2.5 * (1.0 - hit) + 0.5, acc.a(0.8 * (1.0 - hit) * a)) }
    let p: Vec<(f32, f32)> = [(0.0, 0.0), (0.0, 20.0), (5.2, 15.4), (8.8, 23.4), (12.4, 21.8), (8.9, 14.0), (15.6, 13.6)].iter().map(|p| (x + p.0, y + p.1)).collect();
    for s in 0..3 { let d = 1.0 + s as f32 * 1.2; g.poly(&p.iter().map(|q| (q.0 + 0.6, q.1 + d)).collect::<Vec<_>>(), rgba_black(0.16 * a)) }
    g.poly(&p, acc.a(a));
    let mut edge = p.clone(); edge.push(p[0]);
    g.polyline(&edge, 1.8, WHITE.a(a));
}
fn rgba_black(a: f32) -> Col { Col(0.0, 0.0, 0.0, a) }
