//! The menus, dialogs and cards open over the window, as `state` says
//! them: the new-tab menu, Share, the SSH address card and Jump anywhere.

use super::super::workspace::Workspace;
use super::UiFacts;
use crate::language::{Said, Shown};
use crate::model::setup::Opened;
use crate::model::workspace::machine_settings::setup::{RowShown, RowState};
use serde_json::{Value, json};

pub(super) fn handover(workspace: &Workspace) -> Value {
    let Some(draft) = &workspace.win().handover else { return Value::Null };
    json!({ "source_pane": draft.source.pane.to_string(), "machine": draft.machine().as_str(),
        "session": draft.source.place.session.as_str(), "terminal": draft.source.terminal.as_str(),
        "bytes": draft.editor.text().len(), "phase": draft.phase.name(), "shown": draft.shown,
        "confirm_close": draft.confirm_close })
}

pub(super) fn state_fields(workspace: &Workspace, ui: &UiFacts) -> serde_json::Map<String, Value> {
    [
        ("jump", jump(workspace)),
        ("share", share(workspace, ui)),
        ("new_tab_menu", new_tab_menu(workspace)),
        ("ssh_card", ssh_card(workspace)),
        ("quick_start", quick_start(workspace)),
        ("agent_picker", agent_picker(workspace)),
        ("setup", setup(workspace)),
        ("handover", handover(workspace)),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value))
    .collect()
}

/// The new-tab menu, while it's open: its machine, its legacy `items` list
/// (terminal and installed agents), its full `rows` (including quick actions
/// and Customise), which is selected, and whether that machine is still being
/// looked at.
pub(super) fn new_tab_menu(w: &Workspace) -> Value {
    let Some(menu) = &w.win().new_tab_menu else { return Value::Null };
    let items = if menu.starts_tabs() { w.new_tab_items(&menu.machine) } else { Vec::new() };
    let rows = w.menu_rows(menu);
    let selected = Workspace::new_tab_selected_index(menu, &rows);
    let rows_json: Vec<Value> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| json!({"name": row.name, "says": row.says, "selected": selected == Some(i)}))
        .collect();
    json!({
        "machine": menu.machine.as_str(),
        "items": items.iter().map(|i| w.languages.show(&i.label()).text().to_string()).collect::<Vec<_>>(),
        "rows": rows_json,
        "selected": selected,
        "looking": w.installs.looking(&menu.machine),
    })
}

/// The Share dialog, while it's open (scenarios.md, "App
/// people"), else null: its session and machine, the choices, the key
/// code and the line the joiner runs, where they join from and a code for
/// anywhere's `y1:` address (the automation socket is the
/// user's own, 0600), whether it was copied, the join asked
/// about, what it said last, and People with access.
pub(super) fn share(w: &Workspace, ui: &UiFacts) -> Value {
    let Some(d) = &w.win().share else { return Value::Null };
    let says = |said: &Said| w.languages.show(said).text().to_string();
    let colour = |i: usize| ui.members[i.min(super::super::presence::COLOURS - 1)].colour.to_hex();
    let people: Vec<Value> = w
        .share_people()
        .iter()
        .map(|p| {
            let removing = d
                .removing
                .as_ref()
                .filter(|r| Some(r.preview.fingerprint) == p.key)
                .map(|r| says(&r.text(&d.session_name).into()));
            json!({
                "kind": p.kind.word(),
                "name": says(&p.called()),
                "role": super::super::role_words::role_name(p.role),
                "doing": says(&p.doing),
                "sub": says(&p.sub),
                "fingerprint": p.key.map(|k| k.to_string().replace(' ', "")),
                "colour": p.key.map(|_| colour(p.colour)),
                "initials": p.initials,
                "invite": p.invite.map(|i| i.to_string()),
                "removing": removing,
                "busy": p.key.is_some_and(|k| d.is_busy(&k)),
            })
        })
        .collect();
    let code = w.share_code().map(share_code);
    json!({
        "machine": d.machine.as_str(),
        "machine_name": d.machine_name,
        "session": d.session.as_str(),
        "session_name": d.session_name,
        "they_can": super::super::role_words::role_name(d.role),
        "works_for": d.works.duration().as_secs(),
        "from": super::super::share::join_from::place_word(d.from),
        "where_line": w.share_where_line().as_ref().map(says),
        "making": d.making.is_some(),
        "code": code,
        "copied": d.copied == Some(super::super::share::Copied::Line),
        "copied_address": d.copied == Some(super::super::share::Copied::Address),
        "question": d.question.as_ref().map(|q| json!({
            "name": q.name,
            "fingerprint": q.fingerprint.to_string().replace(' ', ""),
            "digits": super::super::share::shown_digits(&q.digits),
            "text": says(&q.text(&d.session_name).into()),
            "answerable": q.answerable(std::time::Instant::now()),
        })),
        "said": d.said.as_ref().map(|told| says(told.words())),
        "unreachable": w.share_unreachable().as_ref().map(says),
        "read": w.access_of(&d.machine).is_some(),
        "people": people,
        "waiting": w.pending_questions.iter().map(|q| json!({"name": q.name, "fingerprint": q.fingerprint.to_string().replace(' ', ""), "deferred": q.deferred})).collect::<Vec<_>>(),
    })
}

/// The key code shown: the code, the line the joiner runs, what it grants,
/// its invite, and its `y1:` address where it is a code for anywhere.
fn share_code(i: &super::super::share::Invitation) -> Value {
    json!({
        "code": i.code,
        "line": i.line,
        "role": super::super::role_words::role_name(i.invite.role),
        "invite": i.invite.id.to_string(),
        "anywhere": i.invite.anywhere,
    })
}

/// The SSH address card, while it's open: its machine,
/// what's typed, the suggestions, the folders it opens once recorded,
/// whether it's waiting for the daemon, and why the last Enter was refused.
pub(super) fn ssh_card(w: &Workspace) -> Value {
    let Some(c) = &w.win().ssh_card else { return Value::Null };
    json!({
        "machine": c.machine.as_str(),
        "machine_name": c.name,
        "text": c.text,
        "suggestions": w.ssh_suggestions(),
        "opens": c.opens.iter().map(|f| f.display().to_string()).collect::<Vec<_>>(),
        "saving": c.saving,
        "error": c.error.as_ref().map(|why| w.languages.show(why).text().to_string()),
    })
}

/// Jump anywhere, while it's open: the query, the results shown (at most
/// `jump::SHOWN`), which is selected, and why the last pick didn't run.
pub(super) fn jump(w: &Workspace) -> Value {
    let Some(j) = &w.win().jump else { return Value::Null };
    let items: Vec<Value> = (0..j.results.len())
        .filter_map(|i| {
            let item = j.result(i)?;
            Some(json!({
                "kind": item.target.kind(),
                "id": item.target.id(),
                "title": item.title.text(),
                "detail": item.detail.as_ref().map_or("", Shown::text),
                "key": item.key,
                "matched": j.results[i].matched,
            }))
        })
        .collect();
    json!({
        "query": j.query,
        "marked": j.marked,
        "selected": j.selected,
        "count": j.count,
        "message": j.message.as_ref().map(|why| w.languages.show(why).text().to_string()),
        "items": items,
    })
}

/// The floating quick start guide, while open: its current step, index,
/// total steps, selected agent on Step 5, and whether first-launch auto-open
/// is still pending.
pub(super) fn quick_start(w: &Workspace) -> Value {
    let Some(q) = &w.win().quick_start else { return Value::Null };
    json!({
        "step": q.step.id(),
        "index": q.step.index() + 1,
        "total": super::super::quick_start::Step::ALL.len(),
        "selected_agent": w.quick_start_selected_agent().map(|e| e.id.as_str()),
        "pending": w.quick_start_pending,
    })
}

/// The setup screen, while open: who opened it, its steps, and each machine's
/// row as it stands.
pub(super) fn setup(w: &Workspace) -> Value {
    let Some(screen) = &w.win().setup else { return Value::Null };
    let row = |row: RowShown| {
        let state = match row.state {
            RowState::Choose { ticked: true } => "ticked",
            RowState::Choose { ticked: false } => "unticked",
            RowState::Unavailable(_) => "unavailable",
            RowState::Working => "working",
            RowState::Done => "done",
            RowState::Declined => "declined",
            RowState::Failed(_) => "failed",
        };
        json!({ "machine": row.machine.as_str(), "state": state })
    };
    json!({
        "by_itself": matches!(screen.opened, Opened::ByItself(_)),
        "steps": screen.steps.iter().map(|step| step.step.as_str()).collect::<Vec<_>>(),
        "rows": w.setup_rows().into_iter().map(row).collect::<Vec<_>>(),
        "changes": screen.changes.is_some(),
    })
}

/// The first-click preferred agent picker, while open: its machine, pin,
/// installed agents in order, and highlighted row.
pub(super) fn agent_picker(w: &Workspace) -> Value {
    let Some(p) = &w.win().agent_picker else { return Value::Null };
    let agents: Vec<&str> = w.installed_agents_on(&p.machine).iter().map(|e| e.id.as_str()).collect();
    json!({
        "machine": p.machine.as_str(),
        "machine_name": p.machine_name,
        "folder": p.folder.display().to_string(),
        "pin_name": p.pin_name,
        "agents": agents,
        "selected": p.selected,
    })
}
