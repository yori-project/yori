//! What an agent reports about itself, in the app: the sound and tab mark it
//! makes, and each person's own seen turn.

use crate::prelude::*;

/// S-071: "needs you" and "finished" sound and mark the tab; a reporter's bell is silent but marks; `agent_sound_repeat`, `"off"` and the Sounds switch.
// Ben runs the stand-in agent and a
// shell on the laptop, and Alice has both open in her app, one tab each,
// viewing the shell's. A turn of the agent's ending plays "finished" and
// marks its tab; until she has seen it, its next sounds are silent (the
// default, "once until seen"); seen, entering "needs you" plays that. A
// sub-task's records never sound. The agent's bell marks its tab but makes
// no sound, while the shell's bell still does. With
// `agent_sound_repeat = "every"` each change sounds; a sound set to
// `"off"` marks without sounding; and the settings tab's Sounds switch
// turned off silences a bell, which still marks. `sounds.played` counts what the app asked the OS for
// (the harness can't hear).
#[scenario(id = "S-071", tags = ["app"])]
async fn an_agent_needing_you_or_finishing_sounds_and_marks_its_tab(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let agent = ben.start(&laptop, "agent", Program::ReportingAgent).await?;
    let shell = ben.start(&laptop, "shell", Program::Shell).await?;
    ben.attach(&agent).await?;
    ben.attach(&shell).await?;
    ben.sees(&agent, "fake agent status: answered").await?;
    let (needs_you, finished, bell) =
        if cfg!(target_os = "macos") { ("Blow", "Glass", "Glass") } else { ("dialog-warning", "complete", "complete") };

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(&agent).await?;
    alice.opens_session(&shell).await?;
    alice.focuses_window(true).await?;
    alice.goes_to_the_pane_of(&shell).await?;
    // How it was on opening never sounds.
    alice.sees_agent_state(&agent, Some("idle"), 0).await?;
    alice.sees_sounds_played(0, None).await?;

    // A turn ends: "finished", and its tab marked.
    ben.types(&agent, "report state=working\r").await?;
    ben.types(&agent, "report state=done\r").await?;
    alice.sees_agent_state(&agent, Some("done"), 1).await?;
    alice.sees_sounds_played(1, Some(finished)).await?;
    alice.sees_bell_mark(&agent, true).await?;
    alice.sees_bell_mark(&shell, false).await?;
    // Until she has seen it, silent (the default): a turn, and a block.
    ben.types(&agent, "report state=working\r").await?;
    ben.types(&agent, "report state=blocked:kind=permission\r").await?;
    alice.sees_agent_state(&agent, Some("blocked"), 2).await?;
    alice.sees_sounds_played(1, None).await?;

    // Seen, the mark goes; entering "needs you" sounds again, in front of
    // her too, with no mark.
    alice.goes_to_the_pane_of(&agent).await?;
    alice.sees_bell_mark(&agent, false).await?;
    alice.goes_to_the_pane_of(&shell).await?;
    alice.goes_to_the_pane_of(&agent).await?;
    ben.types(&agent, "report state=working\r").await?;
    ben.types(&agent, "report state=error\r").await?;
    alice.sees_agent_state(&agent, Some("error"), 3).await?;
    alice.sees_sounds_played(2, Some(needs_you)).await?;
    alice.sees_bell_mark(&agent, false).await?;

    // A sub-task's records never sound.
    alice.goes_to_the_pane_of(&shell).await?;
    alice.goes_to_the_pane_of(&agent).await?;
    ben.types(&agent, "report state=blocked:id=tests\r").await?;
    ben.types(&agent, "report state=done:id=tests\r").await?;
    ben.sees(&agent, "fake agent reported: state=done:id=tests").await?;
    alice.sees_agent_state(&agent, Some("error"), 3).await?;
    alice.sees_sounds_played(2, None).await?;

    // The agent's bell marks its tab and stays silent; the shell's
    // still sounds.
    alice.goes_to_the_pane_of(&shell).await?;
    ben.types(&agent, "bell\r").await?;
    alice.sees_bells(&agent, 1).await?;
    alice.sees_sounds_played(2, None).await?;
    alice.sees_bell_mark(&agent, true).await?;
    ben.types(&shell, "printf '\\a'\r").await?;
    alice.sees_bells(&shell, 1).await?;
    alice.sees_sounds_played(3, Some(bell)).await?;

    // Every time: each change sounds, seen or not.
    alice.sets_setting("agent_sound_repeat", "every").await?;
    ben.types(&agent, "report state=working\r").await?;
    ben.types(&agent, "report state=done\r").await?;
    alice.sees_agent_state(&agent, Some("done"), 4).await?;
    alice.sees_sounds_played(4, Some(finished)).await?;
    // A sound that's off marks, and is silent.
    alice.sets_setting("needs_you_sound", "off").await?;
    alice.goes_to_the_pane_of(&agent).await?;
    alice.goes_to_the_pane_of(&shell).await?;
    ben.types(&agent, "report state=blocked:kind=question\r").await?;
    alice.sees_agent_state(&agent, Some("blocked"), 4).await?;
    alice.sees_sounds_played(4, None).await?;
    alice.sees_bell_mark(&agent, true).await?;

    // The settings tab's one Sounds switch, scrolled to as it
    // may be below the fold: off, a bell marks, silently.
    alice.does("settings.open", &[]).await?;
    alice.clicks("Settings: Agents & sounds").await?;
    alice.scrolls_to("Sounds: on").await?;
    alice.clicks("Sounds: on").await?;
    alice.sees_that("sees sounds turned off", |s| s["settings"]["values"]["sounds"] == false).await?;
    ben.types(&shell, "printf '\\a'\r").await?;
    alice.sees_bells(&shell, 2).await?;
    alice.sees_sounds_played(4, None).await?;
    Ok(())
}

/// S-072: seen per person: a finished turn seen on one of a person's devices is seen on all of theirs, and on nobody else's; kept across a restart; a `yori attach` window sees too.
// Alice's agent on her server studio,
// in session `api`, which Kai joined as an editor. Three apps: Alice's on
// her laptop (studio's device), Alice's on studio itself (its own socket:
// the same person, D26) and Kai's on kai-box; each has `api` open, and
// shows another tab; and a subscription of Kai's (kai-box's key) records
// every seen turn it is told. A turn ends: all three show it Finished, and studio's
// app marks its tab. Alice views its tab on her laptop: within 2 s studio's
// app shows it Idle and its mark goes, while Kai's still shows Finished;
// Kai's own subscription was never told anyone saw it. Studio's daemon
// restarts: the same. Alice's `yori attach` window on studio, attached
// while her apps show other tabs, sees the next turn for her (its window
// counts as focused: the harness's terminal sends no focus reports). Kai
// views it: his Idle, told to his subscription too.
#[scenario(id = "S-072", tags = ["app", "protocol", "network", "restart", "cli"])]
async fn a_finished_turn_is_seen_per_person(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    let soon = Duration::from_secs(2);
    w.pairs(&laptop, &studio).await?;
    let at_laptop = w.person("alice").on(&laptop).connects_to(&studio).await?;
    let agent = at_laptop.start(&studio, "api", Program::ReportingAgent).await?;
    let notes = at_laptop.start(&studio, "notes", Program::Shell).await?;
    at_laptop.attach(&agent).await?;
    at_laptop.sees(&agent, "fake agent status: answered").await?;
    // Kai joins at his command line on kai-box (so kai-box dials studio),
    // and closes the window it opened before any turn ends. His other
    // client, a subscription with kai-box's key (the same person), joins
    // with a second key code.
    let invite = at_laptop.invites(&agent, Role::Editor).await?;
    let kai_at_cli = w.person("kai").cli().on(&kai_box).joins_with(&invite, &agent).await?;
    kai_at_cli.detach(&agent).await?;
    let again = at_laptop.invites(&agent, Role::Editor).await?;
    let kai_sub = w.person("kaisub").on(&kai_box).joins_with(&again, &agent).await?;
    kai_sub.subscribes(&studio).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    let at_studio = w.person("alice").on(&studio).app().await?;
    let kai = w.person("kai").on(&kai_box).app().await?;
    for app in [&alice, &at_studio, &kai] {
        app.opens_app().await?;
    }
    alice.sees_machine(&studio, MachineState::Direct).await?;
    kai.sees_machine(&studio, MachineState::Direct).await?;
    for app in [&alice, &at_studio] {
        app.opens_session(&agent).await?;
        app.opens_session(&notes).await?;
        app.focuses_window(true).await?;
        app.goes_to_the_pane_of(&notes).await?;
    }
    kai.opens_session(&agent).await?;
    // Kai is in another program: nothing of his is viewed.
    kai.focuses_window(false).await?;

    // A turn ends: Finished for all three, and studio's app marks its tab.
    at_laptop.types(&agent, "report state=working\r").await?;
    at_laptop.types(&agent, "report state=done\r").await?;
    for app in [&alice, &at_studio, &kai] {
        app.sees_agent_shown(&agent, "finished").await?;
    }
    at_studio.sees_bell_mark(&agent, true).await?;
    kai_sub.is_told_agent(&agent, Some(AgentState::Done), None, 1).await?;

    // Alice views it on her laptop: seen on studio's app too, not Kai's.
    alice.goes_to_the_pane_of(&agent).await?;
    at_studio.sees_agent_shown(&agent, "idle").within(soon).await?;
    at_studio.sees_bell_mark(&agent, false).within(soon).await?;
    alice.sees_agent_shown(&agent, "idle").await?;
    kai.sees_agent_shown(&agent, "finished").await?;
    kai_sub.is_told_seen(&agent, 0).await?;
    kai_sub.was_never_told_it_seen(&agent)?;

    // Studio's daemon restarts onto a new build: the same, kept by studio
    // (her apps show another tab meanwhile, so neither says it again).
    alice.goes_to_the_pane_of(&notes).await?;
    studio.restarts_onto_a_new_build().await?;
    kai_sub.reconnects_to(&studio).await?;
    kai_sub.subscribes(&studio).await?;
    kai_sub.is_told_agent(&agent, Some(AgentState::Done), None, 1).await?;
    kai_sub.is_told_seen(&agent, 0).await?;
    for app in [&alice, &at_studio] {
        app.sees_agent_shown(&agent, "idle").await?;
    }
    kai.sees_agent_shown(&agent, "finished").await?;

    // Her `yori attach` window on studio sees the next turn for her,
    // while both her apps show another tab.
    // Alice at studio's command line: its socket, her person there (D26).
    let at_cli = w.person("alicecli").cli().owner_on(&studio).await?;
    at_cli.attach(&agent).await?;
    at_cli.sees(&agent, "fake agent").await?;
    at_cli.types(&agent, "report state=working\r").await?;
    at_cli.types(&agent, "report state=done\r").await?;
    at_cli.sees(&agent, "fake agent reported: state=done").await?;
    kai_sub.is_told_agent(&agent, Some(AgentState::Done), None, 2).await?;
    // Every app is told the turn (each has its pane), and only hers see it.
    for app in [&alice, &at_studio, &kai] {
        app.sees_agent_state(&agent, Some("done"), 2).await?;
    }
    for app in [&alice, &at_studio] {
        app.sees_agent_shown(&agent, "idle").within(soon).await?;
    }
    kai.sees_agent_shown(&agent, "finished").await?;
    kai_sub.was_never_told_it_seen(&agent)?;

    // Kai views it: his Idle, on his other client too.
    kai.focuses_window(true).await?;
    kai.goes_to_the_pane_of(&agent).await?;
    kai.sees_agent_shown(&agent, "idle").within(soon).await?;
    kai_sub.is_told_seen(&agent, 2).within(soon).await?;
    alice.sees_agent_shown(&agent, "idle").await?;
    Ok(())
}
