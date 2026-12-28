//! Files a program names in a terminal, opened with the link key.

use crate::prelude::*;
use serde_json::json;
use yori_scenario::Terminal;

/// S-241: a path a program prints opens beside its terminal at its line, for an owner only.
// Alice drives `solo`, hers alone, and `api`, which Kai may only watch: the
// machine's files are its Owners', so what `api` prints opens nothing for him.
#[scenario(id = "S-241", tags = ["app", "network"])]
async fn a_path_in_a_terminal_opens_beside_it_at_its_line(w: &mut World) -> Result<()> {
    let (studio, laptop) = (w.machine("studio").await?, w.machine("laptop").await?);
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let solo = at_laptop.start(&studio, "solo", Program::Shell).await?;
    let api = at_laptop.start(&studio, "api", Program::Shell).await?;
    let invite = at_laptop.invites(&api, Role::Viewer).await?;
    w.person("kai").cli().on(&kai_box).joins_with(&invite, &api).await?;
    has_a_source_file(w, &studio).await?;

    let alice = w.person("alice").on(&laptop).sized(1280, 900).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&solo).await?;
    alice.drives(&solo).await?;
    prints_paths(&alice, &solo, &studio).await?;
    opens_what_is_printed(&alice, &solo).await?;

    let kai = w.person("kai").on(&kai_box).app().await?;
    kai.opens_app().await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    kai.opens_session(&api).await?;
    alice.opens_session(&api).await?;
    alice.drives(&api).await?;
    prints_paths(&alice, &api, &studio).await?;
    kai.sees(&api, "all-said").await?;
    kai.holds_the_link_key(true).await?;
    kai.clicks_on(&api, "src/main.rs:42:10").await?;
    kai.sees_message("only an owner of this machine can do that").await?;
    kai.sees_that("sees no tab for it", |s| s["viewers"].as_array().is_some_and(Vec::is_empty)).await?;
    kai.holds_the_link_key(false).await
}

/// `work/src/main.rs` on studio, sixty lines long.
async fn has_a_source_file(w: &mut World, studio: &Machine) -> Result<()> {
    let sam = w.person("sam").owner_on(studio).await?;
    let made = sam.runs(studio, &["mkdir", "-p", "work/src"]).await?;
    sam.sees_it_exit_with(&made, 0).await?;
    let lines: String = (1..=60).map(|n| format!("let line_{n} = {n};\n")).collect();
    sam.writes_file(studio, "work/src/main.rs", lines.as_bytes()).await.map(drop)
}

/// In `t`, in `work`: a path with a line and a column, the same file marked
/// with its address (OSC 8), and a path to nothing. The shell says where it
/// is (OSC 7), as many do at each prompt.
async fn prints_paths(alice: &Person, t: &Terminal, studio: &Machine) -> Result<()> {
    let here = "printf '\\033]7;file://%s\\007' \"$PWD\"";
    let marked =
        format!("\\033]8;;file://{}/work/src/main.rs\\033\\\\marked\\033]8;;\\033\\\\", studio.home().display());
    let lines = format!("error at src/main.rs:42:10\\nsee {marked}\\nin src/gone.rs:7\\nall-%s\\n");
    alice.types(t, &format!("cd ~/work; clear; {here}; printf '{lines}' said\r")).await?;
    alice.sees(t, "all-said").await
}

async fn opens_what_is_printed(alice: &Person, solo: &Terminal) -> Result<()> {
    alice.holds_the_link_key(true).await?;
    alice.clicks_on(solo, "src/main.rs:42:10").await?;
    alice
        .sees_that("sees main.rs beside the terminal at line 42, column 10", |s| {
            let v = &s["viewer"];
            v["name"] == "main.rs"
                && v["highlight_lines"] == json!([41, 41])
                && v["cursor"] == json!([41, 9])
                && v["host_pane"].is_string()
        })
        .await?;
    // The file's address leads to the same file, in the viewer it has.
    alice.clicks_on(solo, "marked").await?;
    alice.sees_links_opened(0, None).await?;
    alice.clicks_on(solo, "src/gone.rs").await?;
    alice.sees_message("no file at src/gone.rs").await?;
    alice.sees_that("sees no tab for it", |s| s["viewers"].as_array().is_some_and(|v| v.len() == 1)).await?;
    alice.holds_the_link_key(false).await
}
