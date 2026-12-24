//! What `state`'s `changes` says of the git menu (scenarios.md, "App people"),
//! so a scenario checks it without pixels: `sync` (the button's label, what a
//! click runs, why it wouldn't), `menu` (whether it's open, every row with why
//! it is dimmed, each submenu's rows under its row, the row the keys are on,
//! the open submenu), `picker` and `field` while they're open, `conflicts`,
//! `stashes`, and `outcome` (what the last action said, and the git
//! command "Run in a terminal" would run).

use super::changes::{List, View};
use super::git_actions::{Over, sync};
use super::git_menu::navigation::GitMenu;
use super::git_menu::{self, Entry, Row, Sub};
use super::git_picker::Picker;
use crate::language::{Languages, Said};
use serde_json::{Value, json};

/// `changes`, the view's own, with the git menu's fields added.
pub fn extended(mut changes: Value, view: &View, languages: &Languages) -> Value {
    let stashes = view.read.as_ref().map(|r| r.facts().stashes.as_slice()).unwrap_or_default();
    let actions = &view.actions;
    changes["sync"] = sync(view).map_or(Value::Null, |s| {
        json!({
            "label": says(languages, s.label),
            "runs": s.steps.iter().map(|step| step.word()).collect::<Vec<_>>(),
            "reason": s.reason.map(|why| says(languages, why)),
        })
    });
    changes["menu"] = menu(view, languages);
    changes["picker"] = match &actions.over {
        Some(Over::Picker(p)) => picker(p, languages),
        _ => Value::Null,
    };
    changes["field"] = actions.field.as_ref().map_or(
        Value::Null,
        |f| json!({"purpose": f.purpose.word(), "text": f.text, "hint": says(languages, f.purpose.hint())}),
    );
    changes["conflicts"] = json!(view.files(List::Conflicts).len());
    changes["stashes"] = stashes
        .iter()
        .map(|s| json!({"index": s.index, "name": s.name(), "subject": s.subject, "age": s.age}))
        .collect();
    changes["outcome"] = actions.outcome.as_ref().map_or(
        Value::Null,
        |o| json!({"ok": o.ok, "text": says(languages, o.text.clone()), "run_in_terminal": o.terminal}),
    );
    changes
}

/// How `files[].list` says which list a file is in.
pub fn list_word(list: List) -> &'static str {
    match list {
        List::Staged => "staged",
        List::Unstaged => "not-staged",
        List::Branch => "branch",
        List::Conflicts => "conflicts",
        List::WorkingTree => "working-tree",
    }
}

fn sub_word(sub: Sub) -> &'static str {
    match sub {
        Sub::Commit => "commit",
        Sub::Branch => "branch",
        Sub::Stash => "stash",
    }
}

fn row(view: &View, row: &Row, languages: &Languages) -> Value {
    let items = match row.entry {
        Entry::Open(sub) => json!(rows(view, &git_menu::sub(view, sub), languages)),
        _ => Value::Null,
    };
    json!({
        "label": says(languages, row.label.clone()),
        "dimmed": row.reason.is_some(),
        "reason": row.reason.clone().map(|why| says(languages, why)),
        "items": items,
    })
}

fn rows(view: &View, rows: &[Row], languages: &Languages) -> Vec<Value> {
    rows.iter().map(|r| row(view, r, languages)).collect()
}

fn menu(view: &View, languages: &Languages) -> Value {
    let open: Option<&GitMenu> = match &view.actions.over {
        Some(Over::Menu(menu)) => Some(menu),
        _ => None,
    };
    let submenu = open.and_then(|m| m.open);
    json!({
        "open": open.is_some(),
        "items": rows(view, &git_menu::top(view), languages),
        "selected": open.and_then(|m| m.selected),
        "submenu": submenu.map(|(sub, _)| sub_word(sub)),
        "submenu_selected": submenu.and_then(|(_, selected)| selected),
    })
}

fn picker(p: &Picker, languages: &Languages) -> Value {
    json!({
        "purpose": p.purpose.word(),
        "filter": p.filter,
        "items": p.shown().iter().map(|i| json!({"value": i.value, "label": i.label, "meta": i.meta.clone().map(|m| says(languages, m))})).collect::<Vec<_>>(),
        "selected": p.selected,
        "listed": p.items.is_some(),
        "problem": p.problem.clone().map(|why| says(languages, why)),
    })
}

/// `said` in the language shown.
fn says(languages: &Languages, said: impl Into<Said>) -> String {
    languages.show(&said.into()).text().to_string()
}
