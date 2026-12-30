//! Keyboard input language codes and layout cycling.

/// Primary language subtag from a Windows locale name such as `en-US` or `ar-MA`, uppercased.
pub fn short_code(locale: &str) -> String {
    locale.split(['-', '_']).next().unwrap_or("").trim().to_ascii_uppercase()
}

/// Whether two Windows keyboard layout handles (`HKL`) refer to the same layout or primary language.
pub fn same_layout(a: isize, b: isize) -> bool {
    a != 0 && (a == b || (a as u16) == (b as u16))
}

/// The next layout after `current` in Windows order, or `None` when fewer than two layouts exist.
pub fn next_layout(all: &[isize], current: isize) -> Option<isize> {
    if all.len() < 2 {
        return None;
    }
    let pos = all.iter().position(|&h| h == current).or_else(|| all.iter().position(|&h| same_layout(h, current)));
    Some(all[pos.map_or(0, |i| (i + 1) % all.len())])
}

/// Where to read and apply keyboard layout changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    /// Window whose active keyboard layout is read and primarily updated.
    pub primary: isize,
    /// Optional secondary window to also notify with `WM_INPUTLANGCHANGEREQUEST`.
    pub also: Option<isize>,
    /// Whether to activate the layout for the Windows session via TSF (`TF_IPPMF_FORSESSION`).
    pub session: bool,
    /// Whether simulating `Win+Space` is allowed if `primary` ignores `WM_INPUTLANGCHANGEREQUEST`.
    pub fallback_key: bool,
}

/// Decides which window to inspect and how to switch the input language.
///
/// In Windows' default global input mode (`!per_window`), background windows do not update their
/// thread layout while inactive and desktop windows (`Progman`/`WorkerW`) ignore
/// `WM_INPUTLANGCHANGEREQUEST`. When one of our own windows is foreground (for example while
/// Quick settings or another panel is open), targeting our foreground window plus updating the
/// session profile ensures both the UI and the returning app reflect the switch immediately.
///
/// In per-window mode (`per_window`), an open panel with no focused text field targets the
/// previous non-desktop app window so switching changes that app's layout instead of the panel's.
pub fn resolve_target(fg: isize, fg_is_own: bool, before: Option<isize>, before_is_desktop: bool, per_window: bool, has_field: bool) -> Target {
    let before = before.filter(|&b| b != 0 && b != fg);
    if fg_is_own {
        if per_window && !has_field {
            if let Some(prev) = before.filter(|_| !before_is_desktop) {
                return Target { primary: prev, also: (fg != 0).then_some(fg), session: false, fallback_key: false };
            }
        }
        return Target { primary: fg, also: before, session: !per_window, fallback_key: false };
    }
    Target { primary: fg, also: None, session: false, fallback_key: true }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_uppercase_short_codes() {
        assert_eq!(short_code("en-US"), "EN");
        assert_eq!(short_code("ar-MA"), "AR");
        assert_eq!(short_code("zh_Hans_CN"), "ZH");
        assert_eq!(short_code(" fr "), "FR");
        assert_eq!(short_code(""), "");
    }

    #[test]
    fn cycles_layouts_with_langid_fallback() {
        assert_eq!(next_layout(&[], 0), None);
        assert_eq!(next_layout(&[0x0409_0409], 0x0409_0409), None);
        let layouts = [0x0409_0409, 0x0401_1801, 0x040C_040C];
        assert_eq!(next_layout(&layouts, 0x0409_0409), Some(0x0401_1801));
        assert_eq!(next_layout(&layouts, 0x0401_1801), Some(0x040C_040C));
        assert_eq!(next_layout(&layouts, 0x040C_040C), Some(0x0409_0409));
        // Falls back to matching the low 16-bit language identifier when the upper device bits differ.
        assert_eq!(next_layout(&layouts, 0xF001_1801), Some(0x040C_040C));
        assert!(!same_layout(0, 0));
        assert!(same_layout(0x0401_1801, 0xF001_1801));
    }

    #[test]
    fn resolves_target_for_global_and_per_window_modes() {
        // Global mode with Quick Settings open over Desktop or an app: target our foreground window + session TSF + notify previous window.
        assert_eq!(resolve_target(10, true, Some(20), true, false, false), Target { primary: 10, also: Some(20), session: true, fallback_key: false });
        assert_eq!(resolve_target(10, true, Some(30), false, false, false), Target { primary: 10, also: Some(30), session: true, fallback_key: false });
        assert_eq!(resolve_target(10, true, None, false, false, true), Target { primary: 10, also: None, session: true, fallback_key: false });

        // Another window is foreground (no panel open, or Settings open in background): target it with Win+Space fallback enabled.
        assert_eq!(resolve_target(30, false, Some(20), false, false, false), Target { primary: 30, also: None, session: false, fallback_key: true });
        assert_eq!(resolve_target(30, false, None, false, true, false), Target { primary: 30, also: None, session: false, fallback_key: true });

        // Per-window mode with Quick Settings open over a real app: target the previous app and notify our window.
        assert_eq!(resolve_target(10, true, Some(30), false, true, false), Target { primary: 30, also: Some(10), session: false, fallback_key: false });
        // Per-window mode over Desktop or while typing in a Smooth text field: target our own foreground window.
        assert_eq!(resolve_target(10, true, Some(20), true, true, false), Target { primary: 10, also: Some(20), session: false, fallback_key: false });
        assert_eq!(resolve_target(10, true, Some(30), false, true, true), Target { primary: 10, also: Some(30), session: false, fallback_key: false });
    }
}
