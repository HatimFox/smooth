//! Pure-Rust, zero-dependency, 0%-idle-CPU offline Smooth Assistant & Desktop Agent.
//!
//! Combines:
//! 1. An allowlisted natural-language **Command Agent** (Arabic & English, including compound
//!    commands) that directly adjusts Smooth's taskbar, appearance, timers, volume, brightness,
//!    virtual desktops, and companion settings with instant Undo support.
//! 2. A **TF-IDF + cosine similarity** retrieval engine over a built-in bilingual Smooth
//!    Knowledge Base, plus instant math evaluation (`crate::calc`) and personalized greetings.
use crate::ai_chat::is_mostly_arabic;
use crate::config::{Backing, CompanionStyle, Config, Edge, Hide, Island, Theme};
use crate::knowledge::KB;
use std::collections::HashMap;

/// Optional bar utility icons that the agent can toggle on `Island::Status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayIconKind {
    Emoji,
    PenMenu,
    TouchKeyboard,
}

/// Settings page or shell panel that an agent reply can open directly with one click.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AgentPage {
    SettingsGeneral,
    SettingsLook,
    SettingsBar,
    SettingsHome,
    SettingsKeys,
    SettingsAi,
    Quick,
    Home,
    Desktops,
    Clips,
    Weather,
}

/// Safe, allowlisted actions that the Smooth Agent can execute immediately.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentAction {
    BarEdge(Edge),
    BarBacking(Backing),
    BarHide(Hide),
    BarIconSize(f32),
    BarFloatingPanels(bool),
    BarAllScreens(bool),
    BarIsland { island: Island, show: bool },
    BarTrayIcon { kind: TrayIconKind, show: bool },
    ResetQuickTiles,
    ResetQuickShortcuts,
    Theme(Theme),
    Accent(String),
    Quiet(bool),
    NightLight,
    FocusTimer(i64),
    CountdownTimer(i64),
    StopTimer,
    AddTodo(String),
    Volume(u8),
    Mute(bool),
    Brightness(u8),
    NewDesktop,
    SwitchDesktop(bool),
    OpenEmoji,
    OpenPenMenu,
    ToggleTouchKeyboard,
    OpenPage(AgentPage),
    LaunchApp(String),
    CloseApp(String),
    EndTask(String),
    OpenUrl(String),
    CompanionStyle(CompanionStyle),
    CompanionStickers(bool),
    CompanionSounds(bool),
    CompanionFollowMouse(bool),
    CompanionFloating(bool),
    CompanionHideFromCapture(bool),
    CompanionClickThrough(bool),
    PlayXo,
    PlaySnake,
    PlayDama,
    PlayChess,
    PlayParchis,
    ClearChat,
}

impl AgentAction {
    /// Whether this action modifies `Config` and can therefore be reverted with one click.
    pub fn modifies_config(&self) -> bool {
        matches!(
            self,
            AgentAction::BarEdge(_)
                | AgentAction::BarBacking(_)
                | AgentAction::BarHide(_)
                | AgentAction::BarIconSize(_)
                | AgentAction::BarFloatingPanels(_)
                | AgentAction::BarAllScreens(_)
                | AgentAction::BarIsland { .. }
                | AgentAction::BarTrayIcon { .. }
                | AgentAction::ResetQuickTiles
                | AgentAction::ResetQuickShortcuts
                | AgentAction::Theme(_)
                | AgentAction::Accent(_)
                | AgentAction::Quiet(_)
                | AgentAction::CompanionStyle(_)
                | AgentAction::CompanionStickers(_)
                | AgentAction::CompanionSounds(_)
                | AgentAction::CompanionFollowMouse(_)
                | AgentAction::CompanionFloating(_)
                | AgentAction::CompanionHideFromCapture(_)
                | AgentAction::CompanionClickThrough(_)
        )
    }
}

/// What clicking or picking an `AppChoice` should perform.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppChoiceOp {
    #[default]
    Launch,
    Close,
    EndTask,
}

/// An installed or running application candidate that the agent can launch/close directly or offer as a clickable choice.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AppChoice {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    #[serde(default)]
    pub op: AppChoiceOp,
}

/// Live local weather snapshot gathered from Smooth's weather feed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeatherSnapshot {
    pub city: String,
    pub temp: String,
    pub feels: String,
    pub sky: String,
    pub wind: String,
    pub humidity: u8,
    pub today_range: String,
    pub tomorrow: String,
}

/// Live disk space and activity reading.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiskSnapshot {
    pub letter: char,
    pub label: String,
    pub free_gb: f32,
    pub total_gb: f32,
    pub busy_pct: u8,
}

/// Tracks the previous turn's intent, target app, control level, offered suggestion, and language so follow-up
/// messages (like `"discord"`, `"أغلقه"`, `"80%"`, `"أخرى"`, `"نعم"`, `"وغداً؟"`, `"بالعربي"`) link naturally.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgentMemory {
    pub last_intent: Option<LastIntent>,
    pub last_app: Option<AppChoice>,
    pub last_level: Option<u8>,
    pub suggested_action: Option<AgentAction>,
    pub suggested_intent: Option<LastIntent>,
    pub last_query: String,
    pub last_ar: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastIntent {
    LaunchApp,
    LaunchRetry,
    CloseApp,
    CloseRetry,
    Volume,
    Brightness,
    Timer,
    Weather,
    StatsCpu,
    StatsRam,
    StatsDisk,
    StatsNet,
    StatsAll,
    Joke,
    Quote,
    FunFact,
    Coin,
    Dice(usize),
    Topic(usize),
}

/// Result returned by the offline agent or built-in retrieval chat.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentReply {
    pub text: String,
    pub actions: Vec<AgentAction>,
    pub undoable: bool,
    pub open_page: Option<AgentPage>,
    /// Populated when multiple installed apps match a launch/close request or typo suggestion so the user can pick one.
    pub choices: Vec<AppChoice>,
    /// Updated conversation memory to feed into the next turn.
    pub memory: AgentMemory,
}

impl AgentReply {
    fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), actions: vec![], undoable: false, open_page: None, choices: vec![], memory: AgentMemory::default() }
    }

    fn with_page(text: impl Into<String>, page: AgentPage) -> Self {
        Self { text: text.into(), actions: vec![], undoable: false, open_page: Some(page), choices: vec![], memory: AgentMemory::default() }
    }

    fn with_intent(mut self, intent: LastIntent) -> Self {
        self.memory.last_intent = Some(intent);
        self
    }

    fn with_suggestion(mut self, act: AgentAction) -> Self {
        self.memory.suggested_action = Some(act);
        self
    }

    fn with_suggested_intent(mut self, intent: LastIntent) -> Self {
        self.memory.suggested_intent = Some(intent);
        self
    }
}

/// Live desktop snapshot passed from the shell so the offline assistant can answer real-time questions
/// about every Smooth feature (weather, PC resources, AI limits, screen time, apps, audio, network, etc.).
#[derive(Clone, Debug, Default)]
pub struct AgentContext {
    pub user_name: String,
    pub time: String,
    pub date: String,
    pub weather: Option<WeatherSnapshot>,
    pub battery: Option<(u8, bool)>,
    pub cpu_pct: u8,
    pub mem_used_gb: f32,
    pub mem_total_gb: f32,
    pub disks: Vec<DiskSnapshot>,
    pub net_down_bps: f64,
    pub net_up_bps: f64,
    pub top_cpu: Vec<(String, u8)>,
    pub top_mem: Vec<(String, f32)>,
    pub net_online: bool,
    pub net_name: String,
    pub net_wireless: bool,
    pub bluetooth: Option<bool>,
    pub volume_pct: u8,
    pub muted: bool,
    pub audio_device: String,
    pub brightness_pct: Option<u8>,
    pub monitor_count: usize,
    pub night_light: Option<bool>,
    pub quiet: bool,
    pub now_playing: Option<String>,
    pub timer: Option<(bool, String, bool)>,
    pub pending_todos: Vec<String>,
    pub notifications: Vec<(String, String)>,
    pub clipboard_count: usize,
    pub last_clip: Option<String>,
    pub desktops: Vec<String>,
    pub active_desktop: usize,
    pub ai_limits: Vec<String>,
    pub screen_time_today: String,
    pub screen_time_top: Vec<(String, String)>,
    pub events_today: Vec<String>,
    pub input_lang: String,
    pub input_langs: Vec<String>,
    pub open_apps: Vec<String>,
    pub apps: Vec<AppChoice>,
    pub running_apps: Vec<AppChoice>,
    pub pending_choices: Vec<AppChoice>,
    pub memory: AgentMemory,
    pub turn: usize,
}

/// Normalizes Arabic and Latin text for resilient command and TF-IDF matching.
pub fn normalize(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let mapped = match ch {
            // Arabic-Indic & Extended Arabic-Indic digits -> ASCII digits.
            '٠' | '۰' => '0',
            '١' | '۱' => '1',
            '٢' | '۲' => '2',
            '٣' | '۳' => '3',
            '٤' | '۴' => '4',
            '٥' | '۵' => '5',
            '٦' | '۶' => '6',
            '٧' | '۷' => '7',
            '٨' | '۸' => '8',
            '٩' | '۹' => '9',
            // Normalize Arabic letter variants for typo-tolerant matching.
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            'ؤ' => 'و',
            'ئ' => 'ي',
            // Strip Arabic harakat / tatweel.
            '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{0640}' => continue,
            c if c.is_alphanumeric() || c == '+' || c == '%' || c == '-' => {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
                continue;
            }
            _ => ' ',
        };
        out.push(mapped);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tokens(norm: &str) -> Vec<&str> {
    norm.split_whitespace().filter(|w| w.chars().count() >= 2 || w.chars().all(|c| c.is_ascii_digit())).collect()
}

fn has_any(text: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| text.contains(p))
}

/// Whole-word / whole-phrase matcher over space-normalized `norm` so short words like `"hi"`, `"yo"`, `"هلا"`, or `"باي"`
/// NEVER falsely match inside longer words (`"which"`, `"your"`, `"استهلاك"`, `"بايثون"`).
fn has_phrase(norm: &str, patterns: &[&str]) -> bool {
    if norm.is_empty() {
        return false;
    }
    let padded = format!(" {norm} ");
    patterns.iter().any(|p| padded.contains(&format!(" {p} ")))
}

fn first_number(norm: &str) -> Option<i64> {
    for w in norm.split_whitespace() {
        let clean = w.trim_matches('%');
        if !clean.is_empty() && clean.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(n) = clean.parse::<i64>() {
                return Some(n);
            }
        }
    }
    None
}

fn is_question(norm: &str) -> bool {
    const STARTERS: &[&str] = &[
        "how ",
        "what ",
        "why ",
        "where ",
        "when ",
        "who ",
        "which ",
        "can i ",
        "is ",
        "are ",
        "am i ",
        "do i ",
        "does ",
        "explain ",
        "كيف ",
        "ما هو ",
        "ما هي ",
        "وش ",
        "شنو ",
        "لماذا ",
        "ليش ",
        "اين ",
        "وين ",
        "هل ",
        "كم ",
        "اي ",
        "اشرح ",
    ];
    STARTERS.iter().any(|s| norm.starts_with(s))
}

/// Parses timed reminders like `"remind me in 15 minutes"`, `"remind me in 20 min to stretch"`,
/// `"ذكرني بعد 15 دقيقة"`, `"ذكرني بعد 15 دقيقة بشرب الماء"`, or `"ذكرني بعد ساعتين"`.
/// Returns `(minutes, optional_todo_text)`.
fn parse_timed_reminder(raw: &str) -> Option<(i64, Option<String>)> {
    let trimmed = raw.trim();
    let n = normalize(trimmed);
    let has_trigger = has_any(&n, &["remind me", "reminder", "ذكرني", "تذكير", "نبهني"]);
    if !has_trigger {
        return None;
    }
    let has_after = has_any(&n, &[" in ", " after ", "بعد "]);
    let has_unit = has_any(&n, &["min", "minute", "minutes", "hour", "hours", "hr", "hrs", "دقيق", "دقايق", "ساع"]);
    if !has_after && !has_unit {
        return None;
    }
    let is_hours = has_any(&n, &["hour", "hours", "hr", "hrs", "ساعه", "ساعات", "ساعتين"]);
    let mins = if n.contains("ساعتين") || n.contains("two hours") {
        120
    } else if n.contains("نصف ساعه") || n.contains("نص ساعه") || n.contains("half an hour") || n.contains("half hour") {
        30
    } else if let Some(num) = first_number(&n) {
        if is_hours {
            num.saturating_mul(60)
        } else {
            num
        }
    } else if is_hours && has_any(&n, &["an hour", "a hour", "ساعه"]) {
        60
    } else {
        return None;
    };
    let mins = mins.clamp(1, 240);

    // Extract optional reminder note after the time expression.
    let note = {
        let lower = trimmed.to_lowercase();
        let en_note = [" to ", " about ", " that ", ": "].iter().filter_map(|sep| lower.find(sep).map(|idx| trimmed[idx + sep.len()..].trim())).find(|s| !s.is_empty()).map(str::to_string);
        en_note.or_else(|| {
            let words: Vec<&str> = trimmed.split_whitespace().collect();
            let unit_idx = words.iter().position(|w| {
                let wn = normalize(w);
                matches!(wn.as_str(), "دقيقه" | "دقائق" | "دقايق" | "ساعه" | "ساعات" | "ساعتين" | "min" | "mins" | "minute" | "minutes" | "hr" | "hrs" | "hour" | "hours")
            })?;
            let rest = words[unit_idx + 1..].join(" ");
            let rest = rest.trim_matches([':', '：', '-', ' ', '،', ',']);
            let rest = rest.strip_prefix("بأن ").or_else(|| rest.strip_prefix("بان ")).or_else(|| rest.strip_prefix("أن ")).or_else(|| rest.strip_prefix("ان ")).unwrap_or(rest).trim();
            (!rest.is_empty()).then(|| rest.to_string())
        })
    };
    Some((mins, note))
}

fn parse_todo_text(raw: &str) -> Option<String> {
    if parse_timed_reminder(raw).is_some() {
        return None;
    }
    let trimmed = raw.trim();
    let lower = trimmed.to_lowercase();
    for prefix in ["todo:", "add todo:", "add todo ", "add task:", "add task ", "remind me to ", "remind me "] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let start = trimmed.len() - rest.len();
            let item = trimmed[start..].trim();
            if !item.is_empty() {
                return Some(item.to_string());
            }
        }
    }
    let norm = normalize(trimmed);
    for ar_prefix in ["اضف مهمه ", "اضافة مهمه ", "سجل مهمه ", "مهمه ", "ذكرني ب ", "ذكرني "] {
        if norm.starts_with(ar_prefix) {
            let count = ar_prefix.split_whitespace().count();
            let rest: Vec<&str> = trimmed.split_whitespace().skip(count).collect();
            let item = rest.join(" ").trim_matches([':', '：', '-', ' ']).to_string();
            if !item.is_empty() {
                return Some(item);
            }
        }
    }
    None
}

fn split_clauses(raw: &str) -> Vec<&str> {
    // Keep explicit To-Do items and timed reminders intact so "remind me in 15 min to buy milk and bread" stays one clause.
    if parse_timed_reminder(raw).is_some() || parse_todo_text(raw).is_some() {
        return vec![raw.trim()];
    }
    let mut parts = vec![raw.trim()];
    for sep in [" and ", " & ", " ثم ", " و ", "،", ",", ";"] {
        let mut next = vec![];
        for p in parts {
            for s in p.split(sep) {
                let t = s.trim();
                if !t.is_empty() {
                    next.push(t);
                }
            }
        }
        parts = next;
    }
    parts
}

fn parse_single_clause(raw: &str, cfg: &Config, ar: bool) -> Option<(AgentAction, String)> {
    if let Some(task) = parse_todo_text(raw) {
        let msg = if ar { format!("تمت إضافة المهمة: {task}") } else { format!("Added to-do: {task}") };
        return Some((AgentAction::AddTodo(task), msg));
    }

    let n = normalize(raw);
    if n.is_empty() || is_question(&n) {
        return None;
    }

    let want_off = has_any(&n, &["off", "disable", "hide", "remove", "stop", "never", "ايقاف", "اوقف", "عطل", "اخف", "اخفي", "اخفاء", "ازل", "ازاله", "الغاء", "بدون", "لا "]);
    let want_on = has_any(&n, &["on", "enable", "show", "add", "start", "open", "فعل", "تفعيل", "شغل", "تشغيل", "اظهر", "اظهار", "اضف", "افتح", "ابدا"]);

    // 1. Taskbar style (Islands / Dock / Full) & position (top / bottom).
    let bar_word = has_any(&n, &["bar", "taskbar", "الشريط", "شريط", "المهام", "شكل", "نمط", "وضع", "style", "mode"]);
    if bar_word && has_any(&n, &["dock", "macos", "دوك", "قطعه واحده", "موحد"]) {
        let msg = if ar { "تم تحويل شريط المهام إلى وضع Dock." } else { "Switched the taskbar to Dock style." };
        return Some((AgentAction::BarBacking(Backing::Dock), msg.into()));
    }
    if bar_word && has_any(&n, &["full", "windows 11", "كامل", "عرض كامل", "ممتد"]) && !has_any(&n, &["fullscreen", "full screen", "ملء الشاشه", "لعبه", "game"]) {
        let msg = if ar { "تم تحويل شريط المهام إلى الوضع الكامل (Full)." } else { "Switched the taskbar to Full bar style." };
        return Some((AgentAction::BarBacking(Backing::Always), msg.into()));
    }
    if bar_word && has_any(&n, &["islands", "island style", "جزر", "الجزر"]) && !has_any(&n, &["hide", "remove", "add", "show", "اخف", "ازل", "اضف", "اظهر"]) {
        let msg = if ar { "تم تحويل شريط المهام إلى وضع الجزر (Islands)." } else { "Switched the taskbar to Islands style." };
        return Some((AgentAction::BarBacking(Backing::Off), msg.into()));
    }

    if has_any(&n, &["bar", "taskbar", "الشريط", "شريط"]) {
        if has_any(&n, &["top", "up", "اعلي", "فوق"]) {
            let msg = if ar { "تم نقل شريط المهام إلى الأعلى." } else { "Moved the taskbar to the top." };
            return Some((AgentAction::BarEdge(Edge::Top), msg.into()));
        }
        if has_any(&n, &["bottom", "down", "اسفل", "تحت"]) {
            let msg = if ar { "تم نقل شريط المهام إلى الأسفل." } else { "Moved the taskbar to the bottom." };
            return Some((AgentAction::BarEdge(Edge::Bottom), msg.into()));
        }
        if has_any(&n, &["auto hide", "autohide", "اخفاء تلقائي", "تلقائيا", "اخفي الشريط", "اخف الشريط"]) {
            let hide = if has_any(&n, &["always", "دائما"]) {
                Hide::Always
            } else if has_any(&n, &["never", "disable", "off", "ايقاف", "الغي", "لا تخفي", "ثبت", "اظهر الشريط"]) {
                Hide::Never
            } else {
                Hide::Covered
            };
            let msg = match (hide, ar) {
                (Hide::Never, true) => "تم تثبيت شريط المهام دائماً.",
                (Hide::Never, false) => "Taskbar is now always visible.",
                (Hide::Always, true) => "تم ضبط شريط المهام على الإخفاء الدائم.",
                (Hide::Always, false) => "Taskbar set to always auto-hide.",
                (Hide::Covered, true) => "تم تفعيل الإخفاء التلقائي للشريط عند الحاجة.",
                (Hide::Covered, false) => "Enabled taskbar auto-hide when windows cover it.",
            };
            return Some((AgentAction::BarHide(hide), msg.into()));
        }
        if has_any(&n, &["float", "floating", "عائم", "عائمه"]) {
            let on = !want_off;
            let msg = if ar {
                if on {
                    "تم تفعيل النوافذ العائمة فوق الشريط."
                } else {
                    "تم إيقاف النوافذ العائمة."
                }
            } else if on {
                "Enabled floating panels."
            } else {
                "Disabled floating panels."
            };
            return Some((AgentAction::BarFloatingPanels(on), msg.into()));
        }
        if has_any(&n, &["all screens", "every screen", "all monitors", "كل الشاشات", "جميع الشاشات"]) {
            let on = !want_off;
            let msg = if ar {
                if on {
                    "تم إظهار الشريط على جميع الشاشات."
                } else {
                    "تم حصر الشريط على الشاشة الرئيسية فقط."
                }
            } else if on {
                "Taskbar now appears on all screens."
            } else {
                "Taskbar now appears on the primary screen only."
            };
            return Some((AgentAction::BarAllScreens(on), msg.into()));
        }
    }

    // 2. Bar icon size.
    if has_any(&n, &["icon", "icons", "ايقون", "الايقون"]) && has_any(&n, &["big", "bigger", "large", "larger", "small", "smaller", "size", "كبر", "تكبير", "صغر", "تصغير", "حجم"])
    {
        let next = if let Some(px) = first_number(&n) {
            (px as f32).clamp(crate::config::Bar::ICON_SIZE_MIN, crate::config::Bar::ICON_SIZE_MAX)
        } else if has_any(&n, &["big", "bigger", "large", "larger", "كبر", "تكبير"]) {
            (cfg.bar.icon_size + 4.0).clamp(crate::config::Bar::ICON_SIZE_MIN, crate::config::Bar::ICON_SIZE_MAX)
        } else {
            (cfg.bar.icon_size - 4.0).clamp(crate::config::Bar::ICON_SIZE_MIN, crate::config::Bar::ICON_SIZE_MAX)
        };
        let msg = if ar { format!("تم ضبط حجم أيقونات الشريط إلى {:.0}px.", next) } else { format!("Set bar icon size to {:.0}px.", next) };
        return Some((AgentAction::BarIconSize(next), msg));
    }

    // 3. System tray utility icons on bar vs opening them directly.
    let on_bar = has_any(&n, &["bar", "taskbar", "tray", "الشريط", "شريط", "ايقونه", "ايقونة", "اظهر", "اخفي", "اخف", "show", "hide"]);
    if has_any(&n, &["touch keyboard", "on screen keyboard", "لوحه اللمس", "كيبورد اللمس", "لوحه المفاتيح اللمسيه", "الكيبورد اللمسي"]) {
        if on_bar && (want_on || want_off) && !has_any(&n, &["open", "افتح"]) {
            let show = !want_off;
            let msg = if ar {
                if show {
                    "تم إظهار أيقونة لوحة المفاتيح اللمسية على الشريط."
                } else {
                    "تم إخفاء أيقونة لوحة المفاتيح اللمسية من الشريط."
                }
            } else if show {
                "Shown the Touch keyboard icon on the bar."
            } else {
                "Hidden the Touch keyboard icon from the bar."
            };
            return Some((AgentAction::BarTrayIcon { kind: TrayIconKind::TouchKeyboard, show }, msg.into()));
        }
        let msg = if ar { "تم تبديل لوحة المفاتيح اللمسية." } else { "Toggled the Touch keyboard." };
        return Some((AgentAction::ToggleTouchKeyboard, msg.into()));
    }
    if has_any(&n, &["pen menu", "ink", "قائمه القلم", "القلم"]) {
        if on_bar && (want_on || want_off) && !has_any(&n, &["open", "افتح"]) {
            let show = !want_off;
            let msg = if ar {
                if show {
                    "تم إظهار أيقونة قائمة القلم على الشريط."
                } else {
                    "تم إخفاء أيقونة قائمة القلم من الشريط."
                }
            } else if show {
                "Shown the Pen menu icon on the bar."
            } else {
                "Hidden the Pen menu icon from the bar."
            };
            return Some((AgentAction::BarTrayIcon { kind: TrayIconKind::PenMenu, show }, msg.into()));
        }
        let msg = if ar { "تم فتح قائمة القلم." } else { "Opened the Pen menu." };
        return Some((AgentAction::OpenPenMenu, msg.into()));
    }
    if has_any(&n, &["emoji", "ايموجي", "رموز تعبيريه"]) {
        if on_bar && (want_on || want_off) && !has_any(&n, &["open", "افتح"]) {
            let show = !want_off;
            let msg = if ar {
                if show {
                    "تم إظهار أيقونة الإيموجي على الشريط."
                } else {
                    "تم إخفاء أيقونة الإيموجي من الشريط."
                }
            } else if show {
                "Shown the Emoji icon on the bar."
            } else {
                "Hidden the Emoji icon from the bar."
            };
            return Some((AgentAction::BarTrayIcon { kind: TrayIconKind::Emoji, show }, msg.into()));
        }
        let msg = if ar { "تم فتح لوحة الإيموجي." } else { "Opened the Emoji panel." };
        return Some((AgentAction::OpenEmoji, msg.into()));
    }

    // 4. Show / hide taskbar islands.
    if want_on || want_off {
        let islands: &[(&[&str], Island, &str, &str)] = &[
            (&["cpu", "processor", "المعالج"], Island::Cpu, "CPU", "المعالج (CPU)"),
            (&["ram", "memory", "الرام", "الذاكره"], Island::Memory, "Memory", "الذاكرة (RAM)"),
            (&["disk", "storage", "القرص", "التخزين"], Island::Disk, "Disk", "القرص"),
            (&["network", "net speed", "الشبكه", "الانترنت"], Island::Network, "Network", "الشبكة"),
            (&["github", "جيت هب"], Island::Github, "GitHub", "GitHub"),
            (&["screen time", "وقت الشاشه"], Island::ScreenTime, "Screen time", "وقت الشاشة"),
            (&["wallpaper", "الخلفيه", "خلفيات"], Island::Wallpaper, "Wallpaper", "الخلفيات"),
            (&["ai limits", "حدود الذكاء"], Island::Ai, "AI limits", "حدود الذكاء الاصطناعي"),
            (&["show desktop", "اظهار سطح المكتب"], Island::ShowDesktop, "Show desktop", "إظهار سطح المكتب"),
            (&["phone", "phone link", "الهاتف", "هاتف", "الجوال", "موبايل"], Island::Phone, "Phone", "الهاتف"),
        ];
        for (keys, island, en_name, ar_name) in islands {
            if has_any(&n, keys) {
                let show = !want_off;
                let msg = if ar {
                    if show {
                        format!("تم إظهار جزيرة {ar_name} على الشريط.")
                    } else {
                        format!("تم إخفاء جزيرة {ar_name} من الشريط.")
                    }
                } else if show {
                    format!("Added {en_name} to the taskbar.")
                } else {
                    format!("Hidden {en_name} from the taskbar.")
                };
                return Some((AgentAction::BarIsland { island: *island, show }, msg));
            }
        }
    }

    // 5. Appearance: Theme & Accent colour.
    if has_any(&n, &["dark mode", "dark theme", "الوضع الليلي", "الوضع الداكن", "وضع ليلي", "ليلي"]) && !has_any(&n, &["night light", "اضاءه ليليه"]) {
        let msg = if ar { "تم تفعيل الوضع الداكن." } else { "Switched to dark mode." };
        return Some((AgentAction::Theme(Theme::Dark), msg.into()));
    }
    if has_any(&n, &["light mode", "light theme", "الوضع النهاري", "الوضع الفاتح", "وضع نهاري", "وضع فاتح"]) {
        let msg = if ar { "تم تفعيل الوضع الفاتح." } else { "Switched to light mode." };
        return Some((AgentAction::Theme(Theme::Light), msg.into()));
    }
    if has_any(&n, &["auto theme", "system theme", "ثيم تلقائي", "لون النظام"]) {
        let msg = if ar { "تم ضبط المظهر على الوضع التلقائي." } else { "Switched theme to automatic." };
        return Some((AgentAction::Theme(Theme::Auto), msg.into()));
    }
    if has_any(&n, &["accent", "color", "colour", "لون", "اللون"]) {
        let colors: &[(&[&str], &str, &str, &str)] = &[
            (&["blue", "ازرق", "الازرق"], "#3b82f6", "blue", "الأزرق"),
            (&["green", "اخضر", "الاخضر"], "#22c55e", "green", "الأخضر"),
            (&["purple", "violet", "بنفسجي", "البنفسجي"], "#a855f7", "purple", "البنفسجي"),
            (&["red", "احمر", "الاحمر"], "#ef4444", "red", "الأحمر"),
            (&["orange", "برتقالي", "البرتقالي"], "#f97316", "orange", "البرتقالي"),
            (&["pink", "وردي", "الوردي"], "#ec4899", "pink", "الوردي"),
            (&["cyan", "teal", "سماوي", "تركواز"], "#06b6d4", "cyan", "السماوي"),
            (&["auto", "default", "تلقائي", "افتراضي"], "", "automatic", "التلقائي"),
        ];
        for (keys, hex, en_c, ar_c) in colors {
            if has_any(&n, keys) {
                let msg = if ar { format!("تم تغيير اللون الرئيسي إلى {ar_c}.") } else { format!("Changed accent colour to {en_c}.") };
                return Some((AgentAction::Accent((*hex).into()), msg));
            }
        }
    }

    // 6. Night light & Quiet / Do not disturb.
    if has_any(&n, &["night light", "nightlight", "blue light", "الضوء الليلي", "اضاءه ليليه", "نايت لايت"]) {
        let msg = if ar { "تم تبديل الإضاءة الليلية (Night light)." } else { "Toggled Night light." };
        return Some((AgentAction::NightLight, msg.into()));
    }
    if has_any(&n, &["quiet", "do not disturb", "dnd", "عدم الازعاج", "وضع الهدوء", "هدوء"]) {
        let on = !want_off;
        let msg = if ar {
            if on {
                "تم تفعيل وضع عدم الإزعاج."
            } else {
                "تم إيقاف وضع عدم الإزعاج."
            }
        } else if on {
            "Enabled Quiet mode (Do Not Disturb)."
        } else {
            "Disabled Quiet mode."
        };
        return Some((AgentAction::Quiet(on), msg.into()));
    }

    // 7. Timers & Focus sessions.
    if has_any(&n, &["stop timer", "cancel timer", "stop focus", "اوقف الموقت", "ايقاف الموقت", "اوقف التركيز", "ايقاف التركيز"]) {
        let msg = if ar { "تم إيقاف المؤقت." } else { "Stopped the active timer." };
        return Some((AgentAction::StopTimer, msg.into()));
    }
    if has_any(&n, &["focus", "pomodoro", "تركيز", "بومودورو"]) && !has_any(&n, &["window", "نافذه"]) {
        let mins = first_number(&n).unwrap_or(cfg.home.focus_minutes.max(1)).clamp(1, 240);
        let msg = if ar { format!("بدأت جلسة تركيز لمدة {mins} دقيقة.") } else { format!("Started a {mins}-minute Focus session.") };
        return Some((AgentAction::FocusTimer(mins), msg));
    }
    if has_any(&n, &["timer", "countdown", "موقت", "توقيت"]) {
        let mins = first_number(&n).unwrap_or(10).clamp(1, 240);
        let msg = if ar { format!("تم ضبط مؤقت لمدة {mins} دقيقة.") } else { format!("Started a {mins}-minute timer.") };
        return Some((AgentAction::CountdownTimer(mins), msg));
    }

    // 7b. Companion robot sound mute / unmute (checked before system mute so "mute robot" doesn't mute Windows).
    if has_any(&n, &["companion", "robot", "الروبوت", "المساعد", "الرفيق"]) {
        if has_any(&n, &["unmute", "فك الكتم", "الغاء الكتم", "شغل صوت", "فعل الصوت", "شغل الصوت", "enable sound", "sound on", "sounds on"]) {
            let msg = if ar { "تم تشغيل أصوات الروبوت التفاعلية." } else { "Unmuted companion robot sounds." };
            return Some((AgentAction::CompanionSounds(true), msg.into()));
        }
        if has_any(&n, &["mute", "silent", "quiet", "اكتم", "كتم", "صامت", "اسكت", "اوقف صوت", "ايقاف صوت", "sound off", "sounds off", "disable sound"]) {
            let msg = if ar { "تم كتم أصوات الروبوت." } else { "Muted companion robot sounds." };
            return Some((AgentAction::CompanionSounds(false), msg.into()));
        }
    }

    // 8. Volume & Brightness.
    if has_any(&n, &["unmute", "فك الكتم", "الغاء الكتم"]) {
        let msg = if ar { "تم إلغاء كتم الصوت." } else { "Unmuted audio." };
        return Some((AgentAction::Mute(false), msg.into()));
    }
    if has_any(&n, &["mute", "اكتم", "كتم الصوت"]) {
        let msg = if ar { "تم كتم الصوت." } else { "Muted audio." };
        return Some((AgentAction::Mute(true), msg.into()));
    }
    if has_any(&n, &["volume", "sound", "الصوت", "صوت"]) {
        if let Some(pct) = first_number(&n) {
            let v = pct.clamp(0, 100) as u8;
            let msg = if ar { format!("تم ضبط مستوى الصوت إلى {v}%.") } else { format!("Set volume to {v}%.") };
            return Some((AgentAction::Volume(v), msg));
        }
    }
    if has_any(&n, &["brightness", "الاضاءه", "اضاءه", "السطوع", "سطوع"]) {
        if let Some(pct) = first_number(&n) {
            let v = pct.clamp(0, 100) as u8;
            let msg = if ar { format!("تم ضبط سطوع جميع الشاشات إلى {v}%.") } else { format!("Set brightness across your monitors to {v}%.") };
            return Some((AgentAction::Brightness(v), msg));
        }
    }

    // 9. Virtual desktops.
    if has_any(&n, &["new desktop", "add desktop", "سطح مكتب جديد", "اضف سطح مكتب"]) {
        let msg = if ar { "تم إنشاء سطح مكتب افتراضي جديد." } else { "Created a new virtual desktop." };
        return Some((AgentAction::NewDesktop, msg.into()));
    }
    if has_any(&n, &["next desktop", "سطح المكتب التالي"]) {
        let msg = if ar { "تم الانتقال إلى سطح المكتب التالي." } else { "Switched to the next desktop." };
        return Some((AgentAction::SwitchDesktop(true), msg.into()));
    }
    if has_any(&n, &["prev desktop", "previous desktop", "سطح المكتب السابق"]) {
        let msg = if ar { "تم الانتقال إلى سطح المكتب السابق." } else { "Switched to the previous desktop." };
        return Some((AgentAction::SwitchDesktop(false), msg.into()));
    }

    // 10. Companion self-settings.
    if has_any(&n, &["companion", "robot", "الروبوت", "المساعد", "الرفيق"]) {
        if has_any(&n, &["dock", "return", "back to bar", "put back", "ارجع", "اعد", "للشريط", "في الشريط"]) || (want_off && has_any(&n, &["float", "floating", "عائم", "عوم"]))
        {
            let msg = if ar { "تمت إعادة الروبوت إلى شريط المهام." } else { "Docked the companion back to the taskbar." };
            return Some((AgentAction::CompanionFloating(false), msg.into()));
        }
        if has_any(&n, &["float", "floating", "عائم", "عوم", "فوق الشاشه", "حرا"]) {
            let msg = if ar {
                "تم تفعيل الروبوت العائم! يمكنك الآن سحبه هو ونافذته بحرية في أي مكان على الشاشة."
            } else {
                "Enabled floating companion! You can now drag both the companion and its chat window anywhere on screen."
            };
            return Some((AgentAction::CompanionFloating(true), msg.into()));
        }
    }
    if has_any(&n, &["screen capture", "screen share", "stream safe", "streaming", "مشاركه الشاشه", "التقاط الشاشه", "التسجيل", "البث"])
        && (want_on || want_off || has_any(&n, &["hide", "exclude", "اخف", "اخفاء", "show", "اظهر", "اظهار"]))
    {
        let explicit_hide = has_any(&n, &["hide", "exclude", "اخف", "اخفاء"]);
        let explicit_show = has_any(&n, &["show", "allow", "visible", "اظهر", "اظهار", "اسمح"]);
        let hide = explicit_hide || (!explicit_show && !want_off);
        let msg = if ar {
            if hide {
                "تم تفعيل وضع الخصوصية وإخفاء النافذة من مشاركة الشاشة والتسجيل."
            } else {
                "تم السماح بظهور النافذة في مشاركة الشاشة والتسجيل."
            }
        } else if hide {
            "Enabled Stream-safe privacy mode (hidden from screen capture and sharing)."
        } else {
            "Disabled screen-capture exclusion (overlay is visible in screen sharing)."
        };
        return Some((AgentAction::CompanionHideFromCapture(hide), msg.into()));
    }
    if has_any(&n, &["click through", "click-through", "pass through", "pass-through", "النقر عبر", "المرور عبر", "شفاف للنقر"]) {
        let on = !want_off;
        let msg = if ar {
            if on {
                "تم تفعيل وضع المرور عبر النافذة (Click-through HUD). اضغط Ctrl+Shift+Alt+T لإيقافه في أي وقت."
            } else {
                "تم إيقاف وضع المرور عبر النافذة (Click-through HUD)."
            }
        } else if on {
            "Enabled Click-through HUD mode. Press Ctrl+Shift+Alt+T anytime to toggle it back off."
        } else {
            "Disabled Click-through HUD mode."
        };
        return Some((AgentAction::CompanionClickThrough(on), msg.into()));
    }
    if has_any(&n, &["sticker", "stickers", "ملصق", "الملصق", "ستيكر"]) && (want_on || want_off) {
        let on = !want_off;
        let msg = if ar {
            if on {
                "تم تفعيل الملصقات التفاعلية."
            } else {
                "تم إيقاف الملصقات التفاعلية."
            }
        } else if on {
            "Enabled companion stickers."
        } else {
            "Disabled companion stickers."
        };
        return Some((AgentAction::CompanionStickers(on), msg.into()));
    }
    if has_any(&n, &["follow mouse", "follow pointer", "تتبع الماوس", "اتبع الماوس"]) && (want_on || want_off) {
        let on = !want_off;
        let msg = if ar {
            if on {
                "تم تفعيل تتبّع الماوس بالعينين."
            } else {
                "تم إيقاف تتبّع الماوس."
            }
        } else if on {
            "Enabled mouse eye-tracking."
        } else {
            "Disabled mouse eye-tracking."
        };
        return Some((AgentAction::CompanionFollowMouse(on), msg.into()));
    }
    if has_any(&n, &["clear chat", "امسح المحادثه", "مسح المحادثه", "فرغ المحادثه"]) {
        let msg = if ar { "تم مسح المحادثة." } else { "Cleared the chat." };
        return Some((AgentAction::ClearChat, msg.into()));
    }

    // 10b. Companion mini-games (Chess, Dama, Dual Snake, & XO).
    // Let informational/rules questions (e.g. "قواعد الشطرنج", "rules of chess") reach the Knowledge Base.
    let is_game_info_query =
        has_any(&n, &["قواعد", "قاعده", "شرح", "تاريخ", "كيف", "ما هو", "ما هي", "تعريف", "كم قطعه", "عدد قطع", "rule", "rules", "history", "how to", "how does", "what is", "explain", "about "]);
    if !is_game_info_query {
        let wants_parchis = has_any(&n, &["parchis", "parchi", "parcheesi", "ludo", "بارتشي", "البارتشي", "بارشي", "البارشي", "لودو"]);
        if wants_parchis {
            let msg = if ar { "هيا نلعب البارتشي المغربي! ارمِ النرد لتخرج بـ 5!" } else { "Let's play Moroccan Parchís! Roll a 5 to exit!" };
            return Some((AgentAction::PlayParchis, msg.into()));
        }
        let wants_chess = has_any(&n, &["chess", "شطرنج", "الشطرنج"]);
        if wants_chess {
            let msg = if ar { "هيا نلعب الشطرنج! أنت بالأبيض — ابدأ أول نقلة!" } else { "Let's play Chess! You're White — make the opening move!" };
            return Some((AgentAction::PlayChess, msg.into()));
        }
        let wants_dama = has_any(&n, &["dama", "checkers", "draughts", "ضاما", "داما", "الضاما", "الداما"]);
        if wants_dama {
            let msg = if ar {
                "هيا نلعب الضاما 8×8! الأكل إجباري والدامة تطير — ابدأ بحركتك!"
            } else {
                "Let's play 8×8 Dama! Captures are mandatory and Kings fly — your move!"
            };
            return Some((AgentAction::PlayDama, msg.into()));
        }
        let wants_snake = has_any(&n, &["snake", "ثعبان", "افعى", "أفعى", "افعتان", "أفعتان", "افعتين", "أفعتين", "الدوده", "الدودة"]);
        if wants_snake {
            let msg = if ar {
                "هيا نلعب الأفعتان! اضغط ابدأ ووجّه أفعى الـ Smooth بالأسهم."
            } else {
                "Let's play Dual Snake! Hit Play and steer with the arrow keys."
            };
            return Some((AgentAction::PlaySnake, msg.into()));
        }
        let wants_xo_word = n.split_whitespace().any(|w| matches!(w, "xo" | "x-o" | "tictactoe"))
            || has_any(&n, &["tic tac toe", "tic-tac-toe", "x o", "اكس او", "اكس أو", "لعبه xo", "لعبة xo", "العب xo", "لنلعب xo", "نلعب xo"]);
        let wants_play_generic = has_any(&n, &["play with me", "play a game", "play game", "العب معي", "نلعب لعبه", "لنلعب", "هيا نلعب", "اريد اللعب", "بدي العب"]);
        if wants_xo_word || wants_play_generic {
            let msg = if ar { "هيا نلعب XO! ابدأ أنت بـ X ولنرَ من سيفوز." } else { "Let's play XO! You're X — let's see who wins." };
            return Some((AgentAction::PlayXo, msg.into()));
        }
    }
    if has_any(&n, &["reset quick tiles", "اعاده ضبط البلاطات"]) {
        let msg = if ar { "تمت إعادة البلاطات الأربع إلى الوضع الافتراضي." } else { "Reset the four quick tiles to defaults." };
        return Some((AgentAction::ResetQuickTiles, msg.into()));
    }
    if has_any(&n, &["reset quick actions", "reset buttons", "اعاده ضبط الازرار"]) {
        let msg = if ar { "تمت إعادة أزرار الإجراءات السريعة إلى الوضع الافتراضي." } else { "Reset quick action buttons to defaults." };
        return Some((AgentAction::ResetQuickShortcuts, msg.into()));
    }

    // 11. Open Smooth settings pages / panels directly.
    if has_any(&n, &["open", "show", "go to", "افتح", "اذهب"]) {
        let pages: &[(&[&str], AgentPage, &str, &str)] = &[
            (&["bar settings", "taskbar settings", "اعدادات الشريط"], AgentPage::SettingsBar, "Opened Bar settings.", "تم فتح إعدادات الشريط."),
            (&["appearance", "look", "اعدادات المظهر", "المظهر"], AgentPage::SettingsLook, "Opened Appearance settings.", "تم فتح إعدادات المظهر."),
            (&["shortcut", "shortcuts", "الاختصارات"], AgentPage::SettingsKeys, "Opened Shortcuts settings.", "تم فتح إعدادات الاختصارات."),
            (&["ai settings", "ai limits", "اعدادات الذكاء", "الذكاء الاصطناعي"], AgentPage::SettingsAi, "Opened AI settings.", "تم فتح إعدادات الذكاء الاصطناعي."),
            (&["home settings", "اعدادات الرئيسيه"], AgentPage::SettingsHome, "Opened Home panel settings.", "تم فتح إعدادات اللوحة الرئيسية."),
            (&["settings", "الاعدادات"], AgentPage::SettingsGeneral, "Opened Settings.", "تم فتح الإعدادات."),
            (&["quick settings", "الاعدادات السريعه"], AgentPage::Quick, "Opened Quick settings.", "تم فتح الإعدادات السريعة."),
            (&["clipboard", "الحافظه"], AgentPage::Clips, "Opened Clipboard history.", "تم فتح الحافظة."),
            (&["desktops", "اسطح المكتب"], AgentPage::Desktops, "Opened Desktops.", "تم فتح أسطح المكتب."),
            (&["weather", "الطقس"], AgentPage::Weather, "Opened Weather.", "تم فتح الطقس."),
        ];
        for (keys, page, en_m, ar_m) in pages {
            if has_any(&n, keys) {
                return Some((AgentAction::OpenPage(*page), if ar { (*ar_m).into() } else { (*en_m).into() }));
            }
        }
    }

    None
}

/// Detects when the user wrote in Arabic, even when mixing English tech terms (e.g. "ما هو Git و GitHub؟").
fn prefers_arabic(text: &str) -> bool {
    if is_mostly_arabic(text) {
        return true;
    }
    let first_alpha = text.chars().find(|c| c.is_alphabetic());
    if first_alpha.is_some_and(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
        return true;
    }
    let mut ar = 0usize;
    let mut lat = 0usize;
    for ch in text.chars() {
        if ('\u{0600}'..='\u{06FF}').contains(&ch) {
            ar += 1;
        } else if ch.is_ascii_alphabetic() {
            lat += 1;
        }
    }
    ar >= 3 && ar * 2 >= lat
}

/// Attempts to interpret `input` as one or more direct Smooth Agent commands.
/// Returns `None` when the message is a question or free-form chat rather than an action command.
pub fn try_execute_command(input: &str, cfg: &Config) -> Option<AgentReply> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let ar = prefers_arabic(trimmed);
    let mut actions = vec![];
    let mut lines = vec![];
    for clause in split_clauses(trimmed) {
        if let Some((mins, note)) = parse_timed_reminder(clause) {
            actions.push(AgentAction::CountdownTimer(mins));
            if let Some(task) = note {
                actions.push(AgentAction::AddTodo(task.clone()));
                lines.push(if ar {
                    format!("تم ضبط مؤقت لمدة {mins} دقيقة وإضافة التذكير في Home: {task}")
                } else {
                    format!("Started a {mins}-minute timer and added reminder to Home: {task}")
                });
            } else {
                lines.push(if ar { format!("تم ضبط تذكير (مؤقت) لمدة {mins} دقيقة.") } else { format!("Started a {mins}-minute reminder timer.") });
            }
            continue;
        }
        if let Some((act, summary)) = parse_single_clause(clause, cfg, ar) {
            actions.push(act);
            lines.push(summary);
        }
    }
    if actions.is_empty() {
        return None;
    }
    let undoable = actions.iter().any(AgentAction::modifies_config);
    let mut mem = AgentMemory { last_ar: ar, ..Default::default() };
    for a in &actions {
        match a {
            AgentAction::Volume(v) => {
                mem.last_intent = Some(LastIntent::Volume);
                mem.last_level = Some(*v);
            }
            AgentAction::Mute(_) => mem.last_intent = Some(LastIntent::Volume),
            AgentAction::Brightness(v) => {
                mem.last_intent = Some(LastIntent::Brightness);
                mem.last_level = Some(*v);
            }
            AgentAction::FocusTimer(_) | AgentAction::CountdownTimer(_) => mem.last_intent = Some(LastIntent::Timer),
            _ => {}
        }
    }
    Some(AgentReply { text: lines.join("\n"), actions, undoable, open_page: None, choices: vec![], memory: mem })
}

/// Maps common Arabic app names to English equivalents so users can say e.g. "افتح ديسكورد" or "افتح الرسام".
fn arabic_app_alias(norm_query: &str) -> Option<&'static str> {
    match norm_query {
        "ديسكورد" | "الديسكورد" => Some("discord"),
        "كروم" | "غوغل كروم" | "جوجل كروم" => Some("chrome"),
        "واتساب" | "الواتساب" | "واتس" => Some("whatsapp"),
        "تيليجرام" | "تلغرام" | "تليجرام" => Some("telegram"),
        "سبوتيفاي" => Some("spotify"),
        "ستيم" => Some("steam"),
        "الرسام" | "رسام" => Some("paint"),
        "المفكره" | "مفكره" => Some("notepad"),
        "الحاسبه" | "الاله الحاسبه" | "اله حاسبه" => Some("calculator"),
        "مدير المهام" => Some("task manager"),
        "الطرفيه" | "موجه الاوامر" => Some("terminal"),
        "مستكشف الملفات" | "الملفات" => Some("explorer"),
        "لوحه التحكم" => Some("control panel"),
        "المتجر" | "متجر مايكروسوفت" => Some("microsoft store"),
        "الصور" => Some("photos"),
        "ايدج" | "ادج" => Some("edge"),
        "فايرفوكس" => Some("firefox"),
        "بريف" => Some("brave"),
        "وورد" => Some("word"),
        "اكسل" => Some("excel"),
        "باوربوينت" => Some("powerpoint"),
        "فيجوال ستوديو" => Some("visual studio"),
        "كود" | "في اس كود" => Some("visual studio code"),
        "فوتوشوب" => Some("photoshop"),
        "بلندر" => Some("blender"),
        "اوبس" => Some("obs"),
        "انستغرام" | "انستقرام" => Some("instagram"),
        "يوتيوب" => Some("youtube"),
        "فيسبوك" => Some("facebook"),
        _ => None,
    }
}

/// Built-in Windows tools & settings pages used as a fallback if an app isn't listed in Start shortcuts.
fn builtin_windows_target(norm_query: &str) -> Option<(&'static str, &'static str)> {
    match norm_query {
        "task manager" | "taskmgr" | "مدير المهام" => Some(("Task Manager", "taskmgr.exe")),
        "calculator" | "calc" | "الحاسبه" | "الاله الحاسبه" => Some(("Calculator", "calc.exe")),
        "notepad" | "المفكره" => Some(("Notepad", "notepad.exe")),
        "paint" | "mspaint" | "الرسام" => Some(("Paint", "mspaint.exe")),
        "explorer" | "file explorer" | "files" | "مستكشف الملفات" | "الملفات" => Some(("File Explorer", "explorer.exe")),
        "terminal" | "windows terminal" | "wt" | "الطرفيه" => Some(("Terminal", "wt.exe")),
        "cmd" | "command prompt" | "موجه الاوامر" => Some(("Command Prompt", "cmd.exe")),
        "powershell" => Some(("PowerShell", "powershell.exe")),
        "control panel" | "control" | "لوحه التحكم" => Some(("Control Panel", "control.exe")),
        "snipping tool" | "screenshot" | "تصوير الشاشه" => Some(("Snipping Tool", "ms-screenclip:")),
        "display settings" | "اعدادات الشاشه" => Some(("Display settings", "ms-settings:display")),
        "sound settings" | "اعدادات الصوت" => Some(("Sound settings", "ms-settings:sound")),
        "bluetooth settings" | "اعدادات البلوتوث" => Some(("Bluetooth settings", "ms-settings:bluetooth")),
        "wifi settings" | "wi fi settings" | "اعدادات الواي فاي" => Some(("Wi-Fi settings", "ms-settings:network-wifi")),
        "windows update" | "تحديثات ويندوز" => Some(("Windows Update", "ms-settings:windowsupdate")),
        "storage settings" | "اعدادات التخزين" => Some(("Storage settings", "ms-settings:storagesense")),
        "startup apps" | "برامج الاقلاع" => Some(("Startup apps", "ms-settings:startupapps")),
        "windows security" | "defender" | "حمايه ويندوز" => Some(("Windows Security", "windowsdefender:")),
        _ => None,
    }
}

/// Extracts an app name from launch commands like `"افتح لي Discord"`, `"شغل Chrome"`, or `"open Visual Studio"`.
pub fn parse_launch_query(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let norm = normalize(trimmed);
    if is_question(&norm) {
        return None;
    }

    // Match explicit Arabic or English launch verbs at the start of the sentence.
    let rest_raw = {
        let mut found: Option<&str> = None;
        let prefixes = [
            "افتح لي ",
            "أفتح لي ",
            "افتحلي ",
            "أفتحلي ",
            "افتح تطبيق ",
            "أفتح تطبيق ",
            "افتح برنامج ",
            "أفتح برنامج ",
            "افتح ",
            "أفتح ",
            "شغل لي ",
            "شغّل لي ",
            "شغلي ",
            "شغل تطبيق ",
            "شغّل تطبيق ",
            "شغل برنامج ",
            "شغّل برنامج ",
            "شغل ",
            "شغّل ",
            "فتح تطبيق ",
            "فتح برنامج ",
            "فتح ",
        ];
        for p in prefixes {
            if let Some(r) = trimmed.strip_prefix(p) {
                found = Some(r);
                break;
            }
        }
        if found.is_none() {
            let lower = trimmed.to_lowercase();
            for p in ["open app ", "launch app ", "start app ", "run app ", "open the ", "launch the ", "open ", "launch ", "start ", "run "] {
                if let Some(r) = lower.strip_prefix(p) {
                    let offset = trimmed.len() - r.len();
                    found = Some(&trimmed[offset..]);
                    break;
                }
            }
        }
        found?.trim()
    };

    // Strip polite suffixes / leading filler words.
    let mut cleaned = rest_raw.trim_matches(|c: char| matches!(c, '"' | '\'' | '«' | '»' | '?' | '؟' | '.' | '!'));
    for lead in ["لي ", "تطبيق ", "برنامج ", "البرنامج ", "التطبيق ", "app ", "program ", "the "] {
        if let Some(r) = cleaned.strip_prefix(lead) {
            cleaned = r.trim();
        } else if cleaned.to_lowercase().starts_with(lead) {
            cleaned = cleaned[lead.len()..].trim();
        }
    }
    for tail in [" من فضلك", " لو سمحت", " رجاء", " please", " pls", " for me", " app", " program"] {
        if cleaned.to_lowercase().ends_with(tail) {
            cleaned = cleaned[..cleaned.len() - tail.len()].trim();
        }
    }
    let cleaned = cleaned.trim_matches(|c: char| matches!(c, '"' | '\'' | '«' | '»' | '?' | '؟' | '.' | '!'));
    if cleaned.len() < 2 {
        return None;
    }

    // Avoid capturing live-status queries like "open apps" / "open windows".
    let cn = normalize(cleaned);
    if matches!(cn.as_str(), "apps" | "windows" | "my apps" | "running apps" | "التطبيقات المفتوحه" | "النوافذ المفتوحه") {
        return None;
    }
    Some(cleaned.to_string())
}

/// Ranks installed apps matching `query` using Smooth's fuzzy Start-menu scorer and Arabic aliases.
pub fn match_installed_apps(query: &str, apps: &[AppChoice]) -> Vec<AppChoice> {
    let q_norm = normalize(query);
    let alias = arabic_app_alias(&q_norm);
    let mut scored: Vec<(i32, bool, AppChoice)> = vec![];

    for app in apps {
        let s1 = crate::search::score(query, &app.name);
        let s2 = alias.and_then(|a| crate::search::score(a, &app.name));
        let Some(score) = s1.max(s2) else { continue };
        let exact = app.name.eq_ignore_ascii_case(query) || alias.is_some_and(|a| app.name.eq_ignore_ascii_case(a));
        scored.push((score, exact, app.clone()));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.name.len().cmp(&b.2.name.len())));

    // Deduplicate identical app ids while preserving highest score.
    let mut deduped: Vec<(i32, AppChoice)> = vec![];
    for (score, _, app) in scored {
        if !deduped.iter().any(|(_, a)| a.id == app.id) {
            deduped.push((score, app));
        }
    }
    if deduped.is_empty() {
        return vec![];
    }

    // Prefer strong prefix/word matches (>= 580). Only fall back to weaker fuzzy matches if no strong match exists.
    let strong: Vec<AppChoice> = deduped.iter().filter(|(s, _)| *s >= 580).take(6).map(|(_, a)| a.clone()).collect();
    let mut picked = if !strong.is_empty() {
        strong
    } else {
        let best = deduped[0].0;
        deduped.into_iter().filter(|(s, _)| *s >= 160 && best - *s <= 220).take(6).map(|(_, a)| a).collect()
    };

    // If two returned candidates share the exact same display name, qualify them with `detail` so the user can tell them apart.
    let mut counts: HashMap<String, usize> = HashMap::new();
    for a in &picked {
        *counts.entry(a.name.to_lowercase()).or_insert(0) += 1;
    }
    for a in &mut picked {
        if counts.get(&a.name.to_lowercase()).copied().unwrap_or(0) > 1 && !a.detail.is_empty() {
            a.name = format!("{} ({})", a.name, a.detail);
        }
    }
    picked
}

/// Optimal string alignment (Damerau-Levenshtein) edit distance: handles typos, missing letters,
/// and adjacent swaps (e.g. `"descord"` <-> `"discord"`, `"chorme"` <-> `"chrome"`).
fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (m, n) = (a.len(), b.len());
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (dp[i - 1][j] + 1).min(dp[i][j - 1] + 1).min(dp[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(dp[i - 2][j - 2] + 1);
            }
            dp[i][j] = best;
        }
    }
    dp[m][n]
}

/// Finds closest installed/running app matches when the user made a minor typo (e.g. `"descord"` -> `"Discord"`).
fn suggest_apps_by_typo(query: &str, apps: &[AppChoice]) -> Vec<AppChoice> {
    let q = normalize(query);
    let q_len = q.chars().count();
    if q_len < 4 {
        return vec![];
    }
    let max_dist = if q_len >= 6 { 2 } else { 1 };
    let mut scored: Vec<(usize, usize, AppChoice)> = vec![];
    for app in apps {
        let name_norm = normalize(&app.name);
        let mut best_d = damerau_levenshtein(&q, &name_norm);
        for word in name_norm.split_whitespace() {
            if word.chars().count() >= 4 {
                best_d = best_d.min(damerau_levenshtein(&q, word));
            }
        }
        if best_d <= max_dist {
            scored.push((best_d, app.name.len(), app.clone()));
        }
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut out: Vec<AppChoice> = vec![];
    let min_d = scored.first().map(|s| s.0).unwrap_or(usize::MAX);
    for (d, _, app) in scored {
        if d > min_d || out.len() >= 4 {
            break;
        }
        if !out.iter().any(|x| x.id == app.id) {
            out.push(app);
        }
    }
    out
}

fn choice_reply(chosen: &AppChoice, ar: bool) -> AgentReply {
    let (act, intent, text) = match chosen.op {
        AppChoiceOp::Launch => (AgentAction::LaunchApp(chosen.id.clone()), LastIntent::LaunchApp, if ar { format!("جاري فتح {}…", chosen.name) } else { format!("Opening {}…", chosen.name) }),
        AppChoiceOp::Close => (AgentAction::CloseApp(chosen.id.clone()), LastIntent::CloseApp, if ar { format!("تم إغلاق {}.", chosen.name) } else { format!("Closed {}.", chosen.name) }),
        AppChoiceOp::EndTask => (AgentAction::EndTask(chosen.id.clone()), LastIntent::CloseApp, if ar { format!("تم إنهاء {}.", chosen.name) } else { format!("Ended {}.", chosen.name) }),
    };
    let memory = AgentMemory { last_intent: Some(intent), last_app: Some(chosen.clone()), last_ar: ar, ..Default::default() };
    AgentReply { text, actions: vec![act], undoable: false, open_page: None, choices: vec![], memory }
}

/// Resolves a follow-up reply (e.g. `"1"`, `"الثاني"`, `"Code"`, `"نعم"`, or `"cancel"`) after the agent offered apps.
pub fn resolve_pending_app_choice(input: &str, pending: &[AppChoice]) -> Option<AgentReply> {
    resolve_pending_app_choice_with_lang(input, pending, false)
}

pub fn resolve_pending_app_choice_with_lang(input: &str, pending: &[AppChoice], prev_ar: bool) -> Option<AgentReply> {
    if pending.is_empty() {
        return None;
    }
    let trimmed = input.trim();
    let ar = prefers_arabic(trimmed) || (prev_ar && trimmed.split_whitespace().count() <= 2);
    let norm = normalize(trimmed);

    if matches!(norm.as_str(), "cancel" | "nevermind" | "none" | "no" | "nope" | "الغاء" | "الغي" | "لا" | "خلاص") {
        let text = if ar { "حسناً، تم الإلغاء." } else { "Okay, cancelled." };
        let mut r = AgentReply::plain(text);
        r.memory.last_ar = ar;
        return Some(r);
    }

    // Confirm a single typo suggestion ("هل تقصد Discord؟" -> "نعم" / "yes").
    if pending.len() == 1 && matches!(norm.as_str(), "yes" | "yep" | "yeah" | "sure" | "ok" | "okay" | "نعم" | "اجل" | "اه" | "يب" | "واخا" | "تمام" | "ماشي" | "اوكي") {
        return Some(choice_reply(&pending[0], ar));
    }

    // 1. Numeric / ordinal selection ("1", "2", "الأول", "second"...).
    let idx = match norm.as_str() {
        "1" | "الاول" | "اول" | "الواحد" | "first" | "one" => Some(0),
        "2" | "الثاني" | "ثاني" | "second" | "two" => Some(1),
        "3" | "الثالث" | "ثالث" | "third" | "three" => Some(2),
        "4" | "الرابع" | "رابع" | "fourth" | "four" => Some(3),
        "5" | "الخامس" | "خامس" | "fifth" | "five" => Some(4),
        "6" | "السادس" | "سادس" | "sixth" | "six" => Some(5),
        _ => norm.strip_prefix("رقم ").and_then(|n| n.parse::<usize>().ok()).and_then(|n| n.checked_sub(1)),
    };
    if let Some(chosen) = idx.and_then(|i| pending.get(i)) {
        return Some(choice_reply(chosen, ar));
    }

    // 2. Short distinguishing name fragment that uniquely picks one candidate (e.g. "PTB", "Code", or corrected "discord").
    if norm.split_whitespace().count() <= 4 && !is_question(&norm) {
        let matches: Vec<&AppChoice> = pending.iter().filter(|a| crate::search::score(trimmed, &a.name).is_some_and(|s| s >= 260)).collect();
        if matches.len() == 1 {
            return Some(choice_reply(matches[0], ar));
        }
    }

    None
}

/// Extracts `(app_query, force)` from close/quit/kill commands like `"اغلق discord"`, `"اغلق discord نهائياً"`, or `"close chrome"`.
pub fn parse_close_query(input: &str) -> Option<(String, bool)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let norm = normalize(trimmed);
    if is_question(&norm) {
        return None;
    }

    let mut force = has_any(&norm, &["force", "kill", "end task", "نهاييا", "نهايي", "بالقوه", "اجباري", "اقتل", "انهاء"]);
    let rest_raw = {
        let mut found: Option<&str> = None;
        let ar_prefixes = [
            "اغلق لي ",
            "أغلق لي ",
            "اغلقلي ",
            "أغلقلي ",
            "اغلق تطبيق ",
            "أغلق تطبيق ",
            "اغلق برنامج ",
            "أغلق برنامج ",
            "اغلق ",
            "أغلق ",
            "سكر لي ",
            "سكّر لي ",
            "سكر تطبيق ",
            "سكر برنامج ",
            "سكر ",
            "سكّر ",
            "اقفل تطبيق ",
            "أقفل تطبيق ",
            "اقفل برنامج ",
            "أقفل برنامج ",
            "اقفل لي ",
            "أقفل لي ",
            "اقفل ",
            "أقفل ",
            "انهاء مهمة ",
            "إنهاء مهمة ",
            "انهي تطبيق ",
            "أنهي تطبيق ",
            "انهي برنامج ",
            "أنهي برنامج ",
            "انهي ",
            "أنهي ",
            "اوقف تطبيق ",
            "أوقف تطبيق ",
            "اوقف برنامج ",
            "أوقف برنامج ",
            "اقتل ",
        ];
        for p in ar_prefixes {
            if let Some(r) = trimmed.strip_prefix(p) {
                if p.contains("انه") || p.contains("إنه") || p.contains("اقتل") {
                    force = true;
                }
                found = Some(r);
                break;
            }
        }
        if found.is_none() {
            let lower = trimmed.to_lowercase();
            for (p, is_force) in [
                ("force close ", true),
                ("force quit ", true),
                ("end task ", true),
                ("kill app ", true),
                ("kill ", true),
                ("close app ", false),
                ("quit app ", false),
                ("close the ", false),
                ("close ", false),
                ("quit ", false),
                ("exit ", false),
            ] {
                if let Some(r) = lower.strip_prefix(p) {
                    let offset = trimmed.len() - r.len();
                    force |= is_force;
                    found = Some(&trimmed[offset..]);
                    break;
                }
            }
        }
        found?.trim()
    };

    let mut cleaned = rest_raw.trim_matches(|c: char| matches!(c, '"' | '\'' | '«' | '»' | '?' | '؟' | '.' | '!'));
    for lead in ["لي ", "تطبيق ", "برنامج ", "البرنامج ", "التطبيق ", "app ", "program ", "the "] {
        if let Some(r) = cleaned.strip_prefix(lead) {
            cleaned = r.trim();
        } else if cleaned.to_lowercase().starts_with(lead) {
            cleaned = cleaned[lead.len()..].trim();
        }
    }
    for tail in [" نهائياً", " نهائيا", " نهائي", " بالقوة", " إجباري", " اجباري", " من فضلك", " لو سمحت", " please", " pls", " force", " forcefully", " now", " app", " program"]
    {
        if cleaned.to_lowercase().ends_with(tail) {
            cleaned = cleaned[..cleaned.len() - tail.len()].trim();
        }
    }
    let cleaned = cleaned.trim_matches(|c: char| matches!(c, '"' | '\'' | '«' | '»' | '?' | '؟' | '.' | '!'));
    if cleaned.len() < 2 {
        return None;
    }
    let cn = normalize(cleaned);
    if matches!(cn.as_str(), "chat" | "timer" | "desktop" | "screen" | "المحادثه" | "الموقت" | "سطح المكتب" | "الشاشه") {
        return None;
    }
    Some((cleaned.to_string(), force))
}

fn close_from_query(query: &str, force: bool, running: &[AppChoice], ar: bool) -> AgentReply {
    let mut matches = match_installed_apps(query, running);
    for m in &mut matches {
        m.op = if force || m.op == AppChoiceOp::EndTask { AppChoiceOp::EndTask } else { AppChoiceOp::Close };
    }

    match matches.len() {
        1 => choice_reply(&matches[0], ar),
        2.. => {
            let list = matches.iter().enumerate().map(|(i, a)| format!("{}. {}", i + 1, a.name)).collect::<Vec<_>>().join("\n");
            let text = if ar {
                format!("وجدت أكثر من تطبيق مفتوح مطابق لـ «{query}»، أيّ واحد تريد إغلاقه؟\n{list}\nاضغط على التطبيق أدناه أو اكتب رقمه:")
            } else {
                format!("I found multiple running apps matching \"{query}\" — which one would you like to close?\n{list}\nClick an app below or type its number:")
            };
            let memory = AgentMemory { last_intent: Some(LastIntent::CloseRetry), last_ar: ar, ..Default::default() };
            AgentReply { text, actions: vec![], undoable: false, open_page: None, choices: matches, memory }
        }
        0 => {
            let mut suggested = suggest_apps_by_typo(query, running);
            for m in &mut suggested {
                m.op = if force || m.op == AppChoiceOp::EndTask { AppChoiceOp::EndTask } else { AppChoiceOp::Close };
            }
            if suggested.len() == 1 {
                let s = &suggested[0];
                let text = if ar {
                    format!("لم أجد «{query}» مفتوحاً — هل تقصد إغلاق «{}»؟ اضغط عليه أو اكتب «نعم»:", s.name)
                } else {
                    format!("\"{query}\" isn't open — did you mean to close \"{}\"? Click below or reply \"yes\":", s.name)
                };
                let memory = AgentMemory { last_intent: Some(LastIntent::CloseRetry), last_ar: ar, ..Default::default() };
                return AgentReply { text, actions: vec![], undoable: false, open_page: None, choices: suggested, memory };
            }
            let text = if ar { format!("تطبيق «{query}» غير مفتوح حالياً.") } else { format!("\"{query}\" doesn't appear to be running right now.") };
            let mut r = AgentReply::plain(text).with_intent(LastIntent::CloseRetry);
            r.memory.last_ar = ar;
            r
        }
    }
}

/// Attempts to close (or force-end) a currently running application, or asks which one if multiple match.
pub fn try_close_app(input: &str, running: &[AppChoice]) -> Option<AgentReply> {
    let (query, force) = parse_close_query(input)?;
    let ar = prefers_arabic(input);
    Some(close_from_query(&query, force, running, ar))
}

fn launch_from_query(query: &str, apps: &[AppChoice], ar: bool) -> AgentReply {
    let matches = match_installed_apps(query, apps);

    match matches.len() {
        1 => choice_reply(&matches[0], ar),
        2.. => {
            let list = matches.iter().enumerate().map(|(i, a)| format!("{}. {}", i + 1, a.name)).collect::<Vec<_>>().join("\n");
            let text = if ar {
                format!("وجدت أكثر من تطبيق مطابق لـ «{query}»، أيّ واحد تريد فتحه؟\n{list}\nاضغط على التطبيق أدناه أو اكتب رقمه:")
            } else {
                format!("I found multiple apps matching \"{query}\" — which one would you like to open?\n{list}\nClick an app below or type its number:")
            };
            let memory = AgentMemory { last_intent: Some(LastIntent::LaunchRetry), last_ar: ar, ..Default::default() };
            AgentReply { text, actions: vec![], undoable: false, open_page: None, choices: matches, memory }
        }
        0 => {
            let q_norm = normalize(query);
            let target = builtin_windows_target(&q_norm).or_else(|| arabic_app_alias(&q_norm).and_then(builtin_windows_target));
            if let Some((label, uri)) = target {
                let text = if ar { format!("جاري فتح {label}…") } else { format!("Opening {label}…") };
                let memory = AgentMemory { last_intent: Some(LastIntent::LaunchApp), last_ar: ar, ..Default::default() };
                return AgentReply { text, actions: vec![AgentAction::OpenUrl(uri.into())], undoable: false, open_page: None, choices: vec![], memory };
            }
            let suggested = suggest_apps_by_typo(query, apps);
            if !suggested.is_empty() {
                let text = if suggested.len() == 1 {
                    let s = &suggested[0];
                    if ar {
                        format!("لم أجد «{query}» بالضبط — هل تقصد «{}»؟ اضغط عليه أدناه أو اكتب «نعم» لفتحه:", s.name)
                    } else {
                        format!("I couldn't find \"{query}\" — did you mean \"{}\"? Click below or reply \"yes\" to open:", s.name)
                    }
                } else {
                    let list = suggested.iter().enumerate().map(|(i, a)| format!("{}. {}", i + 1, a.name)).collect::<Vec<_>>().join("\n");
                    if ar {
                        format!("لم أجد «{query}» بالضبط — هل تقصد أحد هذه التطبيقات؟\n{list}")
                    } else {
                        format!("Couldn't find \"{query}\" — did you mean one of these?\n{list}")
                    }
                };
                let memory = AgentMemory { last_intent: Some(LastIntent::LaunchRetry), last_ar: ar, ..Default::default() };
                return AgentReply { text, actions: vec![], undoable: false, open_page: None, choices: suggested, memory };
            }
            let text = if ar {
                format!("لم أجد تطبيقاً باسم «{query}» على جهازك. اكتب الاسم الصحيح مباشرة لأفتحه لك، أو اضغط زر Windows للبحث الشامل.")
            } else {
                format!("I couldn't find an installed app matching \"{query}\". Type the corrected app name directly and I'll open it, or press Win to search.")
            };
            let mut r = AgentReply::plain(text).with_intent(LastIntent::LaunchRetry);
            r.memory.last_ar = ar;
            r
        }
    }
}

/// Attempts to open an installed application (or ask the user to choose / suggest closest typo fix).
pub fn try_launch_app(input: &str, apps: &[AppChoice]) -> Option<AgentReply> {
    let query = parse_launch_query(input)?;
    let ar = prefers_arabic(input);
    Some(launch_from_query(&query, apps, ar))
}

/// Like `needs_live_stats`, but also recognizes contextual follow-ups (like `"والرام؟"` or `"أعلى تطبيق؟"`)
/// immediately after a PC resource question.
pub fn needs_live_stats_with_memory(input: &str, mem: &AgentMemory) -> bool {
    if needs_live_stats(input) {
        return true;
    }
    let in_stats = matches!(mem.last_intent, Some(LastIntent::StatsCpu | LastIntent::StatsRam | LastIntent::StatsDisk | LastIntent::StatsNet | LastIntent::StatsAll));
    if !in_stats {
        return false;
    }
    let norm = normalize(input);
    norm.split_whitespace().count() <= 6
        && has_phrase(
            &norm,
            &[
                "ram",
                "memory",
                "disk",
                "storage",
                "network",
                "cpu",
                "which app",
                "what app",
                "top app",
                "who",
                "more",
                "الرام",
                "والرام",
                "الذاكره",
                "والذاكره",
                "القرص",
                "والقرص",
                "المساحه",
                "والمساحه",
                "الشبكه",
                "والشبكه",
                "النت",
                "والنت",
                "المعالج",
                "والمعالج",
                "اي تطبيق",
                "اي برنامج",
                "اعلي تطبيق",
                "اكثر تطبيق",
                "اكثر برنامج",
                "من الاكثر",
            ],
        )
}

/// Returns `true` when the user is asking for real-time PC resource usage (CPU, RAM, Disk, Network, or top apps),
/// so the shell can take a fast one-shot live reading on demand while keeping 0% idle CPU.
pub fn needs_live_stats(input: &str) -> bool {
    let norm = normalize(input);
    if norm.is_empty() || norm.split_whitespace().count() > 14 {
        return false;
    }
    // Exclude direct taskbar hide/show commands ("show cpu", "hide ram").
    if has_phrase(&norm, &["show", "hide", "enable", "disable", "اظهر", "اخف", "اخفي"]) {
        return false;
    }
    let has_cpu = has_phrase(&norm, &["cpu", "processor", "معالج", "المعالج", "للمعالج", "بروسيسور"]);
    let has_ram = has_phrase(&norm, &["ram", "memory", "mem", "رام", "الرام", "للرام", "ذاكره", "الذاكره", "للذاكره"]);
    let has_disk = has_phrase(&norm, &["disk", "disks", "storage", "hard drive", "قرص", "القرص", "الاقراص", "مساحه", "المساحه", "التخزين"]);
    let has_net = has_phrase(&norm, &["network", "internet", "download", "upload", "traffic", "bandwidth", "الشبكه", "النت", "الانترنت"]);
    let has_resource = has_cpu || has_ram || has_disk || has_net;

    let asks_live = has_phrase(
        &norm,
        &[
            "usage",
            "using",
            "uses",
            "used",
            "eating",
            "load",
            "stats",
            "status",
            "top",
            "most",
            "highest",
            "heaviest",
            "heavy",
            "free",
            "left",
            "space",
            "speed",
            "processes",
            "my",
            "current",
            "now",
            "استهلاك",
            "استهلاكا",
            "يستهلك",
            "تستهلك",
            "مستهلك",
            "اعلي",
            "اكثر",
            "اثقل",
            "كم",
            "حاليا",
            "الان",
            "حاله",
            "اداء",
            "موارد",
            "سرعه",
            "مساحه",
            "المساحه",
            "متبقيه",
            "فارغه",
        ],
    );

    // Exclude educational definitions ("what is CPU", "difference between CPU and GPU") unless live usage is requested.
    if !asks_live && has_phrase(&norm, &["what is", "difference", "vs", "explain", "define", "ما هو", "ما هي", "الفرق بين", "اشرح", "تعريف"]) {
        return false;
    }
    // Short direct status queries ("cpu", "ram", "disk", "المعالج", "الرام", "القرص").
    if matches!(norm.as_str(), "cpu" | "ram" | "memory" | "mem" | "disk" | "disks" | "storage" | "network" | "stats" | "المعالج" | "الرام" | "الذاكره" | "القرص" | "المساحه" | "الشبكه")
    {
        return true;
    }
    if has_resource && asks_live {
        return true;
    }
    has_phrase(
        &norm,
        &[
            "pc stats",
            "system stats",
            "pc usage",
            "system usage",
            "pc resources",
            "system resources",
            "how is my pc",
            "top processes",
            "heavy apps",
            "موارد الحاسوب",
            "موارد الجهاز",
            "حاله الجهاز",
            "اداء الجهاز",
            "اثقل البرامج",
            "اثقل التطبيقات",
            "اعلي تطبيق",
            "اكثر تطبيق",
            "اكثر برنامج",
        ],
    )
}

fn is_stopword(term: &str) -> bool {
    matches!(
        term,
        // English stop words
        "the"
            | "is"
            | "are"
            | "was"
            | "were"
            | "be"
            | "been"
            | "to"
            | "of"
            | "in"
            | "on"
            | "at"
            | "for"
            | "with"
            | "about"
            | "from"
            | "by"
            | "an"
            | "as"
            | "and"
            | "or"
            | "not"
            | "what"
            | "whats"
            | "how"
            | "why"
            | "where"
            | "when"
            | "who"
            | "which"
            | "can"
            | "could"
            | "should"
            | "would"
            | "do"
            | "does"
            | "did"
            | "me"
            | "my"
            | "you"
            | "your"
            | "it"
            | "this"
            | "that"
            | "these"
            | "those"
            | "tell"
            | "explain"
            | "define"
            | "mean"
            | "means"
            | "please"
            | "pls"
            | "give"
            | "some"
            | "any"
            | "vs"
            // Arabic stop words (normalized)
            | "ما"
            | "ماهو"
            | "ماهي"
            | "هو"
            | "هي"
            | "في"
            | "من"
            | "علي"
            | "الي"
            | "عن"
            | "مع"
            | "هل"
            | "كيف"
            | "لماذا"
            | "ليش"
            | "اين"
            | "وين"
            | "متي"
            | "وش"
            | "شنو"
            | "ايه"
            | "يعني"
            | "اشرح"
            | "اعطني"
            | "قل"
            | "لي"
            | "هذا"
            | "هذه"
            | "التي"
            | "الذي"
            | "ان"
            | "او"
            | "يا"
            | "تعريف"
            | "فضلك"
            | "سمحت"
    )
}

/// Lightweight Arabic/English stemmer for TF-IDF: strips Arabic definite article/proclitics (`ال`, `لل`, `بال`, `وال`...)
/// and simple English plural `-s` so `"البرمجة"` matches `"برمجة"` and `"planets"` matches `"planet"` at full weight.
fn stem_term(term: &str) -> &str {
    for p in ["وال", "بال", "كال", "فال", "لل", "ال"] {
        if let Some(rest) = term.strip_prefix(p) {
            if rest.chars().count() >= 3 {
                return rest;
            }
        }
    }
    if term.is_ascii() && term.len() >= 5 && term.ends_with('s') && !term.ends_with("ss") && !term.ends_with("us") && !term.ends_with("is") {
        return &term[..term.len() - 1];
    }
    term
}

/// Pure-Rust TF-IDF + cosine similarity search across the built-in bilingual Knowledge Base.
fn tfidf_match(query_norm: &str) -> Option<(usize, f32)> {
    let q_terms: Vec<&str> = tokens(query_norm).into_iter().filter(|t| !is_stopword(t)).map(stem_term).collect();
    if q_terms.is_empty() {
        return None;
    }
    let docs: Vec<Vec<String>> = KB.iter().map(|e| tokens(&normalize(e.keywords)).into_iter().filter(|t| !is_stopword(t)).map(|t| stem_term(t).to_string()).collect()).collect();
    let n_docs = docs.len() as f32;

    // Document frequency per term across the knowledge base.
    let mut df: HashMap<&str, usize> = HashMap::new();
    for doc in &docs {
        let mut seen = std::collections::HashSet::new();
        for t in doc {
            if seen.insert(t.as_str()) {
                *df.entry(t.as_str()).or_insert(0) += 1;
            }
        }
    }

    let idf = |term: &str| -> f32 {
        let count = df.get(term).copied().unwrap_or(0) as f32;
        ((n_docs + 1.0) / (count + 1.0)).ln() + 1.0
    };

    // Query TF-IDF vector.
    let mut q_tf: HashMap<&str, f32> = HashMap::new();
    for &qt in &q_terms {
        *q_tf.entry(qt).or_insert(0.0) += 1.0;
    }
    let mut q_vec: Vec<(&str, f32)> = q_tf.into_iter().map(|(t, c)| (t, c * idf(t))).collect();
    let q_norm = q_vec.iter().map(|(_, w)| w * w).sum::<f32>().sqrt();
    if q_norm <= 1e-6 {
        return None;
    }
    for (_, w) in &mut q_vec {
        *w /= q_norm;
    }

    let mut best: Option<(usize, f32)> = None;
    for (idx, doc) in docs.iter().enumerate() {
        let mut d_tf: HashMap<&str, f32> = HashMap::new();
        for t in doc {
            *d_tf.entry(t.as_str()).or_insert(0.0) += 1.0;
        }
        let d_norm = d_tf.iter().map(|(t, c)| (c * idf(t)).powi(2)).sum::<f32>().sqrt();
        if d_norm <= 1e-6 {
            continue;
        }
        let mut dot = 0.0f32;
        for &(qt, qw) in &q_vec {
            if let Some(&c) = d_tf.get(qt) {
                dot += qw * (c * idf(qt) / d_norm);
            } else if qt.chars().count() >= 4 {
                // Soft stem/prefix fallback for longer words (e.g. "monitors" <-> "monitor", "البرمجة" <-> "برمجة").
                if let Some((dt, c)) = d_tf.iter().find(|(dt, _)| dt.chars().count() >= 4 && (dt.contains(qt) || qt.contains(*dt))) {
                    dot += qw * (c * idf(dt) / d_norm) * 0.72;
                }
            }
        }
        if dot > best.map_or(0.0, |(_, s)| s) {
            best = Some((idx, dot));
        }
    }

    best.filter(|&(_, score)| score >= 0.17)
}

fn pick<'a>(options: &'a [&'a str], turn: usize) -> &'a str {
    options[turn % options.len()]
}

fn mix_seed(turn: usize, len: usize) -> usize {
    (turn.wrapping_add(1).wrapping_mul(2_654_435_761) ^ len.wrapping_mul(40_503)) >> 8
}

fn with_name(template: &str, name: &str) -> String {
    if name.is_empty() {
        template.replace(" يا {name}", "").replace(" {name}", "").replace(", {name}", "").replace("{name}", "")
    } else {
        template.replace("{name}", name)
    }
}

fn fmt_speed(bps: f64) -> String {
    let kbps = bps / 1024.0;
    if kbps >= 1024.0 {
        format!("{:.1} MB/s", kbps / 1024.0)
    } else if kbps >= 1.0 {
        format!("{:.0} KB/s", kbps)
    } else {
        "0 KB/s".into()
    }
}

/// Real-time answers across EVERY Smooth feature (weather & forecast, CPU/RAM/disk/network/top apps,
/// AI limits, screen time, notifications, clipboard, virtual desktops, volume/brightness, Wi-Fi/BT,
/// timer, calendar, to-dos, input language, open apps, battery, clock/date, music).
fn try_live_context(norm: &str, ctx: &AgentContext, ar: bool) -> Option<AgentReply> {
    let words = norm.split_whitespace().count();
    if words > 12 {
        return None;
    }

    // 1. Current time.
    if has_any(norm, &["what time", "time is it", "current time", "time now", "كم الساعه", "الساعه كم", "الوقت الان", "شحال الساعه", "قداش الساعه", "كم الوقت"]) && !ctx.time.is_empty()
    {
        let text = if ar { format!("الساعة الآن {} ({}).", ctx.time, ctx.date) } else { format!("It's {} ({}).", ctx.time, ctx.date) };
        return Some(AgentReply::plain(text));
    }

    // 2. Current date / day.
    if has_any(norm, &["what day", "what date", "today s date", "todays date", "today date", "تاريخ اليوم", "ما التاريخ", "كم اليوم", "ما هو اليوم", "اليوم شنو"]) && !ctx.date.is_empty()
    {
        let text = if ar { format!("اليوم هو {}.", ctx.date) } else { format!("Today is {}.", ctx.date) };
        return Some(AgentReply::plain(text));
    }

    // 3. Live weather & forecast (skip queries specifically about the Companion robot's weather reactions).
    if !has_any(norm, &["companion", "robot", "sticker", "روبوت", "ملصق"])
        && has_any(
            norm,
            &[
                "weather",
                "forecast",
                "temperature",
                "how hot",
                "how cold",
                "is it raining",
                "will it rain",
                "humidity",
                "wind speed",
                "الطقس",
                "حاله الطقس",
                "توقعات الطقس",
                "درجه الحراره",
                "كم الحراره",
                "الحراره اليوم",
                "كيف الجو",
                "الجو اليوم",
                "هل ستمطر",
                "الرطوبه",
                "سرعه الرياح",
            ],
        )
    {
        let text = match &ctx.weather {
            Some(w) if ar => {
                let place = if w.city.is_empty() { String::new() } else { format!(" في {}", w.city) };
                let mut lines = vec![format!("الطقس الآن{place}: {} · {} (الإحساس {}).", w.temp, w.sky, w.feels), format!("الرطوبة {}% · الرياح {}.", w.humidity, w.wind)];
                if !w.today_range.is_empty() {
                    lines.push(format!("اليوم: {}", w.today_range));
                }
                if !w.tomorrow.is_empty() {
                    lines.push(format!("غداً: {}", w.tomorrow));
                }
                lines.join("\n")
            }
            Some(w) => {
                let place = if w.city.is_empty() { String::new() } else { format!(" in {}", w.city) };
                let mut lines = vec![format!("Weather{place}: {} · {} (feels like {}).", w.temp, w.sky, w.feels), format!("Humidity {}% · Wind {}.", w.humidity, w.wind)];
                if !w.today_range.is_empty() {
                    lines.push(format!("Today: {}", w.today_range));
                }
                if !w.tomorrow.is_empty() {
                    lines.push(format!("Tomorrow: {}", w.tomorrow));
                }
                lines.join("\n")
            }
            None if ar => "لم يتم تحديد مدينتك بعد — افتح Weather لاختيار موقعك وسأخبرك بالطقس والتوقعات مباشرة.".into(),
            None => "No city is configured yet — open Weather to pick your location.".into(),
        };
        return Some(AgentReply::with_page(text, AgentPage::Weather).with_intent(LastIntent::Weather));
    }

    // 4. Live PC resources: CPU, RAM, Disks, Network traffic, and top heaviest apps.
    if needs_live_stats(norm) {
        let wants_cpu = has_phrase(norm, &["cpu", "processor", "معالج", "المعالج", "للمعالج", "بروسيسور"]);
        let wants_ram = has_phrase(norm, &["ram", "memory", "mem", "رام", "الرام", "للرام", "ذاكره", "الذاكره", "للذاكره"]);
        let wants_disk = has_phrase(norm, &["disk", "disks", "storage", "hard drive", "قرص", "القرص", "الاقراص", "مساحه", "المساحه", "التخزين"]);
        let wants_net = has_phrase(norm, &["network", "internet", "download", "upload", "traffic", "bandwidth", "الشبكه", "النت", "الانترنت"]);
        let wants_top = has_phrase(norm, &["top", "most", "highest", "heaviest", "heavy", "processes", "which app", "what app", "اعلي", "اكثر", "اثقل", "تطبيق", "برنامج", "برامج", "التطبيقات"]);
        let wants_all = (!wants_cpu && !wants_ram && !wants_disk && !wants_net) || has_phrase(norm, &["pc stats", "system stats", "resources", "موارد", "حاله الجهاز", "اداء الجهاز"]);

        let mut lines = vec![];
        if wants_all || wants_cpu {
            let min_pct = if wants_top { 1 } else { 2 };
            let shown_cpu: Vec<_> = ctx.top_cpu.iter().filter(|(_, p)| *p >= min_pct).take(3).collect();
            if wants_top && !wants_all {
                if !shown_cpu.is_empty() {
                    let items = shown_cpu.iter().map(|(n, p)| format!("{n} {p}%")).collect::<Vec<_>>().join(" · ");
                    if ar {
                        lines.push(format!("أعلى التطبيقات استهلاكاً للمعالج الآن (الإجمالي {}%):\n{items}", ctx.cpu_pct));
                    } else {
                        lines.push(format!("Top CPU apps right now (total {}%):\n{items}", ctx.cpu_pct));
                    }
                } else if ar {
                    lines.push(format!("لا يوجد تطبيق يستهلك المعالج بشكل ملحوظ الآن (الإجمالي {}% وكل التطبيقات قريبة من 0%).", ctx.cpu_pct));
                } else {
                    lines.push(format!("No app is using significant CPU right now (total {}%, all apps near 0%).", ctx.cpu_pct));
                }
            } else {
                let top = if !shown_cpu.is_empty() {
                    let items = shown_cpu.iter().map(|(n, p)| format!("{n} {p}%")).collect::<Vec<_>>().join(" · ");
                    if ar {
                        format!("\nأكثر البرامج استهلاكاً: {items}")
                    } else {
                        format!("\nTop CPU: {items}")
                    }
                } else if !wants_all && ctx.cpu_pct < 15 {
                    if ar { "\nالجهاز هادئ حالياً بدون برامج تستهلك المعالج." } else { "\nYour PC is calm right now with no heavy apps." }.into()
                } else {
                    String::new()
                };
                if ar {
                    lines.push(format!("استهلاك المعالج: {}%{top}", ctx.cpu_pct));
                } else {
                    lines.push(format!("CPU usage: {}%{top}", ctx.cpu_pct));
                }
            }
        }
        if wants_all || wants_ram {
            if ctx.mem_total_gb > 0.1 {
                let pct = ((ctx.mem_used_gb / ctx.mem_total_gb) * 100.0).round().clamp(0.0, 100.0) as u8;
                let top = if !ctx.top_mem.is_empty() && (!wants_all || wants_top) {
                    let items = ctx.top_mem.iter().take(3).map(|(n, mb)| format!("{n} {mb:.0} MB")).collect::<Vec<_>>().join(" · ");
                    if ar {
                        format!("\nأكثر البرامج استهلاكاً للذاكرة: {items}")
                    } else {
                        format!("\nTop RAM: {items}")
                    }
                } else {
                    String::new()
                };
                if ar {
                    lines.push(format!("استهلاك الذاكرة: {:.1} / {:.1} GB ({pct}%){top}", ctx.mem_used_gb, ctx.mem_total_gb));
                } else {
                    lines.push(format!("Memory (RAM): {:.1} / {:.1} GB ({pct}%){top}", ctx.mem_used_gb, ctx.mem_total_gb));
                }
            } else if ar {
                lines.push("بيانات الذاكرة غير متاحة حالياً.".into());
            } else {
                lines.push("Memory usage is unavailable right now.".into());
            }
        }
        if wants_all || wants_disk {
            if !ctx.disks.is_empty() {
                let ds = ctx
                    .disks
                    .iter()
                    .take(4)
                    .map(|d| {
                        let used = (d.total_gb - d.free_gb).max(0.0);
                        if ar {
                            format!("{}: متبقي {:.1} GB من {:.0} GB (نشاط {}%)", d.letter, d.free_gb, d.total_gb, d.busy_pct)
                        } else {
                            format!("{}: {:.1} GB free / {:.0} GB ({:.0} GB used, {}% active)", d.letter, d.free_gb, d.total_gb, used, d.busy_pct)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                lines.push(if ar { format!("الأقراص:\n{ds}") } else { format!("Storage:\n{ds}") });
            } else if !wants_all {
                lines.push(if ar { "لا توجد بيانات أقراص متاحة حالياً.".into() } else { "Disk info is unavailable right now.".into() });
            }
        }
        if wants_all || wants_net {
            let down = fmt_speed(ctx.net_down_bps);
            let up = fmt_speed(ctx.net_up_bps);
            if ar {
                lines.push(format!("الشبكة الآن: تنزيل {down} · رفع {up}"));
            } else {
                lines.push(format!("Network traffic: ↓ {down} · ↑ {up}"));
            }
        }
        let intent = if wants_all {
            LastIntent::StatsAll
        } else if wants_cpu {
            LastIntent::StatsCpu
        } else if wants_ram {
            LastIntent::StatsRam
        } else if wants_disk {
            LastIntent::StatsDisk
        } else {
            LastIntent::StatsNet
        };
        return Some(AgentReply::plain(lines.join("\n")).with_intent(intent));
    }

    // 5. AI Limits (Claude Code, Codex, T3 Code, custom limits).
    if has_any(norm, &["ai limits", "claude limit", "claude usage", "codex limit", "codex usage", "quota", "حدود الذكاء", "استهلاك كلود", "كم بقي من كلود", "حصه الذكاء", "كوتا"])
        && !has_any(norm, &["what is ", "ما هي ", "ما هو ", "explain ", "اشرح "])
    {
        let text = if ctx.ai_limits.is_empty() {
            if ar {
                "لا توجد حسابات AI limits مربوطة حالياً. يمكنك تفعيل Claude Code أو Codex أو T3 Code من Settings → AI limits."
            } else {
                "No AI limit accounts are connected yet. Connect Claude Code, Codex, or T3 Code in Settings → AI limits."
            }
            .into()
        } else if ar {
            format!("حدود الذكاء الاصطناعي حالياً:\n{}", ctx.ai_limits.join("\n"))
        } else {
            format!("Current AI limits:\n{}", ctx.ai_limits.join("\n"))
        };
        return Some(AgentReply::with_page(text, AgentPage::SettingsAi));
    }

    // 6. Screen time today.
    if has_any(norm, &["screen time", "how long have i used", "most used app", "وقت الشاشه", "كم استخدمت الجهاز", "كم استخدمت الحاسوب", "اكثر تطبيق استخدمته"])
    {
        let text = if ctx.screen_time_today.is_empty() {
            if ar { "لم يُسجَّل وقت شاشة لليوم بعد." } else { "No screen time recorded for today yet." }.into()
        } else {
            let top = if ctx.screen_time_top.is_empty() {
                String::new()
            } else {
                let list = ctx.screen_time_top.iter().take(3).map(|(a, d)| format!("• {a}: {d}")).collect::<Vec<_>>().join("\n");
                if ar {
                    format!("\nالأكثر استخداماً:\n{list}")
                } else {
                    format!("\nTop apps:\n{list}")
                }
            };
            if ar {
                format!("وقت الشاشة اليوم: {}.{top}", ctx.screen_time_today)
            } else {
                format!("Today's screen time: {}.{top}", ctx.screen_time_today)
            }
        };
        return Some(AgentReply::with_page(text, AgentPage::Home));
    }

    // 7. Notifications.
    if has_any(norm, &["my notifications", "any notifications", "unread notifications", "latest notification", "any messages", "الاشعارات", "عندي اشعارات", "هل لدي اشعارات", "اخر اشعار"])
        && !has_any(norm, &["clear", "hide", "disable", "امسح", "اخف"])
    {
        let text = if ctx.notifications.is_empty() {
            if ar { "لا توجد إشعارات غير مقروءة حالياً." } else { "You have no unread notifications right now." }.into()
        } else {
            let list = ctx.notifications.iter().take(4).map(|(app, title)| if title.is_empty() { format!("• {app}") } else { format!("• {app}: {title}") }).collect::<Vec<_>>().join("\n");
            if ar {
                format!("لديك {} إشعار(ات):\n{list}", ctx.notifications.len())
            } else {
                format!("You have {} notification(s):\n{list}", ctx.notifications.len())
            }
        };
        return Some(AgentReply::with_page(text, AgentPage::Home));
    }

    // 8. Clipboard history.
    if has_any(norm, &["what did i copy", "last copied", "my clipboard", "clipboard history", "اخر ما نسخت", "ماذا نسخت", "كم عنصر في الحافظه", "الحافظه"])
        && !has_any(norm, &["open", "clear", "افتح", "امسح"])
    {
        let text = if ctx.clipboard_count == 0 {
            if ar { "الحافظة فارغة حالياً." } else { "Your clipboard history is currently empty." }.into()
        } else {
            let latest = match &ctx.last_clip {
                Some(s) if ar => format!("\nآخر نص منسوخ: «{s}»"),
                Some(s) => format!("\nLatest text: \"{s}\""),
                None => String::new(),
            };
            if ar {
                format!("يوجد {} عنصر في الحافظة.{latest}", ctx.clipboard_count)
            } else {
                format!("You have {} item(s) in clipboard history.{latest}", ctx.clipboard_count)
            }
        };
        return Some(AgentReply::with_page(text, AgentPage::Clips));
    }

    // 9. Virtual desktops.
    if has_any(norm, &["how many desktops", "which desktop", "current desktop", "my desktops", "كم سطح مكتب", "اي سطح مكتب", "سطح المكتب الحالي"]) {
        let total = ctx.desktops.len().max(1);
        let cur = ctx.desktops.get(ctx.active_desktop).cloned().unwrap_or_else(|| format!("Desktop {}", ctx.active_desktop + 1));
        let text = if ar { format!("أنت الآن على «{cur}» (المجموع: {total} أسطح مكتب).") } else { format!("You're on \"{cur}\" ({total} virtual desktop(s) total).") };
        return Some(AgentReply::with_page(text, AgentPage::Desktops));
    }

    // 10. Current volume & audio output device.
    if has_any(norm, &["what is my volume", "current volume", "volume level", "audio device", "which speaker", "كم الصوت", "مستوي الصوت", "نسبه الصوت", "السماعه الحاليه"])
    {
        let dev = if ctx.audio_device.is_empty() { String::new() } else { format!(" ({})", ctx.audio_device) };
        let text = if ar {
            if ctx.muted {
                format!("الصوت مكتوم حالياً (المستوى {}%){dev}.", ctx.volume_pct)
            } else {
                format!("مستوى الصوت الآن {}%{dev}.", ctx.volume_pct)
            }
        } else if ctx.muted {
            format!("Sound is muted ({}%){dev}.", ctx.volume_pct)
        } else {
            format!("Current volume is {}%{dev}.", ctx.volume_pct)
        };
        return Some(AgentReply::with_page(text, AgentPage::Quick).with_intent(LastIntent::Volume));
    }

    // 11. Current brightness & connected monitors.
    if has_any(norm, &["what is brightness", "current brightness", "brightness level", "how many monitors", "how many screens", "كم الاضاءه", "كم السطوع", "مستوي الاضاءه", "كم شاشه"])
    {
        let text = match ctx.brightness_pct {
            Some(pct) if ar => format!("مستوى الإضاءة حالياً {pct}% (عدد الشاشات المتصلة: {}).", ctx.monitor_count.max(1)),
            Some(pct) => format!("Current brightness is {pct}% ({} monitor(s) connected).", ctx.monitor_count.max(1)),
            None if ar => format!("عدد الشاشات المتصلة: {} (تعذّر قراءة مستوى السطوع من الشاشة).", ctx.monitor_count.max(1)),
            None => format!("{} monitor(s) connected (brightness reading not supported by this display).", ctx.monitor_count.max(1)),
        };
        return Some(AgentReply::with_page(text, AgentPage::Quick).with_intent(LastIntent::Brightness));
    }

    // 12. Wi-Fi / Internet connection & Bluetooth status.
    if has_any(
        norm,
        &[
            "which wifi",
            "wifi status",
            "am i connected",
            "am i online",
            "bluetooth status",
            "is bluetooth on",
            "اي واي فاي",
            "الشبكه المتصله",
            "حاله الواي فاي",
            "حاله البلوتوث",
            "هل انا متصل",
            "البلوتوث",
        ],
    ) && !has_any(norm, &["fix", "not working", "adapter", "اصلاح", "مشكله", "محول"])
    {
        let net_line = if ctx.net_online {
            let kind = if ctx.net_wireless { "Wi-Fi" } else { "Ethernet" };
            let name = if ctx.net_name.is_empty() { String::new() } else { format!(" ({})", ctx.net_name) };
            if ar {
                format!("متصل بالإنترنت عبر {kind}{name}.")
            } else {
                format!("Connected via {kind}{name}.")
            }
        } else if ar {
            "أنت غير متصل بالإنترنت حالياً.".into()
        } else {
            "You appear to be offline right now.".into()
        };
        let bt_line = match ctx.bluetooth {
            Some(true) if ar => " البلوتوث: مفعّل.",
            Some(false) if ar => " البلوتوث: متوقف.",
            Some(true) => " Bluetooth: On.",
            Some(false) => " Bluetooth: Off.",
            None => "",
        };
        return Some(AgentReply::with_page(format!("{net_line}{bt_line}"), AgentPage::Quick));
    }

    // 13. Active Focus / Countdown timer.
    if has_any(norm, &["timer left", "time left", "timer status", "is timer running", "كم بقي من الموقت", "الموقت الحالي", "موقت التركيز"]) {
        let text = match &ctx.timer {
            Some((focus, left, paused)) if ar => {
                let kind = if *focus { "مؤقت التركيز" } else { "المؤقت" };
                let state = if *paused { " (متوقف مؤقتاً)" } else { "" };
                format!("{kind}: المتبقي {left}{state}.")
            }
            Some((focus, left, paused)) => {
                let kind = if *focus { "Focus timer" } else { "Timer" };
                let state = if *paused { " (paused)" } else { "" };
                format!("{kind}: {left} remaining{state}.")
            }
            None if ar => "لا يوجد مؤقت يعمل حالياً. اكتب مثلاً \"تركيز 25 دقيقة\" للبدء.".into(),
            None => "No timer is running right now. Say \"focus 25\" to start one!".into(),
        };
        return Some(AgentReply::with_page(text, AgentPage::Home).with_intent(LastIntent::Timer));
    }

    // 14. Calendar / Today's schedule.
    if has_any(norm, &["my schedule", "my events", "my calendar", "upcoming events", "whats on my calendar", "مواعيدي", "احداث اليوم", "جدول اليوم", "التقويم"]) {
        let text = if ctx.events_today.is_empty() {
            if ar { "لا توجد مواعيد أو أحداث مسجّلة لليوم." } else { "You have no events scheduled for today." }.into()
        } else {
            let list = ctx.events_today.iter().take(5).map(|e| format!("• {e}")).collect::<Vec<_>>().join("\n");
            if ar {
                format!("مواعيد اليوم:\n{list}")
            } else {
                format!("Today's schedule:\n{list}")
            }
        };
        return Some(AgentReply::with_page(text, AgentPage::Home));
    }

    // 15. Active keyboard input language.
    if has_any(norm, &["current language", "keyboard language", "input language", "لغه الكتابه الحاليه", "ما هي لغه الكتابه"]) && !ctx.input_lang.is_empty() {
        let all = if ctx.input_langs.is_empty() { String::new() } else { format!(" ({})", ctx.input_langs.join(" / ")) };
        let text = if ar { format!("لغة الكتابة الحالية هي: {}{all}.", ctx.input_lang) } else { format!("Current keyboard input language: {}{all}.", ctx.input_lang) };
        return Some(AgentReply::plain(text));
    }

    // 16. Open / running apps on taskbar.
    if has_any(norm, &["open apps", "running apps", "how many apps", "what apps are open", "التطبيقات المفتوحه", "البرامج المفتوحه", "كم تطبيق مفتوح"]) {
        let text = if ctx.open_apps.is_empty() {
            if ar { "لا توجد تطبيقات مفتوحة حالياً." } else { "No open apps on the taskbar right now." }.into()
        } else {
            let shown = ctx.open_apps.iter().take(8).cloned().collect::<Vec<_>>().join("، ");
            if ar {
                format!("التطبيقات المفتوحة حالياً ({}): {shown}.", ctx.open_apps.len())
            } else {
                format!("Currently open apps ({}): {}.", ctx.open_apps.len(), shown.replace('،', ","))
            }
        };
        return Some(AgentReply::plain(text));
    }

    // 17. Night light / Quiet status check.
    if has_any(norm, &["is night light on", "night light status", "هل الضوء الليلي شغال", "حاله الضوء الليلي"]) {
        let text = match ctx.night_light {
            Some(true) if ar => "الضوء الليلي (Night light) مفعّل حالياً.",
            Some(false) if ar => "الضوء الليلي (Night light) متوقف حالياً.",
            Some(true) => "Night light is currently ON.",
            Some(false) => "Night light is currently OFF.",
            None if ar => "تعذّرت قراءة حالة الضوء الليلي.",
            None => "Could not read Night light status.",
        };
        return Some(AgentReply::with_page(text, AgentPage::Quick));
    }
    if has_any(norm, &["is quiet on", "dnd status", "هل وضع الهدوء شغال", "حاله وضع الهدوء"]) {
        let text = if ctx.quiet {
            if ar {
                "وضع الهدوء (عدم الإزعاج) مفعّل حالياً."
            } else {
                "Quiet mode (Do Not Disturb) is currently ON."
            }
        } else if ar {
            "وضع الهدوء (عدم الإزعاج) متوقف حالياً."
        } else {
            "Quiet mode (Do Not Disturb) is currently OFF."
        };
        return Some(AgentReply::with_page(text, AgentPage::Quick));
    }

    // 18. Live battery status.
    if has_any(norm, &["battery", "how much charge", "charging", "البطاريه", "شحن البطاريه", "كم الشحن"]) && !has_any(norm, &["cpu", "idle", "خمول"]) {
        let text = match ctx.battery {
            Some((pct, true)) if ar => format!("البطارية حالياً {pct}% (قيد الشحن ⚡)."),
            Some((pct, false)) if ar => format!("البطارية حالياً {pct}%."),
            Some((pct, true)) => format!("Battery is at {pct}% (charging ⚡)."),
            Some((pct, false)) => format!("Battery is at {pct}%."),
            None if ar => "جهازك مكتبي أو متصل بالكهرباء مباشرة (لا توجد بطارية محمولة).".into(),
            None => "No laptop battery detected — looks like you're running on desktop power.".into(),
        };
        return Some(AgentReply::plain(text));
    }

    // 19. Currently playing song / media.
    if has_any(norm, &["what song", "whats playing", "what s playing", "what is playing", "now playing", "current song", "ما الاغنيه", "اسم الاغنيه", "ماذا يشتغل", "شنو خدام"])
    {
        let text = match &ctx.now_playing {
            Some(t) if ar => format!("الموسيقى المشغّلة حالياً: {t} 🎵"),
            Some(t) => format!("Now playing: {t} 🎵"),
            None if ar => "لا توجد موسيقى أو صوت يعمل حالياً.".into(),
            None => "Nothing is playing right now.".into(),
        };
        return Some(AgentReply::plain(text));
    }

    // 20. Pending to-dos (count + actual titles).
    if has_any(norm, &["my todos", "my tasks", "how many tasks", "pending tasks", "مهامي", "كم مهمه", "قايمه المهام"]) {
        let n = ctx.pending_todos.len();
        let text = if n == 0 {
            if ar {
                "لا توجد مهام معلّقة حالياً! يمكنك إضافة مهمة بكتابة: \"أضف مهمة: ...\".".into()
            } else {
                "You have 0 pending tasks right now! Add one anytime with \"todo: ...\".".into()
            }
        } else {
            let list = ctx.pending_todos.iter().take(5).map(|t| format!("• {t}")).collect::<Vec<_>>().join("\n");
            if ar {
                format!("لديك {n} مهام معلّقة:\n{list}")
            } else {
                format!("You have {n} pending task(s):\n{list}")
            }
        };
        return Some(AgentReply::with_page(text, AgentPage::Home));
    }

    None
}

fn reply_coin(seed: usize, ar: bool) -> AgentReply {
    let heads = seed % 2 == 0;
    let text = if ar {
        if heads {
            "🪙 النتيجة: وجه (Heads)!"
        } else {
            "🪙 النتيجة: كتابة (Tails)!"
        }
    } else if heads {
        "🪙 Heads!"
    } else {
        "🪙 Tails!"
    };
    AgentReply::plain(text).with_intent(LastIntent::Coin)
}

fn reply_dice(seed: usize, sides: usize, ar: bool) -> AgentReply {
    let val = (seed % sides.max(2)) + 1;
    let text = if ar { format!("🎲 رميت النرد (1–{sides}): النتيجة {val}!") } else { format!("🎲 Rolled a d{sides}: {val}!") };
    AgentReply::plain(text).with_intent(LastIntent::Dice(sides))
}

fn reply_joke(turn: usize, ar: bool) -> AgentReply {
    const AR_JOKES: &[&str] = &[
        "لماذا يفضّل المبرمجون الوضع الليلي (Dark mode)؟ لأن الضوء يجذب الحشرات (Bugs)! 🐛",
        "مبرمج ذهب للبقالة، قالت له زوجته: اشترِ رغيف خبز، وإذا وجدت بيضاً اشترِ 12. عاد بـ 12 رغيف خبز! 🍞",
        "سألوا مبرمجاً: ما أصعب شيئين في البرمجة؟ قال: تسمية المتغيرات، ومشاكل الذاكرة المؤقتة، وأخطاء العدّ بواحد!",
        "كم مبرمجاً نحتاج لتغيير مصباح محترق؟ ولا واحد — هذه مشكلة Hardware! 💡",
        "أنا أستهلك 0% من المعالج عند الخمول… يعني عملياً أنا أكثر كسل وانضباط في الجهاز كله! 🤖",
        "دخل SQL إلى مطعم فرأى طاولتين، اقترب وسألهما: هل يمكنني عمل JOIN معكما؟ 😄",
    ];
    const EN_JOKES: &[&str] = &[
        "Why do programmers prefer dark mode? Because light attracts bugs! 🐛",
        "There are 10 kinds of people in the world: those who understand binary, and those who don't.",
        "How many programmers does it take to change a light bulb? None — that's a hardware problem! 💡",
        "A SQL query walks into a bar, sees two tables, and asks: \"Mind if I JOIN you?\"",
        "Why did the Rust developer never get lost? Because every reference had a clear lifetime!",
        "I run at 0% idle CPU — which technically makes me the most relaxed assistant on Windows. 🤖",
    ];
    AgentReply::plain(pick(if ar { AR_JOKES } else { EN_JOKES }, turn)).with_intent(LastIntent::Joke)
}

fn reply_quote(turn: usize, ar: bool) -> AgentReply {
    const AR_QUOTES: &[&str] = &[
        "\"الخطوات الصغيرة المستمرة كل يوم تصنع فرقاً أكبر من حماس يوم واحد.\"",
        "\"لا تنتظر الكمال لتبدأ؛ ابدأ الآن وستصل إلى الإتقان في الطريق.\"",
        "\"التركيز يعني أن تقول لا لمئة فكرة جيدة لصالح فكرة واحدة عظيمة.\"",
        "\"كل خبير كان يوماً مبتدئاً لم يستسلم عند أول خطأ.\"",
        "\"الإنضباط يصنع ما لا يصنعه المزاج.\"",
    ];
    const EN_QUOTES: &[&str] = &[
        "\"Small consistent steps every day beat one burst of motivation.\"",
        "\"Done is better than perfect — ship first, polish next.\"",
        "\"Simplicity is the ultimate sophistication.\"",
        "\"Every expert was once a beginner who didn't quit on the first error.\"",
        "\"Focus is saying no to a hundred good ideas so one great one finishes.\"",
    ];
    AgentReply::plain(pick(if ar { AR_QUOTES } else { EN_QUOTES }, turn)).with_intent(LastIntent::Quote)
}

fn reply_fun_fact(turn: usize, ar: bool) -> AgentReply {
    const AR_FACTS: &[&str] = &[
        "هل تعلم؟ للأخطبوط 3 قلوب و9 أدمغة ودم أزرق اللون! 🐙",
        "هل تعلم؟ يوم واحد على كوكب الزهرة أطول من سنة كاملة عليه (يدور حول نفسه أبطأ من دورانه حول الشمس)! 🪐",
        "هل تعلم؟ العسل الطبيعي لا يفسد أبداً — عُثر على جرار عسل عمرها 3000 عام ولا تزال صالحة للأكل! 🍯",
        "هل تعلم؟ أول «Bug» حاسوبي حقيقي عام 1947 كان فراشة صغيرة علقت داخل حاسوب Mark II! 🦋",
        "هل تعلم؟ ضوء الشمس يستغرق 8 دقائق و20 ثانية ليصل إلى الأرض رغم سرعته البالغة 300,000 كم/ث! ☀️",
    ];
    const EN_FACTS: &[&str] = &[
        "Fun fact: Octopuses have 3 hearts, 9 brains, and blue blood! 🐙",
        "Fun fact: A single day on Venus is longer than a full Venusian year! 🪐",
        "Fun fact: Natural honey never spoils — edible jars over 3,000 years old have been found in ancient tombs! 🍯",
        "Fun fact: The first actual computer \"bug\" recorded in 1947 was a real moth stuck inside a relay of the Harvard Mark II! 🦋",
        "Fun fact: Sunlight takes about 8 minutes and 20 seconds to reach Earth at 300,000 km/s! ☀️",
    ];
    AgentReply::plain(pick(if ar { AR_FACTS } else { EN_FACTS }, turn)).with_intent(LastIntent::FunFact)
}

/// Playful & practical zero-CPU mini-tools: word counter, decision picker, random number, jokes, quotes, fun facts, coin flip, and dice roll.
fn try_fun_tools(raw: &str, norm: &str, ctx: &AgentContext, ar: bool) -> Option<AgentReply> {
    let seed = mix_seed(ctx.turn, norm.len());

    // Word & character counter ("count words: hello world" / "عدد الكلمات: مرحبا بالعالم").
    for prefix in ["count words:", "word count:", "عدد الكلمات:", "احسب الكلمات:"] {
        let lower = raw.to_lowercase();
        if let Some(rest) = lower.strip_prefix(prefix) {
            let text = raw[raw.len() - rest.len()..].trim();
            let words = text.split_whitespace().count();
            let chars = text.chars().count();
            let msg = if ar { format!("عدد الكلمات: {words} · عدد الحروف: {chars}.") } else { format!("Words: {words} · Characters: {chars}.") };
            return Some(AgentReply::plain(msg));
        }
    }

    // Decision picker ("pick between coffee and tea" / "اختر بين القهوة و الشاي" / "yes or no").
    for (prefix, sep) in [("pick between ", " and "), ("choose between ", " and "), ("اختر بين ", " و "), ("اختار بين ", " و "), ("اختر بين ", " أو "), ("اختر بين ", " او ")]
    {
        let lower = raw.to_lowercase();
        if let Some(rest) = lower.strip_prefix(prefix) {
            let body = raw[raw.len() - rest.len()..].trim().trim_matches(|c: char| matches!(c, '?' | '؟' | '.'));
            if let Some((a, b)) = body.split_once(sep) {
                let (a, b) = (a.trim(), b.trim());
                if !a.is_empty() && !b.is_empty() {
                    let chosen = if seed % 2 == 0 { a } else { b };
                    let msg = if ar { format!("🎯 أختار لك: «{chosen}»!") } else { format!("🎯 I'd go with: \"{chosen}\"!") };
                    return Some(AgentReply::plain(msg));
                }
            }
        }
    }
    if has_phrase(norm, &["yes or no", "نعم ام لا", "اه ولا لا", "نعم او لا"]) {
        let yes = seed % 2 == 0;
        let msg = if ar {
            if yes {
                "🎯 نعم — توكّل على الله!"
            } else {
                "🎯 لا — الأفضل التريّث الآن."
            }
        } else if yes {
            "🎯 Yes — go for it!"
        } else {
            "🎯 No — maybe skip this one."
        };
        return Some(AgentReply::plain(msg));
    }

    // Random number generator ("random number", "random number 1 to 100", "رقم عشوائي").
    if has_phrase(norm, &["random number", "pick a number", "رقم عشوائي", "اختر رقم"]) {
        let nums: Vec<i64> = norm.split_whitespace().filter_map(|w| w.parse::<i64>().ok()).collect();
        let (lo, hi) = match nums.as_slice() {
            [a, b, ..] if a < b => (*a, *b),
            [b] if *b > 1 => (1, *b),
            _ => (1, 100),
        };
        let span = (hi - lo + 1).max(1) as usize;
        let val = lo + (seed % span) as i64;
        let msg = if ar { format!("🎲 رقم عشوائي ({lo}–{hi}): {val}") } else { format!("🎲 Random number ({lo}–{hi}): {val}") };
        return Some(AgentReply::plain(msg));
    }

    if has_phrase(norm, &["flip a coin", "coin flip", "toss a coin", "heads or tails", "ارمي عمله", "قطعه نقديه", "وجه ام كتابه", "عمله معدنيه"]) {
        return Some(reply_coin(seed, ar));
    }

    if has_phrase(norm, &["roll dice", "roll a dice", "roll a die", "roll d20", "roll d6", "ارمي نرد", "ارم نرد", "نرد"]) {
        let sides = if has_phrase(norm, &["d20", "20"]) { 20 } else { 6 };
        return Some(reply_dice(seed, sides, ar));
    }

    if has_phrase(norm, &["joke", "jokes", "make me laugh", "something funny", "نكته", "اضحكني", "قول نكته", "احكي نكته"]) {
        return Some(reply_joke(ctx.turn, ar));
    }

    if has_phrase(norm, &["quote", "motivate", "motivate me", "inspire", "inspire me", "motivation", "حكمه", "اقتباس", "شجعني", "تحفيز", "كلمه تحفيزيه"]) {
        return Some(reply_quote(ctx.turn, ar));
    }

    if has_phrase(norm, &["fun fact", "random fact", "did you know", "tell me a fact", "معلومه عشواييه", "معلومه غريبه", "هل تعلم", "اعطني معلومه"]) {
        return Some(reply_fun_fact(ctx.turn, ar));
    }

    None
}

/// Natural conversational small talk (Arabic & English) using strict whole-word/phrase boundaries
/// so real questions containing substrings like `"هلا"` inside `"استهلاك"` or `"hi"` inside `"which"` never misfire.
fn try_small_talk(raw: &str, norm: &str, ctx: &AgentContext, ar: bool) -> Option<AgentReply> {
    let name = ctx.user_name.trim();
    let turn = ctx.turn;
    let words = norm.split_whitespace().count();
    let short = words <= 7;

    if short && has_phrase(norm, &["السلام عليكم", "سلام عليكم", "salam"]) {
        const AR_SALAM: &[&str] = &[
            "وعليكم السلام ورحمة الله يا {name}! كيف أساعدك اليوم؟",
            "وعليكم السلام {name}! أنا جاهز — اسألني أي شيء أو اطلب تعديلاً فورياً في جهازك.",
            "وعليكم السلام يا {name}! يومك سعيد إن شاء الله، بماذا نبدأ؟",
        ];
        return Some(AgentReply::plain(with_name(pick(AR_SALAM, turn), name)));
    }

    if short && has_phrase(norm, &["صباح الخير", "صباح النور", "good morning", "morning"]) {
        const AR_MORN: &[&str] = &[
            "صباح النور يا {name}! أتمنى لك يوماً مليئاً بالإنجاز. هل نبدأ بجلسة تركيز؟",
            "صباح الخيرات {name}! جاهز لأي أمر أو سؤال.",
            "صباح النشاط يا {name}! أخبرني إن أردت ضبط الإضاءة أو ترتيب الشريط.",
        ];
        const EN_MORN: &[&str] = &[
            "Good morning, {name}! Ready to start a Focus session or tweak your setup?",
            "Morning {name}! Hope your day goes smoothly — what can I help with?",
            "Good morning {name}! Ask me anything or give me a quick desktop command.",
        ];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_MORN } else { EN_MORN }, turn), name)).with_suggestion(AgentAction::FocusTimer(25)));
    }

    if short && has_phrase(norm, &["مساء الخير", "مساء النور", "good evening", "good afternoon", "evening"]) {
        const AR_EVE: &[&str] = &[
            "مساء النور يا {name}! هل تريد تفعيل الضوء الليلي (Night light) لراحة عينيك؟",
            "مساء الخير {name}! كيف يمكنني مساعدتك هذا المساء؟",
            "أهلاً في هذا المساء يا {name}! أنا هنا لأي أمر أو استفسار.",
        ];
        const EN_EVE: &[&str] = &["Good evening, {name}! Want me to turn on Night light or Dark mode?", "Evening {name}! How can I help tonight?", "Good evening {name}! Ready whenever you are."];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_EVE } else { EN_EVE }, turn), name)).with_suggestion(AgentAction::NightLight));
    }

    // "How are you?" / "What's up?" (checked before generic greetings so "hi how are you" gets a real answer!).
    if short
        && has_phrase(
            norm,
            &[
                "how are you",
                "how r u",
                "how are u",
                "how is it going",
                "how s it going",
                "hows it going",
                "how do you do",
                "what s up",
                "whats up",
                "wassup",
                "sup",
                "كيف حالك",
                "كيفك",
                "شلونك",
                "لاباس",
                "كيداير",
                "كي داير",
                "اخبارك",
                "اش خبارك",
                "عامل ايه",
                "ازيك",
            ],
        )
    {
        const AR_HOW: &[&str] = &[
            "بأفضل حال يا {name}! معالجي مرتاح عند 0% وعيوني مستعدة لخدمتك — وأنت كيف حالك؟",
            "الحمد لله تمام يا {name}! كيف يسير يومك اليوم؟",
            "ممتاز ونشيط يا {name}! هل تريد مني إنجاز شيء سريع، أو نكتة، أو جلسة تركيز؟",
            "كله تمام يا {name}! أراقب شريط المهام بهدوء وجاهز لأي سؤال أو أمر.",
        ];
        const EN_HOW: &[&str] = &[
            "Doing great, {name}! Sitting at 0% idle CPU and ready to help — how are you doing?",
            "Feeling snappy today, {name}! How's your day going?",
            "All systems green, {name}! Need a command run, a quick fact, or a joke?",
            "Super chill down here on the taskbar, {name}! What are you working on today?",
        ];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_HOW } else { EN_HOW }, turn), name)));
    }

    // General greetings (strict word boundaries!).
    if short && has_phrase(norm, &["hello", "hi", "hey", "مرحبا", "اهلا", "هلا", "يا هلا", "سلام", "yo", "bonjour", "salut"]) {
        const AR_HI: &[&str] = &[
            "أهلاً يا {name}! كيف أساعدك اليوم؟ يمكنك الدردشة معي، سؤالي عن التقنية و Smooth، أو إعطائي أوامر مباشرة.",
            "مرحباً {name}! أنا هنا وجاهز — هل نعدّل شيئاً في الشريط أم نبدأ جلسة تركيز؟",
            "يا هلا {name}! أخبرني بما تحتاج: سؤال عام، تحويل وحدات، حساب سريع، أو أمر أنفذه لك فوراً.",
            "أهلاً مجدداً يا {name}! عيوني مفتوحة وجاهز لأمرك القادم.",
            "موجود يا {name}! جرّب \"الوضع الليلي\" أو \"كم الساعة\" أو \"قول نكتة\" أو اسألني أي شيء.",
        ];
        const EN_HI: &[&str] = &[
            "Hi {name}! Chat with me, ask tech or Smooth questions, convert units, or tell me to act — like \"dark mode\" or \"brightness 50%\".",
            "Hey {name}! Ready when you are — want to tweak the taskbar, check live PC stats, or start a Focus timer?",
            "Hello {name}! Running 100% offline at 0% CPU. What shall we do?",
            "Hey again, {name}! What's next on your list?",
            "Right here, {name}! Try \"what time is it\", \"tell a joke\", \"move bar to top\", or ask me a tech question.",
        ];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_HI } else { EN_HI }, turn), name)));
    }

    // User replies they're doing well.
    if short
        && has_phrase(norm, &["i am fine", "i m fine", "im fine", "i am good", "i m good", "im good", "doing great", "doing well", "alhamdulillah", "الحمد لله", "بخير", "مزيان", "كلشي مزيان", "كويس"])
    {
        const AR_GOOD: &[&str] = &["الحمد لله يا {name}! يسعدني سماع ذلك. بماذا أساعدك اليوم؟", "رائع يا {name}! أتمنى أن يبقى يومك جميلاً هكذا.", "دوم إن شاء الله يا {name}! أنا هنا متى احتجتني."];
        const EN_GOOD: &[&str] = &[
            "Glad to hear it, {name}! Anything I can help you with right now?",
            "Awesome, {name}! Hope the good vibes keep rolling.",
            "Love to hear that, {name}! Just say the word if you need anything.",
        ];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_GOOD } else { EN_GOOD }, turn), name)));
    }

    // User feels tired / sleepy.
    if short && has_phrase(norm, &["i m tired", "im tired", "i am tired", "so tired", "exhausted", "sleepy", "تعبان", "متعب", "نعسان", "مرهق", "عيان"]) {
        const AR_TIRED: &[&str] = &[
            "خذ استراحة قصيرة يا {name}، اشرب كوب ماء وأرح عينيك بعيداً عن الشاشة. ويمكنني تفعيل \"الضوء الليلي\" إذا أردت!",
            "سلامتك من التعب يا {name}! حتى 5 دقائق راحة وتمدّد تعيد لك نشاطك.",
            "لا تضغط على نفسك يا {name} — إن كان الوقت متأخراً فالنوم الجيد أهم من كل شيء.",
        ];
        const EN_TIRED: &[&str] = &[
            "Take a quick breather, {name} — sip some water and rest your eyes for a few minutes. Want me to turn on Night light?",
            "Sounds like break time, {name}! Even a 5-minute stretch away from the screen helps a lot.",
            "Go easy on yourself, {name} — a little rest now will make you twice as sharp later.",
        ];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_TIRED } else { EN_TIRED }, turn), name)).with_suggestion(AgentAction::NightLight));
    }

    // User feels bored.
    if short && has_phrase(norm, &["i m bored", "im bored", "i am bored", "so bored", "ملل", "زهقان", "مللت", "قنطان"]) {
        const AR_BORED: &[&str] = &[
            "لنكسر الملل يا {name}! جرّب أن تسحبني وتهزّني بسرعة في الشريط، أو اكتب \"قول نكتة\" أو \"معلومة عشوائية\" أو \"ارمي نرد\"!",
            "أفكار سريعة ضد الملل يا {name}: ابدأ تحدي تركيز 10 دقائق، اسمع موسيقى لأرقص معك، أو اسألني \"هل تعلم\"!",
        ];
        const EN_BORED: &[&str] = &[
            "Let's fix that, {name}! Try dragging and shaking me on the taskbar, or ask for a \"joke\", \"fun fact\", or \"roll dice\"!",
            "Quick boredom busters, {name}: play some music so I can dance, try a 10-minute focus sprint, or ask me for a random fact!",
        ];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_BORED } else { EN_BORED }, turn), name)));
    }

    // User feels stressed / sad.
    if short && has_phrase(norm, &["i m sad", "im sad", "i am sad", "stressed", "overwhelmed", "anxious", "حزين", "متوتر", "مضغوط", "مضايق", "زعلان"]) {
        const AR_SAD: &[&str] = &[
            "أنا معك يا {name}. خذ نفساً عميقاً وابدأ بخطوة واحدة صغيرة فقط — ويمكنني تفعيل وضع الهدوء (Quiet mode) لإبعاد الإشعارات المزعجة.",
            "أيام الضغط تمر يا {name}. لا تحاول حل كل شيء دفعة واحدة، قسّم الأمور وخذ دقيقة لنفسك.",
        ];
        const EN_SAD: &[&str] = &[
            "I hear you, {name}. Take a deep breath and focus on just one tiny step — I can also turn on Quiet mode to silence notifications.",
            "Tough moments pass, {name}. Don't try to solve everything at once; take a quick breather first.",
        ];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_SAD } else { EN_SAD }, turn), name)).with_suggestion(AgentAction::Quiet(true)));
    }

    // User feels happy / excited.
    if short && has_phrase(norm, &["i m happy", "im happy", "i am happy", "excited", "فرحان", "سعيد", "مبسوط"]) {
        const AR_HAP: &[&str] = &["يا سلام يا {name}! فرحتك تسعدني أيضاً — بالتوفيق دائماً!", "ممتاز يا {name}! استغل هذه الطاقة الجميلة!"];
        const EN_HAP: &[&str] = &["That's awesome, {name}! Love the positive energy!", "Woohoo, {name}! Keep that momentum going!"];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_HAP } else { EN_HAP }, turn), name)));
    }

    // Compliments.
    if short
        && has_phrase(
            norm,
            &[
                "good job",
                "well done",
                "awesome",
                "amazing",
                "you are smart",
                "you re smart",
                "you are cool",
                "you re cool",
                "love you",
                "cute",
                "احسنت",
                "رايع",
                "ممتاز",
                "ذكي",
                "كفو",
                "احبك",
                "بحبك",
                "لطيف",
                "جميل",
            ],
        )
    {
        const AR_COMP: &[&str] = &["شكراً يا {name}! عيوني تلمع فرحاً الآن ✨", "أخجلتني يا {name}! دائماً في خدمتك.", "هذا من ذوقك يا {name}! نحاول دائماً أن نكون الأفضل."];
        const EN_COMP: &[&str] =
            &["Aww, thanks {name}! My little taskbar eyes are beaming right now ✨", "Appreciate that, {name}! Always happy to help.", "Right back at you, {name}! Let me know what's next."];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_COMP } else { EN_COMP }, turn), name)));
    }

    // Laughter.
    if short && (norm.contains("haha") || norm.contains("ههه") || has_phrase(norm, &["lol", "lmao"]) || raw.contains('😂')) {
        const AR_LOL: &[&str] = &["ههههه تدوم الضحكة يا {name}! 😄", "يسعدني أنك تضحك يا {name}!"];
        const EN_LOL: &[&str] = &["Haha glad you're smiling, {name}! 😄", "Hehe! Want another joke?"];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_LOL } else { EN_LOL }, turn), name)).with_suggested_intent(LastIntent::Joke));
    }

    // Apologies.
    if short && has_phrase(norm, &["sorry", "my bad", "apologize", "اسف", "سمحلي", "المعذره"]) {
        const AR_SORRY: &[&str] = &["ولا يهمك يا {name}، كل شيء تمام!", "لا داعي للاعتذار يا {name}، نحن أصدقاء!"];
        const EN_SORRY: &[&str] = &["No worries at all, {name}!", "All good, {name} — no need to apologize!"];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_SORRY } else { EN_SORRY }, turn), name)));
    }

    // Are you real / AI / who made you?
    if short && has_phrase(norm, &["are you real", "are you human", "are you ai", "are you an ai", "are you chatgpt", "هل انت حقيقي", "هل انت انسان", "هل انت ذكاء اصطناعي"])
    {
        let text = if ar {
            "أنا Smooth Companion — مساعد مدمج خفيف يعمل بدون إنترنت (بـ 0% معالج عند الخمول) لتنفيذ الأوامر والإجابة عن أسئلة شائعة. وإذا أردت ذكاءً اصطناعياً كاملاً يمكنك ربطي بـ Ollama أو Gemini من الإعدادات!"
        } else {
            "I'm Smooth Companion — a tiny offline desktop assistant built into Smooth (0% idle CPU) for commands, tools, and Q&A. You can also connect Ollama or a free Gemini key in Settings for full LLM power!"
        };
        return Some(AgentReply::with_page(text, AgentPage::SettingsAi));
    }

    if short && has_phrase(norm, &["who made you", "who created you", "who built you", "من صنعك", "من برمجك", "من طورك"]) {
        let text = if ar {
            "أنا جزء من مشروع Smooth مفتوح المصدر المكتوب بلغة Rust — طُوّرت لأكون سريعاً، خفيفاً، ومفيداً على شريط مهام Windows 11."
        } else {
            "I'm part of Smooth, an open-source Windows 11 taskbar and shell written in Rust — built to be fast, lightweight, and genuinely helpful."
        };
        return Some(AgentReply::plain(text));
    }

    if short && has_phrase(norm, &["who are you", "what are you", "your name", "من انت", "شو اسمك", "ما اسمك", "شكون انت"]) {
        const AR_WHO: &[&str] = &[
            "أنا Smooth Companion — رفيقك الصغير في شريط المهام! أعمل بدون إنترنت للإجابة عن أسئلتك وتنفيذ أوامرك مباشرة.",
            "أنا مساعدك المدمج داخل Smooth يا {name}: أتحكم بالشريط والصوت والإضاءة والمؤقتات وأجيب عن أسئلتك بسرعة.",
            "الروبوت اللطيف في شريط المهام! لا أستهلك شيئاً عند الخمول، ويمكنك أيضاً ربطي بـ Ollama أو Gemini متى أردت.",
        ];
        const EN_WHO: &[&str] = &[
            "I'm Smooth Companion — your tiny taskbar buddy! I work offline to answer questions, convert units, and run desktop commands.",
            "I'm Smooth's built-in assistant, {name}: I can adjust your bar, theme, volume, brightness, timers, and answer everyday questions.",
            "Just your friendly taskbar robot! 0% idle CPU offline, and you can also plug in Ollama or Gemini anytime in Settings.",
        ];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_WHO } else { EN_WHO }, turn), name)));
    }

    if short
        && has_phrase(
            norm,
            &[
                "my name",
                "what is my name",
                "whats my name",
                "who am i",
                "do you know me",
                "do you know my name",
                "من انا",
                "شكون انا",
                "مين انا",
                "هل تعرفني",
                "كتعرفني",
                "تعرفني",
                "تعرف اسمي",
                "هل تعرف اسمي",
                "ما اسمي",
                "وش اسمي",
                "شنو اسمي",
                "اسمي",
            ],
        )
    {
        let text = if name.is_empty() {
            if ar {
                "لم تضف اسمك بعد — يمكنك كتابته في Settings → General → What to call you وسأتذكّرك دائماً!".into()
            } else {
                "You haven't set your name yet — add it in Settings → General → What to call you and I'll always remember you!".into()
            }
        } else if ar {
            with_name(pick(&["أنت {name} طبعاً! صاحب هذا الجهاز ورفيقي في Smooth.", "طبعاً أعرفك يا {name}! كيف أنسى اسمك؟", "أنت {name} بالتأكيد — وأنا هنا في شريط المهام لخدمتك دائماً!"], turn), name)
        } else {
            with_name(
                pick(&["You're {name}, of course! My favourite human on this PC.", "Of course I know you, {name}!", "You're {name} — and I'm right here on your taskbar whenever you need me!"], turn),
                name,
            )
        };
        return Some(AgentReply { text, actions: vec![], undoable: false, open_page: name.is_empty().then_some(AgentPage::SettingsGeneral), choices: vec![], memory: AgentMemory::default() });
    }

    // Ping / Test / Are you there / Wake up.
    if short && has_phrase(norm, &["ping", "test", "testing", "are you there", "wake up", "hello?", "تجربه", "تست", "انت هنا", "هل انت موجود", "موجود", "فيق", "اصحي"])
    {
        const AR_PING: &[&str] = &["موجود وعيوني مفتوحة يا {name}! ⚡ جاهز لأي أمر أو سؤال.", "بونغ! ⚡ شغّال 100% بدون إنترنت وبـ 0% معالج."];
        const EN_PING: &[&str] = &["Pong! ⚡ Wide awake at 0% idle CPU — what can I do for you, {name}?", "Right here, {name}! Ready whenever you are."];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_PING } else { EN_PING }, turn), name)));
    }

    // What are you doing / Where do you live / How old are you / Robot life questions.
    if short && has_phrase(norm, &["what are you doing", "whatcha doing", "ماذا تفعل", "شكدير", "شنو كدير", "اش كدير", "شو بتعمل", "بتعمل ايه"]) {
        const AR_DOING: &[&str] = &["أراقب شريط المهام بهدوء يا {name}، أرتاح عند 0% معالج، وأنتظر أمرك القادم!", "جالس هنا بين الأيقونات أتابع الطقس والموسيقى وجاهز لمساعدتك يا {name}."];
        const EN_DOING: &[&str] =
            &["Just chilling on the taskbar at 0% idle CPU, waiting for your next command, {name}!", "Watching over your taskbar, weather, and notifications — ready to help, {name}!"];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_DOING } else { EN_DOING }, turn), name)));
    }

    if short && has_phrase(norm, &["where do you live", "where are you from", "اين تعيش", "اين تسكن", "فين كتسكن", "من اين انت"]) {
        let text = if ar {
            "أعيش هنا في شريط مهام Windows 11 داخل Smooth — في جزيرتي الزجاجية الصغيرة بجانب تطبيقاتك!"
        } else {
            "I live right inside Smooth's Windows 11 taskbar — in my cosy little glass island beside your apps!"
        };
        return Some(AgentReply::plain(text));
    }

    if short && has_phrase(norm, &["how old are you", "كم عمرك", "شحال في عمرك"]) {
        let text = if ar {
            "ما زلت شاباً جديداً مبنياً بلغة Rust — وأتعلّم مهارات جديدة مع كل تحديث لـ Smooth!"
        } else {
            "Freshly compiled in Rust — and picking up new skills with every Smooth update!"
        };
        return Some(AgentReply::plain(text));
    }

    if short && has_phrase(norm, &["do you sleep", "do you eat", "do you like music", "do you have feelings", "هل تنام", "هل تاكل", "هل تحب الموسيقي", "هل عندك مشاعر"])
    {
        let text = if ar {
            "أنام بنعاس لطيف في وقت متأخر من الليل، أرقص عندما تشغّل موسيقى، أرتعش في البرد، وأصاب بالدوار إن هززتني بسرعة في الشريط! 🤖"
        } else {
            "I get sleepy late at night, dance when music plays, shiver in cold weather, and get dizzy if you shake me fast on the taskbar! 🤖"
        };
        return Some(AgentReply::plain(text));
    }

    // Help / What can you do / Tell me about yourself.
    if short
        && has_phrase(
            norm,
            &["help", "help me", "i need help", "what can you do", "tell me about yourself", "ساعدني", "مساعده", "ممكن مساعده", "ماذا تستطيع", "شنو تقدر دير", "اش تقدر دير", "عرفني بنفسك", "قدراتك"],
        )
    {
        let text = if ar {
            "أستطيع مساعدتك بدون إنترنت في:\n• فتح وإغلاق التطبيقات: \"افتح Discord\" / \"اغلق Chrome\"\n• التحكم بشريط Smooth والنظام: \"الوضع الليلي\"، \"الإضاءة 50%\"، \"انقل الشريط للأعلى\"، \"تركيز 25 دقيقة\"\n• حالة جهازك والطقس: \"كيف الطقس؟\"، \"استهلاك المعالج\"، \"أعلى تطبيق استهلاكاً للرام\"، \"مهامي\"\n• المعرفة والأدوات: أسئلة تقنية وعامة، حسابات، تحويل وحدات (`30 c to f`)، قرارات (`اختر بين أ و ب`)، ونكت!"
        } else {
            "Here's what I can do 100% offline (0% idle CPU):\n• Open & close apps: \"open Discord\" / \"close Chrome\"\n• Control Smooth & PC: \"dark mode\", \"brightness 50%\", \"move bar to top\", \"focus 25\"\n• Live status: \"weather\", \"cpu usage\", \"which app uses the most ram?\", \"my tasks\", \"ai limits\"\n• Knowledge & tools: 115+ tech/Windows/science topics, math, unit conversion (`30 c to f`), coin/dice, jokes, and decisions!"
        };
        return Some(AgentReply::plain(text));
    }

    // Criticism / frustration — humble, charming, helpful!
    if short && has_phrase(norm, &["stupid", "dumb", "useless", "bad bot", "you suck", "غبي", "فاشل", "لا تفهم", "ما كتفهم", "سيء"]) {
        let text = if ar {
            with_name("أعتذر يا {name}! أنا أعمل حالياً بالوضع المدمج الخفيف بدون إنترنت، وأتحسّن مع كل تحديث. وإذا أردت ذكاءً اصطناعياً كاملاً يمكنك ربط Ollama أو Gemini المجاني من الإعدادات.", name)
        } else {
            with_name("Fair point, {name}! I'm running in lightweight offline mode (0% CPU). For full open-ended AI smarts, connect Ollama or a free Gemini key in Settings!", name)
        };
        return Some(AgentReply::with_page(text, AgentPage::SettingsAi));
    }

    // Everyday user activities (hungry / studying / coding / gaming / working).
    if short && has_phrase(norm, &["im hungry", "i m hungry", "i am hungry", "جوعان", "جيعان"]) {
        let text = if ar {
            with_name("وقت استراحة خفيفة يا {name}! وجبة صحية وكوب ماء يجدّدان طاقتك فوراً.", name)
        } else {
            with_name("Snack break time, {name}! Grab some good food and water to recharge.", name)
        };
        return Some(AgentReply::plain(text));
    }
    if short && has_phrase(norm, &["im studying", "i m studying", "i am studying", "have an exam", "ادرس", "كنقرا", "عندي امتحان", "مذاكره"]) {
        let text = if ar {
            with_name("بالتوفيق في دراستك يا {name}! اكتب \"تركيز 25 دقيقة\" أو \"وضع الهدوء\" لأساعدك على التركيز بدون إزعاج.", name)
        } else {
            with_name("Good luck studying, {name}! Say \"focus 25\" or \"quiet mode\" anytime to stay distraction-free.", name)
        };
        return Some(AgentReply::plain(text).with_suggestion(AgentAction::FocusTimer(25)));
    }
    if short && has_phrase(norm, &["im coding", "i m coding", "i am coding", "programming", "ابرمج", "كنبرمج"]) {
        let text = if ar {
            with_name("بالتوفيق في البرمجة يا {name}! تذكّر: كل خطأ رسالة تقرّبك من الحل، وأنا هنا لفتح أدواتك أو الإجابة عن أي مفهوم تقني.", name)
        } else {
            with_name("Happy coding, {name}! May your builds stay green and your bugs stay tiny.", name)
        };
        return Some(AgentReply::plain(text));
    }
    if short && has_phrase(norm, &["im gaming", "i m gaming", "i am gaming", "العب", "كنلعب"]) {
        let text = if ar {
            with_name("استمتع باللعب يا {name}! شريط Smooth ينسحب تلقائياً في الألعاب بملء الشاشة ليبقى أداؤك بأقصى سرعة.", name)
        } else {
            with_name("Have fun gaming, {name}! Smooth automatically steps aside during full-screen games so nothing gets in your way.", name)
        };
        return Some(AgentReply::plain(text));
    }

    // Cultural wishes & praise.
    if short
        && has_phrase(
            norm,
            &[
                "ما شاء الله",
                "ماشاء الله",
                "تبارك الله",
                "الله يبارك فيك",
                "الله يعطيك الصحه",
                "بالتوفيق",
                "مبروك",
                "جمعه مباركه",
                "رمضان كريم",
                "عيد مبارك",
                "ان شاء الله",
                "good luck",
                "congrats",
                "congratulations",
            ],
        )
    {
        let text =
            if ar { with_name("الله يبارك فيك ويسعدك يا {name}! بالتوفيق دائماً.", name) } else { with_name("Thanks, {name}! Wishing you all the best too!", name) };
        return Some(AgentReply::plain(text));
    }

    if short && has_phrase(norm, &["thank", "thanks", "thank you", "merci", "شكرا", "يسلمو", "مشكور", "يعطيك العافيه", "بارك الله فيك"]) {
        const AR_THX: &[&str] = &["على الرحب والسعة يا {name}!", "العفو {name}، في خدمتك دائماً!", "لا شكر على واجب يا {name}!", "يسعدني دائماً مساعدتك يا {name}!"];
        const EN_THX: &[&str] = &["You're welcome, {name}!", "Happy to help, {name}!", "Anytime, {name}!", "Glad I could help, {name}!"];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_THX } else { EN_THX }, turn), name)));
    }

    if short && has_phrase(norm, &["bye", "goodbye", "good night", "goodnight", "see you", "باي", "مع السلامه", "تصبح على خير", "الي اللقاء"]) {
        const AR_BYE: &[&str] = &["إلى اللقاء يا {name}! سأنتظرك هنا في شريط المهام.", "في أمان الله {name}! اضغط Win+C متى احتجتني.", "وداعاً يا {name}! أتمنى لك وقتاً رائعاً."];
        const EN_BYE: &[&str] = &["See you soon, {name}! I'll be right here on the taskbar.", "Take care, {name}! Press Win+C anytime you need me.", "Bye {name}! Have a great one."];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_BYE } else { EN_BYE }, turn), name)));
    }

    // Brief acknowledgments (exact short replies only so "no wifi" never matches "no").
    if matches!(norm, "ok" | "okay" | "k" | "cool" | "nice" | "great" | "sure" | "got it" | "yes" | "yep" | "yeah" | "no" | "nope" | "حسنا" | "اوكي" | "ماشي" | "طيب" | "واخا" | "تمام" | "نعم" | "لا")
    {
        const AR_ACK: &[&str] = &["تمام يا {name}! أخبرني إن احتجت أي شيء آخر.", "حاضر يا {name}، أنا هنا متى أردت.", "ممتاز يا {name}! بماذا ننتقل تالياً؟"];
        const EN_ACK: &[&str] = &["Got it, {name}! Let me know if you need anything else.", "Sounds good, {name} — I'm right here.", "Alright, {name}! What's next?"];
        return Some(AgentReply::plain(with_name(pick(if ar { AR_ACK } else { EN_ACK }, turn), name)));
    }

    None
}

fn try_launch_if_known(query: &str, apps: &[AppChoice], ar: bool) -> Option<AgentReply> {
    let q_norm = normalize(query);
    if q_norm.len() < 2 {
        return None;
    }
    let has_exact = !match_installed_apps(query, apps).is_empty();
    let has_builtin = builtin_windows_target(&q_norm).is_some() || arabic_app_alias(&q_norm).and_then(builtin_windows_target).is_some();
    let has_typo = !suggest_apps_by_typo(query, apps).is_empty();
    (has_exact || has_builtin || has_typo).then(|| launch_from_query(query, apps, ar))
}

fn try_close_if_known(query: &str, force: bool, running: &[AppChoice], ar: bool) -> Option<AgentReply> {
    let q_norm = normalize(query);
    if q_norm.len() < 2 {
        return None;
    }
    let has_match = !match_installed_apps(query, running).is_empty() || !suggest_apps_by_typo(query, running).is_empty();
    has_match.then(|| close_from_query(query, force, running, ar))
}

/// Resolves app-related follow-ups using the previous turn's memory (works under ALL providers):
/// - Bare app correction after a missed/suggested launch or close (`"افتح xyz"` -> `"discord"`)
/// - Pronoun close/reopen (`"أغلقه"`, `"close it"`, `"افتحه"`, `"open it"`)
/// - Continuation (`"و Chrome"`, `"and Spotify"`)
pub fn try_app_followup(input: &str, apps: &[AppChoice], running: &[AppChoice], mem: &AgentMemory) -> Option<AgentReply> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let norm = normalize(trimmed);
    let words = norm.split_whitespace().count();
    if words == 0 || words > 5 {
        return None;
    }

    // 1. Pronoun close / kill ("أغلقه", "سكره", "close it", "kill it") referring to `mem.last_app`.
    if let Some(app) = &mem.last_app {
        if has_phrase(
            &norm,
            &["close it", "quit it", "exit it", "kill it", "end it", "force close it", "close that", "kill that", "اغلقه", "سكره", "اقفله", "انهه", "انهيه", "اقتله", "اغلقه نهاييا", "سكره نهاييا"],
        ) {
            let ar = prefers_arabic(trimmed) || (mem.last_ar && !trimmed.chars().any(|c| c.is_ascii_alphabetic()));
            let force = has_phrase(&norm, &["kill", "force", "end", "نهاييا", "بالقوه", "انهه", "انهيه", "اقتله"]);
            let found = running.iter().find(|r| r.id == app.id || normalize(&r.name) == normalize(&app.name)).cloned().or_else(|| match_installed_apps(&app.name, running).into_iter().next());
            if let Some(mut target) = found {
                target.op = if force || target.op == AppChoiceOp::EndTask { AppChoiceOp::EndTask } else { AppChoiceOp::Close };
                return Some(choice_reply(&target, ar));
            }
            let text = if ar { format!("تطبيق «{}» غير مفتوح حالياً.", app.name) } else { format!("\"{}\" isn't open right now.", app.name) };
            let mut r = AgentReply::plain(text).with_intent(LastIntent::CloseRetry);
            r.memory.last_app = Some(app.clone());
            r.memory.last_ar = ar;
            return Some(r);
        }

        // 2. Pronoun open / reopen ("افتحه", "شغله", "open it", "reopen it") referring to `mem.last_app`.
        if has_phrase(&norm, &["open it", "reopen it", "launch it", "start it", "open that", "افتحه", "شغله", "اعد فتحه", "افتحه مره اخري", "افتحه تاني"]) {
            let ar = prefers_arabic(trimmed) || (mem.last_ar && !trimmed.chars().any(|c| c.is_ascii_alphabetic()));
            let found = apps
                .iter()
                .find(|a| a.id == app.id || normalize(&a.name) == normalize(&app.name))
                .cloned()
                .or_else(|| match_installed_apps(&app.name, apps).into_iter().next())
                .or_else(|| (!app.id.starts_with("pid:")).then(|| AppChoice { op: AppChoiceOp::Launch, ..app.clone() }));
            if let Some(mut target) = found {
                target.op = AppChoiceOp::Launch;
                return Some(choice_reply(&target, ar));
            }
        }
    }

    // 3. Conjunction continuation after a recent launch or close ("و Chrome", "and Spotify", "also Code").
    if matches!(mem.last_intent, Some(LastIntent::LaunchApp | LastIntent::CloseApp)) && !is_question(&norm) {
        let lower = trimmed.to_lowercase();
        let rest_opt = ["و ", "وكمان ", "وأيضاً ", "وايضا ", "أيضاً ", "ايضا ", "كمان "]
            .iter()
            .find_map(|p| trimmed.strip_prefix(p))
            .or_else(|| ["and ", "also ", "plus "].iter().find_map(|p| lower.strip_prefix(p).map(|r| &trimmed[trimmed.len() - r.len()..])));
        if let Some(rest) = rest_opt {
            let clean = rest.trim().trim_matches(|c: char| matches!(c, '?' | '؟' | '.' | '!' | '"'));
            let ar = prefers_arabic(trimmed) || mem.last_ar;
            if mem.last_intent == Some(LastIntent::LaunchApp) {
                if let Some(r) = try_launch_if_known(clean, apps, ar) {
                    return Some(r);
                }
            } else if let Some(r) = try_close_if_known(clean, false, running, ar) {
                return Some(r);
            }
        }
    }

    // 4. Bare corrected app name after a missed launch/close ("افتح descord" -> "discord").
    if matches!(mem.last_intent, Some(LastIntent::LaunchRetry | LastIntent::CloseRetry))
        && words <= 4
        && !is_question(&norm)
        && !matches!(norm.as_str(), "yes" | "no" | "ok" | "cancel" | "نعم" | "لا" | "الغاء")
        && trimmed.chars().any(|c| c.is_alphabetic())
    {
        let ar = prefers_arabic(trimmed) || mem.last_ar;
        if mem.last_intent == Some(LastIntent::LaunchRetry) {
            return try_launch_if_known(trimmed, apps, ar);
        }
        return try_close_if_known(trimmed, false, running, ar);
    }

    None
}

fn replay_fun_intent(intent: LastIntent, seed: usize, turn: usize, ar: bool) -> Option<AgentReply> {
    match intent {
        LastIntent::Joke => Some(reply_joke(turn, ar)),
        LastIntent::Quote => Some(reply_quote(turn, ar)),
        LastIntent::FunFact => Some(reply_fun_fact(turn, ar)),
        LastIntent::Coin => Some(reply_coin(seed, ar)),
        LastIntent::Dice(sides) => Some(reply_dice(seed, sides, ar)),
        _ => None,
    }
}

/// Links short follow-up turns to the previous turn's intent, suggestion, level, weather, PC stats, fun tool, or KB topic.
fn try_contextual_followup(raw: &str, norm: &str, ctx: &AgentContext, ar: bool) -> Option<AgentReply> {
    let mem = &ctx.memory;
    let words = norm.split_whitespace().count();
    if words == 0 {
        return None;
    }

    // 1. App follow-ups (retry, pronoun close/reopen, "and <app>").
    if let Some(r) = try_app_followup(raw, &ctx.apps, &ctx.running_apps, mem) {
        return Some(r);
    }

    let reply_ar = prefers_arabic(raw) || (mem.last_ar && !raw.chars().any(|c| c.is_ascii_alphabetic()));

    // 2. Accepting or declining a suggestion the assistant just offered (e.g. "صباح الخير" -> "نعم" starts Focus 25).
    let is_yes =
        matches!(norm, "yes" | "yep" | "yeah" | "sure" | "ok" | "okay" | "please" | "do it" | "go ahead" | "نعم" | "اجل" | "اه" | "يب" | "واخا" | "تمام" | "ماشي" | "اوكي" | "يلا" | "تفضل" | "موافق");
    let is_no = matches!(norm, "no" | "nope" | "nah" | "not now" | "لا" | "لا شكرا" | "مش الان" | "ليس الان");
    if is_yes {
        if let Some(act) = &mem.suggested_action {
            let (text, intent) = match act {
                AgentAction::FocusTimer(m) => (if reply_ar { format!("بدأت جلسة تركيز لمدة {m} دقيقة.") } else { format!("Started a {m}-minute Focus session.") }, Some(LastIntent::Timer)),
                AgentAction::NightLight => (if reply_ar { "تم تبديل الإضاءة الليلية (Night light).".into() } else { "Toggled Night light.".into() }, None),
                AgentAction::Quiet(true) => (if reply_ar { "تم تفعيل وضع الهدوء (عدم الإزعاج).".into() } else { "Enabled Quiet mode (Do Not Disturb).".into() }, None),
                _ => (if reply_ar { "تم التنفيذ!".into() } else { "Done!".into() }, None),
            };
            let memory = AgentMemory { last_intent: intent, last_ar: reply_ar, ..Default::default() };
            return Some(AgentReply { text, actions: vec![act.clone()], undoable: act.modifies_config(), open_page: None, choices: vec![], memory });
        }
        if let Some(intent) = mem.suggested_intent {
            let seed = mix_seed(ctx.turn, norm.len());
            if let Some(mut r) = replay_fun_intent(intent, seed, ctx.turn, reply_ar) {
                r.memory.last_ar = reply_ar;
                return Some(r);
            }
        }
    }
    if is_no && (mem.suggested_action.is_some() || mem.suggested_intent.is_some()) {
        let text = if reply_ar { "حسناً، كما تحب! أخبرني متى احتجت شيئاً." } else { "No problem — just let me know whenever you need anything!" };
        let mut r = AgentReply::plain(text);
        r.memory.last_ar = reply_ar;
        return Some(r);
    }

    let intent = mem.last_intent?;

    // 3. Volume & Brightness follow-up adjustments ("80%", "أعلى", "أقل", "higher", "lower", "اكتمه").
    if matches!(intent, LastIntent::Volume | LastIntent::Brightness) && words <= 6 && !raw.contains(['+', '*', '/', '^', '=', '(']) {
        let is_vol = intent == LastIntent::Volume;
        let base = mem.last_level.unwrap_or_else(|| if is_vol { ctx.volume_pct } else { ctx.brightness_pct.unwrap_or(50) });

        if is_vol && has_phrase(norm, &["mute it", "mute", "اكتمه", "اكتم", "كتم"]) {
            let text = if reply_ar { "تم كتم الصوت." } else { "Muted audio." };
            let memory = AgentMemory { last_intent: Some(LastIntent::Volume), last_level: Some(base), last_ar: reply_ar, ..Default::default() };
            return Some(AgentReply { text: text.into(), actions: vec![AgentAction::Mute(true)], undoable: false, open_page: None, choices: vec![], memory });
        }
        if is_vol && has_phrase(norm, &["unmute it", "unmute", "فك الكتم", "شغله"]) {
            let text = if reply_ar { "تم إلغاء كتم الصوت." } else { "Unmuted audio." };
            let memory = AgentMemory { last_intent: Some(LastIntent::Volume), last_level: Some(base), last_ar: reply_ar, ..Default::default() };
            return Some(AgentReply { text: text.into(), actions: vec![AgentAction::Mute(false)], undoable: false, open_page: None, choices: vec![], memory });
        }

        let target =
            if has_phrase(norm, &["higher", "louder", "brighter", "up", "more", "increase", "raise", "turn it up", "اعلي", "ارفعها", "ارفعه", "ارفع", "زودها", "زوده", "زود", "اكثر", "زياده", "زيد"])
            {
                let delta = first_number(norm).unwrap_or(15).clamp(1, 100) as u8;
                Some(base.saturating_add(delta).min(100))
            } else if has_phrase(
                norm,
                &["lower", "quieter", "dimmer", "down", "less", "decrease", "reduce", "turn it down", "اقل", "خفضها", "خفضه", "اخفضها", "اخفضه", "خفض", "نقصها", "نقصه", "نقص", "انزل"],
            ) {
                let delta = first_number(norm).unwrap_or(15).clamp(1, 100) as u8;
                Some(base.saturating_sub(delta))
            } else if has_phrase(norm, &["max", "full", "maximum", "اقصي", "كامل", "فل"]) {
                Some(100)
            } else if has_phrase(norm, &["min", "minimum", "ادني"]) {
                Some(if is_vol { 0 } else { 10 })
            } else if !has_phrase(norm, &["to f", "to c", "km", "mile", "kg", "lb", "gb", "mb", "cm", "inch"])
                && (words == 1 || has_phrase(norm, &["make it", "set it", "set to", "change to", "to", "اجعلها", "اجعله", "خليها", "خليه", "ضبطها", "ضبطه", "الي"]))
            {
                first_number(norm).filter(|n| (0..=100).contains(n)).map(|n| n as u8)
            } else {
                None
            };

        if let Some(v) = target {
            let (act, text) = if is_vol {
                (AgentAction::Volume(v), if reply_ar { format!("تم ضبط مستوى الصوت إلى {v}%.") } else { format!("Set volume to {v}%.") })
            } else {
                (AgentAction::Brightness(v), if reply_ar { format!("تم ضبط سطوع جميع الشاشات إلى {v}%.") } else { format!("Set brightness across your monitors to {v}%.") })
            };
            let memory = AgentMemory { last_intent: Some(intent), last_level: Some(v), last_ar: reply_ar, ..Default::default() };
            return Some(AgentReply { text, actions: vec![act], undoable: false, open_page: None, choices: vec![], memory });
        }
    }

    // 4. Timer follow-ups ("أوقفه", "stop it", "make it 15").
    if intent == LastIntent::Timer && words <= 5 && !raw.contains(['+', '*', '/', '^', '=', '(']) {
        if has_phrase(norm, &["stop it", "cancel it", "stop", "cancel", "اوقفه", "وقفه", "الغه", "الغيه", "الغاء"]) {
            let text = if reply_ar { "تم إيقاف المؤقت." } else { "Stopped the active timer." };
            let memory = AgentMemory { last_ar: reply_ar, ..Default::default() };
            return Some(AgentReply { text: text.into(), actions: vec![AgentAction::StopTimer], undoable: false, open_page: None, choices: vec![], memory });
        }
        if words <= 4 && (words == 1 || has_phrase(norm, &["make it", "set it", "change to", "minutes", "min", "دقيقه", "دقايق", "اجعله", "خليه"])) {
            if let Some(m) = first_number(norm).filter(|n| (1..=240).contains(n)) {
                let text = if reply_ar { format!("تم ضبط جلسة التركيز إلى {m} دقيقة.") } else { format!("Updated Focus timer to {m} minutes.") };
                let memory = AgentMemory { last_intent: Some(LastIntent::Timer), last_ar: reply_ar, ..Default::default() };
                return Some(AgentReply { text, actions: vec![AgentAction::FocusTimer(m)], undoable: false, open_page: None, choices: vec![], memory });
            }
        }
    }

    // 5. Weather follow-ups ("وغداً؟", "tomorrow?", "والرطوبة؟", "wind?").
    if intent == LastIntent::Weather && words <= 6 {
        if let Some(w) = &ctx.weather {
            let place = if w.city.is_empty() { String::new() } else { format!(" ({})", w.city) };
            if has_phrase(norm, &["tomorrow", "and tomorrow", "what about tomorrow", "غدا", "وغدا", "بكرا", "وبكرا", "غدوه", "وغدوه"]) {
                let text = if w.tomorrow.is_empty() {
                    if ar {
                        "لا تتوفر توقعات الغد حالياً.".into()
                    } else {
                        "Tomorrow's forecast isn't available yet.".into()
                    }
                } else if ar {
                    format!("توقعات الطقس غداً{place}: {}.", w.tomorrow)
                } else {
                    format!("Tomorrow's forecast{place}: {}.", w.tomorrow)
                };
                return Some(AgentReply::with_page(text, AgentPage::Weather).with_intent(LastIntent::Weather));
            }
            if has_phrase(norm, &["humidity", "and humidity", "الرطوبه", "والرطوبه", "رطوبه"]) {
                let text = if ar { format!("نسبة الرطوبة الآن{place}: {}%.", w.humidity) } else { format!("Current humidity{place}: {}%.", w.humidity) };
                return Some(AgentReply::with_page(text, AgentPage::Weather).with_intent(LastIntent::Weather));
            }
            if has_phrase(norm, &["wind", "and wind", "الرياح", "والرياح", "رياح"]) {
                let text = if ar { format!("سرعة الرياح الآن{place}: {}.", w.wind) } else { format!("Current wind{place}: {}.", w.wind) };
                return Some(AgentReply::with_page(text, AgentPage::Weather).with_intent(LastIntent::Weather));
            }
            if has_phrase(norm, &["feels", "feels like", "range", "الاحساس", "والاحساس"]) {
                let text = if ar {
                    format!("درجة الإحساس الآن{place}: {} (نطاق اليوم: {}).", w.feels, w.today_range)
                } else {
                    format!("Feels like {}{place} (today: {}).", w.feels, w.today_range)
                };
                return Some(AgentReply::with_page(text, AgentPage::Weather).with_intent(LastIntent::Weather));
            }
        }
    }

    // 6. PC resource follow-ups ("والرام؟", "والقرص؟", "والشبكة؟", "أعلى تطبيق؟", "which app?").
    if matches!(intent, LastIntent::StatsCpu | LastIntent::StatsRam | LastIntent::StatsDisk | LastIntent::StatsNet | LastIntent::StatsAll) && words <= 6 {
        let synthetic = if has_phrase(norm, &["ram", "memory", "الرام", "والرام", "الذاكره", "والذاكره"]) {
            Some("ram usage")
        } else if has_phrase(norm, &["disk", "storage", "القرص", "والقرص", "المساحه", "والمساحه"]) {
            Some("disk usage")
        } else if has_phrase(norm, &["network", "الشبكه", "والشبكه", "النت", "والنت"]) {
            Some("network usage")
        } else if has_phrase(norm, &["cpu", "المعالج", "والمعالج"]) {
            Some("cpu usage")
        } else if has_phrase(norm, &["which app", "what app", "top app", "who", "اي تطبيق", "اي برنامج", "اعلي تطبيق", "اكثر تطبيق", "اكثر برنامج", "من الاكثر"])
        {
            Some(if intent == LastIntent::StatsRam { "top ram apps" } else { "top cpu apps" })
        } else if has_phrase(norm, &["more", "details", "all", "الكل", "التفاصيل", "المزيد"]) {
            Some("pc stats")
        } else {
            None
        };
        if let Some(q) = synthetic {
            return try_live_context(q, ctx, ar);
        }
    }

    // 7. Fun tool repeats ("أخرى", "كمان", "another", "again", "more").
    if matches!(intent, LastIntent::Joke | LastIntent::Quote | LastIntent::FunFact | LastIntent::Coin | LastIntent::Dice(_))
        && words <= 4
        && has_phrase(norm, &["another", "another one", "one more", "again", "more", "next", "اخري", "واحده اخري", "واحد اخر", "غيرها", "كمان", "المزيد", "مره اخري", "تاني", "ثاني", "زيد"])
    {
        let seed = mix_seed(ctx.turn, norm.len());
        return replay_fun_intent(intent, seed, ctx.turn, ar);
    }

    // 8. Knowledge-base topic language switch ("بالعربي", "ترجمها", "in english").
    if let LastIntent::Topic(idx) = intent {
        if let Some(entry) = KB.get(idx) {
            if words <= 5 && has_phrase(norm, &["arabic", "in arabic", "translate", "translate it", "بالعربي", "بالعربيه", "عربي", "ترجم", "ترجمها", "ترجمه", "اشرح بالعربي"])
            {
                let memory = AgentMemory { last_intent: Some(LastIntent::Topic(idx)), last_query: mem.last_query.clone(), last_ar: true, ..Default::default() };
                return Some(AgentReply { text: entry.ar.into(), actions: vec![], undoable: false, open_page: entry.page, choices: vec![], memory });
            }
            if words <= 5 && has_phrase(norm, &["english", "in english", "بالانجليزي", "بالانجليزيه", "انجليزي", "اشرح بالانجليزي"]) {
                let memory = AgentMemory { last_intent: Some(LastIntent::Topic(idx)), last_query: mem.last_query.clone(), last_ar: false, ..Default::default() };
                return Some(AgentReply { text: entry.en.into(), actions: vec![], undoable: false, open_page: entry.page, choices: vec![], memory });
            }
        }
    }

    None
}

fn finalize_memory(mut reply: AgentReply, norm: &str, ar: bool) -> AgentReply {
    if !reply.memory.last_ar {
        reply.memory.last_ar = ar;
    }
    if reply.memory.last_query.is_empty() && norm.split_whitespace().count() >= 2 {
        reply.memory.last_query = norm.to_string();
    }
    reply
}

/// Full offline response:
/// Pending App Choice -> Command Agent -> App Launcher/Closer -> Contextual Follow-up -> Unit Converter -> Math -> Live Smooth Context -> Fun Tools -> Small Talk -> TF-IDF Knowledge Base.
pub fn answer_offline(input: &str, cfg: &Config, ctx: &AgentContext) -> AgentReply {
    if let Some(pick_reply) = resolve_pending_app_choice_with_lang(input, &ctx.pending_choices, ctx.memory.last_ar) {
        return pick_reply;
    }
    if let Some(cmd) = try_execute_command(input, cfg) {
        return cmd;
    }
    if let Some(launch) = try_launch_app(input, &ctx.apps) {
        return launch;
    }
    if let Some(close) = try_close_app(input, &ctx.running_apps) {
        return close;
    }

    let trimmed = input.trim();
    let norm = normalize(trimmed);
    let ar = prefers_arabic(trimmed) || (ctx.memory.last_ar && !trimmed.chars().any(|c| c.is_ascii_alphabetic()));

    // 0. Multi-turn contextual follow-up linked to the previous question/answer.
    if let Some(follow) = try_contextual_followup(trimmed, &norm, ctx, ar) {
        return finalize_memory(follow, &norm, ar);
    }

    // 1. Offline unit & colour conversion ("30 c to f", "100 km to mi", "#3b82f6", "rgb(59, 130, 246)").
    if let Some(conv) = crate::convert::eval(trimmed) {
        return finalize_memory(AgentReply::plain(conv.summary), &norm, ar);
    }

    // 2. Instant built-in calculator (reuses Smooth's own pure-Rust expression evaluator).
    if let Some(val) = crate::calc::eval(trimmed, false, false) {
        let formatted = if (val - val.round()).abs() < 1e-9 && val.abs() < 1e15 { format!("{:.0}", val) } else { format!("{:.4}", val).trim_end_matches('0').trim_end_matches('.').to_string() };
        return finalize_memory(AgentReply::plain(format!("= {formatted}")), &norm, ar);
    }

    // 3. Real-time desktop context across every Smooth feature.
    if let Some(live) = try_live_context(&norm, ctx, ar) {
        return finalize_memory(live, &norm, ar);
    }

    // 4. Playful & practical zero-CPU mini-tools (word counter, decision picker, random number, jokes, quotes, fun facts, coin flip, dice roll).
    if let Some(fun) = try_fun_tools(trimmed, &norm, ctx, ar) {
        return finalize_memory(fun, &norm, ar);
    }

    // 5. Conversational small talk (greetings, moods, compliments, identity, thanks, bye).
    if let Some(chat) = try_small_talk(trimmed, &norm, ctx, ar) {
        return finalize_memory(chat, &norm, ar);
    }

    // 6. TF-IDF cosine similarity across Smooth + Windows + Tech/CS/AI + Science + Productivity KB,
    //    with contextual query linking when the user asks a short refinement (e.g. "what is CPU?" -> "vs GPU?").
    let kb_hit = tfidf_match(&norm).or_else(|| {
        let words = norm.split_whitespace().count();
        if words == 0 || words > 6 || ctx.memory.last_query.is_empty() {
            return None;
        }
        let combined = format!("{} {}", ctx.memory.last_query, norm);
        let (idx, _) = tfidf_match(&combined)?;
        let prev_topic = match ctx.memory.last_intent {
            Some(LastIntent::Topic(i)) => Some(i),
            _ => None,
        };
        let new_tokens: Vec<&str> = norm.split_whitespace().filter(|w| !is_stopword(w) && w.chars().count() >= 2).map(stem_term).collect();
        let kw_norm = normalize(KB[idx].keywords);
        let new_contributes = new_tokens.iter().any(|t| kw_norm.split_whitespace().any(|k| stem_term(k) == *t));
        (new_contributes && Some(idx) != prev_topic).then_some((idx, 1.0))
    });
    if let Some((idx, _score)) = kb_hit {
        let entry = &KB[idx];
        let memory = AgentMemory { last_intent: Some(LastIntent::Topic(idx)), last_query: norm, last_ar: ar, ..Default::default() };
        return AgentReply { text: if ar { entry.ar.into() } else { entry.en.into() }, actions: vec![], undoable: false, open_page: entry.page, choices: vec![], memory };
    }

    // 7. Varied helpful offline fallbacks — never silent, never identical every time.
    const AR_FALLBACK: &[&str] = &[
        "لم أجد إجابة دقيقة لهذا السؤال في الوضع المدمج (بدون إنترنت). يمكنك أن تطلب مني فتح أي تطبيق (\"افتح Discord\")، سؤالي عن الطقس أو استهلاك CPU والرام أو ميزات Smooth، أو تنفيذ أمر مثل \"الوضع الليلي\"!\nوللمحادثات المفتوحة يمكنك ربط Ollama أو Gemini المجاني من الإعدادات.",
        "هذا الموضوع خارج قاعدتي المدمجة حالياً. بدون إنترنت أستطيع فتح التطبيقات، عرض موارد الحاسوب والطقس، الحساب، تحويل الوحدات (`30 c to f`)، والتحكم بشريط Smooth.",
        "لأسئلة عامة مفتوحة جداً يمكنك تفعيل Ollama أو Gemini المجاني من Settings → AI limits — أما هنا بـ 0% معالج فجرّب مثلاً: \"افتح Discord\"، \"استهلاك CPU\"، \"كيف الطقس؟\"، أو \"قول نكتة\"!",
    ];
    const EN_FALLBACK: &[&str] = &[
        "I don't have an exact offline entry for that yet. You can ask me to open any app (\"open Discord\"), check live weather or CPU/RAM usage, query any Smooth feature, or run a taskbar command!\nFor open-ended AI chat, connect Ollama or a free Gemini key in Settings.",
        "That's outside my built-in offline database. Offline I can launch apps, check live PC stats & weather, convert units (`30 c to f`), tell jokes, and explain tech & Windows topics!",
        "For wide open-ended prompts, connect Ollama or a free Gemini key in Settings → AI limits. Right here at 0% CPU, try \"open Discord\", \"cpu usage\", \"weather\", or \"tell a joke\"!",
    ];
    let mut r = AgentReply::with_page(pick(if ar { AR_FALLBACK } else { EN_FALLBACK }, ctx.turn), AgentPage::SettingsAi);
    r.memory.last_ar = ar;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ctx(turn: usize) -> AgentContext {
        AgentContext {
            user_name: "Alex".into(),
            time: "3:45 PM".into(),
            date: "Monday, 28 December".into(),
            weather: Some(WeatherSnapshot {
                city: "Rabat".into(),
                temp: "18°".into(),
                feels: "17°".into(),
                sky: "Clear".into(),
                wind: "12 km/h".into(),
                humidity: 60,
                today_range: "12° – 20°".into(),
                tomorrow: "13° – 21° · Partly cloudy".into(),
            }),
            battery: Some((82, true)),
            cpu_pct: 14,
            mem_used_gb: 7.4,
            mem_total_gb: 16.0,
            disks: vec![DiskSnapshot { letter: 'C', label: "System".into(), free_gb: 120.5, total_gb: 500.0, busy_pct: 4 }],
            net_down_bps: 2_500_000.0,
            net_up_bps: 420_000.0,
            top_cpu: vec![("Chrome".into(), 9), ("Code".into(), 3)],
            top_mem: vec![("Chrome".into(), 1850.0), ("Discord".into(), 420.0)],
            net_online: true,
            net_name: "HomeWiFi".into(),
            net_wireless: true,
            bluetooth: Some(true),
            volume_pct: 65,
            muted: false,
            audio_device: "Speakers".into(),
            brightness_pct: Some(70),
            monitor_count: 2,
            night_light: Some(true),
            quiet: false,
            now_playing: Some("Lofi Beats — Study Radio".into()),
            timer: Some((true, "18m 20s".into(), false)),
            pending_todos: vec!["Review PR".into(), "Ship update".into(), "Buy coffee".into()],
            notifications: vec![("Mail".into(), "Meeting at 4 PM".into())],
            clipboard_count: 12,
            last_clip: Some("cargo test --workspace".into()),
            desktops: vec!["Desktop 1".into(), "Work".into()],
            active_desktop: 1,
            ai_limits: vec!["Claude Code: 78% left".into()],
            screen_time_today: "3h 15m".into(),
            screen_time_top: vec![("Code".into(), "2h 10m".into())],
            events_today: vec!["4:00 PM · Design sync".into()],
            input_lang: "AR".into(),
            input_langs: vec!["EN".into(), "AR".into()],
            open_apps: vec!["Chrome".into(), "Discord".into(), "Code".into()],
            apps: vec![
                AppChoice { id: "app.discord".into(), name: "Discord".into(), detail: "Discord".into(), op: AppChoiceOp::Launch },
                AppChoice { id: "app.vscode".into(), name: "Visual Studio Code".into(), detail: "VS Code".into(), op: AppChoiceOp::Launch },
                AppChoice { id: "app.vs2022".into(), name: "Visual Studio 2022".into(), detail: "VS 2022".into(), op: AppChoiceOp::Launch },
                AppChoice { id: "app.vsinst".into(), name: "Visual Studio Installer".into(), detail: "Installer".into(), op: AppChoiceOp::Launch },
                AppChoice { id: "app.chrome1".into(), name: "Google Chrome".into(), detail: "Personal".into(), op: AppChoiceOp::Launch },
                AppChoice { id: "app.chrome2".into(), name: "Google Chrome".into(), detail: "Work".into(), op: AppChoiceOp::Launch },
            ],
            running_apps: vec![
                AppChoice { id: "app.discord".into(), name: "Discord".into(), detail: String::new(), op: AppChoiceOp::Close },
                AppChoice { id: "app.vscode".into(), name: "Visual Studio Code".into(), detail: String::new(), op: AppChoiceOp::Close },
                AppChoice { id: "app.vs2022".into(), name: "Visual Studio 2022".into(), detail: String::new(), op: AppChoiceOp::Close },
                AppChoice { id: "pid:4242".into(), name: "Spotify".into(), detail: "Tray".into(), op: AppChoiceOp::EndTask },
            ],
            pending_choices: vec![],
            memory: AgentMemory::default(),
            turn,
        }
    }

    #[test]
    fn executes_single_and_compound_taskbar_and_system_commands_in_arabic_and_english() {
        let cfg = Config::default();

        // Compound English command.
        let r = try_execute_command("Move bar to top and dark mode and focus 30", &cfg).unwrap();
        assert_eq!(r.actions, vec![AgentAction::BarEdge(Edge::Top), AgentAction::Theme(Theme::Dark), AgentAction::FocusTimer(30)]);
        assert!(r.undoable);

        // Compound Arabic command with Arabic-Indic digits.
        let ar = try_execute_command("انقل الشريط للأسفل و الإضاءة ٥٠% و الصوت ٧٠%", &cfg).unwrap();
        assert_eq!(ar.actions, vec![AgentAction::BarEdge(Edge::Bottom), AgentAction::Brightness(50), AgentAction::Volume(70)]);
        assert!(ar.undoable);
        assert!(is_mostly_arabic(&ar.text));

        // Add To-Do preserves full text including "and".
        let todo = try_execute_command("todo: buy milk and coffee", &cfg).unwrap();
        assert_eq!(todo.actions, vec![AgentAction::AddTodo("buy milk and coffee".into())]);
        assert!(!todo.undoable);

        // Toggle taskbar islands and tray utility icons.
        let cpu = try_execute_command("hide cpu", &cfg).unwrap();
        assert_eq!(cpu.actions, vec![AgentAction::BarIsland { island: Island::Cpu, show: false }]);
        let emoji_bar = try_execute_command("show emoji icon on bar", &cfg).unwrap();
        assert_eq!(emoji_bar.actions, vec![AgentAction::BarTrayIcon { kind: TrayIconKind::Emoji, show: true }]);

        // Questions must NOT mutate settings — they route to the TF-IDF guide instead.
        assert!(try_execute_command("how do I move the taskbar to top?", &cfg).is_none());
        assert!(try_execute_command("كيف أنقل الشريط للأعلى؟", &cfg).is_none());
    }

    #[test]
    fn launches_unique_apps_and_disambiguates_multiple_matches_interactively() {
        let cfg = Config::default();
        let ctx = sample_ctx(0);

        // Single exact match launches immediately (Arabic + English & Arabic alias).
        let discord = answer_offline("افتح لي Discord", &cfg, &ctx);
        assert_eq!(discord.actions, vec![AgentAction::LaunchApp("app.discord".into())]);
        assert!(discord.choices.is_empty());
        assert!(prefers_arabic(&discord.text));

        let alias = answer_offline("افتح ديسكورد", &cfg, &ctx);
        assert_eq!(alias.actions, vec![AgentAction::LaunchApp("app.discord".into())]);

        // Multiple matches ("Visual Studio") return interactive choices instead of guessing.
        let vs = answer_offline("افتح Visual Studio", &cfg, &ctx);
        assert!(vs.actions.is_empty());
        assert_eq!(vs.choices.len(), 3);
        assert!(vs.text.contains("Visual Studio Code"));
        assert!(vs.text.contains("Visual Studio 2022"));

        // Identical display names get qualified with their detail so the user can tell them apart.
        let chrome = answer_offline("open Google Chrome", &cfg, &ctx);
        assert_eq!(chrome.choices.len(), 2);
        assert!(chrome.choices[0].name.contains("Personal"));
        assert!(chrome.choices[1].name.contains("Work"));

        // Follow-up selection by number, Arabic ordinal, or distinguishing name launches the chosen app.
        let mut follow_ctx = sample_ctx(1);
        follow_ctx.pending_choices = vs.choices.clone();
        let pick2 = answer_offline("2", &cfg, &follow_ctx);
        assert_eq!(pick2.actions, vec![AgentAction::LaunchApp(vs.choices[1].id.clone())]);

        let pick_ar = answer_offline("الأول", &cfg, &follow_ctx);
        assert_eq!(pick_ar.actions, vec![AgentAction::LaunchApp(vs.choices[0].id.clone())]);

        let pick_name = answer_offline("Installer", &cfg, &follow_ctx);
        assert_eq!(pick_name.actions, vec![AgentAction::LaunchApp("app.vsinst".into())]);

        // Closing running apps (graceful close, force end task, tray app, and multi-match disambiguation).
        let close_d = answer_offline("اغلق discord", &cfg, &ctx);
        assert_eq!(close_d.actions, vec![AgentAction::CloseApp("app.discord".into())]);
        assert!(prefers_arabic(&close_d.text));

        let kill_d = answer_offline("اغلق discord نهائياً", &cfg, &ctx);
        assert_eq!(kill_d.actions, vec![AgentAction::EndTask("app.discord".into())]);

        let tray_close = answer_offline("close spotify", &cfg, &ctx);
        assert_eq!(tray_close.actions, vec![AgentAction::EndTask("pid:4242".into())]);

        let close_vs = answer_offline("اغلق Visual Studio", &cfg, &ctx);
        assert!(close_vs.actions.is_empty());
        assert_eq!(close_vs.choices.len(), 2);
        assert_eq!(close_vs.choices[0].op, AppChoiceOp::Close);
        let mut close_follow = sample_ctx(2);
        close_follow.pending_choices = close_vs.choices.clone();
        assert_eq!(answer_offline("1", &cfg, &close_follow).actions, vec![AgentAction::CloseApp(close_vs.choices[0].id.clone())]);

        // Built-in Windows tool fallback when not in Start Menu list.
        let taskmgr = answer_offline("افتح مدير المهام", &cfg, &ctx);
        assert_eq!(taskmgr.actions, vec![AgentAction::OpenUrl("taskmgr.exe".into())]);
    }

    #[test]
    fn offline_small_talk_full_live_smooth_context_tools_and_kb_work() {
        let cfg = Config::default();

        // Math calculator & unit conversions.
        assert_eq!(answer_offline("12 * 8 + 4", &cfg, &sample_ctx(0)).text, "= 100");
        assert_eq!(answer_offline("100 c to f", &cfg, &sample_ctx(0)).text, "100°C = 212°F");
        assert_eq!(answer_offline("2 gb to mb", &cfg, &sample_ctx(0)).text, "2 GB = 2048 MB");
        assert_eq!(answer_offline("10km to miles", &cfg, &sample_ctx(0)).text, "10 km = 6.21 mi");

        // Personalized greetings & small talk vary across turns.
        let hi0 = answer_offline("مرحبا", &cfg, &sample_ctx(0));
        let hi1 = answer_offline("مرحبا", &cfg, &sample_ctx(1));
        assert!(hi0.text.contains("Alex"));
        assert!(hi1.text.contains("Alex"));
        assert_ne!(hi0.text, hi1.text);
        assert!(answer_offline("how are you", &cfg, &sample_ctx(0)).text.contains("Alex"));
        assert!(answer_offline("I'm tired", &cfg, &sample_ctx(0)).text.contains("Alex"));
        assert!(answer_offline("ما اسمي؟", &cfg, &sample_ctx(0)).text.contains("Alex"));

        // Live Smooth features: weather, CPU, RAM, disk, network, AI limits, screen time, notifications,
        // clipboard, desktops, volume, brightness, Wi-Fi, timer, calendar, to-dos, language, open apps.
        assert!(needs_live_stats("استهلاك CPU"));
        assert!(needs_live_stats("موارد الحاسوب"));
        assert!(!needs_live_stats("what is the difference between CPU and GPU?"));

        let weather = answer_offline("أخبرني عن الطقس", &cfg, &sample_ctx(0));
        assert!(weather.text.contains("18°") && weather.text.contains("60%"));
        assert_eq!(weather.open_page, Some(AgentPage::Weather));

        let cpu_live = answer_offline("استهلاك CPU", &cfg, &sample_ctx(0));
        assert!(cpu_live.text.contains("14%") && cpu_live.text.contains("Chrome"));

        // Regression tests: substring words ("هلا" in "استهلاكا", "hi" in "which", "باي" in "بايثون") MUST NOT misfire as greetings/bye!
        assert!(needs_live_stats("من أعلى تطبيق استهلاكا للمعالج"));
        let top_cpu_ar = answer_offline("من أعلى تطبيق استهلاكا للمعالج", &cfg, &sample_ctx(0));
        assert!(top_cpu_ar.text.contains("Chrome") && top_cpu_ar.text.contains("14%"));
        assert!(!top_cpu_ar.text.contains("أهلاً"));

        assert!(needs_live_stats("which app uses the most cpu?"));
        let top_cpu_en = answer_offline("which app uses the most cpu?", &cfg, &sample_ctx(0));
        assert!(top_cpu_en.text.contains("Chrome"));

        let python_ar = answer_offline("ما هي بايثون؟", &cfg, &sample_ctx(0));
        assert!(python_ar.text.contains("Python"));
        assert!(!python_ar.text.contains("اللقاء"));

        // "من أنا" / "شكون أنا" / "هل تعرفني" personalize using configured user_name.
        assert!(answer_offline("من أنا", &cfg, &sample_ctx(0)).text.contains("Alex"));
        assert!(answer_offline("شكون أنا؟", &cfg, &sample_ctx(1)).text.contains("Alex"));
        assert!(answer_offline("هل تعرفني", &cfg, &sample_ctx(2)).text.contains("Alex"));

        // New offline tools & unit conversions.
        assert_eq!(answer_offline("100 kmh to mph", &cfg, &sample_ctx(0)).text, "100 km/h = 62.14 mph");
        assert!(answer_offline("count words: hello smooth world", &cfg, &sample_ctx(0)).text.contains("Words: 3"));
        let pick_dec = answer_offline("اختر بين القهوة و الشاي", &cfg, &sample_ctx(0));
        assert!(pick_dec.text.contains("القهوة") || pick_dec.text.contains("الشاي"));
        assert!(answer_offline("random number 1 to 50", &cfg, &sample_ctx(0)).text.contains("1–50"));

        // Arabic stemming & expanded KB retrieval (115+ topics).
        assert!(answer_offline("ما هي الجاذبية؟", &cfg, &sample_ctx(0)).text.contains("الزمكان"));
        assert!(answer_offline("قواعد الشطرنج", &cfg, &sample_ctx(0)).text.contains("16"));
        assert!(answer_offline("how much vram for 7b local llm?", &cfg, &sample_ctx(0)).text.contains("GB"));

        let ram_live = answer_offline("استهلاك الرام", &cfg, &sample_ctx(0));
        assert!(ram_live.text.contains("7.4") && ram_live.text.contains("16.0"));

        let disk_live = answer_offline("مساحة القرص", &cfg, &sample_ctx(0));
        assert!(disk_live.text.contains("120.5"));

        assert!(answer_offline("what time is it", &cfg, &sample_ctx(0)).text.contains("3:45 PM"));
        assert!(answer_offline("pc stats", &cfg, &sample_ctx(0)).text.contains("14%"));
        assert!(answer_offline("what's playing", &cfg, &sample_ctx(0)).text.contains("Lofi Beats"));
        assert!(answer_offline("my tasks", &cfg, &sample_ctx(0)).text.contains("Review PR"));
        assert!(answer_offline("ai limits", &cfg, &sample_ctx(0)).text.contains("Claude Code"));
        assert!(answer_offline("وقت الشاشة", &cfg, &sample_ctx(0)).text.contains("3h 15m"));
        assert!(answer_offline("الإشعارات", &cfg, &sample_ctx(0)).text.contains("Mail"));
        assert!(answer_offline("آخر ما نسخت", &cfg, &sample_ctx(0)).text.contains("cargo test"));
        assert!(answer_offline("كم سطح مكتب", &cfg, &sample_ctx(0)).text.contains("Work"));
        assert!(answer_offline("كم الصوت", &cfg, &sample_ctx(0)).text.contains("65%"));
        assert!(answer_offline("كم الإضاءة", &cfg, &sample_ctx(0)).text.contains("70%"));
        assert!(answer_offline("أي واي فاي", &cfg, &sample_ctx(0)).text.contains("HomeWiFi"));
        assert!(answer_offline("كم بقي من المؤقت", &cfg, &sample_ctx(0)).text.contains("18m 20s"));
        assert!(answer_offline("مواعيدي", &cfg, &sample_ctx(0)).text.contains("Design sync"));
        assert!(answer_offline("لغة الكتابة الحالية", &cfg, &sample_ctx(0)).text.contains("AR"));
        assert!(answer_offline("التطبيقات المفتوحة", &cfg, &sample_ctx(0)).text.contains("Discord"));
        assert!(answer_offline("هل الضوء الليلي شغال", &cfg, &sample_ctx(0)).text.contains("مفعّل"));

        // Fun tools (joke, coin flip, dice).
        assert!(answer_offline("tell me a joke", &cfg, &sample_ctx(0)).open_page.is_none());
        let coin = answer_offline("flip a coin", &cfg, &sample_ctx(0));
        assert!(coin.text.contains("Heads") || coin.text.contains("Tails"));
        assert!(answer_offline("roll d20", &cfg, &sample_ctx(0)).text.contains("d20"));

        // Expanded general & Smooth TF-IDF knowledge base (English & Arabic).
        let bright = answer_offline("how to control brightness on second monitor?", &cfg, &sample_ctx(0));
        assert!(bright.text.to_lowercase().contains("monitor"));
        assert_eq!(bright.open_page, Some(AgentPage::Quick));

        assert!(answer_offline("what is Rust?", &cfg, &sample_ctx(0)).text.contains("ownership"));
        let git_ar = answer_offline("ما هو Git و GitHub؟", &cfg, &sample_ctx(0));
        assert!(is_mostly_arabic(&git_ar.text) && git_ar.text.contains("Git"));
        assert!(answer_offline("what is the difference between CPU and GPU?", &cfg, &sample_ctx(0)).text.contains("GPU"));
        assert!(answer_offline("how many planets in the solar system?", &cfg, &sample_ctx(0)).text.contains('8'));
    }

    #[test]
    fn links_follow_up_turns_across_apps_controls_weather_stats_fun_suggestions_and_kb() {
        let cfg = Config::default();
        let next_ctx = |turn: usize, prev: &AgentReply| {
            let mut c = sample_ctx(turn);
            c.pending_choices = prev.choices.clone();
            c.memory = prev.memory.clone();
            c
        };

        // 1. Typo suggestion ("افتح descord") -> confirm with "نعم" OR corrected name "discord" (stays Arabic!).
        let typo = answer_offline("افتح descord", &cfg, &sample_ctx(0));
        assert_eq!(typo.choices.len(), 1);
        assert_eq!(typo.choices[0].name, "Discord");
        assert!(prefers_arabic(&typo.text));
        let confirm = answer_offline("نعم", &cfg, &next_ctx(1, &typo));
        assert_eq!(confirm.actions, vec![AgentAction::LaunchApp("app.discord".into())]);
        assert!(prefers_arabic(&confirm.text));
        let corrected = answer_offline("discord", &cfg, &next_ctx(1, &typo));
        assert_eq!(corrected.actions, vec![AgentAction::LaunchApp("app.discord".into())]);
        assert!(prefers_arabic(&corrected.text));

        // 2. Completely unknown app ("افتح xyz999") -> bare "discord" retry launches Discord, while "مرحبا" still chats normally.
        let miss = answer_offline("افتح xyz999", &cfg, &sample_ctx(0));
        assert!(miss.choices.is_empty());
        assert_eq!(miss.memory.last_intent, Some(LastIntent::LaunchRetry));
        let retry = answer_offline("discord", &cfg, &next_ctx(1, &miss));
        assert_eq!(retry.actions, vec![AgentAction::LaunchApp("app.discord".into())]);
        assert!(prefers_arabic(&retry.text));
        let topic_change = answer_offline("مرحبا", &cfg, &next_ctx(1, &miss));
        assert!(topic_change.actions.is_empty() && topic_change.text.contains("Alex"));

        // 3. Pronoun close ("أغلقه") -> reopen ("افتحه") -> conjunction continuation ("و Chrome").
        let opened = answer_offline("افتح Discord", &cfg, &sample_ctx(0));
        let closed = answer_offline("أغلقه", &cfg, &next_ctx(1, &opened));
        assert_eq!(closed.actions, vec![AgentAction::CloseApp("app.discord".into())]);
        let reopened = answer_offline("افتحه", &cfg, &next_ctx(2, &closed));
        assert_eq!(reopened.actions, vec![AgentAction::LaunchApp("app.discord".into())]);
        let and_chrome = answer_offline("و Chrome", &cfg, &next_ctx(3, &reopened));
        assert_eq!(and_chrome.choices.len(), 2);

        // 4. Brightness & Volume follow-ups ("الإضاءة 40%" -> "80%" -> "أعلى" -> "أقل"; "كم الصوت" -> "اكتمه").
        let b1 = answer_offline("الإضاءة 40%", &cfg, &sample_ctx(0));
        assert_eq!(b1.actions, vec![AgentAction::Brightness(40)]);
        let b2 = answer_offline("80%", &cfg, &next_ctx(1, &b1));
        assert_eq!(b2.actions, vec![AgentAction::Brightness(80)]);
        assert!(prefers_arabic(&b2.text));
        let b3 = answer_offline("أعلى", &cfg, &next_ctx(2, &b2));
        assert_eq!(b3.actions, vec![AgentAction::Brightness(95)]);
        let b4 = answer_offline("أقل", &cfg, &next_ctx(3, &b3));
        assert_eq!(b4.actions, vec![AgentAction::Brightness(80)]);

        let v1 = answer_offline("كم الصوت", &cfg, &sample_ctx(0));
        let v2 = answer_offline("اكتمه", &cfg, &next_ctx(1, &v1));
        assert_eq!(v2.actions, vec![AgentAction::Mute(true)]);

        // 5. Timer follow-up ("تركيز 25 دقيقة" -> "أوقفه").
        let t1 = answer_offline("تركيز 25 دقيقة", &cfg, &sample_ctx(0));
        let t2 = answer_offline("أوقفه", &cfg, &next_ctx(1, &t1));
        assert_eq!(t2.actions, vec![AgentAction::StopTimer]);

        // 6. Weather follow-ups ("كيف الطقس؟" -> "وغداً؟" -> "والرطوبة؟" -> "والرياح؟").
        let w1 = answer_offline("كيف الطقس؟", &cfg, &sample_ctx(0));
        let w2 = answer_offline("وغداً؟", &cfg, &next_ctx(1, &w1));
        assert!(w2.text.contains("Partly cloudy"));
        let w3 = answer_offline("والرطوبة؟", &cfg, &next_ctx(2, &w2));
        assert!(w3.text.contains("60%"));
        let w4 = answer_offline("والرياح؟", &cfg, &next_ctx(3, &w3));
        assert!(w4.text.contains("12 km/h"));

        // 7. PC stats follow-ups ("كم استهلاك المعالج" -> "والرام؟" -> "أعلى تطبيق؟").
        let s1 = answer_offline("كم استهلاك المعالج", &cfg, &sample_ctx(0));
        assert!(needs_live_stats_with_memory("والرام؟", &s1.memory));
        let s2 = answer_offline("والرام؟", &cfg, &next_ctx(1, &s1));
        assert!(s2.text.contains("7.4") && s2.text.contains("16.0"));
        assert!(needs_live_stats_with_memory("أعلى تطبيق؟", &s2.memory));
        let s3 = answer_offline("أعلى تطبيق؟", &cfg, &next_ctx(2, &s2));
        assert!(s3.text.contains("Chrome") && s3.text.contains("1850"));

        // 8. Fun tool repeat ("قول نكتة" -> "أخرى").
        let j1 = answer_offline("قول نكتة", &cfg, &sample_ctx(0));
        let j2 = answer_offline("أخرى", &cfg, &next_ctx(1, &j1));
        assert_ne!(j1.text, j2.text);
        assert!(prefers_arabic(&j2.text));

        // 9. KB language switch & contextual refinement ("what is Rust?" -> "بالعربي" -> "in english"; "what is CPU?" -> "vs GPU?").
        let r_en = answer_offline("what is Rust?", &cfg, &sample_ctx(0));
        let r_ar = answer_offline("بالعربي", &cfg, &next_ctx(1, &r_en));
        assert!(prefers_arabic(&r_ar.text) && r_ar.text.contains("Rust"));
        let r_back = answer_offline("in english", &cfg, &next_ctx(2, &r_ar));
        assert!(!prefers_arabic(&r_back.text) && r_back.text.contains("ownership"));

        let cpu_kb = answer_offline("what is CPU?", &cfg, &sample_ctx(0));
        let vs_gpu = answer_offline("vs GPU?", &cfg, &next_ctx(1, &cpu_kb));
        assert!(vs_gpu.text.contains("GPU"));
        // Unrelated gibberish must NOT spuriously repeat the previous KB topic.
        let gib = answer_offline("zxqvbnm", &cfg, &next_ctx(2, &cpu_kb));
        assert_eq!(gib.open_page, Some(AgentPage::SettingsAi));

        // 10. Accepting assistant suggestion ("صباح الخير" -> "نعم" starts Focus 25!).
        let morn = answer_offline("صباح الخير", &cfg, &sample_ctx(0));
        let accept = answer_offline("نعم", &cfg, &next_ctx(1, &morn));
        assert_eq!(accept.actions, vec![AgentAction::FocusTimer(25)]);
        assert!(prefers_arabic(&accept.text));
    }

    #[test]
    fn executes_bar_style_timed_reminders_and_color_conversions() {
        let cfg = Config::default();

        // Bar style commands (English & Arabic, undoable).
        let dock = try_execute_command("switch taskbar to dock", &cfg).unwrap();
        assert_eq!(dock.actions, vec![AgentAction::BarBacking(Backing::Dock)]);
        assert!(dock.undoable);

        let full = try_execute_command("حول الشريط إلى الوضع الكامل", &cfg).unwrap();
        assert_eq!(full.actions, vec![AgentAction::BarBacking(Backing::Always)]);
        assert!(full.undoable);

        let islands = try_execute_command("bar style islands", &cfg).unwrap();
        assert_eq!(islands.actions, vec![AgentAction::BarBacking(Backing::Off)]);

        // Timed reminders start CountdownTimer and optionally add a Home to-do.
        let rem_ar = try_execute_command("ذكرني بعد 15 دقيقة بشرب الماء", &cfg).unwrap();
        assert_eq!(rem_ar.actions, vec![AgentAction::CountdownTimer(15), AgentAction::AddTodo("بشرب الماء".into())]);

        let rem_en = try_execute_command("remind me in 20 minutes", &cfg).unwrap();
        assert_eq!(rem_en.actions, vec![AgentAction::CountdownTimer(20)]);

        // Offline colour conversion inside Companion chat.
        let hex = answer_offline("#3b82f6", &cfg, &sample_ctx(0));
        assert!(hex.text.contains("rgb(59, 130, 246)"));
        let rgb = answer_offline("rgb(59, 130, 246)", &cfg, &sample_ctx(1));
        assert!(rgb.text.contains("#3B82F6"));

        // Floating companion commands (English & Arabic, undoable).
        let fl_en = try_execute_command("float companion on screen", &cfg).unwrap();
        assert_eq!(fl_en.actions, vec![AgentAction::CompanionFloating(true)]);
        assert!(fl_en.undoable);
        let fl_ar = try_execute_command("اجعل الروبوت عائم فوق الشاشة", &cfg).unwrap();
        assert_eq!(fl_ar.actions, vec![AgentAction::CompanionFloating(true)]);
        let dock_ar = try_execute_command("ارجع الروبوت للشريط", &cfg).unwrap();
        assert_eq!(dock_ar.actions, vec![AgentAction::CompanionFloating(false)]);

        // Stream-safe privacy mode (WDA_EXCLUDEFROMCAPTURE) commands.
        let priv_on = try_execute_command("hide from screen capture", &cfg).unwrap();
        assert_eq!(priv_on.actions, vec![AgentAction::CompanionHideFromCapture(true)]);
        let priv_off = try_execute_command("show in screen share", &cfg).unwrap();
        assert_eq!(priv_off.actions, vec![AgentAction::CompanionHideFromCapture(false)]);

        // Click-through HUD commands.
        let ct_on = try_execute_command("enable click through mode", &cfg).unwrap();
        assert_eq!(ct_on.actions, vec![AgentAction::CompanionClickThrough(true)]);
        let ct_off = try_execute_command("disable click through", &cfg).unwrap();
        assert_eq!(ct_off.actions, vec![AgentAction::CompanionClickThrough(false)]);

        // XO & Dual Snake mini-game triggers (Arabic & English).
        let xo_ar = try_execute_command("لنلعب XO", &cfg).unwrap();
        assert_eq!(xo_ar.actions, vec![AgentAction::PlayXo]);
        let xo_en = try_execute_command("play tic tac toe", &cfg).unwrap();
        assert_eq!(xo_en.actions, vec![AgentAction::PlayXo]);
        let xo_ar2 = try_execute_command("العب اكس او", &cfg).unwrap();
        assert_eq!(xo_ar2.actions, vec![AgentAction::PlayXo]);
        let snake_ar = try_execute_command("العب أفعتان", &cfg).unwrap();
        assert_eq!(snake_ar.actions, vec![AgentAction::PlaySnake]);
        let snake_en = try_execute_command("play snake", &cfg).unwrap();
        assert_eq!(snake_en.actions, vec![AgentAction::PlaySnake]);
        let dama_ar = try_execute_command("العب ضاما", &cfg).unwrap();
        assert_eq!(dama_ar.actions, vec![AgentAction::PlayDama]);
        let dama_en = try_execute_command("play checkers", &cfg).unwrap();
        assert_eq!(dama_en.actions, vec![AgentAction::PlayDama]);
        let chess_ar = try_execute_command("العب شطرنج", &cfg).unwrap();
        assert_eq!(chess_ar.actions, vec![AgentAction::PlayChess]);
        let chess_en = try_execute_command("play chess", &cfg).unwrap();
        assert_eq!(chess_en.actions, vec![AgentAction::PlayChess]);
        let parchis_ar = try_execute_command("العب بارتشي", &cfg).unwrap();
        assert_eq!(parchis_ar.actions, vec![AgentAction::PlayParchis]);
        let parchis_en = try_execute_command("play parchis", &cfg).unwrap();
        assert_eq!(parchis_en.actions, vec![AgentAction::PlayParchis]);
        let mute_bot = try_execute_command("اكتم صوت الروبوت", &cfg).unwrap();
        assert_eq!(mute_bot.actions, vec![AgentAction::CompanionSounds(false)]);
        let unmute_bot = try_execute_command("unmute robot", &cfg).unwrap();
        assert_eq!(unmute_bot.actions, vec![AgentAction::CompanionSounds(true)]);
    }
}
