//! What a new terminal's program is: the login shell, a command, or an
//! agent's command that runs a conversation, which its
//! machine's daemon is told with the command so it keeps it with the
//! terminal.

use yori_client::Conversation;

/// What a new terminal runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Run {
    /// The user's login shell.
    Shell,
    /// A program and its arguments.
    Command(Vec<String>),
    /// An agent's command, whose program runs `conversation`: its id is
    /// one whole argument of `command`.
    Conversation {
        /// The program and its arguments.
        command: Vec<String>,
        /// The conversation it runs.
        conversation: Conversation,
    },
}

impl Run {
    /// The same with `arguments` after its command's own: `None` for the
    /// login shell, which has no command.
    pub fn with_arguments(self, arguments: impl IntoIterator<Item = String>) -> Option<Run> {
        match self {
            Run::Shell => None,
            Run::Command(mut command) => {
                command.extend(arguments);
                Some(Run::Command(command))
            }
            Run::Conversation { mut command, conversation } => {
                command.extend(arguments);
                Some(Run::Conversation { command, conversation })
            }
        }
    }

    /// Its command (`None`: the login shell) and its conversation, as a
    /// start sends them.
    pub fn into_parts(self) -> (Option<Vec<String>>, Option<Conversation>) {
        match self {
            Run::Shell => (None, None),
            Run::Command(command) => (Some(command), None),
            Run::Conversation { command, conversation } => (Some(command), Some(conversation)),
        }
    }
}
