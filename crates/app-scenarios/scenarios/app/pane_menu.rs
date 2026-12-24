//! The selection echoed and the pane menu a right click opens.

use crate::prelude::*;

/// These rows follow the clipboard and voice actions. The machine decides
/// whether the live program can fork.
fn menu_rows(first: &[(&'static str, bool)]) -> Vec<(&'static str, bool)> {
    let mut rows = first.to_vec();
    rows.extend([
        ("Split right", false),
        ("Split down", false),
        ("Fork conversation", false),
        ("Keep terminal", false),
        ("Hand over to another agent", false),
    ]);
    rows
}

/// S-102: the selection is read aloud; Escape and the tab's echo mark stop it; a right click opens the pane menu.
// Alice has two shells of the
// laptop's open in her app, `work` and `other`, one tab each. A right
// click in `work` opens the pane menu, "Copy" and "Echo" dimmed
// with nothing selected. She selects its screen and reads it by the key:
// the rows a program broke are joined, a blank row parts them, and
// `work`'s tab has the echo mark. Showing `other` doesn't stop it;
// Escape there does, and never reaches `other`'s program, which hears the
// next one. A second read takes the first one's place; a click on the
// echo mark stops it and the tab shown stays; the voice finishing
// takes the mark away. From the menu: "Stop echo" only while it
// speaks, "Echo", and "Split right" and "Split down", which split
// the pane clicked. What a program copies by itself is read when the app
// has no selection; and a right click opens the menu even where a program
// asked for the mouse. `echo.echoes` counts the reads
// the app asked for (the harness can't hear). Off the Mac the app has no
// voice: no "Echo", and the command does nothing.
#[scenario(id = "S-102", tags = ["app"])]
async fn the_selection_is_echoed_and_a_right_click_opens_the_pane_menu(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let work = ben.start(&laptop, "work", Program::Shell).await?;
    let other = ben.start(&laptop, "other", Program::Shell).await?;
    let voice = cfg!(target_os = "macos");

    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(&work).await?;
    alice.opens_session(&other).await?;
    alice.focuses_window(true).await?;
    // `other` runs a program that shows each key it is sent.
    alice.goes_to_the_pane_of(&other).await?;
    alice.types(&other, "cat\r").await?;
    alice.goes_to_the_pane_of(&work).await?;

    escape_closes_the_menu_without_a_selection(&alice, &work).await?;
    shell_fork_refused(&alice, &work).await?;

    // Text a program broke into rows, with a blank row in it, selected.
    alice.types(&work, "clear; printf 'alpha beta\\ngamma\\n\\ndelta\\n'\r").await?;
    alice.sees(&work, "delta").await?;
    alice.does("edit.select-all", &[]).await?;

    if !voice {
        // No voice here: the command does nothing.
        alice.does("echo.selection", &[]).await?;
        alice.sees_echo(None, 0).await?;
    } else {
        // Read by the key: joined into sentences, and its tab marked.
        alice.presses("cmd-e").await?;
        alice.sees_echo(Some("alpha beta gamma\n\ndelta"), 1).await?;
        alice.sees_echo_mark(&work, true).await?;
        alice.sees_echo_mark(&other, false).await?;

        // Another tab: it reads on. Escape there stops it and reaches
        // no program; the next one does.
        alice.goes_to_the_pane_of(&other).await?;
        alice.sees_echo(Some("alpha beta gamma"), 1).await?;
        alice.sees_echo_mark(&work, true).await?;
        alice.presses("escape").await?;
        alice.sees_echo(None, 1).await?;
        alice.sees_echo_mark(&work, false).await?;
        alice.presses("escape").await?;
        alice.types(&other, "x").await?;
        alice.sees(&other, "^[x").await?;
        alice.never_sees_on_the_pane(&other, "^[^[").await?;

        // A second read takes the first one's place.
        alice.goes_to_the_pane_of(&work).await?;
        alice.presses("cmd-e").await?;
        alice.sees_echo(Some("alpha beta gamma"), 2).await?;
        // Asked for what it is reading, it stops; asked again, it reads
        // again.
        alice.presses("cmd-e").await?;
        alice.sees_echo(None, 2).await?;
        alice.presses("cmd-e").await?;
        alice.sees_echo(Some("alpha beta gamma"), 3).await?;

        // The echo mark, clicked from another tab: silence, and that
        // tab still shown.
        alice.goes_to_the_pane_of(&other).await?;
        alice.clicks_the_echo_mark().await?;
        alice.sees_echo(None, 3).await?;
        alice.sees_echo_mark(&work, false).await?;
        alice
            .sees_that("still sees the tab of other", |s| {
                s["panes"].as_array().is_some_and(|panes| {
                    panes.iter().any(|p| p["session_name"] == "other" && p["shown"] == true && p["focused"] == true)
                })
            })
            .await?;

        // The voice finishes by itself: the mark goes.
        alice.goes_to_the_pane_of(&work).await?;
        alice.presses("cmd-e").await?;
        alice.sees_echo_mark(&work, true).await?;
        alice.the_voice_finishes().await?;
        alice.sees_echo(None, 4).await?;
        alice.sees_echo_mark(&work, false).await?;

        // From the menu: "Echo", then "Stop echo", there only
        // while it speaks.
        alice.right_clicks_the_pane_of(&work, false).await?;
        let rows = menu_rows(&[("Copy", false), ("Paste", false), ("Create snippet", false), ("Echo", false)]);
        alice.sees_pane_menu(&work, &rows).await?;
        alice.picks_from_the_pane_menu("Echo").await?;
        alice.sees_no_pane_menu().await?;
        alice.sees_echo(Some("alpha beta gamma"), 5).await?;
        alice.right_clicks_the_pane_of(&work, false).await?;
        let rows = menu_rows(&[
            ("Copy", false),
            ("Paste", false),
            ("Create snippet", false),
            ("Echo", false),
            ("Stop echo", false),
        ]);
        alice.sees_pane_menu(&work, &rows).await?;
        alice.picks_from_the_pane_menu("Stop echo").await?;
        alice.sees_echo(None, 5).await?;

        // The settings tab's "Echo voice": a drop-down
        // list; a voice picked says a line once, in no tab's name, and is
        // the setting.
        alice.does("settings.open", &[]).await?;
        alice.clicks("Settings: Agents & sounds").await?;
        alice.scrolls_to("Echo voice: System").await?;
        alice.clicks("Echo voice: System").await?;
        alice
            .sees_that("sees the voice list open on System", |s| {
                let list = &s["dropdown"];
                list["items"] == serde_json::json!(["System", "Harness One", "Harness Two"]) && list["selected"] == 0
            })
            .await?;
        alice.clicks("Echo voice option: Harness Two").await?;
        alice.sees_that("sees the voice list closed", |s| s["dropdown"].is_null()).await?;
        alice.sees_echo(Some("Echo reads your selection in this voice."), 6).await?;
        alice.sees_echo_mark(&work, false).await?;
        alice
            .sees_that("sees echo_voice set to the voice picked", |s| {
                s["settings"]["values"]["echo_voice"] == "harness.voice.two"
            })
            .await?;
        alice.presses("escape").await?;
        alice.sees_echo(None, 6).await?;
        alice.goes_to_the_pane_of(&work).await?;
    }

    // The menu splits the pane clicked, right and down.
    alice.right_clicks_the_pane_of(&work, false).await?;
    let right = alice.splits_from_the_pane_menu(&work, "Split right").await?;
    alice.sees_no_pane_menu().await?;
    alice.right_clicks_the_pane_of(&work, false).await?;
    let down = alice.splits_from_the_pane_menu(&work, "Split down").await?;
    alice.types(&right, "echo right-$((2+3))\r").await?;
    alice.sees(&right, "right-5").await?;
    alice.types(&down, "echo down-$((4+3))\r").await?;
    alice.sees(&down, "down-7").await?;

    // What a program copies by itself is what Echo reads when the app
    // has no selection of its own.
    if voice {
        alice.types(&right, "printf '\\033]52;c;Y29waWVkIHdvcmRz\\a'; echo wrote\r").await?;
        alice.sees(&right, "wrote").await?;
        alice.presses("cmd-e").await?;
        alice.sees_echo(Some("copied words"), 7).await?;
        // Asked again while it reads, it stops; stopped or finished, it
        // reads again.
        alice.presses("cmd-e").await?;
        alice.sees_echo(None, 7).await?;
        alice.presses("cmd-e").await?;
        alice.sees_echo(Some("copied words"), 8).await?;
        alice.the_voice_finishes().await?;
        alice.sees_echo(None, 8).await?;
        alice.right_clicks_the_pane_of(&right, false).await?;
        // What a program copied isn't a selection to make a snippet of.
        alice
            .sees_that("sees Create snippet dimmed", |s| {
                s["pane_menu"]["items"]
                    .as_array()
                    .is_some_and(|items| items.iter().any(|i| i["label"] == "Create snippet" && i["dimmed"] == true))
            })
            .await?;
        alice.picks_from_the_pane_menu("Echo").await?;
        alice.sees_echo(Some("copied words"), 9).await?;
        // Something else copied while it reads is read in its place.
        alice.types(&right, "printf '\\033]52;c;b3RoZXIgdGV4dA==\\a'; echo wrote-2\r").await?;
        alice.sees(&right, "wrote-2").await?;
        alice.presses("cmd-e").await?;
        alice.sees_echo(Some("other text"), 10).await?;
        alice.presses("escape").await?;
        alice.sees_echo(None, 10).await?;
    }

    // A program that asked for the mouse: the right click is still the
    // app's, and the program hears nothing of it.
    alice.types(&work, "printf '\\033[?1000h'; cat\r").await?;
    alice.right_clicks_the_pane_of(&work, false).await?;
    alice
        .sees_that("sees the pane menu open", |s| s["pane_menu"]["items"].as_array().is_some_and(|i| !i.is_empty()))
        .await?;
    alice.presses("escape").await?;
    alice.sees_no_pane_menu().await?;
    alice.types(&work, "x").await?;
    alice.sees(&work, "x").await?;
    alice.never_sees_on_the_pane(&work, "^[[").await?;
    Ok(())
}

/// Copy and, where available, Echo are dimmed before anything is selected.
async fn escape_closes_the_menu_without_a_selection(alice: &Person, work: &Terminal) -> Result<()> {
    alice.right_clicks_the_pane_of(work, false).await?;
    let rows = if cfg!(target_os = "macos") {
        menu_rows(&[("Copy", true), ("Paste", false), ("Create snippet", true), ("Echo", true)])
    } else {
        menu_rows(&[("Copy", true), ("Paste", false), ("Create snippet", true)])
    };
    alice.sees_pane_menu(work, &rows).await?;
    alice.presses("escape").await?;
    alice.sees_no_pane_menu().await
}

/// A shell has no saved agent conversation. The next selection uses the
/// same terminal after the machine refuses the request.
async fn shell_fork_refused(alice: &Person, work: &Terminal) -> Result<()> {
    alice.right_clicks_the_pane_of(work, false).await?;
    alice.picks_from_the_pane_menu("Fork conversation").await?;
    alice
        .sees_that("sees why the shell couldn't fork and no provisional pane", |s| {
            let reason = s["message"].as_str().and_then(|m| m.strip_prefix("couldn't fork conversation: "));
            reason.is_some_and(|why| !why.is_empty())
                && s["panes"].as_array().is_some_and(|panes| panes.iter().all(|p| p["terminal"].is_string()))
        })
        .await?;
    alice.goes_to_the_pane_of(work).await
}
