//! Writes every installed icon from the artwork in `src/art.rs`: `cargo run --example icons`

use lamplight_patience::{APP_ID, art};
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let theme = concat!(env!("CARGO_MANIFEST_DIR"), "/packaging/icons/hicolor");
    let write = |folder: &str, extension: &str, data: &[u8]| -> std::io::Result<()> {
        let folder = format!("{theme}/{folder}/apps");
        fs::create_dir_all(&folder)?;
        fs::write(format!("{folder}/{APP_ID}.{extension}"), data)
    };
    write("scalable", "svg", art::icon_svg().as_bytes())?;
    for size in [16, 22, 24, 32, 48, 64, 128, 256, 512] {
        let mut data = vec![];
        let mut encoder = png::Encoder::new(&mut data, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header()?.write_image_data(&art::icon_pixels(size))?;
        write(&format!("{size}x{size}"), "png", &data)?;
    }
    Ok(())
}
