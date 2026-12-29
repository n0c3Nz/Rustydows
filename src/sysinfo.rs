//! Memoria, procesador, disco, batería, red, radios y brillo. Todo en un hilo tranquilo.
use crate::bus::{post, Msg};
use crate::state::Sys;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;
use windows::core::*;
use windows::Devices::Radios::*;
use windows::Networking::Connectivity::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;

pub enum Cmd { Wifi(bool), Bt(bool), Bright(f32) }

fn radio(k: RadioKind) -> Option<Radio> { Radio::GetRadiosAsync().ok()?.join().ok()?.into_iter().find(|r| r.Kind().is_ok_and(|x| x == k)) }

/// Brillo del monitor principal por DDC/CI. None si el monitor no lo admite.
fn bright(set: Option<f32>) -> Option<f32> { unsafe {
    let m = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
    let mut n = 0;
    GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).ok()?;
    let mut v = vec![PHYSICAL_MONITOR::default(); n as usize];
    GetPhysicalMonitorsFromHMONITOR(m, &mut v).ok()?;
    let mut out = None;
    for p in &v {
        let h = p.hPhysicalMonitor;
        let (mut lo, mut cur, mut hi) = (0, 0, 0);
        if GetMonitorBrightness(h, &mut lo, &mut cur, &mut hi) != 0 && hi > lo {
            if let Some(s) = set { cur = lo + ((hi - lo) as f32 * s).round() as u32; SetMonitorBrightness(h, cur); }
            out = Some((cur - lo) as f32 / (hi - lo) as f32);
        }
    }
    let _ = DestroyPhysicalMonitors(&v);
    out
} }

pub fn run(rx: Receiver<Cmd>) {
    let _ = Radio::RequestAccessAsync().and_then(|a| a.join());
    let mut s = Sys { bright: bright(None), ..Default::default() };
    let mut old = (0u64, 0u64);
    let mut n = 0u32;
    let mut sent = Sys::default();
    loop {
        unsafe {
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() { s.mem = m.dwMemoryLoad as f32 / 100.0; s.mem_gb = (m.ullTotalPhys - m.ullAvailPhys) as f32 / 1073741824.0 }
            let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).is_ok() {
                let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
                let (idle, tot) = (f(i), f(k) + f(u));
                if old.1 > 0 && tot > old.1 { s.cpu = ((1.0 - (idle - old.0) as f32 / (tot - old.1) as f32).clamp(0.0, 1.0) * 100.0).round() / 100.0 }
                old = (idle, tot);
            }
            let mut p = SYSTEM_POWER_STATUS::default();
            s.bat = (GetSystemPowerStatus(&mut p).is_ok() && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100).then_some((p.BatteryLifePercent, p.ACLineStatus == 1));
            if n % 15 == 0 {
                s.disks = crate::shell::fixed_drives().into_iter().filter_map(|d| {
                    let (mut fr, mut tt) = (0u64, 0u64);
                    GetDiskFreeSpaceExW(&HSTRING::from(d.as_path()), Some(&mut fr), Some(&mut tt), None).ok()?;
                    Some(crate::state::Disk { c: d.to_string_lossy().chars().next()?, free: (fr as f32 / 1073741824.0).round(), used: ((1.0 - fr as f32 / tt.max(1) as f32) * 200.0).round() / 200.0 })
                }).collect();
            }
        }
        if n % 2 == 0 {
            match NetworkInformation::GetInternetConnectionProfile() {
                Ok(p) => { s.online = true; s.wifi = p.IsWlanConnectionProfile().unwrap_or(false); s.net = p.ProfileName().map(|x| x.to_string()).unwrap_or_default() }
                Err(_) => { s.online = false; s.wifi = false; s.net.clear() }
            }
        }
        if n % 5 == 0 { let st = |k| radio(k).and_then(|r| r.State().ok()).map(|x| x == RadioState::On); s.wifi_on = st(RadioKind::WiFi); s.bt_on = st(RadioKind::Bluetooth) }
        n = n.wrapping_add(1);
        if s != sent { sent = s.clone(); post(Msg::Sys(s.clone())) }
        match rx.recv_timeout(Duration::from_millis(2000)) {
            Ok(mut c) => {
                while let Ok(x) = rx.try_recv() { c = x }
                let on = |b| if b { RadioState::On } else { RadioState::Off };
                match c {
                    Cmd::Bright(v) => { if let Some(b) = bright(Some(v)) { s.bright = Some(b) } }
                    Cmd::Wifi(b) => { if let Some(r) = radio(RadioKind::WiFi) { let _ = r.SetStateAsync(on(b)).and_then(|a| a.join()); } n = 0 }
                    Cmd::Bt(b) => { if let Some(r) = radio(RadioKind::Bluetooth) { let _ = r.SetStateAsync(on(b)).and_then(|a| a.join()); } n = 0 }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
    }
}
