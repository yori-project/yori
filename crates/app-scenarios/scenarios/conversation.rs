//! Resuming an agent's conversation from the session history (S-131): the app
//! gives the stand-in agent an id when it starts it, the daemon keeps it with
//! the terminal and records it with the folder, and the history's Resume button
//! carries the conversation on.

use crate::prelude::*;

/// S-131: an agent started from the new-tab menu is resumed from the session history, in its folder, in its session while that runs and else in a new one; while it runs there is no Resume and a second start of it is refused; one started in a folder that wasn't there is resumed where it actually ran.
// The test catalog's stand-in agent has both forms, and
// says the form and the id it was started with ("fake agent
// conversation: --session-id <id>").
#[scenario(id = "S-131", tags = ["app"])]
async fn an_agents_conversation_is_resumed_from_the_session_history(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let bob = w.person("bob").owner_on(&laptop).await?;
    let api = bob.start(&laptop, "api", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    in_a_subfolder(&alice, &api).await?;
    let started = starts_and_ends_the_agent(&alice).await?;
    resumes_it_in_its_session(&alice, &bob, &api, &started).await?;
    ends_the_session(&bob, &api).await?;
    resumes_it_in_a_new_session(&alice, &started).await?;
    resumes_where_it_actually_ran(&alice, &bob, &laptop).await
}

/// Started in a folder that isn't there, the agent ran in its holder's
/// home: Resume runs it there, where its conversation is, even once the
/// folder asked for has been made since.
async fn resumes_where_it_actually_ran(alice: &Person, bob: &Person, laptop: &Machine) -> Result<()> {
    let conversation = "0f3a9b2c-1d4e-4f5a-8b6c-7d8e9f0a1b2c";
    let gone = bob.starts_the_agent_in_a_missing_folder(laptop, "gone", conversation).await?;
    bob.ends(&gone).await?;
    bob.sees_listed_exited(&gone).await?;
    bob.makes_the_folder(laptop, "gone").await?;
    let session = alice.sees_the_session_id("gone").await?;
    alice.does("session.history", &[&session]).await?;
    alice.sees_resume_offered(1).await?;
    alice.clicks("Resume").await?;
    let (id, _) = alice.sees_the_agent_conversing("--resume", "/laptop").await?;
    anyhow::ensure!(id == conversation, "resumed {id}, not {conversation}");
    Ok(())
}

/// Alice opens `api` in her app and its shell goes into `api/web`.
async fn in_a_subfolder(alice: &Person, api: &Terminal) -> Result<()> {
    alice.opens_app().await?;
    alice.opens_session(api).await?;
    alice.types(api, "mkdir -p web && cd web\r").await?;
    alice
        .sees_that("sees api's shell in api/web", |s| {
            s["panes"].as_array().is_some_and(|p| {
                p.iter().any(|p| p["focused"] == true && p["folder"].as_str().is_some_and(|f| f.ends_with("api/web")))
            })
        })
        .await
}

/// She starts the stand-in from the new-tab menu there, with a new
/// conversation (its id, a UUID, and its session), and ends it: the
/// history offers to resume it.
async fn starts_and_ends_the_agent(alice: &Person) -> Result<(String, String)> {
    alice.clicks("New tab").await?;
    alice.clicks("Agent yori-fake-agent").await?;
    let started = alice.sees_the_agent_conversing("--session-id", "/api/web").await?;
    alice.presses("ctrl-c").await?;
    alice
        .sees_that("sees the agent's pane exited", |s| {
            s["panes"].as_array().is_some_and(|p| p.iter().any(|p| p["focused"] == true && p["state"] == "exited"))
        })
        .await?;
    alice.does("session.history", &[]).await?;
    alice.sees_resume_offered(1).await?;
    Ok(started)
}

/// Resume carries it on in that session, in that folder, with the same
/// id; while it runs there's no Resume, and the machine refuses a second
/// start of it.
async fn resumes_it_in_its_session(
    alice: &Person,
    bob: &Person,
    api: &Terminal,
    started: &(String, String),
) -> Result<()> {
    alice.clicks("Resume").await?;
    let resumed = alice.sees_the_agent_conversing("--resume", "/api/web").await?;
    anyhow::ensure!(&resumed == started, "resumed {resumed:?}, not {started:?}");
    alice.does("session.history", &[]).await?;
    alice.sees_resume_offered(0).await?;
    bob.is_refused_resuming(api, &started.0, "that conversation is running in api/").await
}

/// Bob ends and removes api's three terminals: the session ends.
async fn ends_the_session(bob: &Person, api: &Terminal) -> Result<()> {
    let (agent, again) = (api.beside("api/2"), api.beside("api/3"));
    for t in [&again, api] {
        bob.ends(t).await?;
    }
    for t in [api, &agent, &again] {
        bob.sees_listed_exited(t).await?;
        bob.removes(t).await?;
    }
    Ok(())
}

/// The ended session's history offers both starts' Resume, which opens a
/// new session in the folder, named after it, carrying the conversation on.
async fn resumes_it_in_a_new_session(alice: &Person, (id, session): &(String, String)) -> Result<()> {
    alice.does("session.history", &[session]).await?;
    alice.sees_resume_offered(2).await?;
    alice.clicks("Resume").await?;
    let (same, elsewhere) = alice.sees_the_agent_conversing("--resume", "/api/web").await?;
    anyhow::ensure!(&same == id && &elsewhere != session, "resumed {same} in {elsewhere}, not {id} in a new session");
    alice
        .sees_that("sees the new session named after the folder", move |s| {
            let sessions = &s["sidebar"]["sessions"];
            sessions.as_array().is_some_and(|all| all.iter().any(|x| x["id"] == elsewhere && x["name"] == "web"))
        })
        .await
}
