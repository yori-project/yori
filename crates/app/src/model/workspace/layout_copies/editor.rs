//! One Settings tab. A history entry is valid only at its own revision.
use super::{Copy, CopyResult, NewFile, Over, Said, Theirs, WindowId, Workspace, new_name, says};
use crate::model::blocks::{LayoutPiece, Length, Node, NodeId, Side};
use crate::model::layout::Rect;
use crate::model::layouts::{
    Changed, Prepared, Says,
    editor::{Agents, Edit, Property, ResizePreview, Terminal},
    names,
};
use std::sync::Arc;

const LIMIT: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Menu {
    Tree,
    Add(Side),
    Move(Side),
    More,
    Pieces,
    Changes,
    Content,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub selected: Option<NodeId>,
    pub live: bool,
    pub pieces: bool,
    pub dock: Option<(f32, f32)>,
    pub moving_dock: Option<(f32, f32)>,
    pub scroll: f32,
    pub menu: Option<(Menu, Rect)>,
    pub menu_scroll: f32,
    pub aiming: bool,
    pub resize: Option<ResizePreview>,
    pub reorder_to: Option<usize>,
    pub reorder_from: Option<usize>,
    pub unsupported: Vec<Changed>,
    pub drop: Option<(NodeId, Side)>,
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
        let has_settings = self.has_settings(window);
        if has_settings || owner == Some(window) {
            let live = has_settings && self.layouts.copies.editor.live;
            self.layouts.copies.editor = Editor { live, ..Editor::default() };
        }
    }

    pub(super) fn layouts_active_in(&self, window: WindowId) -> bool {
        self.settings_section == super::super::Section::Layouts
            && self.has_settings(window)
            && (self.layouts.copies.editor.live
                || self.layout.active_in(window).map(|tab| tab.stored_focus()) == self.settings_tab)
    }

    pub(crate) fn layout_overlay(&self) -> bool {
        self.layout_overlay_for(self.layout.current())
    }

    /// Only the window being edited takes input away from its blocks.
    pub(crate) fn live_layout_editor(&self) -> bool {
        self.layouts.copies.editor.live && self.layout_overlay()
    }

    pub(in crate::model::workspace) fn layout_picker_visible(&self, window: WindowId) -> bool {
        let Some(pane) = self.settings_tab else { return false };
        self.placement_of(window).and_then(|p| p.shown(pane)).is_some() || self.layout_overlay_for(window)
    }

    fn layout_overlay_for(&self, window: WindowId) -> bool {
        self.layouts_active_in(window) && (self.layouts.copies.editor.live || !self.layout_has_panes_in(window))
    }

    pub(crate) fn layout_has_panes(&self) -> bool {
        self.layout_has_panes_in(self.layout.current())
    }

    fn layout_has_panes_in(&self, window: WindowId) -> bool {
        self.placement_of(window).is_some_and(|p| p.views().groups().any(|group| group.shows(group.area())))
    }

    pub(crate) fn window_changes(&self) -> Vec<Changed> {
        let tree = self.tree();
        self.win()
            .changed()
            .into_iter()
            .filter(|change| {
                let Some(node) = tree.walk().find(|n| n.id == change.node) else { return false };
                let rule = node.narrow.iter().find(|n| Some(n.below) == change.below);
                match change.says {
                    Says::Size(px) => rule.and_then(|r| r.size).unwrap_or(node.size) != Length::Fixed(px),
                    Says::Hidden(is) => rule.and_then(|r| r.hidden).unwrap_or(node.hidden) != is,
                    Says::Folded(is) => rule.and_then(|r| r.folded).unwrap_or(node.starts_folded) != is,
                    Says::First(_) => true,
                }
            })
            .collect()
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
            Property::Hidden(_) | Property::Rest | Property::Content(_) | Property::Fixed(_) | Property::Dragged(_) => {
                node.narrowed_below(self.win().window.0)
            }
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
            Property::Fixed(_) | Property::Dragged(_) | Property::Content(_) | Property::Rest => {
                selected_size(self.inspected_size(node), field)
            }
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
            Edit::Save => self.window_changes(),
            Edit::Change { .. } | Edit::ResizePair { .. } => {
                view.changed().into_iter().filter(|c| replaces(&edit, c)).collect()
            }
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
        let copy = Copy {
            file,
            enter_editor: false,
            settings: self.settings_tab,
            window: self.layout.current(),
            revision: view.layout.revision,
        };
        let copies = &mut self.layouts.copies;
        copies.next_id = id;
        copies.editor.menu = None;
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
        let same_tab = self.settings_tab == copy.settings;
        let outcome = match result {
            Ok(CopyResult::Written(saved)) => self.apply_edit(copy, saved),
            Ok(CopyResult::Unlisted) => Err(says::saved_only(name).into()),
            Ok(CopyResult::Confirm(_)) => unreachable!("in-place edits always supply an expected snapshot"),
            Err(why) => Err(why),
        };
        if same_tab {
            self.layouts.copies.editor.outcome = Some(outcome);
        }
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
        if self.settings_tab == copy.settings && matches!(copy.file.edit, Some(Edit::Save)) {
            self.layouts.copies.editor.unsupported = saved.unsupported.clone();
        }
        if echo {
            self.reconcile_echo(&copy, &saved);
        } else if matches!(copy.file.edit, Some(Edit::Save | Edit::Change { .. } | Edit::ResizePair { .. })) {
            self.show_copy(window, &copy.file, saved);
        } else {
            self.apply_file(window, &picked, &saved.layout);
        }
        self.remember_edit(copy, &installed);
        Ok(())
    }

    // The watcher already installed the file. Only retire the overrides that it saved.
    fn reconcile_echo(&mut self, copy: &Copy, saved: &Prepared) {
        if copy.file.changes.is_empty() {
            return;
        }
        self.change_view(copy.window, |view| {
            view.blocks = view.copied_blocks(&copy.file.changes, &saved.unsupported);
        });
        self.refresh_layout(copy.window);
    }

    fn remember_edit(&mut self, copy: Copy, installed: &str) {
        let Some(view) = self.view_of(copy.window) else { return };
        if self.settings_tab != copy.settings {
            return;
        }
        let revision = view.layout.revision;
        let added = added_neighbor(view.tree.as_deref(), copy.file.edit.as_ref());
        let editor = &mut self.layouts.copies.editor;
        if let Some(id) = added {
            editor.select(id);
        }
        editor.accept(copy, revision, installed);
    }
}

// The verified sibling has the final id, including any suffix reserved
// for a future block the reader cannot yet display.
fn added_neighbor(root: Option<&Node>, edit: Option<&Edit>) -> Option<NodeId> {
    let Edit::Add(target, _, side) = edit? else { return None };
    let path = root?.path_to(&|n| n.id == *target);
    let [.., parent, _] = path.as_slice() else { return None };
    let index = parent.nodes().iter().position(|n| n.id == *target)?;
    let offset = if matches!(side, Side::Left | Side::Top) { -1 } else { 1 };
    Some(parent.nodes().get(index.checked_add_signed(offset)?)?.id.clone())
}

fn selected_size(size: Length, field: &Property) -> bool {
    match field {
        Property::Fixed(px) | Property::Dragged(px) => size == Length::Fixed(px.round()),
        Property::Content(share) => size == Length::Content { share: *share },
        Property::Rest => matches!(size, Length::Rest(_)),
        _ => false,
    }
}

fn piece_order(node: &Node) -> Option<&[LayoutPiece]> {
    match node.block() {
        None => Some(&node.draws.head),
        Some(_) => node.draws.pieces.as_deref(),
    }
}

impl Editor {
    pub(crate) fn select(&mut self, id: NodeId) {
        self.selected = Some(id);
        self.pieces = false;
        self.scroll = 0.;
    }

    pub(crate) fn open_menu(&mut self, kind: Menu, anchor: Rect) {
        if self.menu.take() != Some((kind, anchor)) {
            self.menu = Some((kind, anchor));
            self.menu_scroll = 0.;
        }
    }

    pub(crate) fn cancel_drag(&mut self) {
        self.aiming = false;
        self.moving_dock = None;
        self.resize = None;
        self.reorder_to = None;
        self.reorder_from = None;
        self.drop = None;
    }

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
    if let Edit::ResizePair { first, second } = edit {
        return matches!(change.says, Says::Size(_))
            && [first, second].iter().any(|(id, _, below)| *id == change.node && *below == change.below);
    }
    let Edit::Change { id, field, below } = edit else { return false };
    *id == change.node
        && *below == change.below
        && matches!(
            (field, &change.says),
            (Property::Hidden(_), Says::Hidden(_))
                | (Property::Rest | Property::Content(_) | Property::Fixed(_) | Property::Dragged(_), Says::Size(_))
        )
}
