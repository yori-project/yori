//! The person card: a click on someone's avatar says who they are, their
//! role and whether they're here; an owner changes a member's role and
//! removes them from the session on it.

use super::control::kai_edits_api;
use crate::prelude::*;

/// S-145: a person card from an avatar: name, role and whether they're
/// here; an owner changes a member's role and removes them from the
/// session on it; a member sees the card without buttons.
// As S-062's people, Kai an editor of `api` on studio, Alice's app
// driving `api/1`, a short title on it. Alice clicks Kai's avatar on her
// bar: "kai", "editor · here · watching", the role choice. Kai clicks
// hers ("laptop", studio's name for her key): "studio · owner · here ·
// driving api/1", no buttons. She makes him "Watch only": his app, as
// its listing now says, only watches (his bar no longer offers "ask"),
// her card follows. She removes him from `api` on the card, asked first
// with the daemon's preview: her card closes, her footer says so, his
// avatar leaves her bar and his pane says he was removed.
#[scenario(id = "S-145", tags = ["app", "network"])]
async fn a_person_card_from_an_avatar(w: &mut World) -> Result<()> {
    let (_studio, api, alice, kai) = kai_edits_api(w).await?;
    // A short title and the sidebar as its rail: room on each bar for
    // its avatars, which drop before the title shortens.
    alice.types(&api, "printf '\\033]0;api\\007'\r").await?;
    alice.does("sidebar.toggle", &[]).await?;
    kai.does("sidebar.toggle", &[]).await?;
    kai.sees_the_bar_offer(&api, Some("ask")).await?;
    alice.sees_the_avatar_drawn(&api, "kai").await?;
    alice.clicks_the_avatar_of(&api, "kai").await?;
    alice.sees_the_person_card("kai", "editor · here · watching", true).await?;
    kai.sees_the_avatar_drawn(&api, "laptop").await?;
    kai.clicks_the_avatar_of(&api, "laptop").await?;
    let hers = kai.sees_the_person_card("laptop", "studio · owner · here · driving api/1", false).await?;
    assert!(hers["key"].as_str().is_some_and(|k| k.starts_with("key ")), "{hers}");
    kai.presses("escape").await?;
    kai.sees_no_person_card().await?;

    // Watch only, from the card: as the Share dialog's.
    alice.clicks("Role of kai: Watch only").await?;
    kai.sees_the_bar_offer(&api, None).await?;
    alice.sees_the_person_card("kai", "viewer · here · watching", true).await?;

    // Removed from api, asked first.
    alice.clicks("Remove kai from api…").await?;
    alice
        .sees_that("is asked first what removing kai ends", |s| {
            s["person_card"]["card"]["controls"]["asking"].as_str().is_some_and(|t| {
                t.starts_with("Remove kai from api? They are disconnected from it now: watching api/1")
            })
        })
        .await?;
    alice.clicks("Remove kai from api").await?;
    alice.sees_no_person_card().await?;
    alice.sees_message("kai was removed from api").await?;
    alice
        .sees_that("sees kai's avatar leave her bar", move |s| {
            s["panes"].as_array().is_some_and(|ps| {
                ps.iter().all(|p| p["bar"]["members"].as_array().is_none_or(|m| m.iter().all(|m| m["name"] != "kai")))
            })
        })
        .await?;
    kai.sees_note(&api, "removed").await?;
    Ok(())
}
