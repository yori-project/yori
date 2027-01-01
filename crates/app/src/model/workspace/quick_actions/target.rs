//! Rendered execution destination for quick actions, used to reject stale
//! clicks or Jump triggers when sandbox routing, focus, or pane folder changes.

use super::super::Workspace;
use super::snippet_plan::QuickSnippetPlan;
use super::spot::Spot;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::quick_actions::{Builtin, Does, Opens, Panel};
use std::path::PathBuf;

/// Rendered execution target of a [`super::QuickButton`], captured on draw so
/// stale clicks cannot launch on a different machine, split a different pane,
/// or act on a different folder after sandbox routing or focus changes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum QuickTarget {
    /// Opens or acts on this resolved machine.
    Machine(MachineId),
    /// Sends into, splits, or acts on this specific terminal pane.
    Pane(PaneId),
    /// Acts on this specific machine and resolved filesystem path.
    Path(MachineId, PathBuf),
    /// Machine-, pane-, or path-targeted action unresolved when drawn.
    Unresolved,
    /// Action with no machine, pane, or path routing choice.
    Fixed,
}

impl QuickTarget {
    /// Stable identity token for Jump-anywhere selection invalidation.
    pub fn jump_key(&self) -> String {
        match self {
            QuickTarget::Machine(m) => format!("m:{m}"),
            QuickTarget::Pane(p) => format!("p:{}", p.0),
            QuickTarget::Path(m, p) => format!("path:{m}:{}", p.to_string_lossy()),
            QuickTarget::Unresolved => "unresolved".into(),
            QuickTarget::Fixed => "fixed".into(),
        }
    }
}

impl Workspace {
    /// Resolve the concrete execution destination of `does` at `spot`.
    pub(super) fn target_of(&self, does: &Does, spot: &Spot) -> QuickTarget {
        match does {
            Does::Agent { opens, .. } => self.agent_quick_target(*opens, spot),
            Does::Snippet { id, runs, .. } => self.snippet_quick_target(id, *runs, spot),
            Does::Builtin(builtin) => self.builtin_quick_target(*builtin, spot),
            Does::Panel(panel) => self.panel_quick_target(*panel, spot),
            Does::Extension(_) | Does::Group { .. } => QuickTarget::Fixed,
        }
    }

    fn agent_quick_target(&self, opens: Opens, spot: &Spot) -> QuickTarget {
        let Ok(machine) = self.agent_target_machine(spot) else { return QuickTarget::Unresolved };
        if machine == spot.machine
            && let Some(pane) = spot.pane
            && matches!(opens, Opens::SplitRight | Opens::SplitDown | Opens::NewTab)
        {
            return QuickTarget::Pane(pane);
        }
        QuickTarget::Machine(machine)
    }

    fn snippet_quick_target(&self, id: &str, runs: crate::model::quick_actions::Runs, spot: &Spot) -> QuickTarget {
        let Some(snippet) = self.snippets.find(id) else { return QuickTarget::Unresolved };
        match self.plan_quick_snippet(snippet, runs, spot) {
            Ok(QuickSnippetPlan::SendTo(pane)) => QuickTarget::Pane(pane),
            Ok(QuickSnippetPlan::OpenOn { machine, opens }) => {
                if opens.is_some()
                    && machine == spot.machine
                    && let Some(pane) = spot.pane
                {
                    QuickTarget::Pane(pane)
                } else {
                    QuickTarget::Machine(machine)
                }
            }
            Err(_) => QuickTarget::Unresolved,
        }
    }

    fn builtin_quick_target(&self, builtin: Builtin, spot: &Spot) -> QuickTarget {
        match builtin {
            Builtin::NewTerminal => self.agent_quick_target(Opens::NewTab, spot),
            Builtin::OpenEditor => self.path_target(&spot.machine, self.edited_at(spot)),
            Builtin::CopyPath => self.path_target(&spot.machine, self.path_at(spot)),
            Builtin::PinToggle => self.path_target(&spot.machine, self.pinnable_at(spot)),
            Builtin::SplitDown | Builtin::KeepTerminal | Builtin::Find => {
                spot.pane.map_or(QuickTarget::Unresolved, QuickTarget::Pane)
            }
        }
    }

    fn panel_quick_target(&self, panel: Panel, spot: &Spot) -> QuickTarget {
        match panel {
            Panel::Changes => self.path_target(&spot.machine, self.folder_at(spot)),
            Panel::Worktrees | Panel::Folders => QuickTarget::Machine(spot.machine.clone()),
            Panel::RemoteDesktop => {
                spot.pane.map_or_else(|| QuickTarget::Machine(spot.machine.clone()), QuickTarget::Pane)
            }
            Panel::History | Panel::Chat => spot.pane.map_or(QuickTarget::Unresolved, QuickTarget::Pane),
            Panel::Agents | Panel::Settings => QuickTarget::Fixed,
        }
    }

    fn path_target(&self, machine: &MachineId, path: Result<PathBuf, String>) -> QuickTarget {
        path.map_or(QuickTarget::Unresolved, |p| QuickTarget::Path(machine.clone(), p))
    }
}
