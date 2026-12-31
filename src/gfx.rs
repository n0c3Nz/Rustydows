//! Dibujo: Direct2D + DirectWrite sobre una cadena de intercambio con transparencia (DirectComposition).
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Col(pub f32, pub f32, pub f32, pub f32);
impl Col {
    pub const fn hex(h: u32) -> Col { Col(((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, 1.0) }
    /// Más transparente, respetando la opacidad que ya tenga.
    pub fn dim(self, a: f32) -> Col { Col(self.0, self.1, self.2, self.3 * a) }
    pub const fn a(self, a: f32) -> Col { Col(self.0, self.1, self.2, a) }
    pub fn mix(self, o: Col, t: f32) -> Col { let f = |a: f32, b: f32| a + (b - a) * t; Col(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2), f(self.3, o.3)) }
    fn d2d(self) -> D2D1_COLOR_F { D2D1_COLOR_F { r: self.0, g: self.1, b: self.2, a: self.3 } }
    pub fn luma(self) -> f32 { self.0 * 0.3 + self.1 * 0.59 + self.2 * 0.11 }
}
pub const WHITE: Col = Col(1.0, 1.0, 1.0, 1.0);
pub const fn wa(a: f32) -> Col { Col(1.0, 1.0, 1.0, a) }

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub const fn r(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
impl R {
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    pub fn inset(self, d: f32) -> R { r(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d) }
    pub fn off(self, x: f32, y: f32) -> R { r(self.x + x, self.y + y, self.w, self.h) }
    pub fn cx(&self) -> f32 { self.x + self.w / 2.0 }
    pub fn cy(&self) -> f32 { self.y + self.h / 2.0 }
    fn d2d(self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h } }
}

/// Muelle amortiguado: el corazón de la animación.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring { pub v: f32, pub vel: f32, pub to: f32 }
impl Spring {
    pub fn at(v: f32) -> Self { Spring { v, vel: 0.0, to: v } }
    /// Avanza y devuelve true mientras se mueva. mode: 0 elástica, 1 suave, 2 sin animación.
    pub fn step(&mut self, dt: f32, mode: u8) -> bool {
        if mode == 2 { self.v = self.to; self.vel = 0.0; return false }
        let (k, c) = if mode == 0 { (460.0, 31.0) } else { (380.0, 39.0) };
        let mut left = dt.min(0.12);
        while left > 0.0 {
            let h = left.min(0.004);
            self.vel += (k * (self.to - self.v) - c * self.vel) * h;
            self.v += self.vel * h;
            left -= h;
        }
        if (self.to - self.v).abs() < 0.05 && self.vel.abs() < 1.0 { self.v = self.to; self.vel = 0.0; return false }
        true
    }
}

pub struct Gfx {
    pub gate: std::rc::Rc<Gate>,
    pub d3d: ID3D11Device, pub dxgi: IDXGIDevice1, pub fac: ID2D1Factory1, pub dc: ID2D1DeviceContext, brush: ID2D1SolidColorBrush,
    dw: IDWriteFactory5, fonts: IDWriteFontCollection, family: HSTRING, round: ID2D1StrokeStyle, tnum: IDWriteTypography,
    icons: RefCell<HashMap<usize, Vec<ID2D1PathGeometry1>>>, formats: RefCell<HashMap<(u32, i32, u8), IDWriteTextFormat>>, layouts: RefCell<HashMap<(String, u32, i32, u8, i32), (IDWriteTextLayout, f32, f32)>>,
}

static INTER: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");

impl Gfx {
    pub fn new() -> Result<Gfx> { unsafe {
        let mut d3d = None;
        let mk = |t, d: &mut Option<ID3D11Device>| D3D11CreateDevice(None, t, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(d), None, None);
        mk(D3D_DRIVER_TYPE_HARDWARE, &mut d3d).or_else(|_| mk(D3D_DRIVER_TYPE_WARP, &mut d3d))?;
        let d3d = d3d.unwrap();
        // La captura de ventanas entrega sus fotogramas desde otro hilo
        let _ = d3d.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let dxgi: IDXGIDevice1 = d3d.cast()?;
        first_in_line(&dxgi);
        // Sin SetMaximumFrameLatency(1): el controlador de NVIDIA lo cumple dando vueltas dentro de Present. La cola corta la pone `Flip`
        let fac: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let dc = fac.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let brush = dc.CreateSolidColorBrush(&WHITE.d2d(), None)?;
        let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let loader = dw.CreateInMemoryFontFileLoader()?;
        dw.RegisterFontFileLoader(&loader)?;
        let file = loader.CreateInMemoryFontFileReference(&dw, INTER.as_ptr() as _, INTER.len() as u32, None)?;
        let sb = dw.CreateFontSetBuilder()?;
        sb.AddFontFile(&file)?;
        let fonts: IDWriteFontCollection = dw.CreateFontCollectionFromFontSet(&sb.CreateFontSet()?)?.cast()?;
        let names = fonts.GetFontFamily(0)?.GetFamilyNames()?;
        let mut buf = vec![0u16; names.GetStringLength(0)? as usize + 1];
        names.GetString(0, &mut buf)?;
        buf.pop();
        let tnum = dw.CreateTypography()?;
        tnum.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
        let sp = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() };
        let round = ID2D1Factory::CreateStrokeStyle(&fac.cast::<ID2D1Factory>()?, &sp, None)?;
        Ok(Gfx { gate: Gate::new(&d3d)?, d3d, dxgi, fac, dc, brush, dw, fonts, family: HSTRING::from_wide(&buf), round, tnum, icons: Default::default(), formats: Default::default(), layouts: Default::default() })
    } }

    fn br(&self, c: Col) -> &ID2D1SolidColorBrush { unsafe { self.brush.SetColor(&c.d2d()) }; &self.brush }

    pub fn rect(&self, q: R, rad: f32, c: Col) { unsafe {
        let rad = rad.min(q.w / 2.0).min(q.h / 2.0).max(0.0);
        self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2d(), radiusX: rad, radiusY: rad }, self.br(c))
    } }
    pub fn stroke(&self, q: R, rad: f32, w: f32, c: Col) { unsafe {
        self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2d(), radiusX: rad, radiusY: rad }, self.br(c), w, None)
    } }
    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, w: f32, c: Col) { unsafe {
        self.dc.DrawLine(Vector2 { X: x1, Y: y1 }, Vector2 { X: x2, Y: y2 }, self.br(c), w, &self.round)
    } }
    pub fn disc(&self, x: f32, y: f32, rad: f32, c: Col) { unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: rad, radiusY: rad }, self.br(c)) } }
    pub fn circle(&self, x: f32, y: f32, rad: f32, w: f32, c: Col) { unsafe { self.dc.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: rad, radiusY: rad }, self.br(c), w, None) } }
    /// Arco en vueltas: 0 = arriba, en sentido horario.
    pub fn arc(&self, x: f32, y: f32, rad: f32, w: f32, from: f32, len: f32, c: Col) {
        if len <= 0.002 { return }
        if len >= 0.999 { return self.circle(x, y, rad, w, c) }
        let p = |t: f32| { let a = (t - 0.25) * std::f32::consts::TAU; Vector2 { X: x + rad * a.cos(), Y: y + rad * a.sin() } };
        unsafe {
            let Ok(g) = self.fac.CreatePathGeometry() else { return };
            let Ok(s) = g.Open() else { return };
            s.BeginFigure(p(from), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddArc(&D2D1_ARC_SEGMENT { point: p(from + len), size: D2D_SIZE_F { width: rad, height: rad }, rotationAngle: 0.0, sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE, arcSize: if len > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } });
            s.EndFigure(D2D1_FIGURE_END_OPEN);
            let _ = s.Close();
            self.dc.DrawGeometry(&g, self.br(c), w, &self.round);
        }
    }
    /// Línea fina de puntas rectas, bastante más barata.
    pub fn hair(&self, a: (f32, f32), b: (f32, f32), w: f32, c: Col) { unsafe { self.dc.DrawLine(Vector2 { X: a.0, Y: a.1 }, Vector2 { X: b.0, Y: b.1 }, self.br(c), w, None) } }
    /// Línea quebrada continua.
    pub fn polyline(&self, pts: &[(f32, f32)], w: f32, c: Col) { unsafe {
        let (Ok(g), true) = (self.fac.CreatePathGeometry(), pts.len() > 1) else { return };
        let Ok(s) = g.Open() else { return };
        s.BeginFigure(Vector2 { X: pts[0].0, Y: pts[0].1 }, D2D1_FIGURE_BEGIN_HOLLOW);
        for p in &pts[1..] { s.AddLine(Vector2 { X: p.0, Y: p.1 }) }
        s.EndFigure(D2D1_FIGURE_END_OPEN);
        let _ = s.Close();
        self.dc.DrawGeometry(&g, self.br(c), w, None);
    } }
    /// Línea con las puntas y las esquinas redondeadas.
    pub fn curve(&self, pts: &[(f32, f32)], w: f32, c: Col) { unsafe {
        let (Ok(g), true) = (self.fac.CreatePathGeometry(), pts.len() > 1) else { return };
        let Ok(s) = g.Open() else { return };
        s.BeginFigure(Vector2 { X: pts[0].0, Y: pts[0].1 }, D2D1_FIGURE_BEGIN_HOLLOW);
        for p in &pts[1..] { s.AddLine(Vector2 { X: p.0, Y: p.1 }) }
        s.EndFigure(D2D1_FIGURE_END_OPEN);
        let _ = s.Close();
        self.dc.DrawGeometry(&g, self.br(c), w, &self.round);
    } }
    /// Triángulo de reproducción y formas macizas de los controles multimedia.
    pub fn poly(&self, pts: &[(f32, f32)], c: Col) { unsafe {
        let Ok(g) = self.fac.CreatePathGeometry() else { return };
        let Ok(s) = g.Open() else { return };
        s.BeginFigure(Vector2 { X: pts[0].0, Y: pts[0].1 }, D2D1_FIGURE_BEGIN_FILLED);
        for p in &pts[1..] { s.AddLine(Vector2 { X: p.0, Y: p.1 }) }
        s.EndFigure(D2D1_FIGURE_END_CLOSED);
        let _ = s.Close();
        self.dc.FillGeometry(&g, self.br(c), None);
        self.dc.DrawGeometry(&g, self.br(c), 1.6, &self.round);
    } }

    /// Icono de línea centrado en (cx, cy).
    pub fn icon(&self, ic: &'static [&'static str], cx: f32, cy: f32, size: f32, c: Col) { unsafe {
        let mut m = self.icons.borrow_mut();
        let gs = m.entry(ic.as_ptr() as usize).or_insert_with(|| ic.iter().filter_map(|d| svg_path(&self.fac, d).ok()).collect());
        let k = size / 24.0;
        let mut old = Matrix3x2::default();
        self.dc.GetTransform(&mut old);
        let t = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: cx - size / 2.0, M32: cy - size / 2.0 };
        self.dc.SetTransform(&(t * old));
        for g in gs.iter() { self.dc.DrawGeometry(&*g, self.br(c), 1.9, &self.round) }
        self.dc.SetTransform(&old);
    } }

    /// flags: bits 0-1 alineación (0 izq, 1 centro, 2 dcha), bit 2 = varias líneas, bit 4 = letra de terminal.
    fn layout(&self, s: &str, size: f32, weight: i32, flags: u8, w: f32) -> Option<(IDWriteTextLayout, f32, f32)> { unsafe {
        let key = (s.to_string(), (size * 8.0) as u32, weight, flags, (w * 2.0) as i32);
        let mut ls = self.layouts.borrow_mut();
        if let Some(l) = ls.get(&key) { return Some(l.clone()) }
        if ls.len() > 500 { ls.clear() }
        let mut fs = self.formats.borrow_mut();
        let fk = (key.1, weight, flags);
        if !fs.contains_key(&fk) {
            let f = if flags & 16 == 0 { self.dw.CreateTextFormat(&self.family, &self.fonts, DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("es-ES")) }
                else { self.dw.CreateTextFormat(w!("Consolas"), None, DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("es-ES")) }.ok()?;
            let _ = f.SetTextAlignment([DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_TRAILING][(flags & 3) as usize]);
            if flags & 4 == 0 { let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP); } else { let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK); }
            if flags & 8 == 0 {
                let sign = self.dw.CreateEllipsisTrimmingSign(&f).ok()?;
                let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &sign);
            }
            fs.insert(fk, f);
        }
        let u: Vec<u16> = s.encode_utf16().collect();
        let l = self.dw.CreateTextLayout(&u, &fs[&fk], w.max(0.0), 10000.0).ok()?;
        if s.chars().any(|c| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || " :.,-+%/−".contains(c)) {
            let _ = l.SetTypography(&self.tnum, DWRITE_TEXT_RANGE { startPosition: 0, length: u.len() as u32 });
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        l.GetMetrics(&mut m).ok()?;
        let v = (l, m.widthIncludingTrailingWhitespace, m.height);
        ls.insert(key, v.clone());
        Some(v)
    } }
    pub fn measure(&self, s: &str, size: f32, weight: i32) -> f32 { self.layout(s, size, weight, 0, 9000.0).map_or(0.0, |l| l.1) }
    /// Una línea, centrada en vertical y recortada con puntos suspensivos.
    pub fn text(&self, s: &str, q: R, size: f32, weight: i32, c: Col, align: u8) { unsafe {
        if s.is_empty() || q.w <= 0.0 { return }
        let Some((l, _, h)) = self.layout(s, size, weight, align, q.w) else { return };
        self.dc.DrawTextLayout(Vector2 { X: q.x, Y: q.y + (q.h - h) / 2.0 }, &l, self.br(c), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
    } }
    /// Lo que ocupará un párrafo de alto.
    pub fn para_h(&self, s: &str, w: f32, size: f32, weight: i32) -> f32 { self.layout(s, size, weight, 4, w).map_or(0.0, |l| l.2) }
    /// Párrafo desde arriba; devuelve la altura.
    pub fn para(&self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: i32, c: Col) -> f32 { unsafe {
        let Some((l, _, h)) = self.layout(s, size, weight, 4, w) else { return 0.0 };
        self.dc.DrawTextLayout(Vector2 { X: x, Y: y }, &l, self.br(c), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        h
    } }
    /// Un párrafo que se va escribiendo: hasta el carácter `n`. Devuelve dónde va la punta y lo que mide su línea.
    pub fn para_some(&self, s: &str, x: f32, y: f32, w: f32, size: f32, weight: i32, c: Col, n: usize) -> (f32, f32, f32) { unsafe {
        let Some((l, ..)) = self.layout(s, size, weight, 4, w) else { return Default::default() };
        let (mut cx, mut cy, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = l.HitTestTextPosition(s.chars().take(n).map(|c| c.len_utf16() as u32).sum(), false, &mut cx, &mut cy, &mut m);
        let put = || self.dc.DrawTextLayout(Vector2 { X: x, Y: y }, &l, self.br(c), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        // Las líneas ya escritas, y la que va por la mitad acabando en suave
        if cy > 0.5 { self.push(r(x - 2.0, y, w + 4.0, cy), 0.0, 1.0, None); put(); self.pop() }
        if cx > 0.5 { let q = r(x - 2.0, y + cy, cx + 2.0, m.height); self.push_side(q, (x + cx - 14.0, x + cx)); put(); self.pop() }
        (x + cx, y + cy, m.height)
    } }
    /// Una línea con letra de terminal.
    pub fn mono(&self, s: &str, q: R, size: f32, c: Col) { self.text(s, q, size, 400, c, 16) }
    fn edit_layout(&self, s: &str, size: f32, weight: i32, multi: bool, w: f32) -> Option<(IDWriteTextLayout, f32, f32)> {
        self.layout(s, size, weight, if multi { 12 } else { 8 }, if multi { w } else { 9000.0 })
    }
    /// Dibuja texto editable con selección y cursor. Devuelve (alto total, x del cursor, y del cursor, alto de línea).
    pub fn edit(&self, e: &crate::state::Edit, x: f32, y: f32, w: f32, size: f32, weight: i32, multi: bool, focus: bool, blink: bool, col: Col, sel: Col) -> (f32, f32, f32, f32) { unsafe {
        let Some((l, _, h)) = self.edit_layout(&e.text, size, weight, multi, w) else { return Default::default() };
        let u = |i: usize| e.text[..i].encode_utf16().count() as u32;
        let rg = e.sel();
        if focus && !rg.is_empty() {
            let mut hm = [DWRITE_HIT_TEST_METRICS::default(); 64];
            let mut n = 0;
            if l.HitTestTextRange(u(rg.start), u(rg.end) - u(rg.start), x, y, Some(&mut hm), &mut n).is_ok() {
                for m in &hm[..(n as usize).min(64)] { self.rect(r(m.left, m.top, m.width.max(3.0), m.height), 3.0, sel) }
            }
        }
        self.dc.DrawTextLayout(Vector2 { X: x, Y: y }, &l, self.br(col), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        let (mut cx, mut cy, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = l.HitTestTextPosition(u(e.caret), false, &mut cx, &mut cy, &mut m);
        if focus && blink { self.rect(r(x + cx, y + cy + 1.0, 1.6, m.height - 2.0), 0.8, col) }
        (h, cx, cy, m.height)
    } }
    /// Dónde cae un índice de byte: x, y y alto de su línea. Solo mide, así que vale fuera del dibujo.
    pub fn spot(&self, s: &str, i: usize, w: f32, size: f32, weight: i32, multi: bool) -> (f32, f32, f32) { unsafe {
        let Some((l, ..)) = self.edit_layout(s, size, weight, multi, w) else { return Default::default() };
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = l.HitTestTextPosition(s[..i].encode_utf16().count() as u32, false, &mut x, &mut y, &mut m);
        (x, y, m.height)
    } }
    /// Índice de byte bajo el punto (relativo al origen del texto).
    pub fn hit(&self, s: &str, px: f32, py: f32, w: f32, size: f32, weight: i32, multi: bool) -> usize { unsafe {
        let Some((l, ..)) = self.edit_layout(s, size, weight, multi, w) else { return 0 };
        let (mut t, mut i, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        if l.HitTestPoint(px, py, &mut t, &mut i, &mut m).is_err() { return 0 }
        let want = m.textPosition + if t.as_bool() { m.length } else { 0 };
        let mut n = 0;
        for (b, c) in s.char_indices() { if n >= want { return b } n += c.len_utf16() as u32 }
        s.len()
    } }

    pub fn bitmap(&self, w: u32, h: u32, bgra: &[u8]) -> Option<ID2D1Bitmap1> { unsafe {
        if w == 0 || h == 0 || bgra.len() < (w * h * 4) as usize { return None }
        self.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(bgra.as_ptr() as _), w * 4, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, ..Default::default() }).ok()
    } }
    /// Imagen que cubre el rectángulo (recorte centrado).
    pub fn image(&self, b: &ID2D1Bitmap1, q: R, rad: f32, op: f32) { unsafe {
        let s = b.GetSize();
        let k = (q.w / s.width).max(q.h / s.height);
        let (sw, sh) = (q.w / k, q.h / k);
        let src = r((s.width - sw) / 2.0, (s.height - sh) / 2.0, sw, sh).d2d();
        if rad <= 0.0 { return self.dc.DrawBitmap(b, Some(&q.d2d()), op, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, Some(&src), None) }
        self.push(q, rad, op, None);
        self.dc.DrawBitmap(b, Some(&q.d2d()), 1.0, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, Some(&src), None);
        self.pop();
    } }
    /// Un trozo de la imagen (en sus píxeles) sobre un rectángulo.
    pub fn part(&self, b: &ID2D1Bitmap1, src: R, dst: R, op: f32) { if op > 0.003 && dst.w > 0.0 && dst.h > 0.0 { unsafe {
        // Sin suavizar los bordes: si no, entre trozos contiguos se ven rayas
        self.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
        self.dc.DrawBitmap(b, Some(&dst.d2d()), op.min(1.0), D2D1_INTERPOLATION_MODE_LINEAR, Some(&src.d2d()), None);
        self.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE)
    } } }
    /// Imagen vacía sobre la que se puede dibujar.
    pub fn canvas(&self, w: u32, h: u32) -> Option<ID2D1Bitmap1> { unsafe { self.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: 96.0, dpiY: 96.0, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET, ..Default::default() }).ok() } }
    pub fn grad_stroke(&self, q: R, rad: f32, w: f32, a: (f32, f32), b: (f32, f32), stops: &[(f32, Col)]) { unsafe {
        if let Some(g) = self.gradient(a, b, stops) { self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2d(), radiusX: rad, radiusY: rad }, &g, w, None) }
    } }
    fn gradient(&self, a: (f32, f32), b: (f32, f32), stops: &[(f32, Col)]) -> Option<ID2D1LinearGradientBrush> { unsafe {
        let st: Vec<D2D1_GRADIENT_STOP> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: s.1.d2d() }).collect();
        let col = self.dc.CreateGradientStopCollection(&st, D2D1_COLOR_SPACE_SRGB, D2D1_COLOR_SPACE_SRGB, D2D1_BUFFER_PRECISION_8BPC_UNORM, D2D1_EXTEND_MODE_CLAMP, D2D1_COLOR_INTERPOLATION_MODE_PREMULTIPLIED).ok()?;
        self.dc.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: a.0, Y: a.1 }, endPoint: Vector2 { X: b.0, Y: b.1 } }, None, &col).ok()
    } }
    pub fn grad(&self, q: R, rad: f32, a: (f32, f32), b: (f32, f32), stops: &[(f32, Col)]) { unsafe {
        if let Some(g) = self.gradient(a, b, stops) { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2d(), radiusX: rad, radiusY: rad }, &g) }
    } }
    /// Capa recortada. `fade` = (y opaco, y transparente) para revelar el contenido en vertical.
    pub fn push(&self, q: R, rad: f32, op: f32, fade: Option<(f32, f32)>) { self.layer(q, rad, op, fade.map(|(a, b)| ((0.0, a), (0.0, b)))) }
    /// Lo mismo, pero se desvanece de lado: (x opaco, x transparente).
    pub fn push_side(&self, q: R, (a, b): (f32, f32)) { self.layer(q, 0.0, 1.0, Some(((a, 0.0), (b, 0.0)))) }
    #[allow(clippy::type_complexity)]
    fn layer(&self, q: R, rad: f32, op: f32, fade: Option<((f32, f32), (f32, f32))>) { unsafe {
        let rad = rad.min(q.w / 2.0).min(q.h / 2.0).max(0.0);
        let geo = self.fac.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: q.d2d(), radiusX: rad, radiusY: rad }).ok().and_then(|g| g.cast::<ID2D1Geometry>().ok());
        let br = fade.and_then(|(a, b)| self.gradient(a, b, &[(0.0, WHITE), (1.0, wa(0.0))])).and_then(|b| b.cast::<ID2D1Brush>().ok());
        let mut p = D2D1_LAYER_PARAMETERS1 { contentBounds: q.d2d(), geometricMask: ManuallyDrop::new(geo), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: op, opacityBrush: ManuallyDrop::new(br), layerOptions: D2D1_LAYER_OPTIONS1_NONE };
        self.dc.PushLayer(&p, None);
        ManuallyDrop::drop(&mut p.geometricMask);
        ManuallyDrop::drop(&mut p.opacityBrush);
    } }
    pub fn pop(&self) { unsafe { self.dc.PopLayer() } }
    pub fn shift(&self, x: f32, y: f32) { unsafe { self.dc.SetTransform(&Matrix3x2::translation(x, y)) } }

    /// Ejecuta un dibujo reducido con el origen en (x, y) absolutos.
    pub fn scaled(&self, x: f32, y: f32, k: f32, f: impl FnOnce()) { unsafe {
        let mut old = Matrix3x2::default();
        self.dc.GetTransform(&mut old);
        self.dc.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: x, M32: y });
        f();
        self.dc.SetTransform(&old);
    } }

    pub fn begin(&self, target: &ID2D1Bitmap1, dpi: f32) { unsafe { self.dc.SetTarget(target); self.dc.SetDpi(dpi, dpi); self.dc.BeginDraw(); self.shift(0.0, 0.0); self.dc.Clear(Some(&D2D1_COLOR_F::default())) } }
    pub fn end(&self) -> Result<()> { unsafe { let e = self.dc.EndDraw(None, None); self.dc.SetTarget(None); e } }

    /// Dibuja fuera de pantalla y guarda un BMP (solo para revisar el diseño).
    pub fn shot(&self, w: u32, h: u32, dpi: f32, path: &str, f: impl FnOnce()) -> Result<()> { unsafe {
        let mk = |o| self.dc.CreateBitmap(D2D_SIZE_U { width: w, height: h }, None, 0, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: dpi, dpiY: dpi, bitmapOptions: o, ..Default::default() });
        let (t, rd) = (mk(D2D1_BITMAP_OPTIONS_TARGET)?, mk(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)?);
        self.begin(&t, dpi); f(); self.end()?;
        rd.CopyFromBitmap(None, &t, None)?;
        let m = rd.Map(D2D1_MAP_OPTIONS_READ)?;
        let mut o = vec![b'B', b'M'];
        for v in [54 + w * h * 4, 0, 54, 40, w, (-(h as i32)) as u32, 1 | (32 << 16), 0, 0, 0, 0, 0, 0] { o.extend(v.to_le_bytes()) }
        for y in 0..h { o.extend(std::slice::from_raw_parts(m.bits.add((y * m.pitch) as usize), (w * 4) as usize)) }
        rd.Unmap()?;
        std::fs::write(path, o).map_err(|_| Error::from(E_FAIL))
    } }
}
pub const PF: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };

/// Que lo poco que dibuja la barra pase por delante en la gráfica: con un juego llenándola, cada imagen esperaba hasta medio segundo.
fn first_in_line(d: &IDXGIDevice1) { unsafe {
    #[link(name = "gdi32")] unsafe extern "system" { fn D3DKMTSetProcessSchedulingPriorityClass(h: HANDLE, class: i32) -> i32; }
    const HIGH: i32 = 4;
    #[cfg(debug_assertions)]
    if std::env::var("RUSTY_SIN_PRISA").is_ok() { return }
    let _ = d.SetGPUThreadPriority(7);
    D3DKMTSetProcessSchedulingPriorityClass(windows::Win32::System::Threading::GetCurrentProcess(), HIGH);
} }
/// Aviso de la gráfica al terminar cada imagen, común a todo lo que dibuja un dispositivo. Si se presenta otra antes de
/// tiempo, el controlador de NVIDIA espera dando vueltas: de 3 a 40 ms de procesador por fotograma. Aquí se duerme.
pub struct Gate { ctx: ID3D11DeviceContext4, fence: ID3D11Fence, ev: HANDLE, n: std::cell::Cell<u64>, /** Imágenes seguidas que no se han podido enseñar. */ late: std::cell::Cell<u32> }
impl Gate {
    pub fn new(dev: &ID3D11Device) -> Result<std::rc::Rc<Gate>> { unsafe {
        let mut f: Option<ID3D11Fence> = None;
        dev.cast::<ID3D11Device5>()?.CreateFence(0, D3D11_FENCE_FLAG_NONE, &mut f)?;
        Ok(std::rc::Rc::new(Gate { ctx: dev.GetImmediateContext()?.cast()?, fence: f.ok_or(Error::from(E_FAIL))?, ev: windows::Win32::System::Threading::CreateEventW(None, false, false, None)?, n: std::cell::Cell::new(0), late: Default::default() }))
    } }
    /// ¿Ha terminado ya la imagen anterior?
    pub fn free(&self) -> bool { unsafe { self.fence.GetCompletedValue() >= self.n.get() } }
    /// Aviso que salta cuando termine, para esperar sin dejar de atender al teclado y al ratón.
    pub fn bell(&self) -> HANDLE { unsafe { let _ = self.fence.SetEventOnCompletion(self.n.get(), self.ev); } self.ev }
    fn wait(&self) { unsafe { if !self.free() && self.fence.SetEventOnCompletion(self.n.get(), self.ev).is_ok() { windows::Win32::System::Threading::WaitForSingleObject(self.ev, 40); } } }
    const TIRED: u32 = 60;
    pub fn late(&self) -> bool { self.late.get() > 0 }
    /// Se había dejado de insistir: toca volver a probar.
    pub fn retry(&self) -> bool { let t = self.late.get() >= Self::TIRED; if t { self.late.set(0) } t }
    fn mark(&self) { let n = self.n.get() + 1; if unsafe { self.ctx.Signal(&self.fence, n) }.is_ok() { self.n.set(n) } }
}
impl Drop for Gate { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.ev); } } }

/// Cadena de imágenes con una sola en cola, que duerme hasta que toca la siguiente.
pub struct Flip { swap: IDXGISwapChain2, ready: HANDLE, gate: std::rc::Rc<Gate>, /** Ya se ha dado el turno y no se ha gastado. */ turn: std::cell::Cell<bool>, miss: std::cell::Cell<bool> }
impl Flip {
    pub const FLAGS: u32 = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32;
    pub fn new(s: IDXGISwapChain1, gate: &std::rc::Rc<Gate>) -> Result<Flip> { let swap: IDXGISwapChain2 = s.cast()?; let ready = unsafe { swap.GetFrameLatencyWaitableObject() }; Ok(Flip { swap, ready, gate: gate.clone(), turn: Default::default(), miss: Default::default() }) }
    /// Enseña lo dibujado, si se puede sin quedarse parado. Con un juego llenando la gráfica, `Present` llega a tardar casi
    /// un segundo, y varios seguidos hacen que Windows dé la barra por colgada: esa imagen se salta y se vuelve a pedir (`missed`).
    pub fn show(&self, sync: u32) -> Result<()> { unsafe {
        use windows::Win32::System::Threading::WaitForSingleObject;
        self.gate.wait();
        if !self.turn.get() && self.gate.free() { self.turn.set(WaitForSingleObject(self.ready, 30) == WAIT_OBJECT_0) }
        let go = self.turn.get() && self.gate.free();
        // También lo dibujado y no enseñado ocupa la gráfica
        self.gate.mark();
        let h = if go { self.swap.Present(sync, DXGI_PRESENT_DO_NOT_WAIT) } else { DXGI_ERROR_WAS_STILL_DRAWING };
        let miss = h == DXGI_ERROR_WAS_STILL_DRAWING;
        if !miss { self.turn.set(false) }
        self.miss.set(miss);
        self.gate.late.set(if miss { self.gate.late.get() + 1 } else { 0 });
        if miss { Ok(()) } else { h.ok() }
    } }
    /// La última imagen no ha llegado a verse y hay que repetirla. Tras muchas seguidas (pantalla apagada) se deja de insistir.
    pub fn missed(&self) -> bool { self.miss.get() && self.gate.late.get() < Gate::TIRED }
    /// Para lo que se dibuja una sola vez: insiste un rato.
    pub fn show_sure(&self, sync: u32) -> Result<()> { for _ in 0..12 { self.show(sync)?; if !self.miss.get() { break } } Ok(()) }
}
impl Drop for Flip { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.ready); } } }

type Plane = (Flip, ID2D1Bitmap1, IDCompositionVisual);
/// Superficie de una ventana. `back` es un segundo plano opcional por debajo: lo que se anima solo va ahí
/// y así no hay que redibujar el resto.
pub struct Surface { pub swap: Flip, pub target: ID2D1Bitmap1, pub back: Option<Plane>, dev: IDCompositionDevice, _tgt: IDCompositionTarget, root: IDCompositionVisual, front: IDCompositionVisual, size: (u32, u32, f32) }
impl Surface {
    fn plane(g: &Gfx, dev: &IDCompositionDevice, w: u32, h: u32, dpi: f32) -> Result<Plane> { unsafe {
        let fac: IDXGIFactory2 = g.dxgi.GetAdapter()?.GetParent()?;
        let swap = fac.CreateSwapChainForComposition(&g.d3d, &DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, Flags: Flip::FLAGS, ..Default::default() }, None)?;
        let vis = dev.CreateVisual()?;
        vis.SetContent(&swap)?;
        let surf: IDXGISurface = swap.GetBuffer(0)?;
        let target = g.dc.CreateBitmapFromDxgiSurface(&surf, Some(&D2D1_BITMAP_PROPERTIES1 { pixelFormat: PF, dpiX: dpi, dpiY: dpi, bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() }))?;
        Ok((Flip::new(swap, &g.gate)?, target, vis))
    } }
    pub fn new(g: &Gfx, hwnd: HWND, w: u32, h: u32, dpi: f32) -> Result<Surface> { unsafe {
        let dev: IDCompositionDevice = DCompositionCreateDevice(&g.dxgi)?;
        let tgt = dev.CreateTargetForHwnd(hwnd, true)?;
        let (swap, target, front) = Self::plane(g, &dev, w, h, dpi)?;
        let root = dev.CreateVisual()?;
        root.AddVisual(&front, true, None)?;
        tgt.SetRoot(&root)?;
        dev.Commit()?;
        Ok(Surface { swap, target, back: None, dev, _tgt: tgt, root, front, size: (w, h, dpi) })
    } }
    /// Desvanece la ventana entera hacia el borde en `secs` segundos. Lo hace el compositor de Windows con lo ya dibujado:
    /// no hay que pedirle nada a la gráfica, y sale fluido aunque un juego la tenga llena.
    pub fn leave(&self, secs: f64, dy: f32) -> Result<()> { unsafe {
        let fx = self.dev.CreateEffectGroup()?;
        if secs > 0.0 {
            // Frena al llegar: 1 - (1 - t)^2
            let s = secs as f32;
            let go = |a: f32, b: f32| -> Result<IDCompositionAnimation> { let n = self.dev.CreateAnimation()?; n.AddCubic(0.0, a, 2.0 * (b - a) / s, (a - b) / (s * s), 0.0)?; n.End(secs, b)?; Ok(n) };
            fx.SetOpacity(&go(1.0, 0.0)?)?;
            self.root.SetOffsetY(&go(0.0, dy)?)?;
        } else { fx.SetOpacity2(0.0)? }
        self.root.SetEffect(&fx)?;
        self.dev.Commit()
    } }
    /// Vuelve a dejarla a la vista y en su sitio.
    pub fn come_back(&self) -> Result<()> { unsafe { self.root.SetEffect(None)?; self.root.SetOffsetY2(0.0)?; self.dev.Commit() } }
    /// Pone o quita el plano de atrás.
    pub fn set_back(&mut self, g: &Gfx, on: bool) -> Result<()> { unsafe {
        if on == self.back.is_some() { return Ok(()) }
        if let Some(b) = self.back.take() { self.root.RemoveVisual(&b.2)?; return self.dev.Commit() }
        let p = Self::plane(g, &self.dev, self.size.0, self.size.1, self.size.2)?;
        self.root.AddVisual(&p.2, false, &self.front)?;
        self.dev.Commit()?;
        self.back = Some(p);
        Ok(())
    } }
}

fn svg_path(fac: &ID2D1Factory1, d: &str) -> Result<ID2D1PathGeometry1> { unsafe {
    let g = fac.CreatePathGeometry()?;
    let s = g.Open()?;
    struct T<'a> { b: &'a [u8], i: usize }
    impl T<'_> {
        fn ws(&mut self) { while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b',' | b'\n') { self.i += 1 } }
        fn more(&mut self) -> bool { self.ws(); self.i < self.b.len() && !self.b[self.i].is_ascii_alphabetic() }
        fn n(&mut self) -> f32 {
            self.ws();
            let st = self.i;
            if self.i < self.b.len() && matches!(self.b[self.i], b'-' | b'+') { self.i += 1 }
            let mut dot = false;
            while self.i < self.b.len() && (self.b[self.i].is_ascii_digit() || (self.b[self.i] == b'.' && !dot)) { dot |= self.b[self.i] == b'.'; self.i += 1 }
            std::str::from_utf8(&self.b[st..self.i]).unwrap_or("").parse().unwrap_or_else(|_| { self.i += 1; 0.0 })
        }
        fn flag(&mut self) -> bool { self.ws(); let f = self.b.get(self.i) == Some(&b'1'); self.i += 1; f }
    }
    let mut t = T { b: d.as_bytes(), i: 0 };
    let v = |p: (f32, f32)| Vector2 { X: p.0, Y: p.1 };
    let (mut p, mut st, mut ctl, mut open) = ((0f32, 0f32), (0f32, 0f32), (0f32, 0f32), false);
    loop {
        t.ws();
        if t.i >= t.b.len() { break }
        let c = t.b[t.i];
        t.i += 1;
        let rel = c.is_ascii_lowercase();
        let mut cmd = c.to_ascii_uppercase();
        if cmd == b'Z' { if open { s.EndFigure(D2D1_FIGURE_END_CLOSED); open = false } p = st; continue }
        let mut first = true;
        while first || t.more() {
            first = false;
            let o = if rel { p } else { (0.0, 0.0) };
            if cmd != b'M' && !open { s.BeginFigure(v(p), D2D1_FIGURE_BEGIN_HOLLOW); st = p; open = true }
            let mut nc = None;
            match cmd {
                b'M' => { if open { s.EndFigure(D2D1_FIGURE_END_OPEN) } p = (o.0 + t.n(), o.1 + t.n()); st = p; s.BeginFigure(v(p), D2D1_FIGURE_BEGIN_HOLLOW); open = true; cmd = b'L' }
                b'L' => { p = (o.0 + t.n(), o.1 + t.n()); s.AddLine(v(p)) }
                b'H' => { p.0 = o.0 + t.n(); s.AddLine(v(p)) }
                b'V' => { p.1 = o.1 + t.n(); s.AddLine(v(p)) }
                b'C' | b'S' => {
                    let a = if cmd == b'C' { (o.0 + t.n(), o.1 + t.n()) } else { (2.0 * p.0 - ctl.0, 2.0 * p.1 - ctl.1) };
                    let b = (o.0 + t.n(), o.1 + t.n());
                    p = (o.0 + t.n(), o.1 + t.n());
                    s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(a), point2: v(b), point3: v(p) });
                    nc = Some(b);
                }
                b'Q' => { let a = (o.0 + t.n(), o.1 + t.n()); p = (o.0 + t.n(), o.1 + t.n()); s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v(a), point2: v(p) }) }
                b'A' => {
                    let (rx, ry, rot, large, sweep) = (t.n(), t.n(), t.n(), t.flag(), t.flag());
                    p = (o.0 + t.n(), o.1 + t.n());
                    s.AddArc(&D2D1_ARC_SEGMENT { point: v(p), size: D2D_SIZE_F { width: rx, height: ry }, rotationAngle: rot, sweepDirection: if sweep { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE }, arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL } });
                }
                _ => { t.i = t.b.len(); }
            }
            ctl = nc.unwrap_or(p);
        }
    }
    if open { s.EndFigure(D2D1_FIGURE_END_OPEN) }
    s.Close()?;
    Ok(g)
} }

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    /// Cuánto puede llegar a tardar en enseñarse una imagen si nadie la recoge: ventana oculta, o tapada por lo que haya
    /// delante (al fondo del todo y sin tomar el teclado). Con `RUSTY_A_PELO`, sin esperar antes a que haya hueco.
    #[test] #[ignore] fn presentar() { unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        extern "system" fn p(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT { unsafe { DefWindowProcW(w, m, a, b) } }
        let c = WNDCLASSW { lpfnWndProc: Some(p), lpszClassName: w!("RustyPresenta"), ..Default::default() }; RegisterClassW(&c);
        let g = Gfx::new().unwrap();
        for (name, x, y, show) in [("oculta", 200, 200, false), ("al fondo, principal", 200, 200, true), ("al fondo, segunda", -1700, 800, true)] {
            for how in 0..3 {
                let w = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("RustyPresenta"), w!("x"), WS_POPUP, x, y, 900, 500, None, None, None, None).unwrap();
                let s = Surface::new(&g, w, 900, 500, 96.0).unwrap();
                if show { let _ = SetWindowPos(w, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
                // Lo peor de cada paso: esperar, dibujar, presentar
                let (mut worst, mut n, mut skip, mut still) = ([0u128; 3], 0, 0, 0);
                let t0 = std::time::Instant::now();
                while t0.elapsed().as_millis() < 3500 {
                    use windows::Win32::System::Threading::*;
                    let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                    let mut lap = std::time::Instant::now();
                    let mut mark = |k: usize| { worst[k] = worst[k].max(lap.elapsed().as_millis()); lap = std::time::Instant::now() };
                    // 0: como ahora. 1: solo si la imagen anterior ha acabado y hay hueco. 2: igual y sin dejar esperar a Present
                    if how > 0 { if !g.gate.free() || WaitForSingleObject(s.swap.ready, 0) != WAIT_OBJECT_0 { skip += 1; std::thread::sleep(std::time::Duration::from_millis(4)); continue } }
                    mark(0);
                    g.begin(&s.target, 96.0); g.rect(r((n % 300) as f32, 0.0, 300.0, 300.0), 10.0, Col(1.0, 0.0, 0.0, 1.0)); g.end().unwrap();
                    mark(1);
                    if how == 0 { s.swap.show(1).unwrap() } else { g.gate.mark(); let h = s.swap.swap.Present(1, if how == 2 { DXGI_PRESENT_DO_NOT_WAIT } else { DXGI_PRESENT(0) }); if h == DXGI_ERROR_WAS_STILL_DRAWING { still += 1 } else { h.unwrap() } }
                    mark(2);
                    n += 1;
                }
                println!("{name}, manera {how}: {n} imagenes, peor espera/dibujo/presentar {worst:?} ms, saltadas {skip}, devueltas {still}");
                drop(s); let _ = DestroyWindow(w);
            }
        }
    } }
}
