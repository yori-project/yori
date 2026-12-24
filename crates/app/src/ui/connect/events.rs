//! What the app does with a click or a key on the Connect card: its
//! buttons, its fields and their typing. Its own module as the app's side
//! of the card, apart from drawing it.

use super::Hit;
use crate::language::messages::connect;
use crate::language::{Said, Theirs};
use crate::model::commands::Command;
use crate::model::connect::{Asked, FieldId, Page};
use crate::model::keymap::Platform;
use crate::ui::App;
use crate::ui::input::KeyPress;
use yori_vt::KeyAction;

impl App {
    /// A click while the card is open: it takes every click.
    pub(crate) fn connect_click(&mut self, hit: Hit) {
        self.redraw();
        let w = &mut self.workspace;
        w.connect.editing = match &hit {
            Hit::Field(f) => Some(*f),
            _ => None,
        };
        let yes_no = |yes: bool| if yes { "yes".to_string() } else { "no".to_string() };
        let result = match hit {
            Hit::Card | Hit::Field(_) => Ok(()),
            Hit::Outside | Hit::Close => {
                w.close_connect();
                Ok(())
            }
            Hit::Pair(name) => self.run_command(Command::PairNearby, &[name]),
            Hit::AddHost(host) => w.install(&host, None),
            Hit::AddAddress => {
                let address = w.connect.field(FieldId::Address).to_string();
                w.install(&address, None)
            }
            Hit::Suggest(host) => w.connect.suggest(&host),
            Hit::LookAgain => self.run_command(Command::LookNearby, &[]),
            Hit::Copy(line) => self.copy_connect_line(line),
            Hit::Answer(yes) => self.run_command(Command::AnswerPairing, &[yes_no(yes)]),
            Hit::OpenWindow => self.run_command(Command::OpenPairing, &[]),
            Hit::ToPaste => w.connect_to_paste(),
            Hit::PairAnywhere => w.pair_anywhere(),
            Hit::Advanced => {
                w.connect.show_page(Page::Advanced);
                Ok(())
            }
            Hit::Back | Hit::Done => w.connect_back(),
            Hit::AddKey => match w.connect.add() {
                Ok(effects) => {
                    w.effects.extend(effects.into_iter().map(crate::model::workspace::Effect::Connect));
                    Ok(())
                }
                Err(why) => Err(why),
            },
            Hit::Run(asked, yes) => {
                let command = if asked == Asked::GoOn { Command::GoOn } else { Command::Linger };
                self.run_command(command, &[yes_no(yes)])
            }
            Hit::ShowRun(returning) => w.show_run(returning),
            Hit::TryAgain => w.try_again(),
            Hit::SendPassword => w.send_password(),
            Hit::CancelRun => w.cancel_run(),
            Hit::LaunchBootstrap => self.launch_bootstrap(),
        };
        // A refusal is said in the card (and the footer, by a command).
        if let Err(why) = result
            && self.workspace.connect_here()
        {
            self.workspace.connect.refused = Some(why);
        }
    }

    fn copy_connect_line(&mut self, line: String) -> Result<(), Said> {
        let copied = self.clipboard.as_ref().map_err(|why| why.clone()).and_then(|c| c.write(&line));
        if copied.is_ok() {
            self.workspace.say(connect::copied_line(Theirs::code(&line)));
            self.workspace.connect.anywhere.copied = Some(line);
        }
        copied
    }

    fn launch_bootstrap(&self) -> Result<(), Said> {
        match self.workspace.connect.bootstrap.as_ref().map(|b| b.launch_argv()) {
            Some(argv) => crate::bridge::open_apart(&argv)
                .map(drop)
                .map_err(|e| connect::terminal_not_opened(Theirs::error(e)).into()),
            None => Err(connect::bootstrap_not_open().into()),
        }
    }

    /// Whether a key goes to the card's field being edited.
    pub(crate) fn connect_field_open(&self) -> bool {
        self.workspace.connect.editing.is_some() && self.workspace.connect_shown()
    }

    /// A key while the card is open: it never reaches a program. Enter
    /// does the field's button, Tab moves on, Escape closes the card; ⌘V
    /// pastes into the field, and any other bound app key closes the card
    /// and runs. Typing on the list goes into its address field.
    pub(crate) fn connect_key(&mut self, press: &KeyPress) {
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
                    Command::Paste if self.connect_field_open() => {
                        let _ = self.paste_into_field();
                    }
                    Command::Paste | Command::ConnectMachine => {}
                    other => {
                        self.workspace.close_connect();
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
        let c = &mut self.workspace.connect;
        let shows = c.shows();
        let in_fields = matches!(shows, "list" | "advanced" | "paste");
        match press.chord_key() {
            Some("escape") => self.workspace.close_connect(),
            Some("tab") if in_fields => c.next_field(press.mods.shift.is_some()),
            Some("backspace") => c.backspace(),
            Some("enter") if c.editing == Some(FieldId::Password) => self.connect_click(Hit::SendPassword),
            Some("enter") if c.editing.is_some() => {
                let (hit, was) = (enter_hit(c.page), c.editing);
                self.connect_click(hit);
                // The keyboard stays in the field while the card shows it.
                if self.workspace.connect_shown()
                    && matches!(self.workspace.connect.shows(), "list" | "advanced" | "paste")
                {
                    self.workspace.connect.editing = was;
                }
            }
            _ if press.mods.ctrl.is_none() && press.mods.super_.is_none() && !press.dead => {
                if c.editing.is_none() && shows == "list" && !press.text.trim().is_empty() {
                    c.editing = Some(FieldId::Address);
                }
                c.type_text(&press.text);
            }
            _ => {}
        }
    }
}

/// What Enter in a field of `page` presses: its page's button.
fn enter_hit(page: Page) -> Hit {
    match page {
        Page::List => Hit::AddAddress,
        Page::Advanced => Hit::AddKey,
        Page::Anywhere => Hit::PairAnywhere,
    }
}
