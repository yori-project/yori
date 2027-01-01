//! The commands of the app's windows, tabs and the views they show.

use super::super::super::commands::Command;
use super::super::super::jump::Jump;
use super::super::super::layout::{TabId, WindowId};
use super::super::super::run::Run;
use super::super::Workspace;
use crate::language::messages::refusals;
use crate::language::{Said, Theirs};
use crate::model::layout_card::Asked;
use crate::model::layouts::Copying;

impl Workspace {
    /// The app's windows and the views it opens: Jump anywhere, Settings,
    /// the Agents view, new tabs and sessions, and moving tabs between
    /// windows.
    pub(super) fn window_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::Jump | Command::Settings | Command::AgentsView | Command::QuickStart | Command::NewBrowser => {
                self.open_view_or_browser(command)
            }
            Command::Extensions => self.open_extensions(args),
            Command::Setup => self.open_setup(),
            // These need the native window or the config folder.
            Command::SwitchTheme
            | Command::MinimizeWindow
            | Command::MaximizeWindow
            | Command::FavouriteAgent
            | Command::EditLanguageFile
            | Command::AddQuickActionIcon => Err(refusals::needs_window().into()),
            Command::RunQuickAction => self.run_quick_action_id(args).map(|_| ()).map_err(Said::AsSent),
            Command::HideBlock | Command::ShowBlock => self.block_visibility(command, args),
            Command::TurnStack
            | Command::SwitchLayout
            | Command::ChooseTerminal
            | Command::ShowNothing
            | Command::OpenInPanes
            | Command::SaveLayoutAs
            | Command::DuplicateLayout
            | Command::ResetLayout => self.layout_command(command, args),
            Command::NewTab => self.new_tab_in_session(Run::Shell),
            Command::NewSession => self.new_session(Run::Shell),
            other => self.window_nav_command(other, args),
        }
    }

    fn layout_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::TurnStack => self.turn_stack_command(args),
            Command::SwitchLayout => self.switch_layout_command(args),
            Command::ChooseTerminal => self.choose_terminal(None),
            Command::ShowNothing => self.show_nothing(),
            Command::OpenInPanes => self.open_blocks_terminal_in_panes(),
            Command::ResetLayout => {
                self.reset_layout();
                Ok(())
            }
            Command::SaveLayoutAs => self.copy_layout_command(Copying::AsShown, args),
            Command::DuplicateLayout => self.copy_layout_command(Copying::AsWritten, args),
            _ => unreachable!("only layout commands"),
        }
    }

    fn switch_layout_command(&mut self, args: &[String]) -> Result<(), Said> {
        match args {
            [] => {
                self.choose_layout();
                Ok(())
            }
            [name] => self.switch_layout(name),
            _ => Err(refusals::usage(Theirs::code("layout.switch [name]")).into()),
        }
    }

    fn block_visibility(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        let [id] = args else {
            return Err(refusals::usage(Theirs::code(format!("{} <id>", command.id()))).into());
        };
        let tree = self.tree();
        let node = tree
            .walk()
            .find(|node| node.id.as_str() == id)
            .ok_or_else(|| crate::language::messages::layouts::no_node(Theirs::typed(id)))?;
        self.win_mut().change(node, |change| change.hidden = Some(command == Command::HideBlock));
        self.layout_changed = true;
        Ok(())
    }

    fn open_view_or_browser(&mut self, command: Command) -> Result<(), Said> {
        match command {
            Command::Jump => {
                if self.win_mut().jump.take().is_none() {
                    self.win_mut().person_card = None;
                    self.win_mut().jump = Some(Jump::new(self.jump_items(), &self.recent, &self.languages));
                }
            }
            Command::Settings => self.open_settings(),
            Command::AgentsView => self.open_agents_view(),
            Command::QuickStart => self.open_quick_start(),
            Command::NewBrowser => {
                self.place_for(Asked::page(None))?;
                self.open_browser_tab(None);
            }
            _ => {}
        }
        Ok(())
    }

    /// The section, or with an installed extension's repository, that
    /// extension: beside the panes if it is running, else its review.
    fn open_extensions(&mut self, args: &[String]) -> Result<(), Said> {
        if !crate::panel::SUPPORTED {
            return Err(refusals::no_extensions().into());
        }
        let wanted = match args {
            [] => None,
            [repository] => Some(repository),
            _ => return Err(refusals::usage(Theirs::code("extensions.open [repository]")).into()),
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

    fn show_extension(&mut self) -> Result<(), Said> {
        self.place_for(Asked::extension())?;
        let panel = &mut self.win_mut().panel;
        let browsing = panel.browser.open;
        if browsing {
            panel.exit_browser();
        }
        panel.show();
        if browsing { self.close_settings_page() } else { Ok(()) }
    }

    pub(crate) fn close_settings_page(&mut self) -> Result<(), Said> {
        let Some(pane) = self.settings_tab else { return Ok(()) };
        self.close_pane(pane)
    }

    /// Window creation, closing, switching, and moving tabs between windows.
    fn window_nav_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::NewWindow => self.new_window().map(drop),
            Command::CloseWindow => {
                let window = args.first().map(|w| WindowId::parse(w).ok_or(refusals::no_such_window())).transpose()?;
                self.close_window(window)
            }
            Command::NextWindow => self.step_window(1).map(drop),
            Command::PreviousWindow => self.step_window(-1).map(drop),
            Command::FocusWindow => {
                let w = args
                    .first()
                    .and_then(|w| WindowId::parse(w))
                    .ok_or(refusals::usage(Theirs::code("window.focus <window>")))?;
                self.focus_window(w)
            }
            Command::TabToNewWindow => {
                let tab = args.first().map(|t| TabId::parse(t).ok_or(refusals::no_such_tab())).transpose()?;
                self.tab_to_new_window(tab).map(drop)
            }
            Command::TabToWindow => {
                let window = args
                    .first()
                    .and_then(|w| WindowId::parse(w))
                    .ok_or(refusals::usage(Theirs::code("tab.to-window <window> [tab]")))?;
                let tab = match args.get(1) {
                    Some(t) => TabId::parse(t).ok_or(refusals::no_such_tab())?,
                    None => self.layout.active().map(|t| t.id).ok_or(refusals::no_tab())?,
                };
                self.move_tab_to(tab, window)
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }

    /// Which tab and session is shown, the new-tab menu and the sidebar.
    pub(super) fn tab_command(&mut self, command: Command, args: &[String]) -> Result<(), Said> {
        match command {
            Command::NewTabMenu => self.toggle_new_tab_menu(),
            Command::StartAgent => {
                let [id] = args else {
                    return Err(refusals::usage(Theirs::code("agent.start <catalog id>")).into());
                };
                self.start_agent(id)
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
                [] => Err(refusals::usage(Theirs::code("session.open <session> [machine]")).into()),
            },
            other => self.tab_navigation(other),
        }
    }

    fn tab_navigation(&mut self, command: Command) -> Result<(), Said> {
        self.place_for(Asked::tab())?;
        match command {
            Command::SelectTab(n) => {
                let index = usize::from(n.saturating_sub(1));
                let Some(tab) = self.layout.window_tabs().get(index).map(|tab| tab.id) else {
                    return Err(refusals::no_tab_numbered(Theirs::number(n)).into());
                };
                self.show_tab(tab);
                Ok(())
            }
            Command::NextTab | Command::PreviousTab => {
                if self.layout.window_tabs().len() < 2 {
                    return Ok(());
                }
                self.prepare_tab_choice(self.layout.current());
                self.layout.step_tab(if command == Command::NextTab { 1 } else { -1 });
                self.relayout();
                self.layout_changed = true;
                Ok(())
            }
            Command::NextSession | Command::PreviousSession => {
                self.step_group(if command == Command::NextSession { 1 } else { -1 })
            }
            other => unreachable!("`{}` is another group's", other.id()),
        }
    }
}
