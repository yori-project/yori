//! Presses in Settings → Quick actions, and the commands that run a quick
//! action and add an icon.

use super::Hit;
use crate::model::layout::Rect;
use crate::model::quick_actions::{ChosenIcon, Does, Placed, RowAt, Surface};
use crate::model::workspace::quick_actions::{KeysIn, MenuOf, QuickOp, QuickPanel, RowCommand};
use crate::ui::App;
use crate::ui::scene::Target;
use std::path::PathBuf;

impl App {
    /// A press on `hit` at `at`.
    pub(in crate::ui) fn press_quick_actions_settings(&mut self, hit: Hit, at: (f32, f32)) {
        self.font_field = None;
        if let Some(lifted) = App::held_by(&hit) {
            self.workspace.quick_actions.keys = KeysIn::List;
            return self.hold_quick_action(lifted, at);
        }
        if !matches!(hit, Hit::MenuItem(_) | Hit::MenuCard | Hit::Menu(_)) {
            self.workspace.quick_actions.menu = None;
        }
        if let Some(op) = self.quick_op_of(&hit) {
            return self.workspace.quick_action_op(op);
        }
        match hit {
            Hit::Surface(to) => self.workspace.select_quick_action_surface(to),
            Hit::Close => self.workspace.close_quick_panel(),
            Hit::Fold(group) => self.workspace.fold_quick_group(&group),
            Hit::MenuItem(index) => self.workspace.pick_quick_row_menu(Some(index)),
            Hit::Menu(of) => self.open_quick_row_menu(of),
            Hit::SearchField | Hit::NameField => self.click_quick_field(&hit, at.0),
            other => self.press_quick_panel(other),
        }
    }

    /// The edit a press on `hit` makes, where that is all it does.
    fn quick_op_of(&self, hit: &Hit) -> Option<QuickOp> {
        let surface = self.workspace.quick_actions.surface;
        Some(match hit {
            Hit::Reset => QuickOp::Reset(surface),
            Hit::Undo => QuickOp::Undo,
            Hit::Redo => QuickOp::Redo,
            Hit::NewGroup => QuickOp::NewGroup(surface),
            _ => return None,
        })
    }

    /// What the panel shows once `hit` is pressed, where that is all it does.
    fn quick_panel_of(&self, hit: &Hit) -> Option<QuickPanel> {
        Some(match hit {
            Hit::AddTo(group) => QuickPanel::AddTo(group.clone()),
            Hit::New => QuickPanel::New(self.workspace.quick_actions.adding_to.clone()),
            Hit::PreviewButton(row) | Hit::PreviewItem(_, row) => QuickPanel::Row(row.clone()),
            Hit::PreviewOpens(super::Card::Group(group)) => QuickPanel::Row(RowAt::top(Placed::Action(group.clone()))),
            _ => return None,
        })
    }

    /// Show `panel`, with the extensions installed now in what can be added.
    pub(super) fn show_quick_panel(&mut self, panel: QuickPanel) {
        self.read_installed_extensions();
        self.workspace.show_quick_panel(panel);
    }

    fn open_quick_row_menu(&mut self, of: MenuOf) {
        if let Some(anchor) = self.quick_hit_rect(&Hit::Menu(of.clone())) {
            self.workspace.toggle_quick_row_menu(of, anchor);
        }
    }

    /// Where `hit` was last drawn.
    pub(super) fn quick_hit_rect(&self, hit: &Hit) -> Option<Rect> {
        let is_it = |target: &Target| super::hit_of(target) == Some(hit);
        self.ui().scene.hits.iter().find(|h| is_it(&h.target)).map(|h| h.rect)
    }

    fn press_quick_panel(&mut self, hit: Hit) {
        match self.quick_panel_of(&hit) {
            Some(panel) => self.show_quick_panel(panel),
            None => self.press_quick_form(hit),
        }
    }

    fn press_quick_form(&mut self, hit: Hit) {
        if let Some(command) = row_command(&hit) {
            return self.run_on_selected(command);
        }
        match hit {
            Hit::InPane(mode) => {
                self.workspace.change_quick_action_draft(|d| d.set_in_pane(mode));
            }
            Hit::Machine(name) => {
                self.workspace.change_quick_action_draft(|d| d.toggle_machine(&name));
            }
            Hit::Glyph(glyph) => self.choose_quick_icon(ChosenIcon::Glyph(glyph)),
            Hit::CustomIcon(file) => self.choose_quick_icon(ChosenIcon::File(file)),
            Hit::Tint(tint) => self.change_quick_look(|does| does.set_tint(tint)),
            Hit::AddIconFile => self.open_icon_file_chooser(),
            Hit::Create => self.workspace.create_quick_action(self.paste_reading),
            Hit::ShowOn(surface) => self.toggle_quick_surface(surface),
            _ => {}
        }
    }

    fn choose_quick_icon(&mut self, icon: ChosenIcon) {
        self.change_quick_look(|does| does.set_icon(icon));
    }

    fn change_quick_look(&mut self, change: impl FnOnce(&mut Does)) {
        self.workspace.change_quick_action_draft(|d| change(&mut d.does));
    }

    fn toggle_quick_surface(&mut self, surface: Surface) {
        let Some(placed) = self.workspace.quick_draft_placed() else { return };
        let on = !self.workspace.quick_actions.file.surfaces.list(surface).contains(&placed);
        self.workspace.quick_action_op(QuickOp::Show { placed, surface, on });
    }

    /// Do `command` to the entry selected in the list.
    pub(super) fn run_on_selected(&mut self, command: RowCommand) {
        if let Some(row) = self.workspace.quick_actions.selected.clone() {
            self.workspace.run_row_command(row, command);
        }
    }

    /// Launch the native OS file chooser to pick an SVG or PNG icon. Only one
    /// chooser may be open at a time, tagged with the active draft number.
    fn open_icon_file_chooser(&mut self) {
        if self.workspace.quick_actions.icon_chooser_draft.is_some() {
            return;
        }
        let Some(draft) = self.workspace.quick_actions.draft.as_ref().map(|d| d.number) else { return };
        self.workspace.quick_actions.icon_chooser_draft = Some(draft);
        let folder = self.paths.config.join(crate::model::quick_actions::icon_file::FOLDER);
        crate::ui::icon_chooser::pick_icon_file(self.proxy.clone(), folder, draft);
    }

    /// Scroll the panel by `rows` where the pointer is over it and it is
    /// taller than its place. Whether it was that.
    pub(in crate::ui) fn scroll_quick_panel(&mut self, (x, y): (f32, f32), rows: isize) -> bool {
        let Some(drawn) = self.ui().scene.quick_actions.as_ref() else { return false };
        let ((_, most), over) = (drawn.panel_scroll, drawn.panel.is_some_and(|p| p.contains(x, y)));
        if !over || most <= 0.0 {
            return false;
        }
        let to = self.workspace.quick_actions.panel_scroll + rows as f32 * self.cell_there(x, y).1;
        self.workspace.quick_actions.panel_scroll = to.clamp(0.0, most);
        self.redraw();
        true
    }

    /// `quick_action.run <id>`: run a quick action as Jump anywhere would.
    pub(in crate::ui) fn run_quick_action_command(&mut self, args: &[String]) -> Result<(), String> {
        if self.paste_reading {
            return Err("a paste is still being sent".into());
        }
        let outcome = self.workspace.run_quick_action_id(args)?;
        self.finish_quick_outcome(Ok(outcome));
        Ok(())
    }

    /// `quick_action.add-icon <path>`: validate and copy an icon file via the
    /// config thread (same path as the native chooser).
    pub(in crate::ui) fn add_quick_action_icon_command(&mut self, args: &[String]) -> Result<(), String> {
        let [path] = args else {
            return Err("say which icon file: quick_action.add-icon <path>".into());
        };
        self.config.add_icon(PathBuf::from(path))
    }

    /// Handle a path returned by the native icon file chooser for `draft`.
    pub(in crate::ui) fn icon_file_picked(&mut self, draft: u64, path: Option<PathBuf>) {
        if self.workspace.quick_actions.icon_chooser_draft == Some(draft) {
            self.workspace.quick_actions.icon_chooser_draft = None;
        }
        let Some(path) = path else { return };
        if self.workspace.quick_actions.draft.as_ref().is_none_or(|d| d.number != draft) {
            return;
        }
        self.workspace.quick_actions.pending_icon_draft = Some(draft);
        if let Err(why) = self.config.add_icon(path) {
            self.workspace.quick_actions.pending_icon_draft = None;
            self.workspace.on_action_icon_added(Err(why), Some(draft));
            self.redraw();
        }
    }
}

/// What the form's button `hit` does to the selected entry.
fn row_command(hit: &Hit) -> Option<RowCommand> {
    Some(match hit {
        Hit::MoveOut => RowCommand::MoveOut,
        Hit::Ungroup => RowCommand::Ungroup,
        Hit::Remove => RowCommand::Remove,
        _ => return None,
    })
}
