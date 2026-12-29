//! Keys while Jump anywhere, the pane menu, the
//! new-tab menu or a settings row's drop-down list is open: they never reach a
//! program. Its own module as the menus' keys and what picking a row does.

use super::input::KeyPress;
use super::viewer_keys::EditorMods;
use super::{App, form};
use crate::language::Said;
use crate::model::snippets::{Control, Draft};
use crate::model::workspace::{Dropdown, DropdownRow, PaneMenu, PaneMenuAction, SnippetDropdown};
use crate::model::{commands::Command, jump::Target as JumpTarget, keymap::Platform};
use yori_vt::KeyAction;

impl App {
    /// A key while Jump anywhere is open: it never reaches a program.
    pub(super) fn jump_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        // Its release too goes nowhere, even once it has closed the card.
        self.app_keys.insert(press.code);
        self.redraw();
        if let Some(chord) = press.chord(self.platform) {
            if let Some(command) = self.workspace.keymap.app_command(&chord) {
                if press.action == KeyAction::Repeat && !command.repeats() {
                    return;
                }
                match command {
                    Command::Jump => self.workspace.win_mut().jump = None,
                    Command::Paste => {
                        let _ = self.paste_into_field();
                    }
                    other => {
                        self.workspace.win_mut().jump = None;
                        let args = self.workspace.keymap.args(&chord);
                        let _ = self.run_command(other, &args);
                    }
                }
                return;
            }
            if chord.cmd && self.platform == Platform::Mac {
                return;
            }
        }
        let recent = self.workspace.recent.clone();
        let Some(jump) = self.workspace.win_mut().jump.as_mut() else { return };
        match press.chord_key() {
            Some("escape") => self.workspace.win_mut().jump = None,
            Some("enter") => self.jump_enter(press.action),
            Some("up") => jump.step(-1),
            Some("down") => jump.step(1),
            Some("backspace") => jump.backspace(&recent),
            Some("tab") => {}
            _ if press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead => {
                jump.type_text(&press.text, &recent);
            }
            _ => {}
        }
    }

    /// Enter in Jump anywhere. Only a new press runs something in a terminal:
    /// not the Enter still held from what came before.
    fn jump_enter(&mut self, action: KeyAction) {
        let guarded = self.workspace.win().jump.as_ref().is_some_and(|j| {
            j.selected_snippet().is_some()
                || matches!(
                    j.selected_item().map(|i| &i.target),
                    Some(JumpTarget::QuickAction { .. } | JumpTarget::NameLayout(_))
                )
        });
        if !(guarded && action == KeyAction::Repeat) {
            self.jump_pick();
        }
    }

    /// Run what Jump anywhere has selected. It closes when that worked; if
    /// it didn't, it stays open and says why (a command with no target
    /// never acts on something else: product.md).
    pub(super) fn jump_pick(&mut self) {
        let Some(jump) = self.workspace.win_mut().jump.take() else { return };
        let Some(target) = jump.selected_item().map(|i| i.target.clone()) else {
            self.workspace.win_mut().jump = Some(jump);
            return;
        };
        if let JumpTarget::Theme(id) = &target {
            return self.pick_theme(jump, id.clone());
        }
        let result = match (&jump.chooses_for, &target) {
            (_, JumpTarget::NameLayout(copying)) => self.workspace.copy_layout(*copying, &jump.query),
            (Some(node), JumpTarget::Terminal { machine, session, terminal }) => {
                use crate::model::machines::{MachineId, Place};
                let place = Place::new(MachineId::new(machine), yori_client::SessionId::new(session));
                self.workspace.choose(node, (place, yori_client::TerminalId::new(terminal)))
            }
            _ => self.go_to(&target),
        };
        match result {
            Ok(()) => self.workspace.used(target),
            Err(why) => {
                let mut jump = jump;
                jump.message = Some(why.clone());
                self.workspace.win_mut().jump = Some(jump);
                self.workspace.say(why);
            }
        }
        self.redraw();
    }

    /// Go where Jump anywhere's `target` leads, or run what it runs; a
    /// theme is [`App::pick_theme`]'s.
    fn go_to(&mut self, target: &JumpTarget) -> Result<(), Said> {
        use crate::model::machines::MachineId;
        if let Some((command, args)) = target.as_command() {
            return self.workspace.run(command, &args);
        }
        match target {
            JumpTarget::Tab(id) => self.workspace.show_tab_if_open(*id),
            JumpTarget::Terminal { machine, session, terminal } => {
                self.workspace.open_terminal(machine, session, terminal)
            }
            JumpTarget::Machine(id) => {
                self.workspace.reveal_machine(&MachineId::new(id.clone()));
                Ok(())
            }
            JumpTarget::Pin { machine, pin } => self.workspace.pick_pin(&MachineId::new(machine.clone()), *pin),
            JumpTarget::Command(command) => self.run_command(*command, &[]),
            JumpTarget::Snippet(id) => self.run_command(Command::RunSnippet, std::slice::from_ref(id)),
            JumpTarget::QuickAction { id, .. } => self.run_command(Command::RunQuickAction, std::slice::from_ref(id)),
            _ => unreachable!("a command with arguments ran above, and `jump_pick` has the rest"),
        }
    }

    /// Switch to the theme `id` picked in `jump`, which stays open until the
    /// write is done: then it closes, or says why not.
    fn pick_theme(&mut self, mut jump: crate::model::jump::Jump, id: String) {
        let target = JumpTarget::Theme(id.clone());
        match self.switch_theme(&id) {
            Ok(write) => self.theme_pick = Some((write, target)),
            Err(why) => {
                jump.message = Some(why.clone());
                self.workspace.say(why);
            }
        }
        self.workspace.win_mut().jump = Some(jump);
        self.redraw();
    }
    /// A key while the pane menu is open: it never reaches a program. The
    /// arrows move, Enter picks, Escape closes; an app key closes it and
    /// runs.
    pub(super) fn pane_menu_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        if let Some(chord) = press.chord(self.platform)
            && let Some(command) = self.workspace.keymap.app_command(&chord)
        {
            self.workspace.win_mut().pane_menu = None;
            let args = self.workspace.keymap.args(&chord);
            let _ = self.run_command(command, &args);
            return;
        }
        match press.chord_key() {
            Some("escape") => self.workspace.win_mut().pane_menu = None,
            Some("up") => self.workspace.pane_menu_step(-1),
            Some("down") => self.workspace.pane_menu_step(1),
            Some("enter") => self.pane_menu_pick(None),
            _ => {}
        }
    }

    /// A key while the sidebar context menu is open: arrows move, Enter picks,
    /// Escape closes; an app key closes it and runs.
    pub(super) fn sidebar_menu_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        if let Some(chord) = press.chord(self.platform)
            && let Some(command) = self.workspace.keymap.app_command(&chord)
        {
            self.workspace.win_mut().sidebar_menu = None;
            let args = self.workspace.keymap.args(&chord);
            let _ = self.run_command(command, &args);
            return;
        }
        match press.chord_key() {
            Some("escape") => self.workspace.win_mut().sidebar_menu = None,
            Some("up") => self.workspace.sidebar_menu_move(-1),
            Some("down") => self.workspace.sidebar_menu_move(1),
            Some("enter") => self.sidebar_menu_pick(None),
            _ => {}
        }
    }

    /// A key while a person card or "+N"'s list is open: it never reaches
    /// a program. Escape backs out of a Remove being asked, else closes
    /// it; an app key closes it and runs.
    pub(super) fn person_card_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        if let Some(chord) = press.chord(self.platform)
            && let Some(command) = self.workspace.keymap.app_command(&chord)
        {
            self.workspace.close_person_card();
            let args = self.workspace.keymap.args(&chord);
            let _ = self.run_command(command, &args);
            return;
        }
        if press.chord_key() == Some("escape") {
            self.workspace.person_card_escape();
        }
    }

    /// Pick the pane menu's row `index` (the selected one, for `None`):
    /// the menu closes and its command runs on the pane that was clicked,
    /// which has the focus; a port opens as its chip would. A dimmed row
    /// does nothing.
    pub(super) fn pane_menu_pick(&mut self, index: Option<usize>) {
        let Some(menu) = self.workspace.win().pane_menu.clone() else { return };
        let Some(action) = self.workspace.pane_menu_pick(index) else { return };
        match action.command() {
            Some(command) => {
                let _ = self.run_command(command, &[]);
            }
            None => self.run_pane_menu_action(&menu, action),
        }
        self.redraw();
    }

    /// A row of the pane menu that is no command.
    fn run_pane_menu_action(&mut self, menu: &PaneMenu, action: PaneMenuAction) {
        match action {
            PaneMenuAction::OpenFilePath => {
                if let Some(hit) = menu.file_path() {
                    self.workspace.open_terminal_file_path(menu.pane, hit);
                }
            }
            PaneMenuAction::CopyLink => self.copy_link(menu.link().map(str::to_string)),
            PaneMenuAction::Handover => {
                if let Err(why) = self.workspace.open_handover(menu.pane) {
                    self.workspace.say(crate::language::Said::AsSent(why));
                }
            }
            PaneMenuAction::OpenPort(chip) => {
                if let Err(why) = self.workspace.open_port(menu.pane, chip.port) {
                    self.workspace.say(why);
                }
            }
            other => {
                debug_assert_eq!(other, PaneMenuAction::StopEcho);
                self.workspace.stop_echo();
            }
        }
    }

    /// A key while the new-tab menu is open: it never reaches a program.
    /// The arrows move, Enter picks, 1–9 pick that agent, Escape closes;
    /// an app key closes it and runs (its own key closes it).
    pub(super) fn new_tab_menu_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        if self.new_tab_app_command(press) {
            return;
        }
        if self.new_tab_flyout_key(press) {
            return;
        }
        match press.chord_key() {
            Some("escape") => self.workspace.win_mut().new_tab_menu = None,
            Some("up") => self.workspace.new_tab_menu_step(-1),
            Some("down") => self.workspace.new_tab_menu_step(1),
            Some("right") => {
                let row_rect = self.selected_new_tab_row_rect();
                self.workspace.open_selected_new_tab_flyout(row_rect);
            }
            // Enter and digits act only on a new press, never on a repeat (M5v promise 8).
            Some("enter") if press.action == KeyAction::Press => self.new_tab_enter_key(),
            _ => self.new_tab_digit_key(press),
        }
    }

    fn new_tab_enter_key(&mut self) {
        let row_rect = self.selected_new_tab_row_rect();
        if !self.workspace.open_selected_new_tab_flyout(row_rect) {
            let _ = self.workspace.new_tab_menu_pick(None);
            self.flush_copy_out();
        }
    }

    fn new_tab_app_command(&mut self, press: &KeyPress) -> bool {
        let Some(chord) = press.chord(self.platform) else { return false };
        let Some(command) = self.workspace.keymap.app_command(&chord) else { return false };
        self.workspace.win_mut().new_tab_menu = None;
        if command != Command::NewTabMenu {
            let args = self.workspace.keymap.args(&chord);
            let _ = self.run_command(command, &args);
        }
        true
    }

    fn new_tab_digit_key(&mut self, press: &KeyPress) {
        let plain = press.action == KeyAction::Press
            && press.mods.ctrl.is_none()
            && press.mods.super_.is_none()
            && !press.dead
            && press.text.chars().count() == 1;
        if let Some(d) = plain.then(|| press.text.chars().next()?.to_digit(10)).flatten().filter(|d| *d >= 1) {
            let _ = self.workspace.new_tab_menu_pick_digit(d as usize);
            self.flush_copy_out();
        }
    }

    /// A key while a drop-down list is open: it never reaches a program.
    /// The arrows move, Enter picks, Escape closes; an app key closes it
    /// and runs, as does the key that saves the snippets' form over one of
    /// its lists.
    pub(super) fn dropdown_key(&mut self, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        self.app_keys.insert(press.code);
        self.redraw();
        if self.saves_the_form(press) {
            self.workspace.win_mut().dropdown = None;
            self.workspace.save_draft(self.paste_reading);
            return;
        }
        if let Some(chord) = press.chord(self.platform)
            && let Some(command) = self.workspace.keymap.app_command(&chord)
        {
            self.workspace.win_mut().dropdown = None;
            let args = self.workspace.keymap.args(&chord);
            let _ = self.run_command(command, &args);
            return;
        }
        match press.chord_key() {
            Some("escape") => self.workspace.win_mut().dropdown = None,
            Some("up") => self.workspace.dropdown_step(-1),
            Some("down") => self.workspace.dropdown_step(1),
            // Not the Enter still held from opening it.
            Some("enter") if press.action == KeyAction::Press => self.dropdown_pick(None),
            _ => {}
        }
    }

    /// Whether `press` saves the snippet being written, one of whose lists is
    /// open.
    fn saves_the_form(&self, press: &KeyPress) -> bool {
        let of_the_form = |list: &Dropdown| matches!(list.row, DropdownRow::Snippet(_));
        self.workspace.win().dropdown.as_ref().is_some_and(of_the_form)
            && press.chord_key() == Some("enter")
            && EditorMods::of(press, self.platform).primary
    }

    /// `row`'s button pressed: its list opens, or closes. What an input
    /// method was composing in the snippets' form goes, so it can't be typed
    /// under the list, and one of the form's own lists has the keys once it
    /// closes.
    pub(super) fn toggle_dropdown(&mut self, row: DropdownRow) {
        if self.workspace.snippets.draft.as_mut().is_some_and(Draft::stop_composing) {
            self.reset_ime();
        }
        self.snippet_press = None;
        match row {
            DropdownRow::Snippet(SnippetDropdown::Machine) => self.focus_snippet_control(Control::Machine),
            DropdownRow::Snippet(SnippetDropdown::Target) => self.focus_snippet_control(Control::Target),
            DropdownRow::Voice | DropdownRow::MicDevice | DropdownRow::Sound(_) | DropdownRow::QuickActionTarget => {}
        }
        self.workspace.toggle_dropdown(row);
    }

    /// Pick the open list's row `index` (the selected one, for `None`):
    /// the list closes and the value is the snippet's being written, or the
    /// setting, through the settings tab's one path, which previews it (a
    /// voice says a line, a sound plays once, Off nothing).
    pub(super) fn dropdown_pick(&mut self, index: Option<usize>) {
        match self.workspace.dropdown_pick(index) {
            Some((DropdownRow::Snippet(row), value)) => self.workspace.choose_for_snippet(row, &value),
            Some((DropdownRow::QuickActionTarget, value)) => self.workspace.choose_quick_action_target(&value),
            Some((row, value)) => self.choose(row.key(), form::Choice::Word(value)),
            None => {}
        }
        self.redraw();
    }
}
