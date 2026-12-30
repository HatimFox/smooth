//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, DiskShows, Edge, Glass, Hide, Island, MotionSpeed, MotionStyle, Seat, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// Re-read the active keyboard layout after a shortcut or switch request.
    InputLang,
    /// Hide the temporary percentage inside Quick settings sliders.
    SliderHint,
    /// Pointer rested over an app, window preview, or desktop while dragging from another program.
    DragHover,
    /// Keep Start focused and the native taskbar hidden while a minimized game settles.
    GameWake,
    /// Low-frequency autonomous behaviour for the taskbar companion (stops when idle-asleep).
    CompanionPulse,
    /// Short finite animation step for companion blinks and gaze glides.
    CompanionAnim,
    /// Clears a transient companion reaction/sticker back to its resting mood.
    CompanionReset,
    /// Press-and-hold on the companion island lifts it directly into drag mode.
    CompanionHold,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub chat: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<StatsAsk>,
    pub clips: Sender<()>,
    pub loader: Loader,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Launched by Windows at sign-in (`--autostart`): wait patiently for Explorer, monitors, and DWM.
    pub autostart: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    pub game: bool,
    visible: bool,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    phone_watched: bool,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    /// Previous `HKL`, target window, and whether a `Win+Space` fallback is allowed.
    lang_pending: Option<(isize, isize, bool)>,
    /// One extra check after a shortcut whose commit lags slightly behind the key event.
    lang_recheck: bool,
    /// Spring-loaded target currently hovered during an external OLE drag, with its latest anchor rect.
    pub drag_target: Option<(crate::input::DragTarget, Rect)>,
    /// Focus-handoff guard while a full-screen game finishes minimizing for Start.
    game_wake: smooth_core::game::GameWake,
    /// Monotonic startup time for companion poke cooldowns.
    started: Instant,
    /// Last horizontal position and timestamp while dragging the companion island.
    companion_drag: Option<(f32, f32, Instant)>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        if !run.trial && !run.hands_off {
            crate::install::sync_autostart();
        }
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let attempts = if run.autostart { 10 } else { 3 };
        let gfx = retry_startup(attempts, Gfx::new)?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.avatar = util::user_picture().and_then(|p| os::image::load(p.to_str()?, 96).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        if st.cfg.companion.save_history {
            let loaded: Vec<smooth_core::ai_chat::ChatMessage> = store::load(&file("chat.json"));
            st.chat = smooth_core::ai_chat::saved_history(&loaded);
        }
        st.battery = power::battery();
        st.night_light = util::night_light();
        st.nearby_sharing = util::nearby_sharing();
        st.projection = util::projection();
        st.monitor_count = util::monitors().len().max(1);
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            light: power::brightness(link.post(Msg::Screens), link.post(Msg::PanelBrightness)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: 0,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            reached: vec![],
            revealed: None,
            game: false,
            visible: true,
            listening: None,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            bubble: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            phone_watched: false,
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            lang_pending: None,
            lang_recheck: false,
            drag_target: None,
            game_wake: Default::default(),
            started: Instant::now(),
            companion_drag: None,
            quit: false,
        };
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        a.look();
        a.windows();
        let build_attempts = if run.autostart { 8 } else { 3 };
        retry_startup(build_attempts, || a.build())?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::desktops::watch(a.link.post(Msg::Desktops));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.follow_phone();
        a.wallpaper();
        a.power();
        a.refresh_input_lang();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        if a.st.cfg.bar.order.contains(&Island::Companion) && a.st.cfg.companion.reactions {
            let reset_ms = a.st.companion.start_welcome(a.st.cfg.companion.stickers);
            a.dirty |= topic::COMPANION;
            a.after(Tick::CompanionAnim, 45);
            a.later(Tick::CompanionReset, reset_ms);
        }
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network);
        let stats = widget.is_some_and(|i| measured(&i)) || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if home && playing {
            self.after(Tick::Second, 1000);
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.volume_until, self.st.brightness_until, self.st.lang_until, self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until)];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let hints = [self.st.volume_hint, self.st.brightness_hint];
        if let Some(t) = hints.into_iter().flatten().min() {
            self.cancel(Tick::SliderHint);
            self.at(Tick::SliderHint, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let comp_on = bar && self.st.cfg.bar.order.contains(&Island::Companion);
        if comp_on {
            self.st.companion.late_night = self.is_late_night();
            if !self.st.companion.is_sleeping() && !self.waiting(Tick::CompanionPulse) {
                let delay = self.st.companion.next_interval_ms();
                self.after(Tick::CompanionPulse, delay);
            }
        } else {
            self.cancel(Tick::CompanionPulse);
            self.cancel(Tick::CompanionAnim);
            self.cancel(Tick::CompanionReset);
            self.cancel(Tick::CompanionHold);
            if self.st.companion.sticker.take().is_some() {
                self.dirty |= topic::COMPANION;
            }
        }
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.power();
                self.screen_time();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
                let disk_bar = bar && self.st.cfg.bar.order.contains(&Island::Disk);
                let ask = StatsAsk {
                    disks: widget == Some(Island::Disk) || disk_bar,
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity,
                    top: match widget {
                        Some(Island::Memory) => Some(true),
                        Some(Island::Cpu) => Some(false),
                        _ => None,
                    },
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                if self.st.volume_until.is_some_and(|t| t <= now) {
                    self.st.volume_until = None;
                }
                if self.st.brightness_until.is_some_and(|t| t <= now) {
                    self.st.brightness_until = None;
                }
                if self.st.lang_until.is_some_and(|t| t <= now) {
                    self.st.lang_until = None;
                }
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                self.refresh_input_lang();
                self.companion_wake_if_active();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::InputLang => {
                let changed = self.refresh_input_lang();
                if let Some((prev, target, fallback)) = self.lang_pending.take() {
                    if util::input_hkl(target) == prev && fallback && !self.run.hands_off && !self.is_own_window(wins::foreground()) && !keys::busy() {
                        keys::switch_input_language();
                        self.lang_recheck = true;
                        self.later(Tick::InputLang, 120);
                    }
                } else if !changed && std::mem::take(&mut self.lang_recheck) {
                    self.later(Tick::InputLang, 150);
                }
            }
            Tick::SliderHint => {
                let now = Instant::now();
                if self.st.volume_hint.is_some_and(|t| t <= now) {
                    self.st.volume_hint = None;
                }
                if self.st.brightness_hint.is_some_and(|t| t <= now) {
                    self.st.brightness_hint = None;
                }
                self.dirty |= topic::SOUND;
            }
            Tick::DragHover => self.drag_hover(),
            Tick::GameWake => self.settle_game_wake(),
            Tick::CompanionPulse => self.companion_pulse(),
            Tick::CompanionAnim => self.companion_anim(),
            Tick::CompanionReset => self.companion_reset(),
            Tick::CompanionHold => self.companion_hold(),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                self.refresh_input_lang();
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen — or a floating Companion chat window — stays open next to other apps.
                let stays_open = self.panel().is_some_and(in_the_middle) || (self.panel() == Some(&What::Companion) && self.st.cfg.companion.floating);
                if !on && !self.soft && here(&self.shown.panel) && !stays_open {
                    if self.panel() == Some(&What::Start) && self.game_wake.on_deactivate(Instant::now(), win::any_mouse_down()) == smooth_core::game::Deactivate::Refocus {
                        if !self.run.trial && self.st.cfg.general.replace_taskbar {
                            taskbar::cover();
                        }
                        if let Some(s) = self.screens.iter().find(|s| s.input == h) {
                            s.raise();
                        }
                        win::focus(h);
                        win::release_cursor();
                        return;
                    }
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_) | What::Companion)) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::InputLang => {
                self.refresh_input_lang();
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                } else {
                    smooth_core::i18n::set_typed(&util::typed_languages());
                }
                self.refresh_input_lang();
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
        self.refresh_input_lang();
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                self.dirty |= topic::PLAYERS;
            }
            Msg::Track(t) => {
                let prev_title = st.track.as_ref().map(|t| t.title.clone()).unwrap_or_default();
                let was_music = st.track.as_ref().is_some_and(Self::is_companion_music);
                let now_music = t.as_ref().is_some_and(Self::is_companion_music);
                let next_title = t.as_ref().map(|t| t.title.clone()).unwrap_or_default();
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                st.track = t;
                self.dirty |= topic::MEDIA;
                let started = !was_music && now_music;
                let next_song = was_music && now_music && !next_title.is_empty() && next_title != prev_title;
                if started || next_song {
                    self.companion_music_change(started);
                } else if was_music && !now_music && self.st.companion.mood == smooth_core::companion::Mood::Music {
                    self.st.companion.stop_dance();
                    self.companion_reset();
                }
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble(smooth_core::bubble::Kind::Volume);
                    }
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    let connected_target = n.networks.iter().find(|w| w.connected).map(|w| if w.profile.is_empty() { w.ssid.as_str() } else { w.profile.as_str() });
                    st.wifi_ui.on_network_change(connected_target);
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    if v.len() <= 1 {
                        st.displays = false;
                    }
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::PanelBrightness((monitor, level)) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.brightness_level = level;
                    if let Some(m) = monitor {
                        if let Some(s) = st.screens.iter_mut().find(|s| s.monitor == m) {
                            s.level = level;
                        }
                    } else if st.screens.len() == 1 {
                        st.screens[0].level = level;
                    }
                    if self.bubble.1.brightness(Instant::now()) {
                        self.instead_of_bubble(smooth_core::bubble::Kind::Brightness);
                    }
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Projection(projection, count) => {
                if (st.projection, st.monitor_count) != (projection, count) {
                    (st.projection, st.monitor_count) = (projection, count);
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Desktops(v) => {
                if st.desktops != v {
                    st.desktops = v;
                    self.dirty |= topic::DESKTOPS;
                    self.after(Tick::Windows, 80);
                }
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                self.refresh_input_lang();
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if let Some(kind) = self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble(kind);
                    if kind == smooth_core::bubble::Kind::Brightness && keys::VOLUME.load(Relaxed) {
                        let _ = self.to.light.send(power::Cmd::CheckPanel);
                    }
                } else if keys::VOLUME.load(Relaxed) {
                    let _ = self.to.light.send(power::Cmd::CheckPanel);
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Phone(p, pictures) => {
                st.phone = p;
                st.phone_pictures = pictures.into_iter().map(|p| p.map(|p| Bitmap::new(p.w, p.h, p.bgra))).collect();
                self.dirty |= topic::PHONE;
            }
            Msg::Parcel(h, parcel) => self.share(h, parcel),
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    let prev_kind = st.weather.as_ref().map(smooth_core::companion::classify_weather);
                    let next_kind = smooth_core::companion::classify_weather(&w);
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                    if smooth_core::companion::should_react_weather_change(prev_kind, next_kind) {
                        self.companion_weather_react();
                    }
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    // A new account's lower usage is not a reset of the previous plan.
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::ExportSettings(path) => self.export_settings_to(&path),
            Msg::ImportSettings(path) => self.import_settings_from(&path),
            Msg::Picked(p) => self.picked(p),
            Msg::OcrText(Some(text)) => {
                if text.is_empty() {
                    self.say(tr("Copy text"), tr("No text found"));
                } else if self.copy(&text) {
                    let preview = text.lines().next().unwrap_or(&text);
                    self.say(tr("Copied"), preview);
                    self.companion_react(smooth_core::companion::Mood::Happy, Some(smooth_core::companion::Sticker::Idea), 2400);
                }
            }
            Msg::OcrText(None) => {}
            Msg::AiChunk(turn, delta) => {
                if turn != self.st.chat_turn || delta.is_empty() {
                    return;
                }
                if self.st.chat_streaming {
                    if let Some(last) = self.st.chat.last_mut().filter(|m| m.role == smooth_core::ai_chat::ChatRole::Assistant && !m.error) {
                        last.text.push_str(&delta);
                    }
                } else {
                    self.st.chat_streaming = true;
                    self.st.chat.push(smooth_core::ai_chat::ChatMessage::assistant(delta));
                }
                self.st.companion.on_stream_chunk();
                self.reveal = true;
                self.dirty |= topic::COMPANION | topic::VIEW;
                if !self.waiting(Tick::CompanionAnim) {
                    self.after(Tick::CompanionAnim, 45);
                }
            }
            Msg::AiDone(turn, res) => {
                if turn != self.st.chat_turn {
                    return;
                }
                self.st.chat_busy = false;
                self.st.chat_streaming = false;
                let ok = match res {
                    Ok(()) => {
                        if let Some(last) = self.st.chat.last_mut().filter(|m| m.role == smooth_core::ai_chat::ChatRole::Assistant && !m.error) {
                            last.text = last.text.trim().to_string();
                        }
                        true
                    }
                    Err(err) => {
                        self.st.chat.push(smooth_core::ai_chat::ChatMessage::err(err));
                        false
                    }
                };
                if self.st.cfg.companion.save_history {
                    self.unsaved.chat = true;
                    self.after(Tick::Save, 500);
                }
                let reset_ms = self.st.companion.finish_thinking(ok, self.st.cfg.companion.stickers);
                self.reveal = true;
                self.dirty |= topic::COMPANION | topic::VIEW;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Msg::OllamaModels(models) => {
                if models != self.st.ollama_models {
                    self.st.ollama_models = models;
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::AgentStats { prompt, stats, top_cpu, top_mem } => {
                self.st.chat_busy = false;
                self.st.stats = stats;
                self.st.top = top_cpu.clone();
                let ctx = self.build_agent_context(&top_cpu, &top_mem);
                let reply = smooth_core::agent::answer_offline(&prompt, &self.st.cfg, &ctx);
                self.companion_apply_agent(reply);
            }
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && !util::win11())
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        self.st.monitor_count = util::monitors().len().max(1);
        self.st.projection = util::projection();
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
            }
            return;
        }
        self.start_over();
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.grab = crate::input::Grab::None;
        self.cancel(Tick::CompanionHold);
        self.companion_drag = None;
        self.st.companion.dragging = false;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Something other than our own controls changed the volume or laptop brightness, and Windows is about to show its bubble.
    fn instead_of_bubble(&mut self, kind: smooth_core::bubble::Kind) {
        if keys::VOLUME.load(Relaxed) {
            wins::hide_bubble(self.bubble.0);
            match kind {
                smooth_core::bubble::Kind::Volume => self.volume_shown(),
                smooth_core::bubble::Kind::Brightness => self.brightness_shown(self.st.brightness_level),
            }
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        let media = !self.run.trial && g.media_keys;
        keys::VOLUME.store(media, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        let companion = self.st.cfg.bar.order.contains(&Island::Companion);
        keys::COMPANION.store(on && g.win_key && companion, Relaxed);
        let companion_hud = !self.run.trial && companion;
        keys::COMPANION_HUD.store(companion_hud, Relaxed);
        if win_only || alt_tab || media || companion_hud || on && (g.win_key || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        self.sync_hide_toasts();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    fn sync_hide_toasts(&self) {
        let hide = !self.run.trial && !self.game && self.st.cfg.alerts.hide_windows_banners && self.st.cfg.reads_notifications() && !self.st.notes_denied;
        wins::HIDE_TOASTS.store(hide, Relaxed);
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered, Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    fn is_known_game(&self, h: isize) -> bool {
        let exe = self.st.wins.iter().find(|w| w.hwnd == h).map(|w| w.exe.to_lowercase()).unwrap_or_default();
        exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe)
    }

    fn settle_game_wake(&mut self) {
        let now = Instant::now();
        if self.panel() != Some(&What::Start) || !self.game_wake.active(now) {
            self.game_wake.clear();
            return;
        }
        if !self.run.trial && self.st.cfg.general.replace_taskbar {
            taskbar::cover();
        }
        let game = self.game_wake.game();
        if game != 0 && wins::exists(game) && !wins::is_minimized(game) && wins::fullscreen(game).is_some() {
            wins::minimize(game);
        }
        if let Some(h) = self.shown.panel.as_ref().and_then(|p| self.screen(p.monitor)).map(|s| s.input) {
            if let Some(s) = self.screens.iter().find(|s| s.input == h) {
                s.raise();
            }
            if wins::foreground() != h && !win::any_mouse_down() {
                win::focus(h);
                win::release_cursor();
            }
        }
        if let Some(ms) = self.game_wake.next_check(now) {
            self.later(Tick::GameWake, ms);
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && (wins::fullscreen(front).is_some() && self.is_known_game(front) || wins::game_running());
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let waking_panel = self.panel() == Some(&What::Start) && self.game_wake.active(Instant::now());
        keys::DEAF.store(front_is_game && front != 0 && wins::elevated(wins::pid(util::hwnd(front))), Relaxed);
        let game = smooth_core::game::step_aside(smooth_core::game::GameState {
            enabled: self.st.cfg.games.step_aside,
            was_game: self.game,
            covered: !covered.is_empty(),
            front_is_game,
            front_is_shell_overlay,
            waking_panel,
        });
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                self.take_keys();
                self.sync_hide_toasts();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let near = !covered.contains(&m) && self.screens.iter().any(|s| s.m.id == m && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let floating_chat = self.st.cfg.companion.floating && self.shown.panel.as_ref().is_some_and(|p| p.monitor == id && p.what == What::Companion);
            let floating_comp = self.st.cfg.companion.floating && self.st.cfg.bar.order.contains(&Island::Companion) && (self.st.main == 0 || id == self.st.main);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot && !floating_chat || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id) || floating_chat || (floating_comp && !self.game),
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if (floating_comp || floating_chat) && !self.game && full {
                self.screens[n].raise();
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now)
            || st.brightness_until.is_some_and(|t| t > now)
            || st.lang_until.is_some_and(|t| t > now)
            || !full && (shot || st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) => Island::Status,
            What::Companion => Island::Companion,
            What::Start if self.st.cfg.bar.floating_panels => Island::Apps,
            What::Windows(_) | What::Desktops => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !self.st.cfg.bar.floating_panels || crate::overlay::panel_owner(&what).is_none() {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        let front = wins::foreground();
        let own_or_shell = front == 0 || self.is_own_window(front) || wins::shell_overlay(front) || wins::is_shell(wins::pid(util::hwnd(front)));
        let minimize_game = !self.run.hands_off
            && what == What::Start
            && smooth_core::game::should_minimize_on_start(self.game, wins::fullscreen(front).is_some(), self.is_known_game(front), wins::game_running(), win::cursor_confined(), own_or_shell);
        if minimize_game {
            self.before = front;
            self.covered.clear();
            self.game_wake.start(front, Instant::now());
            if self.game {
                self.game = false;
                self.take_keys();
                self.reserve();
                for s in &self.screens {
                    s.vanish(false);
                }
            }
            wins::minimize(front);
            win::release_cursor();
            if !self.run.trial && self.st.cfg.general.replace_taskbar {
                taskbar::cover();
                self.later(Tick::Cover, 250);
            }
            self.later(Tick::GameWake, 120);
            self.after(Tick::Windows, 150);
        } else if self.game && matches!(what, What::Start | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if what != What::Companion {
            self.set_hud_type_mode(false);
        }
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        // A game can keep recentering the pointer until it loses foreground focus.
        // A floating companion chat window opens non-activating (`WS_EX_NOACTIVATE`) so it never steals focus
        // from active games, browsers, or editors until the user clicks its text box to type.
        let non_activating = what == What::Companion && self.st.cfg.companion.floating;
        let switcher = what == What::Switcher;
        if non_activating {
            if let Some(s) = self.screen(monitor) {
                s.raise();
            }
        } else if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(front).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if front != h {
                    if !minimize_game && !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if (switcher || what == What::Start) && (wins::foreground() == h || minimize_game || win::cursor_confined()) {
                    win::release_cursor();
                    if switcher {
                        self.switch_cursor = Some(self.pointer());
                    }
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        self.st.displays = false;
        self.st.volume_hint = None;
        self.st.brightness_hint = None;
        let watch = matches!(w, What::Quick(Quick::Sound));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                        self.st.night_light = util::night_light();
                        self.st.nearby_sharing = util::nearby_sharing();
                        self.st.projection = util::projection();
                        self.st.monitor_count = util::monitors().len().max(1);
                        self.refresh_input_lang();
                    }
                    Quick::Project => {
                        self.st.projection = util::projection();
                        self.st.monitor_count = util::monitors().len().max(1);
                    }
                    _ => {}
                }
            }
            What::Desktops => {
                self.st.desktops = os::desktops::list();
                self.dirty |= topic::DESKTOPS;
            }
            What::Companion => {
                if !self.st.cfg.companion.floating {
                    self.set_field(Some(Field::Companion));
                }
                self.reveal = true;
                if self.st.cfg.companion.provider == smooth_core::config::CompanionProvider::Ollama && self.st.ollama_models.is_empty() {
                    jobs::ollama_models(&self.link, &self.st.cfg.companion);
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Phone) if !self.st.phone.features.is_empty() || !self.st.phone.setup.is_empty() => os::phone::refresh(),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                for (f, t) in [
                    (Field::Name, &c.general.name),
                    (Field::Font, &c.look.font),
                    (Field::Github, &c.feeds.github),
                    (Field::CompanionModel, &c.companion.model),
                    (Field::CompanionEndpoint, &c.companion.endpoint),
                    (Field::CompanionApiKey, &c.companion.api_key),
                    (Field::CompanionSystemPrompt, &c.companion.system_prompt),
                ] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
                if c.companion.provider == smooth_core::config::CompanionProvider::Ollama {
                    jobs::ollama_models(&self.link, &c.companion);
                }
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.game_wake.clear();
        self.cancel(Tick::GameWake);
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        self.set_hud_type_mode(false);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
        if self.game {
            if let Some(screen) = self.screen(p.monitor) {
                screen.vanish(true);
            }
        }
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ui.clear();
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Denied => {
                self.st.notes_denied = true;
                self.sync_hide_toasts();
            }
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.sync_hide_toasts();
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
            self.companion_notify();
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Smooth is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Smooth {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Smooth {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        self.companion_timer_done(t.focus);
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            if was.look.bar_style != now.look.bar_style {
                self.reserve();
                self.look_around();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        if was.alerts.hide_windows_banners != now.alerts.hide_windows_banners || was.reads_notifications() != now.reads_notifications() {
            self.sync_hide_toasts();
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if was.companion.provider != now.companion.provider && now.companion.provider == smooth_core::config::CompanionProvider::Ollama {
            jobs::ollama_models(&self.link, &now.companion);
        }
        if was.companion.save_history != now.companion.save_history {
            self.unsaved.chat = true;
            self.after(Tick::Save, 200);
        }
        if was.bar.order.contains(&Island::Companion) != now.bar.order.contains(&Island::Companion) {
            self.take_keys();
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.bar.order != now.bar.order {
            self.follow_phone();
        }
        if was.companion.floating != now.companion.floating || was.companion.click_through != now.companion.click_through {
            if was.companion.click_through && !now.companion.click_through {
                self.set_hud_type_mode(false);
            }
            self.look_around();
        }
        if was.companion.hide_from_capture != now.companion.hide_from_capture {
            for s in &self.screens {
                s.set_capture_excluded(now.companion.hide_from_capture);
            }
        }
        if (was.bar.order != now.bar.order || was.bar.disk != now.bar.disk) && now.bar.order.contains(&Island::Disk) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    fn export_settings_to(&mut self, path: &str) {
        match self.st.cfg.save(std::path::Path::new(path)) {
            Ok(()) => {
                let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(path);
                self.say(tr("Settings exported"), name);
            }
            Err(_) => self.say(tr("Export settings"), tr("That did not work")),
        }
    }

    fn import_settings_from(&mut self, path: &str) {
        const MAX_SETTINGS_BYTES: u64 = 512 * 1024;
        let ok_size = std::fs::metadata(path).is_ok_and(|m| m.len() > 0 && m.len() <= MAX_SETTINGS_BYTES);
        let raw = if ok_size { std::fs::read_to_string(path).ok() } else { None };
        let Some(imported) = raw.and_then(|s| Config::import(&s)) else {
            return self.say(tr("Import settings"), tr("Invalid settings file"));
        };
        let copy = imported.clone();
        self.set(move |c| *c = imported);
        for (f, t) in [
            (Field::Name, &copy.general.name),
            (Field::Font, &copy.look.font),
            (Field::Github, &copy.feeds.github),
            (Field::CompanionModel, &copy.companion.model),
            (Field::CompanionEndpoint, &copy.companion.endpoint),
            (Field::CompanionApiKey, &copy.companion.api_key),
            (Field::CompanionSystemPrompt, &copy.companion.system_prompt),
        ] {
            self.st.drafts.insert(f, TextBox::new(t));
        }
        let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(path);
        self.say(tr("Settings imported"), name);
    }

    /// Starts following the phone once its island is on the bar.
    fn follow_phone(&mut self) {
        if !self.phone_watched && self.st.cfg.bar.order.contains(&Island::Phone) {
            self.phone_watched = true;
            jobs::phone(&self.link);
        }
    }

    /// Opens the share window of Windows with the dropped files, or tells when they could not be read.
    fn share(&mut self, h: isize, parcel: Option<os::share::Parcel>) {
        if !self.screens.iter().any(|s| s.input == h) {
            return;
        }
        let Some(parcel) = parcel else {
            return self.say(tr("Phone"), tr("These files could not be sent"));
        };
        if !self.run.hands_off {
            win::focus(h);
        }
        if os::share::show(h, tr("Send files"), parcel).is_err() {
            self.say(tr("Phone"), tr("These files could not be sent"));
        }
    }

    fn is_companion_music(t: &os::media::Track) -> bool {
        t.playing && smooth_core::companion::is_music_track(&t.app, &t.title, &t.artist, t.duration, t.can_next || t.can_prev)
    }

    fn is_late_night(&self) -> bool {
        let hour = smooth_core::date::minutes(self.st.now) / 60;
        !(6..23).contains(&hour)
    }

    fn companion_baseline(&self) -> smooth_core::companion::Mood {
        let playing = self.st.track.as_ref().is_some_and(Self::is_companion_music);
        let focus = self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none());
        smooth_core::companion::Companion::baseline_mood(playing, focus, self.is_late_night(), self.st.cfg.companion.reactions)
    }

    fn installed_app_choices(&self) -> Vec<smooth_core::agent::AppChoice> {
        self.st
            .apps
            .iter()
            .map(|a| {
                let detail = if a.id.starts_with("steam:") {
                    "Steam".into()
                } else if !a.target.is_empty() {
                    let p = std::path::Path::new(&a.target);
                    p.parent().and_then(|d| d.file_name()).or_else(|| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
                } else if a.id.contains('!') {
                    "Store".into()
                } else {
                    String::new()
                };
                smooth_core::agent::AppChoice { id: a.id.clone(), name: a.name.clone(), detail, op: smooth_core::agent::AppChoiceOp::Launch }
            })
            .collect()
    }

    fn running_app_choices(&self) -> Vec<smooth_core::agent::AppChoice> {
        use smooth_core::agent::{AppChoice, AppChoiceOp};
        let mut out: Vec<AppChoice> =
            self.st.tasks.iter().filter(|t| !t.windows.is_empty()).map(|t| AppChoice { id: t.id.clone(), name: self.st.app_name(&t.id), detail: String::new(), op: AppChoiceOp::Close }).collect();
        let open_pids: std::collections::HashSet<u32> = self.st.wins.iter().map(|w| w.pid).collect();
        let mut seen_tray_pids = std::collections::HashSet::new();
        for icon in &self.st.tray {
            if !icon.available() {
                continue;
            }
            let pid = os::tray::owner_pid(icon);
            if pid == 0 || open_pids.contains(&pid) || !seen_tray_pids.insert(pid) {
                continue;
            }
            let name = icon.tip.lines().next().unwrap_or("").trim();
            if !name.is_empty() {
                out.push(AppChoice { id: format!("pid:{pid}"), name: name.to_string(), detail: "Tray".into(), op: AppChoiceOp::EndTask });
            }
        }
        out
    }

    fn companion_close_app(&self, id: &str) {
        for w in &self.st.wins {
            if self.st.owner.get(&w.hwnd).is_some_and(|o| o == id) {
                wins::close(w.hwnd);
            }
        }
    }

    fn companion_end_task(&mut self, id: &str) {
        if let Some(pid) = id.strip_prefix("pid:").and_then(|s| s.parse::<u32>().ok()) {
            if !wins::end_task(pid) {
                self.say(tr("Windows did not allow it"), "");
            }
            return;
        }
        let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.pid).collect();
        pids.sort_unstable();
        pids.dedup();
        let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
        if failed > 0 {
            self.say(tr("Windows did not allow it"), &self.st.app_name(id));
        }
    }

    fn build_agent_context(&self, top_cpu: &[os::stats::Process], top_mem: &[os::stats::Process]) -> smooth_core::agent::AgentContext {
        let day = self.st.today();
        let user_name = smooth_core::controls::display_name(&self.st.cfg.general.name, &self.st.user).to_string();
        let weather = self.st.weather.as_ref().map(|w| {
            let today_range = w.days.first().map(|(_, lo, hi, _)| format!("{} – {}", crate::views::bar::degrees(&self.st, *lo), crate::views::bar::degrees(&self.st, *hi))).unwrap_or_default();
            let tomorrow = w
                .days
                .get(1)
                .map(|(_, lo, hi, sky)| format!("{} – {} · {}", crate::views::bar::degrees(&self.st, *lo), crate::views::bar::degrees(&self.st, *hi), crate::views::widgets::sky_name(*sky)))
                .unwrap_or_default();
            smooth_core::agent::WeatherSnapshot {
                city: self.st.cfg.weather.town.as_ref().map(|t| t.name.clone()).unwrap_or_default(),
                temp: crate::views::bar::degrees(&self.st, w.temp),
                feels: crate::views::bar::degrees(&self.st, w.feels),
                sky: crate::views::widgets::sky_name(w.sky).into(),
                wind: format!("{:.0} {}", w.wind, tr("km/h")),
                humidity: w.humidity.round().clamp(0.0, 100.0) as u8,
                today_range,
                tomorrow,
            }
        });
        let now_playing =
            self.st.track.as_ref().filter(|t| t.playing && !t.title.trim().is_empty()).map(|t| if t.artist.trim().is_empty() { t.title.clone() } else { format!("{} — {}", t.title, t.artist) });
        let disks = self
            .st
            .stats
            .disks
            .iter()
            .map(|d| smooth_core::agent::DiskSnapshot {
                letter: d.letter,
                label: d.label.clone(),
                free_gb: d.free as f32 / (1024.0 * 1024.0 * 1024.0),
                total_gb: d.total as f32 / (1024.0 * 1024.0 * 1024.0),
                busy_pct: (d.busy * 100.0).round().clamp(0.0, 100.0) as u8,
            })
            .collect();
        let proc_name = |exe: &str| std::path::Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| exe.to_string());
        let self_exe = std::env::current_exe().ok().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
        let is_self = |exe: &str| {
            let low = exe.to_lowercase();
            (!self_exe.is_empty() && low == self_exe) || proc_name(exe).eq_ignore_ascii_case("smooth")
        };
        // Exclude Smooth itself (observer effect from sampling & repainting).
        let top_cpu_list = top_cpu.iter().filter(|p| !is_self(&p.exe) && p.cpu >= 0.005).take(3).map(|p| (proc_name(&p.exe), (p.cpu * 100.0).round().clamp(1.0, 100.0) as u8)).collect();
        let top_mem_list = top_mem.iter().filter(|p| !is_self(&p.exe) && p.memory > 0).take(3).map(|p| (proc_name(&p.exe), p.memory as f32 / (1024.0 * 1024.0))).collect();
        let audio_device = self.st.sound.devices.iter().find(|d| d.id == self.st.sound.device).map(|d| d.name.clone()).unwrap_or_default();
        let brightness_pct = smooth_core::controls::average_brightness(&self.st.screens.iter().map(|s| s.level).collect::<Vec<_>>()).map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u8);
        let timer = self.st.timer.as_ref().map(|t| (t.focus, smooth_core::i18n::exact(t.left().as_secs() as i64), t.paused.is_some()));
        let pending_todos = self.st.todos.iter().filter(|t| !t.done).map(|t| t.text.clone()).collect();
        let notifications = self.st.notes.iter().take(6).map(|n| (n.app.clone(), n.title.clone())).collect();
        let last_clip = self.st.stash.items.iter().find_map(|i| match &i.kind {
            StashKind::Text(s) if !s.trim().is_empty() => {
                let single = s.trim().replace(['\r', '\n'], " ");
                let mut clipped: String = single.chars().take(64).collect();
                if single.chars().count() > 64 {
                    clipped.push('…');
                }
                Some(clipped)
            }
            _ => None,
        });
        let desktops = self.st.desktops.iter().enumerate().map(|(i, d)| if d.name.trim().is_empty() { format!("Desktop {}", i + 1) } else { d.name.clone() }).collect();
        let active_desktop = self.st.desktops.iter().position(|d| d.active).unwrap_or(0);
        let utc_now = util::now();
        let ai_limits = self
            .st
            .accounts
            .iter()
            .filter_map(|p| {
                let w = p.main(self.st.cfg.ai.number, utc_now)?;
                let left = (100.0 - w.used).round().clamp(0.0, 100.0) as u8;
                Some(format!("{}: {left}% left", p.name))
            })
            .collect();
        let total_screen = self.st.screen.total(day);
        let screen_time_today = if total_screen > 0 { smooth_core::i18n::span(total_screen) } else { String::new() };
        let screen_time_top = self.st.screen.top(day, 3).into_iter().map(|(id, secs)| (self.st.app_name(&id), smooth_core::i18n::span(secs))).collect();
        let events_today = self.st.agenda(day).into_iter().take(5).map(|(start, _, title, _, _)| format!("{} · {title}", self.st.clock(smooth_core::date::minutes(start)))).collect();
        let input_langs = self.st.input_langs.iter().map(|l| l.code.clone()).filter(|c| !c.is_empty()).collect();
        let open_apps = self.st.tasks.iter().filter(|t| !t.windows.is_empty()).map(|t| self.st.app_name(&t.id)).collect();

        smooth_core::agent::AgentContext {
            user_name,
            time: self.st.clock(smooth_core::date::minutes(self.st.now)),
            date: smooth_core::i18n::long_date(day),
            weather,
            battery: self.st.battery.map(|b| (b.percent, b.charging)),
            cpu_pct: (self.st.stats.cpu * 100.0).round().clamp(0.0, 100.0) as u8,
            mem_used_gb: self.st.stats.mem_used as f32 / (1024.0 * 1024.0 * 1024.0),
            mem_total_gb: self.st.stats.mem_total as f32 / (1024.0 * 1024.0 * 1024.0),
            disks,
            net_down_bps: self.st.stats.down,
            net_up_bps: self.st.stats.up,
            top_cpu: top_cpu_list,
            top_mem: top_mem_list,
            net_online: self.st.net.online,
            net_name: self.st.net.name.clone(),
            net_wireless: self.st.net.wireless,
            bluetooth: self.st.net.bluetooth,
            volume_pct: (self.st.sound.volume * 100.0).round().clamp(0.0, 100.0) as u8,
            muted: self.st.sound.muted,
            audio_device,
            brightness_pct,
            monitor_count: self.st.monitor_count.max(1),
            night_light: self.st.night_light,
            quiet: self.st.cfg.alerts.do_not_disturb,
            now_playing,
            timer,
            pending_todos,
            notifications,
            clipboard_count: self.st.stash.items.len(),
            last_clip,
            desktops,
            active_desktop,
            ai_limits,
            screen_time_today,
            screen_time_top,
            events_today,
            input_lang: self.st.input_lang.code.clone(),
            input_langs,
            open_apps,
            apps: self.installed_app_choices(),
            running_apps: self.running_app_choices(),
            pending_choices: self.st.pending_app_choices.clone(),
            memory: self.st.agent_memory.clone(),
            turn: self.st.chat.len() / 2,
        }
    }

    pub fn companion_pick_app(&mut self, choice: smooth_core::agent::AppChoice) {
        use smooth_core::agent::{AppChoiceOp, LastIntent};
        self.st.pending_app_choices.clear();
        for m in &mut self.st.chat {
            m.choices.clear();
        }
        let ar = self.st.agent_memory.last_ar || self.st.chat.last().is_some_and(|m| smooth_core::ai_chat::is_rtl(&m.text));
        self.st.agent_memory = smooth_core::agent::AgentMemory {
            last_intent: Some(match choice.op {
                AppChoiceOp::Launch => LastIntent::LaunchApp,
                AppChoiceOp::Close | AppChoiceOp::EndTask => LastIntent::CloseApp,
            }),
            last_app: Some(choice.clone()),
            last_ar: ar,
            ..Default::default()
        };
        let msg = match choice.op {
            AppChoiceOp::Launch => {
                if ar {
                    format!("جاري فتح {}…", choice.name)
                } else {
                    format!("Opening {}…", choice.name)
                }
            }
            AppChoiceOp::Close => {
                if ar {
                    format!("تم إغلاق {}.", choice.name)
                } else {
                    format!("Closed {}.", choice.name)
                }
            }
            AppChoiceOp::EndTask => {
                if ar {
                    format!("تم إنهاء {}.", choice.name)
                } else {
                    format!("Ended {}.", choice.name)
                }
            }
        };
        self.st.chat.push(smooth_core::ai_chat::ChatMessage::assistant(msg));
        if self.st.cfg.companion.save_history {
            self.unsaved.chat = true;
            self.after(Tick::Save, 500);
        }
        self.dirty |= topic::VIEW;
        match choice.op {
            AppChoiceOp::Launch => self.launch(choice.id, false),
            AppChoiceOp::Close => self.companion_close_app(&choice.id),
            AppChoiceOp::EndTask => self.companion_end_task(&choice.id),
        }
    }

    pub fn companion_send(&mut self, prompt: String) {
        let text = prompt.trim().to_string();
        if text.is_empty() || self.st.chat_busy {
            return;
        }
        self.st.chat.push(smooth_core::ai_chat::ChatMessage::user(text.clone()));
        let user_name = smooth_core::controls::display_name(&self.st.cfg.general.name, &self.st.user).to_string();

        // 1. Follow-up selection when the previous turn asked which matching app to launch/close.
        if !self.st.pending_app_choices.is_empty() {
            if let Some(reply) = smooth_core::agent::resolve_pending_app_choice_with_lang(&text, &self.st.pending_app_choices, self.st.agent_memory.last_ar) {
                self.companion_apply_agent(reply);
                return;
            }
            self.st.pending_app_choices.clear();
        }

        // 2. Direct Smooth Agent commands always execute instantly offline (<1ms, 0% CPU) regardless of provider.
        if let Some(reply) = smooth_core::agent::try_execute_command(&text, &self.st.cfg) {
            self.companion_apply_agent(reply);
            return;
        }

        // 3. Direct app launch, close, & contextual app follow-ups ("افتح descord" -> "discord", "أغلقه", "و Chrome") work under every provider.
        let installed = self.installed_app_choices();
        if let Some(reply) = smooth_core::agent::try_launch_app(&text, &installed) {
            self.companion_apply_agent(reply);
            return;
        }
        let running = self.running_app_choices();
        if let Some(reply) = smooth_core::agent::try_close_app(&text, &running) {
            self.companion_apply_agent(reply);
            return;
        }
        if let Some(reply) = smooth_core::agent::try_app_followup(&text, &installed, &running, &self.st.agent_memory) {
            self.companion_apply_agent(reply);
            return;
        }

        if self.st.cfg.companion.provider == smooth_core::config::CompanionProvider::BuiltIn {
            // Take a one-shot live reading only when the user asks about PC resources (or follows up on them) so idle CPU stays 0%.
            if smooth_core::agent::needs_live_stats_with_memory(&text, &self.st.agent_memory) {
                self.st.chat_busy = true;
                self.st.chat_streaming = false;
                self.cancel(Tick::CompanionReset);
                self.st.companion.start_thinking(self.st.cfg.companion.stickers);
                jobs::agent_stats(&self.link, text);
                self.reveal = true;
                self.dirty |= topic::COMPANION | topic::VIEW;
                self.after(Tick::CompanionAnim, 45);
                return;
            }
            let ctx = self.build_agent_context(&self.st.top, &[]);
            let reply = smooth_core::agent::answer_offline(&text, &self.st.cfg, &ctx);
            self.companion_apply_agent(reply);
            return;
        }

        match smooth_core::ai_chat::build_request(&self.st.cfg.companion, &self.st.chat, &user_name) {
            Ok(req) => {
                self.st.chat_busy = true;
                self.st.chat_streaming = false;
                if self.st.cfg.companion.save_history {
                    self.unsaved.chat = true;
                    self.after(Tick::Save, 500);
                }
                self.cancel(Tick::CompanionReset);
                self.st.companion.start_thinking(self.st.cfg.companion.stickers);
                self.st.chat_turn = jobs::ai_ask(&self.link, self.st.cfg.companion.clone(), req);
                self.reveal = true;
                self.dirty |= topic::COMPANION | topic::VIEW;
                self.after(Tick::CompanionAnim, 45);
            }
            Err(key) => {
                self.st.chat.push(smooth_core::ai_chat::ChatMessage::err(tr(key)));
                let reset_ms = self.st.companion.finish_thinking(false, self.st.cfg.companion.stickers);
                self.reveal = true;
                self.dirty |= topic::COMPANION | topic::VIEW;
                self.later(Tick::CompanionReset, reset_ms);
            }
        }
    }

    fn companion_apply_agent(&mut self, reply: smooth_core::agent::AgentReply) {
        use smooth_core::agent::{AgentAction, TrayIconKind};
        if reply.undoable {
            self.st.agent_undo = Some(self.st.cfg.clone());
            for m in &mut self.st.chat {
                m.undoable = false;
            }
        }
        // Replace any stale app picker buttons with the latest reply's choices (if any).
        for m in &mut self.st.chat {
            m.choices.clear();
        }
        self.st.pending_app_choices = reply.choices.clone();

        let at = crate::acts::At { monitor: self.st.main, slot: Slot::Pop, from: Rect::default(), x: 0.0, y: 0.0 };
        let did_action = !reply.actions.is_empty();
        let did_focus = reply.actions.iter().any(|a| matches!(a, AgentAction::FocusTimer(_)));
        let mut cleared = false;
        let mut launch_app: Option<String> = None;
        let mut open_url: Option<String> = None;
        for act in reply.actions {
            match act {
                AgentAction::BarEdge(edge) => self.set(move |c| c.bar.edge = edge),
                AgentAction::BarStyle(style) => self.set(move |c| c.look.bar_style = style),
                AgentAction::BarHide(hide) => self.set(move |c| c.bar.hide = hide),
                AgentAction::BarIconSize(px) => self.set(move |c| c.bar.icon_size = px),
                AgentAction::BarFloatingPanels(on) => self.set(move |c| c.bar.floating_panels = on),
                AgentAction::BarAllScreens(on) => self.set(move |c| c.bar.all_screens = on),
                AgentAction::BarIsland { island, show } => self.set(move |c| {
                    if show {
                        c.bar.add_island(island);
                    } else if !island.fixed() {
                        c.bar.order.retain(|i| *i != island);
                    }
                }),
                AgentAction::BarTrayIcon { kind, show } => self.set(move |c| match kind {
                    TrayIconKind::Emoji => c.bar.emoji_icon = show,
                    TrayIconKind::PenMenu => c.bar.pen_icon = show,
                    TrayIconKind::TouchKeyboard => c.bar.touch_keyboard_icon = show,
                }),
                AgentAction::ResetQuickTiles => self.set(|c| c.bar.reset_quick_tiles()),
                AgentAction::ResetQuickShortcuts => self.set(|c| c.bar.reset_quick_shortcuts()),
                AgentAction::Theme(theme) => self.set(move |c| c.look.theme = theme),
                AgentAction::Accent(accent) => self.set(move |c| c.look.accent = accent),
                AgentAction::Quiet(on) => self.set(move |c| c.alerts.do_not_disturb = on),
                AgentAction::NightLight => self.act(Act::NightLight, at),
                AgentAction::FocusTimer(mins) => {
                    self.timer(mins * 60, true);
                }
                AgentAction::CountdownTimer(mins) => self.timer(mins * 60, false),
                AgentAction::StopTimer => self.act(Act::TimerStop, at),
                AgentAction::AddTodo(task) => {
                    let day = self.st.today();
                    self.st.todos.push(smooth_core::store::Todo { text: task, done: false, day });
                    self.todos_changed();
                }
                AgentAction::Volume(pct) => {
                    let v = (pct as f32 / 100.0).clamp(0.0, 1.0);
                    self.st.sound.volume = v;
                    if v > 0.0 && self.st.sound.muted {
                        self.st.sound.muted = false;
                        let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                    }
                    let _ = self.to.audio.send(audio::Cmd::Volume(v));
                    self.dirty |= topic::SOUND;
                }
                AgentAction::Mute(mute) => {
                    if self.st.sound.muted != mute {
                        self.st.sound.muted = mute;
                        let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                        self.dirty |= topic::SOUND;
                    }
                }
                AgentAction::Brightness(pct) => {
                    let v = (pct as f32 / 100.0).clamp(0.0, 1.0);
                    for s in &mut self.st.screens {
                        s.level = v;
                    }
                    let _ = self.to.light.send(power::Cmd::SetAll(v));
                    self.dirty |= topic::SOUND;
                }
                AgentAction::NewDesktop => self.act(Act::DesktopNew, at),
                AgentAction::SwitchDesktop(next) => {
                    util::thread("desktop-step", move || {
                        os::keys::desktop_step(next);
                    });
                }
                AgentAction::OpenEmoji => self.act(Act::OpenEmoji, at),
                AgentAction::OpenPenMenu => self.act(Act::OpenPenMenu, at),
                AgentAction::ToggleTouchKeyboard => self.act(Act::ToggleTouchKeyboard, at),
                AgentAction::OpenPage(page) => self.companion_open_page(page),
                AgentAction::LaunchApp(id) => launch_app = Some(id),
                AgentAction::CloseApp(id) => self.companion_close_app(&id),
                AgentAction::EndTask(id) => self.companion_end_task(&id),
                AgentAction::OpenUrl(url) => open_url = Some(url),
                AgentAction::CompanionStyle(style) => self.set(move |c| c.companion.style = style),
                AgentAction::CompanionStickers(on) => self.set(move |c| c.companion.stickers = on),
                AgentAction::CompanionFollowMouse(on) => self.set(move |c| c.companion.follow_mouse = on),
                AgentAction::CompanionFloating(on) => self.set(move |c| {
                    c.companion.floating = on;
                    if !on {
                        c.companion.panel_x = None;
                        c.companion.panel_y = None;
                    }
                }),
                AgentAction::CompanionHideFromCapture(on) => self.set(move |c| c.companion.hide_from_capture = on),
                AgentAction::CompanionClickThrough(on) => self.set(move |c| {
                    c.companion.click_through = on;
                    if on {
                        c.companion.floating = true;
                    }
                }),
                AgentAction::ClearChat => {
                    self.companion_clear();
                    cleared = true;
                }
            }
        }
        if cleared {
            return;
        }
        self.st.agent_memory = reply.memory;
        self.st.chat.push(smooth_core::ai_chat::ChatMessage {
            role: smooth_core::ai_chat::ChatRole::Assistant,
            text: reply.text,
            error: false,
            undoable: reply.undoable,
            open_page: reply.open_page,
            choices: reply.choices,
        });
        if self.st.cfg.companion.save_history {
            self.unsaved.chat = true;
            self.after(Tick::Save, 500);
        }
        if did_focus {
            // Focus timer already entered calm Focus mode via `self.timer(..., true)`.
        } else if did_action {
            self.companion_action(smooth_core::companion::ActionKind::AgentTask);
        } else {
            let reset_ms = self.st.companion.finish_thinking(true, self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
        self.reveal = true;
        self.dirty |= topic::COMPANION | topic::VIEW;

        // Launch the app/tool AFTER recording the reply so the confirmation persists cleanly in chat.
        if let Some(id) = launch_app {
            self.launch(id, false);
        } else if let Some(url) = open_url {
            self.act(Act::Url(url), at);
        }
    }

    pub fn companion_undo(&mut self) {
        let Some(prev) = self.st.agent_undo.take() else { return };
        self.set(move |c| *c = prev);
        for m in &mut self.st.chat {
            m.undoable = false;
        }
        self.dirty |= topic::VIEW;
    }

    pub fn companion_open_page(&mut self, page: smooth_core::agent::AgentPage) {
        use smooth_core::agent::AgentPage;
        let what = match page {
            AgentPage::SettingsGeneral => What::Settings(Page::General),
            AgentPage::SettingsLook => What::Settings(Page::Look),
            AgentPage::SettingsBar => What::Settings(Page::Bar),
            AgentPage::SettingsHome => What::Settings(Page::Home),
            AgentPage::SettingsKeys => What::Settings(Page::Keys),
            AgentPage::SettingsAi => What::Settings(Page::Ai),
            AgentPage::Quick => What::Quick(Quick::Main),
            AgentPage::Home => What::Home,
            AgentPage::Desktops => What::Desktops,
            AgentPage::Clips => What::Clips,
            AgentPage::Weather => What::Weather,
        };
        self.open(what, None, None);
    }

    pub fn companion_quick(&mut self, kind: smooth_core::ai_chat::QuickPrompt) {
        self.companion_quick_inner(kind, true);
    }

    /// Triggers a clipboard-based Companion quick action via global hotkey without stealing focus.
    pub fn companion_hud_quick(&mut self, kind: smooth_core::ai_chat::QuickPrompt) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) {
            return;
        }
        if self.panel() != Some(&What::Companion) {
            if !self.st.cfg.companion.floating {
                self.set(|c| c.companion.floating = true);
            }
            self.open(What::Companion, Some(self.st.main), None);
        }
        self.companion_quick_inner(kind, false);
    }

    /// Toggles focus-free HUD Type Mode so `WH_KEYBOARD_LL` routes typing straight into `Field::Companion`.
    pub fn set_hud_type_mode(&mut self, on: bool) {
        let on = on && self.panel() == Some(&What::Companion);
        keys::COMPANION_TYPING.store(on, Relaxed);
        if self.st.hud_type_mode != on {
            self.st.hud_type_mode = on;
            if on {
                self.st.drafts.entry(Field::Companion).or_default();
            }
            self.dirty |= topic::EDIT | topic::VIEW;
        }
    }

    /// Nudges the floating Companion HUD smoothly with `Ctrl+Shift+Alt+Arrow` and persists the new position.
    pub fn companion_hud_nudge(&mut self, dx: i8, dy: i8) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) {
            return;
        }
        let Some(ctx) = self.screens.iter().find(|s| s.m.id == self.st.main).or_else(|| self.screens.first()).map(|s| s.ctx) else { return };
        const STEP: f32 = 32.0;
        if self.panel() == Some(&What::Companion) {
            if let Some((px, py)) = self.st.cfg.companion.panel_x.zip(self.st.cfg.companion.panel_y) {
                let (pw, ph) = crate::views::companion::panel_size(ctx);
                let (nx, ny) = smooth_core::companion::nudge_position((px, py), (dx, dy), STEP, (ctx.w, ctx.h), (pw, ph), crate::layout::MARGIN);
                let pill = smooth_core::companion::pill_for_panel(ctx.w, ctx.h, crate::views::companion::W, crate::views::bar::H, rect(nx, ny, pw, ph), crate::layout::MARGIN);
                self.set(move |c| {
                    c.companion.floating = true;
                    c.companion.panel_x = Some(nx);
                    c.companion.panel_y = Some(ny);
                    c.companion.float_x = pill.x;
                    c.companion.float_y = pill.y;
                });
                return;
            }
        }
        let cur = smooth_core::companion::floating_pill_rect(
            ctx.w,
            ctx.h,
            crate::views::companion::W,
            crate::views::bar::H,
            self.st.cfg.companion.float_x,
            self.st.cfg.companion.float_y,
            crate::layout::MARGIN,
        );
        let (nx, ny) = smooth_core::companion::nudge_position((cur.x, cur.y), (dx, dy), STEP, (ctx.w, ctx.h), (cur.w, cur.h), crate::layout::MARGIN);
        self.set(move |c| {
            c.companion.floating = true;
            c.companion.float_x = nx;
            c.companion.float_y = ny;
            c.companion.panel_x = None;
            c.companion.panel_y = None;
        });
    }

    /// Scrolls the open Companion chat history up (`dir < 0`) or down (`dir > 0`) without stealing focus.
    pub fn companion_hud_scroll(&mut self, dir: i8) {
        let Some(monitor) = self.shown.panel.as_ref().filter(|p| p.what == What::Companion).map(|p| p.monitor) else { return };
        let Some(n) = self.screens.iter().position(|s| s.m.id == monitor) else { return };
        let by = dir as f32 * 180.0;
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Pop, |cx, s| {
            let what = s.what.clone();
            s.page.scroll(cx, &what, by)
        });
    }

    fn companion_quick_inner(&mut self, kind: smooth_core::ai_chat::QuickPrompt, allow_draft: bool) {
        use smooth_core::ai_chat::QuickPrompt;
        if self.st.chat_busy {
            return;
        }
        let draft = if allow_draft { self.st.draft(Field::Companion).trim().to_string() } else { String::new() };
        let source = if !draft.is_empty() && kind != QuickPrompt::SendClipboard {
            self.st.drafts.insert(Field::Companion, TextBox::default());
            self.dirty |= topic::EDIT;
            draft
        } else {
            let live = match os::clipboard::read(self.link_host()) {
                Some(os::clipboard::Clip::Text(s)) if !s.trim().is_empty() => Some(s),
                _ => None,
            };
            live.or_else(|| {
                self.st.stash.items.iter().find_map(|i| match &i.kind {
                    StashKind::Text(s) if !s.trim().is_empty() => Some(s.clone()),
                    _ => None,
                })
            })
            .unwrap_or_default()
        };
        let target = match smooth_core::i18n::language_code() {
            "fr" => "French",
            "de" => "German",
            "es" => "Spanish",
            "it" => "Italian",
            "pt" => "Portuguese",
            "pl" => "Polish",
            "cs" => "Czech",
            "hu" => "Hungarian",
            "ru" => "Russian",
            "tr" => "Turkish",
            "vi" => "Vietnamese",
            "ja" => "Japanese",
            "ko" => "Korean",
            "zh-cn" | "zh-tw" => "Chinese",
            _ => "Arabic",
        };
        let Some(prompt) = smooth_core::ai_chat::format_quick_prompt(kind, &source, target) else {
            self.st.chat.push(smooth_core::ai_chat::ChatMessage::err(tr("Copy some text first")));
            self.reveal = true;
            self.dirty |= topic::COMPANION | topic::VIEW;
            return;
        };
        self.companion_send(prompt);
    }

    pub fn companion_clear(&mut self) {
        jobs::ai_cancel();
        self.st.chat.clear();
        self.st.pending_app_choices.clear();
        self.st.agent_memory = Default::default();
        self.st.chat_busy = false;
        self.st.chat_streaming = false;
        self.unsaved.chat = true;
        self.after(Tick::Save, 200);
        self.st.companion.thinking = false;
        self.st.companion.think_step = 0;
        self.st.companion.speak_step = 0;
        self.st.companion.idle_anim_step = 0;
        self.companion_reset();
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    fn companion_ensure_pulse(&mut self) {
        if self.st.cfg.bar.order.contains(&Island::Companion) && !self.st.companion.is_sleeping() && !self.waiting(Tick::CompanionPulse) {
            let delay = self.st.companion.next_interval_ms();
            self.after(Tick::CompanionPulse, delay);
        }
    }

    pub fn companion_pet(&mut self) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) {
            return;
        }
        let now_ms = self.started.elapsed().as_millis() as u64;
        let reset_ms = self.st.companion.on_poke(now_ms, self.st.cfg.companion.stickers);
        self.companion_ensure_pulse();
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_focus_start(&mut self) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.st.cfg.companion.reactions || !self.visible || self.game {
            return;
        }
        let reset_ms = self.st.companion.start_focus(self.st.cfg.companion.stickers);
        self.companion_ensure_pulse();
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_timer_done(&mut self, focus: bool) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.st.cfg.companion.reactions || !self.visible || self.game {
            return;
        }
        let reset_ms = self.st.companion.on_timer_done(focus, self.st.cfg.companion.stickers);
        self.companion_ensure_pulse();
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_sync_focus(&mut self) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.st.cfg.companion.reactions || self.st.companion.is_busy() {
            return;
        }
        let base = self.companion_baseline();
        if self.st.companion.mood != base {
            self.st.companion.mood = base;
            self.dirty |= topic::COMPANION;
        }
    }

    pub fn companion_action(&mut self, kind: smooth_core::companion::ActionKind) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.st.cfg.companion.reactions || !self.visible || self.game {
            return;
        }
        let (cx, cy) = util::cursor();
        let gy = if self.st.cfg.bar.edge == Edge::Bottom { -0.30 } else { 0.30 };
        let gaze = self
            .screens
            .iter()
            .find_map(|s| s.bar.iter().find(|b| b.0 == Island::Companion).map(|b| (s, b.1.rect)))
            .map(|(s, r)| {
                let (px, _) = s.desktop_point(cx, cy);
                let (gx, _) = smooth_core::companion::gaze_towards(px, r.cy(), r.cx(), r.cy());
                (gx * 0.72, gy)
            })
            .unwrap_or((0.0, gy));
        let now_ms = self.started.elapsed().as_millis() as u64;
        if let Some(reset_ms) = self.st.companion.on_action(kind, now_ms, gaze, self.st.cfg.companion.stickers) {
            self.companion_ensure_pulse();
            self.dirty |= topic::COMPANION;
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        } else if matches!(kind, smooth_core::companion::ActionKind::AgentTask) {
            self.companion_ensure_pulse();
            self.dirty |= topic::COMPANION;
            self.after(Tick::CompanionAnim, 45);
        }
    }

    pub fn companion_drag_start(&mut self, x: f32, y: f32) {
        self.companion_drag = Some((x, y, Instant::now()));
        self.cancel(Tick::CompanionReset);
        self.st.companion.on_drag_start();
        self.companion_ensure_pulse();
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
    }

    pub fn companion_drag_move(&mut self, x: f32, y: f32) {
        let now = Instant::now();
        let (delta, dt_ms) = match self.companion_drag.replace((x, y, now)) {
            Some((prev_x, prev_y, prev_at)) => {
                let (dx, dy) = (x - prev_x, y - prev_y);
                let signed = dx.hypot(dy).copysign(if dx.abs() >= dy.abs() { dx } else { dy });
                (signed, now.saturating_duration_since(prev_at).as_millis() as u64)
            }
            None => (0.0, 16),
        };
        self.st.companion.on_drag_move(delta, dt_ms, self.st.cfg.companion.stickers);
        self.dirty |= topic::COMPANION;
        if !self.waiting(Tick::CompanionAnim) {
            self.after(Tick::CompanionAnim, 45);
        }
    }

    pub fn companion_drag_end(&mut self) {
        self.companion_drag = None;
        let reset_ms = self.st.companion.on_drag_end(self.st.cfg.companion.stickers);
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_weather_react(&mut self) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.st.cfg.companion.reactions || self.st.companion.is_busy() {
            return;
        }
        let Some(w) = self.st.weather.clone() else { return };
        let reset_ms = self.st.companion.start_weather(&w, self.st.cfg.companion.stickers);
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_music_change(&mut self, started: bool) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.st.cfg.companion.reactions {
            return;
        }
        let now_ms = self.started.elapsed().as_millis() as u64;
        if let Some(reset_ms) = self.st.companion.on_music_change(now_ms, started, self.st.cfg.companion.stickers) {
            self.dirty |= topic::COMPANION;
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
    }

    pub fn companion_music_dance(&mut self, full: bool) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.st.cfg.companion.reactions {
            return;
        }
        if self.st.companion.is_busy() && self.st.companion.dance_step == 0 {
            return;
        }
        let reset_ms = self.st.companion.start_dance(full, self.st.cfg.companion.stickers);
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    fn companion_pill_gaze(&self) -> (f32, f32) {
        let pill_above = self.st.cfg.bar.edge == Edge::Bottom;
        if let Some((comp_cx, pill_cx)) = self.screens.iter().find_map(|s| {
            let comp = s.bar.iter().find(|b| b.0 == Island::Companion)?.1.rect.cx();
            let pill = s.bar.iter().find(|b| b.0 == Island::Pill)?.1.rect.cx();
            Some((comp, pill))
        }) {
            return smooth_core::companion::notification_gaze(comp_cx, pill_cx, pill_above);
        }
        let order = &self.st.cfg.bar.order;
        let comp_i = order.iter().position(|i| *i == Island::Companion);
        let pill_i = order.iter().position(|i| *i == Island::Pill);
        let (c, p) = match (comp_i, pill_i) {
            (Some(ci), Some(pi)) => (ci as f32 * 100.0, pi as f32 * 100.0),
            _ => (0.0, 0.0),
        };
        smooth_core::companion::notification_gaze(c, p, pill_above)
    }

    pub fn companion_notify(&mut self) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.st.cfg.companion.reactions {
            return;
        }
        let now_ms = self.started.elapsed().as_millis() as u64;
        let gaze = self.companion_pill_gaze();
        if let Some(reset_ms) = self.st.companion.on_notification(now_ms, gaze, self.st.cfg.companion.stickers) {
            self.dirty |= topic::COMPANION;
            self.after(Tick::CompanionAnim, 36);
            self.later(Tick::CompanionReset, reset_ms);
        }
    }

    pub fn companion_react(&mut self, mood: smooth_core::companion::Mood, sticker: Option<smooth_core::companion::Sticker>, ms: u64) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.st.cfg.companion.reactions || self.st.companion.is_busy() {
            return;
        }
        if mood == smooth_core::companion::Mood::Music {
            self.companion_music_dance(sticker == Some(smooth_core::companion::Sticker::Music));
            return;
        }
        self.st.companion.react(mood, sticker, self.st.cfg.companion.stickers);
        self.dirty |= topic::COMPANION;
        self.later(Tick::CompanionReset, ms);
    }

    pub fn companion_look_at(&mut self, screen: usize, x: f32, y: f32) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) {
            return;
        }
        if self.st.companion.dragging
            || self.st.companion.thinking
            || self.st.companion.dance_step > 0
            || self.st.companion.weather_step > 0
            || self.st.companion.speak_step > 0
            || matches!(
                self.st.companion.mood,
                smooth_core::companion::Mood::Giggle
                    | smooth_core::companion::Mood::Scan
                    | smooth_core::companion::Mood::Yawn
                    | smooth_core::companion::Mood::NodOff
                    | smooth_core::companion::Mood::Celebrate
            )
            || self.st.companion.sticker == Some(smooth_core::companion::Sticker::Alert)
            || self.st.companion.mood == smooth_core::companion::Mood::Dizzy
        {
            return;
        }
        let Some((_, surf)) = self.screens.get(screen).and_then(|s| s.bar.iter().find(|b| b.0 == Island::Companion)) else { return };
        if self.st.companion.is_sleeping() {
            if !surf.rect.contains(x, y) && util::idle_ms() >= smooth_core::companion::WAKE_ACTIVITY_MS {
                return;
            }
            let base = self.companion_baseline();
            self.st.companion.wake_up(base);
            if self.st.cfg.companion.follow_mouse {
                let (gx, gy) = smooth_core::companion::gaze_towards(x, y, surf.rect.cx(), surf.rect.cy());
                self.st.companion.look_at(gx, gy);
            }
            self.companion_ensure_pulse();
            self.dirty |= topic::COMPANION;
            self.after(Tick::CompanionAnim, 45);
            return;
        }
        if !self.st.cfg.companion.follow_mouse {
            return;
        }
        let (gx, gy) = smooth_core::companion::gaze_towards(x, y, surf.rect.cx(), surf.rect.cy());
        self.st.companion.look_at(gx, gy);
        if !self.st.companion.is_busy() && surf.rect.contains(x, y) && self.st.companion.mood == smooth_core::companion::Mood::Calm && self.st.cfg.companion.reactions {
            self.st.companion.mood = smooth_core::companion::Mood::Curious;
            self.later(Tick::CompanionReset, 1400);
        }
        if !self.waiting(Tick::CompanionAnim) {
            self.after(Tick::CompanionAnim, 36);
        }
    }

    /// Wakes a sleeping companion automatically as soon as the user returns to the PC (mouse or keyboard input),
    /// glancing gently toward the cursor without requiring a manual hover or click.
    fn companion_wake_if_active(&mut self) {
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.visible || self.game || !self.st.companion.is_sleeping() {
            return;
        }
        let base = self.companion_baseline();
        if !self.st.companion.wake_on_activity(util::idle_ms(), base) {
            return;
        }
        if self.st.cfg.companion.follow_mouse {
            let (cx, cy) = util::cursor();
            if let Some((s, r)) = self.screens.iter().find_map(|s| s.bar.iter().find(|b| b.0 == Island::Companion).map(|b| (s, b.1.rect))) {
                let (px, py) = s.desktop_point(cx, cy);
                let (gx, gy) = smooth_core::companion::gaze_towards(px, py, r.cx(), r.cy());
                self.st.companion.look_at(gx, gy);
            }
        }
        self.companion_ensure_pulse();
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
    }

    fn companion_pulse(&mut self) {
        use smooth_core::companion::{Mood, Pulse, Sticker};
        if !self.st.cfg.bar.order.contains(&Island::Companion) || !self.visible || self.game || self.st.companion.is_sleeping() {
            return;
        }
        if self.st.companion.is_busy() {
            let delay = self.st.companion.next_interval_ms();
            self.after(Tick::CompanionPulse, delay);
            return;
        }
        let has_weather = self.st.weather.is_some();
        self.st.companion.late_night = self.is_late_night();
        let sleep_at = if self.st.companion.late_night { smooth_core::companion::LATE_NIGHT_IDLE_SLEEP_MS } else { smooth_core::companion::IDLE_SLEEP_MS };
        let music_now = self.st.track.as_ref().is_some_and(Self::is_companion_music);
        if music_now && self.st.cfg.companion.reactions && util::idle_ms() < sleep_at {
            let now_ms = self.started.elapsed().as_millis() as u64;
            if let Some(reset_ms) = self.st.companion.maybe_mid_song_dance(now_ms, self.st.cfg.companion.stickers) {
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
                let delay = self.st.companion.next_interval_ms();
                self.after(Tick::CompanionPulse, delay);
                return;
            }
        }
        let pulse = self.st.companion.decide_pulse(util::idle_ms(), self.st.cfg.companion.follow_mouse, self.st.cfg.companion.reactions, has_weather);
        match pulse {
            Pulse::Doze => {
                if self.st.cfg.companion.stickers && self.st.cfg.companion.reactions {
                    self.st.companion.sticker = Some(Sticker::Sleep);
                    self.later(Tick::CompanionReset, 3000);
                }
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                return;
            }
            Pulse::Blink => {
                self.st.companion.start_blink(false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
            }
            Pulse::DoubleBlink => {
                self.st.companion.start_blink(true);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
            }
            Pulse::GlanceCursor => {
                let (cx, cy) = util::cursor();
                if let Some((s, r)) = self.screens.iter().find_map(|s| s.bar.iter().find(|b| b.0 == Island::Companion).map(|b| (s, b.1.rect))) {
                    let (px, py) = s.desktop_point(cx, cy);
                    let (gx, gy) = smooth_core::companion::gaze_towards(px, py, r.cx(), r.cy());
                    self.st.companion.look_at(gx, gy);
                    if (px - r.cx()).hypot(py - r.cy()) < 260.0 && self.st.companion.mood == Mood::Calm && self.st.cfg.companion.reactions {
                        self.st.companion.mood = Mood::Curious;
                        self.later(Tick::CompanionReset, 1800);
                    }
                    self.dirty |= topic::COMPANION;
                    self.after(Tick::CompanionAnim, 45);
                }
            }
            Pulse::LookAround(gx, gy) => {
                self.st.companion.look_at(gx, gy);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
            }
            Pulse::Weather => {
                self.companion_weather_react();
            }
            Pulse::WarmSmile(with_sticker) => {
                let reset_ms = self.st.companion.start_smile(with_sticker, self.st.cfg.companion.stickers);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::CuriousTilt(dir) => {
                self.st.companion.look_at(dir * 0.72, -0.22);
                self.st.companion.react(Mood::Curious, None, self.st.cfg.companion.stickers);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, 2200);
            }
            Pulse::Giggle => {
                let reset_ms = self.st.companion.start_giggle(self.st.cfg.companion.stickers);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::ScanAround => {
                let reset_ms = self.st.companion.start_scan();
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::DrowsyMoment => {
                let reset_ms = self.st.companion.start_drowsy(self.st.cfg.companion.stickers);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::Yawn => {
                let reset_ms = self.st.companion.start_yawn(self.st.cfg.companion.stickers);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::NodOff => {
                let reset_ms = self.st.companion.start_nod_off(self.st.cfg.companion.stickers);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::SurprisedGlance(dir) => {
                self.st.companion.look_at(dir * 0.85, -0.30);
                self.st.companion.react(Mood::Surprised, None, self.st.cfg.companion.stickers);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, 1650);
            }
            Pulse::SparkIdea => {
                self.st.companion.look_at(0.18, -0.38);
                self.st.companion.react(Mood::Curious, Some(Sticker::Idea), self.st.cfg.companion.stickers);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, 2200);
            }
            Pulse::PlayfulWink => {
                self.st.companion.react(Mood::Wink, Some(Sticker::Sparkle), self.st.cfg.companion.stickers);
                self.dirty |= topic::COMPANION;
                self.later(Tick::CompanionReset, 1800);
            }
        }
        let delay = self.st.companion.next_interval_ms();
        self.after(Tick::CompanionPulse, delay);
    }

    fn companion_anim(&mut self) {
        let more = self.st.companion.advance_frame();
        self.dirty |= topic::COMPANION;
        if more {
            self.after(Tick::CompanionAnim, 45);
        }
    }

    fn companion_reset(&mut self) {
        if self.st.companion.dragging || self.st.companion.thinking {
            return;
        }
        let recenter = self.st.companion.sticker == Some(smooth_core::companion::Sticker::Alert);
        self.st.companion.sticker = None;
        self.st.companion.dizzy_step = 0;
        self.st.companion.shiver_step = 0;
        self.st.companion.dance_step = 0;
        self.st.companion.weather_step = 0;
        self.st.companion.speak_step = 0;
        self.st.companion.idle_anim_step = 0;
        if recenter {
            self.st.companion.target_gaze = (0.0, 0.0);
        }
        if !self.st.companion.is_sleeping() {
            self.st.companion.mood = self.companion_baseline();
        }
        self.dirty |= topic::COMPANION;
        if recenter && self.st.companion.gaze != self.st.companion.target_gaze {
            self.after(Tick::CompanionAnim, 45);
        }
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if u.chat {
            if st.cfg.companion.save_history {
                let keep = smooth_core::ai_chat::saved_history(&st.chat);
                ok &= store::save(&file("chat.json"), &keep).is_ok();
            } else {
                let _ = std::fs::remove_file(file("chat.json"));
            }
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.screen_time();
        self.save();
        wins::HIDE_TOASTS.store(false, Relaxed);
        audio::stop_listening();
        keys::stop();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
    fn is_own_window(&self, h: isize) -> bool {
        h != 0 && (h == self.host || self.screens.iter().any(|s| s.input == h))
    }
    fn input_lang_plan(&self) -> smooth_core::input_lang::Target {
        let fg = wins::foreground();
        let before = (self.before != 0 && wins::exists(self.before)).then_some(self.before);
        let before_is_desktop = before.is_some_and(wins::is_desktop);
        smooth_core::input_lang::resolve_target(fg, self.is_own_window(fg), before, before_is_desktop, util::per_window_input_language(), self.st.field.is_some())
    }
    fn input_lang_target(&self) -> isize {
        self.input_lang_plan().primary
    }
    pub fn refresh_input_lang(&mut self) -> bool {
        let target = self.input_lang_target();
        let hkl = util::input_hkl(target);
        if hkl == self.st.input_lang.hkl && !self.st.input_lang.code.is_empty() {
            return false;
        }
        let had = !self.st.input_lang.code.is_empty();
        let lang = util::input_language(target);
        if lang != self.st.input_lang {
            self.st.input_lang = lang;
            if had && !self.st.input_lang.code.is_empty() {
                self.st.lang_until = Some(Instant::now() + Duration::from_millis(1500));
                self.dirty |= topic::PILL;
            }
            self.dirty |= topic::INPUT_LANG;
            true
        } else {
            false
        }
    }
    pub fn note_input_lang(&mut self) {
        self.lang_recheck = true;
        self.after(Tick::InputLang, 50);
    }
    pub fn next_input_language(&mut self) {
        let plan = self.input_lang_plan();
        if let Some(prev) = util::next_input_language(plan.primary, plan.also, plan.session) {
            self.refresh_input_lang();
            self.lang_pending = Some((prev, plan.primary, plan.fallback_key));
            self.lang_recheck = false;
            self.later(Tick::InputLang, 70);
        }
    }
    pub fn set_input_language(&mut self, hkl: isize) {
        let plan = self.input_lang_plan();
        if let Some(prev) = util::set_input_language(plan.primary, plan.also, plan.session, hkl) {
            self.refresh_input_lang();
            self.lang_pending = Some((prev, plan.primary, false));
            self.lang_recheck = false;
            self.later(Tick::InputLang, 70);
        }
    }
}

fn retry_backoff_ms(attempt: usize) -> u64 {
    ((attempt as u64 + 1) * 500).min(2000)
}

fn retry_startup<T>(attempts: usize, mut f: impl FnMut() -> Result<T>) -> Result<T> {
    let mut last = None;
    for attempt in 0..attempts.max(1) {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) => {
                last = Some(e);
                if attempt + 1 < attempts {
                    std::thread::sleep(Duration::from_millis(retry_backoff_ms(attempt)));
                }
            }
        }
    }
    Err(last.unwrap())
}

/// Waits briefly at Windows sign-in until displays (and Explorer's taskbar) exist so startup does
/// not race early logon initialization. Returns immediately (0 ms) when already ready.
fn wait_for_desktop(run: Run) {
    let need_explorer = run.autostart && !run.trial && !run.hands_off;
    let limit = if run.autostart { Duration::from_secs(20) } else { Duration::from_secs(5) };
    let since = Instant::now();
    loop {
        let ready = !util::monitors().is_empty() && (!need_explorer || !taskbar::explorer_bars().is_empty());
        if ready || since.elapsed() >= limit {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    wait_for_desktop(run);
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }

    #[test]
    fn startup_retry_backoff_grows_and_caps_cleanly() {
        assert_eq!(retry_backoff_ms(0), 500);
        assert_eq!(retry_backoff_ms(1), 1000);
        assert_eq!(retry_backoff_ms(2), 1500);
        assert_eq!(retry_backoff_ms(3), 2000);
        assert_eq!(retry_backoff_ms(9), 2000);
    }
}
