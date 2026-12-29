//! What picking a thing in Jump anywhere does.

use super::super::commands::Command;
use super::super::layout::TabId;
use super::super::layouts::Copying;

/// What picking an item does.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// Show this tab.
    Tab(TabId),
    /// Go to this session's tab, or open it (`session.open`).
    Session {
        /// Its machine's id.
        machine: String,
        /// The session's id.
        session: String,
    },
    /// Go to the pane showing this terminal, or open its session.
    Terminal {
        /// Its machine's id.
        machine: String,
        /// Its session.
        session: String,
        /// The terminal.
        terminal: String,
    },
    /// Show this machine in the sidebar (opening it from the rail).
    Machine(String),
    /// Show this pin's files, and the pin in the sidebar.
    Pin {
        /// Its machine's id.
        machine: String,
        /// The pin.
        pin: yori_client::PinId,
    },
    /// Run this command.
    Command(Command),
    /// Switch to this theme (`theme.switch`): `dark`, `light`, `system` or a file's name.
    Theme(String),
    /// Show this layout in the window (`layout.switch`).
    Layout(String),
    /// Hide a node that is allowed to show.
    HideBlock(String),
    /// Bring back a hidden node.
    ShowBlock(String),
    /// Copy the layout shown, under what is typed (`layout.save-as`,
    /// `layout.duplicate`).
    NameLayout(Copying),
    /// Show this child of a stack.
    StackNode(String),
    /// Open the SSH address card for this machine (`machine.set-ssh`).
    SshAddress(String),
    /// Hand the focused pane over to this person (`drive.hand-over`).
    HandOver(String),
    /// Move the tab shown to this window (`tab.to-window`).
    ToWindow(String),
    /// Forward a port of a machine, or stop forwarding one (`forward.open`,
    /// `forward.stop`).
    Forward(Forwarding),
    /// Open the installed extension from this repository (`extensions.open`).
    Extension(String),
    /// Run the snippet known by this in the focused terminal (`snippet.run`).
    Snippet(String),
    /// Run a user-defined quick action (`quick_action.run`). `snippet` is true
    /// when it is a ready snippet action whose `detail` holds the command.
    QuickAction {
        /// Its handle in `actions.toml`.
        id: String,
        /// Whether `detail` is a snippet command preview.
        snippet: bool,
    },
}

/// What a Jump anywhere item does with a machine's ports.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Forwarding {
    /// Its card takes a port to forward (`forward.open <machine>`).
    Open {
        /// The machine's id.
        machine: String,
    },
    /// Stop forwarding `port` (`forward.stop <machine> <port>`).
    Stop {
        /// The machine's id.
        machine: String,
        /// The port on it.
        port: u16,
    },
}

impl Forwarding {
    /// Its id, as `state` says it: the machine's id, and the port after
    /// it for a stop (`<id>:3000`).
    fn id(&self) -> String {
        match self {
            Forwarding::Open { machine } => machine.clone(),
            Forwarding::Stop { machine, port } => format!("{machine}:{port}"),
        }
    }

    /// The command it runs, with its arguments.
    fn command(&self) -> (Command, Vec<String>) {
        match self {
            Forwarding::Open { machine } => (Command::ForwardOpen, vec![machine.clone()]),
            Forwarding::Stop { machine, port } => (Command::ForwardStop, vec![machine.clone(), port.to_string()]),
        }
    }
}

impl Target {
    /// What kind of thing it is, as `state` says it.
    pub fn kind(&self) -> &'static str {
        match self {
            Target::Tab(_) => "tab",
            Target::Session { .. } => "session",
            Target::Machine(_) => "machine",
            Target::Pin { .. } => "pin",
            Target::Terminal { .. } => "terminal",
            Target::Command(_)
            | Target::Theme(_)
            | Target::StackNode(_)
            | Target::Layout(_)
            | Target::HideBlock(_)
            | Target::ShowBlock(_)
            | Target::NameLayout(_)
            | Target::SshAddress(_)
            | Target::HandOver(_)
            | Target::ToWindow(_)
            | Target::Forward(_)
            | Target::Extension(_)
            | Target::Snippet(_)
            | Target::QuickAction { .. } => self.action_kind(),
        }
    }

    /// The kind of one that does something rather than goes somewhere.
    fn action_kind(&self) -> &'static str {
        match self {
            Target::Theme(_) => "theme",
            Target::Layout(_) => "layout",
            Target::HideBlock(_) => "block.hide",
            Target::ShowBlock(_) => "block.show",
            Target::NameLayout(_) => "name-layout",
            Target::StackNode(_) => "stack",
            Target::SshAddress(_) => "ssh",
            Target::HandOver(_) => "hand-over",
            Target::ToWindow(_) => "to-window",
            Target::Forward(_) => "forward",
            Target::Extension(_) => "extension",
            Target::Snippet(_) => "snippet",
            Target::QuickAction { .. } => "quick_action",
            _ => "command",
        }
    }

    /// Its id, as `state` says it.
    pub fn id(&self) -> String {
        match self {
            Target::Tab(tab) => tab.to_string(),
            Target::Pin { pin, .. } => pin.to_string(),
            Target::Command(command) => command.id(),
            Target::NameLayout(copying) => copying.command().id(),
            Target::Forward(forwarding) => forwarding.id(),
            Target::Session { session: id, .. }
            | Target::Terminal { terminal: id, .. }
            | Target::Machine(id)
            | Target::Theme(id)
            | Target::StackNode(id)
            | Target::Layout(id)
            | Target::HideBlock(id)
            | Target::ShowBlock(id)
            | Target::SshAddress(id)
            | Target::HandOver(id)
            | Target::ToWindow(id)
            | Target::Extension(id)
            | Target::Snippet(id)
            | Target::QuickAction { id, .. } => id.clone(),
        }
    }

    /// The command picking it runs, with its arguments, for a target that
    /// is a command with arguments: a session opened, an SSH address card,
    /// a hand-over, a tab moved to a window, a port forwarded or stopped, an
    /// extension opened.
    pub fn as_command(&self) -> Option<(Command, Vec<String>)> {
        match self {
            Target::Session { machine, session } => {
                Some((Command::OpenSession, vec![session.clone(), machine.clone()]))
            }
            Target::HideBlock(id) => Some((Command::HideBlock, vec![id.clone()])),
            Target::ShowBlock(id) => Some((Command::ShowBlock, vec![id.clone()])),
            Target::StackNode(name) => Some((Command::TurnStack, vec![name.clone()])),
            Target::Layout(name) => Some((Command::SwitchLayout, vec![name.clone()])),
            Target::SshAddress(machine) => Some((Command::SetSsh, vec![machine.clone()])),
            Target::HandOver(who) => Some((Command::HandOver, vec![who.clone()])),
            Target::ToWindow(window) => Some((Command::TabToWindow, vec![window.clone()])),
            Target::Forward(f) => Some(f.command()),
            Target::Extension(repository) => Some((Command::Extensions, vec![repository.clone()])),
            _ => None,
        }
    }
}
