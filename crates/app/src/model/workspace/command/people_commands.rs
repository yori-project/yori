//! A session's people: control taken, asked for and handed over, sharing,
//! leaving a session shared with you, its history and its chat.

use super::super::super::commands::Command;
use super::super::Workspace;

impl Workspace {
    /// What `command`, about a session's people, does.
    pub(super) fn people_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::TakeOrHandBack => self.take_or_hand_back(),
            Command::Ask => self.ask_to_drive(),
            Command::HandOver => self.hand_over(args.first().map(String::as_str)),
            Command::NotNow => self.not_now(args.first().map(String::as_str)),
            Command::Share => self.share_focused(),
            Command::LeaveShared => self.leave_command(args),
            Command::SessionHistory => self.history_command(args),
            Command::Chat | Command::ExpandChat | Command::CollapseChat => self.chat_command(command),
            _ => unreachable!("only the commands about a session's people reach `people_command`"),
        }
    }

    /// `session.leave <machine> <session>`: asked first.
    fn leave_command(&mut self, args: &[String]) -> Result<(), String> {
        let [machine, session, ..] = args else {
            return Err("which session? `session.leave` needs its machine and the session's id".into());
        };
        let id = self.machines.find(machine)?.id.clone();
        self.ask_to_leave(&id, session)
    }
}
