//! Pure rules for external drag-and-drop over the bar and its popovers.

/// What kind of spring-loaded target is being hovered during an external drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverKind {
    App { has_windows: bool, switching_previews: bool },
    Window,
    Desktops,
    Desktop,
    MoreApps,
    ShowDesktop,
}

/// What spring-loading an app icon does once its hover dwell finishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppOutcome {
    Launch,
    Activate(isize),
    Previews,
}

/// Whether Smooth accepts dropping dragged files or text at the current pointer target.
/// Only the pill, Home stash, and Phone island/panel accept drops; hovering over apps or previews spring-loads them instead.
pub fn accepts_drop(stash_enabled: bool, over_pill: bool, over_home: bool, over_phone: bool) -> bool {
    over_phone || (stash_enabled && (over_pill || over_home))
}

/// Whether hovering the pill with dragged data should open the Home stash softly.
pub fn opens_stash(stash_enabled: bool, over_pill: bool, own_drag: bool, panel_open: bool, soft_panel: bool, home_open: bool) -> bool {
    stash_enabled && over_pill && !own_drag && (!panel_open || soft_panel && !home_open)
}

/// How long the pointer must rest over a drag target before spring-loading triggers, in milliseconds.
pub fn dwell_ms(kind: HoverKind) -> u64 {
    match kind {
        HoverKind::App { has_windows: false, .. } => 650,
        HoverKind::App { switching_previews: true, .. } => 120,
        HoverKind::App { .. } => 300,
        HoverKind::Window => 250,
        HoverKind::Desktops | HoverKind::MoreApps => 250,
        HoverKind::Desktop => 300,
        HoverKind::ShowDesktop => 450,
    }
}

/// Decides whether hovering an app during a drag activates its only window, shows previews, or launches it.
pub fn app_outcome(windows: &[isize]) -> AppOutcome {
    match windows {
        [] => AppOutcome::Launch,
        [only] => AppOutcome::Activate(*only),
        _ => AppOutcome::Previews,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pill_home_and_phone_accept_drops() {
        // Hovering over app icons or previews must not accept a drop.
        assert!(!accepts_drop(true, false, false, false));
        assert!(accepts_drop(true, true, false, false));
        assert!(accepts_drop(true, false, true, false));
        assert!(!accepts_drop(false, true, true, false));
        // Phone accepts file drops even when Home stash is turned off.
        assert!(accepts_drop(false, false, false, true));
        assert!(accepts_drop(true, false, false, true));
    }

    #[test]
    fn pill_opens_stash_for_external_drags_including_from_soft_previews() {
        assert!(opens_stash(true, true, false, false, false, false));
        assert!(opens_stash(true, true, false, true, true, false));
        assert!(!opens_stash(true, true, false, true, true, true));
        assert!(!opens_stash(true, true, false, true, false, false));
        assert!(!opens_stash(true, true, true, false, false, false));
        assert!(!opens_stash(false, true, false, false, false, false));
    }

    #[test]
    fn spring_loading_picks_action_and_dwell_by_target() {
        assert_eq!(app_outcome(&[]), AppOutcome::Launch);
        assert_eq!(app_outcome(&[101]), AppOutcome::Activate(101));
        assert_eq!(app_outcome(&[101, 202]), AppOutcome::Previews);

        assert_eq!(dwell_ms(HoverKind::App { has_windows: true, switching_previews: false }), 300);
        assert_eq!(dwell_ms(HoverKind::App { has_windows: true, switching_previews: true }), 120);
        // Unopened pinned apps wait longer so brushing past them does not launch apps accidentally.
        assert!(dwell_ms(HoverKind::App { has_windows: false, switching_previews: false }) > dwell_ms(HoverKind::App { has_windows: true, switching_previews: false }));
        assert_eq!(dwell_ms(HoverKind::Window), 250);
        assert_eq!(dwell_ms(HoverKind::Desktops), 250);
        assert_eq!(dwell_ms(HoverKind::Desktop), 300);
        assert_eq!(dwell_ms(HoverKind::ShowDesktop), 450);
    }
}
