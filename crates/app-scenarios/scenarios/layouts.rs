//! Layout files in real windows and the way back from one.

use super::app::kai_edits_api;
use crate::prelude::*;
use anyhow::ensure;

const LISTS: &str = r#"{"format":1,"root":{"type":"column","children":[{"type":"agents"},{"type":"account"}]}}"#;
const BARE: &str = r#"{"format":1,"root":{"type":"panes"}}"#;
const WORK: &str = r#"{"format":1,"root":{"type":"row","children":[
    {"type":"machines","id":"list","size":220,"drag-edge":"right"},
    {"type":"column","children":[{"type":"tabs"},{"type":"panes"}]}
]}}"#;

pub(super) async fn in_one_window(w: &mut World) -> Result<Person> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.leaves_the_usage_setting(UsageSetting::Off).await?;
    alice.opens_app().await?;
    Ok(alice)
}

pub(super) async fn pick(alice: &Person, name: &str) -> Result<()> {
    alice.does("layout.switch", &[name]).await?;
    alice.sees_window_layout(name).await
}

/// S-242: picking agents leaves tabs alone and requests with nowhere to go start nothing.
#[scenario(id = "S-242", tags = ["app","cli","network"])]
async fn no_place_for_a_file_or_terminal(w: &mut World) -> Result<()> {
    let alice = super::layout_views::picking_agents_leaves_tabs_alone(w).await?;
    let before = alice.windows().await?;
    alice.saves_layout("lists", LISTS).await?;
    pick(&alice, "lists").await?;
    alice.presses("escape").await?;
    refuses_file_opens(&alice).await?;
    refuses_new_terminal(&alice).await?;
    alice.sees_windows(&before).await
}

async fn refuses_file_opens(alice: &Person) -> Result<()> {
    alice.is_refused_doing("file.open", &["laptop", "private.txt"], "nowhere to show a file").await?;
    alice.sees_button("Copy for agent").await?;
    alice.presses("escape").await?;
    alice.is_refused_doing("file.open", &["laptop", "private.txt", "--background"], "nowhere to show a file").await?;
    alice.presses("escape").await
}

async fn refuses_new_terminal(alice: &Person) -> Result<()> {
    alice.is_refused_doing("tab.new", &[], "nowhere to show a terminal").await?;
    alice
        .sees_that("sees which block is missing", |s| {
            let card = &s["window"]["layout"]["card"];
            card["layout"] == "lists" && card["sentence"].as_str().is_some_and(|t| t.contains("panes"))
        })
        .await
}

/// S-243: a window with only panes can still answer a join request while someone else drives.
#[scenario(id = "S-243", tags = ["app","cli","network"])]
async fn only_panes_and_a_join_request(w: &mut World) -> Result<()> {
    let (studio, api, alice, kai) = kai_edits_api(w).await?;
    alice.saves_layout("bare", BARE).await?;
    pick(&alice, "bare").await?;
    alice.presses("escape").await?;
    kai.clicks_on_the_pane(&api, "Ask to drive").await?;
    alice.sees_the_card(&api, "kai").await?;
    alice.presses("cmd-y").await?;
    kai.drives(&api).await?;
    alice.is_watching(&api).await?;
    alice
        .sees_that("sees only panes", |s| {
            s["blocks"].as_array().is_some_and(|blocks| blocks.len() == 1 && blocks[0]["id"] == "panes")
        })
        .await?;
    alice.does("session.share", &[]).await?;
    alice.sees_the_share_dialog("api").await?;
    alice.clicks("Make key code").await?;
    let line = alice.sees_a_key_code().await?;
    let desk = w.machine("desk").await?;
    let guest = w.person("bob").cli().on(&desk).joins_with_the_line(&line, &studio, &alice, &api).await?;
    guest.is_watching(&api).await?;
    alice.sees_window_layout("bare").await
}

/// S-244: a broken layout keeps the last good view, falls back on relaunch and can be mended and reset.
#[scenario(id = "S-244", tags = ["app"])]
async fn break_mend_and_reset_a_layout(w: &mut World) -> Result<()> {
    let alice = in_one_window(w).await?;
    alice.saves_layout("work", WORK).await?;
    pick(&alice, "work").await?;
    let before = alice.block_width("list").await?;
    alice.saves_layout("work", "{").await?;
    alice.sees_button("Copy for agent").await?;
    ensure!(alice.block_width("list").await? == before, "the last good layout moved");
    alice.quits_app().await?;
    alice.opens_app().await?;
    alice.sees_window_layout("yori").await?;
    alice.sees_button("Copy for agent").await?;
    alice.saves_layout("work", WORK).await?;
    alice.sees_window_layout("work").await?;
    alice.does("layout.duplicate", &["work"]).await?;
    alice.sees_button("Replace").await?;
    alice.presses("ctrl-alt-shift-escape").await?;
    alice.sees_window_layout("yori").await?;
    alice.sees_button("Replace").await?;
    alice.presses("escape").await?;

    pick(&alice, "work").await?;
    alice.does("tab.new-browser", &[]).await?;
    let browser = |s: &serde_json::Value| {
        s["tabs"].as_array().is_some_and(|tabs| tabs.iter().any(|t| t["shown"] == true && t["session"].is_null()))
    };
    alice.sees_that("sees the browser", browser).await?;
    alice.presses("ctrl-alt-shift-escape").await?;
    alice.sees_window_layout("yori").await?;
    alice.sees_that("still sees the browser", browser).await?;
    alice.presses("cmd-w").await?;

    pick(&alice, "work").await?;
    alice.does("block.hide", &["row"]).await?;
    alice.sees_that("sees no blocks", |s| s["blocks"].as_array().is_some_and(Vec::is_empty)).await?;
    alice.does("jump", &[]).await?;
    alice.types_in_jump("sw").await?;
    alice.presses("ctrl-alt-shift-escape").await?;
    alice.sees_window_layout("yori").await?;
    alice.sees_that("still has the search", |s| s["jump"]["query"] == "sw").await
}

/// S-245: two windows keep separate layouts and drags until the file changes.
#[scenario(id = "S-245", tags = ["app"])]
async fn each_window_keeps_its_own_drags(w: &mut World) -> Result<()> {
    let alice = in_one_window(w).await?;
    alice.saves_layout("work", WORK).await?;
    alice.saves_layout("home", WORK).await?;
    let first = alice.current_window().await?;
    pick(&alice, "work").await?;
    let original = alice.block_width("list").await?;
    let work = alice.widens_block("list", 40.0).await?;
    alice.does("window.new", &[]).await?;
    let second = alice.current_window().await?;
    ensure!(second != first, "no second window");
    alice.sees_window_layout("work").await?;
    pick(&alice, "home").await?;
    let home = alice.widens_block("list", 80.0).await?;
    ensure!(home != work, "the drags must differ");
    alice
        .sees_that("both tabs are running", |s| {
            s["tabs"].as_array().is_some_and(|tabs| tabs.len() == 2 && tabs.iter().all(|t| t["state"] == "running"))
        })
        .await?;
    alice.quits_app().await?;
    alice.opens_app().await?;
    for (window, name, width) in [(&first, "work", work), (&second, "home", home)] {
        alice.does("window.focus", &[window]).await?;
        alice.sees_window_layout(name).await?;
        ensure!(alice.block_width("list").await? == width, "{name} lost its drag");
    }
    alice.saves_layout("work", &WORK.replace("220", "240")).await?;
    alice.does("window.focus", &[&first]).await?;
    alice
        .sees_that("the edit wins in work", move |s| {
            s["blocks"].as_array().is_some_and(|blocks| {
                blocks.iter().any(|b| b["id"] == "list" && b["slot"]["width"].as_f64() == Some(original + 20.0))
            })
        })
        .await?;
    alice.does("window.focus", &[&second]).await?;
    ensure!(alice.block_width("list").await? == home, "home lost its drag");
    Ok(())
}

/// S-246: a watched terminal keeps printing through ten layout switches.
#[scenario(id = "S-246", tags = ["app","network"])]
async fn switch_while_a_watched_terminal_prints(w: &mut World) -> Result<()> {
    let (_, api, alice, kai) = kai_edits_api(w).await?;
    leave_only_watched_pane(&alice).await?;
    let initial = alice.sees_size_settle(&api, 0).await?;
    let watching = kai.watching_attachments(&api, initial.size).await?;
    ensure!(initial.attachments > 0 && watching > 0, "both people must be attached");
    alice.types(&api, "i=0; while :; do i=$((i+1)); echo count-$i-end; sleep 0.1; done\r").await?;
    watch_switches(&api, &alice, &kai, initial, watching).await?;
    alice.presses("ctrl-c").await?;
    kai.is_watching(&api).await?;
    super::layout_views::check_scrollback(w).await
}

async fn leave_only_watched_pane(alice: &Person) -> Result<()> {
    alice.saves_layout("bare", BARE).await?;
    // The resize counter covers every tab, including the local one opened at launch.
    alice.does("tab.previous", &[]).await?;
    alice.does("pane.close", &[]).await?;
    alice
        .sees_that("only the watched pane remains", |s| {
            s["panes"].as_array().is_some_and(|panes| panes.len() == 1 && panes[0]["focused"] == true)
        })
        .await
}

async fn watch_switches(
    api: &Terminal,
    alice: &Person,
    kai: &Person,
    initial: DrivingPane,
    watching: u64,
) -> Result<()> {
    let mut previous = [0, 0];
    for i in 0..=10 {
        if i > 0 {
            pick(alice, if i % 2 == 1 { "bare" } else { "yori" }).await?;
        }
        check_output(api, [alice, kai], &mut previous, i).await?;
        // Each switch changes dimensions. Wait for this frame, then
        // require exactly one resize and agreement at the watching end.
        let current = alice.sees_size_settle(api, initial.sent + i).await?;
        ensure!(current.identity == initial.identity, "the watched pane changed at switch {i}");
        let observed = kai.watching_attachments(api, current.size).await?;
        ensure!(current.attachments == initial.attachments && observed == watching, "reattached at switch {i}");
        ensure!(current.sent == initial.sent + i, "{} resizes in {i} switches", current.sent - initial.sent);
    }
    Ok(())
}

async fn check_output(api: &Terminal, people: [&Person; 2], previous: &mut [u64; 2], i: u64) -> Result<()> {
    for (person, last) in people.into_iter().zip(previous) {
        let lines = person.sees_counter(api, *last).await?;
        ensure!(
            lines.contains(&(*last + 1)) && lines.windows(2).all(|pair| pair[1] == pair[0] + 1),
            "interrupted output at switch {i} after {last}: {lines:?}"
        );
        *last = lines[lines.len() - 1];
    }
    Ok(())
}

/// S-253: pane sizes change a shared terminal once.
#[scenario(id="S-253",tags=["app","network"])]
async fn pane_sizes_change_a_shared_terminal_once(w: &mut World) -> Result<()> {
    let (_, api, alice, kai) = kai_edits_api(w).await?;
    let initial = bare_size(&alice, &api).await?;
    leave_only_watched_pane(&kai).await?;
    let watching = watcher_switch(&alice, &kai, &api, &initial).await?;
    let changed = switch_fonts(&alice, &kai, &api, &initial, watching).await?;
    let restored = remove_padding(&alice, &kai, &api, &initial).await?;
    let end = hide_sizing_copy(&alice, &api, &changed, &restored).await?;
    ensure!(end.identity == initial.identity && end.attachments == initial.attachments, "driver reattached");
    ensure!(kai.watching_attachments(&api, end.size).await? == watching, "watcher reattached");
    hand_over_during_load(&alice, &kai, &api).await
}

const PADDED: &str = r#"{"format":1,"root":{"type":"panes","look":{"sizes":{"pane.padding_x":70}}}}"#;

async fn bare_size(alice: &Person, api: &Terminal) -> Result<DrivingPane> {
    leave_only_watched_pane(alice).await?;
    let original = alice.sees_size_settle(api, 0).await?;
    pick(alice, "bare").await?;
    alice.sees_size_settle(api, original.sent + 1).await
}

async fn watcher_switch(alice: &Person, kai: &Person, api: &Terminal, initial: &DrivingPane) -> Result<u64> {
    let watching = kai.watching_attachments(api, initial.size).await?;
    kai.saves_layout("wide", PADDED).await?;
    pick(kai, "wide").await?;
    ensure!(kai.watching_attachments(api, initial.size).await? == watching, "watcher reattached");
    ensure!(alice.sees_size_settle(api, initial.sent).await?.sent == initial.sent, "watcher resized the driver");
    Ok(watching)
}

async fn switch_fonts(
    alice: &Person,
    kai: &Person,
    api: &Terminal,
    initial: &DrivingPane,
    watching: u64,
) -> Result<DrivingPane> {
    let (sent, heard) = kai.resize_counts().await?;
    let changed = driver_switch(alice, kai, api, initial, watching).await?;
    let after = kai.resize_counts().await?;
    ensure!(after == (sent, heard + 1), "expected one daemon size event, saw {after:?} after {sent}, {heard}");
    watcher_changes_font(kai, api, &changed, watching).await?;
    ensure!(kai.resize_counts().await? == after, "watcher sent a resize");
    Ok(changed)
}

async fn watcher_changes_font(kai: &Person, api: &Terminal, changed: &DrivingPane, watching: u64) -> Result<()> {
    kai.saves_layout("small", r#"{"format":1,"root":{"type":"panes","look":{"terminal-font":{"size":9}}}}"#).await?;
    pick(kai, "small").await?;
    kai.layout_frame().await?;
    ensure!(kai.watching_attachments(api, changed.size).await? == watching, "watcher reattached");
    Ok(())
}

async fn driver_switch(
    alice: &Person,
    kai: &Person,
    api: &Terminal,
    initial: &DrivingPane,
    watching: u64,
) -> Result<DrivingPane> {
    super::layout_look::copy_hills_assets(alice).await?;
    let picture = PADDED.replace(
        r#""sizes""#,
        r#""background":{"image":"sky.png","blur":0.1},"terminal-font":{"file":"regular.ttf","size":22},"sizes""#,
    );
    alice.saves_layout("hills", &picture).await?;
    delayed_switch(alice, initial.sent).await?;
    alice.layout_frame().await?;
    let changed = alice.sees_size_settle(api, initial.sent + 1).await?;
    ensure!(
        changed.sent == initial.sent + 1 && changed.size.0 < initial.size.0 && changed.size.1 < initial.size.1,
        "expected one resize to fewer columns and rows"
    );
    ensure!(kai.watching_attachments(api, changed.size).await? == watching, "watcher reattached");
    Ok(changed)
}

async fn remove_padding(alice: &Person, kai: &Person, api: &Terminal, initial: &DrivingPane) -> Result<DrivingPane> {
    alice.saves_layout("hills", BARE).await?;
    kai.watching_attachments(api, initial.size).await?;
    let restored = alice.sees_size_settle(api, initial.sent + 2).await?;
    ensure!(restored.size == initial.size && restored.sent == initial.sent + 2, "removing padding failed");
    Ok(restored)
}

async fn hide_sizing_copy(
    alice: &Person,
    api: &Terminal,
    changed: &DrivingPane,
    restored: &DrivingPane,
) -> Result<DrivingPane> {
    alice
        .saves_layout(
            "copies",
            r#"{"format":1,"root":{"type":"row","children":[
      {"type":"agents","size":180},{"type":"panes"},
      {"type":"terminal","id":"pin","size":260,"look":{"sizes":{"pane.padding_x":40}}}
    ]}}"#,
        )
        .await?;
    alice.types(api, "printf '\\033]7501;state=working:app=indexer\\033\\\\'\r").await?;
    pick(alice, "copies").await?;
    alice.sees_button("Agent indexer on studio").await?;
    alice.clicks("Agent indexer on studio").await?;
    alice.sees_that("the narrow copy sets the size", |s| super::layout_views::size_follows(s, "block")).await?;
    alice.does("block.hide", &["pin"]).await?;
    let end = alice.sees_size_settle(api, restored.sent + 3).await?;
    ensure!(end.sent == restored.sent + 3 && end.size.0 > changed.size.0 / 2, "hidden copy kept sizing");
    Ok(end)
}

async fn reader_blocked(person: &Person) -> Result<()> {
    person.sees_that("the font reader is blocked", |s| s["window"]["pictures"]["font_blocked"] == true).await
}

async fn hand_over_during_load(alice: &Person, kai: &Person, api: &Terminal) -> Result<()> {
    open_second_window(alice).await?;
    switch_while_blocked(alice).await?;
    alice.does("drive.hand-over", &["kai"]).await?;
    kai.sees_size_settle(api, 0).await?;
    alice.sees_that("no longer driving", |s| s["panes"][0]["driving"] == false).await?;
    expire_as_watcher(alice).await
}

async fn switch_while_blocked(alice: &Person) -> Result<()> {
    let agent = "Agent indexer on studio";
    alice.sees_button(agent).await?;
    let previous = alice.remembers_button(agent).await?;
    alice.block_font_reader().await?;
    pick(alice, "scene").await?;
    reader_blocked(alice).await?;
    ensure!(alice.remembers_button(agent).await? == previous, "hit map changed before presentation");
    Ok(())
}

async fn expire_as_watcher(alice: &Person) -> Result<()> {
    let sent = alice.resize_counts().await?.0;
    alice.expire_font_reader().await?;
    alice.layout_frame().await?;
    alice.release_font_reader().await?;
    alice.layout_frame().await?;
    ensure!(alice.resize_counts().await?.0 == sent, "former driver resized after timeout");
    Ok(())
}

async fn delayed_switch(alice: &Person, sent: u64) -> Result<()> {
    alice.block_font_reader().await?;
    pick(alice, "hills").await?;
    reader_blocked(alice).await?;
    ensure!(alice.resize_counts().await?.0 == sent, "resize before the answer");
    alice.release_font_reader().await
}

async fn open_second_window(alice: &Person) -> Result<()> {
    let first = alice.current_window().await?;
    alice.does("window.new", &[]).await?;
    ensure!(alice.current_window().await? != first, "no second window");
    alice.does("window.focus", &[&first]).await
}
