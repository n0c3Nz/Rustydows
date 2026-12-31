//! Nuestro Alt + Tab: las ventanas en vivo mientras se mantiene Alt. Tres maneras de verlo: carrusel, cinta y lista.
use crate::gfx::*;
use crate::icons as ic;
use crate::shell;
use crate::state::*;
use crate::ui::*;
use std::collections::HashMap;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const STYLES: [&str; 4] = ["Carrusel", "Cinta", "Lista", "El de Windows"];
#[derive(Clone)]
pub struct Item { pub w: isize, /** De qué app es. */ pub app: String, /** En la lista: cuántas ventanas tiene su app, si están juntas en esta fila. */ pub more: usize, pub name: String, pub title: String, pub icon: String, /** Se le ha pedido que se cierre. */ pub closing: Option<Instant> }
/// Lo que toca el ratón además de las propias ventanas: la X, la flechita que despliega una app y la cabecera para volver.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boton { Cerrar(usize), Abrir(usize), Volver }
/// Miniatura: su asa, el tamaño de la ventana y lo último que se le pidió.
struct Mini { id: isize, size: (f32, f32), was: (RECT, RECT, u8), /** Minimizada: puede no tener imagen, así que lleva su icono debajo. */ icon: bool }
pub struct Alterna { pub hwnd: HWND, surf: Surface, k: f32, w: f32, h: f32, pub items: Vec<Item>, pub sel: usize, /** El puesto elegido sin dar la vuelta: así el carrusel sigue girando hacia el mismo lado. */ goal: i32, pos: Spring, t: f32, pub bye: bool, last: Option<Instant>, minis: HashMap<isize, Mini>, hits: Vec<(R, usize)>, pub need: bool, style: u8,
    /** La primera es la ventana en la que se estaba. */ here: bool, /** Todas las ventanas, de la última usada a la más antigua. En la lista, `items` lleva una por app, o las de la app desplegada. */ all: Vec<Item>, open: Option<String>, flechas: Vec<(R, usize)>, back: Option<R>, /** Por dónde entra la lista al desplegar (de 1 o -1 a 0) y su alto. */ slide: f32, tall: Spring,
    /** La X de cada ventana, y con cuánta fuerza se ve. */ xs: Vec<(R, usize, f32)>, mouse: Option<(f32, f32)>, pub track: bool,
    /** Capa de encima, solo para las X del carrusel: las miniaturas tapan todo lo que se dibuje en la ventana. */ top: Option<(HWND, Surface)> }

/// Centro, escala y opacidad de la carta que está a `d` puestos de la elegida.
fn place(d: f32) -> (f32, f32, f32) {
    let a = d.abs();
    let near = a.min(1.0);
    let far = (a - 1.0).clamp(0.0, 2.0);
    (d.signum() * (322.0 * near + 118.0 * far), 1.0 - 0.26 * near - 0.09 * far, (1.0 - 0.45 * near - 0.22 * far - (a - 2.0).clamp(0.0, 1.0)).max(0.0))
}
/// Tamaño de una carta con esa proporción, dentro de una caja.
fn fit(size: (f32, f32), bw: f32, bh: f32) -> (f32, f32) { let p = (size.0 / size.1.max(1.0)).clamp(0.62, 2.4); if bh * p > bw { (bw, bw / p) } else { (bh * p, bh) } }
/// Dónde queda la elegida al quitar las que no están en `ok`; si se va ella, la siguiente.
fn after(sel: usize, ok: &[bool]) -> usize { let left = ok.iter().filter(|o| **o).count(); ok.iter().take(sel).filter(|o| **o).count().min(left.saturating_sub(1)) }
/// Las filas de la lista: la última ventana usada de cada app o, con una desplegada, todas las suyas.
fn rows(all: &[Item], open: Option<&str>) -> Vec<Item> {
    if let Some(a) = open { return all.iter().filter(|i| i.app == a).map(|i| Item { more: 1, ..i.clone() }).collect() }
    let mut o: Vec<Item> = vec![];
    for i in all { match o.iter_mut().find(|x| x.app == i.app) { Some(x) => x.more += 1, None => o.push(Item { more: 1, ..i.clone() }) } }
    o
}
/// Quita las cerradas. La siguiente ventana de la misma app hereda el puesto, para que las filas no cambien de sitio.
fn gone(all: &mut Vec<Item>, ok: &dyn Fn(isize) -> bool) {
    let mut k = 0;
    while k < all.len() {
        if ok(all[k].w) { k += 1; continue }
        let app = all.remove(k).app;
        if all[..k].iter().any(|i| i.app == app) { continue }
        if let Some(j) = (k..all.len()).find(|j| all[*j].app == app && ok(all[*j].w)) { let i = all.remove(j); all.insert(k, i); k += 1 }
    }
}
/// El puesto siguiente, dando la vuelta.
pub fn turn(sel: usize, n: usize, by: i32) -> usize { if n == 0 { 0 } else { (sel as i32 + by).rem_euclid(n as i32) as usize } }

impl Alterna {
    pub fn new(g: &Gfx, inst: HINSTANCE, work: [i32; 4], k: f32, all: Vec<Item>, now: isize, by: i32, cfg: &Cfg) -> Result<Alterna> { unsafe {
        let (ww, wh) = ((work[2] - work[0]) as f32, (work[3] - work[1]) as f32);
        let k = k.min(ww / 900.0).min(wh / 520.0);
        let (w, h) = ((ww / k).min(1500.0), 500.0f32);
        let (pw, ph) = ((w * k) as i32, (h * k) as i32);
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("RustydowsAlterna"), w!("Rustydows"), WS_POPUP, work[0] + (ww as i32 - pw) / 2, work[1] + (wh as i32 - ph) / 2, pw, ph, None, None, Some(inst), None)?;
        let surf = match Surface::new(g, hwnd, pw as u32, ph as u32, 96.0 * k) { Ok(s) => s, Err(e) => { let _ = DestroyWindow(hwnd); return Err(e) } };
        let items = if cfg.alt == 2 { rows(&all, None) } else { all.clone() };
        // Desde el escritorio, la primera es la última que se usó
        let sel = if items.first().is_some_and(|i| i.w == now) { turn(0, items.len(), by) } else if by > 0 { 0 } else { items.len().saturating_sub(1) };
        let mut minis = HashMap::new();
        for i in &all { if let Ok(id) = DwmRegisterThumbnail(hwnd, shell::h(i.w)) { let s = DwmQueryThumbnailSourceSize(id).unwrap_or_default(); minis.insert(i.w, Mini { id, size: if s.cx > 0 && s.cy > 0 { (s.cx as f32, s.cy as f32) } else { (16.0, 10.0) }, was: Default::default(), icon: IsIconic(shell::h(i.w)).as_bool() || s.cx <= 0 }); } }
        let mut c = Alterna { hwnd, surf, k, w, h, items, sel, goal: sel as i32, pos: Spring::at(sel as f32 * 100.0), t: if cfg.anim == 2 { 1.0 } else { 0.0 }, bye: false, last: None, minis, hits: vec![], need: true, style: cfg.alt, here: all.first().is_some_and(|i| i.w == now), all, open: None, flechas: vec![], back: None, slide: 0.0, tall: Spring::at(0.0), xs: vec![], mouse: None, track: false, top: None };
        if c.style == 0 {
            // Suya, para ir siempre justo por encima; los clics la atraviesan
            let t = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST, w!("RustydowsZonas"), w!("Rustydows"), WS_POPUP, work[0] + (ww as i32 - pw) / 2, work[1] + (wh as i32 - ph) / 2, pw, ph, Some(hwnd), None, Some(inst), None)?;
            match Surface::new(g, t, pw as u32, ph as u32, 96.0 * k) { Ok(s) => c.top = Some((t, s)), Err(e) => { let _ = DestroyWindow(t); return Err(e) } }
        }
        Ok(c)
    } }
    pub fn show(&self) { unsafe { for w in [Some(self.hwnd), self.top.as_ref().map(|t| t.0)].into_iter().flatten() { let _ = ShowWindow(w, SW_SHOWNOACTIVATE); let _ = SetWindowPos(w, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }
    /// El botón que hay en ese punto.
    fn button(&self, p: Option<(f32, f32)>) -> Option<Boton> {
        let (x, y) = p?;
        if self.back.is_some_and(|b| b.has(x, y)) { return Some(Boton::Volver) }
        if let Some(h) = self.flechas.iter().find(|h| h.0.has(x, y)) { return Some(Boton::Abrir(h.1)) }
        self.xs.iter().rev().find(|h| h.0.inset(-3.0).has(x, y)).map(|h| Boton::Cerrar(h.1))
    }
    pub fn press(&self, px: i32, py: i32) -> Option<Boton> { self.button(Some((px as f32 / self.k, py as f32 / self.k))) }
    /// El ratón se ha movido por encima, o se ha ido.
    pub fn over(&mut self, p: Option<(i32, i32)>) { let was = self.button(self.mouse); self.mouse = p.map(|p| (p.0 as f32 / self.k, p.1 as f32 / self.k)); if self.button(self.mouse) != was { self.need = true } }
    fn mark(&mut self, w: isize, t: Option<Instant>) { for i in self.all.iter_mut().chain(self.items.iter_mut()).filter(|i| i.w == w) { i.closing = t } self.need = true }
    pub fn close(&mut self, k: usize) { if let Some(w) = self.items.get(k).map(|i| i.w) { self.mark(w, Some(Instant::now())); shell::close(w) } }
    fn go(&mut self, sel: usize) { self.sel = sel; self.goal = sel as i32; self.pos.v = sel as f32 * 100.0; self.need = true }
    /// Despliega las ventanas de esa app, si tiene más de una.
    pub fn unfold(&mut self, k: usize) {
        let Some(i) = self.items.get(k).filter(|i| i.more > 1) else { return };
        let app = i.app.clone();
        // En la app en la que ya se está, la primera es la que se tiene delante: se propone la otra
        let here = k == 0 && self.here;
        self.items = rows(&self.all, Some(&app));
        self.open = Some(app);
        self.slide = 1.0;
        self.go(here as usize)
    }
    /// Vuelve a la lista de apps.
    pub fn fold(&mut self) {
        let Some(app) = self.open.take() else { return };
        self.items = rows(&self.all, None);
        self.slide = -1.0;
        self.go(self.items.iter().position(|i| i.app == app).unwrap_or(0))
    }
    /// Flechas de los lados: en la lista despliegan y pliegan; en las demás, pasan de ventana.
    pub fn side(&mut self, by: i32) { if self.style != 2 { self.step(by) } else if by > 0 { self.unfold(self.sel) } else { self.fold() } }
    #[cfg(debug_assertions)]
    pub fn arrow_px(&self, k: usize) -> Option<(i32, i32)> { let q = if k == 99 { self.back? } else { self.flechas.iter().find(|x| x.1 == k)?.0 }; Some(((q.cx() * self.k) as i32, (q.cy() * self.k) as i32)) }
    #[cfg(debug_assertions)]
    pub fn cross_px(&self, k: usize) -> Option<(i32, i32)> { self.xs.iter().find(|x| x.1 == k).map(|x| ((x.0.cx() * self.k) as i32, (x.0.cy() * self.k) as i32)) }
    pub fn at(&self, px: i32, py: i32) -> Option<usize> { let (x, y) = (px as f32 / self.k, py as f32 / self.k); self.hits.iter().rev().find(|h| h.0.has(x, y)).map(|h| h.1) }
    pub fn step(&mut self, by: i32) { let n = self.items.len(); self.goal += by; self.sel = turn(self.sel, n, by); self.need = true }
    /// Quita las que ya no existen, y atiende a las que se están cerrando.
    pub fn prune(&mut self) {
        let dead: Vec<isize> = self.all.iter().map(|i| i.w).filter(|w| !shell::is_task(shell::h(*w))).collect();
        if !dead.is_empty() {
            let alive = |w: isize| !dead.contains(&w);
            self.here &= self.all.first().is_some_and(|i| alive(i.w));
            // La elegida se queda donde estaba, sin que el carrusel dé un salto
            let slip = self.pos.v - self.goal as f32 * 100.0;
            if self.style != 2 {
                let ok: Vec<bool> = self.items.iter().map(|i| alive(i.w)).collect();
                self.sel = after(self.sel, &ok);
                self.all.retain(|i| alive(i.w));
                self.items = self.all.clone()
            } else {
                gone(&mut self.all, &alive);
                if self.open.as_ref().is_some_and(|a| !self.all.iter().any(|i| i.app == *a)) { self.open = None; self.slide = -1.0 }
                // Cerrada una de varias, su fila sigue ahí con la siguiente
                let ok: Vec<bool> = self.items.iter().map(|i| if self.open.is_some() { alive(i.w) } else { self.all.iter().any(|a| a.app == i.app) }).collect();
                self.items = rows(&self.all, self.open.as_deref());
                self.sel = after(self.sel, &ok).min(self.items.len().saturating_sub(1))
            }
            self.goal = self.sel as i32; self.pos.v = self.sel as f32 * 100.0 + slip;
            let i = &self.all;
            self.minis.retain(|w, m| { let ok = i.iter().any(|i| i.w == *w); if !ok { unsafe { let _ = DwmUnregisterThumbnail(m.id); } } ok });
            self.need = true
        }
        for k in 0..self.items.len() {
            let Some(t) = self.items[k].closing else { continue };
            // Tiene un cuadro abierto (¿guardar los cambios?): se elige, para que al soltar Alt se llegue a él
            let asks = unsafe { !windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(shell::h(self.items[k].w)).as_bool() };
            if asks { self.sel = k; self.goal = k as i32 }
            if asks || t.elapsed().as_millis() > 2500 { self.mark(self.items[k].w, None) }
        }
    }
    pub fn closing(&self) -> bool { self.items.iter().any(|i| i.closing.is_some()) }
    /// Devuelve si se ha podido dibujar; `None` cuando ha terminado de irse.
    pub fn render(&mut self, g: &Gfx, st: &State, a: &Assets) -> Option<bool> {
        let dt = self.last.map_or(0.0, |l| l.elapsed().as_secs_f32().min(0.034));
        self.last = Some(Instant::now());
        let still = st.cfg.anim == 2;
        if self.bye { self.t -= dt / 0.11; if self.t <= 0.0 || still { return None } } else { self.t = (self.t + dt / 0.13).min(1.0) }
        self.pos.to = if self.wraps() { self.goal as f32 } else { self.sel as f32 } * 100.0;
        let moving = self.pos.step(dt, if still { 2 } else { 1 });
        if still { self.slide = 0.0 } else { self.slide -= self.slide.signum() * (dt / 0.16).min(self.slide.abs()) }
        let grow = self.tall.v > 0.0 && self.tall.step(dt, if still { 2 } else { 1 });
        self.need = moving || grow || self.slide != 0.0 || self.t < 1.0 || self.bye;
        if !self.need { self.last = None }
        let e = 1.0 - (1.0 - self.t).powi(3);
        g.begin(&self.surf.target, self.k * 96.0);
        let hot = self.button(self.mouse);
        self.hits.clear(); self.xs.clear(); self.flechas.clear(); self.back = None;
        g.push(r(0.0, 0.0, self.w, self.h), 0.0, e, None);
        let mut i = Inter { mouse: (-1.0, -1.0), ..Default::default() };
        let u = Ui { g, st, a, i: &mut i, ox: 0.0, oy: 0.0, live: false, acc: accent(&st.cfg), clip: None, d: 0 };
        // Lo que enseña cada miniatura: hueco entero, trozo a la vista y opacidad
        let mut show: Vec<(isize, R, R, f32)> = vec![];
        match self.style { 1 => self.ribbon(&u, &mut show), 2 => self.list(&u, &mut show, hot), _ => self.carousel(&u, &mut show) }
        if self.top.is_none() { self.crosses(g) }
        g.pop();
        let mut ok = g.end().is_ok();
        if let Some((_, s)) = &self.top {
            g.begin(&s.target, self.k * 96.0);
            g.push(r(0.0, 0.0, self.w, self.h), 0.0, e, None);
            self.crosses(g);
            g.pop();
            ok &= g.end().is_ok();
        }
        for (w, m) in &mut self.minis { unsafe {
            let (dst, src, op) = show.iter().find(|s| s.0 == *w).map_or((RECT::default(), RECT::default(), 0), |(_, q, v, op)| {
                // La ventana llena el hueco; lo que sobra, por igual a los lados
                let f = (q.w / m.size.0).max(q.h / m.size.1);
                let (x0, y0) = (q.cx() - m.size.0 * f / 2.0, q.cy() - m.size.1 * f / 2.0);
                let px = |v: f32| (v * self.k).round() as i32;
                let s = |v: f32, o: f32| ((v - o) / f).round() as i32;
                (RECT { left: px(v.x), top: px(v.y), right: px(v.x + v.w), bottom: px(v.y + v.h) }, RECT { left: s(v.x, x0).max(0), top: s(v.y, y0).max(0), right: s(v.x + v.w, x0).min(m.size.0 as i32), bottom: s(v.y + v.h, y0).min(m.size.1 as i32) }, (op * e * if self.items.iter().any(|i| i.w == *w && i.closing.is_some()) { 0.35 } else { 1.0 } * 255.0) as u8)
            });
            let on = op > 2 && dst.right - dst.left > 3 && dst.bottom - dst.top > 3 && src.right > src.left && src.bottom > src.top;
            let now = if on { (dst, src, op) } else { Default::default() };
            if now == m.was { continue }
            m.was = now;
            let _ = DwmUpdateThumbnailProperties(m.id, &DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | if on { DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY } else { 0 }, rcDestination: dst, rcSource: src, opacity: op, fVisible: on.into(), ..Default::default() });
        } }
        // La de encima, sin esperar: ya marca el paso la otra
        let ok = ok & self.top.as_ref().is_none_or(|t| t.1.swap.show(0).is_ok()) & self.surf.swap.show(1).is_ok();
        self.need |= self.missed();
        Some(ok)
    }
    pub fn missed(&self) -> bool { self.surf.swap.missed() || self.top.as_ref().is_some_and(|t| t.1.swap.missed()) }
    fn crosses(&self, g: &Gfx) {
        let on = self.button(self.mouse);
        for (q, k, op) in &self.xs {
            let hot = on == Some(Boton::Cerrar(*k));
            let op = if self.items[*k].closing.is_some() { op * 0.4 } else { *op };
            g.disc(q.cx(), q.cy(), q.w / 2.0, if hot { RED.a(op) } else { Col::hex(0x0B0C0E).a(0.78 * op) });
            if !hot { g.circle(q.cx(), q.cy(), q.w / 2.0 - 0.5, 1.0, wa(0.22 * op)) }
            g.icon(ic::X, q.cx(), q.cy(), q.w * 0.52, WHITE.a(op));
        }
    }
    fn wraps(&self) -> bool { self.style == 0 && self.items.len() > 2 }
    /// A cuántos puestos queda la carta `k`, por el camino más corto, y cuánto se ve al cambiar de lado.
    fn away(&self, k: usize) -> (f32, f32) {
        let (n, d) = (self.items.len() as f32, k as f32 - self.pos.v / 100.0);
        if !self.wraps() { return (d, 1.0) }
        let d = (d + n / 2.0).rem_euclid(n) - n / 2.0;
        (d, ((n / 2.0 - d.abs()) / 0.5).clamp(0.0, 1.0))
    }
    fn size_of(&self, w: isize) -> (f32, f32) { self.minis.get(&w).map_or((16.0, 10.0), |m| m.size) }
    fn card(&self, u: &Ui, q: R, k: usize, on: bool, op: f32) {
        let g = u.g;
        for s in 1..7 { g.rect(q.inset(-(s as f32) * 1.6).off(0.0, 3.0), 14.0 + s as f32 * 1.6, Col(0.0, 0.0, 0.0, 0.05 * op)) }
        g.rect(q, 14.0, Col::hex(0x0B0C0E).a(op));
        g.stroke(q.inset(0.5), 13.5, 1.0, wa(0.16 * op));
        if on { g.stroke(q.inset(1.0), 13.0, 2.0, u.acc.a(op)) }
        // Con las de los lados a media luz, el icono se vería a través
        if self.minis.get(&self.items[k].w).is_none_or(|m| m.icon) { u.app_icon(&self.items[k].icon, q.cx(), q.cy(), (q.h * 0.26).min(56.0)) }
    }
    fn name(&self, u: &Ui, cx: f32, y: f32) {
        let (g, Some(i)) = (u.g, self.items.get(self.sel)) else { return };
        let sub = if i.title.is_empty() || i.title.eq_ignore_ascii_case(&i.name) { "" } else { &i.title };
        let nw = g.measure(&i.name, 14.0, 600).min(260.0);
        let sw = if sub.is_empty() { 0.0 } else { g.measure(sub, 13.0, 400).min(340.0) + 10.0 };
        let q = r(cx - (nw + sw + 58.0) / 2.0, y, nw + sw + 58.0, 38.0);
        g.rect(q, 19.0, tone(&u.st.cfg).a(0.97));
        g.stroke(q.inset(0.5), 18.5, 1.0, wa(0.10));
        u.app_icon(&i.icon, q.x + 23.0, q.cy(), 20.0);
        g.text(&i.name, r(q.x + 41.0, q.y, nw + 2.0, q.h), 14.0, 600, WHITE, 0);
        g.text(sub, r(q.x + 51.0 + nw, q.y, sw, q.h), 13.0, 400, DIM, 0);
    }
    fn dots(&self, u: &Ui, cx: f32, y: f32) {
        let n = self.items.len();
        if n < 2 || n > 24 { return }
        let w = n as f32 * 12.0 + 26.0;
        u.g.rect(r(cx - w / 2.0, y, w, 16.0), 8.0, tone(&u.st.cfg).a(0.97));
        let mut x = cx - w / 2.0 + 10.0;
        for k in 0..n { let on = (1.0 - self.away(k).0.abs()).max(0.0); let z = 5.0 + 11.0 * on; u.g.rect(r(x, y + 5.5, z, 5.0), 2.5, wa(0.30).mix(u.acc, on)); x += z + 7.0 }
    }
    fn carousel(&mut self, u: &Ui, show: &mut Vec<(isize, R, R, f32)>) {
        let (cx, cy) = (self.w / 2.0, 208.0);
        // De izquierda a derecha: hueco, opacidad, distancia y carta
        let mut v: Vec<(R, f32, f32, usize)> = (0..self.items.len()).filter_map(|k| {
            let (d, seen) = self.away(k);
            let (x, z, op) = place(d);
            let (w, h) = fit(self.size_of(self.items[k].w), 540.0 * z, 318.0 * z);
            (op * seen > 0.01).then(|| (r(cx + x - w / 2.0, cy - h / 2.0, w, h), op * seen, d, k))
        }).collect();
        v.sort_by(|a, b| a.2.total_cmp(&b.2));
        let front = (0..v.len()).min_by(|a, b| v[*a].2.abs().total_cmp(&v[*b].2.abs())).unwrap_or(0);
        let mut order: Vec<usize> = (0..v.len()).collect();
        order.sort_by(|a, b| v[*b].2.abs().total_cmp(&v[*a].2.abs()));
        for j in order {
            let (q, op, _, k) = v[j];
            self.card(u, q, k, false, (op * 3.2).min(1.0));
            // Las miniaturas van por encima de todo lo dibujado: se recorta lo que tapa la carta de delante
            let z = q.inset(5.0);
            let mut s = z;
            if j < front { let n = v[j + 1].0; s.w = (n.x - 1.0 - s.x).min(s.w) } else if j > front { let n = v[j - 1].0; let x = (n.x + n.w + 1.0).max(s.x); s.w -= x - s.x; s.x = x }
            if s.w > 2.0 { show.push((self.items[k].w, z, s, op)) }
            // En la esquina de lo que se ve: a las de la izquierda, la de delante les tapa la suya
            let d = if j == front { 30.0 } else { 24.0 };
            if s.w > d + 14.0 { self.xs.push((r(s.x + s.w - d - 7.0, s.y + 7.0, d, d), k, if j == front { 1.0 } else { (op * 1.6).min(1.0) })) }
            self.hits.push((q, k));
        }
        self.name(u, cx, cy + 178.0);
        self.dots(u, cx, cy + 226.0);
    }
    fn ribbon(&mut self, u: &Ui, show: &mut Vec<(isize, R, R, f32)>) {
        let g = u.g;
        let v: Vec<f32> = self.items.iter().map(|i| fit(self.size_of(i.w), 300.0, 168.0).0.max(130.0)).collect();
        let total = v.iter().sum::<f32>() + 14.0 * v.len() as f32 - 14.0;
        let w = (total + 36.0).min(self.w - 24.0);
        let q = r((self.w - w) / 2.0, 104.0, w, 240.0);
        for s in 1..7 { g.rect(q.inset(-(s as f32) * 1.6).off(0.0, 3.0), 24.0 + s as f32 * 1.6, Col(0.0, 0.0, 0.0, 0.05)) }
        g.rect(q, 24.0, tone(&u.st.cfg).a(0.97));
        g.stroke(q.inset(0.5), 23.5, 1.0, wa(0.10));
        // La elegida, siempre a la vista
        let at = (self.pos.v / 100.0).clamp(0.0, v.len().saturating_sub(1) as f32);
        let mid = |k: usize| v[..k].iter().sum::<f32>() + 14.0 * k as f32 + v[k] / 2.0;
        let (a, b) = (at.floor() as usize, at.ceil() as usize);
        if v.is_empty() { return }
        let c = mid(a) + (mid(b) - mid(a)) * at.fract();
        let off = (c - (w - 36.0) / 2.0).clamp(0.0, (total + 36.0 - w).max(0.0));
        let view = q.inset(10.0);
        g.push(view, 14.0, 1.0, None);
        let mut x = q.x + 18.0 - off;
        for (k, cw) in v.iter().enumerate() {
            let c = r(x, q.y + 18.0, *cw, 204.0);
            x += cw + 14.0;
            if c.x > view.x + view.w || c.x + c.w < view.x { continue }
            let on = k == self.sel;
            g.rect(c.inset(-6.0), 16.0, wa(if on { 0.12 } else { 0.0 }));
            if on { g.stroke(c.inset(-5.0), 15.0, 2.0, u.acc) }
            let i = &self.items[k];
            u.app_icon(&i.icon, c.x + 10.0, c.y + 12.0, 18.0);
            g.text(if i.title.is_empty() { &i.name } else { &i.title }, r(c.x + 25.0, c.y, c.w - 52.0, 24.0), 12.5, 600, if on { WHITE } else { wa(0.75) }, 0);
            let z = r(c.x, c.y + 32.0, c.w, 170.0);
            g.rect(z, 8.0, wa(0.05));
            u.app_icon(&i.icon, z.cx(), z.cy(), 40.0);
            let (x0, x1) = (z.x.max(view.x), (z.x + z.w).min(view.x + view.w));
            show.push((i.w, z, r(x0, z.y, x1 - x0, z.h), 1.0));
            let b = r(c.x + c.w - 23.0, c.y, 23.0, 23.0);
            if b.x >= view.x && b.x + b.w <= view.x + view.w { self.xs.push((b, k, 1.0)) }
            self.hits.push((c.inset(-6.0), k));
        }
        g.pop();
        self.name(u, self.w / 2.0, 360.0);
    }
    fn list(&mut self, u: &Ui, show: &mut Vec<(isize, R, R, f32)>, hot: Option<Boton>) {
        let g = u.g;
        const LINE: f32 = 44.0;
        // Con una app desplegada, arriba va su nombre y la vuelta
        let head = if self.open.is_some() { 46.0 } else { 0.0 };
        let n = self.items.len().clamp(1, if head > 0.0 { 8 } else { 9 });
        self.tall.to = (n as f32 * LINE + 24.0 + head).max(290.0);
        if self.tall.v == 0.0 { self.tall.v = self.tall.to }
        self.need |= (self.tall.v - self.tall.to).abs() > 0.5;
        let h = self.tall.v;
        let q = r(self.w / 2.0 - 420.0, (self.h - h) / 2.0, 840.0, h);
        for s in 1..7 { g.rect(q.inset(-(s as f32) * 1.6).off(0.0, 3.0), 24.0 + s as f32 * 1.6, Col(0.0, 0.0, 0.0, 0.05)) }
        g.rect(q, 24.0, tone(&u.st.cfg).a(0.97));
        g.stroke(q.inset(0.5), 23.5, 1.0, wa(0.10));
        // Entra por la derecha al desplegar y por la izquierda al volver
        let (dx, seen) = (26.0 * self.slide * self.slide.abs(), 1.0 - self.slide.abs());
        if let (true, Some(i)) = (head > 0.0, self.items.first()) {
            let c = r(q.x + 12.0, q.y + 12.0, 372.0, 38.0);
            g.push(c, 12.0, seen, None);
            if hot == Some(Boton::Volver) { g.rect(c, 12.0, wa(0.08)) }
            g.icon(ic::CHEVRON_LEFT, c.x + 24.0 + dx, c.cy(), 17.0, wa(0.8));
            u.app_icon(&i.icon, c.x + 54.0 + dx, c.cy(), 20.0);
            let t = format!("{} ventanas", self.items.len());
            let t = if self.items.len() == 1 { "1 ventana" } else { t.as_str() };
            let tw = g.measure(t, 12.5, 400);
            g.text(&i.name, r(c.x + 72.0 + dx, c.y, c.w - tw - 100.0, c.h), 13.5, 600, WHITE, 0);
            g.text(t, r(c.x + c.w - tw - 14.0 + dx, c.y, tw + 2.0, c.h), 12.5, 400, DIM, 0);
            g.pop();
            self.back = Some(c)
        }
        let at = self.pos.v / 100.0;
        let off = (at - (n as f32 - 1.0) / 2.0).clamp(0.0, (self.items.len() - n.min(self.items.len())) as f32) * LINE;
        let view = r(q.x + 12.0, q.y + 12.0 + head, 372.0, h - 24.0 - head);
        // Las X quedan en columna aunque solo algunas filas tengan flechita
        let side = if self.items.iter().any(|i| i.more > 1) { 48.0 } else { 0.0 };
        g.push(view, 14.0, seen, None);
        g.rect(r(view.x, view.y + at * LINE - off, view.w, LINE - 2.0), 14.0, wa(0.13));
        for (k, i) in self.items.iter().enumerate() {
            let c = r(view.x, view.y + k as f32 * LINE - off, view.w, LINE - 2.0);
            if c.y > view.y + view.h || c.y + c.h < view.y { continue }
            let whole = c.y >= view.y - 1.0 && c.y + c.h <= view.y + view.h + 1.0;
            u.app_icon(&i.icon, c.x + 24.0 + dx, c.cy(), 24.0);
            if head > 0.0 {
                g.text(if i.title.is_empty() { &i.name } else { &i.title }, r(c.x + 46.0 + dx, c.y, c.w - 88.0, c.h), 13.5, 500, if k == self.sel { WHITE } else { wa(0.8) }, 0)
            } else {
                let nw = g.measure(&i.name, 13.5, 600).min(170.0);
                g.text(&i.name, r(c.x + 46.0 + dx, c.y, nw + 2.0, c.h), 13.5, 600, WHITE, 0);
                if !i.title.eq_ignore_ascii_case(&i.name) { g.text(&i.title, r(c.x + 56.0 + nw + dx, c.y, c.w - nw - 98.0 - side, c.h), 12.5, 400, DIM, 0) }
            }
            if whole && i.more > 1 {
                // Cuántas hay, y la flechita
                let b = r(c.x + c.w - 52.0, c.cy() - 13.0, 44.0, 26.0);
                let on = hot == Some(Boton::Abrir(k));
                g.rect(b, 13.0, if on { u.acc.a(0.95) } else { wa(if k == self.sel { 0.14 } else { 0.08 }) });
                let ink = if on { if u.acc.luma() > 0.45 { INK } else { WHITE } } else { wa(0.85) };
                g.text(&if i.more > 99 { "99".into() } else { i.more.to_string() }, r(b.x + 4.0, b.y, 20.0, b.h), 12.0, 600, ink, 1);
                g.icon(ic::CHEVRON_RIGHT, b.x + 31.0, b.cy(), 14.0, ink);
                // Se acierta aunque no se apunte fino: toda la esquina de la fila
                self.flechas.push((r(b.x - 3.0, c.y, 55.0, c.h), k))
            }
            if whole { self.xs.push((r(c.x + c.w - 34.0 - side, c.cy() - 12.0, 24.0, 24.0), k, seen)) }
            self.hits.push((c, k));
        }
        g.pop();
        if let Some(i) = self.items.get(self.sel) {
            let b = r(q.x + 398.0, q.y + 14.0, 428.0, h - 28.0);
            let (w, hh) = fit(self.size_of(i.w), b.w, b.h);
            let z = r(b.cx() - w / 2.0, b.cy() - hh / 2.0, w, hh);
            g.rect(z, 10.0, wa(0.06));
            u.app_icon(&i.icon, z.cx(), z.cy(), 56.0);
            show.push((i.w, z, z, 1.0));
        }
    }
}
impl Drop for Alterna { fn drop(&mut self) { unsafe { for m in self.minis.values() { let _ = DwmUnregisterThumbnail(m.id); } if let Some((t, _)) = &self.top { let _ = DestroyWindow(*t); } let _ = DestroyWindow(self.hwnd); } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn vuelta() { assert_eq!((turn(0, 4, -1), turn(3, 4, 1), turn(0, 0, 1), turn(1, 4, 1)), (3, 0, 0, 2)) }
    #[test] fn al_cerrar() {
        // Otra de antes, la elegida, la última, y todas
        assert_eq!((after(2, &[false, true, true]), after(1, &[true, false, true]), after(2, &[true, true, false]), after(1, &[false, false])), (1, 1, 1, 0));
        assert_eq!(after(1, &[true, true, false]), 1)
    }
    fn it(w: isize, app: &str) -> Item { Item { w, app: app.into(), more: 1, name: app.into(), title: String::new(), icon: String::new(), closing: None } }
    #[test] fn por_apps() {
        let mut all = vec![it(1, "a"), it(2, "b"), it(3, "a"), it(4, "c"), it(5, "b"), it(6, "a")];
        let see = |v: &[Item], o: Option<&str>| rows(v, o).iter().map(|i| (i.w, i.more)).collect::<Vec<_>>();
        assert_eq!(see(&all, None), [(1, 3), (2, 2), (4, 1)]);
        assert_eq!(see(&all, Some("a")), [(1, 1), (3, 1), (6, 1)]);
        // Al cerrar la que se veía, su app sigue en el mismo puesto con la siguiente
        gone(&mut all, &|w| w != 2);
        assert_eq!(see(&all, None), [(1, 3), (5, 1), (4, 1)]);
        gone(&mut all, &|w| w != 1 && w != 3 && w != 4);
        assert_eq!(see(&all, None), [(6, 1), (5, 1)]);
        gone(&mut all, &|_| false);
        assert!(all.is_empty())
    }
    #[test] fn cartas() {
        // La elegida va entera; las demás, más lejos, más pequeñas y más apagadas
        assert_eq!(place(0.0), (0.0, 1.0, 1.0));
        let v: Vec<_> = [0.0f32, 0.5, 1.0, 1.5, 2.0, 2.5].iter().map(|d| place(*d)).collect();
        assert!(v.windows(2).all(|p| p[1].0 > p[0].0 && p[1].1 < p[0].1 && p[1].2 < p[0].2));
        assert_eq!(place(3.0).2, 0.0);
        assert_eq!(fit((1920.0, 1080.0), 540.0, 318.0).0, 540.0);
        assert!(fit((400.0, 1600.0), 540.0, 318.0).0 > 190.0);
    }
}
