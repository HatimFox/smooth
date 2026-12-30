//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{BarStyle, Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
/// Tighter spacing between islands when they share one unified Dock or Full-width bar.
pub const UNIFIED_GAP: f32 = 4.0;
/// Horizontal padding around the islands inside a floating macOS-style Dock.
pub const DOCK_PAD: f32 = 6.0;
pub const MARGIN: f32 = 8.0;
/// Flush height of the full-width Windows 11-style taskbar.
pub const FULL_H: f32 = 48.0;
/// The strip kept free for the floating bar (Islands / Dock).
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Reserved edge height for the current bar style.
pub fn strip(st: &State) -> f32 {
    if st.cfg.look.bar_style == BarStyle::Full {
        FULL_H
    } else {
        STRIP
    }
}

/// Shape of the single unified bar backdrop `(rect, corner_radius, cast_shadow)` for `Dock` and `Full` modes.
/// Returns `None` in `Islands` mode where each island has its own glass.
pub fn bar_shell(st: &State, ctx: Ctx, places: &[(Island, Rect)]) -> Option<(Rect, f32, bool)> {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    match st.cfg.look.bar_style {
        BarStyle::Islands => None,
        BarStyle::Dock => {
            let (mut min_x, mut max_r) = (f32::MAX, f32::MIN);
            for (_, r) in places {
                min_x = min_x.min(r.x);
                max_r = max_r.max(r.right());
            }
            if min_x > max_r {
                return None;
            }
            let h = bar::pill_height(st);
            let left = (min_x - DOCK_PAD).max(MARGIN).floor();
            let right = (max_r + DOCK_PAD).min(ctx.w - MARGIN).ceil();
            let w = (right - left).max(h);
            let y = if bottom { ctx.h - MARGIN - h } else { MARGIN };
            Some((rect(left, y, w, h), (h / 2.0).min(24.0), true))
        }
        BarStyle::Full => {
            let h = bar::pill_height(st).max(FULL_H);
            let y = if bottom { ctx.h - h } else { 0.0 };
            Some((rect(0.0, y, ctx.w, h), 0.0, false))
        }
    }
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let style = st.cfg.look.bar_style;
    let gap = if style == BarStyle::Islands { GAP } else { UNIFIED_GAP };
    let edge_margin = if style == BarStyle::Dock { MARGIN + DOCK_PAD } else { MARGIN };
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    // The companion lives on the primary screen only, and leaves the taskbar row when floating freely on screen.
    items.retain(|i| i.kind != Island::Companion || (!st.cfg.companion.floating && (st.main == 0 || ctx.monitor == st.main)));
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + gap).sum();
        let (least, room) = (10.0 + bar::SLOT * 2.0, ctx.w - edge_margin * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // In Islands and Full modes, Show Desktop pins to its outer corner; in Dock mode it stays inside the single floating dock.
    let split_corner = style != BarStyle::Dock;
    let corner_left = split_corner && items.first().is_some_and(|i| i.kind == Island::ShowDesktop);
    let corner = if corner_left {
        let i = items.remove(0);
        Some(Placed { kind: i.kind, x: MARGIN, w: i.w })
    } else if split_corner {
        items.pop_if(|i| i.kind == Island::ShowDesktop).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w })
    } else {
        None
    };
    let mut placed = row(&items, ctx.w, gap);
    let fits_corner = |placed: &[Placed<Island>], c: &Placed<Island>| {
        if corner_left {
            placed.first().is_none_or(|p| c.x + c.w + gap <= p.x)
        } else {
            placed.last().is_none_or(|p| p.x + p.w + gap <= c.x)
        }
    };
    let corner = corner.filter(|c| {
        let room = fits_corner(&placed, c);
        if !room {
            if corner_left {
                items.insert(0, Item { kind: c.kind, w: c.w });
            } else {
                items.push(Item { kind: c.kind, w: c.w });
            }
            placed = row(&items, ctx.w, gap);
        }
        room
    });
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, gap, edge_margin);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    if let Some(c) = corner.filter(|c| fits_corner(&placed, c)) {
        if corner_left {
            placed.insert(0, c);
        } else {
            placed.push(c);
        }
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        let y = match style {
            BarStyle::Islands => {
                // Panels grow away from the edge.
                if bottom {
                    line + rest / 2.0 - h
                } else {
                    line - rest / 2.0
                }
            }
            BarStyle::Dock => {
                let shell_h = bar::pill_height(st);
                let top = if bottom { ctx.h - MARGIN - shell_h } else { MARGIN };
                top + (shell_h - h) / 2.0
            }
            BarStyle::Full => {
                let shell_h = bar::pill_height(st).max(FULL_H);
                let top = if bottom { ctx.h - shell_h } else { 0.0 };
                top + (shell_h - h) / 2.0
            }
        };
        (p.kind, rect(p.x, y, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let bar_h = match st.cfg.look.bar_style {
        BarStyle::Full => bar::pill_height(st).max(FULL_H),
        _ => MARGIN + bar::pill_height(st),
    };
    let inset = bar_h + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let floor = if st.cfg.look.bar_style == BarStyle::Full { FULL_H } else { MARGIN + bar::PILL_H };
    let bottom = ctx.h - floor;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(floor - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let band = strip(st);
    if if bottom { y > ctx.h - band } else { y < band } {
        return above(st, ctx, rect(x, if bottom { ctx.h - band } else { band }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // At the left end it goes to the far-left corner too, leaving the rest centred.
        st.cfg.bar.order.rotate_right(1);
        let mut left = islands(&st, &sh, &mut ctx, None);
        let (li, lr) = left.remove(0);
        assert_eq!((li, lr.x, lr.w, lr.h), (Island::ShowDesktop, MARGIN, bar::H, bar::H));
        assert_eq!(left, before, "the others do not make room for it on the left either");
        // Without room to stand apart, it joins the row seamlessly.
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn dock_and_full_styles_wrap_islands_in_a_single_shell() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.add_island(Island::ShowDesktop);

        // Islands: no unified shell.
        let v = islands(&st, &sh, &mut ctx, None);
        assert!(bar_shell(&st, ctx, &v).is_none());

        // Dock: one floating rounded piece spanning all islands including ShowDesktop.
        st.cfg.look.bar_style = BarStyle::Dock;
        let v = islands(&st, &sh, &mut ctx, None);
        let (r, rad, shadow) = bar_shell(&st, ctx, &v).unwrap();
        assert!(shadow);
        assert!(rad > 18.0);
        assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN);
        assert_eq!(r.bottom(), ctx.h - MARGIN);
        // Every island sits inside the unified dock.
        assert!(v.iter().all(|(_, ir)| ir.x >= r.x && ir.right() <= r.right()));

        // Full: flush edge-to-edge full-width Windows 11-style bar without drop shadow.
        st.cfg.look.bar_style = BarStyle::Full;
        let v = islands(&st, &sh, &mut ctx, None);
        let (r, rad, shadow) = bar_shell(&st, ctx, &v).unwrap();
        assert!(!shadow);
        assert_eq!((r.x, r.w, r.h, r.bottom(), rad), (0.0, ctx.w, FULL_H, ctx.h, 0.0));
        assert_eq!(strip(&st), FULL_H);
    }

    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }

    #[test]
    fn companion_appears_only_on_the_primary_screen() {
        let sh = shared();
        let (mut primary, mut st) = screen(1920.0, 1080.0);
        primary.monitor = 1;
        st.main = 1;
        assert!(st.cfg.bar.order.contains(&Island::Companion));
        let mut secondary = primary;
        secondary.monitor = 2;

        let on_main = islands(&st, &sh, &mut primary, None);
        let on_other = islands(&st, &sh, &mut secondary, None);
        assert!(on_main.iter().any(|(i, _)| *i == Island::Companion));
        assert!(!on_other.iter().any(|(i, _)| *i == Island::Companion));

        // When floating mode is enabled, the companion leaves the taskbar row on all monitors.
        st.cfg.companion.floating = true;
        let on_main_float = islands(&st, &sh, &mut primary, None);
        assert!(!on_main_float.iter().any(|(i, _)| *i == Island::Companion));
    }
}
