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
        ok & self.surf.swap.show(1).is_ok()
    }
}
impl Drop for Overlay { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }
