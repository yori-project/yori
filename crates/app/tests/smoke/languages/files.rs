//! `test_language_files`: a machine's folders, a file in the viewer and its
//! find field, in the language made for tests.
//!
//! `test_language_changes`: the changes view, its git menu, its pickers and
//! the branch switcher, in the same language.

use super::*;
use crate::part2::strs;

pub(super) const SETTINGS: Option<&str> = Some("language = \"qps-Ploc\"\ncursor_blink = false\n");

/// What the views draw as it is in every language: the keys and signs of
/// their buttons, a changed file's mark, git's own words, and the folders,
/// files and branches made here where they are drawn beside others.
const AS_WRITTEN: [&str; 10] =
    ["Aa", ".*", "M", "git", "HEAD", "main", "topic", "feature", "~/notes", "old.txt → renamed.txt"];

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_files() {
    let app = Smoke::with_settings("test_language_files", SETTINGS, (1280.0, 900.0), &[]);
    app.until_ready();
    let me = app.local_name();
    let folder = app.h().join("notes");
    std::fs::create_dir_all(folder.join("empty")).unwrap();
    std::fs::write(folder.join("main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(folder.join("logo.bin"), [0u8, 159, 146, 150]).unwrap();
    std::fs::write(folder.join("latin1.txt"), b"caf\xe9\n").unwrap();
    std::fs::write(folder.join("long.txt"), "x".repeat(20_000)).unwrap();

    app.run_with("machine.folders", &[&me]);
    app.run_with("folder.toggle", &[&me, "notes"]);
    app.run_with("folder.toggle", &[&me, "notes/empty"]);
    app.run_with("pin.add", &[&me, "notes"]);
    let empty = |r: &Value| r["kind"] == "note" && r["note"].as_str().is_some_and(|note| note.starts_with('⟦'));
    app.until("the empty folder said so", |s| s["sidebar"]["files"].as_array().is_some_and(|r| r.iter().any(empty)));
    assert_files(&app);

    let open = |file: &str| {
        let path = format!("notes/{file}");
        app.run_with("file.open", &[&me, &path]);
        app.until(file, |s| s["viewer"]["path"] == path.as_str() && s["viewer"]["state"] != "reading");
        assert_files(&app);
    };
    for file in ["logo.bin", "latin1.txt", "long.txt", "gone.txt", "main.rs"] {
        open(file);
    }
    app.run_with("viewer.find", &["nowhere"]);
    app.until("nothing found", |s| s["viewer"]["find"]["matches"] == 0);
    assert_files(&app);
    app.run_with("viewer.find", &["main"]);
    app.until("found", |s| s["viewer"]["find"]["matches"] == 1);
    assert_files(&app);
    app.key("escape");
    app.type_text("x");
    app.until("changed", |s| s["viewer"]["dirty"] == true);
    app.run("viewer.reload");
    app.until("asked first", |s| s["prompt"]["text"].is_string());
    assert_over(&app, "files.reload_question");
}

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_changes() {
    let mut app = Smoke::with_settings("test_language_changes", SETTINGS, (1280.0, 900.0), &[]);
    app.until_ready();
    app.sh(
        "api",
        "git init -q -b main && git config user.name alice && git config user.email alice@example.invalid && \
         seq 1 40 > notes.txt && printf '\\000\\001' > logo.bin && echo old > old.txt && git add -A && \
         git commit -qm first && git branch feature && git switch -qc topic && echo more >> old.txt && \
         git commit -qam second && git mv old.txt renamed.txt && sed 's/^30$/thirty/' notes.txt > n && \
         mv n notes.txt && printf '\\000\\001\\002' > logo.bin && echo new > new.txt",
    );
    app.open_in("api");
    app.run("changes.open");
    app.until("the changes listed", |s| {
        s["changes"]["reading"] == false && s["changes"]["files"].as_array().is_some_and(|all| all.len() == 4)
    });
    for _ in 0..4 {
        assert_files(&app);
        app.run("changes.next-file");
    }
    app.run("changes.layout");
    assert_files(&app);
    app.run("changes.layout");
    app.run("changes.compare");
    app.until("this branch's changes", |s| s["changes"]["compare"] == "branch" && s["changes"]["reading"] == false);
    assert_files(&app);
    app.run("changes.compare");
    app.until("the uncommitted ones", |s| s["changes"]["compare"] == "uncommitted" && s["changes"]["reading"] == false);

    app.run_with("changes.discard-file", &["notes.txt"]);
    app.until("asked first", |s| s["prompt"]["text"].is_string());
    assert_over(&app, "changes.discard_question");
    app.key("escape");
    assert_git_menu(&app);
    assert_branches(&app);
}

/// The git menu with each of its submenus, a stash's outcome under the
/// header, and the list a stash is picked from.
fn assert_git_menu(app: &Smoke) {
    click_message(app, "commands.git_menu");
    let s = app.until("the git menu", |s| s["changes"]["menu"]["open"] == true);
    let buttons = s["buttons"].as_array().unwrap().iter();
    let submenus: Vec<&Value> = buttons.filter(|b| b["message"] == "changes.submenu").collect();
    assert_eq!(submenus.len(), 3, "{submenus:?}");
    for (row, name) in submenus.into_iter().zip(["commit", "branch", "stash"]) {
        app.click_rect(&row["rect"]);
        app.until(name, |s| s["changes"]["menu"]["submenu"] == name);
        assert_over(app, "changes.pull");
    }
    app.key("escape");
    app.key("escape");
    app.until("the git menu closed", |s| s["changes"]["menu"]["open"] == false);
    app.run("git.stash");
    app.until("stashed", |s| s["changes"]["outcome"]["ok"] == true && s["changes"]["reading"] == false);
    assert_files(app);
    app.run("git.stash-drop");
    app.until("the stashes to pick from", |s| s["changes"]["picker"]["listed"] == true);
    assert_over(app, "changes.drop_a_stash");
    app.key("escape");
    app.run("git.stash-pop");
    app.until("popped", |s| s["changes"]["outcome"]["ok"] == true && s["changes"]["reading"] == false);
}

/// The branch switcher, with a branch to create, and its question.
fn assert_branches(app: &Smoke) {
    app.run("git.switch-branch");
    app.until("the switcher, listed", |s| s["switcher"]["listed"] == true);
    assert_over(app, "changes.switch_hint");
    app.type_text("fea");
    app.until("a branch to create", |s| s["switcher"]["filter"] == "fea");
    assert_over(app, "changes.create_branch");
    app.key("escape");
    app.run_with("git.switch-branch", &["feature"]);
    app.until("asked first", |s| s["prompt"]["text"].is_string());
    assert_over(app, "words.sentences");
}

/// Every word drawn is a pack's, or a name, path or line of the files shown.
pub(super) fn assert_files(app: &Smoke) {
    assert_theirs_known(app, &all_texts(app));
}

/// As [`assert_files`], for what a menu or a question draws over the rest,
/// from its message `first` on.
pub(super) fn assert_over(app: &Smoke, first: &str) {
    assert_theirs_known(app, &texts_from(app, first));
}

fn assert_theirs_known(app: &Smoke, texts: &[Value]) {
    let state = app.state();
    let lines = lines_of(&state);
    let mut planted = planted_on(&state);
    // Commits, line numbers, how many lines changed and where a hunk starts; and a
    // line's coloured runs, or as much of it or of a path as fits.
    let known = |words: &&str| {
        let start = words.trim_matches('…').trim_start_matches(['+', '-', ' ']);
        let commit = words.len() == 7 && words.chars().all(|c| c.is_ascii_hexdigit());
        commit || !words.contains(char::is_alphabetic) || lines.iter().any(|line| line.contains(start))
    };
    let drawn = texts.iter().flat_map(parts).filter(|part| part["from"] == "theirs");
    planted.extend(drawn.filter_map(|part| part["text"].as_str()).filter(known).map(str::to_string));
    assert_words_from_packs(texts, &borrowed(&planted));
}

/// The lines of the file in the viewer, a picker's, and those and the paths
/// of a worktrees tab.
fn lines_of(state: &Value) -> Vec<String> {
    let mut lines = values_of(&state["changes"]["picker"], &["label"]);
    lines.extend(values_of(&state["agents_view"], &["line"]));
    if state["viewer"].is_object() {
        lines.extend(strs(&state["viewer"]["rows"]).into_iter().map(str::to_string));
    }
    let worktrees = &state["worktrees"];
    lines.extend(values_of(worktrees, &["path"]));
    for shown in [&worktrees["detail"]["diff"], &worktrees["detail"]["text"]] {
        lines.extend(shown["lines"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string));
    }
    lines
}

fn planted_on(state: &Value) -> Vec<String> {
    let mut planted = names_in(state);
    planted.extend(AS_WRITTEN.map(str::to_string));
    let named = ["name", "path", "folder", "file", "branch", "base", "from", "filter", "subject", "value", "language"];
    for part in ["sidebar", "changes", "switcher", "viewer", "worktrees", "tabs", "panes", "agents_view"] {
        planted.extend(values_of(&state[part], &named));
    }
    // The Agents view's machines, drawn in capitals over their agents.
    planted.extend(values_of(&state["agents_view"], &["title"]).iter().map(|title| title.to_uppercase()));
    // A diff's lines, behind the sign of what was done to each.
    let lines = values_of(&state["changes"]["lines"], &["text"]);
    planted.extend(lines.iter().flat_map(|line| [" ", "+", "-"].map(|sign| format!("{sign}{line}"))));
    planted
}
