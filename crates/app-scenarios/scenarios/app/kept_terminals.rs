//! The terminals the app starts are kept unless its setting says not.

use crate::prelude::*;

/// S-104: the terminals the app starts are kept unless its setting says not, and one is kept or not from the app.
// Ben runs a shell, `work`, on the laptop,
// started outside the app, so not kept (a scratch home has no
// `keep_by_default`). Alice opens it in her app and splits it: the new
// terminal is kept (`keep_terminals`, on by default). With the setting off
// her next split isn't, even where the machine would keep it. "Keep
// terminal" keeps that one and, done again, no longer keeps it. Then the
// laptop reboots (simulated): only the kept terminal comes back.
#[scenario(id = "S-104", tags = ["app", "persist"])]
async fn the_terminals_the_app_starts_are_kept_unless_its_setting_says_not(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let work = ben.start(&laptop, "work", Program::Shell).await?;
    ben.sees_listed_not_kept(&work).await?;

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(&work).await?;

    // On by default: a terminal the app starts is kept.
    let kept = alice.splits(&work).await?;
    ben.sees_listed_kept(&kept).await?;

    // Off: the next one isn't; the one already kept stays kept.
    alice.sets_switch("keep_terminals", false).await?;
    let unkept = alice.splits_down(&kept).await?;
    ben.sees_listed_not_kept(&unkept).await?;
    ben.sees_listed_kept(&kept).await?;

    // One terminal: kept, then no longer.
    alice.toggles_keep(&unkept, true).await?;
    ben.sees_listed_kept(&unkept).await?;
    alice.toggles_keep(&unkept, false).await?;
    ben.sees_listed_not_kept(&unkept).await?;

    // The laptop reboots: only the kept terminal comes back. Nothing is
    // waited for first: the daemon writes a change to whether a terminal is
    // kept down before it lists it, the whole file each time, so once Ben
    // has seen the listing above, its file holds every terminal's keep, as
    // a person's would before a real reboot.
    laptop.reboots().await?;
    let carol = w.person("carol").owner_on(&laptop).await?;
    carol.sees_listed_kept(&kept).await?;
    carol.sees_terminal_not_listed(&work).await?;
    carol.sees_terminal_not_listed(&unkept).await?;
    Ok(())
}
