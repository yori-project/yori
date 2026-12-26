//! A press on the sidebar: its sessions' and machines' rows, its buttons
//! and rail, and the Agents view it opens.

use crate::model::commands::Command;
use crate::model::sidebar::Section;
use crate::ui::drag::Drag;
use crate::ui::scene::Target;
use crate::ui::{App, target_command};

impl App {
    /// A session's row, a terminal's or an agent's in it, or its Leave.
    pub(super) fn press_session_row(&mut self, target: Target) {
        match target {
            Target::Session { machine, session } | Target::Shared { machine, session } => {
                let _ = self.run_command(Command::OpenSession, &[session.to_string(), machine.to_string()]);
            }
            // A terminal's row: the tab it's in, its pane focused, split or
            // not.
            Target::SessionTerminal { machine, session, terminal } => {
                if let Err(why) = self.workspace.open_terminal(machine.as_str(), session.as_str(), terminal.as_str()) {
                    self.workspace.say(why);
                }
            }
            Target::LeaveShared { machine, session } => {
                let _ = self.run_command(Command::LeaveShared, &[machine.to_string(), session.to_string()]);
            }
            Target::Agent { machine, session, terminal } => {
                let result = self.workspace.open_terminal(machine.as_str(), session.as_str(), terminal.as_str());
                if let Err(why) = result {
                    self.workspace.say(why);
                }
            }
            _ => unreachable!("only the targets `press` routes to `press_session_row` reach it"),
        }
    }

    /// A machine's row, pressed at `at`, or one of its buttons.
    pub(super) fn press_machine_row(&mut self, target: Target, at: (f32, f32)) {
        match target {
            Target::Machine(id) => self.ui_mut().drag = Some(Drag::Machine(id, at, false)),
            Target::Star(id) => {
                let _ = self.run_command(Command::StarMachine, &[id.to_string()]);
            }
            // Said on its card, and in the footer.
            Target::MachineUpdate(id) => {
                if let Err(why) = self.workspace.update_machine(&id, crate::model::workspace::Update::Match) {
                    self.workspace.say(why);
                }
            }
            Target::RemoveMachine(id) => {
                let _ = self.run_command(Command::RemoveMachine, &[id.to_string()]);
            }
            Target::MachineTerminal(id) => {
                if let Err(why) = self.workspace.new_terminal_on(&id) {
                    self.workspace.say(why);
                }
            }
            _ => unreachable!("only the targets `press` routes to `press_machine_row` reach it"),
        }
    }

    /// The sidebar's own buttons, the updates' and the rail's.
    pub(super) fn press_sidebar_button(&mut self, target: Target) {
        match target {
            Target::Jump => {
                let _ = self.run_command(Command::Jump, &[]);
            }
            Target::Settings => {
                let _ = self.run_command(Command::Settings, &[]);
            }
            Target::UpdateAll => {
                let _ = self.workspace.update_all();
            }
            Target::UpdatePill => self.press_update_pill(),
            Target::NotUpdated => self.workspace.show_how_updates_went(),
            Target::FooterNote => {}
            // Buttons that run a command: Add machine, the sidebar's toggle,
            // and the rail's Agents and the agents section's heading, which
            // open the Agents view.
            Target::AddMachine | Target::ToggleSidebar | Target::RailAgents | Target::AgentsHeading => {
                drop(self.run_command(target_command::of(&target), &[]))
            }
            Target::RailMachine(id) => self.workspace.reveal_machine(&id),
            Target::RailShared => self.workspace.reveal_section(Section::Shared),
            _ => unreachable!("only the targets `press` routes to `press_sidebar_button` reach it"),
        }
    }

    /// The Agents view.
    pub(super) fn press_agents_view(&mut self, target: Target) {
        match target {
            Target::AgentsPage => {
                if let Some(pane) = self.workspace.agents_view.pane {
                    self.workspace.focus(pane);
                }
            }
            Target::AgentsOrder(order) => self.workspace.set_agents_order(order),
            Target::AgentsMine => self.workspace.toggle_mine_only(),
            Target::AgentsRow { ref machine, ref session, ref terminal }
            | Target::AgentsButton { ref machine, ref session, ref terminal } => {
                let button = matches!(target, Target::AgentsButton { .. });
                if let Err(why) = self.workspace.agents_view_go(machine, session, terminal, button) {
                    self.workspace.say(why);
                }
            }
            _ => unreachable!("only the targets `press` routes to `press_agents_view` reach it"),
        }
    }
}
