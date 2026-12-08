//! The bell: it sounds once until seen and marks its tab.

use crate::prelude::*;

/// S-101: the bell sounds once until seen and marks its tab; `bell_sound = "off"` marks without sound.
// Ben runs two shells on the laptop,
// `work` and `other`, and Alice has both open in her app, one tab each.
// A bell from `work` while she views `other` plays the default sound and
// marks `work`'s tab; more bells stay silent until she has viewed it;
// viewing it clears the mark; in front of her it sounds once, and again
// only after she has looked away (another tab, another app) and back; with
// the window unfocused the tab shown is marked too; `bell_sound = "off"`
// marks without a sound. `sounds.played` counts what the app asked the OS
// for (the harness can't hear).
#[scenario(id = "S-101", tags = ["app"])]
async fn the_bell_sounds_once_until_seen_and_marks_its_tab(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let work = ben.start(&laptop, "work", Program::Shell).await?;
    let other = ben.start(&laptop, "other", Program::Shell).await?;
    ben.attach(&work).await?;
    let ring = || ben.types(&work, "printf '\\a'\r");
    let default = if cfg!(target_os = "macos") { "Glass" } else { "complete" };

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(&work).await?;
    alice.opens_session(&other).await?;
    alice.focuses_window(true).await?;
    alice.goes_to_the_pane_of(&other).await?;

    // A bell in a tab she isn't viewing: the sound, and its tab marked.
    ring().await?;
    alice.sees_bells(&work, 1).await?;
    alice.sees_sounds_played(1, Some(default)).await?;
    alice.sees_bell_mark(&work, true).await?;
    alice.sees_bell_mark(&other, false).await?;
    // Again and again: still marked, and silent until she has seen it.
    ring().await?;
    ring().await?;
    alice.sees_bells(&work, 3).await?;
    alice.sees_sounds_played(1, None).await?;
    alice.sees_bell_mark(&work, true).await?;

    // She views it: the mark goes, and it may sound again: once, in
    // front of her, with no mark.
    alice.goes_to_the_pane_of(&work).await?;
    alice.sees_bell_mark(&work, false).await?;
    ring().await?;
    alice.sees_bells(&work, 4).await?;
    alice.sees_sounds_played(2, None).await?;
    alice.sees_bell_mark(&work, false).await?;
    ring().await?;
    alice.sees_bells(&work, 5).await?;
    alice.sees_sounds_played(2, None).await?;

    // Only once she has looked away and back does it sound again:
    // another tab, then another app.
    alice.goes_to_the_pane_of(&other).await?;
    alice.goes_to_the_pane_of(&work).await?;
    ring().await?;
    alice.sees_bells(&work, 6).await?;
    alice.sees_sounds_played(3, None).await?;
    alice.focuses_window(false).await?;
    alice.focuses_window(true).await?;
    ring().await?;
    alice.sees_bells(&work, 7).await?;
    alice.sees_sounds_played(4, None).await?;

    // While she is in another app the tab shown isn't viewed: marked, and
    // still silent; back, the mark goes.
    alice.focuses_window(false).await?;
    ring().await?;
    alice.sees_bells(&work, 8).await?;
    alice.sees_sounds_played(4, None).await?;
    alice.sees_bell_mark(&work, true).await?;
    alice.focuses_window(true).await?;
    alice.sees_bell_mark(&work, false).await?;

    // `bell_sound = "off"`: the mark, no sound.
    alice.sets_setting("bell_sound", "off").await?;
    alice.goes_to_the_pane_of(&other).await?;
    ring().await?;
    alice.sees_bells(&work, 9).await?;
    alice.sees_sounds_played(4, None).await?;
    alice.sees_bell_mark(&work, true).await?;
    Ok(())
}
