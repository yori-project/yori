//! A left press on what it is on, by the part of the window it is in:
//! every target is named here, so a new one can't be built until what a
//! press on it does is decided. The targets taken before a press gets
//! here, and the window's own chrome, are each named once as a pattern.

use crate::ui::App;
use crate::ui::scene::Target;

/// The targets taken before [`App::press`]: by a chat or the shells, a
/// pane, or a card or a menu while it's open.
macro_rules! taken_above {
    () => {
        Target::MoveWindow
            | Target::ResizeWindow(_)
            | Target::Chat(_)
            | Target::ChatButton(_)
            | Target::ChatUnread { .. }
            | Target::ChatLink(_)
            | Target::Shells(_)
            | Target::EmptyPanes
            | Target::Pane(_)
            | Target::PaneBar(_)
            | Target::Share(_)
            | Target::PersonCard(_)
            | Target::SwitcherItem(_)
            | Target::SwitcherCard
            | Target::SwitcherOutside
            | Target::GitMenu(_)
            | Target::JumpOutside
            | Target::JumpCard
            | Target::JumpItem(..)
            | Target::SshOutside
            | Target::SshCard
            | Target::SshSuggest(_)
            | Target::SshSave
            | Target::AgentPicker(_)
            | Target::Panel(..)
            | Target::DismissInputWarning
            | Target::Handover(_)
            | Target::NewTabItem(..)
            | Target::NewTabOutside
            | Target::NewTabCard
            | Target::MoreMenu(_)
            | Target::PaneMenuItem(_)
            | Target::PaneMenuOutside
            | Target::PaneMenuCard
            | Target::DropdownItem(_)
            | Target::DropdownOutside
            | Target::DropdownCard
            | Target::SettingsMenu(_)
            | Target::GroupName { .. }
            | Target::SidebarMenu(_)
            | Target::SidebarInlineField
    };
}

/// The window's chrome: the sidebar's rows and buttons, the Agents view,
/// the tab strip, and the window's dividers, edges and question.
macro_rules! chrome {
    () => {
        Target::Session { .. }
            | Target::Shared { .. }
            | Target::SessionTerminal { .. }
            | Target::LeaveShared { .. }
            | Target::Agent { .. }
            | Target::Machine(_)
            | Target::Star(_)
            | Target::MachineUpdate(_)
            | Target::RemoveMachine(_)
            | Target::MachineTerminal(_)
            | Target::Jump
            | Target::Settings
            | Target::UpdateAll
            | Target::UpdatePill
            | Target::NotUpdated
            | Target::FooterNote
            | Target::AddMachine
            | Target::ToggleSidebar
            | Target::RailAgents
            | Target::AgentsHeading
            | Target::RailMachine(_)
            | Target::RailShared
            | Target::AgentsPage
            | Target::AgentsOrder(_)
            | Target::AgentsMine
            | Target::AgentsRow { .. }
            | Target::AgentsButton { .. }
            | Target::Tab(..)
            | Target::CloseTab(_)
            | Target::GroupLabel(_)
            | Target::NewTab
            | Target::StopEcho(_)
            | Target::WindowButton(_)
            | Target::Divider(..)
            | Target::Edge { .. }
            | Target::TurnFold(_)
            | Target::BlockMenu(..)
            | Target::TurnStack { .. }
            | Target::PromptYes
            | Target::PromptNo
    };
}

impl App {
    /// A left press at `at` on `target`, by the part of the window it is
    /// in; `double` if it is the second of a double-click.
    pub(super) fn press(&mut self, target: Target, at: (f32, f32), double: bool) {
        match target {
            taken_above!() => {}
            Target::Mic(hit) => self.press_mic(hit),
            Target::QuickStart(hit) => self.quick_start_click(hit),
            Target::LayoutCard(hit) => self.layout_card_click(hit),
            Target::Setup(hit) => self.setup_click(hit),
            Target::Browser(hit) => self.press_browser(hit, at, double),
            Target::ViewerControl(hit) => self.press_viewer_control(hit),
            t @ chrome!() => self.press_chrome(t, at, double),
            t => self.press_content(t, at, double),
        }
    }

    /// A press on the window's chrome.
    fn press_chrome(&mut self, target: Target, at: (f32, f32), double: bool) {
        match target {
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
            t @ (Target::WindowButton(_)
            | Target::Divider(..)
            | Target::Edge { .. }
            | Target::TurnFold(_)
            | Target::BlockMenu(..)
            | Target::TurnStack { .. }
            | Target::PromptYes
            | Target::PromptNo) => self.press_window(t, double),
            t @ (Target::Jump
            | Target::Settings
            | Target::UpdateAll
            | Target::UpdatePill
            | Target::NotUpdated
            | Target::FooterNote
            | Target::AddMachine
            | Target::ToggleSidebar
            | Target::RailAgents
            | Target::AgentsHeading
            | Target::RailMachine(_)
            | Target::RailShared) => self.press_sidebar_button(t),
            _ => unreachable!("only the chrome's targets reach `press_chrome`"),
        }
    }

    /// A press on a pane's bar or a view, a card, the files or the pins.
    fn press_content(&mut self, target: Target, at: (f32, f32), double: bool) {
        match target {
            taken_above!()
            | chrome!()
            | Target::QuickStart(_)
            | Target::LayoutCard(_)
            | Target::Setup(_)
            | Target::Browser(_)
            | Target::Mic(_) => {
                unreachable!("`press` takes these itself, or gives them to `press_chrome`")
            }
            Target::QuickAction(placed, pressed_at, expected_target) => {
                self.press_quick_action(placed, pressed_at, expected_target, double)
            }
            t @ (Target::QuickGroup(..) | Target::GroupMenu(_)) => self.press_quick_group_target(t, double),
            Target::MoreActions(row, anchor) => self.press_more_actions(row, anchor),
            t @ (Target::Split(_)
            | Target::SplitBrowser(_)
            | Target::Close(_)
            | Target::Zoom(_)
            | Target::Find(..)
            | Target::ToTab(_)
            | Target::Person(_)) => self.press_pane_bar(t),
            t @ (Target::DriveLink(_)
            | Target::DriverCard
            | Target::HandOver(_)
            | Target::NotNow(_)
            | Target::Invite(_)) => self.press_drive_button(t),
            t @ (Target::Connect(_)
            | Target::Changes(..)
            | Target::Worktrees(..)
            | Target::MachineWorktrees(_)
            | Target::History(..)
            | Target::Branch(_)
            | Target::Diff(_)
            | Target::Forwards(_)) => self.press_pane_view(t),
            t => self.press_settings_or_files(t, at, double),
        }
    }

    fn press_settings_or_files(&mut self, target: Target, at: (f32, f32), double: bool) {
        match target {
            t @ (Target::Setting(..)
            | Target::FontField
            | Target::SettingsPage
            | Target::PrivacyPolicy
            | Target::EditLanguageFile
            | Target::SettingsAction(_)
            | Target::Snippets(_)
            | Target::QuickActionsSettings(_)
            | Target::DropdownButton(_)) => self.press_settings(t, at),
            t @ (Target::CardField(..)
            | Target::CardSuggest(_)
            | Target::CardCopy(_)
            | Target::CardClear(_)
            | Target::CardRelayReset(_)
            | Target::CardFolderPick(_)
            | Target::CardFolderReset(_)) => self.press_card_field(t),
            t @ (Target::CardUpdate(_)
            | Target::CardMatch(_)
            | Target::CardAsk(..)
            | Target::CardConfirm
            | Target::CardCancel
            | Target::CardRelay(_)
            | Target::KeepRelayOn
            | Target::Sandbox(_)) => self.press_card_update(t),
            t @ (Target::Folders(_)
            | Target::FolderNav(_)
            | Target::HiddenFiles(_)
            | Target::Entry { .. }
            | Target::EntryPin { .. }
            | Target::EntryTerminal { .. }
            | Target::EntryCopy { .. }
            | Target::EntryMore { .. }) => self.press_files(t, at),
            t @ (Target::Pin { .. }
            | Target::PinTerminal(..)
            | Target::PinAgent(..)
            | Target::PinEditor(..)
            | Target::PinUnpin { .. }) => self.press_pin(t, at),
            t @ (Target::Group { .. } | Target::GroupTerminal(..) | Target::GroupEditor(..)) => {
                self.press_pin_group(t, at, double)
            }
            _ => unreachable!("`press_content` routes only settings and file targets here"),
        }
    }
}
