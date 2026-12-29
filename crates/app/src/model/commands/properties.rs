//! Properties of each [`Command`]: whether it repeats while held, whether it
//! sends keys directly to the focused terminal's program, and whether it
//! requires arguments.

use super::{Command, Git};

impl Command {
    /// Whether holding its key down runs it again with each repeat. A
    /// paste doesn't: a held ⌘V would queue the clipboard again and again;
    /// nor does text of your own or a snippet (a held key would run a
    /// command again).
    pub fn repeats(self) -> bool {
        !matches!(
            self,
            Command::Paste
                | Command::MinimizeWindow
                | Command::MaximizeWindow
                | Command::SendText
                | Command::RunSnippet
                | Command::CreateSnippet
                | Command::RunQuickAction
                | Command::AddQuickActionIcon
                | Command::ForkConversation
                | Command::MicToggle
                | Command::SaveLayoutAs
                | Command::DuplicateLayout
        )
    }

    /// Whether it is keys for the focused pane's program (a line key, a
    /// text key): only a terminal's. Where a field, a card or a menu has
    /// the keyboard, or a viewer or a changes view has the focus, its key
    /// is as if unbound, so ⌘⌫ in a field never wipes the shell's line.
    pub fn for_program(self) -> bool {
        matches!(self, Command::LineStart | Command::LineEnd | Command::DeleteToLineStart | Command::SendText)
    }

    /// Whether it needs an argument (so a key can't run it alone).
    pub fn needs_argument(self) -> bool {
        if let Command::GitMenu(g) = self {
            return g.needs_argument();
        }
        matches!(
            self,
            Command::OpenSession
                | Command::FocusWindow
                | Command::TabToWindow
                | Command::SwitchTheme
                | Command::SwitchLayout
                | Command::HideBlock
                | Command::ShowBlock
                | Command::TurnStack
                | Command::StarMachine
                | Command::CollapseMachine
                | Command::RemoveMachine
                | Command::RenameMachine
                | Command::UpdateMachine
                | Command::MatchMachine
                | Command::SetSsh
                | Command::LeaveShared
                | Command::StartAgent
                | Command::FavouriteAgent
                | Command::ToggleFolders
                | Command::ToggleFolder
                | Command::ToggleHidden
                | Command::OpenFile
                | Command::CopyPath
                | Command::NewTerminalIn
                | Command::Pin
                | Command::Unpin
                | Command::OpenPin
                | Command::PinFiles
                | Command::GroupPin
                | Command::UngroupPin
                | Command::RenameGroup
                | Command::PairNearby
                | Command::AnswerPairing
                | Command::InstallMachine
                | Command::AddMachineByKey
                | Command::GoOn
                | Command::Linger
                | Command::SendText
                | Command::RunSnippet
                | Command::RunQuickAction
                | Command::AddQuickActionIcon
                | Command::Git(Git::CreateBranch)
                | Command::ForwardOpen
                | Command::ForwardStop
        )
    }
}
