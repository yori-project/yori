//! Pictures, SVGs and Markdown shown as what they are in a viewer.

use super::sidebar_files::BuildsFiles;
use crate::prelude::*;
use image::ImageFormat;
use serde_json::{Value, json};

/// The pictures' size.
const SIZE: (u32, u32) = (48, 32);

/// A picture, half of it see-through where `format` can say so.
pub(super) fn picture(format: ImageFormat) -> Result<Vec<u8>> {
    let half_clear = image::RgbaImage::from_fn(SIZE.0, SIZE.1, |x, _| {
        image::Rgba([200, 40, 40, if x < SIZE.0 / 2 { 0 } else { 255 }])
    });
    let mut picture = image::DynamicImage::from(half_clear);
    if format == ImageFormat::Jpeg {
        picture = picture.into_rgb8().into();
    }
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut bytes, format)?;
    Ok(bytes.into_inner())
}

/// S-236: a picture of each format opens as one, zooms and moves, and one torn or cut says why it isn't shown.
#[scenario(id = "S-236", tags = ["app", "network"])]
async fn a_picture_opens_as_a_picture(w: &mut World) -> Result<()> {
    let old = w.machine("old").running(&release_before_usage_ids().await?).await?;
    let story = BuildsFiles::shown(w, &[]).await?;
    let (alice, bob, build) = (&story.alice, &story.bob, &story.build);
    let formats = [
        ("PNG", "p.png", ImageFormat::Png),
        ("JPEG", "p.jpg", ImageFormat::Jpeg),
        ("WebP", "p.webp", ImageFormat::WebP),
        ("GIF", "p.gif", ImageFormat::Gif),
        ("BMP", "p.bmp", ImageFormat::Bmp),
        ("ICO", "p.ico", ImageFormat::Ico),
    ];
    for (label, file, format) in formats {
        bob.writes_file(build, file, &picture(format)?).await?;
        alice.opens_file(build, file).await?;
        alice
            .sees_that(&format!("sees the {label} picture and its size"), move |s| {
                let i = &s["viewer"]["image"];
                shows_a_picture(s) && i["format"] == label && i["zoom"] == "fit"
            })
            .await?;
    }
    zooms_and_moves(alice).await?;

    // One that ends early; one past 8 MiB, whole; and one an older daemon,
    // which reads no further, cuts.
    let whole = picture(ImageFormat::Png)?;
    bob.writes_file(build, "torn.png", &whole[..whole.len() / 2]).await?;
    alice.opens_file(build, "torn.png").await?;
    alice.sees_that("is told torn.png can't be decoded", |s| image_error(s, "couldn't decode image")).await?;
    story.on_build(&format!("cp p.png big.png && {GROWS}")).await?;
    alice.opens_file(build, "big.png").await?;
    alice.sees_that("sees big.png whole", |s| s["viewer"]["name"] == "big.png" && shows_a_picture(s)).await?;
    let lee = w.person("lee").owner_on(&old).await?;
    lee.writes_file(&old, "big.png", &whole).await?;
    let grown = lee.runs(&old, &["/bin/sh", "-c", GROWS]).await?;
    lee.sees_it_exit_with(&grown, 0).await?;
    w.pairs(&story.laptop, &old).await?;
    alice.sees_machine(&old, MachineState::Direct).await?;
    alice.opens_file(&old, "big.png").await?;
    alice.sees_that("is told old cut big.png", |s| image_error(s, "image cut at 8 MB by older daemon")).await
}

/// Makes big.png over 9 MiB: a PNG's reader stops where the picture ends.
const GROWS: &str = "dd if=/dev/zero bs=1048576 count=9 >> big.png 2>/dev/null";

fn shows_a_picture(s: &Value) -> bool {
    let i = &s["viewer"]["image"];
    i["error"].is_null() && i["width"] == SIZE.0 && i["height"] == SIZE.1
}

fn image_error(s: &Value, why: &str) -> bool {
    s["viewer"]["image"]["error"].as_str().is_some_and(|e| e.contains(why))
}

/// The bar's buttons zoom the picture; between Fit and 100% is one of them.
async fn zooms_and_moves(alice: &Person) -> Result<()> {
    alice.clicks("Toggle fit / 100%").await?;
    alice.sees_that("sees it at 100%", |s| s["viewer"]["image"]["zoom"] == json!(1.0)).await?;
    alice.clicks("Zoom in").await?;
    alice.sees_that("sees it larger", |s| s["viewer"]["image"]["zoom"].as_f64().is_some_and(|z| z > 1.0)).await?;
    alice.clicks("Zoom out").await?;
    alice.sees_that("sees it at 100% again", |s| s["viewer"]["image"]["zoom"] == json!(1.0)).await?;
    alice.clicks("Toggle fit / 100%").await?;
    alice.sees_that("sees it fitted again", |s| s["viewer"]["image"]["zoom"] == "fit").await
}

/// S-237: an SVG is drawn, edited as source and drawn with the edit, and one too heavy shows its source.
#[scenario(id = "S-237", tags = ["app", "network"])]
async fn an_svg_is_drawn_and_edited(w: &mut World) -> Result<()> {
    let mark = br#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" fill="teal"/><text x="8" y="24">Hi</text></svg>
"#;
    let many =
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"9\" height=\"9\">{}</svg>\n", "<g/>".repeat(60_000));
    let story = BuildsFiles::shown(w, &[("mark.svg", mark), ("many.svg", many.as_bytes())]).await?;
    let alice = &story.alice;
    alice.opens_file(&story.build, "mark.svg").await?;
    alice.sees_that("sees it drawn at its size", |s| drawn(s, 80)).await?;
    alice.clicks("Source").await?;
    alice
        .sees_that("sees its source, editable", |s| {
            s["viewer"]["mode"] == "source" && s["viewer"]["read_only"] == false
        })
        .await?;
    // Not saved, and drawn all the same.
    alice.presses("ctrl-a").await?;
    alice
        .commits_text("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"64\" height=\"40\"><circle r=\"9\"/></svg>")
        .await?;
    alice.clicks("Preview").await?;
    alice.sees_that("sees her unsaved edit drawn", |s| drawn(s, 64) && s["viewer"]["dirty"] == true).await?;

    alice.opens_file(&story.build, "many.svg").await?;
    alice
        .sees_that("sees the source of one too much to draw, and why", |s| {
            s["viewer"]["mode"] == "source" && s["viewer"]["state"] == "shown" && image_error(s, "")
        })
        .await
}

/// The SVG shown is drawn, `width` wide.
fn drawn(s: &Value, width: u32) -> bool {
    let v = &s["viewer"];
    v["mode"] == "preview" && v["image"]["width"] == width && v["image"]["texture"].is_string()
}

const GUIDE: &str = "# Guide\n\nRead [the notes](notes.md) or [the site](https://example.com/).\n\n\
    - one\n- two\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n```rust\nfn main() {}\n```\n\n\
    ![a picture](https://example.com/p.png)\n";

/// S-238: Markdown is shown formatted, its links open files, and its source is edited.
#[scenario(id = "S-238", tags = ["app", "network"])]
async fn markdown_is_shown_formatted_and_edited(w: &mut World) -> Result<()> {
    let story = BuildsFiles::shown(w, &[("doc/guide.md", GUIDE.as_bytes()), ("doc/notes.md", b"# Notes\n")]).await?;
    let alice = &story.alice;
    alice.opens_file(&story.build, "doc/guide.md").await?;
    alice
        .sees_that("sees its headings, lists, tables and code", |s| {
            let blocks = &s["viewer"]["markdown"]["blocks"];
            s["viewer"]["mode"] == "preview"
                && ["heading", "paragraph", "list", "table", "code"]
                    .iter()
                    .all(|kind| blocks.as_array().is_some_and(|b| b.iter().any(|b| b == kind)))
        })
        .await?;
    // A web page goes to the browser; a file beside it opens in Yori.
    alice.clicks("https://example.com/").await?;
    alice.sees_links_opened(1, Some("https://example.com/")).await?;
    alice.clicks("notes.md").await?;
    alice.sees_that("sees notes.md in Yori", |s| says(s, "Notes") && s["viewer"]["name"] == "notes.md").await?;
    alice.sees_links_opened(1, Some("https://example.com/")).await?;

    alice.clicks("Source").await?;
    alice.sees_that("sees its source, editable", |s| s["viewer"]["mode"] == "source").await?;
    alice.presses("ctrl-a").await?;
    alice.commits_text("# Changed").await?;
    alice.clicks("Preview").await?;
    alice.sees_that("sees her unsaved heading", |s| says(s, "Changed") && s["viewer"]["dirty"] == true).await
}

/// The preview shown has a text of exactly `text`.
fn says(s: &Value, text: &str) -> bool {
    s["viewer"]["markdown"]["texts"].as_array().is_some_and(|t| t.iter().any(|t| t == text))
}
