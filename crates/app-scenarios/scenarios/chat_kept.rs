//! What is kept of a session's chat, and where: the session's machine holds
//! only ciphertext, for those away, and no chat key; each home's client keeps
//! the chat it read, and lets an ended session's go 30 days on.

use crate::prelude::*;

/// S-126: messages sent while a person's app is closed are there when it opens; an ended session's chat is deleted 30 days on.
// At the command line and in the app: Alice's laptop, which
// she trusted on studio by hand, waits to be let into the chat, and her
// window on studio lets it in: studio's own device, so the laptop is
// offered the chat, reads nothing of it, and she accepts there. She
// closes the chat on the laptop, writes twice from studio, and opened
// again the laptop shows both; so does Lee's app there, opened only
// now, and once more what Alice writes while it was closed. The session
// ends: the laptop's chat says so, and what its home kept is still read
// by the session's id; as if 31 days had passed, the next look deletes it.
#[scenario(id = "S-126", tags = ["chat", "network", "cli", "app"])]
async fn what_is_said_while_a_chat_is_closed_waits_and_an_ended_sessions_chat_goes_30_days_on(
    w: &mut World,
) -> Result<()> {
    let studio = w.machine("studio").await?;
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").cli().owner_on(&studio).await?;
    let t = alice.start(&studio, "pair", Program::Shell).await?;
    alice.follows_the_chat(&t).await?;
    alice.says_in_the_chat(&t, "before you closed it").await?;
    w.pairs(&laptop, &studio).await?;
    let lee = w.person("lee").cli().owner_on(&laptop).await?;
    lee.follows_the_chat(&t).await?;
    lee.sees_in_the_chat(&t, "waits to be let in").await?;
    alice.lets_into_the_chat(&t, &laptop.device_key()?.public().fingerprint().hex()[..8]).await?;
    lee.is_offered_the_chat_by_its_machine(&t, &studio, &["before you closed it"]).await?;
    lee.accepts_the_machines_offer(&t, &studio).await?;
    lee.sees_in_the_chat(&t, "before you closed it").await?;

    lee.stops_following_the_chat(&t).await?;
    alice.says_in_the_chat(&t, "while it was closed").await?;
    alice.says_in_the_chat(&t, "and once more").await?;
    lee.follows_the_chat(&t).await?;
    lee.sees_in_the_chat(&t, "while it was closed").await?;
    lee.sees_in_the_chat(&t, "and once more").await?;
    alice.says_in_the_chat(&t, "before the app opened").await?;
    let lee_app = w.person("lee").on(&laptop).app().await?;
    lee_app.opens_app().await?;
    lee_app.sees_machine(&studio, MachineState::Direct).await?;
    lee_app.opens_session(&t).await?;
    // The sidebar as its rail: room beside the panes for the panel open (a
    // window without it closes the panel).
    lee_app.does("sidebar.toggle", &[]).await?;
    lee_app.opens_the_chat_in_the_app(&t).await?;
    for said in ["while it was closed", "and once more", "before the app opened"] {
        lee_app.sees_in_the_chat_panel(&t, said).await?;
    }

    let id = studio.session_id("pair").await?;
    alice.ends(&t).await?;
    alice.removes(&t).await?;
    lee.sees_in_the_chat(&t, "pair ended, and its chat with it").await?;
    let kept = lee.reads_the_chat_by_id(&t, &id).await?;
    let said = ["before you closed it", "while it was closed", "and once more", "before the app opened"];
    anyhow::ensure!(kept.texts() == said, "kept {:?}; {}", kept.texts(), kept.stderr);

    laptop.chat_sessions_ended_days_ago(31)?;
    let gone = lee.reads_the_chat_by_id(&t, &id).await?;
    anyhow::ensure!(gone.entries.is_empty(), "still kept 31 days on: {:?}", gone.texts());
    anyhow::ensure!(laptop.kept_chat_files()?.is_empty(), "files kept: {:?}", laptop.kept_chat_files()?);
    Ok(())
}
