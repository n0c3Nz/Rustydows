//! Lo que se mueve en la isla mientras se habla con la barra: la onda, las palabras según llegan y el visto que se dibuja.
use crate::directo::flat;
use crate::gfx::*;
use crate::icons as ic;
use crate::state::*;
use crate::ui::*;
use std::time::Instant;

/// En qué está: cada cosa tiene su color, sea cual sea el acento.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Animo { Oye, Piensa, Hace }
impl Animo { pub fn col(self) -> Col { match self { Animo::Oye => Col::hex(0x4CC2FF), Animo::Piensa => Col::hex(0xB79CFF), Animo::Hace => Col::hex(0x3DDC97) } } }
/// Lo que hace ahora mismo, y cómo de fuerte suena la voz.
pub fn mood(st: &State) -> Option<(Animo, f32)> {
    // En una conversación, si está con algo y nadie habla, se ve lo que hace
    let c = st.ia.as_ref().filter(|c| c.end.is_none() && c.live && c.busy && c.q.is_none());
    if let (Some(c), Some(z)) = (c, &st.voz) { if z.words.is_empty() { return Some((if c.pasos.last().is_some_and(|p| p.ok.is_none()) { Animo::Hace } else { Animo::Piensa }, 0.0)) } }
    if let Some(z) = st.voz.as_ref().filter(|z| z.end.is_none()) { return Some(if z.quiet { (Animo::Piensa, 0.0) } else { (Animo::Oye, z.lvl) }) }
    let c = st.ia.as_ref().filter(|c| c.end.is_none() && c.q.is_none())?;
    Some((if c.pasos.last().is_some_and(|p| p.ok.is_none()) { Animo::Hace } else { Animo::Piensa }, 0.0))
}
/// De 0 a 1 en esos segundos, frenando al llegar. Mientras no llega, pide más fotogramas.
pub fn ease(u: &mut Ui, at: Instant, secs: f32) -> f32 {
    if u.st.cfg.anim == 2 { return 1.0 }
    let t = at.elapsed().as_secs_f32() / secs;
    if t >= 1.0 { return 1.0 }
    if u.live { u.i.anim = true }
    1.0 - (1.0 - t).powi(3)
}

/// Una palabra oída: cuándo llegó y desde cuándo se ha entendido.
#[derive(Clone, Debug)]
pub struct Palabra { pub t: String, pub at: Instant, pub lit: Option<Instant> }
/// Llega el texto entero otra vez: las que siguen igual conservan su momento, para que no vuelvan a entrar.
pub fn hear(v: &mut Vec<Palabra>, t: &str, known: impl Fn(&[&str]) -> Vec<bool>) {
    let w: Vec<&str> = t.split_whitespace().collect();
    let (k, now) = (known(&w), Instant::now());
    let old = std::mem::take(v);
    *v = w.iter().enumerate().map(|(i, t)| {
        let was = old.get(i).filter(|o| { let (a, b) = (flat(&o.t), flat(t)); a == b || b.starts_with(&a) && !a.is_empty() });
        Palabra { t: t.to_string(), at: was.map_or(now, |o| o.at), lit: if k.get(i) == Some(&true) { Some(was.and_then(|o| o.lit).unwrap_or(now)) } else { None } }
    }).collect();
}
const SP: f32 = 4.3;
const SIZE: f32 = 13.5;
pub fn words_w(g: &Gfx, v: &[Palabra]) -> f32 { v.iter().map(|p| g.measure(&p.t, SIZE, 600) + SP).sum::<f32>() - SP }
/// Las palabras en una línea. Si no caben, lo que interesa es lo último: lo de antes se va por la izquierda.
pub fn words(u: &mut Ui, v: &[Palabra], q: R) {
    let g = u.g;
    let over = (words_w(g, v) - q.w).max(0.0);
    let col = u.i.tint.unwrap_or(Animo::Oye.col());
    if u.live { let k = if u.st.cfg.anim == 2 || over == 0.0 { 1.0 } else { 1.0 - (-u.i.dt * 12.0).exp() }; u.i.run += (over - u.i.run) * k; if (over - u.i.run).abs() > 0.4 { u.i.anim = true } }
    let run = u.i.run.min(over);
    if over > 0.0 { g.push_side(q, (q.x + run.min(26.0), q.x)) }
    let mut x = q.x - run;
    for p in v {
        let w = g.measure(&p.t, SIZE, 600);
        if x + w > q.x {
            let e = ease(u, p.at, 0.26);
            // Al entenderse da un destello y se queda en blanco; lo demás, más apagado
            let c = match p.lit { Some(t) => { let k = ease(u, t, 0.55); wa(0.62).mix(col, (k * 4.0).min(1.0)).mix(WHITE, 0.72 * k) } None => wa(0.62) };
            g.text(&p.t, r(x, q.y + (1.0 - e) * 7.0, w + 2.0, q.h), SIZE, 600, c.dim(e), 0);
        }
        x += w + SP;
    }
    if over > 0.0 { g.pop() }
}
/// La onda. Con la voz sube y baja; pensando la recorre un latido; haciendo algo va seguida.
pub fn wave(u: &mut Ui, q: R) {
    let Some((m, lvl)) = mood(u.st) else { return };
    let still = u.st.cfg.anim == 2;
    let to = match m { Animo::Oye => 0.09 + 0.91 * (lvl * 1.4).min(1.0).powf(0.75), Animo::Piensa => 0.42, Animo::Hace => 0.34 };
    if u.live {
        let dt = u.i.dt.min(0.1);
        let k = |s: f32| if still { 1.0 } else { 1.0 - (-dt * s).exp() };
        u.i.amp += (to - u.i.amp) * k(if to > u.i.amp { 26.0 } else { 9.0 });
        u.i.tint = Some(u.i.tint.map_or(m.col(), |c| c.mix(m.col(), k(9.0))));
        if !still { u.i.turn = (u.i.turn + dt * match m { Animo::Oye => 6.5 + 5.0 * u.i.amp, Animo::Piensa => 4.0, Animo::Hace => 8.0 }) % 6283.185; u.i.anim = true }
    }
    let (amp, t, col) = (u.i.amp, u.i.turn, u.i.tint.unwrap_or(m.col()));
    let n = (q.w / 1.9) as usize;
    let beat = (t * 0.11).fract() * 1.5 - 0.25;
    for (f, s, a, w) in [(2.7f32, 1.55f32, 0.30, 1.2), (1.9, -1.2, 0.55, 1.4), (1.35, 1.0, 1.0, 2.0)] {
        let pts: Vec<(f32, f32)> = (0..=n).map(|i| {
            let x = i as f32 / n as f32;
            let mut e = (std::f32::consts::PI * x).sin().max(0.0).powf(1.5);
            if m == Animo::Piensa { e *= 0.22 + 0.95 * (-((x - beat) / 0.2).powi(2)).exp() }
            (q.x + x * q.w, q.cy() + (x * f * q.w / 46.0 * std::f32::consts::TAU + t * s).sin() * e * amp * q.h / 2.0 * (0.55 + 0.45 * a))
        }).collect();
        u.g.curve(&pts, w, col.a(a));
    }
}
/// Un resplandor suave del color de lo que está haciendo, por el lado de la onda.
pub fn haze(u: &Ui, w: f32, h: f32) {
    let Some(c) = u.i.tint.filter(|_| mood(u.st).is_some()) else { return };
    let a = 0.13 + 0.16 * u.i.amp;
    if h > BAR + 1.0 { u.g.push(r(0.0, 0.0, w, 70.0), 0.0, 1.0, Some((10.0, 70.0))) }
    u.g.grad(r(0.0, 0.0, w, h.min(70.0)), 0.0, (0.0, 0.0), (w * 0.6, 0.0), &[(0.0, c.a(a)), (1.0, c.a(0.0))]);
    if h > BAR + 1.0 { u.g.pop() }
}
/// El visto, que se traza de un tirón. `t` va de 0 a 1.
pub fn tick(g: &Gfx, x: f32, y: f32, size: f32, t: f32, c: Col) {
    if t >= 1.0 { return g.icon(ic::CHECK, x, y, size, c) }
    let k = size / 24.0;
    let at = |a: f32, b: f32| (x + (a - 12.0) * k, y + (b - 12.0) * k);
    let (a, b) = ((t / 0.32).min(1.0), ((t - 0.32) / 0.68).max(0.0));
    let mut v = vec![at(4.0, 12.0), at(4.0 + 5.0 * a, 12.0 + 5.0 * a)];
    if b > 0.0 { v.push(at(9.0 + 11.0 * b, 17.0 - 11.0 * b)) }
    g.curve(&v, 1.9 * k, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn palabras() {
        let mut v = vec![];
        let known = |w: &[&str]| w.iter().map(|w| *w == "abre").collect::<Vec<_>>();
        hear(&mut v, "abre dis", known);
        let (a, b) = (v[0].at, v[1].at);
        std::thread::sleep(std::time::Duration::from_millis(20));
        // «dis» crece a «Discord,»: sigue siendo la misma; lo nuevo entra ahora
        hear(&mut v, "Abre Discord, y", |w| w.iter().map(|_| true).collect());
        assert!(v.len() == 3 && v[0].at == a && v[1].at == b && v[2].at > b && v[0].lit.is_some_and(|t| t < v[1].lit.unwrap()));
        hear(&mut v, "cierra", known); assert!(v.len() == 1 && v[0].at > b && v[0].lit.is_none());
    }
}
