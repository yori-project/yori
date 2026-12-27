//! The effects on the machines this home keeps: which are kept and dialed,
//! one forgotten, and what is set on one (its update, SSH address, relay
//! and name).

use super::Carrier;
use crate::bridge::answers::{as_sent, unconnected};
use crate::bridge::machines::{Kept, RemoteContext, dialed, remote, set_home_relay, set_relay};
use crate::bridge::notice::Notice;
use crate::bridge::updates;
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::machines::MachineId;
use crate::model::workspace::Effect;
use std::sync::Arc;
use yori_client::{Client, SessionId, SshAddress};

impl Carrier {
    /// The machines kept, or what is set on one, through this machine's
    /// daemon (`here`) or the machine's own.
    pub(super) fn machines_effect(&mut self, effect: Effect, here: &Arc<Client>) {
        match effect {
            Effect::Redial { machines: again } => self.redial(again),
            Effect::Keep { machines: wanted } => self.keep(wanted),
            Effect::Forget { machine, leave, forget } => self.forget(here.clone(), machine, leave, forget),
            // Connected: the session lists are current already, and
            // so are the machines this home dials; they are
            // read again only for a daemon that didn't say.
            Effect::Refresh => dialed(here),
            Effect::UpdateMachine { machine, version } => self.update_machine(machine, version),
            Effect::SetSsh { machine, ssh } => self.set_ssh(here, machine, ssh),
            // A machine's relay, through its own client.
            Effect::SetRelay { machine, on } => {
                self.tasks.push(set_relay(self.clients.of(&machine), machine, on, &self.notify))
            }
            Effect::SetHomeRelay { machine, relay } => {
                self.tasks.push(set_home_relay(self.clients.of(&machine), machine, relay, &self.notify))
            }
            Effect::NameMachine { machine, name } => self.name_machine(here, machine, name),
            _ => unreachable!("only the effects `carry_out_connected` routes to `machines_effect` reach it"),
        }
    }

    /// Options for dialing a remote machine from this home (attaching the
    /// in-process daemonless home when running without a local daemon).
    pub(super) fn remote_options(&self) -> yori_client::Options {
        let mut options = match &self.clients.client {
            Some(here) => here.remote_options(self.options.clone()),
            None => self.options.clone(),
        };
        options.dialing = Some(self.dialing.clone());
        options
    }

    /// Dial `again`, those of them kept, from the start.
    fn redial(&mut self, again: Vec<MachineId>) {
        for id in again {
            if self.clients.machines.remove(&id).is_some() {
                let options = self.remote_options();
                let ctx = RemoteContext {
                    reached: self.reached_tx.clone(),
                    answers: self.answers.clone(),
                    cdp: self.cdp.clone(),
                    notify: self.notify.clone(),
                };
                let task = tokio::spawn(remote(options, id.clone(), ctx));
                self.clients.machines.insert(id, Kept { task, client: None });
            }
        }
    }

    /// Keep `wanted` and no other machine, dialing each not kept yet.
    fn keep(&mut self, wanted: Vec<MachineId>) {
        self.clients.machines.retain(|id, _| wanted.contains(id));
        for id in wanted {
            if self.clients.machines.contains_key(&id) {
                continue;
            }
            // Every dial of it, by this task or its client's
            // own redials, waits for the one limiter.
            let options = self.remote_options();
            let ctx = RemoteContext {
                reached: self.reached_tx.clone(),
                answers: self.answers.clone(),
                cdp: self.cdp.clone(),
                notify: self.notify.clone(),
            };
            let task = tokio::spawn(remote(options, id.clone(), ctx));
            self.clients.machines.insert(id, Kept { task, client: None });
        }
    }

    /// Leave `leave` there, then forget `machine` here if `forget`.
    fn forget(&mut self, here: Arc<Client>, machine: MachineId, leave: Vec<SessionId>, forget: bool) {
        let there = self.clients.of(&machine);
        let notify = self.notify.clone();
        self.tasks.push(tokio::spawn(async move {
            let not = |why: Said| Notice::NotForgotten { machine: machine.clone(), why };
            // Leaving gives up this home's access there (the
            // owner's decision): its daemon must answer, so not
            // while it isn't connected. Each session it shares,
            // for a Machines card's "Leave…".
            if !leave.is_empty() {
                let Some(c) = &there else {
                    notify.send(not(refusals::leaving(refusals::machine_not_connected()).into())).await;
                    return;
                };
                for session in &leave {
                    if let Err(e) = c.leave_for_good(session).await {
                        notify.send(not(refusals::leaving(as_sent(e)).into())).await;
                        return;
                    }
                }
            }
            if forget && let Err(e) = here.forget(machine.as_str()).await {
                notify.send(not(refusals::removing(as_sent(e)).into())).await;
                return;
            }
            dialed(&here);
        }));
    }

    /// Asked of the machine's own daemon, then followed
    /// through the restart it makes.
    fn update_machine(&mut self, machine: MachineId, version: Option<String>) {
        let (c, notify) = (self.clients.of(&machine), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => updates::follow_update(&c, version).await,
                None => unconnected(),
            };
            notify.send(Notice::Updated { machine, result }).await;
        }));
    }

    /// A machine's SSH address, through this machine's
    /// daemon, which decides.
    fn set_ssh(&mut self, here: &Arc<Client>, machine: MachineId, ssh: Option<SshAddress>) {
        let (here, notify) = (here.clone(), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = here.set_ssh(machine.as_str(), ssh.clone()).await.map_err(as_sent);
            notify.send(Notice::SshSet { machine, ssh, result }).await;
        }));
    }

    /// A machine's name here, through this machine's daemon,
    /// by its fingerprint, never its old name.
    fn name_machine(&mut self, here: &Arc<Client>, machine: MachineId, name: String) {
        let (here, notify) = (here.clone(), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = here.name_machine(machine.as_str(), &name).await.map_err(as_sent);
            notify.send(Notice::Named { machine, name, result }).await;
        }));
    }
}
