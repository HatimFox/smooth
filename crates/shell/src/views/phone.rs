//! The phone: how full its battery is, sending files to it, and what happened on it lately.
use super::bar::percent;
use super::home::ago;
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::i18n::tr;
use smooth_core::phone::{self, Event, Kind as Can};
use smooth_core::{rect, Rect};
use smooth_platform::notify::Note;

const PAD: f32 = 18.0;
const W: f32 = 380.0;
const HEAD: f32 = 52.0;
const BUTTON: f32 = 38.0;
const TITLE: f32 = 26.0;
const ROW: f32 = 58.0;
const EMPTY: f32 = 110.0;

/// What the phone handed on to Windows, the newest first.
pub fn notes(st: &State) -> impl Iterator<Item = &Note> {
    st.notes.iter().filter(|n| phone::sent(&n.aumid))
}

/// What Phone Link lists beside Start, without what is there as a notification already.
fn events(st: &State) -> impl Iterator<Item = (usize, &Event)> {
    st.phone.events.iter().enumerate().filter(|(_, e)| !notes(st).any(|n| n.title == e.title || n.app == e.title))
}

fn rows(st: &State) -> usize {
    notes(st).count() + events(st).count()
}

/// The things to do apart from sending files.
fn others(st: &State) -> impl Iterator<Item = &phone::Feature> {
    st.phone.features.iter().filter(|f| f.kind != Can::Files)
}

fn has_setup_row(st: &State) -> bool {
    !st.phone.setup.is_empty() || (st.phone.name.is_empty() && st.app(phone::APP).is_some())
}

fn list_top(st: &State) -> f32 {
    let line = |there: bool| if there { BUTTON + 8.0 } else { 0.0 };
    let setup = st.phone.features.is_empty() && !st.phone.setup.is_empty();
    HEAD + 12.0 + line(st.phone.feature(Can::Files).is_some()) + line(others(st).next().is_some()) + line(setup) + 6.0 + TITLE
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if st.phone.name.is_empty() {
        return (W, if has_setup_row(st) { 264.0 } else { 220.0 });
    }
    let list = if rows(st) == 0 { EMPTY } else { rows(st) as f32 * ROW };
    (W, (PAD * 2.0 + list_top(st) + list).min(620.0).min(ctx.h - 90.0))
}

pub fn battery_color(c: &Palette, level: u8) -> Color {
    match level {
        0..=10 => c.bad,
        11..=20 => c.warn,
        _ => c.accent,
    }
}

/// A ring with the phone in it. Without a level there is only the phone.
pub fn mark(ui: &mut Ui, r: Rect, size: f32) {
    let (p, c) = (&ui.st.phone, ui.c);
    if let Some(b) = p.battery {
        ui.p.ring(r.cx(), r.cy(), size * 0.46, size * 0.1, b as f32 / 100.0, battery_color(&c, b), c.track);
    }
    let glyph = if p.battery.is_some() { size * 0.42 } else { size * 0.66 };
    ui.p.icon(g::PHONE, r, glyph, if p.connected { c.text } else { c.dim });
}

fn state(st: &State) -> String {
    if !st.phone.state.is_empty() {
        return st.phone.state.clone();
    }
    if st.phone.connected { tr("Connected") } else { tr("Not connected") }.into()
}

/// What the island says, in words.
pub fn detail(st: &State) -> String {
    let p = &st.phone;
    if p.name.is_empty() {
        return String::new();
    }
    let n = notes(st).count();
    let count = (n > 0).then(|| format!("{}: {n}", tr("Notifications")));
    [Some(p.name.clone()), p.battery.map(|b| percent(b as f32 / 100.0)), Some(state(st)), count].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let p = &st.phone;
    let mut a = ui.p.area().inset(PAD, PAD);
    if p.name.is_empty() {
        let foot = a.cut_bottom(36.0);
        if !p.setup.is_empty() {
            a.cut_bottom(8.0);
            let pair = a.cut_bottom(36.0);
            for (opt, r) in p.setup.iter().zip(pair.columns(p.setup.len(), 8.0)) {
                ui.button(r, None, &opt.name, Kind::Primary, Act::Url(opt.link.clone()));
            }
        } else if let Some(app) = st.app(phone::APP) {
            a.cut_bottom(8.0);
            let open = a.cut_bottom(36.0);
            ui.button(open, Some(g::PHONE), &app.name, Kind::Primary, Act::Url("ms-phone:".into()));
        }
        ui.empty(a, g::PHONE, tr("No phone found"), tr("Connect it in Phone Link or over Bluetooth"));
        ui.button(foot, None, tr("Bluetooth and devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
        return;
    }
    let mut head = a.cut_top(HEAD);
    a.cut_top(12.0);
    mark(ui, head.cut_left(HEAD), HEAD);
    head.cut_left(14.0);
    if let Some(b) = p.battery {
        let t = percent(b as f32 / 100.0);
        let w = ui.p.measure(&t, 24.0, 600).ceil() + 4.0;
        ui.right(&t, head.cut_right(w), 24.0, 600, if b <= 20 { battery_color(&c, b) } else { c.text });
        head.cut_right(8.0);
    }
    ui.text(&p.name, rect(head.x, head.cy() - 21.0, head.w, 22.0), 15.0, 600, c.text);
    ui.text(&state(st), rect(head.x, head.cy() + 2.0, head.w, 18.0), 12.5, 400, c.dim);
    if let Some(f) = p.feature(Can::Files) {
        let r = a.cut_top(BUTTON);
        a.cut_top(8.0);
        let label = if st.phone_drop { tr("Drop here to send") } else { tr("Send files") };
        ui.button(r, Some(g::SEND), label, Kind::Primary, Act::Url(f.link.clone()));
    }
    let more: Vec<_> = others(st).collect();
    if !more.is_empty() {
        let r = a.cut_top(BUTTON);
        a.cut_top(8.0);
        for (f, r) in more.iter().zip(r.columns(more.len(), 8.0)) {
            // Phone Link names them in the language of Windows.
            let s = ui.button(r, Some(glyph(f.kind)), "", Kind::Normal, Act::Url(f.link.clone()));
            s.label = f.name.clone();
            s.tip = Some(f.name.clone());
        }
    }
    if p.features.is_empty() && !p.setup.is_empty() {
        let r = a.cut_top(BUTTON);
        a.cut_top(8.0);
        for (opt, r) in p.setup.iter().zip(r.columns(p.setup.len(), 8.0)) {
            ui.button(r, None, &opt.name, Kind::Primary, Act::Url(opt.link.clone()));
        }
    }
    a.cut_top(6.0);
    ui.text(tr("Recent"), rect(a.x + 2.0, a.y, a.w, TITLE - 6.0), 12.5, 600, c.dim);
    a.cut_top(TITLE);
    match rows(st) {
        0 => ui.empty(a, g::BELL, tr("Nothing here yet"), ""),
        n => ui.out.body = Some((a, n as f32 * ROW)),
    }
}

fn glyph(k: Can) -> char {
    match k {
        Can::Screen => g::MIRROR,
        Can::Messages => g::MESSAGE,
        Can::Calls => g::CALL,
        Can::Photos => g::PICTURE,
        Can::Files => g::SEND,
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for n in notes(st) {
        let mut r = row(ui, &mut a, &format!("{}: {}. {}", n.app, n.title, n.body), Act::NoteOpen(n.id));
        ui.sender(n, r.cut_left(34.0).center(34.0, 34.0));
        r.cut_left(11.0);
        ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
        let time = ago(st, n.at);
        let w = ui.p.measure(&time, 11.5, 400).ceil() + 4.0;
        ui.right(&time, rect(r.right() - w, r.y + 10.0, w, 18.0), 11.5, 400, c.faint);
        let title = if n.title.is_empty() { &n.app } else { &n.title };
        ui.text(title, rect(r.x, r.y + 9.0, r.w - w - 6.0, 20.0), 13.0, 600, c.text);
        let said = n.body.replace('\n', " ");
        let said = [n.app.as_str(), said.as_str()].into_iter().filter(|s| !s.is_empty() && *s != title).collect::<Vec<_>>().join(" · ");
        ui.text(&said, rect(r.x, r.y + 29.0, r.w, 18.0), 12.0, 400, c.dim);
    }
    for (i, e) in events(st) {
        let mut r = row(ui, &mut a, &format!("{}. {}", e.title, e.when), Act::Url(e.link.clone()));
        let q = r.cut_left(34.0).center(34.0, 34.0);
        match st.phone_pictures.get(i).cloned().flatten() {
            Some(b) => ui.p.image(&b, q, 9.0, 1.0),
            None => {
                ui.p.fill(q, 9.0, c.track);
                ui.p.icon(Can::of(&e.link).map_or(g::BELL, glyph), q, 15.0, c.dim);
            }
        }
        r.cut_left(11.0);
        ui.text(&e.title, rect(r.x, r.y + 9.0, r.w, 20.0), 13.0, 600, c.text);
        ui.p.text(&e.when, rect(r.x, r.y + 29.0, r.w, 18.0), TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: false });
    }
}

fn row(ui: &mut Ui, a: &mut Rect, label: &str, act: Act) -> Rect {
    let r = a.cut_top(ROW).inset(0.0, 1.0);
    ui.spot(r, label, 12.0, act);
    r.inset(8.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let event = |t: &str| Event { title: t.into(), when: "Today".into(), link: "ms-phone:photos?a".into(), picture: None };
        st.phone = phone::Phone { name: "Pocket 5".into(), events: vec![event("New photo"), event("Ola")], ..Default::default() };
        let note = |id, aumid: &str, title: &str| Note { id, app: "Chat".into(), aumid: aumid.into(), title: title.into(), body: String::new(), at: 0, face: None, link: None };
        st.notes = vec![note(1, "Microsoft.YourPhone_x!YourPhoneNotifications_a", "Ola"), note(2, "Mail", "New photo")];
        st
    }

    #[test]
    fn nothing_is_listed_twice() {
        let st = state();
        assert_eq!(notes(&st).map(|n| n.id).collect::<Vec<_>>(), [1], "only those of the phone");
        assert_eq!(events(&st).map(|e| e.1.title.as_str()).collect::<Vec<_>>(), ["New photo"]);
    }

    #[test]
    fn the_panel_fits_the_screen() {
        let mut st = state();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1366.0, h: 500.0 };
        let one = size(&st, ctx).1;
        st.phone.events = (0..40).map(|i| Event { title: i.to_string(), ..Default::default() }).collect();
        assert!(size(&st, ctx).1 > one && size(&st, ctx).1 <= 410.0);
    }

    #[test]
    fn setup_options_expand_empty_panel_height() {
        let mut st = state();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1366.0, h: 768.0 };
        st.phone = Default::default();
        let plain = size(&st, ctx).1;
        st.phone.setup =
            vec![phone::Setup { name: "Android™".into(), link: "ms-phone:fre?devicetype=Android".into() }, phone::Setup { name: "iPhone®".into(), link: "ms-phone:fre?devicetype=iOS".into() }];
        assert!(size(&st, ctx).1 > plain);
    }

    #[test]
    fn setup_options_expand_empty_panel_height() {
        let mut st = state();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1366.0, h: 768.0 };
        st.phone = Default::default();
        let plain = size(&st, ctx).1;
        st.phone.setup = vec![
            phone::Setup { name: "Android™".into(), link: "ms-phone:fre?devicetype=Android".into() },
            phone::Setup { name: "iPhone®".into(), link: "ms-phone:fre?devicetype=iOS".into() },
        ];
        assert!(size(&st, ctx).1 > plain);
    }

    #[test]
    fn says_what_is_known() {
        let mut st = state();
        assert_eq!(detail(&st), format!("Pocket 5, {}, {}: 1", tr("Not connected"), tr("Notifications")));
        (st.phone.battery, st.phone.connected) = (Some(80), true);
        assert!(detail(&st).starts_with(&format!("Pocket 5, {}, {}", percent(0.8), tr("Connected"))));
        st.phone = Default::default();
        assert_eq!(detail(&st), "");
    }
}
