/// Color dominante de la carátula, ponderado hacia los tonos vivos.
pub fn art_color(w: u32, h: u32, bgra: &[u8]) -> [f32; 3] {
    let (mut acc, mut tot) = ([0f32; 3], 0f32);
    let step = ((w * h) / 4096).max(1) as usize;
    for p in bgra.chunks_exact(4).step_by(step) {
        let c = [p[2] as f32 / 255.0, p[1] as f32 / 255.0, p[0] as f32 / 255.0];
        let (mx, mn) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        let k = (mx - mn).powi(2) * mx + 0.002;
        for i in 0..3 { acc[i] += c[i] * k }
        tot += k;
    }
    let c = acc.map(|v| v / tot.max(1e-6));
    let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
    let k = (0.34 / l.max(0.02)).min(1.6);
    c.map(|v| (v * k).min(1.0))
}

use crate::bus::{post, Msg, Px};
use crate::state::Media;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Media::Control::*;
use windows::Media::MediaPlaybackAutoRepeatMode as Rep;
use windows::Storage::Streams::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::SHCreateMemStream;

#[derive(Clone, Copy, Debug)]
pub enum Cmd { Play, Prev, Next, Shuffle, Repeat, Seek(f64) }

/// Vigila la sesión multimedia de Windows (Spotify, navegador, etc.).
pub fn run(rx: Receiver<Cmd>) {
    let Ok(mgr) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|a| a.join()) else { return };
    let mut last = String::new();
    let mut tries = 0;
    let mut had = true;
    loop {
        let ses = mgr.GetCurrentSession().ok();
        match ses.as_ref().and_then(|s| read(s).ok()) {
            Some(m) if !m.title.is_empty() => {
                had = true;
                let key = format!("{}|{}|{}", m.title, m.artist, m.app);
                if key != last { last = key; tries = 0 }
                // Muchas apps publican la carátula un poco después que el título
                if tries < 4 { tries += 1; let a = ses.as_ref().and_then(|s| thumb(s).ok()); if a.is_some() { tries = 9 } if a.is_some() || tries == 4 { post(Msg::Art(a)) } }
                post(Msg::Media(Some(m)));
            }
            _ => if had { had = false; last.clear(); post(Msg::Media(None)) }
        }
        match rx.recv_timeout(Duration::from_millis(if had { 800 } else { 1500 })) {
            Ok(c) => { if let Some(s) = &ses { let _ = exec(s, c); } std::thread::sleep(Duration::from_millis(90)) }
            Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
    }
}

fn exec(s: &GlobalSystemMediaTransportControlsSession, c: Cmd) -> Result<()> {
    let i = s.GetPlaybackInfo()?;
    match c {
        Cmd::Play => s.TryTogglePlayPauseAsync()?.join()?,
        Cmd::Prev => s.TrySkipPreviousAsync()?.join()?,
        Cmd::Next => s.TrySkipNextAsync()?.join()?,
        Cmd::Shuffle => { let on = i.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false); s.TryChangeShuffleActiveAsync(!on)?.join()? }
        Cmd::Repeat => { let on = i.AutoRepeatMode().and_then(|v| v.Value()).unwrap_or(Rep::None) != Rep::None; s.TryChangeAutoRepeatModeAsync(if on { Rep::None } else { Rep::List })?.join()? }
        Cmd::Seek(t) => s.TryChangePlaybackPositionAsync((t * 1e7) as i64)?.join()?,
    };
    Ok(())
}

fn read(s: &GlobalSystemMediaTransportControlsSession) -> Result<Media> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let i = s.GetPlaybackInfo()?;
    let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let mut m = Media { title: p.Title()?.to_string(), artist: p.Artist().map(|a| a.to_string()).unwrap_or_default(), app: s.SourceAppUserModelId()?.to_string(), playing, at: Some(Instant::now()), ..Default::default() };
    m.shuffle = i.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false);
    m.repeat = i.AutoRepeatMode().and_then(|v| v.Value()).unwrap_or(Rep::None) != Rep::None;
    m.can_seek = i.Controls().and_then(|c| c.IsPlaybackPositionEnabled()).unwrap_or(false);
    if let Ok(t) = s.GetTimelineProperties() {
        let st = t.StartTime().map_or(0, |d| d.Duration);
        m.dur = (t.EndTime().map_or(0, |d| d.Duration) - st) as f64 / 1e7;
        m.pos = (t.Position().map_or(0, |d| d.Duration) - st) as f64 / 1e7;
        let up = t.LastUpdatedTime().map_or(0, |d| d.UniversalTime);
        if playing && up > 0 {
            let now = unsafe { let f = windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime(); ((f.dwHighDateTime as i64) << 32) | f.dwLowDateTime as i64 };
            m.pos += ((now - up) as f64 / 1e7).clamp(0.0, 86400.0);
        }
        m.pos = m.pos.min(m.dur);
    }
    Ok(m)
}

fn thumb(s: &GlobalSystemMediaTransportControlsSession) -> Result<Px> {
    let st = s.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?.OpenReadAsync()?.join()?;
    let n = st.Size()?.min(12_000_000) as u32;
    let rd = DataReader::CreateDataReader(&st)?;
    let n = rd.LoadAsync(n)?.join()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b)?;
    decode(&b, 640)
}

/// Descomprime una imagen; si pasa de `max` por el lado largo, la reduce.
pub fn decode(b: &[u8], max: u32) -> Result<Px> { unsafe {
    let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let s = SHCreateMemStream(Some(b)).ok_or_else(Error::empty)?;
    let fr = f.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let (mut w, mut h) = (0, 0);
    fr.GetSize(&mut w, &mut h)?;
    let k = (max as f32 / w.max(h).max(1) as f32).min(1.0);
    let (w, h) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
    let sc = f.CreateBitmapScaler()?;
    sc.Initialize(&fr, w, h, WICBitmapInterpolationModeFant)?;
    let c = f.CreateFormatConverter()?;
    c.Initialize(&sc, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut px = vec![0u8; (w * h * 4) as usize];
    c.CopyPixels(std::ptr::null(), w * 4, &mut px)?;
    Ok((w, h, px))
} }
