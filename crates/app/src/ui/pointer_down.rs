//! A button going down: on the sidebar, the strip, a pane's bar, a card,
//! a dialog or a pane's terminal, each doing what it's for. Its own
//! module as the pointer's press.

mod files;
mod open_cards;
mod panes;
mod settings;
mod sidebar;
mod window;

use super::drag::Drag;
use super::pane_pointer::double_click;
use super::scene::Target;
use super::{App, Field, FieldFor};
use crate::model::layout::PaneId;
use std::time::Instant;

/// Where the pointer was when the button went down, and how it went down.
#[derive(Clone, Copy)]
struct Press {
    at: (f32, f32),
    button: yori_vt::MouseButton,
    shift: bool,
}

impl App {
    /// `button` going down where the pointer is, `shift` held or not: an
    /// open card takes it first, then a pane, then what it is on.
    pub(super) fn pointer_down(&mut self, button: yori_vt::MouseButton, shift: bool) {
        let (x, y) = self.ui().pointer;
        let Some(target) = self.ui().scene.hit(x, y).map(|h| h.target.clone()) else { return };
        if self.open_card_takes(&target, button) {
            return;
        }
        self.put_fields_away(&target);
        if let Target::Pane(id) | Target::PaneBar(id) = target {
            self.press_pane(&target, id, Press { at: (x, y), button, shift });
            return;
        }
        if button != yori_vt::MouseButton::Left {
            return;
        }
        let double = self.ui().last_click.as_ref().is_some_and(|(at, t)| at.elapsed() < double_click() && *t == target);
        self.ui_mut().last_click = Some((Instant::now(), target.clone()));
        self.redraw();
        if self.workspace.win().prompt.is_some() && !matches!(target, Target::PromptYes | Target::PromptNo) {
            return;
        }
        if self.chat_clicked(&target) || self.shells_clicked(&target) {
            return;
        }
        self.press(target, (x, y), double);
    }

    /// The fields a click anywhere else puts away: the font field, a
    /// card's field, a group's name field and Add a machine's.
    fn put_fields_away(&mut self, target: &Target) {
        if *target != Target::FontField && self.font_field.take().is_some() {
            self.redraw();
        }
        self.put_card_field_away(target);
        // A group's name field goes with a click anywhere else, unchanged.
        if matches!(self.ui().field, Some(Field { what: FieldFor::Rename(..), .. }))
            && !matches!(target, Target::GroupName { .. })
        {
            self.ui_mut().field = None;
            self.redraw();
        }
        if !matches!(target, Target::Connect(_)) && self.workspace.connect.editing.take().is_some() {
            self.redraw();
        }
    }

    /// A card's field gives the keyboard back, put back, with a click
    /// anywhere but in it or on one of its suggestions.
    fn put_card_field_away(&mut self, target: &Target) {
        let in_field = |t: &Target, typing: &crate::model::workspace::Typing| match t {
            Target::CardField(m, f) => *m == typing.machine && *f == typing.field,
            Target::CardSuggest(_) => typing.field == crate::model::workspace::CardField::Ssh,
            _ => false,
        };
        if self.workspace.machine_settings.typing.as_ref().is_some_and(|t| !in_field(target, t)) {
            self.workspace.leave_card_field();
            self.redraw();
        }
    }

    /// A press on pane `id` (`target`) or its bar, with any button.
    fn press_pane(&mut self, target: &Target, id: PaneId, press: Press) {
        if self.workspace.win().prompt.is_none() {
            self.workspace.focus(id);
            // Its bar, where nothing on it is a button: held, it may lift
            // the pane; a click only focuses it.
            if press.button == yori_vt::MouseButton::Left && *target == Target::PaneBar(id) {
                self.ui_mut().drag = Some(Drag::PaneBar { pane: id, from: press.at, moved: false });
                self.redraw();
            } else {
                self.pane_pointer_down(id, press.button, press.shift);
            }
        }
    }

    /// A left press at `at` on `target`, by the part of the window it is
    /// in; `double` if it is the second of a double-click. Every target is
    /// named here, so a new one can't be built until what a press on it
    /// does is decided.
    fn press(&mut self, target: Target, at: (f32, f32), double: bool) {
        match target {
            // Taken above: by a chat or the shells, a pane, or a card or a
            // menu while it's open.
            Target::Chat(_)
            | Target::ChatButton(_)
            | Target::ChatUnread { .. }
            | Target::ChatLink(_)
            | Target::Shells(_)
            | Target::Pane(_)
            | Target::PaneBar(_)
            | Target::Share(_)
            | Target::SwitcherItem(_)
            | Target::SwitcherCard
            | Target::SwitcherOutside
            | Target::GitMenu(_)
            | Target::JumpOutside
            | Target::JumpCard
            | Target::JumpItem(_)
            | Target::SshOutside
            | Target::SshCard
            | Target::SshSuggest(_)
            | Target::SshSave
            | Target::NewTabItem(_)
            | Target::NewTabOutside
            | Target::NewTabCard
            | Target::PaneMenuItem(_)
            | Target::PaneMenuOutside
            | Target::PaneMenuCard
            | Target::DropdownItem(_)
            | Target::DropdownOutside
            | Target::DropdownCard
            | Target::SettingsMenu(_)
            | Target::GroupName { .. } => {}
            t @ (Target::Session { .. }
            | Target::Shared { .. }
            | Target::SessionTerminal { .. }
            | Target::LeaveShared { .. }
            | Target::Agent { .. }) => self.press_session_row(t),
            t @ (Target::Machine(_)
            | Target::Star(_)
            | Target::MachineUpdate(_)
            | Target::RemoveMachine(_)
            | Target::MachineTerminal(_)) => self.press_machine_row(t, at),
            t @ (Target::Jump
            | Target::Settings
            | Target::UpdateAll
            | Target::UpdatePill
            | Target::NotUpdated
            | Target::AddMachine
            | Target::ToggleSidebar
            | Target::RailAgents
            | Target::AgentsHeading
            | Target::RailMachine(_)
            | Target::RailShared) => self.press_sidebar_button(t),
            t @ (Target::AgentsPage
            | Target::AgentsOrder(_)
            | Target::AgentsMine
            | Target::AgentsRow { .. }
            | Target::AgentsButton { .. }) => self.press_agents_view(t),
            t @ (Target::Tab(..)
            | Target::CloseTab(_)
            | Target::GroupLabel(_)
            | Target::NewTab
            | Target::StopEcho(_)) => self.press_strip(t, at),
            t @ (Target::Divider(..)
            | Target::SidebarEdge
            | Target::MoveWindow
            | Target::PromptYes
            | Target::PromptNo) => self.press_window(t, double),
            t @ (Target::Split(_) | Target::Close(_) | Target::Zoom(_) | Target::ToTab(_)) => self.press_pane_bar(t),
            t @ (Target::Find(..) | Target::InputBox(_)) => self.press_pane_bar(t),
            t @ (Target::Avatar(..) | Target::AvatarMore(_)) => self.press_pane_bar(t),
            t @ (Target::DriveLink(_) | Target::HandOver(_) | Target::NotNow(_) | Target::Invite(_)) => {
                self.press_drive_button(t)
            }
            t @ (Target::Connect(_)
            | Target::Changes(..)
            | Target::Worktrees(..)
            | Target::MachineWorktrees(_)
            | Target::History(..)
            | Target::Branch(_)
            | Target::Diff(_)) => self.press_pane_view(t),
            t @ (Target::Setting(..)
            | Target::FontField
            | Target::SettingsPage
            | Target::SettingsSection(_)
            | Target::DropdownButton(_)) => self.press_settings(t),
            t @ (Target::CardField(..) | Target::CardSuggest(_) | Target::CardCopy(_) | Target::CardClear(_)) => {
                self.press_card_field(t)
            }
            t @ (Target::CardUpdate(_)
            | Target::CardMatch(_)
            | Target::CardAsk(..)
            | Target::CardConfirm
            | Target::CardCancel
            | Target::CardRelay(_)
            | Target::KeepRelayOn) => self.press_card_update(t),
            t @ (Target::Folders(_)
            | Target::HiddenFiles(_)
            | Target::Entry { .. }
            | Target::EntryPin { .. }
            | Target::EntryTerminal { .. }
            | Target::EntryCopy { .. }
            | Target::EntryMore { .. }) => self.press_files(t),
            t @ (Target::Pin { .. }
            | Target::PinTerminal { .. }
            | Target::PinAgent { .. }
            | Target::PinEditor { .. }
            | Target::PinUnpin { .. }) => self.press_pin(t, at),
            t @ (Target::Group { .. } | Target::GroupTerminal { .. } | Target::GroupEditor { .. }) => {
                self.press_pin_group(t, at, double)
            }
        }
    }
}
