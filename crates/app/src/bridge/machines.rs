//! The machines this home dials: each kept
//! machine's task, dialed and redialed with at most a few at once, its
//! sessions, pins, round trip and version told only when its row would
//! change. Its own module as everything the thread does per machine.

use super::notice::Notice;
use super::offers::Offers;
use super::{Notify, REDIAL_FIRST};
use crate::model::machines::{MachineId, Reach};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;
use yori_client::{Client, Error, MachineState, Options, Session};

/// Another machine kept: the task that reaches it and tells what it
/// says, aborted when it is no longer kept; its client, once reached.
pub(super) struct Kept {
    pub(super) task: tokio::task::JoinHandle<()>,
    pub(super) client: Option<Arc<Client>>,
}

impl Drop for Kept {
    fn drop(&mut self) {
        self.task.abort();
        // No longer kept (forgotten; or dialed again): closed
        // now, whoever still holds it (a pane's task, a git read under way),
        // so that machine hears at once and nothing of this one is left
        // connected there; what was waiting on it is answered `Closed`.
        if let Some(client) = &self.client {
            client.close_now();
        }
    }
}

/// The machines this home dials, read at once and again whenever its
/// daemon says they changed: a machine forgotten or
/// renamed at the command line shows at once, with no focus change.
pub(super) async fn machines_of(client: Arc<Client>, notify: Notify) {
    let mut list = client.machine_list();
    while let Some(machines) = list.next().await {
        notify.send(Notice::Machines(machines)).await;
    }
}

/// Read which machines this home dials again: when the window gains focus
/// and after the app forgets one, a backstop ([`machines_of`] hears every
/// change its daemon says). Through the same list, read one at a time, so
/// an older reading never comes after a newer one.
pub(super) fn dialed(client: &Client) {
    client.read_machines_again();
}

/// Where each machine's list task takes its edits' answers, by the id the
/// model names the machine by.
pub(super) type Answers = Arc<std::sync::Mutex<HashMap<MachineId, mpsc::Sender<(u64, Result<(), String>)>>>>;

/// This machine's sessions (`machine: None`) or another's, now and at each
/// change, and each edit's answer after the list that shows it: one task
/// says them all, so the window never hears an older list after an edit's
/// answer. `id` is what edits name the machine by.
pub(super) async fn sessions_of(
    client: Arc<Client>,
    machine: Option<MachineId>,
    id: MachineId,
    answers: Answers,
    notify: Notify,
) {
    let Ok(mut list) = client.sessions().await else { return };
    let (tx, mut arranged) = mpsc::channel(64);
    answers.lock().unwrap().insert(id.clone(), tx);
    let say = |sessions: Vec<Session>| match &machine {
        None => Notice::Sessions(sessions),
        Some(m) => Notice::MachineSessions { machine: m.clone(), sessions },
    };
    notify.send(say(list.now())).await;
    loop {
        // Each arm is cancel-safe: a watch's `changed` and a channel's `recv`.
        tokio::select! {
            sessions = list.next() => match sessions {
                Some(sessions) => notify.send(say(sessions)).await,
                None => break,
            },
            Some((op, result)) = arranged.recv() => {
                // The client returns once its list has the edit: that list first.
                notify.send(say(list.now())).await;
                notify.send(Notice::Arranged { op, result }).await;
            }
        }
    }
    answers.lock().unwrap().remove(&id);
}

/// Machine `id`'s pins, now and at each change.
pub(super) async fn pins(client: Arc<Client>, id: MachineId, notify: Notify) {
    let mut list = client.pins();
    let mut last = list.now();
    notify.send(Notice::Pins { machine: id.clone(), pins: last.clone() }).await;
    while let Some(pins) = list.next().await {
        if pins != last {
            last = pins.clone();
            notify.send(Notice::Pins { machine: id.clone(), pins }).await;
        }
    }
}

/// Turn `machine`'s relay `on` (or off) through `client`, its own client,
/// which asks this home first and then the machine: how it went is told back.
pub(super) fn set_relay(
    client: Option<Arc<Client>>,
    machine: MachineId,
    on: bool,
    notify: &Notify,
) -> tokio::task::JoinHandle<()> {
    let notify = notify.clone();
    tokio::spawn(async move {
        let result = match client {
            Some(c) => c.set_relay(on).await.map_err(|e| e.to_string()),
            None => Err("that machine isn't connected".to_string()),
        };
        notify.send(Notice::RelaySet { machine, on, result }).await;
    })
}

/// Keep `reach`'s round trip, if it is online, as the latest (`live_rtt`).
fn keep_rtt(rtt: &std::sync::atomic::AtomicU64, reach: &Reach) {
    if let Reach::Online { rtt: now, .. } = reach {
        rtt.store(u64::try_from(now.as_micros()).unwrap_or(u64::MAX), std::sync::atomic::Ordering::Relaxed);
    }
}

/// How the sidebar says `state`.
pub fn reach_of(state: &MachineState) -> Reach {
    match state {
        MachineState::Local => Reach::Local,
        MachineState::Connecting => Reach::Connecting,
        MachineState::Online { rtt, path } => Reach::Online { rtt: *rtt, path: path.clone() },
        MachineState::NotAnswering => Reach::NotAnswering,
        MachineState::Offline { why, silent, last_seen } => {
            Reach::Offline { why: why.clone(), silent: *silent, last_seen: *last_seen }
        }
        MachineState::NotTrusted { why } => Reach::NotTrusted { why: why.clone() },
    }
}

/// Whether `b`, after `a` (the last told), needn't be told: the same path
/// (a change of path is always told) with a round trip
/// that moved by less than a tenth or less than 2 ms (so its row's number
/// is redrawn only on a real change; the latest is kept for a frame drawn
/// anyway, `live_rtt`);
/// and a machine offline being dialed again (each try takes up to 10 s)
/// stays "offline" until it is reached, rather than flicking to
/// "connecting…" with each try. Another reason it is offline is told (its
/// tooltip says it), which draws nothing by itself.
fn same_shown(a: &Reach, b: &Reach) -> bool {
    match (a, b) {
        (Reach::Offline { .. }, Reach::Connecting) => true,
        (Reach::Online { rtt: x, path: p }, Reach::Online { rtt: y, path: q }) => p == q && !real_change(*x, *y),
        _ => a == b,
    }
}

/// A round trip moving from `was` to `now` by at least a tenth and at
/// least 2 ms.
fn real_change(was: std::time::Duration, now: std::time::Duration) -> bool {
    let moved = was.abs_diff(now);
    moved >= std::time::Duration::from_millis(2) && moved * 10 >= was
}

#[cfg(test)]
#[test]
fn a_machine_is_told_only_when_what_its_row_says_really_changes() {
    let ms = |m| Reach::online(std::time::Duration::from_micros(m));
    assert!(same_shown(&ms(1_000), &ms(2_000)), "1 ms to 2 ms: less than 2 ms");
    assert!(same_shown(&ms(1_400), &ms(3_300)), "under 2 ms of a move");
    assert!(!same_shown(&ms(1_000), &ms(3_000)), "2 ms, and far more than a tenth");
    assert!(same_shown(&ms(100_000), &ms(105_000)), "5 ms of 100: less than a tenth");
    assert!(!same_shown(&ms(100_000), &ms(111_000)));
    assert!(same_shown(&ms(300), &ms(700)));
    let relayed = Reach::Online {
        rtt: std::time::Duration::from_micros(300),
        path: yori_client::Path::Relayed { relay: "relay.example.org".into() },
    };
    assert!(!same_shown(&ms(300), &relayed), "another path, the same round trip");
    let offline = Reach::Offline { why: "a".into(), silent: false, last_seen: None };
    assert!(same_shown(&offline, &Reach::Connecting), "dialed again: still offline");
    assert!(
        !same_shown(&offline, &Reach::Offline { why: "b".into(), silent: false, last_seen: None }),
        "its tooltip's reason"
    );
    assert!(!same_shown(&ms(300), &Reach::Connecting), "its connection ended: connecting");
    assert!(!same_shown(&offline, &ms(300)));
}

/// A kept machine's client, once reached, for the loop to record; the
/// loop says when it has, and only then does the machine's task tell the
/// window anything of it, so an effect the window sends after hearing it
/// is reached always finds its client (a Leave right after it connected
/// was refused "that machine isn't connected now": S-972's flake).
pub(super) type Reached = (MachineId, Arc<Client>, tokio::sync::oneshot::Sender<()>);

/// Keep machine `machine`: dial it, with at most
/// [`DIALING`] machines being dialed at once (`options.dialing`, which
/// its client's own redials wait for too), and again with a growing wait
/// while it can't be reached; once reached, tell its state, its sessions
/// and its pins until this task is aborted. A machine that refuses this
/// home's key isn't dialed again.
pub(super) async fn remote(
    options: Options,
    machine: MachineId,
    reached: mpsc::Sender<Reached>,
    answers: Answers,
    notify: Notify,
    versions_again: Arc<tokio::sync::Notify>,
) {
    let say = |reach: Reach| Notice::Reach { machine: machine.clone(), reach };
    notify.send(say(Reach::Connecting)).await;
    let mut wait = std::time::Duration::ZERO;
    let client = loop {
        tokio::time::sleep(wait).await;
        let dialed = Client::connect_to_with(options.clone(), machine.as_str()).await;
        match dialed {
            Ok(c) => break Arc::new(c),
            Err(Error::NotTrusted(why)) => {
                notify.send(say(Reach::NotTrusted { why })).await;
                return;
            }
            Err(e) => {
                // Never reached in this run (its client says when it last
                // was, once it has been).
                let silent = matches!(e, Error::NoAnswer(_));
                notify.send(say(Reach::Offline { why: e.to_string(), silent, last_seen: None })).await;
            }
        }
        wait = if wait.is_zero() { REDIAL_FIRST } else { (wait * 2).min(yori_proto::timers::get().redial_most) };
    };
    let (recorded_tx, recorded) = tokio::sync::oneshot::channel();
    if reached.send((machine.clone(), client.clone(), recorded_tx)).await.is_err() {
        return;
    }
    // The loop records the client before the window hears of it; dropped
    // unanswered, the machine is no longer kept.
    if recorded.await.is_err() {
        return;
    }
    // Its round trip as of now, then each one its client hears: only a
    // change comes from `next`, so one heard before this looked (the first
    // its client says, once dialed) is kept from here, else the window
    // would draw 0 until the round trip moves by a tenth, which a steady
    // one never does (and a far machine wouldn't predict: S-051's flake).
    let mut states = client.state();
    let mut told = reach_of(&states.now());
    let rtt = Arc::new(std::sync::atomic::AtomicU64::new(0));
    keep_rtt(&rtt, &told);
    let offers = Offers::of(&client);
    notify.send(Notice::MachineConnected { machine: machine.clone(), offers, rtt: rtt.clone() }).await;
    let states = async {
        notify.send(say(told.clone())).await;
        while let Some(state) = states.next().await {
            let reach = reach_of(&state);
            keep_rtt(&rtt, &reach);
            if !same_shown(&told, &reach) {
                told = reach.clone();
                notify.send(say(reach)).await;
            }
        }
    };
    tokio::join!(
        states,
        sessions_of(client.clone(), Some(machine.clone()), machine.clone(), answers, notify.clone()),
        pins(client.clone(), machine.clone(), notify.clone()),
        versions_of(Arc::downgrade(&client), machine.clone(), notify.clone(), versions_again),
    );
}

/// How often each machine's version is read again: a
/// machine updated elsewhere shows its new version within this.
const VERSION_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

/// The longest a version is waited for.
const VERSION_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Say `machine`'s version when it is first read and each time it
/// changes, reading it every [`VERSION_EVERY`] and when `again` is told,
/// until its client is gone. A daemon that won't say (not an Owner of it
/// here) is asked no more.
pub(super) async fn versions_of(
    client: std::sync::Weak<Client>,
    machine: MachineId,
    notify: Notify,
    again: Arc<tokio::sync::Notify>,
) {
    let mut told: Option<String> = None;
    loop {
        let Some(c) = client.upgrade() else { return };
        match tokio::time::timeout(VERSION_WAIT, c.version()).await {
            Ok(Ok(version)) if told.as_ref() != Some(&version) => {
                told = Some(version.clone());
                notify.send(Notice::Version { machine: machine.clone(), version }).await;
            }
            Ok(Err(Error::Refused(_) | Error::NotAnswered(_))) => return,
            _ => {}
        }
        drop(c);
        tokio::select! {
            () = tokio::time::sleep(VERSION_EVERY) => {}
            () = again.notified() => {}
        }
    }
}
