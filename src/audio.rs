//! Volumen general, volumen por aplicación y nivel de sonido.
use crate::bus::{post, Msg};
use windows::core::*;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

const MINE: GUID = GUID::from_u128(0x7e0c1a52_3f1b_4d0e_9a55_71a7a1b4c001);

#[implement(IAudioEndpointVolumeCallback)]
struct Cb;
impl IAudioEndpointVolumeCallback_Impl for Cb_Impl {
    fn OnNotify(&self, d: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if let Some(d) = unsafe { d.as_ref() } { post(Msg::Vol(d.fMasterVolume, d.bMuted.as_bool(), d.guidEventContext == MINE)) }
        Ok(())
    }
}

struct Dev { id: String, dev: IMMDevice, vol: IAudioEndpointVolume, meter: IAudioMeterInformation, cb: IAudioEndpointVolumeCallback }
impl Drop for Dev { fn drop(&mut self) { unsafe { let _ = self.vol.UnregisterControlChangeNotify(&self.cb); } } }
pub struct Audio { en: IMMDeviceEnumerator, d: Option<Dev>, meters: Vec<IAudioMeterInformation>, pub name: String }

impl Audio {
    pub fn new() -> Result<Audio> { let en = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? }; let mut a = Audio { en, d: None, meters: vec![], name: String::new() }; a.refresh(); Ok(a) }
    /// Vuelve a leer la salida predeterminada; devuelve true si cambió.
    pub fn refresh(&mut self) -> bool { unsafe {
        let new = (|| -> Result<Option<Dev>> {
            let dev = self.en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let p = dev.GetId()?;
            let id = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            if self.d.as_ref().is_some_and(|d| d.id == id) { return Ok(None) }
            let vol: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None)?;
            let meter = dev.Activate(CLSCTX_ALL, None)?;
            let cb: IAudioEndpointVolumeCallback = Cb.into();
            vol.RegisterControlChangeNotify(&cb)?;
            let n = dev.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&PKEY_Device_FriendlyName)).map(|v| v.to_string()).unwrap_or_default();
            self.name = n.split(" (").next().unwrap_or(&n).to_string();
            Ok(Some(Dev { id, dev, vol, meter, cb }))
        })();
        match new { Ok(None) => false, Ok(d) => { self.d = d; true } Err(_) => { let had = self.d.is_some(); self.d = None; had } }
    } }
    /// ¿Hay alguna salida de sonido?
    pub fn on(&self) -> bool { self.d.is_some() }
    pub fn get(&self) -> (f32, bool) { unsafe { self.d.as_ref().map_or((0.0, true), |d| (d.vol.GetMasterVolumeLevelScalar().unwrap_or(0.0), d.vol.GetMute().is_ok_and(|m| m.as_bool()))) } }
    pub fn set(&self, v: f32) { unsafe { if let Some(d) = &self.d { let _ = d.vol.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), &MINE); if v > 0.0 { let _ = d.vol.SetMute(false, &MINE); } } } }
    pub fn mute(&self, m: bool) { unsafe { if let Some(d) = &self.d { let _ = d.vol.SetMute(m, &MINE); } } }
    /// Nivel del reproductor o, si no se sabe cuál es, el de la salida predeterminada.
    pub fn peak(&self) -> f32 { unsafe {
        if self.meters.is_empty() { return self.d.as_ref().and_then(|d| d.meter.GetPeakValue().ok()).unwrap_or(0.0) }
        self.meters.iter().filter_map(|m| m.GetPeakValue().ok()).fold(0.0, f32::max)
    } }
    /// Sesiones de sonido de una app en TODAS las salidas activas: con mezcladores como GoXLR o Sonar
    /// cada app suena por la suya y no por la predeterminada.
    fn sessions(&self, is: impl Fn(u32) -> bool) -> Vec<IAudioSessionControl2> { sessions(&self.en, eRender, is) }
    /// Pone el volumen de una app (`Ok`) o la silencia (`Err`). Devuelve si la ha encontrado.
    pub fn app_put(&self, v: std::result::Result<f32, bool>, is: impl Fn(u32) -> bool) -> bool { unsafe {
        let mut any = false;
        for s in self.sessions(is) { let Ok(x) = s.cast::<ISimpleAudioVolume>() else { continue }; any |= match v { Ok(v) => x.SetMasterVolume(v.clamp(0.0, 1.0), &MINE), Err(m) => x.SetMute(m, &MINE) }.is_ok() }
        any
    } }
    /// El que tiene ahora esa app, sin tocarlo.
    pub fn app_get(&self, is: impl Fn(u32) -> bool) -> Option<f32> { self.sessions(is).iter().find_map(|s| unsafe { s.cast::<ISimpleAudioVolume>().ok()?.GetMasterVolume().ok() }) }
    /// Cambia solo el volumen de las sesiones cuyo proceso cumple `is`. None si no tiene ninguna.
    pub fn app(&self, delta: f32, is: impl Fn(u32) -> bool) -> Option<f32> { unsafe {
        let mut out: Option<f32> = None;
        for s in self.sessions(is) {
            let Ok(v) = s.cast::<ISimpleAudioVolume>() else { continue };
            let nv = out.unwrap_or_else(|| (v.GetMasterVolume().unwrap_or(1.0) + delta).clamp(0.0, 1.0));
            let _ = v.SetMasterVolume(nv, &MINE);
            out = Some(nv);
        }
        out
    } }
    /// Elige a quién miden las barritas de música.
    pub fn follow(&mut self, is: impl Fn(u32) -> bool) { self.meters = self.sessions(is).iter().filter_map(|s| s.cast().ok()).collect() }
}
/// Lo mismo para quien no tiene la barra a mano: las que suenan (`eRender`) o las que escuchan (`eCapture`).
pub fn sessions(en: &IMMDeviceEnumerator, way: EDataFlow, is: impl Fn(u32) -> bool) -> Vec<IAudioSessionControl2> { unsafe {
    let mut out = vec![];
    let Ok(all) = en.EnumAudioEndpoints(way, DEVICE_STATE_ACTIVE) else { return out };
    for k in 0..all.GetCount().unwrap_or(0) {
        let Ok(m) = all.Item(k).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
        let Ok(e) = m.GetSessionEnumerator() else { continue };
        for i in 0..e.GetCount().unwrap_or(0) {
            let Ok(s) = e.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            if s.GetProcessId().is_ok_and(|p| p != 0 && is(p)) { out.push(s) }
        }
    }
    out
} }
