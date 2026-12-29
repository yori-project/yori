//! A press on the tab strip, or on what moves or answers for the whole
//! window: its empty end, the sidebar's edge, a divider between panes and
//! a question's buttons.

use crate::model::commands::Command;
use crate::ui::drag::Drag;
use crate::ui::scene::Target;
use crate::ui::{App, platform};

impl App {
    /// The tab strip, pressed at `(x, y)`.
    pub(super) fn press_strip(&mut self, target: Target, (x, y): (f32, f32)) {
        match target {
            Target::Tab(id, _) => {
                self.workspace.show_tab(id);
                let left = self.ui().scene.tabs.iter().find(|(t, ..)| *t == id).map(|(_, r, _)| r.x).unwrap_or(x);
                self.ui_mut().drag = Some(Drag::Tab { tab: id, from: (x, y), grab: x - left, moved: false });
            }
            Target::CloseTab(id) => {
                if let Err(why) = self.workspace.close_tab(id) {
                    self.workspace.say(why);
                }
            }
            Target::GroupLabel(first) => {
                self.workspace.show_tab(first);
                self.ui_mut().drag = Some(Drag::Group(first));
            }
            // The `+` opens the new-tab menu: a terminal, or an agent.
            Target::NewTab => {
                let _ = self.run_command(Command::NewTabMenu, &[]);
            }
            // The tab's echo mark: the voice stops, and
            // the tab shown stays as it is.
            Target::StopEcho(_) => {
                self.workspace.stop_echo();
            }
            _ => unreachable!("only the targets `press` routes to `press_strip` reach it"),
        }
    }

    /// What moves or answers for the whole window, `double` if it is the
    /// second press of a double-click.
    pub(super) fn press_window(&mut self, target: Target, double: bool) {
        match target {
            Target::Divider(path, axis) => {
                if double {
                    self.workspace.even_divider(&path);
                } else {
                    self.ui_mut().drag = Some(Drag::Divider(path, axis));
                }
            }
            // The window moves with the pointer until the button is let go;
            // nothing else moves it (`platform`).
            Target::MoveWindow if double => {
                let _ = self.run_command(Command::MaximizeWindow, &[]);
            }
            Target::ResizeWindow(direction) => {
                if let Some(s) = &self.ui().surface {
                    let _ = s.window.drag_resize_window(direction);
                }
            }
            Target::MoveWindow => {
                if let Some(s) = &self.ui().surface {
                    platform::move_window(&s.window);
                }
            }
            Target::PromptYes => self.workspace.answer(true),
            Target::PromptNo => self.workspace.answer(false),
            block => self.press_block(block),
        }
    }

    fn press_block(&mut self, target: Target) {
        match target {
            Target::Edge { node, .. } => self.ui_mut().drag = Some(Drag::Edge(node)),
            Target::TurnFold(node) => self.workspace.turn_fold(&node),
            Target::BlockMenu(node, button) => {
                if let Err(why) = self.workspace.open_block_menu(node, button) {
                    self.workspace.say(why);
                }
            }
            Target::TurnStack(stack, node) => self.workspace.turn_stack(stack, node),
            _ => unreachable!("only the targets `press` routes to `press_window` reach it"),
        }
    }
}
