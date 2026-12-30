//! One Settings tab. A history entry is valid only at its own revision.
use super::{Copy, CopyResult, NewFile, Over, Said, Theirs, WindowId, Workspace, new_name, says};
use crate::model::blocks::{Length, Node, NodeId};
use crate::model::layouts::{
    Changed, Prepared, Says,
    editor::{Edit, Property},
};
use std::sync::Arc;

const LIMIT: usize = 16;

#[derive(Default)]
pub(crate) struct Editor {
    pub selected: Option<NodeId>,
    pub adding: bool,
    pub drop: Option<(NodeId, crate::model::blocks::Side)>,
    pub outcome: Option<Result<(), Said>>,
    history: Vec<Arc<str>>,
    current: Option<(WindowId, u64)>,
}

impl Workspace {
    pub(crate) fn editor_revision(&self) -> u64 {
        self.win().layout.revision
    }

    pub(crate) fn inspected_size(&self, node: &Node) -> Length {
        self.win().layout.shown().and_then(|layout| layout.written_size(node, self.win().window.0)).unwrap_or(node.size)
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
        editor.history.last()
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
        let echo = picked.showing() == copy.file.name.as_str() && picked.shown() == Some(&saved.layout);
        if picked.revision != copy.revision && !(echo && picked.revision == copy.revision + 1) {
            return Err(says::saved_only(Theirs::name(copy.file.name.as_str())).into());
        }
        let installed = saved.layout.text.clone();
        if matches!(copy.file.edit, Some(Edit::Save | Edit::Change { .. })) {
            self.show_copy(window, &copy.file, saved);
        } else if !echo {
            self.apply_file(window, &picked, &saved.layout);
        }
        let Some(view) = self.view_of(window) else { return Ok(()) };
        let revision = view.layout.revision;
        self.layouts.copies.editor.accept(copy, revision, &installed);
        Ok(())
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
        if matches!(file.edit, Some(Edit::Undo(_))) {
            self.history.pop();
            return;
        }
        if self.history.len() == LIMIT {
            self.history.remove(0);
        }
        self.history.push(file.text);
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
