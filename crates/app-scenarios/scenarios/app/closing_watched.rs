//! Closing a pane, or a tab, whose terminal someone else is on: the app
//! asks, naming them as the machine counts them, and on confirm the
//! machine ends it only if nobody else came; its watchers are told who
//! ended it.

use crate::prelude::*;

/// S-142: Closing a pane someone else watches asks, naming them; Cancel changes nothing; confirming ends the terminal for everyone, and its watchers are told who ended it; a tab with watched panes asks once.
// Alice's `api` on studio, two terminals split in her laptop's app; Kai
// joins it as an editor and opens it in his app, so he watches both. Her
// close of api/2 asks "kai is watching: end it for everyone?": Cancel
// leaves her pane, the terminal and Kai's pane as they were. Asked again,
// "End for everyone" ends and removes api/2: both panes go, and Kai's
// footer says studio ended it (a member names the machine's owners by its
// name). Two more splits make a tab of three that Kai watches: closing
// the tab asks once, naming the terminals he watches, and confirming ends
// them all and closes the tab for both.
#[scenario(id = "S-142", tags = ["app", "cli", "network"])]
async fn closing_a_watched_pane_asks_and_ends_it_for_everyone(w: &mut World) -> Result<()> {
    let api = alice_opens_api(w).await?;
    let api2 = api.alice.splits(&api.api1).await?;
    let _kai_at_cli = kai_joins(w, &api).await?;
    let kai = kai_opens_it_in_his_app(w, &api).await?;
    kai.sees_tabs("api · studio", "[api/1, api/2]").await?;
    cancel_changes_nothing(&api, &kai, &api2).await?;
    confirming_ends_it_for_everyone(&api, &kai, &api2).await?;
    a_tab_he_watches_asks_once(&api, &kai).await
}

/// S-143: Someone who starts watching after the app last heard is named by the daemon's refusal, the pane comes back and nothing ends; the question follows who comes and goes while it is open.
// Alice's `api` on studio, two terminals split in her laptop's app, Kai a
// member at his command line. Her app holds studio's listings aside (the
// test hook), and Kai attaches api/2: her close, seeing nobody else on
// it, sends the checked end naming nobody; studio refuses it naming Kai,
// so the pane comes back asking "kai is watching: end it for everyone?"
// and api/2 runs on. Her app takes the listing in; Kai detaches while the
// question is open, and it says nobody else is watching now. "End" ends
// it.
#[scenario(id = "S-143", tags = ["app", "cli", "network"])]
async fn a_watcher_the_app_hadnt_heard_of_is_named_by_the_refusal(w: &mut World) -> Result<()> {
    let api = alice_opens_api(w).await?;
    let api2 = api.alice.splits(&api.api1).await?;
    let kai = kai_joins(w, &api).await?;
    // Shared: her layout is api's.
    api.at_laptop.sees_layout(&api.api1, "[api/1 | api/2]").await?;
    the_refusal_names_him(&api, &kai, &api2).await?;
    the_question_follows_him(&api, &kai, &api2).await
}

/// S-144: An Editor closing their own watched terminal is asked; a pane of the owner's other device counts; End terminal names who is watching.
// Alice's `api` on studio, open in her laptop's app; Kai joins it as an
// editor and splits it in his app, starting api/2, which her app shows
// too. His close of it asks "studio is watching: end it for everyone?",
// and confirming ends it: her footer says kai ended it. End terminal on
// api/1, which Kai watches, names him. Her desktop's app opens `web`, a
// session nobody else is in, that her laptop's app shows too: closing it
// on the desktop asks "your laptop is watching: end it there too?", and
// "End there too" ends it on both.
#[scenario(id = "S-144", tags = ["app", "cli", "network"])]
async fn an_editors_own_terminal_and_your_other_device_are_asked_about(w: &mut World) -> Result<()> {
    let api = alice_opens_api(w).await?;
    let desktop = w.machine("desktop").await?;
    w.pairs(&desktop, &api.studio).await?;
    let _kai_at_cli = kai_joins(w, &api).await?;
    let kai = kai_opens_it_in_his_app(w, &api).await?;
    his_own_terminal_is_asked_about(&api, &kai).await?;
    end_terminal_names_who_is_watching(&api).await?;
    your_other_device_counts(w, &api, &desktop).await
}

/// Alice's `api` on studio, which her laptop is paired with: started at
/// her command line there, open in her laptop's app.
struct Api {
    studio: Machine,
    kai_box: Machine,
    at_laptop: Person,
    alice: Person,
    api1: Terminal,
}

/// Studio, Kai's box and Alice's laptop, paired with studio; she starts
/// `api` there and opens it in her laptop's app.
async fn alice_opens_api(w: &mut World) -> Result<Api> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    w.pairs(&laptop, &studio).await?;
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let api1 = at_laptop.start(&studio, "api", Program::Shell).await?;
    let alice = in_the_app(w, "alice", &laptop, &studio).await?;
    alice.opens_session(&api1).await?;
    Ok(Api { studio, kai_box, at_laptop, alice, api1 })
}

/// `name`'s app at `machine`, open, with `studio` reached directly.
async fn in_the_app(w: &mut World, name: &str, machine: &Machine, studio: &Machine) -> Result<Person> {
    let person = w.person(name).on(machine).sized(1280, 900).app().await?;
    person.opens_app().await?;
    person.sees_machine(studio, MachineState::Direct).await?;
    Ok(person)
}

/// Kai joins `api` as an editor at his command line: that person.
async fn kai_joins(w: &mut World, api: &Api) -> Result<Person> {
    let invite = api.at_laptop.invites(&api.api1, Role::Editor).await?;
    w.person("kai").cli().on(&api.kai_box).joins_with(&invite, &api.api1).await
}

/// Kai opens `api` in his app.
async fn kai_opens_it_in_his_app(w: &mut World, api: &Api) -> Result<Person> {
    let kai = in_the_app(w, "kai", &api.kai_box, &api.studio).await?;
    kai.opens_session(&api.api1).await?;
    Ok(kai)
}

/// Asked, then Cancel: nothing changes, and api/2 runs on.
async fn cancel_changes_nothing(api: &Api, kai: &Person, api2: &Terminal) -> Result<()> {
    let alice = &api.alice;
    alice.goes_to_the_pane_of(api2).await?;
    alice.does("pane.close", &[]).await?;
    alice.is_asked_to_end("kai is watching: end it for everyone?").await?;
    alice.clicks("Cancel").await?;
    alice.is_asked_nothing().await?;
    alice.sees_tabs("api · studio", "[api/1, api/2]").await?;
    kai.sees_tabs("api · studio", "[api/1, api/2]").await?;
    alice.types(api2, "echo still-$((40+2))\r").await?;
    kai.sees(api2, "still-42").await
}

/// Confirmed: it ends for everyone, and Kai is told who ended it.
async fn confirming_ends_it_for_everyone(api: &Api, kai: &Person, api2: &Terminal) -> Result<()> {
    let alice = &api.alice;
    let title = kai.title_of_the_pane_of(api2).await?;
    alice.does("pane.close", &[]).await?;
    alice.is_asked_to_end("kai is watching: end it for everyone?").await?;
    alice.clicks("End for everyone").await?;
    alice.sees_tabs("api · studio", "[api/1]").await?;
    kai.sees_tabs("api · studio", "[api/1]").await?;
    kai.sees_the_footer(&format!("studio ended `{title}` in api")).await?;
    api.at_laptop.sees_layout(&api.api1, "[api/1]").await
}

/// A tab of three he watches asks once, and closes whole.
async fn a_tab_he_watches_asks_once(api: &Api, kai: &Person) -> Result<()> {
    let alice = &api.alice;
    let api3 = alice.splits(&api.api1).await?;
    alice.splits(&api3).await?;
    kai.sees_tabs("api · studio", "[api/1, api/3, api/4]").await?;
    alice.closes_the_tab_of(&api.api1).await?;
    alice.is_asked_to_end("kai is watching 3 of this tab's terminals: end them for everyone?").await?;
    alice.clicks("End for everyone").await?;
    alice.sees_tab_group("api · studio", 0).await?;
    kai.sees_tab_group("api · studio", 0).await
}

/// Kai comes after the app last heard: studio's refusal names him, and
/// api/2 runs on.
async fn the_refusal_names_him(api: &Api, kai: &Person, api2: &Terminal) -> Result<()> {
    let alice = &api.alice;
    alice.goes_to_the_pane_of(api2).await?;
    alice.holds_the_listing_of(&api.studio).await?;
    kai.attach(api2).await?;
    alice.does("pane.close", &[]).await?;
    alice.is_asked_to_end("kai is watching: end it for everyone?").await?;
    alice.sees_tabs("api · studio", "[api/1, api/2]").await?;
    alice.sees_that("sees api/2 still running", |s| still_running(s, "2")).await
}

/// The question follows him: he leaves while it is open, and End ends it.
async fn the_question_follows_him(api: &Api, kai: &Person, api2: &Terminal) -> Result<()> {
    let alice = &api.alice;
    alice.takes_the_listing_of(&api.studio).await?;
    kai.detach(api2).await?;
    alice.is_asked_to_end("Nobody else is watching now: end it?").await?;
    alice.clicks("End").await?;
    alice.sees_tabs("api · studio", "[api/1]").await?;
    api.at_laptop.sees_layout(&api.api1, "[api/1]").await
}

/// Kai's own terminal, which Alice watches: he is asked, and her footer
/// says he ended it.
async fn his_own_terminal_is_asked_about(api: &Api, kai: &Person) -> Result<()> {
    let alice = &api.alice;
    let api2 = kai.splits(&api.api1).await?;
    alice.sees_tabs("api · studio", "[api/1, api/2]").await?;
    let title = alice.title_of_the_pane_of(&api2).await?;
    kai.does("pane.close", &[]).await?;
    kai.is_asked_to_end("studio is watching: end it for everyone?").await?;
    kai.clicks("End for everyone").await?;
    kai.sees_tabs("api · studio", "[api/1]").await?;
    alice.sees_tabs("api · studio", "[api/1]").await?;
    alice.sees_the_footer(&format!("kai ended `{title}` in api")).await
}

/// End terminal names who is watching.
async fn end_terminal_names_who_is_watching(api: &Api) -> Result<()> {
    let alice = &api.alice;
    let title = alice.title_of_the_pane_of(&api.api1).await?;
    alice.goes_to_the_pane_of(&api.api1).await?;
    alice.does("terminal.end", &[]).await?;
    alice.is_asked_to_end(&format!("End `{title}` in api? kai is watching: it ends for everyone.")).await?;
    alice.clicks("End").await?;
    api.at_laptop.sees_listed_exited(&api.api1).await
}

/// `web`, which only Alice is in, open in her laptop's and her desktop's
/// apps: closing it on the desktop names the laptop as hers.
async fn your_other_device_counts(w: &mut World, api: &Api, desktop: &Machine) -> Result<()> {
    let (web, there) = web_on_both(w, api, desktop).await?;
    there.goes_to_the_pane_of(&web).await?;
    there.does("pane.close", &[]).await?;
    there.is_asked_to_end("your laptop is watching: end it there too?").await?;
    there.clicks("End there too").await?;
    there.sees_no_app_pane_of(&web).await?;
    api.alice.sees_no_app_pane_of(&web).await
}

/// Alice starts `web` and opens it in her laptop's app and in her
/// desktop's: the terminal and her desktop's app.
async fn web_on_both(w: &mut World, api: &Api, desktop: &Machine) -> Result<(Terminal, Person)> {
    let web = api.at_laptop.start(&api.studio, "web", Program::Shell).await?;
    api.alice.sees_session_listed(&web).await?;
    api.alice.opens_session(&web).await?;
    let there = in_the_app(w, "alice", desktop, &api.studio).await?;
    there.opens_session(&web).await?;
    Ok((web, there))
}

/// Whether `state` has a pane of api's terminal `name` that is running.
fn still_running(state: &serde_json::Value, name: &str) -> bool {
    state["panes"].as_array().is_some_and(|panes| {
        panes.iter().any(|p| p["session_name"] == "api" && p["name"] == name && p["state"] == "running")
    })
}
