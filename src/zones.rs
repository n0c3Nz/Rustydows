//! Plantillas de ventanas. Una plantilla es un árbol de cortes: así las zonas siempre encajan sin huecos ni solapes.
use serde::{Deserialize, Serialize};

/// Rectángulo en fracciones del área de trabajo: x, y, ancho, alto.
pub type F4 = [f32; 4];
/// Rectángulo en píxeles: izquierda, arriba, derecha, abajo.
pub type I4 = [i32; 4];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum Zone { #[default] Hoja, Corte { columnas: bool, en: f32, a: Box<Zone>, b: Box<Zone> } }
use Zone::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout { pub name: String, pub tree: Zone }

/// Un corte de la plantilla: el rectángulo que divide, su sentido y su posición.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut { pub q: F4, pub columnas: bool, pub en: f32 }

fn cut(columnas: bool, en: f32, a: Zone, b: Zone) -> Zone { Corte { columnas, en, a: Box::new(a), b: Box::new(b) } }
fn halves(q: F4, col: bool, en: f32) -> (F4, F4) {
    let [x, y, w, h] = q;
    if col { ([x, y, w * en, h], [x + w * en, y, w * (1.0 - en), h]) } else { ([x, y, w, h * en], [x, y + h * en, w, h * (1.0 - en)]) }
}

impl Zone {
    fn walk(&self, q: F4, zones: &mut Vec<F4>, cuts: &mut Vec<Cut>) {
        match self {
            Hoja => zones.push(q),
            Corte { columnas, en, a, b } => {
                // Un fichero editado a mano no debe poder dar zonas imposibles
                let en = if en.is_finite() { en.clamp(0.05, 0.95) } else { 0.5 };
                cuts.push(Cut { q, columnas: *columnas, en });
                let (l, r) = halves(q, *columnas, en);
                a.walk(l, zones, cuts);
                b.walk(r, zones, cuts);
            }
        }
    }
    pub fn rects(&self) -> Vec<F4> { let mut z = vec![]; self.walk([0.0, 0.0, 1.0, 1.0], &mut z, &mut vec![]); z }
    pub fn cuts(&self) -> Vec<Cut> { let mut c = vec![]; self.walk([0.0, 0.0, 1.0, 1.0], &mut vec![], &mut c); c }
    fn leaf(&mut self, k: &mut usize) -> Option<&mut Zone> {
        match self { Hoja => if *k == 0 { Some(self) } else { *k -= 1; None }, Corte { a, b, .. } => { if let Some(z) = a.leaf(k) { return Some(z) } b.leaf(k) } }
    }
    /// Divide la zona `k` en dos mitades.
    pub fn split(&mut self, mut k: usize, columnas: bool) { if let Some(z) = self.leaf(&mut k) { *z = cut(columnas, 0.5, Hoja, Hoja) } }
    /// Quita la zona `k`: su vecina ocupa el sitio.
    pub fn remove(&mut self, k: usize) { let mut k = k; self.rm(&mut k); }
    fn rm(&mut self, k: &mut usize) -> bool {
        let Corte { a, b, .. } = self else { return false };
        for first in [true, false] {
            let (one, other) = if first { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
            if **one == Hoja { if *k == 0 { let keep = std::mem::take(&mut **other); *self = keep; return true } *k -= 1 } else if one.rm(k) { return true }
        }
        false
    }
    /// Mueve el corte `k`, con imán en las proporciones habituales.
    pub fn slide(&mut self, k: usize, to: f32) { let mut k = k; self.sl(&mut k, to); }
    fn sl(&mut self, k: &mut usize, to: f32) -> bool {
        let Corte { en, a, b, .. } = self else { return false };
        if *k == 0 {
            let to = to.clamp(0.1, 0.9);
            *en = [0.25, 1.0 / 3.0, 0.5, 2.0 / 3.0, 0.75].into_iter().find(|s| (s - to).abs() < 0.015).unwrap_or((to * 100.0).round() / 100.0);
            return true;
        }
        *k -= 1;
        a.sl(k, to) || b.sl(k, to)
    }
}

pub fn defaults() -> Vec<Layout> {
    let l = |n: &str, tree| Layout { name: n.into(), tree };
    vec![
        l("Mitades", cut(true, 0.5, Hoja, Hoja)),
        l("Principal y dos", cut(true, 0.6, Hoja, cut(false, 0.5, Hoja, Hoja))),
        l("Tres columnas", cut(true, 1.0 / 3.0, Hoja, cut(true, 0.5, Hoja, Hoja))),
        l("Centro ancho", cut(true, 0.25, Hoja, cut(true, 2.0 / 3.0, Hoja, Hoja))),
        l("Cuadrícula", cut(true, 0.5, cut(false, 0.5, Hoja, Hoja), cut(false, 0.5, Hoja, Hoja))),
        l("Dos tercios", cut(true, 2.0 / 3.0, Hoja, Hoja)),
    ]
}

/// De fracción a píxeles, con el mismo hueco entre zonas que con los bordes.
pub fn px(z: F4, work: I4, gap: i32) -> I4 {
    let (w, h) = ((work[2] - work[0] - gap) as f32, (work[3] - work[1] - gap) as f32);
    let f = |o: i32, v: f32| o + v.round() as i32;
    [f(work[0] + gap, w * z[0]), f(work[1] + gap, h * z[1]), f(work[0], w * (z[0] + z[2])), f(work[1], h * (z[1] + z[3]))]
}
/// Zonas de mayor a menor; a igual tamaño, en su orden.
pub fn by_size(z: &[F4]) -> Vec<usize> {
    let mut v: Vec<usize> = (0..z.len()).collect();
    v.sort_by(|a, b| { let s = |k: usize| (z[k][2] * z[k][3] * 1000.0).round() as i32; s(*b).cmp(&s(*a)) });
    v
}
/// Reparto automático de `n` ventanas en columnas parejas.
pub fn mosaic(n: usize) -> Vec<F4> {
    let cols = (n as f32).sqrt().ceil() as usize;
    let (mut v, mut done) = (vec![], 0);
    for c in 0..cols {
        let rows = (n - done) / (cols - c);
        for r in 0..rows { v.push([c as f32 / cols as f32, r as f32 / rows as f32, 1.0 / cols as f32, 1.0 / rows as f32]) }
        done += rows;
    }
    v
}

fn area(r: I4) -> f32 { (r[2] - r[0]).max(0) as f32 * (r[3] - r[1]).max(0) as f32 }
/// Parecido entre dos rectángulos, de 0 a 1.
pub fn overlap(a: I4, b: I4) -> f32 {
    let i = area([a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]);
    i / (area(a) + area(b) - i).max(1.0)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir { Left, Up, Right, Down }
/// Índice del rectángulo más cercano a `from` en esa dirección.
/// Para una ventana suelta: la zona pegada a ese lado que más se le parece.
pub fn side(cur: I4, to: &[I4], d: Dir) -> Option<usize> {
    let edge = |r: &I4| match d { Dir::Left => -r[0], Dir::Up => -r[1], Dir::Right => r[2], Dir::Down => r[3] };
    let e = to.iter().map(edge).max()?;
    (0..to.len()).filter(|k| e - edge(&to[*k]) < 4).max_by(|a, b| overlap(cur, to[*a]).total_cmp(&overlap(cur, to[*b])))
}
pub fn next(from: I4, to: &[I4], d: Dir) -> Option<usize> {
    let c = |r: &I4| ((r[0] + r[2]) as f32 / 2.0, (r[1] + r[3]) as f32 / 2.0);
    let (x, y) = c(&from);
    to.iter().enumerate().filter_map(|(k, r)| {
        let (a, b) = c(r);
        let (go, side) = match d { Dir::Left => (x - a, b - y), Dir::Right => (a - x, b - y), Dir::Up => (y - b, a - x), Dir::Down => (b - y, a - x) };
        (go > 8.0).then_some((k, go + 2.0 * side.abs()))
    }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|v| v.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: I4 = [0, 0, 1920, 1040];
    fn sum(z: &[F4]) -> f32 { z.iter().map(|z| z[2] * z[3]).sum() }
    #[test] fn plantillas_llenan_la_pantalla() {
        for l in defaults() { assert!((sum(&l.tree.rects()) - 1.0).abs() < 1e-4, "{}", l.name) }
        for n in 1..30 { let m = mosaic(n); assert_eq!(m.len(), n); assert!((sum(&m) - 1.0).abs() < 1e-3) }
    }
    #[test] fn editar() {
        let mut z = Zone::default();
        z.split(0, true); z.split(1, false); z.split(0, false); // 2 x 2
        assert_eq!(z.rects().len(), 4);
        assert_eq!(z.rects()[2], [0.5, 0.0, 0.5, 0.5]);
        z.remove(2); // la de abajo a la derecha crece
        assert_eq!(z.rects(), vec![[0.0, 0.0, 0.5, 0.5], [0.0, 0.5, 0.5, 0.5], [0.5, 0.0, 0.5, 1.0]]);
        z.slide(0, 0.66); assert!((z.cuts()[0].en - 2.0 / 3.0).abs() < 1e-6); // imán
        z.slide(1, 0.99); assert_eq!(z.cuts()[1].en, 0.9);
        assert!((sum(&z.rects()) - 1.0).abs() < 1e-4);
        z.remove(2); z.remove(0); assert_eq!(z, Hoja);
        z.remove(0); assert_eq!(z, Hoja); // la última no se puede quitar
        z.split(9, true); assert_eq!(z, Hoja);
    }
    #[test] fn huecos_iguales() {
        let v: Vec<I4> = defaults()[0].tree.rects().into_iter().map(|z| px(z, W, 8)).collect();
        assert_eq!(v, vec![[8, 8, 956, 1032], [964, 8, 1912, 1032]]);
        assert_eq!(px([0.0, 0.0, 1.0, 1.0], [-1920, 603, 0, 1600], 0), [-1920, 603, 0, 1600]);
    }
    #[test] fn vecinas() {
        let v: Vec<I4> = defaults()[1].tree.rects().into_iter().map(|z| px(z, W, 8)).collect(); // grande, arriba dcha., abajo dcha.
        assert_eq!(next(v[1], &v, Dir::Down), Some(2));
        assert_eq!(next(v[2], &v, Dir::Up), Some(1));
        assert_eq!(next(v[2], &v, Dir::Left), Some(0));
        assert_eq!(next(v[0], &v, Dir::Left), None);
        assert_eq!(next(v[1], &v, Dir::Right), None);
        let h: Vec<I4> = defaults()[0].tree.rects().into_iter().map(|z| px(z, W, 8)).collect();
        assert_eq!((side([300, 200, 900, 700], &h, Dir::Right), side([1200, 200, 1800, 700], &h, Dir::Left)), (Some(1), Some(0)));
        // De un monitor a otro: tres pantallas de distinto tamaño y altura
        let m: [I4; 3] = [[0, 0, 3840, 2076], [-1920, 603, 0, 1627], [3840, 1065, 5760, 2089]];
        assert_eq!((next(m[0], &m, Dir::Right), next(m[0], &m, Dir::Left), next(m[2], &m, Dir::Left), next(m[2], &m, Dir::Right)), (Some(2), Some(1), Some(0), None));
        let z: Vec<I4> = defaults()[0].tree.rects().into_iter().map(|z| px(z, m[2], 8)).collect();
        assert_eq!(next([1926, 12, 3828, 2064], &z, Dir::Right), Some(0)); // entra por el lado más cercano
        assert!(overlap(v[0], v[0]) > 0.999 && overlap(v[0], v[1]) == 0.0);
        assert_eq!(by_size(&defaults()[3].tree.rects()), vec![1, 0, 2]);
    }
    #[test] fn guardado() {
        let l = defaults();
        assert_eq!(serde_json::from_str::<Vec<Layout>>(&serde_json::to_string(&l).unwrap()).unwrap(), l);
        let roto: Zone = serde_json::from_str(r#"{"Corte":{"columnas":true,"en":7.0,"a":"Hoja","b":"Hoja"}}"#).unwrap();
        assert!((roto.rects()[1][2] - 0.05).abs() < 1e-5);
    }
}
