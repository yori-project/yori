//! A press on a pane's bar, its driving buttons, or a view a pane shows:
//! Add a machine's card, the changes view, the worktrees, the history.

use crate::model::commands::Command;
use crate::model::layout::PaneId;
use crate::ui::scene::Target;
use crate::ui::{App, history};

impl App {
    /// A pane bar's buttons.
    pub(super) fn press_pane_bar(&mut self, target: Target) {
        match target {
            Target::Split(id) => {
                self.workspace.focus(id);
                let _ = self.run_command(Command::SplitRight, &[]);
            }
            Target::SplitBrowser(id) => self.split_browser_from_bar(id),
            Target::Close(id) => self.close(id),
            Target::Zoom(id) => {
                let _ = self.workspace.toggle_zoom(Some(id));
            }
            Target::Find(id, hit) => self.find_click(id, hit),
            Target::ToTab(id) => self.move_pane_to_tab(id),
            Target::Person(place) => self.open_person_from_bar(place),
            _ => unreachable!("only the targets `press` routes to `press_pane_bar` reach it"),
        }
    }

    fn split_browser_from_bar(&mut self, id: PaneId) {
        if let Err(why) = self.workspace.split_browser_beside(id, crate::model::layout::Axis::Right, None) {
            self.workspace.say_on(id, why);
        }
    }

    fn move_pane_to_tab(&mut self, id: PaneId) {
        if let Err(why) = self.workspace.pane_to_tab(id, crate::model::workspace::TabSlot::AfterItsTab) {
            self.workspace.say_on(id, why);
        }
    }

    fn open_person_from_bar(&mut self, place: crate::model::person_card::Place) {
        if let Some(pane) = place.pane_bar() {
            self.workspace.focus(pane);
        }
        self.workspace.open_person(place);
    }

    /// A pane's driving buttons, on its bar and its card, and its invite
    /// button.
    pub(super) fn press_drive_button(&mut self, target: Target) {
        match target {
            // The bar's "ask", "take", "cancel" or "hand back": on that pane.
            Target::DriveLink(id) => self.drive_from(id, Command::TakeOrHandBack),
            Target::HandOver(id) => {
                let done = self.workspace.hand_over_in(id);
                self.say_refused(done);
            }
            Target::NotNow(id) => {
                let done = self.workspace.not_now_in(id);
                self.say_refused(done);
            }
            Target::DriverCard => {}
            // The pane bar's invite button: its session's Share dialog, as ⌘S
            // there.
            Target::Invite(id) => self.drive_from(id, Command::Share),
            _ => unreachable!("only the targets `press` routes to `press_drive_button` reach it"),
        }
    }

    /// A view a pane shows, a piece of its bar that opens one, or a port:
    /// its chip, or its forward on a machine's card.
    pub(super) fn press_pane_view(&mut self, target: Target) {
        match target {
            Target::Connect(hit) => self.connect_click(hit),
            Target::Changes(pane, hit) => self.workspace.changes_click(pane, hit),
            Target::Worktrees(..) | Target::MachineWorktrees(_) => self.worktrees_pressed(target),
            Target::History(pane, hit) => self.press_history(pane, hit),
            Target::Branch(pane) => {
                if let Err(why) = self.workspace.open_switcher(Some(pane)) {
                    self.workspace.say(why);
                }
            }
            Target::Diff(pane) => {
                self.workspace.focus(pane);
                let _ = self.run_command(Command::Git(crate::model::commands::Git::OpenChanges), &[]);
            }
            // "+N"'s menu opens at the pointer.
            Target::Forwards(hit) => {
                if let Err(why) = self.workspace.forwards_click(hit, self.ui().pointer) {
                    self.workspace.say(why);
                }
            }
            _ => unreachable!("only the targets `press` routes to `press_pane_view` reach it"),
        }
    }

    /// A history tab's `hit`, in `pane`.
    fn press_history(&mut self, pane: PaneId, hit: history::Hit) {
        self.workspace.focus(pane);
        let done = match hit {
            history::Hit::Earlier => self.workspace.history_earlier(pane),
            history::Hit::Resume { number, dimmed: false } => self.workspace.history_resume(pane, number),
            history::Hit::Resume { dimmed: true, .. } | history::Hit::List => Ok(()),
        };
        if let Err(why) = done {
            self.workspace.say(why);
        }
    }
}
