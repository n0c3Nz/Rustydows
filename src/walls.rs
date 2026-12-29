//! Fondos animados. Las escenas son pequeños programas de la tarjeta gráfica (`fondos.hlsl`).
//! El fondo del escritorio vive en un proceso aparte (`--fondo`), colgado detrás de los iconos: si algo
//! fallara, ni la barra ni el Explorador se enteran. Las órdenes le llegan por su entrada estándar.
use crate::gfx::{Col, Flip, Gate, Gfx};
use crate::state::{Scene, Wall};
use crate::ui::hue;
use std::io::{BufRead, Write};
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::Fxc::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const N: usize = 9;
pub const NAMES: [&str; N] = ["Montañas", "Lago", "Dunas", "Aurora", "Seda", "Relieve", "Constelación", "Hilos", "Bosque"];
/// Cómo se llama cada uno de los cinco colores y cada control en esa escena.
pub fn slots(s: u8) -> [&'static str; 5] { match s { 1 | 2 | 3 | 9 => ["Cielo", "Horizonte", "Lejos", "Cerca", "Luz"], 4 => ["Cielo", "Horizonte", "Aurora alta", "Suelo", "Aurora baja"], 5 => ["Fondo", "Pliegue", "Color 1", "Color 2", "Brillo"], _ => ["Arriba", "Abajo", "Color 1", "Color 2", "Líneas"] } }
pub fn detail(s: u8) -> &'static str { match s { 1 | 2 => "Altura de las montañas", 3 => "Altura de las dunas", 4 => "Fuerza de la aurora", 5 => "Pliegues", 9 => "Densidad del bosque", _ => "Cantidad de líneas" } }
pub const PALETTES: [(&str, [u32; 5]); 8] = [
    ("Amanecer", [0x34466F, 0xF6BE9C, 0xC48A8E, 0x2A2440, 0xFFE6BF]), ("Bruma", [0x8CA6BC, 0xE4EBEE, 0xA2B6C4, 0x2B3F4E, 0xFFFFFF]),
    ("Noche", [0x060A1C, 0x24386E, 0x2F4687, 0x070A18, 0xD6E2FF]), ("Bosque", [0x12373A, 0x9CC7AE, 0x4B8A78, 0x0A2120, 0xF1F9CF]),
    ("Ciruela", [0x1A1033, 0xB8709F, 0x75458F, 0x150A26, 0xFFD3E6]), ("Desierto", [0xC97B5A, 0xF8DDB0, 0xD69C67, 0x5E2A2A, 0xFFF1D2]),
    ("Grafito", [0x0E0F12, 0x3B3F47, 0x565B66, 0x0A0B0D, 0xC4CAD6]), ("Laguna", [0x04304A, 0x58C4BC, 0x1F7F92, 0x03202F, 0xD9FFF4]),
];
/// Con qué paleta nace cada escena.
const FIRST: [usize; N] = [0, 1, 5, 2, 4, 6, 2, 6, 3];
pub fn hsv(h: u32) -> [f32; 3] { hsv_of(Col::hex(h)) }
pub fn hsv_of(c: Col) -> [f32; 3] {
    let (hi, lo) = (c.0.max(c.1).max(c.2), c.0.min(c.1).min(c.2)); let d = hi - lo;
    let t = if d < 1e-4 { 0.0 } else if hi == c.0 { ((c.1 - c.2) / d).rem_euclid(6.0) } else if hi == c.1 { (c.2 - c.0) / d + 2.0 } else { (c.0 - c.1) / d + 4.0 };
    [t / 6.0, if hi > 0.0 { d / hi } else { 0.0 }, hi]
}
pub fn palette(k: usize) -> [[f32; 3]; 5] { PALETTES[k % 8].1.map(hsv) }
pub fn first(s: u8) -> Scene { let k = (s.max(1) as usize - 1) % N;
    let cols = match s { 4 => [0x050A1E, 0x14365E, 0x7D5CFF, 0x060B18, 0x5EF0B4].map(hsv), 8 => [0x0B0E1C, 0x1A2140, 0x5C86FF, 0xFF74B0, 0xC9BBFF].map(hsv), _ => palette(FIRST[k]) };
    Scene { cols, speed: 0.35, amount: 0.5, light: 1.0 } }
/// De 0 a 1 en el control, a cuántas veces la velocidad normal.
fn pace(v: f32) -> f32 { v * v * 8.0 }

fn compile(scene: usize) -> Result<Vec<u8>> { unsafe {
    let src = include_str!("fondos.hlsl");
    let def = std::ffi::CString::new(scene.to_string()).unwrap();
    let blob = |entry: PCSTR, kind: PCSTR| -> Result<Vec<u8>> {
        let d = [D3D_SHADER_MACRO { Name: s!("ESCENA"), Definition: PCSTR(def.as_ptr() as _) }, D3D_SHADER_MACRO::default()];
        let (mut out, mut err) = (None, None);
        let r = D3DCompile(src.as_ptr() as _, src.len(), PCSTR::null(), Some(d.as_ptr()), None, entry, kind, D3DCOMPILE_OPTIMIZATION_LEVEL1, 0, &mut out, Some(&mut err));
        if let (Err(_), Some(e)) = (&r, &err) { crate::log(&format!("fondo {scene}: {}", String::from_utf8_lossy(std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize())))) }
        r?;
        let b = out.ok_or(Error::from(E_FAIL))?;
        Ok(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec())
    };
    if scene == 0 { blob(s!("vs"), s!("vs_5_0")) } else { blob(s!("ps"), s!("ps_5_0")) }
} }
/// Compila en segundo plano y avisa por cada escena lista.
pub fn compile_all() { crate::bus::com_thread("escenas", false, || for k in 0..=N { if let Ok(b) = compile(k) { crate::bus::post(crate::bus::Msg::Shader(k, b)) } }) }

#[repr(C)]
struct Params { res: [f32; 2], t: f32, amt: f32, c: [[f32; 4]; 5], lum: f32, seed: f32, pad: [f32; 2] }
pub struct Painter { ctx: ID3D11DeviceContext, dev: ID3D11Device, vs: Option<ID3D11VertexShader>, ps: [Option<ID3D11PixelShader>; N + 1], cb: ID3D11Buffer }
impl Painter {
    pub fn new(dev: &ID3D11Device) -> Result<Painter> { unsafe {
        let mut cb = None;
        dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of::<Params>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut cb))?;
        Ok(Painter { ctx: dev.GetImmediateContext()?, dev: dev.clone(), vs: None, ps: Default::default(), cb: cb.unwrap() })
    } }
    pub fn add(&mut self, k: usize, code: &[u8]) -> Result<()> { unsafe { if k == 0 { self.dev.CreateVertexShader(code, None, Some(&mut self.vs)) } else { self.dev.CreatePixelShader(code, None, Some(&mut self.ps[k])) } } }
    pub fn has(&self, k: usize) -> bool { self.vs.is_some() && self.ps[k].is_some() }
    /// `t` son segundos ya multiplicados por la velocidad.
    pub fn draw(&self, to: &ID3D11RenderTargetView, w: u32, h: u32, k: usize, s: &Scene, t: f32) { unsafe {
        let c = s.cols.map(|c| { let c = hue(c[0], c[1], c[2]); [c.0, c.1, c.2, 1.0] });
        let p = Params { res: [w as f32, h as f32], t, amt: s.amount, c, lum: s.light, seed: 4.0 + k as f32 * 2.3, pad: [0.0; 2] };
        let x = &self.ctx;
        x.UpdateSubresource(&self.cb, 0, None, &p as *const _ as _, 0, 0);
        x.OMSetRenderTargets(Some(&[Some(to.clone())]), None);
        x.OMSetBlendState(None, None, u32::MAX);
        x.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
        x.RSSetState(None);
        x.IASetInputLayout(None);
        x.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        x.VSSetShader(self.vs.as_ref(), None);
        x.GSSetShader(None, None);
        x.PSSetShader(self.ps[k].as_ref(), None);
        x.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
        x.Draw(3, 0);
        x.OMSetRenderTargets(None, None);
    } }
}
fn view(dev: &ID3D11Device, t: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> { unsafe { let mut v = None; dev.CreateRenderTargetView(t, None, Some(&mut v))?; v.ok_or(Error::from(E_FAIL)) } }

// ───────────── Galería del panel ─────────────
pub const TW: u32 = 352;
pub const TH: u32 = 212;
pub struct Gallery { p: Painter, tiles: Vec<(ID3D11RenderTargetView, ID2D1Bitmap1)>, t: f32, last: Instant }
impl Gallery {
    pub fn new(g: &Gfx) -> Result<Gallery> { unsafe {
        let tiles = (0..N).map(|_| {
            let mut t = None;
            g.d3d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: TW, Height: TH, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, ..Default::default() }, None, Some(&mut t))?;
            let t = t.unwrap();
            Ok((view(&g.d3d, &t)?, g.dc.CreateBitmapFromDxgiSurface(&t.cast::<IDXGISurface>()?, None)?))
        }).collect::<Result<Vec<_>>>()?;
        Ok(Gallery { p: Painter::new(&g.d3d)?, tiles, t: 40.0, last: Instant::now() })
    } }
    pub fn add(&mut self, k: usize, code: &[u8]) { let _ = self.p.add(k, code); }
    /// Repinta las miniaturas y devuelve las que ya están listas.
    pub fn draw(&mut self, w: &Wall) -> Vec<Option<ID2D1Bitmap1>> {
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        self.t += dt;
        (0..N).map(|k| self.p.has(k + 1).then(|| { let s = w.scene(k as u8 + 1); self.p.draw(&self.tiles[k].0, TW, TH, k + 1, &s, self.t * pace(s.speed)); self.tiles[k].1.clone() })).collect()
    }
}

/// Una escena quieta, para revisar el diseño.
pub fn still(g: &Gfx, k: usize, s: &Scene, w: u32, h: u32, t: f32) -> Result<ID2D1Bitmap1> { unsafe {
    let mut p = Painter::new(&g.d3d)?;
    p.add(0, &compile(0)?)?; p.add(k, &compile(k)?)?;
    let mut x = None;
    g.d3d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32, ..Default::default() }, None, Some(&mut x))?;
    let x = x.unwrap();
    p.draw(&view(&g.d3d, &x)?, w, h, k, s, t);
    g.dc.CreateBitmapFromDxgiSurface(&x.cast::<IDXGISurface>()?, None)
} }

// ───────────── Mando desde la barra ─────────────
pub struct Remote { child: std::process::Child, tries: u32, last: String }
impl Remote {
    /// Arranca, actualiza o cierra el fondo según los ajustes.
    pub fn sync(me: &mut Option<Remote>, w: &Wall) {
        if w.on == 0 { if let Some(mut r) = me.take() { drop(r.child.stdin.take()); } return }
        let j = serde_json::to_string(&Order { on: w.on, scene: w.scene(w.on), fps: w.fps, fine: w.fine }).unwrap_or_default();
        if me.is_none() { *me = spawn().map(|child| Remote { child, tries: 0, last: String::new() }) }
        let Some(r) = me else { return };
        if r.child.try_wait().is_ok_and(|x| x.is_some()) {
            // Si se cae varias veces seguidas no se insiste hasta que cambie algo
            r.tries += 1;
            if r.tries > 4 && j == r.last { return }
            let Some(c) = spawn() else { return };
            r.child = c; r.last.clear();
        }
        if j != r.last { if let Some(i) = &mut r.child.stdin { let _ = writeln!(i, "{j}"); let _ = i.flush(); } r.last = j }
    }
}
fn spawn() -> Option<std::process::Child> { use std::os::windows::process::CommandExt; std::process::Command::new(std::env::current_exe().ok()?).arg("--fondo").stdin(std::process::Stdio::piped()).creation_flags(0x0800_0000).spawn().ok() }
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct Order { on: u8, scene: Scene, fps: u8, fine: bool }

// ───────────── Proceso del fondo ─────────────
struct Screen { hwnd: HWND, mon: HMONITOR, swap: Flip, rtv: ID3D11RenderTargetView, w: u32, h: u32, seen: bool }
impl Drop for Screen { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }

/// Dónde colgar el fondo: (ventana madre, ventana tras la que va).
fn desktop() -> Option<(HWND, Option<HWND>)> { unsafe {
    let prog = FindWindowW(w!("Progman"), None).ok()?;
    let mut r = 0;
    // Pide al Explorador que separe la capa del fondo de la de los iconos
    SendMessageTimeoutW(prog, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 1000, Some(&mut r));
    if let Ok(icons) = FindWindowExW(Some(prog), None, w!("SHELLDLL_DefView"), None) { return Some((prog, Some(icons))) }
    // Versiones anteriores: el fondo es la WorkerW que sigue a la de los iconos
    let mut last = None;
    while let Ok(w) = FindWindowExW(None, last, w!("WorkerW"), None) {
        if FindWindowExW(Some(w), None, w!("SHELLDLL_DefView"), None).is_ok() { return FindWindowExW(None, Some(w), w!("WorkerW"), None).ok().map(|w| (w, None)) }
        last = Some(w);
    }
    None
} }
unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL { unsafe { (*(l.0 as *mut Vec<HMONITOR>)).push(m); BOOL(1) } }
fn info(m: HMONITOR) -> MONITORINFO { let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() }; unsafe { let _ = GetMonitorInfoW(m, &mut i); } i }

fn screens(dev: &ID3D11Device, gate: &std::rc::Rc<Gate>, inst: HINSTANCE, fine: bool) -> Result<Vec<Screen>> { unsafe {
    let (parent, icons) = desktop().ok_or(Error::from(E_FAIL))?;
    let mut ms: Vec<HMONITOR> = vec![];
    let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut ms as *mut _ as isize));
    let fac: IDXGIFactory2 = dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
    let mut v = vec![];
    for m in ms {
        let q = info(m).rcMonitor;
        let mut p = [POINT { x: q.left, y: q.top }];
        MapWindowPoints(None, Some(parent), &mut p);
        let (pw, ph) = (q.right - q.left, q.bottom - q.top);
        if pw <= 0 || ph <= 0 { continue }
        let hwnd = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOPARENTNOTIFY, w!("RustydowsFondo"), w!("Rustydows"), WS_CHILD, p[0].x, p[0].y, pw, ph, Some(parent), None, Some(inst), None)?;
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let k = if fine { 1.0 } else { 0.6 };
        let (w, h) = ((pw as f32 * k) as u32, (ph as f32 * k) as u32);
        let swap = fac.CreateSwapChainForHwnd(dev, hwnd, &DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, Flags: Flip::FLAGS, ..Default::default() }, None, None);
        let made = swap.and_then(|s| { let _ = fac.MakeWindowAssociation(hwnd, DXGI_MWA_NO_WINDOW_CHANGES); let b: ID3D11Texture2D = s.GetBuffer(0)?; Ok((view(dev, &b)?, Flip::new(s, gate)?)) });
        let (rtv, swap) = match made { Ok(x) => x, Err(e) => { let _ = DestroyWindow(hwnd); return Err(e) } };
        v.push(Screen { hwnd, mon: m, swap, rtv, w, h, seen: true });
        let _ = SetWindowPos(hwnd, icons, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    Ok(v)
} }

use crate::prof::span;
/// Con una presentación de fotos, Windows estrena capa en cada cambio y la pone delante de la nuestra: el fondo seguiría
/// animándose tapado. Aquí se vuelve a su sitio, justo detrás de los iconos.
fn keep_front(v: &[Screen]) { unsafe {
    let class = |w: HWND| { let mut n = [0u16; 24]; let l = GetClassNameW(w, &mut n) as usize; String::from_utf16_lossy(&n[..l]) };
    for s in v {
        let mut w = s.hwnd;
        while let Ok(p) = GetWindow(w, GW_HWNDPREV) {
            w = p;
            match class(p).as_str() {
                "RustydowsFondo" => continue,
                "SHELLDLL_DefView" => break,
                _ => {
                    if let Ok(icons) = GetParent(s.hwnd).and_then(|d| FindWindowExW(Some(d), None, w!("SHELLDLL_DefView"), None)) { let _ = SetWindowPos(s.hwnd, Some(icons), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
                    break
                }
            }
        }
    }
} }

/// ¿Tapa alguna ventana casi todo el área de trabajo de esa pantalla?
fn covered(m: HMONITOR) -> bool { unsafe {
    struct Q { m: HMONITOR, a: RECT, hit: bool }
    unsafe extern "system" fn cb(w: HWND, l: LPARAM) -> BOOL { unsafe {
        let q = &mut *(l.0 as *mut Q);
        if !IsWindowVisible(w).as_bool() || IsIconic(w).as_bool() || MonitorFromWindow(w, MONITOR_DEFAULTTONULL) != q.m { return BOOL(1) }
        let ex = GetWindowLongPtrW(w, GWL_EXSTYLE) as u32;
        // Las capas transparentes no tapan nada
        if ex & (WS_EX_TRANSPARENT.0 | WS_EX_TOOLWINDOW.0 | WS_EX_LAYERED.0) != 0 { return BOOL(1) }
        let mut c = 0u32;
        let _ = windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(w, windows::Win32::Graphics::Dwm::DWMWA_CLOAKED, &mut c as *mut _ as _, 4);
        if c != 0 { return BOOL(1) }
        let mut n = [0u16; 16];
        let l = GetClassNameW(w, &mut n) as usize;
        let n = String::from_utf16_lossy(&n[..l]);
        if n == "Progman" || n == "WorkerW" { return BOOL(1) }
        let mut r = RECT::default();
        let _ = GetWindowRect(w, &mut r);
        q.hit = r.left <= q.a.left + 2 && r.top <= q.a.top + 2 && r.right >= q.a.right - 2 && r.bottom >= q.a.bottom - 2;
        BOOL(!q.hit as i32)
    } }
    let mut q = Q { m, a: info(m).rcWork, hit: false };
    let _ = EnumWindows(Some(cb), LPARAM(&mut q as *mut _ as isize));
    q.hit
} }
/// Con la sesión bloqueada o el ahorro de batería puesto no se anima nada.
fn saving() -> bool { unsafe {
    use windows::Win32::System::StationsAndDesktops::*;
    match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) { Ok(d) => { let _ = CloseDesktop(d); } Err(_) => return true }
    let mut s = windows::Win32::System::Power::SYSTEM_POWER_STATUS::default(); windows::Win32::System::Power::GetSystemPowerStatus(&mut s).is_ok() && s.SystemStatusFlag == 1
} }

thread_local!(static REDO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
unsafe extern "system" fn proc(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT { unsafe {
    match m {
        WM_DISPLAYCHANGE | WM_DPICHANGED => { REDO.set(true); LRESULT(0) }
        WM_ERASEBKGND => LRESULT(1),
        // Con BeginPaint y no con ValidateRect: hay avisos que ValidateRect no da por atendidos y volverían sin fin
        WM_PAINT => { let mut p = PAINTSTRUCT::default(); let _ = BeginPaint(w, &mut p); let _ = EndPaint(w, &p); LRESULT(0) }
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => DefWindowProcW(w, m, a, b),
    }
} }

/// Bucle del proceso del fondo. Termina cuando la barra cierra la tubería o deja de existir.
pub fn run() -> Result<()> { unsafe {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
    let inst: HINSTANCE = GetModuleHandleW(None)?.into();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: w!("RustydowsFondo"), ..Default::default() });
    let (tx, rx) = channel::<Option<Order>>();
    std::thread::spawn(move || { for l in std::io::stdin().lock().lines() { let Ok(l) = l else { break }; if let Ok(o) = serde_json::from_str(&l) { let _ = tx.send(Some(o)); } } let _ = tx.send(None);
        // La barra ya no está: pase lo que pase, este proceso no se queda atrás
        std::thread::sleep(std::time::Duration::from_secs(3)); std::process::exit(0) });
    let Ok(Some(mut o)) = rx.recv() else { return Ok(()) };
    let mut t = 0.0f32;
    let mut start = 0;
    loop {
        let r = session(&rx, &mut o, inst, &mut t);
        match r { Ok(false) => return Ok(()), Ok(true) => start = 0, Err(e) => { start += 1; if start > 20 { return Err(e) } } }
        // El Explorador se ha reiniciado o la gráfica se ha perdido: se vuelve a montar
        let wait = std::time::Duration::from_millis(if start == 0 { 300 } else { 1500 });
        match rx.recv_timeout(wait) { Ok(Some(n)) => o = n, Ok(None) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Ok(()), _ => {} }
    }
} }
/// true: hay que volver a montar; false: se acabó.
fn session(rx: &Receiver<Option<Order>>, o: &mut Order, inst: HINSTANCE, t: &mut f32) -> Result<bool> { unsafe {
    let mut d = None;
    D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d), None, None)?;
    let dev = d.unwrap();
    let _ = dev.cast::<IDXGIDevice>()?.SetGPUThreadPriority(-3);
    let mut p = Painter::new(&dev)?;
    p.add(0, &compile(0)?)?;
    let gate = Gate::new(&dev)?;
    let mut v = screens(&dev, &gate, inst, o.fine)?;
    let mut fine = o.fine;
    let clock = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?;
    struct Own(HANDLE);
    impl Drop for Own { fn drop(&mut self) { unsafe { let _ = CloseHandle(self.0); } } }
    let _own = Own(clock);
    let (mut last, mut check, mut force, mut shown, mut frames) = (Instant::now(), None::<Instant>, true, false, 0u32);
    // Al cambiar de nitidez o de pantallas, el fondo anterior sigue puesto hasta que el nuevo está pintado y a la vista
    let mut old: Vec<Screen> = vec![];
    let debug = cfg!(debug_assertions) && std::env::var("RUSTY_FONDO").is_ok();
    loop {
        while let Ok(m) = rx.try_recv() { match m { Some(n) => { *o = n; force = true } None => return Ok(false) } }
        if o.on == 0 { return Ok(false) }
        if fine != o.fine || REDO.replace(false) {
            fine = o.fine;
            old.append(&mut v);
            v = screens(&dev, &gate, inst, fine)?;
            (shown, force, check) = (false, true, None);
        }
        if check.is_none_or(|c| c.elapsed().as_millis() > 400) {
            check = Some(Instant::now());
            if v.is_empty() || v.iter().any(|s| !IsWindow(Some(s.hwnd)).as_bool()) { return Ok(true) }
            let _p = span("tapado");
            let stop = saving();
            for s in &mut v { let c = !stop && !covered(s.mon); if c && !s.seen { force = true } s.seen = c }
        }
        let k = o.on.clamp(1, N as u8) as usize;
        if !p.has(k) { p.add(k, &compile(k)?)? }
        let dt = last.elapsed().as_secs_f32().min(0.1);
        last = Instant::now();
        let any = v.iter().any(|s| s.seen);
        if any { *t += dt * pace(o.scene.speed) }
        // Quieto: con velocidad cero basta con pintar cuando algo cambia
        // Con la gráfica ocupada (un juego) se salta el fotograma en vez de hacer cola
        if (any && o.scene.speed > 0.0 && gate.free()) || force {
            for s in v.iter().filter(|s| s.seen || force) {
                { let _p = span("pintar"); p.draw(&s.rtv, s.w, s.h, k, &o.scene, *t); }
                { let _p = span("presentar"); if force { s.swap.show_sure(0)? } else { s.swap.show(0)? } }
            }
            frames += 1;
            if !shown { for s in &v { let _ = ShowWindow(s.hwnd, SW_SHOWNA); } shown = true; old.clear() }
            force = false;
            if debug && frames % 60 == 1 { println!("fondo {k}: fotograma {frames}, a la vista {:?}", v.iter().map(|s| s.seen).collect::<Vec<_>>()) }
        }
        if shown { let _p = span("delante"); keep_front(&v) }
        let gap = if any && o.scene.speed > 0.0 { 1000 / o.fps.clamp(15, 60) as i64 } else if any { 100 } else { 250 };
        let due = -(gap * 10_000 - (last.elapsed().as_micros() as i64 * 10)).max(10_000);
        SetWaitableTimer(clock, &due, 0, None, None, false)?;
        // Hasta el siguiente fotograma solo se atienden avisos. Si no paran de llegar, se reparten: ni giran sin fin
        // ni dejan esperando a quien los envía
        let mut busy = 0;
        while MsgWaitForMultipleObjects(Some(&[clock]), false, INFINITE, QS_ALLINPUT) != WAIT_OBJECT_0 {
            let mut m = MSG::default();
            for _ in 0..50 { if !PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { break } if m.message == WM_QUIT { return Ok(false) } DispatchMessageW(&m); }
            busy += 1;
            if busy > 8 { std::thread::sleep(std::time::Duration::from_millis(4)) }
        }
    }
} }

/// Elegir una imagen del disco y ponerla como fondo de Windows.
pub fn pick() { crate::bus::com_thread("imagen", true, || unsafe {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{Common::COMDLG_FILTERSPEC, *};
    let go = || -> Result<()> {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
        d.SetTitle(w!("Elige una imagen para el fondo"))?;
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Imágenes"), pszSpec: w!("*.jpg;*.jpeg;*.png;*.bmp;*.webp;*.heic;*.jxl") }])?;
        d.Show(None)?;
        let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let k: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let r = k.SetWallpaper(PCWSTR::null(), PCWSTR(p.0));
        CoTaskMemFree(Some(p.0 as _));
        r?;
        crate::bus::post(crate::bus::Msg::OwnImage);
        Ok(())
    };
    let _ = go();
}) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn todas_las_escenas_compilan() { for k in 0..=N { assert!(compile(k).is_ok(), "escena {k}") } }
    #[test] fn los_colores_van_y_vuelven() { for (_, p) in PALETTES { for h in p { let c = hsv(h); let (a, b) = (hue(c[0], c[1], c[2]), Col::hex(h)); assert!((a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs() < 0.01, "{h:06X}") } } }
}
