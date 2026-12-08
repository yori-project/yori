//! The thread's loop: it takes the model's effects and carries them out
//! on this machine's client and the machines it keeps, and says what comes
//! back. Its own module as the one place the effects are dispatched.

mod asking;
mod keeping;
mod terminals;
mod unconnected;

use super::machines::{Answers, Kept, Reached, machines_of, pins, sessions_of, versions_of};
use super::notice::Notice;
use super::offers::Offers;
use super::{DIALING, Notify, PaneCall, chat, connect, history, share, updates, worktrees};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::workspace::Effect;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot, watch};
use yori_client::{Client, Options};

pub(super) async fn run(options: Options, mut effects: mpsc::Receiver<Effect>, notify: Notify) {
    let (connected_tx, mut connected) = mpsc::channel(1);
    let (reached_tx, mut reached) = mpsc::channel::<Reached>(DIALING);
    let mut carrier = Carrier::new(options, notify, connected_tx, reached_tx);
    loop {
        carrier.tasks.retain(|t| !t.is_finished());
        carrier.leaving.retain(|_, done| !*done.borrow());
        tokio::select! {
            Some(result) = connected.recv() => carrier.connected(result).await,
            Some((machine, c, recorded)) = reached.recv() => carrier.reached(machine, c, recorded),
            effect = effects.recv() => {
                let Some(effect) = effect else { break };
                carrier.carry_out(effect).await;
            }
        }
    }
    carrier.end(connected, reached, effects);
}

/// What the loop keeps from one effect to the next.
struct Carrier {
    options: Options,
    notify: Notify,
    connected_tx: mpsc::Sender<Result<Client, String>>,
    reached_tx: mpsc::Sender<Reached>,
    connecting: bool,
    tasks: Vec<tokio::task::JoinHandle<()>>,
    panes: HashMap<PaneId, mpsc::Sender<PaneCall>>,
    // Sessions being left, until the daemon has answered: an attach to one
    // waits, so the `Leave` can't close its new channel.
    leaving: HashMap<yori_client::SessionId, watch::Receiver<bool>>,
    clients: Clients,
    dialing: Arc<tokio::sync::Semaphore>,
    // Each machine's list task takes its edits' answers, to say each after
    // the list that shows it.
    answers: Answers,
    // Add a machine's pairings under way.
    pairings: connect::Pairings,
    // The invites the Share dialog made, waited on while the app runs.
    invitations: share::Invitations,
    // The machines whose history news a history tab hears.
    hearing: history::Hearing,
    // The chats the app opened, each read by a task of its own.
    chatting: chat::Chatting,
    // Every machine's version is read again at once when this is told
    // (an update's terminal ended).
    versions_again: Arc<tokio::sync::Notify>,
}

/// The clients effects go to: this machine's, and each kept machine's.
struct Clients {
    client: Option<Arc<Client>>,
    local: Option<MachineId>,
    // The other machines kept: each one's task, and its client once reached.
    machines: HashMap<MachineId, Kept>,
}

impl Clients {
    /// The client of `machine`: this machine's (by its id, or
    /// "local" while its key isn't known), a kept one's once
    /// reached; none for any other, which is refused, never sent
    /// to this machine.
    fn of(&self, machine: &MachineId) -> Option<Arc<Client>> {
        let this = match &self.local {
            Some(l) => l == machine,
            None => machine.as_str() == "local",
        };
        if this {
            return self.client.clone();
        }
        self.machines.get(machine).and_then(|k| k.client.clone())
    }
}

impl Carrier {
    /// Nothing connected yet, and this machine's daemon being connected to.
    fn new(
        options: Options,
        notify: Notify,
        connected_tx: mpsc::Sender<Result<Client, String>>,
        reached_tx: mpsc::Sender<Reached>,
    ) -> Carrier {
        let tasks = vec![tokio::spawn(connect(options.clone(), connected_tx.clone()))];
        Carrier {
            options,
            notify,
            connected_tx,
            reached_tx,
            connecting: true,
            tasks,
            panes: HashMap::new(),
            leaving: HashMap::new(),
            clients: Clients { client: None, local: None, machines: HashMap::new() },
            dialing: Arc::new(tokio::sync::Semaphore::new(DIALING)),
            answers: Arc::new(std::sync::Mutex::new(HashMap::new())),
            pairings: connect::Pairings::default(),
            invitations: share::Invitations::default(),
            hearing: history::Hearing::default(),
            chatting: chat::Chatting::default(),
            versions_again: Arc::new(tokio::sync::Notify::new()),
        }
    }

    /// The panes' tasks end, then the kept machines', the pairings', the
    /// invites' and the history tabs', then every task left is aborted.
    /// The rest goes in the order it always has: the chats end, then this
    /// machine's client is let go (closing its connection once no task
    /// holds it), and only after it the queues to the window and from it,
    /// with a client this machine's daemon connected waiting unread among
    /// them (`connected`).
    fn end(
        self,
        connected: mpsc::Receiver<Result<Client, String>>,
        reached: mpsc::Receiver<Reached>,
        effects: mpsc::Receiver<Effect>,
    ) {
        let Carrier {
            options,
            notify,
            connected_tx,
            reached_tx,
            connecting: _,
            tasks,
            panes,
            leaving,
            clients: Clients { client, local, machines },
            dialing,
            answers,
            pairings,
            invitations,
            hearing,
            chatting,
            versions_again,
        } = self;
        drop(panes);
        drop(machines);
        drop(pairings);
        drop(invitations);
        drop(hearing);
        for task in tasks {
            task.abort();
        }
        drop(versions_again);
        drop(chatting);
        drop(answers);
        drop(dialing);
        drop(reached);
        drop(reached_tx);
        drop(leaving);
        drop(local);
        drop(client);
        drop(connected);
        drop(connected_tx);
        drop(notify);
        drop(effects);
        drop(options);
    }

    /// This machine's daemon connected, or couldn't be.
    async fn connected(&mut self, result: Result<Client, String>) {
        self.connecting = false;
        let notify = self.notify.clone();
        match result {
            Ok(c) => {
                let c = Arc::new(c);
                self.clients.client = Some(c.clone());
                // Who this machine is, before anything is opened.
                let this = c.key().await.ok().map(|k| (MachineId::of(&k.fingerprint), k.name));
                self.clients.local = this.as_ref().map(|(id, _)| id.clone());
                let id = self.clients.local.clone().unwrap_or_else(|| MachineId::new("local"));
                // Notices go from tasks of their own, so this loop
                // never waits for the window.
                let answers = self.answers.clone();
                let again = self.versions_again.clone();
                self.tasks.push(tokio::spawn(async move {
                    notify.send(Notice::Connected { offers: Offers::of(&c), this }).await;
                    tokio::join!(
                        sessions_of(c.clone(), None, id.clone(), answers, notify.clone()),
                        pins(c.clone(), id.clone(), notify.clone()),
                        versions_of(Arc::downgrade(&c), id, notify.clone(), again),
                        updates::latest_release_of(c.clone(), notify.clone()),
                        updates::this_machine_s_relay(c.clone(), notify.clone()),
                        machines_of(c, notify)
                    );
                }));
            }
            Err(why) => self.tasks.push(tokio::spawn(async move { notify.send(Notice::Unavailable(why)).await })),
        }
    }

    /// A kept machine reached, with its client.
    fn reached(&mut self, machine: MachineId, c: Arc<Client>, recorded: oneshot::Sender<()>) {
        if let Some(kept) = self.clients.machines.get_mut(&machine) {
            kept.client = Some(c);
            // Only now may its task tell the window it is reached.
            let _ = recorded.send(());
        }
    }

    /// One of the model's effects, carried out.
    async fn carry_out(&mut self, effect: Effect) {
        if matches!(effect, Effect::ReadVersions) {
            self.versions_again.notify_waiters();
            return;
        }
        let Some(here) = self.clients.client.clone() else {
            self.not_connected(effect);
            return;
        };
        self.carry_out_connected(effect, &here).await;
    }

    /// An effect while this machine's daemon is connected (`here`), by its
    /// kind. Every effect is named here, so a new one can't be built until
    /// what carrying it out does is decided.
    async fn carry_out_connected(&mut self, effect: Effect, here: &Arc<Client>) {
        match effect {
            e @ (Effect::Start { .. }
            | Effect::End { .. }
            | Effect::ReadShell { .. }
            | Effect::MovePrivate { .. }
            | Effect::KeepTerminal { .. }
            | Effect::EndAndRemove { .. }
            | Effect::Remove { .. }) => self.terminal_effect(e),
            e @ (Effect::Attach { .. } | Effect::Detach { .. } | Effect::Leave { .. }) => self.attachment_effect(e),
            e @ (Effect::Input { .. }
            | Effect::Resize { .. }
            | Effect::LookingAt { .. }
            | Effect::Seen { .. }
            | Effect::Fed { .. }) => self.pane_screen_call(e).await,
            e @ (Effect::Take { .. }
            | Effect::HandBack { .. }
            | Effect::Give { .. }
            | Effect::Ask { .. }
            | Effect::CancelAsk { .. }
            | Effect::NotNow { .. }) => self.pane_driving_call(e).await,
            e @ (Effect::Redial { .. }
            | Effect::Keep { .. }
            | Effect::Forget { .. }
            | Effect::Refresh
            | Effect::UpdateMachine { .. }
            | Effect::SetSsh { .. }
            | Effect::SetRelay { .. }
            | Effect::NameMachine { .. }) => self.machines_effect(e, here),
            e @ (Effect::Connect(_)
            | Effect::Share(_)
            | Effect::History(_)
            | Effect::Chat(_)
            | Effect::Worktrees(_)) => self.dialog_effect(e, here),
            e @ (Effect::ListFolder { .. }
            | Effect::ReadFile { .. }
            | Effect::EditPins { .. }
            | Effect::GitCheck { .. }
            | Effect::Open { .. }
            | Effect::Look { .. }
            | Effect::GitRead { .. }
            | Effect::Git { .. }
            | Effect::Arrange { .. }) => self.asking_effect(e),
            // Taken before a client is needed (above).
            Effect::ReadVersions => {}
        }
    }

    /// Add a machine's card, the Share dialog, a history tab, a chat or the
    /// worktrees.
    fn dialog_effect(&mut self, effect: Effect, here: &Arc<Client>) {
        let clients = &self.clients;
        let of = |machine: &MachineId| clients.of(machine);
        let (notify, tasks) = (&self.notify, &mut self.tasks);
        match effect {
            Effect::Connect(effect) => self.pairings.run(effect, Some(here.clone()), &self.options, notify, tasks),
            Effect::Share(effect) => self.invitations.run(effect, of, notify, tasks),
            Effect::History(effect) => self.hearing.run(effect, of, notify, tasks),
            Effect::Chat(effect) => self.chatting.run(effect, chat::With { of: &of, here, notify, tasks }),
            Effect::Worktrees(effect) => worktrees::run(effect, of, notify, tasks),
            _ => unreachable!("only the effects `carry_out_connected` routes to `dialog_effect` reach it"),
        }
    }
}
