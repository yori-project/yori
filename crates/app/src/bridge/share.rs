//! What the Share dialog asks of a machine's client: an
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
use crate::model::machines::MachineId;
use crate::model::share::{Access, Changed, ShareEffect, ShareNotice};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use yori_client::{Client, InviteEvent, JoinId};

/// The invitations waited on, by the model's ask: where their answers go,
/// and their tasks.
/// Where one invitation's answers go, and its task.
type Waiting = (mpsc::UnboundedSender<(JoinId, bool)>, JoinHandle<()>);

#[derive(Default)]
pub(super) struct Invitations {
    live: HashMap<u64, Waiting>,
    /// The task that hears who has access to the open dialog's machine
    /// changing: one at a time.
    hearing: Option<JoinHandle<()>>,
}

impl Drop for Invitations {
    fn drop(&mut self) {
        for (_, (_, task)) in self.live.drain() {
            task.abort();
        }
        if let Some(task) = self.hearing.take() {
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
            ShareEffect::Invite { ask, machine, session, role, expires, from } => {
                let Some(c) = of(&machine) else {
                    let result = Err("that machine isn't connected".to_string());
                    let notice = ShareNotice::Invited { ask, machine, result };
                    tasks.push(tokio::spawn(async move { send(&notify, notice).await }));
                    return;
                };
                let (tx, rx) = mpsc::unbounded_channel();
                let asked = Asked { session, role, expires, from };
                let task = tokio::spawn(wait_on(c, (ask, machine), asked, rx, notify));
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
            ShareEffect::Hear { machine } => {
                if let Some(task) = self.hearing.take() {
                    task.abort();
                }
                let Some(c) = of(&machine) else { return };
                self.hearing = Some(tokio::spawn(async move {
                    let hears = c.can(yori_client::Feature::AccessNews);
                    send(&notify, ShareNotice::Hears { machine: machine.clone(), hears }).await;
                    if !hears {
                        return;
                    }
                    let mut changes = c.access_changes();
                    while changes.next().await.is_some() {
                        send(&notify, ShareNotice::AccessChanged { machine: machine.clone() }).await;
                    }
                }));
            }
            ShareEffect::ReadRelay { machine } => tasks.push(read_relay(of(&machine), machine, notify)),
            ShareEffect::Read { machine } => {
                let c = of(&machine);
                tasks.push(tokio::spawn(async move {
                    let result = match c {
                        Some(c) => read(&c).await,
                        None => Err("that machine isn't connected".to_string()),
                    };
                    send(&notify, ShareNotice::Read { machine, result }).await;
                }));
            }
            ShareEffect::SetRole { machine, who, session, role } => {
                let c = of(&machine);
                tasks.push(tokio::spawn(async move {
                    let result = match c {
                        Some(c) => c.set_role(&hex(&who), &session, role).await.map_err(|e| e.to_string()),
                        None => Err("that machine isn't connected".to_string()),
                    };
                    send(&notify, ShareNotice::Changed { machine, what: Changed::Role { who }, result }).await;
                }));
            }
            ShareEffect::Revoke { machine, invite } => {
                let c = of(&machine);
                tasks.push(tokio::spawn(async move {
                    let result = match c {
                        Some(c) => c.revoke(&invite).await.map_err(|e| e.to_string()),
                        None => Err("that machine isn't connected".to_string()),
                    };
                    send(&notify, ShareNotice::Changed { machine, what: Changed::Revoked { invite }, result }).await;
                }));
            }
            ShareEffect::Preview { machine, who, session } => {
                let c = of(&machine);
                tasks.push(tokio::spawn(async move {
                    let result = match c {
                        Some(c) => c.untrust_preview(&hex(&who), Some(&session)).await.map_err(|e| e.to_string()),
                        None => Err("that machine isn't connected".to_string()),
                    };
                    send(&notify, ShareNotice::Previewed { machine, who, result }).await;
                }));
            }
            ShareEffect::Remove { machine, preview } => {
                let c = of(&machine);
                tasks.push(tokio::spawn(async move {
                    let (name, who) = (preview.name.clone(), preview.fingerprint);
                    let result = match c {
                        Some(c) => c.untrust(&preview).await.map(drop).map_err(|e| e.to_string()),
                        None => Err("that machine isn't connected".to_string()),
                    };
                    send(&notify, ShareNotice::Changed { machine, what: Changed::Removed { name, who }, result }).await;
                }));
            }
        }
    }
}

/// A fingerprint's 16 hex digits: names exactly that key to its machine.
fn hex(f: &yori_client::Fingerprint) -> String {
    f.to_string().replace(' ', "")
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
async fn read(c: &Client) -> Result<Access, String> {
    let trusted = c.trust().await.map_err(|e| e.to_string())?;
    let invites = c.invites().await.map_err(|e| e.to_string())?;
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
    asked_by: (u64, MachineId),
    asked: Asked,
    mut answers: mpsc::UnboundedReceiver<(JoinId, bool)>,
    notify: Notify,
) {
    let (ask, machine) = asked_by;
    let Asked { session, role, expires, from } = asked;
    let mut invitation = match c.invite(&session, role, expires, from).await {
        Ok(i) => i,
        Err(e) => {
            send(&notify, ShareNotice::Invited { ask, machine, result: Err(e.to_string()) }).await;
            return;
        }
    };
    let made = (invitation.invite().clone(), invitation.code().to_string());
    send(&notify, ShareNotice::Invited { ask, machine, result: Ok(made) }).await;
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
