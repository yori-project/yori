//! Entries dragged between the sidebar's folders, and files dragged into the
//! window from the OS.

use super::sidebar_files::{BuildsFiles, lists, viewer_of};
use crate::prelude::*;
use std::path::PathBuf;

/// S-239: a file and a folder dragged onto a folder of the sidebar move there, never over another or into themselves.
#[scenario(id = "S-239", tags = ["app", "network"])]
async fn a_row_dragged_onto_a_folder_moves_there(w: &mut World) -> Result<()> {
    let files: [(&str, &[u8]); 5] = [
        ("inbox/plan.md", b"# Plan\n"),
        ("inbox/same.txt", b"mine\n"),
        ("kept/same.txt", b"theirs\n"),
        ("outer/inner/deep.txt", b"d\n"),
        ("shelf/x.txt", b"x\n"),
    ];
    let story = BuildsFiles::shown(w, &files).await?;
    let alice = &story.alice;
    alice.opens_file(&story.build, "inbox/plan.md").await?;
    alice.clicks("Folder inbox on build").await?;
    moves(alice, "File plan.md on build", "Folder kept on build", "kept").await?;
    alice
        .sees_that("sees it gone from inbox and its tab follow it", |s| {
            !lists(s, "inbox/plan.md") && viewer_of(s, "kept/plan.md").is_some()
        })
        .await?;

    // A name that is taken: nothing is written over.
    alice.drags_the_row_over("File same.txt on build", "Folder kept on build").await?;
    alice.lets_go_over("Folder kept on build").await?;
    alice.sees_message("same.txt already exists").await?;
    story.bob.sees_file(&story.build, "kept/same.txt", b"theirs\n").await?;
    story.bob.sees_file(&story.build, "inbox/same.txt", b"mine\n").await?;

    // Never into what is inside it.
    alice.clicks("Folder outer on build").await?;
    alice.drags_the_row_over("Folder outer on build", "Folder inner on build").await?;
    alice.sees_the_drop_marked(None).await?;
    alice.lets_go_over("Folder inner on build").await?;
    alice.sees_message("outer can't be moved into itself").await?;

    // Onto the machine's row, its home; and a folder onto a pin.
    moves(alice, "Folder inner on build", "build", "").await?;
    alice.sees_that("sees inner in the home", |s| lists(s, "inner")).await?;
    move_onto_pin(&story).await?;
    story.on_build("test -f kept/plan.md && test -f inner/deep.txt && test -d shelf/outer").await
}

async fn move_onto_pin(story: &BuildsFiles) -> Result<()> {
    let alice = &story.alice;
    // Fold the trees just inspected so the source and the pin below the home listing fit together.
    alice.clicks("Folder inbox on build").await?;
    alice.clicks("Folder outer on build").await?;
    alice.pins(&story.build, "shelf").await?;
    let pin = "Pin shelf on build: show its files";
    let shelf = story.build.home().join("shelf").display().to_string();
    moves(alice, "Folder outer on build", pin, &shelf).await?;
    alice.sees_that("sees outer gone from the home", |s| !lists(s, "outer")).await
}

/// `row` dragged onto `onto`, whose folder is marked, and let go there.
async fn moves(alice: &Person, row: &str, onto: &str, folder: &str) -> Result<()> {
    alice.drags_the_row_over(row, onto).await?;
    alice.sees_the_drop_marked(Some(folder)).await?;
    alice.lets_go_over(onto).await
}

/// S-240: files dropped from the system open in the window, or go into the sidebar's folder, leaving what is there.
// The drops are given to the app as its window system would: no scenario
// can drag from another program.
#[scenario(id = "S-240", tags = ["app", "network"])]
async fn files_dropped_from_the_os_open_or_go_into_a_folder(w: &mut World) -> Result<()> {
    let story = BuildsFiles::shown(w, &[("in/taken.txt", b"build's\n")]).await?;
    let alice = &story.alice;
    let desktop = desktop(&story.laptop)?;
    let at = |name: &str| desktop.join(name);
    let (note, picture, taken, tree) = (at("note.txt"), at("dot.png"), at("taken.txt"), at("tree"));

    alice.drops_files_in_the_window(&[&note]).await?;
    alice
        .sees_that("sees note.txt open", |s| s["viewer"]["name"] == "note.txt" && s["viewer"]["state"] == "shown")
        .await?;
    alice.drops_files_in_the_window(&[&picture]).await?;
    alice.sees_that("sees the picture open", |s| s["viewer"]["image"]["format"] == "PNG").await?;

    // Four at once on a folder of another machine: one's name is taken.
    alice.holds_files_over("Folder in on build").await?;
    alice.sees_the_drop_marked(Some("in")).await?;
    alice.drops_files_on(&[&note, &taken, &picture, &tree], "Folder in on build").await?;
    alice.sees_message("Added 4 items").await?;
    alice.sees_message("taken.txt already exists").await?;
    alice.sees_the_drop_marked(None).await?;
    story.bob.sees_file(&story.build, "in/taken.txt", b"build's\n").await?;
    story.bob.sees_file(&story.build, "in/note.txt", b"from the desktop\n").await?;
    story.bob.sees_file(&story.build, "in/tree/leaf.txt", b"leaf\n").await?;
    let sent = std::fs::read(&picture)?;
    story.bob.sees_file(&story.build, "in/dot.png", &sent).await?;

    // And on this machine's own home.
    alice.drops_files_on(&[&note], "laptop").await?;
    alice.sees_message("Added 1 item").await?;
    let copied = std::fs::read(story.laptop.home().join("note.txt"))?;
    anyhow::ensure!(copied == b"from the desktop\n", "the laptop's copy of note.txt is {copied:?}");
    Ok(())
}

/// A folder of the laptop's with what Alice drags from.
fn desktop(laptop: &Machine) -> Result<PathBuf> {
    let desktop = laptop.home().join("desktop");
    std::fs::create_dir_all(desktop.join("tree"))?;
    std::fs::write(desktop.join("note.txt"), "from the desktop\n")?;
    std::fs::write(desktop.join("taken.txt"), "the laptop's\n")?;
    std::fs::write(desktop.join("tree/leaf.txt"), "leaf\n")?;
    std::fs::write(desktop.join("dot.png"), super::rich_viewer::picture(image::ImageFormat::Png)?)?;
    Ok(desktop)
}
