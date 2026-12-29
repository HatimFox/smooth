//! The bubble Windows shows when the volume or laptop brightness changes. Volume keys are intercepted before Windows,
//! while touchpad gestures, headset buttons, and laptop Fn brightness keys reach Windows directly and trigger its bubble.
use std::time::{Duration, Instant};

/// Windows uses the same window for the volume, brightness, and more. It is ours when one of them changed at the same time.
const TOGETHER: Duration = Duration::from_millis(400);
/// A gesture or key repeat goes on for a while, and at its end (0% or 100%) nothing changes any more.
const GOES_ON: Duration = Duration::from_millis(1500);

/// Which system bubble Smooth's pill is replacing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Volume,
    Brightness,
}

/// Which of the two comes first is up to chance, so both are remembered.
#[derive(Debug, Default)]
pub struct Bubble {
    volume: Option<Instant>,
    brightness: Option<Instant>,
    window: Option<Instant>,
    /// Which bubble the pill last took over, and when.
    taken: Option<(Kind, Instant)>,
}
impl Bubble {
    /// The volume has changed. `true` when the pill should say so, and not Windows.
    pub fn volume(&mut self, now: Instant) -> bool {
        self.volume = Some(now);
        self.take_kind(Kind::Volume, now)
    }
    /// The laptop panel brightness has changed. `true` when the pill should say so, and not Windows.
    pub fn brightness(&mut self, now: Instant) -> bool {
        self.brightness = Some(now);
        self.take_kind(Kind::Brightness, now)
    }
    /// Windows has shown its window. Returns which pill should replace it, if any.
    pub fn window(&mut self, now: Instant) -> Option<Kind> {
        self.window = Some(now);
        let within = |t: Option<Instant>, d| t.is_some_and(|t| now.saturating_duration_since(t) <= d);
        let kind = if within(self.volume, TOGETHER) {
            Some(Kind::Volume)
        } else if within(self.brightness, TOGETHER) {
            Some(Kind::Brightness)
        } else {
            self.taken.filter(|(_, t)| now.saturating_duration_since(*t) <= GOES_ON).map(|(k, _)| k)
        };
        if let Some(k) = kind {
            self.taken = Some((k, now));
        }
        kind
    }
    fn take_kind(&mut self, kind: Kind, now: Instant) -> bool {
        let within = |t: Option<Instant>, d| t.is_some_and(|t| now.saturating_duration_since(t) <= d);
        let continuing = self.taken.is_some_and(|(k, t)| k == kind && now.saturating_duration_since(t) <= GOES_ON);
        let ours = within(self.window, TOGETHER) || continuing;
        if ours {
            self.taken = Some((kind, now));
        }
        ours
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn whichever_comes_first() {
        let t = Instant::now();
        let mut b = Bubble::default();
        assert!(!b.volume(t) && b.window(at(t, 40)) == Some(Kind::Volume));
        let mut b = Bubble::default();
        assert!(b.window(t).is_none() && b.volume(at(t, 40)));
    }
    /// A program that sets the volume by itself has no bubble, and unrelated Explorer bubbles have no volume or brightness change.
    #[test]
    fn one_without_the_other() {
        let t = Instant::now();
        let mut b = Bubble::default();
        assert!(!b.volume(t) && !b.volume(at(t, 100)));
        assert!(!b.brightness(at(t, 200)) && !b.brightness(at(t, 300)));
        assert!(b.window(at(t, 2000)).is_none() && b.window(at(t, 2100)).is_none());
    }
    #[test]
    fn a_gesture_that_goes_on() {
        let t = Instant::now();
        let mut b = Bubble::default();
        assert!(b.window(t).is_none());
        // Windows shows its window once, and the volume changes many times.
        assert!((0..20).all(|i| b.volume(at(t, 20 + i * 300))));
        // As loud as it gets: only the window comes back.
        assert_eq!(b.window(at(t, 6500)), Some(Kind::Volume));
        assert!(b.window(at(t, 8500)).is_none(), "that is something else");
    }
    #[test]
    fn brightness_bubble_replaces_windows_osd() {
        let t = Instant::now();
        let mut b = Bubble::default();
        // Laptop Fn key shows Explorer's bubble, then panel query confirms brightness changed.
        assert!(b.window(t).is_none());
        assert!(b.brightness(at(t, 35)));
        // Further presses at 100% or 0% keep replacing the bubble even when level stops changing.
        assert_eq!(b.window(at(t, 500)), Some(Kind::Brightness));
        // After the gesture ends, unrelated Explorer bubbles are left alone.
        assert!(b.window(at(t, 2500)).is_none());
        // Reverse order: brightness read first, window notification arrives just after.
        let mut b = Bubble::default();
        assert!(!b.brightness(t));
        assert_eq!(b.window(at(t, 50)), Some(Kind::Brightness));
    }
}
