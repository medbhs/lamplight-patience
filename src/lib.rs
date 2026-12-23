//! Lamplight Patience: Klondike and Spider for the Linux desktop.
//!
//! `game` defines what a game is; `klondike` and `spider` implement it without knowing about
//! any window. `layout` turns a game into card positions, and `app` puts those on screen.

/// The desktop's name for this program. The window announces it, and GNOME looks for
/// `<APP_ID>.desktop` to find the name and icon to show, so those files must use it too.
pub const APP_ID: &str = "lamplight-patience";

pub mod app;
pub mod art;
pub mod cards;
pub mod game;
pub mod klondike;
pub mod layout;
pub mod sound;
pub mod spider;
pub mod store;

pub mod ui {
    slint::include_modules!();
}
