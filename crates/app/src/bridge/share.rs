//! What the Share dialog and person cards ask of a machine's client: an
//! invite made on the session's machine, through the client this app
//! keeps of it, and waited on by a task of its own while the app
//! runs, which says each join asked about and passes on the
//! person's answer; who has access; the machine's home relay; a role
//! changed, a member removed or an invite taken away. The daemon there
//! decides every one (D3).
//!
//! An invitation's task owns its [`yori_client::Invitation`]: dropping it
//! (`StopWaiting`, or the bridge ending as the app quits) stops waiting on
//! it, and nobody can join with its code until someone waits on it again.

use super::{Notice, Notify};
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::layout::WindowId;
use crate::model::machines::MachineId;
use crate::model::share::{Access, Asker, Changed, ShareEffect, ShareNotice};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use yori_client::{Client, Fingerprint, InviteEvent, InviteId, JoinId, Role, SessionId, Untrusting};

/// The invitations waited on, by the model's ask: where their answers go,
/// and their tasks.
/// Where one invitation's answers go, and its task.
type Waiting = (mpsc::UnboundedSender<(JoinId, bool)>, JoinHandle<()>);

#[derive(Default)]
pub(super) struct Invitations {
    live: HashMap<u64, Waiting>,
    /// The tasks that hear who has access to a machine changing, one for
    /// each machine a Share dialog or a person card wants.
    hearing: HashMap<MachineId, JoinHandle<()>>,
}

impl Drop for Invitations {
    fn drop(&mut self) {
        for (_, (_, task)) in self.live.drain() {
            task.abort();
        }
        for (_, task) in self.hearing.drain() {
            task.abort();
        }
    }
}

impl Invitations {
    /// Carry out `effect`, with `of` the client of a machine (none while it
    /// isn't connected, which is said).
    pub(super) fn run(
        &mut self,
        effect: ShareEffect,
        of: impl Fn(&MachineId) -> Option<Arc<Client>>,
        notify: &Notify,
        tasks: &mut Vec<JoinHandle<()>>,
    ) {
        self.live.retain(|_, (_, task)| !task.is_finished());
        let notify = notify.clone();
        match effect {
            ShareEffect::Invite { ask, by, machine, session, role, expires, from } => {
                let Some(c) = of(&machine) else {
                    let result = Err(refusals::machine_not_connected().into());
                    let notice = ShareNotice::Invited { ask, by, machine, result };
                    tasks.push(tokio::spawn(async move { send(&notify, notice).await }));
                    return;
                };
                let (tx, rx) = mpsc::unbounded_channel();
                let asked = Asked { session, role, expires, from };
                let task = tokio::spawn(wait_on(c, (ask, by, machine), asked, rx, notify));
                self.live.insert(ask, (tx, task));
            }
            ShareEffect::Confirm { ask, join, yes } => {
                if let Some((tx, _)) = self.live.get(&ask) {
                    let _ = tx.send((join, yes));
                }
            }
            ShareEffect::StopWaiting { ask } => {
                if let Some((_, task)) = self.live.remove(&ask) {
                    task.abort();
                }
            }
            ShareEffect::Hear { machine } => self.hear(machine.clone(), of(&machine), notify),
            ShareEffect::StopHearing { machine } => {
                if let Some(task) = self.hearing.remove(&machine) {
                    task.abort();
                }
            }
            ShareEffect::ReadRelay { machine } => tasks.push(read_relay(of(&machine), machine, notify)),
            ShareEffect::Read { machine, read } => {
                let c = of(&machine);
                tasks.push(tokio::spawn(async move {
                    let result = match c {
                        Some(c) => read_access(&c).await,
                        None => Err(refusals::machine_not_connected().into()),
                    };
                    send(&notify, ShareNotice::Read { machine, read, result }).await;
                }));
            }
            ShareEffect::SetRole { machine, who, session, role, by } => {
                tasks.push(asked(&of, machine, Change::Role { who, session, role, by }, notify));
            }
            ShareEffect::Revoke { machine, invite, by } => {
                tasks.push(asked(&of, machine, Change::Revoke { invite, by }, notify));
            }
            ShareEffect::Preview { machine, who, session, by } => {
                tasks.push(asked(&of, machine, Change::Preview { who, session, by }, notify));
            }
            ShareEffect::Remove { machine, preview, by } => {
                tasks.push(asked(&of, machine, Change::Remove { preview, by }, notify));
            }
        }
    }

    /// Hear who has access to `machine` changing, through its client `c`
    /// now: in place of hearing it through an earlier client, beside every
    /// other machine heard.
    fn hear(&mut self, machine: MachineId, c: Option<Arc<Client>>, notify: Notify) {
        if let Some(task) = self.hearing.remove(&machine) {
            task.abort();
        }
        let Some(c) = c else { return };
        let task = tokio::spawn({
            let machine = machine.clone();
            async move {
                let mut changes = c.access_changes();
                while changes.next().await.is_some() {
                    send(&notify, ShareNotice::AccessChanged { machine: machine.clone() }).await;
                }
            }
        });
        self.hearing.insert(machine, task);
    }
}

/// A change asked of a machine: a member's role, an unused invite taken
/// away, what a removal would end, a removal.
enum Change {
    Role { who: Fingerprint, session: SessionId, role: Role, by: Asker },
    Revoke { invite: InviteId, by: WindowId },
    Preview { who: Fingerprint, session: SessionId, by: Asker },
    Remove { preview: Untrusting, by: Asker },
}

/// Ask `change` of `machine`'s client, if it is connected: the answer goes
/// back to what asked.
fn asked(
    of: &impl Fn(&MachineId) -> Option<Arc<Client>>,
    machine: MachineId,
    change: Change,
    notify: Notify,
) -> JoinHandle<()> {
    let c = of(&machine).ok_or_else(|| refusals::machine_not_connected().into());
    tokio::spawn(ask_change(c, machine, change, notify))
}

/// `change` asked of the machine's client `c`, and its answer sent.
async fn ask_change(c: Result<Arc<Client>, Said>, machine: MachineId, change: Change, notify: Notify) {
    let notice = match change {
        Change::Role { who, session, role, by } => {
            let result = match &c {
                Ok(c) => c.set_role(&hex(&who), &session, role).await.map_err(as_sent),
                Err(why) => Err(why.clone()),
            };
            ShareNotice::Changed { machine, what: Changed::Role { who }, by, result }
        }
        Change::Revoke { invite, by } => {
            let result = match &c {
                Ok(c) => c.revoke(&invite).await.map_err(as_sent),
                Err(why) => Err(why.clone()),
            };
            ShareNotice::Revoked { machine, by, result }
        }
        Change::Preview { who, session, by } => {
            let result = match &c {
                Ok(c) => c.untrust_preview(&hex(&who), Some(&session)).await.map_err(as_sent),
                Err(why) => Err(why.clone()),
            };
            ShareNotice::Previewed { machine, who, by, result }
        }
        Change::Remove { preview, by } => {
            let what = Changed::Removed {
                name: preview.name.clone(),
                who: preview.fingerprint,
                sessions: preview.sessions.clone(),
            };
            let result = match &c {
                Ok(c) => c.untrust(&preview).await.map(drop).map_err(as_sent),
                Err(why) => Err(why.clone()),
            };
            ShareNotice::Changed { machine, what, by, result }
        }
    };
    send(&notify, notice).await;
}

/// A fingerprint's 16 hex digits: names exactly that key to its machine.
fn hex(f: &yori_client::Fingerprint) -> String {
    f.to_string().replace(' ', "")
}

/// Why the client crate or the daemon refused, in its own sentence.
fn as_sent(why: impl std::fmt::Display) -> Said {
    Said::AsSent(why.to_string())
}

async fn send(notify: &Notify, notice: ShareNotice) {
    notify.send(Notice::Share(notice)).await;
}

/// `machine`'s home relay, as its client `c` was told it (none while it
/// isn't connected): the `y1:` address there, or why it has none.
fn read_relay(c: Option<Arc<Client>>, machine: MachineId, notify: Notify) -> JoinHandle<()> {
    let address = c.and_then(|c| c.home_relay()).map(|told| told.map(|relay| relay.address));
    tokio::spawn(async move { send(&notify, ShareNotice::Relay { machine, address }).await })
}

/// Who has access: the machine's trust store and its live invites.
async fn read_access(c: &Client) -> Result<Access, Said> {
    let trusted = c.trust().await.map_err(as_sent)?;
    let invites = c.invites().await.map_err(as_sent)?;
    Ok(Access { trusted, invites })
}

/// What an invite is asked to be.
struct Asked {
    session: yori_client::SessionId,
    role: yori_client::Role,
    expires: std::time::Duration,
    from: yori_client::JoinFrom,
}

/// Make the invite and wait on it: its code (said once), then each thing
/// that happens to it, until it ends or this task is dropped; each answer
/// the person gives is passed on.
async fn wait_on(
    c: Arc<Client>,
    asked_by: (u64, WindowId, MachineId),
    asked: Asked,
    mut answers: mpsc::UnboundedReceiver<(JoinId, bool)>,
    notify: Notify,
) {
    let (ask, by, machine) = asked_by;
    let Asked { session, role, expires, from } = asked;
    let mut invitation = match c.invite(&session, role, expires, from).await {
        Ok(i) => i,
        Err(e) => {
            send(&notify, ShareNotice::Invited { ask, by, machine, result: Err(as_sent(e)) }).await;
            return;
        }
    };
    let made = (invitation.invite().clone(), invitation.code().to_string());
    send(&notify, ShareNotice::Invited { ask, by, machine, result: Ok(made) }).await;
    loop {
        tokio::select! {
            event = invitation.next() => {
                let Some(event) = event else { break };
                let ended = matches!(event, InviteEvent::Ended(_));
                send(&notify, ShareNotice::Invitation { ask, event }).await;
                if ended {
                    return;
                }
            }
            answer = answers.recv() => match answer {
                Some((join, yes)) => {
                    let _ = invitation.confirm(join, yes);
                }
                None => return,
            },
        }
    }
    let event = InviteEvent::Ended(yori_client::InviteEnd::Disconnected);
    send(&notify, ShareNotice::Invitation { ask, event }).await;
}
