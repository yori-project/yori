//! Keys and the view: text and line keys sent to the program, the
//! selection selected all and echoed, scrolling, and copy and paste (the
//! window's).

use super::super::super::commands::Command;
use super::super::super::keymap::MAX_SEND;
use super::super::Workspace;

impl Workspace {
    /// What `command`, keys or the view, does.
    pub(super) fn key_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::SelectAll => self.select_all(),
            Command::EchoSelection => self.echo_selection(),
            Command::LineStart => self.send_keys(b"\x01"),
            Command::LineEnd => self.send_keys(b"\x05"),
            Command::DeleteToLineStart => self.send_keys(b"\x15"),
            Command::SendText => self.send_text_command(args),
            // The window runs these itself: they need the clipboard.
            Command::Copy | Command::Paste => Err("copy and paste need the window's clipboard".into()),
            Command::PreviousPrompt
            | Command::NextPrompt
            | Command::ScrollPageUp
            | Command::ScrollPageDown
            | Command::ScrollLineUp
            | Command::ScrollLineDown
            | Command::ScrollTop
            | Command::ScrollBottom => self.scroll_view(command),
            _ => unreachable!("only the commands for keys and the view reach `key_command`"),
        }
    }

    /// `input.send <text>`: sent as typed, up to [`MAX_SEND`].
    fn send_text_command(&mut self, args: &[String]) -> Result<(), String> {
        let text = args.join(" ");
        if text.is_empty() {
            return Err("send what? `input.send` needs the text".into());
        }
        if text.len() > MAX_SEND {
            return Err("that's too much to send as typed: paste it".into());
        }
        self.send_keys(text.as_bytes())
    }
}
