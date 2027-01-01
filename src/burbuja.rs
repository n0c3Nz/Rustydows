//! Burbuja pequeña en una esquina: lo que hay que decir mientras un juego o un vídeo ocupan la pantalla y la barra está escondida.
use crate::gfx::*;
use crate::icons as ic;
use crate::state::*;
use crate::ui::*;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 340.0;
const H: f32 = 68.0;
/// Hueco para que no toque el borde.
const AIR: f32 = 12.0;
const IN: f32 = 0.22;

/// Lo que se enseña: un aviso o el volumen. El volumen manda, que es lo que se acaba de tocar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Que { Aviso, Nivel }
pub fn what(st: &State) -> Option<Que> {
    if st.osd.until.is_some() { return Some(Que::Nivel) }
    st.toast.as_ref().filter(|t| matches!(t.kind, ToastKind::Notif | ToastKind::Code | ToastKind::Info)).map(|_| Que::Aviso)
}
/// Esquinas: arriba a la derecha, arriba a la izquierda, abajo a la derecha y abajo a la izquierda. Con 4, ninguna.
pub const NONE: u8 = 4;
fn left(c: u8) -> bool { c % 2 == 1 }
fn low(c: u8) -> bool { c >= 2 }

pub struct Burbuja { pub hwnd: HWND, surf: Surface, pub mon: isize, k: f32, corner: u8, v: f32, t: Instant, last: Option<Que>, w: f32, rgn: (i32, i32), pub need: bool }
impl Burbuja {
    pub fn new(g: &Gfx, inst: HINSTANCE, mon: isize, m: RECT, k: f32, corner: u8) -> Result<Burbuja> { unsafe {
        let (w, h, a) = ((W * k) as i32, (H * k) as i32, (AIR * k) as i32);
        let x = if left(corner) { m.left + a } else { m.right - a - w };
        let y = if low(corner) { m.bottom - a - h } else { m.top + a };
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST, w!("RustydowsBurbuja"), w!("Rustydows"), WS_POPUP, x, y, w, h, None, None, Some(inst), None)?;
        let surf = match Surface::new(g, hwnd, w as u32, h as u32, 96.0 * k) { Ok(s) => s, Err(e) => { let _ = DestroyWindow(hwnd); return Err(e) } };
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        Ok(Burbuja { hwnd, surf, mon, k, corner, v: 0.0, t: Instant::now(), last: None, w: 0.0, rgn: (0, 0), need: true })
    } }
    /// `None` cuando ya se ha ido del todo; si no, si se ha podido dibujar.
    pub fn draw(&mut self, g: &Gfx, st: &State, a: &Assets) -> Option<bool> {
        let dt = self.t.elapsed().as_secs_f32().min(0.05);
        self.t = Instant::now();
        let now = what(st);
        if now.is_some() { self.last = now }
        let to = now.is_some() as u8 as f32;
        let step = if st.cfg.anim == 2 { 1.0 } else { dt / IN };
        self.v = if to > self.v { (self.v + step).min(1.0) } else { (self.v - step).max(0.0) };
        if self.v <= 0.0 && now.is_none() { return None }
        let q = self.last?;
        let w = width(g, st, q);
        self.w = w;
        let e = 1.0 - (1.0 - self.v).powi(3);
        let h = if q == Que::Nivel { 40.0 } else { 52.0 };
        // Entra desde su lado, sin cruzar la pantalla
        let x = if left(self.corner) { 2.0 - 26.0 * (1.0 - e) } else { W - w - 2.0 + 26.0 * (1.0 - e) };
        let b = r(x, if low(self.corner) { H - h - 2.0 } else { 2.0 }, w, h);
        g.begin(&self.surf.target, self.k * 96.0);
        g.push(r(0.0, 0.0, W, H), 0.0, e, None);
        base(g, &st.cfg, b, (h / 2.0).min(20.0));
        g.shift(b.x, b.y);
        let mut i = Inter { mouse: (-1.0, -1.0), ..Default::default() };
        let mut u = Ui { g, st, a, i: &mut i, ox: b.x, oy: b.y, live: false, acc: accent(&st.cfg), clip: None, d: 0 };
        paint(&mut u, q, w, h);
        g.shift(0.0, 0.0);
        g.pop();
        let ok = g.end().is_ok() & self.surf.swap.show(1).is_ok();
        self.need = self.v != to || self.surf.swap.missed();
        // Solo la burbuja recibe clics
        let z = ((b.x.max(0.0) * self.k) as i32, (w * self.k) as i32);
        if z != self.rgn { self.rgn = z; unsafe { let t = (b.y * self.k) as i32; SetWindowRgn(self.hwnd, Some(CreateRectRgn(z.0 - 2, t - 2, z.0 + z.1 + 4, t + (h * self.k) as i32 + 4)), false); } }
        Some(ok)
    }
}
impl Drop for Burbuja { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }

fn lines(t: &Toast) -> (String, String) {
    let one = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    match t.kind {
        ToastKind::Code => (one(&t.title), if t.copied { "Copiado".into() } else { format!("{} · pulsa para copiarlo", one(&t.app)) }),
        _ => { let b = one(&t.body); (one(&t.title), if b.is_empty() { one(&t.app) } else { b }) }
    }
}
fn width(g: &Gfx, st: &State, q: Que) -> f32 {
    match (q, &st.toast) {
        (Que::Nivel, _) => 200.0,
        (_, Some(t)) => { let (a, b) = lines(t); (g.measure(&a, 13.5, 600).max(g.measure(&b, 12.0, 400)) + 66.0).clamp(150.0, W - 4.0) }
        _ => 150.0,
    }
}
fn paint(u: &mut Ui, q: Que, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    let c = h / 2.0;
    match (q, &st.toast) {
        (Que::Nivel, _) => {
            let o = &st.osd;
            match &o.icon { Some(k) => u.app_icon(k, 22.0, c, 22.0), None => g.icon(if o.bright { ic::SUN } else { vol_icon(o.value, o.muted) }, 22.0, c, 16.0, WHITE) }
            let bw = w - 44.0 - 46.0;
            g.rect(r(44.0, c - 3.0, bw, 6.0), 3.0, wa(0.2));
            g.rect(r(44.0, c - 3.0, (bw * o.value).max(6.0), 6.0), 3.0, if o.muted { DIM } else { WHITE });
            g.text(&format!("{}", (o.value * 100.0).round()), r(w - 44.0, 0.0, 30.0, h), 13.0, 600, WHITE, 2)
        }
        (_, Some(t)) => {
            let (a, b) = lines(t);
            u.app_icon(&t.icon, 27.0, c, 30.0);
            g.text(&a, r(50.0, c - 19.0, w - 62.0, 20.0), 13.5, 600, if t.copied { GREEN } else { WHITE }, 0);
            g.text(&b, r(50.0, c, w - 62.0, 17.0), 12.0, 400, wa(0.75), 0)
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn esquinas() { assert_eq!([0u8, 1, 2, 3].map(|c| (left(c), low(c))), [(false, false), (true, false), (false, true), (true, true)]) }
    #[test] fn que_se_dice() {
        let t = |kind, title: &str, body: &str| Toast { kind, icon: String::new(), app: "Correo".into(), title: title.into(), body: body.into(), more: 0.0, copied: false, until: Instant::now() };
        assert_eq!(lines(&t(ToastKind::Notif, "Maya", "¿Quedamos\na las 12?")), ("Maya".into(), "¿Quedamos a las 12?".into()));
        assert_eq!(lines(&t(ToastKind::Notif, "Maya", "")).1, "Correo");
        assert!(lines(&t(ToastKind::Code, "123456", "")).1.contains("copiarlo"));
    }
}
