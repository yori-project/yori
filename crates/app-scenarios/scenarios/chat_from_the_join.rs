//! A session's chat from a member's first join: the member's app has the
//! chat button at once, saying there is no chat yet, and every owner app
//! opens the chat by itself once the machine says the session is shared,
//! however the join was confirmed and whenever that app starts.

use crate::prelude::*;

/// S-146: a member has the chat button from their join, saying there is no chat yet; an owner's app opens the chat with no click once the session is shared, however the join was confirmed and when it starts after the join, and lets the member in.
// Alice is studio's owner at her command line, Kai at kai-box's. She
// starts `api` and invites him with `yori invite`; he joins while no app of
// hers runs, so `api` is shared with no chat, as a session shared before
// owner apps opened chats. Kai's app opens `api`: the chat button, "no
// chat yet" and its words. Alice's app, on studio's own home, starts and
// she opens nothing: the chat opens and studio offers Kai his way in; he
// accepts at his command line, and what he says is unread in her app.
// With her app running she starts `web` and invites Sam: its chat opens
// with no click, and Sam, following it at his command line, is offered it
// by studio and accepts.
#[scenario(id = "S-146", tags = ["chat", "network", "cli", "app"])]
async fn a_members_chat_button_from_the_join_and_the_owners_app_opens_the_chat_by_itself(w: &mut World) -> Result<()> {
    let studio = w.machine("studio").await?;
    let kai_box = w.machine("kai-box").await?;
    let alice = w.person("alice").cli().owner_on(&studio).await?;
    let api = alice.start(&studio, "api", Program::Shell).await?;
    let invite = alice.invites(&api, Role::Editor).await?;
    let kai = w.person("kai").cli().on(&kai_box).joins_with(&invite, &api).await?;
    kai.detach(&api).await?;

    let kai_app = w.person("kai").on(&kai_box).app().await?;
    kai_app.opens_app().await?;
    kai_app.sees_machine(&studio, MachineState::Direct).await?;
    kai_app.opens_session(&api).await?;
    kai_app.sees_the_chat_button(&api).await?;
    kai_app.sees_the_chat_standing(&api, "unopened").await?;
    // The sidebar as its rail: room beside the panes for the panel.
    kai_app.does("sidebar.toggle", &[]).await?;
    kai_app.opens_the_chat_in_the_app(&api).await?;
    kai_app
        .sees_the_chat_banner(
            &api,
            "api has no chat yet: an owner of studio opens it, then lets you in.",
            "Waits for the chat to open…",
        )
        .await?;

    let alice_app = w.person("alice").on(&studio).app().await?;
    alice_app.opens_app().await?;
    alice_app.sees_the_chat_standing(&api, "inside").await?;
    alice_app.sees_that("shows no chat panel: nobody opened one", |s| s["chat"]["shown"].is_null()).await?;
    kai_app.sees_the_chat_standing(&api, "offered_by_the_machine").await?;
    kai.accepts_the_machines_offer(&api, &studio).await?;
    kai_app.sees_the_chat_standing(&api, "inside").await?;
    kai.says_in_the_chat(&api, "hello from kai").await?;
    alice_app.sees_the_chat_unread(&api, 1).await?;

    let sam_box = w.machine("sam-box").await?;
    let web = alice.start(&studio, "web", Program::Shell).await?;
    let invite = alice.invites(&web, Role::Viewer).await?;
    let sam = w.person("sam").cli().on(&sam_box).joins_with(&invite, &web).await?;
    sam.detach(&web).await?;
    alice_app.sees_the_chat_standing(&web, "inside").await?;
    sam.follows_the_chat(&web).await?;
    sam.is_offered_the_chat_by_its_machine(&web, &studio, &[]).await?;
    sam.accepts_the_machines_offer(&web, &studio).await?;
    alice.says_in_the_chat(&web, "welcome, sam").await?;
    sam.sees_in_the_chat(&web, "welcome, sam").await?;
    Ok(())
}
