//! A stranger's layout in a real window.
use crate::prelude::*;

/// S-251: a stranger's picture is refused with a notice and the window still works.
// Alice copies a layout with a truncated picture. The picture is named in
// the footer. Alice splits the terminal and returns to Yori's own layout.
#[scenario(id = "S-251", tags = ["app"])]
async fn a_strangers_picture_is_refused_with_a_notice_and_the_window_still_works(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    tries_layout(&alice).await?;
    alice.does("pane.split-right", &[]).await?;
    alice.sees_panes(2).await?;
    alice.does("layout.reset", &[]).await?;
    alice.sees_that("sees the notice clear", |s| s["footer"].is_null()).await?;
    Ok(())
}

async fn tries_layout(alice: &Person) -> Result<()> {
    alice.copies_layout_picture(b"\x89PNG\r\n\x1a\n").await?;
    alice
        .saves_layout(
            "hills",
            r##"{"format":1,"root":{"type":"panes","look":{"background":["#123456",{"image":"sky.png"}]}}}"##,
        )
        .await?;
    alice.does("layout.switch", &["hills"]).await?;
    alice
        .sees_that("sees which file could not be read", |s| {
            s["footer"].as_str().is_some_and(|line| line.contains("sky.png"))
        })
        .await
}

/// S-252: every look field and back to the original frame.
#[scenario(id = "S-252", tags = ["app"])]
async fn every_look_field_and_back(w: &mut World) -> Result<()> {
    let alice = super::layouts::in_one_window(w).await?;
    let layout = include_str!("../../app/src/model/layouts/tests/every-look.json");
    let before = original_frame(&alice, layout).await?;
    let image = frame_in(&alice, "hills").await?;
    check_window(&alice).await?;
    check_controls(&alice).await?;
    check_edges(&image)?;
    check_picture(&alice, layout, &image).await?;
    check_reset(&alice, &before).await
}

async fn original_frame(alice: &Person, layout: &str) -> Result<Vec<u8>> {
    alice.sees_panes(1).await?;
    copy_hills_assets(alice).await?;
    alice.saves_layout("hills", layout).await?;
    alice.terminal_rows().await?;
    alice.layout_frame().await
}

async fn check_controls(alice: &Person) -> Result<()> {
    alice.sees_buttons_in_a_row(&["Close window", "Minimize window", "Maximize or restore window"]).await?;
    alice.sees_buttons_in_a_row(&["Settings", "Add a machine"]).await?;
    alice.sees_no_button_like("Split browser").await
}

async fn check_window(alice: &Person) -> Result<()> {
    alice
        .sees_that("sees a frameless window with blur or its solid fallback", |s| {
            let window = &s["window"];
            window["requested"]["behind"] == "blur"
                && window["granted"]["title-bar"] == "hidden"
                && matches!(window["granted"]["behind"].as_str(), Some("blur" | "solid"))
        })
        .await
}

pub(super) async fn copy_hills_assets(person: &Person) -> Result<()> {
    person.copies_layout_picture(&sky()?).await?;
    person.copies_layout_fonts("hills").await
}

async fn frame_in(alice: &Person, name: &str) -> Result<image::RgbImage> {
    super::layouts::pick(alice, name).await?;
    Ok(image::load_from_memory(&alice.layout_frame().await?)?.into_rgb8())
}

async fn check_picture(alice: &Person, layout: &str, image: &image::RgbImage) -> Result<()> {
    let mut plain: serde_json::Value = serde_json::from_str(layout)?;
    alice.copies_layout_fonts("plain").await?;
    let panes = &mut plain["root"]["children"][1]["look"];
    panes.as_object_mut().unwrap().remove("background");
    alice.saves_layout("plain", &plain.to_string()).await?;
    let without = frame_in(alice, "plain").await?;
    anyhow::ensure!(image.dimensions() == without.dimensions(), "window moved");
    let changed = image.pixels().zip(without.pixels()).filter(|(a, b)| a != b).count();
    anyhow::ensure!(changed > image.len() / 12, "the picture changed only {changed} pixels through the frosted pane");
    Ok(())
}

async fn check_reset(alice: &Person, before: &[u8]) -> Result<()> {
    alice.does("layout.reset", &[]).await?;
    alice.sees_window_layout("yori").await?;
    alice.terminal_rows().await?;
    let reset = alice.layout_frame().await?;
    anyhow::ensure!(before == reset, "the reset frame differs");
    Ok(())
}

// A small raster keeps this check independent of the SVG rasterisation limit.
fn sky() -> Result<Vec<u8>> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(100, 100, image::Rgb([0x9a, 0xbc, 0xee]))
        .write_to(&mut bytes, image::ImageFormat::Png)?;
    Ok(bytes.into_inner())
}

fn check_edges(image: &image::RgbImage) -> Result<()> {
    let (w, h) = image.dimensions();
    let colors = [(6, 6), (w - 7, 6), (6, h - 7), (w - 7, h - 7)].map(|at| image[at].0);
    anyhow::ensure!(colors.iter().all(|&[r, g, b]| b > g && b > r && b >= 60), "expected blue corners, got {colors:?}");
    anyhow::ensure!(colors[0] != colors[1] && colors[0] != colors[2], "missing gradient variation {colors:?}");
    // The focused border inherits its name, resolved under the nearer light theme.
    for border in [[0x99, 0x88, 0xaa], [0xd7, 0xf2, 0x5a]] {
        let count = image.pixels().filter(|p| p.0 == border).count();
        anyhow::ensure!(count > w as usize, "missing border {border:?}, {count} pixels");
    }
    Ok(())
}
