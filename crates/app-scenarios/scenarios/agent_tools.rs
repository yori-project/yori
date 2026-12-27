//! Agent requests from real shells on local and paired machines.
use super::app::has_a_repository;
use crate::prelude::*;
use serde_json::{Value, json};
use yori_scenario::Terminal;

/// S-219: Agent opens keep focus and edits.
#[scenario(id = "S-219", tags = ["app", "cli", "network"])]
async fn agent_opens_keep_focus_and_edits(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let peer = w.machine("peer").await?;
    let owner = w.person("owner").owner_on(&laptop).await?;
    let shell = solo_shell(&owner, &laptop).await?;
    let (other, _guest) = shared_shell(w, &owner, &laptop, &peer).await?;
    let alice = open_app(w, &laptop).await?;
    edit_requested_range(&alice, &shell).await?;
    edit_second_file(&alice, &shell).await?;
    check_changes_and_close(&alice, &shell).await?;
    shared_tab(&alice, &other).await
}

async fn solo_shell(owner: &Person, laptop: &Machine) -> Result<Terminal> {
    has_a_repository(owner, laptop, "work").await?;
    let setup = owner
        .runs(laptop, &["sh", "-c", "cd work && echo five >> notes.txt && rm old.txt && echo new > next.txt"])
        .await?;
    owner.sees_it_exit_with(&setup, 0).await?;
    owner.start(laptop, "solo", Program::Shell).await
}

async fn shared_shell(w: &mut World, owner: &Person, laptop: &Machine, peer: &Machine) -> Result<(Terminal, Person)> {
    let other = owner.start(laptop, "pair", Program::Shell).await?;
    let invite = owner.invites(&other, Role::Viewer).await?;
    let guest = w.person("guest").cli().on(peer).joins_with(&invite, &other).await?;
    Ok((other, guest))
}

async fn open_app(w: &mut World, laptop: &Machine) -> Result<Person> {
    let alice = w.person("alice").on(laptop).sized(1280, 900).app().await?;
    alice.opens_app().await?;
    Ok(alice)
}

async fn drive(alice: &Person, shell: &Terminal) -> Result<()> {
    alice.opens_session(shell).await?;
    alice.drives(shell).await
}

async fn edit_requested_range(alice: &Person, shell: &Terminal) -> Result<()> {
    drive(alice, shell).await?;
    request(alice, shell, "open $HOME/work/notes.txt:2-3").await?;
    alice
        .sees_that("a split tints two lines and leaves the shell focused", |s| {
            let v = &s["viewers"][0];
            v["highlight_lines"] == json!([1, 2])
                && v["selection"].is_null()
                && v["host_pane"].is_string()
                && s["focus"] == v["host_pane"]
                && s["viewer"].is_null()
        })
        .await?;
    edit_split(alice).await?;
    reopen_draft(alice, shell).await
}

async fn reopen_draft(alice: &Person, shell: &Terminal) -> Result<()> {
    request(alice, shell, "open $HOME/work/.git/../notes.txt:4").await?;
    alice
        .sees_that("the parent path retints the same draft", |s| {
            let v = &s["viewers"][0];
            s["viewers"].as_array().is_some_and(|vs| vs.len() == 1)
                && v["dirty"] == true
                && v["highlight_lines"] == json!([3, 3])
                && v["host_pane"] == s["focus"]
        })
        .await
}

async fn edit_second_file(alice: &Person, shell: &Terminal) -> Result<()> {
    request(alice, shell, "open $HOME/work/next.txt:1").await?;
    alice
        .sees_that("the first draft is a tab beside the new split", |s| {
            let v = &s["viewers"];
            v[0]["dirty"] == true
                && v[0]["host_pane"].is_null()
                && v[1]["host_pane"] == s["focus"]
                && v[1]["state"] == "shown"
        })
        .await?;
    edit_split(alice).await
}

async fn check_changes_and_close(alice: &Person, shell: &Terminal) -> Result<()> {
    request(alice, shell, "diff $HOME/work/.git/../old.txt").await?;
    alice
        .sees_that("Changes points to the deleted file in the background", |s| {
            s["changes"]["selected"] == "old.txt"
                && s["changes"]["shown"] == false
                && s["focus"] == s["viewers"][1]["host_pane"]
        })
        .await?;
    alice.closes_the_pane_in_the_app(shell).await?;
    alice
        .sees_that("both drafts survive in tabs", |s| {
            s["viewers"]
                .as_array()
                .is_some_and(|vs| vs.len() == 2 && vs.iter().all(|v| v["dirty"] == true && v["host_pane"].is_null()))
        })
        .await
}

async fn request(alice: &Person, shell: &Terminal, args: &str) -> Result<()> {
    let bin = yori_scenario::yori_binary().await?;
    alice.types(shell, &format!("{} {args}\r", bin.display())).await
}

async fn edit_split(alice: &Person) -> Result<()> {
    alice.does("pane.next", &[]).await?;
    alice.sees_that("the viewer has focus", |s| s["viewer"]["pane"] == s["focus"]).await?;
    alice.commits_text("draft").await?;
    alice.sees_that("the buffer is dirty", |s| s["viewer"]["dirty"] == true).await?;
    alice.does("pane.next", &[]).await
}

async fn shared_tab(alice: &Person, other: &Terminal) -> Result<()> {
    drive(alice, other).await?;
    request(alice, other, "open $HOME/work/.git/HEAD").await?;
    alice.sees_that("a shared shell keeps focus and its full pane", shared_shell_kept_size).await
}

fn shared_shell_kept_size(s: &Value) -> bool {
    let Some(panes) = s["panes"].as_array() else { return false };
    let Some(pair) = panes.iter().find(|p| p["focused"] == true) else { return false };
    panes.len() == 2
        && pair["cells"] == panes[0]["cells"]
        && pair["size"] == pair["cells"]
        && head_tab_in_session(s, &pair["session"])
}

fn head_tab_in_session(s: &Value, session: &Value) -> bool {
    let v = &s["viewers"][2];
    v["name"] == "HEAD"
        && v["state"] == "shown"
        && v["host_pane"].is_null()
        && s["tabs"].as_array().is_some_and(|ts| {
            ts.iter().any(|t| t["kind"] == "viewer" && t["focus"] == v["pane"] && &t["group"]["session"] == session)
        })
}

/// S-220: Helper shells use an ancestor and narrow panes use a tab.
#[scenario(id = "S-220", tags = ["app", "cli"])]
async fn helper_shells_use_an_ancestor_and_narrow_panes_use_a_tab(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let owner = w.person("owner").owner_on(&laptop).await?;
    owner.writes_file(&laptop, "notes", b"one\ntwo\n").await?;
    let host = owner.start(&laptop, "work", Program::Shell).await?;
    let alice = open_app(w, &laptop).await?;
    drive(&alice, &host).await?;
    helper_split(&alice, &host).await?;
    narrow_tab(&alice, &host).await
}

async fn helper_split(alice: &Person, host: &Terminal) -> Result<()> {
    let bin = yori_scenario::yori_binary().await?;
    request(alice, host, &format!("run -- {} open $HOME/notes:2", bin.display())).await?;
    alice
        .sees_that("the helper opened beside its parent", |s| {
            let viewer = &s["viewers"][0];
            viewer["host_pane"] == s["focus"] && viewer["highlight_lines"] == json!([1, 1])
        })
        .await?;
    alice.does("pane.next", &[]).await?;
    alice.does("pane.close", &[]).await
}

async fn narrow_tab(alice: &Person, host: &Terminal) -> Result<()> {
    let beside = alice.splits(host).await?;
    let narrow = alice.splits(&beside).await?;
    request(alice, &narrow, "open $HOME/notes:1").await?;
    alice
        .sees_that("a narrow pane keeps the keyboard and notes gets its own tab", |s| {
            let viewer = &s["viewers"][0];
            viewer["host_pane"].is_null() && viewer["highlight_lines"] == json!([0, 0]) && s["viewer"].is_null()
        })
        .await
}

/// S-221: A paired machine opens its own file beside the remote shell.
#[scenario(id = "S-221", tags = ["app", "cli", "network"])]
async fn a_paired_machine_opens_its_own_file_beside_the_remote_shell(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    w.pairs(&laptop, &studio).await?;
    let owner = w.person("owner").owner_on(&studio).await?;
    let host = studio_shell(&owner, &studio).await?;
    let alice = open_app(w, &laptop).await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    drive(&alice, &host).await?;
    request(&alice, &host, "open $HOME/remote.txt:2").await?;
    alice.sees_that("studio supplies both the host and the file", remote_split).await
}

async fn studio_shell(owner: &Person, studio: &Machine) -> Result<Terminal> {
    owner.writes_file(studio, "remote.txt", b"from studio\nline two\n").await?;
    owner.start(studio, "build", Program::Shell).await
}

fn remote_split(s: &Value) -> bool {
    let viewer = &s["viewers"][0];
    viewer["rows"][0] == "from studio"
        && viewer["highlight_lines"] == json!([1, 1])
        && viewer["host_pane"] == s["focus"]
        && s["panes"].as_array().is_some_and(|ps| {
            ps.iter().any(|p| {
                p["focused"] == true && p["machine"] == viewer["machine"] && p["terminal"] == viewer["host_terminal"]
            })
        })
}
