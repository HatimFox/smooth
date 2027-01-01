//! Pure state machine, eye-gaze kinematics, blinking, poke escalation, drag/shake physics, and weather reactions for the taskbar AI Companion.
use crate::feeds::{Sky, Weather};
use crate::{rect, Rect};

/// Live weather condition that drives occasional animated companion reactions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherMood {
    Storm,
    Snow,
    Rain,
    Windy,
    Cold,
    Hot,
    Fog,
    Pleasant,
}

/// Emotional / visual expression of the companion's vector eyes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Calm,
    Happy,
    Curious,
    Music,
    Focus,
    Sleepy,
    Drowsy,
    Wink,
    Surprised,
    Annoyed,
    Angry,
    Held,
    Dizzy,
    Thinking,
    Speaking,
    Giggle,
    Scan,
    Yawn,
    NodOff,
    Celebrate,
    Nervous,
    Sad,
    Weather(WeatherMood),
}

/// Vector sticker that floats briefly above the companion island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sticker {
    Heart,
    Sparkle,
    Party,
    Music,
    Sleep,
    Focus,
    Idea,
    Alert,
    Angry,
    Dizzy,
    Thinking,
    Cold,
    Hot,
    Rain,
    Snow,
    Wind,
    Storm,
    Fog,
    Sun,
    Moon,
}

/// Autonomous micro-behaviour chosen on a low-frequency tick while the user is active.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pulse {
    Blink,
    DoubleBlink,
    GlanceCursor,
    LookAround(f32, f32),
    WarmSmile(bool),
    PlayfulWink,
    CuriousTilt(f32),
    Giggle,
    ScanAround,
    DrowsyMoment,
    Yawn,
    NodOff,
    SurprisedGlance(f32),
    SparkIdea,
    Weather,
    Doze,
}

/// Classifies live weather into the most expressive companion reaction.
pub fn classify_weather(w: &Weather) -> WeatherMood {
    match w.sky {
        Sky::Storm => WeatherMood::Storm,
        Sky::Snow => WeatherMood::Snow,
        Sky::Rain => WeatherMood::Rain,
        _ if w.wind >= 30.0 => WeatherMood::Windy,
        _ if w.feels <= 11.0 || w.temp <= 11.0 => WeatherMood::Cold,
        _ if w.feels >= 29.0 || w.temp >= 30.0 => WeatherMood::Hot,
        Sky::Fog => WeatherMood::Fog,
        _ => WeatherMood::Pleasant,
    }
}

/// Only reacts to an automatic weather update when the condition genuinely changed from a previously
/// known state — never on the initial weather fetch right after Smooth starts.
pub fn should_react_weather_change(prev: Option<WeatherMood>, next: WeatherMood) -> bool {
    prev.is_some_and(|p| p != next)
}

/// Maps a weather condition (plus daytime flag) to its floating vector sticker.
pub fn weather_sticker(kind: WeatherMood, day: bool) -> Sticker {
    match kind {
        WeatherMood::Storm => Sticker::Storm,
        WeatherMood::Snow => Sticker::Snow,
        WeatherMood::Rain => Sticker::Rain,
        WeatherMood::Windy => Sticker::Wind,
        WeatherMood::Cold => Sticker::Cold,
        WeatherMood::Hot => Sticker::Hot,
        WeatherMood::Fog => Sticker::Fog,
        WeatherMood::Pleasant if day => Sticker::Sun,
        WeatherMood::Pleasant => Sticker::Moon,
    }
}

/// Instantaneous eye pose during a rhythmic music dance frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DancePose {
    /// Shared horizontal sway offset in logical pixels.
    pub dx: f32,
    /// Vertical offset for the left eye in logical pixels.
    pub left_dy: f32,
    /// Vertical offset for the right eye in logical pixels.
    pub right_dy: f32,
    /// Harmonious head-bob tilt angle in degrees.
    pub tilt_deg: f32,
    /// Relative vertical height scale for the left eye.
    pub left_scale: f32,
    /// Relative vertical height scale for the right eye.
    pub right_scale: f32,
    /// Brief smiling beat-accent flash on downbeats.
    pub happy_beat: bool,
}

/// Idle threshold (2 minutes) after which the companion dozes off so zero timers run while away.
pub const IDLE_SLEEP_MS: u64 = 120_000;

/// Shorter late-night idle threshold (45 seconds) so the companion nods off sooner after 11 PM when idle.
pub const LATE_NIGHT_IDLE_SLEEP_MS: u64 = 45_000;

/// Recent mouse or keyboard activity threshold (5 seconds) that automatically wakes a sleeping companion.
pub const WAKE_ACTIVITY_MS: u64 = 5_000;

/// Cooldown after which repeated pokes reset back to a calm greeting.
pub const POKE_COOLDOWN_MS: u64 = 4_500;

/// Minimum autonomous pulses (~5 minutes) between unprompted weather reactions so the companion stays calm.
pub const WEATHER_COOLDOWN_PULSES: u8 = 48;

/// Cooldown after a notification alert glance so rapid chat bursts do not spam the yellow `!` sticker.
pub const ALERT_COOLDOWN_MS: u64 = 8_000;

/// Cooldown between ambient action reactions so rapid UI clicks never spam animations.
pub const ACTION_COOLDOWN_MS: u64 = 3_500;

/// Category of an operation performed by the user or by the Companion agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionKind {
    /// Opening or launching an app or tool.
    Launch,
    /// Closing/ending an app, window, or clearing items.
    Close,
    /// Creating or capturing something (screenshot, OCR, colour pick, new desktop, to-do, pin).
    Create,
    /// Changing a system or taskbar setting (theme, wallpaper, desktop switch, Wi-Fi, Night Light, undo).
    System,
    /// Starting a focus session or timer.
    Focus,
    /// Finishing a command executed directly by the Companion agent.
    AgentTask,
}

/// Quiet stretch after which the next notification always catches the companion's attention.
pub const ALERT_QUIET_MS: u64 = 45_000;

/// Minimum cooldown (28 seconds) between music dances so skipping quickly through songs never spams dancing.
pub const MUSIC_DANCE_COOLDOWN_MS: u64 = 28_000;

/// Returns `true` when an active media session looks like real music playback rather than a
/// messaging voice note, call audio, or short untagged clip (e.g. WhatsApp, Telegram, Discord).
pub fn is_music_track(app: &str, title: &str, artist: &str, duration_s: f64, can_skip: bool) -> bool {
    let app_l = app.to_ascii_lowercase();
    const NON_MUSIC_APPS: &[&str] = &[
        "whatsapp",
        "telegram",
        "discord",
        "messenger",
        "facebook.317180b0bb486",
        "signal",
        "slack",
        "msteams",
        "microsoftteams",
        "teams.exe",
        "zoom",
        "skype",
        "viber",
        "wechat",
        "yourphone",
        "phonelink",
        "soundrecorder",
        "voicerecorder",
    ];
    if NON_MUSIC_APPS.iter().any(|k| app_l.contains(k)) {
        return false;
    }

    let title_t = title.trim();
    let artist_t = artist.trim();
    if title_t.is_empty() && artist_t.is_empty() {
        return false;
    }

    let title_l = title_t.to_lowercase();
    let artist_l = artist_t.to_lowercase();
    const VOICE_MARKERS: &[&str] = &["whatsapp", "voice message", "voice note", "audio message", "message vocal", "رسالة صوتية", "مقطع صوتي", "ptt-", "aud-20"];
    if VOICE_MARKERS.iter().any(|k| title_l.contains(k) || artist_l.contains(k)) {
        return false;
    }

    const BROWSERS: &[&str] = &["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc", "zen", "webview"];
    let is_browser = BROWSERS.iter().any(|b| app_l.contains(b));
    if is_browser && (artist_t.is_empty() || artist_l.contains('.')) {
        const WEB_CHAT: &[&str] = &["telegram", "messenger", "discord", "slack", "microsoft teams", "google meet"];
        if WEB_CHAT.iter().any(|k| title_l.contains(k) || artist_l.contains(k)) {
            return false;
        }
    }

    // Short untagged audio clips (e.g. browser voice notes or UI sound clips) are not music.
    !(duration_s > 0.0 && duration_s < 30.0 && artist_t.is_empty() && !can_skip)
}

/// Computes the normalized `(gx, gy)` gaze toward a notification pill relative to the companion.
pub fn notification_gaze(companion_cx: f32, target_cx: f32, pill_above: bool) -> (f32, f32) {
    let dx = target_cx - companion_cx;
    let gx = if dx.abs() < 4.0 {
        0.0
    } else if dx < 0.0 {
        -1.0
    } else {
        1.0
    };
    let gy = if gx == 0.0 {
        if pill_above {
            -0.22
        } else {
            0.22
        }
    } else if pill_above {
        -0.16
    } else {
        0.16
    };
    (gx, gy)
}

/// Computes a full 2D alert gaze `[-1.0, 1.0]` from the companion centre toward a notification
/// target (corner card or pill), so floating companions look up, down, left, right, or diagonally.
pub fn notification_gaze_2d(companion_cx: f32, companion_cy: f32, target_cx: f32, target_cy: f32) -> (f32, f32) {
    let dx = target_cx - companion_cx;
    let dy = target_cy - companion_cy;
    let dist = dx.hypot(dy);
    if dist < 4.0 {
        return (0.0, -0.22);
    }
    let strength = (dist / (dist + 40.0)).max(0.75);
    ((dx / dist * strength).clamp(-1.0, 1.0), (dy / dist * strength).clamp(-1.0, 1.0))
}

/// Computes the clamped logical rectangle for the floating companion pill on a screen of size `screen_w` × `screen_h`.
/// Negative `saved_x`/`saved_y` selects a default spot near the bottom-right corner above the taskbar.
pub fn floating_pill_rect(screen_w: f32, screen_h: f32, pill_w: f32, pill_h: f32, saved_x: f32, saved_y: f32, margin: f32) -> Rect {
    let max_x = (screen_w - pill_w - margin).max(margin);
    let max_y = (screen_h - pill_h - margin).max(margin);
    let (x, y) = if saved_x < 0.0 || saved_y < 0.0 {
        ((screen_w - pill_w - 28.0).clamp(margin, max_x), (screen_h - pill_h - 84.0).clamp(margin, max_y))
    } else {
        (saved_x.clamp(margin, max_x), saved_y.clamp(margin, max_y))
    };
    rect(x.round(), y.round(), pill_w, pill_h)
}

/// Returns `true` when a docked companion dragged to `off_edge_logical` (or onto another monitor)
/// should detach from the taskbar and become floating.
pub fn should_undock_from_bar(off_edge_logical: f32, strip_logical: f32, same_screen: bool) -> bool {
    !same_screen || off_edge_logical > strip_logical + 22.0
}

/// Returns `true` when a floating companion dropped at `(off_edge_logical, along_logical)` lies
/// on the taskbar strip and should dock back into the bar.
pub fn should_dock_on_bar(off_edge_logical: f32, strip_logical: f32, along_logical: f32, span: Option<(f32, f32)>, full_bar: bool) -> bool {
    if off_edge_logical > strip_logical + 6.0 {
        return false;
    }
    full_bar || span.is_some_and(|(lo, hi)| along_logical >= lo - 36.0 && along_logical <= hi + 36.0)
}

/// Computes the clamped logical rectangle for the floating companion chat window.
/// Uses `saved` when the user has dragged the chat window; otherwise anchors cleanly near `anchor`.
pub fn floating_panel_rect(screen_w: f32, screen_h: f32, panel_w: f32, panel_h: f32, anchor: Rect, saved: Option<(f32, f32)>, margin: f32) -> Rect {
    let w = panel_w.min((screen_w - margin * 2.0).max(1.0));
    let h = panel_h.min((screen_h - margin * 2.0).max(1.0));
    let max_x = (screen_w - w - margin).max(margin);
    let max_y = (screen_h - h - margin).max(margin);
    if let Some((px, py)) = saved {
        return rect(px.clamp(margin, max_x).round(), py.clamp(margin, max_y).round(), w, h);
    }
    let gap = 12.0;
    let x = (anchor.cx() - w / 2.0).clamp(margin, max_x);
    let above_y = anchor.y - h - gap;
    let below_y = anchor.bottom() + gap;
    let y = if above_y >= margin {
        above_y
    } else if below_y + h <= screen_h - margin {
        below_y
    } else {
        (anchor.cy() - h / 2.0).clamp(margin, max_y)
    };
    rect(x.round(), y.round(), w, h)
}

/// Places a floating reaction sticker above `anchor`, flipping smoothly below `anchor` when near the top edge.
pub fn sticker_rect(screen_w: f32, screen_h: f32, anchor: Rect, w: f32, h: f32, gap: f32, margin: f32) -> Rect {
    let max_x = (screen_w - w - margin).max(margin);
    let max_y = (screen_h - h - margin).max(margin);
    let x = (anchor.cx() - w / 2.0).clamp(margin, max_x);
    let above = anchor.y - h - gap;
    let y = if above >= margin { above } else { (anchor.bottom() + gap).clamp(margin, max_y) };
    rect(x.round(), y.round(), w, h)
}

/// Computes the clamped logical rectangle for the floating companion pill anchored beside `panel`.
/// Places the pill cleanly below `panel` when space allows, otherwise flips above `panel`.
pub fn pill_for_panel(screen_w: f32, screen_h: f32, pill_w: f32, pill_h: f32, panel: Rect, margin: f32) -> Rect {
    let max_x = (screen_w - pill_w - margin).max(margin);
    let max_y = (screen_h - pill_h - margin).max(margin);
    let gap = 12.0;
    let x = (panel.cx() - pill_w / 2.0).clamp(margin, max_x);
    let below_y = panel.bottom() + gap;
    let above_y = panel.y - pill_h - gap;
    let y = if below_y + pill_h <= screen_h - margin {
        below_y
    } else if above_y >= margin {
        above_y
    } else {
        (panel.cy() - pill_h / 2.0).clamp(margin, max_y)
    };
    rect(x.round(), y.round(), pill_w, pill_h)
}

/// Nudges a floating HUD coordinate `pos` by `delta` steps (in logical units), clamped inside screen margins.
pub fn nudge_position(pos: (f32, f32), delta: (i8, i8), step: f32, screen: (f32, f32), item: (f32, f32), margin: f32) -> (f32, f32) {
    let max_x = (screen.0 - item.0 - margin).max(margin);
    let max_y = (screen.1 - item.1 - margin).max(margin);
    let nx = (pos.0 + delta.0 as f32 * step).clamp(margin, max_x).round();
    let ny = (pos.1 + delta.1 as f32 * step).clamp(margin, max_y).round();
    (nx, ny)
}

/// Computes normalized eye gaze `[-1.0, 1.0]` from the companion centre toward the cursor.
pub fn gaze_towards(cursor_x: f32, cursor_y: f32, eye_cx: f32, eye_cy: f32) -> (f32, f32) {
    let dx = cursor_x - eye_cx;
    let dy = cursor_y - eye_cy;
    let dist = dx.hypot(dy);
    if dist < 1.0 {
        return (0.0, 0.0);
    }
    // Smooth asymptotic curve so nearby motion tracks sensitively and far edges never snap harshly.
    let strength = dist / (dist + 180.0);
    ((dx / dist * strength).clamp(-1.0, 1.0), (dy / dist * strength).clamp(-1.0, 1.0))
}

/// Steps current gaze toward `target`, snapping cleanly once close so animations terminate cleanly.
pub fn step_gaze(current: (f32, f32), target: (f32, f32), alpha: f32) -> (f32, f32) {
    let dx = target.0 - current.0;
    let dy = target.1 - current.1;
    if dx.hypot(dy) < 0.02 {
        return target;
    }
    (current.0 + dx * alpha, current.1 + dy * alpha)
}

/// Maps a blink step (`0` = open, `1..=4` = single blink, `5..=9` = double blink) to eyelid closure `0.0..=1.0`.
pub fn blink_closure(step: u8) -> f32 {
    match step {
        1 => 0.55,
        2 => 1.0,
        3 => 0.45,
        5 => 0.65,
        6 => 1.0,
        7 => 0.15,
        8 => 1.0,
        9 => 0.40,
        _ => 0.0,
    }
}

/// Runtime state of the taskbar companion (driven purely by events and finite timers).
#[derive(Clone, Debug, PartialEq)]
pub struct Companion {
    pub mood: Mood,
    pub sticker: Option<Sticker>,
    pub gaze: (f32, f32),
    pub target_gaze: (f32, f32),
    pub blink_step: u8,
    pub blink_double: bool,
    pub shiver_step: u8,
    pub dizzy_step: u8,
    pub dance_step: u8,
    pub weather_step: u8,
    pub weather_day: bool,
    pub think_step: u8,
    pub speak_step: u8,
    pub idle_anim_step: u8,
    pub late_night: bool,
    pub thinking: bool,
    pub asleep: bool,
    pub dragging: bool,
    pub poke_count: u8,
    last_poke_ms: u64,
    drag_energy: f32,
    last_drag_dir: i8,
    drag_reversals: u8,
    weather_cooldown: u8,
    last_pulse_kind: u8,
    has_alerted: bool,
    last_alert_ms: u64,
    has_danced: bool,
    last_dance_ms: u64,
    has_acted: bool,
    last_action_ms: u64,
    last_action_style: u8,
    cursor_watch_until_ms: u64,
    cursor_cooldown_until_ms: u64,
    wander_anchor: (f32, f32),
    wander_steps: u8,
    wander_next_shift: u8,
    seed: u32,
}

/// Decision returned by [`Companion::poll_cursor_watch`] for organic, intermittent mouse tracking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorWatch {
    /// Actively following the global cursor during a short attention burst.
    Follow,
    /// Attention burst just ended; relax gaze back toward center.
    Relax,
    /// Resting between bursts; ignore distant cursor movement.
    Ignore,
}

impl Default for Companion {
    fn default() -> Self {
        Self {
            mood: Mood::Calm,
            sticker: None,
            gaze: (0.0, 0.0),
            target_gaze: (0.0, 0.0),
            blink_step: 0,
            blink_double: false,
            shiver_step: 0,
            dizzy_step: 0,
            dance_step: 0,
            weather_step: 0,
            weather_day: true,
            think_step: 0,
            speak_step: 0,
            idle_anim_step: 0,
            late_night: false,
            thinking: false,
            asleep: false,
            dragging: false,
            poke_count: 0,
            last_poke_ms: 0,
            drag_energy: 0.0,
            last_drag_dir: 0,
            drag_reversals: 0,
            weather_cooldown: WEATHER_COOLDOWN_PULSES,
            last_pulse_kind: 0,
            has_alerted: false,
            last_alert_ms: 0,
            has_danced: false,
            last_dance_ms: 0,
            has_acted: false,
            last_action_ms: 0,
            last_action_style: 0,
            cursor_watch_until_ms: 0,
            cursor_cooldown_until_ms: 0,
            wander_anchor: (0.0, 0.0),
            wander_steps: 0,
            wander_next_shift: 0,
            seed: 0x5EED_CAFE,
        }
    }
}

impl Companion {
    fn next_rand(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.seed >> 16
    }

    /// Picks the awake resting baseline mood from live shell context.
    /// Eyes stay normal (`Calm`) at rest even after 11:00 PM — late-night tiredness shows up
    /// through slower pacing and frequent drowsy/yawn/nod-off reactions rather than permanent half-closed eyes.
    pub fn baseline_mood(music_playing: bool, focus_active: bool, _late_night: bool, reactions: bool) -> Mood {
        if !reactions {
            return Mood::Calm;
        }
        if focus_active {
            Mood::Focus
        } else if music_playing {
            Mood::Music
        } else {
            Mood::Calm
        }
    }

    /// Returns `true` while the companion is genuinely asleep and must not track the cursor or react.
    pub fn is_sleeping(&self) -> bool {
        self.asleep || self.mood == Mood::Sleepy
    }

    /// Wakes the companion cleanly from sleep into an awake mood with an opening blink.
    pub fn wake_up(&mut self, baseline: Mood) {
        if !self.is_sleeping() {
            return;
        }
        self.asleep = false;
        self.mood = if baseline == Mood::Sleepy { Mood::Calm } else { baseline };
        self.sticker = None;
        self.target_gaze = (0.0, 0.0);
        self.gaze = (0.0, 0.0);
        self.start_blink(false);
    }

    /// Wakes a sleeping companion automatically when recent mouse or keyboard activity is detected anywhere on the PC.
    /// Returns `true` only on the transition from asleep to awake.
    pub fn wake_on_activity(&mut self, idle_ms: u64, baseline: Mood) -> bool {
        if !self.is_sleeping() || idle_ms >= WAKE_ACTIVITY_MS {
            return false;
        }
        self.wake_up(baseline);
        true
    }

    /// Whether the companion is sleeping or in a strong interactive state that passive pulses should not overwrite.
    pub fn is_busy(&self) -> bool {
        self.is_sleeping()
            || self.dragging
            || self.thinking
            || self.dance_step > 0
            || self.weather_step > 0
            || self.speak_step > 0
            || self.idle_anim_step > 0
            || self.sticker == Some(Sticker::Alert)
            || matches!(
                self.mood,
                Mood::Annoyed
                    | Mood::Angry
                    | Mood::Held
                    | Mood::Dizzy
                    | Mood::Thinking
                    | Mood::Speaking
                    | Mood::Giggle
                    | Mood::Scan
                    | Mood::Yawn
                    | Mood::NodOff
                    | Mood::Celebrate
                    | Mood::Nervous
                    | Mood::Sad
                    | Mood::Weather(_)
            )
    }

    /// Organic delay until the next low-frequency autonomous behaviour tick:
    /// lively (2.4s–4.8s) during the day, calmer (6.2s–11.2s) late at night.
    pub fn next_interval_ms(&mut self) -> u64 {
        if self.late_night {
            6200 + (self.next_rand() as u64 % 5000)
        } else {
            2400 + (self.next_rand() as u64 % 2400)
        }
    }

    /// Chooses an autonomous micro-behaviour; stays asleep (`Doze`) while sleeping or once the user is idle so timers stop.
    pub fn decide_pulse(&mut self, idle_ms: u64, follow_mouse: bool, reactions: bool, has_weather: bool) -> Pulse {
        let sleep_threshold = if self.late_night { LATE_NIGHT_IDLE_SLEEP_MS } else { IDLE_SLEEP_MS };
        if self.is_sleeping() || idle_ms >= sleep_threshold {
            self.asleep = true;
            self.mood = Mood::Sleepy;
            self.sticker = None;
            self.target_gaze = (0.0, 0.0);
            self.gaze = (0.0, 0.0);
            return Pulse::Doze;
        }
        self.asleep = false;
        if self.weather_cooldown > 0 {
            self.weather_cooldown -= 1;
        }
        // Stay calm and non-distracting while a Focus / Pomodoro session is running.
        if self.mood == Mood::Focus {
            let roll = self.next_rand() % 100;
            return if roll < 46 {
                Pulse::Blink
            } else if roll < 60 {
                Pulse::DoubleBlink
            } else if roll < 72 && follow_mouse {
                Pulse::GlanceCursor
            } else {
                let (gx, gy) = self.pick_wander_gaze();
                Pulse::LookAround(gx, gy)
            };
        }
        let roll = self.next_rand() % 100;
        if has_weather && reactions && self.weather_cooldown == 0 && roll < 7 {
            self.weather_cooldown = WEATHER_COOLDOWN_PULSES;
            self.last_pulse_kind = 10;
            return Pulse::Weather;
        }

        if !reactions {
            return if roll < 32 {
                Pulse::Blink
            } else if roll < 44 {
                Pulse::DoubleBlink
            } else if roll < 62 && follow_mouse {
                Pulse::GlanceCursor
            } else {
                let (gx, gy) = self.pick_wander_gaze();
                Pulse::LookAround(gx, gy)
            };
        }

        // Late at night (23:00–06:00), resting eyes stay normal (`Calm`), while the most frequent
        // autonomous reactions are tired/drowsy moments, yawns, and fighting-sleep head-nods.
        if self.late_night {
            if roll < 14 {
                return Pulse::Blink;
            } else if roll < 21 {
                return Pulse::DoubleBlink;
            } else if roll < 30 && follow_mouse {
                return Pulse::GlanceCursor;
            } else if roll < 48 {
                let (gx, gy) = self.pick_wander_gaze();
                return Pulse::LookAround(gx, gy);
            } else {
                let mut kind: u8 = if roll < 61 {
                    11 // DrowsyMoment (20%)
                } else if roll < 77 {
                    6 // Yawn (16%)
                } else if roll < 92 {
                    9 // NodOff (15%)
                } else if roll < 97 {
                    1 // Gentle tired smile (5%)
                } else {
                    2 // Rare low-key wink (3%)
                };
                if kind == self.last_pulse_kind {
                    kind = match kind {
                        11 => 6,
                        6 => 9,
                        9 => 11,
                        1 => 11,
                        _ => 6,
                    };
                }
                self.last_pulse_kind = kind;
                return match kind {
                    11 => Pulse::DrowsyMoment,
                    6 => Pulse::Yawn,
                    9 => Pulse::NodOff,
                    1 => Pulse::WarmSmile(false),
                    _ => Pulse::PlayfulWink,
                };
            }
        }

        if roll < 14 {
            Pulse::Blink
        } else if roll < 20 {
            Pulse::DoubleBlink
        } else if roll < 32 && follow_mouse {
            Pulse::GlanceCursor
        } else if roll < 60 {
            let (gx, gy) = self.pick_wander_gaze();
            Pulse::LookAround(gx, gy)
        } else {
            // Varied spontaneous Vector-like expressive reactions (anti-repeat so it feels genuinely alive).
            let mut kind: u8 = if roll < 70 {
                1 // WarmSmile (10%)
            } else if roll < 77 {
                2 // PlayfulWink (7%)
            } else if roll < 83 {
                3 // CuriousTilt (6%)
            } else if roll < 88 {
                4 // Giggle (5%)
            } else if roll < 93 {
                5 // ScanAround (5%)
            } else if roll < 96 {
                6 // Yawn (3%)
            } else if roll < 98 {
                7 // SurprisedGlance (2%)
            } else {
                8 // SparkIdea (2%)
            };
            if kind == self.last_pulse_kind {
                kind = (kind % 8) + 1;
            }
            self.last_pulse_kind = kind;
            let dir = if (self.next_rand() & 1) == 0 { -1.0 } else { 1.0 };
            match kind {
                1 => Pulse::WarmSmile((self.next_rand() % 100) < 32),
                2 => Pulse::PlayfulWink,
                3 => Pulse::CuriousTilt(dir),
                4 => Pulse::Giggle,
                5 => Pulse::ScanAround,
                6 => Pulse::Yawn,
                7 => Pulse::SurprisedGlance(dir),
                _ => Pulse::SparkIdea,
            }
        }
    }

    /// Starts a warm welcome greeting when Smooth launches (friendly smiling eyes + optional sparkle).
    /// Returns the reset delay in milliseconds.
    pub fn start_welcome(&mut self, stickers: bool) -> u64 {
        self.asleep = false;
        self.blink_step = 0;
        self.mood = Mood::Happy;
        self.idle_anim_step = 18;
        self.target_gaze = (0.0, -0.10);
        self.sticker = stickers.then_some(Sticker::Sparkle);
        2200
    }

    /// Starts a spontaneous warm smile (optionally paired with a floating heart/sparkle). Returns reset ms.
    pub fn start_smile(&mut self, with_sticker: bool, stickers: bool) -> u64 {
        self.asleep = false;
        self.blink_step = 0;
        self.mood = Mood::Happy;
        self.idle_anim_step = 18;
        self.target_gaze = (0.0, -0.10);
        self.sticker = if with_sticker && stickers { Some(if (self.next_rand() & 1) == 0 { Sticker::Heart } else { Sticker::Sparkle }) } else { None };
        2100
    }

    /// Starts a playful bouncing happy giggle animation. Returns reset ms.
    pub fn start_giggle(&mut self, stickers: bool) -> u64 {
        self.asleep = false;
        self.blink_step = 0;
        self.mood = Mood::Giggle;
        self.idle_anim_step = 26;
        self.target_gaze = (0.0, 0.0);
        self.sticker = (stickers && (self.next_rand() % 100) < 55).then_some(Sticker::Sparkle);
        1900
    }

    /// Starts a curious patrol glance (left -> right -> center). Returns reset ms.
    pub fn start_scan(&mut self) -> u64 {
        self.asleep = false;
        self.blink_step = 0;
        self.mood = Mood::Scan;
        self.idle_anim_step = 34;
        self.sticker = None;
        self.target_gaze = (0.0, 0.0);
        2000
    }

    /// Starts a brief tired/heavy-lidded drowsy moment that relaxes back to normal eyes. Returns reset ms.
    pub fn start_drowsy(&mut self, stickers: bool) -> u64 {
        self.asleep = false;
        self.mood = Mood::Drowsy;
        self.start_blink(false);
        self.target_gaze = (0.0, 0.15);
        self.sticker = (stickers && (self.next_rand() % 100) < 25).then_some(Sticker::Sleep);
        3200
    }

    /// Starts a cute sleepy yawn/stretch animation that finishes awake. Returns reset ms.
    pub fn start_yawn(&mut self, stickers: bool) -> u64 {
        self.asleep = false;
        self.blink_step = 0;
        self.mood = Mood::Yawn;
        self.idle_anim_step = 32;
        self.sticker = (self.late_night && stickers && (self.next_rand() % 100) < 35).then_some(Sticker::Sleep);
        self.target_gaze = (0.0, 0.0);
        1950
    }

    /// Starts a cute late-night "fighting sleep" micro-doze: eyes droop almost shut, then jolt awake. Returns reset ms.
    pub fn start_nod_off(&mut self, stickers: bool) -> u64 {
        self.asleep = false;
        self.blink_step = 0;
        self.mood = Mood::NodOff;
        self.idle_anim_step = 42;
        self.sticker = (stickers && (self.next_rand() % 100) < 35).then_some(Sticker::Sleep);
        self.target_gaze = (0.0, 0.0);
        2250
    }

    /// Starts a single or double blink sequence.
    pub fn start_blink(&mut self, double: bool) {
        self.blink_double = double;
        self.blink_step = if double { 5 } else { 1 };
    }

    /// Aims the companion's gaze at `(gx, gy)` while awake; strictly ignored while asleep so
    /// sleeping eyes never chase the cursor before waking up.
    /// Opens a brief, natural cursor-tracking attention burst (`2.4s..=5.0s`).
    pub fn start_cursor_watch(&mut self, now_ms: u64) {
        let dur = 2_400 + (self.next_rand() as u64 % 2_600);
        self.cursor_watch_until_ms = now_ms.saturating_add(dur);
        self.cursor_cooldown_until_ms = self.cursor_watch_until_ms;
    }

    /// Returns whether the robot is currently interested in following the global cursor.
    /// Avoids constant staring: follows only in short bursts when it feels like it, then rests.
    pub fn poll_cursor_watch(&mut self, now_ms: u64, moved: bool) -> CursorWatch {
        if self.is_sleeping() || self.dragging || self.thinking {
            self.cursor_watch_until_ms = 0;
            return CursorWatch::Ignore;
        }
        if self.cursor_watch_until_ms > 0 {
            if now_ms < self.cursor_watch_until_ms {
                return CursorWatch::Follow;
            }
            // Burst finished: take a relaxed break before paying attention to the cursor again.
            self.cursor_watch_until_ms = 0;
            let rest = 9_000 + (self.next_rand() as u64 % 11_000);
            self.cursor_cooldown_until_ms = now_ms.saturating_add(rest);
            return CursorWatch::Relax;
        }
        if moved && now_ms >= self.cursor_cooldown_until_ms {
            if self.next_rand() % 100 < 35 {
                self.start_cursor_watch(now_ms);
                return CursorWatch::Follow;
            }
            // Decided not to care this time — check again after a short pause.
            let skip = 3_000 + (self.next_rand() as u64 % 4_000);
            self.cursor_cooldown_until_ms = now_ms.saturating_add(skip);
        }
        CursorWatch::Ignore
    }

    /// Generates a lively, non-repeating random gaze direction across all quadrants so the robot
    /// naturally looks around its world instead of staring straight ahead constantly.
    pub fn pick_wander_gaze(&mut self) -> (f32, f32) {
        for _ in 0..4 {
            let angle = (self.next_rand() % 360) as f32 * std::f32::consts::PI / 180.0;
            let mag = 0.32 + (self.next_rand() % 60) as f32 / 100.0;
            let gx = (angle.cos() * mag).clamp(-0.92, 0.92);
            let gy = (angle.sin() * mag * 0.78).clamp(-0.72, 0.62);
            if (gx - self.target_gaze.0).hypot(gy - self.target_gaze.1) > 0.35 {
                return (gx, gy);
            }
        }
        (0.55, -0.25)
    }

    /// Picks a natural relaxed gaze after losing interest in the cursor or finishing a reaction:
    /// mostly wanders to a new direction, occasionally pausing briefly near center.
    pub fn pick_relax_gaze(&mut self) -> (f32, f32) {
        if self.next_rand() % 100 < 25 {
            (0.0, 0.0)
        } else {
            self.pick_wander_gaze()
        }
    }

    /// Returns `true` when an attention burst is currently active.
    pub fn is_watching_cursor(&self, now_ms: u64) -> bool {
        self.cursor_watch_until_ms > now_ms
    }

    /// Starts a spontaneous random glance with subtle human-like micro-saccades around `(gx, gy)`.
    /// Runs for a finite burst (~1.1s–2.3s) and then settles cleanly at 0% CPU.
    pub fn start_wander_gaze(&mut self, gx: f32, gy: f32) {
        if self.is_sleeping() {
            return;
        }
        let anchor = (gx.clamp(-0.92, 0.92), gy.clamp(-0.72, 0.62));
        self.wander_anchor = anchor;
        self.target_gaze = anchor;
        self.wander_steps = 24 + (self.next_rand() as u8 % 29);
        self.wander_next_shift = 4 + (self.next_rand() as u8 % 5);
    }

    /// Sets the target eye gaze directly (clamped to `[-1.0, 1.0]`).
    /// Cancels any idle micro-saccades so direct tracking (cursor, games, alerts) stays rock-steady.
    pub fn look_at(&mut self, gx: f32, gy: f32) {
        if self.is_sleeping() {
            return;
        }
        self.wander_steps = 0;
        self.target_gaze = (gx.clamp(-1.0, 1.0), gy.clamp(-1.0, 1.0));
    }

    /// Realistic tap/poke reaction: waking gently if asleep, happy on a single tap, then escalating
    /// to `Annoyed` and `Angry` when poked repeatedly without cooling down. Returns the reset delay in ms.
    pub fn on_poke(&mut self, now_ms: u64, stickers: bool) -> u64 {
        self.blink_step = 0;
        self.dizzy_step = 0;
        self.dance_step = 0;
        self.weather_step = 0;
        self.speak_step = 0;
        self.idle_anim_step = 0;
        if self.asleep {
            self.asleep = false;
            self.poke_count = 0;
            self.last_poke_ms = now_ms;
            self.target_gaze = (0.0, -0.18);
            self.mood = Mood::Surprised;
            self.sticker = None;
            return 1500;
        }
        if self.poke_count == 0 || now_ms.saturating_sub(self.last_poke_ms) > POKE_COOLDOWN_MS {
            self.poke_count = 1;
        } else {
            self.poke_count = self.poke_count.saturating_add(1);
        }
        self.last_poke_ms = now_ms;
        match self.poke_count {
            1 => {
                self.shiver_step = 0;
                self.target_gaze = (0.0, -0.10);
                self.mood = Mood::Happy;
                self.sticker = stickers.then_some(Sticker::Heart);
                1900
            }
            2 => {
                self.shiver_step = 0;
                self.target_gaze = (0.0, 0.05);
                self.mood = Mood::Annoyed;
                self.sticker = None;
                2600
            }
            _ => {
                self.shiver_step = 7;
                self.target_gaze = (0.0, 0.08);
                self.mood = Mood::Angry;
                self.sticker = stickers.then_some(Sticker::Angry);
                3400
            }
        }
    }

    /// Begins dragging the companion along the bar (via press-and-hold or drag travel).
    pub fn on_drag_start(&mut self) {
        self.asleep = false;
        self.dragging = true;
        self.blink_step = 0;
        self.shiver_step = 0;
        self.dance_step = 0;
        self.weather_step = 0;
        self.speak_step = 0;
        self.idle_anim_step = 0;
        self.drag_energy = 0.0;
        self.last_drag_dir = 0;
        self.drag_reversals = 0;
        self.poke_count = 0;
        self.mood = Mood::Held;
        self.sticker = None;
        self.target_gaze = (0.0, -0.18);
    }

    /// Feeds horizontal drag motion `(dx, dt_ms)` while carried along the bar.
    /// Gentle slides keep it alert (`Held`), fast glides startle it (`Surprised`), and rapid
    /// back-and-forth shaking or extreme whipping makes it `Dizzy` with a swirling sticker.
    pub fn on_drag_move(&mut self, dx: f32, dt_ms: u64, stickers: bool) {
        if !self.dragging {
            self.on_drag_start();
        }
        let dt_s = (dt_ms.clamp(8, 350) as f32) / 1000.0;
        // Let energy cool down smoothly when the user pauses holding still.
        self.drag_energy = (self.drag_energy - dt_s * 1.35).max(0.0);
        if dt_ms > 280 {
            self.drag_reversals = 0;
            self.last_drag_dir = 0;
        }
        if dx.abs() < 0.5 {
            return;
        }
        let speed = (dx.abs() / dt_s).min(4200.0);
        // Eyes lean smoothly in the direction of movement while held.
        let lean_x = (dx / 12.0).clamp(-1.0, 1.0);
        let lean_y = if speed > 600.0 { -0.25 } else { -0.12 };
        self.target_gaze = (lean_x, lean_y);
        self.gaze = step_gaze(self.gaze, self.target_gaze, 0.58);

        let dir = if dx >= 5.0 {
            1
        } else if dx <= -5.0 {
            -1
        } else {
            0
        };
        if dir != 0 {
            if self.last_drag_dir != 0 && dir != self.last_drag_dir {
                self.drag_reversals = self.drag_reversals.saturating_add(1);
                self.drag_energy = (self.drag_energy + 0.95).min(5.0);
            }
            self.last_drag_dir = dir;
        }
        if speed > 450.0 {
            self.drag_energy = (self.drag_energy + ((speed - 450.0) / 850.0) * dt_s * 4.5).min(5.0);
        }
        if speed > 1350.0 {
            self.drag_energy = (self.drag_energy + 0.35).min(5.0);
        }

        if self.drag_reversals >= 3 || self.drag_energy >= 2.1 {
            self.mood = Mood::Dizzy;
            self.sticker = stickers.then_some(Sticker::Dizzy);
            self.dizzy_step = self.dizzy_step.max(36);
        } else if self.mood != Mood::Dizzy {
            if speed > 650.0 || self.drag_energy >= 0.9 {
                self.mood = Mood::Surprised;
            } else {
                self.mood = Mood::Held;
            }
        }
    }

    /// Finishes dragging the companion and returns the reset delay in milliseconds.
    pub fn on_drag_end(&mut self, stickers: bool) -> u64 {
        self.dragging = false;
        self.last_drag_dir = 0;
        self.drag_reversals = 0;
        self.drag_energy = 0.0;
        self.target_gaze = (0.0, 0.0);
        if self.mood == Mood::Dizzy {
            self.dizzy_step = 44;
            self.sticker = stickers.then_some(Sticker::Dizzy);
            2900
        } else if self.mood == Mood::Surprised {
            self.sticker = None;
            950
        } else {
            self.mood = Mood::Happy;
            self.sticker = None;
            1150
        }
    }

    /// Organic, varied reaction to any user or Companion-agent operation.
    /// For realism, not every operation triggers a reaction; when it does, it varies across styles
    /// without repeating the same reaction twice in a row and respects an ambient cooldown.
    pub fn on_action(&mut self, kind: ActionKind, now_ms: u64, gaze: (f32, f32), stickers: bool) -> Option<u64> {
        let direct = matches!(kind, ActionKind::AgentTask | ActionKind::Focus);
        if kind != ActionKind::AgentTask
            && (self.dragging || self.thinking || self.dance_step > 0 || self.weather_step > 0 || self.speak_step > 0 || matches!(self.mood, Mood::Annoyed | Mood::Angry | Mood::Held | Mood::Dizzy))
        {
            return None;
        }
        if !direct && self.has_acted && now_ms.saturating_sub(self.last_action_ms) < ACTION_COOLDOWN_MS {
            return None;
        }
        if kind == ActionKind::AgentTask {
            self.thinking = false;
            self.think_step = 0;
        }
        self.has_acted = true;
        self.last_action_ms = now_ms;

        let chance = match kind {
            ActionKind::Launch => 65,
            ActionKind::Create => 65,
            ActionKind::Close => 50,
            ActionKind::System => 45,
            ActionKind::Focus => 85,
            ActionKind::AgentTask => 80,
        };
        if (self.next_rand() % 100) >= chance {
            // Intentionally stay calm sometimes for realism.
            if matches!(kind, ActionKind::AgentTask | ActionKind::Launch | ActionKind::Focus) && self.is_sleeping() {
                self.wake_up(Mood::Calm);
            } else if kind == ActionKind::AgentTask {
                self.asleep = false;
                self.mood = Mood::Calm;
                self.sticker = None;
                self.start_blink(false);
            }
            return None;
        }

        let pool: &[u8] = match kind {
            ActionKind::Launch => &[1, 2, 3, 4, 6],
            ActionKind::Close => &[3, 5, 6, 1, 10],
            ActionKind::Create => &[1, 2, 3, 4, 7],
            ActionKind::System => &[2, 5, 6, 3, 1],
            ActionKind::Focus => &[9, 9, 2, 6],
            ActionKind::AgentTask => &[7, 3, 4, 8, 2, 1, 6],
        };
        let mut style = pool[(self.next_rand() as usize) % pool.len()];
        if style == self.last_action_style && pool.len() > 1 {
            style = pool[(self.next_rand() as usize) % pool.len()];
        }
        self.last_action_style = style;

        self.asleep = false;
        self.blink_step = 0;
        self.shiver_step = 0;
        self.idle_anim_step = 0;
        self.speak_step = 0;
        self.target_gaze = (gaze.0.clamp(-1.0, 1.0), gaze.1.clamp(-1.0, 1.0));
        let pop = |s: &mut Self, pct: u32, st: Sticker| (stickers && (s.next_rand() % 100) < pct).then_some(st);
        let reset = match style {
            1 => {
                self.mood = Mood::Happy;
                self.idle_anim_step = 18;
                self.sticker = pop(self, 70, Sticker::Sparkle);
                1800
            }
            2 => {
                self.mood = Mood::Curious;
                self.sticker = pop(self, 55, Sticker::Idea);
                1600
            }
            3 => {
                self.mood = Mood::Wink;
                self.sticker = pop(self, 50, Sticker::Sparkle);
                1450
            }
            4 => {
                self.mood = Mood::Giggle;
                self.idle_anim_step = 24;
                self.sticker = pop(self, 30, Sticker::Heart);
                1700
            }
            5 => {
                self.mood = Mood::Scan;
                self.idle_anim_step = 26;
                self.sticker = None;
                1650
            }
            6 => {
                self.mood = Mood::Calm;
                self.start_blink(true);
                self.sticker = None;
                1100
            }
            7 => {
                self.mood = Mood::Happy;
                self.idle_anim_step = 18;
                self.sticker = pop(self, 65, Sticker::Heart);
                1900
            }
            8 => {
                self.mood = Mood::Speaking;
                self.speak_step = 22;
                self.sticker = pop(self, 50, Sticker::Sparkle);
                1750
            }
            9 => {
                self.mood = Mood::Focus;
                self.target_gaze = (0.0, 0.0);
                self.sticker = pop(self, 75, Sticker::Focus);
                2400
            }
            _ => {
                self.mood = Mood::Surprised;
                self.sticker = None;
                1150
            }
        };
        Some(reset)
    }

    /// Optionally dances when music starts or changes track — respecting cooldown and probability
    /// so skipping rapidly between songs never spams dance-after-dance and songs can instead be
    /// enjoyed organically mid-track. Returns `Some(reset_ms)` if it chooses to dance right now.
    pub fn on_music_change(&mut self, now_ms: u64, started: bool, stickers: bool) -> Option<u64> {
        if self.is_busy() {
            return None;
        }
        if self.has_danced && now_ms.saturating_sub(self.last_dance_ms) < MUSIC_DANCE_COOLDOWN_MS {
            return None;
        }
        let chance = if started { 40 } else { 20 };
        if (self.next_rand() % 100) >= chance {
            return None;
        }
        self.has_danced = true;
        self.last_dance_ms = now_ms;
        Some(self.start_dance(true, stickers))
    }

    /// Spontaneous mid-song dance check during autonomous pulses while music is playing.
    /// Allows dancing naturally in the middle or later part of a track without repeating too often.
    pub fn maybe_mid_song_dance(&mut self, now_ms: u64, stickers: bool) -> Option<u64> {
        if self.is_busy() {
            return None;
        }
        if self.has_danced && now_ms.saturating_sub(self.last_dance_ms) < MUSIC_DANCE_COOLDOWN_MS {
            return None;
        }
        if (self.next_rand() % 100) >= 32 {
            return None;
        }
        self.has_danced = true;
        self.last_dance_ms = now_ms;
        let full = (self.next_rand() % 100) < 60;
        Some(self.start_dance(full, stickers))
    }

    /// Starts a finite rhythmic eye dance. Returns the sticker/reset delay in milliseconds.
    pub fn start_dance(&mut self, full: bool, stickers: bool) -> u64 {
        self.asleep = false;
        self.blink_step = 0;
        self.shiver_step = 0;
        self.dizzy_step = 0;
        self.weather_step = 0;
        self.idle_anim_step = 0;
        self.mood = Mood::Music;
        self.target_gaze = (0.0, 0.0);
        self.gaze = (0.0, 0.0);
        if full {
            self.sticker = stickers.then_some(Sticker::Music);
            self.dance_step = 68;
            3100
        } else {
            self.dance_step = 32;
            1500
        }
    }

    /// Stops any active music dance cleanly (for example when playback pauses).
    pub fn stop_dance(&mut self) {
        self.dance_step = 0;
    }

    /// Computes the current rhythmic eye-dance pose while `dance_step > 0`.
    pub fn dance_pose(&self) -> Option<DancePose> {
        if self.dance_step == 0 || self.mood != Mood::Music {
            return None;
        }
        let step = self.dance_step;
        let phase = (step as f32) * (std::f32::consts::TAU / 16.0);
        let sway = phase.sin();
        let beat = -((phase * 2.0).cos().max(0.0)) * 2.6;
        let pop = (phase * 2.0).cos().max(0.0) * 0.14;
        Some(DancePose {
            dx: sway * 3.5,
            left_dy: beat - sway * 1.4,
            right_dy: beat + sway * 1.4,
            tilt_deg: sway * 11.5,
            left_scale: (1.0 + pop + sway * 0.14).clamp(0.76, 1.24),
            right_scale: (1.0 + pop - sway * 0.14).clamp(0.76, 1.24),
            happy_beat: (step % 16) <= 2,
        })
    }

    /// Starts a finite animated reaction to the current local weather (shivering, sweating, rain,
    /// snow, wind gusts, storm flashes, fog peering, or pleasant sunshine/moonlight).
    /// Returns the reset delay in milliseconds.
    pub fn start_weather(&mut self, w: &Weather, stickers: bool) -> u64 {
        let kind = classify_weather(w);
        self.asleep = false;
        self.blink_step = 0;
        self.shiver_step = 0;
        self.dizzy_step = 0;
        self.dance_step = 0;
        self.idle_anim_step = 0;
        self.weather_day = w.day;
        self.weather_cooldown = WEATHER_COOLDOWN_PULSES;
        self.mood = Mood::Weather(kind);
        self.sticker = stickers.then_some(weather_sticker(kind, w.day));
        self.target_gaze = (0.0, 0.0);
        self.gaze = (0.0, 0.0);
        self.weather_step = 76;
        3600
    }

    /// Enters the animated thinking state while waiting for an AI reply.
    pub fn start_thinking(&mut self, stickers: bool) {
        self.asleep = false;
        self.thinking = true;
        self.blink_step = 0;
        self.shiver_step = 0;
        self.dizzy_step = 0;
        self.dance_step = 0;
        self.weather_step = 0;
        self.speak_step = 0;
        self.idle_anim_step = 0;
        self.think_step = 0;
        self.mood = Mood::Thinking;
        self.sticker = stickers.then_some(Sticker::Thinking);
        self.target_gaze = (0.35, -0.30);
    }

    /// Transitions into active speaking eyes as streaming tokens arrive.
    pub fn on_stream_chunk(&mut self) {
        self.thinking = false;
        self.think_step = 0;
        self.mood = Mood::Speaking;
        self.speak_step = self.speak_step.max(18);
    }

    /// Leaves the thinking state once an AI reply or error arrives; returns the reset delay in ms.
    pub fn finish_thinking(&mut self, ok: bool, stickers: bool) -> u64 {
        self.asleep = false;
        self.thinking = false;
        self.think_step = 0;
        self.target_gaze = (0.0, 0.0);
        if ok {
            self.mood = Mood::Speaking;
            self.speak_step = 42;
            self.sticker = stickers.then_some(Sticker::Sparkle);
            2200
        } else {
            self.mood = Mood::Surprised;
            self.speak_step = 0;
            self.sticker = stickers.then_some(Sticker::Alert);
            2400
        }
    }

    /// Optionally reacts to an incoming notification pill by popping the yellow `!` sticker and
    /// glancing toward the message (`gaze.0 < 0` left, `gaze.0 > 0` right). Only glances when it
    /// decides to show the yellow alert sticker, staying calm while busy, during cooldown, or when
    /// it chooses to ignore a message. Returns `Some(reset_ms)` when it reacts.
    pub fn on_notification(&mut self, now_ms: u64, gaze: (f32, f32), stickers: bool) -> Option<u64> {
        if self.is_busy() || !stickers {
            return None;
        }
        let elapsed = now_ms.saturating_sub(self.last_alert_ms);
        if self.has_alerted && elapsed < ALERT_COOLDOWN_MS {
            return None;
        }
        let wants = !self.has_alerted || elapsed >= ALERT_QUIET_MS || (self.next_rand() % 100) < 55;
        if !wants {
            return None;
        }
        self.has_alerted = true;
        self.last_alert_ms = now_ms;
        self.asleep = false;
        self.blink_step = 0;
        self.mood = Mood::Surprised;
        self.sticker = Some(Sticker::Alert);
        self.target_gaze = (gaze.0.clamp(-1.0, 1.0), gaze.1.clamp(-1.0, 1.0));
        Some(2600)
    }

    /// Enters calm Focus / Pomodoro mode with a brief focus sticker. Returns sticker clear delay in ms.
    pub fn start_focus(&mut self, stickers: bool) -> u64 {
        self.asleep = false;
        self.blink_step = 0;
        self.shiver_step = 0;
        self.dizzy_step = 0;
        self.dance_step = 0;
        self.weather_step = 0;
        self.idle_anim_step = 0;
        self.mood = Mood::Focus;
        self.target_gaze = (0.0, 0.0);
        self.sticker = stickers.then_some(Sticker::Focus);
        2600
    }

    /// Celebrates when a Focus session or countdown timer finishes. Returns the reset delay in ms.
    pub fn on_timer_done(&mut self, focus: bool, stickers: bool) -> u64 {
        self.asleep = false;
        self.blink_step = 0;
        self.shiver_step = 0;
        self.dizzy_step = 0;
        self.dance_step = 0;
        self.weather_step = 0;
        self.mood = Mood::Celebrate;
        self.idle_anim_step = if focus { 48 } else { 36 };
        self.target_gaze = (0.0, -0.12);
        self.gaze = (0.0, 0.0);
        self.sticker = stickers.then_some(if focus { Sticker::Party } else { Sticker::Sparkle });
        if focus {
            3600
        } else {
            2800
        }
    }

    /// Applies an expressive Companion reaction during a mini-game (such as XO).
    /// Returns the reset delay in milliseconds.
    pub fn on_xo_reaction(&mut self, reaction: crate::xo::XoReaction, gaze: (f32, f32), stickers: bool) -> u64 {
        use crate::xo::XoReaction;
        self.asleep = false;
        self.blink_step = 0;
        self.dizzy_step = 0;
        self.dance_step = 0;
        self.weather_step = 0;
        self.speak_step = 0;
        self.idle_anim_step = 0;
        self.shiver_step = 0;
        self.target_gaze = (gaze.0.clamp(-1.0, 1.0), gaze.1.clamp(-1.0, 1.0));
        match reaction {
            XoReaction::Thinking => {
                self.thinking = true;
                self.think_step = 0;
                self.mood = Mood::Thinking;
                self.sticker = None;
                1400
            }
            XoReaction::LockedIn => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Focus;
                self.sticker = (stickers && (self.next_rand() % 100) < 35).then_some(Sticker::Focus);
                1800
            }
            XoReaction::Nervous => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Nervous;
                self.idle_anim_step = 28;
                self.shiver_step = 6;
                self.sticker = (stickers && (self.next_rand() % 100) < 45).then_some(Sticker::Alert);
                2200
            }
            XoReaction::Smug => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Wink;
                self.sticker = (stickers && (self.next_rand() % 100) < 55).then_some(Sticker::Sparkle);
                1800
            }
            XoReaction::Surprised => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Surprised;
                self.sticker = None;
                1500
            }
            XoReaction::Impressed => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Happy;
                self.idle_anim_step = 18;
                self.sticker = (stickers && (self.next_rand() % 100) < 40).then_some(Sticker::Sparkle);
                1600
            }
            XoReaction::BotWin => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Celebrate;
                self.idle_anim_step = 48;
                self.target_gaze = (0.0, -0.10);
                self.sticker = stickers.then_some(Sticker::Party);
                3200
            }
            XoReaction::PlayerWin => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Sad;
                self.idle_anim_step = 36;
                self.target_gaze = (0.0, 0.25);
                self.sticker = None;
                3000
            }
            XoReaction::Draw => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Curious;
                self.target_gaze = (if (self.next_rand() & 1) == 0 { -0.45 } else { 0.45 }, -0.05);
                self.sticker = None;
                2200
            }
            XoReaction::Calm => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Calm;
                self.sticker = None;
                if (self.next_rand() % 100) < 45 {
                    self.start_blink(false);
                }
                1100
            }
        }
    }

    /// Applies a live Companion eye/sticker reaction during Dual Snake.
    /// Returns `Some(reset_ms)` when a transient mood/sticker should reset later; `None` for plain gaze tracking.
    pub fn on_snake_event(&mut self, event: crate::snake::SnakeEvent, gaze: (f32, f32), stickers: bool) -> Option<u64> {
        use crate::snake::SnakeEvent;
        self.asleep = false;
        self.thinking = false;
        self.think_step = 0;
        self.target_gaze = (gaze.0.clamp(-1.0, 1.0), gaze.1.clamp(-1.0, 1.0));
        match event {
            SnakeEvent::Track => None,
            SnakeEvent::BotDanger => {
                self.mood = Mood::Nervous;
                self.idle_anim_step = 28;
                self.shiver_step = 5;
                self.sticker = stickers.then_some(Sticker::Alert);
                Some(1600)
            }
            SnakeEvent::BotAte => {
                self.mood = Mood::Happy;
                self.idle_anim_step = 18;
                self.sticker = (stickers && (self.next_rand() % 100) < 60).then_some(Sticker::Sparkle);
                Some(1350)
            }
            SnakeEvent::PlayerAte => {
                self.mood = Mood::Surprised;
                self.sticker = None;
                Some(1100)
            }
            SnakeEvent::BotWin => {
                self.mood = Mood::Celebrate;
                self.idle_anim_step = 48;
                self.target_gaze = (0.0, -0.10);
                self.sticker = stickers.then_some(Sticker::Party);
                Some(3200)
            }
            SnakeEvent::PlayerWin => {
                self.mood = Mood::Sad;
                self.idle_anim_step = 36;
                self.target_gaze = (0.0, 0.25);
                self.sticker = None;
                Some(3000)
            }
            SnakeEvent::Draw => {
                self.mood = Mood::Dizzy;
                self.dizzy_step = 26;
                self.sticker = stickers.then_some(Sticker::Dizzy);
                Some(2200)
            }
        }
    }

    /// Applies an expressive Companion reaction during 8×8 Dama. Returns the reset delay in milliseconds.
    pub fn on_dama_reaction(&mut self, reaction: crate::dama::DamaReaction, gaze: (f32, f32), stickers: bool) -> u64 {
        use crate::dama::DamaReaction;
        self.asleep = false;
        self.blink_step = 0;
        self.dizzy_step = 0;
        self.dance_step = 0;
        self.weather_step = 0;
        self.speak_step = 0;
        self.idle_anim_step = 0;
        self.shiver_step = 0;
        self.target_gaze = (gaze.0.clamp(-1.0, 1.0), gaze.1.clamp(-1.0, 1.0));
        match reaction {
            DamaReaction::Thinking => {
                self.thinking = true;
                self.think_step = 0;
                self.mood = Mood::Thinking;
                self.sticker = None;
                1400
            }
            DamaReaction::Nervous => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Nervous;
                self.idle_anim_step = 28;
                self.shiver_step = 6;
                self.sticker = (stickers && (self.next_rand() % 100) < 55).then_some(Sticker::Alert);
                2200
            }
            DamaReaction::Smug => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Wink;
                self.sticker = (stickers && (self.next_rand() % 100) < 60).then_some(Sticker::Sparkle);
                1800
            }
            DamaReaction::Surprised => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Surprised;
                self.sticker = None;
                1500
            }
            DamaReaction::Impressed => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Happy;
                self.idle_anim_step = 18;
                self.sticker = (stickers && (self.next_rand() % 100) < 35).then_some(Sticker::Sparkle);
                1600
            }
            DamaReaction::BotWin => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Celebrate;
                self.idle_anim_step = 48;
                self.target_gaze = (0.0, -0.10);
                self.sticker = stickers.then_some(Sticker::Party);
                3200
            }
            DamaReaction::PlayerWin => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Sad;
                self.idle_anim_step = 36;
                self.target_gaze = (0.0, 0.25);
                self.sticker = None;
                3000
            }
            DamaReaction::Draw => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Curious;
                self.target_gaze = (if (self.next_rand() & 1) == 0 { -0.45 } else { 0.45 }, -0.05);
                self.sticker = None;
                2200
            }
            DamaReaction::Calm => {
                self.thinking = false;
                self.think_step = 0;
                self.mood = Mood::Calm;
                self.sticker = None;
                if (self.next_rand() % 100) < 40 {
                    self.start_blink(false);
                }
                1100
            }
        }
    }

    /// Applies an expressive Companion reaction during 8×8 Chess. Returns the reset delay in ms.
    pub fn on_chess_reaction(&mut self, reaction: crate::chess::ChessReaction, gaze: (f32, f32), stickers: bool) -> u64 {
        use crate::chess::ChessReaction;
        let mapped = match reaction {
            ChessReaction::Calm => crate::dama::DamaReaction::Calm,
            ChessReaction::Thinking => crate::dama::DamaReaction::Thinking,
            ChessReaction::Nervous => crate::dama::DamaReaction::Nervous,
            ChessReaction::Smug => crate::dama::DamaReaction::Smug,
            ChessReaction::Surprised => crate::dama::DamaReaction::Surprised,
            ChessReaction::Impressed => crate::dama::DamaReaction::Impressed,
            ChessReaction::PlayerWin => crate::dama::DamaReaction::PlayerWin,
            ChessReaction::BotWin => crate::dama::DamaReaction::BotWin,
            ChessReaction::Draw => crate::dama::DamaReaction::Draw,
        };
        self.on_dama_reaction(mapped, gaze, stickers)
    }

    /// Applies an expressive Companion reaction during Moroccan Parchís. Returns the reset delay in ms.
    pub fn on_parchis_reaction(&mut self, reaction: crate::parchis::ParchisReaction, gaze: (f32, f32), stickers: bool) -> u64 {
        use crate::parchis::ParchisReaction;
        let mapped = match reaction {
            ParchisReaction::Calm => crate::dama::DamaReaction::Calm,
            ParchisReaction::Thinking => crate::dama::DamaReaction::Thinking,
            ParchisReaction::Excited => crate::dama::DamaReaction::Impressed,
            ParchisReaction::Nervous => crate::dama::DamaReaction::Nervous,
            ParchisReaction::Smug => crate::dama::DamaReaction::Smug,
            ParchisReaction::Surprised => crate::dama::DamaReaction::Surprised,
            ParchisReaction::PlayerWin => crate::dama::DamaReaction::PlayerWin,
            ParchisReaction::BotWin => crate::dama::DamaReaction::BotWin,
        };
        self.on_dama_reaction(mapped, gaze, stickers)
    }

    /// Triggers a transient contextual reaction (e.g. music started, notification arrived, text copied).
    pub fn react(&mut self, mood: Mood, sticker: Option<Sticker>, stickers: bool) {
        if self.is_busy() {
            return;
        }
        self.asleep = mood == Mood::Sleepy;
        self.mood = mood;
        self.sticker = if stickers { sticker } else { None };
    }

    /// Returns current eyelid closure (`0.0` open .. `1.0` closed).
    pub fn closure(&self) -> f32 {
        blink_closure(self.blink_step)
    }

    /// Small horizontal micro-shake offset in logical pixels while freshly angry.
    pub fn shiver_offset(&self) -> f32 {
        if self.shiver_step == 0 {
            0.0
        } else if self.shiver_step.is_multiple_of(2) {
            1.7
        } else {
            -1.7
        }
    }

    /// Normalized `0.0..1.0` rotation phase for dizzy spinning OLED eyes.
    pub fn dizzy_phase(&self) -> f32 {
        (self.dizzy_step % 12) as f32 / 12.0
    }

    /// Advances one short animation frame (blinking, smooth gaze glide, angry shiver, dizzy spin).
    /// Returns `true` while more frames are needed and `false` once completely settled.
    pub fn advance_frame(&mut self) -> bool {
        let mut moving = false;
        if self.blink_step > 0 {
            let end = if self.blink_double { 9 } else { 3 };
            if self.blink_step >= end {
                self.blink_step = 0;
                self.blink_double = false;
            } else {
                self.blink_step += 1;
                moving = true;
            }
        }
        if self.shiver_step > 0 {
            self.shiver_step -= 1;
            if self.shiver_step > 0 {
                moving = true;
            }
        }
        if self.dizzy_step > 0 {
            self.dizzy_step -= 1;
            if self.dizzy_step > 0 {
                moving = true;
            }
        }
        if self.dance_step > 0 {
            self.dance_step -= 1;
            if self.dance_step > 0 {
                moving = true;
            }
        }
        if self.weather_step > 0 {
            self.weather_step -= 1;
            if self.weather_step > 0 {
                moving = true;
            }
        }
        if self.thinking {
            self.think_step = self.think_step.wrapping_add(1);
            moving = true;
        }
        if self.speak_step > 0 {
            self.speak_step -= 1;
            if self.speak_step > 0 {
                moving = true;
            }
        }
        if self.idle_anim_step > 0 {
            self.idle_anim_step -= 1;
            if self.idle_anim_step > 0 {
                moving = true;
            }
        }
        if self.wander_steps > 0 {
            if self.is_sleeping() || self.dragging || self.thinking {
                self.wander_steps = 0;
            } else {
                self.wander_steps -= 1;
                if self.wander_steps > 0 {
                    if self.wander_next_shift <= 1 {
                        let ox = (self.next_rand() % 29) as f32 / 100.0 - 0.14;
                        let oy = (self.next_rand() % 23) as f32 / 100.0 - 0.11;
                        self.target_gaze = ((self.wander_anchor.0 + ox).clamp(-0.95, 0.95), (self.wander_anchor.1 + oy).clamp(-0.78, 0.68));
                        self.wander_next_shift = 3 + (self.next_rand() as u8 % 7);
                    } else {
                        self.wander_next_shift -= 1;
                    }
                    moving = true;
                }
            }
        }
        let gaze_alpha = if self.late_night && self.mood == Mood::Drowsy {
            0.20
        } else if self.wander_steps > 0 {
            0.60
        } else {
            0.42
        };
        let next = step_gaze(self.gaze, self.target_gaze, gaze_alpha);
        if next != self.gaze {
            self.gaze = next;
            if next != self.target_gaze {
                moving = true;
            }
        }
        moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gaze_points_towards_cursor_and_stays_clamped() {
        assert_eq!(gaze_towards(100.0, 100.0, 100.0, 100.0), (0.0, 0.0));
        let (gx, gy) = gaze_towards(500.0, 100.0, 100.0, 100.0);
        assert!(gx > 0.5 && gx <= 1.0 && gy.abs() < 1e-4);
        let (lx, ly) = gaze_towards(0.0, 0.0, 1000.0, 1000.0);
        assert!(lx < -0.5 && ly < -0.5 && lx >= -1.0 && ly >= -1.0);
    }

    #[test]
    fn blink_shiver_and_dizzy_settle_in_finite_frames() {
        let mut c = Companion::default();
        c.look_at(0.8, -0.4);
        c.start_blink(true);
        c.shiver_step = 6;
        c.dizzy_step = 20;
        assert!(c.closure() > 0.0);
        let mut frames = 0;
        while c.advance_frame() {
            frames += 1;
            assert!(frames < 60, "animation must settle quickly");
        }
        assert_eq!(c.blink_step, 0);
        assert_eq!(c.shiver_step, 0);
        assert_eq!(c.dizzy_step, 0);
        assert_eq!(c.closure(), 0.0);
        assert_eq!(c.gaze, c.target_gaze);
    }

    #[test]
    fn repeated_pokes_escalate_to_annoyed_and_angry_then_cool_down() {
        let mut c = Companion::default();
        assert_eq!(c.decide_pulse(IDLE_SLEEP_MS, true, true, false), Pulse::Doze);
        assert!(c.asleep);

        // Waking from sleep is gently surprised, not angry.
        c.on_poke(1000, true);
        assert!(!c.asleep);
        assert_eq!((c.mood, c.sticker), (Mood::Surprised, None));

        // 1st awake poke: warm happy greeting.
        c.on_poke(2000, true);
        assert_eq!((c.mood, c.sticker), (Mood::Happy, Some(Sticker::Heart)));

        // 2nd rapid poke: annoyed squint, no random sticker spam.
        c.on_poke(2600, true);
        assert_eq!((c.mood, c.sticker), (Mood::Annoyed, None));

        // 3rd rapid poke: genuinely angry with angry sticker and shiver.
        c.on_poke(3100, true);
        assert_eq!((c.mood, c.sticker), (Mood::Angry, Some(Sticker::Angry)));
        assert!(c.shiver_step > 0);
        assert!(c.is_busy());

        // Respects disabled stickers flag while still becoming angry.
        c.on_poke(3500, false);
        assert_eq!((c.mood, c.sticker), (Mood::Angry, None));

        // After cooldown, a gentle poke returns to happy.
        c.on_poke(3500 + POKE_COOLDOWN_MS + 500, true);
        assert_eq!((c.mood, c.sticker), (Mood::Happy, Some(Sticker::Heart)));
    }

    #[test]
    fn gentle_drag_stays_held_while_rapid_shake_makes_dizzy() {
        let mut c = Companion::default();
        c.on_drag_start();
        assert!(c.dragging);
        assert_eq!(c.mood, Mood::Held);

        // Slow careful drag along the bar stays Held and leans gently.
        for _ in 0..5 {
            c.on_drag_move(4.0, 20, true);
        }
        assert_eq!(c.mood, Mood::Held);
        assert!(c.gaze.0 > 0.0);

        // Gentle drop settles happily.
        let settle = c.on_drag_end(true);
        assert!(!c.dragging);
        assert_eq!(c.mood, Mood::Happy);
        assert!(settle > 0 && settle < 2000);

        // Now pick up and shake rapidly back and forth!
        c.on_drag_start();
        for &dx in &[42.0, -45.0, 48.0, -44.0, 50.0] {
            c.on_drag_move(dx, 24, true);
        }
        assert_eq!(c.mood, Mood::Dizzy);
        assert_eq!(c.sticker, Some(Sticker::Dizzy));
        assert!(c.dizzy_step > 0);

        // Releasing after shaking keeps it dizzy briefly before settling.
        let dizzy_ms = c.on_drag_end(true);
        assert!(!c.dragging);
        assert_eq!(c.mood, Mood::Dizzy);
        assert_eq!(c.sticker, Some(Sticker::Dizzy));
        assert!(dizzy_ms >= 2500);
    }

    #[test]
    fn music_dance_choreographs_sway_beats_and_settles_finitely() {
        let mut c = Companion::default();
        let ms = c.start_dance(true, true);
        assert_eq!(c.mood, Mood::Music);
        assert_eq!(c.sticker, Some(Sticker::Music));
        assert!(ms >= 2800);
        assert!(c.is_busy());

        let (mut saw_left, mut saw_right, mut saw_happy_beat, mut frames) = (false, false, false, 0);
        while let Some(pose) = c.dance_pose() {
            if pose.dx < -2.0 && pose.tilt_deg < -5.0 {
                saw_left = true;
            }
            if pose.dx > 2.0 && pose.tilt_deg > 5.0 {
                saw_right = true;
            }
            if pose.happy_beat {
                saw_happy_beat = true;
            }
            let more = c.advance_frame();
            frames += 1;
            assert!(frames <= 80, "music dance must terminate finitely");
            if !more {
                break;
            }
        }
        assert!(saw_left && saw_right && saw_happy_beat);
        assert_eq!(c.dance_step, 0);
        assert!(c.dance_pose().is_none());
    }

    #[test]
    fn weather_classifies_every_condition_and_animates_finitely() {
        let make = |temp, feels, wind, sky, day| Weather { temp, feels, wind, humidity: 55.0, sky, day, air: None, hours: vec![], days: vec![], at: (crate::date::Date::new(2026, 1, 1), 0) };
        assert_eq!(classify_weather(&make(18.0, 18.0, 12.0, Sky::Storm, true)), WeatherMood::Storm);
        assert_eq!(classify_weather(&make(-1.0, -4.0, 10.0, Sky::Snow, true)), WeatherMood::Snow);
        assert_eq!(classify_weather(&make(14.0, 13.0, 14.0, Sky::Rain, true)), WeatherMood::Rain);
        assert_eq!(classify_weather(&make(19.0, 18.0, 36.0, Sky::Partly, true)), WeatherMood::Windy);
        assert_eq!(classify_weather(&make(9.0, 7.0, 8.0, Sky::Clear, true)), WeatherMood::Cold);
        assert_eq!(classify_weather(&make(34.0, 36.0, 6.0, Sky::Clear, true)), WeatherMood::Hot);
        assert_eq!(classify_weather(&make(16.0, 15.0, 4.0, Sky::Fog, true)), WeatherMood::Fog);
        assert_eq!(classify_weather(&make(21.0, 21.0, 8.0, Sky::Partly, true)), WeatherMood::Pleasant);
        assert_eq!(weather_sticker(WeatherMood::Pleasant, true), Sticker::Sun);
        assert_eq!(weather_sticker(WeatherMood::Pleasant, false), Sticker::Moon);
        assert!(!should_react_weather_change(None, WeatherMood::Cold), "initial startup weather load must not trigger a weather reaction");
        assert!(!should_react_weather_change(Some(WeatherMood::Cold), WeatherMood::Cold));
        assert!(should_react_weather_change(Some(WeatherMood::Pleasant), WeatherMood::Rain));

        let mut welcome = Companion::default();
        let welcome_ms = welcome.start_welcome(true);
        assert_eq!((welcome.mood, welcome.sticker), (Mood::Happy, Some(Sticker::Sparkle)));
        assert!(welcome_ms >= 1800 && welcome.idle_anim_step > 0);

        let mut c = Companion::default();
        let ms = c.start_weather(&make(8.0, 6.0, 5.0, Sky::Clear, true), true);
        assert_eq!(c.mood, Mood::Weather(WeatherMood::Cold));
        assert_eq!(c.sticker, Some(Sticker::Cold));
        assert!(ms >= 2800);
        let mut frames = 0;
        while c.advance_frame() {
            frames += 1;
            assert!(frames <= 80, "weather animation must settle finitely");
        }
        assert_eq!(c.weather_step, 0);

        // Without linked weather, autonomous pulses never emit Pulse::Weather.
        let mut no_weather = Companion::default();
        for _ in 0..80 {
            assert_ne!(no_weather.decide_pulse(0, true, true, false), Pulse::Weather);
        }
        // With linked weather, autonomous pulses stay quiet during cooldown, then occasionally emit Pulse::Weather.
        let mut with_weather = Companion::default();
        for _ in 0..(WEATHER_COOLDOWN_PULSES - 1) {
            assert_ne!(with_weather.decide_pulse(0, true, true, true), Pulse::Weather);
        }
        let mut saw_weather = false;
        for _ in 0..120 {
            if with_weather.decide_pulse(0, true, true, true) == Pulse::Weather {
                saw_weather = true;
                break;
            }
        }
        assert!(saw_weather, "occasional weather pulse should fire after cooldown when weather is linked");
    }

    #[test]
    fn thinking_animates_until_reply_then_speaks_and_settles_finitely() {
        let mut c = Companion::default();
        c.start_thinking(true);
        assert!(c.thinking);
        assert_eq!(c.mood, Mood::Thinking);
        assert_eq!(c.sticker, Some(Sticker::Thinking));
        assert!(c.advance_frame());
        assert!(c.think_step > 0);

        let reset = c.finish_thinking(true, true);
        assert!(!c.thinking);
        assert_eq!(c.mood, Mood::Speaking);
        assert_eq!(c.sticker, Some(Sticker::Sparkle));
        assert!(reset >= 2000);
        let mut frames = 0;
        while c.advance_frame() {
            frames += 1;
            assert!(frames <= 60, "speaking animation must settle finitely");
        }
        assert_eq!(c.speak_step, 0);

        c.start_thinking(true);
        c.finish_thinking(false, true);
        assert!(!c.thinking);
        assert_eq!(c.mood, Mood::Surprised);
        assert_eq!(c.sticker, Some(Sticker::Alert));
    }

    #[test]
    fn baseline_mood_reflects_shell_context() {
        assert_eq!(Companion::baseline_mood(false, true, false, true), Mood::Focus);
        assert_eq!(Companion::baseline_mood(true, false, false, true), Mood::Music);
        assert_eq!(Companion::baseline_mood(false, false, true, true), Mood::Calm);
        assert_eq!(Companion::baseline_mood(true, true, true, false), Mood::Calm);
    }

    #[test]
    fn late_night_drowsy_mode_slows_down_and_fights_sleep_while_staying_awake() {
        let mut c = Companion { late_night: true, ..Default::default() };
        assert_eq!(c.mood, Mood::Calm, "resting eyes stay normal at night instead of permanently half-closed");
        assert!(!c.is_sleeping());

        // Late-night intervals are noticeably slower than daytime intervals.
        for _ in 0..20 {
            assert!(c.next_interval_ms() >= 6200);
        }

        // Late-night pulses favor drowsy moments, yawns, and nod-offs without hyperactive giggles or scans.
        let (mut drowsy, mut yawn, mut nod, mut hyper) = (0, 0, 0, 0);
        for _ in 0..250 {
            match c.decide_pulse(0, true, true, false) {
                Pulse::DrowsyMoment => drowsy += 1,
                Pulse::Yawn => yawn += 1,
                Pulse::NodOff => nod += 1,
                Pulse::Giggle | Pulse::ScanAround | Pulse::SurprisedGlance(_) | Pulse::SparkIdea => hyper += 1,
                _ => {}
            }
        }
        assert!(drowsy > 0 && yawn > 0 && nod > 0, "late-night companion should mostly trigger drowsy, yawn, and nod-off reactions");
        assert_eq!(hyper, 0, "late-night companion should calm down instead of hyperactive reactions");

        // Falls genuinely asleep sooner when idle at night (45s instead of 2 min).
        assert_eq!(c.decide_pulse(LATE_NIGHT_IDLE_SLEEP_MS, true, true, false), Pulse::Doze);
        assert!(c.is_sleeping());

        // NodOff animation settles finitely.
        let mut n = Companion { late_night: true, ..Default::default() };
        n.start_nod_off(true);
        assert_eq!(n.mood, Mood::NodOff);
        let mut frames = 0;
        while n.advance_frame() {
            frames += 1;
            assert!(frames <= 60);
        }
        assert_eq!(n.idle_anim_step, 0);
    }

    #[test]
    fn sleeping_companion_ignores_mouse_pulses_and_alerts_until_woken() {
        let mut c = Companion::default();
        assert_eq!(c.decide_pulse(IDLE_SLEEP_MS, true, true, true), Pulse::Doze);
        assert!(c.is_sleeping());
        assert_eq!(c.mood, Mood::Sleepy);
        assert_eq!(c.gaze, (0.0, 0.0));
        assert_eq!(c.target_gaze, (0.0, 0.0));

        // Moving the cursor while asleep must NEVER move sleeping eyes.
        c.look_at(0.9, -0.5);
        assert!(c.is_sleeping());
        assert_eq!(c.target_gaze, (0.0, 0.0));

        // Autonomous pulses, notifications, and passive reactions must NOT fire while asleep.
        for _ in 0..30 {
            assert_eq!(c.decide_pulse(0, true, true, true), Pulse::Doze);
        }
        assert!(c.on_notification(5_000, (-1.0, -0.16), true).is_none());
        c.react(Mood::Wink, Some(Sticker::Sparkle), true);
        assert_eq!(c.mood, Mood::Sleepy);
        assert_eq!(c.sticker, None);

        // Explicitly waking opens eyes first, after which cursor tracking works again.
        c.wake_up(Mood::Calm);
        assert!(!c.is_sleeping());
        assert_eq!(c.mood, Mood::Calm);
        assert!(c.blink_step > 0);
        c.look_at(0.7, -0.2);
        assert_eq!(c.target_gaze, (0.7, -0.2));
    }

    #[test]
    fn sleeping_companion_wakes_automatically_when_user_returns_to_pc() {
        let mut c = Companion::default();
        assert_eq!(c.decide_pulse(IDLE_SLEEP_MS, true, true, false), Pulse::Doze);
        assert!(c.is_sleeping());

        // Still away: stays asleep.
        assert!(!c.wake_on_activity(IDLE_SLEEP_MS + 2000, Mood::Calm));
        assert!(!c.wake_on_activity(WAKE_ACTIVITY_MS, Mood::Calm));
        assert!(c.is_sleeping());

        // User moves mouse or types anywhere on the PC: wakes up with a blink.
        assert!(c.wake_on_activity(400, Mood::Calm));
        assert!(!c.is_sleeping());
        assert_eq!(c.mood, Mood::Calm);
        assert!(c.blink_step > 0);

        // Calling again while already awake is a no-op.
        assert!(!c.wake_on_activity(100, Mood::Calm));
    }

    #[test]
    fn actions_trigger_organic_varied_reactions_or_stay_calm() {
        let mut c = Companion::default();
        let mut reacted = 0usize;
        let mut skipped = 0usize;
        let mut moods = std::collections::HashSet::new();

        for i in 0..40u64 {
            let kind = match i % 5 {
                0 => ActionKind::Launch,
                1 => ActionKind::Close,
                2 => ActionKind::Create,
                3 => ActionKind::System,
                _ => ActionKind::AgentTask,
            };
            c.speak_step = 0;
            c.idle_anim_step = 0;
            if c.on_action(kind, (i + 1) * (ACTION_COOLDOWN_MS + 100), (0.3, -0.35), true).is_some() {
                reacted += 1;
                moods.insert(format!("{:?}", c.mood));
            } else {
                skipped += 1;
            }
        }
        assert!(reacted > 10, "actions should often elicit reactions, got {reacted}");
        assert!(skipped > 0, "for realism, some actions should intentionally not trigger a reaction");
        assert!(moods.len() >= 4, "reactions across actions should be varied, saw {moods:?}");

        // Ambient actions inside cooldown are suppressed so rapid clicks never spam.
        let now = 500_000;
        let _ = c.on_action(ActionKind::Launch, now, (0.0, -0.3), true);
        assert!(c.on_action(ActionKind::System, now + 400, (0.0, -0.3), true).is_none());

        // AgentTask clears thinking even when it chooses to stay calm.
        c.thinking = true;
        c.think_step = 10;
        let _ = c.on_action(ActionKind::AgentTask, now + 500, (0.0, -0.2), true);
        assert!(!c.thinking);
        assert_eq!(c.think_step, 0);
    }

    #[test]
    fn notification_glances_toward_message_only_when_alerting_with_yellow_sticker() {
        // Direction math handles left, right, centered, and bottom/top bar edges.
        assert_eq!(notification_gaze(500.0, 320.0, true), (-1.0, -0.16));
        assert_eq!(notification_gaze(500.0, 740.0, true), (1.0, -0.16));
        assert_eq!(notification_gaze(500.0, 740.0, false), (1.0, 0.16));
        assert_eq!(notification_gaze(500.0, 501.0, true), (0.0, -0.22));

        // 2D notification gaze tracks vertical and diagonal directions accurately for floating companions.
        let down = notification_gaze_2d(1600.0, 100.0, 1600.0, 900.0);
        assert!(down.0.abs() < 0.05 && down.1 > 0.85, "down = {down:?}");
        let up = notification_gaze_2d(1600.0, 900.0, 1600.0, 100.0);
        assert!(up.0.abs() < 0.05 && up.1 < -0.85, "up = {up:?}");
        let diag = notification_gaze_2d(100.0, 900.0, 1600.0, 100.0);
        assert!(diag.0 > 0.7 && diag.1 < -0.35, "diag = {diag:?}");
        assert_eq!(notification_gaze_2d(500.0, 500.0, 501.0, 501.0), (0.0, -0.22));

        // Intermittent cursor watch: short burst then relaxes and rests instead of staring forever.
        let mut w = Companion::default();
        w.start_cursor_watch(1_000);
        assert!(w.is_watching_cursor(1_000));
        assert_eq!(w.poll_cursor_watch(1_500, true), CursorWatch::Follow);
        let until = w.cursor_watch_until_ms;
        assert_eq!(w.poll_cursor_watch(until + 1, false), CursorWatch::Relax);
        assert!(!w.is_watching_cursor(until + 1));
        assert_eq!(w.poll_cursor_watch(until + 500, true), CursorWatch::Ignore);

        // Random wander glances perform small finite micro-saccades around the anchor, then settle;
        // direct `look_at` (cursor/games/alerts) cancels micro-saccades immediately.
        let mut s = Companion::default();
        s.start_wander_gaze(0.5, -0.2);
        let mut saw_shift = false;
        for _ in 0..80 {
            let more = s.advance_frame();
            let d = (s.target_gaze.0 - 0.5).hypot(s.target_gaze.1 - -0.2);
            assert!(d < 0.22, "micro-saccade stayed tight around anchor: d={d}");
            if d > 0.01 {
                saw_shift = true;
            }
            if !more {
                break;
            }
        }
        assert!(saw_shift, "expected subtle micro-saccade shifts during random glance");
        assert_eq!(s.wander_steps, 0, "micro-saccades must terminate cleanly");
        s.start_wander_gaze(-0.4, 0.1);
        s.look_at(0.8, 0.3);
        assert_eq!(s.wander_steps, 0);
        assert_eq!(s.target_gaze, (0.8, 0.3));

        // Disabled stickers never trigger a notification glance.
        let mut quiet = Companion::default();
        assert!(quiet.on_notification(1_000, (-1.0, -0.16), false).is_none());
        assert_eq!(quiet.target_gaze, (0.0, 0.0));
        assert_eq!(quiet.sticker, None);

        // First notification alerts with yellow `!` and glances left toward the pill.
        let mut c = Companion::default();
        let ms = c.on_notification(1_000, notification_gaze(600.0, 300.0, true), true);
        assert!(ms.is_some());
        assert_eq!(c.mood, Mood::Surprised);
        assert_eq!(c.sticker, Some(Sticker::Alert));
        assert_eq!(c.target_gaze, (-1.0, -0.16));
        assert!(c.is_busy());

        // Clears alert sticker; a rapid follow-up inside cooldown stays unbothered (no sticker, no gaze change).
        c.sticker = None;
        c.mood = Mood::Calm;
        c.target_gaze = (0.0, 0.0);
        assert!(c.on_notification(1_000 + ALERT_COOLDOWN_MS - 500, (1.0, -0.16), true).is_none());
        assert_eq!(c.sticker, None);
        assert_eq!(c.target_gaze, (0.0, 0.0));

        // Between cooldown and quiet gap, companion selectively decides whether to notice,
        // and NEVER changes gaze without also showing Sticker::Alert.
        let (mut noticed, mut ignored) = (0, 0);
        let mut t = 1_000 + ALERT_COOLDOWN_MS + 1_000;
        for _ in 0..30 {
            c.sticker = None;
            c.mood = Mood::Calm;
            c.target_gaze = (0.0, 0.0);
            if c.on_notification(t, (1.0, -0.16), true).is_some() {
                assert_eq!(c.sticker, Some(Sticker::Alert));
                assert_eq!(c.target_gaze, (1.0, -0.16));
                noticed += 1;
            } else {
                assert_eq!(c.sticker, None);
                assert_eq!(c.target_gaze, (0.0, 0.0));
                ignored += 1;
            }
            t += ALERT_COOLDOWN_MS + 1_000;
        }
        assert!(noticed > 0 && ignored > 0, "companion should organically choose whether to notice");

        // After a quiet stretch, moving the pill to the right makes it glance right.
        c.sticker = None;
        c.mood = Mood::Calm;
        c.target_gaze = (0.0, 0.0);
        assert!(c.on_notification(t + ALERT_QUIET_MS + 1_000, notification_gaze(300.0, 620.0, true), true).is_some());
        assert_eq!(c.sticker, Some(Sticker::Alert));
        assert_eq!(c.target_gaze, (1.0, -0.16));
    }

    #[test]
    fn filters_whatsapp_and_voice_notes_from_music_reactions() {
        // Messaging apps (desktop & web) and voice notes must never trigger dancing.
        assert!(!is_music_track("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App", "Contact", "", 9.0, false));
        assert!(!is_music_track("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App", "Voice note", "Friend", 120.0, true));
        assert!(!is_music_track("Chrome", "(2) WhatsApp", "web.whatsapp.com", 18.0, false));
        assert!(!is_music_track("msedge.exe", "WhatsApp", "", 45.0, false));
        assert!(!is_music_track("Telegram.TelegramDesktop", "Voice message", "", 35.0, false));
        assert!(!is_music_track("Chrome", "Discord | #general", "discord.com", 14.0, false));
        assert!(!is_music_track("MediaPlayer.exe", "PTT-20261228-WA0004.opus", "", 52.0, false));
        assert!(!is_music_track("Chrome", "رسالة صوتية", "", 22.0, false));
        assert!(!is_music_track("Chrome", "", "", 12.0, false));
        assert!(!is_music_track("Chrome", "Instagram", "", 11.0, false));

        // Real music players and browser music tabs still dance — even with song titles like "The Messenger".
        assert!(is_music_track("Spotify.exe", "The Messenger", "Linkin Park", 181.0, true));
        assert!(is_music_track("Chrome", "Campfire", "Arozin Sabyh", 180.0, true));
        assert!(is_music_track("Chrome", "The Messenger", "Linkin Park", 181.0, false));
        assert!(is_music_track("vlc.exe", "track01.mp3", "", 195.0, false));
        assert!(is_music_track("Spotify.exe", "Intro", "Artist", 22.0, true));
    }

    #[test]
    fn music_dances_organically_without_spamming_on_rapid_track_skips() {
        // Skipping rapidly through 12 songs in 6 seconds must trigger at most 1 dance (never every skip).
        let mut c = Companion::default();
        let mut rapid_dances = 0;
        for i in 0..12u64 {
            c.dance_step = 0;
            c.mood = Mood::Calm;
            c.sticker = None;
            if c.on_music_change(1_000 + i * 500, i == 0, true).is_some() {
                rapid_dances += 1;
            }
        }
        assert!(rapid_dances <= 1, "rapidly skipping tracks must not spam dances");

        // Across many song starts outside cooldown, it dances sometimes and stays chill other times (not a rigid rule).
        let (mut danced_start, mut skipped_start) = (0, 0);
        let mut t = 100_000u64;
        for _ in 0..40 {
            c.dance_step = 0;
            c.mood = Mood::Calm;
            c.sticker = None;
            if c.on_music_change(t, true, true).is_some() {
                danced_start += 1;
            } else {
                skipped_start += 1;
            }
            t += MUSIC_DANCE_COOLDOWN_MS + 1_000;
        }
        assert!(danced_start > 0 && skipped_start > 0, "song starts should react organically rather than 100% deterministically");

        // Mid-song pulses spontaneously dance after cooldown, and stay quiet during cooldown or sleep.
        let mut mid_dances = 0;
        for _ in 0..30 {
            c.dance_step = 0;
            c.mood = Mood::Calm;
            c.sticker = None;
            if c.maybe_mid_song_dance(t, true).is_some() {
                mid_dances += 1;
                // Immediately after dancing, cooldown blocks another dance.
                c.dance_step = 0;
                c.mood = Mood::Calm;
                assert!(c.maybe_mid_song_dance(t + 5_000, true).is_none());
            }
            t += MUSIC_DANCE_COOLDOWN_MS + 1_000;
        }
        assert!(mid_dances > 0, "companion should spontaneously dance mid-song");

        // Sleeping companion never dances to music.
        c.asleep = true;
        c.mood = Mood::Sleepy;
        assert!(c.on_music_change(t + MUSIC_DANCE_COOLDOWN_MS + 1_000, true, true).is_none());
        assert!(c.maybe_mid_song_dance(t + MUSIC_DANCE_COOLDOWN_MS + 1_000, true).is_none());
    }

    #[test]
    fn autonomous_pulses_produce_varied_reactions_and_settle_finitely() {
        let mut c = Companion::default();
        let (mut smile, mut wink, mut curious, mut giggle, mut scan, mut yawn, mut surprised, mut idea) = (0, 0, 0, 0, 0, 0, 0, 0);
        for _ in 0..400 {
            match c.decide_pulse(0, true, true, false) {
                Pulse::WarmSmile(_) => smile += 1,
                Pulse::PlayfulWink => wink += 1,
                Pulse::CuriousTilt(_) => curious += 1,
                Pulse::Giggle => giggle += 1,
                Pulse::ScanAround => scan += 1,
                Pulse::Yawn => yawn += 1,
                Pulse::SurprisedGlance(_) => surprised += 1,
                Pulse::SparkIdea => idea += 1,
                _ => {}
            }
        }
        assert!(smile > 0 && wink > 0 && curious > 0 && giggle > 0 && scan > 0 && yawn > 0 && surprised > 0 && idea > 0, "companion should spontaneously express a wide variety of moods");

        // When reactions are disabled, autonomous pulses only blink or glance calmly.
        let mut calm = Companion::default();
        for _ in 0..120 {
            assert!(matches!(calm.decide_pulse(0, true, false, true), Pulse::Blink | Pulse::DoubleBlink | Pulse::GlanceCursor | Pulse::LookAround(_, _)));
        }

        // Every autonomous animation settles in finite frames so idle CPU stays 0%.
        for run in [
            |x: &mut Companion| {
                x.start_smile(true, true);
            },
            |x: &mut Companion| {
                x.start_giggle(true);
            },
            |x: &mut Companion| {
                x.start_scan();
            },
            |x: &mut Companion| {
                x.start_yawn(false);
            },
        ] {
            let mut x = Companion::default();
            run(&mut x);
            assert!(x.idle_anim_step > 0);
            let mut frames = 0;
            while x.advance_frame() {
                frames += 1;
                assert!(frames <= 60, "autonomous animation must settle finitely");
            }
            assert_eq!(x.idle_anim_step, 0);
        }

        // User pokes immediately interrupt autonomous idle animations.
        let mut inter = Companion::default();
        inter.start_scan();
        assert!(inter.idle_anim_step > 0);
        inter.on_poke(1_000, true);
        assert_eq!(inter.idle_anim_step, 0);
        assert_eq!(inter.mood, Mood::Happy);
    }

    #[test]
    fn focus_stays_calm_and_celebrates_when_timer_finishes() {
        let mut c = Companion::default();
        let ms = c.start_focus(true);
        assert!(ms >= 2000);
        assert_eq!(c.mood, Mood::Focus);
        assert_eq!(c.sticker, Some(Sticker::Focus));

        // While in Focus mode, autonomous pulses stay calm (only blinks / quiet glances).
        for _ in 0..100 {
            let p = c.decide_pulse(0, true, true, true);
            assert!(matches!(p, Pulse::Blink | Pulse::DoubleBlink | Pulse::GlanceCursor | Pulse::LookAround(_, _)), "unexpected distracting pulse {p:?} during focus");
        }

        // Finishing a Focus session triggers the Party celebration and settles in finite frames.
        let reset = c.on_timer_done(true, true);
        assert!(reset >= 3000);
        assert_eq!(c.mood, Mood::Celebrate);
        assert_eq!(c.sticker, Some(Sticker::Party));
        assert!(c.is_busy());
        let mut frames = 0;
        while c.advance_frame() {
            frames += 1;
            assert!(frames <= 64, "celebration animation must settle finitely");
        }
        assert_eq!(c.idle_anim_step, 0);
    }

    #[test]
    fn floating_pill_panel_and_sticker_stay_within_screen_bounds() {
        // Default negative coordinates place the pill cleanly near bottom-right.
        let def = floating_pill_rect(1920.0, 1080.0, 58.0, 40.0, -1.0, -1.0, 10.0);
        assert!(def.x > 1700.0 && def.right() <= 1910.0 && def.y > 900.0 && def.bottom() <= 1070.0);

        // Out-of-bounds coordinates clamp inside the margin.
        let clamped = floating_pill_rect(1920.0, 1080.0, 58.0, 40.0, -50.0, 5000.0, 10.0);
        assert!(clamped.x >= 10.0 && clamped.bottom() <= 1070.0);
        let moved = floating_pill_rect(1920.0, 1080.0, 58.0, 40.0, 2000.0, 2.0, 10.0);
        assert_eq!((moved.x, moved.y), (1852.0, 10.0));

        // Panel opens above a low anchor, below a top anchor, and respects saved custom position.
        let above = floating_panel_rect(1920.0, 1080.0, 436.0, 496.0, def, None, 10.0);
        assert!(above.bottom() < def.y);
        let below = floating_panel_rect(1920.0, 1080.0, 436.0, 496.0, moved, None, 10.0);
        assert!(below.y > moved.bottom());
        let saved = floating_panel_rect(1920.0, 1080.0, 436.0, 496.0, def, Some((100.0, 120.0)), 10.0);
        assert_eq!((saved.x, saved.y), (100.0, 120.0));

        // Sticker flips below the pill when the pill sits at the top edge of the screen.
        let st_top = sticker_rect(1920.0, 1080.0, moved, 40.0, 28.0, 8.0, 8.0);
        assert!(st_top.y >= moved.bottom());
        let st_bot = sticker_rect(1920.0, 1080.0, def, 40.0, 28.0, 8.0, 8.0);
        assert!(st_bot.bottom() <= def.y);

        // Keyboard nudging moves smoothly by step increments and clamps cleanly within screen margins.
        assert_eq!(nudge_position((100.0, 100.0), (1, -1), 32.0, (1920.0, 1080.0), (58.0, 40.0), 10.0), (132.0, 68.0));
        assert_eq!(nudge_position((12.0, 12.0), (-1, -1), 32.0, (1920.0, 1080.0), (58.0, 40.0), 10.0), (10.0, 10.0));
        assert_eq!(nudge_position((1850.0, 1030.0), (1, 1), 32.0, (1920.0, 1080.0), (58.0, 40.0), 10.0), (1852.0, 1030.0));

        // Floating pill follows a moved chat panel below it when space allows, or flips above near the bottom edge.
        let pill_below = pill_for_panel(1920.0, 1080.0, 58.0, 40.0, saved, 10.0);
        assert_eq!((pill_below.y, pill_below.cx().round()), (saved.bottom() + 12.0, saved.cx().round()));
        let low_panel = rect(400.0, 574.0, 436.0, 496.0);
        let pill_above = pill_for_panel(1920.0, 1080.0, 58.0, 40.0, low_panel, 10.0);
        assert_eq!(pill_above.bottom(), low_panel.y - 12.0);

        // Undock / dock thresholds carry hysteresis and cross-screen support.
        assert!(!should_undock_from_bar(48.0, 54.0, true));
        assert!(!should_undock_from_bar(72.0, 54.0, true));
        assert!(should_undock_from_bar(77.0, 54.0, true));
        assert!(should_undock_from_bar(20.0, 54.0, false));
        assert!(should_dock_on_bar(40.0, 54.0, 500.0, Some((400.0, 900.0)), false));
        assert!(should_dock_on_bar(40.0, 54.0, 370.0, Some((400.0, 900.0)), false));
        assert!(!should_dock_on_bar(40.0, 54.0, 120.0, Some((400.0, 900.0)), false));
        assert!(should_dock_on_bar(40.0, 54.0, 120.0, Some((400.0, 900.0)), true));
        assert!(!should_dock_on_bar(80.0, 54.0, 500.0, Some((400.0, 900.0)), true));
    }
}
