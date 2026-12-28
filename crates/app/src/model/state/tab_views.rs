//! The tabs that show something other than terminals, as `state` says
//! them: the session history, the changes view and the viewer.

use super::super::workspace::Workspace;
use super::{UiFacts, rich_view};
use crate::language::Said;
use crate::language::messages::changes;
use serde_json::{Value, json};

/// The session history tab shown (scenarios.md, "App
/// people"), else null: its machine and session, each entry exactly as
/// drawn, newest first (its number, time, day heading, words, people in
/// their member colours, and its Resume button: the agent's program and
/// whether it can run now), whether older ones are kept,
/// whether a read is under way, and what it says instead (why it can't
/// read or resume, or that nothing is recorded yet).
pub(super) fn history_json(w: &Workspace, ui: &UiFacts) -> Value {
    let Some((pane, v)) = w.history_shown() else { return Value::Null };
    let lines = w.history_lines(pane);
    let shown = |said: Said| w.languages.show(&said).text().to_string();
    let colours = w.history_colours(v, &lines);
    let colour = |i: usize| ui.members[i.min(super::super::presence::COLOURS - 1)].colour.to_hex();
    let entries: Vec<Value> = lines
        .iter()
        .map(|l| {
            json!({
                "number": l.entry.number,
                "at": l.entry.at,
                "day": shown(l.day.clone().into()),
                "time": l.time,
                "text": shown(l.text.clone().into()),
                "people": l.people.iter().map(|p| json!({
                    "name": p.name,
                    "initials": p.initials,
                    "colour": colour(super::super::workspace::history_colour(p, &colours)),
                })).collect::<Vec<_>>(),
                "resume": l.resume.as_ref().map(|r| json!({"program": r.program(), "can_run": r.can_run()})),
            })
        })
        .collect();
    json!({
        "machine": v.machine.as_str(),
        "machine_name": v.machine_name,
        "session": v.session.as_str(),
        "session_name": w.place_name(&v.place).unwrap_or(&v.session_name),
        "entries": entries,
        "more": v.more,
        "loading": v.loading(),
        "said": v.said().map(shown),
    })
}

/// The changes view the commands act on (the focused one, else the one
/// opened last), or null (scenarios.md, "App people").
pub(super) fn changes_json(w: &Workspace) -> Value {
    let says = |said: &Said| w.languages.show(said).text().to_string();
    let Some((pane, v)) = w.changes_view() else { return Value::Null };
    let status = v.read.as_ref().map(|r| r.status());
    let rows = v.rows(w.diff_layout);
    let changes = json!({
        "pane": pane.to_string(),
        "machine": v.machine.as_str(),
        "root": v.root().map(|r| r.display().to_string()),
        "title": w.languages.show(&v.title()).text(),
        "shown": w.layout.active().is_some_and(|t| t.root.contains(pane)),
        "branch": status.and_then(|s| s.branch.clone()),
        "upstream": status.and_then(|s| s.upstream.clone()),
        "ahead": status.filter(|s| s.upstream.is_some()).map(|s| s.ahead),
        "behind": status.filter(|s| s.upstream.is_some()).map(|s| s.behind),
        "compare": match v.compare { yori_client::git::Compare::Uncommitted => "uncommitted", yori_client::git::Compare::Branch => "branch", yori_client::git::Compare::WorkingTree(_) => "working-tree" },
        "base": v.read.as_ref().and_then(|r| r.base()),
        "layout": w.diff_layout.word(),
        "files": files_json(w, v),
        "selected": v.file().map(|(_, f)| f.path.clone()),
        "list_scroll": v.list_scroll,
        "hunk": v.hunk,
        "rows": rows.len(),
        "folds": rows.iter().filter(|r| matches!(r, super::super::changes::Row::Fold { .. })).count(),
        "words": rows.iter().any(|r| match r {
            super::super::changes::Row::Line(c) => !c.words.is_empty(),
            super::super::changes::Row::Pair(a, b) => a.iter().chain(b).any(|c| !c.words.is_empty()),
            _ => false,
        }),
        "highlight": super::super::changes::syntax::state::highlight_json(v, &w.languages),
        "lines": super::super::changes::syntax::state::lines_json(v, &rows),
        "notes": rows.iter().filter_map(|r| match r { super::super::changes::Row::Note(n) => Some(says(&n.clone().into())), super::super::changes::Row::Big(n) => Some(says(&changes::big(*n).into())), _ => None }).collect::<Vec<_>>(),
        "commit": says(&v.commit_label().into()),
        "message": v.message,
        "editing": v.editing,
        "reading": v.reading,
        "busy": v.busy(),
        "said": v.said.as_ref().map(|s| json!({"ok": s.ok, "text": says(&s.text)})),
        "problem": v.problem.as_ref().map(says),
        "no_git": v.no_git,
        "cut": v.read.as_ref().is_some_and(|r| r.cut()),
        "stage_all": all_button_json(w, v, super::super::changes::List::Unstaged),
        "unstage_all": all_button_json(w, v, super::super::changes::List::Staged),
    });
    super::super::git_state::extended(changes, v, &w.languages)
}

/// Stage all (Not staged) or Unstage all (Staged): null while not drawn,
/// else why it is dimmed.
fn all_button_json(w: &Workspace, v: &super::super::changes::View, list: super::super::changes::List) -> Value {
    v.all_button(list).map_or(
        Value::Null,
        |b| json!({"reason": b.dimmed.as_ref().map(|why| w.languages.show(why).text().to_string())}),
    )
}

/// What a file's row in Not staged offers, whether or not it is hovered:
/// null, or its label, whether it asks first and why it is dimmed.
fn discard_json(
    w: &Workspace,
    v: &super::super::changes::View,
    list: super::super::changes::List,
    path: &str,
) -> Value {
    let offer = Some(list).filter(|l| *l == super::super::changes::List::Unstaged).and_then(|_| v.offer(path));
    offer.map_or(
        Value::Null,
        |o| json!({"label": w.languages.show(&super::super::changes::discard_label(o.kind).into()).text(), "asks": o.asks, "reason": o.dimmed.as_ref().map(|why| w.languages.show(why).text().to_string())}),
    )
}

/// How many of a Not staged file's `hunks` offer Discard hunk.
fn discard_hunks(
    v: &super::super::changes::View,
    list: super::super::changes::List,
    path: &str,
    hunks: usize,
) -> usize {
    if list != super::super::changes::List::Unstaged {
        return 0;
    }
    (0..hunks).filter(|n| v.hunk_offered(path, *n)).count()
}

/// The files a changes view lists, in order, each with its counts and
/// whether it is the one shown.
fn files_json(w: &Workspace, v: &super::super::changes::View) -> Vec<Value> {
    v.entries()
        .into_iter()
        .map(|(list, i)| {
            let f = &v.files(list)[i];
            let (added, removed) = f.counts();
            json!({
                "path": f.path,
                "from": f.from,
                "change": f.change.word(),
                "list": super::super::git_state::list_word(list),
                "staged": list == super::super::changes::List::Staged,
                "added": added,
                "removed": removed,
                "binary": f.binary,
                "hunks": f.hunks.len(),
                "selected": v.selected.as_ref() == Some(&(list, f.path.clone())),
                "discard": discard_json(w, v, list, &f.path),
                "discard_hunks": discard_hunks(v, list, &f.path, f.hunks.len()),
            })
        })
        .collect()
}

/// The viewer tab shown, if the tab shown is one: its file as
/// asked (`path`, from home) and as read (`file`), its machine, the rows
/// in view, and what it says of the file. `null` otherwise.
pub(super) fn viewer(w: &Workspace) -> Value {
    let Some((pane, v)) = w.shown_viewer() else { return Value::Null };
    viewer_json(w, pane, v)
}

pub(super) fn viewers(w: &Workspace) -> Vec<Value> {
    w.viewers.iter().map(|(p, v)| viewer_json(w, *p, v)).collect()
}

fn viewer_json(w: &Workspace, pane: crate::model::layout::PaneId, v: &crate::model::viewer::Viewer) -> Value {
    use super::super::viewer::Shown;
    let host = w.viewer_host(pane);
    let says = |said: &Said| w.languages.show(said).text().to_string();
    let doc = match &v.shown {
        Shown::Doc(d) => Some(d.as_ref()),
        _ => None,
    };
    json!({
        "pane": pane.to_string(),
        "machine": v.machine.as_str(),
        "path": v.path,
        "file": v.file.as_ref().map(|f| f.display().to_string()),
        "name": v.name(),
        "read_only": !v.is_editable(),
        "highlight_lines": v.highlight_lines,
        "host_pane": host.map(|(p,_)|p.to_string()),
        "host_terminal": host.and_then(|(p,_)|w.panes.get(&p)?.terminal.as_ref().map(|t|t.as_str())),
        "ratio": host.map(|(_,r)|r),
        "dirty": v.is_dirty(),
        "saving": v.saving,
        "cursors": v.editor.as_ref().map_or(0, |e| e.cursor_count()),
        "cursor": v.editor.as_ref().map(|e| { let (l, c) = e.primary_visual(); [l, c] }),
        "conflict": v.conflict.as_ref().map(says),
        "state": match &v.shown { Shown::Reading => "reading", Shown::Doc(_) => "shown", Shown::Failed(_) => "failed" },
        "error": match &v.shown { Shown::Failed(why) => Some(says(why)), _ => None },
        "reading": v.reading,
        // How many reads of it have come back (a test waits for the next).
        "reads": v.reads,
        "rows": v.rows_in_view(),
        "top": v.top,
        "lines": doc.map(|d| d.lines.len()),
        "size": doc.map(|d| d.size),
        "highlighted": doc.is_some_and(|d| d.highlighted()),
        "language": doc.and_then(|d| d.language),
        "binary": doc.is_some_and(|d| d.binary),
        "cut": doc.is_some_and(|d| d.cut),
        "encoding": doc.map(|d| d.encoding.word()),
        "notes": doc.map(|d| d.notes().iter().map(says).collect::<Vec<_>>()).unwrap_or_default(),
        "mode": v.has_preview_toggle().then(|| if v.in_preview() { "preview" } else { "source" }),
        "image": rich_view::image_json(w, v),
        "markdown": rich_view::markdown_json(w, v),
        "stamp": v.stamp.map(|s| s.to_string()),
        "selection": v.selection_text(),
        "find": v.find.as_ref().map(|f| json!({"query": f.query, "matches": f.matches.len(), "current": f.current})),
    })
}
