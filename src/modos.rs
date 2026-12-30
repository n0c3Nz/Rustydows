//! Modos: un clic deja el PC como lo quieres para jugar, emitir o estudiar, y otro lo devuelve a como estaba.
use crate::gfx::*;
use crate::icons as ic;
use crate::state::*;
use crate::ui::*;
use serde::{Deserialize, Serialize};

pub const MAX: usize = 8;
/// Alto de cada fila del editor.
const RP: f32 = 43.0;
pub const ICONS: [&[&str]; 8] = [ic::GAMEPAD, ic::RADIO, ic::BOOK_OPEN, ic::BRIEFCASE, ic::COFFEE, ic::HEADPHONES, ic::MOON, ic::STAR];
const PAD: f32 = 12.0;

/// `None` en cualquier campo es "no tocar".
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(default)]
pub struct Modo { pub name: String, pub icon: u8, pub set: Set, pub apps: Vec<Placed>,
    /// Plantilla de la pantalla principal, de cuando solo había una por modo; `on`, la de cada pantalla por su nombre.
    pub layout: Option<usize>, pub on: std::collections::BTreeMap<String, usize>,
    /// Lista de Spotify que pone: dirección y nombre. Y cuándo se pone solo.
    pub lista: Option<(String, String)>, pub cuando: crate::rutinas::Cuando }
impl Modo {
    fn layout_in(&self, s: &Screen) -> Option<usize> { self.on.get(&s.name).copied().or(self.layout.filter(|_| s.main)) }
    pub fn layouts(&self, v: &[Screen]) -> Vec<(String, usize)> { v.iter().filter_map(|s| Some((s.name.clone(), self.layout_in(s)?))).collect() }
    /// Se ha borrado la plantilla `k`: las de detrás suben un puesto.
    pub fn drop_layout(&mut self, k: usize) {
        let f = |v: usize| match v.cmp(&k) { std::cmp::Ordering::Less => Some(v), std::cmp::Ordering::Equal => None, _ => Some(v - 1) };
        self.layout = self.layout.and_then(f);
        self.on = std::mem::take(&mut self.on).into_iter().filter_map(|(n, v)| Some((n, f(v)?))).collect();
    }
}
/// Lo que un modo cambia y se puede devolver a su sitio.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Set { pub gx: Option<String>, pub wall: Option<u8>, pub air: Option<u8>, pub popups: Option<bool>, pub beat: Option<u8> }

pub fn defaults() -> Vec<Modo> {
    let m = |name: &str, icon| Modo { name: name.into(), icon, set: Set { popups: Some(false), ..Default::default() }, ..Default::default() };
    vec![m("Jugar", 0), m("Directo", 1), m("Estudiar", 2), Modo { name: "Música".into(), icon: 5, set: Set { beat: Some(1), ..Default::default() }, ..Default::default() }]
}

/// Un ajuste al cambiar de modo: (lo que hay que poner, lo que había sin ningún modo).
/// Si se ha tocado a mano desde que el modo lo puso, manda lo tocado.
fn one<T: PartialEq + Clone>(now: &Option<T>, put: &Option<T>, before: &Option<T>, new: &Option<T>) -> (Option<T>, Option<T>) {
    if now.is_none() { return (None, None) }
    let base = if put.is_some() && put == now && before.is_some() { before } else { now };
    let to = if new.is_some() { new } else { base };
    (to.clone().filter(|_| to != now), if new.is_some() { base.clone() } else { None })
}
/// `now`: cómo está todo; `put` y `before`: lo que puso el modo anterior y lo que había antes; `new`: lo que pide el siguiente.
pub fn step(now: &Set, put: &Set, before: &Set, new: &Set) -> (Set, Set) {
    let (gx, wall, air, pop) = (one(&now.gx, &put.gx, &before.gx, &new.gx), one(&now.wall, &put.wall, &before.wall, &new.wall), one(&now.air, &put.air, &before.air, &new.air), one(&now.popups, &put.popups, &before.popups, &new.popups));
    let beat = one(&now.beat, &put.beat, &before.beat, &new.beat);
    (Set { gx: gx.0, wall: wall.0, air: air.0, popups: pop.0, beat: beat.0 }, Set { gx: gx.1, wall: wall.1, air: air.1, popups: pop.1, beat: beat.1 })
}

/// Pasa a la opción siguiente o anterior; la primera es siempre "no tocar".
fn turn<T: PartialEq + Clone>(v: &mut Option<T>, all: impl IntoIterator<Item = T>, d: i8) {
    let o: Vec<Option<T>> = std::iter::once(None).chain(all.into_iter().map(Some)).collect();
    let k = o.iter().position(|x| x == v).unwrap_or(0) as i32;
    *v = o[(k + d as i32).rem_euclid(o.len() as i32) as usize].clone()
}
/// Filas del editor. Con varias pantallas hay una de plantilla para cada una, a partir de la 10.
fn list_rows(st: &State) -> Vec<(u8, String)> {
    let mut v = vec![(0, "Perfil del GoXLR".to_string())];
    if st.screens.len() < 2 { v.push((10, "Plantilla de ventanas".into())) } else { v.extend(st.screens.iter().take(4).enumerate().map(|(k, s)| (10 + k as u8, format!("Plantilla, pantalla {}", s.n)))) }
    if !st.listas.is_empty() || st.med.and_then(|k| st.cfg.modos.get(k)).is_some_and(|m| m.lista.is_some()) { v.push((6, "Lista de Spotify".into())) }
    v.extend([(2, "Fondo de pantalla"), (3, "Efecto en reposo"), (4, "Con la música"), (5, "Avisos")].map(|(k, s)| (k, s.to_string())));
    v
}
pub fn turn_row(st: &mut State, row: u8, d: i8) {
    let Some(m) = st.med.and_then(|k| st.cfg.modos.get_mut(k)) else { return };
    match row {
        0 => { let mut p = st.gx.as_ref().map(|x| x.profiles.clone()).unwrap_or_default(); if let Some(n) = &m.set.gx { if !p.contains(n) { p.push(n.clone()) } } turn(&mut m.set.gx, p, d) }
        2 => turn(&mut m.set.wall, 0..=crate::walls::N as u8, d),
        3 => turn(&mut m.set.air, 0..crate::ambient::NAMES.len() as u8, d),
        4 => turn(&mut m.set.beat, 0..crate::musica::NAMES.len() as u8, d),
        5 => turn(&mut m.set.popups, [false, true], d),
        6 => { let mut l = st.listas.clone(); if let Some(x) = &m.lista { if !l.iter().any(|y| y.0 == x.0) { l.push(x.clone()) } } turn(&mut m.lista, l, d) }
        k => if let Some(s) = st.screens.get(k as usize - 10) {
            let mut v = m.layout_in(s);
            turn(&mut v, 0..st.cfg.layouts.len(), d);
            if s.main { m.layout = None }
            match v { Some(k) => { m.on.insert(s.name.clone(), k); } None => { m.on.remove(&s.name); } }
        },
    }
}
fn wall_name(k: u8) -> &'static str { if k == 0 { "El de Windows" } else { crate::walls::NAMES[(k as usize - 1) % crate::walls::N] } }
fn row_text(st: &State, m: &Modo, row: u8) -> Option<String> {
    match row {
        0 => m.set.gx.clone(),
        2 => m.set.wall.map(|k| wall_name(k).into()),
        3 => m.set.air.map(|k| crate::ambient::NAMES[k as usize % crate::ambient::NAMES.len()].into()),
        4 => m.set.beat.map(|k| crate::musica::NAMES[k as usize % crate::musica::NAMES.len()].into()),
        5 => m.set.popups.map(|p| if p { "Visibles" } else { "Callados" }.into()),
        6 => m.lista.as_ref().map(|l| l.1.clone()),
        k => st.screens.get(k as usize - 10).and_then(|s| m.layout_in(s)).and_then(|k| st.cfg.layouts.get(k)).map(|l| l.name.clone()),
    }
}
/// Lo que hace, en una línea.
pub fn summary(st: &State, m: &Modo) -> String {
    let mut v: Vec<String> = vec![];
    match m.apps.len() { 0 => {} 1 => v.push(m.apps[0].name.clone()), n => v.push(format!("{n} ventanas")) }
    v.extend(pages_text(m));
    if let Some(l) = &m.lista { v.push(format!("♪ {}", l.1)) }
    if let Some(p) = &m.set.gx { v.push(format!("GoXLR {p}")) }
    let l = m.layouts(&st.screens);
    if let Some((_, k)) = l.first() { v.push(if l.iter().all(|x| x.1 == *k) { st.cfg.layouts.get(*k).map_or(String::new(), |l| l.name.clone()) } else { format!("{} plantillas", l.len()) }) }
    v.extend(row_text(st, m, 2));
    if let Some(3) = m.set.air.map(|_| 3) { v.extend(row_text(st, m, 3).map(|s| format!("reposo {}", s.to_lowercase()))) }
    if let Some(k) = m.set.beat { v.push(if k == 0 { "barra quieta".into() } else { format!("{} con la música", crate::musica::NAMES[k as usize % 6].to_lowercase()) }) }
    if let Some(p) = m.set.popups { v.push(if p { "avisos visibles" } else { "sin avisos" }.into()) }
    if v.is_empty() { return "Aún no cambia nada".into() }
    let s = v.join(" · ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

pub fn size(st: &State, edit: bool) -> (f32, f32) {
    let n = st.cfg.modos.len();
    if edit { (380.0, 198.0 + (list_rows(st).len() + 1) as f32 * RP + 34.0 + if st.med.and_then(|k| st.cfg.modos.get(k)).is_some_and(|m| m.apps.iter().any(browser)) { RP } else { 0.0 }) } else { (380.0, 54.0 + n.max(1) as f32 * 66.0 + if n < MAX { 48.0 } else { 0.0 } + 34.0) }
}
fn on_acc(u: &Ui) -> Col { if u.acc.luma() > 0.45 { INK } else { WHITE } }

/// El modo que enseña el Panel del día: el que está puesto o, si no hay ninguno, el último que se usó.
fn shown(c: &Cfg) -> usize { c.modo.unwrap_or(c.modo_last).min(c.modos.len().saturating_sub(1)) }
/// Fila del Panel del día: el modo, una flecha para elegir otro y el lápiz.
pub fn strip(u: &mut Ui, q: R) {
    let (g, st) = (u.g, u.st);
    let k = shown(&st.cfg);
    let Some(m) = st.cfg.modos.get(k) else { return };
    let on = st.cfg.modo == Some(k);
    let c = if on { on_acc(u) } else { WHITE };
    let b = r(q.x, q.y, q.w - 96.0, q.h);
    let hv = u.hit(b, A::Modo(k));
    if on { g.rect(b, 15.0, u.acc.mix(WHITE, 0.14 * hv)) } else { u.plate(b, 15.0, CARD + 0.07 * hv) }
    g.icon(ICONS[m.icon as usize % 8], b.x + 21.0, b.cy(), 16.0, c);
    g.text(&m.name, r(b.x + 40.0, b.y, b.w - 140.0, b.h), 13.5, 600, c, 0);
    g.text(if on { "Activado" } else { "Desactivado" }, r(b.x, b.y, b.w - 16.0, b.h), 12.0, 500, c.a(0.66), 2);
    let b = r(q.x + q.w - 90.0, q.y, 42.0, q.h);
    u.btn(b, 15.0, if st.modo_open { CARD + 0.10 } else { CARD }, A::ModoList);
    g.icon(if st.modo_open { ic::CHEVRON_UP } else { ic::CHEVRON_DOWN }, b.cx(), b.cy(), 16.0, WHITE);
    let b = r(q.x + q.w - 42.0, q.y, 42.0, q.h);
    u.btn(b, 15.0, CARD, A::Open(P::Modos));
    g.icon(ic::PENCIL, b.cx(), b.cy(), 14.0, WHITE);
}
/// Con la lista desplegada, lo de debajo no se ilumina al pasar por encima. Devuelve dónde estaba el ratón.
pub fn below(u: &mut Ui) -> (f32, f32) { let m = u.i.mouse; if u.st.modo_open && u.live { u.i.mouse = (-1.0, -1.0) } m }
/// La lista desplegada, encima del Panel del día de `w` por `h`.
pub fn drop(u: &mut Ui, mouse: (f32, f32), w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    if u.live { u.i.mouse = mouse }
    if !st.modo_open { return }
    // Un clic en cualquier otro sitio la cierra
    u.hit(r(0.0, 0.0, w, h), A::ModoList);
    let row = 48.0f32.min((h - 118.0 - 24.0) / st.cfg.modos.len().max(1) as f32);
    let q = r(PAD, 118.0, w - 2.0 * PAD, st.cfg.modos.len() as f32 * row + 12.0);
    for s in 1..6 { g.rect(q.inset(-(s as f32) * 1.5).off(0.0, 2.0), 18.0 + s as f32, Col(0.0, 0.0, 0.0, 0.09)) }
    g.rect(q, 18.0, tone(&st.cfg).a(1.0).mix(WHITE, 0.10));
    g.stroke(q.inset(0.5), 17.5, 1.0, wa(0.10));
    u.hit(q, A::None);
    for (k, m) in st.cfg.modos.iter().enumerate() {
        let b = r(q.x + 6.0, q.y + 6.0 + k as f32 * row, q.w - 12.0, row);
        let on = st.cfg.modo == Some(k);
        let hv = u.hit(b, A::Modo(k));
        g.rect(b.inset(1.0), 13.0, wa(0.10 * hv));
        g.disc(b.x + 24.0, b.cy(), 15.0, if on { u.acc } else { wa(0.10) });
        g.icon(ICONS[m.icon as usize % 8], b.x + 24.0, b.cy(), 15.0, if on { on_acc(u) } else { WHITE });
        g.text(&m.name, r(b.x + 50.0, b.cy() - 18.0, b.w - 90.0, 18.0), 13.5, 600, WHITE, 0);
        g.text(&if on { "Activado. Pulsa para quitarlo".to_string() } else { summary(st, m) }, r(b.x + 50.0, b.cy() + 1.0, b.w - 90.0, 16.0), 11.5, 400, DIM, 0);
        if on { g.icon(ic::CHECK, b.x + b.w - 20.0, b.cy(), 15.0, u.acc) }
    }
}

pub fn list(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Modos");
    let iw = w - 2.0 * PAD;
    let mut y = 54.0;
    if st.cfg.modos.is_empty() { g.text("Junta en un botón todo lo que cambias a mano", r(PAD, y, iw, 60.0), 13.0, 500, DIM, 1); y += 66.0 }
    for (k, m) in st.cfg.modos.iter().enumerate() {
        let q = r(PAD, y, iw, 60.0);
        let on = st.cfg.modo == Some(k);
        let hv = u.hit(q, A::Modo(k));
        if on { g.rect(q, 18.0, u.acc.mix(WHITE, 0.14 * hv)) } else { u.plate(q, 18.0, CARD + 0.07 * hv) }
        let c = if on { on_acc(u) } else { WHITE };
        g.disc(q.x + 32.0, q.cy(), 19.0, c.a(0.13));
        g.icon(ICONS[m.icon as usize % 8], q.x + 32.0, q.cy(), 18.0, c);
        g.text(&m.name, r(q.x + 62.0, q.y + 11.0, iw - 120.0, 20.0), 14.0, 600, c, 0);
        g.text(&if m.cuando.any() { format!("{} · {}", m.cuando.text(), summary(st, m)) } else { summary(st, m) }, r(q.x + 62.0, q.y + 31.0, iw - 116.0, 18.0), 12.0, 400, c.a(0.66), 0);
        u.ghost(q.x + q.w - 26.0, q.cy(), 15.0, ic::PENCIL, c.a(0.8), A::ModoEdit(k));
        y += 66.0;
    }
    if st.cfg.modos.len() < MAX { u.label_btn(r(PAD, y, iw, 40.0), "Modo nuevo", A::ModoNew) }
    g.text("Pulsa otra vez el que está puesto para volver a como estabas", r(PAD, h - 34.0, iw, 22.0), 12.0, 400, DIM, 1);
}

pub fn edit(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    let Some(m) = st.med.and_then(|k| st.cfg.modos.get(k)) else { return };
    let iw = w - 2.0 * PAD;
    u.ghost(26.0, 28.0, 18.0, ic::CHEVRON_LEFT, WHITE, A::Back);
    let q = r(48.0, 10.0, w - 100.0, 36.0);
    g.rect(q, 12.0, wa(0.06));
    u.field(r(q.x + 12.0, q.y, q.w - 24.0, q.h), Field::Modo, "Nombre", 15.0, 600);
    u.ghost(w - 27.0, 28.0, 16.0, ic::TRASH, DIM, A::ModoDel);
    let q = r(PAD, 56.0, iw, 44.0);
    u.card(q);
    for (k, i) in ICONS.iter().enumerate() {
        let x = q.x + (k as f32 + 0.5) * iw / 8.0;
        let on = m.icon as usize % 8 == k;
        let hv = u.hit(r(x - 18.0, q.y + 4.0, 36.0, 36.0), A::ModoIcon(k as u8));
        g.disc(x, q.cy(), 16.0, if on { u.acc } else { wa(0.10 * hv) });
        g.icon(i, x, q.cy(), 16.0, if on { on_acc(u) } else { wa(0.85) });
    }
    // Apps
    let q = r(PAD, 106.0, iw, 86.0);
    u.card(q);
    g.text(if m.apps.is_empty() { "Apps que abre" } else { "Abre y coloca" }, r(q.x + 16.0, q.y, 140.0, 42.0), 13.0, 600, WHITE, 0);
    if m.apps.is_empty() { g.text("Ninguna", r(q.x, q.y, q.w - 16.0, 42.0), 13.0, 600, DIM, 2) }
    let n = m.apps.len().min(7);
    for (k, a) in m.apps.iter().take(7).enumerate() { u.app_icon(&crate::panels::icon_key(&a.launch, &a.exe, &a.aumid), q.x + q.w - 26.0 - (n - 1 - k) as f32 * 25.0, q.y + 21.0, 20.0) }
    let half = if m.apps.is_empty() { iw - 16.0 } else { (iw - 24.0) / 2.0 };
    u.label_btn(r(q.x + 8.0, q.y + 44.0, half, 34.0), if m.apps.is_empty() { "Usar lo que tengo a la vista" } else { "Usar lo de ahora" }, A::ModoApps(true));
    if !m.apps.is_empty() { u.label_btn(r(q.x + 16.0 + half, q.y + 44.0, half, 34.0), "No abrir nada", A::ModoApps(false)) }
    let mut y = 198.0;
    if m.apps.iter().any(browser) {
        let q = r(PAD, y, iw, RP - 4.0);
        u.btn(q, 18.0, CARD, A::Open(P::ModoWeb));
        g.text("Páginas del navegador", r(q.x + 16.0, q.y, 160.0, q.h), 13.0, 600, WHITE, 0);
        let v = pages_text(m);
        g.text(v.as_deref().unwrap_or("Elegir"), r(q.x + 176.0, q.y, iw - 176.0 - 34.0, q.h), 13.0, 600, if v.is_some() { u.acc } else { DIM }, 2);
        g.icon(ic::CHEVRON_RIGHT, q.x + iw - 18.0, q.cy(), 15.0, WHITE);
        y += RP;
    }
    // Cuándo se pone solo
    let q = r(PAD, y, iw, RP - 4.0);
    u.btn(q, 18.0, CARD, A::Open(P::ModoAuto));
    g.text("Se pone solo", r(q.x + 16.0, q.y, 120.0, q.h), 13.0, 600, WHITE, 0);
    let on = m.cuando.any();
    g.text(&if on { m.cuando.text() } else { "Nunca".into() }, r(q.x + 126.0, q.y, iw - 126.0 - 34.0, q.h), 13.0, 600, if on { u.acc } else { DIM }, 2);
    g.icon(ic::CHEVRON_RIGHT, q.x + iw - 18.0, q.cy(), 15.0, WHITE);
    y += RP;
    for (k, name) in list_rows(st) {
        let q = r(PAD, y, iw, RP - 4.0);
        u.card(q);
        g.text(&name, r(q.x + 16.0, q.y, 152.0, q.h), 13.0, 600, WHITE, 0);
        let off = k == 0 && st.gx.is_none() && m.set.gx.is_none();
        let v = row_text(st, m, k);
        g.text(if off { "Sin GoXLR" } else { v.as_deref().unwrap_or("No tocar") }, r(q.x + iw - 172.0, q.y, 140.0, q.h), 13.0, 600, if v.is_some() { u.acc } else { DIM }, 1);
        if !off { u.ghost(q.x + iw - 186.0, q.cy(), 15.0, ic::CHEVRON_LEFT, WHITE, A::ModoSet(k, -1)); u.ghost(q.x + iw - 18.0, q.cy(), 15.0, ic::CHEVRON_RIGHT, WHITE, A::ModoSet(k, 1)) }
        y += RP;
    }
    g.text("Al quitar el modo, todo esto vuelve a como estaba", r(PAD, h - 32.0, iw, 22.0), 12.0, 400, DIM, 1);
}

// ───────────── Páginas de las ventanas de navegador ─────────────
pub const PAGES: usize = 12;
const LINE: f32 = 38.0;
pub fn is_browser(exe: &str, aumid: &str) -> bool {
    let n = exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    // Una web instalada como app usa el mismo programa, pero no es una ventana de navegar
    ["chrome.exe", "msedge.exe", "opera.exe", "brave.exe", "vivaldi.exe", "chromium.exe", "thorium.exe", "firefox.exe", "zen.exe", "librewolf.exe", "waterfox.exe", "floorp.exe"].contains(&n.as_str()) && !aumid.contains("_crx_")
}
pub fn browser(p: &Placed) -> bool { is_browser(&p.exe, &p.aumid) }
/// Lo escrito, como dirección: una web tal cual, una palabra suelta como su .com y lo demás como búsqueda.
pub fn page(t: &str) -> Option<String> {
    let t = t.trim();
    if t.is_empty() { return None }
    let word = t.len() > 1 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    // Aquí no hay archivos con los que confundirse: vale cualquier terminación
    let host = t.split(['/', '?', '#', ':']).next().unwrap_or("");
    let dots = !t.contains(char::is_whitespace) && host.split('.').count() > 1 && host.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-')) && host.rsplit('.').next().is_some_and(|e| e.len() > 1 && !e.chars().any(|c| c.is_ascii_digit()));
    Some(crate::busca::url(t).unwrap_or_else(|| if word { format!("https://www.{}.com", t.to_lowercase()) } else if dots { format!("https://{t}") } else { crate::busca::web(0, t).launch }))
}
/// La dirección, sin lo que sobra para leerla.
fn nice(u: &str) -> String {
    if let Some(q) = u.strip_prefix(crate::busca::WEBS[0].2) {
        let b = q.as_bytes();
        let (mut o, mut i) = (vec![], 0);
        while i < b.len() { match (b[i], q.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(v)) => { o.push(v); i += 3 } (b'+', _) => { o.push(b' '); i += 1 } (c, _) => { o.push(c); i += 1 } } }
        return format!("Buscar «{}»", String::from_utf8_lossy(&o))
    }
    let s = u.split_once("://").map_or(u, |x| x.1);
    s.strip_prefix("www.").unwrap_or(s).trim_end_matches('/').into()
}
fn pages_text(m: &Modo) -> Option<String> {
    let v: Vec<&String> = m.apps.iter().flat_map(|a| &a.pages).collect();
    match v.len() { 0 => None, 1 => { let s = nice(v[0]); Some(if s.starts_with("Buscar") { s } else { s.split(['/', '?']).next().unwrap_or("").into() }) } n => Some(format!("{n} páginas")) }
}
/// Lo que hay que pasarle al navegador para que abra una ventana nueva con esas páginas y con su perfil.
pub fn args(p: &Placed) -> String {
    // Nada que no sea una dirección, y nunca con comillas o espacios que se lean como otra orden
    let v: Vec<String> = p.pages.iter().filter(|u| u.starts_with("https://") || u.starts_with("http://")).map(|u| format!("\"{}\"", u.replace('"', "%22").replace(char::is_whitespace, "%20").trim_end_matches('\\'))).collect();
    let n = p.exe.to_lowercase();
    if ["firefox.exe", "zen.exe", "librewolf.exe", "waterfox.exe", "floorp.exe"].iter().any(|b| n.ends_with(b)) { return v.iter().enumerate().map(|(k, u)| format!("{} {u}", if k == 0 { "-new-window" } else { "-new-tab -url" })).collect::<Vec<_>>().join(" ") }
    let who = p.aumid.split_once(".UserData.").map(|x| x.1).and_then(|s| if s == "Default" { Some(s.to_string()) } else { s.strip_prefix("Profile").filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit())).map(|d| format!("Profile {d}")) });
    format!("{}--new-window {}", who.map_or(String::new(), |w| format!("--profile-directory=\"{w}\" ")), v.join(" "))
}
/// Al volver a guardar las ventanas, cada navegador conserva sus páginas: las de la ventana más cercana a donde estaba.
pub fn keep_pages(old: &[Placed], new: &mut [Placed]) {
    for o in old.iter().filter(|o| !o.pages.is_empty()) {
        let far = |n: &Placed| (0..4).map(|k| (n.rect[k] as i64 - o.rect[k] as i64).abs()).sum::<i64>();
        if let Some(n) = new.iter_mut().filter(|n| n.pages.is_empty() && browser(n) && n.exe.eq_ignore_ascii_case(&o.exe)).min_by_key(|n| far(n)) { n.pages = o.pages.clone() }
    }
}
fn edited(st: &State) -> Option<&Modo> { st.med.and_then(|k| st.cfg.modos.get(k)) }
/// Con una sola ventana y sin páginas, se entra ya escribiendo.
pub fn web_first(st: &State) -> Option<(usize, usize)> {
    let mut v = edited(st)?.apps.iter().enumerate().filter(|a| browser(a.1));
    let (k, a) = v.next()?;
    (v.next().is_none() && a.pages.is_empty()).then_some((k, 0))
}
/// Guarda la página que se está escribiendo; vacía, la quita. Dice si ha cambiado algo.
pub fn web_commit(st: &mut State) -> bool {
    let Some((j, k)) = st.web_at.take() else { return false };
    let new = page(&st.web_ed.text);
    let Some(v) = st.med.and_then(|m| st.cfg.modos.get_mut(m)).and_then(|m| m.apps.get_mut(j)).map(|a| &mut a.pages) else { return false };
    match new {
        Some(u) if k < v.len() => { let ch = v[k] != u; v[k] = u; ch }
        Some(u) if v.len() < PAGES => { v.push(u); true }
        None if k < v.len() => { v.remove(k); true }
        _ => false,
    }
}
fn lines(st: &State, j: usize, a: &Placed) -> usize { let n = a.pages.len(); n + (n < PAGES || st.web_at == Some((j, n))) as usize }
fn web_len(st: &State) -> f32 { edited(st).map_or(0.0, |m| m.apps.iter().enumerate().filter(|a| browser(a.1)).map(|(j, a)| 64.0 + lines(st, j, a) as f32 * LINE + 6.0).sum()) }
pub fn web_size(st: &State) -> (f32, f32) { (420.0, 54.0 + web_len(st).clamp(100.0, 500.0) + 36.0) }
pub fn web(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Páginas del navegador");
    let Some(m) = edited(st) else { return };
    let iw = w - 2.0 * PAD;
    let area = r(0.0, 54.0, w, h - 54.0 - 36.0);
    let dy = u.scroll(P::ModoWeb, area, web_len(st));
    let mut y = area.y - dy;
    let many = m.apps.iter().filter(|a| browser(a)).count() > 1;
    for (nth, (j, a)) in m.apps.iter().enumerate().filter(|a| browser(a.1)).enumerate() {
        let n = lines(st, j, a);
        let q = r(PAD, y, iw, 64.0 + n as f32 * LINE);
        u.card(q);
        u.app_icon(&crate::panels::icon_key(&a.launch, &a.exe, &a.aumid), q.x + 30.0, q.y + 30.0, 28.0);
        g.text(&if many { format!("{} · ventana {}", a.name, nth + 1) } else { a.name.clone() }, r(q.x + 56.0, q.y + 11.0, iw - 70.0, 20.0), 14.0, 600, WHITE, 0);
        g.text(&if a.title.is_empty() { if a.pages.is_empty() { "Se usa la que tengas abierta".into() } else { "Se abre en una ventana nueva".to_string() } } else { format!("Guardada con: {}", a.title) }, r(q.x + 56.0, q.y + 31.0, iw - 70.0, 18.0), 12.0, 400, DIM, 0);
        for k in 0..n {
            let b = r(q.x + 8.0, q.y + 58.0 + k as f32 * LINE, iw - 16.0, LINE - 4.0);
            if st.web_at == Some((j, k)) {
                g.rect(b, 12.0, wa(0.13));
                g.icon(ic::GLOBE, b.x + 18.0, b.cy(), 14.0, u.acc);
                u.field(r(b.x + 34.0, b.y, b.w - 74.0, b.h), Field::Web, "youtube.com, un enlace o una búsqueda", 13.0, 500);
                u.ghost(b.x + b.w - 20.0, b.cy(), 15.0, ic::CHECK, WHITE, A::WebOk);
                // Que lo que se escribe quede a la vista
                if u.live && u.i.anim_caret(st.web_ed.caret, st.web_ed.text.len()) { let top = b.y + dy - area.y; if let Some(s) = u.i.scroll.get_mut(&P::ModoWeb) { if s.0 > top - 8.0 { s.0 = (top - 8.0).max(0.0) } if s.0 + area.h < top + b.h + 8.0 { s.0 = top + b.h + 8.0 - area.h } u.i.anim = true } }
            } else if let Some(p) = a.pages.get(k) {
                u.btn(b, 12.0, 0.06, A::WebEdit(j as u8, k as u8));
                g.icon(ic::GLOBE, b.x + 18.0, b.cy(), 14.0, wa(0.6));
                g.text(&nice(p), r(b.x + 34.0, b.y, b.w - 74.0, b.h), 13.0, 500, WHITE, 0);
                u.ghost(b.x + b.w - 20.0, b.cy(), 13.0, ic::X, DIM, A::WebDel(j as u8, k as u8));
            } else {
                let v = u.hit(b, A::WebEdit(j as u8, k as u8));
                g.rect(b, 12.0, wa(0.07 * v));
                g.icon(ic::PLUS, b.x + 18.0, b.cy(), 14.0, u.acc);
                g.text("Añadir página", r(b.x + 34.0, b.y, b.w - 40.0, b.h), 13.0, 600, u.acc, 0);
            }
        }
        y += q.h + 6.0;
    }
    u.scroll_end();
    g.text("Cada ventana se abre con sus páginas y en su sitio", r(PAD, h - 32.0, iw, 22.0), 12.0, 400, DIM, 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn nav(pages: &[&str], x: i32) -> Placed { Placed { exe: r"C:\x\opera.exe".into(), rect: [x, 0, x + 100, 100], pages: pages.iter().map(|s| s.to_string()).collect(), ..Default::default() } }
    #[test] fn paginas_escritas() {
        for (t, u) in [("youtube.com", "https://youtube.com"), (" Twitch ", "https://www.twitch.com"), ("https://a.b/c?d=1", "https://a.b/c?d=1"), ("notion.so/x", "https://notion.so/x"), ("localhost:3000", "http://localhost:3000"), ("faro de noche", "https://www.google.com/search?q=faro%20de%20noche"), (r"C:\a.html", "https://www.google.com/search?q=C%3A%5Ca.html")] { assert_eq!(page(t).as_deref(), Some(u), "{t}") }
        assert_eq!(page("  "), None);
        assert_eq!(nice("https://www.google.com/search?q=faro%20de%20noche"), "Buscar «faro de noche»");
        assert_eq!(nice("https://www.youtube.com/"), "youtube.com");
    }
    #[test] fn ordenes_al_navegador() {
        assert_eq!(args(&nav(&["https://a.es", "file:///c", "https://b.es/\" --x"], 0)), "--new-window \"https://a.es\" \"https://b.es/%22%20--x\"");
        assert_eq!(args(&Placed { exe: "firefox.exe".into(), ..nav(&["https://a.es", "https://b.es"], 0) }), "-new-window \"https://a.es\" -new-tab -url \"https://b.es\"");
        assert_eq!(args(&Placed { exe: "chrome.exe".into(), aumid: "Chrome.UserData.Profile2".into(), ..nav(&["https://a.es"], 0) }), "--profile-directory=\"Profile 2\" --new-window \"https://a.es\"");
        assert!(is_browser(r"C:\x\Opera.exe", "") && !is_browser("chrome.exe", "Chrome._crx_abc") && !is_browser("notepad.exe", ""));
    }
    #[test] fn escribir_y_guardar() {
        let mut st = State::new(Cfg::default());
        st.cfg.modos[0].apps = vec![nav(&[], 0)]; st.med = Some(0);
        assert_eq!(web_first(&st), Some((0, 0)));
        let mut put = |at, t: &str| { st.web_at = Some(at); st.web_ed.set(t); let ch = web_commit(&mut st); (ch, st.cfg.modos[0].apps[0].pages.clone()) };
        assert_eq!(put((0, 0), "a.es"), (true, vec!["https://a.es".to_string()]));
        assert_eq!(put((0, 1), ""), (false, vec!["https://a.es".to_string()]));
        assert_eq!(put((0, 0), "a.es").0, false);
        assert_eq!(put((0, 0), " "), (true, vec![]));
        assert_eq!(put((5, 0), "a.es").0, false);
        // Guardar otra vez las ventanas no pierde las páginas de cada una
        let mut new = vec![nav(&[], 900), nav(&[], 10), Placed::default()];
        keep_pages(&[nav(&["u1"], 0), nav(&["u2"], 20)], &mut new);
        assert_eq!((new[1].pages[0].as_str(), new[0].pages[0].as_str()), ("u1", "u2"));
    }
    fn s(gx: &str, wall: u8, pop: bool) -> Set { Set { gx: Some(gx.into()), wall: Some(wall), air: Some(5), popups: Some(pop), beat: Some(0) } }
    #[test] fn poner_cambiar_y_quitar() {
        let now = s("Uno", 5, true);
        let jugar = Set { gx: Some("Juego".into()), popups: Some(false), ..Default::default() };
        let (ch, before) = step(&now, &Set::default(), &Set::default(), &jugar);
        assert_eq!(ch, jugar);
        assert_eq!(before, Set { gx: Some("Uno".into()), popups: Some(true), ..Default::default() });
        // A otro modo: lo que el nuevo no pide vuelve a su sitio, y se sigue recordando lo de antes de todo
        let now = s("Juego", 5, false);
        let estudiar = Set { wall: Some(2), popups: Some(false), ..Default::default() };
        let (ch, b2) = step(&now, &jugar, &before, &estudiar);
        assert_eq!(ch, Set { gx: Some("Uno".into()), wall: Some(2), ..Default::default() });
        assert_eq!(b2, Set { wall: Some(5), popups: Some(true), ..Default::default() });
        let (ch, b3) = step(&s("Uno", 2, false), &estudiar, &b2, &Set::default());
        assert_eq!((ch, b3), (Set { wall: Some(5), popups: Some(true), ..Default::default() }, Set::default()));
    }
    #[test] fn lo_tocado_a_mano_se_respeta() {
        let m = Set { wall: Some(2), ..Default::default() };
        let b = Set { wall: Some(5), ..Default::default() };
        assert_eq!(step(&s("Uno", 7, true), &m, &b, &Set::default()).0, Set::default());
        // Sin GoXLR no se intenta nada con él
        let now = Set { gx: None, ..s("", 5, true) };
        assert_eq!(step(&now, &Set::default(), &Set::default(), &Set { gx: Some("Juego".into()), ..Default::default() }), (Set::default(), Set::default()));
    }
    #[test] fn plantillas_por_pantalla() {
        let mut st = State::new(Cfg::default());
        st.screens = [("B", false), ("A", true)].map(|(n, main)| Screen { name: n.into(), n: n.into(), main, ..Default::default() }).to_vec();
        st.cfg.modos[0].layout = Some(2); st.med = Some(0);
        let all = |st: &State| st.cfg.modos[0].layouts(&st.screens);
        assert_eq!(all(&st), [("A".to_string(), 2)]);
        turn_row(&mut st, 10, 1);
        assert_eq!(all(&st), [("B".to_string(), 0), ("A".to_string(), 2)]);
        assert!(summary(&st, &st.cfg.modos[0]).contains("2 plantillas"));
        turn_row(&mut st, 11, 1);
        assert_eq!(all(&st), [("B".to_string(), 0), ("A".to_string(), 3)]);
        st.cfg.modos[0].drop_layout(0);
        assert_eq!(all(&st), [("A".to_string(), 2)]);
        for _ in 0..3 { turn_row(&mut st, 11, -1) }
        assert!(all(&st).is_empty() && st.cfg.modos[0].layout.is_none());
        // Un modo guardado con la versión anterior
        let m: Modo = serde_json::from_str(r#"{"name":"x","layout":1}"#).unwrap();
        assert_eq!(m.layouts(&st.screens), [("A".to_string(), 1)]);
    }
    #[test] fn modo_del_panel() {
        let mut c = Cfg::default();
        assert_eq!(shown(&c), 0);
        c.modo_last = 2; assert_eq!(shown(&c), 2);
        c.modo = Some(1); assert_eq!(shown(&c), 1);
        // Tras borrar modos nunca apunta fuera
        c.modo = None; c.modos.truncate(1); assert_eq!(shown(&c), 0);
        c.modos.clear(); assert_eq!(shown(&c), 0);
    }
    #[test] fn opciones() {
        let mut v = None;
        turn(&mut v, 0..3u8, 1); assert_eq!(v, Some(0));
        turn(&mut v, 0..3u8, -1); assert_eq!(v, None);
        turn(&mut v, 0..3u8, -1); assert_eq!(v, Some(2));
        turn(&mut v, 0..3u8, 1); assert_eq!(v, None);
    }
}
