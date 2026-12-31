//! The living vector AI companion island (minimalist OLED robot eyes), floating reaction stickers,
//! and AI chat panel (Ollama, Gemini, OpenAI-compatible).
use crate::state::{Act, CompanionMode, Field, Page, State, What};
use crate::ui::*;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_compose::Painter;
use smooth_core::ai_chat::{self, ChatMessage, ChatRole, QuickPrompt};
use smooth_core::color::{rgb, Color};
use smooth_core::companion::{Mood, Sticker, WeatherMood};
use smooth_core::config::{CompanionProvider, CompanionStyle};
use smooth_core::i18n::tr;
use smooth_core::snake::{Dir, SnakeOutcome, SnakePhase, GRID_H, GRID_W};
use smooth_core::xo::{Cell, Outcome};
use smooth_core::{rect, Rect};

/// Width of the companion pill on the bar (`H = 40.0`).
pub const W: f32 = 58.0;

/// Chat panel dimensions.
const PANEL_W: f32 = 436.0;
const PANEL_H: f32 = 496.0;
const PAD: f32 = 16.0;

pub fn panel_size(ctx: Ctx) -> (f32, f32) {
    (PANEL_W.min(ctx.w - 24.0), PANEL_H.min(ctx.h - 24.0))
}

pub fn provider_name(p: CompanionProvider) -> &'static str {
    match p {
        CompanionProvider::BuiltIn => tr("Built-in"),
        CompanionProvider::Ollama => "Ollama",
        CompanionProvider::Gemini => "Gemini",
        CompanionProvider::OpenAi => "OpenAI",
    }
}

pub fn brain_summary(cfg: &smooth_core::config::CompanionCfg) -> String {
    if cfg.provider == CompanionProvider::BuiltIn {
        format!("{} · {}", tr("Built-in"), tr("Offline"))
    } else {
        format!("{} · {}", provider_name(cfg.provider), ai_chat::effective_model(cfg))
    }
}

/// Default size of an icon-only floating sticker pill above the companion island.
pub const STICKER_SIZE: (f32, f32) = (36.0, 28.0);

/// Short expressive weather caption shown alongside the vector icon inside weather stickers.
pub fn sticker_caption(st: &State, sticker: Sticker) -> Option<String> {
    let w = st.weather.as_ref()?;
    let temp = bar::degrees(st, w.temp);
    let wind = format!("{:.0} {}", w.wind, tr("km/h"));
    let text = match sticker {
        Sticker::Cold => tr("Brrr! {}").replace("{}", &temp),
        Sticker::Hot => tr("So hot! {}").replace("{}", &temp),
        Sticker::Rain => tr("Rainy · {}").replace("{}", &temp),
        Sticker::Snow => tr("Snow! {}").replace("{}", &temp),
        Sticker::Wind => tr("Windy! {}").replace("{}", &wind),
        Sticker::Storm => tr("Storm! {}").replace("{}", &temp),
        Sticker::Fog => tr("Foggy · {}").replace("{}", &temp),
        Sticker::Sun => tr("Nice · {}").replace("{}", &temp),
        Sticker::Moon => tr("Clear night · {}").replace("{}", &temp),
        _ => return None,
    };
    Some(text)
}

/// Computes the glass pill dimensions for `sticker` (icon-only or expressive weather message pill).
pub fn sticker_size(st: &State, sh: &Shared, sticker: Sticker) -> (f32, f32) {
    match sticker_caption(st, sticker) {
        Some(text) => {
            let tw = sh.measure(&text, 12.0, 600, None).0.ceil();
            ((29.0 + tw + 12.0).max(56.0), STICKER_SIZE.1)
        }
        None => STICKER_SIZE,
    }
}

/// Returns `(top_glow, bottom_rich)` colours for the minimalist OLED robot eyes.
fn eye_colors(ui: &Ui) -> (Color, Color) {
    let c = ui.c;
    match ui.st.cfg.companion.style {
        CompanionStyle::Accent => {
            if c.dark {
                (c.accent.mix(Color::WHITE, 0.24), c.accent)
            } else {
                (c.accent.mix(Color::WHITE, 0.12), c.accent.mix(rgb(0x0f172a), 0.14))
            }
        }
        // Iconic Anki Vector emerald green OLED glow.
        CompanionStyle::Classic => {
            if c.dark {
                (rgb(0x22ee6a), rgb(0x0ab84a))
            } else {
                (rgb(0x16c957), rgb(0x0b963d))
            }
        }
        // Electric Cozmo cyan OLED glow.
        CompanionStyle::Vivid => {
            if c.dark {
                (rgb(0x38e2ff), rgb(0x0891d8))
            } else {
                (rgb(0x0ea5e9), rgb(0x0369a1))
            }
        }
    }
}

/// Paints a single minimalist Vector-robot rounded-square OLED eye onto `p`.
fn paint_robot_eye(p: &Painter, dark: bool, center: (f32, f32), size: (f32, f32), closure: f32, cols: (Color, Color)) {
    let ((cx, cy), (w, h), (top, bot)) = (center, size, cols);
    let open_h = (h * (1.0 - closure * 0.86)).max(2.2);
    let r = rect(cx - w * 0.5, cy - open_h * 0.5, w, open_h);
    let radius = (w.min(open_h) * 0.36).min(5.0);
    if dark {
        p.fill(r.inset(-1.8, -1.8), radius + 1.8, top.alpha(0.16));
    }
    p.fill_gradient(r, radius, &[(0.0, top), (1.0, bot)], false);
}

fn draw_robot_eye(ui: &mut Ui, center: (f32, f32), size: (f32, f32), closure: f32, cols: (Color, Color)) {
    paint_robot_eye(ui.p, ui.c.dark, center, size, closure, cols);
}

fn draw_robot_eye_tilted(ui: &mut Ui, center: (f32, f32), size: (f32, f32), closure: f32, angle_deg: f32, cols: (Color, Color)) {
    let dark = ui.c.dark;
    ui.p.rotated(center.0, center.1, angle_deg, |p| paint_robot_eye(p, dark, center, size, closure, cols));
}

fn draw_dizzy_eye(ui: &mut Ui, center: (f32, f32), phase: f32, cols: (Color, Color)) {
    let ((ex, ey), (top, bot)) = (center, cols);
    if ui.c.dark {
        ui.p.circle(ex, ey, 7.2, top.alpha(0.14));
    }
    ui.p.arc(ex, ey, 5.3, 2.3, phase, phase + 0.72, top);
    ui.p.arc(ex, ey, 2.4, 1.9, phase + 0.45, phase + 1.02, bot.mix(Color::WHITE, 0.25));
}

fn draw_happy_arcs(ui: &mut Ui, left: (f32, f32), right: (f32, f32), col: Color) {
    if ui.c.dark {
        ui.p.arc(left.0, left.1 + 3.0, 5.6, 4.4, -0.20, 0.20, col.alpha(0.18));
        ui.p.arc(right.0, right.1 + 3.0, 5.6, 4.4, -0.20, 0.20, col.alpha(0.18));
    }
    ui.p.arc(left.0, left.1 + 3.0, 5.6, 2.8, -0.20, 0.20, col);
    ui.p.arc(right.0, right.1 + 3.0, 5.6, 2.8, -0.20, 0.20, col);
}

/// Draws expressive minimalist OLED animations tailored to live local weather.
fn draw_weather_eyes(ui: &mut Ui, r: Rect, kind: WeatherMood, step: u8, day: bool, base: (Color, Color)) {
    let dark = ui.c.dark;
    let phase = (step as f32) * (std::f32::consts::TAU / 24.0);
    match kind {
        WeatherMood::Cold => {
            let cols = if dark { (rgb(0x67e8f9), rgb(0x0284c7)) } else { (rgb(0x06b6d4), rgb(0x0369a1)) };
            let burst = (step % 14) < 10;
            let sx = if burst {
                if step.is_multiple_of(2) {
                    1.6
                } else {
                    -1.6
                }
            } else {
                0.0
            };
            let sy = if burst && step.is_multiple_of(3) { 0.6 } else { 0.0 };
            draw_robot_eye_tilted(ui, (r.cx() - 7.5 + sx, r.cy() + 0.6 + sy), (11.6, 9.8), 0.0, -11.0, cols);
            draw_robot_eye_tilted(ui, (r.cx() + 7.5 + sx, r.cy() + 0.6 + sy), (11.6, 9.8), 0.0, 11.0, cols);
        }
        WeatherMood::Hot => {
            let cols = if dark { (rgb(0xfb923c), rgb(0xea580c)) } else { (rgb(0xf97316), rgb(0xc2410c)) };
            let sigh = (phase * 0.5).sin();
            let dy = 1.4 + sigh * 0.9;
            let h = 7.4 + sigh * 0.7;
            draw_robot_eye_tilted(ui, (r.cx() - 8.6, r.cy() + dy), (13.0, h), 0.0, -5.0, cols);
            draw_robot_eye_tilted(ui, (r.cx() + 8.6, r.cy() + dy), (13.0, h), 0.0, 5.0, cols);
            // Animated cyan sweat drop sliding down beside the right eye.
            let u = ((18 - (step % 18)) as f32) / 18.0;
            let drop_y = r.cy() - 8.2 + u * 14.5;
            let alpha = (1.0 - (u - 0.75).max(0.0) * 4.0).clamp(0.0, 1.0);
            let drop_col = (if dark { rgb(0x38bdf8) } else { rgb(0x0284c7) }).alpha(alpha);
            let dx = r.cx() + 18.2;
            ui.p.line(dx, drop_y - 2.4, dx, drop_y, 1.7, drop_col);
            ui.p.circle(dx, drop_y + 0.6, 1.9, drop_col);
        }
        WeatherMood::Rain => {
            let cols = if dark { (rgb(0x60a5fa), rgb(0x2563eb)) } else { (rgb(0x3b82f6), rgb(0x1d4ed8)) };
            let streak = cols.0.alpha(if dark { 0.34 } else { 0.42 });
            for i in 0..3 {
                let u = ((step as usize + i * 7) % 14) as f32 / 14.0;
                let x = r.x + 12.0 + i as f32 * 17.0 - u * 4.0;
                let y = r.y + 5.0 + u * 24.0;
                ui.p.line(x, y, x - 2.2, y + 5.2, 1.3, streak);
            }
            let ox = (phase * 0.5).sin() * 2.4;
            let blink = if step % 22 == 1 { 0.75 } else { 0.0 };
            draw_robot_eye_tilted(ui, (r.cx() - 8.4 + ox, r.cy() - 1.6), (12.2, 11.4), blink, -5.0, cols);
            draw_robot_eye_tilted(ui, (r.cx() + 8.4 + ox, r.cy() - 1.6), (12.2, 11.4), blink, 5.0, cols);
        }
        WeatherMood::Snow => {
            let cols = if dark { (rgb(0xe0f2fe), rgb(0x38bdf8)) } else { (rgb(0x0ea5e9), rgb(0x0284c7)) };
            let flake = (if dark { Color::WHITE } else { rgb(0x0284c7) }).alpha(0.55);
            for i in 0..4 {
                let u = ((step as usize + i * 6) % 20) as f32 / 20.0;
                let x = r.x + 10.0 + i as f32 * 12.5 + (u * std::f32::consts::TAU + i as f32).sin() * 2.2;
                let y = r.y + 5.0 + u * 27.0;
                ui.p.circle(x, y, 1.3, flake);
            }
            let ox = (phase * 0.45).sin() * 3.0;
            draw_robot_eye(ui, (r.cx() - 8.5 + ox, r.cy() - 1.4), (12.4, 13.8), 0.0, cols);
            draw_robot_eye(ui, (r.cx() + 8.5 + ox, r.cy() - 1.4), (12.4, 13.8), 0.0, cols);
        }
        WeatherMood::Windy => {
            let cols = if dark { (rgb(0x2dd4bf), rgb(0x0d9488)) } else { (rgb(0x14b8a6), rgb(0x0f766e)) };
            let gust = (phase * 0.9).sin() * 0.5 + 0.5;
            let ox = 1.0 + gust * 3.6;
            let h = 6.6 - gust * 1.4;
            let streak = cols.0.alpha(if dark { 0.36 } else { 0.44 });
            for i in 0..2 {
                let u = ((step as usize + i * 6) % 10) as f32 / 10.0;
                let x = r.x + 6.0 + u * 34.0;
                let y = r.y + if i == 0 { 8.5 } else { 31.0 };
                ui.p.line(x, y, x + 9.0, y, 1.4, streak);
            }
            draw_robot_eye_tilted(ui, (r.cx() - 8.6 + ox, r.cy() + 0.3), (12.8, h), 0.0, 12.0 * (0.4 + gust * 0.6), cols);
            draw_robot_eye_tilted(ui, (r.cx() + 8.6 + ox, r.cy() + 0.3), (12.8, h), 0.0, 12.0 * (0.4 + gust * 0.6), cols);
        }
        WeatherMood::Storm => {
            let flash = (step % 22) < 3;
            if flash {
                let bolt = if dark { (rgb(0xfef08a), rgb(0xfacc15)) } else { (rgb(0xeab308), rgb(0xca8a04)) };
                let jolt = if step.is_multiple_of(2) { -1.4 } else { 1.4 };
                draw_robot_eye(ui, (r.cx() - 8.6 + jolt, r.cy() - 1.2), (13.6, 15.0), 0.0, bolt);
                draw_robot_eye(ui, (r.cx() + 8.6 + jolt, r.cy() - 1.2), (13.6, 15.0), 0.0, bolt);
            } else {
                let cols = if dark { (rgb(0xa78bfa), rgb(0x6d28d9)) } else { (rgb(0x8b5cf6), rgb(0x5b21b6)) };
                let ox = (phase * 0.6).sin() * 1.8;
                draw_robot_eye_tilted(ui, (r.cx() - 8.0 + ox, r.cy() + 0.4), (11.8, 9.2), 0.0, -9.0, cols);
                draw_robot_eye_tilted(ui, (r.cx() + 8.0 + ox, r.cy() + 0.4), (11.8, 9.2), 0.0, 9.0, cols);
            }
        }
        WeatherMood::Fog => {
            let cols = if dark { (rgb(0xcbd5e1), rgb(0x64748b)) } else { (rgb(0x475569), rgb(0x334155)) };
            let ox = (phase * 0.4).sin() * 3.8;
            draw_robot_eye(ui, (r.cx() - 8.6 + ox, r.cy() - 0.6), (13.0, 6.8), 0.0, cols);
            draw_robot_eye(ui, (r.cx() + 8.6 + ox, r.cy() - 0.6), (13.0, 6.8), 0.0, cols);
            let mist = cols.0.alpha(if dark { 0.30 } else { 0.35 });
            let drift = (phase * 0.35).cos() * 3.0;
            ui.p.line(r.cx() - 14.0 + drift, r.cy() + 9.5, r.cx() + 8.0 + drift, r.cy() + 9.5, 2.0, mist);
            ui.p.line(r.cx() - 6.0 - drift, r.cy() + 12.6, r.cx() + 14.0 - drift, r.cy() + 12.6, 1.8, mist.alpha(0.22));
        }
        WeatherMood::Pleasant => {
            if day {
                let warm = if dark { (rgb(0xfde047), rgb(0xf59e0b)) } else { (rgb(0xf59e0b), rgb(0xd97706)) };
                let bob = (phase * 0.8).sin() * 1.4;
                if (step % 22) < 9 {
                    draw_happy_arcs(ui, (r.cx() - 8.6, r.cy() + bob), (r.cx() + 8.6, r.cy() + bob), warm.0);
                } else {
                    draw_robot_eye(ui, (r.cx() - 8.6, r.cy() - 0.8 + bob), (12.8, 13.4), 0.0, warm);
                    draw_robot_eye(ui, (r.cx() + 8.6, r.cy() - 0.8 + bob), (12.8, 13.4), 0.0, warm);
                }
            } else {
                let night = if dark { (rgb(0xa5b4fc), rgb(0x6366f1)) } else { (base.0, base.1) };
                let ox = (phase * 0.4).sin() * 2.2;
                let blink = if (step % 24) < 2 { 0.65 } else { 0.0 };
                draw_robot_eye(ui, (r.cx() - 8.6 + ox, r.cy() - 1.4), (12.4, 11.4), blink, night);
                draw_robot_eye(ui, (r.cx() + 8.6 + ox, r.cy() - 1.4), (12.4, 11.4), blink, night);
            }
        }
    }
}

/// Draws the minimalist Vector-robot face inside its bar island.
pub fn draw_island(ui: &mut Ui, r: Rect) {
    let comp = &ui.st.companion;
    let (top, bot) = eye_colors(ui);

    // Subtle OLED ambient tint inside the glass pill.
    let dark = ui.c.dark;
    let ambient = match comp.mood {
        Mood::Sleepy => None,
        Mood::Drowsy | Mood::Yawn | Mood::NodOff => Some(top.alpha(if dark { 0.04 } else { 0.03 })),
        Mood::Giggle => Some(top.mix(Color::WHITE, 0.16).alpha(if dark { 0.12 } else { 0.08 })),
        Mood::Celebrate => Some((if dark { rgb(0xfbbf24) } else { rgb(0xf59e0b) }).alpha(if dark { 0.15 } else { 0.10 })),
        Mood::Nervous => Some((if dark { rgb(0x38bdf8) } else { rgb(0x0284c7) }).alpha(if dark { 0.13 } else { 0.08 })),
        Mood::Sad => Some((if dark { rgb(0x60a5fa) } else { rgb(0x3b82f6) }).alpha(if dark { 0.10 } else { 0.06 })),
        Mood::Focus => Some(ui.c.accent.alpha(if dark { 0.11 } else { 0.07 })),
        Mood::Annoyed => Some((if dark { rgb(0xffb340) } else { rgb(0xd97706) }).alpha(if dark { 0.10 } else { 0.06 })),
        Mood::Angry => Some((if dark { rgb(0xff453a) } else { rgb(0xdc2626) }).alpha(if dark { 0.14 } else { 0.09 })),
        Mood::Dizzy => Some(top.alpha(if dark { 0.11 } else { 0.07 })),
        Mood::Thinking => Some(top.mix(Color::WHITE, 0.18).alpha(if dark { 0.12 } else { 0.08 })),
        Mood::Speaking => Some(top.mix(Color::WHITE, 0.14).alpha(if dark { 0.11 } else { 0.07 })),
        Mood::Weather(kind) => Some(match kind {
            WeatherMood::Cold => rgb(0x38bdf8).alpha(if dark { 0.13 } else { 0.08 }),
            WeatherMood::Hot => rgb(0xf97316).alpha(if dark { 0.13 } else { 0.08 }),
            WeatherMood::Rain => rgb(0x3b82f6).alpha(if dark { 0.11 } else { 0.07 }),
            WeatherMood::Snow => rgb(0xbae6fd).alpha(if dark { 0.12 } else { 0.07 }),
            WeatherMood::Windy => rgb(0x14b8a6).alpha(if dark { 0.11 } else { 0.07 }),
            WeatherMood::Storm if (comp.weather_step % 22) < 3 => rgb(0xfacc15).alpha(if dark { 0.22 } else { 0.15 }),
            WeatherMood::Storm => rgb(0x8b5cf6).alpha(if dark { 0.12 } else { 0.07 }),
            WeatherMood::Fog => rgb(0x94a3b8).alpha(if dark { 0.10 } else { 0.06 }),
            WeatherMood::Pleasant if comp.weather_day => rgb(0xfacc15).alpha(if dark { 0.11 } else { 0.07 }),
            WeatherMood::Pleasant => rgb(0x818cf8).alpha(if dark { 0.10 } else { 0.06 }),
        }),
        _ => Some(top.alpha(if dark { 0.07 } else { 0.05 })),
    };
    if let Some(tint) = ambient {
        ui.p.fill(r.inset(3.0, 3.0), (r.h - 6.0) / 2.0, tint);
    }

    let (gx, gy) = comp.gaze;
    let (ox, oy) = (gx * 4.2, gy * 3.0);
    let sx = comp.shiver_offset();
    let lx = r.cx() - 8.6 + ox + sx;
    let rx = r.cx() + 8.6 + ox + sx;
    let cy = r.cy() + oy;
    let closure = comp.closure();

    match comp.mood {
        Mood::Happy => {
            let lift = if comp.idle_anim_step > 0 {
                let u = (comp.idle_anim_step as f32) / 18.0;
                -((u * std::f32::consts::PI).sin()) * 1.5
            } else {
                0.0
            };
            draw_happy_arcs(ui, (lx, cy + lift), (rx, cy + lift), top);
        }
        Mood::Giggle => {
            let u = 1.0 - (comp.idle_anim_step as f32) / 26.0;
            let bounce = -((u * std::f32::consts::PI * 3.0).sin().abs()) * 2.8;
            let wiggle = (u * std::f32::consts::TAU * 1.5).sin() * 1.2;
            let bright = top.mix(Color::WHITE, 0.18);
            draw_happy_arcs(ui, (r.cx() - 8.6 + wiggle, r.cy() + bounce), (r.cx() + 8.6 + wiggle, r.cy() + bounce), bright);
        }
        Mood::Scan => {
            let s = comp.idle_anim_step;
            let (pan, tilt, h) = if s > 22 {
                let t = ((34 - s) as f32 / 12.0).clamp(0.0, 1.0);
                (-4.2 * t, -6.0 * t, 9.8)
            } else if s > 10 {
                let t = ((22 - s) as f32 / 12.0).clamp(0.0, 1.0);
                (-4.2 + 8.4 * t, -6.0 + 12.0 * t, 9.8)
            } else {
                let t = ((10 - s) as f32 / 10.0).clamp(0.0, 1.0);
                (4.2 * (1.0 - t), 6.0 * (1.0 - t), 9.8 + 2.6 * t)
            };
            draw_robot_eye_tilted(ui, (r.cx() - 8.6 + pan, r.cy() - 0.6), (13.0, h), 0.0, tilt, (top, bot));
            draw_robot_eye_tilted(ui, (r.cx() + 8.6 + pan, r.cy() - 0.6), (13.0, h), 0.0, tilt, (top, bot));
        }
        Mood::Yawn => {
            let u = 1.0 - (comp.idle_anim_step as f32) / 32.0;
            let squint = (u * std::f32::consts::PI).sin().clamp(0.0, 1.0);
            let h = 12.4 - squint * 8.8;
            let dy = squint * 1.8;
            let dim = (top.alpha(1.0 - squint * 0.34), bot.alpha(1.0 - squint * 0.34));
            draw_robot_eye(ui, (r.cx() - 8.6, r.cy() + dy), (12.8, h), 0.0, dim);
            draw_robot_eye(ui, (r.cx() + 8.6, r.cy() + dy), (12.8, h), 0.0, dim);
        }
        Mood::Drowsy => {
            let dim = (top.alpha(if ui.c.dark { 0.78 } else { 0.74 }), bot.alpha(if ui.c.dark { 0.78 } else { 0.74 }));
            draw_robot_eye_tilted(ui, (lx, cy + 1.0), (12.8, 7.6), closure, -7.0, dim);
            draw_robot_eye_tilted(ui, (rx, cy + 1.0), (12.8, 7.6), closure, 7.0, dim);
        }
        Mood::NodOff => {
            let s = comp.idle_anim_step;
            if s > 16 {
                // Eyes slowly droop downward and nearly close as sleep creeps in.
                let t = ((42 - s) as f32 / 26.0).clamp(0.0, 1.0);
                let h = 7.6 - t * 4.8;
                let dy = 1.0 + t * 2.6;
                let tilt = 7.0 + t * 4.0;
                let a = 0.78 - t * 0.24;
                let dim = (top.alpha(a), bot.alpha(a));
                draw_robot_eye_tilted(ui, (r.cx() - 8.6, r.cy() + dy), (12.8, h), 0.0, -tilt, dim);
                draw_robot_eye_tilted(ui, (r.cx() + 8.6, r.cy() + dy), (12.8, h), 0.0, tilt, dim);
            } else if s > 9 {
                // Brief drowsy pause almost asleep.
                let dim = (top.alpha(0.54), bot.alpha(0.54));
                draw_robot_eye_tilted(ui, (r.cx() - 8.6, r.cy() + 3.6), (12.8, 2.8), 0.0, -11.0, dim);
                draw_robot_eye_tilted(ui, (r.cx() + 8.6, r.cy() + 3.6), (12.8, 2.8), 0.0, 11.0, dim);
            } else {
                // Sudden cute jolt wide awake fighting off sleep, then easing back down.
                let t = ((9 - s) as f32 / 8.0).clamp(0.0, 1.0);
                let h = 14.0 - t * 5.8;
                let dy = -1.2 + t * 2.0;
                let bright = (top.mix(Color::WHITE, 0.14 * (1.0 - t)), bot);
                draw_robot_eye(ui, (r.cx() - 8.6, r.cy() + dy), (13.0, h), 0.0, bright);
                draw_robot_eye(ui, (r.cx() + 8.6, r.cy() + dy), (13.0, h), 0.0, bright);
            }
        }
        Mood::Wink => {
            draw_robot_eye(ui, (lx, cy), (12.6, 12.6), 0.0, (top, bot));
            if ui.c.dark {
                ui.p.arc(rx, cy + 3.2, 5.6, 4.4, -0.20, 0.20, top.alpha(0.18));
            }
            ui.p.arc(rx, cy + 3.2, 5.6, 2.8, -0.20, 0.20, top);
        }
        Mood::Sleepy => {
            let dim = (top.alpha(if ui.c.dark { 0.58 } else { 0.52 }), bot.alpha(if ui.c.dark { 0.58 } else { 0.52 }));
            draw_robot_eye(ui, (r.cx() - 8.6, r.cy() + 1.2), (12.2, 3.2), 0.0, dim);
            draw_robot_eye(ui, (r.cx() + 8.6, r.cy() + 1.2), (12.2, 3.2), 0.0, dim);
        }
        Mood::Surprised => {
            let bright = (top.mix(Color::WHITE, 0.14), top);
            let turn = gx.abs().clamp(0.0, 1.0);
            let extra_x = gx * 2.4;
            let half_gap = 8.6 - turn * 0.7;
            let (lw, lh, rw, rh) =
                if gx < 0.0 { (13.4 - turn * 2.0, 15.2 - turn * 1.4, 13.4 + turn * 0.3, 15.2 + turn * 0.3) } else { (13.4 + turn * 0.3, 15.2 + turn * 0.3, 13.4 - turn * 2.0, 15.2 - turn * 1.4) };
            draw_robot_eye(ui, (r.cx() - half_gap + ox + extra_x + sx, cy), (lw, lh), closure, bright);
            draw_robot_eye(ui, (r.cx() + half_gap + ox + extra_x + sx, cy), (rw, rh), closure, bright);
        }
        Mood::Curious => {
            let (ls, rs) = if gx >= 0.0 { ((13.4, 14.0), (11.2, 10.2)) } else { ((11.2, 10.2), (13.4, 14.0)) };
            draw_robot_eye(ui, (lx, cy), ls, closure, (top, bot));
            draw_robot_eye(ui, (rx, cy), rs, closure, (top, bot));
        }
        Mood::Celebrate => {
            let u = 1.0 - (comp.idle_anim_step as f32) / 48.0;
            let bounce = -((u * std::f32::consts::PI * 4.0).sin().abs()) * 3.0;
            let sway = (u * std::f32::consts::TAU * 2.0).sin() * 1.4;
            let gold = if dark { rgb(0xfde047) } else { rgb(0xd97706) };
            let bright = top.mix(gold, 0.45);
            draw_happy_arcs(ui, (r.cx() - 8.6 + sway, r.cy() + bounce), (r.cx() + 8.6 + sway, r.cy() + bounce), bright);
            // Tiny rising celebration sparkles around the eyes.
            let rise = (u * 10.0) % 10.0;
            let alpha = (1.0 - rise / 10.0).clamp(0.15, 0.9);
            ui.p.circle(r.cx() - 18.0, r.cy() + 2.0 - rise, 1.5, gold.alpha(alpha));
            ui.p.circle(r.cx() + 18.5, r.cy() + 3.0 - ((rise + 5.0) % 10.0), 1.4, (if dark { rgb(0xf472b6) } else { rgb(0xdb2777) }).alpha(alpha));
        }
        Mood::Nervous => {
            // Wide worried eyes angled upward in the middle + animated cyan sweat drop.
            let cols = (top.mix(if dark { rgb(0x7dd3fc) } else { rgb(0x0284c7) }, 0.30), bot);
            draw_robot_eye_tilted(ui, (lx, cy - 0.6), (12.8, 13.6), closure, -10.0, cols);
            draw_robot_eye_tilted(ui, (rx, cy - 0.6), (12.8, 13.6), closure, 10.0, cols);
            let u = 1.0 - (comp.idle_anim_step as f32) / 28.0;
            let drop_y = r.cy() - 8.0 + u * 14.0;
            let alpha = (1.0 - (u - 0.72).max(0.0) * 3.5).clamp(0.20, 1.0);
            let drop_col = (if dark { rgb(0x38bdf8) } else { rgb(0x0284c7) }).alpha(alpha);
            let dx = r.cx() + 18.2;
            ui.p.line(dx, drop_y - 2.4, dx, drop_y, 1.7, drop_col);
            ui.p.circle(dx, drop_y + 0.6, 1.9, drop_col);
        }
        Mood::Sad => {
            // Adorable drooping puppy-dog OLED eyes with a soft cool sigh pulse.
            let u = 1.0 - (comp.idle_anim_step as f32) / 36.0;
            let sigh = (u * std::f32::consts::PI).sin() * 1.4;
            let sad_cols = if dark { (rgb(0x93c5fd), rgb(0x3b82f6)) } else { (rgb(0x3b82f6), rgb(0x1d4ed8)) };
            let cols = (top.mix(sad_cols.0, 0.55), bot.mix(sad_cols.1, 0.55));
            draw_robot_eye_tilted(ui, (lx, cy + 1.2 + sigh), (12.6, 9.8), closure, -13.0, cols);
            draw_robot_eye_tilted(ui, (rx, cy + 1.2 + sigh), (12.6, 9.8), closure, 13.0, cols);
        }
        Mood::Focus => {
            // Calm, steady narrowed focus eyes framed by a subtle sleek visor bridge.
            let visor = (if dark { top.mix(Color::WHITE, 0.30) } else { bot }).alpha(if dark { 0.50 } else { 0.42 });
            ui.p.line(lx + 6.4, cy + 0.2, rx - 6.4, cy + 0.2, 1.6, visor);
            draw_robot_eye(ui, (lx, cy + 0.6), (13.4, 7.6), closure, (top, bot));
            draw_robot_eye(ui, (rx, cy + 0.6), (13.4, 7.6), closure, (top, bot));
        }
        Mood::Music => {
            if let Some(pose) = comp.dance_pose() {
                let live = (top.mix(Color::WHITE, 0.14), bot);
                let dlx = r.cx() - 8.6 + pose.dx;
                let drx = r.cx() + 8.6 + pose.dx;
                let dly = r.cy() + pose.left_dy;
                let dry = r.cy() + pose.right_dy;
                if pose.happy_beat {
                    draw_happy_arcs(ui, (dlx, dly), (drx, dry), live.0);
                } else {
                    draw_robot_eye_tilted(ui, (dlx, dly), (12.4, 12.8 * pose.left_scale), 0.0, pose.tilt_deg, live);
                    draw_robot_eye_tilted(ui, (drx, dry), (12.4, 12.8 * pose.right_scale), 0.0, pose.tilt_deg, live);
                }
            } else {
                draw_robot_eye(ui, (lx, cy - 0.6), (12.6, 13.6), closure, (top, bot));
                draw_robot_eye(ui, (rx, cy - 0.6), (12.6, 13.6), closure, (top, bot));
            }
        }
        Mood::Annoyed => {
            let ann = if ui.c.dark { (rgb(0xffb340), rgb(0xe07800)) } else { (rgb(0xf59e0b), rgb(0xb45309)) };
            draw_robot_eye_tilted(ui, (lx, cy + 0.8), (13.2, 6.2), closure, 8.0, ann);
            draw_robot_eye_tilted(ui, (rx, cy + 0.8), (13.2, 6.2), closure, -8.0, ann);
        }
        Mood::Angry => {
            let fiery = if ui.c.dark { (rgb(0xff5247), rgb(0xd91c1c)) } else { (rgb(0xef233c), rgb(0xb91c1c)) };
            draw_robot_eye_tilted(ui, (lx, cy + 0.4), (13.6, 8.4), closure, 20.0, fiery);
            draw_robot_eye_tilted(ui, (rx, cy + 0.4), (13.6, 8.4), closure, -20.0, fiery);
        }
        Mood::Held => {
            let tilt = (gx * 9.0).clamp(-10.0, 10.0);
            let bright = (top.mix(Color::WHITE, 0.10), bot);
            draw_robot_eye_tilted(ui, (lx, cy - 1.0), (12.0, 14.4), 0.0, tilt, bright);
            draw_robot_eye_tilted(ui, (rx, cy - 1.0), (12.0, 14.4), 0.0, tilt, bright);
        }
        Mood::Dizzy => {
            let phase = comp.dizzy_phase();
            let ang = phase * std::f32::consts::TAU;
            let (wx, wy) = (ang.cos() * 1.1, ang.sin() * 1.1);
            let cols = (top, bot.mix(top, 0.35));
            draw_dizzy_eye(ui, (r.cx() - 8.6 + wx, r.cy() - 0.8 + wy), phase, cols);
            draw_dizzy_eye(ui, (r.cx() + 8.6 - wx, r.cy() + 0.8 - wy), 1.0 - phase, cols);
        }
        Mood::Thinking => {
            let phase = (comp.think_step as f32) * (std::f32::consts::TAU / 18.0);
            let scan = phase.sin() * 2.6;
            let pulse_l = 1.0 + phase.cos() * 0.16;
            let pulse_r = 1.0 - phase.cos() * 0.16;
            let glow = (top.mix(Color::WHITE, 0.20), bot);
            draw_robot_eye(ui, (r.cx() - 8.6 + scan, r.cy() - 1.6), (11.8, 10.6 * pulse_l), 0.0, glow);
            draw_robot_eye(ui, (r.cx() + 8.6 + scan, r.cy() - 1.6), (11.8, 10.6 * pulse_r), 0.0, glow);
            for i in 0..3 {
                let a = (phase - i as f32 * 0.8).sin() * 0.35 + 0.65;
                ui.p.circle(r.cx() + (i as f32 - 1.0) * 5.2, r.bottom() - 7.5, 1.4, top.alpha(a));
            }
        }
        Mood::Speaking => {
            let phase = (comp.speak_step as f32) * (std::f32::consts::TAU / 12.0);
            let bob = phase.sin() * 1.6;
            let bright = (top.mix(Color::WHITE, 0.18), top);
            if (comp.speak_step % 14) < 5 {
                draw_happy_arcs(ui, (r.cx() - 8.6, r.cy() + bob), (r.cx() + 8.6, r.cy() + bob), bright.0);
            } else {
                let h = 12.8 + phase.cos().abs() * 2.2;
                draw_robot_eye(ui, (r.cx() - 8.6, r.cy() - 0.5 + bob), (12.6, h), 0.0, bright);
                draw_robot_eye(ui, (r.cx() + 8.6, r.cy() - 0.5 + bob), (12.6, h), 0.0, bright);
            }
        }
        Mood::Weather(kind) => draw_weather_eyes(ui, r, kind, comp.weather_step, comp.weather_day, (top, bot)),
        Mood::Calm => {
            draw_robot_eye(ui, (lx, cy), (12.6, 12.6), closure, (top, bot));
            draw_robot_eye(ui, (rx, cy), (12.6, 12.6), closure, (top, bot));
        }
    }
}

fn draw_mini_cloud(ui: &mut Ui, cx: f32, cy: f32, col: Color) {
    ui.p.circle(cx - 3.6, cy + 0.2, 3.2, col);
    ui.p.circle(cx + 0.8, cy - 1.4, 4.1, col);
    ui.p.circle(cx + 4.8, cy + 0.4, 2.8, col);
    ui.p.fill(rect(cx - 6.6, cy - 0.6, 14.0, 4.2), 2.1, col);
}

/// Draws a crisp pure-vector reaction sticker (and expressive weather message when applicable)
/// inside the floating glass bubble above the companion.
pub fn draw_sticker(ui: &mut Ui, sticker: Sticker) {
    let r = ui.p.area();
    let caption = sticker_caption(ui.st, sticker);
    let (cx, cy) = if caption.is_some() { (15.5, r.cy()) } else { (r.cx(), r.cy()) };
    let dark = ui.c.dark;
    if let Some(text) = &caption {
        ui.text(text, rect(29.0, 0.0, (r.w - 37.0).max(0.0), r.h), 12.0, 600, ui.c.text);
    }
    match sticker {
        Sticker::Heart => {
            let col = if dark { rgb(0xfb7185) } else { rgb(0xe11d48) };
            ui.p.circle(cx - 3.4, cy - 1.8, 3.8, col);
            ui.p.circle(cx + 3.4, cy - 1.8, 3.8, col);
            ui.p.line(cx - 5.8, cy - 0.4, cx, cy + 6.2, 3.4, col);
            ui.p.line(cx + 5.8, cy - 0.4, cx, cy + 6.2, 3.4, col);
            ui.p.circle(cx, cy + 1.2, 3.3, col);
            ui.p.circle(cx - 4.4, cy - 3.0, 1.1, Color::WHITE.alpha(0.75));
        }
        Sticker::Sparkle => {
            let gold = if dark { rgb(0xfbbf24) } else { rgb(0xd97706) };
            ui.p.ellipse(cx - 1.5, cy + 0.5, 1.9, 7.2, gold);
            ui.p.ellipse(cx - 1.5, cy + 0.5, 7.2, 1.9, gold);
            ui.p.circle(cx - 1.5, cy + 0.5, 2.3, Color::WHITE.alpha(0.85));
            ui.p.ellipse(cx + 7.2, cy - 4.8, 1.0, 3.6, gold.alpha(0.85));
            ui.p.ellipse(cx + 7.2, cy - 4.8, 3.6, 1.0, gold.alpha(0.85));
        }
        Sticker::Party => {
            let gold = if dark { rgb(0xfde047) } else { rgb(0xd97706) };
            let pink = if dark { rgb(0xf472b6) } else { rgb(0xdb2777) };
            let cyan = if dark { rgb(0x38bdf8) } else { rgb(0x0284c7) };
            let mint = if dark { rgb(0x34d399) } else { rgb(0x059669) };
            // Mini celebration cone + starburst confetti.
            ui.p.line(cx - 6.8, cy + 6.4, cx - 2.0, cy - 1.2, 3.2, gold);
            ui.p.line(cx - 6.8, cy + 6.4, cx + 1.0, cy + 2.2, 3.2, gold);
            ui.p.circle(cx - 2.8, cy + 2.8, 2.4, gold);
            ui.p.line(cx + 0.6, cy - 2.0, cx + 4.8, cy - 6.2, 1.8, pink);
            ui.p.line(cx + 2.4, cy + 0.6, cx + 7.6, cy - 1.0, 1.8, cyan);
            ui.p.circle(cx - 0.6, cy - 6.4, 1.7, mint);
            ui.p.circle(cx + 6.8, cy + 3.8, 1.6, pink);
            ui.p.circle(cx + 7.2, cy - 5.2, 1.5, gold);
        }
        Sticker::Music => {
            let col = if dark { ui.c.accent.mix(Color::WHITE, 0.22) } else { ui.c.accent };
            ui.p.ellipse(cx - 4.5, cy + 4.4, 2.8, 2.1, col);
            ui.p.ellipse(cx + 4.0, cy + 3.0, 2.8, 2.1, col);
            ui.p.line(cx - 2.2, cy + 3.8, cx - 2.2, cy - 5.2, 1.9, col);
            ui.p.line(cx + 6.3, cy + 2.4, cx + 6.3, cy - 6.6, 1.9, col);
            ui.p.line(cx - 2.2, cy - 5.2, cx + 6.3, cy - 6.6, 2.4, col);
        }
        Sticker::Sleep => {
            let col = if dark { rgb(0xa5b4fc) } else { rgb(0x4f46e5) };
            ui.p.line(cx - 6.5, cy - 1.0, cx - 0.5, cy - 1.0, 1.8, col);
            ui.p.line(cx - 0.5, cy - 1.0, cx - 6.5, cy + 5.5, 1.8, col);
            ui.p.line(cx - 6.5, cy + 5.5, cx - 0.5, cy + 5.5, 1.8, col);
            let dim = col.alpha(0.72);
            ui.p.line(cx + 2.5, cy - 6.0, cx + 6.8, cy - 6.0, 1.5, dim);
            ui.p.line(cx + 6.8, cy - 6.0, cx + 2.5, cy - 1.8, 1.5, dim);
            ui.p.line(cx + 2.5, cy - 1.8, cx + 6.8, cy - 1.8, 1.5, dim);
        }
        Sticker::Focus => {
            let col = ui.c.accent;
            ui.p.ring(cx, cy, 6.8, 1.8, 1.0, col.alpha(0.45), col.alpha(0.45));
            ui.p.ring(cx, cy, 3.8, 1.7, 1.0, col.alpha(0.85), col.alpha(0.85));
            ui.p.circle(cx, cy, 1.6, col);
        }
        Sticker::Idea => {
            let gold = if dark { rgb(0xfacc15) } else { rgb(0xca8a04) };
            ui.p.circle(cx, cy - 1.8, 6.5, gold.alpha(0.22));
            ui.p.circle(cx, cy - 1.8, 4.4, gold);
            ui.p.circle(cx - 1.2, cy - 3.0, 1.2, Color::WHITE.alpha(0.85));
            ui.p.line(cx - 2.2, cy + 4.4, cx + 2.2, cy + 4.4, 1.8, ui.c.dim);
            ui.p.line(cx - 1.5, cy + 6.6, cx + 1.5, cy + 6.6, 1.6, ui.c.dim);
        }
        Sticker::Alert => {
            let col = if dark { rgb(0xfbbf24) } else { rgb(0xd97706) };
            ui.p.circle(cx, cy, 7.6, col.alpha(0.18));
            ui.p.line(cx, cy - 5.2, cx, cy + 1.0, 2.4, col);
            ui.p.circle(cx, cy + 4.8, 1.5, col);
        }
        Sticker::Angry => {
            let col = if dark { rgb(0xff453a) } else { rgb(0xdc2626) };
            ui.p.circle(cx, cy, 8.2, col.alpha(0.16));
            for &(sx, sy) in &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let (ix, iy) = (cx + sx * 2.2, cy + sy * 2.2);
                ui.p.line(ix, iy, ix + sx * 3.8, iy, 2.0, col);
                ui.p.line(ix, iy, ix, iy + sy * 3.8, 2.0, col);
            }
        }
        Sticker::Dizzy => {
            let gold = if dark { rgb(0xfbbf24) } else { rgb(0xd97706) };
            ui.p.circle(cx, cy, 8.0, gold.alpha(0.14));
            ui.p.arc(cx, cy, 6.2, 2.0, 0.14, 0.86, gold);
            ui.p.arc(cx, cy, 3.0, 1.7, 0.56, 1.16, gold.alpha(0.85));
            let star = gold.mix(Color::WHITE, 0.45);
            ui.p.ellipse(cx + 5.8, cy - 4.4, 1.0, 3.2, star);
            ui.p.ellipse(cx + 5.8, cy - 4.4, 3.2, 1.0, star);
        }
        Sticker::Thinking => {
            let col = if dark { ui.c.accent.mix(Color::WHITE, 0.25) } else { ui.c.accent };
            let phase = (ui.st.companion.think_step as f32) * (std::f32::consts::TAU / 14.0);
            for i in 0..3 {
                let lift = (phase - i as f32 * 0.9).sin() * 1.8;
                ui.p.circle(cx + (i as f32 - 1.0) * 6.2, cy + lift, 2.2, col.alpha(0.75 + lift * 0.08));
            }
        }
        Sticker::Cold => {
            let ice = if dark { rgb(0x67e8f9) } else { rgb(0x0284c7) };
            ui.p.circle(cx, cy, 8.0, ice.alpha(0.16));
            for k in 0..3 {
                let a = (k as f32) * (std::f32::consts::PI / 3.0);
                let (dx, dy) = (a.cos() * 6.8, a.sin() * 6.8);
                ui.p.line(cx - dx, cy - dy, cx + dx, cy + dy, 1.8, ice);
            }
            ui.p.circle(cx, cy, 2.0, Color::WHITE.mix(ice, 0.4));
        }
        Sticker::Hot => {
            let sun = if dark { rgb(0xfb923c) } else { rgb(0xea580c) };
            let drop = if dark { rgb(0x38bdf8) } else { rgb(0x0284c7) };
            ui.p.circle(cx - 2.0, cy - 0.5, 6.6, sun.alpha(0.18));
            ui.p.circle(cx - 2.0, cy - 0.5, 4.4, sun);
            // Sweating droplet beside the sun.
            ui.p.line(cx + 6.4, cy - 0.2, cx + 6.4, cy + 3.0, 2.0, drop);
            ui.p.circle(cx + 6.4, cy + 3.8, 2.3, drop);
        }
        Sticker::Rain => {
            let cloud = if dark { rgb(0xcbd5e1) } else { rgb(0x64748b) };
            let drop = if dark { rgb(0x60a5fa) } else { rgb(0x2563eb) };
            draw_mini_cloud(ui, cx, cy - 3.0, cloud);
            for dx in [-4.2, 0.2, 4.6] {
                ui.p.line(cx + dx, cy + 3.0, cx + dx - 1.5, cy + 6.8, 1.8, drop);
            }
        }
        Sticker::Snow => {
            let cloud = if dark { rgb(0xe2e8f0) } else { rgb(0x64748b) };
            let flake = if dark { rgb(0x7dd3fc) } else { rgb(0x0284c7) };
            draw_mini_cloud(ui, cx, cy - 3.0, cloud);
            ui.p.circle(cx - 4.4, cy + 5.2, 1.6, flake);
            ui.p.circle(cx + 0.2, cy + 6.6, 1.6, flake);
            ui.p.circle(cx + 4.8, cy + 5.0, 1.6, flake);
        }
        Sticker::Wind => {
            let col = if dark { rgb(0x2dd4bf) } else { rgb(0x0d9488) };
            ui.p.line(cx - 7.5, cy - 3.6, cx + 4.2, cy - 3.6, 1.9, col);
            ui.p.arc(cx + 4.2, cy - 5.6, 2.0, 1.7, 0.0, 0.55, col);
            ui.p.line(cx - 6.0, cy + 0.6, cx + 7.2, cy + 0.6, 1.9, col);
            ui.p.line(cx - 7.5, cy + 4.6, cx + 2.5, cy + 4.6, 1.8, col.alpha(0.8));
            ui.p.arc(cx + 2.5, cy + 6.4, 1.8, 1.6, 0.0, 0.50, col.alpha(0.8));
        }
        Sticker::Storm => {
            let cloud = if dark { rgb(0x94a3b8) } else { rgb(0x475569) };
            let bolt = if dark { rgb(0xfacc15) } else { rgb(0xd97706) };
            draw_mini_cloud(ui, cx, cy - 3.4, cloud);
            ui.p.line(cx + 1.0, cy + 0.4, cx - 2.2, cy + 4.2, 2.0, bolt);
            ui.p.line(cx - 2.2, cy + 4.2, cx + 1.6, cy + 4.2, 2.0, bolt);
            ui.p.line(cx + 1.6, cy + 4.2, cx - 1.2, cy + 8.0, 2.0, bolt);
        }
        Sticker::Fog => {
            let cloud = if dark { rgb(0xcbd5e1) } else { rgb(0x64748b) };
            let mist = if dark { rgb(0x94a3b8) } else { rgb(0x475569) };
            draw_mini_cloud(ui, cx, cy - 3.2, cloud);
            ui.p.line(cx - 6.8, cy + 3.4, cx + 6.8, cy + 3.4, 1.8, mist);
            ui.p.line(cx - 5.2, cy + 6.8, cx + 5.2, cy + 6.8, 1.7, mist.alpha(0.75));
        }
        Sticker::Sun => {
            let gold = if dark { rgb(0xfde047) } else { rgb(0xd97706) };
            ui.p.circle(cx, cy, 7.6, gold.alpha(0.18));
            ui.p.circle(cx, cy, 3.8, gold);
            for k in 0..8 {
                let a = (k as f32) * (std::f32::consts::TAU / 8.0);
                let (c, s) = (a.cos(), a.sin());
                ui.p.line(cx + c * 5.6, cy + s * 5.6, cx + c * 7.6, cy + s * 7.6, 1.6, gold);
            }
        }
        Sticker::Moon => {
            let col = if dark { rgb(0xc4b5fd) } else { rgb(0x4f46e5) };
            ui.p.arc(cx - 1.2, cy, 5.4, 2.6, 0.52, 1.06, col);
            let star = if dark { rgb(0xfde047) } else { rgb(0xd97706) };
            ui.p.ellipse(cx + 5.8, cy - 4.0, 0.9, 2.8, star);
            ui.p.ellipse(cx + 5.8, cy - 4.0, 2.8, 0.9, star);
        }
    }
}

/// Draws the AI Companion panel: clean header, scrollable chat history (or XO mini-game), quick actions, and composer.
pub fn draw_panel(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);

    // Header: title + subtitle + mode / float / settings / close buttons (the live robot stays on the bar / floating HUD).
    let mut head = a.cut_top(46.0);
    a.cut_top(8.0);

    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::CLOSE, tr("Close"), Act::Close);
    ui.icon_button(head.cut_right(34.0).center(30.0, 30.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Companion)));
    let floating = st.cfg.companion.floating;
    let float_tip = if floating { tr("Dock to bar") } else { tr("Float on screen") };
    let float_act = Act::Set(std::rc::Rc::new(move |c| {
        c.companion.floating = !floating;
        if floating {
            c.companion.panel_x = None;
            c.companion.panel_y = None;
        }
    }));
    ui.icon_button(head.cut_right(34.0).center(30.0, 30.0), if floating { g::UNPIN } else { g::PIN }, float_tip, float_act);
    let mode = st.companion_mode;
    let in_game = mode != CompanionMode::Chat;
    let mode_btn = head.cut_right(34.0).center(30.0, 30.0);
    if in_game {
        ui.p.fill(mode_btn, 10.0, c.accent.alpha(if c.dark { 0.22 } else { 0.16 }));
    }
    ui.icon_button(
        mode_btn,
        if in_game { g::MESSAGE } else { g::GAMEPAD },
        if in_game { tr("Chat") } else { tr("Play XO") },
        Act::CompanionMode(if in_game { CompanionMode::Chat } else { CompanionMode::Xo }),
    );
    if in_game {
        let (other_label, other_mode) = match mode {
            CompanionMode::Xo => (tr("Snake"), CompanionMode::Snake),
            _ => ("XO", CompanionMode::Xo),
        };
        let ow = (ui.p.measure(other_label, 11.5, 600).ceil() + 18.0).clamp(42.0, 86.0);
        head.cut_right(4.0);
        let pill = head.cut_right(ow).center(ow, 28.0);
        ui.p.fill(pill, 10.0, c.track);
        ui.center(other_label, pill, 11.5, 600, c.text);
        ui.spot(pill, other_label, 10.0, Act::CompanionMode(other_mode));
    } else if !st.chat.is_empty() || st.chat_busy {
        ui.icon_button(head.cut_right(34.0).center(30.0, 30.0), g::DELETE, tr("Clear chat"), Act::CompanionClear);
    }
    head.cut_right(6.0);
    let title = match mode {
        CompanionMode::Chat => tr("Companion"),
        CompanionMode::Xo => "XO",
        CompanionMode::Snake => tr("Dual Snake"),
    };
    ui.text(title, rect(head.x, head.y + 3.0, head.w, 22.0), 16.0, 600, c.text);
    let (sub, sub_accent) = match mode {
        CompanionMode::Xo => {
            if st.xo.bot_thinking {
                (tr("Thinking…").to_string(), true)
            } else {
                (tr("Companion").to_string(), false)
            }
        }
        CompanionMode::Snake => match st.snake.phase {
            SnakePhase::Playing => (tr("Arrows · Space to pause").to_string(), true),
            SnakePhase::Paused => (tr("Paused").to_string(), false),
            _ => (tr("Companion").to_string(), false),
        },
        CompanionMode::Chat => {
            if st.chat_busy {
                (tr("Thinking…").to_string(), true)
            } else if st.hud_type_mode {
                (tr("HUD Type Mode · Esc to exit").to_string(), true)
            } else {
                (brain_summary(&st.cfg.companion), false)
            }
        }
    };
    ui.text(&sub, rect(head.x, head.y + 24.0, head.w, 18.0), 12.0, if sub_accent { 600 } else { 400 }, if sub_accent { c.accent } else { c.dim });

    match mode {
        CompanionMode::Xo => {
            draw_xo_panel(ui, a);
            return;
        }
        CompanionMode::Snake => {
            draw_snake_panel(ui, a);
            return;
        }
        CompanionMode::Chat => {}
    }

    // Bottom composer row (text field + send button).
    let mut composer = a.cut_bottom(40.0);
    a.cut_bottom(8.0);
    let send = composer.cut_right(40.0);
    composer.cut_right(8.0);
    ui.field(composer, Field::Companion, tr("Ask anything…"), None, 13.0);
    if st.hud_type_mode {
        let rad = (composer.h / 2.0).min(14.0);
        ui.p.stroke(composer.inset(-1.5, -1.5), rad + 1.5, 3.0, c.accent.alpha(if c.dark { 0.28 } else { 0.22 }));
        ui.p.stroke(composer, rad, 1.5, c.accent);
    }
    ui.button(send, Some(g::RIGHT), "", if st.chat_busy { Kind::Normal } else { Kind::Primary }, Act::Submit(Field::Companion));

    // Quick-action chips right above the composer (sized proportionally so long translations never clip).
    let quick = a.cut_bottom(30.0);
    a.cut_bottom(10.0);
    let chips = [
        (g::PASTE, tr("Clipboard"), QuickPrompt::SendClipboard),
        (g::GLOBE, tr("Translate"), QuickPrompt::Translate),
        (g::INFO, tr("Explain"), QuickPrompt::Explain),
        (g::TEXT, tr("Summarize"), QuickPrompt::Summarize),
    ];
    let gap = 6.0;
    let raw_w: Vec<f32> = chips.iter().map(|(_, label, _)| ui.p.measure(label, 11.5, 600).ceil() + 30.0).collect();
    let total_raw: f32 = raw_w.iter().sum();
    let avail = (quick.w - gap * (chips.len() - 1) as f32).max(120.0);
    let mut x = quick.x;
    for (idx, ((gl, label, kind), rw)) in chips.into_iter().zip(raw_w).enumerate() {
        let cw = if idx + 1 == 4 { (quick.right() - x).max(40.0) } else { (avail * (rw / total_raw)).floor() };
        let cell = rect(x, quick.y, cw, quick.h);
        x += cw + gap;
        ui.p.fill(cell, 11.0, c.track);
        let tw = ui.p.measure(label, 11.5, 600);
        let mut inner = cell.center((tw + 18.0).min(cell.w - 8.0), cell.h);
        ui.p.icon(gl, inner.cut_left(14.0), 12.0, c.dim);
        inner.cut_left(4.0);
        ui.text(label, inner, 11.5, 600, c.text);
        ui.spot(cell, label, 11.0, Act::CompanionQuick(kind));
    }

    // Subtle divider above quick actions.
    ui.p.fill(rect(a.x, a.bottom() + 4.0, a.w, 1.0), 0.0, c.line);

    if st.chat.is_empty() && !st.chat_busy {
        let mid = a.center((a.w - 32.0).max(120.0), 124.0);
        ui.p.icon(g::BOLT, rect(mid.x, mid.y, mid.w, 26.0), 22.0, c.accent);
        ui.center(tr("Ask your companion"), rect(mid.x, mid.y + 32.0, mid.w, 22.0), 14.0, 600, c.text);
        ui.p.text(
            tr("Ask a question below, or click Clipboard or Translate to work with copied text."),
            rect(mid.x, mid.y + 58.0, mid.w, 46.0),
            smooth_compose::TextStyle { size: 12.5, weight: 400, align: smooth_compose::Align::Center, color: c.dim, wrap: true },
        );
    } else {
        let total = chat_body_height(ui, a.w);
        ui.out.body = Some((a, total));
    }
}

fn bubble_width(area_w: f32, user: bool) -> f32 {
    (area_w * if user { 0.80 } else { 0.90 }).max(140.0)
}

fn has_footer_action(st: &State, m: &ChatMessage) -> bool {
    m.error || (m.undoable && st.agent_undo.is_some()) || m.open_page.is_some()
}

fn choice_rows(ui: &Ui, choices: &[smooth_core::agent::AppChoice], max_w: f32) -> Vec<Vec<(usize, f32)>> {
    let mut rows: Vec<Vec<(usize, f32)>> = vec![];
    let mut cur: Vec<(usize, f32)> = vec![];
    let mut x = 0.0f32;
    for (i, ch) in choices.iter().enumerate() {
        let w = (ui.p.measure(&ch.name, 11.5, 600).ceil() + 22.0).min(max_w);
        if !cur.is_empty() && x + 6.0 + w > max_w {
            rows.push(std::mem::take(&mut cur));
            x = 0.0;
        }
        if !cur.is_empty() {
            x += 6.0;
        }
        cur.push((i, w));
        x += w;
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    rows
}

fn message_height(ui: &Ui, m: &ChatMessage, area_w: f32) -> f32 {
    let bw = bubble_width(area_w, m.role == ChatRole::User);
    let pad_r = if m.role == ChatRole::Assistant && !m.error { 32.0 } else { 12.0 };
    let text_w = (bw - 12.0 - pad_r).max(80.0);
    let th = ui.p.shared().measure(&m.text, 13.0, 400, Some(text_w)).1.ceil();
    let choices_h = if m.choices.is_empty() { 0.0 } else { choice_rows(ui, &m.choices, (bw - 24.0).max(80.0)).len() as f32 * 32.0 + 4.0 };
    let footer_h = if has_footer_action(ui.st, m) { 34.0 } else { 0.0 };
    (th + 18.0 + choices_h + footer_h).max(36.0)
}

fn chat_body_height(ui: &Ui, area_w: f32) -> f32 {
    let mut h = 4.0;
    for m in &ui.st.chat {
        h += message_height(ui, m, area_w) + 8.0;
    }
    if ui.st.chat_busy && !ui.st.chat_streaming {
        h += 42.0 + 8.0;
    }
    h + 4.0
}

/// Draws the scrollable message list inside `What::Companion`.
pub fn body_panel(ui: &mut Ui) {
    if ui.st.companion_mode != CompanionMode::Chat {
        return;
    }
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    a.cut_top(4.0);
    let area_w = a.w;

    for m in &st.chat {
        let mh = message_height(ui, m, area_w);
        let row = a.cut_top(mh);
        a.cut_top(8.0);
        let user = m.role == ChatRole::User;
        let rtl = ai_chat::is_rtl(&m.text);
        let bw = bubble_width(area_w, user);
        let bx = if user { row.right() - bw } else { row.x };
        let b = rect(bx, row.y, bw, row.h);
        let bg = if m.error {
            c.bad.alpha(if c.dark { 0.18 } else { 0.13 })
        } else if user {
            c.accent.alpha(if c.dark { 0.22 } else { 0.16 })
        } else {
            c.card
        };
        ui.p.fill(b, 14.0, bg);
        if m.error {
            ui.p.stroke(b, 14.0, 1.0, c.bad.alpha(0.35));
        }

        let has_copy = !user && !m.error;
        let (pad_l, pad_r) = match (has_copy, rtl) {
            (true, true) => (32.0, 12.0),
            (true, false) => (12.0, 32.0),
            (false, _) => (12.0, 12.0),
        };
        let tr_rect = rect(b.x + pad_l, b.y + 9.0, (b.w - pad_l - pad_r).max(60.0), (b.h - 18.0).max(16.0));
        let col = if m.error { c.bad } else { c.text };
        if rtl {
            ui.para_rtl(&m.text, tr_rect, 13.0, col);
        } else {
            ui.para(&m.text, tr_rect, 13.0, col);
        }

        if has_copy {
            let copy_x = if rtl { b.x + 4.0 } else { b.right() - 28.0 };
            let copy_r = rect(copy_x, b.y + 5.0, 24.0, 24.0);
            ui.icon_button(copy_r, g::COPY, tr("Copy"), Act::Copy(m.text.clone()));
        }
        if !m.choices.is_empty() {
            let max_w = (b.w - 24.0).max(80.0);
            let rows = choice_rows(ui, &m.choices, max_w);
            let footer_h = if has_footer_action(st, m) { 34.0 } else { 0.0 };
            let mut y = b.bottom() - footer_h - rows.len() as f32 * 32.0;
            for crow in rows {
                let mut x = if rtl { b.right() - 12.0 } else { b.x + 12.0 };
                for (idx, w) in crow {
                    let ch = &m.choices[idx];
                    let btn_x = if rtl { x - w } else { x };
                    ui.button(rect(btn_x, y, w, 26.0), None, &ch.name, Kind::Normal, Act::CompanionAppChoice(ch.clone()));
                    if rtl {
                        x -= w + 6.0;
                    } else {
                        x += w + 6.0;
                    }
                }
                y += 32.0;
            }
        }
        if m.error {
            let label = tr("Settings");
            let w = (ui.p.measure(label, 12.0, 600) + 24.0).min(b.w - 24.0);
            let bx = if rtl { b.right() - 12.0 - w } else { b.x + 12.0 };
            ui.button(rect(bx, b.bottom() - 32.0, w, 26.0), None, label, Kind::Normal, Act::Open(What::Settings(Page::Companion)));
        } else if m.undoable && st.agent_undo.is_some() {
            let label = tr("Undo");
            let w = (ui.p.measure(label, 12.0, 600) + 24.0).min(b.w - 24.0);
            let bx = if rtl { b.right() - 12.0 - w } else { b.x + 12.0 };
            ui.button(rect(bx, b.bottom() - 32.0, w, 26.0), None, label, Kind::Normal, Act::CompanionUndo);
        } else if let Some(page) = m.open_page {
            let label = tr("Open");
            let w = (ui.p.measure(label, 12.0, 600) + 24.0).min(b.w - 24.0);
            let bx = if rtl { b.right() - 12.0 - w } else { b.x + 12.0 };
            ui.button(rect(bx, b.bottom() - 32.0, w, 26.0), None, label, Kind::Normal, Act::CompanionOpenPage(page));
        }
    }

    if st.chat_busy && !st.chat_streaming {
        let row = a.cut_top(42.0);
        let b = rect(row.x, row.y, 136.0, 38.0);
        ui.p.fill(b, 14.0, c.card);
        let phase = (st.companion.think_step as f32) * (std::f32::consts::TAU / 14.0);
        for i in 0..3 {
            let lift = (phase - i as f32 * 0.9).sin() * 2.0;
            ui.p.circle(b.x + 16.0 + i as f32 * 7.0, b.cy() + lift, 2.3, c.accent);
        }
        ui.text(tr("Thinking…"), rect(b.x + 42.0, b.y, b.w - 50.0, b.h), 12.5, 400, c.dim);
    }
}

/// Draws the interactive XO (Tic-Tac-Toe) mini-game inside `What::Companion`.
fn draw_xo_panel(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let xo = &st.xo;
    let bot_col = if c.dark { rgb(0xfb7185) } else { rgb(0xe11d48) };
    let win_col = match xo.outcome {
        Outcome::PlayerWin(_) => Some(c.accent),
        Outcome::BotWin(_) => Some(bot_col),
        _ => None,
    };

    // 1. Live speech/reaction bubble with vertically centered text.
    let quip_box = a.cut_top(44.0);
    a.cut_top(10.0);
    let quip_bg = match xo.outcome {
        Outcome::PlayerWin(_) => c.accent.alpha(if c.dark { 0.18 } else { 0.12 }),
        Outcome::BotWin(_) => bot_col.alpha(if c.dark { 0.18 } else { 0.12 }),
        _ => c.card,
    };
    ui.p.fill(quip_box, 13.0, quip_bg);
    if let Some(col) = win_col {
        ui.p.stroke(quip_box, 13.0, 1.0, col.alpha(0.42));
    }
    let quip_text = if xo.quip.is_empty() { tr("Play XO") } else { xo.quip.as_str() };
    let quip_w = (quip_box.w - 24.0).max(80.0);
    let quip_weight = if xo.outcome != Outcome::Ongoing { 600 } else { 500 };
    let quip_h = ui.p.shared().measure(quip_text, 12.5, quip_weight, Some(quip_w)).1.ceil().min(quip_box.h - 6.0);
    let inner_q = rect(quip_box.x + 12.0, quip_box.cy() - quip_h * 0.5, quip_w, quip_h);
    ui.p.text(quip_text, inner_q, smooth_compose::TextStyle { size: 12.5, weight: quip_weight, align: smooth_compose::Align::Center, color: c.text, wrap: true });

    // 2. Compact 3-column scoreboard (You · Draw · Bot).
    let score_row = a.cut_top(46.0);
    a.cut_top(12.0);
    let sgap = 8.0;
    let sw = ((score_row.w - sgap * 2.0) / 3.0).floor();
    let stats = [
        (tr("You"), xo.score.wins, c.accent, matches!(xo.outcome, Outcome::PlayerWin(_))),
        (tr("Draw"), xo.score.draws, c.dim, xo.outcome == Outcome::Draw),
        (tr("Bot"), xo.score.losses, bot_col, matches!(xo.outcome, Outcome::BotWin(_))),
    ];
    for (idx, (label, count, col, active)) in stats.into_iter().enumerate() {
        let sx = score_row.x + idx as f32 * (sw + sgap);
        let w = if idx == 2 { score_row.right() - sx } else { sw };
        let card = rect(sx, score_row.y, w, score_row.h);
        ui.p.fill(card, 12.0, if active { col.alpha(if c.dark { 0.20 } else { 0.14 }) } else { c.well });
        if active {
            ui.p.stroke(card, 12.0, 1.0, col.alpha(0.45));
        }
        ui.center(&count.to_string(), rect(card.x, card.y + 5.0, card.w, 20.0), 15.5, 700, if count > 0 || active { col } else { c.text });
        ui.center(label, rect(card.x, card.y + 25.0, card.w, 16.0), 11.0, 500, c.dim);
    }

    // 3. Bottom footer actions (Rematch/New round + Reset score + Chat).
    let mut foot = a.cut_bottom(36.0);
    a.cut_bottom(12.0);
    let chat_label = tr("Chat");
    let chat_w = (ui.p.measure(chat_label, 12.0, 600).ceil() + 34.0).clamp(72.0, 118.0);
    let chat_r = foot.cut_right(chat_w);
    foot.cut_right(8.0);
    ui.button(chat_r, Some(g::MESSAGE), chat_label, Kind::Normal, Act::CompanionMode(CompanionMode::Chat));
    if xo.score.total() > 0 {
        let reset_r = foot.cut_right(36.0);
        foot.cut_right(8.0);
        ui.p.fill(reset_r, 12.0, c.track);
        ui.icon_button(reset_r, g::REFRESH, tr("Reset score"), Act::CompanionXoResetScore);
    }
    let finished = xo.outcome != Outcome::Ongoing;
    let new_label = if finished { tr("Rematch") } else { tr("New round") };
    ui.button(foot, Some(g::PLAY), new_label, if finished { Kind::Primary } else { Kind::Normal }, Act::CompanionXoNew);

    // 4. Centered 3×3 vector XO board (generous size with focus kept hidden inside the robot's mind).
    let side = a.h.min(a.w).min(256.0).floor();
    let board = a.center(side, side);
    let gap = 8.0;
    let cell_s = ((side - gap * 2.0) / 3.0).floor();
    let win_line = match xo.outcome {
        Outcome::PlayerWin(l) | Outcome::BotWin(l) => Some(l),
        _ => None,
    };

    let cell_rect = |i: usize| -> Rect {
        let (col, row) = ((i % 3) as f32, (i / 3) as f32);
        rect(board.x + col * (cell_s + gap), board.y + row * (cell_s + gap), cell_s, cell_s)
    };

    for i in 0..9 {
        let r = cell_rect(i);
        let in_win = win_line.is_some_and(|l| l.contains(&i));
        let is_last = xo.last_move == Some(i) && xo.outcome == Outcome::Ongoing;
        let bg = if in_win { win_col.unwrap_or(c.accent).alpha(if c.dark { 0.24 } else { 0.16 }) } else { c.card };
        ui.p.fill(r, 14.0, bg);
        if in_win {
            ui.p.stroke(r, 14.0, 1.5, win_col.unwrap_or(c.accent).alpha(0.60));
        } else if is_last {
            let stroke = if xo.board[i] == Cell::Bot { bot_col } else { c.accent };
            ui.p.stroke(r, 14.0, 1.2, stroke.alpha(0.42));
        }

        let mark = (cell_s * 0.24).clamp(11.0, 17.0);
        match xo.board[i] {
            Cell::Player => {
                if c.dark {
                    ui.p.line(r.cx() - mark, r.cy() - mark, r.cx() + mark, r.cy() + mark, 8.0, c.accent.alpha(0.20));
                    ui.p.line(r.cx() + mark, r.cy() - mark, r.cx() - mark, r.cy() + mark, 8.0, c.accent.alpha(0.20));
                }
                ui.p.line(r.cx() - mark, r.cy() - mark, r.cx() + mark, r.cy() + mark, 4.6, c.accent);
                ui.p.line(r.cx() + mark, r.cy() - mark, r.cx() - mark, r.cy() + mark, 4.6, c.accent);
            }
            Cell::Bot => {
                if c.dark {
                    ui.p.ring(r.cx(), r.cy(), mark, 8.0, 1.0, bot_col.alpha(0.20), bot_col.alpha(0.20));
                }
                ui.p.ring(r.cx(), r.cy(), mark, 4.6, 1.0, bot_col, bot_col);
            }
            Cell::Empty if xo.outcome == Outcome::Ongoing && !xo.bot_thinking => {
                ui.spot(r, &format!("XO {}", i + 1), 14.0, Act::CompanionXoPlay(i));
            }
            Cell::Empty => {}
        }
    }

    // Glowing strike-through line across the 3 winning tiles.
    if let (Some(line), Some(col)) = (win_line, win_col) {
        let a_c = cell_rect(line[0]);
        let b_c = cell_rect(line[2]);
        ui.p.line(a_c.cx(), a_c.cy(), b_c.cx(), b_c.cy(), 8.5, col.alpha(if c.dark { 0.30 } else { 0.22 }));
        ui.p.line(a_c.cx(), a_c.cy(), b_c.cx(), b_c.cy(), 3.6, col);
    }
}

/// Draws a sleek GitHub-contribution-tile snake with 4-step intensity fade and tiny directional eyes (or X eyes when crashed).
fn draw_snake_body(ui: &mut Ui, segs: &[(i8, i8)], dir: Dir, origin: (f32, f32), cell: f32, col: Color, crashed: bool) {
    let dark = ui.c.dark;
    let n = segs.len();
    let pad = (cell * 0.11).clamp(1.0, 1.8);
    let rad = (cell * 0.24).clamp(2.4, 3.6);
    for (i, &(gx, gy)) in segs.iter().enumerate().rev() {
        let r = rect(origin.0 + gx as f32 * cell, origin.1 + gy as f32 * cell, cell, cell);
        if i == 0 {
            let hr = r.inset(pad * 0.65, pad * 0.65);
            if dark {
                ui.p.fill(hr.inset(-1.2, -1.2), rad + 1.2, col.alpha(0.24));
            }
            ui.p.fill(hr, rad + 0.5, col.mix(Color::WHITE, if dark { 0.14 } else { 0.0 }));
            let (dx, dy) = dir.delta();
            let (fx, fy) = (dx as f32 * hr.w * 0.20, dy as f32 * hr.h * 0.20);
            let (px, py) = (-dy as f32 * hr.w * 0.22, dx as f32 * hr.h * 0.22);
            let eye_col = if dark { rgb(0x0b1020) } else { Color::WHITE };
            if crashed {
                // Cute tiny X-eyes on impact so it's unmistakable which snake crashed!
                let s = (cell * 0.13).clamp(1.4, 2.2);
                for (ex, ey) in [(hr.cx() + fx + px, hr.cy() + fy + py), (hr.cx() + fx - px, hr.cy() + fy - py)] {
                    ui.p.line(ex - s, ey - s, ex + s, ey + s, 1.3, eye_col);
                    ui.p.line(ex + s, ey - s, ex - s, ey + s, 1.3, eye_col);
                }
            } else {
                let er = (cell * 0.11).clamp(1.2, 1.9);
                ui.p.circle(hr.cx() + fx + px, hr.cy() + fy + py, er, eye_col);
                ui.p.circle(hr.cx() + fx - px, hr.cy() + fy - py, er, eye_col);
            }
        } else {
            // GitHub contribution intensity levels along the body.
            let t = i as f32 / (n.max(2) as f32);
            let alpha = if t < 0.30 {
                0.92
            } else if t < 0.62 {
                0.72
            } else {
                0.50
            };
            let sr = r.inset(pad, pad);
            ui.p.fill(sr, rad, col.alpha(alpha));
        }
    }
}

/// Draws the interactive Dual Snake (Player vs Companion Robot) mini-game inside `What::Companion`.
fn draw_snake_panel(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let sn = &st.snake;
    let bot_col = if c.dark { rgb(0xfb7185) } else { rgb(0xe11d48) };
    let apple_col = if c.dark { rgb(0x4ade80) } else { rgb(0x16a34a) };
    let win_col = match sn.phase {
        SnakePhase::Over(SnakeOutcome::PlayerWin) => Some(c.accent),
        SnakePhase::Over(SnakeOutcome::BotWin) => Some(bot_col),
        _ => None,
    };

    // 1. Live vertically centered speech/reaction bubble.
    let quip_box = a.cut_top(40.0);
    a.cut_top(8.0);
    let quip_bg = match sn.phase {
        SnakePhase::Over(SnakeOutcome::PlayerWin) => c.accent.alpha(if c.dark { 0.18 } else { 0.12 }),
        SnakePhase::Over(SnakeOutcome::BotWin) => bot_col.alpha(if c.dark { 0.18 } else { 0.12 }),
        _ => c.card,
    };
    ui.p.fill(quip_box, 13.0, quip_bg);
    if let Some(col) = win_col {
        ui.p.stroke(quip_box, 13.0, 1.0, col.alpha(0.42));
    }
    let quip_text = if sn.quip.is_empty() { tr("Play Snake") } else { sn.quip.as_str() };
    let quip_w = (quip_box.w - 24.0).max(80.0);
    let quip_weight = if matches!(sn.phase, SnakePhase::Over(_)) { 600 } else { 500 };
    let quip_h = ui.p.shared().measure(quip_text, 12.5, quip_weight, Some(quip_w)).1.ceil().min(quip_box.h - 6.0);
    let inner_q = rect(quip_box.x + 12.0, quip_box.cy() - quip_h * 0.5, quip_w, quip_h);
    ui.p.text(quip_text, inner_q, smooth_compose::TextStyle { size: 12.5, weight: quip_weight, align: smooth_compose::Align::Center, color: c.text, wrap: true });

    // 2. Compact 3-column scoreboard (You · Draw · Bot) with live round apple counters.
    let score_row = a.cut_top(44.0);
    a.cut_top(8.0);
    let sgap = 8.0;
    let sw = ((score_row.w - sgap * 2.0) / 3.0).floor();
    let you_lbl = if sn.player_apples > 0 { format!("{} · {}", tr("You"), sn.player_apples) } else { tr("You").into() };
    let bot_lbl = if sn.bot_apples > 0 { format!("{} · {}", tr("Bot"), sn.bot_apples) } else { tr("Bot").into() };
    let stats = [
        (you_lbl, sn.score.wins, c.accent, sn.phase == SnakePhase::Over(SnakeOutcome::PlayerWin)),
        (tr("Draw").to_string(), sn.score.draws, c.dim, sn.phase == SnakePhase::Over(SnakeOutcome::Draw)),
        (bot_lbl, sn.score.losses, bot_col, sn.phase == SnakePhase::Over(SnakeOutcome::BotWin)),
    ];
    for (idx, (label, count, col, active)) in stats.into_iter().enumerate() {
        let sx = score_row.x + idx as f32 * (sw + sgap);
        let w = if idx == 2 { score_row.right() - sx } else { sw };
        let card = rect(sx, score_row.y, w, score_row.h);
        ui.p.fill(card, 12.0, if active { col.alpha(if c.dark { 0.20 } else { 0.14 }) } else { c.well });
        if active {
            ui.p.stroke(card, 12.0, 1.0, col.alpha(0.45));
        }
        ui.center(&count.to_string(), rect(card.x, card.y + 4.0, card.w, 20.0), 15.5, 700, if count > 0 || active { col } else { c.text });
        ui.center(&label, rect(card.x, card.y + 24.0, card.w, 16.0), 11.0, 500, c.dim);
    }

    // 3. Bottom footer actions (Play/Pause/Resume/Rematch + Reset score + Chat).
    let mut foot = a.cut_bottom(36.0);
    a.cut_bottom(10.0);
    let chat_label = tr("Chat");
    let chat_w = (ui.p.measure(chat_label, 12.0, 600).ceil() + 34.0).clamp(72.0, 118.0);
    let chat_r = foot.cut_right(chat_w);
    foot.cut_right(8.0);
    ui.button(chat_r, Some(g::MESSAGE), chat_label, Kind::Normal, Act::CompanionMode(CompanionMode::Chat));
    if sn.score.total() > 0 || sn.phase == SnakePhase::Paused {
        let reset_r = foot.cut_right(36.0);
        foot.cut_right(8.0);
        ui.p.fill(reset_r, 12.0, c.track);
        ui.icon_button(reset_r, g::REFRESH, tr("Reset score"), Act::CompanionSnakeResetScore);
    }
    match sn.phase {
        SnakePhase::Ready => ui.button(foot, Some(g::PLAY), tr("Play"), Kind::Primary, Act::CompanionSnakeToggle),
        SnakePhase::Playing => ui.button(foot, Some(g::PAUSE), tr("Pause"), Kind::Normal, Act::CompanionSnakeToggle),
        SnakePhase::Paused => ui.button(foot, Some(g::PLAY), tr("Resume"), Kind::Primary, Act::CompanionSnakeToggle),
        SnakePhase::Over(_) => ui.button(foot, Some(g::PLAY), tr("Rematch"), Kind::Primary, Act::CompanionSnakeNew),
    };

    // 4. Crisp 26×17 GitHub-contribution-graph Dual Snake Arena.
    let cell = (a.w / GRID_W as f32).min(a.h / GRID_H as f32).floor().max(10.0);
    let (aw, ah) = (cell * GRID_W as f32, cell * GRID_H as f32);
    let arena = a.center(aw, ah);
    let frame = arena.inset(-5.0, -5.0);
    ui.p.fill(frame, 14.0, if c.dark { rgb(0x0d1117).alpha(0.75) } else { c.well });
    let border = if sn.phase == SnakePhase::Playing {
        c.accent.alpha(if c.dark { 0.48 } else { 0.42 })
    } else if let Some(col) = win_col {
        col.alpha(0.55)
    } else {
        c.line
    };
    ui.p.stroke(frame, 14.0, if sn.phase == SnakePhase::Playing { 1.4 } else { 1.0 }, border);

    // GitHub-style matrix of subtle rounded empty contribution squares.
    let tile_pad = (cell * 0.12).clamp(1.1, 1.8);
    let tile_rad = (cell * 0.24).clamp(2.4, 3.4);
    let tile_col = if c.dark { rgb(0x161b22).mix(Color::WHITE, 0.04) } else { c.card.mix(c.dim, 0.10) };
    for gy in 0..GRID_H {
        let y = arena.y + gy as f32 * cell;
        for gx in 0..GRID_W {
            let x = arena.x + gx as f32 * cell;
            ui.p.fill(rect(x, y, cell, cell).inset(tile_pad, tile_pad), tile_rad, tile_col);
        }
    }

    // Draw the glowing emerald GitHub-tile apple.
    let ar = rect(arena.x + sn.apple.0 as f32 * cell, arena.y + sn.apple.1 as f32 * cell, cell, cell).inset(tile_pad * 0.7, tile_pad * 0.7);
    if c.dark {
        ui.p.fill(ar.inset(-1.5, -1.5), tile_rad + 1.5, apple_col.alpha(0.28));
    }
    ui.p.fill(ar, tile_rad + 0.5, apple_col);
    ui.p.circle(ar.cx() - ar.w * 0.16, ar.cy() - ar.h * 0.16, (cell * 0.10).clamp(1.1, 1.7), Color::WHITE.alpha(0.75));

    // Draw both snakes; draw the crashed snake on top so the head-on-body impact is clearly visible!
    let bot_crashed = matches!(sn.phase, SnakePhase::Over(SnakeOutcome::PlayerWin | SnakeOutcome::Draw));
    let player_crashed = matches!(sn.phase, SnakePhase::Over(SnakeOutcome::BotWin | SnakeOutcome::Draw));
    if bot_crashed && !player_crashed {
        draw_snake_body(ui, sn.player.segments(), sn.player.dir, (arena.x, arena.y), cell, c.accent, false);
        draw_snake_body(ui, sn.bot.segments(), sn.bot.dir, (arena.x, arena.y), cell, bot_col, true);
    } else {
        draw_snake_body(ui, sn.bot.segments(), sn.bot.dir, (arena.x, arena.y), cell, bot_col, bot_crashed);
        draw_snake_body(ui, sn.player.segments(), sn.player.dir, (arena.x, arena.y), cell, c.accent, player_crashed);
    }

    // Crisp glowing impact ring around the exact collision square!
    if let Some((cx, cy)) = sn.crash_at {
        let cr = rect(arena.x + cx as f32 * cell, arena.y + cy as f32 * cell, cell, cell);
        let boom = if c.dark { rgb(0xfacc15) } else { rgb(0xd97706) };
        ui.p.ring(cr.cx(), cr.cy(), cell * 0.62, 2.2, 1.0, boom.alpha(0.90), boom.alpha(0.90));
    }

    // Subtle translucent pill badge when Paused so arrow keys feel unmistakably free.
    if sn.phase == SnakePhase::Paused {
        let lbl = tr("Paused");
        let pw = (ui.p.measure(lbl, 13.0, 600).ceil() + 28.0).max(90.0);
        let pill = arena.center(pw, 32.0);
        ui.p.fill(pill, 16.0, c.solid.alpha(0.88));
        ui.p.stroke(pill, 16.0, 1.0, c.line);
        ui.center(lbl, pill, 13.0, 600, c.text);
    }
}
