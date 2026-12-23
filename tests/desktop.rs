//! GNOME shows "Unknown" when the window, launcher and icons disagree about the name.

use lamplight_patience::{APP_ID, art};
use std::path::Path;

const PACKAGING: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/packaging");

#[test]
fn launcher_matches_the_window() {
    let text = std::fs::read_to_string(format!("{PACKAGING}/{APP_ID}.desktop")).expect("launcher is named after APP_ID");
    let main = text.split("\n[").next().unwrap();
    let get = |key: &str| main.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    assert_eq!(get("Name"), Some("Lamplight Patience"));
    for key in ["Icon", "StartupWMClass", "Exec"] {
        assert_eq!(get(key), Some(APP_ID), "{key}");
    }
}

#[test]
fn icons_are_complete_and_current() {
    let theme = format!("{PACKAGING}/icons/hicolor");
    let svg = std::fs::read_to_string(format!("{theme}/scalable/apps/{APP_ID}.svg")).unwrap();
    assert_eq!(svg, art::icon_svg(), "run `cargo run --example icons`");
    for size in [16u32, 22, 24, 32, 48, 64, 128, 256, 512] {
        let path = format!("{theme}/{size}x{size}/apps/{APP_ID}.png");
        let data = std::fs::read(Path::new(&path)).expect(&path);
        assert_eq!(&data[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!((&data[16..20], &data[20..24]), (&size.to_be_bytes()[..], &size.to_be_bytes()[..]), "{path}");
    }
}
