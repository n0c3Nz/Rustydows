//! Lee los avisos de Windows (con el permiso que pide el propio sistema).
use crate::bus::{post, Msg};
use crate::state::Notif;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

pub enum Cmd { Remove(u32), Clear }

pub fn run(rx: Receiver<Cmd>) {
    let Ok(l) = UserNotificationListener::Current() else { return };
    if l.RequestAccessAsync().and_then(|a| a.join()).map_or(true, |s| s != UserNotificationListenerAccessStatus::Allowed) { return }
    let mut ids: Option<Vec<u32>> = None;
    loop {
        if let Ok(v) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) {
            let new: Vec<u32> = v.clone().into_iter().filter_map(|n| n.Id().ok()).collect();
            if ids.as_ref() != Some(&new) {
                ids = Some(new);
                let mut out: Vec<(i64, Notif)> = v.into_iter().filter_map(|n| read(&n).ok()).collect();
                out.sort_by_key(|n| -n.0);
                post(Msg::Notifs(out.into_iter().map(|n| n.1).collect()));
            }
        }
        match rx.recv_timeout(Duration::from_millis(1200)) {
            Ok(Cmd::Remove(id)) => { let _ = l.RemoveNotification(id); }
            Ok(Cmd::Clear) => { let _ = l.ClearNotifications(); }
            Err(RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
    }
}

fn read(n: &UserNotification) -> Result<(i64, Notif)> {
    let t = n.CreationTime()?.UniversalTime;
    let mut o = Notif { id: n.Id()?, ..Default::default() };
    if let Ok(a) = n.AppInfo() { o.app = a.DisplayInfo().and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default(); o.aumid = a.AppUserModelId().map(|s| s.to_string()).unwrap_or_default() }
    let b = n.Notification()?.Visual()?.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
    let tx: Vec<String> = b.GetTextElements()?.into_iter().filter_map(|e| e.Text().ok()).map(|s| s.to_string()).filter(|s| !s.is_empty()).collect();
    o.title = tx.first().cloned().unwrap_or_default();
    o.body = tx.get(1..).unwrap_or_default().join(" ");
    unsafe {
        use windows::Win32::Foundation::*;
        use windows::Win32::System::Time::*;
        let f = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        if FileTimeToSystemTime(&f, &mut u).is_ok() && SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_ok() { o.time = format!("{}:{:02}", l.wHour, l.wMinute) }
    }
    Ok((t, o))
}
