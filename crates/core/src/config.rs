//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(
    /// How the bar is shaped: separated floating islands, one floating dock (macOS style), or a full-width edge-to-edge bar (Windows 11 style).
    BarStyle { Islands, Dock, Full }
);
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });
choice!(
    /// Colour theme of the taskbar companion's vector eyes.
    CompanionStyle { Accent, Classic, Vivid }
);
choice!(
    /// AI backend provider for the taskbar companion chat panel.
    CompanionProvider { BuiltIn, Ollama, Gemini, OpenAi }
);

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Companion,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
    Phone,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Companion,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
        Island::Phone,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

/// One of the four main tiles at the top of quick settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuickTile {
    Network,
    Bluetooth,
    Sound,
    Power,
    MobileHotspot,
    NearbySharing,
    WiredDisplay,
    Project,
    NightLight,
    Quiet,
}

impl QuickTile {
    pub const DEFAULT: [QuickTile; 4] = [QuickTile::Network, QuickTile::Bluetooth, QuickTile::Sound, QuickTile::Power];
    pub const ALL: &'static [QuickTile] = &[
        QuickTile::Network,
        QuickTile::Bluetooth,
        QuickTile::Sound,
        QuickTile::Power,
        QuickTile::MobileHotspot,
        QuickTile::NearbySharing,
        QuickTile::WiredDisplay,
        QuickTile::Project,
        QuickTile::NightLight,
        QuickTile::Quiet,
    ];
}

/// One of the eight shortcut tiles below the sliders in quick settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuickShortcut {
    Quiet,
    Focus,
    Theme,
    Screenshot,
    ColorPicker,
    NightLight,
    Cast,
    Accessibility,
    CopyText,
    Record,
    Clipboard,
    Desktops,
    TaskManager,
    Calculator,
    Lock,
    Project,
    Emoji,
    PenMenu,
    TouchKeyboard,
}

impl QuickShortcut {
    pub const DEFAULT: [QuickShortcut; 8] = [
        QuickShortcut::Quiet,
        QuickShortcut::Focus,
        QuickShortcut::Theme,
        QuickShortcut::Screenshot,
        QuickShortcut::ColorPicker,
        QuickShortcut::NightLight,
        QuickShortcut::Cast,
        QuickShortcut::Accessibility,
    ];
    pub const ALL: &'static [QuickShortcut] = &[
        QuickShortcut::Quiet,
        QuickShortcut::Focus,
        QuickShortcut::Theme,
        QuickShortcut::Screenshot,
        QuickShortcut::CopyText,
        QuickShortcut::Record,
        QuickShortcut::ColorPicker,
        QuickShortcut::NightLight,
        QuickShortcut::Cast,
        QuickShortcut::Accessibility,
        QuickShortcut::Clipboard,
        QuickShortcut::Emoji,
        QuickShortcut::PenMenu,
        QuickShortcut::TouchKeyboard,
        QuickShortcut::Desktops,
        QuickShortcut::Project,
        QuickShortcut::TaskManager,
        QuickShortcut::Calculator,
        QuickShortcut::Lock,
    ];
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub companion: CompanionCfg,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    pub bar_style: BarStyle,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// Optional system-tray utility icons shown on the bar's status island.
    pub emoji_icon: bool,
    pub pen_icon: bool,
    pub touch_keyboard_icon: bool,
    /// The four main tiles at the top of quick settings, left-to-right, top-to-bottom.
    pub quick_tiles: Vec<QuickTile>,
    /// The eight shortcut tiles below the sliders in quick settings, left-to-right, top-to-bottom.
    pub quick_shortcuts: Vec<QuickShortcut>,
}

impl Bar {
    /// Adds an optional island to the bar while keeping `ShowDesktop` pinned at its outer edge.
    pub fn add_island(&mut self, i: Island) {
        if self.order.contains(&i) {
            return;
        }
        if i != Island::ShowDesktop && self.order.last() == Some(&Island::ShowDesktop) {
            let at = self.order.len() - 1;
            self.order.insert(at, i);
        } else {
            self.order.push(i);
        }
    }

    /// Keeps `ShowDesktop` pinned to whichever outer edge of the bar (far left or far right) it sits on.
    pub fn pin_show_desktop_to_edge(&mut self) {
        let Some(pos) = self.order.iter().position(|i| *i == Island::ShowDesktop) else { return };
        let last = self.order.len() - 1;
        if pos == 0 || pos == last {
            return;
        }
        let mid = self.order.iter().position(|i| *i == Island::Pill).unwrap_or(self.order.len() / 2);
        self.order.remove(pos);
        if pos < mid {
            self.order.insert(0, Island::ShowDesktop);
        } else {
            self.order.push(Island::ShowDesktop);
        }
    }

    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }

    pub fn quick_tile(&self, slot: usize) -> QuickTile {
        self.quick_tiles.get(slot).copied().unwrap_or_else(|| QuickTile::DEFAULT[slot.min(QuickTile::DEFAULT.len() - 1)])
    }

    /// Assigns `tile` to `slot` (`0..4`). If `tile` is already placed in another slot, swaps the two slots.
    pub fn set_quick_tile(&mut self, slot: usize, tile: QuickTile) {
        self.repair_quick_tiles();
        if slot >= QuickTile::DEFAULT.len() {
            return;
        }
        if let Some(other) = self.quick_tiles.iter().position(|t| *t == tile) {
            self.quick_tiles.swap(slot, other);
        } else {
            self.quick_tiles[slot] = tile;
        }
    }

    pub fn reset_quick_tiles(&mut self) {
        self.quick_tiles = QuickTile::DEFAULT.to_vec();
    }

    /// Ensures exactly four unique tiles exist, padding missing slots from defaults.
    pub fn repair_quick_tiles(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.quick_tiles.retain(|t| seen.insert(*t));
        self.quick_tiles.truncate(QuickTile::DEFAULT.len());
        for fallback in QuickTile::DEFAULT {
            if self.quick_tiles.len() >= QuickTile::DEFAULT.len() {
                break;
            }
            if seen.insert(fallback) {
                self.quick_tiles.push(fallback);
            }
        }
    }

    pub fn quick_shortcut(&self, slot: usize) -> QuickShortcut {
        self.quick_shortcuts.get(slot).copied().unwrap_or_else(|| QuickShortcut::DEFAULT[slot.min(QuickShortcut::DEFAULT.len() - 1)])
    }

    /// Assigns `tile` to shortcut `slot` (`0..8`), swapping slots if `tile` is already placed elsewhere.
    pub fn set_quick_shortcut(&mut self, slot: usize, tile: QuickShortcut) {
        self.repair_quick_shortcuts();
        if slot >= QuickShortcut::DEFAULT.len() {
            return;
        }
        if let Some(other) = self.quick_shortcuts.iter().position(|t| *t == tile) {
            self.quick_shortcuts.swap(slot, other);
        } else {
            self.quick_shortcuts[slot] = tile;
        }
    }

    pub fn reset_quick_shortcuts(&mut self) {
        self.quick_shortcuts = QuickShortcut::DEFAULT.to_vec();
    }

    /// Ensures exactly eight unique shortcut tiles exist, padding missing slots from defaults.
    pub fn repair_quick_shortcuts(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.quick_shortcuts.retain(|t| seen.insert(*t));
        self.quick_shortcuts.truncate(QuickShortcut::DEFAULT.len());
        for fallback in QuickShortcut::DEFAULT {
            if self.quick_shortcuts.len() >= QuickShortcut::DEFAULT.len() {
                break;
            }
            if seen.insert(fallback) {
                self.quick_shortcuts.push(fallback);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    /// Hide Windows' own native toast banners while Smooth displays notifications.
    pub hide_windows_banners: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanionCfg {
    /// Follow the mouse cursor with its eyes.
    pub follow_mouse: bool,
    /// Show floating reaction stickers above the companion island.
    pub stickers: bool,
    /// Automatically react to music, focus sessions, notifications, and idle time.
    pub reactions: bool,
    /// Colour palette for the companion's vector eyes.
    pub style: CompanionStyle,
    /// AI backend provider (local Ollama by default, or Gemini / OpenAI-compatible).
    pub provider: CompanionProvider,
    /// Model name; empty uses a sensible default for the selected provider.
    pub model: String,
    /// Base URL; empty uses the default endpoint for the selected provider.
    pub endpoint: String,
    /// API key for cloud providers (stored locally in config.toml; never needed for local Ollama).
    pub api_key: String,
    /// Optional custom system prompt for the companion assistant.
    pub system_prompt: String,
    /// Save non-error companion chat history locally in `chat.json` across restarts.
    pub save_history: bool,
    /// Float the companion pill and its chat window freely anywhere above the screen.
    pub floating: bool,
    /// Exclude the overlay window from screen sharing, recording, and capture (`WDA_EXCLUDEFROMCAPTURE`).
    pub hide_from_capture: bool,
    /// Pass mouse hover and clicks straight through the floating companion and its chat window (`WS_EX_TRANSPARENT`).
    pub click_through: bool,
    /// Saved logical position of the floating companion pill (`< 0.0` uses the default corner).
    pub float_x: f32,
    pub float_y: f32,
    /// Optional saved logical position of the floating companion chat window.
    pub panel_x: Option<f32>,
    pub panel_y: Option<f32>,
}

impl Default for CompanionCfg {
    fn default() -> Self {
        Self {
            follow_mouse: true,
            stickers: true,
            reactions: true,
            style: CompanionStyle::Accent,
            provider: CompanionProvider::BuiltIn,
            model: String::new(),
            endpoint: String::new(),
            api_key: String::new(),
            system_prompt: String::new(),
            save_history: true,
            floating: false,
            hide_from_capture: true,
            click_through: false,
            float_x: -1.0,
            float_y: -1.0,
            panel_x: None,
            panel_y: None,
        }
    }
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            bar_style: BarStyle::Islands,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Companion, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
            emoji_icon: false,
            pen_icon: false,
            touch_keyboard_icon: false,
            quick_tiles: QuickTile::DEFAULT.to_vec(),
            quick_shortcuts: QuickShortcut::DEFAULT.to_vec(),
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, hide_windows_banners: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            companion: section(&t, "companion"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes || self.bar.order.contains(&Island::Phone)
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.bar.pin_show_desktop_to_edge();
        self.bar.repair_quick_tiles();
        self.bar.repair_quick_shortcuts();
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
    /// Validates and parses an imported `settings.toml` text, rejecting empty or non-TOML files so
    /// a corrupt import cannot overwrite the user's configuration.
    pub fn import(text: &str) -> Option<Config> {
        if text.trim().is_empty() {
            return None;
        }
        text.parse::<toml::Table>().ok()?;
        Some(Config::parse(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }

    #[test]
    fn quick_tiles_replace_swap_repair_and_round_trip() {
        let mut c = Config::default();
        assert_eq!(c.bar.quick_tiles, QuickTile::DEFAULT);

        // Replace Power (slot 3) with Project.
        c.bar.set_quick_tile(3, QuickTile::Project);
        assert_eq!(c.bar.quick_tiles, [QuickTile::Network, QuickTile::Bluetooth, QuickTile::Sound, QuickTile::Project]);

        // Picking an already-placed tile swaps the two slots without creating duplicates.
        c.bar.set_quick_tile(1, QuickTile::Project);
        assert_eq!(c.bar.quick_tiles, [QuickTile::Network, QuickTile::Project, QuickTile::Sound, QuickTile::Bluetooth]);

        // TOML round-trip keeps the custom layout.
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(saved.bar.quick_tiles, c.bar.quick_tiles);

        // Duplicate, short, or extra lists are repaired to four unique tiles.
        let dup = Config::parse("[bar]\nquick_tiles = [\"project\", \"project\"]\n");
        assert_eq!(dup.bar.quick_tiles, [QuickTile::Project, QuickTile::Network, QuickTile::Bluetooth, QuickTile::Sound]);

        let extra = Config::parse("[bar]\nquick_tiles = [\"mobile-hotspot\", \"nearby-sharing\", \"wired-display\", \"project\", \"power\"]\n");
        assert_eq!(extra.bar.quick_tiles, [QuickTile::MobileHotspot, QuickTile::NearbySharing, QuickTile::WiredDisplay, QuickTile::Project]);

        // An unknown tile name falls back cleanly without wiping other bar settings.
        let bad = Config::parse("[bar]\nmagnify = false\nquick_tiles = [\"network\", \"bogus\"]\n");
        assert!(!bad.bar.magnify);
        assert_eq!(bad.bar.quick_tiles, QuickTile::DEFAULT);

        // Reset restores the default four tiles.
        c.bar.reset_quick_tiles();
        assert_eq!(c.bar.quick_tiles, QuickTile::DEFAULT);
    }

    #[test]
    fn quick_shortcuts_replace_swap_repair_and_round_trip() {
        let mut c = Config::default();
        assert_eq!(c.bar.quick_shortcuts, QuickShortcut::DEFAULT);

        // Replace Cast (slot 6) and Accessibility (slot 7) with CopyText and Record.
        c.bar.set_quick_shortcut(6, QuickShortcut::CopyText);
        c.bar.set_quick_shortcut(7, QuickShortcut::Record);
        assert_eq!(c.bar.quick_shortcut(6), QuickShortcut::CopyText);
        assert_eq!(c.bar.quick_shortcut(7), QuickShortcut::Record);

        // Input-panel shortcuts (Emoji, Pen menu, Touch keyboard) and bar tray icon toggles round-trip cleanly.
        c.bar.set_quick_shortcut(0, QuickShortcut::Emoji);
        c.bar.set_quick_shortcut(1, QuickShortcut::PenMenu);
        c.bar.set_quick_shortcut(2, QuickShortcut::TouchKeyboard);
        c.bar.emoji_icon = true;
        c.bar.pen_icon = true;
        c.bar.touch_keyboard_icon = true;

        // Picking an already-placed shortcut swaps the two slots without duplicates.
        c.bar.set_quick_shortcut(3, QuickShortcut::CopyText);
        assert_eq!(c.bar.quick_shortcut(3), QuickShortcut::CopyText);
        assert_eq!(c.bar.quick_shortcut(6), QuickShortcut::Screenshot);

        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(saved.bar.quick_shortcuts, c.bar.quick_shortcuts);
        assert!(saved.bar.emoji_icon && saved.bar.pen_icon && saved.bar.touch_keyboard_icon);

        // Duplicates, short lists, and excess items are repaired to eight unique shortcuts.
        let dup = Config::parse("[bar]\nquick_shortcuts = [\"copy-text\", \"copy-text\", \"record\"]\n");
        assert_eq!(dup.bar.quick_shortcuts.len(), 8);
        assert_eq!(&dup.bar.quick_shortcuts[..2], &[QuickShortcut::CopyText, QuickShortcut::Record]);
        assert_eq!(dup.bar.quick_shortcuts.iter().collect::<std::collections::HashSet<_>>().len(), 8);

        let bad = Config::parse("[bar]\nmagnify = false\nquick_shortcuts = [\"copy-text\", \"unknown\"]\n");
        assert!(!bad.bar.magnify);
        assert_eq!(bad.bar.quick_shortcuts, QuickShortcut::DEFAULT);

        c.bar.reset_quick_shortcuts();
        assert_eq!(c.bar.quick_shortcuts, QuickShortcut::DEFAULT);
    }

    #[test]
    fn companion_settings_round_trip_and_default_cleanly() {
        let mut c = Config::default();
        assert!(c.bar.order.contains(&Island::Companion), "companion should be enabled on the taskbar by default");
        assert!(c.companion.follow_mouse && c.companion.stickers && c.companion.reactions);
        assert_eq!(c.companion.style, CompanionStyle::Accent);
        assert_eq!(c.companion.provider, CompanionProvider::BuiltIn);
        c.companion.style = CompanionStyle::Vivid;
        c.companion.provider = CompanionProvider::Gemini;
        c.companion.model = "gemini-2.5-flash".into();
        c.companion.endpoint = "https://generativelanguage.googleapis.com".into();
        c.companion.api_key = "demo-key".into();
        c.companion.system_prompt = "Reply briefly.".into();
        c.companion.save_history = false;
        c.companion.stickers = false;
        c.companion.floating = true;
        c.companion.hide_from_capture = false;
        c.companion.click_through = true;
        c.companion.float_x = 420.0;
        c.companion.float_y = 180.0;
        c.companion.panel_x = Some(300.0);
        c.companion.panel_y = Some(240.0);
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!(saved.companion, c.companion);
        assert!(saved.bar.order.contains(&Island::Companion));
    }

    #[test]
    fn bar_style_round_trips_and_defaults_to_islands() {
        let mut c = Config::default();
        assert_eq!(c.look.bar_style, BarStyle::Islands);
        for style in [BarStyle::Islands, BarStyle::Dock, BarStyle::Full] {
            c.look.bar_style = style;
            let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
            assert_eq!(saved.look.bar_style, style);
        }
        // Unknown values fall back cleanly to Islands.
        let bad = Config::parse("[look]\nbar_style = \"floating-banana\"\n");
        assert_eq!(bad.look.bar_style, BarStyle::Islands);
    }

    #[test]
    fn show_desktop_stays_pinned_at_outer_edge_when_adding_islands() {
        let mut c = Config::default();
        c.bar.add_island(Island::ShowDesktop);
        assert_eq!(c.bar.order.last(), Some(&Island::ShowDesktop));

        // Adding new islands never pushes ShowDesktop into the middle.
        c.bar.add_island(Island::ScreenTime);
        c.bar.add_island(Island::Phone);
        c.repair();
        assert_eq!(c.bar.order.last(), Some(&Island::ShowDesktop));
        assert!(c.bar.order.contains(&Island::ScreenTime));
        assert!(c.bar.order.contains(&Island::Phone));

        // If ShowDesktop was on the right half in an older config, repair moves it back to the far right.
        c.bar.order.push(Island::Wallpaper);
        c.repair();
        assert_eq!(c.bar.order.last(), Some(&Island::ShowDesktop));

        // When moved to the left half, ShowDesktop snaps to the far left and stays there as islands are added.
        c.bar.order.retain(|i| *i != Island::ShowDesktop);
        c.bar.order.insert(1, Island::ShowDesktop);
        c.repair();
        assert_eq!(c.bar.order.first(), Some(&Island::ShowDesktop));
        c.bar.add_island(Island::Github);
        c.repair();
        assert_eq!(c.bar.order.first(), Some(&Island::ShowDesktop));
        assert_eq!(c.bar.order.last(), Some(&Island::Github));
    }

    #[test]
    fn the_phone_is_off_until_asked_for() {
        let mut c = Config::default();
        assert!(!c.bar.order.contains(&Island::Phone));
        (c.home.notifications, c.alerts.in_pill, c.alerts.codes) = (false, false, false);
        assert!(!c.reads_notifications());
        c.bar.order.push(Island::Phone);
        assert!(c.reads_notifications());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn import_validates_toml_and_round_trips() {
        assert_eq!(Config::import(""), None);
        assert_eq!(Config::import("   \n  "), None);
        assert_eq!(Config::import("not valid toml = ["), None);
        let mut c = Config::default();
        c.look.bar_style = BarStyle::Dock;
        c.general.week_starts_monday = true;
        let text = toml::to_string_pretty(&c).unwrap();
        let imported = Config::import(&text).unwrap();
        assert_eq!(imported.look.bar_style, BarStyle::Dock);
        assert!(imported.general.week_starts_monday);
    }
}
