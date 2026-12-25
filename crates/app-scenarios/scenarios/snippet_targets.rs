//! Where snippets run: on a machine of their own, in a shell or an agent, in
//! the pane in front or in a new tab.

use super::app::kai_edits_api;
use super::snippets::{alice_at_a_shell, has_snippets, opens_the_snippets_section};
use crate::prelude::*;

/// The file's entry for a snippet called `name`, with `targeting` its other
/// keys, each on a line.
fn entry(name: &str, command: &str, targeting: &str) -> String {
    let id = name.to_lowercase();
    format!("[[snippet]]\nid = \"{id}\"\nname = \"{name}\"\ncommand = '''{command}'''\n{targeting}\n")
}

/// S-201: a snippet made in Settings for a shell on another machine opens a session there, in its home folder, and runs in place once the keyboard is there.
// Alice picks build and Shell in the form's lists. The file has build's
// fingerprint, never its name. From her shell on laptop, Jump anywhere says
// where Enter would run it, and that is where it runs: laptop's shell hears
// nothing. Picked again with that new tab in front, it runs there and opens
// nothing more.
#[scenario(id = "S-201", tags = ["app", "network"])]
async fn a_snippet_for_a_shell_on_another_machine_runs_there(w: &mut World) -> Result<()> {
    let build = w.machine("build").await?;
    let (laptop, alice, work) = alice_at_a_shell(w).await?;
    w.pairs(&laptop, &build).await?;
    alice.sees_machine(&build, MachineState::Direct).await?;

    let command = "echo at-$(basename \"$HOME\")-$((40+2))";
    opens_the_snippets_section(&alice).await?;
    alice.clicks("New snippet").await?;
    alice.types_in_the_snippet_form("Where").await?;
    for pick in ["Machine: Current machine", "Machine option: build", "Target: Focused pane", "Target option: Shell"] {
        alice.clicks(pick).await?;
    }
    alice.sees_that("sees where it runs in the form", |s| s["snippets"]["form"]["target"] == "shell").await?;
    // Target, then the switch beside it, then Command.
    alice.presses("tab").await?;
    alice.presses("tab").await?;
    alice.types_in_the_snippet_form(command).await?;
    alice.sees_the_snippet_form("Where", command).await?;
    alice.presses("cmd-enter").await?;
    alice.sees_snippets(&[("Where", command)]).await?;
    let file = alice.snippets_file()?;
    let key = file.lines().find_map(|line| line.strip_prefix("machine = \"")?.strip_suffix('"')).unwrap_or_default();
    anyhow::ensure!(key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit()), "no fingerprint in:\n{file}");
    anyhow::ensure!(file.contains("target = \"shell\"\n") && !file.contains("new_tab"), "{file}");

    alice.goes_to_the_pane_of(&work).await?;
    alice.sees_enter_would("Where", "run in new shell on build").await?;
    alice.picks_the_snippet("Where").await?;
    alice.sees_that("sees Jump anywhere closed", |s| s["jump"].is_null()).await?;
    alice.sees_in_front(&build, "at-build-42").await?;
    alice.sees_panes_open(3).await?;

    alice.types_in_front("clear\r").await?;
    alice.picks_the_snippet("Where").await?;
    alice.sees_in_front(&build, "at-build-42").await?;
    alice.sees_panes_open(3).await?;
    alice.goes_to_the_pane_of(&work).await?;
    alice.never_sees_on_the_pane(&work, "at-").await
}

/// S-202: a snippet's new shell tab has what the login shell sets up, and is a shell to go on in once the command ends or Ctrl+C stops it.
// `greet` is only in `.profile`. The pane in front runs an agent, so a snippet
// for a shell opens a tab beside it and the agent hears nothing. The second
// always opens one, though a shell is in front.
#[scenario(id = "S-202", tags = ["app"])]
async fn a_snippets_new_shell_tab_can_be_gone_on_in(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    std::fs::write(laptop.home().join(".profile"), "PS1='$ '\ngreet() { echo \"hello-$1\"; }\n")?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let agent = ben.start(&laptop, "agent", Program::FakeAgent).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(&agent).await?;
    alice.goes_to_the_pane_of(&agent).await?;
    let wait = "echo waiting-$((1+1)); sleep 600";
    let file = entry("Greet", "greet $((6*7))", "target = \"shell\"")
        + &entry("Wait", wait, "target = \"shell\"\nnew_tab = true");
    has_snippets(&alice, &file, &[("Greet", "greet $((6*7))"), ("Wait", wait)]).await?;

    alice.sees_enter_would("Greet", "run in new shell on laptop").await?;
    alice.picks_the_snippet("Greet").await?;
    alice.sees_in_front(&laptop, "hello-42").await?;
    alice.types_in_front("greet again-$((2+2))\r").await?;
    alice.sees_in_front(&laptop, "hello-again-4").await?;
    alice.sees_panes_open(3).await?;

    alice.picks_the_snippet("Wait").await?;
    alice.sees_panes_open(4).await?;
    alice.sees_in_front(&laptop, "waiting-2").await?;
    alice.presses("ctrl-c").await?;
    alice.types_in_front("greet after-$((3+3))\r").await?;
    alice.sees_in_front(&laptop, "hello-after-6").await?;
    // Ctrl+C is the shell's own again: it stops what she runs, not the tab.
    alice.types_in_front("sleep 600\r").await?;
    alice.presses("ctrl-c").await?;
    alice.types_in_front("greet still-$((4+4))\r").await?;
    alice.sees_in_front(&laptop, "hello-still-8").await?;

    alice.goes_to_the_pane_of(&agent).await?;
    alice.never_sees_on_the_pane(&agent, "greet").await
}

/// S-203: a snippet for a machine that is unknown, shared, not answering or one of two of that name is refused saying which, and nothing opens or runs later.
#[scenario(id = "S-203", tags = ["app", "network"])]
async fn a_snippet_for_a_machine_it_cant_run_on_is_refused(w: &mut World) -> Result<()> {
    let (_studio, api, alice, kai) = kai_edits_api(w).await?;
    let there = entry("Shared", "echo ran-$((5+5))", "machine = \"studio\"\ntarget = \"shell\"");
    has_snippets(&kai, &there, &[("Shared", "echo ran-$((5+5))")]).await?;
    kai.goes_to_the_pane_of(&api).await?;
    kai.picks_the_snippet("Shared").await?;
    kai.is_refused_the_snippet("can't start a terminal on shared machine").await?;
    kai.sees_panes_open(2).await?;
    alice.never_sees_on_the_pane(&api, "ran-").await?;

    let desk = w.machine("desk").await?;
    let build = w.machine("build").await?;
    w.pairs(&desk, &build).await?;
    let bob = w.person("bob").cli().owner_on(&desk).await?;
    let here = bob.start(&desk, "here", Program::Shell).await?;
    let ann = w.person("ann").on(&desk).app().await?;
    ann.opens_app().await?;
    ann.sees_machine(&build, MachineState::Direct).await?;
    ann.opens_session(&here).await?;
    ann.goes_to_the_pane_of(&here).await?;
    let file =
        entry("Nowhere", "echo ran-1", "machine = \"attic\"") + &entry("There", "echo ran-2", "machine = \"build\"");
    has_snippets(&ann, &file, &[("Nowhere", "echo ran-1"), ("There", "echo ran-2")]).await?;
    ann.picks_the_snippet("Nowhere").await?;
    ann.is_refused_the_snippet("no machine is called `attic`").await?;

    let link = w.net().between(&desk, &build)?;
    link.partition()?;
    ann.sees_machine(&build, MachineState::NotAnswering).within(Duration::from_secs(15)).await?;
    ann.picks_the_snippet("There").await?;
    ann.is_refused_the_snippet("build isn't answering").await?;
    link.heal()?;
    ann.sees_machine(&build, MachineState::Direct).within(Duration::from_secs(15)).await?;

    // `desk` is then both the machine she is at and the one that was build.
    bob.renames_at_the_command_line("build", "desk").await?;
    let twice = entry("Which", "echo ran-3", "machine = \"desk\"");
    has_snippets(&ann, &twice, &[("Which", "echo ran-3")]).await?;
    ann.sees_that("sees two machines called desk", |s| {
        s["sidebar"]["machines"].as_array().is_some_and(|m| m.iter().filter(|m| m["name"] == "desk").count() == 2)
    })
    .await?;
    ann.picks_the_snippet("Which").await?;
    ann.is_refused_the_snippet("2 machines are called `desk`").await?;

    ann.sees_panes_open(2).await?;
    ann.never_sees_on_the_pane(&here, "ran-").await
}

/// S-204: a snippet for an agent starts it with the command as its prompt, or types into the one in front, and is refused where that one waits for an answer or can't take a prompt at its start.
// The stand-in shows its arguments. `status` is one word, so it comes with a
// space after it, or a program could take it for one of its own commands.
#[scenario(id = "S-204", tags = ["app"])]
async fn a_snippet_for_an_agent_starts_it_or_types_into_the_one_in_front(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    has_the_prompted_agent(&laptop)?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let work = ben.start(&laptop, "work", Program::Shell).await?;
    let asking = ben.start(&laptop, "asking", Program::ReportingAgent).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(&work).await?;
    alice.goes_to_the_pane_of(&work).await?;
    let prompted = format!("target = \"{PROMPTED_AGENT}\"");
    let file = entry("Status", "status", &prompted)
        + &entry("Review", "look at this\n-then that", &format!("{prompted}\nnew_tab = true"))
        + &entry("Asks", "carry on", "target = \"yori-fake-agent\"");
    let snippets = [("Status", "status"), ("Review", "look at this\n-then that"), ("Asks", "carry on")];
    has_snippets(&alice, &file, &snippets).await?;

    alice.sees_enter_would("Status", "start yori-told-agent on laptop").await?;
    alice.picks_the_snippet("Status").await?;
    for line in ["[--]", "[status ]", "prompted agent ready"] {
        alice.sees_in_front(&laptop, line).await?;
    }
    alice.sees_panes_open(3).await?;
    alice.picks_the_snippet("Status").await?;
    alice.sees_in_front(&laptop, "prompted agent heard: status").await?;
    alice.sees_panes_open(3).await?;

    alice.picks_the_snippet("Review").await?;
    alice.sees_panes_open(4).await?;
    for line in ["[--]", "[look at this", "-then that]"] {
        alice.sees_in_front(&laptop, line).await?;
    }

    // The other agent has no way to be given a prompt at its start.
    alice.picks_the_snippet("Asks").await?;
    alice.is_refused_the_snippet("can't be started with a prompt").await?;
    alice.opens_session(&asking).await?;
    alice.goes_to_the_pane_of(&asking).await?;
    alice.sees(&asking, "fake agent status: answered").await?;
    alice.types(&asking, "report state=blocked:kind=permission\r").await?;
    alice.sees_agent_state(&asking, Some("blocked"), 0).await?;
    alice.picks_the_snippet("Asks").await?;
    alice.is_refused_the_snippet("waiting for your answer first").await?;
    alice.types(&asking, "report state=idle\r").await?;
    alice.sees_agent_state(&asking, Some("idle"), 0).await?;
    alice.never_sees_on_the_pane(&asking, "carry on").await?;
    alice.picks_the_snippet("Asks").await?;
    alice.sees(&asking, "fake agent heard: carry on").await?;
    alice.sees_panes_open(5).await
}

/// S-205: a snippet whose file says it runs elsewhere, changed while Jump anywhere has it selected, is no longer selected: Enter runs nothing.
#[scenario(id = "S-205", tags = ["app"])]
async fn a_snippet_retargeted_under_the_keys_is_deselected(w: &mut World) -> Result<()> {
    let (laptop, alice, work) = alice_at_a_shell(w).await?;
    let command = "echo moved-$((7+7))";
    let snippets = [("Moving", command)];
    has_snippets(&alice, &entry("Moving", command, ""), &snippets).await?;

    for targeting in ["target = \"shell\"", "target = \"shell\"\nnew_tab = true", "machine = \"laptop\""] {
        alice.selects_the_snippet("Moving").await?;
        alice.leaves_in_the_snippets_file(&entry("Moving", command, targeting)).await?;
        alice
            .sees_that("sees it listed still, not selected", |s| {
                let listed = s["jump"]["items"].as_array().is_some_and(|i| i.iter().any(|i| i["title"] == "Moving"));
                listed && s["jump"]["selected"].is_null()
            })
            .await?;
        alice.presses("enter").await?;
        alice.sees_that("sees Jump anywhere still open", |s| s["jump"].is_object()).await?;
        alice.presses("escape").await?;
    }
    alice.sees_panes_open(2).await?;
    alice.never_sees_on_the_pane(&work, "moved-").await?;

    // Picked as it is now, it runs.
    alice.picks_the_snippet("Moving").await?;
    alice.sees_in_front(&laptop, "moved-14").await?;
    alice.sees_panes_open(2).await
}

/// S-206: with an ended terminal in front, a snippet that says nothing of where it runs is refused as ever, and one for a shell opens a tab.
#[scenario(id = "S-206", tags = ["app"])]
async fn a_plain_snippet_never_opens_a_tab(w: &mut World) -> Result<()> {
    let (laptop, alice, work) = alice_at_a_shell(w).await?;
    let file =
        entry("Plain", "echo plain-$((1+2))", "") + &entry("Targeted", "echo targeted-$((3+4))", "target = \"shell\"");
    has_snippets(&alice, &file, &[("Plain", "echo plain-$((1+2))"), ("Targeted", "echo targeted-$((3+4))")]).await?;
    alice.types(&work, "exit\r").await?;
    alice.sees_note(&work, "exited").await?;

    alice.picks_the_snippet("Plain").await?;
    alice.is_refused_the_snippet("exited").await?;
    alice.sees_panes_open(2).await?;

    alice.picks_the_snippet("Targeted").await?;
    alice.sees_in_front(&laptop, "targeted-7").await?;
    alice.sees_panes_open(3).await?;
    // The shell now in front takes the plain one.
    alice.picks_the_snippet("Plain").await?;
    alice.sees_in_front(&laptop, "plain-3").await
}
