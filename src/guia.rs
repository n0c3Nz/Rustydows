//! Lo que la IA enseña encima de la pantalla: el sitio que hay que pulsar, brillando, con un cuadro que dice qué hacer y para qué; o un cuadro suelto.
//! No recibe clics ni foco: se pulsa a través. Solo se dibuja mientras algo cambia.
use crate::gfx::*;
use crate::ui::{DIM, INK};
use crate::zones::I4;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Lo que se pide enseñar. `q`: qué se señala, en píxeles de pantalla; sin él, un cuadro suelto en `zona` (0 a 1).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Cartel { pub texto: String, pub para: String, pub q: Option<I4>, pub w: isize, pub zona: (f32, f32), pub pantalla: Option<crate::habla::Donde>, pub secs: u32, /** Sin quitar los que ya hay. */ pub mas: bool, /** Cómo se llama lo señalado. */ pub nombre: String, /** Es para escribir: pulsarlo no es haber acabado. */ pub campo: bool }
/// Lo que ha hecho la persona con un clic: lo señalado, u otra cosa del mismo programa.
#[derive(Clone, PartialEq, Debug)]
pub enum Toque { Dado(String), Otra(String) }
/// Cuántos a la vez, como mucho.
const MAX: usize = 6;
const ANCHO: f32 = 310.0;
/// Cuándo se señaló algo por última vez: entonces «siguiente» es el paso, no la canción.
static ULTIMA: Mutex<Option<Instant>> = Mutex::new(None);
fn apunta(t: Option<Instant>) { if let Ok(mut u) = ULTIMA.lock() { *u = t } }
/// ¿Le está pidiendo el paso siguiente de la guía?
pub fn sigue<T: AsRef<str>>(w: &[T]) -> bool { ULTIMA.lock().is_ok_and(|u| u.is_some_and(|t| t.elapsed().as_secs() < 300)) && paso(&crate::directo::flat(&w.iter().map(|w| w.as_ref()).collect::<Vec<_>>().join(" "))) }
fn paso(t: &str) -> bool {
    let w: Vec<&str> = t.split(' ').collect();
    w.iter().any(|w| matches!(*w, "siguiente" | "sigue" | "sigamos" | "continua" | "hecho" | "listo" | "esta" | "tengo" | "ahora" | "anterior" | "repite" | "repitelo"))
        && w.iter().all(|w| matches!(*w, "siguiente" | "sigue" | "sigamos" | "continua" | "hecho" | "listo" | "esta" | "tengo" | "ahora" | "anterior" | "repite" | "repitelo" | "ya" | "vale" | "ok" | "lo" | "y" | "que" | "el" | "la" | "paso" | "pues" | "dale" | "otra" | "vez"))
}

/// ¿Quiere que le enseñen a hacerlo, en vez de que se lo hagan?
fn ensena(t: &str) -> bool {
    ["ensename a ", "ensename como ", "ensename donde ", "ensename que ", "ensename cual ", "guiame", "explicame como ", "explicame donde ", "dime donde ", "indicame", "senalame", "donde tengo que ", "donde hay que ", "donde se ", "donde pulso", "que tengo que pulsar", "que boton", "paso a paso"].iter().any(|k| format!("{t} ").contains(k))
}
/// Lo que la barra le recuerda a Claude con lo que se ha dicho: a mitad de una frase larga de instrucciones se le olvida.
pub fn recuerda(t: &str) -> Option<&'static str> {
    let solo = match t.strip_prefix('[') { Some(r) => r.split_once("] ").map_or(t, |r| r.1), None => t };
    let f = crate::directo::flat(solo);
    if sigue(&[solo]) { return Some("(La barra: va siguiendo la guía. Pide «mirar» y luego «indicar» con lo que toca pulsar ahora; si ya ha terminado, «indicar» con quitar y díselo.)") }
    if !ensena(&f) { return None }
    Some(if crate::manos::on() { "(La barra: quiere que se lo enseñes, no que lo hagas tú ni que se lo cuentes. Abre la app si hace falta, pide «mirar» y luego «indicar» con el número de lo primero que tiene que pulsar. Si no va de una ventana, contéstale sin más.)" } else { "(La barra: quiere que se lo enseñes. Pon los pasos en la pantalla con «indicar». Si no va de una ventana, contéstale sin más.)" })
}

struct Marca { c: Cartel, q: Option<R>, px: I4, win: I4, t0: Instant, /** Ya lo ha pulsado. */ ok: Option<Instant>, /** Quedan más por pulsar: no hay que buscar nada. */ solo: bool, fin: Option<Instant> }
impl Marca {
    fn viva(&self) -> bool { self.fin.is_none() }
    fn alfa(&self) -> f32 { let e = |t: f32| { let t = t.clamp(0.0, 1.0); 1.0 - (1.0 - t).powi(3) }; e(self.t0.elapsed().as_secs_f32() / 0.32) * self.fin.map_or(1.0, |f| 1.0 - e(f.elapsed().as_secs_f32() / 0.28)) }
    fn ida(&self) -> bool { self.fin.is_some_and(|f| f.elapsed().as_secs_f32() >= 0.28) }
}
/// Los de una pantalla.
pub struct Guia { hwnd: HWND, surf: Surface, k: f32, full: I4, work: R, pub mon: isize, v: Vec<Marca>, /** Hueco que no se oscurece, y cuánto se oscurece lo demás. */ hueco: R, sombra: f32, last: Instant, pub need: bool }
impl Guia {
    const PULSO: f32 = 4.2;
    pub fn new(g: &Gfx, inst: HINSTANCE, bar: HWND, mon: isize, full: I4, work: I4, k: f32) -> Result<Guia> { unsafe {
        let (w, h) = (full[2] - full[0], full[3] - full[1]);
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOPMOST, w!("RustydowsZonas"), w!("Rustydows"), WS_POPUP, full[0], full[1], w, h, None, None, Some(inst), None)?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let surf = match Surface::new(g, hwnd, w as u32, h as u32, 96.0 * k) { Ok(s) => s, Err(e) => { let _ = DestroyWindow(hwnd); return Err(e) } };
        let _ = SetWindowPos(hwnd, Some(bar), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let mut s = Guia { hwnd, surf, k, full, work: r(0.0, 0.0, 0.0, 0.0), mon, v: vec![], hueco: r(0.0, 0.0, 0.0, 0.0), sombra: 0.0, last: Instant::now(), need: true };
        s.work = s.dip(work);
        Ok(s)
    } }
    fn dip(&self, q: I4) -> R { let f = |v: i32, o: i32| (v - o) as f32 / self.k; r(f(q[0], self.full[0]), f(q[1], self.full[1]), (q[2] - q[0]) as f32 / self.k, (q[3] - q[1]) as f32 / self.k) }
    pub fn pon(&mut self, c: Cartel) {
        if !c.mas { self.quita() }
        while self.v.iter().filter(|m| m.viva()).count() >= MAX { if let Some(m) = self.v.iter_mut().find(|m| m.viva()) { m.fin = Some(Instant::now()) } }
        let q = c.q.map(|q| self.dip(q));
        // Un aviso suelto no es un paso; una explicación, sí
        if q.is_some() || !c.para.is_empty() { apunta(Some(Instant::now())) }
        if let Some(q) = q { if self.sombra < 0.05 { self.hueco = q.inset(-60.0) } }
        self.v.push(Marca { px: c.q.unwrap_or_default(), win: if c.w != 0 { crate::shell::frame(c.w) } else { [0; 4] }, q, c, t0: Instant::now(), ok: None, solo: false, fin: None });
        self.need = true
    }
    pub fn quita(&mut self) { for m in &mut self.v { m.fin.get_or_insert_with(Instant::now); } self.need = true }
    pub fn vacia(&self) -> bool { self.v.is_empty() && self.sombra < 0.01 }
    /// Cada poco, mientras hay algo puesto: si ya lo ha pulsado, si la ventana se ha movido o cerrado, o si le ha llegado la hora.
    pub fn mira(&mut self, clic: Option<POINT>) -> Option<Toque> {
        let (k, full) = (self.k, self.full);
        let mut dado = None;
        for m in self.v.iter_mut().filter(|m| m.viva()) {
            if m.ok.is_some_and(|t| t.elapsed().as_millis() > if m.solo { 900 } else { 12_000 }) || m.q.is_some() && m.t0.elapsed().as_secs() > 600 || m.c.secs > 0 && m.t0.elapsed() > Duration::from_secs(m.c.secs as u64) { m.fin = Some(Instant::now()); self.need = true; continue }
            if m.q.is_none() { continue }
            if let Some(p) = clic.filter(|_| m.ok.is_none() && m.t0.elapsed().as_millis() > 250) {
                let en = p.x >= m.px[0] - 4 && p.y >= m.px[1] - 4 && p.x < m.px[2] + 4 && p.y < m.px[3] + 4;
                if en && m.c.campo { continue }
                if en { m.ok = Some(Instant::now()); dado = Some(Toque::Dado(m.c.nombre.clone())); self.need = true; continue }
                if dado.is_none() && m.c.w != 0 && suyo(p, m.c.w) { dado = Some(Toque::Otra(m.c.nombre.clone())) }
            }
            if m.c.w == 0 || m.ok.is_some() { continue }
            let h = crate::shell::h(m.c.w);
            if unsafe { !IsWindow(Some(h)).as_bool() || IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() } { m.fin = Some(Instant::now()); self.need = true; continue }
            let f = crate::shell::frame(m.c.w);
            if f == m.win { continue }
            // Movida, va con ella; con otro tamaño, el botón ya no está donde se vio
            if (f[2] - f[0], f[3] - f[1]) != (m.win[2] - m.win[0], m.win[3] - m.win[1]) { m.fin = Some(Instant::now()); self.need = true; continue }
            let (dx, dy) = (f[0] - m.win[0], f[1] - m.win[1]);
            m.win = f;
            m.px = [m.px[0] + dx, m.px[1] + dy, m.px[2] + dx, m.px[3] + dy];
            m.q = Some(r((m.px[0] - full[0]) as f32 / k, (m.px[1] - full[1]) as f32 / k, (m.px[2] - m.px[0]) as f32 / k, (m.px[3] - m.px[1]) as f32 / k));
            self.need = true
        }
        dado
    }
    /// Cuántas cosas señaladas quedan por pulsar.
    pub fn faltan(&self) -> usize { self.v.iter().filter(|m| m.viva() && m.q.is_some() && m.ok.is_none()).count() }
    /// Quedan más por pulsar: la que acaba de pulsar se va sola.
    pub fn suelta(&mut self) { for m in self.v.iter_mut().filter(|m| m.ok.is_some()) { m.solo = true } }
    pub fn draw(&mut self, g: &Gfx, acc: Col) -> bool {
        g.begin(&self.surf.target, self.k * 96.0);
        self.paint(g, acc);
        let ok = g.end().is_ok();
        ok & self.surf.swap.show(1).is_ok()
    }
    fn paint(&mut self, g: &Gfx, acc: Col) {
        let dt = self.last.elapsed().as_secs_f32().min(0.034);
        self.last = Instant::now();
        self.v.retain(|m| !m.ida());
        // Con una sola cosa señalada, lo demás se oscurece un poco
        let una: Vec<R> = self.v.iter().filter(|m| m.viva() && m.ok.is_none()).filter_map(|m| m.q).collect();
        let (to, h) = match una[..] { [q] => (0.34, q.inset(-6.0)), _ => (0.0, self.hueco) };
        let e = 1.0 - (-dt * 11.0).exp();
        self.sombra += (to - self.sombra) * e;
        for (a, b) in [(&mut self.hueco.x, h.x), (&mut self.hueco.y, h.y), (&mut self.hueco.w, h.w), (&mut self.hueco.h, h.h)] { *a += (b - *a) * e; if (*a - b).abs() < 0.3 { *a = b } }
        if (self.sombra - to).abs() < 0.004 { self.sombra = to }
        self.need = self.sombra != to || self.hueco != h || self.v.iter().any(|m| m.fin.is_some() || m.ok.is_some() || m.t0.elapsed().as_secs_f32() < if m.q.is_some() { Self::PULSO + 0.1 } else { 0.4 });
        let (w, al) = ((self.full[2] - self.full[0]) as f32 / self.k, (self.full[3] - self.full[1]) as f32 / self.k);
        if self.sombra > 0.004 { for q in fuera(self.hueco, w, al) { g.rect(q, 0.0, Col(0.0, 0.0, 0.0, self.sombra)) } }
        let varias = self.v.iter().filter(|m| m.viva() && m.q.is_some()).count() > 1;
        let mut puestos: Vec<R> = self.v.iter().filter_map(|m| m.q).collect();
        for (n, m) in self.v.iter().enumerate() {
            let a = m.alfa();
            let c = if m.ok.is_some() { crate::ui::GREEN } else { acc };
            if let Some(q) = m.q { brillo(g, q, c, m.t0.elapsed().as_secs_f32(), a) }
            let num = (varias && m.q.is_some()).then_some(n + 1);
            let (cw, ch) = mide(g, &m.c);
            let at = coloca(m.q, m.c.zona, cw, ch, self.work, &puestos);
            puestos.push(at);
            tarjeta(g, &m.c, r(at.x, at.y + 10.0 * (1.0 - a), at.w, at.h), m.q, c, num, m.ok.map(|_| m.solo), a)
        }
    }
}
impl Drop for Guia { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }
/// ¿Ese punto es del mismo programa que esa ventana? También sus menús y cuadros de diálogo.
fn suyo(p: POINT, w: isize) -> bool { unsafe {
    let de = |h: HWND| { let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid)); pid };
    let h = WindowFromPoint(p);
    !h.is_invalid() && de(h) != 0 && de(h) == de(crate::shell::h(w))
} }
/// Lo que se le cuenta a Claude cuando la persona pulsa, con cómo ha quedado la ventana.
pub fn cuenta(t: &Toque, pedido: &str, vista: &str) -> String {
    let que = match t { Toque::Dado(n) => format!("Ya ha pulsado lo que le señalaste{}. Señálale con «indicar» lo siguiente que tiene que pulsar. Si con eso ya está, «indicar» con quitar y díselo en una frase.", if n.is_empty() { String::new() } else { format!(" («{n}»)") }), Toque::Otra(_) => "Ha pulsado otra cosa y lo que le señalaste ya no está a la vista. Desde donde está ahora, señálale con «indicar» cómo seguir; si se ha metido donde no era, cómo volver.".into() };
    format!("[Guía] {que} Lo que quiere aprender: «{pedido}». No pulses tú nada.{}{vista}", if vista.is_empty() { " Pide antes «mirar»." } else { "" })
}
/// Ya no hay nada que seguir.
pub fn acaba() { apunta(None) }

/// Lo que queda alrededor del hueco.
fn fuera(q: R, w: f32, h: f32) -> [R; 4] {
    let (x0, y0, x1, y1) = (q.x.clamp(0.0, w), q.y.clamp(0.0, h), (q.x + q.w).clamp(0.0, w), (q.y + q.h).clamp(0.0, h));
    [r(0.0, 0.0, w, y0), r(0.0, y1, w, h - y1), r(0.0, y0, x0, y1 - y0), r(x1, y0, w - x1, y1 - y0)]
}
/// Late unas veces para que se vea y se queda encendido, sin gastar.
fn brillo(g: &Gfx, q: R, c: Col, t: f32, a: f32) {
    let late = if t < Guia::PULSO { (t / Guia::PULSO * 4.0 * std::f32::consts::PI).sin().abs() * (1.0 - t / Guia::PULSO) } else { 0.0 };
    let rad = |s: f32| ((q.h + 2.0 * s) / 2.0).min(9.0 + s);
    for s in 1..=7 { let d = 4.0 + s as f32 * (1.9 + 1.6 * late); g.stroke(q.inset(-d), rad(d), 2.6 + late, c.a((0.30 + 0.22 * late) * a * (1.0 - s as f32 / 8.0))) }
    g.stroke(q.inset(-4.0), rad(4.0), 2.6, c.a(a))
}
const PIE: &str = "Púlsalo y te llevo al siguiente";
const CAMPO: &str = "Escríbelo y di «siguiente»";
fn mide(g: &Gfx, c: &Cartel) -> (f32, f32) {
    let w = g.measure(&c.texto, 15.0, 600).max(g.measure(&c.para, 13.0, 500)).max(if c.q.is_some() { g.measure(PIE, 11.5, 500) } else { 0.0 }).clamp(60.0, ANCHO) + 2.0;
    (w + 36.0, 30.0 + g.para_h(&c.texto, w, 15.0, 600) + if c.para.is_empty() { 0.0 } else { 5.0 + g.para_h(&c.para, w, 13.0, 500) } + if c.q.is_some() { 24.0 } else { 0.0 })
}
/// Dónde va el cuadro: al lado de lo que señala, sin taparlo ni tapar a otros, y siempre dentro de la pantalla.
fn coloca(q: Option<R>, zona: (f32, f32), w: f32, h: f32, area: R, otros: &[R]) -> R {
    let (m, sep) = (14.0, 22.0);
    let dentro = |x: f32, y: f32| r(x.min(area.x + area.w - w - m).max(area.x + m), y.min(area.y + area.h - h - m).max(area.y + m), w, h);
    let pisa = |a: R| otros.iter().filter(|b| a.x < b.x + b.w + 6.0 && b.x < a.x + a.w + 6.0 && a.y < b.y + b.h + 6.0 && b.y < a.y + a.h + 6.0).count();
    let v: Vec<R> = match q {
        Some(q) => vec![dentro(q.cx() - w / 2.0, q.y + q.h + sep), dentro(q.cx() - w / 2.0, q.y - sep - h), dentro(q.x + q.w + sep, q.cy() - h / 2.0), dentro(q.x - sep - w, q.cy() - h / 2.0), dentro(q.x + q.w - w - 20.0, q.y + q.h - h - 20.0)],
        // Suelto: si su sitio está cogido, se va poniendo debajo, y si no cabe, encima
        None => { let a = dentro(area.x + area.w * zona.0 - w / 2.0, area.y + area.h * zona.1 - h / 2.0); (0..12).map(|k| { let d = (k as f32 / 2.0).ceil() * (h + 12.0) * if k % 2 == 1 { 1.0 } else { -1.0 }; dentro(a.x, a.y + d) }).collect() }
    };
    v.iter().copied().enumerate().min_by_key(|(k, a)| (pisa(*a), *k)).map_or(v[0], |x| x.1)
}
#[allow(clippy::too_many_arguments)]
fn tarjeta(g: &Gfx, c: &Cartel, q: R, a_que: Option<R>, col: Col, num: Option<usize>, ok: Option<bool>, a: f32) {
    // El hilo que la une con lo que señala
    if let Some(t) = a_que {
        let p = (q.cx().clamp(t.x, t.x + t.w), q.cy().clamp(t.y, t.y + t.h));
        let s = (t.cx().clamp(q.x + 20.0, q.x + q.w - 20.0), t.cy().clamp(q.y + 20.0, q.y + q.h - 20.0));
        let s = if t.y > q.y + q.h { (s.0, q.y + q.h) } else if t.y + t.h < q.y { (s.0, q.y) } else if t.x > q.x { (q.x + q.w, s.1) } else { (q.x, s.1) };
        let e = if t.y > q.y + q.h { (s.0.clamp(t.x, t.x + t.w), t.y - 4.0) } else if t.y + t.h < q.y { (s.0.clamp(t.x, t.x + t.w), t.y + t.h + 4.0) } else if t.x > q.x { (t.x - 4.0, p.1) } else { (t.x + t.w + 4.0, p.1) };
        if (s.0 - e.0).hypot(s.1 - e.1) > 6.0 { g.line(s.0, s.1, e.0, e.1, 2.4, col.a(0.9 * a)) }
    }
    for s in 1..5 { g.rect(q.inset(-(s as f32) * 2.0), 20.0 + s as f32 * 2.0, Col(0.0, 0.0, 0.0, 0.07 * a)) }
    g.rect(q, 20.0, INK.a(0.97 * a));
    g.stroke(q.inset(0.5), 19.5, 1.0, if a_que.is_some() { col.a(0.55 * a) } else { wa(0.13 * a) });
    let (x, w) = (q.x + 18.0, q.w - 36.0);
    let mut y = q.y + 15.0;
    y += g.para(&c.texto, x, y, w, 15.0, 600, WHITE.a(a)).max(g.para_h(&c.texto, w, 15.0, 600));
    if !c.para.is_empty() { y += 5.0; g.para(&c.para, x, y, w, 13.0, 500, DIM.a(a)); y += g.para_h(&c.para, w, 13.0, 500) }
    if a_que.is_some() { g.text(match ok { Some(true) => "Hecho", Some(false) => "Hecho. Busco lo siguiente…", None if c.campo => CAMPO, None => PIE }, r(x, y + 8.0, w, 16.0), 11.5, 500, col.a(0.95 * a), 0) }
    if let Some(n) = num { g.disc(q.x + 4.0, q.y + 4.0, 12.0, col.a(a)); g.text(&n.to_string(), r(q.x - 8.0, q.y - 8.0, 24.0, 24.0), 12.5, 700, INK.a(a), 1) }
}
/// Para verla sin abrir nada: una guía ya puesta.
pub fn muestra(g: &Gfx, acc: Col, w: f32, h: f32, v: &[Cartel]) {
    let area = r(0.0, 0.0, w, h - 70.0);
    let f = |q: I4| r(q[0] as f32, q[1] as f32, (q[2] - q[0]) as f32, (q[3] - q[1]) as f32);
    let qs: Vec<R> = v.iter().filter_map(|c| c.q).map(f).collect();
    if let [q] = qs[..] { for q in fuera(q.inset(-6.0), w, h) { g.rect(q, 0.0, Col(0.0, 0.0, 0.0, 0.34)) } }
    let mut puestos = qs.clone();
    for (n, c) in v.iter().enumerate() { let q = c.q.map(f); if let Some(q) = q { brillo(g, q, acc, 0.5, 1.0) } let (cw, ch) = mide(g, c); let at = coloca(q, c.zona, cw, ch, area, &puestos); puestos.push(at); tarjeta(g, c, at, q, acc, (qs.len() > 1 && q.is_some()).then_some(n + 1), None, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn el_cuadro_cabe_y_no_tapa() {
        let area = r(0.0, 0.0, 1920.0, 1010.0);
        for q in [r(900.0, 500.0, 80.0, 30.0), r(0.0, 0.0, 40.0, 40.0), r(1880.0, 0.0, 40.0, 30.0), r(1850.0, 980.0, 60.0, 28.0), r(5.0, 980.0, 60.0, 28.0), r(0.0, 400.0, 1920.0, 40.0)] {
            let c = coloca(Some(q), (0.0, 0.0), 300.0, 110.0, area, &[q]);
            assert!(c.x >= 14.0 && c.y >= 14.0 && c.x + c.w <= 1906.0 && c.y + c.h <= 996.0, "{q:?} {c:?}");
            assert!(c.x >= q.x + q.w || q.x >= c.x + c.w || c.y >= q.y + q.h || q.y >= c.y + c.h, "tapa: {q:?} {c:?}");
        }
        // Tres sueltos en el mismo sitio no se pisan
        let mut v: Vec<R> = vec![];
        for _ in 0..3 { let c = coloca(None, (0.5, 0.5), 300.0, 90.0, area, &v); assert!(v.iter().all(|b| (b.y - c.y).abs() >= 90.0), "{v:?} {c:?}"); v.push(c) }
        // Señalando la pantalla entera se queda dentro
        let c = coloca(Some(area), (0.0, 0.0), 300.0, 110.0, area, &[area]); assert!(c.y + c.h <= 1010.0);
    }
    #[test] fn lo_que_se_cuenta() {
        let t = cuenta(&Toque::Dado("Ajustes".into()), "cambiar el micro", "\n1 botón «Sonido»"); assert!(t.starts_with("[Guía] Ya ha pulsado") && t.contains("«Ajustes»") && !t.contains("mirar") && t.ends_with("«Sonido»"));
        assert!(cuenta(&Toque::Otra("Ajustes".into()), "x", "").contains("«mirar»"));
    }
    #[test] fn lo_de_fuera() {
        let s: f32 = fuera(r(100.0, 50.0, 200.0, 40.0), 800.0, 600.0).iter().map(|q| q.w * q.h).sum();
        assert_eq!(s, 800.0 * 600.0 - 200.0 * 40.0);
        assert!(fuera(r(-20.0, -20.0, 60.0, 60.0), 800.0, 600.0).iter().all(|q| q.w >= 0.0 && q.h >= 0.0));
    }
    #[test] fn ensenar_no_es_hacer() {
        for s in ["Enséñame cómo guardo la nota", "guíame para cambiar los ajustes", "¿dónde se cambia el micro?", "explícame cómo se comparte pantalla", "[Dice] enséñame a silenciar el micro"] { assert!(recuerda(s).is_some(), "{s}") }
        for s in ["enséñame las fotos", "abre los ajustes", "cómo está el tiempo", "[Dice] pon música", "siguiente"] { assert!(recuerda(s).is_none(), "{s}") }
    }
    #[test] fn paso_siguiente() {
        for s in ["siguiente", "vale siguiente", "ya esta", "ya lo tengo", "y ahora que", "hecho", "repite el paso", "sigue"] { assert!(paso(s), "{s}") }
        for s in ["siguiente cancion", "pon musica", "vale", "ahora abre spotify", "sigue la musica", ""] { assert!(!paso(s), "{s}") }
        // Sin guía a la vista, «siguiente» es la canción de siempre
        assert!(!sigue(&["siguiente"]));
    }
}
