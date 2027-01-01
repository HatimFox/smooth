//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::ask::Audience;
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{floats, in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::ui::g;
use crate::update::Answer;
use crate::views::{self, bar, topic};
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Maker, Phase};
use smooth_core::blink::{Blinks, REST};
use smooth_core::color::Color;
use smooth_core::config::{
    Agents, AppsAs, AppsOn, Backing, Config, Corner, DiskShows, Edge, Glass, GpuShows, Hide, Island, MotionSpeed, MotionStyle, Scrolling, Showing, Shows, StartButton, Symbol, TellOn, Theme, Tile,
};
use smooth_core::edit::TextBox;
use smooth_core::i18n::{comma, pair, tr};
use smooth_core::jumps::{has_recent, Group};
use smooth_core::lyrics::{self, Song};
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, badges, keyboard, keys, media, net, notify, power, stats, taskbar, tray, util, vault, wins};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Milliseconds until the computer is measured again; `None` when nobody would see it. `looks`: how often it was since somebody could see it.
fn measure_every(on_bar: bool, opened: bool, game: bool, looks: u32) -> Option<u64> {
    match () {
        _ if !on_bar && !opened => None,
        // What is there may be old. The processor's load needs two looks.
        _ if looks == 0 => Some(0),
        _ if looks == 1 => Some(250),
        _ if opened => Some(1000),
        // A game needs the computer more than the bar does.
        _ if game => Some(5000),
        _ => Some(2000),
    }
}

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    /// The next second on the clock of the bar.
    Clock,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    /// The pause was more than the gap between two songs.
    Song,
    Windows,
    /// Is anything covering a screen?
    Look,
    Cover,
    /// The room for windows has changed.
    Rooms,
    /// The pointer has rested on the preview of a window.
    Peek,
    Tip,
    /// The pointer has rested on the music in the pill.
    Keys,
    /// The next line of the song.
    Line,
    /// Ask for the words of what has been playing for a moment.
    Lyrics,
    /// A shortcut has rested over another shortcut.
    StartGroup,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// Does a banner that was put away have to come back?
    Banner,
    /// What is being dragged hangs straight again.
    Level,
    /// A list has stopped, so readers of the screen can be told where everything is now.
    Rested,
    /// Icons that blinked may have stopped.
    Blinks,
    /// What was plugged in has had time to get its letter.
    Drives,
    Reveal,
    /// A finger has rested long enough to mean the right button.
    Hold,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    Rescan,
    /// Switch night light, once the clicks have stopped.
    Night,
    /// Read the batteries of the devices with a ring.
    Devices,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Has somebody else changed the settings file?
    Reread,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    /// The sliders for the place and the size of the bar are at rest.
    Settled,
    /// Keeps Start alive while a full-screen game finishes minimizing asynchronously.
    GameWake,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
    /// The Start menu of Windows is there although the key is ours.
    Start,
    /// Has a program done something about the click on its message?
    Answer,
    /// Companion eyes / stickers animation tick (~22fps while active, 0% when idle).
    CompanionAnim,
    /// Lightweight global cursor tracking tick (~13Hz while awake and `follow_mouse` is enabled; 0% when idle/asleep/gaming).
    CompanionGaze,
    /// Companion autonomous blink / glance / micro-reaction pulse.
    CompanionPulse,
    /// Return companion mood/sticker to baseline after a reaction.
    CompanionReset,
    /// Long-press timer on the companion island to pick it up for dragging.
    CompanionHold,
    /// One-shot thinking delay before the companion plays its XO move (0% CPU when idle).
    CompanionXo,
    /// ~8 FPS tick for Dual Snake ONLY while actively playing (stops automatically on pause/close/fullscreen).
    CompanionSnake,
    /// One-shot thinking delay before the companion plays its 8×8 Dama move (0% CPU when idle).
    CompanionDama,
    /// One-shot thinking delay before the companion plays its 8×8 Chess move (0% CPU when idle).
    CompanionChess,
    /// One-shot thinking delay before the companion rolls or moves in Moroccan Parchís (0% CPU when idle).
    CompanionParchis,
    /// Hide the transient percentage hint inside Quick Settings sliders after adjusting stops.
    SliderHint,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// How often painting is tried again after it failed, with twice the time in between each time: a minute in all. After
/// that it waits for something that has everything painted.
const PAINT_AGAIN: u32 = 8;
/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How long the pill of an upright bar lies there for what has just begun.
const TOLD: Duration = Duration::from_millis(3500);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

const CONFIG: &str = "config.toml";
const TODOS: &str = "todos.json";
const OWN: &str = "events.json";
const STASH: &str = "stash.json";
const SCREEN: &str = "screen.json";
const HABITS: &str = "habits.json";
const CHAT: &str = "chat.json";
const XO: &str = "xo.json";
const SNAKE: &str = "snake.json";
const DAMA: &str = "dama.json";
const CHESS: &str = "chess.json";
const PARCHIS: &str = "parchis.json";

/// Where the agents of a program come from.
#[derive(Default)]
struct AgentsOf {
    /// When these were last written.
    at: Vec<Option<(u64, SystemTime)>>,
    /// The files that tell about the sessions of GitHub Copilot.
    files: Vec<PathBuf>,
    looked: Option<Instant>,
    /// They could be read before, so what is different is news.
    known: bool,
}

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
    pub habits: bool,
    pub chat: bool,
    pub xo: bool,
    pub snake: bool,
    pub dama: bool,
    pub chess: bool,
    pub parchis: bool,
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

/// Replace the pictures of the screens. Returns whether any of them changed.
fn replace_pictures(have: &mut HashMap<isize, Rc<Bitmap>>, new: Vec<(isize, os::image::Pixels)>) -> bool {
    let same = new.len() == have.len() && new.iter().all(|(id, p)| have.get(id).is_some_and(|b| (b.w, b.h) == (p.w, p.h) && b.bgra == p.bgra));
    if !same {
        *have = new.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
    }
    !same
}

/// About the batteries of Bluetooth devices.
struct Devices {
    /// Whether Windows tells about those that come and go.
    watched: bool,
    /// One has come since they were read.
    fresh: bool,
    /// When to read them again.
    next: Instant,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    /// The same for the numbers on the icons.
    pub badges: Option<Sender<notify::Cmd>>,
    pub keyboard: Option<Sender<keyboard::Ask>>,
    pub desks: Option<os::desks::Watch>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<Option<stats::Ask>>,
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
    /// How many times something of the network was switched on or off.
    pub switched: u32,
    /// Whether the audio thread keeps an eye on the microphones.
    microphones: bool,
    /// What the network thread keeps an eye on.
    watched: net::Watch,
    timers: Vec<(Tick, Instant)>,
    /// What to show if no other song follows.
    next_track: Option<media::Track>,
    pub unsaved: Unsaved,
    writer: store::Writer,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// The files with limits of one's own.
    sources: Vec<(String, Option<os::files::Watch>)>,
    agents: [AgentsOf; Maker::ALL.len()],
    /// The app whose message was clicked, and the window that was in front then.
    pub unanswered: Option<(String, isize)>,
    blinks: Blinks<(isize, u32)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Another program's file or text hangs on it, over our windows.
    pub dropping: bool,
    /// The list whose edge it is at.
    pub edge: Option<(isize, Slot)>,
    /// The window that is shown whole while pointing at its preview, or 0 for the desktop.
    pub peeked: Option<isize>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Where and when a click opened the panel.
    pub opened: Option<((i32, i32), Instant)>,
    /// The screen the windows to choose from were gathered for.
    pub switch_on: isize,
    /// The finger on a touch screen.
    pub finger: Option<crate::input::Touching>,
    /// Where it was last, and when. The pointer stays behind while a finger is used.
    pub touched: Option<((i32, i32), Instant)>,
    /// The window for which the keyboard on the screen was called.
    pub keyboard: Option<isize>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    /// The wheel where a whole swipe is one step.
    pub steps: smooth_core::wheel::Steps,
    /// The window the wheel went to last, and when.
    pub flipped: Option<(isize, Instant)>,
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
    /// Windows is in Xbox mode, which has no place for a taskbar.
    xbox: bool,
    /// The taskbar of Explorer that knows of us.
    explorer: isize,
    rooms: taskbar::Rooms,
    visible: bool,
    /// How often the computer was measured since the numbers came into view.
    looks: u32,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    /// Whether the volume of single programs can be seen.
    mixing: bool,
    /// Songs whose words were asked for, `None` until there is an answer.
    songs: HashMap<String, Option<Vec<Song>>>,
    /// The song to ask for next.
    wish: String,
    /// Whether somebody can see the words.
    sings: bool,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    /// How often in a row not everything could be painted.
    unpainted: u32,
    /// What the pill of an upright bar has said last, see `State::pill_news`.
    told: Option<String>,
    pub tray_click: Option<(usize, Instant)>,
    pub tray_hover: tray::Hover,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    /// The windows by when they were used, the last one first. Also those that are in no list right now, because they
    /// are on another virtual desktop.
    pub recent: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// The Start menu of Windows; see `start`.
    pub theirs: crate::start::Theirs,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, smooth_core::bubble::Bubble),
    /// Where the sound went when it was last heard of.
    output: String,
    banner: smooth_core::banner::Banner,
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    /// One of our own events that was just written down, to scroll to.
    pub written: Option<usize>,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// When the settings file was written that we know.
    config_at: Option<SystemTime>,
    devices: Devices,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    /// When Smooth started (for companion animation & cooldown timing).
    started: Instant,
    /// Last pointer sample while dragging the companion island.
    companion_drag: Option<(f32, f32, Instant)>,
    /// Last global cursor position sampled by `Tick::CompanionGaze` (prevents redundant wakeups/redraws when idle).
    last_gaze_cursor: (i32, i32),
    last_sound_ms: u64,
    robot_voice: smooth_core::robot_sound::RobotVoice,
    /// Whether the Phone Link / Bluetooth phone watcher has been started.
    phone_watched: bool,
    /// Focus-handoff guard while a full-screen game finishes minimizing for Start.
    game_wake: smooth_core::game::GameWake,
    /// Per-monitor click-through software dimming overlays (Twinkle Tray fallback for monitors without safe DDC/CI).
    dimmers: os::dimmer::Dimmers,
    /// Cached monitor bounds for instant zero-syscall dimmer updates while dragging a slider.
    all_monitors: Vec<util::Monitor>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn written(path: &Path) -> Option<SystemTime> {
    path.metadata().ok()?.modified().ok()
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}
/// What a song is remembered by.
fn song_key(t: &media::Track) -> String {
    format!("{}\n{}", t.title, t.artist)
}

/// The names of the apps that share a program with others, for `tasks::match_window`.
fn shared(apps: &[os::apps::App]) -> Vec<&str> {
    apps.iter().map(|a| if a.shared { a.name.as_str() } else { "" }).collect()
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let config_at = written(&file(CONFIG));
        let cfg = Config::load(&file(CONFIG));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file(TODOS));
        st.own = store::load(&file(OWN));
        st.stash = store::load_with(&file(STASH), vault::unseal);
        st.stash.most = Some(st.cfg.feeds.remember);
        st.screen = store::load(&file(SCREEN));
        st.habits = store::load(&file(HABITS));
        if st.cfg.companion.save_history {
            st.chat = store::load(&file(CHAT));
        }
        st.xo = smooth_core::xo::XoGame::with_score(store::load(&file(XO))).with_seed((st.now as u32) ^ 0x5A3C_91E7);
        st.snake = smooth_core::snake::SnakeGame::with_score(store::load(&file(SNAKE))).with_seed((st.now as u32) ^ 0x3D71_A2B5);
        st.dama = smooth_core::dama::DamaGame::with_score(store::load(&file(DAMA))).with_seed((st.now as u32) ^ 0x8F2B_419D);
        st.chess = smooth_core::chess::ChessGame::with_score(store::load(&file(CHESS))).with_seed((st.now as u32) ^ 0xC4E5_192F);
        st.parchis = smooth_core::parchis::ParchisGame::with_score(store::load(&file(PARCHIS))).with_seed((st.now as u32) ^ 0x5A8C_713B);
        st.nearby_sharing = util::nearby_sharing();
        st.contrast = util::contrast();
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        st.installed = crate::install::installed();
        media::quiet(&st.cfg.pill.quiet);
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            net: net::start(link.post(Msg::Net), link.post(|()| Msg::Device)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            badges: st.cfg.bar.badges.then(|| badges::start(link.post(Msg::Numbers))),
            keyboard: None,
            desks: None,
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let writer = {
            let link = link.clone();
            store::Writer::new(move |p| link.send(Msg::NotSaved(p.to_path_buf())))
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
            switched: 0,
            microphones: false,
            watched: Default::default(),
            timers: vec![],
            next_track: None,
            unsaved: Unsaved::default(),
            writer,
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            sources: vec![],
            agents: Default::default(),
            unanswered: None,
            blinks: Default::default(),
            hover: None,
            edge: None,
            dropping: false,
            peeked: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            opened: None,
            switch_on: 0,
            finger: None,
            touched: None,
            keyboard: None,
            key_used: false,
            turned: 0,
            steps: Default::default(),
            flipped: None,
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
            xbox: false,
            explorer: taskbar::main_bar(),
            rooms: taskbar::Rooms::now(),
            visible: true,
            looks: 0,
            listening: None,
            mixing: false,
            songs: HashMap::new(),
            wish: String::new(),
            sings: false,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            unpainted: 0,
            told: None,
            tray_click: None,
            tray_hover: Default::default(),
            starting: vec![],
            switch_all: vec![],
            recent: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            theirs: Default::default(),
            bubble: Default::default(),
            output: String::new(),
            banner: Default::default(),
            sketch: None,
            taking: None,
            reveal: false,
            written: None,
            apps_at: None,
            apps_again: vec![],
            config_at,
            devices: Devices { watched: false, fresh: false, next: Instant::now() },
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            started: Instant::now(),
            companion_drag: None,
            last_gaze_cursor: (i32::MIN, i32::MIN),
            last_sound_ms: 0,
            robot_voice: smooth_core::robot_sound::RobotVoice::new(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0xC020_5A1D, |d| d.subsec_nanos() ^ (d.as_secs() as u32) ^ 0xC020_5A1D),
            ),
            phone_watched: false,
            game_wake: Default::default(),
            dimmers: os::dimmer::Dimmers::new(),
            all_monitors: util::monitors(),
            quit: false,
        };
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        crate::clips::sweep(&a.st.stash);
        a.look();
        a.windows();
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        // Everything else arrives while the bar is already there.
        a.banners();
        wins::watch(a.link.post(Msg::Windows));
        wins::watch_xbox(a.link.post(Msg::Xbox));
        os::privacy::watch(a.link.post(Msg::InUse));
        if a.st.cfg.alerts.downloads {
            os::downloads::watch(a.link.post(Msg::Downloaded));
        }
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        let link = a.link.clone();
        // To the very end.
        std::mem::forget(os::files::watch(&util::data_dir(), move || link.send(Msg::DataChanged)));
        a.watch_sources();
        a.refresh_apps();
        os::wallpaper::watch(a.link.post(|()| Msg::DesktopChanged));
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.look_at_keyboard();
        a.look_for_drives();
        a.follow_phone();
        a.companion_ensure_pulse();
        a.arrived();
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
            if self.dirty & topic::TRAY != 0 {
                self.check_tray();
            }
            self.tell();
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
            if self.renew_tip() {
                self.refresh(topic::VIEW);
            }
        }
        if self.peeked.is_some_and(|h| !self.looks_at(h)) {
            self.end_peek();
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        // Scrolling paints on its own, without a refresh.
        self.fetch();
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    /// The pill of an upright bar says in full what has just begun, before it goes on in short.
    fn tell(&mut self) {
        let news = self.st.cfg.bar.edge.upright().then(|| self.st.pill_news()).flatten();
        if news != self.told {
            self.st.told_until = news.is_some().then(|| Instant::now() + TOLD);
            self.told = news;
        }
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        let mut whole = dirty == topic::ALL;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            (failed, whole) = (false, true);
            for s in &mut self.screens {
                failed |= s.refresh(&self.st, self.motion, &self.shown, topic::ALL).is_err();
            }
        }
        if !failed {
            // Others may have been painted while the one that failed was not asked.
            if whole {
                self.unpainted = 0;
            }
        } else if self.unpainted < PAINT_AGAIN {
            // What has changed is forgotten by now, and a page may be half done, so everything starts over.
            self.after(Tick::Restyle, 250 << self.unpainted);
            self.unpainted += 1;
        }
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if let Some(i) = self.written.take().and_then(|k| self.st.agenda(self.st.day).iter().position(|e| e.4 == Some(k))) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal_event(cx, &what, i)
                });
            }
        }
        self.check_focus();
        self.demand();
        self.aim();
        crate::uia::publish(self);
    }

    /// Load the pictures that were missing while painting.
    fn fetch(&mut self) {
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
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
    }

    /// Can one of these islands be seen on some screen? One that found no room there cannot. Next to a game it can, on
    /// another screen.
    fn shows(&self, which: impl Fn(Island) -> bool) -> bool {
        self.visible && self.screens.iter().any(|s| s.side == Side::Here && s.bar.iter().any(|b| which(b.0)))
    }
    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        self.media_keys();
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        if let Some(ms) = measure_every(self.shows(Island::meter), widget.is_some_and(Island::meter), self.game, self.looks) {
            if !self.waiting(Tick::Stats) {
                self.after(Tick::Stats, ms);
            }
        } else {
            self.cancel(Tick::Stats);
            if std::mem::take(&mut self.looks) > 0 {
                let _ = self.to.stats.send(None);
            }
        }
        if !(self.st.cfg.status.seconds && self.st.cfg.status.shows(Symbol::Clock) && self.shows(|i| i == Island::Status)) {
            self.cancel(Tick::Clock);
        } else if !self.waiting(Tick::Clock) {
            self.after(Tick::Clock, 0);
        }
        self.look_at_devices();
        let mixing = match self.panel() {
            Some(What::Quick(Quick::Sound)) => true,
            Some(What::Quick(Quick::Main)) => self.st.mixer,
            Some(What::Home) => self.st.cfg.home.media && self.st.track.is_some(),
            Some(What::Player) => true,
            _ => false,
        };
        if mixing != std::mem::replace(&mut self.mixing, mixing) {
            let _ = self.to.audio.send(audio::Cmd::Watch(mixing));
        }
        let sings = self.sings();
        if sings && !self.sings {
            self.later(Tick::Line, 0);
        } else if let Some(ms) = self.next_line().filter(|_| sings) {
            self.later(Tick::Line, ms);
        } else {
            self.cancel(Tick::Line);
        }
        self.sings = sings;
        let wants_desks = self.visible && (self.st.cfg.bar.desktops_button || self.st.cfg.bar.zone(Island::Desktops).is_some() || self.st.cfg.bar.scrolling == Scrolling::Desktops);
        if !wants_desks {
            self.to.desks = None;
        } else if self.to.desks.is_none() {
            self.to.desks = os::desks::watch(self.link.post(Msg::Desks));
        }
        // The second hand: a running timer, or a song that is being looked at.
        let card = self.music_card();
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64;
            let up = self.st.timer.as_ref().is_some_and(|t| t.counts_up());
            self.after(
                Tick::Second,
                if up {
                    1002 - ms
                } else if ms > 988 || left.is_zero() {
                    1
                } else {
                    ms + 2
                },
            );
        } else if (card || self.progress()) && playing {
            self.after(Tick::Second, 1000);
        }
        let light = self.tells_brightness();
        smooth_platform::indicator::replace(light, || self.link.post(Msg::Brightness));
        // When does what the pill shows run out?
        let now = Instant::now();
        let st = &self.st;
        let ends = [
            st.volume_until,
            st.keyboard_until,
            st.song_until,
            st.told_until,
            st.light.map(|l| l.1),
            st.hint.as_ref().map(|h| h.until),
            st.toast.as_ref().map(|t| t.until),
            st.code.as_ref().map(|c| c.until),
            st.shot.map(|s| s.until),
            st.gives_way(),
        ];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        if let Some(t) = [self.st.volume_hint, self.st.brightness_hint].into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::SliderHint);
            self.at(Tick::SliderHint, t);
        }
        // Also during a game: a screen that it covers shows no wave, and the others are still looked at. While the keys of
        // the music are there, the wave is only away for a moment.
        let wave = self.st.keys.is_some() || self.screens.iter().any(|s| s.has_wave());
        let dance = self.visible && playing && !self.motion.reduced && !self.st.saving() && wave;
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
        let tracks_mouse =
            self.visible && !self.game && !self.snake_has_gaze() && self.st.cfg.bar.zone(Island::Companion).is_some() && self.st.cfg.companion.follow_mouse && !self.st.companion.is_sleeping();
        if !tracks_mouse {
            self.cancel(Tick::CompanionGaze);
        } else if !self.waiting(Tick::CompanionGaze) {
            let now_ms = self.started.elapsed().as_millis() as u64;
            let delay = if self.st.companion.is_watching_cursor(now_ms) { 75 } else { 600 };
            self.after(Tick::CompanionGaze, delay);
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::StartGroup => self.arm_start_group(),
            Tick::Minute => {
                let was = std::mem::replace(&mut self.st.now, util::local_now());
                let was_day = was.div_euclid(86_400);
                self.remind(was);
                self.dirty |= topic::CLOCK | topic::AGENDA;
                if self.st.now.div_euclid(86_400) != was_day {
                    self.dirty |= topic::GITHUB;
                    if !self.st.cfg.feeds.github.is_empty() {
                        self.later(Tick::Github, 0);
                    }
                }
                self.power();
                self.look_at_keyboard();
                self.screen_time();
                self.expire_clips();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Clock => {
                self.st.now = util::local_now();
                self.dirty |= topic::SECOND;
                // Right when the second changes, or the clock would now and then skip one.
                let into = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis());
                self.after(Tick::Clock, 1005 - into as u64);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| t.over()) {
                    self.timer_done();
                }
                let song = self.progress() || self.music_card();
                self.dirty |= topic::TIMER | if song { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                self.looks = self.looks.saturating_add(1);
                let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(i)) => Some(*i),
                    _ => None,
                };
                let (disk, gpu) = (self.shows(|i| i == Island::Disk), self.shows(|i| i == Island::Gpu));
                let (disks, card) = (widget == Some(Island::Disk), widget == Some(Island::Gpu));
                let ask = stats::Ask {
                    disks: disks || disk,
                    disk_activity: disks || disk && self.st.cfg.bar.disk == DiskShows::Activity,
                    adapter: self.st.cfg.bar.adapter.clone(),
                    gpu: card || gpu,
                    card: self.st.cfg.bar.card.clone(),
                    celsius: card || gpu && self.st.cfg.bar.gpu == GpuShows::Temperature,
                    top: match widget {
                        Some(Island::Memory) => Some(stats::By::Memory),
                        Some(Island::Cpu) => Some(stats::By::Cpu),
                        Some(Island::Gpu) => Some(stats::By::Gpu),
                        _ => None,
                    }
                    .map(|by| (by, self.st.wins.iter().map(|w| w.pid).collect())),
                };
                let _ = self.to.stats.send(Some(ask));
            }
            Tick::Song => {
                let t = self.next_track.take();
                self.track(t);
            }
            Tick::Pill => {
                let now = Instant::now();
                // A card stays while it is pointed at.
                if let (Some(t), Some((_, Slot::Note, _))) = (&mut self.st.toast, self.hover) {
                    t.until = t.until.max(now + Duration::from_secs(1));
                }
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
                self.dirty |= topic::PILL | topic::NOTES;
                if self.game {
                    self.leave_to_game();
                }
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Banner => {
                if self.banner.missed() {
                    wins::let_banner();
                }
            }
            Tick::Level => self.level(),
            Tick::Rested => crate::uia::publish(self),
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
                // Win+Shift+Arrow moves a window to another screen without a word.
                let own = self.screens.len() > 1 && self.st.cfg.bar.apps_on != AppsOn::Everywhere;
                if own && self.st.wins.iter().any(|w| wins::monitor_of(w.hwnd) != w.monitor) {
                    self.windows();
                }
                self.look_around();
                // Explorer does not always say so when a strip is gone.
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
                if self.to.keyboard.is_some() {
                    // Over a program that runs as administrator no keys are heard.
                    self.look_at_keyboard();
                }
                self.companion_wake_if_active();
                self.after(Tick::Look, self.pause());
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Peek => self.peek_now(),
            Tick::Line => self.dirty |= topic::MEDIA,
            Tick::Lyrics => self.ask_lyrics(),
            // Nothing may change between press and release.
            Tick::Keys if !matches!(self.grab, crate::input::Grab::None) => self.after(Tick::Keys, 140),
            Tick::Keys => {
                if let Some((monitor, width)) = self.over_music() {
                    self.st.keys = Some(Keys { monitor, width, hold: false });
                    self.dirty |= topic::PILL;
                }
            }
            Tick::Unhover => {
                if self.soft {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                // A window may have come into the corner by now.
                self.look_around();
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hold => self.finger_held(),
            Tick::Hop => self.hop(),
            Tick::GameWake => self.settle_game_wake(),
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
                    jobs::files(&self.link, q, self.st.cfg.search.everything);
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
            Tick::Night => {
                if let Some(on) = self.st.night {
                    os::night::switch(on);
                }
                self.st.night = os::night::get();
                self.dirty |= topic::POWER;
            }
            Tick::Devices => {
                let _ = self.to.net.send(net::Cmd::Devices);
                // A headset only tells its battery some time after it has connected.
                let secs = if std::mem::take(&mut self.devices.fresh) { 15 } else { 600 };
                self.devices.next = Instant::now() + Duration::from_secs(secs);
                self.look_at_devices();
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t, self.st.cfg.weather.air);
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
                    // On the bar it is looked at all the time.
                    let minutes = if self.st.cfg.bar.zone(Island::Github).is_some() { 15 } else { 60 };
                    self.after(Tick::Github, minutes * 60_000);
                }
            }
            Tick::Limits => {
                let by = match self.panel() {
                    Some(What::Widget(Island::Ai) | What::Settings(Page::Ai)) => Audience::Panel,
                    _ if self.shows(|i| i == Island::Ai) => Audience::Bar,
                    _ => Audience::Nobody,
                };
                jobs::limits(&self.link, &self.st.cfg.ai, by);
                self.after(Tick::Limits, if self.st.cfg.bar.zone(Island::Ai).is_some() { 60_000 } else { 600_000 });
            }
            Tick::Agents => {
                Maker::ALL.into_iter().for_each(|by| self.look_at_agents(by));
                if self.st.cfg.alerts.any_agents() {
                    self.after(Tick::Agents, self.pause());
                }
            }
            Tick::Update => {
                if self.st.cfg.general.updates {
                    if !self.st.update.busy() {
                        crate::update::look(&self.link);
                    }
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Reread => self.reread(),
            Tick::Restyle => self.restyle(),
            // Everything is built anew for another size, which would pull a slider from under the pointer.
            Tick::Settled if matches!(self.grab, crate::input::Grab::Slide(..)) => self.after(Tick::Settled, 300),
            Tick::Settled => {
                if let Some(size) = self.st.size.take() {
                    self.set(|c| c.general.size = size);
                }
                self.reserve();
                self.look_around();
            }
            Tick::Display => self.rebuild(),
            // Not while Explorer still has a screen to go.
            Tick::Rooms if !taskbar::calm(Duration::from_millis(100)) => self.after(Tick::Rooms, 100),
            Tick::Rooms => self.rooms.follow(),
            Tick::Drives => self.look_for_drives(),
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
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_) | What::Widget(Island::Tray))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
            Tick::Start => self.replace_start(),
            Tick::Answer => {
                if let Some((id, _)) = self.unanswered.take().filter(|u| u.1 == wins::foreground()) {
                    self.bring_any(&id);
                }
            }
            Tick::Blinks => {
                if self.blinks.rest(Instant::now()) {
                    self.after(Tick::Blinks, REST.as_millis() as u64);
                }
                let blinks = &self.blinks;
                self.st.blinking.retain(|_, i| blinks.on(&(i.hwnd, i.uid)));
                self.dirty |= topic::APPS;
            }
            Tick::CompanionAnim => self.companion_anim(),
            Tick::CompanionGaze => self.companion_gaze_poll(),
            Tick::CompanionPulse => self.companion_pulse(),
            Tick::CompanionReset => self.companion_reset(),
            Tick::CompanionHold => self.companion_hold(),
            Tick::CompanionXo => self.companion_xo_bot_move(),
            Tick::CompanionSnake => self.companion_snake_tick(),
            Tick::CompanionDama => self.companion_dama_bot_move(),
            Tick::CompanionChess => self.companion_chess_bot_move(),
            Tick::CompanionParchis => self.companion_parchis_bot_step(),
            Tick::SliderHint => {
                let now = Instant::now();
                if self.st.volume_hint.is_some_and(|t| t <= now) {
                    self.st.volume_hint = None;
                }
                if self.st.brightness_hint.is_some_and(|t| t <= now) {
                    self.st.brightness_hint = None;
                }
                self.dirty |= topic::SOUND | topic::POWER;
            }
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
                // SPI_SETWORKAREA
                if what == 0x2F && !self.run.trial {
                    self.later(Tick::Rooms, 200);
                }
                let dark = util::all_dark();
                if std::mem::replace(&mut self.st.all_dark, dark) != dark {
                    self.dirty |= topic::POWER;
                }
                let (look, contrast) = (util::system_look(), util::contrast());
                if (look, contrast) != (self.st.look, self.st.contrast) {
                    (self.st.look, self.st.contrast) = (look, contrast);
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.region();
                self.look_at_keyboard();
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Plugged => self.after(Tick::Drives, 500),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.device_came(3000);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.look_at_keyboard();
                self.dirty |= topic::CLOCK;
                if on {
                    self.after(Tick::Display, 1500);
                    self.after(Tick::Look, 0);
                    if self.st.cfg.alerts.any_agents() {
                        self.after(Tick::Agents, 0);
                    }
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Saver(bit, on) => {
                let was = self.st.saving();
                self.st.saver = self.st.saver & !bit | if on { bit } else { 0 };
                if self.st.saving() != was {
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
            }
            Ev::Plan => {
                let _ = self.to.power.send(power::Pick::Refresh);
            }
            Ev::Brightness(v) => {
                let was = self.st.bright.replace(v);
                smooth_platform::indicator::told(v, was.is_some_and(|b| b != v));
                // The slider in the panel follows.
                if matches!(self.panel(), Some(What::Quick(_))) && !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    let _ = self.to.light.send(power::Cmd::Refresh);
                }
                if was.is_none() {
                    self.dirty |= topic::VIEW;
                }
            }
            Ev::Explorer => {
                // Each of our windows hears this, and also when the tray asks programs for their icons. Every strip that is
                // given back and asked for again moves maximised windows and the icons of the desktop.
                let now = taskbar::main_bar();
                if now != 0 && std::mem::replace(&mut self.explorer, now) != now {
                    smooth_platform::indicator::wake();
                    // A new taskbar knows nothing about the old one, nor about our strips.
                    if !self.run.trial {
                        taskbar::cover_again();
                    }
                    for s in &mut self.screens {
                        s.forget_strip();
                    }
                    self.reserve();
                }
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save_now();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, load, at, files, pictures, text) => self.dropped(h, load, at, files, pictures, text),
            Ev::Drag(h, load, at) => self.dragged(h, load, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        /// The title or the icon of a window is another one.
        const REDRAW: u32 = 6;
        const FLASH: u32 = 0x8006;
        const LANGUAGE: u32 = 8;
        if code == LANGUAGE {
            return self.look_at_keyboard();
        }
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&self.st.icon_of(&id, h), Poke::Hop(LEAP));
                    self.flashes(&id);
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            // Nothing of ours goes above what has just taken the whole screen: a game may lose it again over that.
            let full = wins::fullscreen(wins::foreground());
            for s in self.screens.iter().filter(|s| full != Some(s.m.id)) {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        // Some programs count in their title, many times a second. A window that is not known yet cannot wait: it may have
        // had no title until now.
        let only_words = code == REDRAW && self.st.owner.contains_key(&h);
        self.after(Tick::Windows, if only_words { 500 } else { 40 });
    }
    /// How long until the next look at something that does not say when it changes. While nobody can see the screen that
    /// is seldom, but not never.
    fn pause(&self) -> u64 {
        if self.visible {
            2000
        } else {
            30_000
        }
    }
    /// One has connected or left, or may have. See to it after `ms`.
    fn device_came(&mut self, ms: u64) {
        (self.devices.next, self.devices.fresh) = (Instant::now() + Duration::from_millis(ms), true);
        self.cancel(Tick::Devices);
        self.look_at_devices();
    }
    /// The rings for batteries hear at once who comes and goes. What is left in them is read now and then, while they are seen.
    fn look_at_devices(&mut self) {
        let on = self.st.cfg.status.devices && self.visible;
        if on != self.devices.watched {
            (self.devices.watched, self.devices.next) = (on, Instant::now());
            let _ = self.to.net.send(net::Cmd::WatchDevices(on));
        }
        if on && self.shows(|i| i == Island::Status) && !self.game {
            self.at(Tick::Devices, self.devices.next);
        } else {
            self.cancel(Tick::Devices);
        }
    }
    /// See what is plugged in, if anybody wants to know.
    fn look_for_drives(&self) {
        if self.st.cfg.quick.drives {
            jobs::drives(&self.link);
        }
    }
    /// See what the window in front is typed into with, if anybody can see the answer.
    pub fn look_at_keyboard(&mut self) {
        let on = self.st.cfg.status.keyboard != Shows::Never && self.st.cfg.status.names_keyboard(&keyboard::ids());
        let seen = on && self.visible && (!self.game || self.st.cfg.status.keyboard_pill);
        let two_ways = self.st.keyboard.layouts.iter().any(|l| smooth_core::keyboard::writes_two_ways(l.id));
        keys::LANGUAGE.store(seen as u8 + (seen && two_ways) as u8, Relaxed);
        if !on {
            if self.to.keyboard.take().is_some() {
                self.st.keyboard = Default::default();
                self.dirty |= topic::KEYBOARD;
            }
            return;
        }
        if seen {
            // Our menu or non-typing panel has the keyboard only for a moment, and is about the window behind it.
            let window = if (self.shown.menu.is_some() || (self.shown.panel.is_some() && self.st.field.is_none())) && self.before != 0 { self.before } else { wins::foreground() };
            self.ask_keyboard(keyboard::Ask::Look(window));
        }
    }
    fn ask_keyboard(&mut self, a: keyboard::Ask) {
        let to = self.to.keyboard.get_or_insert_with(|| keyboard::start(self.link.post(Msg::Keyboard)));
        let _ = to.send(a);
    }
    /// Let a window type with another layout.
    pub fn type_with(&mut self, window: isize, id: isize) {
        self.ask_keyboard(keyboard::Ask::Choose(window, id));
    }
    /// The next one for the window in front, or the one before.
    pub fn next_layout(&mut self, by: i32) {
        self.ask_keyboard(keyboard::Ask::Next(wins::foreground(), by));
    }
    fn typed_with(&mut self, now: keyboard::Now) {
        let was = std::mem::replace(&mut self.st.keyboard, now);
        let now = &self.st.keyboard;
        // Another window may well have another language. That is no news, only a change is.
        if self.st.cfg.status.keyboard_pill && was.id != 0 && was.id != now.id && was.window == now.window {
            let name = now.layout().map_or(String::new(), |l| l.name.clone());
            self.st.hush();
            self.st.keyboard_until = Some(Instant::now() + Duration::from_millis(1500));
            self.dirty |= topic::PILL;
            if self.game {
                self.leave_to_game();
            }
            crate::uia::announce(self, &name);
        }
        if self.st.keyboard.refused {
            self.say(tr("Keyboard language"), tr("That did not work"));
        }
        self.dirty |= topic::KEYBOARD;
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
    /// Tell Windows where the icons of the windows are, so that they go there when they are minimised.
    fn aim(&self) {
        let ours = self.st.cfg.general.replace_taskbar && !self.run.trial && self.visible && !self.game;
        let at = |w: &wins::Win| {
            let monitor = if self.st.cfg.bar.all_screens { w.monitor } else { self.st.main };
            let icon = self.screens.iter().find(|s| s.m.id == monitor)?.icon(self.st.owner.get(&w.hwnd)?)?;
            Some((w.hwnd, icon))
        };
        win::aim(self.st.wins.iter().filter(|_| ours).filter_map(at).collect());
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        // It was pressed, so at least it has to come back.
        let p = if self.st.cfg.bar.hop { p } else { Poke::Up };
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
        let front = wins::foreground();
        let h = wins::root_owner(front);
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        // A window can belong to another one and still have a place of its own in the list.
        let own = self.st.wins.iter().any(|w| w.hwnd == front);
        smooth_core::tasks::used(&mut self.recent, if own { front } else { h });
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            if let Some(id) = self.st.owner.get(&h) {
                self.st.blinking.remove(id);
            }
            self.dirty |= topic::APPS;
        }
        // The time goes to the browser, not to a profile that may be gone tomorrow.
        self.used.0 = self.st.owner.get(&h).map(|id| self.st.profile(id).map_or(id, |p| &p.app).clone()).unwrap_or_default();
    }

    fn track(&mut self, t: Option<media::Track>) {
        let was_music = self.st.track.as_ref().is_some_and(Self::is_companion_music);
        let st = &mut self.st;
        match t.as_ref().and_then(|t| t.cover.as_ref()) {
            Some(p) if st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, p)) => {}
            Some(p) => {
                let tint = smooth_core::color::accent(&p.rgba());
                st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
            }
            None => st.cover = None,
        }
        // Whoever points at the pill sees the song, and it is not to jump under the pointer.
        let fullscreen = self.game || !self.covered.is_empty();
        let full_song = fullscreen
            .then(|| {
                let was = st.track.as_ref()?;
                let is = t.as_ref().filter(|x| st.heard(x))?;
                let music = smooth_core::companion::is_music_track(&is.app, &is.title, &is.artist, is.duration, is.can_next || is.can_prev)
                    || smooth_core::companion::is_music_track(&was.app, &was.title, &was.artist, was.duration, was.can_next || was.can_prev);
                if !music {
                    return None;
                }
                if (&was.title, &was.artist, &was.app) != (&is.title, &is.artist, &is.app) {
                    is.playing.then_some(Duration::from_millis(2500))
                } else {
                    (was.playing != is.playing).then_some(Duration::from_millis(1500))
                }
            })
            .flatten();
        let woke_song = if let Some(d) = st.song_news(t.as_ref()).or(full_song).filter(|_| st.keys.is_none()) {
            st.song_until = Some(Instant::now() + d);
            for s in &self.screens {
                s.land(Island::Pill, self.motion);
            }
            true
        } else {
            false
        };
        st.silent = t.as_ref().filter(|t| !t.playing).map(|_| st.silent.unwrap_or_else(Instant::now));
        st.track = t;
        let is_music = self.st.track.as_ref().is_some_and(Self::is_companion_music);
        if was_music != is_music {
            self.companion_music_change(is_music);
        }
        self.dirty |= topic::MEDIA;
        if woke_song {
            self.dirty |= topic::PILL;
            if self.game {
                self.leave_to_game();
            }
        }
        self.lyrics();
        if self.st.track.is_none() && self.panel() == Some(&What::Player) {
            self.close(false);
        }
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
                if st.between_songs(t.as_ref(), self.shown.panel.is_some() || st.keys.is_some()) {
                    self.next_track = t;
                    self.after(Tick::Song, 350);
                } else {
                    self.cancel(Tick::Song);
                    self.track(t);
                }
            }
            Msg::Songs(key, found) => {
                if found.is_some() {
                    self.songs.insert(key, found);
                } else {
                    self.songs.remove(&key);
                    if self.st.music().is_some_and(|t| song_key(t) == key) {
                        // Not at once, or a server in trouble would hear from us all the time.
                        self.wish = key;
                        self.later(Tick::Lyrics, 60_000);
                    }
                }
                self.lyrics();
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
            Msg::Sound(mut s) => {
                let louder = s.stepped.take().and_then(|(exe, v)| Some((st.owner.get(&st.wins.iter().find(|w| w.exe == exe)?.hwnd)?.clone(), v)));
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    smooth_platform::indicator::volume_ends(s.volume <= 0.0 || s.volume >= 1.0);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    // The first news only says how things are.
                    let there = std::mem::replace(&mut self.output, self.st.sound.device.clone());
                    if let Some(d) = self.st.sound.devices.iter().find(|d| !there.is_empty() && d.id != there && d.id == self.st.sound.device) {
                        let (glyph, name) = (if d.headphones { g::HEADPHONES } else { g::SPEAKER }, d.name.clone());
                        self.hint(glyph, &name, "");
                    }
                    if turned && self.bubble.1.volume(Instant::now()) {
                        self.instead_of_bubble();
                    }
                }
                if louder.is_some() {
                    self.volume_shown();
                    self.st.louder = louder;
                }
            }
            // One connection is reported many times.
            Msg::Device => self.device_came(1500),
            Msg::Brightness(v) => {
                if self.tells_brightness() {
                    self.brightness_shown(v);
                }
            }
            Msg::Net(mut n) => {
                if n.switched != self.switched {
                    n.keep_switches(&st.net);
                }
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(mut v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    self.all_monitors = util::monitors();
                    for s in &mut v {
                        if s.software {
                            let key = st.displays.iter().find(|d| d.monitor == s.monitor).map_or(s.name.as_str(), |d| d.key.as_str());
                            s.level = st.cfg.quick.software_level(key);
                        }
                    }
                    st.screens = v;
                    self.sync_dimmers();
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans)) => {
                if (st.mode, &st.plans) != (mode, &plans) {
                    (st.mode, st.plans) = (mode, plans);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Xbox(on) => {
                if self.xbox != on {
                    self.xbox = on;
                    self.reserve();
                    self.look_around();
                }
            }
            // It may still be on its way when nobody wants to know any more.
            Msg::Keyboard(now) if self.to.keyboard.is_some() => self.typed_with(now),
            Msg::Keyboard(_) => {}
            Msg::Desks(d) => {
                self.st.desks = d;
                self.dirty |= topic::APPS;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Numbers(n) => {
                st.numbers = n;
                self.dirty |= topic::APPS;
            }
            Msg::NotSaved(p) => self.not_saved(&p),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                self.replace_start();
                self.look_at_keyboard();
                if self.game {
                    self.after(Tick::Windows, 40);
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Banner) => {
                self.to.notes(notify::Cmd::Look);
                if self.banner.shown(Instant::now()) {
                    wins::let_banner();
                }
                self.later(Tick::Banner, 2500);
            }
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble();
                }
            }
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                let was = views::bar::meters(st);
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                st.gpu.next(s.gpus.iter().map(|g| (g.id, g.load)), 60);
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
                // A curve always moves on, and a panel shows more than the bar.
                self.dirty |= if matches!(self.shown.panel.as_ref().map(|p| &p.what), Some(What::Widget(_))) {
                    topic::STATS
                } else {
                    views::bar::meters(st).iter().zip(&was).filter(|(now, was)| now != was).fold(views::bar::curves(st), |all, (m, _)| all | m.0)
                };
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Brought(all, text) => self.brought(all, text),
            Msg::Downloaded(d) => self.downloaded(d),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Unheard(id) => {
                self.unanswered = None;
                self.show(&id);
            }
            Msg::NotOpened(name) => self.say(tr("That did not work"), &name),
            Msg::Dropped(all, after) => self.pin_dropped(&all, after.as_deref()),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::StartPins(v) => {
                let v = v.unwrap_or_default();
                if v.is_empty() {
                    return self.say(tr("That did not work"), tr("Windows does not tell what is pinned there"));
                }
                let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
                let shared = shared(&st.apps);
                let ids: Vec<String> = v.iter().map(|p| smooth_core::tasks::mend_pin(&p.id, &v, &apps, &shared)).collect();
                // The pins of the bar, which Start shows until it has its own, are on the bar anyway.
                self.set(|c| {
                    let pins = c.bar.start_pins.get_or_insert_default();
                    ids.iter().for_each(|id| pins.set_pin(id, true));
                });
                self.say(tr("The pins are in Start now"), "");
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone = st.apps.iter().filter(|a| !v.iter().any(|b| b.id == a.id));
                // Before Windows knew a new app there was at best the icon of its window to be had. The first list
                // is no news, though: only what could not be found comes again.
                let first = st.apps.is_empty();
                let new = v.iter().filter(|a| !st.apps.iter().any(|b| b.id == a.id));
                let new = new.filter(|a| !first || matches!(st.icons.borrow().get(&a.id), Some(None)));
                let other: Vec<String> = gone.chain(new).map(|a| a.id.clone()).collect();
                if !other.is_empty() {
                    st.icons.borrow_mut().retain(|k, _| !other.contains(k));
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            // Whoever writes may not be done yet.
            Msg::DataChanged => self.after(Tick::Reread, 300),
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&pair(tr("That did not work"), name), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let bar = st.pins().contains(&id).then(|| st.pins().to_vec());
                if st.cfg.bar.start_pins.as_ref().is_some_and(|v| v.contains(&id)) || bar.is_some() {
                    self.set(|c| {
                        if let Some(start) = &mut c.bar.start_pins {
                            start.set_pin(&id, false);
                        }
                        if let Some(mut pins) = bar {
                            pins.retain(|p| *p != id);
                            c.bar.pins = Some(pins);
                        }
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
            Msg::Documents(turn, files) => {
                if jobs::DOCUMENTS.counts(turn) && self.shown.menu.is_some() && !files.is_empty() {
                    st.jumps.insert(0, Group { title: tr("Recent").into(), jumps: smooth_core::jumps::documents(files) });
                    self.dirty |= topic::VIEW;
                }
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Reads(yes) => {
                st.reads = Some(yes);
                self.dirty |= topic::LISTS;
            }
            Msg::Words(found) => self.words(found),
            Msg::Weather(turn, _) if !jobs::WEATHER.counts(turn) => {}
            Msg::Towns(turn, _) | Msg::Here(turn, _) if !jobs::TOWNS.counts(turn) => {}
            Msg::Events(turn, _) if !jobs::CALENDARS.counts(turn) => {}
            Msg::Github(turn, _) if !jobs::GITHUB.counts(turn) => {}
            Msg::Weather(_, w) => match w {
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
            Msg::Here(_, Some((lat, lon))) => {
                let town = smooth_core::feeds::Town { name: tr("Where I am").into(), region: String::new(), lat, lon };
                self.set(|c| c.weather.town = Some(town));
            }
            Msg::Here(..) => self.say(tr("Windows does not tell where you are"), tr("Allow location access for desktop apps")),
            Msg::Towns(_, v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(_, v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(_, v) => {
                if st.github != v {
                    st.github = v;
                    self.dirty |= topic::GITHUB;
                }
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
            // Not at once, as many write in pieces.
            Msg::MoreLimits => self.after(Tick::Limits, 1000),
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
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(by, now, files) => {
                if st.cfg.alerts.of(by) != Agents::Off {
                    self.agents[by as usize].files = files;
                    self.agents(by, now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                let other = replace_pictures(&mut st.desktops, small);
                let glass = replace_pictures(&mut self.walls, blurred);
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                if other {
                    self.dirty |= topic::WALL;
                }
            }
            Msg::DesktopChanged => self.wallpaper(),
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
                if id == crate::views::bar::START {
                    c.bar.start_button = StartButton::Picture;
                }
            }),
            Msg::ChosenTool(t, path) => self.set(move |c| *c.tools.slot(t) = path.clone()),
            Msg::Kept(Ok(())) => self.say(tr("The settings are saved"), ""),
            Msg::Kept(Err(e)) => self.say(tr("That did not work"), &e),
            Msg::Loaded(None) => self.say(tr("That did not work"), tr("This file does not hold settings of Smooth")),
            Msg::Loaded(Some(new)) => {
                // Which programs start is not for a file to say that may come from somebody else.
                self.set(|c| {
                    let general = smooth_core::config::General { welcomed: c.general.welcomed, ..new.general.clone() };
                    *c = Config { general, tools: std::mem::take(&mut c.tools), ..*new };
                });
                self.say(tr("The settings are loaded"), "");
            }
            Msg::Picked(p) => self.picked(p),
            Msg::Drives(d) => {
                if self.st.drives != d {
                    self.st.drives = d;
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Ejected(d, done) => {
                self.st.ejecting.retain(|n| *n != d.number);
                self.dirty |= topic::POWER;
                if done {
                    self.st.drives.retain(|x| x.number != d.number);
                    self.say(tr("Safe to remove"), &d.name());
                } else {
                    self.say(tr("Could not be ejected"), &tr("Something on {} may still be open").replace("{}", &d.name()));
                }
                self.after(Tick::Drives, 500);
            }
            Msg::Recycled(what) => self.say(tr("Moved to the Recycle Bin"), &what),
            Msg::Phone(p, pictures) => {
                st.phone = p;
                st.phone_pictures = pictures.into_iter().map(|p| p.map(|p| Bitmap::new(p.w, p.h, p.bgra))).collect();
                self.dirty |= topic::PHONE;
            }
            Msg::Parcel(h, parcel) => self.share(h, parcel),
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
                self.companion_play_sound(if ok { smooth_core::robot_sound::RobotCue::Happy } else { smooth_core::robot_sound::RobotCue::GameNervous }, false);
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

    /// What goes by the region of Windows: the digits that belong to the language there, and the day a week begins with.
    fn region(&mut self) {
        let zero = util::zero_digit(smooth_core::i18n::language_code()).unwrap_or(smooth_core::i18n::zero());
        let week = std::mem::replace(&mut self.st.week, util::first_day());
        if self.gfx.shared.set_locale(smooth_core::i18n::tag(), zero) || week != self.st.week {
            self.dirty |= topic::ALL;
        }
    }
    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let sys = self.st.look;
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&self.st.cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.region();
        self.st.rtl = smooth_core::i18n::rtl();
        let cfg = &self.st.cfg;
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            // The file can say any colour, also one that would be lost on dark glass.
            c => Color::parse(c).map(|c| if dark { smooth_core::color::readable(c) } else { c }),
        };
        let accent = accent.unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm || self.st.saving() { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !self.st.moves(),
        };
        let round = cfg.bar.round_icons;
        self.st.colour(dark, accent);
        let dark = self.st.pal.dark;
        if (crate::icons::LIGHT.swap(!dark, Relaxed) == dark) | (crate::icons::ROUND.swap(round, Relaxed) != round) {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.tray_pictures();
    }
    /// Without transparency in Windows there is nothing to blur, and a contrast theme wants a plain background.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.contrast.is_some() || self.st.cfg.look.glass == Glass::Solid
    }
    fn wallpaper_glass(&self) -> bool {
        self.st.cfg.look.glass == Glass::Wallpaper || (self.st.cfg.look.glass == Glass::Live && (!util::live_glass() || self.st.saving()))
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
        let glass = self.wallpaper_glass();
        // The accent colour needs the main screen only.
        let n = if glass || self.st.cfg.bar.zone(Island::Wallpaper).is_some() { self.screens.len() } else { 1 };
        let v = self.screens.iter().take(n).map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect();
        jobs::wallpaper(&self.link, v, glass);
    }

    /// The screens that get a bar. Notes on the way which ones there are to choose from.
    fn monitors(&mut self) -> Vec<util::Monitor> {
        let all = util::monitors();
        let displays = Display::list(&all, &util::monitor_names());
        if self.st.displays != displays {
            self.st.displays = displays;
            self.dirty = topic::ALL;
        }
        match self.run.screens {
            0 => self.with_bar(&self.st.cfg).into_iter().map(|n| all[n].clone()).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn with_bar(&self, c: &Config) -> Vec<usize> {
        c.bar.bars(&self.st.displays.iter().map(|d| d.key.as_str()).collect::<Vec<_>>())
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        // A game that changes the resolution brings us here while it has the screen.
        let full = wins::fullscreen(wins::foreground());
        for m in self.monitors() {
            let game = self.game && taken(full.as_slice(), m.id);
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m, full == Some(m.id), game)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        self.st.bars = self.screens.iter().map(|s| s.m.id).collect();
        self.all_monitors = util::monitors();
        self.sync_dimmers();
        // The one that told may be gone.
        self.st.told_on = None;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::External(self.st.cfg.quick.external_brightness));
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
                s.settle();
            }
            return;
        }
        self.start_over();
        // The screens may still be waking up.
        self.after(Tick::Display, 2000);
    }
    pub fn start_over(&mut self) {
        self.end_peek();
        (self.shown, self.hover, self.edge, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None, None);
        self.st.keys = None;
        self.grab = crate::input::Grab::None;
        self.st.pin_drag = None;
        self.st.start_folder = None;
        self.cancel(Tick::StartGroup);
        self.st.tray_drag = None;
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

    /// The words that go with what is playing, as far as they are known. Who skips through a list wants none of them, so
    /// nobody is asked before a song has played for a moment.
    fn lyrics(&mut self) {
        let song = self.st.music().filter(|t| self.st.cfg.pill.lyrics && t.duration > 0.0);
        let found = song.and_then(|t| Some((self.songs.get(&song_key(t))?, t.duration)));
        let lines = found.and_then(|(all, length)| Some(lyrics::pick(all.as_ref()?, length).map_or_else(|| [].into(), |s| s.lines.clone())));
        let wish = song.filter(|t| found.is_none() && t.playing && !self.run.hands_off).map(song_key).unwrap_or_default();
        if wish != self.wish {
            self.cancel(Tick::Lyrics);
            if !wish.is_empty() {
                self.after(Tick::Lyrics, 1200);
            }
            self.wish = wish;
        }
        if lines != self.st.lyrics {
            self.st.lyrics = lines;
            self.dirty |= topic::MEDIA;
        }
    }
    /// Once for each song.
    fn ask_lyrics(&mut self) {
        let key = std::mem::take(&mut self.wish);
        let Some(t) = self.st.music().filter(|t| song_key(t) == key) else { return };
        let url = lyrics::address(&t.title, &t.artist, t.duration);
        if self.songs.len() > 200 {
            self.songs.clear();
        }
        self.songs.insert(key.clone(), if url.is_some() { None } else { Some(vec![]) });
        if let Some(url) = url {
            jobs::songs(&self.link, key, url);
        }
        self.lyrics();
    }
    /// Whether a panel with the music card is open.
    pub fn music_card(&self) -> bool {
        matches!(self.panel(), Some(What::Home | What::Player))
    }
    fn sings(&self) -> bool {
        let read = self.music_card() && self.st.tab == Tab::Lyrics;
        let shown = self.sees_music() && crate::views::singing(&self.st);
        (read || shown) && self.st.music().is_some_and(|t| t.playing)
    }
    fn next_line(&self) -> Option<u64> {
        let now = self.st.music()?.now();
        let next = self.st.lyrics.as_ref()?.iter().find(|l| l.at > now)?;
        Some(((next.at - now) * 1000.0) as u64 + 5)
    }
    /// Can music be seen in the pill of some screen? Next to a game it can, on another one.
    fn sees_music(&self) -> bool {
        self.visible && self.screens.iter().any(|s| s.side.shows(Island::Pill) && self.st.pill(s.m.id) == Pill::Media)
    }
    /// Whether somebody can see in the pill how far the song is.
    fn progress(&self) -> bool {
        self.st.cfg.pill.progress && self.sees_music()
    }
    /// The screen where the pointer is on music in the pill, and how wide that is. On an upright bar the pill has more to
    /// say than there is room for, whatever it is.
    fn over_music(&self) -> Option<(isize, f32)> {
        let (win, slot @ Slot::Bar(Island::Pill), _) = self.hover? else { return None };
        let s = self.screens.iter().find(|s| s.input == win)?;
        let f = s.surface(slot).filter(|f| f.what == What::Island(Island::Pill))?;
        let what = self.st.pill(s.m.id);
        if s.edge.upright() {
            return matches!(what, Pill::Media | Pill::Timer | Pill::Next(..) | Pill::Agents).then(|| (s.m.id, bar::pill_width(&self.st, &self.gfx.shared, s.ctx)));
        }
        (self.st.cfg.pill.keys && what == Pill::Media).then_some((s.m.id, f.rect.w))
    }
    /// Its keys come when the pointer rests there, not when it passes by, and go with it.
    pub fn media_keys(&mut self) {
        match (self.over_music(), self.st.keys) {
            (Some(o), Some(k)) if o.0 == k.monitor => {}
            (None, None) => self.cancel(Tick::Keys),
            (_, Some(_)) => {
                self.st.keys = None;
                self.dirty |= topic::PILL;
            }
            (Some(_), None) if !self.waiting(Tick::Keys) => self.after(Tick::Keys, 140),
            _ => {}
        }
    }
    /// Show for a moment that something small has changed.
    pub fn hint(&mut self, glyph: char, what: &str, how: &'static str) {
        if self.st.cfg.pill.changes {
            self.st.hush();
            self.st.hint = Some(Hint { glyph, what: what.into(), how, until: Instant::now() + Duration::from_millis(1800) });
            self.dirty |= topic::PILL;
        }
    }
    /// Whether the pill shows the brightness, and not Windows. That needs a bar that can be seen: on the lock screen there is none.
    fn tells_brightness(&self) -> bool {
        self.st.cfg.pill.brightness && self.st.bright.is_some() && self.visible && !self.run.trial && !self.screens.is_empty()
    }
    /// Something other than the keys has changed the volume, and Windows is about to say so.
    fn instead_of_bubble(&mut self) {
        // Whoever leaves the volume keys to Windows wants its bubble; otherwise replace it even over games.
        if keys::VOLUME.load(Relaxed) {
            wins::hide_bubble(self.bubble.0);
            self.volume_shown();
        }
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        keys::THEIR_START.store(self.st.cfg.search.windows_start, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::SAME_APP.store(alt_tab && self.st.cfg.switcher.same_app, Relaxed);
        let media = !self.run.trial && g.media_keys;
        keys::VOLUME.store(media, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::SEARCH.store(g.search_key, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        let locks = self.st.cfg.pill.changes;
        keys::LOCKS.store(on && locks, Relaxed);
        let companion = self.st.cfg.bar.zone(Island::Companion).is_some();
        keys::COMPANION.store(on && companion, Relaxed);
        let companion_hud = !self.run.trial && companion;
        keys::COMPANION_HUD.store(companion_hud, Relaxed);
        let lang_keys = !self.run.trial && self.st.cfg.status.keyboard_pill && self.st.cfg.status.keyboard != Shows::Never;
        if win_only || alt_tab || media || companion_hud || lang_keys || on && (g.win_key || clips || locks) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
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
            self.tray_hover.end();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
            self.st.badges.clear();
            self.st.progress.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        // Nothing else tells that a window was maximised by its button. A hidden bar at the top or the right has to know it
        // too, to leave the window in front its buttons.
        let follow = |h: Hide| h == Hide::Covered || h == Hide::Always && matches!(c.bar.edge, Edge::Top | Edge::Right);
        wins::FOLLOW.store(c.bar.backing == Backing::Filled || self.screens.iter().any(|s| follow(self.st.hide_on(s.m.id))), Relaxed);
        let on = c.bar.reserve_space && c.general.replace_taskbar && !self.run.trial && !self.xbox;
        for s in &mut self.screens {
            s.reserve(&self.st, on && self.st.hide_on(s.m.id) == Hide::Never);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            let search = &self.st.cfg.search;
            jobs::apps(&self.link, search.folders && search.apps_as == AppsAs::List);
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
        let shared = shared(&st.apps);
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps, &shared);
        let bar = st.cfg.bar.pins.as_deref().map(mend);
        let mut start = st.cfg.bar.start_pins.clone();
        if let Some(pins) = &mut start {
            pins.mend(|id| smooth_core::tasks::mend_pin(id, &st.shortcuts, &apps, &shared));
        }
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Pin what was dropped between the apps to that place.
    fn pin_dropped(&mut self, all: &[smooth_core::tasks::Shortcut], after: Option<&str>) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let mut ids: Vec<String> = vec![];
        for id in all.iter().map(|s| smooth_core::tasks::stands_for(s, &apps, &shared)) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        smooth_core::tasks::put(&mut st.order, &ids, after);
        let pins = st.order.iter().filter(|o| ids.contains(o) || st.pins().contains(o)).cloned().collect();
        self.set(|c| {
            c.bar.pins = Some(pins);
            c.bar.hidden_apps.retain(|h| !ids.contains(h));
        });
    }

    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let (on_bar, in_switcher) = wins::all_desktops();
        let all = self.lister.list(on_bar || in_switcher);
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let shared = shared(&st.apps);
        let pins = st.pins().to_vec();
        let mut owner = HashMap::new();
        for (w, _) in &all {
            let was = st.owner.get(&w.hwnd).map_or("", |o| o);
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            // The profiles of a browser stay apart, as soon as they say what they are.
            let mut profile = |app: &str| {
                if smooth_core::tasks::is_profile(&w.aumid, app) && !st.profiles.contains_key(&w.aumid) {
                    st.profiles.extend(wins::profile(w.hwnd, app).map(|p| (w.aumid.clone(), p)));
                }
                st.profiles.contains_key(&w.aumid)
            };
            let id = own.unwrap_or_else(|| {
                let app = match smooth_core::tasks::match_window(&w.aumid, &w.exe, &w.title, was, &apps, &shared) {
                    Some(i) if profile(apps[i].0) => &w.aumid,
                    Some(i) => apps[i].0,
                    // A pinned program that is not in the app list goes by its path.
                    None if !w.exe.is_empty() => &w.exe,
                    None => &w.aumid,
                };
                smooth_core::tasks::pinned_as(app, &pins, &st.shortcuts).to_string()
            });
            owner.insert(w.hwnd, id);
        }
        let left_out = smooth_core::tasks::left_out(all.iter().map(|(w, aside)| (owner[&w.hwnd].as_str(), *aside)));
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        let list: Vec<wins::Win> = all.into_iter().filter(|(w, aside)| smooth_core::tasks::shown(&owner[&w.hwnd], *aside, &st.cfg.bar.always_show)).map(|w| w.0).collect();
        // From here on the others do not exist.
        owner.retain(|h, _| list.iter().any(|w| w.hwnd == *h));
        st.away = list.iter().map(|w| w.hwnd).filter(|h| !on_bar && wins::elsewhere(*h)).collect();
        let pairs: Vec<(isize, String)> = list.iter().filter(|w| !st.away.contains(&w.hwnd)).map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let mut tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        if st.cfg.bar.recent > 0 {
            for t in smooth_core::tasks::opened(&tasks, &st.tasks) {
                st.closed.retain(|c| *c != t.id);
                st.closed.insert(0, t.id.clone());
            }
            let known = |id: &&str| st.apps.iter().any(|a| a.id == **id) && !st.cfg.bar.hidden_apps.iter().any(|h| h == *id);
            let lately = st.closed.iter().map(String::as_str).chain(st.screen.lately()).filter(known);
            tasks.extend(smooth_core::tasks::recent(&tasks, lately, st.cfg.bar.recent.into()));
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        if left_out != st.left_out {
            // The settings list them.
            st.left_out = left_out;
            self.dirty |= topic::VIEW;
        }
        st.attention.retain(|h| owner.contains_key(h));
        st.opened.retain(|h| owner.contains_key(h));
        // Older windows are at the back.
        let new: Vec<isize> = list.iter().rev().map(|w| w.hwnd).filter(|h| !st.opened.contains(h)).collect();
        st.opened.extend(new);
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.recent.retain(|h| wins::exists(*h));
        for h in self.switch_all.clone() {
            if !self.st.wins.iter().any(|w| w.hwnd == h) {
                self.unlist(h);
            }
        }
        self.activated();
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        // Nor is there anything left when all apps have room on the bar again.
        if self.panel() == Some(&What::Widget(Island::Apps)) {
            let sh = &self.gfx.shared;
            if self.screens.iter().any(|s| s.m.id == self.st.monitor && !crate::layout::more_apps(&self.st, sh, s.ctx)) {
                self.close(!self.soft);
            }
        }
        if let Some(p) = &self.passing {
            // The question of Windows about an administrator belongs to what was started, and may wait minimized.
            let asks = |w: &&wins::Win| if w.minimized { wins::is_consent(w.hwnd) } else { !p.known.contains(&w.hwnd) };
            let h = self.st.wins.iter().find(asks).map(|w| w.hwnd);
            if let Some(h) = h {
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
        if game != 0 && wins::exists(game) && !wins::minimized(game) && wins::fullscreen(game).is_some() {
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
        let behind = wins::behind_desktop();
        let scaled = wins::scaled();
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.hide_on(s.m.id) == Hide::Covered && in_sight(&self.st.wins, &behind).any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = in_sight(&self.st.wins, &behind).find(|w| w.monitor == s.m.id).map(|w| w.hwnd);
            if self.xbox
                || scaled.contains(&s.m.id)
                || [Some(front).filter(|h| !behind.contains(h)), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id) && !wins::lies_over(h, s.input))
            {
                covered.push(s.m.id);
            }
        }
        for s in &mut self.screens {
            // What is full screen has no bar next to it.
            let filled = self.st.cfg.bar.backing == Backing::Filled && !covered.contains(&s.m.id) && self.st.wins.iter().any(|w| !w.minimized && wins::fills(w.hwnd, s.m.id));
            if std::mem::replace(&mut s.filled, filled) != filled {
                self.dirty |= topic::VIEW;
            }
        }
        let front_is_game = !covered.is_empty() && {
            let known = self.is_known_game(front);
            let large = || wins::fullscreen(front).is_some() || scaled.contains(&wins::monitor_of(front));
            self.xbox || known && large() || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let waking_panel = self.panel() == Some(&What::Start) && self.game_wake.active(Instant::now());
        let game = smooth_core::game::step_aside(smooth_core::game::GameState {
            enabled: self.st.cfg.games.step_aside,
            was_game: self.game,
            covered: !covered.is_empty(),
            front_is_game,
            front_is_shell_overlay,
            waking_panel,
        });
        let changed = game != self.game;
        if changed {
            self.game = game;
            if game {
                smooth_platform::sound::stop();
                self.companion_snake_pause();
                self.close(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            self.dirty |= topic::CLOCK;
        }
        for s in &mut self.screens {
            let there = matches!(s.edge, Edge::Top | Edge::Right) && self.st.hide_on(s.m.id) != Hide::Never;
            let on = there && self.st.wins.iter().any(|w| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.corner()));
            s.spare(&self.st, on);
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
        let moved = std::mem::replace(&mut self.covered, covered) != self.covered;
        if moved && !self.covered.is_empty() {
            smooth_platform::sound::stop();
        }
        if self.game || changed || moved {
            self.leave_to_game();
        }
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && self.covered.contains(&p.monitor) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        self.aside();
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = if self.game { taken(&self.covered, id) } else { self.covered.contains(&id) };
            if self.screens[n].keep_off(&self.st, full) {
                self.dirty |= topic::CLOCK;
            }
            let s = &self.screens[n];
            let away = full || self.st.hide_on(id) == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            // As the taskbar of Windows does, until somebody has looked.
            let called = away && !full && self.st.cfg.bar.on_alert && self.st.alerts(id) && !self.quiet();
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let floating_chat = self.st.cfg.companion.floating && self.shown.panel.as_ref().is_some_and(|p| p.monitor == id && p.what == What::Companion);
            let comp_id = self.shown.comp_screen.unwrap_or_else(|| self.st.companion_screen());
            let floating_comp = self.st.cfg.companion.floating && self.st.cfg.bar.zone(Island::Companion).is_some() && id == comp_id;
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: called || panel == Some(false) && !shot && !floating_chat || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || s.card(&self.st).is_some() || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id) || floating_chat || (floating_comp && !self.game),
                news: pointed || shot || self.news(id, full),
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
        if self.dimmers.any_shown() {
            self.dimmers.raise_all();
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video or fullscreen game, volume,
    /// brightness, keyboard language switches, and music changes still appear; notifications appear only when enabled there too.
    fn news(&self, monitor: isize, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now) || st.hint.as_ref().is_some_and(|h| h.until > now);
        let song = st.music().is_some() && st.song_until.is_some_and(|t| t > now);
        let typing = st.keyboard_until.is_some_and(|t| t > now) && st.keyboard.layout().is_some();
        let level = [st.volume_until, st.light.map(|l| l.1)].into_iter().flatten().any(|t| t > now);
        let toast = st.cfg.alerts.card == Corner::Off && st.toast.as_ref().is_some_and(|t| t.until > now);
        let told = st.tells(monitor) && (code || toast);
        level || typing || song || (!full || st.cfg.alerts.over_full) && told || !full && shot
    }
    /// Where the pointer is on the desktop, or where a finger was a moment ago. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        match self.touched {
            _ if self.run.hands_off => self.last,
            Some((at, when)) if when.elapsed() < crate::input::RESTS => at,
            _ => util::cursor(),
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.off_edge((x, y)))
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.along((x, y)))
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0)) && !s.spares(self.pointer())
    }
    fn near(&self, s: &Overlay) -> bool {
        // The pill of an upright bar can be much deeper than the others.
        let on_it = s.edge.upright() && matches!(self.hover, Some((w, Slot::Bar(_), _)) if w == s.input);
        on_it || self.depth(s).is_some_and(|d| (d as f32) < (72.0 + self.st.cfg.bar.distance) * s.scale)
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
        if matches!(self.grab, crate::input::Grab::Start { .. }) {
            win::capture(None);
            self.let_go();
        }
        if what != What::Start {
            self.st.start_folder = None;
        }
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
            What::Weather | What::Calendar | What::Quick(_) => Island::Status,
            What::Companion => Island::Companion,
            What::Start if floats(&self.st, &what) => Island::Apps,
            What::Windows(_) | What::Desktops => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            if !floats(&self.st, &what) {
                return Some(s.island(island).unwrap_or_else(|| s.anchor(&self.st)));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let Some(bar) = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill))) else { return Some(s.anchor(&self.st)) };
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        let front = wins::foreground();
        let own_or_shell = front == 0 || self.screens.iter().any(|s| s.input == front) || wins::shell_overlay(front);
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
            }
            self.later(Tick::GameWake, 140);
        }
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.cover();
        // Before the keyboard: a hidden window cannot have it.
        self.leave_to_game();
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.show_focus(None);
        self.set_field(None);
        if what != What::Companion {
            self.set_hud_type_mode(false);
        }
        if fresh {
            if what == What::Start {
                self.theirs.opened();
            }
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
        }
        // Choosing the page that is there already ends a search for a setting.
        if fresh || was || matches!(what, What::Settings(_)) {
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
        } else if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                } else if self.before == 0 {
                    // The click that opened it brought us forward already.
                    self.before = self.st.active;
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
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
    /// Say which of the tiles are being looked at. Nobody reads anything for the others.
    fn watch(&mut self, panel: Option<&What>) {
        let main = matches!(panel, Some(What::Quick(Quick::Main)));
        let has = |t| main && self.st.cfg.quick.tiles.contains(&t);
        let microphones = has(Tile::Microphones);
        let net = net::Watch { hotspot: has(Tile::Hotspot), vpn: has(Tile::Vpn) || matches!(panel, Some(What::Quick(Quick::Vpn))) };
        if std::mem::replace(&mut self.microphones, microphones) != microphones {
            let _ = self.to.audio.send(audio::Cmd::WatchMicrophones(microphones));
        }
        if std::mem::replace(&mut self.watched, net) != net {
            let _ = self.to.net.send(net::Cmd::Watch(net));
        }
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.watch(Some(w));
        self.st.mixer = false;
        self.st.brightness_expanded = false;
        self.st.volume_hint = None;
        self.st.brightness_hint = None;
        if self.st.reads.is_none() && matches!(w, What::Clips | What::Shot | What::Home) {
            jobs::reads(&self.link);
        }
        if matches!(w, What::Quick(Quick::Main | Quick::Tray) | What::Widget(Island::Tray)) {
            tray::ask_again();
        }
        match w {
            What::Start => {
                self.st.start_folder = None;
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.st.can_hibernate = util::session::can_hibernate();
                self.st.open_folders.clear();
                self.st.user_picture = util::account_picture();
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Home | What::Calendar => {
                // Without the music card there would be no button to leave them.
                if !self.st.cfg.home.media && self.st.tab == Tab::Lyrics {
                    self.st.tab = Tab::Stash;
                }
                self.st.day = self.st.today();
                self.st.unfolded = None;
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
                        self.look_for_drives();
                        self.st.all_dark = util::all_dark();
                        self.st.nearby_sharing = util::nearby_sharing();
                        // Until it is written down, our own change is the newer one.
                        if !self.waiting(Tick::Night) {
                            self.st.night = os::night::get();
                        }
                        let _ = self.to.net.send(net::Cmd::Refresh);
                        // The tile names the one that is connected.
                        let _ = self.to.net.send(net::Cmd::Devices);
                    }
                    _ => {}
                }
            }
            What::Companion => {
                if !self.st.cfg.companion.floating && self.st.companion_mode == CompanionMode::Chat {
                    self.set_field(Some(Field::Companion));
                }
                if self.st.companion_mode == CompanionMode::Xo {
                    let ar = self.xo_prefers_arabic();
                    let ctx = self.xo_mood_ctx();
                    self.st.xo.ensure_greeting(ctx, ar);
                } else if self.st.companion_mode == CompanionMode::Snake {
                    let ar = self.xo_prefers_arabic();
                    self.st.snake.ensure_greeting(ar);
                } else if self.st.companion_mode == CompanionMode::Dama {
                    let ar = self.xo_prefers_arabic();
                    self.st.dama.ensure_greeting(ar);
                } else if self.st.companion_mode == CompanionMode::Chess {
                    let ar = self.xo_prefers_arabic();
                    if let Some(turn) = self.st.chess.resume_bot_turn(ar) {
                        self.companion_apply_chess_turn(turn);
                    } else {
                        self.st.chess.ensure_greeting(ar);
                    }
                } else if self.st.companion_mode == CompanionMode::Parchis {
                    let ar = self.xo_prefers_arabic();
                    if let Some(turn) = self.st.parchis.resume_bot_turn(ar) {
                        self.companion_apply_parchis_turn(turn);
                    } else {
                        self.st.parchis.ensure_greeting(ar);
                    }
                }
                if self.st.companion_mode == CompanionMode::Chat {
                    self.reveal = true;
                }
                if self.st.cfg.companion.provider == smooth_core::config::CompanionProvider::Ollama && self.st.ollama_models.is_empty() {
                    jobs::ollama_models(&self.link, &self.st.cfg.companion);
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Weather => self.st.forecast = 0,
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Phone) if !self.st.phone.features.is_empty() || !self.st.phone.setup.is_empty() => os::phone::refresh(),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(i) if i.meter() => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(page) => {
                self.st.drafts.remove(&Field::Find);
                let c = &self.st.cfg;
                for (f, t) in [
                    (Field::Name, &c.general.name),
                    (Field::Words, &c.pill.words),
                    (Field::Engine, &c.search.own),
                    (Field::Github, &c.feeds.github),
                    (Field::CompanionModel, &c.companion.model),
                    (Field::CompanionEndpoint, &c.companion.endpoint),
                    (Field::CompanionApiKey, &c.companion.api_key),
                    (Field::CompanionSystemPrompt, &c.companion.system_prompt),
                ] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                if *page == Page::Companion && c.companion.provider == smooth_core::config::CompanionProvider::Ollama {
                    jobs::ollama_models(&self.link, &c.companion);
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.game_wake.clear();
        self.cancel(Tick::GameWake);
        self.end_peek();
        if matches!(self.grab, crate::input::Grab::Start { .. }) {
            win::capture(None);
            self.let_go();
        }
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        self.cover();
        match p.what {
            What::Switcher => self.clear_switch(),
            What::Start => self.theirs.closed(),
            What::Companion => {
                self.cancel(Tick::CompanionXo);
                self.cancel(Tick::CompanionDama);
                self.cancel(Tick::CompanionChess);
                self.cancel(Tick::CompanionParchis);
                self.companion_snake_pause();
                if self.st.xo.bot_thinking || self.st.dama.bot_thinking || self.st.chess.bot_thinking || self.st.parchis.bot_thinking {
                    self.st.xo.bot_thinking = false;
                    self.st.dama.bot_thinking = false;
                    self.st.chess.bot_thinking = false;
                    self.st.parchis.bot_thinking = false;
                    self.st.companion.thinking = false;
                }
            }
            _ => {}
        }
        self.commit_field();
        self.set_field(None);
        self.set_hud_type_mode(false);
        self.st.start_folder = None;
        self.forget_password();
        self.st.only = None;
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        self.watch(None);
        self.show_focus(None);
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        if back {
            self.hand_back();
        }
        self.before = 0;
        self.leave_to_game();
    }
    /// While the switcher is open a click anywhere is about it, on every screen. It has no focus to lose that would tell of
    /// a click beside it.
    fn cover(&mut self) {
        let on = self.panel() == Some(&What::Switcher);
        for s in &mut self.screens {
            s.cover(&self.st, on);
        }
    }
    /// On the screen of a game nothing of ours takes clicks, unless it was called there. The bar on another screen
    /// still does: a click that went through it would hit whatever is behind, and take the game's screen for nothing.
    /// Whether the pill is actively displaying a volume, brightness, keyboard language, or music OSD overlay.
    fn osd_active(&self) -> bool {
        let now = Instant::now();
        self.st.volume_until.is_some_and(|t| t > now)
            || self.st.light.is_some_and(|l| l.1 > now)
            || (self.st.keyboard_until.is_some_and(|t| t > now) && self.st.keyboard.layout().is_some())
            || (self.st.music().is_some() && self.st.song_until.is_some_and(|t| t > now))
    }
    /// Hide the whole window on every screen a game has taken, unless a panel or temporary OSD is shown.
    pub fn leave_to_game(&self) {
        let osd = self.osd_active();
        for s in &self.screens {
            let called = !self.soft && self.shown.panel.as_ref().is_some_and(|p| p.monitor == s.m.id);
            s.vanish(self.game && !called && !osd && taken(&self.covered, s.m.id));
        }
    }
    /// Return the keyboard to whoever had it, if it is still with us.
    fn hand_back(&mut self) {
        let mine = wins::foreground();
        if self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd) && !wins::elsewhere(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        (self.st.wifi_ask, self.st.wifi_open, self.st.wifi_forget) = (None, None, None);
        self.st.wifi_show = false;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.show_focus(None);
            self.dirty |= topic::VIEW;
        }
    }
    /// Close the menu when nothing comes after it that would have the keyboard.
    pub fn leave_menu(&mut self) {
        self.close_menu();
        // An open panel goes on using it. One that opened by itself never had it.
        if self.shown.panel.is_none() || self.soft {
            self.hand_back();
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        // What was asked for another menu does not belong into this one.
        jobs::DOCUMENTS.next();
        if let What::Menu(Menu::App(id) | Menu::One(id, _)) = &what {
            self.st.jumps = if self.st.cfg.bar.jumps { smooth_platform::jumps::read(id) } else { vec![] };
            if self.st.cfg.bar.jumps && !has_recent(&self.st.jumps) && self.st.app(id).is_some() && smooth_platform::apps::opens_files(id) {
                jobs::documents(&self.link, id.clone());
            }
        }
        if let What::Menu(Menu::App(id) | Menu::One(id, _)) = &what {
            self.st.in_tray = self.windows_behind(id).is_empty() && self.icon_behind(id).is_some();
        }
        if what == What::Menu(Menu::Fonts) {
            self.st.fonts = self.gfx.shared.families();
        }
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.show_focus(None);
        match what {
            What::Menu(Menu::Power) => self.st.can_hibernate = util::session::can_hibernate(),
            What::Menu(Menu::Adapter) => self.st.adapters = stats::adapters(),
            _ => {}
        }
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                } else if self.before == 0 {
                    // The click that opened it brought us forward already.
                    self.before = self.st.active;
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
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                if !new.is_empty() {
                    self.banner.told(Instant::now());
                }
                // Even from an app that is muted. The banner may be a moment behind.
                if self.st.notes.iter().any(|n| n.asks && new.contains(&n.id)) && !wins::let_banner() {
                    self.banner.asked(Instant::now());
                }
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.mutes(n)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.banners();
        self.dirty |= topic::NOTES;
    }
    /// What we show needs no banner of Windows. While we may not read it, there is only the banner.
    fn banners(&self) {
        let off = self.st.cfg.hides_banners() && !self.st.notes_denied && !self.run.trial && !self.run.hands_off;
        if wins::NO_BANNERS.swap(off, Relaxed) && !off {
            wins::let_banner();
        }
    }
    /// Do others see the screen? Asked when there is something to tell, so nobody has to watch for it.
    fn shared(&self) -> bool {
        self.st.cfg.alerts.quiet_shared && os::privacy::shared()
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none()) || self.shared()
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        if again && n.tray.is_some() && self.st.toast.as_ref().is_some_and(|t| self.st.same_message(&n, &t.note)) {
            // Windows was faster, but only the program itself says who wants to know about a click.
            self.st.toast.as_mut().unwrap().note.tray = n.tray.clone();
        }
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // Agents are told about by `agents`, which knows the thread. OpenCode has more to say than it writes down.
        if [Maker::T3, Maker::Copilot].iter().any(|m| self.st.cfg.alerts.of(*m) != Agents::Off && self.st.app_by(*m).is_some_and(|a| a.id == self.st.sender(&n))) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                if self.shared() {
                    return;
                }
                self.st.code = Some(Code { digits: d, from, copied: false, until: Instant::now() + CODE });
                self.st.told_on = self.teller();
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.st.told_on = self.teller();
            self.dirty |= topic::NOTES;
            self.companion_notify();
        }
    }
    /// Whoever only flashes says nothing, but can be named.
    fn flashes(&mut self, id: &str) {
        let told = self.st.toast.as_ref().is_some_and(|t| self.st.sender(&t.note) == id);
        let alerts = &self.st.cfg.alerts;
        if alerts.flashing && !told && !alerts.muted.iter().chain(&alerts.no_flash).any(|m| m == id) {
            let app = self.st.app_name(id);
            let body = tr("Wants your attention").into();
            self.toast(notify::Note { id: 0, app: app.clone(), aumid: id.into(), title: app, body, at: util::now(), face: None, click: None, source: None, tray: None, asks: false });
            if let Some(t) = self.st.toast.as_mut().filter(|t| t.note.aumid == id) {
                t.to = To::Flash;
            }
        }
    }
    /// An icon in the notification area went blank. Some messengers let it blink when somebody writes.
    fn blank(&mut self, i: tray::Icon) {
        self.after(Tick::Blinks, REST.as_millis() as u64);
        if !self.blinks.blank((i.hwnd, i.uid), Instant::now()) {
            return;
        }
        let id = self.app_behind(&i);
        if id.is_empty() || self.st.owner.get(&self.st.active) == Some(&id) {
            return;
        }
        self.poke(&id, Poke::Hop(LEAP));
        self.flashes(&id);
        self.st.blinking.insert(id, i);
        self.dirty |= topic::APPS;
    }
    fn app_behind(&self, i: &tray::Icon) -> String {
        self.st.app_of(util::process_path(tray::owner_pid(i)).unwrap_or_default())
    }
    /// The icon an app has in the notification area, unless it has several.
    pub fn icon_behind(&self, id: &str) -> Option<tray::Icon> {
        let mut all = self.st.tray.iter().filter(|i| i.available() && self.app_behind(i) == id);
        all.next().filter(|_| all.next().is_none()).cloned()
    }
    /// The screen that tells about what has just come; none if all of them do.
    fn teller(&self) -> Option<isize> {
        let on = match self.st.cfg.alerts.screen {
            TellOn::All => return None,
            TellOn::Main => self.st.main,
            TellOn::Used => {
                // What is in front may be the desktop, which is on all of them.
                let front = wins::foreground();
                let window = self.st.wins.iter().any(|w| w.hwnd == front) || self.screens.iter().any(|s| s.input == front);
                let at = self.pointer();
                if window {
                    wins::monitor_of(front)
                } else {
                    util::monitor_at(at.0, at.1)
                }
            }
        };
        self.screens.iter().any(|s| s.m.id == on).then_some(on)
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note {
            id: 0,
            app: smooth_core::APP.into(),
            aumid: String::new(),
            title: title.into(),
            body: body.into(),
            at: util::now(),
            face: None,
            click: None,
            source: None,
            tray: None,
            asks: false,
        };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        self.st.told_on = self.teller();
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        matches!(self.panel(), Some(What::Quick(Quick::Main) | What::Widget(Island::Tray)))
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
        self.make_way(0);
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
        self.make_way(0);
    }
    /// What a tray icon opens may lie where the bar is, and not all of it stays on top by itself. The bar goes below it, but
    /// not below a window that is there to stay.
    fn make_way(&mut self, front: isize) {
        let menu = self.tray_menu.as_ref().filter(|m| m.focus == MenuFocus::App && !wins::stays(front));
        for s in &mut self.screens {
            s.make_way(if menu.is_some_and(|m| m.input == s.input) { front } else { 0 });
        }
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
                self.make_way(front);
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

    /// Programs draw them for the taskbar of Windows, sometimes only in black or only in white.
    fn tray_pictures(&self) {
        let mut icons = self.st.icons.borrow_mut();
        icons.retain(|k, _| !k.starts_with("tray:"));
        for (i, t) in self.st.tray.iter().enumerate() {
            let b = t.image.as_ref().map(|p| {
                let lit = if self.st.pal.dark { os::image::for_dark(p) } else { os::image::for_light(p) };
                Bitmap::new(p.w, p.h, lit.map_or_else(|| p.bgra.clone(), |l| l.bgra))
            });
            icons.insert(format!("tray:{i}"), b);
        }
    }
    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(mut v) => {
                // Without words of its own, an icon goes by the name of its program.
                for i in v.iter_mut().filter(|i| i.available() && i.tip.trim().is_empty()) {
                    i.tip = self.st.app_name(&self.app_behind(i));
                }
                let blank = |i: &tray::Icon| i.image.as_ref().is_some_and(|p| p.bgra.iter().all(|b| *b == 0));
                let seen = |i: &tray::Icon| self.st.tray.iter().any(|o| (o.hwnd, o.uid) == (i.hwnd, i.uid) && !blank(o));
                let gone: Vec<_> = v.iter().filter(|i| i.available() && blank(i) && seen(i)).cloned().collect();
                self.st.tray = v;
                gone.into_iter().for_each(|i| self.blank(i));
                self.tray_pictures();
                self.dirty |= topic::TRAY;
            }
            tray::Event::Badges(all) => {
                self.st.badges = all.into_iter().map(|(w, p)| (w, Bitmap::new(p.w, p.h, p.bgra.clone()))).collect();
                self.dirty |= topic::APPS;
            }
            tray::Event::Progress(all) => {
                self.st.progress = all;
                self.dirty |= topic::APPS;
            }
            tray::Event::Balloon { hwnd, title, body, icon } => {
                // Its icon may be one from before we started, which nobody told us about.
                let id = self.st.app_of(util::process_path(tray::window_pid(hwnd)).unwrap_or_default());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, click: None, source: None, tray: icon, asks: false });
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
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Showing::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = views::widgets::window_name(&w);
                let limit = |used| views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&pair(name, tr("limit nearly used up")), &pair(&what, limit(w.used) + comma() + &tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))))
                    }
                    Turn::NearlyOut => self.say(&pair(name, tr("limit nearly used up")), &pair(&what, limit(w.used))),
                    Turn::Fresh => self.say(&pair(name, tr("limit is back")), &what),
                }
            }
        }
    }
    /// Asks for the agents of a program when it has written something, or forgets them when nobody wants to know.
    fn look_at_agents(&mut self, by: Maker) {
        /// How often to look without a sign. A session of GitHub Copilot may be new, and one of any program may have died without a word.
        const AGAIN: Duration = Duration::from_secs(15);
        let of = &mut self.agents[by as usize];
        if self.st.cfg.alerts.of(by) == Agents::Off {
            if of.looked.is_some() {
                *of = Default::default();
                self.agents(by, None);
            }
            return;
        }
        let at = match by {
            Maker::T3 => vec![os::agents::root().and_then(|r| os::agents::stamp(&r))],
            Maker::Copilot => os::copilot::stamp(&of.files),
            Maker::OpenCode => vec![os::opencode::database().and_then(|f| os::opencode::stamp(&f))],
        };
        if at != of.at || of.looked.is_none_or(|t| by != Maker::T3 && t.elapsed() > AGAIN) {
            (of.at, of.looked) = (at, Some(Instant::now()));
            jobs::agents(&self.link, by);
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at it anyway.
    fn agents(&mut self, by: Maker, now: Option<Vec<Agent>>) {
        let known = std::mem::replace(&mut self.agents[by as usize].known, now.is_some());
        let now = now.unwrap_or_default();
        let all = self.st.agents.get_or_insert_default();
        let was: Vec<Agent> = all.extract_if(.., |a| a.by == by).collect();
        all.extend(now.iter().cloned());
        all.sort_by_key(|a| a.by as u8);
        if was == now {
            return;
        }
        self.dirty |= topic::APPS | topic::PILL;
        // What was there at the first look is no news.
        if !known {
            return;
        }
        let mut news = smooth_core::agents::news(&was, &now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.of(by)));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.program(&a).map_or(String::new(), |a| a.id.clone());
        let looking = match a.within[..] {
            [] => !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app),
            _ => self.st.window(&a).is_some_and(|w| w.hwnd == self.st.active),
        };
        if looking || self.quiet() {
            return;
        }
        let body = [views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = (by.name().into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                let mut timer = Timer { total: t.total, ends: Instant::now(), paused: Some(left), focus: t.focus };
                if !t.paused {
                    timer.go_on();
                }
                self.st.timer = Some(timer);
            } else {
                let _ = std::fs::remove_file(kept);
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
        if self.st.cfg.general.updates {
            // The only start there is when this was switched on after the program had started.
            self.later(Tick::Update, LOOK);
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
    /// Written down at once, so that it goes on after an update, a restart of Windows or a crash.
    pub fn timer_changed(&mut self) {
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        let kept = file("timer.json");
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&kept, &t);
        } else {
            let _ = std::fs::remove_file(kept);
        }
    }

    /// Tell about what will begin, for whoever wants that.
    fn remind(&mut self, last: i64) {
        let (st, before) = (&self.st, self.st.cfg.home.remind_minutes * 60);
        if before == 0 || self.shared() {
            return;
        }
        let events = st.events.iter().filter(|e| !e.all_day).map(|e| (e.start, &e.title, e.place.as_str(), &e.link));
        // Without a time they are kept at midnight.
        let own = st.own.iter().filter(|e| smooth_core::date::minutes(e.start) != 0).map(|e| (e.start, &e.title, "", &None));
        let due = events.chain(own).filter(|e| smooth_core::date::soon(e.0, before, last, st.now)).min_by_key(|e| e.0);
        let Some((title, link, when)) = due.map(|(start, title, place, link)| (title.clone(), link.clone(), [&st.clock(smooth_core::date::minutes(start)), place].join("  "))) else { return };
        let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK) };
        self.say_long(&title, when.trim_end(), To::Event(link));
    }
    /// Say something that somebody who has just left the desk should still find.
    fn say_long(&mut self, title: &str, body: &str, to: To) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            (t.to, t.until) = (to, t.until.max(Instant::now() + Duration::from_secs(20)));
        }
    }
    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        if self.st.cfg.home.ring {
            audio::ring(true);
        } else {
            let _ = unsafe { windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK) };
        }
        let rest = if t.focus { self.st.cfg.home.break_minutes * 60 } else { 0 };
        let mut body = smooth_core::i18n::exact(t.total);
        if rest > 0 {
            self.st.timer = Some(Timer::new(rest, false));
            body = pair(tr("Break"), smooth_core::i18n::exact(rest));
        }
        // Nothing was said of them while they came.
        let since = util::now() - t.total;
        let missed = self.st.notes.iter().filter(|n| t.focus && n.at >= since && !self.st.mutes(n));
        let missed = smooth_core::toast::callers(&missed.map(|n| n.app.as_str()).collect::<Vec<_>>());
        if !missed.is_empty() {
            body = tr("Meanwhile: {}").replace("{}", &missed);
            self.st.tab = Tab::Notes;
        }
        self.say_long(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &body, To::Timer(t.focus));
        self.companion_timer_done(t.focus);
        self.timer_changed();
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.changed(was);
    }
    /// Apart from `set`, or the program would hold a copy of all this for every one of its callers.
    fn changed(&mut self, was: Config) {
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look != now.look || was.general.language != now.general.language || was.bar.round_icons != now.bar.round_icons {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if (was.look.glass, was.look.saving) != (now.look.glass, now.look.saving) {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || self.with_bar(&was) != self.with_bar(&now) {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            let hides: Vec<Hide> = self.st.displays.iter().map(|d| c.bar.hide_on(&d.key)).collect();
            let keys = (g.win_key, c.search.windows_start, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, g.search_key);
            (hides, g.replace_taskbar, keys, c.home.notifications, c.bar.reserve_space, c.bar.hide, c.bar.backing)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        } else if was.pill.changes != now.pill.changes {
            self.take_keys();
        }
        if was.alerts.do_not_disturb != now.alerts.do_not_disturb && now.alerts.do_not_disturb {
            smooth_platform::sound::stop();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.pill.quiet != now.pill.quiet {
            media::quiet(&now.pill.quiet);
            let _ = self.to.media.send(media::Cmd::Sessions);
        }
        if was.alerts.downloads != now.alerts.downloads {
            os::downloads::stop();
            if now.alerts.downloads {
                os::downloads::watch(self.link.post(Msg::Downloaded));
            }
        }
        if was.pill != now.pill {
            self.lyrics();
        }
        self.st.stash.most = Some(now.feeds.remember);
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            // What is still on its way is about the town before.
            jobs::WEATHER.next();
            jobs::TOWNS.next();
            self.later(Tick::Weather, 0);
        }
        if was.weather.air != now.weather.air {
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            jobs::CALENDARS.next();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_denied = false;
        }
        self.banners();
        if was.bar.badges != now.bar.badges {
            if let Some(old) = self.to.badges.take() {
                let _ = old.send(notify::Cmd::Stop);
            }
            self.to.badges = now.bar.badges.then(|| badges::start(self.link.post(Msg::Numbers)));
            self.st.numbers.clear();
        }
        if was.status.keyboard != now.status.keyboard || was.status.keyboard_pill != now.status.keyboard_pill {
            self.look_at_keyboard();
        }
        if (was.search.folders, was.search.apps_as) != (now.search.folders, now.search.apps_as) {
            self.apps_at = None;
            self.refresh_apps();
        }
        if Maker::ALL.iter().any(|m| was.alerts.of(*m) != now.alerts.of(*m)) {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.watch_sources();
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            jobs::GITHUB.next();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps || was.bar.always_show != now.bar.always_show || was.bar.recent != now.bar.recent {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.bar.adapter != now.bar.adapter {
            self.st.traffic.clear();
            self.later(Tick::Stats, 0);
        }
        let shows = |c: &Config, i| c.bar.zone(i).map(|_| (c.bar.disk, c.bar.gpu, c.bar.card.clone()));
        if [Island::Disk, Island::Gpu].into_iter().any(|i| shows(&now, i).is_some() && shows(&now, i) != shows(&was, i)) {
            self.looks = 0;
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.growth != now.bar.growth || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        if was.quick.external_brightness != now.quick.external_brightness {
            let _ = self.to.light.send(power::Cmd::External(now.quick.external_brightness));
        }
        if now.bar.zone(Island::Wallpaper).is_some() && was.bar.zone(Island::Wallpaper).is_none() {
            self.wallpaper();
        }
        if was.bar.zone(Island::Phone).is_some() != now.bar.zone(Island::Phone).is_some() {
            self.follow_phone();
        }
        if was.bar.zone(Island::Companion).is_some() != now.bar.zone(Island::Companion).is_some() {
            self.take_keys();
            self.companion_ensure_pulse();
        }
        if was.companion.provider != now.companion.provider && now.companion.provider == smooth_core::config::CompanionProvider::Ollama {
            jobs::ollama_models(&self.link, &now.companion);
        }
        if was.companion.save_history != now.companion.save_history {
            self.unsaved.chat = true;
            self.after(Tick::Save, 200);
        }
        if was.companion.floating != now.companion.floating || was.companion.click_through != now.companion.click_through || was.companion.screen != now.companion.screen {
            if was.companion.click_through && !now.companion.click_through {
                self.set_hud_type_mode(false);
            }
            if was.companion.floating && !now.companion.floating {
                self.shown.float_pos = None;
                self.shown.panel_pos = None;
                self.shown.comp_screen = None;
            }
            if let Some(p) = self.shown.panel.as_mut().filter(|p| p.what == What::Companion) {
                let comp = self.st.companion_screen();
                if p.monitor != comp {
                    p.monitor = comp;
                    self.shown.panel_pos = None;
                }
            }
            self.look_around();
        }
        if was.companion.hide_from_capture != now.companion.hide_from_capture {
            for s in &self.screens {
                s.set_capture_excluded(now.companion.hide_from_capture);
            }
        }
        self.dirty = topic::ALL;
    }

    /// Starts following the phone once its island is on the bar.
    fn follow_phone(&mut self) {
        if !self.phone_watched && self.st.cfg.bar.zone(Island::Phone).is_some() {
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
            let today_range = w.days.first().map(|d| format!("{} – {}", crate::views::bar::degrees(&self.st, d.low), crate::views::bar::degrees(&self.st, d.high))).unwrap_or_default();
            let tomorrow = w
                .days
                .get(1)
                .map(|d| format!("{} – {} · {}", crate::views::bar::degrees(&self.st, d.low), crate::views::bar::degrees(&self.st, d.high), crate::views::widgets::sky_name(d.sky)))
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
        let desktops = self.st.desks.all.iter().enumerate().map(|(i, d)| if d.name.trim().is_empty() { format!("Desktop {}", i + 1) } else { d.name.clone() }).collect();
        let active_desktop = self.st.desks.shown;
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
        let events_today = self.st.agenda(day).into_iter().take(5).map(|(start, _, title, _, _, _)| format!("{} · {title}", self.st.clock(smooth_core::date::minutes(start)))).collect();
        let input_lang = self.st.keyboard.layout().map(|l| l.short.clone()).unwrap_or_default();
        let input_langs = self.st.keyboard.layouts.iter().map(|l| l.short.clone()).filter(|c| !c.is_empty()).collect();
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
            monitor_count: self.st.displays.len().max(1),
            night_light: self.st.night,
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
            input_lang,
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

        // 3. Direct app launch, close, & contextual app follow-ups work under every provider.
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

        let at = crate::acts::At { monitor: self.st.companion_screen(), slot: Slot::Pop, from: Rect::default(), x: 0.0, y: 0.0 };
        let did_action = !reply.actions.is_empty();
        let did_focus = reply.actions.iter().any(|a| matches!(a, AgentAction::FocusTimer(_)));
        let mut cleared = false;
        let mut launch_app: Option<String> = None;
        let mut open_url: Option<String> = None;
        let mut open_xo = false;
        let mut open_snake = false;
        let mut open_dama = false;
        let mut open_chess = false;
        let mut open_parchis = false;
        for act in reply.actions {
            match act {
                AgentAction::BarEdge(edge) => self.set(move |c| c.bar.edge = edge),
                AgentAction::BarBacking(backing) => self.set(move |c| c.bar.backing = backing),
                AgentAction::BarHide(hide) => self.set(move |c| c.bar.hide = hide),
                AgentAction::BarIconSize(px) => self.set(move |c| c.bar.icon_size = px),
                AgentAction::BarFloatingPanels(on) => self.set(move |c| c.bar.floating_panels = on),
                AgentAction::BarAllScreens(on) => self.set(move |c| c.bar.all_screens = on),
                AgentAction::BarIsland { island, show } => self.set(move |c| {
                    if show {
                        if c.bar.zone(island).is_none() {
                            c.bar.put(island, Some(smooth_core::config::Bar::ZONES[1]));
                        }
                    } else if !island.fixed() {
                        c.bar.put(island, None);
                    }
                }),
                AgentAction::BarTrayIcon { kind, show } => self.set(move |c| match kind {
                    TrayIconKind::Emoji => c.bar.emoji_icon = show,
                    TrayIconKind::PenMenu => c.bar.pen_icon = show,
                    TrayIconKind::TouchKeyboard => c.bar.touch_keyboard_icon = show,
                }),
                AgentAction::ResetQuickTiles | AgentAction::ResetQuickShortcuts => self.set(|c| c.quick.tiles = smooth_core::config::QuickCfg::default().tiles),
                AgentAction::Theme(theme) => self.set(move |c| c.look.theme = theme),
                AgentAction::Accent(accent) => self.set(move |c| c.look.accent = accent),
                AgentAction::Quiet(on) => self.set(move |c| c.alerts.do_not_disturb = on),
                AgentAction::NightLight => self.act(Act::Night(!self.st.night.unwrap_or(false)), at),
                AgentAction::FocusTimer(mins) => self.timer(Timer::new(mins * 60, true)),
                AgentAction::CountdownTimer(mins) => self.timer(Timer::new(mins * 60, false)),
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
                    self.sync_dimmers();
                    self.persist_software_levels();
                    let _ = self.to.light.send(power::Cmd::SetAll(v));
                    self.dirty |= topic::SOUND | topic::POWER;
                }
                AgentAction::NewDesktop => self.act(Act::NewDesktop, at),
                AgentAction::SwitchDesktop(next) => self.next_desk(if next { 1 } else { -1 }),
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
                AgentAction::CompanionSounds(on) => {
                    self.set(move |c| c.companion.sounds = on);
                    if !on {
                        smooth_platform::sound::stop();
                    } else {
                        self.companion_play_sound(smooth_core::robot_sound::RobotCue::Hello, true);
                    }
                }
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
                AgentAction::PlayXo => open_xo = true,
                AgentAction::PlaySnake => open_snake = true,
                AgentAction::PlayDama => open_dama = true,
                AgentAction::PlayChess => open_chess = true,
                AgentAction::PlayParchis => open_parchis = true,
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
            // Focus timer already entered calm Focus mode via `self.timer(...)`.
        } else if did_action {
            self.companion_action(smooth_core::companion::ActionKind::AgentTask);
        } else {
            let reset_ms = self.st.companion.finish_thinking(true, self.st.cfg.companion.stickers);
            self.companion_play_sound(smooth_core::robot_sound::RobotCue::Happy, false);
            self.companion_ensure_pulse();
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
        self.reveal = true;
        self.dirty |= topic::COMPANION | topic::VIEW;

        // Launch the app/tool AFTER recording the reply so the confirmation persists cleanly in chat.
        if open_parchis {
            self.companion_open_parchis();
        } else if open_chess {
            self.companion_open_chess();
        } else if open_dama {
            self.companion_open_dama();
        } else if open_snake {
            self.companion_open_snake();
        } else if open_xo {
            self.companion_open_xo();
        } else if let Some(id) = launch_app {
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
            AgentPage::SettingsAi => What::Settings(Page::Companion),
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
        if self.st.cfg.bar.zone(Island::Companion).is_none() {
            return;
        }
        if self.panel() != Some(&What::Companion) {
            if !self.st.cfg.companion.floating {
                self.set(|c| c.companion.floating = true);
            }
            self.open(What::Companion, Some(self.st.companion_screen()), None);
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
        if self.st.cfg.bar.zone(Island::Companion).is_none() {
            return;
        }
        let Some(ctx) = self.screens.iter().find(|s| s.m.id == self.st.companion_screen()).or_else(|| self.screens.first()).map(|s| s.ctx) else { return };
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
        let turn = crate::win::Wheel { delta: -(dir as i32) * 240, fine: false };
        let _ = self.screens[n].with(&self.st, self.motion, Slot::Pop, |cx, s| {
            let what = s.what.clone();
            s.page.scroll(cx, &what, None, turn)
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
            let live = os::clipboard::read_text(self.link_host()).filter(|s| !s.trim().is_empty());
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

    fn xo_day(&self) -> u32 {
        let d = self.st.today();
        (d.y.max(0) as u32) * 10_000 + (d.m as u32) * 100 + (d.d as u32)
    }

    fn xo_prefers_arabic(&self) -> bool {
        smooth_core::i18n::language_code() == "ar" || self.st.agent_memory.last_ar
    }

    fn xo_mood_ctx(&self) -> smooth_core::xo::XoMoodCtx {
        smooth_core::xo::XoMoodCtx { late_night: self.st.companion.late_night }
    }

    fn companion_apply_xo_turn(&mut self, turn: smooth_core::xo::XoTurn) {
        use smooth_core::robot_sound::RobotCue;
        use smooth_core::xo::XoReaction;
        let cue = match turn.reaction {
            XoReaction::PlayerWin => Some(RobotCue::GameLose),
            XoReaction::BotWin => Some(RobotCue::GameWin),
            XoReaction::Nervous | XoReaction::Surprised => Some(RobotCue::GameNervous),
            XoReaction::Smug => Some(RobotCue::GameCapture),
            XoReaction::Thinking => None,
            XoReaction::Calm | XoReaction::Impressed | XoReaction::LockedIn | XoReaction::Draw => Some(RobotCue::GameMove),
        };
        if let Some(c) = cue {
            self.companion_game_sound(c);
        }
        if self.st.cfg.companion.reactions {
            let reset_ms = self.st.companion.on_xo_reaction(turn.reaction, turn.gaze, self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            let anim_ms = if turn.think_delay_ms.is_some() { 95 } else { 45 };
            self.after(Tick::CompanionAnim, anim_ms);
            if turn.think_delay_ms.is_none() {
                self.later(Tick::CompanionReset, reset_ms);
            } else {
                self.cancel(Tick::CompanionReset);
            }
        }
        if let Some(delay) = turn.think_delay_ms {
            self.later(Tick::CompanionXo, delay);
        } else {
            self.cancel(Tick::CompanionXo);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_set_mode(&mut self, mode: CompanionMode) {
        if self.st.companion_mode == mode {
            return;
        }
        self.cancel(Tick::CompanionXo);
        self.cancel(Tick::CompanionDama);
        self.cancel(Tick::CompanionChess);
        self.cancel(Tick::CompanionParchis);
        self.companion_snake_pause();
        if self.st.xo.bot_thinking || self.st.dama.bot_thinking || self.st.chess.bot_thinking || self.st.parchis.bot_thinking {
            self.st.xo.bot_thinking = false;
            self.st.dama.bot_thinking = false;
            self.st.chess.bot_thinking = false;
            self.st.parchis.bot_thinking = false;
            self.st.companion.thinking = false;
        }
        self.st.companion_mode = mode;
        match mode {
            CompanionMode::Games => {
                self.set_field(None);
                self.set_hud_type_mode(false);
            }
            CompanionMode::Xo => {
                self.set_field(None);
                self.set_hud_type_mode(false);
                let ar = self.xo_prefers_arabic();
                let ctx = self.xo_mood_ctx();
                self.st.xo.ensure_greeting(ctx, ar);
            }
            CompanionMode::Snake => {
                self.set_field(None);
                self.set_hud_type_mode(false);
                let ar = self.xo_prefers_arabic();
                self.st.snake.ensure_greeting(ar);
            }
            CompanionMode::Dama => {
                self.set_field(None);
                self.set_hud_type_mode(false);
                let ar = self.xo_prefers_arabic();
                self.st.dama.ensure_greeting(ar);
            }
            CompanionMode::Chess => {
                self.set_field(None);
                self.set_hud_type_mode(false);
                let ar = self.xo_prefers_arabic();
                if let Some(turn) = self.st.chess.resume_bot_turn(ar) {
                    self.companion_apply_chess_turn(turn);
                    return;
                }
                self.st.chess.ensure_greeting(ar);
            }
            CompanionMode::Parchis => {
                self.set_field(None);
                self.set_hud_type_mode(false);
                let ar = self.xo_prefers_arabic();
                if let Some(turn) = self.st.parchis.resume_bot_turn(ar) {
                    self.companion_apply_parchis_turn(turn);
                    return;
                }
                self.st.parchis.ensure_greeting(ar);
            }
            CompanionMode::Chat => {
                if !self.st.cfg.companion.floating {
                    self.set_field(Some(Field::Companion));
                }
                self.reveal = true;
            }
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_open_games(&mut self) {
        self.cancel(Tick::CompanionXo);
        self.cancel(Tick::CompanionDama);
        self.cancel(Tick::CompanionChess);
        self.cancel(Tick::CompanionParchis);
        self.companion_snake_pause();
        if self.st.xo.bot_thinking || self.st.dama.bot_thinking || self.st.chess.bot_thinking || self.st.parchis.bot_thinking {
            self.st.xo.bot_thinking = false;
            self.st.dama.bot_thinking = false;
            self.st.chess.bot_thinking = false;
            self.st.parchis.bot_thinking = false;
            self.st.companion.thinking = false;
        }
        self.st.companion_mode = CompanionMode::Games;
        self.set_field(None);
        self.set_hud_type_mode(false);
        if self.panel() != Some(&What::Companion) {
            self.open(What::Companion, Some(self.st.companion_screen()), None);
        }
        if self.st.cfg.companion.reactions {
            let reset_ms = self.st.companion.on_xo_reaction(smooth_core::xo::XoReaction::Impressed, (0.0, 0.16), self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_open_xo(&mut self) {
        let ar = self.xo_prefers_arabic();
        let ctx = self.xo_mood_ctx();
        self.st.xo.ensure_greeting(ctx, ar);
        self.st.companion_mode = CompanionMode::Xo;
        self.set_field(None);
        self.set_hud_type_mode(false);
        if self.panel() != Some(&What::Companion) {
            self.open(What::Companion, Some(self.st.companion_screen()), None);
        }
        if self.st.cfg.companion.reactions {
            let react = if self.st.xo.attitude == smooth_core::xo::RobotAttitude::FiredUp { smooth_core::xo::XoReaction::LockedIn } else { smooth_core::xo::XoReaction::Impressed };
            let reset_ms = self.st.companion.on_xo_reaction(react, (0.0, 0.20), self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_xo_play(&mut self, idx: usize) {
        let day = self.xo_day();
        let ar = self.xo_prefers_arabic();
        let ctx = self.xo_mood_ctx();
        let Some(turn) = self.st.xo.play_player(idx, day, ctx, ar) else { return };
        if self.st.xo.outcome != smooth_core::xo::Outcome::Ongoing {
            self.unsaved.xo = true;
            self.after(Tick::Save, 500);
        }
        self.companion_apply_xo_turn(turn);
    }

    pub fn companion_xo_bot_move(&mut self) {
        if self.panel() != Some(&What::Companion) || self.st.companion_mode != CompanionMode::Xo {
            self.st.xo.bot_thinking = false;
            self.st.companion.thinking = false;
            return;
        }
        let day = self.xo_day();
        let ar = self.xo_prefers_arabic();
        let ctx = self.xo_mood_ctx();
        let Some(turn) = self.st.xo.play_bot(day, ctx, ar) else { return };
        if self.st.xo.outcome != smooth_core::xo::Outcome::Ongoing {
            self.unsaved.xo = true;
            self.after(Tick::Save, 500);
        }
        self.companion_apply_xo_turn(turn);
    }

    pub fn companion_xo_new(&mut self) {
        self.cancel(Tick::CompanionXo);
        let ar = self.xo_prefers_arabic();
        let ctx = self.xo_mood_ctx();
        if let Some(turn) = self.st.xo.new_round(ctx, ar) {
            self.companion_apply_xo_turn(turn);
            return;
        }
        if self.st.cfg.companion.reactions {
            let react = if self.st.xo.attitude == smooth_core::xo::RobotAttitude::FiredUp { smooth_core::xo::XoReaction::LockedIn } else { smooth_core::xo::XoReaction::Calm };
            let reset_ms = self.st.companion.on_xo_reaction(react, (0.0, 0.15), self.st.cfg.companion.stickers);
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_xo_reset_score(&mut self) {
        self.cancel(Tick::CompanionXo);
        let ar = self.xo_prefers_arabic();
        let ctx = self.xo_mood_ctx();
        self.st.xo.reset_score(ctx, ar);
        self.unsaved.xo = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    fn sync_snake_capture(&mut self) {
        let active = self.panel() == Some(&What::Companion) && self.st.companion_mode == CompanionMode::Snake && self.st.snake.is_playing() && !self.game;
        keys::COMPANION_GAME.store(active, Relaxed);
        if active {
            self.later(Tick::CompanionSnake, smooth_core::snake::TICK_MS);
        } else {
            self.cancel(Tick::CompanionSnake);
        }
    }

    pub fn companion_open_snake(&mut self) {
        self.cancel(Tick::CompanionXo);
        if self.st.xo.bot_thinking {
            self.st.xo.bot_thinking = false;
            self.st.companion.thinking = false;
        }
        let ar = self.xo_prefers_arabic();
        self.st.snake.ensure_greeting(ar);
        self.st.companion_mode = CompanionMode::Snake;
        self.set_field(None);
        self.set_hud_type_mode(false);
        if self.panel() != Some(&What::Companion) {
            self.open(What::Companion, Some(self.st.companion_screen()), None);
        }
        self.sync_snake_capture();
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_snake_toggle(&mut self) {
        let ar = self.xo_prefers_arabic();
        if self.st.snake.is_playing() {
            self.st.snake.pause(ar);
        } else {
            self.st.snake.start_or_resume(ar);
            if self.st.cfg.companion.reactions {
                let gaze = smooth_core::snake::grid_gaze(self.st.snake.bot.head());
                self.st.companion.look_at(gaze.0, gaze.1);
                self.after(Tick::CompanionAnim, 45);
            }
        }
        self.sync_snake_capture();
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_snake_new(&mut self) {
        let ar = self.xo_prefers_arabic();
        self.st.snake.new_round(ar);
        self.sync_snake_capture();
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_snake_pause(&mut self) {
        keys::COMPANION_GAME.store(false, Relaxed);
        self.cancel(Tick::CompanionSnake);
        if self.st.snake.is_playing() {
            let ar = self.xo_prefers_arabic();
            self.st.snake.pause(ar);
            self.dirty |= topic::COMPANION | topic::VIEW;
        }
    }

    pub fn companion_snake_steer(&mut self, dir: smooth_core::snake::Dir) {
        if self.panel() == Some(&What::Companion) && self.st.companion_mode == CompanionMode::Snake && self.st.snake.is_playing() {
            self.st.snake.steer(dir);
        }
    }

    pub fn companion_snake_reset_score(&mut self) {
        keys::COMPANION_GAME.store(false, Relaxed);
        self.cancel(Tick::CompanionSnake);
        let ar = self.xo_prefers_arabic();
        self.st.snake.reset_score(ar);
        self.unsaved.snake = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    fn companion_snake_tick(&mut self) {
        if self.panel() != Some(&What::Companion) || self.st.companion_mode != CompanionMode::Snake || self.game || !self.st.snake.is_playing() {
            self.companion_snake_pause();
            return;
        }
        let ar = self.xo_prefers_arabic();
        let Some(step) = self.st.snake.step(ar) else {
            self.sync_snake_capture();
            return;
        };
        {
            use smooth_core::robot_sound::RobotCue;
            use smooth_core::snake::SnakeEvent;
            let cue = match step.event {
                SnakeEvent::PlayerWin => Some(RobotCue::GameLose),
                SnakeEvent::BotWin => Some(RobotCue::GameWin),
                SnakeEvent::BotAte => Some(RobotCue::GameCapture),
                SnakeEvent::PlayerAte | SnakeEvent::BotDanger => Some(RobotCue::GameNervous),
                SnakeEvent::Draw => Some(RobotCue::GameMove),
                SnakeEvent::Track => None,
            };
            if let Some(c) = cue {
                self.companion_game_sound(c);
            }
        }
        if self.st.cfg.companion.reactions {
            if let Some(reset_ms) = self.st.companion.on_snake_event(step.event, step.gaze, self.st.cfg.companion.stickers) {
                self.companion_ensure_pulse();
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            } else {
                // Smoothly follow the robot's snake head without spamming extra timers.
                self.st.companion.look_at(step.gaze.0, step.gaze.1);
                if !self.waiting(Tick::CompanionAnim) {
                    self.after(Tick::CompanionAnim, 60);
                }
            }
        }
        if step.finished {
            self.unsaved.snake = true;
            self.after(Tick::Save, 500);
        }
        self.sync_snake_capture();
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    fn companion_apply_dama_turn(&mut self, turn: smooth_core::dama::DamaTurn) {
        {
            use smooth_core::dama::DamaReaction;
            use smooth_core::robot_sound::RobotCue;
            let cue = match turn.reaction {
                DamaReaction::PlayerWin => Some(RobotCue::GameLose),
                DamaReaction::BotWin => Some(RobotCue::GameWin),
                DamaReaction::Nervous => Some(RobotCue::GameNervous),
                DamaReaction::Smug | DamaReaction::Surprised => Some(RobotCue::GameCapture),
                DamaReaction::Thinking => None,
                DamaReaction::Calm | DamaReaction::Impressed | DamaReaction::Draw => Some(RobotCue::GameMove),
            };
            if let Some(c) = cue {
                self.companion_game_sound(c);
            }
        }
        if self.st.cfg.companion.reactions {
            let reset_ms = self.st.companion.on_dama_reaction(turn.reaction, turn.gaze, self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            let anim_ms = if turn.think_delay_ms.is_some() { 95 } else { 45 };
            self.after(Tick::CompanionAnim, anim_ms);
            if turn.think_delay_ms.is_none() {
                self.later(Tick::CompanionReset, reset_ms);
            } else {
                self.cancel(Tick::CompanionReset);
            }
        }
        if let Some(delay) = turn.think_delay_ms {
            self.later(Tick::CompanionDama, delay);
        } else {
            self.cancel(Tick::CompanionDama);
        }
        if turn.finished {
            self.unsaved.dama = true;
            self.after(Tick::Save, 500);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_open_dama(&mut self) {
        self.cancel(Tick::CompanionXo);
        self.companion_snake_pause();
        if self.st.xo.bot_thinking {
            self.st.xo.bot_thinking = false;
            self.st.companion.thinking = false;
        }
        let ar = self.xo_prefers_arabic();
        self.st.dama.ensure_greeting(ar);
        self.st.companion_mode = CompanionMode::Dama;
        self.set_field(None);
        self.set_hud_type_mode(false);
        if self.panel() != Some(&What::Companion) {
            self.open(What::Companion, Some(self.st.companion_screen()), None);
        }
        if self.st.cfg.companion.reactions {
            let reset_ms = self.st.companion.on_dama_reaction(smooth_core::dama::DamaReaction::Impressed, (0.0, 0.20), self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_dama_click(&mut self, sq: usize) {
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.dama.click_square(sq, ar) {
            self.companion_apply_dama_turn(turn);
        } else {
            self.dirty |= topic::COMPANION | topic::VIEW;
        }
    }

    pub fn companion_dama_bot_move(&mut self) {
        if self.panel() != Some(&What::Companion) || self.st.companion_mode != CompanionMode::Dama {
            self.st.dama.bot_thinking = false;
            self.st.companion.thinking = false;
            return;
        }
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.dama.play_bot(ar) {
            self.companion_apply_dama_turn(turn);
        }
    }

    pub fn companion_dama_new(&mut self) {
        self.cancel(Tick::CompanionDama);
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.dama.new_round(ar) {
            self.companion_apply_dama_turn(turn);
            return;
        }
        if self.st.cfg.companion.reactions {
            let reset_ms = self.st.companion.on_dama_reaction(smooth_core::dama::DamaReaction::Calm, (0.0, 0.15), false);
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_dama_reset_score(&mut self) {
        self.cancel(Tick::CompanionDama);
        let ar = self.xo_prefers_arabic();
        self.st.dama.reset_score(ar);
        self.unsaved.dama = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    fn companion_apply_chess_turn(&mut self, turn: smooth_core::chess::ChessTurn) {
        {
            use smooth_core::chess::ChessReaction;
            use smooth_core::robot_sound::RobotCue;
            let cue = match turn.reaction {
                ChessReaction::PlayerWin => Some(RobotCue::GameLose),
                ChessReaction::BotWin => Some(RobotCue::GameWin),
                ChessReaction::Nervous => Some(RobotCue::GameNervous),
                ChessReaction::Smug | ChessReaction::Surprised => Some(RobotCue::GameCapture),
                ChessReaction::Thinking => None,
                ChessReaction::Calm | ChessReaction::Impressed | ChessReaction::Draw => Some(RobotCue::GameMove),
            };
            if let Some(c) = cue {
                self.companion_game_sound(c);
            }
        }
        if self.st.cfg.companion.reactions {
            let reset_ms = self.st.companion.on_chess_reaction(turn.reaction, turn.gaze, self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            let anim_ms = if turn.think_delay_ms.is_some() { 95 } else { 45 };
            self.after(Tick::CompanionAnim, anim_ms);
            if turn.think_delay_ms.is_none() {
                self.later(Tick::CompanionReset, reset_ms);
            } else {
                self.cancel(Tick::CompanionReset);
            }
        }
        if let Some(delay) = turn.think_delay_ms {
            self.later(Tick::CompanionChess, delay);
        } else {
            self.cancel(Tick::CompanionChess);
        }
        if turn.finished {
            self.unsaved.chess = true;
            self.after(Tick::Save, 500);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_open_chess(&mut self) {
        self.cancel(Tick::CompanionXo);
        self.cancel(Tick::CompanionDama);
        self.companion_snake_pause();
        if self.st.xo.bot_thinking || self.st.dama.bot_thinking {
            self.st.xo.bot_thinking = false;
            self.st.dama.bot_thinking = false;
            self.st.companion.thinking = false;
        }
        let ar = self.xo_prefers_arabic();
        self.st.chess.ensure_greeting(ar);
        self.st.companion_mode = CompanionMode::Chess;
        self.set_field(None);
        self.set_hud_type_mode(false);
        if self.panel() != Some(&What::Companion) {
            self.open(What::Companion, Some(self.st.companion_screen()), None);
        }
        if let Some(turn) = self.st.chess.resume_bot_turn(ar) {
            self.companion_apply_chess_turn(turn);
            return;
        }
        if self.st.cfg.companion.reactions {
            let reset_ms = self.st.companion.on_chess_reaction(smooth_core::chess::ChessReaction::Impressed, (0.0, 0.20), self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_chess_click(&mut self, sq: usize) {
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.chess.click_square(sq, ar) {
            self.companion_apply_chess_turn(turn);
        } else {
            self.dirty |= topic::COMPANION | topic::VIEW;
        }
    }

    pub fn companion_chess_bot_move(&mut self) {
        if self.panel() != Some(&What::Companion) || self.st.companion_mode != CompanionMode::Chess {
            self.st.chess.bot_thinking = false;
            self.st.companion.thinking = false;
            return;
        }
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.chess.play_bot(ar) {
            self.companion_apply_chess_turn(turn);
        }
    }

    pub fn companion_chess_new(&mut self) {
        self.cancel(Tick::CompanionChess);
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.chess.new_round(ar) {
            self.companion_apply_chess_turn(turn);
        } else {
            if self.st.cfg.companion.reactions {
                let reset_ms = self.st.companion.on_chess_reaction(smooth_core::chess::ChessReaction::Calm, (0.0, 0.15), false);
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            self.dirty |= topic::COMPANION | topic::VIEW;
        }
    }

    pub fn companion_chess_reset_score(&mut self) {
        self.cancel(Tick::CompanionChess);
        let ar = self.xo_prefers_arabic();
        self.st.chess.reset_score(ar);
        self.unsaved.chess = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    fn companion_apply_parchis_turn(&mut self, turn: smooth_core::parchis::ParchisTurn) {
        {
            use smooth_core::parchis::ParchisReaction;
            use smooth_core::robot_sound::RobotCue;
            let cue = match turn.reaction {
                ParchisReaction::PlayerWin => Some(RobotCue::GameLose),
                ParchisReaction::BotWin => Some(RobotCue::GameWin),
                ParchisReaction::Nervous => Some(RobotCue::GameNervous),
                ParchisReaction::Smug | ParchisReaction::Excited => Some(RobotCue::GameCapture),
                ParchisReaction::Thinking => None,
                ParchisReaction::Calm | ParchisReaction::Surprised => Some(RobotCue::GameMove),
            };
            if let Some(c) = cue {
                self.companion_game_sound(c);
            }
        }
        if self.st.cfg.companion.reactions {
            let reset_ms = self.st.companion.on_parchis_reaction(turn.reaction, turn.gaze, self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            let anim_ms = if turn.think_delay_ms.is_some() { 95 } else { 45 };
            self.after(Tick::CompanionAnim, anim_ms);
            if turn.think_delay_ms.is_none() {
                self.later(Tick::CompanionReset, reset_ms);
            } else {
                self.cancel(Tick::CompanionReset);
            }
        }
        if let Some(delay) = turn.think_delay_ms {
            self.later(Tick::CompanionParchis, delay);
        } else {
            self.cancel(Tick::CompanionParchis);
        }
        if turn.finished {
            self.unsaved.parchis = true;
            self.after(Tick::Save, 500);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_open_parchis(&mut self) {
        self.cancel(Tick::CompanionXo);
        self.cancel(Tick::CompanionDama);
        self.cancel(Tick::CompanionChess);
        self.companion_snake_pause();
        if self.st.xo.bot_thinking || self.st.dama.bot_thinking || self.st.chess.bot_thinking {
            self.st.xo.bot_thinking = false;
            self.st.dama.bot_thinking = false;
            self.st.chess.bot_thinking = false;
            self.st.companion.thinking = false;
        }
        let ar = self.xo_prefers_arabic();
        self.st.parchis.ensure_greeting(ar);
        self.st.companion_mode = CompanionMode::Parchis;
        self.set_field(None);
        self.set_hud_type_mode(false);
        if self.panel() != Some(&What::Companion) {
            self.open(What::Companion, Some(self.st.companion_screen()), None);
        }
        if let Some(turn) = self.st.parchis.resume_bot_turn(ar) {
            self.companion_apply_parchis_turn(turn);
            return;
        }
        if self.st.cfg.companion.reactions {
            let reset_ms = self.st.companion.on_parchis_reaction(smooth_core::parchis::ParchisReaction::Excited, (0.0, 0.20), self.st.cfg.companion.stickers);
            self.companion_ensure_pulse();
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    pub fn companion_parchis_roll(&mut self) {
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.parchis.player_roll(ar) {
            self.companion_game_sound(smooth_core::robot_sound::RobotCue::GameDice);
            self.companion_apply_parchis_turn(turn);
        }
    }

    pub fn companion_parchis_pick(&mut self, pawn: usize) {
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.parchis.player_pick(pawn, ar) {
            self.companion_apply_parchis_turn(turn);
        }
    }

    pub fn companion_parchis_bot_step(&mut self) {
        if self.panel() != Some(&What::Companion) || self.st.companion_mode != CompanionMode::Parchis {
            self.st.parchis.bot_thinking = false;
            self.st.companion.thinking = false;
            return;
        }
        let rolling = self.st.parchis.phase == smooth_core::parchis::TurnPhase::NeedRoll;
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.parchis.step_bot(ar) {
            if rolling {
                self.companion_game_sound(smooth_core::robot_sound::RobotCue::GameDice);
            }
            self.companion_apply_parchis_turn(turn);
        }
    }

    pub fn companion_parchis_new(&mut self) {
        self.cancel(Tick::CompanionParchis);
        let ar = self.xo_prefers_arabic();
        if let Some(turn) = self.st.parchis.new_round(ar) {
            self.companion_apply_parchis_turn(turn);
        } else {
            if self.st.cfg.companion.reactions {
                let reset_ms = self.st.companion.on_parchis_reaction(smooth_core::parchis::ParchisReaction::Calm, (0.0, 0.15), false);
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            self.dirty |= topic::COMPANION | topic::VIEW;
        }
    }

    pub fn companion_parchis_reset_score(&mut self) {
        self.cancel(Tick::CompanionParchis);
        let ar = self.xo_prefers_arabic();
        self.st.parchis.reset_score(ar);
        self.unsaved.parchis = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::COMPANION | topic::VIEW;
    }

    fn companion_ensure_pulse(&mut self) {
        if self.st.cfg.bar.zone(Island::Companion).is_some() && !self.st.companion.is_sleeping() && !self.waiting(Tick::CompanionPulse) {
            let delay = self.st.companion.next_interval_ms();
            self.after(Tick::CompanionPulse, delay);
        }
    }

    /// Plays an organic, non-repetitive robot reaction sound during mini-games so routine clicks,
    /// rolls, and moves mostly stay quiet instead of sounding like fixed game sound effects.
    fn companion_game_sound(&mut self, cue: smooth_core::robot_sound::RobotCue) {
        let now_ms = self.started.elapsed().as_millis() as u64;
        if let Some(chosen) = self.robot_voice.pick_game_cue(cue, now_ms, self.last_sound_ms) {
            self.companion_play_sound(chosen, false);
        }
    }

    /// Plays a gentle, varied procedural synth vocalization for the Companion robot (docked, floating, chat, or games).
    /// Honors Mute, Do Not Disturb, screen sharing, fullscreen games/media, sleep, Focus mode (except FocusDone), and cooldowns.
    pub fn companion_play_sound(&mut self, cue: smooth_core::robot_sound::RobotCue, force: bool) {
        use smooth_core::robot_sound::{should_play, RobotCue, SoundGate};
        if !self.st.cfg.companion.sounds || self.st.cfg.companion.sound_volume == 0 {
            return;
        }
        if !force {
            let gate = SoundGate {
                enabled: self.st.cfg.companion.sounds,
                volume: self.st.cfg.companion.sound_volume,
                dnd: self.st.cfg.alerts.do_not_disturb,
                shared: self.shared(),
                fullscreen: self.game || !self.covered.is_empty(),
                asleep: self.st.companion.is_sleeping(),
                focus_active: self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none()),
            };
            if !should_play(cue, gate) {
                return;
            }
            let now_ms = self.started.elapsed().as_millis() as u64;
            let important = matches!(cue, RobotCue::GameWin | RobotCue::GameLose | RobotCue::FocusDone | RobotCue::Wake);
            if !important && now_ms.saturating_sub(self.last_sound_ms) < 180 {
                return;
            }
            self.last_sound_ms = now_ms;
        }
        let wav = self.robot_voice.speak(cue, self.st.cfg.companion.sound_volume.clamp(10, 100));
        smooth_platform::sound::play_wav(wav);
    }

    pub fn companion_pet(&mut self) {
        if self.st.cfg.bar.zone(Island::Companion).is_none() {
            return;
        }
        let now_ms = self.started.elapsed().as_millis() as u64;
        let reset_ms = self.st.companion.on_poke(now_ms, self.st.cfg.companion.stickers);
        let cue = match self.st.companion.mood {
            smooth_core::companion::Mood::Angry => smooth_core::robot_sound::RobotCue::Grumpy,
            smooth_core::companion::Mood::Giggle => smooth_core::robot_sound::RobotCue::Giggle,
            _ => smooth_core::robot_sound::RobotCue::Hello,
        };
        self.companion_play_sound(cue, false);
        self.companion_ensure_pulse();
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_focus_start(&mut self) {
        smooth_platform::sound::stop();
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.reactions || !self.visible || self.game {
            return;
        }
        let reset_ms = self.st.companion.start_focus(self.st.cfg.companion.stickers);
        self.companion_ensure_pulse();
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_timer_done(&mut self, focus: bool) {
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.reactions || !self.visible || self.game {
            return;
        }
        let reset_ms = self.st.companion.on_timer_done(focus, self.st.cfg.companion.stickers);
        self.companion_play_sound(smooth_core::robot_sound::RobotCue::FocusDone, false);
        self.companion_ensure_pulse();
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_sync_focus(&mut self) {
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.reactions || self.st.companion.is_busy() {
            return;
        }
        let base = self.companion_baseline();
        if self.st.companion.mood != base {
            self.st.companion.mood = base;
            self.dirty |= topic::COMPANION;
        }
    }

    pub fn companion_action(&mut self, kind: smooth_core::companion::ActionKind) {
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.reactions || !self.visible || self.game {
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
            let cue = match self.st.companion.mood {
                smooth_core::companion::Mood::Happy | smooth_core::companion::Mood::Celebrate | smooth_core::companion::Mood::Wink => smooth_core::robot_sound::RobotCue::Happy,
                smooth_core::companion::Mood::Curious => smooth_core::robot_sound::RobotCue::Curious,
                smooth_core::companion::Mood::Surprised => smooth_core::robot_sound::RobotCue::Surprised,
                smooth_core::companion::Mood::Giggle => smooth_core::robot_sound::RobotCue::Giggle,
                _ => smooth_core::robot_sound::RobotCue::Ack,
            };
            self.companion_play_sound(cue, false);
            self.companion_ensure_pulse();
            self.dirty |= topic::COMPANION;
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        } else if matches!(kind, smooth_core::companion::ActionKind::AgentTask) {
            self.companion_play_sound(smooth_core::robot_sound::RobotCue::Ack, false);
            self.companion_ensure_pulse();
            self.dirty |= topic::COMPANION;
            self.after(Tick::CompanionAnim, 45);
        }
    }

    pub fn companion_drag_start(&mut self, x: f32, y: f32) {
        self.companion_drag = Some((x, y, Instant::now()));
        self.cancel(Tick::CompanionReset);
        self.st.companion.on_drag_start();
        self.companion_play_sound(smooth_core::robot_sound::RobotCue::Lift, false);
        self.companion_ensure_pulse();
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
    }

    /// Re-anchors the drag sample when the robot crosses from one monitor to another so it doesn't falsely trigger dizzy/shake.
    pub fn companion_drag_reanchor(&mut self, x: f32, y: f32) {
        self.companion_drag = Some((x, y, Instant::now()));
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
        if self.st.companion.mood == smooth_core::companion::Mood::Dizzy {
            self.companion_play_sound(smooth_core::robot_sound::RobotCue::Dizzy, false);
        } else {
            self.companion_play_sound(smooth_core::robot_sound::RobotCue::Ack, false);
        }
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_weather_react(&mut self) {
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.reactions || self.st.companion.is_busy() {
            return;
        }
        let Some(w) = self.st.weather.clone() else { return };
        let reset_ms = self.st.companion.start_weather(&w, self.st.cfg.companion.stickers);
        self.companion_play_sound(smooth_core::robot_sound::RobotCue::Weather, false);
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    pub fn companion_music_change(&mut self, started: bool) {
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.reactions {
            return;
        }
        let now_ms = self.started.elapsed().as_millis() as u64;
        if let Some(reset_ms) = self.st.companion.on_music_change(now_ms, started, self.st.cfg.companion.stickers) {
            self.companion_play_sound(smooth_core::robot_sound::RobotCue::Dance, false);
            self.dirty |= topic::COMPANION;
            self.after(Tick::CompanionAnim, 45);
            self.later(Tick::CompanionReset, reset_ms);
        }
    }

    pub fn companion_music_dance(&mut self, full: bool) {
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.reactions {
            return;
        }
        if self.st.companion.is_busy() && self.st.companion.dance_step == 0 {
            return;
        }
        let reset_ms = self.st.companion.start_dance(full, self.st.cfg.companion.stickers);
        self.companion_play_sound(smooth_core::robot_sound::RobotCue::Dance, false);
        self.dirty |= topic::COMPANION;
        self.after(Tick::CompanionAnim, 45);
        self.later(Tick::CompanionReset, reset_ms);
    }

    fn companion_pill_gaze(&self) -> (f32, f32) {
        let comp = self.screens.iter().find_map(|s| s.bar.iter().find(|b| b.0 == Island::Companion).map(|b| (s, b.1.rect)));
        if let Some((cs, cr)) = comp {
            // When notifications show as a corner card, look directly toward the card's actual 2D position
            // (including up/down and diagonal directions when the robot is floating anywhere on screen).
            let card_target = self.screens.iter().filter(|s| s.m.id == cs.m.id).chain(self.screens.iter().filter(|s| s.m.id != cs.m.id)).find_map(|s| {
                let corner = s.card(&self.st).or_else(|| (self.st.cfg.alerts.card != Corner::Off && s.m.id == cs.m.id).then_some(self.st.cfg.alerts.card))?;
                let card = crate::layout::corner(&self.st, s.ctx, corner, crate::views::size(&self.st, &self.gfx.shared, s.ctx, &What::Note));
                let dx = (s.m.x - cs.m.x) as f32 / cs.scale;
                let dy = (s.m.y - cs.m.y) as f32 / cs.scale;
                let tx = card.cx() * (s.scale / cs.scale) + dx;
                let ty = card.cy() * (s.scale / cs.scale) + dy;
                Some((tx, ty))
            });
            if let Some((tx, ty)) = card_target {
                return smooth_core::companion::notification_gaze_2d(cr.cx(), cr.cy(), tx, ty);
            }
            if let Some(pill) = cs.bar.iter().find(|b| b.0 == Island::Pill).map(|b| b.1.rect) {
                return smooth_core::companion::notification_gaze_2d(cr.cx(), cr.cy(), pill.cx(), pill.cy());
            }
        }
        let pill_above = self.st.cfg.bar.edge == Edge::Bottom;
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
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.reactions {
            return;
        }
        let now_ms = self.started.elapsed().as_millis() as u64;
        let gaze = self.companion_pill_gaze();
        if let Some(reset_ms) = self.st.companion.on_notification(now_ms, gaze, self.st.cfg.companion.stickers) {
            self.companion_play_sound(smooth_core::robot_sound::RobotCue::Notify, false);
            self.dirty |= topic::COMPANION;
            self.after(Tick::CompanionAnim, 36);
            self.later(Tick::CompanionReset, reset_ms);
        }
    }

    pub fn companion_react(&mut self, mood: smooth_core::companion::Mood, sticker: Option<smooth_core::companion::Sticker>, ms: u64) {
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.reactions || self.st.companion.is_busy() {
            return;
        }
        if mood == smooth_core::companion::Mood::Music {
            self.companion_music_dance(sticker == Some(smooth_core::companion::Sticker::Music));
            return;
        }
        self.st.companion.react(mood, sticker, self.st.cfg.companion.stickers);
        let cue = if sticker == Some(smooth_core::companion::Sticker::Idea) {
            smooth_core::robot_sound::RobotCue::Idea
        } else {
            match mood {
                smooth_core::companion::Mood::Angry => smooth_core::robot_sound::RobotCue::Grumpy,
                smooth_core::companion::Mood::Surprised => smooth_core::robot_sound::RobotCue::Surprised,
                smooth_core::companion::Mood::Curious => smooth_core::robot_sound::RobotCue::Curious,
                smooth_core::companion::Mood::Sleepy => smooth_core::robot_sound::RobotCue::Sleepy,
                smooth_core::companion::Mood::Giggle => smooth_core::robot_sound::RobotCue::Giggle,
                _ => smooth_core::robot_sound::RobotCue::Happy,
            }
        };
        self.companion_play_sound(cue, false);
        self.dirty |= topic::COMPANION;
        self.later(Tick::CompanionReset, ms);
    }

    /// Returns `true` while Dual Snake is actively playing and has exclusive priority over the robot's eyes.
    fn snake_has_gaze(&self) -> bool {
        self.panel() == Some(&What::Companion) && self.st.companion_mode == CompanionMode::Snake && self.st.snake.is_playing()
    }

    /// Tracks the global Windows cursor intermittently in short, natural bursts when the robot
    /// feels like paying attention — never staring continuously at the mouse across apps.
    fn companion_gaze_poll(&mut self) {
        if !self.visible || self.game || self.snake_has_gaze() || self.st.cfg.bar.zone(Island::Companion).is_none() || !self.st.cfg.companion.follow_mouse || self.st.companion.is_sleeping() {
            return;
        }
        let now_ms = self.started.elapsed().as_millis() as u64;
        let pos = util::cursor();
        let moved = pos != self.last_gaze_cursor;
        if moved {
            self.last_gaze_cursor = pos;
        }
        match self.st.companion.poll_cursor_watch(now_ms, moved) {
            smooth_core::companion::CursorWatch::Follow => {
                if moved {
                    if let Some(n) = self.screens.iter().position(|s| s.bar.iter().any(|b| b.0 == Island::Companion)) {
                        let (px, py) = self.screens[n].desktop_point(pos.0, pos.1);
                        self.companion_look_at(n, px, py);
                    }
                }
                self.after(Tick::CompanionGaze, 75);
            }
            smooth_core::companion::CursorWatch::Relax => {
                if !self.st.companion.is_busy() {
                    let (gx, gy) = self.st.companion.pick_relax_gaze();
                    self.st.companion.start_wander_gaze(gx, gy);
                    self.dirty |= topic::COMPANION;
                    if !self.waiting(Tick::CompanionAnim) {
                        self.after(Tick::CompanionAnim, 45);
                    }
                }
                self.after(Tick::CompanionGaze, 600);
            }
            smooth_core::companion::CursorWatch::Ignore => {
                self.after(Tick::CompanionGaze, 600);
            }
        }
    }

    pub fn companion_look_at(&mut self, screen: usize, x: f32, y: f32) {
        if self.st.cfg.bar.zone(Island::Companion).is_none() || self.snake_has_gaze() {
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
        let Some(surf_rect) = self.screens.get(screen).and_then(|s| s.bar.iter().find(|b| b.0 == Island::Companion)).map(|(_, surf)| surf.rect) else { return };
        if self.st.companion.is_sleeping() {
            if !surf_rect.contains(x, y) && util::idle_ms() >= smooth_core::companion::WAKE_ACTIVITY_MS {
                return;
            }
            let base = self.companion_baseline();
            self.st.companion.wake_up(base);
            self.companion_play_sound(smooth_core::robot_sound::RobotCue::Wake, false);
            if self.st.cfg.companion.follow_mouse {
                let (gx, gy) = smooth_core::companion::gaze_towards(x, y, surf_rect.cx(), surf_rect.cy());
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
        let (gx, gy) = smooth_core::companion::gaze_towards(x, y, surf_rect.cx(), surf_rect.cy());
        self.st.companion.look_at(gx, gy);
        if !self.st.companion.is_busy() && surf_rect.contains(x, y) && self.st.companion.mood == smooth_core::companion::Mood::Calm && self.st.cfg.companion.reactions {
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
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.visible || self.game || !self.st.companion.is_sleeping() {
            return;
        }
        let base = self.companion_baseline();
        if !self.st.companion.wake_on_activity(util::idle_ms(), base) {
            return;
        }
        self.companion_play_sound(smooth_core::robot_sound::RobotCue::Wake, false);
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
        if self.st.cfg.bar.zone(Island::Companion).is_none() || !self.visible || self.game || self.st.companion.is_sleeping() {
            return;
        }
        if self.st.companion.is_busy() || self.snake_has_gaze() {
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
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Dance, false);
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
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Sleepy, false);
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
                let now_ms = self.started.elapsed().as_millis() as u64;
                self.st.companion.start_cursor_watch(now_ms);
                let (cx, cy) = util::cursor();
                self.last_gaze_cursor = (cx, cy);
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
                self.cancel(Tick::CompanionGaze);
                self.after(Tick::CompanionGaze, 75);
            }
            Pulse::LookAround(gx, gy) => {
                self.st.companion.start_wander_gaze(gx, gy);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
            }
            Pulse::Weather => {
                self.companion_weather_react();
            }
            Pulse::WarmSmile(with_sticker) => {
                let reset_ms = self.st.companion.start_smile(with_sticker, self.st.cfg.companion.stickers);
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Happy, false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::CuriousTilt(dir) => {
                self.st.companion.look_at(dir * 0.72, -0.22);
                self.st.companion.react(Mood::Curious, None, self.st.cfg.companion.stickers);
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Curious, false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, 2200);
            }
            Pulse::Giggle => {
                let reset_ms = self.st.companion.start_giggle(self.st.cfg.companion.stickers);
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Giggle, false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::ScanAround => {
                let reset_ms = self.st.companion.start_scan();
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Scan, false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::DrowsyMoment => {
                let reset_ms = self.st.companion.start_drowsy(self.st.cfg.companion.stickers);
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Sleepy, false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::Yawn => {
                let reset_ms = self.st.companion.start_yawn(self.st.cfg.companion.stickers);
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Sleepy, false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::NodOff => {
                let reset_ms = self.st.companion.start_nod_off(self.st.cfg.companion.stickers);
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Sleepy, false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, reset_ms);
            }
            Pulse::SurprisedGlance(dir) => {
                self.st.companion.look_at(dir * 0.85, -0.30);
                self.st.companion.react(Mood::Surprised, None, self.st.cfg.companion.stickers);
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Surprised, false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, 1650);
            }
            Pulse::SparkIdea => {
                self.st.companion.look_at(0.18, -0.38);
                self.st.companion.react(Mood::Curious, Some(Sticker::Idea), self.st.cfg.companion.stickers);
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Idea, false);
                self.dirty |= topic::COMPANION;
                self.after(Tick::CompanionAnim, 45);
                self.later(Tick::CompanionReset, 2200);
            }
            Pulse::PlayfulWink => {
                self.st.companion.react(Mood::Wink, Some(Sticker::Sparkle), self.st.cfg.companion.stickers);
                self.companion_play_sound(smooth_core::robot_sound::RobotCue::Happy, false);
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
            let step_ms = if self.st.xo.bot_thinking || self.st.dama.bot_thinking || self.st.chess.bot_thinking || self.st.parchis.bot_thinking { 95 } else { 45 };
            self.after(Tick::CompanionAnim, step_ms);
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
            let (gx, gy) = self.st.companion.pick_relax_gaze();
            self.st.companion.start_wander_gaze(gx, gy);
        }
        if !self.st.companion.is_sleeping() {
            self.st.companion.mood = self.companion_baseline();
        }
        self.dirty |= topic::COMPANION;
        if recenter && self.st.companion.gaze != self.st.companion.target_gaze {
            self.after(Tick::CompanionAnim, 45);
        }
    }

    fn watch_sources(&mut self) {
        let files: Vec<&String> = self.st.cfg.ai.sources.iter().filter(|s| !s.starts_with("https://")).collect();
        self.sources.retain(|w| files.contains(&&w.0));
        for f in files {
            if !self.sources.iter().any(|w| w.0 == *f) {
                self.sources.push((f.clone(), jobs::watch_source(&self.link, f)));
            }
        }
    }
    /// Take over what somebody else wrote into the settings file, and leave the file as it is. What was changed in the program
    /// and is not written yet comes first.
    fn reread(&mut self) {
        let path = file(CONFIG);
        if self.unsaved.config || written(&path) == self.config_at {
            return;
        }
        // Not what is about to be replaced by our own newer one.
        self.writer.finish();
        let at = written(&path);
        if at.is_none() {
            return;
        }
        let Ok(text) = std::fs::read_to_string(&path) else { return self.after(Tick::Reread, 1000) };
        self.config_at = at;
        if let Some(c) = Config::changed(&text) {
            self.set(|now| *now = c);
            self.unsaved.config = false;
        }
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let (st, to) = (&self.st, &self.writer);
        let mut ok = true;
        if u.config {
            ok &= st.cfg.text().and_then(|t| to.write(file(CONFIG), t.into_bytes(), |b| b)).is_ok();
        }
        if u.todos {
            ok &= to.save(file(TODOS), &st.todos).is_ok();
        }
        if u.own {
            ok &= to.save(file(OWN), &st.own).is_ok();
        }
        if u.stash {
            ok &= serde_json::to_vec(&st.stash).is_ok_and(|b| to.write(file(STASH), b, vault::seal).is_ok());
        }
        if u.screen {
            ok &= to.save(file(SCREEN), &st.screen).is_ok();
        }
        if u.habits {
            ok &= to.save(file(HABITS), &st.habits).is_ok();
        }
        if u.chat {
            if st.cfg.companion.save_history {
                ok &= to.save(file(CHAT), &st.chat).is_ok();
            } else {
                let _ = std::fs::remove_file(file(CHAT));
            }
        }
        if u.xo {
            ok &= to.save(file(XO), &st.xo.score).is_ok();
        }
        if u.snake {
            ok &= to.save(file(SNAKE), &st.snake.score).is_ok();
        }
        if u.dama {
            ok &= to.save(file(DAMA), &st.dama.score).is_ok();
        }
        if u.chess {
            ok &= to.save(file(CHESS), &st.chess.score).is_ok();
        }
        if u.parchis {
            ok &= to.save(file(PARCHIS), &st.parchis.score).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }
    /// The same for a file that could not be written on the other thread.
    fn not_saved(&mut self, path: &Path) {
        let u = &mut self.unsaved;
        match path.file_name().and_then(|n| n.to_str()) {
            Some(CONFIG) => u.config = true,
            Some(TODOS) => u.todos = true,
            Some(OWN) => u.own = true,
            Some(STASH) => u.stash = true,
            Some(SCREEN) => u.screen = true,
            Some(HABITS) => u.habits = true,
            Some(CHAT) => u.chat = true,
            Some(XO) => u.xo = true,
            Some(SNAKE) => u.snake = true,
            Some(DAMA) => u.dama = true,
            Some(CHESS) => u.chess = true,
            Some(PARCHIS) => u.parchis = true,
            _ => return,
        }
        self.after(Tick::Save, 30_000);
    }
    /// Save, and wait for the disk: the program or the computer may be gone in a moment.
    pub fn save_now(&mut self) {
        self.save();
        self.writer.finish();
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.end_peek();
        wins::let_banner();
        // From now on nobody is told that this copy is running, so another one can take its place.
        win::destroy(self.host);
        self.screen_time();
        self.save_now();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        smooth_platform::indicator::stop();
        self.tray_hover.end();
        self.dimmers.clear();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
            self.rooms.clone().follow_soon();
        }
    }

    // For the parts of the program that live in other files.

    /// Persistent monitor key used for saving per-monitor software dimming levels.
    pub fn software_key(&self, monitor: isize, fallback: &str) -> String {
        self.st.displays.iter().find(|d| d.monitor == monitor).map(|d| d.key.clone()).unwrap_or_else(|| fallback.to_string())
    }
    /// Applies current software-dimming levels to click-through per-monitor overlay windows (Twinkle Tray style).
    pub fn sync_dimmers(&mut self) {
        let mut active = Vec::new();
        for s in self.st.screens.iter().filter(|s| s.software) {
            if let Some(m) = self.all_monitors.iter().find(|m| m.id == s.monitor) {
                active.push(os::dimmer::Target { monitor: s.monitor, bounds: (m.x, m.y, m.w, m.h), level: s.level });
            }
        }
        self.dimmers.sync(&active);
    }
    /// Saves software-dimming levels for non-100% monitors into `settings.toml`.
    pub fn persist_software_levels(&mut self) {
        let updates: Vec<(String, u8)> = self
            .st
            .screens
            .iter()
            .filter(|s| s.software)
            .map(|s| {
                let key = self.software_key(s.monitor, &s.name);
                let pct = (s.level * 100.0).round().clamp(10.0, 100.0) as u8;
                (key, pct)
            })
            .collect();
        if updates.is_empty() {
            return;
        }
        let changed = updates.iter().any(|(k, pct)| {
            let saved = self.st.cfg.quick.software_levels.get(k).copied().unwrap_or(100);
            saved != *pct
        });
        if changed {
            self.set(move |c| {
                for (k, pct) in updates {
                    if pct >= 100 {
                        c.quick.software_levels.remove(&k);
                    } else {
                        c.quick.software_levels.insert(k, pct);
                    }
                }
            });
        }
    }
    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

#[cfg(test)]
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    smooth_core::game::step_aside(smooth_core::game::GameState { enabled, was_game, covered, front_is_game, front_is_shell_overlay, waking_panel: false })
}

/// Does a game have this screen? One that is not seen on any may have them all.
fn taken(covered: &[isize], screen: isize) -> bool {
    covered.is_empty() || covered.contains(&screen)
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

/// The windows that can cover something. `behind`: those the desktop was raised over.
fn in_sight<'a>(wins: &'a [wins::Win], behind: &'a [isize]) -> impl Iterator<Item = &'a wins::Win> {
    wins.iter().filter(|w| !w.minimized && !behind.contains(&w.hwnd) && !wins::elsewhere(w.hwnd))
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_next_to_a_game_is_still_measured() {
        assert_eq!(measure_every(true, false, true, 30), Some(5000));
        assert_eq!(measure_every(true, false, false, 30), Some(2000));
        assert_eq!(measure_every(false, true, true, 30), Some(1000));
        assert_eq!(measure_every(false, false, true, 30), None);
    }
    /// Such as when Win brings the bar back over a game.
    #[test]
    fn old_numbers_are_replaced_at_once() {
        assert_eq!(measure_every(true, false, true, 0), Some(0));
        assert_eq!(measure_every(true, false, true, 1), Some(250));
        assert_eq!(measure_every(true, false, true, 2), Some(5000));
    }

    #[test]
    fn every_screen_has_its_own_wallpaper() {
        let picture = |c: u8| os::image::Pixels { w: 1, h: 1, bgra: vec![c, c, c, 255] };
        let mut have = HashMap::new();
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 20));
        assert!(!replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(20))]), "nothing to draw again");
        // A slideshow changes one of them, then a screen is unplugged.
        assert!(replace_pictures(&mut have, vec![(1, picture(10)), (2, picture(30))]));
        assert_eq!((have[&1].bgra[0], have[&2].bgra[0]), (10, 30));
        assert!(replace_pictures(&mut have, vec![(1, picture(10))]) && !have.contains_key(&2));
    }

    #[test]
    fn a_game_behind_the_desktop_covers_nothing() {
        let win = |hwnd, minimized| wins::Win { hwnd, title: String::new(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 1 };
        let all = [win(1, true), win(2, false), win(3, false)];
        let seen = |behind: &[isize]| in_sight(&all, behind).map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((seen(&[]), seen(&[2])), (vec![2, 3], vec![3]));
    }

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn a_game_has_only_the_screens_it_covers() {
        assert!(taken(&[1], 1) && !taken(&[1], 2));
        assert!(taken(&[], 1) && taken(&[], 2));
    }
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
}
