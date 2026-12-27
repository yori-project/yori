//! The commands of the focused pane and what is typed into it.

use super::super::super::commands::Command;
use super::super::super::layout::{Axis, PaneId, TabId};
use super::super::Workspace;
use super::super::private::PrivateSlot;
use super::super::tabs::TabSlot;
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};

impl Workspace {
    /// The focused pane: splitting, moving and closing it, who drives it,
    /// sharing, its chat, history and git, and finding in it.
    pub(super) fn pane_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::SplitRight => self.split(Axis::Right),
            Command::SplitDown => self.split(Axis::Down),
            Command::EchoSelection => self.echo_selection(),
            Command::NextPane | Command::PreviousPane => {
                self.step_pane(if command == Command::NextPane { 1 } else { -1 })
            }
            Command::ClosePane => match self.layout.focused() {
                Some(pane) => self.close_pane(pane),
                None => Err(refusals::no_pane().into()),
            },
            Command::TakeOrHandBack => self.take_or_hand_back(),
            Command::Ask => self.ask_to_drive(),
            Command::HandOver => self.hand_over(args.first().map(String::as_str)),
            Command::NotNow => self.not_now(args.first().map(String::as_str)),
            Command::Share => self.share_focused(),
            Command::SessionHistory => self.history_command(args),
            Command::Chat | Command::ExpandChat | Command::CollapseChat => self.chat_command(command),
            Command::OpenWorktrees | Command::CleanUpWorktree => self.worktrees_command(command, args),
            Command::TerminalFind | Command::TerminalFindNext | Command::TerminalFindPrevious => {
                self.terminal_find_command(command, args)
            }
            Command::ZoomPane => self.toggle_zoom(None),
            // `pane.to-tab [pane] [before tab]`.
            Command::PaneToTab => {
                let pane = match args.first() {
                    Some(p) => {
                        PaneId::parse(p).filter(|p| self.panes.contains_key(p)).ok_or(refusals::no_such_pane())?
                    }
                    None => self.layout.focused().ok_or(refusals::no_pane())?,
                };
                let at = match args.get(1) {
                    Some(t) => TabSlot::Before(TabId::parse(t).ok_or(refusals::no_such_tab())?),
                    None => TabSlot::AfterItsTab,
                };
                self.pane_to_tab(pane, at).map(|_| ())
            }
            // `pane.to-private [pane]`: asked of its
            // machine, whose answer (or refusal) comes later.
            Command::PaneToPrivate => {
                let pane = match args.first() {
                    Some(p) => {
                        PaneId::parse(p).filter(|p| self.panes.contains_key(p)).ok_or(refusals::no_such_pane())?
                    }
                    None => self.layout.focused().ok_or(refusals::no_pane())?,
                };
                self.move_to_private(pane, PrivateSlot::AfterItsGroup)
            }
            Command::Git(g) => self.git_command(g, args),
            Command::GitMenu(g) => self.git_menu_command(g, args),
            other => self.terminal_command(other, args),
        }
    }

    /// Operations on the focused terminal. A fork never takes a caller's source.
    fn terminal_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::MicToggle => self.mic_toggle(),
            Command::EndTerminal => self.ask_to_end(),
            Command::KeepTerminal => self.toggle_keep(),
            Command::ForkConversation if args.is_empty() => {
                let pane = self
                    .layout
                    .focused()
                    .ok_or_else(|| Said::AsSent("focus a terminal to fork its conversation".into()))?;
                let (machine, terminal) = self.fork_source(pane).map_err(|why| Said::AsSent(why.into()))?;
                self.fork_conversation(machine, terminal)
            }
            Command::ForkConversation => Err(Said::AsSent("fork conversation takes no arguments".into())),
            other => unreachable!("`{}` isn't a terminal operation", other.id()),
        }
    }

    /// What is typed into the focused terminal, and its scrolling.
    pub(super) fn typing_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::SelectAll => self.select_all(),
            Command::LineStart => self.send_keys(b"\x01"),
            Command::LineEnd => self.send_keys(b"\x05"),
            Command::DeleteToLineStart => self.send_keys(b"\x15"),
            Command::SendText => match args.join(" ") {
                text if text.is_empty() => Err(refusals::usage(Theirs::code("input.send <text>")).into()),
                text if text.len() > super::super::super::keymap::MAX_SEND => Err(refusals::too_much_to_send().into()),
                text => self.send_keys(text.as_bytes()),
            },
            Command::PreviousPrompt
            | Command::NextPrompt
            | Command::ScrollPageUp
            | Command::ScrollPageDown
            | Command::ScrollLineUp
            | Command::ScrollLineDown
            | Command::ScrollTop
            | Command::ScrollBottom => self.scroll_view(command),
            Command::RunSnippet => self.run_snippet(args),
            Command::CreateSnippet => self.create_snippet(),
            // The window runs these itself: they need the clipboard.
            Command::Copy | Command::Paste => Err(refusals::needs_window().into()),
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }
}
