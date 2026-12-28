//! Full-screen game detection and Start-menu focus handoff rules.
use std::time::{Duration, Instant};

/// Inputs for deciding whether Smooth should stay stepped aside for a full-screen game.
#[derive(Clone, Copy, Debug, Default)]
pub struct GameState {
    pub enabled: bool,
    pub was_game: bool,
    pub covered: bool,
    pub front_is_game: bool,
    pub front_is_shell_overlay: bool,
    /// Smooth just minimized a game to open Start or the switcher; do not re-enter game mode
    /// while the game finishes tearing down full-screen asynchronously.
    pub waking_panel: bool,
}

/// Whether Smooth should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Smooth's bar and Start menu underneath it.
pub fn step_aside(s: GameState) -> bool {
    s.enabled && !s.waking_panel && (s.covered && s.front_is_game || s.was_game && s.front_is_shell_overlay)
}

/// Whether opening Start should minimize the foreground window so the game does not keep
/// full-screen ownership, confine the pointer, or bounce focus back and close Start.
pub fn should_minimize_on_start(in_game_mode: bool, front_is_fullscreen: bool, front_is_known_game: bool, d3d_fullscreen: bool, cursor_confined: bool, front_is_own_or_shell: bool) -> bool {
    if front_is_own_or_shell {
        return false;
    }
    in_game_mode || front_is_fullscreen && (front_is_known_game || d3d_fullscreen || cursor_confined)
}

/// What to do when Smooth's panel window loses focus while Start is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deactivate {
    Close,
    Refocus,
}

/// Guards an open Start menu while a full-screen game finishes minimizing asynchronously.
/// Minimizing a D3D / full-screen game often causes Windows to bounce focus briefly to the
/// desktop, Explorer, or the window behind the game, which would otherwise dismiss Start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameWake {
    until: Option<Instant>,
    game: isize,
}

impl GameWake {
    pub const GRACE: Duration = Duration::from_millis(700);
    const STEP: Duration = Duration::from_millis(140);

    pub fn start(&mut self, game: isize, now: Instant) {
        self.until = Some(now + Self::GRACE);
        self.game = game;
    }

    pub fn clear(&mut self) {
        self.until = None;
        self.game = 0;
    }

    pub fn active(&self, now: Instant) -> bool {
        self.until.is_some_and(|t| now < t)
    }

    pub fn game(&self) -> isize {
        self.game
    }

    /// Decides whether a deactivation event should dismiss Start or be absorbed as a transient
    /// focus bounce while the game finishes minimizing.
    pub fn on_deactivate(&mut self, now: Instant, clicked_by_user: bool) -> Deactivate {
        if !self.active(now) || clicked_by_user {
            self.clear();
            Deactivate::Close
        } else {
            Deactivate::Refocus
        }
    }

    /// Next finite check interval (in ms) within the grace window, or `None` once finished.
    pub fn next_check(&mut self, now: Instant) -> Option<u64> {
        let end = self.until?;
        if now >= end {
            self.clear();
            return None;
        }
        let left = end.saturating_duration_since(now);
        Some(left.min(Self::STEP).as_millis().max(1) as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        let base = GameState { enabled: true, ..Default::default() };
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside(GameState { covered: true, front_is_game: true, ..base }));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside(GameState { was_game: true, covered: true, front_is_shell_overlay: true, ..base }));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside(GameState { was_game: true, front_is_shell_overlay: true, ..base }));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside(GameState { was_game: true, ..base }));
        assert!(!step_aside(GameState { was_game: true, covered: true, ..base }));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside(GameState { front_is_shell_overlay: true, ..base }));
        assert!(!step_aside(GameState { covered: true, front_is_shell_overlay: true, ..base }));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside(GameState { enabled: false, was_game: true, covered: true, front_is_game: true, ..base }));
        assert!(!step_aside(GameState { enabled: false, was_game: true, front_is_shell_overlay: true, ..base }));
    }

    #[test]
    fn waking_start_prevents_game_mode_from_immediately_closing_start() {
        // While a fullscreen game is still tearing down asynchronously after Win was pressed,
        // look_around() must not flip back into game mode and close the freshly opened Start menu.
        assert!(!step_aside(GameState { enabled: true, was_game: false, covered: true, front_is_game: true, front_is_shell_overlay: false, waking_panel: true }));
        assert!(!step_aside(GameState { enabled: true, was_game: true, covered: true, front_is_game: true, front_is_shell_overlay: false, waking_panel: true }));
    }

    #[test]
    fn minimizes_fullscreen_games_on_start_but_leaves_videos_and_normal_windows_alone() {
        // Known fullscreen game (borderless or exclusive).
        assert!(should_minimize_on_start(false, true, true, false, false, false));
        // Exclusive D3D fullscreen game.
        assert!(should_minimize_on_start(false, true, false, true, false, false));
        // Unlisted borderless game that confines the cursor.
        assert!(should_minimize_on_start(false, true, false, false, true, false));
        // Already in game mode.
        assert!(should_minimize_on_start(true, false, false, false, false, false));
        // Fullscreen browser video (not a game, not D3D fullscreen, cursor not confined).
        assert!(!should_minimize_on_start(false, true, false, false, false, false));
        // Regular desktop window.
        assert!(!should_minimize_on_start(false, false, false, false, false, false));
        // Own window or desktop shell must never be minimized.
        assert!(!should_minimize_on_start(true, true, true, true, true, true));
    }

    #[test]
    fn game_wake_absorbs_minimize_focus_bounce_but_respects_user_clicks_and_expires() {
        let t0 = Instant::now();
        let mut wake = GameWake::default();
        assert_eq!(wake.on_deactivate(t0, false), Deactivate::Close);

        wake.start(42, t0);
        assert!(wake.active(t0));
        assert_eq!(wake.game(), 42);
        // Automatic Windows focus bounce while the game minimizes does not dismiss Start.
        assert_eq!(wake.on_deactivate(t0 + Duration::from_millis(80), false), Deactivate::Refocus);
        assert!(wake.active(t0 + Duration::from_millis(80)));
        assert_eq!(wake.next_check(t0 + Duration::from_millis(120)), Some(140));
        // Once the grace period passes, next_check stops (zero idle polling) and deactivation closes Start.
        let after = t0 + GameWake::GRACE + Duration::from_millis(1);
        assert_eq!(wake.next_check(after), None);
        assert!(!wake.active(after));
        assert_eq!(wake.on_deactivate(after, false), Deactivate::Close);

        // An intentional click outside Start during the grace window still closes Start immediately.
        wake.start(99, t0);
        assert_eq!(wake.on_deactivate(t0 + Duration::from_millis(100), true), Deactivate::Close);
        assert!(!wake.active(t0 + Duration::from_millis(100)));
    }
}
