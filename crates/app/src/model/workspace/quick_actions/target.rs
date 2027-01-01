//! Rendered execution destination for quick actions, used to reject stale
//! clicks or Jump triggers when sandbox routing, focus, or pane folder changes.

use super::super::Workspace;
use super::snippet_plan::QuickSnippetPlan;
use super::spot::Spot;
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::quick_actions::{Builtin, Does, Panel};
use std::path::PathBuf;

/// Rendered execution target of a [`super::QuickButton`], captured on draw so
/// stale clicks cannot launch on a different machine, split a different pane,
/// switch between send and launch, or act on a different folder after changes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum QuickTarget {
    /// Opens or acts on this resolved machine.
    Machine(MachineId),
    /// Sends a snippet command directly into this specific terminal pane and terminal instance.
    SendTo(PaneId, Option<yori_client::TerminalId>),
    /// Opens a new terminal/split on `machine`, bound to any inherited pane, session, and folder.
    Launch {
        /// Target machine where the new terminal or split starts.
        machine: MachineId,
        /// Inherited focused/split pane when opening beside or inside its session.
        pane: Option<PaneId>,
        /// Inherited session of `pane` when launching in an existing session.
        session: Option<yori_client::SessionId>,
        /// Inherited working folder when launch depends on a pane or sidebar row folder.
        folder: Option<PathBuf>,
    },
    /// Acts on this specific existing terminal pane.
    Pane(PaneId),
    /// Acts on this specific machine and session (e.g. History or Chat panel).
    Session(MachineId, yori_client::SessionId),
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
            QuickTarget::SendTo(p, t) => {
                format!("send:{}:{}", p.0, t.as_ref().map_or(String::new(), ToString::to_string))
            }
            QuickTarget::Launch { machine, pane, session, folder } => format!(
                "launch:{machine}:{}:{}:{}",
                pane.map_or(0, |p| p.0),
                session.as_ref().map_or(String::new(), ToString::to_string),
                folder.as_ref().map(|p| p.to_string_lossy()).unwrap_or_default()
            ),
            QuickTarget::Pane(p) => format!("p:{}", p.0),
            QuickTarget::Session(m, s) => format!("session:{m}:{s}"),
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
            Does::Agent { .. } => self.agent_quick_target(spot),
            Does::Snippet { id, runs, .. } => self.snippet_quick_target(id, *runs, spot),
            Does::Builtin(builtin) => self.builtin_quick_target(*builtin, spot),
            Does::Panel(panel) => self.panel_quick_target(*panel, spot),
            Does::Extension(_) | Does::Group { .. } => QuickTarget::Fixed,
        }
    }

    fn agent_quick_target(&self, spot: &Spot) -> QuickTarget {
        let Ok(machine) = self.agent_target_machine(spot) else { return QuickTarget::Unresolved };
        self.launch_target(machine, spot)
    }

    fn snippet_quick_target(&self, id: &str, runs: crate::model::quick_actions::Runs, spot: &Spot) -> QuickTarget {
        let Some(snippet) = self.snippets.find(id) else { return QuickTarget::Unresolved };
        match self.plan_quick_snippet(snippet, runs, spot) {
            Ok(QuickSnippetPlan::SendTo(pane)) => {
                QuickTarget::SendTo(pane, self.panes.get(&pane).and_then(|p| p.terminal.clone()))
            }
            Ok(QuickSnippetPlan::OpenOn { machine, .. }) => self.launch_target(machine, spot),
            Err(_) => QuickTarget::Unresolved,
        }
    }

    fn launch_target(&self, machine: MachineId, spot: &Spot) -> QuickTarget {
        if let Some(row) = &spot.row {
            let folder = (row.surface != crate::model::quick_actions::Surface::Machine)
                .then(|| row.folder.clone().ok())
                .flatten();
            let session = folder.as_deref().and_then(|dir| self.folder_session(&machine, dir));
            return QuickTarget::Launch { machine, pane: None, session, folder };
        }
        if machine == spot.machine {
            let pane = self.resolved_action_pane(spot);
            let session = pane.and_then(|p| self.place_of_pane(p)).map(|place| place.session.clone());
            let folder =
                pane.and_then(|p| self.panes.get(&p).and_then(|pane| pane.folder.as_deref().map(PathBuf::from)));
            return QuickTarget::Launch { machine, pane, session, folder };
        }
        QuickTarget::Launch { machine, pane: None, session: None, folder: None }
    }

    fn builtin_quick_target(&self, builtin: Builtin, spot: &Spot) -> QuickTarget {
        match builtin {
            Builtin::NewTerminal => self.agent_quick_target(spot),
            Builtin::OpenEditor => self.path_target(&spot.machine, self.edited_at(spot)),
            Builtin::CopyPath => self.path_target(&spot.machine, self.path_at(spot)),
            Builtin::PinToggle => self.path_target(&spot.machine, self.pinnable_at(spot)),
            Builtin::SplitDown => self
                .resolved_action_pane(spot)
                .filter(|_| !(self.machines.local_launch_blocked() && &spot.machine == self.machines.local_id()))
                .map_or(QuickTarget::Unresolved, |pane| QuickTarget::Launch {
                    machine: spot.machine.clone(),
                    pane: Some(pane),
                    session: self.place_of_pane(pane).map(|place| place.session.clone()),
                    folder: self.panes.get(&pane).and_then(|p| p.folder.as_deref().map(PathBuf::from)),
                }),
            Builtin::KeepTerminal | Builtin::Find => {
                self.resolved_action_pane(spot).map_or(QuickTarget::Unresolved, QuickTarget::Pane)
            }
        }
    }

    /// Resolve the pane acted on by pane-dependent quick actions, requiring the
    /// pane to still exist in the layout and a `+` menu pane to belong to `spot.machine`.
    pub(super) fn resolved_action_pane(&self, spot: &Spot) -> Option<PaneId> {
        if let Some(pane) = spot.pane {
            return (self.window_showing(pane) == Some(self.layout.current())).then_some(pane);
        }
        if spot.new_tab_menu {
            return self.chosen_pane().filter(|p| self.panes.get(p).is_some_and(|pane| pane.machine == spot.machine));
        }
        None
    }

    fn panel_quick_target(&self, panel: Panel, spot: &Spot) -> QuickTarget {
        match panel {
            Panel::Changes => self.changes_quick_target(spot),
            Panel::Worktrees | Panel::Folders => QuickTarget::Machine(spot.machine.clone()),
            Panel::RemoteDesktop => {
                spot.pane.map_or_else(|| QuickTarget::Machine(spot.machine.clone()), QuickTarget::Pane)
            }
            Panel::History | Panel::Chat => self
                .session_at(spot)
                .map_or(QuickTarget::Unresolved, |key| QuickTarget::Session(key.machine, key.session)),
            Panel::Agents | Panel::Settings => QuickTarget::Fixed,
        }
    }

    fn changes_quick_target(&self, spot: &Spot) -> QuickTarget {
        if spot.row.is_some() {
            return self.path_target(&spot.machine, self.folder_at(spot));
        }
        let pane =
            if spot.pane.is_some() || spot.new_tab_menu { self.resolved_action_pane(spot) } else { self.chosen_pane() };
        pane.and_then(|id| self.panes.get(&id))
            .and_then(|p| p.folder.as_deref().map(|f| QuickTarget::Path(p.machine.clone(), PathBuf::from(f))))
            .unwrap_or(QuickTarget::Unresolved)
    }

    fn path_target(&self, machine: &MachineId, path: Result<PathBuf, String>) -> QuickTarget {
        path.map_or(QuickTarget::Unresolved, |p| QuickTarget::Path(machine.clone(), p))
    }
}
