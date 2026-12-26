//! What the card does with what the client crate said.

use super::super::layout::PaneId;
use super::{Added, Connect, ConnectEffect, ConnectNotice, FieldId, Page, PairKind, Pairing, RunEvent, RunStep, Stage};
use crate::language::messages::connect;
use crate::language::{Said, Theirs};
use yori_client::{Code, Machine, PairPeer, PairingEvent, peer_text};

/// What the card wants done after it heard something.
#[derive(Debug, Default, PartialEq)]
pub struct Heard {
    /// Read the machines this home dials again (one was recorded).
    pub refresh: bool,
    /// What to ask next.
    pub effects: Vec<ConnectEffect>,
    /// Close this pane: an SSH run's, once it succeeded.
    pub close: Option<PaneId>,
    /// Open the card again (a run moved on after "Answer in a terminal").
    pub reopen: bool,
}
impl Connect {
    /// What the client crate said, and what to do about it.
    pub fn heard(&mut self, notice: ConnectNotice) -> Heard {
        let mut out = Heard::default();
        match notice {
            ConnectNotice::Nearby(found) => self.looked(found, &mut out),
            ConnectNotice::Prepared { hosts, yori, device_key } => {
                self.hosts = hosts;
                self.yori = yori;
                if device_key.is_some() {
                    self.device_key = device_key;
                }
            }
            ConnectNotice::Pairing { id, event } => self.heard_pairing(id, event, &mut out),
            ConnectNotice::WindowOpened { id, anywhere, ends } => self.window_opened(id, anywhere, ends),
            ConnectNotice::PairingEnded { id, why } => self.pairing_ended(id, why),
            ConnectNotice::Added(result) => self.heard_added(result, &mut out),
            ConnectNotice::Run { run, events, last } => self.heard_run(run, events, last, &mut out),
            notice @ (ConnectNotice::NearbyWatching
            | ConnectNotice::NearbyFound(_)
            | ConnectNotice::NearbyGone(_)
            | ConnectNotice::NearbyEnded(_)
            | ConnectNotice::NearbyAway) => self.heard_watch(notice),
        }
        out
    }

    /// A pairing's news, for the pairing it names.
    fn heard_pairing(&mut self, id: u64, event: PairingEvent, out: &mut Heard) {
        let Some(p) = self.pairing.as_mut().filter(|p| p.id == id) else { return };
        match event {
            PairingEvent::Code { peer, both, code } => code_heard(p, peer, both, &code),
            PairingEvent::PeerConfirmed => peer_confirmed(p),
            PairingEvent::Paired { name, .. } if matches!(p.kind, PairKind::Anywhere { .. }) => {
                p.stage = Stage::Paired(peer_text(&name));
                out.refresh = true;
            }
            PairingEvent::Paired { name, .. } => self.paired(&name, out),
            PairingEvent::Refused(why) => refused(p, Said::AsSent(peer_text(&why))),
            PairingEvent::Closed(why) => closed(p, &why),
            PairingEvent::Notice(why) => p.note = Some(Said::AsSent(peer_text(&why))),
        }
    }

    /// Paired: the card closes itself, the machine in the
    /// sidebar saying it.
    fn paired(&mut self, name: &str, out: &mut Heard) {
        let name = peer_text(name);
        self.said = Some(connect::paired_said(Theirs::name(name)).into());
        self.pairing = None;
        out.effects.extend(self.close());
        out.refresh = true;
    }

    /// A pairing that couldn't start, or ended with nothing more said.
    fn pairing_ended(&mut self, id: u64, why: Said) {
        if let Some(p) = self.pairing.as_mut().filter(|p| p.id == id && !p.is_over()) {
            p.stage = Stage::Failed(why);
        }
    }

    /// A pasted key added (the advanced page's fields are emptied and the
    /// machines read again), or why not.
    fn heard_added(&mut self, result: Result<Machine, Said>, out: &mut Heard) {
        let done = result.is_ok();
        self.added = Some(match result {
            Ok(m) => Added::Done(
                connect::key_added(
                    Theirs::name(peer_text(&m.name)),
                    Theirs::id(m.fingerprint.short()),
                    Theirs::address(peer_text(&m.addresses.join(", "))),
                )
                .into(),
            ),
            Err(why) => Added::Failed(why),
        });
        if done {
            for f in FieldId::of(Page::Advanced) {
                self.fields.remove(f);
            }
        }
        out.refresh = done;
    }

    /// A run's events, for the run they name: `last`, nothing more comes.
    fn heard_run(&mut self, run: u64, events: Vec<RunEvent>, last: bool, out: &mut Heard) {
        let Some(r) = self.run.as_mut().filter(|r| r.id == run) else { return };
        let before = r.at;
        for event in events {
            r.heard(event);
        }
        if last {
            r.following = false;
            r.settle();
        }
        // Moved on past ssh's questions: the card comes back.
        if r.returning && (r.end.is_some() || (r.at > before && r.at > RunStep::Reach)) {
            r.returning = false;
            out.reopen = !self.open;
        }
        self.ended(out);
    }
}

/// The code to compare, shown: unless a machine picked nearby isn't the
/// one that answered (its daemon refuses another at TLS too).
fn code_heard(p: &mut Pairing, peer: PairPeer, both: bool, code: &Code) {
    if let PairKind::With { name, fingerprint } = &p.kind
        && *fingerprint != peer.fingerprint
    {
        p.stage = Stage::Failed(
            connect::answered_by_another(
                Theirs::id(peer.fingerprint.short()),
                Theirs::name(name),
                Theirs::id(fingerprint.short()),
            )
            .into(),
        );
        return;
    }
    let lets_in = Connect::lets_in(&p.kind, &peer, both);
    // A device with no name is named by its fingerprint's ends.
    let name = peer_text(&peer.name);
    let name = if name.trim().is_empty() { peer.fingerprint.short() } else { name };
    p.stage = Stage::Code {
        peer: name,
        fingerprint: peer.fingerprint,
        code: code.shown(),
        lets_in,
        answered: None,
        peer_said_yes: false,
    };
    p.note = None;
}

/// The other machine said yes to the code shown.
fn peer_confirmed(p: &mut Pairing) {
    if let Stage::Code { peer_said_yes, .. } = &mut p.stage {
        *peer_said_yes = true;
    }
}

/// The other machine refused: a window stays open for the next device;
/// any other pairing not over fails.
fn refused(p: &mut Pairing, why: Said) {
    match p.kind {
        PairKind::Window => {
            p.stage = Stage::Waiting;
            p.note = Some(why);
        }
        _ if p.is_over() => {}
        PairKind::With { .. } | PairKind::Anywhere { .. } => p.stage = Stage::Failed(why),
    }
}

/// The pairing's connection closed: a pairing not over fails.
fn closed(p: &mut Pairing, why: &str) {
    if !p.is_over() {
        p.stage = Stage::Failed(Said::AsSent(peer_text(why)));
    }
}
