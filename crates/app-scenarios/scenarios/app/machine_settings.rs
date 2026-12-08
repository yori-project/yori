//! Machines in the app's settings: a machine forgotten while the
//! app shows it, the Machines cards, and a server added over SSH from its
//! card.

use crate::prelude::*;

/// S-095: a machine forgotten while the app shows it.
// The daemon says the machines this home dials
// changed (`Change::Machines`), and the app lets go of build at once: its
// row goes, its pane stays, detached, saying why, its viewer tab refuses
// to read it again, and build's `yori net` has nothing left of the app's
// connection, while Bob's `yori attach` window there is left as it is and
// goes on working. The same for studio, installed and then removed
// with `yori connect`, Bob's window there ending only with its terminal.
// (Tagged `ssh` for studio: the runner builds the static Linux build
// before the run, and it is skipped where there is no Docker.)
#[scenario(id = "S-095", tags = ["app", "cli", "ssh", "network"])]
async fn a_machine_forgotten_while_the_app_shows_it(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    // At build, someone runs `cat` there, and keeps a file.
    let ben = w.person("ben").owner_on(&build).await?;
    let t = ben.start(&build, "api", Program::Cat).await?;
    ben.writes_file(&build, "notes.txt", b"first line\nsecond line\n").await?;
    // At the laptop, a terminal of its own, for Alice's app to show.
    let lou = w.person("lou").owner_on(&laptop).await?;
    let here = lou.start(&laptop, "here", Program::Shell).await?;

    // Alice's app shows build: a pane on it running `cat`, and a viewer
    // tab of the file.
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    alice.opens_session(&t).await?;
    alice.drives(&t).await?;
    alice.types(&t, "from-alice\r").await?;
    alice.sees(&t, "from-alice").await?;
    // Her app's connection, as build lists it.
    let the_apps = ben.connections_from(&laptop).await?;
    // Bob, at the laptop's command line, has a window of his own on it
    // (`yori attach --on build`), which nothing here closes.
    let bob = w.person("bob").cli().owner_on(&laptop).await?;
    let at_bob = t.from_another_machine();
    bob.peeks_at(&build, &at_bob).await?;
    // The laptop's key is build's device: his window drives with her pane (D26).
    bob.drives(&at_bob).await?;
    alice.opens_file(&build, "notes.txt").await?;
    alice
        .sees_that("sees notes.txt in a viewer", |s| {
            s["viewer"]["rows"].as_array().is_some_and(|r| r.iter().any(|r| r == "second line"))
        })
        .await?;

    // In a terminal of the same app, on the laptop, she forgets build:
    // the window stays focused, and nothing else tells it.
    alice.opens_session(&here).await?;
    // One clock from the removal for all three: within 1 s her app has
    // let go, within 2 s build has nothing left of her app's connection, each
    // with a loaded machine's headroom (`promised`: what they rule out, the
    // connection only timing out, takes 10 s and more).
    alice.runs_yori_in(&here, &["machines", "rm", "build", "--yes"], "no longer dials build").await?;
    let removed = std::time::Instant::now();
    let left = |bound: u64| {
        (removed + promised(Duration::from_secs(bound))).saturating_duration_since(std::time::Instant::now())
    };
    alice.sees_no_machine("build").within(left(1)).await?;
    alice.sees_note(&t, "detached: build was removed").within(left(1)).await?;
    ben.sees_closed(&laptop, &the_apps).within(left(2)).await?;
    // Bob's window carries on: he takes it and types there.
    bob.takes(&at_bob).await?;
    bob.drives(&at_bob).await?;
    bob.types(&at_bob, "from-bob\r").await?;
    bob.sees(&at_bob, "from-bob").await?;
    alice
        .sees_that("sees build's pane keep its screen, not driving", |s| {
            s["panes"].as_array().is_some_and(|p| {
                p.iter().any(|p| {
                    p["state"] == "detached"
                        && p["driving"] == false
                        && p["rows"].as_array().is_some_and(|r| r.iter().any(|r| r == "from-alice"))
                })
            })
        })
        .await?;
    alice
        .sees_that("sees build's tab still grouped as api · build", |s| {
            s["tabs"].as_array().is_some_and(|t| t.iter().any(|t| t["group"]["label"] == "api · build"))
        })
        .await?;
    // Its viewer tab stays too, and won't read build again.
    alice.goes_to_the_viewer_of("notes.txt").await?;
    alice.is_refused_doing("viewer.reload", &[], "build was removed").await?;
    // Keys typed there go nowhere; closing it changes nothing on build.
    alice.goes_to_the_pane_of(&t).await?;
    alice.types(&t, "never-sent\r").await?;
    alice.closes_the_pane_in_the_app(&t).await?;
    // (Api is solo: its tabs were her app's own, as a solo session's layout
    // is each device's, and build keeps none. Its terminal runs on.)
    ben.attach(&t).await?;
    ben.takes(&t).await?;
    ben.types(&t, "from-ben\r").await?;
    ben.sees(&t, "from-ben").await?;
    ben.never_saw(&t, "never-sent")?;

    // Studio, installed and paired from the laptop's command line, shows in
    // the app as soon as it is recorded; Bob attaches there.
    let studio = w.server("studio").reached_from(&laptop).await?;
    laptop.has_the_server_builds().await?;
    bob.connects_over_ssh(&studio).await?;
    bob.is_asked_about_the_host_key_of(&studio).await?;
    bob.trusts_the_host_key().await?;
    bob.is_shown_the_plan_to_install_on(&studio).await?;
    bob.confirms_the_plan().await?;
    bob.is_told_it_installed_and_connected_to(&studio).await?;
    let u = bob.starts_on_the_server(&studio).await?;
    bob.drives(&u).await?;
    bob.types(&u, "echo from-bob-$((6*7))\r").await?;
    bob.sees(&u, "from-bob-42").await?;
    alice
        .sees_that("sees studio in the sidebar", |s| {
            s["sidebar"]["machines"].as_array().is_some_and(|m| m.iter().any(|m| m["name"] == "studio"))
        })
        .await?;
    // Its daemon runs the build it was sent, as the daemon says it.
    studio.runs_the_build_from(&laptop).await?;
    alice.sees_the_server_run_the_build_it_was_sent(&studio).await?;
    alice.opens_session(&u).await?;
    alice.sees(&u, "from-bob-42").await?;

    // Removed with `yori connect --uninstall`: the same. Bob's window is
    // left as it is, and ends only as studio's daemon ends its terminal.
    bob.removes_yori_from(&studio).await?;
    bob.is_shown_what_removing_ends(&["alice/1"]).await?;
    bob.confirms_the_plan().await?;
    bob.is_told("removed Yori from studio").await?;
    // The app lets go within 1 s of the removal, with a loaded machine's
    // headroom (`promised`).
    let removed = std::time::Instant::now();
    let left = |bound: u64| {
        (removed + promised(Duration::from_secs(bound))).saturating_duration_since(std::time::Instant::now())
    };
    alice.sees_no_machine("studio").within(left(1)).await?;
    alice.sees_note(&u, "detached: studio was removed").within(left(1)).await?;
    bob.sees_the_window_end_saying(&u, "[terminal ended").await?;
    laptop.dials_exactly(&[]).await?;
    Ok(())
}

/// The Machines card of the machine called `name` here, as `state` says it.
pub(super) fn card<'a>(s: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
    s["settings"]["machines"]["cards"].as_array()?.iter().find(|c| c["name"] == name)
}

/// S-096: machines in the settings tab.
// Alice renames build in the settings
// tab's Machines section, by its fingerprint, and the sidebar, the tab's
// group label and `yori machines` say the new name; she gives it an SSH
// address, which `yori machines --json` has; a rename to the other
// machine's name is refused in the daemon's words, changing nothing; a
// rename made at the command line while she types a name keeps her
// text, the card saying what it is called now, and Enter applies hers;
// nothing she types reaches the terminal on build; and she removes it there, asked first on its card: its pane closes,
// this home no longer dials it, and within 2 s build's `yori net` lists
// no connection from her app.
#[scenario(id = "S-096", tags = ["app", "cli", "network"])]
async fn machines_in_the_settings_tab(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    let studio = w.machine("studio").await?;
    w.pairs(&laptop, &build).await?;
    w.pairs(&laptop, &studio).await?;
    // At build, someone runs `cat` there; at the laptop, Bob has its command line.
    let ben = w.person("ben").owner_on(&build).await?;
    let t = ben.start(&build, "api", Program::Cat).await?;
    let bob = w.person("bob").cli().owner_on(&laptop).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.opens_session(&t).await?;
    alice.drives(&t).await?;
    let the_apps = ben.connections_from(&laptop).await?;
    // Ben watches `cat` there: nothing typed in the settings tab reaches it.
    ben.attach(&t).await?;

    // "Settings: Machines" opens the settings tab on Machines.
    alice.does("settings.machines", &[]).await?;
    alice
        .sees_that("sees build and studio in the Machines section", |s| {
            s["settings"]["section"] == "machines" && card(s, "build").is_some() && card(s, "studio").is_some()
        })
        .await?;

    // She renames build to ci: Enter applies.
    alice.clicks("Name of build").await?;
    for _ in 0.."build".len() {
        alice.presses("backspace").await?;
    }
    alice.types_in_the_field("ci").await?;
    alice.presses("enter").await?;
    alice
        .sees_that("sees ci's card say it was renamed", |s| {
            card(s, "ci").is_some_and(|c| c["said"]["name"]["text"] == "Renamed")
        })
        .await?;
    alice
        .sees_that("sees the sidebar's row and the tab's group label say ci", |s| {
            s["sidebar"]["machines"].as_array().is_some_and(|m| m.iter().any(|m| m["name"] == "ci"))
                && s["tabs"].as_array().is_some_and(|t| t.iter().any(|t| t["group"]["label"] == "api · ci"))
        })
        .await?;
    bob.sees_in_the_machines_list(&build, "called ci", |m| m.is_some_and(|m| m["name"] == "ci")).await?;

    // She gives it an SSH address.
    alice.scrolls_to("SSH address for ci").await?;
    alice.clicks("SSH address for ci").await?;
    alice.types_in_the_field("alice@ci-box").await?;
    alice.presses("enter").await?;
    alice
        .sees_that("sees ci's card keep the address, saved", |s| {
            card(s, "ci").is_some_and(|c| c["ssh"]["address"] == "alice@ci-box" && c["said"]["ssh"]["text"] == "Saved")
        })
        .await?;
    bob.sees_in_the_machines_list(&build, "with the SSH address alice@ci-box", |m| {
        m.is_some_and(|m| m["ssh"]["address"] == "alice@ci-box")
    })
    .await?;

    // A rename to the other machine's name: refused in the daemon's words,
    // her text kept, nothing changed.
    alice.clicks("Name of ci").await?;
    alice.presses("backspace").await?;
    alice.presses("backspace").await?;
    alice.types_in_the_field("studio").await?;
    alice.presses("enter").await?;
    alice
        .sees_that("is told another machine is already called studio, her text kept", |s| {
            card(s, "ci").is_some_and(|c| {
                c["said"]["name"]["refused"] == true
                    && c["said"]["name"]["text"].as_str().is_some_and(|t| t.contains("already called \"studio\""))
            }) && s["settings"]["machines"]["typing"]["text"] == "studio"
        })
        .await?;
    bob.sees_in_the_machines_list(&build, "still called ci", |m| m.is_some_and(|m| m["name"] == "ci")).await?;
    bob.sees_in_the_machines_list(&studio, "still called studio", |m| m.is_some_and(|m| m["name"] == "studio")).await?;

    // While she types `web` there, Bob renames it at the command line:
    // her text stays, and the card says what it is called now. Enter then
    // applies hers: it is sent by fingerprint, so an app sending the old
    // name (ci, which no machine is called now) would be refused.
    for _ in 0.."studio".len() {
        alice.presses("backspace").await?;
    }
    alice.types_in_the_field("web").await?;
    alice.sees_that("sees her text web in the field", |s| s["settings"]["machines"]["typing"]["text"] == "web").await?;
    bob.renames_at_the_command_line("ci", "dev").await?;
    alice
        .sees_that("sees her text kept, the card saying it was renamed to dev elsewhere", |s| {
            let typing = &s["settings"]["machines"]["typing"];
            typing["text"] == "web"
                && typing["elsewhere"] == "dev"
                && card(s, "dev").is_some()
                && s["sidebar"]["machines"].as_array().is_some_and(|m| m.iter().any(|m| m["name"] == "dev"))
        })
        .await?;
    alice.presses("enter").await?;
    alice
        .sees_that("sees web's card say it was renamed", |s| {
            card(s, "web").is_some_and(|c| c["said"]["name"]["text"] == "Renamed")
                && s["settings"]["machines"]["typing"].is_null()
        })
        .await?;
    bob.sees_in_the_machines_list(&build, "called web", |m| m.is_some_and(|m| m["name"] == "web")).await?;
    for typed in ["ci", "studio", "web", "alice@ci-box"] {
        ben.never_saw(&t, typed)?;
    }

    // She removes it, asked first on its card: its pane closes, and
    // build's `yori net` has nothing left of her app's connection within 2 s.
    // Each card's version row puts its foot below a small
    // window's edge.
    alice.scrolls_to("Remove web…").await?;
    alice.clicks("Remove web…").await?;
    alice
        .sees_that("is asked first, told its pane closes", |s| {
            card(s, "web").is_some_and(|c| {
                c["asking"]["text"].as_str().is_some_and(|t| {
                    t.starts_with("Remove web? This home stops reaching it; its open pane here closes.")
                })
            })
        })
        .await?;
    alice.scrolls_to("Remove web").await?;
    alice.clicks("Remove web").await?;
    // Within 2 s of the removal (the Machines card removes a machine as
    // every other way does), with a loaded machine's headroom (`promised`).
    let removed = std::time::Instant::now();
    let left = |bound: u64| {
        (removed + promised(Duration::from_secs(bound))).saturating_duration_since(std::time::Instant::now())
    };
    alice.sees_no_machine("web").within(left(2)).await?;
    ben.sees_closed(&laptop, &the_apps).within(left(2)).await?;
    alice
        .sees_that("sees its card and its tab gone", |s| {
            card(s, "web").is_none()
                && s["tabs"].as_array().is_some_and(|t| !t.iter().any(|t| t["group"]["label"] == "api · web"))
        })
        .await?;
    bob.sees_in_the_machines_list(&build, "no longer listed", |m| m.is_none()).await?;
    laptop.dials_exactly(&[&studio]).await?;
    Ok(())
}

/// S-097: a server added over SSH, followed in Add a machine's card.
// The card runs `yori connect
// <dest> --yes --accept-new-host-key --events <file>` in a terminal of
// this machine, its tab behind the card, and follows its events step by
// step without stopping: studio's host key, new to the run's ssh, is
// accepted; the plan is shown as it runs; and once it has installed, the
// card closes itself, the footer saying so, studio is in the sidebar, and
// the run's tab is closed.
#[scenario(id = "S-097", tags = ["app", "ssh", "network"])]
async fn a_server_added_over_ssh_in_the_card(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.server("studio").reached_from(&laptop).await?;
    // `just server-builds` has put the static Linux build in her home.
    laptop.has_the_server_builds().await?;
    studio.has_no_yori().await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&laptop, MachineState::Local).await?;

    // She opens Add a machine and adds studio by its SSH address.
    alice.does("machine.connect", &[]).await?;
    alice.sees_that("Add a machine's list", |s| s["connect"]["shows"] == "list").await?;
    let pane = alice.adds_over_ssh(&studio).await?;
    // It runs through without asking her anything, the plan shown as it
    // goes.
    alice.sees_the_steps_tick_until_installed(&studio).await?;

    // Installed: the card closes itself, the footer saying so, studio is in the
    // sidebar, and the run's tab is closed.
    alice.sees_that("Add a machine's card closed", |s| s["connect"]["card"] == false).await?;
    alice.sees_message("studio is connected").await?;
    alice.sees_the_server(&studio, MachineState::Direct).await?;
    alice.sees_the_runs_tab_closed(&pane).await?;
    studio.runs_the_build_from(&laptop).await?;
    alice.sees_the_server_run_the_build_it_was_sent(&studio).await?;
    studio.lets_in_exactly(&laptop).await?;
    laptop.dials_exactly_the_server(&studio).await?;
    Ok(())
}
