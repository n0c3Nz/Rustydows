//! Rutinas: un modo que se aprende de lo que hay a la vista y que se pone solo, sin IA: a una hora, al abrir una app o al entrar en una llamada.
use crate::icons as ic;
use crate::modos::Modo;
use crate::state::*;
use crate::ui::*;
use crate::gfx::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Accessibility::*;

const PAD: f32 = 12.0;
/// App que lo dispara.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Abre { pub name: String, pub exe: String, pub icon: String }
/// Cuándo se pone solo. Sin nada, solo a mano.
#[derive(Clone, Serialize, Deserialize, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Cuando { pub llamada: bool, pub apps: Vec<Abre>, /** Minutos desde medianoche. */ pub hora: Option<u16>, /** Un bit por día, desde el lunes; 0 es todos. */ pub dias: u8 }
impl Cuando {
    pub fn any(&self) -> bool { self.llamada || !self.apps.is_empty() || self.hora.is_some() }
    pub fn text(&self) -> String {
        let mut v = vec![];
        if let Some(h) = self.hora { v.push(format!("{}{}", hhmm(h), days(self.dias))) }
        match self.apps.len() { 0 => {} 1 => v.push(format!("con {}", self.apps[0].name)), n => v.push(format!("con {n} apps")) }
        if self.llamada { v.push("en llamadas".into()) }
        v.join(" · ")
    }
}
fn days(d: u8) -> String { match d & 127 { 0 | 127 => String::new(), 31 => " L-V".into(), 96 => " S y D".into(), d => format!(" {}", (0..7).filter(|k| d >> k & 1 == 1).map(|k| ["L", "M", "X", "J", "V", "S", "D"][k]).collect::<Vec<_>>().join("")) } }
/// De «lunes a viernes», «fin de semana» o una lista de días a sus bits.
pub fn read_days(s: &str) -> u8 {
    let t = crate::frases::plain(s);
    if t.contains("fin de semana") || t.contains("findes") { return 96 }
    if t.contains("laborable") || t.contains("entre semana") || t.contains("lunes a viernes") { return 31 }
    ["lunes", "martes", "miercoles", "jueves", "viernes", "sabado", "domingo"].iter().enumerate().filter(|(_, d)| t.contains(*d)).map(|(k, _)| 1u8 << k).sum()
}

// ───────────── Cuándo saltan ─────────────
#[derive(Clone, PartialEq, Debug)]
pub enum Porque { Hora, App(String), Llamada }
/// Cómo estaba todo la última vez que se miró.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Foto { pub call: bool, pub open: BTreeSet<String>, /** Día de la semana desde el lunes, y minuto. */ pub day: u8, pub min: u16 }
fn file(exe: &str) -> String { exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase() }
impl Foto {
    pub fn take(st: &State) -> Foto { Foto { call: st.call.is_some(), open: st.apps.iter().filter(|a| !a.wins.is_empty() && !a.exe.is_empty()).map(|a| file(&a.exe)).collect(), day: (st.now.date.num() + 3).rem_euclid(7) as u8, min: st.now.mins() } }
}
/// La rutina que toca al pasar de una foto a la siguiente.
pub fn due(v: &[Modo], was: &Foto, now: &Foto) -> Option<(usize, Porque)> {
    v.iter().enumerate().find_map(|(k, m)| {
        let c = &m.cuando;
        if let Some(a) = c.apps.iter().map(|a| file(&a.exe)).find(|e| !e.is_empty() && now.open.contains(e) && !was.open.contains(e)) { return Some((k, Porque::App(a))) }
        if c.llamada && now.call && !was.call { return Some((k, Porque::Llamada)) }
        let h = c.hora?;
        // Si el PC dormía a esa hora, vale hasta diez minutos después
        let late = (now.min + 1440 - h) % 1440;
        let past = (now.min + 1440 - was.min) % 1440;
        let day = if now.min >= h { now.day } else { (now.day + 6) % 7 };
        (past > 0 && late < past && late <= 10 && (c.dias & 127 == 0 || c.dias >> day & 1 == 1)).then_some((k, Porque::Hora))
    })
}
/// Lo que la puso ya no está: el juego se ha cerrado o la llamada ha acabado.
pub fn over(p: &Porque, now: &Foto) -> bool { match p { Porque::Hora => false, Porque::App(e) => !now.open.contains(e), Porque::Llamada => !now.call } }

// ───────────── Aprender ─────────────
pub fn icon_for(name: &str) -> u8 {
    let t = crate::frases::plain(name);
    [(&["jug", "juego", "gam", "partida"][..], 0u8), (&["direct", "stream", "twitch", "obs", "emit", "grab"], 1), (&["estud", "leer", "clase", "exam"], 2), (&["trabaj", "curro", "oficina", "program"], 3), (&["relax", "descans", "cafe", "chill"], 4), (&["music", "cancion"], 5), (&["noche", "dormir", "peli", "cine", "serie"], 6)].iter().find(|(k, _)| k.iter().any(|k| t.contains(k))).map_or(7, |x| x.1)
}
/// Ventanas que se ven de verdad, aunque sea en parte. `v`: de delante hacia atrás.
pub fn seen(v: &[[i32; 4]]) -> Vec<bool> {
    let has = |r: &[i32; 4], x: i32, y: i32| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
    v.iter().enumerate().map(|(k, r)| {
        let (w, h) = (r[2] - r[0], r[3] - r[1]);
        if w <= 0 || h <= 0 { return false }
        let n = (0..12).flat_map(|i| (0..8).map(move |j| (i, j))).filter(|(i, j)| { let (x, y) = (r[0] + w * (2 * i + 1) / 24, r[1] + h * (2 * j + 1) / 16); !v[..k].iter().any(|o| has(o, x, y)) }).count();
        n * 100 / 96 >= 12
    }).collect()
}
/// La página que enseña una ventana de navegador, leída de su barra de direcciones. En su propio hilo, con COM iniciado.
pub fn page_of(w: isize) -> Option<String> { unsafe {
    let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).ok()?;
    let walk = ui.ControlViewWalker().ok()?;
    let top = ui.ElementFromHandle(HWND(w as _)).ok()?;
    let t0 = std::time::Instant::now();
    let mut q = std::collections::VecDeque::from([(top, 0)]);
    while let Some((e, d)) = q.pop_front() {
        if t0.elapsed().as_millis() > 1500 { return None }
        let k = e.CurrentControlType().unwrap_or_default();
        // Dentro de la página no se mira
        if k == UIA_DocumentControlTypeId { continue }
        if k == UIA_EditControlTypeId {
            if let Some(v) = e.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok().and_then(|p| p.CurrentValue().ok()).map(|b| b.to_string()) { if let Some(p) = address(&v) { return Some(p) } }
            // Opera mete la casilla de verdad dentro de otra vacía
        }
        if d > 22 { continue }
        let mut c = walk.GetFirstChildElement(&e).ok();
        while let Some(x) = c { c = walk.GetNextSiblingElement(&x).ok(); q.push_back((x, d + 1)) }
    }
    None
} }
/// Solo si es una página web; lo que se esté escribiendo, no.
fn address(v: &str) -> Option<String> {
    let v = v.trim();
    if v.is_empty() || v.contains(char::is_whitespace) || (v.contains("://") && !v.starts_with("http")) || v.len() > 1500 || !v.contains('.') { return None }
    crate::modos::page(v).filter(|u| u.starts_with("http") && !u.starts_with(crate::busca::WEBS[0].2) && !u.starts_with("https://www.google.com/search"))
}

// ───────────── Panel «Se pone solo» ─────────────
/// Apps que se pueden elegir: las de la barra y las ya elegidas que hoy no están.
pub fn cands(st: &State, m: &Modo) -> Vec<Abre> {
    let mut v: Vec<Abre> = vec![];
    for a in st.apps.iter().filter(|a| !a.exe.is_empty()).map(|a| Abre { name: a.name.clone(), exe: a.exe.clone(), icon: a.icon.clone() }).chain(m.cuando.apps.iter().cloned()) { if !v.iter().any(|x| file(&x.exe) == file(&a.exe)) { v.push(a) } }
    // Las elegidas nunca se quedan fuera
    let on = |a: &Abre| m.cuando.apps.iter().any(|x| file(&x.exe) == file(&a.exe));
    while v.len() > 16 { let Some(k) = v.iter().rposition(|a| !on(a)) else { break }; v.remove(k); }
    v
}
pub fn set(st: &mut State, row: u8, d: i8) {
    let Some(k) = st.med.filter(|k| *k < st.cfg.modos.len()) else { return };
    let app = if row == 4 { cands(st, &st.cfg.modos[k]).get(d as usize).cloned() } else { None };
    let c = &mut st.cfg.modos[k].cuando;
    match row {
        0 => c.llamada ^= true,
        1 => c.hora = if c.hora.is_some() { None } else { Some(9 * 60) },
        2 => if let Some(h) = &mut c.hora { *h = (*h as i32 + d as i32).rem_euclid(1440) as u16 },
        3 => { let all = if c.dias & 127 == 0 { 127 } else { c.dias }; c.dias = all ^ (1 << d); if c.dias & 127 == 127 { c.dias = 0 } if c.dias == 0 && all != 127 && all.count_ones() == 1 { c.dias = all } }
        _ => if let Some(a) = app { if let Some(i) = c.apps.iter().position(|x| file(&x.exe) == file(&a.exe)) { c.apps.remove(i); } else { c.apps.push(a) } },
    }
}
pub fn size(st: &State) -> (f32, f32) { let n = st.med.and_then(|k| st.cfg.modos.get(k)).map_or(0, |m| cands(st, m).len()); (380.0, 54.0 + 48.0 + 52.0 + n.max(1).div_ceil(8) as f32 * 42.0 + 6.0 + 132.0 + 40.0) }
pub fn panel(u: &mut Ui, w: f32, h: f32) {
    let (g, st) = (u.g, u.st);
    u.head("Se pone solo");
    let Some(m) = st.med.and_then(|k| st.cfg.modos.get(k)) else { return };
    let c = &m.cuando;
    let iw = w - 2.0 * PAD;
    let q = r(PAD, 54.0, iw, 42.0);
    u.card(q);
    g.text("Al entrar en una llamada", r(q.x + 16.0, q.y, iw - 80.0, 42.0), 13.0, 600, WHITE, 0);
    u.switch(q.x + iw - 54.0, q.cy(), c.llamada, A::Auto(0, 0));
    let v = cands(st, m);
    let q = r(PAD, 102.0, iw, 46.0 + v.len().max(1).div_ceil(8) as f32 * 42.0);
    u.card(q);
    g.text("Al abrir una de estas apps", r(q.x + 16.0, q.y + 4.0, iw - 32.0, 32.0), 13.0, 600, WHITE, 0);
    let cw = (iw - 16.0) / 8.0;
    for (k, a) in v.iter().enumerate() {
        let b = r(q.x + 8.0 + (k % 8) as f32 * cw, q.y + 38.0 + (k / 8) as f32 * 42.0, cw, 40.0);
        let on = c.apps.iter().any(|x| file(&x.exe) == file(&a.exe));
        let hv = u.hit(b, A::Auto(4, k as i8));
        g.rect(b.inset(1.5), 12.0, if on { u.acc.a(0.35) } else { wa(0.08 * hv) });
        if on { g.stroke(b.inset(2.0), 11.5, 1.5, u.acc) }
        u.app_icon(&a.icon, b.cx(), b.cy(), 24.0);
    }
    let y = q.y + q.h + 6.0;
    let q = r(PAD, y, iw, 126.0);
    u.card(q);
    g.text("A una hora", r(q.x + 16.0, q.y, iw - 80.0, 42.0), 13.0, 600, WHITE, 0);
    u.switch(q.x + iw - 54.0, q.y + 21.0, c.hora.is_some(), A::Auto(1, 0));
    let t = c.hora.unwrap_or(9 * 60);
    let on = c.hora.is_some();
    let col = if on { WHITE } else { DIM.a(0.5) };
    for (x, s, step) in [(q.x + 40.0, format!("{:02}", t / 60), 60i8), (q.x + 138.0, format!("{:02}", t % 60), 5)] {
        g.text(&s, r(x, q.y + 42.0, 46.0, 36.0), 26.0, 700, col, 1);
        if on { u.ghost(x - 14.0, q.y + 60.0, 15.0, ic::CHEVRON_LEFT, WHITE, A::Auto(2, -step)); u.ghost(x + 60.0, q.y + 60.0, 15.0, ic::CHEVRON_RIGHT, WHITE, A::Auto(2, step)) }
    }
    let cw = (iw - 24.0) / 7.0;
    for (k, s) in ["L", "M", "X", "J", "V", "S", "D"].iter().enumerate() {
        let b = r(q.x + 12.0 + k as f32 * cw, q.y + 84.0, cw, 34.0);
        let pick = on && (c.dias & 127 == 0 || c.dias >> k & 1 == 1);
        let hv = if on { u.hit(b, A::Auto(3, k as i8)) } else { 0.0 };
        g.disc(b.cx(), b.cy(), 15.0, if pick { u.acc } else { wa(0.06 + 0.08 * hv) });
        g.text(s, b, 12.5, 600, if !on { DIM.a(0.5) } else if pick && u.acc.luma() > 0.45 { INK } else { WHITE }, 1);
    }
    g.text("Al cerrar la app o colgar, el modo se quita solo", r(PAD, h - 34.0, iw, 22.0), 12.0, 400, DIM, 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(c: Cuando) -> Modo { Modo { cuando: c, ..Default::default() } }
    fn f(day: u8, min: u16, open: &[&str], call: bool) -> Foto { Foto { call, open: open.iter().map(|s| s.to_string()).collect(), day, min } }
    #[test] fn cuando_salta() {
        let v = vec![m(Cuando::default()), m(Cuando { hora: Some(17 * 60), dias: 31, ..Default::default() }), m(Cuando { apps: vec![Abre { exe: r"C:\Obs\obs64.exe".into(), ..Default::default() }], llamada: true, ..Default::default() })];
        assert_eq!(due(&v, &f(0, 1019, &[], false), &f(0, 1020, &[], false)), Some((1, Porque::Hora)));
        // Ya ha saltado, y el sábado no toca
        assert_eq!(due(&v, &f(0, 1020, &[], false), &f(0, 1020, &[], false)), None);
        assert_eq!(due(&v, &f(5, 1019, &[], false), &f(5, 1020, &[], false)), None);
        // Dormido a esa hora: diez minutos sí, tres horas no
        assert_eq!(due(&v, &f(0, 900, &[], false), &f(0, 1026, &[], false)), Some((1, Porque::Hora)));
        assert_eq!(due(&v, &f(0, 900, &[], false), &f(0, 1200, &[], false)), None);
        assert_eq!(due(&v, &f(0, 5, &["opera.exe"], false), &f(0, 5, &["obs64.exe", "opera.exe"], false)), Some((2, Porque::App("obs64.exe".into()))));
        assert_eq!(due(&v, &f(0, 5, &["obs64.exe"], false), &f(0, 5, &["obs64.exe"], false)), None);
        assert_eq!(due(&v, &f(0, 5, &[], false), &f(0, 5, &[], true)), Some((2, Porque::Llamada)));
        assert!(over(&Porque::App("obs64.exe".into()), &f(0, 5, &[], false)) && !over(&Porque::Hora, &f(0, 5, &[], false)) && over(&Porque::Llamada, &f(0, 5, &[], false)));
        // Pasada la medianoche cuenta el día en que tocaba
        let n = vec![m(Cuando { hora: Some(1438), dias: 1, ..Default::default() })];
        assert_eq!(due(&n, &f(0, 1430, &[], false), &f(1, 3, &[], false)), Some((0, Porque::Hora)));
    }
    #[test] fn a_la_vista() {
        assert_eq!(seen(&[[0, 0, 1000, 1000], [0, 0, 1000, 1000], [500, 0, 1500, 1000], [10, 10, 50, 50]]), [true, false, true, false]);
        assert_eq!(seen(&[]), Vec::<bool>::new());
    }
    #[test] fn textos() {
        assert_eq!(read_days("de lunes a viernes"), 31); assert_eq!(read_days("martes y sábado"), 34); assert_eq!(read_days(""), 0);
        assert_eq!(Cuando { hora: Some(1020), dias: 31, llamada: true, ..Default::default() }.text(), "17:00 L-V · en llamadas");
        assert_eq!((icon_for("Directo"), icon_for("Estudiar mates"), icon_for("Cosas")), (1, 2, 7));
        assert_eq!(address("youtube.com/watch?v=1").as_deref(), Some("https://youtube.com/watch?v=1"));
        for s in ["", "hola que tal", "chrome://settings", "file:///C:/x.html", "hola"] { assert_eq!(address(s), None, "{s}") }
    }
    /// Con los navegadores que haya abiertos: solo dice cuánto mide la dirección, no cuál es.
    #[test] #[ignore] fn paginas_de_verdad() { unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        for w in crate::shell::windows() { let id = crate::shell::window_id(w); if crate::modos::is_browser(&id.exe, &id.aumid) { let t = std::time::Instant::now(); let p = page_of(w); println!("{} {:?} en {:?}", file(&id.exe), p.map(|p| (p.len(), p.starts_with("https://"))), t.elapsed()) } }
    } }
}
