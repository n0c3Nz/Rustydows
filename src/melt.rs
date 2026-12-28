//! Transición orgánica: lo nuevo nace en un punto y se extiende con un frente irregular que brilla.
//! Un mapa calculado una sola vez dice cuándo le llega el turno a cada punto (distancia más ruido);
//! después, cada fotograma es solo un umbral que avanza y lo resuelve la tarjeta gráfica.
use crate::gfx::*;
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_numerics::Vector2;

pub const STYLES: [&str; 4] = ["Ninguna", "Suave", "Plasma", "Píxeles"];
pub const SOFT: u8 = 1;
pub const PLASMA: u8 = 2;
pub const PIXEL: u8 = 3;

fn hash(x: i32, y: i32, s: u32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ s.wrapping_mul(0xC2B2_AE3D); h ^= h >> 15; h = h.wrapping_mul(0x2C1B_3C6D); h ^= h >> 12; h = h.wrapping_mul(0x297A_2D39); h ^= h >> 15; (h & 0xFFFF) as f32 / 65535.0 }
/// Ruido suave de 0 a 1.
fn noise(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (xi as i32, yi as i32);
    let (a, b, c, d) = (hash(i, j, s), hash(i + 1, j, s), hash(i, j + 1, s), hash(i + 1, j + 1, s));
    (a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v
}
/// Momento (0 a 1) en que el frente llega a cada casilla.
pub fn field(nx: usize, ny: usize, cell: f32, from: (f32, f32), style: u8, seed: u32) -> Vec<f32> {
    let at = |k: usize| (k as f32 - 0.5) * cell;
    let (w, h) = (at(nx - 1), at(ny - 1));
    let far = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].iter().map(|c| (c.0 - from.0).hypot(c.1 - from.1)).fold(1.0, f32::max);
    // Las irregularidades guardan proporción con el tamaño, sin perderse en ventanas grandes
    let (big, amp) = ((far * 0.22).clamp(40.0, 260.0), if style == SOFT { 0.20 } else { 0.24 });
    let mut v = Vec::with_capacity(nx * ny);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for y in 0..ny { for x in 0..nx {
        let (px, py) = (at(x), at(y));
        let d = (px - from.0).hypot(py - from.1) / far;
        let (a, b) = (px / big, py / big);
        // Picos de rayo: el ruido se pliega sobre sí mismo
        let n = if style == SOFT { noise(a, b, seed) * 0.7 + noise(a * 2.3, b * 2.3, seed + 1) * 0.3 }
            else { let ridge = |k: f32, s: u32| 1.0 - (2.0 * noise(a * k, b * k, s) - 1.0).abs(); noise(a, b, seed) * 0.40 + ridge(1.9, seed + 1) * 0.30 + ridge(4.3, seed + 2) * 0.19 + ridge(9.0, seed + 3) * 0.11 };
        let t = d + (n - 0.5) * amp * (0.35 + d.min(0.65));
        lo = lo.min(t); hi = hi.max(t);
        v.push(t);
    } }
    let k = 1.0 / (hi - lo).max(1e-4);
    for t in &mut v { *t = (*t - lo) * k }
    v
}

pub struct Melt { style: u8, cell: f32, nx: usize, map: Vec<f32>, col: Col, seed: u32, shown: ID2D1Effect, hidden: ID2D1Effect, cover: ID2D1Effect, new: ID2D1Effect, old: ID2D1Effect, halo: ID2D1Effect, core: ID2D1Effect, halo_out: ID2D1Effect, core_out: ID2D1Effect, _keep: Vec<ID2D1Effect> }
fn set(e: &ID2D1Effect, i: i32, t: D2D1_PROPERTY_TYPE, v: &[f32]) -> Result<()> { unsafe { e.SetValue(i as u32, t, std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 4)) } }
fn num(e: &ID2D1Effect, i: i32, t: D2D1_PROPERTY_TYPE, v: i32) -> Result<()> { unsafe { e.SetValue(i as u32, t, &v.to_le_bytes()) } }
/// Alfa nueva = alfa * k + b, con el color dado.
fn alpha(e: &ID2D1Effect, k: f32, b: f32, c: Col) -> Result<()> {
    let mut m = [0.0f32; 20];
    m[15] = k; m[16] = c.0; m[17] = c.1; m[18] = c.2; m[19] = b;
    set(e, D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0, D2D1_PROPERTY_TYPE_MATRIX_5X4, &m)
}
impl Melt {
    /// `w`×`h` es la zona que cubre y `from` el punto donde empieza.
    pub fn new(g: &Gfx, w: f32, h: f32, from: (f32, f32), style: u8, col: Col, seed: u32) -> Result<Melt> { unsafe {
        let cell = match style { PIXEL => (w.max(h) / 130.0).clamp(6.0, 16.0).round(), _ => (w.max(h) / 420.0).max(2.5) };
        // Una casilla de margen por lado para que el borde no se desvanezca
        let (nx, ny) = ((w / cell).ceil() as usize + 3, (h / cell).ceil() as usize + 3);
        let map = field(nx, ny, cell, from, style, seed);
        let px: Vec<u16> = map.iter().flat_map(|t| [0, 0, 0, (t.clamp(0.0, 1.0) * 65535.0) as u16]).collect();
        let bmp = g.dc.CreateBitmap(D2D_SIZE_U { width: nx as u32, height: ny as u32 }, Some(px.as_ptr() as _), nx as u32 * 8, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_R16G16B16A16_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() })?;
        let mk = |id: &GUID| -> Result<ID2D1Effect> { let e = g.dc.CreateEffect(id)?; num(&e, D2D1_PROPERTY_PRECISION.0, D2D1_PROPERTY_TYPE_ENUM, D2D1_BUFFER_PRECISION_16BPC_FLOAT.0)?; Ok(e) };
        let link = |to: &ID2D1Effect, i: u32, from: &ID2D1Effect| -> Result<()> { to.SetInput(i, &from.GetOutput()?, true); Ok(()) };
        let big = mk(&CLSID_D2D12DAffineTransform)?;
        big.SetInput(0, &bmp, true);
        num(&big, D2D1_2DAFFINETRANSFORM_PROP_INTERPOLATION_MODE.0, D2D1_PROPERTY_TYPE_ENUM, if style == PIXEL { D2D1_2DAFFINETRANSFORM_INTERPOLATION_MODE_NEAREST_NEIGHBOR.0 } else { D2D1_2DAFFINETRANSFORM_INTERPOLATION_MODE_LINEAR.0 })?;
        set(&big, D2D1_2DAFFINETRANSFORM_PROP_TRANSFORM_MATRIX.0, D2D1_PROPERTY_TYPE_MATRIX_3X2, &[cell, 0.0, 0.0, cell, -cell, -cell])?;
        let ramp = || -> Result<ID2D1Effect> { let e = mk(&CLSID_D2D1ColorMatrix)?; num(&e, D2D1_COLORMATRIX_PROP_CLAMP_OUTPUT.0, D2D1_PROPERTY_TYPE_BOOL, 1)?; link(&e, 0, &big)?; Ok(e) };
        let (shown, hidden, cover, halo, core) = (ramp()?, ramp()?, ramp()?, ramp()?, ramp()?);
        let mask = |by: &ID2D1Effect| -> Result<ID2D1Effect> { let e = g.dc.CreateEffect(&CLSID_D2D1AlphaMask)?; link(&e, 1, by)?; Ok(e) };
        let (new, old) = (mask(&shown)?, mask(&hidden)?);
        // Perfil del frente, de lo que aún no ha cambiado (izquierda) a lo que ya cambió
        let band = |by: &ID2D1Effect, t: &[f32]| -> Result<(ID2D1Effect, ID2D1Effect)> { let e = mk(&CLSID_D2D1TableTransfer)?; set(&e, D2D1_TABLETRANSFER_PROP_ALPHA_TABLE.0, D2D1_PROPERTY_TYPE_BLOB, t)?; link(&e, 0, by)?; let c = mk(&CLSID_D2D1ColorMatrix)?; link(&c, 0, &e)?; Ok((e, c)) };
        let (t1, halo_out) = band(&halo, if style == SOFT { &[0.0, 0.0, 0.10, 0.32, 0.62, 0.90, 1.0, 0.86, 0.60, 0.34, 0.15, 0.04, 0.0] } else { &[0.0, 0.0, 0.0, 0.05, 0.30, 0.78, 1.0, 0.84, 0.62, 0.42, 0.25, 0.10, 0.0] })?;
        let (t2, core_out) = band(&core, &[0.0, 0.0, 0.30, 1.0, 1.0, 0.30, 0.0, 0.0])?;
        Ok(Melt { style, cell, nx, map, col, seed, shown, hidden, cover, new, old, halo, core, halo_out, core_out, _keep: vec![big, t1, t2] })
    } }
    pub fn secs(style: u8) -> f32 { match style { SOFT => 0.60, PIXEL => 0.70, _ => 0.72 } }
    fn widths(&self) -> (f32, f32, f32) { match self.style { SOFT => (0.20, 0.42, 0.10), PIXEL => (0.004, 0.20, 0.05), _ => (0.030, 0.26, 0.042) } }
    /// Hasta dónde ha llegado el frente. Arranca algo más despacio, como si prendiera.
    fn front(&self, p: f32) -> f32 { let p = p.clamp(0.0, 1.0); let m = self.widths().1 * 0.5; -m * 0.7 + p * (0.62 + 0.38 * p) * (1.0 + 1.7 * m) }
    /// Pone el frente en su sitio para `p` (0 a 1). Con 0 no se ve nada nuevo; con 1, nada viejo.
    pub fn at(&self, p: f32) -> Result<()> {
        let (w, halo, core) = self.widths();
        let t = self.front(p);
        alpha(&self.shown, -1.0 / w, t / w + 0.5, WHITE)?;
        alpha(&self.hidden, 1.0 / w, 0.5 - t / w, WHITE)?;
        alpha(&self.cover, 1.0 / w, 0.5 - t / w, crate::ui::INK)?;
        alpha(&self.halo, -1.0 / halo, t / halo + 0.5, WHITE)?;
        alpha(&self.core, -1.0 / core, t / core + 0.5, WHITE)?;
        alpha(&self.halo_out, self.col.3 * if self.style == SOFT { 0.42 } else { 0.95 }, 0.0, self.col.mix(WHITE, if self.style == SOFT { 0.10 } else { 0.05 }))?;
        alpha(&self.core_out, self.col.3 * if self.style == SOFT { 0.0 } else { 1.0 }, 0.0, self.col.mix(WHITE, 0.82))
    }
    fn image(&self, g: &Gfx, e: &ID2D1Effect, x: f32, y: f32, plus: bool) { unsafe { if let Ok(i) = e.GetOutput() { g.dc.DrawImage(&i, Some(&Vector2 { X: x, Y: y }), None, D2D1_INTERPOLATION_MODE_LINEAR, if plus { D2D1_COMPOSITE_MODE_PLUS } else { D2D1_COMPOSITE_MODE_SOURCE_OVER }) } } }
    /// Lo que ya ha cambiado y lo que todavía no, encajados sin costura.
    pub fn mix(&self, g: &Gfx, x: f32, y: f32, old: &ID2D1Bitmap1, new: Option<&ID2D1Bitmap1>) {
        unsafe { self.old.SetInput(0, old, true); }
        self.image(g, &self.old, x, y, true);
        if let Some(n) = new { unsafe { self.new.SetInput(0, n, true); } self.image(g, &self.new, x, y, true) }
    }
    /// Tapa oscura sobre lo que aún no se ha descubierto.
    pub fn cover(&self, g: &Gfx, x: f32, y: f32) { self.image(g, &self.cover, x, y, false) }
    /// El brillo del frente y sus chispas, recortados a una forma.
    pub fn glow(&self, g: &Gfx, x: f32, y: f32, p: f32, clip: R, rad: f32) {
        g.push(clip, rad, 1.0, None);
        self.image(g, &self.halo_out, x, y, false);
        if self.style != SOFT { self.image(g, &self.core_out, x, y, false); self.sparks(g, x, y, p, clip) }
        g.pop();
    }
    fn sparks(&self, g: &Gfx, x: f32, y: f32, p: f32, clip: R) {
        if self.style != PLASMA { return }
        let front = self.front(p);
        let beat = (p * 24.0) as i32;
        for k in 0..260 {
            let i = (hash(k, beat, self.seed) * (self.map.len() - 1) as f32) as usize;
            let d = self.map[i] - front;
            if !(-0.10..0.03).contains(&d) { continue }
            let (px, py) = (x + (i % self.nx) as f32 * self.cell, y + (i / self.nx) as f32 * self.cell);
            if !clip.has(px, py) { continue }
            let s = 1.0 + 1.4 * hash(k, beat, self.seed + 9);
            g.disc(px, py, s * 2.6, self.col.a(0.35)); g.disc(px, py, s, self.col.mix(WHITE, 0.8));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn el_mapa_empieza_en_el_punto_y_acaba_lejos() {
        for s in [SOFT, PLASMA, PIXEL] {
            let (nx, ny) = (103, 63);
            let m = field(nx, ny, 5.0, (100.0, 150.0), s, 7);
            assert!(m.iter().all(|t| (0.0..=1.0).contains(t)));
            assert!(m.iter().any(|t| *t < 1e-3) && m.iter().any(|t| *t > 0.999));
            let at = |x: usize, y: usize| m[y * nx + x];
            assert!(at(21, 31) < 0.2, "el origen cambia al principio");
            assert!(at(100, 2) > 0.6, "la esquina opuesta, al final");
        }
    }
}
