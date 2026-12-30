//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, desktops, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

/// Maps interactive Smooth operations to organic Companion reaction categories.
fn companion_action_kind(a: &Act) -> Option<smooth_core::companion::ActionKind> {
    use smooth_core::companion::ActionKind;
    match a {
        Act::Launch(_) | Act::Admin(_) | Act::NewWindow(_) | Act::OpenEmoji | Act::OpenPenMenu | Act::ToggleTouchKeyboard | Act::Reveal(_) => Some(ActionKind::Launch),
        Act::Url(u) => Some(if u.starts_with("ms-screenclip:") { ActionKind::Create } else { ActionKind::Launch }),
        Act::CloseApp(_)
        | Act::EndTask(_)
        | Act::EndProcess(_)
        | Act::CloseWindow(_)
        | Act::DesktopClose(_)
        | Act::NotesClear
        | Act::StashClear
        | Act::StashDelete(_)
        | Act::TodoDelete(_)
        | Act::EventDelete(_)
        | Act::Uninstall(_) => Some(ActionKind::Close),
        Act::DesktopNew
        | Act::Pin(_)
        | Act::StartPin(_, true)
        | Act::TodoDone(_)
        | Act::ColorPicker
        | Act::CopyText
        | Act::RecordVideo
        | Act::CopyCode
        | Act::Copy(_)
        | Act::StashCopy(_)
        | Act::StashPin(_)
        | Act::Paste(_)
        | Act::Edit(_) => Some(ActionKind::Create),
        Act::DesktopSwitch(_)
        | Act::ShowDesktop
        | Act::NightLight
        | Act::Wallpaper(_)
        | Act::Wifi(_)
        | Act::Bluetooth(_)
        | Act::Hotspot(_)
        | Act::NearbySharing
        | Act::Project(_)
        | Act::Mode(_)
        | Act::Plan(_)
        | Act::Mute
        | Act::NextInputLanguage
        | Act::SetInputLanguage(_)
        | Act::Unpin(_)
        | Act::StartPin(_, false)
        | Act::Set(_)
        | Act::Connect(_, _)
        | Act::Disconnect
        | Act::ForgetWifi(_)
        | Act::ToggleTopmost(_)
        | Act::ExportSettings
        | Act::ImportSettings
        | Act::CompanionUndo => Some(ActionKind::System),
        Act::Timer(_) => Some(ActionKind::Focus),
        _ => None,
    }
}

impl App {
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        let reaction = companion_action_kind(&a);
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                if m == Menu::InputLanguage {
                    if self.shown.menu.as_ref().is_some_and(|p| p.what == What::Menu(Menu::InputLanguage)) {
                        self.close_menu();
                        return;
                    }
                    self.st.input_langs = util::input_languages();
                    self.refresh_input_lang();
                    self.open_menu(What::Menu(m), at.monitor, at.from.right(), at.from.y - 6.0);
                } else if m == Menu::WifiAdapter {
                    if self.shown.menu.as_ref().is_some_and(|p| p.what == What::Menu(Menu::WifiAdapter)) {
                        self.close_menu();
                        return;
                    }
                    self.open_menu(What::Menu(m), at.monitor, at.from.x, at.from.bottom() + 4.0);
                } else {
                    self.open_menu(What::Menu(m), at.monitor, at.x, at.y);
                }
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (self.st.cfg.bar.floating_panels && panel_owner(&w).is_some() || matches!(w, What::Widget(smooth_core::config::Island::Apps) | What::Desktops)).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::ToggleTopmost(h) => {
                let on = !wins::is_topmost(h);
                if wins::set_topmost(h, on) {
                    for s in &self.screens {
                        s.raise();
                    }
                    self.dirty |= topic::APPS;
                } else {
                    self.say(tr("Always on top"), tr("That did not work"));
                }
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::CompanionPet => self.companion_pet(),
            Act::CompanionQuick(kind) => self.companion_quick(kind),
            Act::CompanionClear => self.companion_clear(),
            Act::CompanionUndo => self.companion_undo(),
            Act::CompanionOpenPage(page) => self.companion_open_page(page),
            Act::CompanionAppChoice(choice) => self.companion_pick_app(choice),
            Act::CompanionOllamaRefresh => crate::jobs::ollama_models(&self.link, &self.st.cfg.companion),
            Act::CompanionPickModel(model) => {
                self.st.drafts.insert(Field::CompanionModel, TextBox::new(&model));
                self.set(move |c| c.companion.model = model);
            }
            Act::DesktopSwitch(to) => {
                let from = self.st.desktops.iter().position(|d| d.active).unwrap_or(0);
                self.close(false);
                if from != to {
                    desktops::switch(from, to);
                    self.after(Tick::Windows, 180);
                }
            }
            Act::DesktopNew => {
                self.close(false);
                desktops::create();
                self.after(Tick::Windows, 220);
            }
            Act::DesktopClose(target) => {
                if self.st.desktops.len() > 1 {
                    let from = self.st.desktops.iter().position(|d| d.active).unwrap_or(0);
                    self.close(false);
                    desktops::close(from, target);
                    self.after(Tick::Windows, 250);
                }
            }
            Act::TaskView => {
                self.close(false);
                desktops::task_view();
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => {
                self.timer(self.st.cfg.home.focus_minutes * 60, true);
            }
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.companion_sync_focus();
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.companion_sync_focus();
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                if let Some(id) = self.st.net.adapter {
                    if let Some(a) = self.st.net.adapters.iter_mut().find(|a| a.id == id) {
                        a.radio_on = on;
                    }
                }
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::WifiAdapter(id) => {
                self.forget_password();
                self.st.net.adapter = Some(id);
                if let Some(a) = self.st.net.adapters.iter().find(|a| a.id == id) {
                    self.st.net.wifi = Some(a.radio_on);
                }
                self.st.net.networks.clear();
                self.st.net.failed = None;
                self.st.net.blocked = false;
                let _ = self.to.net.send(net::Cmd::SelectAdapter(id));
                self.dirty |= topic::NET | topic::VIEW;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Hotspot(on) => {
                self.st.net.hotspot = Some(on);
                if !on {
                    self.st.net.hotspot_clients = 0;
                }
                let _ = self.to.net.send(net::Cmd::Hotspot(on));
                self.dirty |= topic::NET;
            }
            Act::NearbySharing => {
                let next = self.st.nearby_sharing.next();
                match util::set_nearby_sharing(next) {
                    Some(mode) => {
                        self.st.nearby_sharing = mode;
                        self.dirty |= topic::VIEW;
                    }
                    None => {
                        self.close(false);
                        util::thread("open", || {
                            util::open("ms-settings:crossdevice");
                        });
                    }
                }
            }
            Act::Project(mode) => {
                self.st.projection = Some(mode);
                self.dirty |= topic::VIEW;
                let post = self.link.post(|(p, n)| crate::jobs::Msg::Projection(p, n));
                util::thread("project", move || {
                    let _ = util::set_projection(mode);
                    post((util::projection(), util::monitors().len().max(1)));
                });
            }
            Act::Connect(ssid, ask) => {
                let enterprise = self.st.net.networks.iter().find(|w| w.ssid == ssid).is_some_and(|w| w.security.is_enterprise() && !w.known);
                if enterprise {
                    self.forget_password();
                    self.close(false);
                    util::thread("open", || {
                        util::open("ms-settings:network-wifi");
                    });
                    return;
                }
                if ask {
                    if self.st.wifi_ui.open_password(&ssid) == smooth_core::net::OpenPassword::ResetDraft {
                        self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    }
                    self.show_focus(None);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW | topic::EDIT;
                } else {
                    self.forget_password();
                    self.set_field(None);
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                    self.dirty |= topic::VIEW;
                }
            }
            Act::CancelWifiPassword => {
                self.st.wifi_ui.cancel_password();
                self.st.drafts.remove(&Field::WifiPassword);
                if self.st.field == Some(Field::WifiPassword) {
                    self.set_field(None);
                }
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::ToggleWifiPassword => {
                self.st.wifi_ui.toggle_password();
                self.show_focus(None);
                self.set_field(Some(Field::WifiPassword));
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::Disconnect => {
                self.forget_password();
                let _ = self.to.net.send(net::Cmd::Disconnect);
                self.dirty |= topic::VIEW;
            }
            Act::ForgetWifi(target) => {
                if let smooth_core::net::ForgetStep::Confirmed(profile) = self.st.wifi_ui.click_forget(&target) {
                    self.forget_password();
                    let _ = self.to.net.send(net::Cmd::Forget(profile));
                }
                self.dirty |= topic::VIEW;
            }
            Act::CancelForgetWifi => {
                self.st.wifi_ui.cancel_forget();
                self.dirty |= topic::VIEW;
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                if self.st.mixer {
                    self.st.displays = false;
                }
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Displays => {
                self.st.displays ^= true;
                if self.st.displays {
                    self.st.mixer = false;
                    let _ = self.to.audio.send(audio::Cmd::Watch(false));
                }
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::ExportSettings => jobs::export_settings(&self.link),
            Act::ImportSettings => jobs::import_settings(&self.link),
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::CopyText => {
                self.close(false);
                crate::pick::text_region(&self.link, self.st.input_lang.code.clone(), self.st.pal.accent);
            }
            Act::RecordVideo => {
                self.expect();
                self.close(false);
                util::thread("record", || {
                    // Our own panel should not be in the recording overlay.
                    std::thread::sleep(Duration::from_millis(350));
                    smooth_platform::keys::record_screen();
                });
            }
            Act::OpenEmoji => {
                let target = if self.shown.panel.is_some() { self.before } else { 0 };
                if self.shown.panel.is_some() {
                    self.close(false);
                }
                util::thread("emoji", move || {
                    if target != 0 && wins::exists(target) {
                        wins::activate(target);
                        std::thread::sleep(Duration::from_millis(90));
                    }
                    smooth_platform::keys::open_emoji();
                });
            }
            Act::OpenPenMenu => {
                self.expect();
                if self.shown.panel.is_some() {
                    self.close(false);
                }
                util::thread("pen", || {
                    util::open("ms-penworkspace:");
                });
            }
            Act::ToggleTouchKeyboard => {
                let target = if self.shown.panel.is_some() { self.before } else { 0 };
                if self.shown.panel.is_some() {
                    self.close(false);
                }
                util::thread("touch-kb", move || {
                    if target != 0 && wins::exists(target) {
                        wins::activate(target);
                        std::thread::sleep(Duration::from_millis(60));
                    }
                    util::toggle_touch_keyboard();
                });
            }
            Act::NightLight => match util::toggle_night_light() {
                Some(on) => {
                    self.st.night_light = Some(on);
                    self.dirty |= topic::VIEW;
                }
                None => {
                    self.close(false);
                    util::thread("open", || {
                        util::open("ms-settings:nightlight");
                    });
                }
            },
            Act::NextInputLanguage => self.next_input_language(),
            Act::SetInputLanguage(hkl) => self.set_input_language(hkl),
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
        if let Some(kind) = reaction {
            self.companion_action(kind);
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = smooth_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    pub fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        self.companion_action(smooth_core::companion::ActionKind::Launch);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    pub(crate) fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        if focus {
            self.companion_focus_start();
        }
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, RECT { left, top, right, bottom });
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    pub(crate) fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                let pw = self.st.draft(f).to_string();
                if let Some(ssid) = self.st.wifi_ui.submit_password(&pw) {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(pw)));
                    clear(self);
                    self.set_field(None);
                    self.dirty |= topic::VIEW | topic::EDIT;
                }
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Companion => {
                if !text.is_empty() {
                    clear(self);
                    self.companion_send(text);
                }
            }
            Field::Name | Field::Font | Field::Github | Field::CompanionModel | Field::CompanionEndpoint | Field::CompanionApiKey | Field::CompanionSystemPrompt => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            Field::CompanionModel => self.set(|c| c.companion.model = t),
            Field::CompanionEndpoint => {
                self.set(|c| c.companion.endpoint = t);
                if self.st.cfg.companion.provider == smooth_core::config::CompanionProvider::Ollama {
                    crate::jobs::ollama_models(&self.link, &self.st.cfg.companion);
                }
            }
            Field::CompanionApiKey => self.set(|c| c.companion.api_key = t),
            Field::CompanionSystemPrompt => self.set(|c| c.companion.system_prompt = t),
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
