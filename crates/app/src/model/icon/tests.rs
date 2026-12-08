use super::*;
use resvg::usvg;

const YORI: &[u8] = include_bytes!("../../../assets/icons/yori.svg");
const ACCENT: [u8; 3] = [0xF2, 0xA9, 0x3B];
const INK: [u8; 3] = [0x1A, 0x12, 0x06];

fn at(image: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    image[i..i + 4].try_into().unwrap()
}

fn near(a: [u8; 4], b: [u8; 3], tolerance: i32) -> bool {
    (0..3).all(|c| (a[c] as i32 - b[c] as i32).abs() <= tolerance) && a[3] == 255
}

fn with(extra: &str) -> Vec<u8> {
    let text = std::str::from_utf8(YORI).unwrap();
    let end = text.rfind("</svg>").unwrap();
    format!("{}{extra}\n{}", &text[..end], &text[end..]).into_bytes()
}

fn wrap(inner: &str) -> Vec<u8> {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">{inner}</svg>"#)
        .into_bytes()
}

fn refused(bytes: &[u8]) -> String {
    match Icon::parse("x.svg", bytes) {
        Ok(_) => panic!("accepted: {}", String::from_utf8_lossy(bytes)),
        Err(why) => why,
    }
}

fn accepted(bytes: &[u8]) -> Icon {
    Icon::parse("x.svg", bytes).unwrap_or_else(|why| panic!("{why}: {}", String::from_utf8_lossy(bytes)))
}

fn encode_png(w: u32, h: u32, color: ::png::ColorType, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = ::png::Encoder::new(&mut out, w, h);
    encoder.set_color(color);
    encoder.set_depth(::png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    drop(writer);
    out
}

const SQUARE: &str = r##"<path d="M2 2H14V14H2Z" fill="#f00"/>"##;

#[test]
fn the_yori_mark_rasterises_at_every_scale_in_both_sizes() {
    let svg = Icon::parse("yori.svg", YORI).expect("our own mark is within the bounds");
    for scale in [1.0f32, 1.25, 1.5, 2.0] {
        for logical in [12.0f32, 16.0] {
            let side = (logical * scale).round() as u32;
            let image = svg.rasterise(side, side, false).unwrap();
            assert_eq!(image.len(), (side * side * 4) as usize, "{scale}× {logical} px");
            assert_eq!(at(&image, side, 0, 0)[3], 0, "{scale}× {logical} px: the corner is rounded");
            assert!(near(at(&image, side, side / 2, 0), ACCENT, 2), "{scale}× {logical} px: the top edge");
            assert!(near(at(&image, side, 0, side / 2), ACCENT, 2), "{scale}× {logical} px: the left edge");
            let pixels: Vec<[u8; 4]> = (0..side * side).map(|i| at(&image, side, i % side, i / side)).collect();
            let half = (ACCENT[0] as u32 + INK[0] as u32) / 2;
            let inked: Vec<u32> = (0..side * side)
                .filter(|i| pixels[*i as usize][3] == 255 && (pixels[*i as usize][0] as u32) < half)
                .collect();
            let ink = inked.len();
            let accent = pixels.iter().filter(|p| near(**p, ACCENT, 2)).count();
            let n = (side * side) as usize;
            assert!(ink * 30 >= n, "{scale}× {logical} px: only {ink} of {n} pixels of the y");
            let middle = side / 8..side - side / 8;
            assert!(
                inked.iter().all(|i| middle.contains(&(i % side)) && middle.contains(&(i / side))),
                "{scale}× {logical} px: the y is in the middle"
            );
            if side >= 24 {
                assert!(pixels.iter().any(|p| near(*p, INK, 8)), "{scale}× {logical} px: the y's own ink");
            }
            assert!(accent * 2 >= n, "{scale}× {logical} px: only {accent} of {n} pixels of the square");
        }
    }
}

#[test]
fn a_mark_keeps_its_shape_centred_in_a_box_of_another_shape() {
    let svg = Icon::parse("yori.svg", YORI).unwrap();
    let image = svg.rasterise(32, 16, false).unwrap();
    assert_eq!(at(&image, 32, 2, 8)[3], 0);
    assert_eq!(at(&image, 32, 29, 8)[3], 0);
    assert!(near(at(&image, 32, 16, 1), ACCENT, 2));
    assert!(svg.rasterise(0, 16, false).is_none());
}

#[test]
fn a_dulled_mark_is_each_pixel_dulled() {
    let svg = Icon::parse("yori.svg", YORI).unwrap();
    let full = svg.rasterise(24, 24, false).unwrap();
    let dulled = svg.rasterise(24, 24, true).unwrap();
    for (a, b) in full.chunks(4).zip(dulled.chunks(4)) {
        let d = super::super::catalog::dull(super::super::theme::Rgba { r: a[0], g: a[1], b: a[2], a: a[3] });
        assert_eq!([d.r, d.g, d.b, d.a], b, "every pixel as the own marks' colours are dulled");
    }
    let edge = at(&dulled, 24, 12, 0);
    let d = super::super::catalog::dull(super::super::theme::Rgba::rgb(ACCENT[0], ACCENT[1], ACCENT[2]));
    assert!(near(edge, [d.r, d.g, d.b], 2), "{edge:?}");
}

#[test]
fn a_file_past_the_size_or_with_elements_a_mark_may_not_have_is_refused() {
    let mut big = with(&format!("<!--{}-->", "x".repeat(MAX_BYTES)));
    big.truncate(MAX_BYTES + 1);
    assert!(refused(&big).contains("64 KiB"), "{}", refused(&big));
    let pad = MAX_BYTES - with("<!---->").len();
    accepted(&with(&format!("<!--{}-->", "x".repeat(pad))));
    assert!(refused(&with("<text x=\"1\" y=\"9\">Y</text>")).contains("<text>"));
    assert!(
        refused(&with("<image href=\"data:image/png;base64,AAAA\" width=\"9\" height=\"9\"/>")).contains("<image>")
    );
    assert!(refused(&with("<script>1</script>")).contains("<script>"));
    assert!(refused(&with("<style>path{fill:red}</style>")).contains("<style>"));
    let illustrator = r#"<defs><style>.a{fill:#f00}</style></defs><path class="a" d="M0 0H9V9Z"/>"#;
    assert!(refused(&wrap(illustrator)).contains("<style>"));
    assert!(refused(&with("<use href=\"#a\"/>")).contains("<use>"));
    assert!(refused(&with("<foreignObject/>")).contains("<foreignObject>"));
    assert!(refused(&with("<pattern id=\"p\"/>")).contains("<pattern>"));
    assert!(refused(&with("<a><path d=\"M0 0H9V9Z\"/></a>")).contains("<a>"));
    // Unsafe filter primitives stay refused.
    for bad_fe in ["feTurbulence", "feDisplacementMap", "feImage", "feConvolveMatrix", "feMorphology"] {
        let s = format!(r#"<defs><filter id="f"><{bad_fe}/></filter></defs>{SQUARE}"#);
        assert!(refused(&wrap(&s)).contains(&format!("<{bad_fe}>")), "{bad_fe}");
    }
    assert!(refused(&with("<x:a xmlns:x=\"urn:x\"/>")).contains("<a>"));
    assert!(refused(&wrap(r#"<g xmlns=""><text>hi</text></g>"#)).contains("<g>"));
    assert!(refused(&[0xFF, 0xFE]).contains("UTF-8"));
    assert!(refused(b"<html/>").contains("root"));
    let deep = |n: usize| wrap(&format!("{}{SQUARE}{}", "<g>".repeat(n), "</g>".repeat(n)));
    accepted(&deep(MAX_DEPTH - 2));
    assert!(refused(&deep(MAX_DEPTH - 1)).contains("nest"));
    assert!(refused(&deep(1000)).contains("nest"));
    let run = |n: usize, unit: &str| wrap(&format!(r#"<path d="M2 2H14V14{}Z"/>"#, unit.repeat(n)));
    accepted(&run(MAX_RUN - 1, "Z"));
    assert!(refused(&run(MAX_RUN, "Z")).contains("in a row"));
    assert!(refused(&run(3000, "A1e9 1e9 0 1 1 1 1")).contains("in a row"));
    let implicit = wrap(&format!(r#"<path d="M2 2H14V14A1 1 0 0 0 1 1{}Z"/>"#, " 1 1 0 0 0 1 1".repeat(3000)));
    assert!(refused(&implicit).contains("in a row"), "implicit arcs");
    accepted(&run(500, "L3 3Z"));
    assert!(refused(&run(13_000, "ZM0 0")).contains("in a row"));
    assert!(refused(&run(MAX_RUN, "M1 1")).contains("in a row"));
    accepted(&run(2000, "ZM2 2L3 3"));
}

#[test]
fn a_file_with_attributes_a_mark_may_not_have_is_refused() {
    // Inline CSS filter effects and filter chains stay refused; only internal url(#id) works.
    for effect in ["blur(2)", "drop-shadow(1 1 1 #000)", "invert(1)", "hue-rotate(90deg)", "url(#a) url(#b)"] {
        let why = refused(&wrap(&format!(r##"<path d="M2 2H14V14H2Z" filter="{effect}"/>"##)));
        assert!(why.contains("filter="), "{effect}: {why}");
    }
    let blur_chain = format!(r#"<path d="M2 2H14V14H2Z" filter="{}"/>"#, "blur(9) ".repeat(7000));
    assert!(refused(&wrap(&blur_chain)).contains("filter="));
    for style in ["fill:#f00", "filter:blur(2)", "mix-blend-mode:multiply", "fill:u\\72l(http://x/#a)"] {
        let why = refused(&wrap(&format!(r##"<path d="M2 2H14V14H2Z" style="{style}"/>"##)));
        assert!(why.contains("style="), "{style}: {why}");
    }
    assert!(refused(&wrap(r#"<path class="a" d="M0 0H9V9Z"/>"#)).contains("class="));
    assert!(refused(&wrap(r#"<path d="M0 0H9V9Z" onclick="x()"/>"#)).contains("onclick="));
    let dashes = r##"<path d="M0 8L16 8" stroke="#000" stroke-dasharray=".01"/>"##;
    assert!(refused(&wrap(dashes)).contains("stroke-dasharray="));
    accepted(&wrap(r#"<g xml:space="preserve"><path d="M0 0H9V9Z"/></g>"#));
    assert!(refused(&wrap(r#"<path d="M0 0H9V9Z" xml:lang="en"/>"#)).contains("lang="));
    let other = r#"<linearGradient xmlns:q="urn:q" id="a" q:href="data:image/svg+xml,AAA"/>"#;
    assert!(refused(&wrap(&format!("{other}{SQUARE}"))).contains("href="));
}

#[test]
fn bounded_masks_and_filters_are_accepted_and_excessive_ones_are_refused() {
    // Valid bounded drop-shadow filter and alpha mask.
    let drop_shadow = r##"<defs><filter id="s" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="0" dy="1" stdDeviation="1" flood-color="#000" flood-opacity="0.5"/></filter></defs><g filter="url(#s)"><rect x="2" y="2" width="12" height="12" fill="#3186FF"/></g>"##;
    accepted(&wrap(drop_shadow));
    let masked = r##"<defs><mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="16" height="16"><rect x="2" y="2" width="12" height="12" fill="#fff"/></mask></defs><g mask="url(#m)"><rect x="0" y="0" width="16" height="16" fill="#3186FF"/></g>"##;
    accepted(&wrap(masked));
    // Nested mask refused.
    let nested_mask = r##"<defs><mask id="a"><rect x="0" y="0" width="16" height="16" fill="#fff"/></mask><mask id="b" mask="url(#a)"><rect x="0" y="0" width="16" height="16" fill="#fff"/></mask></defs><rect x="0" y="0" width="16" height="16" fill="#f00" mask="url(#b)"/>"##;
    assert!(refused(&wrap(nested_mask)).contains("masked"));
    // Huge blur stdDeviation refused.
    let huge_blur = r##"<defs><filter id="b"><feGaussianBlur stdDeviation="500"/></filter></defs><g filter="url(#b)"><rect x="2" y="2" width="12" height="12" fill="#f00"/></g>"##;
    assert!(refused(&wrap(huge_blur)).contains("blur"));
    // Too many filtered elements refused.
    let many_filtered = format!(
        r##"<defs><filter id="b"><feGaussianBlur stdDeviation="1"/></filter></defs>{}"##,
        r##"<rect x="2" y="2" width="12" height="12" fill="#f00" filter="url(#b)"/>"##.repeat(MAX_FILTERED + 1)
    );
    assert!(refused(&wrap(&many_filtered)).contains("filtered"));
    // Too many primitives in one filter refused.
    let many_prims = format!(
        r##"<defs><filter id="b">{}</filter></defs><rect x="2" y="2" width="12" height="12" fill="#f00" filter="url(#b)"/>"##,
        r#"<feOffset dx="0" dy="0"/>"#.repeat(MAX_FILTER_PRIMITIVES + 1)
    );
    assert!(refused(&wrap(&many_prims)).contains("primitives"));
}

#[test]
fn a_file_referring_outside_itself_is_refused() {
    let gradient = |href: &str| {
        with(&format!("<linearGradient id=\"b\" {href}><stop offset=\"0\" stop-color=\"#fff\"/></linearGradient>"))
    };
    assert!(refused(&gradient("href=\"https://example.com/g.svg#a\"")).contains("outside itself"));
    let xlink = with(
        "<g xmlns:xlink=\"http://www.w3.org/1999/xlink\"><linearGradient id=\"b\" xlink:href=\"file:///etc/x.svg#a\"/></g>",
    );
    assert!(refused(&xlink).contains("outside itself"));
    let url = "<path d=\"M0 0H9V9Z\" fill=\"url(https://example.com/a.svg#p)\"/>";
    assert!(refused(&with(url)).contains("outside itself"));
    assert!(refused(&wrap(r#"<path d="M0 0H9V9Z" fill="&#117;rl(http://x/#a)"/>"#)).contains("outside itself"));
    assert!(refused(&with("<path d=\"M0 0H9V9Z\" clip-path=\" URL( 'x.svg#p')\"/>")).contains("outside itself"));
    let mut sheet = b"<?xml-stylesheet href=\"https://example.com/a.css\"?>".to_vec();
    sheet.extend_from_slice(YORI);
    assert!(refused(&sheet).contains("processing instruction"));
    accepted(&gradient("href=\"#b2\""));
    accepted(&with("<path d=\"M0 0H9V9Z\" fill=\"url(#b)\"/>"));
}

#[test]
fn a_doctype_line_is_tolerated_but_a_dtd_declaring_anything_is_refused() {
    let square = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M0 0H9V9Z"/></svg>"#;
    let doctype = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \
         \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">\n{square}"
    );
    accepted(doctype.as_bytes());
    let entity = format!("<!DOCTYPE svg [<!ENTITY a \"M0 0H9V9Z\">]>{}", square.replace("M0 0H9V9Z", "&a;"));
    assert!(refused(entity.as_bytes()).contains("entity"));
    let subset = format!("<!DOCTYPE svg [<!ATTLIST svg x CDATA \"1\">]>{square}");
    assert!(refused(subset.as_bytes()).contains("internal subset"));
    accepted(&wrap(&format!("<title>&amp;&lt;</title>{SQUARE}")));
}

#[test]
fn a_file_drawing_far_outside_its_box_or_nothing_is_refused() {
    for (case, inner) in [
        ("huge arc", r#"<path d="M0 0A1e9 1e9 0 1 1 1 1"/>"#),
        ("huge transform", r##"<g transform="scale(1e10)"><path d="M0 0H1V1Z" stroke="#000"/></g>"##),
        ("huge fill", r#"<path d="M0 0H1e30V1e30Z"/>"#),
    ] {
        assert!(refused(&wrap(inner)).contains("far outside"), "{case}");
    }
    accepted(&wrap(r#"<path d="M-100 -100H100V100H-100Z"/>"#));
    for (case, bytes) in [("nothing filled", wrap(r#"<path d="M0 0H9V9Z" fill="none"/>"#)), ("empty", wrap(""))] {
        let why = Icon::parse("x.svg", &bytes).err().unwrap_or_else(|| panic!("{case}: accepted"));
        assert!(why.contains("draws nothing") || why.contains("no size"), "{case}: {why}");
    }
}

#[test]
fn a_style_sheet_in_any_namespace_and_dashed_strokes_are_refused() {
    let foreign = r#"<metadata><x:style xmlns:x="urn:x">path{stroke:#000;stroke-dasharray:0.0001;fill:none}</x:style></metadata>"#;
    let path = r#"<path d="M0 0L16 16L0 16L16 0L0 0L16 16"/>"#;
    assert!(refused(&wrap(&format!("{foreign}{path}"))).contains("<style>"));
    let tree = usvg::Tree::from_str(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><style>path{stroke-dasharray:1}</style><path d="M0 8H16" stroke="#000"/></svg>"##,
        &usvg::Options::default(),
    )
    .unwrap();
    assert_eq!(svg::check_tree(&tree).unwrap_err(), "it has a dashed stroke");
}

#[test]
fn clip_paths_clipped_or_too_many_are_refused() {
    let clip = |id: &str, more: &str| format!(r#"<clipPath id="{id}"{more}><path d="M0 0h16v16z"/></clipPath>"#);
    let inner = r##"<clipPath id="c"><path d="M0 0h16v16z" clip-path="url(#d)"/></clipPath>"##;
    let file = wrap(&format!(r##"{}{inner}<path d="M0 0H9V9Z" clip-path="url(#c)"/>"##, clip("d", "")));
    assert!(refused(&file).contains("clipped itself"));
    let clipped = |n: usize| {
        wrap(&format!("{}{}", clip("c", ""), r##"<path d="M2 2H14V14H2Z" clip-path="url(#c)"/>"##.repeat(n)))
    };
    accepted(&clipped(MAX_CLIPPED));
    assert!(refused(&clipped(MAX_CLIPPED + 1)).contains("clipped"));
}

#[test]
fn png_marks_decode_scale_centre_and_dull_within_bounds() {
    // 4×4 RGBA: left half opaque red, right half transparent black (must not bleed dark halo).
    let mut pixels = Vec::new();
    for _y in 0..4 {
        for x in 0..4 {
            if x < 2 {
                pixels.extend_from_slice(&[240, 40, 20, 255]);
            } else {
                pixels.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    let bytes = encode_png(4, 4, ::png::ColorType::Rgba, &pixels);
    let icon = Icon::parse("test.png", &bytes).unwrap();
    // Downscale to 2×2: left column solid red, right column transparent.
    let img = icon.rasterise(2, 2, false).unwrap();
    assert_eq!(at(&img, 2, 0, 0), [240, 40, 20, 255]);
    assert_eq!(at(&img, 2, 1, 0), [0, 0, 0, 0]);
    // Premultiplied anti-aliasing on a 1×1 mix: RGB stays pure red (240, 40, 20), alpha ~128.
    let avg = icon.rasterise(1, 1, false).unwrap();
    assert_eq!(&avg[..3], &[240, 40, 20]);
    assert!((avg[3] as i32 - 128).abs() <= 1, "{avg:?}");
    // Centred in a wide 8×4 box: clear on sides, red in left half of middle 4×4.
    let wide = icon.rasterise(8, 4, false).unwrap();
    assert_eq!(at(&wide, 8, 0, 2)[3], 0);
    assert_eq!(at(&wide, 8, 2, 2), [240, 40, 20, 255]);
    assert_eq!(at(&wide, 8, 7, 2)[3], 0);
    // Dulled matches catalog::dull pixel for pixel.
    let dulled = icon.rasterise(2, 2, true).unwrap();
    let d = super::super::catalog::dull(super::super::theme::Rgba { r: 240, g: 40, b: 20, a: 255 });
    assert_eq!(at(&dulled, 2, 0, 0), [d.r, d.g, d.b, d.a]);
    // RGB and grayscale PNGs decode too.
    let rgb = encode_png(2, 2, ::png::ColorType::Rgb, &[10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30]);
    let icon_rgb = Icon::parse("rgb.png", &rgb).unwrap();
    assert_eq!(at(&icon_rgb.rasterise(2, 2, false).unwrap(), 2, 0, 0), [10, 20, 30, 255]);
    let gray = encode_png(2, 2, ::png::ColorType::Grayscale, &[200, 200, 200, 200]);
    let icon_gray = Icon::parse("gray.png", &gray).unwrap();
    assert_eq!(at(&icon_gray.rasterise(2, 2, false).unwrap(), 2, 0, 0), [200, 200, 200, 255]);
    // Refusals: empty/transparent, bad signature, oversized file, unsupported extension.
    let clear = encode_png(2, 2, ::png::ColorType::Rgba, &[0; 16]);
    assert!(Icon::parse("c.png", &clear).unwrap_err().contains("draws nothing"));
    assert!(Icon::parse("bad.png", b"not a png").unwrap_err().contains("not a PNG"));
    assert!(Icon::parse("big.png", &vec![0u8; MAX_PNG_BYTES + 1]).unwrap_err().contains("256 KiB"));
    assert!(Icon::parse("bad.jpg", b"abc").unwrap_err().contains("not an SVG or PNG"));
}
