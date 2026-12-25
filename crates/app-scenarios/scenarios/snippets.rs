//! Snippets: commands kept under a name and run from Jump anywhere.

use super::app::kai_edits_api;
use crate::prelude::*;

/// A shell that takes a paste as one unit (bracketed paste), started in the
/// `sh` a terminal runs, which doesn't. Its prompt is short, so what it runs
/// has rows of its own.
const PASTING_SHELL: &str = if cfg!(target_os = "macos") {
    "clear; PS1='$ ' exec zsh -f\r"
} else {
    "clear; PS1='$ ' exec bash --norc --noprofile\r"
};

/// Alice, in her app on `laptop`, showing the shell `work` that Ben started
/// there.
pub(super) async fn alice_at_a_shell(w: &mut World) -> Result<(Machine, Person, Terminal)> {
    let laptop = w.machine("laptop").await?;
    let ben = w.person("ben").owner_on(&laptop).await?;
    let work = ben.start(&laptop, "work", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.opens_session(&work).await?;
    alice.goes_to_the_pane_of(&work).await?;
    Ok((laptop, alice, work))
}

/// Alice's file of snippets is `text`, and her app has read `snippets` in it.
pub(super) async fn has_snippets(alice: &Person, text: &str, snippets: &[(&str, &str)]) -> Result<()> {
    alice.leaves_in_the_snippets_file(text).await?;
    alice.sees_snippets(snippets).await
}

/// Start [`PASTING_SHELL`] in `t`, and wait until it reads.
async fn starts_a_pasting_shell(alice: &Person, t: &Terminal) -> Result<()> {
    alice.types(t, PASTING_SHELL).await?;
    alice.types(t, "echo ready-$((3*3))\r").await?;
    alice.sees(t, "ready-9").await
}

/// Settings on its Snippets section, by the pointer.
pub(super) async fn opens_the_snippets_section(alice: &Person) -> Result<()> {
    alice.presses("cmd-,").await?;
    alice.sees_button("Settings: Snippets").await?;
    alice.clicks("Settings: Snippets").await?;
    alice.sees_button("New snippet").await
}

/// Escape, and yes to the question: until then the draft would hold the
/// app's quit.
async fn discards_the_draft(alice: &Person) -> Result<()> {
    alice.presses("escape").await?;
    alice.sees_that("is asked before the draft goes", |s| asks(s, "iscard")).await?;
    alice.presses("enter").await?;
    alice.sees_no_snippet_form().await
}

/// S-185: a command selected in a pane is named, saved, and run from Jump anywhere in the pane it came from, once.
// All by keys and clicks. Alice selects a line in her shell and picks "Create
// snippet" from the pane menu: Settings opens on Snippets with the command
// filled in and Name waiting. She names it and saves with ⌘Enter; the
// keyboard is back at her shell, so ⌘K, its name and Enter run it there,
// once. Only she can read the file.
#[scenario(id = "S-185", tags = ["app"])]
async fn a_command_selected_in_a_pane_is_kept_and_run_from_jump_anywhere(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    alice.types(&work, "clear; printf 'echo made-$((40+2))\\n'\r").await?;
    alice.sees(&work, "echo made-$((40+2))").await?;
    alice.selects_the_first_line_of(&work).await?;
    alice.right_clicks_the_pane_of(&work, false).await?;
    alice.picks_from_the_pane_menu("Create snippet").await?;
    alice.sees_the_snippet_form("", "echo made-$((40+2))").await?;
    alice.types_in_the_snippet_form("Say the answer").await?;
    alice.presses("cmd-enter").await?;
    alice.sees_no_snippet_form().await?;
    alice.sees_snippets(&[("Say the answer", "echo made-$((40+2))")]).await?;
    alice.alone_can_read_the_snippets_file()?;

    // The keyboard is at the shell again.
    alice.picks_the_snippet("Say the answer").await?;
    alice.sees_that("sees Jump anywhere closed", |s| s["jump"].is_null()).await?;
    alice.sees(&work, "made-42").await?;
    alice.types(&work, "echo after-$((2+2))\r").await?;
    alice.sees(&work, "after-4").await?;
    alice.sees_once(&work, "made-42").await
}

/// S-186: a snippet of several lines runs whole where the program takes a paste as one, and is refused where it doesn't.
// In plain `sh`, which would run each line as it came, the pick is refused
// saying why and nothing is typed. In a shell that asks for bracketed paste
// both lines run, in order, once each.
#[scenario(id = "S-186", tags = ["app"])]
async fn several_lines_run_whole_or_not_at_all(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    let command = "echo first-$((1+1))\necho second-$((2+2))";
    let file = format!("[[snippet]]\nid = \"two\"\nname = \"Both lines\"\ncommand = \"\"\"\n{command}\n\"\"\"\n");
    has_snippets(&alice, &file, &[("Both lines", command)]).await?;

    alice.picks_the_snippet("Both lines").await?;
    alice.is_refused_the_snippet("several lines").await?;
    alice.types(&work, "echo still-$((3+3))\r").await?;
    alice.sees(&work, "still-6").await?;
    alice.never_sees_on_the_pane(&work, "first-").await?;

    starts_a_pasting_shell(&alice, &work).await?;
    alice.picks_the_snippet("Both lines").await?;
    alice.sees(&work, "second-4").await?;
    alice.sees_once(&work, "first-2").await?;
    alice.sees_once(&work, "second-4").await
}

/// S-187: a snippet that can't run where the keyboard is says why in Jump anywhere and sends nothing.
// Kai's pane shows `api`, which Alice drives, so his pick says she does; made
// a viewer with nobody driving, he can't drive. In Settings there is no
// terminal, and one that has ended takes nothing. An id nobody has is
// refused, not taken for another. Alice's shell heard none of it.
#[scenario(id = "S-187", tags = ["app", "network"])]
async fn a_snippet_that_cant_run_says_why_and_sends_nothing(w: &mut World) -> Result<()> {
    let (_studio, api, alice, kai) = kai_edits_api(w).await?;
    let file = "[[snippet]]\nid = \"leak\"\nname = \"Leak\"\ncommand = \"echo leaked-$((5+5))\"\n";
    has_snippets(&kai, file, &[("Leak", "echo leaked-$((5+5))")]).await?;

    kai.goes_to_the_pane_of(&api).await?;
    kai.picks_the_snippet("Leak").await?;
    kai.is_refused_the_snippet("laptop drives").await?;
    kai.is_refused_doing("snippet.run", &["leek"], "no snippet").await?;
    kai.is_refused_doing("snippet.run", &[], "snippet.run").await?;

    alice.does("session.share", &[]).await?;
    alice.sees_with_access("kai", "editor", "here").await?;
    alice.scrolls_to("Role of kai: Watch only").await?;
    alice.clicks("Role of kai: Watch only").await?;
    alice.presses("escape").await?;
    alice.hands_back(&api).await?;
    kai.sees_that("sees nobody driving", |s| {
        s["panes"].as_array().is_some_and(|p| p.iter().any(|p| p["driver"].is_null() && p["driving"] == false))
    })
    .await?;
    kai.picks_the_snippet("Leak").await?;
    kai.is_refused_the_snippet("viewers can't drive").await?;

    kai.does("settings.open", &[]).await?;
    kai.picks_the_snippet("Leak").await?;
    kai.is_refused_the_snippet("no terminal").await?;

    alice.types(&api, "echo heard-$((6+6)); exit\r").await?;
    alice.sees(&api, "heard-12").await?;
    alice.never_sees_on_the_pane(&api, "leaked").await?;
    kai.goes_to_the_pane_of(&api).await?;
    kai.sees_note(&api, "exited").await?;
    kai.picks_the_snippet("Leak").await?;
    kai.is_refused_the_snippet("exited").await
}

/// S-188: a snippet picked while the machine isn't answering is refused, and never runs once it is back.
#[scenario(id = "S-188", tags = ["app", "network"])]
async fn a_snippet_never_waits_for_a_machine_that_isnt_answering(w: &mut World) -> Result<()> {
    let laptop = w.machine("laptop").await?;
    let build = w.machine("build").await?;
    w.pairs(&laptop, &build).await?;
    let bob = w.person("bob").owner_on(&build).await?;
    let deploy = bob.start(&build, "deploy", Program::Shell).await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.opens_app().await?;
    alice.sees_machine(&build, MachineState::Direct).await?;
    alice.opens_session(&deploy).await?;
    alice.goes_to_the_pane_of(&deploy).await?;
    let file = "[[snippet]]\nid = \"late\"\nname = \"Late\"\ncommand = \"echo late-$((4+4))\"\n";
    has_snippets(&alice, file, &[("Late", "echo late-$((4+4))")]).await?;

    let link = w.net().between(&laptop, &build)?;
    link.partition()?;
    alice.sees_machine(&build, MachineState::NotAnswering).within(Duration::from_secs(15)).await?;
    alice.picks_the_snippet("Late").await?;
    alice.is_refused_the_snippet("build isn't answering").await?;

    link.heal()?;
    alice.sees_machine(&build, MachineState::Direct).within(Duration::from_secs(15)).await?;
    alice.drives(&deploy).within(Duration::from_secs(20)).await?;
    alice.types(&deploy, "echo back-$((7*7))\r").await?;
    alice.sees(&deploy, "back-49").await?;
    alice.never_sees_on_the_pane(&deploy, "late-").await?;

    alice.picks_the_snippet("Late").await?;
    alice.sees(&deploy, "late-8").await
}

/// S-189: a hand edit of the file shows at once in Settings and an open Jump anywhere, and an edit in the app keeps the file's comments and the fields it doesn't know.
#[scenario(id = "S-189", tags = ["app"])]
async fn a_hand_edit_shows_at_once_and_the_apps_edit_keeps_the_rest(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    let file = "# Kept by hand.\n\n# The web server.\n[[snippet]]\nname = \"Serve\"\ncommand = \"echo serve-$((1+2))\" # the usual port\ncolour = \"green\"\n";
    has_snippets(&alice, file, &[("Serve", "echo serve-$((1+2))")]).await?;

    // Jump anywhere, open, follows the file; what was selected is gone, so
    // Enter does nothing.
    alice.finds_the_snippet("Serve").await?;
    alice.presses("down").await?;
    alice.presses("up").await?;
    let renamed = file.replace("\"Serve\"", "\"Serve it\"");
    alice.leaves_in_the_snippets_file(&renamed).await?;
    alice
        .sees_that("sees the new name in the open card, not selected", |s| {
            let listed = s["jump"]["items"].as_array().is_some_and(|i| i.iter().any(|i| i["title"] == "Serve it"));
            listed && s["jump"]["selected"].is_null()
        })
        .await?;
    alice.presses("enter").await?;
    alice.sees_that("sees Jump anywhere still open", |s| s["jump"].is_object()).await?;
    alice.presses("escape").await?;

    // It has no id and runs all the same.
    alice.picks_the_snippet("Serve it").await?;
    alice.sees(&work, "serve-3").await?;
    anyhow::ensure!(alice.snippets_file()? == renamed, "running a snippet wrote the file");

    opens_the_snippets_section(&alice).await?;
    alice.clicks("Edit snippet Serve it").await?;
    alice.sees_the_snippet_form("Serve it", "echo serve-$((1+2))").await?;
    alice.presses("cmd-a").await?;
    alice.types_in_the_snippet_form("Serve now").await?;
    alice.clicks("Save snippet").await?;
    alice.sees_snippets(&[("Serve now", "echo serve-$((1+2))")]).await?;
    let saved = alice.snippets_file()?;
    for kept in ["# Kept by hand.", "# The web server.", "# the usual port", "colour = \"green\"", "id = \""] {
        anyhow::ensure!(saved.contains(kept), "{kept:?} went from the file:\n{saved}");
    }
    Ok(())
}

/// S-190: one bad entry is reported with its line and the rest load; a broken file keeps what was loaded and is never written over.
#[scenario(id = "S-190", tags = ["app"])]
async fn one_bad_entry_costs_only_itself_and_a_broken_file_nothing_loaded(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    let good = "[[snippet]]\nid = \"good\"\nname = \"Good\"\ncommand = \"echo good-$((2+3))\"\n";
    let bad = format!("[[snippet]]\nid = \"bad\"\nname = \"Bad\"\ncommand = 7\n\n{good}");
    has_snippets(&alice, &bad, &[("Good", "echo good-$((2+3))")]).await?;
    is_told_what_is_wrong_on_line(&alice, 4).await?;

    let broken = format!("{good}\n[[snippet]\n");
    alice.leaves_in_the_snippets_file(&broken).await?;
    is_told_what_is_wrong_on_line(&alice, 6).await?;
    alice.sees_snippets(&[("Good", "echo good-$((2+3))")]).await?;
    alice.picks_the_snippet("Good").await?;
    alice.sees(&work, "good-5").await?;

    cant_save_another(&alice).await?;
    anyhow::ensure!(alice.snippets_file()? == broken, "a broken file was written over");
    discards_the_draft(&alice).await
}

/// The app says what is wrong on `line` of the file.
async fn is_told_what_is_wrong_on_line(alice: &Person, line: u32) -> Result<()> {
    let told = format!("snippets.toml line {line}");
    let is_it = move |problem: &serde_json::Value| problem.as_str().is_some_and(|p| p.starts_with(&told));
    alice
        .sees_that("is told what is wrong", move |s| s["problems"].as_array().is_some_and(|p| p.iter().any(&is_it)))
        .await
}

/// A second snippet is refused, its draft kept.
async fn cant_save_another(alice: &Person) -> Result<()> {
    opens_the_snippets_section(alice).await?;
    alice.clicks("New snippet").await?;
    alice.types_in_the_snippet_form("Another\necho another").await?;
    alice.sees_the_snippet_form("Another", "echo another").await?;
    // Below the fold, under what is wrong with the file.
    alice.scrolls_to("Save snippet").await?;
    alice.clicks("Save snippet").await?;
    alice.sees_the_snippet_form_refuse("snippets.toml").await?;
    alice.sees_the_snippet_form("Another", "echo another").await
}

/// S-191: a snippet changed in the file while its form is open isn't written over: Save is refused and the draft kept.
#[scenario(id = "S-191", tags = ["app"])]
async fn a_snippet_changed_in_the_file_while_edited_is_never_written_over(w: &mut World) -> Result<()> {
    let (_laptop, alice, _work) = alice_at_a_shell(w).await?;
    let file = "[[snippet]]\nid = \"one\"\nname = \"One\"\ncommand = \"echo one\"\n";
    has_snippets(&alice, file, &[("One", "echo one")]).await?;
    opens_the_snippets_section(&alice).await?;
    alice.clicks("Edit snippet One").await?;
    alice.types_in_the_snippet_form(" and only").await?;

    let elsewhere = file.replace("echo one", "echo changed-elsewhere");
    has_snippets(&alice, &elsewhere, &[("One", "echo changed-elsewhere")]).await?;
    alice.clicks("Save snippet").await?;
    alice.sees_the_snippet_form_refuse("changed").await?;
    alice.sees_the_snippet_form("One and only", "echo one").await?;
    anyhow::ensure!(alice.snippets_file()? == elsewhere, "the change made elsewhere was written over");
    discards_the_draft(&alice).await
}

/// S-192: Delete asks first, naming the snippet; one that couldn't be written leaves it listed and says so.
#[scenario(id = "S-192", tags = ["app"])]
async fn delete_asks_first_and_a_failed_write_keeps_the_snippet(w: &mut World) -> Result<()> {
    let (_laptop, alice, _work) = alice_at_a_shell(w).await?;
    let file = "[[snippet]]\nid = \"a\"\nname = \"First\"\ncommand = \"echo a\"\n\n[[snippet]]\nid = \"b\"\nname = \"Second\"\ncommand = \"echo b\"\n";
    let both = [("First", "echo a"), ("Second", "echo b")];
    has_snippets(&alice, file, &both).await?;
    opens_the_snippets_section(&alice).await?;

    alice.clicks("Delete snippet First").await?;
    alice.sees_that("is asked first", |s| asks(s, "First")).await?;
    alice.presses("escape").await?;
    alice.sees_that("sees the question gone", |s| s["prompt"].is_null()).await?;
    alice.sees_snippets(&both).await?;

    alice.has_settings_that_save(false).await?;
    alice.clicks("Delete snippet First").await?;
    alice.sees_that("is asked first", |s| asks(s, "First")).await?;
    alice.presses("enter").await?;
    alice
        .sees_that("is told it couldn't be saved", |s| {
            s["snippets"]["status"].as_str().is_some_and(|status| status.starts_with("couldn't save"))
        })
        .await?;
    alice.sees_snippets(&both).await?;
    alice.has_settings_that_save(true).await?;

    alice.clicks("Delete snippet First").await?;
    alice.sees_that("is asked first", |s| asks(s, "First")).await?;
    alice.presses("enter").await?;
    alice.sees_snippets(&[("Second", "echo b")]).await
}

/// A question that names `name` is open.
fn asks(s: &serde_json::Value, name: &str) -> bool {
    s["prompt"]["text"].as_str().is_some_and(|text| text.contains(name))
}

/// S-193: an unsaved draft is asked about, in the window that shows Settings, before anything takes its place or the app quits.
// Settings has a window of its own. Alice makes a snippet from her shell in
// the first: Settings' window has the draft and the focus. A second one made
// before the first is saved asks there, and Escape keeps the first; so does
// closing the tab. Asked again and told yes, the second takes its place.
#[scenario(id = "S-193", tags = ["app"])]
async fn an_unsaved_draft_is_asked_about_where_settings_is(w: &mut World) -> Result<()> {
    let (_laptop, alice, work) = alice_at_a_shell(w).await?;
    alice.does("settings.open", &[]).await?;
    alice.does("tab.to-new-window", &[]).await?;
    alice.sees_that("sees Settings in a second window", |s| s["window"]["id"] == "w2").await?;

    alice.does("window.focus", &["w1"]).await?;
    alice.goes_to_the_pane_of(&work).await?;
    alice.types(&work, "clear; printf 'echo one\\n'\r").await?;
    alice.sees(&work, "echo one").await?;
    alice.selects_the_first_line_of(&work).await?;
    alice.does("snippet.create", &[]).await?;
    alice.sees_that("is in Settings' window", |s| s["window"]["id"] == "w2").await?;
    alice.sees_the_snippet_form("", "echo one").await?;

    alice.does("window.focus", &["w1"]).await?;
    alice.types(&work, "clear; printf 'echo two\\n'\r").await?;
    alice.sees(&work, "echo two").await?;
    alice.selects_the_first_line_of(&work).await?;
    alice.does("snippet.create", &[]).await?;
    alice.sees_that("is asked in Settings' window", |s| s["window"]["id"] == "w2" && asks(s, "iscard")).await?;
    alice.presses("escape").await?;
    alice.sees_the_snippet_form("", "echo one").await?;

    alice.presses("cmd-w").await?;
    alice.sees_that("is asked before the tab closes", |s| asks(s, "iscard")).await?;
    alice.presses("escape").await?;
    alice.sees_the_snippet_form("", "echo one").await?;

    alice.does("window.focus", &["w1"]).await?;
    alice.does("snippet.create", &[]).await?;
    alice.sees_that("is asked again", |s| s["window"]["id"] == "w2" && asks(s, "iscard")).await?;
    alice.presses("enter").await?;
    alice.sees_the_snippet_form("", "echo two").await?;
    alice.presses("escape").await?;
    alice.sees_that("is asked before it is cancelled", |s| asks(s, "iscard")).await?;
    alice.presses("enter").await?;
    alice.sees_no_snippet_form().await
}

/// S-194: with more matching places than Jump anywhere lists, a snippet of the name typed is still found and run.
#[scenario(id = "S-194", tags = ["app"])]
async fn a_snippet_is_found_among_more_matching_places_than_are_listed(w: &mut World) -> Result<()> {
    let (laptop, alice, work) = alice_at_a_shell(w).await?;
    let folders: Vec<String> = (1..=55).map(|n| format!("deploy-{n:02}")).collect();
    laptop.has_folders(&folders.iter().map(String::as_str).collect::<Vec<_>>())?;
    for folder in &folders {
        alice.pins(&laptop, folder).await?;
    }
    let file = "[[snippet]]\nid = \"d\"\nname = \"Deploy\"\ncommand = \"echo deployed-$((8+8))\"\n";
    has_snippets(&alice, file, &[("Deploy", "echo deployed-$((8+8))")]).await?;
    alice.goes_to_the_pane_of(&work).await?;
    alice.finds_the_snippet("Deploy").await?;
    alice
        .sees_that("sees more matching than are listed", |s| {
            s["jump"]["count"].as_u64().is_some_and(|n| n > 50)
                && s["jump"]["items"].as_array().is_some_and(|i| i.len() == 50)
        })
        .await?;
    alice.presses("escape").await?;
    alice.picks_the_snippet("Deploy").await?;
    alice.sees(&work, "deployed-16").await
}
