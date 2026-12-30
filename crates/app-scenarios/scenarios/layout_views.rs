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
    let app = show_agent_in_both_views(w, &laptop, &shell).await?;
    app.sees_that("the block sets the size", |s| size_follows(s, "block")).await?;
    app.does("pane.next", &[]).await?;
    app.sees_that("the tab sets the size and the block crops", |s| size_follows(s, "tab")).await?;
    app.does("pane.next", &[]).await?;
    app.sees_that("the block sets the size again", |s| size_follows(s, "block")).await
}

async fn show_agent_in_both_views(w: &mut World, laptop: &Machine, shell: &Terminal) -> Result<Person> {
    let app = w.person("lee").on(laptop).sized(1280, 900).app().await?;
    app.opens_app().await?;
    app.saves_layout("work", WORK).await?;
    app.opens_session(shell).await?;
    app.drives(shell).await?;
    app.types(shell, "printf '\\033]7501;state=working:app=indexer\\033\\\\'; echo reported-$((6*7))\r").await?;
    app.sees(shell, "reported-42").await?;
    pick_indexer(&app).await?;
    Ok(app)
}

async fn pick_indexer(app: &Person) -> Result<()> {
    app.does("layout.switch", &["work"]).await?;
    app.sees_button("Agent indexer on laptop").await?;
    app.clicks("Agent indexer on laptop").await
}

pub(super) fn size_follows(s: &Value, place: &str) -> bool {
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

pub(super) async fn picking_agents_leaves_tabs_alone(w: &mut World) -> Result<Person> {
    let laptop = w.machine("laptop").await?;
    let guest = w.machine("guest").await?;
    let owner = w.person("lee").owner_on(&laptop).await?;
    let private = owner.start(&laptop, "solo", Program::Shell).await?;
    let shared = owner.start(&laptop, "pair", Program::Shell).await?;
    let invite = owner.invites(&shared, Role::Viewer).await?;
    let _guest = w.person("kim").cli().on(&guest).joins_with(&invite, &shared).await?;
    let agents = [(&private, "builder"), (&shared, "indexer")];
    let app = check_agent_picks(w, &laptop, &owner, &agents).await?;
    check_agents_without_tabs(&app, &owner, &shared).await?;
    Ok(app)
}

async fn report_agents(owner: &Person, agents: &[(&Terminal, &str)]) -> Result<()> {
    for &(t, name) in agents {
        owner.attach(t).await?;
        owner
            .types(t, &format!("printf '\\033]7501;state=working:app={name}\\033\\\\'; echo ready-$((6*7))\r"))
            .await?;
        owner.sees(t, "ready-42").await?;
    }
    Ok(())
}

async fn check_agent_picks(
    w: &mut World,
    laptop: &Machine,
    owner: &Person,
    agents: &[(&Terminal, &str)],
) -> Result<Person> {
    report_agents(owner, agents).await?;
    let app = w.person("lee").on(laptop).app().await?;
    app.opens_app().await?;
    app.does("layout.switch", &["agents"]).await?;
    let tabs = app.open_tabs().await?;
    for &(terminal, name) in agents {
        pick_agent(&app, owner, terminal, name).await?;
        anyhow::ensure!(app.open_tabs().await? == tabs, "picking {name} changed the tabs");
    }
    Ok(app)
}

async fn pick_agent(app: &Person, owner: &Person, terminal: &Terminal, name: &str) -> Result<()> {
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
    owner.sees(terminal, &format!("{name}-72")).await
}

async fn check_agents_without_tabs(app: &Person, owner: &Person, shared: &Terminal) -> Result<()> {
    owner.sees_layout(shared, "no tabs").await?;
    app.is_refused_doing("file.open", &["laptop", "notes.txt"], "There is nowhere to show a file").await?;
    app.presses("escape").await?;
    app.is_refused_doing("tab.new", &[], "There is nowhere to show a terminal").await?;
    app.presses("escape").await?;
    app.does("layout.reset", &[]).await?;
    owner.sees_layout(shared, "no tabs").await
}

pub(super) async fn check_scrollback(w: &mut World) -> Result<()> {
    let desk = w.machine("desk").await?;
    let (watcher, shell) = watched_shell(w, &desk).await?;
    let app = w.person("lee").on(&desk).app().await?;
    fill_scrollback(&app, &shell).await?;
    print_across_switches(&app, &watcher, &shell).await?;
    app.does("layout.reset", &[]).await?;
    app.sees(&shell, "printed-10").await?;
    app.scrolls_back(&shell, 300).await?;
    app.sees_scrolled_back(&shell, "before-switch-143").await
}

async fn watched_shell(w: &mut World, desk: &Machine) -> Result<(Person, Terminal)> {
    let watcher = w.person("ann").owner_on(desk).await?;
    let shell = watcher.start(desk, "work", Program::Shell).await?;
    watcher.attach(&shell).await?;
    Ok((watcher, shell))
}

async fn fill_scrollback(app: &Person, shell: &Terminal) -> Result<()> {
    app.opens_app().await?;
    app.opens_session(shell).await?;
    app.drives(shell).await?;
    app.types(shell, "printf '\\033]7501;state=working:app=indexer\\033\\\\'; echo ready-$((6*7))\r").await?;
    app.sees_button("Agent indexer on desk").await?;
    app.types(shell, "echo before-switch-$((11*13)); i=0; while [ $i -lt 200 ]; do i=$((i+1)); echo line-$i; done\r")
        .await?;
    app.sees(shell, "line-200").await?;
    app.sees_that("the marker has scrolled off the live screen", |s| {
        s["panes"].as_array().is_some_and(|panes| {
            panes.iter().any(|p| p["focused"] == true && p["scroll"]["total"].as_u64().is_some_and(|rows| rows > 150))
        })
    })
    .await
}

async fn print_across_switches(app: &Person, watcher: &Person, shell: &Terminal) -> Result<()> {
    pick_layout_in_jump(app, "agents").await?;
    app.clicks("Agent indexer on desk").await?;
    app.commits_text("i=0; while [ $i -lt 10 ]; do read line; i=$((i+1)); echo printed-$i; done\r").await?;
    for i in 1..=10 {
        let layout = if i % 2 == 1 { "focus" } else { "agents" };
        app.does("layout.switch", &[layout]).await?;
        app.commits_text("next\r").await?;
        watcher.sees(shell, &format!("printed-{i}")).await?;
    }
    Ok(())
}

async fn pick_layout_in_jump(app: &Person, name: &str) -> Result<()> {
    app.presses("cmd-k").await?;
    app.types_in_jump("switch layout").await?;
    app.presses("enter").await?;
    app.types_in_jump(name).await?;
    app.presses("enter").await?;
    app.sees_window_layout(name).await
}
