//! How a quick action looks at a [`Spot`]: its glyph, custom icon, program
//! mark, panel icon, or sidebar row icon.

use super::super::Workspace;
use super::spot::Spot;
use crate::model::catalog::{Kind, Mark};
use crate::model::icon::Icon;
use crate::model::machines::MachineId;
use crate::model::quick_actions::{Agent, Builtin, ChosenIcon, Does, Glyph, Panel, Surface, Tint};

/// How a quick action looks.
#[derive(Debug, Clone, PartialEq)]
pub enum ActionLook {
    /// One of the app's glyphs for snippets, tinted.
    Glyph(Glyph, Tint),
    /// The person's own icon.
    File(Icon),
    /// A program's mark.
    Mark(Mark),
    /// The app's icon for one of its own buttons.
    Builtin(Builtin),
    /// The pushpin, filled: the folder is pinned.
    Pinned,
    /// Quiet sidebar folder toggle icon on a machine row.
    Folders,
    /// Quiet monitor icon for Remote Desktop on a machine row or pane bar.
    RemoteDesktop,
    /// The app's icon for one of its views.
    Panel(Panel),
    /// An extension's: the first letter of its name.
    Letter(char),
}

impl Workspace {
    pub(super) fn look_of(&self, does: &Does, spot: &Spot) -> ActionLook {
        match does {
            Does::Snippet { icon, tint, .. } | Does::Group { icon, tint, .. } => self.chosen_icon_look(icon, *tint),
            Does::Agent { agent, .. } => {
                let target = self.agent_target_machine(spot).ok();
                ActionLook::Mark(self.agent_mark(agent, target.as_ref()))
            }
            Does::Panel(panel) => panel_look(*panel, spot),
            Does::Extension(repository) => ActionLook::Letter(initial(repository)),
            Does::Builtin(builtin) => self.builtin_look(*builtin, spot),
        }
    }

    fn chosen_icon_look(&self, icon: &ChosenIcon, tint: Tint) -> ActionLook {
        match icon {
            ChosenIcon::Glyph(glyph) => ActionLook::Glyph(*glyph, tint),
            ChosenIcon::File(file) => self
                .quick_actions
                .icons
                .iter()
                .find(|i| &i.file == file)
                .map_or(ActionLook::Glyph(Glyph::Bolt, tint), |i| ActionLook::File(i.icon.clone())),
        }
    }

    fn builtin_look(&self, builtin: Builtin, spot: &Spot) -> ActionLook {
        match builtin {
            Builtin::OpenEditor => self
                .pin_editor(&spot.machine)
                .filter(|(e, _)| e.mark.icon.is_some())
                .map_or(ActionLook::Builtin(Builtin::OpenEditor), |(e, _)| ActionLook::Mark(e.mark.clone())),
            Builtin::PinToggle if self.pinned_at(spot) => ActionLook::Pinned,
            other => ActionLook::Builtin(other),
        }
    }

    /// The mark of `agent`, installed on `machine` or not.
    fn agent_mark(&self, agent: &Agent, machine: Option<&MachineId>) -> Mark {
        let named = match agent {
            Agent::Entry(id) => Some(id.as_str()),
            Agent::Favourite => self.agent.as_deref(),
        };
        let entry = machine.and_then(|m| self.agent_at(agent, m).ok());
        let entry = entry.or_else(|| self.catalog.get(named?).filter(|e| e.kind == Kind::Agent));
        entry.map_or_else(Mark::generic, |e| e.mark.clone())
    }
}

fn panel_look(panel: Panel, spot: &Spot) -> ActionLook {
    let on_machine = spot.row.as_ref().is_some_and(|r| r.surface == Surface::Machine);
    if panel == Panel::Folders && on_machine {
        ActionLook::Folders
    } else if panel == Panel::RemoteDesktop && (on_machine || spot.pane_bar) {
        ActionLook::RemoteDesktop
    } else {
        ActionLook::Panel(panel)
    }
}

/// The first letter of the name in `owner/name`.
fn initial(repository: &str) -> char {
    let name = repository.rsplit('/').next().unwrap_or(repository);
    name.chars().next().unwrap_or('?').to_ascii_uppercase()
}
