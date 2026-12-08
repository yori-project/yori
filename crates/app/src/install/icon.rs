//! The app's icon: the sidebar's logo
//! mark (an accent square whose corners are 5/18 of its side, with a `y`
//! 11/18 of its side in IBM Plex Sans at weight 600, centred by its advance
//! and its line's ascent and descent), drawn at any
//! size from the bundled font when the app is installed, so no image is
//! kept in the repository: PNGs for Linux's icon theme and the Mac's
//! `.icns`, and an SVG.
//!
//! The mark fills 824 of every 1024 pixels, centred, as the Mac's app icon
//! grid has it, so it sits with other apps' icons on both platforms.

use swash::FontRef;
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::{Command, Format, PathData as _, Vector};

/// IBM Plex Sans SemiBold (weight 600), bundled with the app (D32).
const FONT: &[u8] = include_bytes!("../../fonts/IBMPlexSans-SemiBold.ttf");
/// Yori Dark's accent and the text on it (`themes/yori-dark.toml`).
const ACCENT: [u8; 3] = [0xF2, 0xA9, 0x3B];
const ON_ACCENT: [u8; 3] = [0x1A, 0x12, 0x06];

/// The sizes a Mac `.icns` holds, by entry type: each a PNG.
const ICNS: [(&[u8; 4], u32); 10] = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic13", 256),
    (b"ic08", 256),
    (b"ic14", 512),
    (b"ic09", 512),
    (b"ic10", 1024),
];

/// Where the mark goes on a square canvas `size` pixels wide.
#[derive(Debug, Clone, Copy)]
struct Mark {
    /// Its left and top edge.
    at: f32,
    side: f32,
    radius: f32,
}

impl Mark {
    fn on(size: f32) -> Mark {
        let side = size * 824.0 / 1024.0;
        Mark { at: (size - side) / 2.0, side, radius: side * 5.0 / 18.0 }
    }

    /// How much of the pixel centred at (`x`, `y`) the rounded square
    /// covers, from its signed distance (one pixel of antialiasing).
    fn coverage(&self, x: f32, y: f32) -> f32 {
        let half = self.side / 2.0;
        let centre = self.at + half;
        let qx = (x - centre).abs() - (half - self.radius);
        let qy = (y - centre).abs() - (half - self.radius);
        let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
        let distance = outside + qx.max(qy).min(0.0) - self.radius;
        (0.5 - distance).clamp(0.0, 1.0)
    }
}

/// The `y`: its glyph, size in pixels, and where its origin goes.
struct Letter<'a> {
    font: FontRef<'a>,
    id: u16,
    px: f32,
    x: f32,
    baseline: f32,
}

impl Letter<'_> {
    fn on(mark: Mark) -> Letter<'static> {
        // The font is bundled into this binary: it always parses.
        let font = FontRef::from_index(FONT, 0).expect("the bundled IBM Plex Sans SemiBold parses");
        let px = mark.side * 11.0 / 18.0;
        let id = font.charmap().map('y');
        let metrics = font.metrics(&[]).scale(px);
        let (ascent, descent) = (metrics.ascent, metrics.descent.abs());
        let advance = font.glyph_metrics(&[]).scale(px).advance_width(id);
        Letter {
            font,
            id,
            px,
            x: mark.at + (mark.side - advance) / 2.0,
            baseline: mark.at + (mark.side - (ascent + descent)) / 2.0 + ascent,
        }
    }
}

/// The icon at `size` × `size` pixels, as straight (not premultiplied) RGBA.
pub fn rgba(size: u32) -> Vec<u8> {
    let mark = Mark::on(size as f32);
    let letter = Letter::on(mark);
    let mut context = ScaleContext::new();
    let mut scaler = context.builder(letter.font).size(letter.px).hint(false).build();
    let (x0, baseline) = (letter.x.floor(), letter.baseline.round());
    let glyph = Render::new(&[Source::Outline])
        .format(Format::Alpha)
        .offset(Vector::new(letter.x - x0, 0.0))
        .render(&mut scaler, letter.id);
    let n = size as usize;
    let mut ink = vec![0u8; n * n];
    if let Some(glyph) = glyph {
        let p = glyph.placement;
        for row in 0..p.height as i32 {
            for col in 0..p.width as i32 {
                let (x, y) = (x0 as i32 + p.left + col, baseline as i32 - p.top + row);
                if (0..n as i32).contains(&x) && (0..n as i32).contains(&y) {
                    ink[y as usize * n + x as usize] = glyph.data[(row * p.width as i32 + col) as usize];
                }
            }
        }
    }
    let mut out = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        for x in 0..n {
            let covered = mark.coverage(x as f32 + 0.5, y as f32 + 0.5);
            let a = f32::from(ink[y * n + x]) / 255.0;
            for c in 0..3 {
                let mixed = f32::from(ACCENT[c]) * (1.0 - a) + f32::from(ON_ACCENT[c]) * a;
                out.push(mixed.round() as u8);
            }
            out.push((covered * 255.0).round() as u8);
        }
    }
    out
}

/// The icon at `size` × `size` pixels, as a PNG file.
pub fn png(size: u32) -> Vec<u8> {
    let pixels = rgba(size);
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        // Writing into memory fails only on a bad size, which `rgba` never makes.
        let mut writer = encoder.write_header().expect("a PNG header for a square icon");
        writer.write_image_data(&pixels).expect("the icon's pixels, exactly its size");
    }
    bytes
}

/// The icon as an SVG file, 1024 units square: the square and the `y`'s
/// outline (no text, so it needs no font).
pub fn svg() -> String {
    let size = 1024.0;
    let mark = Mark::on(size);
    let letter = Letter::on(mark);
    let mut context = ScaleContext::new();
    let mut scaler = context.builder(letter.font).size(letter.px).hint(false).build();
    let mut d = String::new();
    if let Some(outline) = scaler.scale_outline(letter.id) {
        // Outlines go up from the baseline; SVG's y goes down.
        let at = |p: Vector| format!("{} {}", num(letter.x + p.x), num(letter.baseline - p.y));
        for command in outline.path().commands() {
            let part = match command {
                Command::MoveTo(p) => format!("M{}", at(p)),
                Command::LineTo(p) => format!("L{}", at(p)),
                Command::QuadTo(c, p) => format!("Q{} {}", at(c), at(p)),
                Command::CurveTo(c1, c2, p) => format!("C{} {} {}", at(c1), at(c2), at(p)),
                Command::Close => "Z".to_string(),
            };
            d.push_str(&part);
        }
    }
    let hex = |c: [u8; 3]| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 {size} {size}\">\n\
         <rect x=\"{at}\" y=\"{at}\" width=\"{side}\" height=\"{side}\" rx=\"{r}\" fill=\"{accent}\"/>\n\
         <path fill=\"{ink}\" d=\"{d}\"/>\n\
         </svg>\n",
        at = num(mark.at),
        side = num(mark.side),
        r = num(mark.radius),
        accent = hex(ACCENT),
        ink = hex(ON_ACCENT),
    )
}

/// A coordinate with at most two decimals and no trailing zeros.
fn num(v: f32) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".to_string() } else { s.to_string() }
}

/// The icon as a Mac `.icns` file: a PNG for each size the Mac asks for.
pub fn icns() -> Vec<u8> {
    let mut drawn: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut body = Vec::new();
    for (kind, size) in ICNS {
        if !drawn.iter().any(|(s, _)| *s == size) {
            drawn.push((size, png(size)));
        }
        let (_, image) = drawn.iter().find(|(s, _)| *s == size).expect("drawn just above");
        body.extend_from_slice(kind);
        body.extend_from_slice(&(image.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(image);
    }
    let mut file = Vec::with_capacity(body.len() + 8);
    file.extend_from_slice(b"icns");
    file.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    file.extend_from_slice(&body);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(image: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * size + x) * 4) as usize;
        image[at..at + 4].try_into().unwrap()
    }

    fn png_size(bytes: &[u8]) -> (u32, u32) {
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        let be = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
        (be(16), be(20))
    }

    #[test]
    fn the_mark_is_the_accent_square_with_clear_corners_and_a_dark_y() {
        let size = 256;
        let image = rgba(size);
        assert_eq!(image.len(), (size * size * 4) as usize);
        // Outside the square, and in its rounded corner: clear.
        assert_eq!(pixel(&image, size, 2, 2)[3], 0);
        let at = (size as f32 * 100.0 / 1024.0) as u32;
        assert_eq!(pixel(&image, size, at + 2, at + 2)[3], 0, "the corner is rounded");
        // Inside, near its top edge's middle: the accent, opaque.
        assert_eq!(pixel(&image, size, size / 2, at + 4), [0xF2, 0xA9, 0x3B, 255]);
        // The `y` is drawn in the dark ink, somewhere near the middle.
        let dark = (size / 3..size * 2 / 3)
            .flat_map(|y| (size / 3..size * 2 / 3).map(move |x| (x, y)))
            .filter(|&(x, y)| pixel(&image, size, x, y)[..3] == ON_ACCENT)
            .count();
        assert!(dark > 200, "only {dark} pixels of the y");
    }

    #[test]
    fn pngs_are_the_size_asked_for() {
        for size in [16, 128, 512] {
            assert_eq!(png_size(&png(size)), (size, size));
        }
    }

    #[test]
    fn the_icns_file_holds_a_png_for_every_size_the_mac_asks_for() {
        let file = icns();
        assert_eq!(&file[..4], b"icns");
        assert_eq!(u32::from_be_bytes(file[4..8].try_into().unwrap()) as usize, file.len());
        let mut at = 8;
        let mut seen = Vec::new();
        while at < file.len() {
            let kind: [u8; 4] = file[at..at + 4].try_into().unwrap();
            let len = u32::from_be_bytes(file[at + 4..at + 8].try_into().unwrap()) as usize;
            let (w, h) = png_size(&file[at + 8..at + len]);
            assert_eq!(w, h);
            seen.push((kind, w));
            at += len;
        }
        assert_eq!(at, file.len());
        let wanted: Vec<([u8; 4], u32)> = ICNS.iter().map(|(k, s)| (**k, *s)).collect();
        assert_eq!(seen, wanted);
    }

    #[test]
    fn the_svg_is_the_square_and_the_y_outline() {
        let svg = svg();
        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""), "{svg}");
        assert!(svg.contains("<rect x=\"100\" y=\"100\" width=\"824\" height=\"824\""), "{svg}");
        assert!(svg.contains("fill=\"#F2A93B\""));
        let d = svg.split(" d=\"").nth(1).unwrap().split('"').next().unwrap();
        assert!(d.starts_with('M') && d.ends_with('Z') && d.len() > 100, "{d}");
        assert!(svg.trim_end().ends_with("</svg>"));
    }

    #[test]
    fn the_bundled_yori_mark_is_this_icons_square_and_y() {
        // `assets/icons/yori.svg`: the square as a path, cut to it.
        let mark = include_str!("../../assets/icons/yori.svg");
        let y = |s: &str| s.split("fill=\"#1A1206\" d=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
        assert_eq!(y(mark), y(&svg()), "the same y");
        assert!(mark.contains("viewBox=\"100 100 824 824\""), "{mark}");
        assert!(mark.contains("<path fill=\"#F2A93B\" d=\"M328.89 100H695.11A228.89 228.89"), "{mark}");
    }

    #[test]
    fn coordinates_are_short() {
        assert_eq!(num(100.0), "100");
        assert_eq!(num(228.888), "228.89");
        assert_eq!(num(12.5), "12.5");
        assert_eq!(num(-0.001), "0");
    }
}
