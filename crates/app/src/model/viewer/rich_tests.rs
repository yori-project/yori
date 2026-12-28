//! Unit tests for rich file viewer decoding: raster images (PNG/JPEG/WebP/GIF/
//! BMP/ICO + limits/spoofing/corrupt), bounded offline SVG preview + source
//! toggle, and CommonMark + GFM Markdown preview.

use super::image::{ImageFormat, decode_image, sniff_format};
use super::markdown::{MdBlock, MdRun, parse_markdown};
use super::svg::{MAX_SVG_BYTES, RasterSide, SvgFonts, render_svg};
use super::{Cursor as Caret, PreviewAsk, Viewer, ViewerMode, prepare};
use crate::model::machines::MachineId;
use image::{ImageBuffer, ImageEncoder, Rgba};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use yori_client::files::test_stamp;

fn sample_rgba(w: u32, h: u32, alpha: u8) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
    ImageBuffer::from_pixel(w, h, Rgba([10, 120, 220, alpha]))
}

fn encode_png(w: u32, h: u32, alpha: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let img = sample_rgba(w, h, alpha);
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgba8)
        .unwrap();
    out
}

fn encode_bmp(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let img = sample_rgba(w, h, 255);
    image::codecs::bmp::BmpEncoder::new(&mut out)
        .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgba8)
        .unwrap();
    out
}

fn encode_jpeg(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let img = image::ImageBuffer::from_pixel(w, h, image::Rgb([10u8, 120, 220]));
    image::codecs::jpeg::JpegEncoder::new(&mut out)
        .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

fn encode_gif_two_frames() -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = image::codecs::gif::GifEncoder::new(&mut out);
    enc.encode_frame(image::Frame::new(sample_rgba(4, 4, 255))).unwrap();
    enc.encode_frame(image::Frame::new(sample_rgba(4, 4, 255))).unwrap();
    drop(enc);
    out
}

#[test]
fn decodes_raster_formats_by_magic_bytes_and_converts_bgra() {
    let png = encode_png(6, 4, 128);
    let doc = decode_image(Path::new("no_ext"), &png, png.len() as u64, false).unwrap().unwrap();
    assert_eq!(doc.format, ImageFormat::Png);
    assert_eq!((doc.width, doc.height), (6, 4));
    assert!(doc.has_alpha);
    // RGBA [10, 120, 220, 128] -> BGRA [220, 120, 10, 128]
    assert_eq!(&doc.bgra[..4], &[220, 120, 10, 128]);

    let jpg = encode_jpeg(8, 5);
    let jdoc = decode_image(Path::new("photo.jpg"), &jpg, jpg.len() as u64, false).unwrap().unwrap();
    assert_eq!(jdoc.format, ImageFormat::Jpeg);
    assert_eq!((jdoc.width, jdoc.height), (8, 5));
    assert!(!jdoc.has_alpha);

    let bmp = encode_bmp(5, 3);
    let bdoc = decode_image(Path::new("a.bmp"), &bmp, bmp.len() as u64, false).unwrap().unwrap();
    assert_eq!(bdoc.format, ImageFormat::Bmp);
    assert_eq!((bdoc.width, bdoc.height), (5, 3));

    let gif = encode_gif_two_frames();
    let gdoc = decode_image(Path::new("anim.gif"), &gif, gif.len() as u64, false).unwrap().unwrap();
    assert_eq!(gdoc.format, ImageFormat::Gif);
    assert_eq!(gdoc.frames, 2);

    let mut ico = Vec::new();
    let img = sample_rgba(4, 4, 255);
    image::codecs::ico::IcoEncoder::new(&mut ico)
        .write_image(img.as_raw(), 4, 4, image::ExtendedColorType::Rgba8)
        .unwrap();
    let idoc = decode_image(Path::new("fav.ico"), &ico, ico.len() as u64, false).unwrap().unwrap();
    assert_eq!(idoc.format, ImageFormat::Ico);
    assert_eq!((idoc.width, idoc.height), (4, 4));

    let mut webp = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(Cursor::new(&mut webp))
        .write_image(img.as_raw(), 4, 4, image::ExtendedColorType::Rgba8)
        .unwrap();
    let wdoc = decode_image(Path::new("x.webp"), &webp, webp.len() as u64, false).unwrap().unwrap();
    assert_eq!(wdoc.format, ImageFormat::Webp);
}

#[test]
fn spoofed_corrupt_and_cut_images_handle_gracefully() {
    // Plain text named .png is NOT sniffed as an image.
    assert_eq!(sniff_format(Path::new("fake.png"), b"hello world\n"), None);
    let text_doc = prepare(Path::new("fake.png"), b"hello world\n", 12, false, &Default::default());
    assert!(!text_doc.binary);
    assert!(text_doc.image.is_none());

    // Corrupt PNG header returns a structured decode error.
    let bad = b"\x89PNG\r\n\x1a\ncorrupt_payload";
    let err = decode_image(Path::new("bad.png"), bad, bad.len() as u64, false).unwrap().unwrap_err();
    assert!(err.in_english().contains("couldn't decode image"), "{err:?}");

    // Truncated image from an older 8 MiB daemon returns image_cut message.
    let png = encode_png(4, 4, 255);
    let cut_err = decode_image(Path::new("big.png"), &png, 10_000_000, true).unwrap().unwrap_err();
    assert!(cut_err.in_english().contains("8 MB"), "{cut_err:?}");
}

#[test]
fn svg_renders_offline_with_text_toggles_and_enforces_size_bounds() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="red"/><text x="4" y="20">Hi</text></svg>"#;
    let preview = render_svg(svg, RasterSide::Longest(256), &SvgFonts::default()).unwrap();
    assert_eq!((preview.width, preview.height), (80, 40));
    assert_eq!(preview.bgra.len(), (preview.raster_w * preview.raster_h * 4) as usize);

    // Oversized SVG rejected cleanly.
    let huge = " ".repeat(MAX_SVG_BYTES + 1);
    assert!(render_svg(&huge, RasterSide::Natural, &SvgFonts::default()).is_err());

    // Viewer opens SVG in Preview mode and toggles to editable Source mode and back.
    let mut v = Viewer::new(MachineId::new("local"), "icon.svg".into(), None);
    let doc = prepare(Path::new("icon.svg"), svg.as_bytes(), svg.len() as u64, false, &Default::default());
    v.reads = 1;
    v.take_read(PathBuf::from("/icon.svg"), test_stamp(1), doc);
    assert_eq!(v.mode, ViewerMode::Preview);
    assert!(!v.is_editable(), "Preview mode is not editable until switched to Source");
    v.toggle_preview();
    assert_eq!(v.mode, ViewerMode::Source);
    assert!(v.is_editable());
}

#[test]
fn markdown_parses_gfm_blocks_highlights_code_and_updates_on_edit() {
    let src = "# Title\n\nSome **bold** `code` ~~old~~ [link](https://example.com) ![alt](https://img.example/x.png)\n\n- [x] done\n- [ ] todo\n\n```rust\nfn main() {}\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
    let md = parse_markdown(src).unwrap();
    assert!(matches!(md.blocks[0], MdBlock::Heading { level: 1, .. }));
    assert!(md.blocks.iter().any(|b| matches!(b, MdBlock::List { items, .. } if items.len() == 2 && items[0].checked == Some(true) && items[1].checked == Some(false))));
    assert!(
        md.blocks
            .iter()
            .any(|b| matches!(b, MdBlock::CodeBlock { lang: Some(l), spans, .. } if l == "rust" && !spans.is_empty()))
    );
    assert!(
        md.blocks
            .iter()
            .any(|b| matches!(b, MdBlock::Table { headers, rows } if headers.len() == 2 && rows.len() == 1))
    );
    // Image becomes alt-text badge with zero network fetch.
    let MdBlock::Paragraph(runs) = &md.blocks[1] else { panic!("expected paragraph") };
    assert!(runs.iter().any(|r| r.image_badge && r.text.contains("alt")));

    let mut v = Viewer::new(MachineId::new("local"), "README.md".into(), None);
    let doc = prepare(Path::new("README.md"), src.as_bytes(), src.len() as u64, false, &Default::default());
    v.reads = 1;
    v.take_read(PathBuf::from("/README.md"), test_stamp(1), doc);
    assert_eq!(v.mode, ViewerMode::Preview);
    v.toggle_preview();
    assert_eq!(v.mode, ViewerMode::Source);
    v.edit(|e| e.insert_text("## Extra\n\n"));
    v.edit(|e| e.insert_text("more\n\n"));
    assert!(v.next_preview().is_none(), "nothing is parsed while its source is shown");
    assert!(matches!(v.markdown_doc().unwrap().blocks[0], MdBlock::Heading { level: 1, .. }));
    v.toggle_preview();
    let ask = v.next_preview().unwrap();
    assert!(v.next_preview().is_none(), "asked for once");
    make(&mut v, ask);
    assert!(matches!(v.markdown_doc().unwrap().blocks[0], MdBlock::Heading { level: 2, .. }));
}

fn make(v: &mut Viewer, ask: PreviewAsk) {
    v.take_preview(ask.version, ask.kind.render(&ask.source, ask.side, &SvgFonts::default()));
}

fn opened(name: &str, text: &str) -> Viewer {
    let mut v = Viewer::new(MachineId::new("local"), name.into(), None);
    read(&mut v, name, text, 1);
    v
}

fn read(v: &mut Viewer, name: &str, text: &str, stamp: u8) {
    let doc = prepare(Path::new(name), text.as_bytes(), text.len() as u64, false, &SvgFonts::default());
    v.take_read(Path::new("/").join(name), test_stamp(stamp.into()), doc);
}

#[test]
fn a_preview_of_an_older_text_isnt_shown() {
    let mut v = opened("README.md", "# One\n");
    v.toggle_preview();
    v.edit(|e| e.insert_text("text\n\n"));
    v.toggle_preview();
    let late = v.next_preview().unwrap();
    v.toggle_preview();
    v.edit(|e| e.insert_text("---\n\n"));
    v.toggle_preview();
    make(&mut v, late);
    assert!(matches!(v.markdown_doc().unwrap().blocks[0], MdBlock::Heading { .. }), "the late one is dropped");
    let ask = v.next_preview().unwrap();
    make(&mut v, ask);
    assert!(!matches!(v.markdown_doc().unwrap().blocks[0], MdBlock::Heading { .. }));
    assert!(v.next_preview().is_none());
}

/// A PNG's signature and header, of a picture `width` by `height` in one
/// grey bit a pixel, its pixels cut short.
fn grey_png_header(width: u32, height: u32) -> Vec<u8> {
    let mut chunk = b"IHDR".to_vec();
    chunk.extend(width.to_be_bytes());
    chunk.extend(height.to_be_bytes());
    chunk.extend([1, 0, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(13u32.to_be_bytes());
    out.extend(&chunk);
    out.extend(crc32(&chunk).to_be_bytes());
    out.extend(b"\0\0\0\x01IDAT\x78");
    out.extend(crc32(b"IDAT\x78").to_be_bytes());
    out
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |c, _| if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 })
    })
}

#[test]
fn an_image_is_refused_by_what_it_takes_drawn_before_a_pixel_is_decoded() {
    // 32 MB of grey bits, a gigabyte drawn.
    let bytes = grey_png_header(16_384, 16_384);
    let why = decode_image(Path::new("grey.png"), &bytes, 1, false).unwrap().unwrap_err().in_english();
    assert!(why.contains("dimensions out of bounds"), "{why}");
    // One within the bound gets as far as its missing pixels.
    let bytes = grey_png_header(64, 64);
    let why = decode_image(Path::new("grey.png"), &bytes, 1, false).unwrap().unwrap_err().in_english();
    assert!(!why.contains("dimensions"), "{why}");
}

#[test]
fn text_that_starts_with_bm_is_text() {
    let text = "BM25 ranks documents by the words they share with a query.\n";
    assert_eq!(sniff_format(Path::new("notes.txt"), text.as_bytes()), None);
    assert_eq!(opened("notes.txt", text).doc().unwrap().lines[0], text.trim_end());
    assert_eq!(sniff_format(Path::new("a"), &encode_bmp(5, 3)), Some(ImageFormat::Bmp));
    assert_eq!(sniff_format(Path::new("a"), b"BM"), None);
}

#[test]
fn markdown_nested_without_end_is_drawn_and_dropped_on_a_small_stack() {
    let quotes = format!("{}deep", "> ".repeat(100_000));
    let lists = (0..600).map(|n| format!("{}- deep\n", "  ".repeat(n))).collect::<String>();
    let nested = |source: String| {
        std::thread::Builder::new()
            .stack_size(256 << 10)
            .spawn(move || {
                let md = parse_markdown(&source).unwrap();
                (md.texts().iter().any(|t| t.contains("deep")), md.clone() == md)
            })
            .unwrap()
            .join()
            .unwrap()
    };
    assert_eq!(nested(quotes), (true, true));
    assert_eq!(nested(lists), (true, true));
}

fn runs_of(source: &str) -> Vec<MdRun> {
    match parse_markdown(source).unwrap().blocks.remove(0) {
        MdBlock::Paragraph(runs) => runs,
        other => panic!("{other:?}"),
    }
}

#[test]
fn markdown_keeps_nested_emphasis_linked_images_and_html() {
    let runs = runs_of("**a **b** c** d");
    let bold: String = runs.iter().filter(|r| r.style.bold).map(|r| r.text.as_str()).collect();
    assert_eq!(bold, "a b c", "{runs:?}");
    assert!(!runs.last().unwrap().style.bold);

    let runs = runs_of("[![build](https://img.example/b.svg)](https://ci.example)");
    assert_eq!((runs.len(), runs[0].image_badge), (1, true));
    assert_eq!((runs[0].text.as_str(), runs[0].link.as_deref()), ("[image: build]", Some("https://ci.example")));

    let md = parse_markdown("<div>\n  hello\n</div>\n\n<!-- not shown -->\n\nafter\n").unwrap();
    assert_eq!(md.texts(), ["<div>", "  hello", "</div>", "after"]);
}

#[test]
fn a_file_opened_at_a_line_shows_its_source_there() {
    let text = "# Title\n\none\n\ntwo\n";
    let at = yori_client::OpenFile { path: "README.md".into(), line: Some(5), ..Default::default() };
    let mut v = Viewer::new(MachineId::new("local"), "README.md".into(), None);
    v.rows = 2;
    v.request_location(&at, Caret::Move);
    read(&mut v, "README.md", text, 1);
    assert_eq!((v.mode, v.highlight_lines), (ViewerMode::Source, Some((4, 4))));
    // Open already, in its preview.
    let mut v = opened("README.md", text);
    assert_eq!(v.mode, ViewerMode::Preview);
    v.request_location(&at, Caret::Move);
    v.apply_location();
    assert_eq!((v.mode, v.highlight_lines), (ViewerMode::Source, Some((4, 4))));
}
