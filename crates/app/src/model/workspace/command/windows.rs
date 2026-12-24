//! The commands of the app's windows, tabs and the views they show.

use super::super::super::commands::Command;
use super::super::super::jump::Jump;
use super::super::super::layout::{TabId, WindowId};
use super::super::super::run::Run;
use super::super::Workspace;

impl Workspace {
    /// The app's windows and the views it opens: Jump anywhere, Settings,
    /// the Agents view, new tabs and sessions, and moving tabs between
    /// windows.
    pub(super) fn window_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::Jump => {
                if self.win_mut().jump.take().is_none() {
                    self.win_mut().person_card = None;
                    self.win_mut().jump = Some(Jump::new(self.jump_items(), &self.recent));
                }
                Ok(())
            }
            Command::Settings => {
                self.open_settings();
                Ok(())
            }
            Command::AgentsView => {
                self.open_agents_view();
                Ok(())
            }
            Command::Extensions => self.open_extensions(args),
            Command::QuickStart => {
                self.open_quick_start();
                Ok(())
            }
            // The window runs it: it writes `settings.toml`.
            Command::SwitchTheme => Err("switching theme needs the window".into()),
            Command::FavouriteAgent => Err("choosing the favourite agent needs the window".into()),
            Command::RunQuickAction => self.run_quick_action_id(args).map(|_| ()),
            Command::AddQuickActionIcon => Err("adding a quick action icon needs the window".into()),
            Command::NewTab => self.new_tab_in_session(Run::Shell),
            Command::NewSession => self.new_session(Run::Shell),
            other => self.window_nav_command(other, args),
        }
    }

    /// The section, or with an installed extension's repository, that
    /// extension: beside the panes if it is running, else its review.
    fn open_extensions(&mut self, args: &[String]) -> Result<(), String> {
        if !crate::panel::SUPPORTED {
            return Err("Extensions is unavailable in this build".into());
        }
        let wanted = match args {
            [] => None,
            [repository] => Some(repository),
            _ => return Err("open which extension? `extensions.open` takes one repository".into()),
        };
        if wanted.is_some_and(|repository| self.win().panel.runs(repository)) {
            return self.show_extension();
        }
        self.open_settings();
        self.show_section(super::super::Section::Extensions);
        if let Some(repository) = wanted {
            self.win_mut().panel.want(repository);
        }
        Ok(())
    }

    fn show_extension(&mut self) -> Result<(), String> {
        let panel = &mut self.win_mut().panel;
        let browsing = panel.browser.open;
        if browsing {
            panel.exit_browser();
        }
        panel.show();
        if browsing { self.close_settings_page() } else { Ok(()) }
    }

    pub(crate) fn close_settings_page(&mut self) -> Result<(), String> {
        let Some(pane) = self.settings_tab else { return Ok(()) };
        self.close_pane(pane)
    }

    /// Window creation, closing, switching, and moving tabs between windows.
    fn window_nav_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::NewWindow => self.new_window().map(drop),
            Command::CloseWindow => {
                let window = args.first().map(|w| WindowId::parse(w).ok_or("there's no such window")).transpose()?;
                self.close_window(window)
            }
            Command::NextWindow => self.step_window(1).map(drop),
            Command::PreviousWindow => self.step_window(-1).map(drop),
            Command::FocusWindow => {
                let w = args
                    .first()
                    .and_then(|w| WindowId::parse(w))
                    .ok_or("go to which window? `window.focus` needs one (`w2`)")?;
                self.focus_window(w)
            }
            Command::TabToNewWindow => {
                let tab = args.first().map(|t| TabId::parse(t).ok_or("there's no such tab")).transpose()?;
                self.tab_to_new_window(tab).map(drop)
            }
            Command::TabToWindow => {
                let window = args.first().and_then(|w| WindowId::parse(w)).ok_or("move it to which window? (`w2`)")?;
                let tab = match args.get(1) {
                    Some(t) => TabId::parse(t).ok_or("there's no such tab")?,
                    None => self.layout.active().map(|t| t.id).ok_or("there's no tab to move")?,
                };
                self.move_tab_to(tab, window)
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// Which tab and session is shown, the new-tab menu and the sidebar.
    pub(super) fn tab_command(&mut self, command: Command, args: &[String]) -> Result<(), String> {
        match command {
            Command::NewTabMenu => self.toggle_new_tab_menu(),
            Command::StartAgent => match args {
                [id] => self.start_agent(id),
                _ => Err("say which agent: agent.start <its catalog id>".into()),
            },
            Command::SelectTab(n) => {
                if self.layout.show_index(usize::from(n.saturating_sub(1))) {
                    self.relayout();
                    self.layout_changed = true;
                    Ok(())
                } else {
                    Err(format!("there's no tab {n}"))
                }
            }
            Command::NextTab | Command::PreviousTab => {
                self.layout.step_tab(if command == Command::NextTab { 1 } else { -1 });
                self.relayout();
                self.layout_changed = true;
                Ok(())
            }
            Command::NextSession | Command::PreviousSession => {
                self.step_group(if command == Command::NextSession { 1 } else { -1 })
            }
            Command::ToggleSidebar => {
                self.toggle_sidebar();
                Ok(())
            }
            Command::OpenSession => match args {
                [id] => self.open_session(id, None),
                [id, machine, ..] => {
                    let machine = self.machines.find(machine)?.id.clone();
                    self.open_session(id, Some(&machine))
                }
                [] => Err("which session? `session.open` needs its id (and its machine, if not this one)".into()),
            },
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }
}
