//! One Settings tab. A history entry is valid only at its own revision.
use super::{Copy, CopyResult, NewFile, Over, Said, Theirs, WindowId, Workspace, new_name, says};
use crate::model::blocks::{LayoutPiece, Length, Node, NodeId};
use crate::model::layouts::{
    Changed, Prepared, Says,
    editor::{Agents, Edit, Property, Terminal},
    names,
};
use std::sync::Arc;

const LIMIT: usize = 16;

#[derive(Default)]
pub(crate) struct Editor {
    pub selected: Option<NodeId>,
    pub adding: bool,
    pub drop: Option<(NodeId, crate::model::blocks::Side)>,
    pub outcome: Option<Result<(), Said>>,
    history: Vec<Snapshot>,
    current: Option<(WindowId, u64)>,
}

struct Snapshot {
    text: Arc<str>,
    resized: Option<(NodeId, Option<f32>)>,
}

impl Workspace {
    pub(in crate::model::workspace) fn reset_layout_editor(&mut self, window: WindowId) {
        let owner = self.layouts.copies.editor.current.map(|(id, _)| id);
        if self.has_settings(window) || owner == Some(window) {
            self.layouts.copies.editor = Editor::default();
        }
    }

    pub(crate) fn editor_revision(&self) -> u64 {
        self.win().layout.revision
    }

    pub(crate) fn inspected_size(&self, node: &Node) -> Length {
        let view = self.win();
        let written = view.layout.shown().and_then(|layout| layout.written_size(node, view.window.0));
        match view.change_of(node).len.map(Length::Fixed).or(written).unwrap_or(node.size) {
            Length::Fixed(px) => Length::Fixed(px.round()),
            other => other,
        }
    }

    pub(crate) fn inspected_hidden(&self, node: &Node) -> bool {
        let view = self.win();
        view.change_of(node)
            .hidden
            .or_else(|| node.narrow_at(view.window.0).find_map(|n| n.hidden))
            .unwrap_or(node.hidden)
    }

    pub(crate) fn change_layout_field(&self, node: &Node, field: Property) -> Edit {
        let below = match field {
            Property::Hidden(_) | Property::Rest | Property::Fixed(_) => node.narrowed_below(self.win().window.0),
            _ => None,
        };
        Edit::Change { id: node.id.clone(), field, below }
    }

    pub(crate) fn editable_layout(&self) -> bool {
        new_name(self.win().layout.showing()).is_ok()
    }

    pub(crate) fn editing_layout(&self) -> bool {
        self.layouts.copies.writing.iter().any(|c| c.file.edit.is_some())
    }

    pub(crate) fn previous_layout(&self) -> Option<&Arc<str>> {
        let editor = &self.layouts.copies.editor;
        if editor.current != Some((self.layout.current(), self.editor_revision())) {
            return None;
        }
        editor.history.last().map(|entry| &entry.text)
    }

    pub(crate) fn layout_choice_selected(&self, node: &Node, field: &Property) -> bool {
        let draws = &node.draws;
        match field {
            Property::Fixed(px) => self.inspected_size(node) == Length::Fixed(px.round()),
            Property::Rest => matches!(self.inspected_size(node), Length::Rest(_)),
            Property::Edge(edge) => draws.edge == *edge,
            Property::Lists(scope) => draws.every_agent == (*scope == Agents::All),
            Property::Shows(choice) => draws.shows_chosen == (*choice == Terminal::Chosen),
            Property::Hidden(on) => self.inspected_hidden(node) == *on,
            Property::Card(on) => draws.card == *on,
            Property::Folders(on) => draws.without_folders != *on,
            Property::Pieces(order) => piece_order(node) == Some(order),
            Property::DefaultPieces => self.win().layout.shown().is_some_and(|layout| layout.default_pieces(node)),
        }
    }

    pub(crate) fn edit_layout(&mut self, edit: Edit) {
        if self.editing_layout() {
            return;
        }
        let view = self.win();
        let Ok(name) = new_name(view.layout.showing()) else {
            self.layouts.copies.editor.outcome = Some(Err(says::bad_new_name().into()));
            return;
        };
        let Some(shown) = view.layout.shown() else { return };
        if let Edit::Undo(previous) = &edit
            && self.previous_layout() != Some(previous)
        {
            return;
        }
        let changes = match &edit {
            Edit::Save => view.changed(),
            Edit::Change { .. } => view.changed().into_iter().filter(|c| replaces(&edit, c)).collect(),
            _ => vec![],
        };
        if changes.is_empty() && self.already_selected(&edit) {
            return;
        }
        let id = self.layouts.copies.next_id + 1;
        let file = NewFile {
            name,
            id,
            source: None,
            text: shown.text.clone(),
            changes: changes.into(),
            edit: Some(edit),
            over: Over::Asked(shown.text.clone()),
        };
        let copy = Copy { file, window: self.layout.current(), revision: view.layout.revision };
        let copies = &mut self.layouts.copies;
        copies.next_id = id;
        copies.editor.adding = false;
        copies.editor.outcome = None;
        self.write_copy(copy);
    }

    fn already_selected(&self, edit: &Edit) -> bool {
        let Edit::Change { id, field, .. } = edit else { return false };
        let Some(tree) = &self.win().tree else { return false };
        tree.walk().find(|n| n.id == *id).is_some_and(|node| self.layout_choice_selected(node, field))
    }

    pub(super) fn finish_edit(&mut self, copy: Copy, result: Result<CopyResult, Said>) {
        let name = Theirs::name(copy.file.name.as_str());
        let outcome = match result {
            Ok(CopyResult::Written(saved)) => self.apply_edit(copy, saved),
            Ok(CopyResult::Unlisted) => Err(says::saved_only(name).into()),
            Ok(CopyResult::Confirm(_)) => unreachable!("in-place edits always supply an expected snapshot"),
            Err(why) => Err(why),
        };
        self.layouts.copies.editor.outcome = Some(outcome);
        self.version += 1;
    }

    fn apply_edit(&mut self, copy: Copy, saved: Prepared) -> Result<(), Said> {
        let window = copy.window;
        let Some(view) = self.view_of(window) else { return Ok(()) };
        let picked = view.layout.clone();
        let echo = names::same(picked.showing(), copy.file.name.as_str()) && picked.shown() == Some(&saved.layout);
        if picked.revision != copy.revision && !(echo && picked.revision == copy.revision + 1) {
            return Err(says::saved_only(Theirs::name(copy.file.name.as_str())).into());
        }
        let installed = saved.layout.text.clone();
        if echo {
            if !copy.file.changes.is_empty() {
                self.change_view(window, |view| {
                    view.blocks = view.copied_blocks(&copy.file.changes, &saved.unsupported);
                });
                self.refresh_layout(window);
            }
        } else if matches!(copy.file.edit, Some(Edit::Save | Edit::Change { .. })) {
            self.show_copy(window, &copy.file, saved);
        } else {
            self.apply_file(window, &picked, &saved.layout);
        }
        let Some(view) = self.view_of(window) else { return Ok(()) };
        let revision = view.layout.revision;
        self.layouts.copies.editor.accept(copy, revision, &installed);
        Ok(())
    }
}

fn piece_order(node: &Node) -> Option<&[LayoutPiece]> {
    match node.block() {
        None => Some(&node.draws.head),
        Some(_) => node.draws.pieces.as_deref(),
    }
}

impl Editor {
    fn accept(&mut self, copy: Copy, revision: u64, installed: &str) {
        if self.current != Some((copy.window, copy.revision)) {
            self.history.clear();
        }
        if installed != copy.file.text.as_ref() {
            self.record(copy.file);
        }
        self.current = Some((copy.window, revision));
    }

    fn record(&mut self, file: NewFile) {
        let resized = match file.edit {
            Some(Edit::Undo(_)) => {
                self.history.pop();
                return;
            }
            Some(Edit::Change { id, field: Property::Fixed(_), below }) => Some((id, below)),
            _ => None,
        };
        if resized.is_some() && self.history.last().is_some_and(|entry| entry.resized == resized) {
            return;
        }
        if self.history.len() == LIMIT {
            self.history.remove(0);
        }
        self.history.push(Snapshot { text: file.text, resized });
    }
}

/// A control supersedes a matching window override even when its value
/// was already in the file. A newer drag still wins on completion.
fn replaces(edit: &Edit, change: &Changed) -> bool {
    let Edit::Change { id, field, below } = edit else { return false };
    *id == change.node
        && *below == change.below
        && matches!(
            (field, &change.says),
            (Property::Hidden(_), Says::Hidden(_)) | (Property::Rest | Property::Fixed(_), Says::Size(_))
        )
}
