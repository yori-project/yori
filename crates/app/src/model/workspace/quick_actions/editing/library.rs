//! What can be a quick action, and how Settings names and draws each: the
//! person's own, the agents, snippets, views and extensions there are, and
//! the app's own buttons.

use crate::language::{Said, messages::snippets as snippet_msgs};
use crate::model::catalog::Kind;
use crate::model::quick_actions::{
    ActionKind, Builtin, Definition, Does, InPane, Lifted, Machines, Panel, Placed, QuickActions, REPOSITORIES,
    Refusal, Runs, Subject,
};
use crate::model::workspace::Workspace;
use crate::model::workspace::dropdown::{Choices, Listed};
use crate::model::workspace::quick_actions::button::{ActionLook, panel_title};
use crate::model::workspace::quick_actions::spot::PressedAt;

/// How Settings shows one quick action.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickItem {
    /// Its name.
    pub name: String,
    /// What kind it is, and what is out of the ordinary about it.
    pub hint: String,
    /// How it looks.
    pub look: Option<ActionLook>,
}

/// One thing that can be added.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryRow {
    /// What.
    pub placed: Placed,
    /// How it is shown.
    pub item: QuickItem,
    /// Why it can't be added where the library adds now.
    pub refused: Option<Refusal>,
}

impl Workspace {
    /// How `placed` is shown, the quick actions being `all`.
    pub fn quick_item(&self, all: &QuickActions, placed: &Placed) -> QuickItem {
        let own = all.own(placed).map(|a| &a.definition);
        let does = own.map(|d| d.does.clone()).or_else(|| placed.does());
        let look = does.as_ref().and_then(|does| self.quick_look(does));
        match own {
            Some(own) => QuickItem { name: own.label.clone(), hint: hint_of(own), look },
            None => QuickItem { name: self.own_words(placed), hint: all.kind_of(placed).label().into(), look },
        }
    }

    /// How an action that does `does` looks.
    pub fn quick_look(&self, does: &Does) -> Option<ActionLook> {
        let spot = self.spot(&PressedAt::NewTabMenu(self.preview_machine()))?;
        Some(self.look_of(does, &spot))
    }

    /// What the form is of, as a list names it; nothing for a new action.
    pub fn quick_draft_placed(&self) -> Option<Placed> {
        match &self.quick_actions.draft.as_ref()?.subject {
            Subject::New { .. } => None,
            Subject::Own(action) => Some(Placed::Action(action.handle.clone())),
            Subject::Direct { row, .. } => Some(row.placed.clone()),
        }
    }

    /// What something that isn't the person's own is called.
    fn own_words(&self, placed: &Placed) -> String {
        match placed {
            Placed::Action(handle) => handle.clone(),
            Placed::Builtin(builtin) => builtin_words(*builtin).into(),
            Placed::FavouriteAgent => "Favourite agent".into(),
            Placed::Agent(id) => self.catalog.get(id).map_or_else(|| id.clone(), |e| e.name.clone()),
            Placed::Panel(panel) => panel_title(*panel).into(),
            Placed::Snippet(id) => self.snippets.find(id).map_or_else(|| id.clone(), |s| s.name.clone()),
            Placed::Extension(repository) => self.extension_name(repository),
        }
    }

    /// The name of the extension `owner/name`: that it was installed with,
    /// else the end of its repository.
    pub(in crate::model::workspace::quick_actions) fn extension_name(&self, repository: &str) -> String {
        let installed = self.extensions.iter().find(|e| e.repository.strip_prefix(REPOSITORIES) == Some(repository));
        installed.map_or_else(|| repository.rsplit('/').next().unwrap_or(repository).to_string(), |e| e.name.clone())
    }

    /// Everything an action can do, by kind, each with its name: a snippet
    /// without an id too, which gets one when it is used.
    pub fn quick_action_targets(&self) -> Vec<(Placed, String)> {
        let snippets = self.snippets.list.iter().map(|s| Placed::Snippet(s.handle.clone()));
        let targets = snippets.chain(self.agents_to_add()).chain(self.panels_and_more());
        targets.map(|t| (t.clone(), self.own_words(&t))).collect()
    }

    fn agents_to_add(&self) -> impl Iterator<Item = Placed> + '_ {
        let agents = self.catalog.entries().iter().filter(|e| e.kind == Kind::Agent);
        std::iter::once(Placed::FavouriteAgent).chain(agents.map(|e| Placed::Agent(e.id.clone())))
    }

    fn panels_and_more(&self) -> impl Iterator<Item = Placed> + '_ {
        let repository = |url: &str| url.strip_prefix(REPOSITORIES).map(|r| Placed::Extension(r.into()));
        let extensions = self.extensions.iter().filter_map(move |e| repository(&e.repository));
        let panels = Panel::ALL.iter().copied().map(Placed::Panel);
        panels.chain(extensions).chain(Builtin::ALL.iter().copied().map(Placed::Builtin))
    }

    /// What can be added to the surface shown, or to the group being added
    /// to, under a heading each: those whose name or heading has what is
    /// searched for.
    pub fn quick_library(&self) -> Vec<(&'static str, Vec<LibraryRow>)> {
        let (read, into_group) = (&self.quick_actions, self.quick_actions.adding_to.is_some());
        let own = read.file.actions.iter().map(|a| Placed::Action(a.handle.clone()));
        let mut sections: Vec<(&'static str, Vec<Placed>)> =
            vec![("Yours", own.filter(|p| !(into_group && read.file.is_group(p))).collect())];
        let kinds =
            [ActionKind::Agent, ActionKind::Snippet, ActionKind::Panel, ActionKind::Extension, ActionKind::Builtin];
        let targets = self.quick_action_targets();
        for kind in kinds {
            let of_kind = targets.iter().map(|(t, _)| t).filter(|t| read.file.kind_of(t) == kind);
            // A list can't name a snippet that has no id.
            let named = of_kind.filter(|t| !matches!(t, Placed::Snippet(id) if id.starts_with('~')));
            sections.push((kind.plural(), named.cloned().collect()));
        }
        let wanted = read.search.editor.text().trim().to_lowercase();
        let rows = |heading: &str, placed: Vec<Placed>| -> Vec<LibraryRow> {
            let rows = placed.into_iter().map(|p| self.library_row(p));
            rows.filter(|r| format!("{} {heading}", r.item.name).to_lowercase().contains(&wanted)).collect()
        };
        let found = sections.into_iter().map(|(heading, placed)| (heading, rows(heading, placed)));
        found.filter(|(_, rows)| !rows.is_empty()).collect()
    }

    fn library_row(&self, placed: Placed) -> LibraryRow {
        let read = &self.quick_actions;
        let item = self.quick_item(&read.file, &placed);
        let refused = read.file.why_not(read.surface, &Lifted::Added(placed.clone()), read.adding_to.as_deref());
        LibraryRow { placed, item, refused }
    }

    /// The choice of what the form's action does, as the list of them has it.
    pub(in crate::model::workspace) fn quick_action_target_choice(&self) -> &str {
        self.quick_actions.draft.as_ref().map_or("", |d| d.target())
    }

    /// Everything the form's action can do, for its drop-down list.
    pub(in crate::model::workspace) fn quick_action_target_choices<'a>(&'a self, set: &'a str) -> Choices<'a> {
        let none = QuickActions::default();
        let choice = |(target, name): (Placed, String)| {
            let name = Said::AsSent(format!("{name} · {}", none.kind_of(&target).label().to_lowercase()));
            (target.word(), name)
        };
        let made = self.quick_action_targets().into_iter().map(choice).collect();
        Choices::new(("", snippet_msgs::target()), Listed::Made(made), set)
    }

    /// The form's action does what the list of choices calls `value`.
    pub fn choose_quick_action_target(&mut self, value: &str) {
        let chosen = self.quick_action_targets().into_iter().find(|(target, _)| target.word() == value);
        let Some((target, name)) = chosen else { return };
        if let Some(does) = target.does() {
            self.change_quick_action_draft(|d| d.set_does(does, name));
        }
    }

    /// Every machine an action can be kept to: those there are, and those
    /// `definition` names.
    pub fn quick_action_machines(&self, machines: &Machines) -> Vec<String> {
        let mut names: Vec<String> =
            self.machines.owned().chain(self.machines.shared()).map(|m| m.name.clone()).collect();
        if let Machines::Only(kept) = machines {
            let there = |name: &String, names: &[String]| names.iter().any(|n| n.to_lowercase() == name.to_lowercase());
            for name in kept {
                if !there(name, &names) {
                    names.push(name.clone());
                }
            }
        }
        names
    }
}

/// What a row says at its end of the person's own action: its kind, where it
/// opens if that isn't where that kind usually does, and its machines.
fn hint_of(own: &Definition) -> String {
    if let Does::Group { items, .. } = &own.does {
        return match items.len() {
            1 => "1 action".into(),
            n => format!("{n} actions"),
        };
    }
    let mut parts = vec![ActionKind::of(&own.does).label().to_string()];
    match &own.does {
        Does::Snippet { runs: Runs::In(opens), .. } => parts.push(InPane::from_opens(*opens).label().to_lowercase()),
        Does::Agent { opens, .. } if InPane::from_opens(*opens) != InPane::NewTab => {
            parts.push(InPane::from_opens(*opens).label().to_lowercase());
        }
        _ => {}
    }
    if let Machines::Only(names) = &own.machines {
        parts.push(names.join(", "));
    }
    parts.join(" · ")
}

fn builtin_words(builtin: Builtin) -> &'static str {
    match builtin {
        Builtin::NewTerminal => "New terminal",
        Builtin::OpenEditor => "Open in editor",
        Builtin::CopyPath => "Copy path",
        Builtin::PinToggle => "Pin / unpin",
        Builtin::SplitDown => "Split down",
        Builtin::KeepTerminal => "Keep terminal",
        Builtin::Find => "Find in pane",
    }
}
