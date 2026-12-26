//! The worktrees tab as the automation socket's `state` says it (client.md,
//! "Automation surface"): what the tab shows, as JSON, for tests and agents to
//! read instead of pixels.

use super::batch::{Phase, Review};
use super::clean_up::CleanUp;
use super::detail::Detail;
use super::rows::{Age, Line, Row, heading_words, size_words};
use super::tree::TreeRow;
use super::view::View;
use crate::language::Said;
use crate::model::changes::Row as DiffRow;
use crate::model::viewer::Shown;
use crate::model::workspace::Workspace;
use serde_json::{Value, json};
use yori_client::git::Compare;
use yori_client::worktrees::ComparedWith;

/// `state`'s `worktrees`: the worktrees tab the commands act on (the
/// focused one, else the one opened last), or null.
pub fn worktrees_json(w: &Workspace) -> Value {
    let Some((pane, view)) = w.worktrees_view() else { return Value::Null };
    let says = |said| words(w, said);
    let listing = w.worktrees.listings.get(&view.machine);
    let shown = view.detail.as_ref().map(|d| d.path());
    let rows: Vec<Value> = w
        .worktrees_rows(pane)
        .iter()
        .map(|row| match row {
            Row::Repository { path, name, bare, worktrees, size } => json!({
                "kind": "repository",
                "path": path.display().to_string(),
                "name": name,
                "bare": bare,
                "worktrees": worktrees,
                "size": size.bytes(),
                "words": words(w, heading_words(*worktrees, *size)),
            }),
            Row::Worktree(line) => {
                let mut row = line_json(w, view, line);
                row["selected"] = json!(view.selected.as_deref() == Some(line.path.as_path()));
                row["ready"] = json!(listing.is_some_and(|l| l.is_ready(&line.path)));
                row["checked"] = json!(view.batch.checked.contains_key(&line.path));
                row["shown"] = json!(shown == Some(line.path.as_path()));
                row
            }
        })
        .collect();
    json!({
        "pane": pane.to_string(),
        "machine": view.machine.as_str(),
        "machine_name": view.machine_name,
        "title": says(view.title()),
        "shown": w.layout.active().is_some_and(|t| t.root.contains(pane)),
        "listed": listing.is_some_and(|l| l.list.is_some()),
        "reading": listing.is_some_and(|l| l.reading),
        // How many asks have been answered (a test waits for the next).
        "reads": listing.map_or(0, |l| l.reads),
        // How many lists came again by themselves, with sizes measured since.
        "measured": listing.map_or(0, |l| l.measured),
        "problem": listing.and_then(|l| l.problem.clone()).map(says),
        "searched_at": listing.and_then(|l| l.list.as_ref()).map(|l| l.searched_at),
        "cut": listing.and_then(|l| l.list.as_ref()).is_some_and(|l| l.cut),
        "said": view.said.clone().map(says),
        "selected": view.selected.as_ref().map(|p| p.display().to_string()),
        "rows": rows,
        "detail": view.detail.as_ref().map(|d| detail_json(w, d)),
        "ready_only": view.batch.ready_only,
        "checked":view.batch.checked.len(),
        "batch":view.batch.review.as_ref().map(|review| batch_json(w, review)),
        "dialog": view.clean_up.as_ref().map(|dialog| dialog_json(w, dialog)),
    })
}

/// `said` in the language shown.
fn words(w: &Workspace, said: impl Into<Said>) -> String {
    w.languages.show(&said.into()).text().to_string()
}

fn batch_json(w: &Workspace, review: &Review) -> Value {
    let phase = match review.phase {
        Phase::Checking(_) => "checking",
        Phase::Review => "review",
        Phase::Removing(_) => "removing",
        Phase::Verifying(_) => "verifying",
        Phase::Done => "done",
    };
    let items: Vec<_> = review
        .items
        .iter()
        .map(|item| {
            json!({
                "path":item.path.display().to_string(),"head":words(w, item.head()),"status":words(w, item.status()),
            })
        })
        .collect();
    json!({
        "phase":phase, "items":items, "removed":review.removed(), "delete_branches":review.delete_branches,
        "result": (review.phase == Phase::Done).then(|| words(w, review.result())),
    })
}

fn age(w: &Workspace, age: Option<Age>) -> Value {
    age.map_or(Value::Null, |a| json!({"short": words(w, a.short), "exact": a.exact}))
}

fn compared_json(compare: &Compare) -> Value {
    match compare {
        Compare::WorkingTree(ComparedWith::MergeBase { branch, commit, .. }) => {
            json!({"with": "merge-base", "branch": branch, "commit": commit})
        }
        Compare::WorkingTree(ComparedWith::Head) => json!({"with": "head"}),
        Compare::WorkingTree(ComparedWith::Nothing) => json!({"with": "nothing"}),
        Compare::Uncommitted | Compare::Branch => Value::Null,
    }
}

/// A worktree's row, its terminals named as drawn.
fn line_json(w: &Workspace, view: &View, line: &Line) -> Value {
    let terminals: Vec<String> =
        line.terminals.iter().map(|id| words(w, w.terminal_place(&view.machine, id))).collect();
    let now = std::time::Instant::now();
    let seen = |at: u64| w.worktrees.listings.get(&view.machine).and_then(|l| l.age(at, now));
    json!({
        "kind": "worktree",
        "path": line.path.display().to_string(),
        "name": line.name,
        "head": words(w, line.head.clone()),
        "marks": line.marks.iter().map(|m| words(w, m.words())).collect::<Vec<_>>(),
        "made": age(w, line.made.and_then(seen)),
        "last_commit": age(w, line.last_commit.and_then(seen)),
        "against": line.against.as_ref().map(|a| json!({
            "base": a.base,
            "ahead": a.counts.ahead,
            "behind": a.counts.behind,
            "files_changed": a.counts.files_changed,
            "insertions": a.counts.insertions,
            "deletions": a.counts.deletions,
        })),
        "uncommitted": line.uncommitted,
        "unreadable": line.unreadable.clone().map(|why| words(w, why)),
        "terminals": terminals,
        // Its size on disk in bytes (null: not measured yet, or it couldn't
        // be), and as its card says it.
        "size": line.size.bytes(),
        "size_words": words(w, size_words(line.size)),
        "merged": line.is_merged(),
    })
}

fn tree_json(w: &Workspace, row: &TreeRow) -> Value {
    match row {
        TreeRow::Entry { path, name, folder, expanded, depth, mark, changed } => json!({
            "path": path,
            "name": name,
            "folder": folder,
            "expanded": expanded,
            "depth": depth,
            "mark": mark.map(|m| m.letter()),
            "changed": changed,
        }),
        TreeRow::More { folder, hidden, depth } => json!({"more": hidden, "folder": folder, "depth": depth}),
        TreeRow::Note { text, depth } => json!({"note": w.languages.show(text).text(), "depth": depth}),
    }
}

fn detail_json(w: &Workspace, detail: &Detail) -> Value {
    let says = |said: &Said| words(w, said.clone());
    let changes = &detail.changes;
    let rows = changes.rows(w.diff_layout);
    let diff = changes.file().filter(|_| detail.text.is_none()).map(|(_, file)| {
        let (added, removed) = file.counts();
        json!({
            "path": file.path,
            "change": file.change.word(),
            "added": added,
            "removed": removed,
            "binary": file.binary,
            "hunks": file.hunks.len(),
            "rows": rows.len(),
            "lines": rows.iter().flat_map(row_lines).collect::<Vec<_>>(),
        })
    });
    let text = detail.text.as_ref().map(|(path, viewer)| {
        json!({
            "path": path,
            "state": match &viewer.shown { Shown::Reading => "reading", Shown::Doc(_) => "shown", Shown::Failed(_) => "failed" },
            "error": match &viewer.shown { Shown::Failed(why) => Some(says(why)), _ => None },
            "lines": viewer.doc().map(|d| d.lines.clone()),
            "notes": viewer.doc().map(|d| d.notes().iter().map(says).collect::<Vec<_>>()).unwrap_or_default(),
            "top": viewer.top,
        })
    });
    json!({
        "path": detail.path().display().to_string(),
        "gone": detail.gone,
        "unreadable": detail.unreadable.as_ref().map(says),
        "reading": changes.reading,
        "read": changes.read.is_some(),
        "problem": changes.problem.as_ref().map(says),
        // What its machine's daemon compared it with, which the diff starts from.
        "compared_with": compared_json(&changes.compare),
        "layout": w.diff_layout.word(),
        "tree": detail.tree_rows().iter().map(|row| tree_json(w, row)).collect::<Vec<_>>(),
        "file": detail.selected(),
        "diff": diff,
        "text": text,
    })
}

/// The text of each line a diff's row draws: a line; side by side, the
/// old side's then the new side's where they differ.
fn row_lines(row: &DiffRow) -> Vec<String> {
    match row {
        DiffRow::Line(cell) => vec![cell.text.clone()],
        DiffRow::Pair(old, new) => {
            let new = new.iter().filter(|new| old.as_ref() != Some(*new));
            old.iter().chain(new).map(|cell| cell.text.clone()).collect()
        }
        _ => Vec::new(),
    }
}

fn dialog_json(w: &Workspace, dialog: &CleanUp) -> Value {
    let says = |said: Said| words(w, said);
    json!({
        "path": dialog.lose.path.display().to_string(),
        "name": dialog.lose.name,
        "question": words(w, dialog.question()),
        "lines": dialog.lose.lines.iter().cloned().map(says).collect::<Vec<_>>(),
        "branch": dialog.lose.branch,
        "delete_branch": dialog.delete_branch(),
        "button": words(w, dialog.button().label()),
        "default": if dialog.remove_is_default() { "remove" } else { "cancel" },
        "said": dialog.said().cloned().map(says),
        "removing": dialog.is_removing(),
        // Whether its first button takes a press now: not while it checks
        // or removes, nor for a double-click's time after Remove anyway shows.
        "ready": dialog.takes_press(std::time::Instant::now()),
    })
}
