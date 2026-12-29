//! The automation socket's `state`: what the window shows,
//! as JSON, from the model. Tests and agents read it instead of pixels.

mod agent_rows;
mod avatar;
mod desktop;
mod dialogs;
mod notification;
mod pane_bar;
mod panes;
mod person_card;
mod quick_actions;
mod rich_view;
mod sidebar_rows;
mod snippets;
mod strip;
mod styled_rows;
mod tab_views;
mod terminal;
mod ui_facts;
mod windows;

use super::workspace::{Daemon, LanguageFontStep, Workspace};
use crate::language::Said;
use crate::language::messages::words;
use agent_rows::{agents, agents_view};
use avatar::avatar_json;
use desktop::{echo_json, notifications_json, sounds_json};
use notification::note;
use pane_bar::bar_json;
use panes::panes_json;
use person_card::person_card_json;
use quick_actions::quick_actions_json;
use serde_json::{Value, json};
use sidebar_rows::sidebar_json;
pub use sidebar_rows::terminal_state;
use snippets::snippets_json;
use strip::{strip_json, tabs_json};
pub use styled_rows::styled_rows;
use tab_views::{changes_json, history_json, viewer};
pub use ui_facts::UiFacts;
use windows::{perf_json, window_json, windows_json};

/// The language the app is in, whether a file of the person's changes it
/// (`in_use`), the one chosen, and what a font it waits for is doing.
fn language_json(w: &Workspace) -> Value {
    let languages = &w.languages;
    let font = w.language_font.step().map(|step| match step {
        LanguageFontStep::Looking => "looking",
        LanguageFontStep::Asking { .. } | LanguageFontStep::Accepted | LanguageFontStep::Declined => "asking",
        LanguageFontStep::Downloading { .. } => "downloading",
    });
    json!({
        "chosen": w.language_chosen().to_string(),
        "in_use": languages.chosen().to_string(),
        "name": languages.name(),
        "own_file": languages.own_file(),
        "font": font,
    })
}

/// The whole `state` reply.
pub fn state(w: &Workspace, ui: &UiFacts) -> Value {
    let groups = w.groups();
    let words = |said: &Said| w.languages.show(said).text().to_string();
    let mut state = json!({
        // Every window, in the order they were opened; `window`
        // is the one the request acted in.
        "windows": windows_json(w),
        "limits": {"windows": super::layout::MAX_WINDOWS, "tabs": super::workspace::MAX_TABS},
        "window": window_json(w, ui),
        "daemon": daemon_json(w),
        "sounds": sounds_json(w, ui),
        "echo": echo_json(w),
        "mic": w.mic_json(),
        "notifications": notifications_json(w, ui),
        "sidebar": sidebar_json(w, ui),
        "tabs": tabs_json(w, &groups),
        "strip": strip_json(w, &groups),
        "active_tab": w.layout.active().map(|t| t.id.to_string()),
        "panes": panes_json(w, ui),
        "focus": w.layout.stored_focus().map(|p| p.to_string()),
        "zoomed": w.zoomed_pane().map(|p| p.to_string()),
        "prompt": w.win().prompt.as_ref().map(|p| prompt_json(w, p)),
        "language": language_json(w),
        "message": w.win().message.as_ref().map(words),
        "footer": w.footer().as_ref().map(words),
        "new_build": w.new_build,
        // The sidebar's update pill, and reopens asked for.
        "update_pill": w.update_pill_json(),
        "reopens": ui.reopens,
        "raises": ui.raises,
        "raised": ui.raised.map(|w| w.to_string()),
        // Folders given to an editor to open, since the app opened.
        "editor_opens": w.editor_opens,
        "hover": ui.hover,
        // The link marked under the pointer, and what was done with links.
        "hover_link": hover_link_json(ui),
        "links": {"opened": ui.links.opened, "last": ui.links.last, "copied": ui.links.copied, "opens_with": ui.links.opens_with},
        "perf": perf_json(w, ui),
        "pane_menu": w.pane_menu_json(),
        "person_card": person_card_json(w),
        // The settings tab's open drop-down list.
        "dropdown": w.dropdown_json(),
        "settings": settings_json(w),
        "snippets": snippets_json(w),
        "quick_actions": quick_actions_json(w),
        "agents_view": agents_view(w),
        "connect": w.connect.to_json(&w.languages, &w.hosts_to_add(), &w.paired_machines()),
        // Why a machine anywhere can't be added here.
        "connect_anywhere_unavailable": w.anywhere_unavailable().as_ref().map(words),
        "viewer": viewer(w),
        "viewers": tab_views::viewers(w),
        "changes": changes_json(w),
        "history": history_json(w, ui),
        // The chat panel shown and every chat opened.
        "chat": w.chat_json(now_ms()),
        "worktrees": super::worktrees::state::worktrees_json(w),
        // The forwards this device's daemon holds, and what cards said.
        "forwards": super::forwards::state::forwards_json(w),
        "switcher": switcher_json(w),
    });
    state.as_object_mut().unwrap().extend(dialogs::state_fields(w, ui));
    state
}

/// The connection to this machine's daemon.
fn daemon_json(w: &Workspace) -> Value {
    match &w.daemon {
        Daemon::Connecting => json!({"state": "connecting"}),
        Daemon::Connected => json!({"state": "connected"}),
        Daemon::Unavailable(why) => json!({"state": "unavailable", "error": why}),
    }
}

/// The link marked under the pointer, if any: its pane, target and spans.
fn hover_link_json(ui: &UiFacts) -> Option<Value> {
    ui.hover_link.as_ref().map(|l| {
        json!({"pane": l.pane.to_string(), "target": l.target,
        "spans": l.spans.iter().map(|s| json!({"row": s.row, "from": s.from, "to": s.to})).collect::<Vec<_>>()})
    })
}

/// The settings tab: its pane, the section shown, the narrow tab's menu,
/// the App section's offset, and the machines' settings.
fn settings_json(w: &Workspace) -> Value {
    json!({
        "tab": w.settings_tab.map(|p| p.to_string()),
        "section": w.settings_section.as_str(),
        // The narrow tab's section button and its menu.
        "menu": w.section_menu_json(),
        // The App section's offset, as last drawn.
        "scroll": w.settings_scroll,
        "machines": w.machine_settings_json(std::time::SystemTime::now()),
    })
}

/// The branch switcher, while it's open: its pane, filter, items, which
/// is selected, whether the branches are listed, and its problem.
fn switcher_json(w: &Workspace) -> Option<Value> {
    w.win().switcher.as_ref().map(|s| json!({
        "pane": s.pane.to_string(),
        "filter": s.filter,
        "items": s.items().iter().map(|i| json!({"name": i.name, "label": w.languages.show(&i.label).text(), "kind": format!("{:?}", i.kind).to_lowercase()})).collect::<Vec<_>>(),
        "selected": s.selected,
        "listed": s.branches.is_some(),
        "problem": s.problem.as_ref().map(|why| w.languages.show(why).text().to_string()),
    }))
}

/// Now, by this machine's clock, in ms since 1970: what "today" and a
/// hold's end are reckoned from in `state`'s `chat`.
fn now_ms() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;

/// The open question: its words, buttons and pane, what kind it is
/// (`end-watched` for one about ending a terminal someone else may be on)
/// and why its confirm is dimmed, if it is.
fn prompt_json(w: &Workspace, p: &crate::model::workspace::Prompt) -> Value {
    let kind = match p.action {
        crate::model::workspace::Asked::EndWatched(_) => "end-watched",
        _ => "other",
    };
    let say = |said: &Said| w.languages.show(said).text().to_string();
    json!({
        "text": say(&p.text),
        "confirm": say(&p.confirm),
        "cancel": say(&words::cancel().into()),
        "pane": p.pane.map(|p| p.to_string()),
        "kind": kind,
        "dimmed": p.dimmed.as_ref().map(say),
    })
}
