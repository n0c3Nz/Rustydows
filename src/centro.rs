//! Ventana propia en el centro de la pantalla: el buscador (Win + Q) y la chuleta de atajos (Win + H).
use crate::busca;
use crate::gfx::*;
use crate::glass::Glass;
use crate::icons as ic;
use crate::state::*;
use crate::ui::*;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Face { Find, Keys }
/// Aire alrededor del panel, para la sombra.
const AIR: f32 = 12.0;
pub const ROW: f32 = 50.0;
const TOP: f32 = 110.0;
const FOOT: f32 = 44.0;
pub fn size(f: Face, st: &State) -> (f32, f32) { match f { Face::Find => (740.0, TOP + 8.0 * ROW + FOOT + 4.0), Face::Keys => { let rows = groups(st).iter().map(|col| col.iter().map(|g| 40.0 + g.1.len() as f32 * LINE + 14.0).sum::<f32>()).fold(0.0, f32::max); (1090.0, 74.0 + rows + 10.0) } } }

pub struct Center { pub hwnd: HWND, surf: Surface, pub k: f32, pub mon: isize, pub i: Inter, pub face: Face, pub need: bool, pub track: bool, pub press: Option<A>, t: f32, last: Option<Instant>, w: f32, h: f32, glass: Option<Glass> }
impl Center {
    /// `work`: área de trabajo del monitor, en píxeles; `k`: su escala.
    pub fn new(g: &Gfx, inst: HINSTANCE, mon: isize, work: [i32; 4], k: f32, face: Face, st: &State) -> Result<Center> { unsafe {
        let c = &st.cfg;
        let (w, h) = size(face, st);
        let (ww, wh) = ((work[2] - work[0]) as f32, (work[3] - work[1]) as f32);
        // En pantallas pequeñas se encoge entero
        let k = k.min(ww / (w + 2.0 * AIR + 16.0)).min(wh / (h + 2.0 * AIR + 16.0));
        let (pw, ph) = (((w + 2.0 * AIR) * k).ceil() as i32, ((h + 2.0 * AIR) * k).ceil() as i32);
        let hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("RustydowsCentro"), w!("Rustydows"), WS_POPUP, work[0] + (ww as i32 - pw) / 2, work[1] + (wh as i32 - ph) / 2, pw, ph, None, None, Some(inst), None)?;
        let surf = match Surface::new(g, hwnd, pw as u32, ph as u32, 96.0 * k) { Ok(s) => s, Err(e) => { let _ = DestroyWindow(hwnd); return Err(e) } };
        let glass = if c.glass { Glass::new(hwnd).ok() } else { None };
        Ok(Center { hwnd, surf, k, mon, i: Inter { mouse: (-1.0, -1.0), blink: true, ..Default::default() }, face, need: true, track: false, press: None, t: if c.anim == 2 { 1.0 } else { 0.0 }, last: None, w, h, glass })
    } }
    pub fn at(&self, x: f32, y: f32) -> Option<(R, A)> { self.i.hits.iter().rev().find(|h| h.0.has(x, y)).copied() }
    /// Que la fila elegida quede a la vista.
    pub fn see(&mut self, sel: usize) { let (y, h) = (sel as f32 * ROW, 8.0 * ROW); let s = self.i.scroll.entry(P::Launcher).or_default(); if y < s.0 { s.0 = y } if y + ROW > s.0 + h { s.2 = s.2.max(y + ROW - h); s.0 = y + ROW - h } }
    pub fn render(&mut self, g: &Gfx, st: &State, a: &Assets) -> bool {
        let dt = self.last.map_or(0.0, |l| l.elapsed().as_secs_f32().min(0.034));
        self.last = Some(Instant::now());
        g.begin(&self.surf.target, self.k * 96.0);
        self.need = self.draw(g, st, a, dt);
        let ok = g.end().is_ok();
        let e = ease(self.t);
        if let Some(l) = &mut self.glass { if l.set(&[(r(AIR, AIR + (1.0 - e) * 10.0, self.w, self.h), 26.0, e)], self.k).is_err() { self.glass = None } }
        // En reposo no debe pedir un fotograma tras otro
        if !self.need { self.last = None }
        let ok = ok & self.surf.swap.show(1).is_ok();
        self.need |= self.surf.swap.missed();
        ok
    }
    pub fn missed(&self) -> bool { self.surf.swap.missed() }
    fn draw(&mut self, g: &Gfx, st: &State, a: &Assets, dt: f32) -> bool {
        self.t = (self.t + dt / 0.16).min(1.0);
        let e = ease(self.t);
        let q = r(AIR, AIR + (1.0 - e) * 10.0, self.w, self.h);
        let live = scene(g, st, a, &mut self.i, self.face, q, dt, e);
        live || self.t < 1.0
    }
}
impl Drop for Center { fn drop(&mut self) { self.glass = None; unsafe { let _ = DestroyWindow(self.hwnd); } } }
fn ease(t: f32) -> f32 { 1.0 - (1.0 - t).powi(3) }

/// Dibuja el panel en `q`. Devuelve true si algo sigue moviéndose.
pub fn scene(g: &Gfx, st: &State, a: &Assets, i: &mut Inter, face: Face, q: R, dt: f32, op: f32) -> bool {
    i.hits.clear(); i.fields.clear(); i.dt = dt; i.anim = false;
    g.push(q.inset(-AIR), 0.0, op, None);
    base(g, &st.cfg, q, 26.0);
    g.shift(q.x, q.y);
    let mut u = Ui { g, st, a, i, ox: q.x, oy: q.y, live: true, acc: accent(&st.cfg), clip: None, d: 0 };
    match face { Face::Find => { let m = crate::menu::below(&mut u); find(&mut u, q.w, q.h); crate::menu::draw(&mut u, m, q.w, q.h) } Face::Keys => keys(&mut u, q.w) }
    g.shift(0.0, 0.0);
    g.pop();
    i.anim
}

/// Tecla dibujada. Devuelve su ancho.
fn cap(g: &Gfx, x: f32, cy: f32, s: &str) -> f32 {
    let w = (g.measure(s, 12.0, 600) + 14.0).max(25.0);
    let q = r(x, cy - 11.5, w, 23.0);
    g.rect(q.off(0.0, 1.5), 7.0, wa(0.07));
    g.rect(q, 7.0, wa(0.13));
    g.text(s, q, 12.0, 600, WHITE, 1);
    w
}
/// Combinación de teclas seguidas.
fn combo(g: &Gfx, mut x: f32, cy: f32, ks: &[&str]) -> f32 { for k in ks { x += cap(g, x, cy, k) + 4.0 } x }

// ───────────── Buscador ─────────────
fn find(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    g.icon(ic::SEARCH, 37.0, 36.0, 22.0, u.acc);
    let hint = ["Busca apps, ventanas, archivos o en la web", "Busca una app", "Busca una ventana abierta", "Busca en todos tus archivos y carpetas", "Busca en la web o escribe una dirección", "Busca en lo que has copiado"][st.mode as usize % 6];
    u.field(r(64.0, 10.0, w - 144.0, 52.0), Field::Search, hint, 20.0, 500);
    let q = r(w - 62.0, 24.0, 42.0, 25.0);
    u.btn(q, 8.0, 0.10, A::MidX);
    g.text("Esc", q, 11.5, 600, wa(0.85), 1);

    let mut x = 18.0;
    for (k, n) in busca::MODES.iter().enumerate() {
        let q = r(x, 66.0, g.measure(n, 13.0, 600) + 28.0, 30.0);
        let on = st.mode as usize == k;
        let hv = u.hit(q, A::Mode(k as u8));
        g.rect(q, 15.0, if on { u.acc } else { wa(0.06 + 0.08 * hv) });
        g.text(n, q, 13.0, 600, if !on { wa(0.88) } else if u.acc.luma() > 0.45 { INK } else { WHITE }, 1);
        x += q.w + 6.0;
    }
    let (n, busy) = busca::status();
    let note = if matches!(st.mode, 0 | 3) { if busy { "Leyendo tus discos…".to_string() } else if n > 0 { format!("{} archivos", thousands(n)) } else { String::new() } } else { String::new() };
    g.text(&note, r(x, 66.0, w - x - 22.0, 30.0), 12.0, 400, DIM, 2);

    let list = r(12.0, TOP, w - 24.0, h - TOP - FOOT - 4.0);
    let empty = st.search.text.trim().is_empty();
    if st.results.is_empty() {
        let (i, a, b) = match (st.mode, empty) {
            (3, true) => (ic::FOLDER, "Escribe parte del nombre", "Con varias palabras también cuenta la carpeta: facturas 2025"),
            (4, true) => (ic::GLOBE, "Escribe lo que buscas", "O una dirección, como wikipedia.org"),
            (5, _) if !st.cfg.clips => (ic::CLIPBOARD_LIST, "No se está guardando lo que copias", "Se enciende en Ajustes > Teclado y portapapeles"),
            (5, true) => (ic::CLIPBOARD_LIST, "Aquí saldrá lo que copies", "Textos, enlaces e imágenes, solo en este PC"),
            (5, false) => (ic::CLIPBOARD_LIST, "No has copiado nada así", ""),
            (2, true) => (ic::APP_WINDOW, "No hay ventanas abiertas", ""),
            _ => (ic::SEARCH, "Nada con ese nombre", if busy { "Aún estoy leyendo tus discos" } else { "Ctrl + Intro lo busca en la web" }),
        };
        g.icon(i, list.cx(), list.cy() - 44.0, 34.0, wa(0.30));
        g.text(a, r(list.x, list.cy() - 12.0, list.w, 24.0), 15.0, 600, wa(0.85), 1);
        g.text(b, r(list.x, list.cy() + 12.0, list.w, 22.0), 12.5, 400, DIM, 1);
    }
    let dy = u.scroll(P::Launcher, list, st.results.len() as f32 * ROW);
    for (k, e) in st.results.iter().enumerate() {
        let q = r(list.x, list.y + k as f32 * ROW - dy, list.w, ROW - 2.0);
        if q.y > list.y + list.h || q.y + q.h < list.y { continue }
        let on = k == st.sel;
        let hv = u.hit(q, A::Go(k));
        g.rect(q, 14.0, wa(if on { 0.13 } else { 0.06 * hv }));
        if on { g.rect(r(q.x + 1.0, q.y + 14.0, 3.0, q.h - 28.0), 1.5, u.acc) }
        let clip = if st.mode == busca::CLIPS { e.launch.split('|').next().and_then(|n| n.parse::<u64>().ok()) } else { None };
        if e.kind == "Imagen" { shot(u, &e.icon, r(q.x + 8.0, q.cy() - 17.0, 44.0, 34.0)) } else { u.app_icon(&e.icon, q.x + 30.0, q.cy(), 30.0) }
        let sub = match e.kind {
            "Ventana" | "Orden" | "Texto" | "Enlace" | "Imagen" => e.launch.split_once('|').map_or("", |x| x.1),
            "Archivo" | "Carpeta" => std::path::Path::new(&e.launch).parent().and_then(|p| p.to_str()).unwrap_or(""),
            _ => "",
        };
        if let Some(id) = clip {
            // Fijar y borrar en la propia fila
            let pin = st.clips.iter().any(|c| c.id == id && c.pin);
            let near = on || hv > 0.02;
            g.text(&e.name, r(q.x + 60.0, q.y + 5.0, q.w - 150.0, 21.0), 14.5, 600, WHITE, 0); g.text(sub, r(q.x + 60.0, q.y + 25.0, q.w - 150.0, 17.0), 11.5, 400, DIM, 0);
            if near { u.ghost(q.x + q.w - 24.0, q.cy(), 15.0, ic::TRASH, DIM, A::ClipDel(id)) }
            if near || pin { u.ghost(q.x + q.w - 58.0, q.cy(), 15.0, if pin { ic::PIN } else { ic::PIN_OFF }, if pin { u.acc } else { DIM }, A::ClipPin(id)) }
            continue
        }
        let kw = g.measure(e.kind, 12.0, 400) + if on { 34.0 } else { 0.0 };
        let tw = q.w - 56.0 - kw - 28.0;
        if sub.is_empty() || sub == e.name { g.text(&e.name, r(q.x + 56.0, q.y, tw, q.h), 14.5, 600, WHITE, 0) }
        else { g.text(&e.name, r(q.x + 56.0, q.y + 5.0, tw, 21.0), 14.5, 600, WHITE, 0); g.text(sub, r(q.x + 56.0, q.y + 25.0, tw, 17.0), 11.5, 400, DIM, 0) }
        g.text(e.kind, r(q.x, q.y, q.w - 14.0 - if on { 34.0 } else { 0.0 }, q.h), 12.0, 400, DIM, 2);
        if on { let z = r(q.x + q.w - 38.0, q.cy() - 12.0, 26.0, 24.0); g.rect(z, 7.0, wa(0.13)); g.icon(ic::CORNER_DOWN_LEFT, z.cx(), z.cy(), 12.0, WHITE) }
    }
    u.scroll_end();

    let cy = h - FOOT / 2.0 - 1.0;
    g.rect(r(16.0, h - FOOT, w - 32.0, 1.0), 0.0, wa(0.07));
    let mut x = 20.0;
    let clips = st.mode == busca::CLIPS;
    let hints: [(&[&str], &str); 4] = if clips { [(&["Intro"], "pegar"), (&["Mayús", "Intro"], "solo copiar"), (&["Ctrl", "D"], "fijar"), (&["Mayús", "Supr"], "borrar")] } else { [(&["Tab"], "sección"), (&["↑", "↓"], "elegir"), (&["Ctrl", "Intro"], "en la web"), (&["Mayús", "Intro"], "ver en su carpeta")] };
    for (ks, s) in hints {
        x = combo(g, x, cy, ks) + 3.0;
        g.text(s, r(x, cy - 12.0, 160.0, 24.0), 12.0, 400, DIM, 0);
        x += g.measure(s, 12.0, 400) + 16.0;
    }
    if clips && st.clips.iter().any(|c| !c.pin) {
        let q = r(w - 176.0, cy - 14.0, 76.0, 28.0);
        let hv = u.hit(q, A::ClipWipe);
        g.rect(q, 10.0, wa(0.08 * hv));
        g.text(if st.ask == Some(9) { "¿Seguro?" } else { "Vaciar" }, q, 12.0, 600, if st.ask == Some(9) { RED } else { wa(0.85) }, 1);
    }
    let q = r(w - 94.0, cy - 14.0, 78.0, 28.0);
    let hv = u.hit(q, A::Keys);
    g.rect(q, 10.0, wa(0.08 * hv));
    g.icon(ic::KEYBOARD, q.x + 15.0, cy, 15.0, wa(0.85));
    g.text("Atajos", r(q.x + 27.0, q.y, 52.0, q.h), 12.0, 600, wa(0.85), 0);
}
/// Miniatura de una imagen copiada, entera y centrada.
fn shot(u: &mut Ui, key: &str, q: R) {
    let g = u.g;
    g.rect(q, 7.0, wa(0.08));
    match u.a.icons.get(key) {
        Some(Some(b)) => { let s = unsafe { b.GetSize() }; let k = (q.w / s.width).min(q.h / s.height); let (w, h) = (s.width * k, s.height * k); g.image(b, r(q.cx() - w / 2.0, q.cy() - h / 2.0, w, h), 5.0, 1.0) }
        Some(None) => g.icon(ic::IMAGE, q.cx(), q.cy(), 16.0, DIM),
        None => u.a.want.borrow_mut().push(key.to_string()),
    }
}
fn thousands(n: usize) -> String { let s = n.to_string(); let mut o = String::new(); for (k, c) in s.chars().enumerate() { if k > 0 && (s.len() - k) % 3 == 0 { o.push('.') } o.push(c) } o }

// ───────────── Chuleta ─────────────
const LINE: f32 = 32.0;
type Line = (&'static [&'static str], &'static str);
type Group = (&'static str, Vec<Line>);
/// Los atajos que funcionan ahora mismo, en tres columnas: los que se han devuelto a Windows no salen.
pub fn groups(st: &State) -> [Vec<Group>; 3] {
    let c = &st.cfg;
    let mut open: Vec<Line> = vec![];
    if c.win_key { open.push((&["Win"], "Lanzador de la barra")) }
    if c.win_panels { open.extend_from_slice(&[(&["Win", "Q"], "Buscador del centro"), (&["Win", "H"], "Esta chuleta"), (&["Win", "J"], "Hablarle a la barra"), (&["Win", "S"], "Lanzador de la barra"), (&["Win", "N"], "Avisos y semana"), (&["Win", "A"], "Centro de control"), (&["Win", "W"], "Panel del día"), (&["Win", "B"], "Iconos en segundo plano")]) }
    let mut tools: Vec<Line> = vec![(&["Win", "Alt", "T"], "Panel del día"), (&["Win", "Alt", "O"], "Modos"), (&["Win", "Alt", "N"], "Notas"), (&["Win", "Alt", "C"], "Calculadora"), (&["Win", "Alt", "D"], "Calendario"), (&["Win", "Alt", "M"], "Notificaciones")];
    if st.gx.is_some() { tools.push((&["Win", "Alt", "X"], "Routing del GoXLR")) }
    let mut wins: Vec<Line> = vec![];
    if c.alt < 3 { wins.push((&["Alt", "Tab"], "Cambiar de ventana")) }
    if c.only_ours { wins.extend_from_slice(&[(&["Win", "← →"], "Llevar a la zona vecina"), (&["Win", "↑"], "Maximizar"), (&["Win", "↓"], "Restaurar o minimizar"), (&["Win", "Z"], "Plantillas")]) }
    else { wins.push((&["Win", "Alt", "Z"], "Plantillas")) }
    wins.extend_from_slice(&[(&["Win", "Alt", "← ↑ ↓ →"], "Mover por las zonas"), (&["Win", "Ctrl", "1 – 9"], "Aplicar una plantilla"), (&["Win", "Ctrl", "0"], "Dejarlas como estaban"), (&["Ctrl", "Alt", "G"], "Mosaico con todas")]);
    let spaces: Vec<Line> = vec![(&["Win", "Alt", "1 – 9"], "Abrir un espacio"), (&["Win", "Alt", "0"], "Sesión anterior")];
    let mut drag: Vec<Line> = vec![];
    if c.only_ours { drag.push((&["Al borde de arriba"], "Llenar la pantalla")) }
    drag.extend_from_slice(&[(&["Sobre la barra"], "Elegir plantilla"), (if c.zones_always { &["Sin pulsar nada"] } else { &["Con Mayús"] }, "Ver las zonas")]);
    let bar: Vec<Line> = vec![(&["Clic derecho"], "Ajustes, o menú de la app"), (&["Clic central"], "Otra ventana de la app"), (&["Pulsar 3 s"], "Mover la app de sitio")];
    let find: Vec<Line> = vec![(&["Tab"], "Cambiar de sección"), (&["Ctrl", "Intro"], "Buscarlo en la web"), (&["Mayús", "Intro"], "Ver en su carpeta"), (&["yt", "wiki", "gh", "maps"], "Delante, elige la web"), (&["Clic derecho"], "Fijar, ubicación…")];
    let mut a: Vec<Group> = vec![]; if !open.is_empty() { a.push(("Abrir", open)) }
    a.push(("Herramientas", tools));
    [a, vec![("Ventanas", wins), ("Espacios y sesión", spaces)], vec![("Arrastrando una ventana", drag), ("Ratón en la barra", bar), ("En el buscador", find)]]
}
fn keys(u: &mut Ui, w: f32) {
    let g = u.g;
    g.icon(ic::KEYBOARD, 38.0, 37.0, 22.0, u.acc);
    g.text("Atajos de Rustydows", r(62.0, 20.0, 400.0, 34.0), 19.0, 600, WHITE, 0);
    let q = r(w - 62.0, 24.0, 42.0, 25.0);
    u.btn(q, 8.0, 0.10, A::MidX);
    g.text("Esc", q, 11.5, 600, wa(0.85), 1);
    let cw = (w - 32.0 - 24.0) / 3.0;
    for (n, col) in groups(u.st).iter().enumerate() {
        let x = 16.0 + n as f32 * (cw + 12.0);
        let mut y = 74.0;
        for (name, lines) in col {
            let h = 40.0 + lines.len() as f32 * LINE + 4.0;
            u.card(r(x, y, cw, h));
            g.text(name, r(x + 16.0, y + 8.0, cw - 32.0, 26.0), 13.0, 600, u.acc, 0);
            for (k, (ks, what)) in lines.iter().enumerate() {
                let cy = y + 38.0 + (k as f32 + 0.5) * LINE;
                let end = combo(g, x + 14.0, cy, ks) + 4.0;
                // Las descripciones empiezan alineadas, salvo que la combinación sea larga
                let tx = end.max(x + 126.0);
                g.text(what, r(tx, cy - 13.0, x + cw - 12.0 - tx, 26.0), 13.0, 500, wa(0.90), 0);
            }
            y += h + 10.0;
        }
    }
}
