//! All artwork, drawn in code as SVG and rasterised at the size the table needs.

use crate::cards::{Card, Rank, Suit};
use resvg::{tiny_skia, usvg};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

pub const CARD_W: f32 = 100.0;
pub const CARD_H: f32 = 140.0;

pub const BACK_NAMES: [&str; 3] = ["Lantern", "Moth", "Ember"];

fn ink(suit: Suit) -> &'static str {
    match suit {
        Suit::Spades => "#232946",
        Suit::Clubs => "#17635f",
        Suit::Hearts => "#c23b3b",
        Suit::Diamonds => "#cf6a12",
    }
}

/// Suit shapes, centred on the origin and about 20 units tall.
fn suit_path(suit: Suit) -> &'static str {
    match suit {
        Suit::Hearts => "M0 10 C-4 5 -10 1 -10 -4.5 C-10 -11 -2.5 -11.5 0 -5.5 C2.5 -11.5 10 -11 10 -4.5 C10 1 4 5 0 10Z",
        Suit::Diamonds => "M0 -11 C2 -6 5 -2.5 8.5 0 C5 2.5 2 6 0 11 C-2 6 -5 2.5 -8.5 0 C-5 -2.5 -2 -6 0 -11Z",
        Suit::Spades => {
            "M0 -11 C3 -5.5 10 -2 10 3.2 C10 8 4 8.6 1.4 5 C1.6 7.5 2.4 9 4 10.5 H-4 C-2.4 9 -1.6 7.5 -1.4 5 C-4 8.6 -10 8 -10 3.2 C-10 -2 -3 -5.5 0 -11Z"
        }
        Suit::Clubs => {
            "M0 -10.5 A4.9 4.9 0 0 1 4.3 -3.2 A4.9 4.9 0 1 1 1.3 4.6 C1.5 7.4 2.4 9 4 10.5 H-4 C-2.4 9 -1.5 7.4 -1.3 4.6 A4.9 4.9 0 1 1 -4.3 -3.2 A4.9 4.9 0 0 1 0 -10.5Z"
        }
    }
}

fn pip(suit: Suit, x: f32, y: f32, scale: f32, flip: bool) -> String {
    let turn = if flip { " rotate(180)" } else { "" };
    format!(r#"<path transform="translate({x} {y}){turn} scale({scale})" fill="{}" d="{}"/>"#, ink(suit), suit_path(suit))
}

/// Numerals as single pen strokes in a 10 by 14 box, so no font is needed.
fn numeral(rank: Rank) -> &'static str {
    match rank.number() {
        1 => r#"<path d="M0 14 L5 0 L10 14 M2 9.4 H8"/>"#,
        2 => r#"<path d="M.8 3.6 C1 1.2 2.8 0 5 0 C7.8 0 9.4 1.7 9.4 4 C9.4 7.5 1.2 10.5 .4 14 H10"/>"#,
        3 => r#"<path d="M1 0 H9 L4.6 5.5 C8 5.3 9.8 7.2 9.8 9.7 C9.8 12.4 7.6 14 5 14 C2.6 14 .9 13 .2 11"/>"#,
        4 => r#"<path d="M7.4 14 V0 L0 10 H10"/>"#,
        5 => {
            r#"<path d="M9 0 H2 L1.2 6.3 C2.2 5.4 3.6 5 5 5 C8 5 9.8 6.9 9.8 9.5 C9.8 12.2 7.7 14 5 14 C2.6 14 .9 13 .2 11.2"/>"#
        }
        6 => {
            r#"<path d="M8.2 0 C4 1.4 .2 5 .2 9.5 C.2 12.2 2.3 14 5 14 C7.8 14 9.8 12.2 9.8 9.6 C9.8 7 7.8 5.4 5.2 5.4 C2.8 5.4 .8 6.8 .4 9"/>"#
        }
        7 => r#"<path d="M.2 0 H9.8 C6.6 4 4.6 8.5 4 14"/>"#,
        8 => r#"<ellipse cx="5" cy="3.3" rx="3.7" ry="3.3"/><ellipse cx="5" cy="10.3" rx="4.7" ry="3.7"/>"#,
        9 => {
            r#"<path transform="rotate(180 5 7)" d="M8.2 0 C4 1.4 .2 5 .2 9.5 C.2 12.2 2.3 14 5 14 C7.8 14 9.8 12.2 9.8 9.6 C9.8 7 7.8 5.4 5.2 5.4 C2.8 5.4 .8 6.8 .4 9"/>"#
        }
        10 => r#"<path d="M-1.6 2.6 L1 0 V14"/><ellipse cx="8" cy="7" rx="3.6" ry="7"/>"#,
        11 => r#"<path d="M8.4 0 V9.6 C8.4 12.5 6.8 14 4.6 14 C2.3 14 .7 12.7 .4 10.3"/>"#,
        12 => r#"<ellipse cx="5" cy="7" rx="5" ry="7"/><path d="M6 10 L10.4 15"/>"#,
        _ => r#"<path d="M.6 0 V14 M9.4 0 L.6 8.6 M3.8 5.6 L10 14"/>"#,
    }
}

fn corner(card: Card) -> String {
    format!(
        r#"<g transform="translate(9.5 9) scale(1.3)" fill="none" stroke="{}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">{}</g>{}"#,
        ink(card.suit),
        numeral(card.rank),
        pip(card.suit, 35.0, 18.2, 0.72, false),
    )
}

/// The jack is a moth, the queen a moon and the king a sun. Each fills the upper half.
fn court(card: Card) -> String {
    let main = ink(card.suit);
    let gold = "#e9a92f";
    let half = match card.rank.number() {
        11 => format!(
            r##"<path fill="{main}" d="M50 58 C44 42 30 36 25 41 C22 47 28 57 50 62 C72 57 78 47 75 41 C70 36 56 42 50 58Z"/>
            <path fill="{gold}" d="M50 60 C42 56 34 58 34 63 C37 68 45 67 50 62 C55 67 63 68 66 63 C66 58 58 56 50 60Z"/>
            <circle cx="34" cy="46" r="3" fill="#fbf4e4"/><circle cx="66" cy="46" r="3" fill="#fbf4e4"/>
            <path d="M50 66 V46 M50 46 C49 41 46 38 43 38 M50 46 C51 41 54 38 57 38" fill="none" stroke="{gold}" stroke-width="2" stroke-linecap="round"/>"##
        ),
        12 => format!(
            r##"<circle cx="50" cy="51" r="15" fill="{main}"/><circle cx="56" cy="47" r="12.5" fill="#f3e3bd"/>
            <g fill="{gold}"><circle cx="58" cy="47" r="2.6"/><circle cx="66" cy="40" r="1.5"/><circle cx="29" cy="41" r="1.6"/><circle cx="71" cy="56" r="1.8"/><circle cx="30" cy="60" r="1.2"/></g>"##
        ),
        _ => {
            let rays: String = (0..12)
                .map(|i| {
                    format!(
                        r#"<path transform="rotate({} 50 52)" fill="{}" d="M47 38 L50 {} L53 38Z"/>"#,
                        i * 30,
                        if i % 2 == 0 { main } else { gold },
                        if i % 2 == 0 { 31 } else { 34 }
                    )
                })
                .collect();
            format!(
                r#"{rays}<circle cx="50" cy="52" r="12" fill="{main}"/><circle cx="50" cy="52" r="8" fill="{gold}"/><circle cx="50" cy="52" r="3.4" fill="{main}"/>"#
            )
        }
    };
    format!(
        r##"<rect x="20" y="32" width="60" height="76" rx="5" fill="#f3e3bd" stroke="{main}" stroke-width="1.2"/>
        {half}<g transform="rotate(180 50 70)">{half}</g>
        <path d="M24 70 H42 M58 70 H76" stroke="{main}" stroke-width="1.2"/>{}"##,
        pip(card.suit, 50.0, 70.0, 0.42, false)
    )
}

fn pips(card: Card) -> String {
    let (l, c, r) = (33.0, 50.0, 67.0);
    let spots: &[(f32, f32)] = match card.rank.number() {
        2 => &[(c, 44.0), (c, 104.0)],
        3 => &[(c, 44.0), (c, 74.0), (c, 104.0)],
        4 => &[(l, 44.0), (r, 44.0), (l, 104.0), (r, 104.0)],
        5 => &[(l, 44.0), (r, 44.0), (c, 74.0), (l, 104.0), (r, 104.0)],
        6 => &[(l, 44.0), (r, 44.0), (l, 74.0), (r, 74.0), (l, 104.0), (r, 104.0)],
        7 => &[(l, 44.0), (r, 44.0), (c, 59.0), (l, 74.0), (r, 74.0), (l, 104.0), (r, 104.0)],
        8 => &[(l, 44.0), (r, 44.0), (c, 59.0), (l, 74.0), (r, 74.0), (c, 89.0), (l, 104.0), (r, 104.0)],
        9 => &[(l, 41.0), (r, 41.0), (l, 63.0), (r, 63.0), (c, 74.0), (l, 85.0), (r, 85.0), (l, 107.0), (r, 107.0)],
        _ => &[(l, 41.0), (r, 41.0), (c, 52.0), (l, 63.0), (r, 63.0), (l, 85.0), (r, 85.0), (c, 96.0), (l, 107.0), (r, 107.0)],
    };
    // The layout above is centred on 74; shift it to the middle of the card.
    spots.iter().map(|&(x, y)| pip(card.suit, x, y - 4.0, 0.74, y > 74.0)).collect()
}

fn frame(paper: &str, edge: &str, body: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 140"><rect x=".6" y=".6" width="98.8" height="138.8" rx="7.5" fill="{paper}" stroke="{edge}" stroke-width="1.2"/>{body}</svg>"#
    )
}

pub fn face_svg(card: Card) -> String {
    let corner = corner(card);
    let middle = match card.rank.number() {
        1 => {
            let rays: String = (0..16)
                .map(|i| format!(r##"<path transform="rotate({} 50 70)" d="M50 38 V{}" stroke="#e9a92f" stroke-width="1.8" stroke-linecap="round"/>"##, i as f32 * 22.5, if i % 2 == 0 { 31 } else { 34 }))
                .collect();
            rays + &pip(card.suit, 50.0, 70.0, 2.1, false)
        }
        11.. => court(card),
        _ => pips(card),
    };
    frame("#fbf4e4", "#a8977a", &format!(r#"{corner}<g transform="rotate(180 50 70)">{corner}</g>{middle}"#))
}

pub fn back_svg(style: usize) -> String {
    let (deep, line, glow) =
        [("#3a2f6b", "#6a5aa8", "#f2bd57"), ("#17524f", "#3f8a80", "#f4dfa6"), ("#7a2f2a", "#b3594a", "#ffc46b")][style % 3];
    let mut lattice = String::new();
    for row in 0..9 {
        for col in 0..6 {
            let (x, y) = (14.4 + col as f32 * 14.4, 14.0 + row as f32 * 14.0);
            lattice += &match style % 3 {
                0 => format!(r#"<path d="M{x} {} l5 7 l-5 7 l-5 -7z"/>"#, y - 7.0),
                1 => format!(r#"<path d="M{} {y} q6 -8 12 0 q-6 8 -12 0z"/>"#, x - 6.0),
                _ => format!(r#"<circle cx="{x}" cy="{y}" r="4.6"/><circle cx="{x}" cy="{y}" r="1.4"/>"#),
            };
        }
    }
    let emblem = match style % 3 {
        0 => format!(
            r#"<path d="M50 48 V54 M50 86 V94" stroke="{glow}" stroke-width="2"/><rect x="41" y="53" width="18" height="4" rx="1.5" fill="{glow}"/><rect x="41" y="83" width="18" height="4" rx="1.5" fill="{glow}"/><path d="M42 57 C33 64 33 76 42 83 H58 C67 76 67 64 58 57Z" fill="{glow}"/><path d="M50 57 V83 M44 57 C39 66 39 74 44 83 M56 57 C61 66 61 74 56 83" fill="none" stroke="{deep}" stroke-width="1.3"/>"#
        ),
        1 => format!(
            r#"<path fill="{glow}" d="M50 70 C45 55 33 51 29 56 C27 62 34 69 48 72 C38 73 35 79 38 84 C43 87 49 80 50 75 C51 80 57 87 62 84 C65 79 62 73 52 72 C66 69 73 62 71 56 C67 51 55 55 50 70Z"/><circle cx="37" cy="61" r="2.6" fill="{deep}"/><circle cx="63" cy="61" r="2.6" fill="{deep}"/>"#
        ),
        _ => format!(
            r#"<path fill="{glow}" d="M50 47 C54 57 65 62 63 76 C62 86 55 91 50 91 C45 91 38 86 37 76 C36 68 43 66 43 58 C47 60 48 63 48 66 C51 61 51 53 50 47Z"/><path fill="{deep}" d="M50 70 C53 75 56 77 55 82 C54 86 52 87 50 87 C48 87 45 85 45 81 C45 77 49 75 50 70Z"/>"#
        ),
    };
    frame(
        "#fbf4e4",
        "#a8977a",
        &format!(
            r#"<rect x="6" y="6" width="88" height="128" rx="4" fill="{deep}"/><g fill="none" stroke="{line}" stroke-width="1">{lattice}</g><circle cx="50" cy="70" r="28" fill="{deep}" stroke="{glow}" stroke-width="1.6"/>{emblem}"#
        ),
    )
}

/// The application icon: a lantern in front of two cards.
pub fn icon_svg() -> String {
    r##"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128"><defs>
    <linearGradient id="night" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#46528a"/><stop offset="1" stop-color="#171e3c"/></linearGradient>
    <radialGradient id="flame" cx=".5" cy=".55" r=".62"><stop offset="0" stop-color="#ffe6a3"/><stop offset=".55" stop-color="#f6b73f"/><stop offset="1" stop-color="#df8a1f"/></radialGradient>
    <radialGradient id="glow"><stop offset="0" stop-color="#ffcf6b" stop-opacity=".6"/><stop offset="1" stop-color="#ffcf6b" stop-opacity="0"/></radialGradient></defs>
    <rect x="6" y="6" width="116" height="116" rx="26" fill="url(#night)"/>
    <circle cx="64" cy="70" r="52" fill="url(#glow)"/>
    <g transform="translate(64 72) scale(.84) translate(-64 -72)"><g stroke="#a8977a" stroke-width="1.5"><rect transform="rotate(-17 64 104)" x="26" y="28" width="48" height="68" rx="6" fill="#fbf4e4"/>
    <rect transform="rotate(17 64 104)" x="54" y="28" width="48" height="68" rx="6" fill="#fbf4e4"/></g>
    <path transform="translate(27 47) rotate(-17) scale(.75)" fill="#232946" d="M0 -11 C3 -5.5 10 -2 10 3.2 C10 8 4 8.6 1.4 5 C1.6 7.5 2.4 9 4 10.5 H-4 C-2.4 9 -1.6 7.5 -1.4 5 C-4 8.6 -10 8 -10 3.2 C-10 -2 -3 -5.5 0 -11Z"/>
    <path transform="translate(101 47) rotate(17) scale(.75)" fill="#c23b3b" d="M0 10 C-4 5 -10 1 -10 -4.5 C-10 -11 -2.5 -11.5 0 -5.5 C2.5 -11.5 10 -11 10 -4.5 C10 1 4 5 0 10Z"/></g>
    <path d="M64 24 V40" stroke="#5b3a16" stroke-width="4" stroke-linecap="round"/>
    <path d="M49 46 C32 59 32 87 49 100 H79 C96 87 96 59 79 46Z" fill="url(#flame)"/>
    <path d="M64 46 V100 M54 46 C44 61 44 85 54 100 M74 46 C84 61 84 85 74 100" fill="none" stroke="#a8641a" stroke-width="2.5"/>
    <rect x="46" y="39" width="36" height="8" rx="3" fill="#5b3a16"/><rect x="46" y="99" width="36" height="8" rx="3" fill="#5b3a16"/></svg>"##
        .to_string()
}

/// The same lantern and cards with fewer, heavier shapes, for 32 pixels and below.
pub fn small_icon_svg() -> String {
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect x="1" y="1" width="30" height="30" rx="7" fill="#2f3a69"/>
    <rect transform="rotate(-14 16 27)" x="6" y="7.5" width="11" height="16" rx="2" fill="#fbf4e4"/>
    <rect transform="rotate(14 16 27)" x="15" y="7.5" width="11" height="16" rx="2" fill="#fbf4e4"/>
    <path d="M12.5 10 C8.5 14 8.5 22 12.5 26 H19.5 C23.5 22 23.5 14 19.5 10Z" fill="#f2a92f"/>
    <path d="M16 11 V25" stroke="#a8641a" stroke-width="1.6"/>
    <rect x="10.5" y="8" width="11" height="3" rx="1" fill="#5b3a16"/><rect x="10.5" y="25" width="11" height="3" rx="1" fill="#5b3a16"/></svg>"##
        .to_string()
}

fn pixels(svg: &str, width: u32, height: u32) -> tiny_skia::Pixmap {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("built-in artwork is valid SVG");
    let mut pixmap = tiny_skia::Pixmap::new(width.max(1), height.max(1)).expect("size is not zero");
    let size = tree.size();
    let scale = tiny_skia::Transform::from_scale(width as f32 / size.width(), height as f32 / size.height());
    resvg::render(&tree, scale, &mut pixmap.as_mut());
    pixmap
}

pub fn rasterise(svg: &str, width: u32, height: u32) -> Image {
    let pixmap = pixels(svg, width, height);
    Image::from_rgba8_premultiplied(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        pixmap.data(),
        pixmap.width(),
        pixmap.height(),
    ))
}

/// Straight (not premultiplied) RGBA pixels of the icon at one size.
pub fn icon_pixels(size: u32) -> Vec<u8> {
    let svg = if size <= 32 { small_icon_svg() } else { icon_svg() };
    pixels(&svg, size, size)
        .pixels()
        .iter()
        .map(|p| p.demultiply())
        .flat_map(|c| [c.red(), c.green(), c.blue(), c.alpha()])
        .collect()
}

/// Every card face and the chosen back at one size.
pub struct Sheet {
    faces: Vec<Image>,
    pub back: Image,
}

impl Sheet {
    pub fn new(width: f32, back: usize) -> Self {
        let (w, h) = (width.round() as u32, (width * CARD_H / CARD_W).round() as u32);
        let faces = crate::cards::deck(&Suit::ALL, 1).into_iter().map(|c| rasterise(&face_svg(c), w, h)).collect();
        Sheet { faces, back: rasterise(&back_svg(back), w, h) }
    }

    pub fn face(&self, card: Card) -> Image {
        self.faces[card.suit as usize * 13 + card.rank.number() as usize - 1].clone()
    }
}
