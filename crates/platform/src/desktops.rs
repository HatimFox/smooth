//! Windows virtual desktops: listing, watching, switching, creating and closing.
use crate::Post;
use smooth_core::desktops::{parse_guid, parse_ids, switch_plan};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;

const ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\VirtualDesktops";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Desktop {
    /// GUID formatted as `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`.
    pub id: String,
    /// Custom name set by the user in Windows, or empty for the default `Desktop N`.
    pub name: String,
    /// Optional per-desktop wallpaper path.
    pub wallpaper: String,
    pub active: bool,
}

/// Current virtual desktops in Windows order. Always returns at least one desktop.
pub fn list() -> Vec<Desktop> {
    let ids = crate::util::reg_bytes(HKEY_CURRENT_USER, ROOT, "VirtualDesktopIDs").map(|b| parse_ids(&b)).unwrap_or_default();
    let current = crate::util::reg_bytes(HKEY_CURRENT_USER, ROOT, "CurrentVirtualDesktop").and_then(|b| parse_guid(&b));
    let mut all = ids;
    if all.is_empty() {
        all.push(current.clone().unwrap_or_default());
    }
    let active_idx = current.as_ref().and_then(|c| all.iter().position(|id| id == c)).unwrap_or(0);
    all.into_iter()
        .enumerate()
        .map(|(i, id)| {
            let sub = format!("{ROOT}\\Desktops\\{id}");
            let name = if id.is_empty() { String::new() } else { crate::util::reg_text(HKEY_CURRENT_USER, &sub, "Name").unwrap_or_default().trim().to_string() };
            let wallpaper = if id.is_empty() { String::new() } else { crate::util::reg_text(HKEY_CURRENT_USER, &sub, "Wallpaper").unwrap_or_default().trim().to_string() };
            Desktop { id, name, wallpaper, active: i == active_idx }
        })
        .collect()
}

/// Reports the virtual desktop list now and on every change — sleeps in between.
pub fn watch(post: Post<Vec<Desktop>>) {
    crate::util::thread("desktops", move || unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(ROOT), None, KEY_NOTIFY | KEY_READ, &mut k).is_err() {
            post(list());
            return;
        }
        let Ok(e) = CreateEventW(None, false, false, None) else {
            let _ = RegCloseKey(k);
            return;
        };
        let mut last = Vec::new();
        loop {
            if RegNotifyChangeKeyValue(k, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, Some(e), true).is_err() {
                break;
            }
            let now = list();
            if now != last {
                last = now.clone();
                post(now);
            }
            if WaitForSingleObject(e, INFINITE) == WAIT_FAILED {
                break;
            }
        }
        let _ = CloseHandle(e);
        let _ = RegCloseKey(k);
    });
}

/// Switch from `from` index to `to` index using Windows' native virtual desktop hotkeys.
pub fn switch(from: usize, to: usize) {
    let Some((right, steps)) = switch_plan(from, to) else { return };
    crate::util::thread("desktop-switch", move || {
        for i in 0..steps {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(65));
            }
            crate::keys::desktop_step(right);
        }
    });
}

/// Switch by one desktop left or right.
pub fn step(right: bool) {
    crate::util::thread("desktop-step", move || crate::keys::desktop_step(right));
}

/// Create a new virtual desktop and switch to it.
pub fn create() {
    crate::util::thread("desktop-new", crate::keys::desktop_new);
}

/// Close the virtual desktop at `target` (switching to it first when needed).
pub fn close(current: usize, target: usize) {
    crate::util::thread("desktop-close", move || {
        if let Some((right, steps)) = switch_plan(current, target) {
            for i in 0..steps {
                if i > 0 {
                    std::thread::sleep(std::time::Duration::from_millis(65));
                }
                crate::keys::desktop_step(right);
            }
            std::thread::sleep(std::time::Duration::from_millis(140));
        }
        crate::keys::desktop_close();
    });
}

/// Open Windows' native Task View (`Win+Tab`).
pub fn task_view() {
    crate::util::thread("task-view", crate::keys::task_view);
}
