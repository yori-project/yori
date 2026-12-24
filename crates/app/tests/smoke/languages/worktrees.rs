//! `test_language_worktrees`: a machine's worktrees tab, one's files, a clean
//! up of several and Clean up's dialog, in the language made for tests.

use super::files::{SETTINGS, assert_files, assert_over};
use super::*;

/// A merged worktree, one ahead with changes, a locked one off any branch
/// and one whose folder is gone.
const REPOSITORY: &str = "git init -q -b main && git config user.name alice && \
    git config user.email alice@example.invalid && mkdir src && echo one > src/main.rs && echo old > same.txt && \
    git add -A && git commit -qm first && git worktree add -q -b done ../done && \
    git worktree add -q -b draft ../draft && git worktree add -q --detach ../spike && git worktree lock ../spike && \
    git worktree add -q -b lost ../lost && rm -r ../lost && cd ../draft && echo two >> src/main.rs && \
    git commit -qam second && echo three >> src/main.rs && echo new > new.txt";

#[test]
#[ignore = "needs a display server: just app-smoke"]
fn test_language_worktrees() {
    // Made first: the daemon searches as the app starts.
    let mut app = Smoke::build("test_language_worktrees", SETTINGS, (1280.0, 900.0), &[], false, false);
    app.sh("api", REPOSITORY);
    app.launch();
    app.until_ready();
    app.run("worktrees.open");
    app.until("four worktrees, measured", |s| {
        let rows = s["worktrees"]["rows"].as_array().cloned().unwrap_or_default();
        let settled = |row: &Value| row["size"].is_u64() || row["marks"].as_array().is_some_and(|m| !m.is_empty());
        rows.len() == 5 && rows.iter().skip(1).all(settled) && s["worktrees"]["reading"] == false
    });
    assert_files(&app);
    assert_exact_time_on_hover(&app, "made");
    assert_exact_time_on_hover(&app, "last_commit");
    click_row(&app, "draft");
    app.until("the changed file's diff", |s| s["worktrees"]["detail"]["diff"]["path"] == "src/main.rs");
    assert_files(&app);
    click_entry(&app, "same.txt");
    app.until("the unchanged file", |s| s["worktrees"]["detail"]["text"]["state"] == "shown");
    assert_files(&app);
    click_row(&app, "lost");
    app.until("the folder that is gone", |s| s["worktrees"]["detail"]["gone"] == true);
    assert_files(&app);

    app.run_with("worktrees.clean-up", &[&path_of(&app, "draft")]);
    let asked = |s: &Value| s["worktrees"]["dialog"]["ready"] == true;
    app.until("what would be lost", asked);
    assert_over(&app, "worktrees.remove_question");
    click_message(&app, "words.remove");
    let refused = |s: &Value| s["worktrees"]["dialog"]["said"].is_string() && asked(s);
    app.until("git's refusal", refused);
    assert_over(&app, "worktrees.remove_question");
    app.key("escape");
    app.until("cancelled", |s| s["worktrees"]["dialog"].is_null());
    assert_clean_up_of_several(&app);
}

/// Hovering when a worktree was `made`, or its `last_commit`, says the exact
/// time.
fn assert_exact_time_on_hover(app: &Smoke, when: &str) {
    let message = format!("worktrees.{when}");
    let s = app.state();
    let row = s["worktrees"]["rows"].as_array().unwrap().iter().find(|row| row["name"] == "draft").unwrap();
    let exact = row[when]["exact"].as_str().expect("an exact time").to_string();
    let says = |said: &Value, words: &str| {
        said["message"] == message.as_str() && said[words].as_str().is_some_and(|said| said.contains(&exact))
    };
    let age = s["buttons"].as_array().unwrap().iter().find(|b| says(b, "label")).expect("the age is to hover");
    let (x, y, w, h) = rect(&age["rect"]);
    assert!(!all_texts(app).iter().any(|text| says(text, "text")), "only on hover");
    app.input(json!([{"type": "pointer", "action": "move", "x": x + w / 2.0, "y": y + h / 2.0}]));
    app.until("the exact time", |_| all_texts(app).iter().any(|text| says(text, "text")));
}

/// Every worktree ticked and reviewed, those ready removed, and the results.
fn assert_clean_up_of_several(app: &Smoke) {
    for name in ["done", "draft", "spike", "lost"] {
        click_row(app, name);
        app.key("space");
    }
    app.until("all ticked", |s| s["worktrees"]["checked"] == 4);
    assert_files(app);
    click_message(app, "worktrees.review_cleanup");
    app.until("the review", |s| s["worktrees"]["batch"]["phase"] == "review");
    assert_over(app, "worktrees.remove_count_question");
    click_message(app, "worktrees.remove_count");
    app.until("the results", |s| s["worktrees"]["batch"]["phase"] == "done");
    assert_over(app, "worktrees.results");
    click_message(app, "words.done");
    app.until("the results closed", |s| s["worktrees"]["batch"].is_null());
    assert_files(app);
}

fn path_of(app: &Smoke, name: &str) -> String {
    let s = app.state();
    let row = s["worktrees"]["rows"].as_array().unwrap().iter().find(|row| row["name"] == name).cloned();
    row.unwrap_or_else(|| panic!("no {name}: {s}"))["path"].as_str().unwrap().to_string()
}

fn click_row(app: &Smoke, name: &str) {
    click_named(app, "worktrees.worktree", name);
    app.until(name, |s| s["worktrees"]["selected"].as_str().is_some_and(|path| path.ends_with(name)));
}

fn click_entry(app: &Smoke, path: &str) {
    click_named(app, "worktrees.file", path);
}

/// Click what the message `message` names, `value` in it.
fn click_named(app: &Smoke, message: &str, value: &str) {
    let named = |b: &&Value| b["message"] == message && b["label"].as_str().is_some_and(|label| label.contains(value));
    let find = |s: &Value| s["buttons"].as_array().and_then(|all| all.iter().find(named).cloned());
    let s = app.until(value, |s| find(s).is_some());
    app.click_rect(&find(&s).unwrap()["rect"]);
}
