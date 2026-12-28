//! Efectos de reposo: movimientos muy discretos dentro de la barra. Todos comparten las coordenadas de la
//! barra entera, de modo que cada isla es una ventana a la misma escena.
use crate::gfx::*;
use crate::state::Cfg;

pub const NAMES: [&str; 8] = ["Ninguno", "Motas", "Estrellas", "Constelación", "Ondas", "Brillo", "Respiro", "Cometa"];

pub fn hash(a: i32, b: i32) -> f32 { let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA77); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); h ^= h >> 15; (h & 0xFFFF) as f32 / 65535.0 }
pub const TAU: f32 = std::f32::consts::TAU;
/// Casillas de lado `s` que tocan un rectángulo.
pub fn cells(q: R, s: f32) -> impl Iterator<Item = (i32, i32)> {
    let f = |v: f32| (v / s).floor() as i32;
    let (a, b, c, d) = (f(q.x) - 1, f(q.x + q.w) + 1, f(q.y) - 1, f(q.y + q.h) + 1);
    (c..=d).flat_map(move |y| (a..=b).map(move |x| (x, y)))
}
/// Punto del contorno a la distancia `d` desde arriba a la izquierda, en sentido horario.
fn rim(q: R, rad: f32, d: f32) -> (f32, f32) {
    let (w, h, c) = (q.w - 2.0 * rad, q.h - 2.0 * rad, rad * TAU / 4.0);
    let mut d = d.rem_euclid(2.0 * (w + h) + 4.0 * c);
    let arc = |cx: f32, cy: f32, from: f32, d: f32| { let a = from + d / rad.max(0.1); (cx + rad * a.cos(), cy + rad * a.sin()) };
    let (l, t, rr, b) = (q.x + rad, q.y + rad, q.x + q.w - rad, q.y + q.h - rad);
    if d < w { return (l + d, q.y) } d -= w;
    if d < c { return arc(rr, t, -TAU / 4.0, d) } d -= c;
    if d < h { return (q.x + q.w, t + d) } d -= h;
    if d < c { return arc(rr, b, 0.0, d) } d -= c;
    if d < w { return (rr - d, q.y + q.h) } d -= w;
    if d < c { return arc(l, b, TAU / 4.0, d) } d -= c;
    if d < h { return (q.x, b - d) } d -= h;
    arc(l, t, TAU / 2.0, d)
}

/// `t` ya lleva aplicada la velocidad.
pub fn draw(g: &Gfx, c: &Cfg, q: R, rad: f32, acc: Col, t: f32) {
    let ink = &c.airink;
    let (col, z, amt) = (ink.col(acc), ink.wide(), c.air_amt);
    // En los paneles abiertos se atenúa para no estorbar al leer
    let big = ((q.h - 60.0) / 120.0).clamp(0.0, 1.0);
    // Mientras suena música con efecto propio, el de reposo se aparta
    let k = col.3 * (1.0 - 0.55 * big) * if c.beat != 0 { 1.0 - crate::musica::get().on } else { 1.0 };
    if q.w < 6.0 || k < 0.005 { return }
    let line = if c.top { q.y + 20.0 } else { q.y + q.h - 20.0 };
    match c.air {
        1 => {
            g.push(q, rad, 1.0, None);
            let s = 30.0 - 14.0 * amt;
            for (x, y) in cells(q, s) {
                if hash(x, y * 7 + 3) > 0.62 { continue }
                let (a, b) = (hash(x, y), hash(y + 91, x));
                let p = (b + t * (0.05 + 0.05 * a)).fract();
                let (px, py) = ((x as f32 + a) * s + (t * (0.25 + 0.3 * b) + a * TAU).sin() * 7.0, (y as f32 + 1.4 - p * 1.8) * s);
                let v = (p * TAU / 2.0).sin().powi(2);
                let rr = (0.55 + 0.85 * b) * z;
                g.disc(px, py, rr * 2.6, col.a(0.10 * v * k)); g.disc(px, py, rr, col.a(0.75 * v * k));
            }
            g.pop();
        }
        2 => {
            g.push(q, rad, 1.0, None);
            let s = 19.0 - 9.0 * amt;
            for (x, y) in cells(q, s) {
                if hash(x + 5, y) > 0.55 { continue }
                let (a, b) = (hash(x, y), hash(y, x + 17));
                let v = (0.5 + 0.5 * (t * (0.5 + 1.3 * b) + a * 40.0).sin()).powi(3);
                g.disc((x as f32 + a) * s, (y as f32 + b) * s, (0.45 + 0.55 * a) * z, col.a((0.16 + 0.75 * v) * k));
            }
            // De vez en cuando, una fugaz
            let n = (t / 9.0).floor();
            let p = (t - n * 9.0) / 0.9;
            if p < 1.0 { let x = 1900.0 * hash(n as i32, 8) + p * 190.0; let y = line - 15.0 + p * 26.0; for j in 0..9 { let j = j as f32; g.hair((x - j * 6.0, y - j * 0.82), (x - j * 6.0 - 6.0, y - j * 0.82 - 0.82), 1.2 * z, col.a(0.75 * k * (1.0 - j / 9.0) * (p * TAU / 2.0).sin())) } }
            g.pop();
        }
        3 => {
            g.push(q, rad, 1.0, None);
            let s = 40.0 - 16.0 * amt;
            let at = |x: i32, y: i32| { let (a, b) = (hash(x, y), hash(y + 31, x)); ((x as f32 + 0.5 + 0.42 * (t * (0.16 + 0.18 * a) + b * TAU).sin()) * s, (y as f32 + 0.5 + 0.42 * (t * (0.14 + 0.2 * b) + a * TAU).cos()) * s) };
            for (x, y) in cells(q, s) {
                let p = at(x, y);
                // Lo que cae lejos de la isla no se ve
                if p.0 < q.x - s * 1.3 || p.0 > q.x + q.w + s * 1.3 || p.1 < q.y - s * 1.3 || p.1 > q.y + q.h + s * 1.3 { continue }
                for (dx, dy) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                    let o = at(x + dx, y + dy);
                    let f = 1.0 - (p.0 - o.0).hypot(p.1 - o.1) / (s * 1.25);
                    if f > 0.0 { g.hair(p, o, 0.8 * z, col.a(0.42 * f.min(0.6) * k)) }
                }
                g.disc(p.0, p.1, 1.15 * z, col.a(0.62 * k));
            }
            g.pop();
        }
        4 => {
            g.push(q, rad, 1.0, None);
            let n = 2 + (amt * 4.0).round() as i32;
            for i in 0..n {
                let f = i as f32 / (n - 1) as f32;
                let pts: Vec<(f32, f32)> = (0..=(q.w / 7.0) as i32 + 1).map(|j| { let x = q.x + j as f32 * 7.0; (x, line + (f - 0.5) * 9.0 + (x * 0.021 + t * 0.55 + f * 1.8).sin() * 7.0 + (x * 0.009 - t * 0.32 + f * 2.6).sin() * 5.5) }).collect();
                g.polyline(&pts, 1.05 * z, col.a((0.20 + 0.30 * (f * TAU / 2.0).sin()) * k));
            }
            g.pop();
        }
        5 => {
            // Un reflejo que cruza la barra y descansa
            let w = (60.0 + 90.0 * amt) * z;
            let x = -200.0 + (t / 6.5).fract() * 2700.0;
            if x + w > q.x && x - w < q.x + q.w { let v = 0.34 * k; g.grad(q, rad, (x - w, q.y), (x + w, q.y + w * 0.35), &[(0.0, col.a(0.0)), (0.5, col.a(v)), (1.0, col.a(0.0))]) }
        }
        6 => {
            let v = 0.5 - 0.5 * (t * 0.9 + q.x * 0.0012).cos();
            let h = (14.0 + 22.0 * amt) * z;
            let (y0, y1) = if c.top { (q.y, q.y + h) } else { (q.y + q.h, q.y + q.h - h) };
            g.grad(q, rad, (0.0, y0), (0.0, y1), &[(0.0, col.a((0.08 + 0.40 * v) * k)), (1.0, col.a(0.0))]);
        }
        7 => {
            let e = q.inset(1.0);
            let rr = (rad - 1.0).min(e.h / 2.0).min(e.w / 2.0).max(0.1);
            let len = 2.0 * (e.w + e.h) - 8.0 * rr + TAU * rr;
            let n = 1 + (amt * 2.4) as i32;
            for c in 0..n {
                let head = t * 46.0 + q.x * 0.6 + c as f32 * len / n as f32;
                let tail = (len / n as f32 * 0.5).min(74.0);
                let m = 18;
                let mut p = rim(e, rr, head);
                for j in 1..=m { let f = j as f32 / m as f32; let o = rim(e, rr, head - f * tail); g.hair(p, o, (1.7 - 0.9 * f) * z, col.a(0.85 * (1.0 - f).powi(2) * k)); p = o }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn el_contorno_es_continuo_y_cierra() {
        let q = r(10.0, 20.0, 200.0, 40.0);
        let len = 2.0 * (160.0 + 0.0) + TAU * 20.0;
        let mut p = rim(q, 20.0, 0.0);
        for k in 1..=400 { let o = rim(q, 20.0, len * k as f32 / 400.0); assert!((o.0 - p.0).hypot(o.1 - p.1) < 1.3, "salto en {k}"); p = o }
        let o = rim(q, 20.0, 0.0);
        assert!((o.0 - p.0).hypot(o.1 - p.1) < 0.1);
    }
}
