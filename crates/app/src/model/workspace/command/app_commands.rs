//! The app's own commands: Jump anywhere, the settings tab and its
//! Machines, the Agents view, the window's theme and favourite agent, the
//! new-tab menu, an agent started and the sidebar.

use super::super::super::commands::Command;
use super::super::super::jump::Jump;
use super::super::Workspace;

impl Workspace {
    /// What `command`, one of the app's own, does.
    pub(super) fn app_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::Jump => {
                self.toggle_jump();
                Ok(())
            }
            Command::Settings => {
                self.open_settings();
                Ok(())
            }
            Command::SettingsMachines => {
                self.open_machine_settings();
                Ok(())
            }
            Command::AgentsView => {
                self.open_agents_view();
                Ok(())
            }
            // The window runs it: it writes `settings.toml`.
            Command::SwitchTheme => Err("switching theme needs the window".into()),
            Command::FavouriteAgent => Err("choosing the favourite agent needs the window".into()),
            Command::NewTabMenu => self.toggle_new_tab_menu(),
            Command::StartAgent => self.start_agent_command(args),
            Command::ToggleSidebar => {
                self.toggle_sidebar();
                Ok(())
            }
            _ => unreachable!("only the app's own commands reach `app_command`"),
        }
    }

    /// Open Jump anywhere, or close it when it's open.
    fn toggle_jump(&mut self) {
        if self.win_mut().jump.take().is_none() {
            self.win_mut().jump = Some(Jump::new(self.jump_items(), &self.recent));
        }
    }

    /// `agent.start <its catalog id>`.
    fn start_agent_command(&mut self, args: &[String]) -> Result<(), String> {
        match args {
            [id] => self.start_agent(id),
            _ => Err("say which agent: agent.start <its catalog id>".into()),
        }
    }
}
