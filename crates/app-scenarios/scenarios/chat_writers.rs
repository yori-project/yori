//! Who may write in a session's chat, and from where: everyone with a role,
//! Viewers too, once let in; at the command line as in the app; from inside a
//! terminal only one this machine's own user started, marked as from it; and
//! the session's history records none of it.

use crate::prelude::*;

/// S-127: `yori chat` reads and sends; from inside a terminal only one this machine's own user started, marked as from it; nothing reaches the session history; the app's unread count and notification.
// At the command line, and Kai's app: Alice sends; Kai, let in by studio's own device, is offered
// the chat, reads nothing of it, and accepts; he reads it with
// `--json`, as data, by name and fingerprint. In her own terminal on studio, which she started as
// studio's own user, Alice's agent sends with `yori chat`: it goes, marked
// as from that terminal by its title. In a terminal Kai started on
// studio, `yori chat` is refused in words saying why: his keys aren't on
// studio. `yori history` records nothing of the chat. Kai's app, on the
// same home, opens the chat and reads what was said; collapsed, Alice's
// next message is an unread count and a notification "studio in pair";
// opened again it is read, and both go.
#[scenario(id = "S-127", tags = ["chat", "network", "cli", "app"])]
async fn yori_chat_reads_and_sends_and_from_a_terminal_only_its_own_users(w: &mut World) -> Result<()> {
    let studio = w.machine("studio").await?;
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").cli().owner_on(&studio).await?;
    let t = alice.start(&studio, "pair", Program::Shell).await?;
    alice.follows_the_chat(&t).await?;
    let invite = alice.invites(&t, Role::Editor).await?;
    let kai = w.person("kai").cli().on(&laptop).joins_with(&invite, &t).await?;
    kai.follows_the_chat(&t).await?;

    alice.says_in_the_chat(&t, "from the command line").await?;
    kai.is_offered_the_chat_by_its_machine(&t, &studio, &["from the command line"]).await?;
    kai.accepts_the_machines_offer(&t, &studio).await?;
    kai.sees_in_the_chat(&t, "from the command line").await?;
    let read = kai.reads_the_chat(&t).await?;
    anyhow::ensure!(read.code == Some(0), "{}", read.stderr);
    let message = read.entries.iter().find(|e| e["text"] == "from the command line");
    let sender = message.map(|e| e["sender"].clone()).unwrap_or_default();
    let studio_print = studio.device_key()?.public().fingerprint().hex();
    anyhow::ensure!(sender["fingerprint"] == studio_print.as_str() && sender["name"] == "studio", "{sender}");

    // Its title set, and read by studio's daemon (her window shows it),
    // before her agent sends: the message is marked with it.
    alice.types(&t, "printf '\\033]0;agent at work\\007'\r").await?;
    alice.sees_title(&t, "agent at work").await?;
    alice.types(&t, "yori chat pair 'from my agent'; echo said=$?\r").await?;
    alice.sees(&t, "said=0").within(Duration::from_secs(60)).await?;
    kai.sees_in_the_chat(&t, "from terminal \"agent at work\": from my agent").await?;
    // From inside a terminal, `--on` isn't taken: bad usage, nothing sent.
    alice.types(&t, "yori chat pair 'by way of on' --on studio; echo on=$?\r").await?;
    alice.sees(&t, "on=2").within(Duration::from_secs(60)).await?;
    alice.sees(&t, "no --on").await?;
    alice.never_saw_in_the_chat(&t, "by way of on")?;

    let his = kai.starts_another(&t, Program::Shell).await?;
    kai.types(&his, "yori chat pair 'not his to send'; echo said=$?\r").await?;
    kai.sees(&his, "said=1").within(Duration::from_secs(60)).await?;
    kai.sees(&his, "only for terminals this machine's own user").await?;
    alice.never_saw_in_the_chat(&t, "not his to send")?;

    in_kais_app(w, &laptop, &studio, &alice, &t).await?;

    let history = studio.yori(&["history", "pair", "--json"], Duration::from_secs(30)).await?;
    history.exited(0)?;
    for said in ["from the command line", "from my agent", "not his to send"] {
        anyhow::ensure!(!history.stdout.contains(said), "the session history records {said:?}");
    }
    Ok(())
}

/// Kai's app on `laptop`: the chat as his home keeps it,
/// then Alice's message while his panel is closed counted unread and
/// notified, and read once he opens it again.
async fn in_kais_app(w: &mut World, laptop: &Machine, studio: &Machine, alice: &Person, t: &Terminal) -> Result<()> {
    let kai = w.person("kai").on(laptop).app().await?;
    kai.opens_app().await?;
    kai.focuses_window(true).await?;
    kai.sees_machine(studio, MachineState::Direct).await?;
    kai.opens_session(t).await?;
    // The sidebar as its rail: room beside the panes for the panel open.
    kai.does("sidebar.toggle", &[]).await?;
    kai.opens_the_chat_in_the_app(t).await?;
    kai.sees_in_the_chat_panel(t, "from the command line").await?;
    // Seen in the panel, what was said before is read.
    kai.sees_the_chat_unread(t, 0).await?;
    kai.does("chat.collapse", &[]).await?;
    alice.says_in_the_chat(t, "while kai looks away").await?;
    kai.sees_the_chat_unread(t, 1).await?;
    kai.sees_a_chat_notification(t, "studio").await?;
    kai.does("chat.toggle", &[]).await?;
    kai.sees_in_the_chat_panel(t, "while kai looks away").await?;
    kai.sees_the_chat_unread(t, 0).await?;
    kai.sees_no_chat_notification().await?;
    Ok(())
}
