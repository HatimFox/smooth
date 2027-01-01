//! Lightweight per-monitor click-through software dimming overlay (Twinkle Tray style).
//!
//! Used automatically for monitors that lack safe hardware/HDR brightness control
//! (such as Samsung Odyssey models whose DDC/CI firmware powers off on VCP `0x10`).
//! Windows are completely hidden (`SW_HIDE`) at 100% brightness for zero runtime overhead.
use std::collections::HashMap;
use std::sync::OnceLock;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Minimum visible brightness floor (10%) so a user can never dim a screen completely black.
pub const MIN_LEVEL: f32 = 0.10;
/// Maximum alpha opacity (`220/255 ≈ 86%`) at [`MIN_LEVEL`].
const MAX_ALPHA: f32 = 220.0;

/// Converts a normalized brightness level (`0.0..=1.0`) into the black overlay alpha byte (`0..=220`).
/// Levels `>= 0.995` return `0` so the overlay window stays completely hidden.
pub fn alpha_for_level(level: f32) -> u8 {
    if level >= 0.995 {
        return 0;
    }
    let clamped = level.clamp(MIN_LEVEL, 1.0);
    let dim = (1.0 - clamped) / (1.0 - MIN_LEVEL);
    (dim * MAX_ALPHA).round().clamp(1.0, MAX_ALPHA) as u8
}

fn ensure_class() -> Option<HINSTANCE> {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    let hinst: HINSTANCE = unsafe { GetModuleHandleW(None).ok()?.into() };
    let ok = *REGISTERED.get_or_init(|| unsafe {
        let wc = WNDCLASSW { lpfnWndProc: Some(wnd_proc), hInstance: hinst, lpszClassName: w!("SmoothDimmer"), hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() };
        RegisterClassW(&wc) != 0
    });
    ok.then_some(hinst)
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

struct DimmerWin {
    hwnd: isize,
    bounds: (i32, i32, i32, i32),
    alpha: u8,
    shown: bool,
}

impl Drop for DimmerWin {
    fn drop(&mut self) {
        if self.hwnd != 0 {
            unsafe {
                let _ = DestroyWindow(HWND(self.hwnd as _));
            }
        }
    }
}

/// Monitor bounds and target brightness (`0.0..=1.0`) for a software-dimming overlay.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub monitor: isize,
    pub bounds: (i32, i32, i32, i32),
    pub level: f32,
}

/// Manages one click-through, non-activating black overlay per software-dimmed monitor.
#[derive(Default)]
pub struct Dimmers {
    wins: HashMap<isize, DimmerWin>,
}

impl Dimmers {
    /// Creates an empty dimmer manager.
    pub fn new() -> Self {
        Self { wins: HashMap::new() }
    }

    /// Synchronizes dimmer overlays with `active`.
    /// Monitors removed from `active` have their overlays destroyed; monitors at 100% are hidden.
    pub fn sync(&mut self, active: &[Target]) {
        self.wins.retain(|id, _| active.iter().any(|t| t.monitor == *id));
        for t in active {
            self.set(t.monitor, t.bounds, t.level);
        }
    }

    /// Updates (or hides) the overlay window for `monitor_id`.
    pub fn set(&mut self, monitor_id: isize, bounds: (i32, i32, i32, i32), level: f32) {
        let alpha = alpha_for_level(level);
        if alpha == 0 {
            if let Some(w) = self.wins.get_mut(&monitor_id) {
                if w.shown {
                    unsafe {
                        let _ = ShowWindow(HWND(w.hwnd as _), SW_HIDE);
                    }
                    w.shown = false;
                }
                w.alpha = 0;
            }
            return;
        }
        let win = match self.wins.get_mut(&monitor_id) {
            Some(w) => w,
            None => {
                let Some(hinst) = ensure_class() else { return };
                let (x, y, w, h) = bounds;
                let hwnd = unsafe {
                    CreateWindowExW(
                        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                        w!("SmoothDimmer"),
                        w!(""),
                        WS_POPUP,
                        x,
                        y,
                        w.max(1),
                        h.max(1),
                        None,
                        None,
                        Some(hinst),
                        None,
                    )
                };
                let Ok(hwnd) = hwnd else { return };
                // Exclude from screen capture / screenshots so saved images keep full brightness.
                let _ = crate::win_capture_exclude(hwnd.0 as isize);
                self.wins.insert(monitor_id, DimmerWin { hwnd: hwnd.0 as isize, bounds, alpha: 0, shown: false });
                self.wins.get_mut(&monitor_id).unwrap()
            }
        };
        let hwnd = HWND(win.hwnd as _);
        if win.bounds != bounds {
            let (x, y, w, h) = bounds;
            unsafe {
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w.max(1), h.max(1), SWP_NOACTIVATE);
            }
            win.bounds = bounds;
        }
        if win.alpha != alpha {
            unsafe {
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
            }
            win.alpha = alpha;
        }
        if !win.shown {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            win.shown = true;
        }
    }

    /// Re-asserts topmost Z-order for any currently visible dimming overlays.
    pub fn raise_all(&self) {
        for w in self.wins.values() {
            if w.shown {
                unsafe {
                    let _ = SetWindowPos(HWND(w.hwnd as _), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    }

    /// Returns `true` when at least one dimmer overlay is actively shown.
    pub fn any_shown(&self) -> bool {
        self.wins.values().any(|w| w.shown)
    }

    /// Destroys all overlay windows immediately.
    pub fn clear(&mut self) {
        self.wins.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_curve_hides_at_full_and_clamps_safely() {
        assert_eq!(alpha_for_level(1.0), 0);
        assert_eq!(alpha_for_level(0.996), 0);
        assert_eq!(alpha_for_level(0.10), 220);
        assert_eq!(alpha_for_level(0.0), 220);
        assert_eq!(alpha_for_level(-1.0), 220);
        let mid = alpha_for_level(0.55);
        assert!((105..=115).contains(&mid), "mid alpha = {mid}");
        assert!(alpha_for_level(0.20) > alpha_for_level(0.80));
        assert!(alpha_for_level(0.98) > 0);
    }
}
