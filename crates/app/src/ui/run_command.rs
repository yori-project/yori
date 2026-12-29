//! Running a command of the model's, a click in the Share dialog, and a
//! click on a pane's controls. Its own module as the window's way of
//! carrying out what the model can't on its own.

use super::field_text::FieldText;
use super::{App, Field, FieldFor, share};
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use crate::model::commands::Command;
use crate::model::layout::PaneId;
use crate::model::share::Told;
use std::time::Instant;

impl App {
    pub(super) fn run_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        let result = self.dispatch_command(command, args);
        if let Err(why) = &result {
            self.workspace.refuse(why.clone());
        }
        self.close_find_without_text();
        // "Copy path": onto the clipboard.
        self.flush_copy_out();
        if result.is_ok() && self.finish_input_command(command) {
            return result;
        }
        self.redraw();
        result
    }

    fn dispatch_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            // With no text, ⌘F opens the viewer's find field.
            Command::ViewerFind if args.is_empty() => self.open_viewer_find(),
            Command::CloseWindow | Command::MinimizeWindow | Command::MaximizeWindow => {
                self.control_window(command, args)
            }
            Command::Jump => {
                self.read_installed_extensions();
                self.workspace.run(command, args)
            }
            Command::Copy => self.copy(),
            Command::Paste => self.paste(),
            Command::SwitchTheme | Command::FavouriteAgent | Command::EditLanguageFile => {
                self.run_in_config(command, args)
            }
            Command::RunQuickAction => self.run_quick_action_command(args).map_err(Said::AsSent),
            Command::AddQuickActionIcon => self.add_quick_action_icon_command(args).map_err(Said::AsSent),
            _ => self.run_in_model(command, args),
        }
    }

    fn control_window(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        if command == Command::CloseWindow {
            // Closing the last window quits, saving every window without ending its terminals.
            if args.is_empty() && self.workspace.layout.windows().len() < 2 {
                self.quit_asked = true;
                return Ok(());
            }
            return self.run_in_model(command, args);
        }
        if !args.is_empty() {
            return Err(refusals::usage(Theirs::code(command.id())).into());
        }
        let surface = self.ui().surface.as_ref().ok_or_else(refusals::needs_window)?;
        let window = &surface.window;
        match command {
            Command::MinimizeWindow => window.set_minimized(true),
            Command::MaximizeWindow => window.set_maximized(!window.is_maximized()),
            _ => unreachable!("only native window controls"),
        }
        Ok(())
    }

    /// Open the shown viewer's find field: over an SVG's preview, its source
    /// is shown to find in. A picture has none, and nothing takes the keys.
    fn open_viewer_find(&mut self) -> Result<(), Said> {
        let Some(pane) = self.workspace.shown_viewer().map(|(pane, _)| pane) else {
            return Err(refusals::find_needs_file().into());
        };
        let Some(v) = self.workspace.viewers.get_mut(&pane) else { return Ok(()) };
        if v.is_image() {
            return Err(refusals::find_needs_text().into());
        }
        v.show_text_to_find();
        let text = v.find.as_ref().map(|f| f.query.clone()).unwrap_or_default();
        self.ui_mut().field =
            Some(Field { what: FieldFor::Find(pane), text: FieldText::new(text), error: None, asked: None });
        Ok(())
    }

    /// Close a find field over a viewer that shows no text to find any more.
    pub(super) fn close_find_without_text(&mut self) {
        let Some(Field { what: FieldFor::Find(pane), .. }) = &self.ui().field else { return };
        if self.workspace.viewers.get(pane).is_some_and(|v| v.shows_image_canvas()) {
            self.ui_mut().field = None;
        }
    }

    /// Write any path queued by a `CopyPath` command or quick action to the
    /// system clipboard.
    pub(super) fn flush_copy_out(&mut self) {
        if let Some(text) = self.workspace.copy_out.take()
            && let Ok(clipboard) = &self.clipboard
            && let Err(why) = clipboard.write(&text)
        {
            self.workspace.say(why);
        }
    }

    /// A command that writes in the config folder.
    fn run_in_config(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::SwitchTheme => match args.first() {
                Some(id) => self.switch_theme(id).map(|_| ()),
                None => Err(refusals::usage(Theirs::code("theme.switch dark|light|system|<name>")).into()),
            },
            // Written to `settings.toml`, and applied once it is.
            Command::FavouriteAgent => match args {
                [arg] => self
                    .workspace
                    .favourite_agent_value(arg)
                    .and_then(|id| self.save_setting("agent", toml::Value::String(id)).map(|_| ())),
                _ => Err(refusals::usage(Theirs::code("agent.favourite <catalog id>|most-used")).into()),
            },
            Command::EditLanguageFile => self.config.language_file(self.settings.language.clone()),
            _ => unreachable!("only the commands `run_command` routes to `run_in_config` reach it"),
        }
    }

    fn finish_input_command(&mut self, command: Command) -> bool {
        let is_input =
            matches!(command, Command::LineStart | Command::LineEnd | Command::DeleteToLineStart | Command::SendText);
        // A snippet may have opened a tab of its own instead.
        let ran_here = command == Command::RunSnippet && self.workspace.types_into_focused();
        if (is_input || ran_here)
            && let Some(pane) = self.workspace.keyboard_pane()
        {
            self.sent_input(pane, Instant::now());
            return true;
        }
        false
    }

    /// A click in the Share dialog. Copy puts the line (or
    /// Copy address the `y1:` address) on the clipboard here, the app's own
    /// write, and says "Copied" only once it is there.
    pub(super) fn share_click(&mut self, hit: share::Hit) {
        use share::Hit;
        let w = &mut self.workspace;
        match hit {
            Hit::Outside | Hit::Close => w.share_close(),
            Hit::History => {
                if let Err(why) = w.history_from_share() {
                    w.say(why);
                }
            }
            Hit::Card => {}
            Hit::TheyCan(role) => w.share_choose_role(role),
            Hit::Works(works) => w.share_choose_works(works),
            Hit::From(from) => w.share_choose_from(from),
            Hit::Make => {
                if let Err(why) = w.share_make()
                    && let Some(s) = w.win_mut().share.as_mut()
                {
                    s.said = Some(Told::Refused(why));
                }
            }
            Hit::Copy(what) => {
                let Some(text) = w.share_copy_text(what) else { return };
                let written = match &self.clipboard {
                    Ok(clipboard) => clipboard.write(&text),
                    Err(why) => Err(why.clone()),
                };
                match written {
                    Ok(()) => self.workspace.share_copied(what),
                    Err(why) => {
                        if let Some(s) = self.workspace.win_mut().share.as_mut() {
                            s.said = Some(Told::Refused(why));
                        }
                    }
                }
            }
            // Only once its moment has passed: a click meant for
            // what was under the pointer as it opened answers nothing.
            Hit::LetIn | Hit::Refuse => {
                let now = Instant::now();
                if w.win().share.as_ref().and_then(|s| s.question.as_ref()).is_some_and(|q| q.answerable(now)) {
                    w.share_answer(hit == Hit::LetIn);
                }
            }
            Hit::MemberRole(who, role) => {
                if let Err(why) = w.share_set_role(who, role) {
                    w.say(why);
                }
            }
            Hit::Remove(who) => w.share_ask_remove(who),
            Hit::ConfirmRemove => w.share_remove(),
            Hit::Keep => w.share_keep(),
            Hit::Revoke(invite) => w.share_revoke(invite),
        }
        self.redraw();
    }

    /// A click on a control of a pane's bar: `command` on that pane, focused
    /// first; a refusal in the footer.
    pub(super) fn drive_from(&mut self, pane: PaneId, command: Command) {
        self.workspace.focus(pane);
        let done = self.workspace.run(command, &[]);
        self.say_refused(done);
    }

    /// What a click did: why not in the footer, where it was refused.
    pub(super) fn say_refused(&mut self, done: Result<(), Said>) {
        if let Err(why) = done {
            self.workspace.refuse(why);
        }
        self.redraw();
    }
}
