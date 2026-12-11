//! The questions the window asks before something that can't be undone:
//! the [`Prompt`] shown, what it does once answered ([`Asked`]), the commands
//! that ask, and the answer.

use super::super::layout::PaneId;
use super::super::machines::{MachineId, Reach};
use super::super::pane::Status;
use super::Workspace;
use super::changes;
use super::effect::Effect;
use super::machine_settings::{CHATS_DELETED, Foot, Question, foot};
use crate::model::machines::SessionView;
use yori_client::{SessionId, TerminalId};

/// A question the window asks before something that can't be undone.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    /// What will happen, in plain words.
    pub text: String,
    /// The button that does it.
    pub confirm: String,
    /// What it does.
    pub action: Asked,
    /// The pane it's asked in; `None` for one asked from the sidebar,
    /// which is asked over the panes.
    pub pane: Option<PaneId>,
}

/// What a [`Prompt`] does once answered yes.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// End this terminal.
    End {
        /// Its machine.
        machine: MachineId,
        /// The terminal.
        terminal: TerminalId,
    },
    /// Leave a session shared with this home, and forget its machine if it
    /// gives this home nothing else; or forget a machine that no
    /// longer trusts this one.
    Forget {
        /// The machine.
        machine: MachineId,
        /// The session to leave.
        leave: Option<SessionId>,
        /// Whether the machine is forgotten too.
        forget: bool,
    },
    /// Switch a repository's branch, told first what
    /// comes along.
    Switch(changes::Switch),
    /// Run a git menu action that can't be undone (Drop).
    Git(PaneId, yori_client::git::action::Action),
    /// Close this window and its tabs, terminals ending.
    CloseWindow(super::super::layout::WindowId),
    /// Discard a file's or a hunk's not-staged changes in a changes view.
    Discard {
        /// The view.
        pane: PaneId,
        /// What, as its read offered it.
        discard: yori_client::git::Discard,
    },
}

impl Workspace {
    pub(super) fn ask_to_end(&mut self) -> Result<(), String> {
        let Some(pane) = self.layout.focused().and_then(|p| self.panes.get(&p)) else {
            return Err("there's no terminal to end".into());
        };
        let Some(terminal) = pane.terminal.clone() else { return Err("this pane has no terminal to end".into()) };
        match pane.status {
            Status::Live | Status::Unreachable | Status::Attaching | Status::Reconnecting => {}
            _ => return Err("its program has already ended".into()),
        }
        let what = pane.shown_title();
        let session = self
            .sessions_of(&pane.machine)
            .iter()
            .find(|s| Some(&s.id) == pane.session.as_ref())
            .map(|s| s.name.clone())
            .or_else(|| pane.name.clone())
            .unwrap_or_else(|| "this session".into());
        self.win_mut().prompt = Some(Prompt {
            text: format!("End `{what}` in {session}? Its program is stopped."),
            confirm: "End".into(),
            action: Asked::End { machine: pane.machine.clone(), terminal },
            pane: Some(pane.id),
        });
        Ok(())
    }

    /// `machine.remove` (any machine; before it, only one
    /// that no longer trusts this one, the sidebar's "Remove…"): asks
    /// first, saying what it ends. A machine that only shares sessions with
    /// this home is left, not removed (`session.leave`, or its card's
    /// "Leave…"), unless it isn't connected: then this home can only stop
    /// reaching it, its access there staying.
    pub(super) fn ask_to_remove(&mut self, id: &MachineId) -> Result<(), String> {
        let m = self.machines.get(id).ok_or("that machine is no longer dialed")?;
        if id == self.machines.local_id() {
            return Err("this machine can't be removed".into());
        }
        let name = m.name.clone();
        let text = match foot(m) {
            // The sidebar's own question, as built.
            Foot::Remove if matches!(m.reach, Reach::NotTrusted { .. }) => {
                let open = self.panes.values().filter(|p| &p.machine == id).count();
                let panes = match open {
                    0 => String::new(),
                    1 => " Its pane here is closed; its terminal keeps running there.".into(),
                    n => format!(" Its {n} panes here are closed; their terminals keep running there."),
                };
                format!(
                    "Remove {name}? This machine stops dialing it.{panes} {CHATS_DELETED} Pairing again brings it back."
                )
            }
            Foot::Remove => self.card_question(id, Question::Remove),
            Foot::LeaveOrRemoveAnyway => self.card_question(id, Question::RemoveAnyway),
            Foot::Leave => {
                return Err(format!(
                    "{name} shares sessions with you: leave them (`session.leave`, or Leave… on its card in \
                     Settings: Machines) rather than remove it while it's connected"
                ));
            }
        };
        self.win_mut().prompt = Some(Prompt {
            text,
            confirm: "Remove".into(),
            action: Asked::Forget { machine: id.clone(), leave: None, forget: true },
            pane: None,
        });
        Ok(())
    }

    /// "Leave" on a session shared with this home: leaves it, and
    /// forgets its machine if it gives this home nothing else, saying so first.
    pub(super) fn ask_to_leave(&mut self, id: &MachineId, session: &str) -> Result<(), String> {
        let m = self.machines.get(id).ok_or("that machine is no longer dialed")?;
        let rows = m.shared_sessions();
        let Some(row) = rows.iter().find(|r| r.session.as_str() == session) else {
            return Err(format!("{} shares no session `{session}` with you", m.name));
        };
        let forget = rows.len() == 1;
        let then = if forget {
            format!(" {} shares nothing else with you, so this machine stops dialing it. {CHATS_DELETED}", m.name)
        } else {
            String::new()
        };
        self.win_mut().prompt = Some(Prompt {
            text: format!(
                "Leave {} on {}? You stop watching it; joining again needs a new invite.{then}",
                row.name, m.name
            ),
            confirm: "Leave".into(),
            action: Asked::Forget { machine: id.clone(), leave: Some(row.session.clone()), forget },
            pane: None,
        });
        Ok(())
    }

    /// Answer the question asked: `yes` does it.
    pub fn answer(&mut self, yes: bool) {
        let Some(prompt) = self.win_mut().prompt.take() else { return };
        if !yes {
            return;
        }
        match prompt.action {
            Asked::End { machine, terminal } => self.effects.push(Effect::End { machine, terminal }),
            Asked::Forget { machine, leave, forget } => {
                // Its tabs go from this strip first (their terminals keep
                // running there); the structures there are left as they are.
                self.hide_tabs_of(&machine, leave.as_ref().filter(|_| !forget));
                // Leaving is the forgetting's to do: drop the plain `Leave`
                // closing its last pane asked for.
                self.effects.retain(|e| !matches!(e, Effect::Leave { machine: m, .. } if *m == machine));
                self.effects.push(Effect::Forget { machine, leave: leave.into_iter().collect(), forget });
            }
            Asked::Switch(switch) => self.run_switch(switch),
            Asked::Git(pane, action) => self.run_asked_action(pane, action),
            Asked::Discard { pane, discard } => self.run_discard(pane, discard),
            Asked::CloseWindow(window) => {
                if let Err(why) = self.close_window_now(window) {
                    self.say(why);
                }
            }
        }
    }

    /// The session `id` on `machine`, or, with no machine named, on this
    /// machine, else on the one machine that lists it (an id on several is
    /// refused, never picked).
    pub(super) fn find_session(
        &self,
        id: &str,
        machine: Option<&MachineId>,
    ) -> Result<(MachineId, SessionView), String> {
        let on = |m: &MachineId| self.sessions_of(m).iter().find(|s| s.id.as_str() == id).cloned();
        if let Some(m) = machine {
            return on(m).map(|s| (m.clone(), s)).ok_or_else(|| format!("no session called `{id}`"));
        }
        let local = self.machines.local_id().clone();
        if let Some(s) = on(&local) {
            return Ok((local, s));
        }
        let found: Vec<(MachineId, SessionView)> =
            self.machines.list.iter().filter_map(|m| on(&m.id).map(|s| (m.id.clone(), s))).collect();
        match found.len() {
            0 => Err(format!("no session called `{id}`")),
            1 => Ok(found.into_iter().next().expect("one")),
            _ => Err(format!("several machines have a session `{id}`: say which (`session.open {id} <machine>`)")),
        }
    }
}
