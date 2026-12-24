//! A pairing: with a machine nearby or anywhere, or this machine's own
//! window, from waiting to its code and how it ended.

use super::{Connect, ConnectEffect, NearbyMachine, Page};
use crate::language::messages::{connect, machines};
use crate::language::{Message, Said, Theirs};
use yori_client::{Fingerprint, peer_text};

/// Which pairing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairKind {
    /// This machine dials one found nearby.
    With {
        /// Its name, as listed.
        name: String,
        /// The fingerprint it announced.
        fingerprint: Fingerprint,
    },
    /// This machine's own pairing window: a device dials in.
    Window,
    /// This machine dials one anywhere by its `y1:` address: through `relay`,
    /// as the address reads.
    Anywhere {
        /// Its relay, as a person reads it.
        relay: String,
    },
}

impl PairKind {
    /// Its name in `state`.
    pub fn id(&self) -> &'static str {
        match self {
            PairKind::With { .. } => "dial",
            PairKind::Window => "window",
            PairKind::Anywhere { .. } => "anywhere",
        }
    }
}

/// How far a pairing has got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    /// Dialing it, or waiting for a device to dial in.
    Waiting,
    /// A code to compare.
    Code {
        /// The other device, as it named itself (shown safely): who this
        /// machine's window is pairing with.
        peer: String,
        /// Its device key's fingerprint, as the transport proved it.
        fingerprint: Fingerprint,
        /// As both screens show it (`482 · 913`).
        code: String,
        /// What pairing lets in, in one line.
        lets_in: Said,
        /// The person's answer here, once given.
        answered: Option<bool>,
        /// The other side's person said yes.
        peer_said_yes: bool,
    },
    /// Paired with the machine called this here.
    Paired(String),
    /// Ended unpaired, and why.
    Failed(Said),
    /// A pairing anywhere the person here said "They don't" to: nothing
    /// can be paired after a no. The other machine, as it named itself.
    Mismatch(String),
}

/// A pairing under way, or just ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pairing {
    /// Which of this card's pairings it is: what the bridge's answers name.
    pub id: u64,
    /// Which pairing.
    pub kind: PairKind,
    /// How far it has got.
    pub stage: Stage,
    /// A window's other news (one turned away), shown under it.
    pub note: Option<Said>,
}

impl Pairing {
    /// Whether it is over (paired or failed).
    pub fn is_over(&self) -> bool {
        matches!(self.stage, Stage::Paired(_) | Stage::Failed(_) | Stage::Mismatch(_))
    }

    /// The other device, once known: the machine picked nearby, as listed;
    /// in this machine's own window, the device that dialed in, as it
    /// named itself, from its code on. Never this machine.
    pub fn with(&self) -> Option<&str> {
        match (&self.kind, &self.stage) {
            (PairKind::With { name, .. }, _) => Some(name),
            (PairKind::Window | PairKind::Anywhere { .. }, Stage::Code { peer, .. } | Stage::Mismatch(peer)) => {
                Some(peer)
            }
            (PairKind::Anywhere { .. }, Stage::Paired(name)) => Some(name),
            (PairKind::Window | PairKind::Anywhere { .. }, _) => None,
        }
    }

    /// Its first line, with `this` this machine's name: the window's
    /// "Waiting for a device… This machine shows as laptop.", the code's
    /// question, or how it ended.
    pub fn head(&self, this: &str) -> Message {
        let name = |name: &str| Theirs::name(name);
        match (&self.stage, self.with()) {
            (Stage::Waiting, Some(with)) => machines::asking(name(with)),
            (Stage::Waiting, None) => connect::shows_as(name(this)),
            (Stage::Code { answered: Some(true), peer, .. }, with) => {
                connect::waiting_for_yes(name(with.unwrap_or(peer)))
            }
            (Stage::Code { .. }, _) => connect::same_code(),
            (Stage::Paired(with), _) => connect::paired_said(name(with)),
            (Stage::Failed(why), _) => connect::nothing_added(why.clone()),
            (Stage::Mismatch(_), _) => connect::codes_differ(),
        }
    }
}

impl Connect {
    /// Whether a pairing is under way (not ended).
    pub(super) fn busy(&self) -> Option<Said> {
        let p = self.pairing.as_ref().filter(|p| !p.is_over())?;
        Some(match &p.kind {
            PairKind::With { name, .. } => connect::busy(Theirs::name(name)).into(),
            PairKind::Window => connect::busy_window().into(),
            PairKind::Anywhere { .. } => connect::busy_unnamed().into(),
        })
    }

    /// "Add" on the machine nearby that `who` names: its name, or a
    /// fingerprint prefix of at least 8 hex digits. One pairing at a time.
    ///
    /// With the card closed nothing is watched, so nothing is known: the
    /// daemon is asked once (one look), and `who` is paired with if that
    /// look lists it ([`ConnectNotice::Nearby`](super::ConnectNotice::Nearby)); if not, the footer says so.
    pub fn pair(&mut self, who: &str) -> Result<Vec<ConnectEffect>, Said> {
        if let Some(why) = self.busy() {
            return Err(why);
        }
        if !self.open {
            if self.nearby.looking {
                return Err(connect::still_looking().into());
            }
            self.nearby.looking = true;
            self.nearby.pair = Some(who.to_string());
            return Ok(vec![ConnectEffect::LookNearby]);
        }
        self.pair_listed(who)
    }

    /// Pair with the machine `who` names among those listed.
    pub(super) fn pair_listed(&mut self, who: &str) -> Result<Vec<ConnectEffect>, Said> {
        let found = self.nearby.machines();
        if found.is_empty() {
            return Err(self.nearby.none_listed_why().into());
        }
        let m = picked_nearby(found, who)?;
        let Some(address) = m.addresses.first().cloned() else {
            return Err(connect::no_address(Theirs::name(&m.name)).into());
        };
        let id = self.fresh();
        self.pairing = Some(Pairing {
            id,
            kind: PairKind::With { name: m.name.clone(), fingerprint: m.fingerprint },
            stage: Stage::Waiting,
            note: None,
        });
        Ok(vec![ConnectEffect::Pair { id, address, fingerprint: Some(m.fingerprint) }])
    }

    /// "Let another device add this one": open this machine's window.
    pub fn open_window(&mut self) -> Result<Vec<ConnectEffect>, Said> {
        if let Some(why) = self.busy() {
            return Err(why);
        }
        let id = self.fresh();
        self.page = Page::List;
        self.pairing = Some(Pairing { id, kind: PairKind::Window, stage: Stage::Waiting, note: None });
        Ok(vec![ConnectEffect::OpenWindow { id }])
    }

    /// The person's answer: "They match" (`yes`) or "They don't"; before
    /// any code, a no stops the pairing ("Cancel", "Stop"), and after one
    /// ended it puts the list back ("Close").
    pub fn answer(&mut self, yes: bool) -> Result<Vec<ConnectEffect>, Said> {
        let Some(p) = self.pairing.as_mut() else { return Err(connect::no_pairing().into()) };
        match &mut p.stage {
            Stage::Code { answered: answered @ None, .. } => {
                *answered = Some(yes);
                let id = p.id;
                if !yes {
                    p.said_no();
                }
                Ok(vec![ConnectEffect::Answer { id, yes }])
            }
            Stage::Code { .. } => Err(connect::answered_already().into()),
            Stage::Waiting if !yes => {
                let id = p.id;
                self.pairing = None;
                Ok(vec![ConnectEffect::Stop { id }])
            }
            Stage::Waiting => Err(connect::no_code_yet().into()),
            Stage::Paired(_) | Stage::Failed(_) | Stage::Mismatch(_) if !yes => {
                self.pairing = None;
                Ok(Vec::new())
            }
            Stage::Paired(_) | Stage::Failed(_) | Stage::Mismatch(_) => Err(connect::pairing_over().into()),
        }
    }

    /// What pairing lets in, in one line: who will be able
    /// to run anything where; only the half that applies when one-way.
    pub(super) fn lets_in(kind: &PairKind, peer: &yori_client::PairPeer, both: bool) -> Said {
        let name = peer_text(&peer.name);
        let name = if name.trim().is_empty() { peer.fingerprint.short() } else { name };
        let name = Theirs::name(name);
        let user = || match peer.user.as_str() {
            "" => Said::from(connect::its_user()),
            user => Theirs::name(peer_text(user)).into(),
        };
        let lets_in = match (kind, both) {
            (_, true) => connect::lets_in_both(name),
            (PairKind::Window, false) => connect::lets_in_here(name),
            (PairKind::Anywhere { .. }, false) => connect::lets_in_as_owner(name, user()),
            (PairKind::With { .. }, false) => connect::lets_in_there(name, user()),
        };
        lets_in.into()
    }
}

/// The one machine of `found` that `who` names: by its name, else by
/// the start of its fingerprint (8 to 16 digits, spaces left out).
fn picked_nearby(found: &[NearbyMachine], who: &str) -> Result<NearbyMachine, Said> {
    let digits: String = who.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_lowercase();
    let by_print = |m: &&NearbyMachine| {
        (8..=16).contains(&digits.len()) && m.fingerprint.to_string().replace(' ', "").starts_with(&digits)
    };
    let named: Vec<&NearbyMachine> = found.iter().filter(|m| m.name == who).collect();
    let picked: Vec<&NearbyMachine> = if named.is_empty() { found.iter().filter(by_print).collect() } else { named };
    match picked.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(connect::none_called(Theirs::typed(who)).into()),
        _ => Err(connect::nearby_called(Theirs::typed(who)).into()),
    }
}
