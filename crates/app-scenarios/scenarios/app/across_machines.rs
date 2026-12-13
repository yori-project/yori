//! Every machine at once in one app: the sidebar, a far flaky
//! machine, the tab strip, what others share with you and their agents, each
//! across several machines through the run's network.

use crate::prelude::*;

mod prediction;

/// S-050: every machine in one sidebar: connect, states, star, new session on the starred machine.
#[scenario(id = "S-050", tags = ["app", "network"])]
async fn every_machine_in_one_sidebar(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &studio).await?;
    // Bob, at build's command line, has started a session there.
    let bob = w.person("bob").cli().owner_on(&build).await?;
    let nightly = bob.start(&build, "nightly", Program::Shell).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&laptop, MachineState::Local).await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;

    // She adds build from Add a machine. Her daemon watches the machines
    // nearby while the card is open and tells each as it finds it: with the
    // card open, her daemon looking and build not waiting (it listens for
    // nobody yet), Bob opens a pairing window, and build shows under "Waiting
    // nearby" as it announces, told by the daemon, with nothing looked for
    // again.
    alice.does("machine.connect", &[]).await?;
    alice.sees_that("Add a machine's list", |s| s["connect"]["shows"] == "list").await?;
    let listed = |s: &serde_json::Value, name: &str| {
        s["connect"]["nearby"]["machines"].as_array().is_some_and(|m| m.iter().any(|m| m["name"] == name))
    };
    let name = build.name().to_string();
    alice
        .sees_that("is told what is waiting nearby by her daemon, which looks: not build", move |s| {
            let n = &s["connect"]["nearby"];
            n["state"] == "found" && n["told"] == true && n["looking"] == true && !listed(s, &name)
        })
        .await?;
    // Studio, paired already, announces itself as every listening daemon
    // does: listed as paired, with nothing to add.
    let name = studio.name().to_string();
    alice.sees_that("sees studio nearby as paired, with no Add", move |s| paired_with_no_add(s, &name)).await?;
    bob.opens_a_pairing_window().await?;
    let name = build.name().to_string();
    alice
        .sees_that("sees build waiting nearby as her daemon finds it, not paired", move |s| {
            s["connect"]["nearby"]["told"] == true && nearby_paired(s, &name) == Some(false)
        })
        .await?;
    alice.sees_button(&format!("Add {}", build.name())).await?;
    let name = studio.name().to_string();
    alice.sees_that("still sees studio as paired, with no Add", move |s| paired_with_no_add(s, &name)).await?;
    alice.clicks(&format!("Add {}", build.name())).await?;
    bob.is_asked_whether_the_codes_match().await?;
    let code = bob.code_shown()?;
    alice.sees_that("is shown the code build shows", move |s| s["connect"]["code"] == code.as_str()).await?;
    // One line of what adding it lets in.
    alice
        .sees_that("is told what it lets in", |s| {
            s["connect"]["pairing"]["lets_in"].as_str().is_some_and(|l| l.contains("will be able to run anything"))
        })
        .await?;
    bob.says_the_codes_match().await?;
    alice.clicks("They match").await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    // Build's sessions are listed under it, the one Bob started included.
    alice.sees_session_listed(&nightly).await?;
    // Add a machine is a card over the window; paired, it
    // closes itself, the footer saying so.
    alice.sees_that("Add a machine's card closed", |s| s["connect"]["card"] == false).await?;

    // She stars build; a new session (⌘N) starts there.
    alice.stars(&build).await?;
    alice.does("session.new", &[]).await?;
    alice
        .sees_that("sees a second session on build", |s| {
            let Some(id) = s["sidebar"]["machines"].as_array().and_then(|m| m.iter().find(|m| m["name"] == "build"))
            else {
                return false;
            };
            s["sidebar"]["sessions"]
                .as_array()
                .is_some_and(|a| a.iter().filter(|r| r["machine"] == id["id"]).count() == 2)
        })
        .await?;
    Ok(())
}

/// Whether the machine called `name` waiting nearby is listed as paired
/// (`None`: it isn't listed).
fn nearby_paired(s: &serde_json::Value, name: &str) -> Option<bool> {
    let machines = s["connect"]["nearby"]["machines"].as_array()?;
    machines.iter().find(|m| m["name"] == name)?["paired"].as_bool()
}

/// Whether the machine called `name` is listed nearby as paired, with no
/// Add for it.
fn paired_with_no_add(s: &serde_json::Value, name: &str) -> bool {
    let add = format!("Add {name}");
    nearby_paired(s, name) == Some(true) && !yori_automation::state::labels(s).contains(&add.as_str())
}

/// S-051: a far, flaky machine: prediction, not answering, bounded keys, healing, driving again.
#[scenario(id = "S-051", tags = ["app", "network"])]
async fn a_far_flaky_machine(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    let link = w.net().between(&laptop, &build)?;
    let far = Duration::from_millis(150);
    link.latency(far)?;
    let bob = w.person("bob").owner_on(&build).await?;
    let t = bob.start(&build, "far", Program::Shell).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    alice.opens_session(&t).await?;
    alice.takes(&t).await?;
    // Her app passes keys on only once it hears she drives (a round trip).
    alice.drives(&t).await?;
    // Once the shell has echoed her last 4 keys where she typed them, her
    // typing shows at once, predicted, before its echo is back, and the echo
    // confirms it. The whole guess shows only until the first echo is back, so
    // while it is looked for the round trip is 1 s (under its 2 s give-up), not
    // the far link's 300 ms: a look at the app on a busy machine has a second
    // to see it. Seeing it whole at all proves it came before the echo; how
    // fast it is drawn is recorded below, never timed here.
    let looked_for = Duration::from_millis(500);
    alice.types(&t, "echo ").await?;
    alice.sees(&t, "$ echo").await?;
    link.latency(looked_for)?;
    alice.types(&t, "typed-at-once").await?;
    alice.sees_predicted(&t, "typed-at-once").await?;
    link.latency(far)?;
    alice.sees(&t, "$ echo typed-at-once").await?;
    alice.sees_nothing_predicted(&t).await?;
    alice.records_prediction_times().await?;
    alice.types(&t, "-$((40+2))\r").await?;
    alice.sees(&t, "typed-at-once-42").await?;
    prediction::burst_backspace_and_no_echo(&alice, &t, &link, far, looked_for).await?;

    // A program that echoes letters in capitals: a guess its echo doesn't
    // match is dropped, with every other, and nothing is guessed again
    // until a non-predicted key and frame move.
    alice
        .types(
            &t,
            "stty -icanon -echo; echo caps-$((1+1)); i=0; while [ $i -lt 8 ]; do c=$(dd bs=1 count=1 2>/dev/null); \
             printf %s \"$c\" | tr a-z A-Z; i=$((i+1)); done; stty sane; echo; echo caps-$((2+2))\r",
        )
        .await?;
    alice.sees(&t, "caps-2").await?;
    alice.types(&t, "1234").await?;
    alice.sees(&t, "1234").await?;
    link.latency(looked_for)?;
    alice.types(&t, "ab").await?;
    alice.sees_predicted(&t, "ab").await?;
    link.latency(far)?;
    alice.sees(&t, "1234AB").await?;
    alice.sees_nothing_predicted(&t).await?;
    alice.types(&t, "cd").await?;
    alice.sees_nothing_predicted(&t).within(Duration::ZERO).await?;
    alice.sees(&t, "1234ABCD").await?;
    alice.sees(&t, "caps-4").await?;

    // The link drops: the row says not answering, the pane keeps its
    // screen and says what happened, and keys past the bound aren't sent.
    // The keys that do go (up to 64 KiB) reach the program once it heals:
    // a program that reads and drops them (more than a shell's line holds),
    // and says when Ctrl+C has ended it.
    alice
        .types(
            &t,
            "stty -icanon -echo; echo sink-$((1+2)); \
             sh -c 'trap \"echo sink-ended-$((3*3)); exit\" INT; cat >/dev/null'\r",
        )
        .await?;
    alice.sees(&t, "sink-3").await?;
    link.partition()?;
    alice.sees_machine(&build, MachineState::NotAnswering).within(Duration::from_secs(15)).await?;
    alice.sees_note(&t, "build isn't answering").await?;
    alice.sees(&t, "typed-at-once-42").await?;
    // 9 inputs of 8 KiB: the first 8 (64 KiB, the bound) go, the 9th doesn't.
    for _ in 0..9 {
        alice.types_at_once(&t, &"x".repeat(8 << 10)).await?;
    }
    alice.sees_note(&t, "not sent").await?;

    // It heals: every line of output is there, and she still drives.
    link.heal()?;
    alice.sees_machine(&build, MachineState::Direct).within(Duration::from_secs(15)).await?;
    alice.drives(&t).await?;
    // Ctrl+C ends the program that read the keys sent into the outage
    // (they reach it as soon as build is heard again), and the shell
    // runs what she types after: typed once it has ended, so the program never
    // reads any of it.
    alice.presses("ctrl-c").await?;
    alice.sees(&t, "sink-ended-9").await?;
    alice.types(&t, "stty sane\recho healed-$((6*7))\r").await?;
    alice.sees(&t, "healed-42").await?;

    // After a longer outage (twice not answering, short of the idle
    // timeout: 20 s on the real timers) the pane is redrawn and drives
    // again without taking it (⌘J): nobody else drove meanwhile, and Bob,
    // at build, is the same person as her (D26).
    let timers = yori_proto::timers::get();
    link.partitions_for(2 * timers.not_answering).await?;
    alice.drives(&t).within(Duration::from_secs(20)).await?;
    alice.types(&t, "echo back-$((7*7))\r").await?;
    alice.sees(&t, "back-49").await?;
    Ok(())
}

/// S-053: tabs from every machine in one strip: groups, order, keys, overflow, Jump anywhere.
#[scenario(id = "S-053", tags = ["app", "network"])]
async fn tabs_from_every_machine_in_one_strip(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &studio).await?;
    w.pairs(&laptop, &build).await?;
    let sam = w.person("sam").owner_on(&studio).await?;
    let api = sam.start(&studio, "api", Program::Shell).await?;
    let bob = w.person("bob").owner_on(&build).await?;
    let deploy = bob.start(&build, "deploy", Program::Shell).await?;

    // A narrow window, so its tabs overflow the strip though each is now its
    // icon alone.
    let alice = w.person("alice").on(&laptop).sized(720, 600).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&studio, MachineState::Direct).await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    alice.opens_session(&api).await?;
    alice.opens_session(&deploy).await?;
    // Grouped by session, labelled with the machine where it isn't this one.
    alice.sees_tab_group("api · studio", 1).await?;
    alice.sees_tab_group("deploy · build", 1).await?;
    // ⌘1–9 and the next key cross groups; build's tab shows its screen at once.
    alice.presses("cmd-2").await?;
    alice.sees_the_tab_of(&studio).await?;
    // (The next tab's key differs by platform: its command, as Jump anywhere runs it.)
    alice.does("tab.next", &[]).await?;
    alice.sees_the_tab_of(&build).await?;
    // With the strip overflowing, the selected tab stays in view: at most
    // 12 terminals in an app.
    for _ in 0..8 {
        alice.does("tab.new", &[]).await?;
    }
    alice
        .sees_that("sees the selected tab in the strip, with tabs out of view", |s| {
            // `tabs[].in_view`: wholly in the strip's view.
            let tabs = s["tabs"].as_array().cloned().unwrap_or_default();
            tabs.iter().any(|t| t["shown"] == true && t["in_view"] == true)
                && tabs.iter().any(|t| t["in_view"] == false)
        })
        .await?;
    // Jump anywhere finds a tab on another machine.
    alice.does("jump", &[]).await?;
    alice.presses("d").await?;
    alice
        .sees_that("finds deploy on build in Jump anywhere", |s| {
            s["jump"]["items"]
                .as_array()
                .is_some_and(|i| i.iter().any(|i| i["kind"] == "tab" && i["title"] == "deploy"))
        })
        .await?;
    Ok(())
}

/// S-054: shared with you: join, watch, no files or git, removed.
#[scenario(id = "S-054", tags = ["app", "cli", "network"])]
async fn shared_with_you(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let kai_box = w.machine("kai-box").await?;
    // Kai, at kai-box (a protocol person: removing a member is his
    // daemon's `Untrust`, which the harness sends as `yori trust rm` does).
    let kai = w.person("kai").owner_on(&kai_box).await?;
    let t = kai.start(&kai_box, "pair", Program::Shell).await?;
    kai.attach(&t).await?;
    let invite = kai.invites(&t, Role::Viewer).await?;
    // Alice joins at the command line, from her laptop.
    let at_the_cli = w.person("alice").cli().on(&laptop).joins_with(&invite, &t).await?;
    at_the_cli.is_watching(&t).await?;

    // The session appears under "Shared with you"; she watches Kai drive.
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    // Kai-box's session opens once it answers.
    alice.sees_machine(&kai_box, MachineState::Direct).await?;
    alice
        .sees_that("sees pair under Shared with you", |s| {
            s["sidebar"]["shared"].as_array().is_some_and(|a| a.iter().any(|r| r["name"] == "pair"))
        })
        .await?;
    alice.opens_session(&t).await?;
    kai.types(&t, "echo from-kai-$((40+2))\r").await?;
    alice.sees(&t, "from-kai-42").await?;
    alice.is_watching(&t).await?;
    // She can't browse kai-box's files or see its branch.
    alice.tries_to_open_file(&kai_box, "notes.txt").await?;
    alice.sees_message("only an owner").await?;
    alice.sees_pane_bar(&t, None, None).await?;

    // Kai removes her: the row goes, and her pane says her access was removed.
    kai.removes_member(&at_the_cli).await?;
    alice.sees_note(&t, "removed").await?;
    alice
        .sees_that("no longer sees pair shared", |s| {
            s["sidebar"]["shared"].as_array().is_some_and(|a| !a.iter().any(|r| r["name"] == "pair"))
        })
        .await?;
    // Said, not "offline", and not dialed again: kai-box no longer trusts
    // this machine, her pane is detached rather than reconnecting, and her
    // window at the command line ended saying so.
    alice.sees_machine(&kai_box, MachineState::NotTrusted).await?;
    alice
        .sees_that("sees her pane of pair detached, not reconnecting", |s| {
            s["panes"].as_array().is_some_and(|p| {
                p.iter().any(|p| p["state"] == "detached" && p["note"].as_str().is_some_and(|n| n.contains("removed")))
            })
        })
        .await?;
    at_the_cli.sees_the_window_end_saying(&t, "your access to kai-box was removed").await?;
    Ok(())
}

/// S-059: agents across machines in the sidebar.
#[scenario(id = "S-059", tags = ["app", "network"])]
async fn agents_across_machines_in_the_sidebar(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &studio).await?;
    w.pairs(&laptop, &build).await?;
    let sam = w.person("sam").owner_on(&studio).await?;
    let one = sam.start(&studio, "review", Program::Shell).await?;
    sam.attach(&one).await?;
    sam.types(&one, "yori-fake-agent\r").await?;
    sam.sees(&one, "fake agent ready").await?;
    // On build the agent is the terminal's own program, so when it ends
    // the terminal ends with it.
    let bob = w.person("bob").owner_on(&build).await?;
    let two = bob.start(&build, "fix", Program::FakeAgent).await?;
    bob.attach(&two).await?;
    bob.sees(&two, "fake agent ready").await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    // Both show in the agents section with their icons, each saying where it runs.
    alice.sees_agent_row("yori-fake-agent", &studio, "running").await?;
    alice.sees_agent_row("yori-fake-agent", &build, "running").await?;
    alice
        .sees_that("sees each with its mark and where it runs", |s| {
            s["sidebar"]["agents"].as_array().is_some_and(|a| {
                a.len() == 2
                    && a.iter().all(|a| a["mark"] == "Y")
                    && a.iter().any(|a| a["place"].as_str().is_some_and(|p| p.ends_with(" · studio")))
                    && a.iter().any(|a| a["place"].as_str().is_some_and(|p| p.ends_with(" · build")))
            })
        })
        .await?;
    // Clicking one goes to its pane, which drives it with Bob: both are
    // build's owners, one person (D26).
    alice.clicks("Agent yori-fake-agent on build").await?;
    alice.drives(&two).await?;
    // When one exits, its row says so.
    bob.types(&two, "\x03").await?;
    alice.sees_agent_row("yori-fake-agent", &build, "exited").await?;
    Ok(())
}
