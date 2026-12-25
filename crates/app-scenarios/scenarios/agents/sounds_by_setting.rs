//! Which agents sound: the `notify` setting's, pane or not.

use crate::prelude::*;

/// S-136: agents sound by the notify setting, pane or not: yours and those you drive with no pane, another's only under "all", a helper's finish silent while its parent runs, one sound per change with a pane, and none under "off".
// Ben runs the stand-in agent on the
// laptop. He is an owner of the laptop by a device key, as Alice is by its
// socket, so the daemon counts them as one person: his agent is hers.
// Her app has no pane for it. Already asking when her app opens, it
// sounds nothing; answered, its turn ending plays "finished"; asking and
// finishing again are silent until she has seen it, which her `yori
// attach` window on the laptop does as it attaches; its next turn sounds.
// The agent's helper finishing is silent while the agent runs; asking
// sounds. With the agent in a pane she views, a turn sounds once though
// the listing says it too. Kai, an editor of the session from kai-box,
// runs his own agent there: its turn is silent under "mine" and sounds
// under "all". Under "off", the agent's pane is silent too.
// `sounds.played` counts what the app asked the OS for (the harness can't
// hear); the agents section, from the listing, is the step to wait on
// before saying no sound came.
#[scenario(id = "S-136", tags = ["app", "network"])]
async fn agents_sound_by_the_notify_setting_pane_or_not(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let kai_box = w.machine("kai-box").await?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let agent = ben.start(&laptop, "agent", Program::ReportingAgent).await?;
    ben.attach(&agent).await?;
    ben.sees(&agent, "fake agent status: answered").await?;
    ben.types(&agent, "ask permission\r").await?;
    ben.sees(&agent, "fake agent asked: permission").await?;
    let (needs_you, finished) =
        if cfg!(target_os = "macos") { ("Blow", "Glass") } else { ("dialog-warning", "complete") };

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.focuses_window(true).await?;
    // Already asking when her app first hears of it: nothing.
    alice.sees_agent_shown(&agent, "needs you").await?;
    alice.sees_sounds_played(0, None).await?;

    // Hers, with no pane: answered, its turn ends, "finished".
    ben.types(&agent, "y\r").await?;
    ben.sees(&agent, "fake agent was answered").await?;
    alice.sees_agent_shown(&agent, "finished").await?;
    alice.sees_sounds_played(1, Some(finished)).await?;
    // Until she has seen it, silent.
    ben.types(&agent, "ask permission\r").await?;
    ben.sees(&agent, "fake agent asked: permission").await?;
    alice.sees_agent_shown(&agent, "needs you").await?;
    alice.sees_sounds_played(1, None).await?;
    ben.types(&agent, "y\r").await?;
    alice.sees_agent_shown(&agent, "finished").await?;
    alice.sees_sounds_played(1, None).await?;
    // Seen at her command line (its socket: her person, D26), then left:
    // its next turn sounds again.
    let at_cli = w.person("alicecli").cli().owner_on(&laptop).await?;
    at_cli.attach(&agent).await?;
    alice.sees_agent_shown(&agent, "idle").await?;
    at_cli.detach(&agent).await?;
    ben.types(&agent, "go\r").await?;
    alice.sees_agent_shown(&agent, "finished").await?;
    alice.sees_sounds_played(2, Some(finished)).await?;

    // Her agent's helper: finishing is the agent's to wait on; asking sounds.
    ben.types(&agent, "helper --name t -- yori-fake-agent status\r").await?;
    ben.sees(&agent, "fake agent ran: 0").await?;
    let helper = agent.named_in_session("t");
    // With no pane it is in the agents section only while it needs her.
    alice.hears_agent_listed(&helper, "idle").await?;
    // Typed into as an agent types (`yori send`), so nobody drives it.
    let within = Duration::from_secs(30);
    laptop.yori(&["send", "agent/t", "go"], within).await?.exited(0)?;
    alice.hears_agent_listed(&helper, "finished").await?;
    alice.sees_sounds_played(2, None).await?;
    laptop.yori(&["send", "agent/t", "ask question"], within).await?.exited(0)?;
    alice.sees_agent_shown(&helper, "needs you").await?;
    alice.sees_sounds_played(3, Some(needs_you)).await?;

    // In a pane she views: one sound for a turn, though its listing says it too.
    alice.opens_session(&agent).await?;
    alice.goes_to_the_pane_of(&agent).await?;
    ben.types(&agent, "go\r").await?;
    alice.sees_agent_state(&agent, Some("done"), 4).await?;
    alice.sees_agent_shown(&agent, "idle").await?;
    alice.sees_sounds_played(4, Some(finished)).await?;

    // Kai's own agent in her session: silent under "mine", heard under "all".
    let invite = ben.invites(&agent, Role::Editor).await?;
    let kai = w.person("kai").on(&kai_box).joins_with(&invite, &agent).await?;
    let kais = kai.starts_another(&agent, Program::ReportingAgent).await?;
    kai.attach(&kais).await?;
    kai.sees(&kais, "fake agent status: answered").await?;
    kai.types(&kais, "go\r").await?;
    kai.sees(&kais, "fake agent done: go").await?;
    alice.sees_agent_shown(&kais, "finished").await?;
    alice.sees_sounds_played(4, None).await?;
    alice.sets_setting("notify", "all").await?;
    kai.types(&kais, "go\r").await?;
    alice.sees_sounds_played(5, Some(finished)).await?;

    // "off", from the settings tab's Notifications row: not even a pane's.
    alice.does("settings.open", &[]).await?;
    alice.clicks("Settings: Agents & sounds").await?;
    alice.scrolls_to("Notifications: Off").await?;
    alice.clicks("Notifications: Off").await?;
    alice.sees_that("sees notifications off", |s| s["settings"]["values"]["notify"] == "off").await?;
    alice.goes_to_the_pane_of(&agent).await?;
    ben.types(&agent, "go\r").await?;
    alice.sees_agent_state(&agent, Some("done"), 5).await?;
    alice.sees_agent_shown(&agent, "idle").await?;
    alice.sees_sounds_played(5, None).await?;
    Ok(())
}
