//! Cristal: lo que hay detrás de la barra, desenfocado por Windows y recortado con la forma de cada isla.
use crate::gfx::R;
use std::cell::RefCell;
use windows::core::*;
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows_numerics::{Vector2, Vector3};

thread_local!(static COMP: RefCell<Option<(Compositor, Option<DispatcherQueueController>)>> = const { RefCell::new(None) });
fn compositor() -> Result<Compositor> {
    COMP.with(|c| {
        if let Some(c) = &*c.borrow() { return Ok(c.0.clone()) }
        let q = unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE }) }.ok();
        let k = Compositor::new()?;
        *c.borrow_mut() = Some((k.clone(), q));
        Ok(k)
    })
}

struct Pane { v: SpriteVisual, g: CompositionRoundedRectangleGeometry, last: Option<(R, f32, f32)> }
pub struct Glass { hwnd: HWND, c: Compositor, root: ContainerVisual, target: DesktopWindowTarget, brush: CompositionBackdropBrush, panes: Vec<Pane> }
impl Glass {
    pub fn new(hwnd: HWND) -> Result<Glass> { unsafe {
        let on = BOOL(1);
        DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4)?;
        let c = compositor()?;
        // Queda por debajo del dibujo de la barra, que usa el plano superior de la misma ventana
        let target = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)?;
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let brush = c.CreateHostBackdropBrush()?;
        Ok(Glass { hwnd, c, root, target, brush, panes: vec![] })
    } }
    /// Coloca un cristal bajo cada forma: rectángulo, radio y opacidad.
    pub fn set(&mut self, shapes: &[(R, f32, f32)], k: f32) -> Result<()> {
        while self.panes.len() < shapes.len() {
            let v = self.c.CreateSpriteVisual()?;
            v.SetBrush(&self.brush)?;
            let g = self.c.CreateRoundedRectangleGeometry()?;
            v.SetClip(&self.c.CreateGeometricClipWithGeometry(&g)?)?;
            self.root.Children()?.InsertAtTop(&v)?;
            self.panes.push(Pane { v, g, last: None });
        }
        for (n, p) in self.panes.iter_mut().enumerate() {
            let s = shapes.get(n).copied();
            if p.last == s && s.is_some() { continue }
            p.last = s;
            let Some((q, rad, op)) = s else { p.v.SetIsVisible(false)?; continue };
            let size = Vector2 { X: q.w.max(0.0) * k, Y: q.h.max(0.0) * k };
            p.v.SetIsVisible(true)?;
            p.v.SetOffset(Vector3 { X: q.x * k, Y: q.y * k, Z: 0.0 })?;
            p.v.SetSize(size)?;
            p.v.SetOpacity(op)?;
            p.g.SetSize(size)?;
            p.g.SetCornerRadius(Vector2 { X: rad * k, Y: rad * k })?;
        }
        Ok(())
    }
}
impl Drop for Glass { fn drop(&mut self) { let _ = self.target.Close(); unsafe { let off = BOOL(0); let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &off as *const _ as _, 4); } } }
