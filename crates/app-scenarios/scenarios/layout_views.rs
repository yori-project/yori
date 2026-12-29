//! Terminal blocks and tab panes in the same window.
use crate::prelude::*;
use serde_json::Value;

const WORK: &str = r#"{"format":1,"root":{"type":"row","children":[
    {"type":"agents","size":240},{"type":"panes"},{"type":"terminal","size":260}
]}}"#;

/// S-249: one agent in two places has one size.
#[scenario(id = "S-249", tags = ["app"])]
async fn one_agent_in_two_places_has_one_size(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let owner = w.person("lee").owner_on(&laptop).await?;
    let shell = owner.start(&laptop, "work", Program::Shell).await?;
    let app = w.person("lee").on(&laptop).sized(1280, 900).app().await?;
    app.saves_layout(WORK).await?;
    app.opens_app().await?;
    app.opens_session(&shell).await?;
    app.drives(&shell).await?;
    app.types(&shell, "printf '\\033]7501;state=working:app=indexer\\033\\\\'; echo reported-$((6*7))\r").await?;
    app.sees(&shell, "reported-42").await?;
    app.does("layout.switch", &["work"]).await?;
    app.sees_button("Agent indexer on laptop").await?;
    app.clicks("Agent indexer on laptop").await?;
    app.sees_that("the block sets the size", |s| size_follows(s, "block")).await?;
    app.does("pane.next", &[]).await?;
    app.sees_that("the tab sets the size and the block crops", |s| size_follows(s, "tab")).await?;
    app.does("pane.next", &[]).await?;
    app.sees_that("the block sets the size again", |s| size_follows(s, "block")).await
}

fn size_follows(s: &Value, place: &str) -> bool {
    let Some(panes) = s["panes"].as_array() else { return false };
    let Some(block) = panes.iter().find(|p| p["tab"].is_null()) else { return false };
    let Some(tab) =
        panes.iter().find(|p| p["tab"].is_string() && p["terminal"] == block["terminal"] && p["shown"] == true)
    else {
        return false;
    };
    let driver = if place == "tab" { tab } else { block };
    driver["focused"] == true
        && driver["cells"] == driver["size"]
        && block["size"] == tab["size"]
        && block["cropped"] == (place == "tab")
}

/// S-242: picking agents in Agents leaves private and shared tabs alone.
#[scenario(id = "S-242", tags = ["app","cli","network"])]
async fn picking_agents_leaves_tabs_alone(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let guest = w.machine("guest").await?;
    let owner = w.person("lee").owner_on(&laptop).await?;
    let private = owner.start(&laptop, "solo", Program::Shell).await?;
    let shared = owner.start(&laptop, "pair", Program::Shell).await?;
    let invite = owner.invites(&shared, Role::Viewer).await?;
    let _guest = w.person("kim").cli().on(&guest).joins_with(&invite, &shared).await?;
    for (t, name) in [(&private, "builder"), (&shared, "indexer")] {
        owner.attach(t).await?;
        owner
            .types(t, &format!("printf '\\033]7501;state=working:app={name}\\033\\\\'; echo ready-$((6*7))\r"))
            .await?;
        owner.sees(t, "ready-42").await?;
    }
    let app = w.person("lee").on(&laptop).app().await?;
    app.opens_app().await?;
    app.does("layout.switch", &["agents"]).await?;
    let tabs = app.open_tabs().await?;
    for (t, name) in [(&private, "builder"), (&shared, "indexer")] {
        let label = format!("Agent {name} on laptop");
        app.sees_button(&label).await?;
        app.clicks(&label).await?;
        app.sees_that("only the picked terminal has the keyboard", |s| {
            s["panes"].as_array().is_some_and(|panes| {
                panes.iter().any(|p| p["tab"].is_null() && p["focused"] == true && p["state"] == "running")
            })
        })
        .await?;
        app.commits_text(&format!("echo {name}-$((8*9))\r")).await?;
        owner.sees(t, &format!("{name}-72")).await?;
        anyhow::ensure!(app.open_tabs().await? == tabs, "picking {name} changed the tabs");
    }
    owner.sees_layout(&shared, "no tabs").await?;
    app.is_refused_doing("file.open", &["laptop", "notes.txt"], "There is nowhere to show a file").await?;
    app.presses("escape").await?;
    app.is_refused_doing("tab.new", &[], "There is nowhere to show a terminal").await?;
    app.presses("escape").await?;
    app.does("layout.reset", &[]).await?;
    owner.sees_layout(&shared, "no tabs").await
}

/// S-246: a watched terminal keeps printing across layout changes.
#[scenario(id = "S-246", tags = ["app"])]
async fn a_watched_terminal_keeps_printing_across_layout_changes(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let watcher = w.person("ann").owner_on(&laptop).await?;
    let shell = watcher.start(&laptop, "work", Program::Shell).await?;
    watcher.attach(&shell).await?;
    let app = w.person("lee").on(&laptop).app().await?;
    app.opens_app().await?;
    app.opens_session(&shell).await?;
    app.drives(&shell).await?;
    app.types(&shell, "printf '\\033]7501;state=working:app=indexer\\033\\\\'; echo ready-$((6*7))\r").await?;
    app.sees_button("Agent indexer on laptop").await?;
    app.types(&shell, "echo before-switch-$((11*13)); i=0; while [ $i -lt 200 ]; do i=$((i+1)); echo line-$i; done\r")
        .await?;
    app.sees(&shell, "line-200").await?;
    app.sees_that("the marker has scrolled off the live screen", |s| {
        s["panes"].as_array().is_some_and(|panes| {
            panes.iter().any(|p| p["focused"] == true && p["scroll"]["total"].as_u64().is_some_and(|rows| rows > 150))
        })
    })
    .await?;
    app.does("layout.switch", &["agents"]).await?;
    app.clicks("Agent indexer on laptop").await?;
    app.commits_text("i=0; while [ $i -lt 10 ]; do read line; i=$((i+1)); echo printed-$i; done\r").await?;
    for i in 1..=10 {
        let layout = if i % 2 == 1 { "focus" } else { "agents" };
        app.does("layout.switch", &[layout]).await?;
        app.commits_text("next\r").await?;
        watcher.sees(&shell, &format!("printed-{i}")).await?;
    }
    app.does("layout.reset", &[]).await?;
    app.sees(&shell, "printed-10").await?;
    app.scrolls_back(&shell, 300).await?;
    app.sees_scrolled_back(&shell, "before-switch-143").await
}
