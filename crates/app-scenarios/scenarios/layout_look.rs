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
    alice.copies_picture_layout(b"\x89PNG\r\n\x1a\n").await?;
    alice
        .sees_that("sees the layout", |s| {
            s["window"]["layout"]["names"].as_array().is_some_and(|names| names.iter().any(|n| n == "hills"))
        })
        .await?;
    alice.does("layout.switch", &["hills"]).await?;
    alice
        .sees_that("sees which file could not be read", |s| {
            s["footer"].as_str().is_some_and(|line| line.contains("sky.png"))
        })
        .await
}
