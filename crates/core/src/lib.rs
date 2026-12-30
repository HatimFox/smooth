//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agent;
pub mod agents;
pub mod ai_chat;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod companion;
pub mod config;
pub mod controls;
pub mod convert;
pub mod date;
pub mod desktops;
pub mod drag;
pub mod edit;
pub mod feeds;
pub mod game;
pub mod i18n;
pub mod icon;
pub mod ics;
pub mod input_lang;
pub mod knowledge;
pub mod layout;
pub mod looks;
pub mod net;
pub mod night_light;
pub mod ocr;
pub mod phone;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Smooth";
