//! Contenido de cada panel. Coordenadas locales: (0,0) es la esquina superior izquierda del panel.
use crate::gfx::*;
use crate::icons as ic;
use crate::state::*;
use crate::ui::*;

const PAD: f32 = 12.0;

pub fn size(p: P, st: &State) -> (f32, f32) {
    match p {
        P::Launcher => (700.0, 456.0),
        P::AppMenu => { let n = menu_app(st).map_or(0, |a| a.wins.len()); (300.0, 66.0 + n.min(8) as f32 * 38.0 + if n > 0 { 9.0 } else { 0.0 } + 38.0 * (1 + (menu_app(st).is_some_and(|a| !a.launch.is_empty())) as usize + (n > 0) as usize + (n > 1) as usize) as f32 + 6.0) }
        P::Dash => (460.0, if st.media.is_some() { 576.0 } else { 452.0 } + if st.cfg.modos.is_empty() { 0.0 } else { 48.0 } + 68.0 * (meters(st).1 as f32 - 1.0)),
        P::Modos => crate::modos::size(st, false), P::ModoEdit => crate::modos::size(st, true), P::ModoWeb => crate::modos::web_size(st), P::ModoAuto => crate::rutinas::size(st), P::Encargos => crate::encargos::size(st),
        P::Music => (370.0, 590.0),
        P::Tools => (372.0, 592.0 + if st.gx.is_some() { 72.0 } else { 0.0 }),
        P::Goxlr => (gx_x() + 8.0 * GX_W + 12.0, st.gx.as_ref().map_or(230.0, |x| GX_TOP + x.outs.len() as f32 * GX_H + 66.0)),
        P::Zones => { let n = st.cfg.layouts.len(); (560.0, 56.0 + if st.screens.len() > 1 { 68.0 } else { 0.0 } + (n + (n < 9) as usize).div_ceil(3) as f32 * 148.0 + 228.0) }
        P::ZoneEdit => (720.0, 56.0 + canvas_h(st) + 48.0),
        P::Calc => (340.0, 486.0),
        P::Notes => (720.0, 440.0),
        P::Spaces => (372.0, 156.0 + 62.0 * st.cfg.spaces.len().clamp(1, 6) as f32),
        P::Control => control_size(st, st.cfg.design),
        P::Look => (380.0, 640.0),
        P::Ink => (380.0, 54.0 + 104.0 + 50.0 + 62.0 + if st.ink == 1 { 5.0 } else { 6.0 } * 56.0 + 6.0),
        P::InkW => (380.0, 54.0 + 212.0 + 3.0 * 56.0 + 6.0),
        P::Walls => (560.0, 660.0),
        P::Update => crate::actualiza::size(st),
        P::Call => crate::llamada::size(st), P::CallLink => crate::llamada::link_size(st),
        P::Tray => { let n = st.tray.iter().filter(|t| t.shown()).count().max(1); (24.0 + 46.0 * n.min(6) as f32, 24.0 + 46.0 * n.div_ceil(6) as f32) }
        P::Notifs => (400.0, 76.0 + 76.0 * st.notifs.len().clamp(1, 5) as f32 + 142.0),
        P::Calendar => (760.0, 486.0),
    }
}
pub fn menu_app(st: &State) -> Option<&AppItem> { st.apps.iter().find(|a| a.key == st.menu_app) }

/// Los paneles a los que se les puede elegir diseño, con el nombre y el icono con que salen en Aspecto.
pub const FAMS: [(P, &str, &[&str]); 12] = [(P::Control, "Centro", ic::SLIDERS_HORIZONTAL), (P::Dash, "El día", ic::SUN), (P::Tools, "Herram.", ic::WRENCH), (P::Launcher, "Apps", ic::LAYOUT_GRID), (P::Music, "Música", ic::LIST_MUSIC), (P::Notifs, "Avisos", ic::BELL), (P::Calendar, "Calend.", ic::CALENDAR), (P::Notes, "Notas", ic::STICKY_NOTE), (P::Calc, "Cálculo", ic::CALCULATOR), (P::Modos, "Modos", ic::GAMEPAD), (P::Zones, "Ventanas", ic::LAYOUT_PANEL_TOP), (P::Call, "Llamada", ic::PHONE)];
/// A cuál de ellos pertenece un panel: los que cuelgan de otro van a juego con él.
pub fn fam(p: P) -> Option<usize> {
    let p = match p { P::AppMenu => P::Launcher, P::Spaces | P::Goxlr => P::Tools, P::ModoEdit | P::ModoWeb | P::ModoAuto => P::Modos, P::ZoneEdit => P::Zones, P::CallLink => P::Call, P::Encargos => P::Tools, P::Tray => P::Control, p => p };
    FAMS.iter().position(|f| f.0 == p)
}
impl Cfg {
    pub fn look_of(&self, p: P) -> u8 {
        let Some(f) = fam(p).map(|k| FAMS[k].0) else { return 0 };
        (if f == P::Control { self.design } else { self.looks.get(&format!("{f:?}")).copied().unwrap_or(0) }) % DESIGNS.len() as u8
    }
    pub fn set_look(&mut self, p: P, d: u8) { if p == P::Control { self.design = d } else { self.looks.insert(format!("{p:?}"), d); } }
}

pub fn draw(u: &mut Ui, p: P, w: f32, h: f32) { let d = u.st.cfg.look_of(p); draw_as(u, p, w, h, d) }
pub fn draw_as(u: &mut Ui, p: P, w: f32, h: f32, d: u8) {
    // Los tres primeros del Centro de control ya se dibujan a su manera
    u.d = if matches!(p, P::Control | P::Tray) && d < 3 { 0 } else { d };
    let (g, q) = (u.g, r(0.0, 0.0, w, h));
    match u.d {
        1 => g.grad(q, 0.0, (0.0, 0.0), (w * 0.35, h.min(420.0)), &[(0.0, u.acc.a(0.20)), (1.0, u.acc.a(0.0))]),
        2 => g.rect(q, 0.0, Col(0.0, 0.0, 0.0, 0.55)),
        4 => g.rect(q, 0.0, Col(0.02, 0.03, 0.04, 0.45)),
        _ => {}
    }
    match p {
        P::Launcher => launcher(u, w, h), P::AppMenu => app_menu(u, w), P::Dash => { let m = crate::modos::below(u); dash(u, w); crate::modos::drop(u, m, w, h) } P::Music => music(u, w, h), P::Tools => tools(u, w), P::Calc => calculator(u, w),
        P::Update => crate::actualiza::panel(u, w, h),
        P::Call => crate::llamada::panel(u, w, h), P::CallLink => crate::llamada::link_panel(u, w, h),
        P::Notes => notes(u, w, h), P::Spaces => spaces(u, w, h), P::Zones => zones(u, w, h), P::ZoneEdit => zone_edit(u, w, h), P::Goxlr => goxlr(u, w, h), P::Modos => crate::modos::list(u, w, h), P::ModoEdit => crate::modos::edit(u, w, h), P::ModoWeb => crate::modos::web(u, w, h), P::ModoAuto => crate::rutinas::panel(u, w, h), P::Encargos => crate::encargos::panel(u, w, h), P::Control => control(u, w, d), P::Look => look(u, w, h), P::Ink | P::InkW => ink(u, w, p == P::InkW), P::Walls => walls(u, w, h), P::Tray => tray(u), P::Notifs => notifs(u, w), P::Calendar => calendar(u, w, h),
    }
}

fn on_acc(u: &Ui) -> Col { if u.acc.luma() > 0.45 { INK } else { WHITE } }

// ───────────── Lanzador ─────────────
fn launcher(u: &mut Ui, w: f32, h: f32) { let m = crate::menu::below(u); launcher_all(u, w, h); crate::menu::draw(u, m, w, h) }
fn launcher_all(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    g.icon(ic::SEARCH, 30.0, 32.0, 18.0, WHITE);
    u.field(r(52.0, 12.0, w - 130.0, 40.0), Field::Search, "Apps, archivos, ajustes, cuentas", 16.0, 500);
    let q = r(w - 56.0, 20.0, 38.0, 24.0);
    u.btn(q, 8.0, 0.10, A::Back);
    g.text("Esc", q, 11.5, 600, wa(0.85), 1);
    let foot = h - 52.0;
    let area = r(PAD, 62.0, w - 2.0 * PAD, foot - 66.0);
    if st.search.text.trim().is_empty() {
        let cols = 7;
        let cw = area.w / cols as f32;
        let pins = st.apps.iter().filter(|a| a.pinned).count();
        let rows = |n: usize| n.div_ceil(cols) as f32;
        let content = 26.0 + rows(pins) * 88.0 + 34.0 + rows(st.all_apps.len()) * 88.0;
        let dy = u.scroll(P::Launcher, area, content);
        let mut y = area.y - dy;
        g.text("Fijadas", r(area.x + 10.0, y, 200.0, 22.0), 12.5, 600, DIM, 0);
        y += 26.0;
        let cell = |u: &mut Ui, k: usize, y0: f32, name: &str, icon: &str, a: A| {
            let q = r(area.x + (k % cols) as f32 * cw, y0 + (k / cols) as f32 * 88.0, cw, 84.0);
            if q.y > area.y + area.h || q.y + q.h < area.y { return }
            let hv = u.hit(q, a);
            if hv > 0.0 { g.rect(q.inset(2.0), 16.0, wa(0.08 * hv)) }
            u.app_icon(icon, q.cx(), q.y + 32.0, 36.0);
            g.text(name, r(q.x + 6.0, q.y + 56.0, q.w - 12.0, 20.0), 12.0, 500, wa(0.92), 1);
        };
        for (n, (k, a)) in st.apps.iter().enumerate().filter(|a| a.1.pinned).enumerate() { cell(u, n, y, &a.name, &a.icon, A::App(k)) }
        y += rows(pins) * 88.0;
        g.text("Todas", r(area.x + 10.0, y + 6.0, 200.0, 22.0), 12.5, 600, DIM, 0);
        y += 34.0;
        for (k, a) in st.all_apps.iter().enumerate() { cell(u, k, y, &a.name, &a.icon, A::All(k)) }
        u.scroll_end();
    } else {
        let lw = 408.0;
        let list = r(area.x, area.y, lw, area.h);
        if st.results.len() <= 1 { g.text("Nada con ese nombre en este PC", r(list.x, list.y + 70.0, lw, 24.0), 13.5, 500, DIM, 1) }
        let dy = u.scroll(P::Launcher, list, st.results.len() as f32 * 44.0);
        for (k, e) in st.results.iter().enumerate() {
            let q = r(list.x, list.y + k as f32 * 44.0 - dy, lw, 42.0);
            if q.y > list.y + list.h || q.y + q.h < list.y { continue }
            let hv = u.hit(q, A::Res(k));
            g.rect(q, 13.0, wa(if k == st.sel { 0.14 } else { 0.06 * hv }));
            u.app_icon(&e.icon, q.x + 24.0, q.cy(), 26.0);
            let kw = g.measure(e.kind, 12.0, 400);
            g.text(&e.name, r(q.x + 48.0, q.y, lw - 74.0 - kw, q.h), 13.5, 600, WHITE, 0);
            g.text(e.kind, r(q.x, q.y, lw - 14.0, q.h), 12.0, 400, DIM, 2);
        }
        u.scroll_end();
        if let Some(e) = st.results.get(st.sel) {
            let c = r(area.x + lw + 10.0, area.y, area.w - lw - 10.0, area.h);
            u.card(c);
            let big = c.y + 74.0;
            u.app_icon(&e.icon, c.cx(), big, 64.0);
            g.text(&e.name, r(c.x + 14.0, big + 46.0, c.w - 28.0, 26.0), 17.0, 600, WHITE, 1);
            g.text(e.kind, r(c.x + 14.0, big + 72.0, c.w - 28.0, 18.0), 12.5, 400, DIM, 1);
            let q = r(c.x + 10.0, c.y + c.h - 50.0, c.w - 20.0, 40.0);
            u.btn(q, 12.0, 0.09, A::Res(st.sel));
            g.icon(if e.icon == "calc" { ic::COPY } else { ic::ARROW_UP_RIGHT }, q.x + 22.0, q.cy(), 15.0, WHITE);
            g.text(if e.icon == "calc" { "Copiar el resultado" } else { "Abrir" }, r(q.x + 42.0, q.y, 180.0, q.h), 13.0, 600, WHITE, 0);
            let k = r(q.x + q.w - 38.0, q.y + 8.0, 28.0, 24.0);
            g.rect(k, 7.0, wa(0.12));
            g.icon(ic::CORNER_DOWN_LEFT, k.cx(), k.cy(), 12.0, WHITE);
        }
    }
    // Pie: preguntar antes de apagar, igual que la referencia
    let cy = foot + 24.0;
    if let Some(k) = st.ask {
        let s = ["¿Bloquear este PC?", "¿Suspender este PC?", "¿Reiniciar este PC?", "¿Apagar este PC?"][k as usize];
        let q = r(w - 156.0, cy - 16.0, 66.0, 32.0);
        g.text(s, r(0.0, cy - 16.0, w - 170.0, 32.0), 13.5, 600, WHITE, 2);
        let hv = u.hit(q, A::Yes);
        g.rect(q, 16.0, RED.mix(WHITE, 0.15 * hv));
        g.text("Sí", q, 13.0, 600, WHITE, 1);
        u.label_btn(r(w - 82.0, cy - 16.0, 66.0, 32.0), "No", A::No);
    } else { for (k, i) in [ic::LOCK, ic::MOON, ic::REFRESH_CW, ic::POWER].into_iter().enumerate() { u.ghost(w - 142.0 + k as f32 * 38.0, cy, 17.0, i, wa(0.85), A::Ask(k as u8)) } }
    let q = r(PAD, cy - 16.0, 128.0, 32.0);
    let hv = u.hit(q, A::Open(P::Look));
    g.rect(q, 12.0, wa(0.08 * hv));
    g.icon(ic::SLIDERS_HORIZONTAL, q.x + 18.0, cy, 15.0, wa(0.9));
    g.text("Personalizar", r(q.x + 34.0, q.y, 100.0, 32.0), 13.0, 600, wa(0.9), 0);
}

fn app_menu(u: &mut Ui, w: f32) {
    let (g, st) = (u.g, u.st);
    let Some(a) = menu_app(st) else { return };
    u.app_icon(&a.icon, 34.0, 34.0, 32.0);
    g.text(&a.name, r(60.0, 14.0, w - 76.0, 40.0), 15.0, 600, WHITE, 0);
    let mut y = 62.0;
    for (hw, t) in a.wins.iter().take(8) {
        let q = r(8.0, y, w - 16.0, 36.0);
        let hv = u.hit(q, A::Win(*hw));
        g.rect(q, 12.0, wa(0.045 + 0.07 * hv));
        g.text(if t.is_empty() { &a.name } else { t }, r(q.x + 12.0, y, q.w - 50.0, 36.0), 13.0, 500, WHITE, 0);
        u.ghost(q.x + q.w - 20.0, q.cy(), 13.0, ic::X, DIM, A::WinX(*hw));
        y += 38.0;
    }
    if !a.wins.is_empty() { g.rect(r(18.0, y + 3.0, w - 36.0, 1.0), 0.0, wa(0.08)); y += 9.0 }
    let mut row = |u: &mut Ui, i, s: &str, act, c: Col| { let q = r(8.0, y, w - 16.0, 36.0); let hv = u.hit(q, act); g.rect(q, 12.0, wa(0.09 * hv)); g.icon(i, q.x + 20.0, q.cy(), 15.0, c); g.text(s, r(q.x + 40.0, y, q.w - 50.0, 36.0), 13.0, 600, c, 0); y += 38.0 };
    if !a.launch.is_empty() { row(u, ic::PLUS, if a.wins.is_empty() { "Abrir" } else { "Ventana nueva" }, A::NewWin, WHITE) }
    row(u, if a.pinned { ic::PIN_OFF } else { ic::PIN }, if a.pinned { "Quitar de la barra" } else { "Fijar a la barra" }, A::PinIt, WHITE);
    if a.wins.len() > 1 { let k = st.apps.iter().position(|x| x.key == a.key).unwrap_or(0); row(u, ic::LAYOUT_GRID, "Mosaico con sus ventanas", A::TileApp(k), WHITE) }
    if !a.wins.is_empty() { row(u, ic::X, if a.wins.len() > 1 { "Cerrar todas" } else { "Cerrar" }, A::CloseAll, RED) }
}

// ───────────── Panel central ─────────────
fn ring_card(u: &mut Ui, q: R, v: f32, c: Col, big: &str, small: &str, a: A) {
    let g = u.g;
    let v = v.clamp(0.0, 1.0);
    if a == A::None { u.card(q) } else { u.btn(q, 18.0, CARD, a); }
    match u.d {
        2 => {
            g.text(big, r(q.x + 6.0, q.y + 6.0, q.w - 12.0, 30.0), 23.0, 700, WHITE, 0);
            g.text(small, r(q.x + 6.0, q.y + 35.0, q.w - 12.0, 16.0), 12.0, 500, DIM, 0);
            return g.rect(r(q.x + 4.0, q.y + q.h - 1.5, (q.w - 8.0) * v, 3.0), 1.5, c)
        }
        4 => {
            g.text(small, r(q.x + 12.0, q.y + 9.0, q.w - 24.0, 18.0), 12.0, 500, DIM, 0);
            g.text(big, r(q.x + 12.0, q.y + 9.0, q.w - 24.0, 18.0), 13.5, 600, WHITE, 2);
            return notches(g, r(q.x + 12.0, q.y + 35.0, q.w - 24.0, 13.0), v, c)
        }
        5 => {
            g.rect(r(q.x, q.y + q.h - 6.0, q.w, 6.0), 0.0, Col(0.0, 0.0, 0.0, 0.35));
            g.rect(r(q.x, q.y + q.h - 6.0, q.w * v, 6.0), 0.0, c);
            g.text(big, r(q.x + 12.0, q.y + 6.0, q.w - 24.0, 26.0), 19.0, 700, WHITE, 0);
            return g.text(small, r(q.x + 12.0, q.y + 31.0, q.w - 24.0, 16.0), 12.0, 500, wa(0.75), 0)
        }
        _ => {}
    }
    let (cx, cy) = (q.x + 32.0, q.cy());
    g.circle(cx, cy, 17.0, 5.5, wa(0.13));
    g.arc(cx, cy, 17.0, 5.5, 0.0, v.clamp(0.0, 1.0), c);
    g.text(big, r(q.x + 62.0, q.y + 11.0, q.w - 70.0, 22.0), 15.0, 600, WHITE, 0);
    g.text(small, r(q.x + 62.0, q.y + 32.0, q.w - 70.0, 16.0), 12.0, 400, DIM, 0);
}

/// Medidor de muescas.
fn notches(g: &Gfx, q: R, v: f32, c: Col) {
    let n = (q.w / 7.0) as usize;
    let z = q.w / n as f32;
    for k in 0..n { g.rect(r(q.x + k as f32 * z, q.y, z - 3.0, q.h), 1.0, if (k as f32 + 0.5) / n as f32 <= v { c } else { wa(0.13) }) }
}
/// Memoria y discos en el Panel del día: cuántas por fila y cuántas filas.
fn meters(st: &State) -> (usize, usize) { let n = 1 + st.sys.disks.len(); let c = match n { 0..=2 | 4 => 2, _ => 3 }; (c, n.div_ceil(c)) }

fn media_card(u: &mut Ui, q: R) {
    let (g, st) = (u.g, u.st);
    let Some(m) = &st.media else { return };
    let c = u.art_col();
    let (rad, arad) = match u.d { 1 => (21.0, 15.0), 3 => (27.0, 32.0), 4 => (6.0, 4.0), 5 => (3.0, 0.0), _ => (18.0, 13.0) };
    match u.d {
        2 => u.card(q),
        5 => g.rect(q, rad, c.mix(INK, 0.12)),
        _ => g.grad(q, rad, (q.x, 0.0), (q.x + q.w, 0.0), &[(0.0, c.mix(INK, 0.15)), (1.0, c.mix(INK, 0.55))]),
    }
    if u.d == 4 { g.stroke(q.inset(0.5), 5.5, 1.0, wa(0.16)) }
    u.hit(q, A::Open(P::Music));
    u.art(r(q.x + 11.0, q.y + 11.0, 64.0, 64.0), arad);
    g.text(&m.title, r(q.x + 88.0, q.y + 20.0, q.w - 235.0, 22.0), 15.0, 600, WHITE, 0);
    g.text(&m.artist, r(q.x + 88.0, q.y + 42.0, q.w - 235.0, 18.0), 12.5, 400, wa(0.68), 0);
    let cy = q.y + 43.0;
    let x = q.x + q.w - 76.0;
    let h = u.hit(r(x - 58.0, cy - 16.0, 32.0, 32.0), A::Prev); u.skip(x - 42.0, cy, 17.0, -1.0, wa(0.8 + 0.2 * h));
    let h = u.hit(r(x + 26.0, cy - 16.0, 32.0, 32.0), A::Next); u.skip(x + 42.0, cy, 17.0, 1.0, wa(0.8 + 0.2 * h));
    let h = u.hit(r(x - 22.0, cy - 22.0, 44.0, 44.0), A::Play); g.disc(x, cy, 21.0 + h, WHITE); u.play(x, cy, 17.0, INK);
    seek(u, r(q.x + 13.0, q.y + 91.0, q.w - 26.0, 4.0), m, wa(0.95));
}
fn seek(u: &mut Ui, q: R, m: &Media, c: Col) {
    let (p, d) = (m.now_pos(), m.dur.max(0.001));
    if m.dur < 1.0 { return u.g.rect(q, 2.0, wa(0.2)) }
    u.thin_slider(q, (p / d) as f32, c, if m.can_seek { A::Seek } else { A::None });
    let t = |s: f64| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
    u.g.text(&t(p), r(q.x, q.y + 7.0, 60.0, 18.0), 11.0, 500, wa(0.62), 0);
    u.g.text(&format!("-{}", t(d - p)), r(q.x + q.w - 60.0, q.y + 7.0, 60.0, 18.0), 11.0, 500, wa(0.62), 2);
}

fn todo_rows(u: &mut Ui, x: f32, mut y: f32, w: f32, max: usize) {
    let (g, st) = (u.g, u.st);
    for (k, t) in st.cfg.todos.iter().enumerate().take(max) {
        let q = r(x, y, w, 27.0);
        let hv = u.hit(q, A::Todo(k));
        let (cx, cy) = (x + 10.0, q.cy());
        if t.done { g.disc(cx, cy, 8.0, GREEN); g.icon(ic::CHECK, cx, cy, 10.0, INK) } else { g.circle(cx, cy, 7.3, 1.5, wa(0.55 + 0.4 * hv)) }
        let tw = w - 50.0;
        g.text(&t.text, r(x + 27.0, y, tw, 27.0), 13.0, 500, if t.done { DIM } else { WHITE }, 0);
        if t.done { g.rect(r(x + 27.0, cy + 0.5, g.measure(&t.text, 13.0, 500).min(tw), 1.0), 0.0, DIM) }
        if hv > 0.3 { u.ghost(x + w - 10.0, cy, 12.0, ic::X, DIM.a(hv), A::TodoDel(k)) }
        y += 28.0;
    }
}

fn dash(u: &mut Ui, w: f32) {
    let (g, st) = (u.g, u.st);
    let n = st.now;
    let t = format!("{}:{:02}", n.h, n.min);
    g.text(&t, r(20.0, 14.0, 150.0, 48.0), 38.0, 700, WHITE, 0);
    let x = 34.0 + g.measure(&t, 38.0, 700);
    g.text(match n.h { 6..=13 => "Buenos días", 14..=20 => "Buenas tardes", _ => "Buenas noches" }, r(x, 20.0, 180.0, 18.0), 13.0, 600, WHITE, 0);
    g.text(&n.date.largo(), r(x, 38.0, 200.0, 18.0), 12.5, 400, DIM, 0);
    u.round_btn(w - 110.0, 38.0, 17.0, ic::LAYOUT_GRID, A::Open(P::Tools));
    u.round_btn(w - 71.0, 38.0, 17.0, ic::STICKY_NOTE, A::Open(P::Notes));
    u.round_btn(w - 32.0, 38.0, 17.0, ic::BELL, A::Open(P::Notifs));
    let mut y = 74.0;
    let iw = w - 2.0 * PAD;
    if !st.cfg.modos.is_empty() { crate::modos::strip(u, r(PAD, y, iw, 40.0)); y += 48.0 }
    if st.media.is_some() { media_card(u, r(PAD, y, iw, 118.0)); y += 124.0 }
    let hw = (iw - 8.0) / 2.0;
    // Temporizador
    let q = r(PAD, y, hw, 172.0);
    u.card(q);
    g.icon(ic::TIMER, q.x + 20.0, q.y + 19.0, 14.0, ORANGE);
    let run = st.timer.end.is_some();
    g.text(if run { "En marcha" } else { "Temporizador" }, r(q.x + 34.0, q.y + 8.0, 130.0, 22.0), 12.5, 600, WHITE, 0);
    if st.timer.active() { u.ghost(q.x + q.w - 20.0, q.y + 19.0, 13.0, ic::ROTATE_CCW, DIM, A::TimerReset) }
    let (cx, cy, rad) = (q.cx(), q.y + 98.0, 54.0);
    g.circle(cx, cy, rad, 7.0, wa(0.13));
    let f = st.timer.remaining() as f32 / st.timer.total.max(1) as f32;
    g.arc(cx, cy, rad, 7.0, 0.0, if st.timer.active() { f } else { (st.timer.total as f32 / 3600.0).min(1.0) }, ORANGE);
    g.text(&st.timer.text(), r(cx - 50.0, cy - 26.0, 100.0, 28.0), 21.0, 700, WHITE, 1);
    let hv = u.hit(r(cx - 16.0, cy + 6.0, 32.0, 32.0), A::TimerGo);
    g.disc(cx, cy + 22.0, 13.5 + hv, ORANGE);
    if run { for k in [-3.0, 1.0] { g.rect(r(cx + k - 0.5, cy + 17.0, 3.0, 10.0), 1.0, INK) } } else { g.poly(&[(cx - 2.5, cy + 18.0), (cx + 4.0, cy + 22.0), (cx - 2.5, cy + 26.0)], INK) }
    if !st.timer.active() { u.ghost(q.x + 20.0, cy, 14.0, ic::MINUS, DIM, A::TimerAdj(-5)); u.ghost(q.x + q.w - 20.0, cy, 14.0, ic::PLUS, DIM, A::TimerAdj(5)) }
    // Tareas
    let q = r(PAD + hw + 8.0, y, hw, 172.0);
    u.card(q);
    g.icon(ic::LIST_CHECKS, q.x + 20.0, q.y + 19.0, 14.0, GREEN);
    g.text("Tareas", r(q.x + 34.0, q.y + 8.0, 100.0, 22.0), 12.5, 600, WHITE, 0);
    let left = st.cfg.todos.iter().filter(|t| !t.done).count();
    g.text(&left.to_string(), r(q.x, q.y + 8.0, q.w - 14.0, 22.0), 12.5, 500, DIM, 2);
    if st.cfg.todos.is_empty() { g.text("Todo hecho", r(q.x, q.y + 60.0, q.w, 24.0), 12.5, 500, DIM, 1) }
    todo_rows(u, q.x + 11.0, q.y + 36.0, q.w - 20.0, 3);
    let f = r(q.x + 9.0, q.y + q.h - 41.0, q.w - 18.0, 32.0);
    g.rect(f, 10.0, wa(0.06));
    g.icon(ic::PLUS, f.x + 16.0, f.cy(), 13.0, DIM);
    u.field(r(f.x + 30.0, f.y, f.w - 38.0, f.h), Field::Todo, "Añadir", 13.0, 500);
    y += 180.0;
    let s = &st.sys;
    let (cols, rows) = meters(st);
    let cw = (iw + 8.0) / cols as f32 - 8.0;
    let at = |k: usize| r(PAD + (k % cols) as f32 * (cw + 8.0), y + (k / cols) as f32 * 68.0, cw, 60.0);
    ring_card(u, at(0), s.mem, Col::hex(0x4CC2FF), &format!("{:.0} %", s.mem * 100.0), "Memoria", A::None);
    for (k, d) in s.disks.iter().enumerate() {
        let free = if d.free >= 1000.0 { format!("{:.1} TB", d.free / 1024.0).replace('.', ",") } else { format!("{:.0} GB", d.free) };
        ring_card(u, at(k + 1), d.used, if d.used > 0.92 { RED } else { GREEN }, &free, &if s.disks.len() > 1 { format!("Libres en {}:", d.c) } else { "Libres".into() }, A::Disk(d.c));
    }
    y += 68.0 * rows as f32;
    let q = r(PAD, y, iw, 46.0);
    u.card(q);
    for (k, (i, v, n, t)) in [(ic::CPU, s.cpu, "Procesador", format!("{:.0} %", s.cpu * 100.0)), (vol_icon(st.vol, st.mute), st.vol, if st.out_name.is_empty() { "Sonido" } else { &st.out_name }, format!("{:.0} %", st.vol * 100.0))].into_iter().enumerate() {
        let x = q.x + 25.0 + k as f32 * (iw / 2.0);
        g.circle(x, q.cy(), 13.5, 3.0, wa(0.13));
        g.arc(x, q.cy(), 13.5, 3.0, 0.0, v, GREEN);
        g.icon(i, x, q.cy(), 11.5, WHITE);
        g.text(n, r(x + 23.0, q.y + 7.0, iw / 2.0 - 56.0, 17.0), 12.5, 600, WHITE, 0);
        g.text(&t, r(x + 23.0, q.y + 23.0, 100.0, 15.0), 11.5, 400, DIM, 0);
    }
    y += 54.0;
    let q = r(PAD, y, iw, 64.0);
    u.card(q);
    week(u, q);
}
fn week(u: &mut Ui, q: R) {
    let (g, st) = (u.g, u.st);
    let mon = st.now.date.add(-(st.now.date.wd() as i64));
    let cw = (q.w - 12.0) / 7.0;
    for k in 0..7 {
        let d = mon.add(k);
        let c = r(q.x + 6.0 + k as f32 * cw, q.y + 6.0, cw, q.h - 12.0);
        let hv = u.hit(c, A::Day(d));
        let hoy = d == st.now.date;
        let b = r(c.cx() - 21.0, c.y, 42.0, c.h);
        g.rect(b, 14.0, if hoy { WHITE } else { wa(0.08 * hv) });
        g.text(DIAS[k as usize], r(c.x, c.y + 5.0, cw, 18.0), 11.5, 500, if hoy { INK.a(0.6) } else { DIM }, 1);
        g.text(&d.d.to_string(), r(c.x, c.y + 24.0, cw, 20.0), 15.0, 700, if hoy { INK } else { WHITE }, 1);
        if st.cfg.events.iter().any(|e| e.on(d) && !e.done_on(d)) { g.disc(c.cx(), c.y + c.h - 3.5, 2.0, if hoy { INK } else { u.acc }) }
    }
}

fn music(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    let c = u.art_col();
    let base = c.mix(INK, 0.45);
    // Dónde y cómo va la carátula: a sangre en el de siempre, enmarcada en los demás
    let z = match u.d { 1 => r(w / 2.0 - 128.0, 62.0, 256.0, 256.0), 2 => r(26.0, 176.0, 132.0, 132.0), 3 => r(w / 2.0 - 134.0, 54.0, 268.0, 268.0), 4 => r(26.0, 58.0, w - 52.0, 262.0), 5 => r(0.0, 0.0, w, 324.0), _ => r(0.0, 0.0, w, w) };
    g.rect(r(0.0, 0.0, w, h), 0.0, match u.d { 2 => Col(0.02, 0.02, 0.025, 1.0), 4 => c.mix(INK, 0.86), 5 => c.mix(INK, 0.10), _ => base });
    match u.d {
        1 => { for k in 0..9 { let e = 8.0 * (9 - k) as f32; g.rect(z.inset(-e), 30.0 + e, u.art_hi().a(0.028)) } }
        3 => { g.disc(z.cx(), z.cy(), 142.0, Col(0.0, 0.0, 0.0, 0.30)); g.circle(z.cx(), z.cy(), 146.0, 2.0, u.art_hi().a(0.55)) }
        _ => {}
    }
    let zr = match u.d { 1 => 30.0, 3 => 134.0, 4 => 4.0, _ => 0.0 };
    if let Some(b) = &u.a.art { g.image(b, z, zr, 1.0) } else { g.rect(z, zr, wa(0.05)); g.icon(ic::LIST_MUSIC, z.cx(), z.cy(), z.w * 0.25, wa(0.25)) }
    match u.d {
        0 => g.grad(r(0.0, w * 0.35, w, w * 0.65 + 1.0), 0.0, (0.0, w * 0.35), (0.0, w), &[(0.0, base.a(0.0)), (0.75, base.a(0.88)), (1.0, base)]),
        2 => { g.text(&hhmm(st.now.mins()), r(24.0, 56.0, w - 48.0, 90.0), 82.0, 700, WHITE, 0); g.rect(r(26.0, 326.0, w - 52.0, 1.0), 0.0, wa(0.18)) }
        3 => { g.disc(z.cx(), z.cy(), 24.0, base); g.circle(z.cx(), z.cy(), 24.0, 1.5, wa(0.25)) }
        4 => g.stroke(z.inset(0.5), 3.5, 1.0, wa(0.22)),
        _ => {}
    }
    let q = r(12.0, 12.0, 32.0, 32.0);
    let hv = u.hit(q, A::Back);
    g.rect(q, 16.0, Col(0.0, 0.0, 0.0, 0.45 + 0.2 * hv));
    g.icon(ic::CHEVRON_LEFT, q.cx() - 1.0, q.cy(), 16.0, WHITE);
    let Some(m) = &st.media else { return g.text("No suena nada", r(0.0, h - 190.0, w, 30.0), 17.0, 600, wa(0.7), 1) };
    g.text(&m.title, r(26.0, h - 244.0, w - 52.0, 32.0), 24.0, 700, WHITE, 0);
    g.text(&m.artist, r(26.0, h - 212.0, w - 52.0, 22.0), 14.0, 500, wa(0.7), 0);
    seek(u, r(26.0, h - 172.0, w - 52.0, 5.0), m, WHITE);
    let cy = h - 116.0;
    for (a, x) in [(A::Prev, w / 2.0 - 84.0), (A::Play, w / 2.0), (A::Next, w / 2.0 + 84.0)] {
        let hv = u.hit(r(x - 28.0, cy - 26.0, 56.0, 52.0), a);
        let k = 1.0 + 0.08 * hv;
        match a { A::Play => u.play(x, cy, 34.0 * k, WHITE), _ => u.skip(x, cy, 30.0 * k, if a == A::Prev { -1.0 } else { 1.0 }, WHITE) }
    }
    let vy = h - 70.0;
    g.icon(ic::VOLUME_1, 34.0, vy, 14.0, wa(0.7));
    g.icon(ic::VOLUME_2, w - 34.0, vy, 14.0, wa(0.7));
    u.thin_slider(r(52.0, vy - 2.0, w - 104.0, 4.0), st.mus_vol.unwrap_or(1.0), WHITE, A::MusVol);
    let by = h - 32.0;
    u.ghost(50.0, by, 17.0, ic::SHUFFLE, if m.shuffle { u.art_hi() } else { wa(0.7) }, A::Shuffle);
    g.text(&m.app, r(90.0, by - 10.0, w - 180.0, 20.0), 12.0, 500, wa(0.55), 1);
    u.ghost(w - 50.0, by, 17.0, ic::REPEAT, if m.repeat { u.art_hi() } else { wa(0.7) }, A::Repeat);
}

fn tools(u: &mut Ui, w: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Herramientas");
    let iw = w - 2.0 * PAD;
    let q = r(PAD, 56.0, iw, 104.0);
    let hv = u.hit(q, A::TimerGo);
    u.plate(q, 18.0, CARD + 0.04 * hv);
    g.text("Concentración", r(q.x + 18.0, q.y + 14.0, 200.0, 20.0), 13.0, 500, wa(0.75), 0);
    let t = st.timer.text();
    g.text(&t, r(q.x + 18.0, q.y + 38.0, 200.0, 48.0), 40.0, 700, WHITE, 0);
    g.text(if st.timer.end.is_some() { "en marcha" } else if st.timer.active() { "en pausa" } else { "listo" }, r(q.x + 28.0 + g.measure(&t, 40.0, 700), q.y + 58.0, 90.0, 22.0), 13.0, 400, DIM, 0);
    g.circle(q.x + q.w - 48.0, q.cy(), 27.0, 6.0, wa(0.13));
    g.arc(q.x + q.w - 48.0, q.cy(), 27.0, 6.0, 0.0, if st.timer.active() { st.timer.remaining() as f32 / st.timer.total.max(1) as f32 } else { (st.timer.total as f32 / 3600.0).min(1.0) }, ORANGE);
    let cw = (iw - 16.0) / 3.0;
    let today = st.cfg.events.iter().filter(|e| e.on(st.now.date) && !e.done_on(st.now.date)).count();
    let left = st.cfg.todos.iter().filter(|t| !t.done).count();
    let info = [(ic::CALENDAR, RED, "Calendario", if today == 0 { "Nada hoy".into() } else { format!("{today} hoy") }, A::Open(P::Calendar)),
        (ic::LIST_CHECKS, GREEN, "Tareas", if left == 0 { "Todo hecho".into() } else { format!("{left} pendientes") }, A::Open(P::Dash)),
        (ic::BELL, Col::hex(0x4CC2FF), "Avisos", if st.notifs.is_empty() { "Sin avisos".into() } else { format!("{} nuevos", st.notifs.len()) }, A::Open(P::Notifs))];
    for (k, (i, c, a, b, act)) in info.into_iter().enumerate() {
        let q = r(PAD + k as f32 * (cw + 8.0), 168.0, cw, 98.0);
        u.btn(q, 18.0, CARD, act);
        g.icon(i, q.x + 24.0, q.y + 25.0, 18.0, c);
        g.text(a, r(q.x + 15.0, q.y + 46.0, cw - 20.0, 20.0), 13.0, 600, WHITE, 0);
        g.text(&b, r(q.x + 15.0, q.y + 65.0, cw - 20.0, 18.0), 12.0, 400, DIM, 0);
    }
    let q = r(PAD, 274.0, iw, 84.0);
    u.btn(q, 18.0, CARD, A::Open(P::Notes));
    g.icon(ic::STICKY_NOTE, q.x + 26.0, q.y + 26.0, 17.0, Col::hex(0xFFD21F));
    g.text("Notas", r(q.x + 46.0, q.y + 15.0, 200.0, 22.0), 14.0, 600, WHITE, 0);
    g.text(st.notes.first().map_or("Escribe algo", |n| n.title()), r(q.x + 18.0, q.y + 46.0, iw - 36.0, 20.0), 13.0, 400, DIM, 0);
    let gx = st.gx.as_ref().map(|x| (ic::AUDIO_LINES, "Routing del GoXLR", format!("Perfil {}", x.profile), A::Open(P::Goxlr)));
    for (k, (i, a, b, act)) in [(ic::LAYOUT_PANEL_TOP, "Ventanas", "Plantillas, zonas y mosaico".to_string(), A::Open(P::Zones)), (ic::CALCULATOR, "Calculadora", "5 × 6 y Enter".to_string(), A::Open(P::Calc)), (ic::LAYERS, "Espacios", if st.cfg.spaces.is_empty() { "Varias apps de una vez".into() } else { format!("{} guardados", st.cfg.spaces.len()) }, A::Open(P::Spaces))].into_iter().chain(gx).enumerate() {
        let q = r(PAD, 366.0 + k as f32 * 72.0, iw, 64.0);
        u.btn(q, 18.0, CARD, act);
        g.icon(i, q.x + 28.0, q.cy(), 19.0, WHITE);
        g.text(a, r(q.x + 54.0, q.y + 13.0, 200.0, 20.0), 14.0, 600, WHITE, 0);
        g.text(&b, r(q.x + 54.0, q.y + 33.0, 220.0, 18.0), 12.5, 400, DIM, 0);
        g.icon(ic::CHEVRON_RIGHT, q.x + q.w - 22.0, q.cy(), 15.0, DIM);
    }
}

// ───────────── GoXLR ─────────────
const GX_W: f32 = 56.0;
const GX_H: f32 = 46.0;
const GX_TOP: f32 = 88.0;
fn gx_x() -> f32 { 122.0 }
/// Tabla de uniones: entradas arriba, salidas a la izquierda, como en la app oficial.
fn goxlr(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Routing del GoXLR");
    let Some(x) = &st.gx else {
        g.icon(ic::AUDIO_LINES, w / 2.0, 104.0, 32.0, wa(0.30));
        g.text("No encuentro el GoXLR", r(0.0, 132.0, w, 24.0), 15.0, 600, wa(0.85), 1);
        g.text("GoXLR Utility tiene que estar en marcha, aunque sea en segundo plano", r(0.0, 156.0, w, 22.0), 12.5, 400, DIM, 1);
        return
    };
    g.text(&x.profile, r(w - 260.0, 14.0, 242.0, 28.0), 13.0, 400, DIM, 2);
    let (mut row, mut col) = (None, None);
    for (n, (o, _)) in x.outs.iter().enumerate() {
        for i in 0..8u8 {
            let q = r(gx_x() + i as f32 * GX_W, GX_TOP + n as f32 * GX_H, GX_W, GX_H).inset(3.0);
            if !crate::goxlr::can(i, *o) { g.rect(r(q.cx() - 6.0, q.cy() - 1.0, 12.0, 2.0), 1.0, wa(0.16)); continue }
            let on = x.on[i as usize][*o as usize];
            let hv = u.hit(q, A::Route(i, *o));
            if hv > 0.4 { row = Some(n); col = Some(i) }
            g.rect(q, 12.0, if on { u.acc.mix(WHITE, 0.14 * hv) } else { wa(0.055 + 0.09 * hv) });
            if on { g.icon(ic::CHECK, q.cx(), q.cy(), 17.0, if u.acc.luma() > 0.45 { INK } else { WHITE }) }
        }
    }
    // Lo que se está señalando se lee mejor
    let tone = |on: bool| if on { WHITE } else { wa(0.62) };
    for (i, (_, name)) in crate::goxlr::INS.iter().enumerate() { g.text(name, r(gx_x() + i as f32 * GX_W - 4.0, GX_TOP - 30.0, GX_W + 8.0, 24.0), 12.0, 600, tone(col == Some(i as u8)), 1) }
    for (n, (_, name)) in x.outs.iter().enumerate() { g.text(name, r(20.0, GX_TOP + n as f32 * GX_H, gx_x() - 28.0, GX_H), 13.0, 600, tone(row == Some(n)), 0) }
    let y = h - 54.0;
    let msg = match st.gx_note { Some(false) => "El GoXLR no ha aceptado el cambio", Some(true) if !st.gx_dirty => "Guardado en su perfil", _ if st.gx_dirty => "Ya suena así. Guárdalo para conservarlo al apagar", _ => "Los cambios se oyen al momento" };
    g.text(msg, r(20.0, y, w - 220.0, 38.0), 12.5, 400, if st.gx_note == Some(false) { ORANGE } else { DIM }, 0);
    let q = r(w - 182.0, y + 1.0, 166.0, 36.0);
    if st.gx_dirty { let hv = u.hit(q, A::RouteSave); g.rect(q, 18.0, u.acc.mix(WHITE, 0.14 * hv)); g.text("Guardar en el perfil", q, 13.0, 600, if u.acc.luma() > 0.45 { INK } else { WHITE }, 1) }
    else { g.rect(q, 18.0, wa(0.05)); g.text("Guardar en el perfil", q, 13.0, 600, wa(0.35), 1) }
}

fn calculator(u: &mut Ui, w: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Calculadora");
    let n = st.tape.len();
    for (k, (a, b)) in st.tape.iter().rev().take(2).enumerate() {
        let q = r(12.0, 78.0 - k as f32 * 24.0, w - 24.0, 24.0);
        if k == 1 && n < 2 { break }
        let hv = u.hit(q, A::Tape(n - 1 - k));
        g.rect(q, 8.0, wa(0.07 * hv));
        g.text(a, r(q.x + 10.0, q.y, 190.0, q.h), 13.0, 500, DIM, 0);
        g.text(b, r(q.x, q.y, q.w - 10.0, q.h), 13.0, 600, wa(0.85), 2);
    }
    let s = if st.calc.is_empty() { "0" } else { &st.calc };
    let mut fs = 40.0;
    while fs > 18.0 && g.measure(s, fs, 700) > w - 48.0 { fs -= 2.0 }
    let tw = g.measure(s, fs, 700);
    g.push(r(20.0, 104.0, w - 42.0, 50.0), 0.0, 1.0, None);
    g.text(s, r((w - 24.0 - tw - 2.0).min(w - 24.0 - tw), 104.0, tw + 2.0, 50.0), fs, 700, if st.calc.is_empty() { DIM } else { WHITE }, 0);
    g.pop();
    u.ghost(32.0, 170.0, 17.0, ic::DELETE, wa(0.85), A::Key('<'));
    if let Some(v) = calc(&st.calc).filter(|_| st.calc.chars().any(|c| "+−×÷%^".contains(c))) { g.text(&format!("= {}", fmt_num(v)), r(60.0, 158.0, w - 86.0, 24.0), 14.0, 600, u.acc, 2) }
    let keys = ["C()÷", "789×", "456−", "123+", "0,%="];
    let (bw, bh) = ((w - 24.0 - 24.0) / 4.0, 50.0);
    for (ri, row) in keys.iter().enumerate() {
        for (ci, k) in row.chars().enumerate() {
            let q = r(12.0 + ci as f32 * (bw + 8.0), 192.0 + ri as f32 * (bh + 7.0), bw, bh);
            let hv = u.hit(q, A::Key(k));
            let (bg, fg) = match k { '=' => (WHITE.a(1.0 - 0.12 * hv), INK), '÷' | '×' | '−' | '+' => (wa(0.10 + 0.07 * hv), u.acc), 'C' | '(' | ')' | '%' => (wa(0.03 + 0.07 * hv), wa(0.8)), _ => (wa(CARD + 0.07 * hv), WHITE) };
            g.rect(q, 16.0, bg);
            g.text(&k.to_string(), q, 18.0, 600, fg, 1);
        }
    }
}

fn notes(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Notas");
    let lw = 236.0;
    let q = r(lw - 32.0, 14.0, 28.0, 28.0);
    let hv = u.hit(q, A::NoteNew);
    g.rect(q, 14.0, Col::hex(0xFFD21F).mix(WHITE, 0.25 * hv));
    g.icon(ic::PLUS, q.cx(), q.cy(), 15.0, INK);
    if st.notes.is_empty() { g.text("Aún no hay notas", r(8.0, 90.0, lw - 16.0, 24.0), 13.0, 500, DIM, 1) }
    for (k, n) in st.notes.iter().take(7).enumerate() {
        let q = r(10.0, 56.0 + k as f32 * 52.0, lw - 14.0, 49.0);
        let hv = u.hit(q, A::Note(k));
        g.rect(q, 13.0, wa(if k == st.note_i { 0.12 } else { 0.06 * hv }));
        g.text(n.title(), r(q.x + 13.0, q.y + 6.0, q.w - 24.0, 19.0), 13.5, 600, WHITE, 0);
        let l = n.text.lines().map(str::trim).filter(|l| !l.is_empty()).nth(1).unwrap_or("Sin más texto");
        g.text(l, r(q.x + 13.0, q.y + 25.0, q.w - 24.0, 17.0), 12.0, 400, DIM, 0);
    }
    let q = r(lw + 6.0, 10.0, w - lw - 16.0, h - 20.0);
    u.card(q);
    if st.notes.is_empty() { u.label_btn(r(q.cx() - 65.0, q.cy() - 18.0, 130.0, 36.0), "Crear una nota", A::NoteNew); return }
    u.field(r(q.x + 18.0, q.y + 16.0, q.w - 34.0, q.h - 66.0), Field::Note, "Escribe aquí…", 15.0, 500);
    g.text(if st.saved { "Guardada" } else { "Guardando…" }, r(q.x + 18.0, q.y + q.h - 42.0, 120.0, 32.0), 12.0, 500, DIM, 0);
    u.ghost(q.x + q.w - 26.0, q.y + q.h - 26.0, 16.0, ic::TRASH, DIM, A::NoteDel);
}

fn zones(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Ventanas");
    let n = st.cfg.layouts.len();
    let cw = (w - 2.0 * PAD - 16.0) / 3.0;
    let many = st.screens.len() > 1;
    if many {
        // Dónde se aplica: en todas o en una, con la plantilla que tiene cada pantalla
        let n = st.screens.len() + 1;
        let sw = (w - 2.0 * PAD - 8.0 * (n - 1) as f32) / n as f32;
        for k in 0..n {
            let q = r(PAD + k as f32 * (sw + 8.0), 56.0, sw, 58.0);
            let s = k.checked_sub(1).and_then(|k| st.screens.get(k));
            let on = st.zone_to == k.checked_sub(1);
            let hv = u.btn(q, 18.0, CARD, A::Screen(k.checked_sub(1).map_or(255, |k| k as u8)));
            if on { g.rect(q, 18.0, u.acc.a(0.16)); g.stroke(q.inset(0.75), 17.5, 1.5, u.acc) }
            let c = if on { u.acc } else { wa(0.5 + 0.3 * hv) };
            let same = st.screens.iter().all(|s| s.zone == st.screens[0].zone);
            let lay = |k: usize| st.cfg.layouts.get(k).map_or("", |l| l.name.as_str());
            let (title, sub) = match s {
                Some(s) => {
                    let (mw, mh) = if s.aspect > 1.2 { (40.0, 40.0 / s.aspect.min(2.4)) } else { (34.0 * s.aspect.max(0.4), 34.0) };
                    if let Some(l) = st.cfg.layouts.get(s.zone) { mini(r(q.x + 32.0 - mw / 2.0, q.cy() - mh / 2.0, mw, mh), &l.tree, |_, z| g.rect(z.inset(0.9), 2.5, c)) }
                    (format!("Pantalla {}", s.n), lay(s.zone))
                }
                None => { g.icon(ic::SQUARE_STACK, q.x + 31.0, q.cy(), 20.0, c); ("Todas".into(), if same { lay(st.screens[0].zone) } else { "Ahora distintas" }) }
            };
            g.text(&title, r(q.x + 62.0, q.y + 11.0, sw - 70.0, 19.0), 13.0, 600, WHITE, 0);
            g.text(sub, r(q.x + 62.0, q.y + 30.0, sw - 70.0, 17.0), 12.0, 400, DIM, 0);
        }
    }
    let top = if many { 124.0 } else { 56.0 };
    // En una pantalla baja las tarjetas encogen en vez de montarse sobre lo de abajo
    let rows = (n + (n < 9) as usize).div_ceil(3).max(1);
    let ch = ((h - 228.0 - top) / rows as f32 - 8.0).clamp(84.0, 140.0);
    let cell = |k: usize| r(PAD + (k % 3) as f32 * (cw + 8.0), top + (k / 3) as f32 * (ch + 8.0), cw, ch);
    for (k, l) in st.cfg.layouts.iter().enumerate() {
        let q = cell(k);
        let hv = u.btn(q, 18.0, CARD, A::Layout(k));
        let on = st.zone_on(k);
        if on { g.stroke(q.inset(0.75), 17.5, 1.5, u.acc) }
        mini(r(q.x + 12.0, q.y + 12.0, cw - 24.0, ch - 60.0), &l.tree, |_, c| g.rect(c.inset(1.5), 7.0, if on { u.acc.a(0.55 + 0.25 * hv) } else { wa(0.16 + 0.14 * hv) }));
        g.text(&l.name, r(q.x + 14.0, q.y + ch - 43.0, cw - 74.0, 18.0), 13.0, 600, WHITE, 0);
        g.text(&format!("Win + Ctrl + {}", k + 1), r(q.x + 14.0, q.y + ch - 25.0, cw - 74.0, 16.0), 11.0, 400, DIM, 0);
        // Qué pantallas la tienen puesta
        if many { let mut x = q.x + cw - 20.0; for s in st.screens.iter().rev().filter(|s| s.zone == k) { g.disc(x, q.y + 20.0, 10.0, INK); g.disc(x, q.y + 20.0, 8.5, u.acc); g.text(&s.n, r(x - 9.0, q.y + 11.0, 18.0, 18.0), 11.0, 700, on_acc(u), 1); x -= 21.0 } }
        u.ghost(q.x + cw - 46.0, q.y + ch - 25.0, 13.0, ic::PENCIL, DIM, A::LayoutEdit(k));
        if n > 1 { u.ghost(q.x + cw - 20.0, q.y + ch - 25.0, 13.0, ic::X, DIM, A::LayoutDel(k)) }
    }
    if n < 9 {
        let q = cell(n);
        let hv = u.hit(q, A::LayoutNew);
        g.rect(q, 18.0, wa(0.03 + 0.06 * hv));
        g.stroke(q.inset(0.75), 17.5, 1.5, wa(0.12));
        g.icon(ic::PLUS, q.cx(), q.cy() - 12.0, 20.0, WHITE);
        g.text("Crear una", r(q.x, q.cy() + 6.0, cw, 20.0), 13.0, 600, WHITE, 1);
    }
    let y = h - 224.0;
    let iw = w - 2.0 * PAD;
    let hw = (iw - 8.0) / 2.0;
    let q = r(PAD, y, hw, 40.0);
    u.btn(q, 16.0, CARD, A::Mosaic);
    g.icon(ic::LAYOUT_GRID, q.x + 22.0, q.cy(), 15.0, WHITE);
    g.text("Mosaico automático", r(q.x + 42.0, q.y, hw - 50.0, q.h), 13.0, 600, WHITE, 0);
    let q = r(PAD + hw + 8.0, y, hw, 40.0);
    let c = if st.can_undo { WHITE } else { DIM.a(0.6) };
    u.btn(q, 16.0, CARD, if st.can_undo { A::Undo } else { A::None });
    g.icon(ic::UNDO_2, q.x + 22.0, q.cy(), 15.0, c);
    g.text("Dejarlas como estaban", r(q.x + 42.0, q.y, hw - 50.0, q.h), 13.0, 600, c, 0);
    let q = r(PAD, y + 46.0, iw, 42.0);
    u.card(q);
    g.text("Enseñar las zonas siempre al arrastrar", r(q.x + 16.0, q.y, iw - 80.0, 42.0), 13.0, 600, WHITE, 0);
    u.switch(q.x + iw - 54.0, q.cy(), st.cfg.zones_always, A::ZAlways);
    let q = r(PAD, y + 94.0, iw, 42.0);
    u.card(q);
    g.text("Quitar el organizador de Windows mientras Rustydows está abierto", r(q.x + 16.0, q.y, iw - 80.0, 42.0), 13.0, 600, WHITE, 0);
    u.switch(q.x + iw - 54.0, q.cy(), st.cfg.only_ours, A::OnlyOurs);
    let q = r(PAD, y + 142.0, iw, 42.0);
    u.card(q);
    g.text("Separación", r(q.x + 16.0, q.y, 120.0, 42.0), 13.0, 600, WHITE, 0);
    u.thin_slider(r(q.x + 130.0, q.cy() - 2.5, iw - 200.0, 5.0), st.cfg.zone_gap as f32 / 32.0, WHITE, A::ZGap);
    g.text(&format!("{} px", st.cfg.zone_gap), r(q.x, q.y, iw - 16.0, 42.0), 13.0, 600, WHITE, 2);
    g.text(if many && st.zone_to.is_none() { "Win + Ctrl + número también las pone en todas las pantallas" } else if st.cfg.zones_always { "Arrastra una ventana a una zona, o llévala a la barra para elegir plantilla" } else { "Arrastra una ventana con Mayús, o llévala a la barra para elegir plantilla" }, r(PAD, y + 190.0, iw, 24.0), 12.0, 400, DIM, 1);
}
fn canvas_h(st: &State) -> f32 { (696.0 / st.aspect.max(0.5)).clamp(220.0, 430.0) }
fn zone_edit(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    let Some((_, tree)) = &st.zed else { return };
    u.ghost(26.0, 28.0, 18.0, ic::CHEVRON_LEFT, WHITE, A::Back);
    let q = r(48.0, 10.0, 300.0, 36.0);
    g.rect(q, 12.0, wa(0.06));
    u.field(r(q.x + 12.0, q.y, q.w - 24.0, q.h), Field::Zone, "Nombre", 15.0, 600);
    let q = r(w - 112.0, 10.0, 100.0, 36.0);
    let hv = u.hit(q, A::ZSave);
    g.rect(q, 18.0, u.acc.mix(WHITE, 0.2 * hv));
    g.text("Guardar", q, 13.5, 600, on_acc(u), 1);
    let c = r(PAD, 56.0, w - 2.0 * PAD, canvas_h(st));
    u.i.canvas = c.off(u.ox, u.oy);
    let zs = tree.rects();
    mini(c, tree, |k, z| {
        let b = z.inset(3.0);
        g.rect(b, 14.0, wa(0.10));
        g.push(b, 14.0, 1.0, None);
        if b.h > 74.0 { g.text(&format!("{:.0} × {:.0} %", zs[k][2] * 100.0, zs[k][3] * 100.0), r(b.x, b.cy() + 16.0, b.w, 20.0), 12.0, 500, DIM, 1) }
        g.pop();
    });
    for (k, t) in tree.cuts().into_iter().enumerate() {
        let p = r(c.x + c.w * t.q[0], c.y + c.h * t.q[1], c.w * t.q[2], c.h * t.q[3]);
        let (q, b) = if t.columnas { let x = p.x + p.w * t.en; (r(x - 7.0, p.y, 14.0, p.h), r(x - 2.0, p.cy() - 18.0, 4.0, 36.0)) } else { let y = p.y + p.h * t.en; (r(p.x, y - 7.0, p.w, 14.0), r(p.cx() - 18.0, y - 2.0, 36.0, 4.0)) };
        let hv = u.hit(q, A::ZCut(k));
        g.rect(b, 2.0, wa(0.35).mix(u.acc, hv));
    }
    mini(c, tree, |k, z| {
        let mut v: Vec<(&'static [&'static str], A)> = vec![(ic::COLUMNS_2, A::ZSplit(k, true)), (ic::ROWS_2, A::ZSplit(k, false))];
        if zs.len() > 1 { v.push((ic::X, A::ZDel(k))) }
        let tall = z.w < 116.0;
        let (n, cy) = (v.len() as f32, if z.h > 80.0 && !tall { z.cy() - 6.0 } else { z.cy() });
        for (j, (i, a)) in v.into_iter().enumerate() { let o = (j as f32 - (n - 1.0) / 2.0) * 32.0; if tall { u.round_btn(z.cx(), z.cy() + o, 13.0, i, a) } else { u.round_btn(z.cx() + o, cy, 13.0, i, a) } }
    });
    g.text("Divide una zona, quítala o arrastra los bordes", r(PAD, h - 40.0, w - 2.0 * PAD, 28.0), 12.5, 400, DIM, 1);
}

fn spaces(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Espacios");
    if st.cfg.spaces.is_empty() { g.text("Abre y coloca tus apps, y guárdalas juntas", r(PAD, 62.0, w - 24.0, 40.0), 13.0, 500, DIM, 1) }
    for (k, s) in st.cfg.spaces.iter().enumerate().take(6) {
        let q = r(PAD, 56.0 + k as f32 * 62.0, w - 24.0, 56.0);
        u.btn(q, 16.0, CARD, A::Space(k));
        g.text(&s.name, r(q.x + 16.0, q.y + 9.0, 130.0, 20.0), 14.0, 600, WHITE, 0);
        g.text(&format!("Win + Alt + {}", k + 1), r(q.x + 16.0, q.y + 29.0, 130.0, 17.0), 12.0, 400, DIM, 0);
        for (n, a) in s.apps.iter().take(6).enumerate() { u.app_icon(&icon_key(&a.launch, &a.exe, &a.aumid), q.x + 164.0 + n as f32 * 25.0, q.cy(), 20.0) }
        u.ghost(q.x + q.w - 20.0, q.cy(), 13.0, ic::X, DIM, A::SpaceDel(k));
    }
    u.label_btn(r(PAD, h - 88.0, w - 24.0, 40.0), "Guardar lo que hay abierto", A::SpaceSave);
    g.text("Win + Alt + 0 recupera la última sesión", r(PAD, h - 42.0, w - 24.0, 28.0), 12.0, 400, DIM, 1);
}
pub fn icon_key(launch: &str, exe: &str, aumid: &str) -> String { if launch.ends_with(".lnk") || launch.starts_with(crate::shell::APPS) { launch.into() } else if !exe.is_empty() && !exe.to_lowercase().contains("applicationframehost") && !exe.contains("WindowsApps") { exe.into() } else if !aumid.is_empty() { format!("shell:AppsFolder\\{aumid}") } else { exe.into() } }

// ───────────── Centro de control: tres diseños ─────────────
pub const DESIGNS: [(&str, &str); 6] = [("Bloque", "Tarjetas grandes y serenas: el de siempre"), ("Destello", "Un brillo de tu color y esferas de un vistazo"), ("Tinta", "Tipografía, líneas finas y aire"), ("Cantos", "Piezas redondas y grandes, cada una de un tono"), ("Grafito", "Bordes rectos y medidores de muescas"), ("Cartel", "Colores planos y números enormes")];
const TILES: [(&[&str], &str); 12] = [(ic::PLANE, "Avión"), (ic::LEAF, "Ahorro"), (ic::MOON, "Nocturna"), (ic::LAYOUT_PANEL_TOP, "Mosaico"), (ic::RADIO_TOWER, "Zona wifi"), (ic::SHIELD, "VPN"), (ic::MONITOR_UP, "Pantallas"), (ic::CAST, "Transmitir"), (ic::SCAN_LINE, "Recorte"), (ic::VIDEO, "Grabar"), (ic::HEADPHONES, "Sonido"), (ic::LOCK, "Bloquear")];

pub fn control_size(st: &State, d: u8) -> (f32, f32) {
    let b = st.sys.bright.is_some() as u8 as f32;
    let (w, h) = match d { 3 => (360.0, 422.0), 4 => (344.0, 346.0 + 64.0 * b), 5 => (356.0, 456.0), 1 => (356.0, 470.0), 2 => (330.0, 420.0 + 34.0 * b), _ => (372.0, 54.0 + 142.0 + 208.0 + 58.0 + 58.0 * b + 56.0) };
    // La fila de las actualizaciones
    (w, h + 48.0)
}
fn bt_text(st: &State) -> &'static str { match st.sys.bt_on { Some(true) => "Activado", Some(false) => "Desactivado", None => "No disponible" } }

fn control(u: &mut Ui, w: f32, design: u8) {
    let (g, st) = (u.g, u.st);
    let s = &st.sys;
    let net = if s.wifi { "Wi-Fi" } else if s.wifi_on.is_some() && !s.online { "Wi-Fi" } else { "Red" };
    let net_txt = if s.online { s.net.as_str() } else { "Sin conexión" };
    let iw = w - 2.0 * PAD;
    match design {
        1 => {
            let q = r(PAD, PAD, iw, 158.0);
            u.card(q);
            for (k, (v, i, n, a)) in [(st.vol, vol_icon(st.vol, st.mute), "Altavoces", A::Vol), (s.bright.unwrap_or(s.mem), if s.bright.is_some() { ic::SUN } else { ic::MEMORY_STICK }, if s.bright.is_some() { "Brillo" } else { "Memoria" }, if s.bright.is_some() { A::Bright } else { A::None })].into_iter().enumerate() {
                let (cx, cy) = (q.x + iw * (0.27 + 0.46 * k as f32), q.y + 70.0);
                g.arc(cx, cy, 50.0, 8.0, 0.625, 0.75, wa(0.15));
                g.arc(cx, cy, 50.0, 8.0, 0.625, 0.75 * v, u.acc);
                g.text(&format!("{:.0}", v * 100.0), r(cx - 40.0, cy - 22.0, 80.0, 36.0), 28.0, 700, WHITE, 1);
                g.icon(i, cx, cy + 38.0, 15.0, wa(0.8));
                g.text(n, r(cx - 60.0, cy + 58.0, 120.0, 20.0), 12.0, 600, WHITE, 1);
                u.hit(r(cx - 56.0, cy - 56.0, 112.0, 112.0), a);
            }
            for (k, (i, a, b, on, act, more)) in [(net_icon(st), net, net_txt, s.online, A::Wifi, A::Net), (ic::BLUETOOTH, "Bluetooth", bt_text(st), s.bt_on == Some(true), A::Bt, A::Tile(20))].into_iter().enumerate() {
                net_row(u, r(PAD, 178.0 + k as f32 * 62.0, iw, 56.0), i, a, b, on, act, more, 17.0);
            }
            tiles(u, r(PAD, 302.0, iw, 108.0), &[0, 2, 3, 6, 8, 9, 10, 11], 50.0);
            foot(u, 416.0, w);
        }
        2 => {
            let t = format!("{:.0}", st.vol * 100.0);
            g.text(&t, r(24.0, 14.0, 200.0, 70.0), 60.0, 700, WHITE, 0);
            g.text("%", r(30.0 + g.measure(&t, 60.0, 700), 44.0, 40.0, 30.0), 22.0, 600, wa(0.8), 0);
            g.text(if st.out_name.is_empty() { "Volumen" } else { &st.out_name }, r(24.0, 82.0, w - 48.0, 20.0), 13.0, 500, DIM, 0);
            let rows = [(net, net_txt, A::Net, s.online), ("Bluetooth", bt_text(st), A::Bt, s.bt_on == Some(true)), ("Luz nocturna", "Abrir", A::Tile(2), false), ("Modo avión", "Abrir", A::Tile(0), false), ("Mosaico", "Ordenar", A::Tile(3), false)];
            for (k, (a, b, act, on)) in rows.into_iter().enumerate() {
                let q = r(12.0, 114.0 + k as f32 * 38.0, w - 24.0, 36.0);
                let hv = u.hit(q, act);
                g.rect(q, 12.0, wa(0.07 * hv));
                g.text(a, r(24.0, q.y, 160.0, q.h), 15.0, 600, if on { WHITE } else { wa(0.72) }, 0);
                g.text(b, r(150.0, q.y, w - 174.0, q.h), 13.0, 600, if on { u.acc } else { DIM }, 2);
            }
            let mut y = 326.0;
            for (i, v, a) in [(vol_icon(st.vol, st.mute), Some(st.vol), A::Vol), (ic::SUN, s.bright, A::Bright)] {
                let Some(v) = v else { continue };
                g.icon(i, 32.0, y, 15.0, wa(0.8));
                u.thin_slider(r(54.0, y - 2.0, w - 118.0, 4.0), v, WHITE, a);
                g.text(&format!("{:.0}", v * 100.0), r(w - 60.0, y - 10.0, 36.0, 20.0), 13.0, 600, WHITE, 2);
                y += 34.0;
            }
            foot(u, y + 6.0, w);
        }
        3 => {
            let hw = (iw - 8.0) / 2.0;
            let two = u.acc;
            let [h, sat, _] = crate::walls::hsv_of(two);
            for (k, (i, a, b, on, act, more, c)) in [(net_icon(st), net, net_txt, s.online, A::Wifi, A::Net, hue(h, (sat * 0.95).min(0.8), 0.70)), (ic::BLUETOOTH, "Bluetooth", bt_text(st), s.bt_on == Some(true), A::Bt, A::Tile(20), hue((h + 0.13).fract(), (sat * 0.75).min(0.62), 0.66))].into_iter().enumerate() {
                let q = r(PAD + k as f32 * (hw + 8.0), PAD, hw, 118.0);
                let hv = u.hit(q, act);
                g.rect(q, 30.0, if on { c.mix(WHITE, 0.10 * hv) } else { wa(0.10 + 0.05 * hv) });
                g.disc(q.x + 34.0, q.y + 34.0, 19.0, wa(0.18));
                g.icon(i, q.x + 34.0, q.y + 34.0, 18.0, WHITE);
                u.ghost(q.x + q.w - 26.0, q.y + 34.0, 15.0, ic::CHEVRON_RIGHT, wa(0.8), more);
                g.text(a, r(q.x + 18.0, q.y + 64.0, q.w - 30.0, 20.0), 15.0, 700, WHITE, 0);
                g.text(b, r(q.x + 18.0, q.y + 84.0, q.w - 30.0, 18.0), 12.5, 500, wa(0.82), 0);
            }
            for (k, (v, i, a)) in [(st.vol, vol_icon(st.vol, st.mute), A::Vol), (s.bright.unwrap_or(s.mem), if s.bright.is_some() { ic::SUN } else { ic::MEMORY_STICK }, if s.bright.is_some() { A::Bright } else { A::None })].into_iter().enumerate() {
                let q = r(PAD + k as f32 * 72.0, 138.0, 64.0, 150.0);
                u.hit(q, a);
                g.rect(q, 26.0, wa(0.13));
                g.push(q, 26.0, 1.0, None);
                g.rect(r(q.x, q.y + q.h * (1.0 - v), q.w, q.h * v), 0.0, WHITE);
                g.pop();
                g.icon(i, q.cx(), q.y + q.h - 26.0, 19.0, if v > 0.2 { INK } else { WHITE });
                g.text(&format!("{:.0}", v * 100.0), r(q.x, q.y + 10.0, q.w, 20.0), 13.0, 700, if v > 0.88 { INK } else { WHITE }, 1);
            }
            for (k, t) in [2usize, 0, 3, 6, 8, 11].into_iter().enumerate() {
                let (cx, cy) = (PAD + 144.0 + 32.0 + (k % 3) as f32 * 64.0, 168.0 + (k / 3) as f32 * 76.0);
                let hv = u.hit(r(cx - 29.0, cy - 29.0, 58.0, 72.0), A::Tile(t as u8));
                g.disc(cx, cy, 26.0 + hv, wa(0.11 + 0.07 * hv));
                g.icon(TILES[t].0, cx, cy, 18.0, WHITE);
                g.text(TILES[t].1, r(cx - 32.0, cy + 27.0, 64.0, 16.0), 11.0, 500, wa(0.85), 1);
            }
            let q = r(PAD, 298.0, iw, 56.0);
            u.plate(q, 20.0, CARD);
            g.icon(ic::HEADPHONES, q.x + 28.0, q.cy(), 18.0, WHITE);
            g.text(if st.out_name.is_empty() { "Sonido" } else { &st.out_name }, r(q.x + 50.0, q.y, q.w - 170.0, q.h), 14.0, 600, WHITE, 0);
            match s.bat { Some((p, _)) => g.text(&format!("{p} %"), r(q.x, q.y, q.w - 58.0, q.h), 13.0, 600, GREEN, 2), None => g.text("Con corriente", r(q.x, q.y, q.w - 58.0, q.h), 12.5, 500, wa(0.7), 2) }
            u.round_btn(q.x + q.w - 30.0, q.cy(), 18.0, if st.mute { ic::VOLUME_X } else { ic::VOLUME_2 }, A::Mute);
            foot(u, 366.0, w);
        }
        4 => {
            let hw = (iw - 8.0) / 2.0;
            for (k, (i, a, b, on, act, more)) in [(net_icon(st), net, net_txt, s.online, A::Wifi, A::Net), (ic::BLUETOOTH, "Bluetooth", bt_text(st), s.bt_on == Some(true), A::Bt, A::Tile(20))].into_iter().enumerate() {
                let q = r(PAD + k as f32 * (hw + 8.0), PAD, hw, 84.0);
                let hv = u.hit(q, act);
                let ink = if on { on_acc(u) } else { WHITE };
                if on { g.rect(q, 6.0, u.acc.mix(WHITE, 0.15 * hv)) } else { u.plate(q, 6.0, CARD + 0.07 * hv) }
                g.icon(i, q.x + 22.0, q.y + 22.0, 17.0, ink);
                let e = r(q.x + q.w - 32.0, q.y + 8.0, 26.0, 26.0);
                let hv = u.hit(e, more);
                g.rect(e, 5.0, ink.a(0.12 * hv));
                g.icon(ic::ARROW_UP_RIGHT, e.cx(), e.cy(), 14.0, ink.a(0.8));
                g.text(a, r(q.x + 13.0, q.y + 41.0, q.w - 24.0, 18.0), 13.5, 700, ink, 0);
                g.text(b, r(q.x + 13.0, q.y + 59.0, q.w - 24.0, 16.0), 12.0, 500, ink.a(0.75), 0);
            }
            let mut y = 104.0;
            for (n, v, a) in [("Volumen", Some(st.vol), A::Vol), ("Brillo", s.bright, A::Bright)] {
                let Some(v) = v else { continue };
                let q = r(PAD, y, iw, 56.0);
                u.card(q);
                g.text(n, r(q.x + 12.0, q.y + 6.0, 160.0, 20.0), 12.5, 500, DIM, 0);
                g.text(&format!("{:.0}", v * 100.0), r(q.x + 12.0, q.y + 6.0, q.w - 24.0, 20.0), 14.0, 700, WHITE, 2);
                let z = r(q.x + 12.0, q.y + 30.0, q.w - 24.0, 15.0);
                u.hit(r(z.x, z.y - 4.0, z.w, z.h + 12.0), a);
                notches(g, z, v, if a == A::Vol && st.mute { DIM } else { u.acc });
                y += 64.0;
            }
            tiles(u, r(PAD, y, iw, 0.0), &[0, 2, 3, 6, 8, 9, 10, 11], 54.0);
            y += 124.0;
            foot(u, y, w);
        }
        5 => {
            let a = u.acc;
            let ink = on_acc(u);
            let q = r(PAD, PAD, 206.0, 148.0);
            u.hit(q, A::Vol);
            g.rect(q, 3.0, a);
            g.text(if st.mute { "En silencio" } else { "Volumen" }, r(q.x + 14.0, q.y + 10.0, 160.0, 20.0), 13.0, 700, ink, 0);
            g.text(&format!("{:.0}", st.vol * 100.0), r(q.x + 11.0, q.y + 36.0, 190.0, 84.0), 78.0, 700, ink, 0);
            g.rect(r(q.x, q.y + q.h - 12.0, q.w, 12.0), 0.0, ink.a(0.22)); g.rect(r(q.x, q.y + q.h - 12.0, q.w * st.vol, 12.0), 0.0, ink);
            let q = r(PAD + 214.0, PAD, iw - 214.0, 148.0);
            let (n, v, act) = match s.bright { Some(b) => ("Brillo", b, A::Bright), None => ("Memoria", s.mem, A::None) };
            u.hit(q, act);
            g.rect(q, 3.0, Col::hex(0xF1EFE8));
            g.text(n, r(q.x + 12.0, q.y + 10.0, q.w - 16.0, 20.0), 13.0, 700, INK, 0);
            g.text(&format!("{:.0}", v * 100.0), r(q.x + 10.0, q.y + 62.0, q.w - 12.0, 56.0), 46.0, 700, INK, 0);
            g.rect(r(q.x, q.y + q.h - 12.0, q.w, 12.0), 0.0, INK.a(0.16)); g.rect(r(q.x, q.y + q.h - 12.0, q.w * v, 12.0), 0.0, INK);
            for (k, (i, n, b, on, act, more)) in [(net_icon(st), net, net_txt, s.online, A::Wifi, A::Net), (ic::BLUETOOTH, "Bluetooth", bt_text(st), s.bt_on == Some(true), A::Bt, A::Tile(20))].into_iter().enumerate() {
                net_row(u, r(PAD, 168.0 + k as f32 * 60.0, iw, 52.0), i, n, b, on, act, more, 16.0);
            }
            tiles(u, r(PAD, 288.0, iw, 0.0), &[0, 2, 3, 6, 8, 9, 10, 11], 50.0);
            foot(u, 404.0, w);
        }
        _ => {
            match s.bat {
                Some((p, ch)) => { g.text(&format!("{p} %"), r(20.0, 14.0, 120.0, 28.0), 19.0, 700, WHITE, 0); g.text(if ch { "Cargando" } else { "Con batería" }, r(100.0, 14.0, w - 160.0, 28.0), 13.0, 500, DIM, 2); battery(g, w - 50.0, 28.0, p, ch) }
                None => { g.text("Centro de control", r(20.0, 14.0, 220.0, 28.0), 16.0, 600, WHITE, 0); g.text("Con corriente", r(150.0, 14.0, w - 170.0, 28.0), 12.5, 500, DIM, 2) }
            }
            net_row(u, r(PAD, 54.0, iw, 66.0), net_icon(st), net, net_txt, s.online, A::Wifi, A::Net, 21.0);
            net_row(u, r(PAD, 126.0, iw, 66.0), ic::BLUETOOTH, "Bluetooth", bt_text(st), s.bt_on == Some(true), A::Bt, A::Tile(20), 21.0);
            tiles(u, r(PAD, 200.0, iw, 0.0), &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], 58.0);
            let mut y = 404.0;
            big_slider(u, r(PAD, y, iw - 58.0, 50.0), st.vol, vol_icon(st.vol, st.mute), A::Vol);
            let q = r(PAD + iw - 50.0, y, 50.0, 50.0);
            u.btn(q, 16.0, if st.mute { 0.22 } else { CARD }, A::Mute);
            g.icon(ic::VOLUME_X, q.cx(), q.cy(), 18.0, WHITE);
            y += 58.0;
            if let Some(b) = s.bright {
                big_slider(u, r(PAD, y, iw - 58.0, 50.0), b, ic::SUN, A::Bright);
                let q = r(PAD + iw - 50.0, y, 50.0, 50.0);
                u.btn(q, 16.0, CARD, A::Tile(6));
                g.icon(ic::MONITOR_UP, q.cx(), q.cy(), 18.0, WHITE);
                y += 58.0;
            }
            foot(u, y + 2.0, w);
        }
    }
}
fn foot(u: &mut Ui, y: f32, w: f32) {
    let hw = (w - 2.0 * PAD - 16.0) / 3.0;
    for (k, (s, a)) in [("Aspecto", A::Open(P::Look)), ("Fondos", A::Open(P::Walls)), ("Ajustes", A::Settings)].into_iter().enumerate() { u.label_btn(r(PAD + k as f32 * (hw + 8.0), y, hw, 40.0), s, a) }
    // Busca al pulsarlo, sin esperar a la vuelta diaria
    let q = r(PAD, y + 48.0, w - 2.0 * PAD, 40.0);
    let found = u.st.upd.rel.as_ref().map(|l| format!("Actualizar a la {}", l.ver));
    let (icon, col, s) = match &found { Some(s) => (ic::ARROW_DOWN, u.acc, s.as_str()), None => (ic::REFRESH_CW, WHITE, "Buscar actualizaciones") };
    u.btn(q, 20.0, 0.09, A::UpdNow);
    let tw = u.g.measure(s, 13.0, 600);
    u.g.icon(icon, q.cx() - tw / 2.0 - 4.0, q.cy(), 15.0, col);
    u.g.text(s, r(q.cx() - tw / 2.0 + 10.0, q.y, tw + 8.0, q.h), 13.0, 600, col, 0);
}
fn net_row(u: &mut Ui, q: R, i: &'static [&'static str], a: &str, b: &str, on: bool, act: A, more: A, rad: f32) {
    let g = u.g;
    u.btn(q, 18.0, CARD, more);
    let (cx, cy) = (q.x + rad + 13.0, q.cy());
    let hv = u.hit(r(cx - rad, cy - rad, rad * 2.0, rad * 2.0), act);
    g.disc(cx, cy, rad, if on { u.acc.mix(WHITE, 0.15 * hv) } else { wa(0.13 + 0.07 * hv) });
    g.icon(i, cx, cy, rad * 0.95, if on { on_acc(u) } else { WHITE });
    let x = cx + rad + 14.0;
    g.text(a, r(x, cy - 19.0, q.w - 130.0, 20.0), 14.5, 600, WHITE, 0);
    g.text(b, r(x, cy + 1.0, q.x + q.w - x - 36.0, 18.0), 12.5, 400, wa(0.7), 0);
    g.icon(ic::CHEVRON_RIGHT, q.x + q.w - 22.0, cy, 15.0, DIM);
}
fn tiles(u: &mut Ui, q: R, which: &[usize], th: f32) {
    let g = u.g;
    let cw = (q.w - 24.0) / 4.0;
    for (k, t) in which.iter().enumerate() {
        let c = r(q.x + (k % 4) as f32 * (cw + 8.0), q.y + (k / 4) as f32 * (th + 8.0), cw, th);
        u.btn(c, 16.0, CARD, A::Tile(*t as u8));
        g.icon(TILES[*t].0, c.cx(), c.y + th * 0.36, 16.0, WHITE);
        g.text(TILES[*t].1, r(c.x + 2.0, c.y + th * 0.58, cw - 4.0, 18.0), 11.5, 500, wa(0.92), 1);
    }
}
fn big_slider(u: &mut Ui, q: R, v: f32, i: &'static [&'static str], a: A) {
    let g = u.g;
    u.hit(q, a);
    g.rect(q, 16.0, wa(0.13));
    g.push(q, 16.0, 1.0, None);
    g.rect(r(q.x, q.y, q.w * v, q.h), 0.0, WHITE);
    g.pop();
    g.icon(i, q.x + 26.0, q.cy(), 18.0, if v * q.w > 30.0 { INK } else { WHITE });
    g.text(&format!("{:.0}", v * 100.0), r(q.x, q.y, q.w - 18.0, q.h), 15.0, 600, if v > 0.93 { INK } else { WHITE }, 2);
}

fn look(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    let c = &st.cfg;
    u.head("Aspecto");
    let iw = w - 2.0 * PAD;
    let area = r(0.0, 54.0, w, h - 60.0);
    // Lo que ocupa se mide al acabar de dibujarlo: así ninguna fila nueva se queda sin poder alcanzarse
    let content = u.i.scroll.get(&P::Look).map_or(1e4, |s| s.2 + area.h);
    let dy = u.scroll(P::Look, area, content);
    let mut y = 54.0 - dy;
    // De qué panel se elige
    let sel = st.look % FAMS.len();
    let q = r(PAD, y, iw, 112.0);
    u.card(q);
    let cw = (iw - 8.0) / 6.0;
    for (k, (_, n, i)) in FAMS.into_iter().enumerate() {
        let b = r(q.x + 4.0 + (k % 6) as f32 * cw, q.y + 4.0 + (k / 6) as f32 * 52.0, cw, 52.0);
        let hv = u.hit(b, A::LookOf(k as u8));
        g.rect(b, 14.0, if k == sel { WHITE } else { wa(0.06 * hv) });
        let ink = if k == sel { INK } else { WHITE };
        g.icon(i, b.cx(), b.y + 19.0, 16.0, ink);
        g.text(n, r(b.x, b.y + 32.0, b.w, 15.0), 11.0, 600, if k == sel { INK } else { wa(0.72) }, 1);
    }
    y += 120.0;
    // Vista previa: el panel de verdad, en pequeño, con los diseños de al lado asomando
    let q = r(PAD, y, iw, 330.0);
    u.card(q);
    let p = FAMS[sel].0;
    let now = c.look_of(p);
    let n = DESIGNS.len() as f32;
    let far = (now as f32 - u.i.slide + n / 2.0).rem_euclid(n) - n / 2.0;
    if far.abs() < 0.004 || c.anim == 2 { u.i.slide = now as f32 } else { u.i.slide = (u.i.slide + far * (1.0 - (-u.i.dt * 13.0).exp())).rem_euclid(n); u.i.anim = true }
    let mut near: Vec<(f32, u8)> = (0..DESIGNS.len() as u8).map(|d| ((d as f32 - u.i.slide + n / 2.0).rem_euclid(n) - n / 2.0, d)).filter(|x| x.0.abs() < 1.7).collect();
    near.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
    let try_it = r(q.cx() - 90.0, q.y + 10.0, 180.0, 240.0);
    let hv = u.hit(try_it, A::Open(p));
    g.push(q, 18.0, 1.0, None);
    for (off, d) in near {
        let (pw, ph) = if p == P::Control { control_size(st, d) } else { size(p, st) };
        let t = off.abs().min(1.0);
        let k = (236.0 / ph).min(250.0 / pw) * (1.0 - 0.20 * t) * (1.0 + 0.015 * hv * (1.0 - t));
        let (px, py) = (q.cx() + off * 168.0 - pw * k / 2.0, q.y + 132.0 - ph * k / 2.0);
        g.scaled(px + u.ox, py + u.oy, k, || {
            let z = r(0.0, 0.0, pw, ph);
            g.push(z, 26.0, 1.0 - 0.62 * t - 0.38 * (off.abs() - 1.0).clamp(0.0, 1.0), None);
            g.rect(z, 0.0, tone(c));
            let mut fake = Inter { mouse: (-1.0, -1.0), ..Default::default() };
            draw_as(&mut Ui { g, st, a: u.a, i: &mut fake, ox: 0.0, oy: 0.0, live: false, acc: u.acc, clip: None, d: 0 }, p, pw, ph, d);
            g.stroke(z.inset(0.75), 25.5, 1.5, wa(0.14));
            g.pop();
        });
    }
    g.pop();
    u.round_btn(q.x + 26.0, q.y + 132.0, 16.0, ic::CHEVRON_LEFT, A::Design(-1));
    u.round_btn(q.x + q.w - 26.0, q.y + 132.0, 16.0, ic::CHEVRON_RIGHT, A::Design(1));
    let (n, d) = DESIGNS[now as usize];
    g.text(n, r(q.x, q.y + 258.0, q.w, 22.0), 15.0, 600, WHITE, 1);
    g.text(d, r(q.x, q.y + 279.0, q.w, 18.0), 12.5, 400, DIM, 1);
    for k in 0..DESIGNS.len() { let on = k == now as usize; let x = q.cx() + (k as f32 - 2.5) * 18.0; let ww = if on { 16.0 } else { 6.0 }; let hv = u.hit(r(x - 9.0, q.y + 301.0, 18.0, 22.0), A::DesignAt(k as u8)); g.rect(r(x - ww / 2.0, q.y + 309.0, ww, 6.0), 3.0, wa(if on { 0.95 } else { 0.25 + 0.35 * hv })) }
    y += 335.0;
    let q = r(PAD, y, iw, 42.0);
    let all = FAMS.iter().all(|f| c.look_of(f.0) == now);
    u.btn(q, 18.0, CARD, if all { A::None } else { A::DesignAll });
    g.text(&if all { format!("«{n}» está en todos los paneles") } else { format!("Usar «{n}» en todos") }, r(q.x + 16.0, q.y, iw - 60.0, 42.0), 13.0, 600, if all { DIM } else { WHITE }, 0);
    g.icon(if all { ic::CHECK } else { ic::CHEVRON_RIGHT }, q.x + q.w - 22.0, q.cy(), 15.0, DIM);
    y += 54.0;
    let q = r(PAD, y, iw, 42.0);
    u.btn(q, 18.0, CARD, A::Open(P::Walls));
    g.text("Fondos de pantalla", r(q.x + 16.0, q.y, 200.0, 42.0), 13.0, 600, WHITE, 0);
    g.text(if c.wall.on == 0 { "El de Windows" } else { crate::walls::NAMES[(c.wall.on as usize - 1) % crate::walls::N] }, r(q.x, q.y, q.w - 40.0, 42.0), 13.0, 500, DIM, 2);
    g.icon(ic::CHEVRON_RIGHT, q.x + q.w - 22.0, q.cy(), 15.0, DIM);
    y += 47.0;
    let title = |s: &str, y: f32| g.text(s, r(PAD + 8.0, y, 260.0, 22.0), 12.5, 600, DIM, 0);
    title("Color", y);
    let q = r(PAD, y + 26.0, iw, 50.0);
    u.card(q);
    for (k, col) in ACCENTS.iter().enumerate() {
        let x = q.x + (k as f32 + 0.5) * iw / 8.0;
        let hv = u.hit(r(x - 19.0, q.y, 38.0, q.h), A::Accent(k as u8));
        g.disc(x, q.cy(), 10.0 + hv, *col);
        if k as u8 == c.accent { g.circle(x, q.cy(), 14.5, 2.0, WHITE) }
    }
    y += 88.0;
    title("Fondo de la barra", y);
    let q = r(PAD, y + 26.0, iw, 86.0);
    u.card(q);
    for k in 0..9 {
        let x = q.x + (k as f32 + 0.5) * iw / 9.0;
        let hv = u.hit(r(x - 18.0, q.y, 36.0, 46.0), A::Tone(k as u8));
        let col = TONES.get(k).map_or_else(|| hue(c.hue, 0.78, 0.45), |t| t.1.mix(WHITE, 0.06));
        g.disc(x, q.y + 25.0, 10.5 + hv, col);
        g.circle(x, q.y + 25.0, 10.5 + hv, 1.0, wa(0.25));
        if k as u8 == c.tone.min(8) { g.circle(x, q.y + 25.0, 14.5, 2.0, WHITE) }
    }
    let s = r(q.x + 18.0, q.y + 60.0, iw - 36.0, 10.0);
    u.hit(r(s.x, s.y - 8.0, s.w, 26.0), A::Hue);
    let st7: Vec<(f32, Col)> = (0..7).map(|k| (k as f32 / 6.0, hue(k as f32 / 6.0, 0.72, 0.85))).collect();
    g.grad(s, 5.0, (s.x, 0.0), (s.x + s.w, 0.0), &st7);
    g.disc(s.x + s.w * c.hue, s.cy(), 8.0, WHITE);
    g.disc(s.x + s.w * c.hue, s.cy(), 5.5, hue(c.hue, 0.72, 0.85));
    y += 124.0;
    title(if c.glass { "Cuánto tinte lleva el cristal" } else { "Cómo de opacos son los paneles" }, y);
    let q = r(PAD, y + 26.0, iw, 44.0);
    u.card(q);
    u.thin_slider(r(q.x + 18.0, q.cy() - 2.5, iw - 86.0, 5.0), (c.opacity - 0.5) / 0.5, WHITE, A::Opacity);
    g.text(&format!("{:.0} %", c.opacity * 100.0), r(q.x, q.y, q.w - 16.0, q.h), 13.0, 600, WHITE, 2);
    y += 82.0;
    let seg = |u: &mut Ui, name: &str, opts: &[(&str, A, bool)], y: f32| {
        title(name, y);
        let q = r(PAD, y + 26.0, iw, 40.0);
        u.card(q);
        let sw = (iw - 8.0) / opts.len() as f32;
        for (k, (s, a, on)) in opts.iter().enumerate() {
            let b = r(q.x + 4.0 + k as f32 * sw, q.y + 4.0, sw, 32.0);
            let hv = u.hit(b, *a);
            g.rect(b, 14.0, if *on { WHITE } else { wa(0.06 * hv) });
            g.text(s, b, 13.0, 600, if *on { INK } else { WHITE }, 1);
        }
    };
    seg(u, "Material", &[("Sólido", A::Glass(false), !c.glass), ("Cristal", A::Glass(true), c.glass)], y);
    y += 78.0;
    let e = |k: u8| (EDGES[k as usize], A::Edge(k), c.edge == k);
    title("Marco", y);
    chips(u, r(PAD, y + 26.0, iw, 0.0), 3, &[e(0), e(1), e(2), e(3), e(4), e(5)]);
    y += 114.0;
    if c.edge != 0 { ink_row(u, r(PAD, y, iw, 42.0), "Color y grosor del marco", &c.frame, A::InkOpen(0)); y += 47.0 }
    let e = |k: u8| (crate::ambient::NAMES[k as usize], A::Air(k), c.air == k);
    title("Efecto en reposo", y);
    chips(u, r(PAD, y + 26.0, iw, 0.0), 3, &[e(0), e(1), e(2), e(3), e(4), e(5), e(6), e(7)]);
    y += 150.0;
    if c.air != 0 {
        value(u, r(PAD, y, iw, 42.0), "Cantidad", c.air_amt, A::AirAmt); y += 47.0;
        ink_row(u, r(PAD, y, iw, 42.0), "Color, tamaño y velocidad", &c.airink, A::InkOpen(2)); y += 47.0;
    }
    let e = |k: u8| (crate::musica::NAMES[k as usize], A::Beat(k), c.beat == k);
    title("Con la música", y);
    chips(u, r(PAD, y + 26.0, iw, 0.0), 3, &[e(0), e(1), e(2), e(3), e(4), e(5)]);
    y += 114.0;
    if c.beat != 0 {
        value(u, r(PAD, y, iw, 42.0), "Intensidad", c.beat_amt, A::BeatAmt); y += 47.0;
        let q = r(PAD, y, iw, 42.0);
        u.card(q);
        g.text("Color de la carátula", r(q.x + 16.0, q.y, iw - 80.0, 42.0), 13.0, 600, WHITE, 0);
        u.switch(q.x + iw - 54.0, q.cy(), c.beat_art, A::BeatArt(!c.beat_art));
        y += 47.0;
    }
    let e = |k: u8| (crate::melt::STYLES[k as usize], A::Melt(k), c.melt == k);
    seg(u, "Transición al cambiar de aspecto", &[e(0), e(1), e(2), e(3)], y);
    y += 78.0;
    title("Efectos de las ventanas", y);
    y += 26.0;
    for k in 0..5u8 {
        let all = k == 0;
        let q = r(PAD, y, iw, 42.0);
        u.card(q);
        let v = c.fx[k.max(1) as usize - 1];
        let same = c.fx.iter().all(|f| *f == c.fx[0]);
        g.text(if all { "Todos" } else { crate::fx::ACTS[k as usize - 1] }, r(q.x + 16.0, q.y, 120.0, 42.0), 13.0, 600, WHITE, 0);
        u.ghost(q.x + iw - 218.0, q.cy(), 15.0, ic::CHEVRON_LEFT, WHITE, if all { A::FxAll(0) } else { A::FxStep(k - 1, -1) });
        g.text(if all && !same { "A tu gusto" } else { crate::fx::NAMES[v as usize % crate::fx::NAMES.len()] }, r(q.x + iw - 204.0, q.y, 130.0, 42.0), 13.0, 600, if v == 0 && (!all || same) { DIM } else { u.acc }, 1);
        u.ghost(q.x + iw - 62.0, q.cy(), 15.0, ic::CHEVRON_RIGHT, WHITE, if all { A::FxAll(1) } else { A::FxStep(k - 1, 1) });
        if !all && v != 0 { let h = u.hit(r(q.x + iw - 40.0, q.y + 6.0, 30.0, 30.0), A::FxTry(k - 1)); g.disc(q.x + iw - 25.0, q.cy(), 13.0, wa(0.08 + 0.12 * h)); g.poly(&[(q.x + iw - 28.0, q.cy() - 4.5), (q.x + iw - 20.0, q.cy()), (q.x + iw - 28.0, q.cy() + 4.5)], WHITE) }
        y += 47.0;
    }
    ink_row(u, r(PAD, y, iw, 42.0), "Color de los efectos", &c.fxink, A::InkOpen(1)); y += 47.0;
    y += 8.0;
    let e = |k: u8| (["Carrusel", "Cinta", "Lista", "Windows"][k as usize], A::AltTab(k), c.alt == k);
    seg(u, "Alt + Tab", &[e(0), e(1), e(2), e(3)], y);
    y += 78.0;
    seg(u, "Animación de la barra", &[("Elástica", A::Anim(0), c.anim == 0), ("Suave", A::Anim(1), c.anim == 1), ("Ninguna", A::Anim(2), c.anim == 2)], y);
    y += 78.0;
    seg(u, "Posición", &[("Abajo", A::Top(false), !c.top), ("Arriba", A::Top(true), c.top)], y);
    y += 78.0;
    let e = |k: u8| (["↖", "↗", "↙", "↘", "No"][k as usize], A::Bub([1, 0, 3, 2, 4][k as usize]), c.bub == [1, 0, 3, 2, 4][k as usize]);
    seg(u, "Burbuja de avisos en los juegos", &[e(0), e(1), e(2), e(3), e(4)], y);
    y += 78.0;
    let mut opts = vec![("Avisos en la barra", c.popups, A::Popups), ("La tecla Windows abre el lanzador", c.win_key, A::WinKey), ("Win + N, A, S, Q, H, B y W abren Rustydows", c.win_panels, A::WinPanels), ("Hablarle con Win + J", c.voice, A::Voice), ("Lo que no entienda, pedírselo a Claude", c.ia, A::Ia), ("Guardar lo que copias en Win + Q", c.clips, A::Clips), ("Una barra en cada pantalla", c.all_monitors, A::Monitors), ("Abrir al iniciar Windows", st.autostart, A::Autostart)];
    if c.ia { opts.insert(5, ("Modo libre: que Claude maneje el PC por ti", c.ia_libre, A::IaFree)) }
    for (s, on, a) in opts {
        // Con qué modelo, justo debajo de activar a Claude
        if a == A::IaFree {
            let m = crate::ia::MODELS.iter().position(|m| m.0 == c.ia_modelo);
            let t = format!("Modelo de Claude · {}", m.map_or(c.ia_modelo.as_str(), |k| crate::ia::MODELS[k].2));
            let o: Vec<(&str, A, bool)> = crate::ia::MODELS.iter().enumerate().map(|(k, x)| (x.1, A::IaModel(k as u8), m == Some(k))).collect();
            seg(u, &t, &o, y);
            y += 78.0;
            let l = c.pide();
            seg(u, ["Permisos · pregunta lo delicado", "Permisos · pregunta solo lo grave", "Permisos · no pregunta nada"][l as usize], &[("Normal", A::IaPide(0), l == 0), ("Turbo", A::IaPide(1), l == 1), ("YOLO", A::IaPide(2), l == 2)], y);
            y += 78.0;
            if c.voice {
                seg(u, "Conversación: actúa mientras hablas", &[("No", A::IaVivo(0), c.ia_vivo == 0), ("Rápida", A::IaVivo(1), c.ia_vivo == 1), ("Con tu modelo", A::IaVivo(2), c.ia_vivo > 1)], y);
                y += 78.0;
            }
        }
        let q = r(PAD, y, iw, 42.0);
        u.card(q);
        g.text(s, r(q.x + 16.0, q.y, iw - 80.0, 42.0), 13.0, 600, WHITE, 0);
        u.switch(q.x + iw - 54.0, q.cy(), on, a);
        y += 47.0;
    }
    let q = r(PAD, y, iw, 42.0);
    u.btn(q, 18.0, CARD, A::Open(P::Update));
    g.text("Actualizaciones", r(q.x + 16.0, q.y, 200.0, 42.0), 13.0, 600, WHITE, 0);
    match &st.upd.rel { Some(l) => g.text(&format!("Lista la {}", l.ver), r(q.x, q.y, q.w - 40.0, 42.0), 13.0, 600, u.acc, 2), None => g.text(&format!("Versión {}", crate::actualiza::VER), r(q.x, q.y, q.w - 40.0, 42.0), 13.0, 500, DIM, 2) }
    g.icon(ic::CHEVRON_RIGHT, q.x + q.w - 22.0, q.cy(), 15.0, DIM);
    y += 47.0;
    let q = r(PAD, y + 2.0, iw, 40.0);
    u.btn(q, 20.0, CARD, A::Quit);
    g.text("Cerrar Rustydows y volver a la barra de Windows", q, 13.0, 600, RED, 1);
    u.scroll_len(P::Look, area, q.y + q.h + 14.0 + dy - area.y);
    u.scroll_end();
}

/// Opciones en varias filas.
fn chips(u: &mut Ui, q: R, cols: usize, opts: &[(&str, A, bool)]) {
    let g = u.g;
    let q = r(q.x, q.y, q.w, 8.0 + 36.0 * opts.len().div_ceil(cols) as f32 - 4.0);
    u.card(q);
    let cw = (q.w - 8.0) / cols as f32;
    for (k, (s, a, on)) in opts.iter().enumerate() {
        let b = r(q.x + 4.0 + (k % cols) as f32 * cw, q.y + 4.0 + (k / cols) as f32 * 36.0, cw, 32.0);
        let hv = u.hit(b, *a);
        g.rect(b, 14.0, if *on { WHITE } else { wa(0.06 * hv) });
        g.text(s, b, 13.0, 600, if *on { INK } else { WHITE }, 1);
    }
}
fn ink_row(u: &mut Ui, q: R, s: &str, c: &Ink, a: A) {
    let g = u.g;
    u.btn(q, 18.0, CARD, a);
    g.text(s, r(q.x + 16.0, q.y, q.w - 90.0, q.h), 13.0, 600, WHITE, 0);
    let col = c.col(u.acc);
    g.disc(q.x + q.w - 48.0, q.cy(), 9.0, col.a(1.0));
    g.circle(q.x + q.w - 48.0, q.cy(), 9.0, 1.0, wa(0.3));
    g.icon(ic::CHEVRON_RIGHT, q.x + q.w - 22.0, q.cy(), 15.0, DIM);
}
/// Fila con nombre, deslizador y porcentaje.
fn value(u: &mut Ui, q: R, s: &str, v: f32, a: A) {
    let g = u.g;
    u.card(q);
    g.text(s, r(q.x + 16.0, q.y, 150.0, q.h), 13.0, 600, WHITE, 0);
    let x = q.x + 172.0;
    u.thin_slider(r(x, q.cy() - 2.5, q.w - 172.0 - 66.0, 5.0), v, WHITE, a);
    g.text(&format!("{:.0} %", v * 100.0), r(q.x, q.y, q.w - 16.0, q.h), 13.0, 600, WHITE, 2);
}
/// Deslizador sobre una franja de color.
fn swatch(u: &mut Ui, q: R, name: &str, v: f32, text: &str, stops: &[(f32, Col)], knob: Col, a: A) {
    let g = u.g;
    g.text(name, r(q.x + 8.0, q.y, 160.0, 22.0), 12.5, 600, DIM, 0);
    g.text(text, r(q.x, q.y, q.w - 8.0, 22.0), 12.5, 600, wa(0.8), 2);
    let s = r(q.x + 10.0, q.y + 29.0, q.w - 20.0, 12.0);
    u.hit(r(s.x, s.y - 7.0, s.w, 26.0), a);
    // Cuadrícula bajo los colores transparentes
    if matches!(a, A::Ink(3)) { g.push(s, 6.0, 1.0, None); for k in 0..(s.w / 6.0) as i32 + 1 { for j in 0..2 { if (k + j) % 2 == 0 { g.rect(r(s.x + k as f32 * 6.0, s.y + j as f32 * 6.0, 6.0, 6.0), 0.0, wa(0.16)) } } } g.pop() }
    g.grad(s, 6.0, (s.x, 0.0), (s.x + s.w, 0.0), stops);
    let x = s.x + s.w * v.clamp(0.0, 1.0);
    g.disc(x, s.cy(), 9.5, Col(0.0, 0.0, 0.0, 0.25)); g.disc(x, s.cy(), 8.5, WHITE); g.disc(x, s.cy(), 6.0, knob.a(1.0));
}
/// Editor de un color, con muestra viva de dónde se usa.
fn ink(u: &mut Ui, w: f32, wall: bool) {
    let (g, st) = (u.g, u.st);
    let c = &st.cfg;
    let iw = w - 2.0 * PAD;
    let k = st.ink;
    let mut y = 54.0;
    let (h, s, v) = if wall {
        let i = (k.max(3) as usize - 3) % 5;
        u.head(&format!("Color: {}", crate::walls::slots(c.wall.on)[i].to_lowercase()));
        let q = r(PAD, y, iw, 204.0);
        thumb(u, q, c.wall.on.max(1), 18.0);
        y += 212.0;
        let x = c.wall.scene(c.wall.on).cols[i];
        (x[0], x[1], x[2])
    } else {
        u.head(["Marco de la barra", "Efectos de las ventanas", "Efecto en reposo"][k as usize % 3]);
        let i = [&c.frame, &c.fxink, &c.airink][k as usize % 3];
        let q = r(PAD, y, iw, 96.0);
        g.push(q, 18.0, 1.0, None);
        g.grad(q, 0.0, (q.x, q.y), (q.x + q.w, q.y + q.h), &[(0.0, Col::hex(0x4B4F73)), (1.0, Col::hex(0x9B7F93))]);
        g.pop();
        if k == 1 {
            let z = i.wide();
            for j in 0..5 { let f = j as f32; let m = r(q.cx() - 62.0 - f * 13.0, q.y + 18.0 + f * 1.5, 124.0, 60.0); g.stroke(m, 9.0, 2.0 * z, i.col(u.acc).dim(0.8 * (1.0 - f / 5.0).powi(2))) }
            g.rect(r(q.cx() - 62.0, q.y + 18.0, 124.0, 60.0), 9.0, Col::hex(0x1B1D26)); g.rect(r(q.cx() - 50.0, q.y + 30.0, 60.0, 6.0), 3.0, wa(0.5)); g.rect(r(q.cx() - 50.0, q.y + 44.0, 90.0, 6.0), 3.0, wa(0.22));
        } else {
            base(g, c, r(q.x + 24.0, q.cy() - 20.0, 214.0, 40.0), 20.0);
            base(g, c, r(q.x + 246.0, q.cy() - 20.0, q.w - 270.0, 40.0), 20.0);
            g.text(&hhmm(st.now.mins()), r(q.x + 246.0, q.cy() - 20.0, q.w - 270.0, 40.0), 14.0, 600, WHITE, 1);
        }
        y += 104.0;
        let q = r(PAD, y, iw, 42.0);
        u.card(q);
        g.text("Seguir el color de acento", r(q.x + 16.0, q.y, iw - 80.0, 42.0), 13.0, 600, WHITE, 0);
        u.switch(q.x + iw - 54.0, q.cy(), !i.own, A::InkOwn);
        y += 50.0;
        let q = r(PAD, y, iw, 50.0);
        u.card(q);
        for (n, col) in ACCENTS.iter().enumerate() { let x = q.x + (n as f32 + 0.5) * iw / 8.0; let hv = u.hit(r(x - 19.0, q.y, 38.0, q.h), A::InkSw(n as u8)); g.disc(x, q.cy(), 10.0 + hv, *col); let m = crate::walls::hsv_of(*col); if i.own && (m[0] - i.h).abs() + (m[1] - i.s).abs() + (m[2] - i.v).abs() < 0.01 { g.circle(x, q.cy(), 14.5, 2.0, WHITE) } }
        y += 62.0;
        if i.own { (i.h, i.s, i.v) } else { let m = crate::walls::hsv_of(u.acc); (m[0], m[1], m[2]) }
    };
    let now = hue(h, s, v);
    let rows: [(&str, f32, String, Vec<(f32, Col)>, Col); 3] = [
        ("Tono", h, format!("{:.0}°", h * 360.0), (0..7).map(|k| (k as f32 / 6.0, hue(k as f32 / 6.0, 0.85, 1.0))).collect(), hue(h, 0.85, 1.0)),
        ("Saturación", s, format!("{:.0} %", s * 100.0), vec![(0.0, hue(h, 0.0, v.max(0.25))), (1.0, hue(h, 1.0, v.max(0.25)))], now),
        ("Brillo", v, format!("{:.0} %", v * 100.0), vec![(0.0, hue(h, s, 0.0)), (1.0, hue(h, s, 1.0))], now),
    ];
    for (n, (name, val, text, stops, knob)) in rows.iter().enumerate() { swatch(u, r(PAD, y, iw, 52.0), name, *val, text, stops, *knob, A::Ink(n as u8)); y += 56.0 }
    if wall { return }
    let i = [&c.frame, &c.fxink, &c.airink][k as usize % 3];
    swatch(u, r(PAD, y, iw, 52.0), "Opacidad", i.a, &format!("{:.0} %", i.a * 100.0), &[(0.0, now.a(0.0)), (1.0, now)], now, A::Ink(3));
    y += 56.0;
    let gray = [(0.0, wa(0.10)), (1.0, wa(0.34))];
    for (n, name, val) in [(4u8, if k == 2 { "Tamaño" } else { "Grosor" }, i.w), (5, "Velocidad", i.sp)] {
        // La velocidad de los efectos de ventana es fija
        if k == 1 && n == 5 { break }
        swatch(u, r(PAD, y, iw, 52.0), name, val, &format!("{:.0} %", val * 200.0), &gray, WHITE, A::Ink(n)); y += 56.0
    }
}

// ───────────── Fondos ─────────────
fn thumb(u: &Ui, q: R, k: u8, rad: f32) {
    match u.a.walls.get(k as usize - 1) { Some(Some(b)) => u.g.image(b, q, rad, 1.0), _ => u.g.rect(q, rad, wa(0.06)) }
}
fn walls(u: &mut Ui, w: f32, h: f32) {
    use crate::walls::*;
    let (g, st) = (u.g, u.st);
    let c = &st.cfg.wall;
    u.head("Fondos de pantalla");
    let iw = w - 2.0 * PAD;
    let area = r(0.0, 54.0, w, h - 60.0);
    let (cw, th) = ((iw - 16.0) / 3.0, 106.0);
    let dy = u.scroll(P::Walls, area, 3.0 * (th + 8.0) + 50.0 + if c.on == 0 { 0.0 } else { 112.0 + 124.0 + 3.0 * 47.0 + 8.0 + 78.0 + 46.0 });
    let mut y = 54.0 - dy;
    for k in 0..N {
        let q = r(PAD + (k % 3) as f32 * (cw + 8.0), y + (k / 3) as f32 * (th + 8.0), cw, th);
        let on = c.on == k as u8 + 1;
        let hv = u.hit(q, A::Wall(k as u8 + 1));
        thumb(u, q, k as u8 + 1, 16.0);
        g.push(q, 16.0, 1.0, None);
        g.grad(r(q.x, q.y + th - 46.0, cw, 46.0), 0.0, (0.0, q.y + th - 46.0), (0.0, q.y + th), &[(0.0, Col(0.0, 0.0, 0.0, 0.0)), (1.0, Col(0.0, 0.0, 0.0, 0.55))]);
        g.pop();
        g.text(NAMES[k], r(q.x + 12.0, q.y + th - 28.0, cw - 24.0, 20.0), 13.0, 600, WHITE, 0);
        if on { g.stroke(q.inset(1.25), 14.75, 2.5, u.acc) } else { g.stroke(q.inset(0.75), 15.25, 1.5, wa(0.08 + 0.35 * hv)) }
    }
    y += 3.0 * (th + 8.0);
    let hw = (iw - 8.0) / 2.0;
    let q = r(PAD, y, hw, 42.0);
    let hv = u.hit(q, A::Wall(0));
    g.rect(q, 18.0, if c.on == 0 { WHITE } else { wa(CARD + 0.07 * hv) });
    g.text("El de Windows", q, 13.0, 600, if c.on == 0 { INK } else { WHITE }, 1);
    let q = r(PAD + hw + 8.0, y, hw, 42.0);
    u.btn(q, 18.0, CARD, A::WallPick);
    g.text("Elegir una imagen…", q, 13.0, 600, WHITE, 1);
    y += 50.0;
    if c.on == 0 { return u.scroll_end() }
    let s = c.scene(c.on);
    let title = |t: &str, y: f32| g.text(t, r(PAD + 8.0, y, 300.0, 22.0), 12.5, 600, DIM, 0);
    title("Paleta", y);
    let q = r(PAD, y + 26.0, iw, 78.0);
    u.card(q);
    for (k, (name, p)) in PALETTES.iter().enumerate() {
        let z = r(q.x + 6.0 + k as f32 * (iw - 12.0) / 8.0, q.y, (iw - 12.0) / 8.0, q.h);
        let hv = u.hit(z, A::WallPal(k as u8));
        let d = r(z.cx() - 17.0 - hv, q.y + 12.0 - hv, 34.0 + 2.0 * hv, 34.0 + 2.0 * hv);
        g.grad(d, 17.0 + hv, (0.0, d.y), (0.0, d.y + d.h), &[(0.0, Col::hex(p[0])), (0.52, Col::hex(p[1])), (0.54, Col::hex(p[2])), (0.76, Col::hex(p[2])), (0.78, Col::hex(p[3])), (1.0, Col::hex(p[3]))]);
        if s.cols == palette(k) { g.circle(d.cx(), d.cy(), 20.5, 2.0, WHITE) }
        g.text(name, r(z.x - 4.0, q.y + 53.0, z.w + 8.0, 18.0), 11.0, 500, wa(0.8), 1);
    }
    y += 112.0;
    title("Colores", y);
    let q = r(PAD, y + 26.0, iw, 90.0);
    u.card(q);
    for (k, x) in s.cols.iter().enumerate() {
        let z = r(q.x + k as f32 * iw / 5.0, q.y, iw / 5.0, q.h);
        let hv = u.hit(z, A::InkOpen(k as u8 + 3));
        g.disc(z.cx(), q.y + 34.0, 19.0 + hv, hue(x[0], x[1], x[2]));
        g.circle(z.cx(), q.y + 34.0, 19.0 + hv, 1.5, wa(0.25 + 0.5 * hv));
        g.text(slots(c.on)[k], r(z.x, q.y + 62.0, z.w, 18.0), 12.0, 500, wa(0.85), 1);
    }
    y += 124.0;
    for (k, name, v) in [(0u8, "Velocidad", s.speed), (1, detail(c.on), s.amount), (2, "Brillo", s.light)] { value(u, r(PAD, y, iw, 42.0), name, v, A::WallS(k)); y += 47.0 }
    y += 8.0;
    title("Fluidez", y); g.text("Nitidez", r(PAD + hw + 16.0, y, 200.0, 22.0), 12.5, 600, DIM, 0);
    chips(u, r(PAD, y + 26.0, hw, 0.0), 2, &[("30 por segundo", A::WallFps(30), c.fps != 60), ("60", A::WallFps(60), c.fps == 60)]);
    chips(u, r(PAD + hw + 8.0, y + 26.0, hw, 0.0), 2, &[("Completa", A::WallFine(true), c.fine), ("Ahorro", A::WallFine(false), !c.fine)]);
    y += 78.0;
    u.label_btn(r(PAD, y, iw, 38.0), "Volver a los colores de serie", A::WallReset);
    u.scroll_end();
}

fn tray(u: &mut Ui) {
    for (n, k) in (0..u.st.tray.len()).filter(|k| u.st.tray[*k].shown()).enumerate() {
        let q = r(12.0 + (n % 6) as f32 * 46.0, 12.0 + (n / 6) as f32 * 46.0, 46.0, 46.0);
        let hv = u.hit(q, A::TrayI(k));
        u.g.rect(q.inset(3.0), 12.0, wa(0.11 * hv));
        let t = &u.st.tray[k];
        u.app_icon(&t.icon, q.cx(), q.cy(), 20.0);
    }
}

fn notif_col(name: &str) -> Col { let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)); ACCENTS[(h % 7) as usize] }
fn notifs(u: &mut Ui, w: f32) {
    let (g, st) = (u.g, u.st);
    g.text(&st.now.date.largo(), r(20.0, 13.0, 260.0, 24.0), 16.0, 600, WHITE, 0);
    let n = st.notifs.len();
    g.text(&match n { 0 => "Sin avisos".into(), 1 => "1 aviso".into(), n => format!("{n} avisos") }, r(20.0, 36.0, 200.0, 18.0), 12.5, 400, DIM, 0);
    u.ghost(w - 64.0, 32.0, 17.0, ic::SETTINGS, wa(0.85), A::Tile(21));
    u.ghost(w - 30.0, 32.0, 17.0, ic::TRASH, wa(0.85), A::NotifClear);
    let area = r(0.0, 68.0, w, 76.0 * n.clamp(1, 5) as f32);
    if n == 0 { g.text("Todo tranquilo por aquí", area, 13.0, 500, DIM, 1) }
    let dy = u.scroll(P::Notifs, area, 76.0 * n as f32);
    for (k, t) in st.notifs.iter().enumerate() {
        let q = r(PAD, area.y + k as f32 * 76.0 - dy, w - 24.0, 70.0);
        if q.y > area.y + area.h || q.y + q.h < area.y { continue }
        let hv = u.hit(q, A::NotifGo(k));
        let c = notif_col(&t.app);
        u.plate(q, 18.0, CARD + 0.04 * hv);
        if u.d < 2 { g.grad(q, 18.0, (q.x, 0.0), (q.x + q.w * 0.7, 0.0), &[(0.0, c.a(0.20)), (1.0, c.a(0.0))]) }
        u.app_icon(&if t.aumid.is_empty() { String::new() } else { format!("shell:AppsFolder\\{}", t.aumid) }, q.x + 32.0, q.cy(), 36.0);
        g.text(if t.title.is_empty() { &t.app } else { &t.title }, r(q.x + 62.0, q.y + 13.0, q.w - 126.0, 20.0), 14.0, 600, WHITE, 0);
        g.text(&t.body.replace('\n', " "), r(q.x + 62.0, q.y + 34.0, q.w - 76.0, 19.0), 12.5, 400, wa(0.78), 0);
        if hv > 0.3 { u.ghost(q.x + q.w - 20.0, q.y + 20.0, 13.0, ic::X, wa(0.8 * hv), A::NotifX(t.id)) } else { g.text(&t.time, r(q.x, q.y + 13.0, q.w - 14.0, 20.0), 11.5, 400, DIM, 2) }
    }
    u.scroll_end();
    let y = area.y + area.h + 4.0;
    let q = r(PAD, y, w - 24.0, 124.0);
    u.card(q);
    let d = st.now.date;
    let m = MESES[d.m as usize - 1];
    g.text(&format!("{}{} {}", m[..1].to_uppercase(), &m[1..], d.y), r(q.x + 16.0, q.y + 10.0, 200.0, 24.0), 13.5, 600, WHITE, 0);
    u.ghost(q.x + q.w - 24.0, q.y + 22.0, 15.0, ic::EXPAND, wa(0.85), A::Open(P::Calendar));
    week(u, r(q.x + 4.0, q.y + 46.0, q.w - 8.0, 66.0));
}

fn calendar(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    let lw = 446.0;
    let q = r(10.0, 10.0, lw, h - 20.0);
    u.card(q);
    let m = st.cal_month;
    let name = MESES[(m.m.max(1) - 1) as usize];
    g.text(&format!("{}{} {}", name[..1].to_uppercase(), &name[1..], m.y), r(q.x + 18.0, q.y + 12.0, 220.0, 28.0), 16.0, 600, WHITE, 0);
    u.ghost(q.x + lw - 62.0, q.y + 26.0, 16.0, ic::CHEVRON_LEFT, WHITE, A::Month(-1));
    u.ghost(q.x + lw - 28.0, q.y + 26.0, 16.0, ic::CHEVRON_RIGHT, WHITE, A::Month(1));
    let cw = (lw - 20.0) / 7.0;
    for (k, d) in DIAS.iter().enumerate() { g.text(d, r(q.x + 10.0 + k as f32 * cw, q.y + 48.0, cw, 18.0), 11.5, 500, DIM, 1) }
    let first = Date::new(m.y, m.m.max(1), 1);
    let st0 = first.add(-(first.wd() as i64));
    let rows = if st0.add(35).m == m.m { 6 } else { 5 };
    let ch = (h - 20.0 - 72.0 - 62.0) / rows as f32;
    for k in 0..rows * 7 {
        let d = st0.add(k as i64);
        let (cx, cy) = (q.x + 10.0 + ((k % 7) as f32 + 0.5) * cw, q.y + 72.0 + ((k / 7) as f32 + 0.5) * ch - 3.0);
        let hv = u.hit(r(cx - cw / 2.0, cy - ch / 2.0, cw, ch), A::Day(d));
        let (hoy, sel) = (d == st.now.date, d == st.cal_day);
        let b = r(cx - 17.0, cy - 16.0, 34.0, 32.0);
        g.rect(b, 12.0, if hoy { WHITE } else { wa(if sel { 0.18 } else { 0.08 * hv }) });
        if hoy && sel { g.stroke(b.inset(-2.5), 14.0, 1.5, wa(0.5)) }
        g.text(&d.d.to_string(), b, 14.0, 600, if hoy { INK } else if d.m != m.m { wa(0.3) } else { WHITE }, 1);
        let ev: Vec<&Event> = st.cfg.events.iter().filter(|e| e.on(d)).take(4).collect();
        for (n, e) in ev.iter().enumerate() { g.disc(cx + (n as f32 - (ev.len() as f32 - 1.0) / 2.0) * 6.0, cy + 20.0, 2.0, ACCENTS[(e.id % 7) as usize]) }
    }
    // Una frase y listo
    let f = r(q.x + 8.0, q.y + q.h - 50.0, lw - 16.0, 42.0);
    g.rect(f, 14.0, wa(0.08));
    g.icon(ic::PLUS, f.x + 20.0, f.cy(), 15.0, WHITE);
    let p = parse_event(&st.cal_ed.text, st.now);
    let day = p.date.unwrap_or(st.cal_day);
    let mut lab = if day == st.now.date { "Hoy".to_string() } else if day == st.now.date.add(1) { "Mañana".into() } else { format!("{} {}", DIAS[day.wd()], day.d) };
    if (day.y, day.m) != (st.now.date.y, st.now.date.m) { lab += &format!(" {}", &MESES[day.m as usize - 1][..3]); if day.y > st.now.date.y + 1 || (day.y > st.now.date.y && day.m >= st.now.date.m) { lab += &format!(" {}", day.y) } }
    if p.rep != Rep::No { lab = p.rep.label() }
    if let Some(t) = p.time { lab += &format!(" {}", hhmm(t)) }
    if let Some(t) = p.end { lab += &format!("–{}", hhmm(t)) }
    let lb = g.measure(&lab, 13.0, 600) + 24.0;
    let has = !st.cal_ed.text.trim().is_empty();
    u.field(r(f.x + 38.0, f.y, f.w - 56.0 - if has { lb } else { 0.0 }, f.h), Field::Cal, "Cena en dos viernes a las 9", 13.5, 500);
    if has { let b = r(f.x + f.w - lb - 7.0, f.y + 7.0, lb, 28.0); let hv = u.hit(b, A::EvAdd); g.rect(b, 10.0, u.acc.a(0.25 + 0.15 * hv)); g.text(&lab, b, 13.0, 600, u.acc, 1) }
    // El día
    let x = q.x + lw + 10.0;
    let rw = w - x - 10.0;
    let d = st.cal_day;
    g.text(&format!("{} {}", DIAS_L[d.wd()], d.d), r(x + 8.0, 20.0, rw - 40.0, 24.0), 16.0, 600, WHITE, 0);
    let mut ev: Vec<&Event> = st.cfg.events.iter().filter(|e| e.on(d)).collect();
    ev.sort_by_key(|e| e.time);
    let last = ev.iter().filter_map(|e| e.end.or(e.time.map(|t| t + 60))).max();
    g.text(&match (ev.len(), last) { (0, _) => "Día libre".into(), (n, Some(t)) => format!("{n} cosa{}, libre desde las {}", if n > 1 { "s" } else { "" }, hhmm((t.div_ceil(60) * 60).min(1439))), (n, _) => format!("{n} cosa{}", if n > 1 { "s" } else { "" }) }, r(x + 8.0, 43.0, rw - 10.0, 18.0), 12.5, 400, DIM, 0);
    let mut y = 72.0;
    if ev.is_empty() { g.icon(ic::CALENDAR, x + rw / 2.0, y + 60.0, 26.0, wa(0.25)); g.text("Nada previsto", r(x, y + 80.0, rw, 22.0), 12.5, 500, DIM, 1); y += 150.0 } else {
        let n = ev.len().min(5);
        u.card(r(x, y, rw, n as f32 * 46.0 + 8.0));
        for e in ev.iter().take(5) {
            let q = r(x + 4.0, y + 4.0, rw - 8.0, 46.0);
            let hv = u.hit(q, A::EvTick(e.id));
            let done = e.done_on(d);
            if done { g.disc(q.x + 18.0, q.cy(), 9.0, GREEN); g.icon(ic::CHECK, q.x + 18.0, q.cy(), 11.0, INK) } else { g.circle(q.x + 18.0, q.cy(), 8.0, 1.8, ACCENTS[(e.id % 7) as usize]) }
            let c = if done { DIM } else { WHITE };
            let hours = e.hours();
            let tw = rw - 56.0 - g.measure(&hours, 12.5, 500);
            if e.rep == Rep::No { g.text(&e.title, r(q.x + 38.0, q.y, tw - 8.0, q.h), 13.5, 600, c, 0) } else {
                g.text(&e.title, r(q.x + 38.0, q.y + 5.0, tw - 8.0, 20.0), 13.5, 600, c, 0);
                g.text(&e.rep.label(), r(q.x + 38.0, q.y + 23.0, tw - 8.0, 17.0), 11.5, 500, DIM, 0);
            }
            if hv > 0.3 { u.ghost(q.x + q.w - 18.0, q.cy(), 13.0, ic::X, DIM, A::EvDel(e.id)) } else { g.text(&hours, r(q.x, q.y, q.w - 10.0, q.h), 12.5, 500, c, 2) }
            y += 46.0;
        }
        y += 18.0;
    }
    let room = ((h - y - 48.0) / 28.0).max(0.0) as usize;
    let n = st.cfg.todos.len().min(room);
    if n > 0 { u.card(r(x, y, rw, 36.0 + n as f32 * 28.0)); g.text("Tareas", r(x + 14.0, y + 6.0, 100.0, 22.0), 12.0, 600, DIM, 0); todo_rows(u, x + 12.0, y + 30.0, rw - 22.0, n) }
}
