//! The machines nearby, as the daemon tells them or a look finds them.

use super::{Connect, ConnectEffect, ConnectNotice, Heard, MAX_NEARBY, MAX_NEARBY_KEPT};
use crate::language::messages::connect;
use crate::language::{Message, Said, Theirs};
use yori_client::{Fingerprint, peer_text};

/// A machine announcing itself nearby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearbyMachine {
    /// What it calls itself, made safe to show.
    pub name: String,
    /// Its device key's fingerprint, as it announced it: pairing refuses any other.
    pub fingerprint: Fingerprint,
    /// Where to dial it (`ip:port`), as announced.
    pub addresses: Vec<String>,
}

/// What's known of the machines nearby: those the daemon has told
/// of and not said gone, while it watches; with the card closed, what the
/// one look asked for found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Nearby {
    /// What was found (maybe none), or why looking failed: as the daemon
    /// tells it, or the one look's answer.
    pub found: Option<Result<Vec<NearbyMachine>, NotLooking>>,
    /// The daemon is looking ("looking…"): for as long as it watches, or
    /// while a look is under way.
    pub looking: bool,
    /// The daemon watches and tells each machine as it finds it: nothing is
    /// asked again. False while the connection to it is away (nobody looks
    /// then).
    pub told: bool,
    /// `connect.pair` with the card closed: the machine to pair with if
    /// the one look it asked for lists it.
    pub pair: Option<String>,
}

/// Why nothing looks nearby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotLooking {
    /// In words.
    pub why: Said,
    /// This machine's settings turn looking off.
    pub lan_off: bool,
}

impl NotLooking {
    /// The daemon's refusal, in its words: it names the setting that turned
    /// looking off, which is all it says of it.
    pub fn told(why: String) -> NotLooking {
        NotLooking { lan_off: why.contains("lan = false"), why: Said::AsSent(why) }
    }
}

impl From<Said> for NotLooking {
    fn from(why: Said) -> NotLooking {
        NotLooking { why, lan_off: false }
    }
}

impl Nearby {
    /// The machines listed: the first [`MAX_NEARBY`] found (none before
    /// anything was, or when looking failed).
    pub fn machines(&self) -> &[NearbyMachine] {
        match &self.found {
            Some(Ok(list)) => &list[..list.len().min(MAX_NEARBY)],
            _ => &[],
        }
    }

    /// Why the last look failed, if it did.
    pub fn why(&self) -> Option<&Said> {
        match &self.found {
            Some(Err(not)) => Some(&not.why),
            _ => None,
        }
    }

    /// Why none is listed to pair with: still looking, none waiting
    /// while the daemon tells, or none found by the last look.
    pub(super) fn none_listed_why(&self) -> Message {
        if self.looking && self.found.is_none() {
            connect::still_looking()
        } else if self.told {
            connect::none_waiting()
        } else {
            connect::none_listed()
        }
    }

    /// This machine doesn't look on the network: its daemon's `lan` is off.
    /// Told by the daemon's refusal, in its config words.
    pub fn lan_off(&self) -> bool {
        matches!(&self.found, Some(Err(not)) if not.lan_off)
    }
}
impl Connect {
    /// "Look again" (`connect.look-again`), where looking failed: the
    /// daemon is asked to watch again; with the card closed (nothing
    /// watches then) it is looked at once.
    pub fn look_again(&mut self) -> Result<Vec<ConnectEffect>, Said> {
        if self.nearby.looking {
            return Err(connect::still_looking().into());
        }
        self.nearby.looking = true;
        Ok(vec![if self.open { ConnectEffect::WatchNearby } else { ConnectEffect::LookNearby }])
    }
}
impl Connect {
    /// What the daemon tells while it watches, for a card that is
    /// open: one closed has ended its watch, and what was told on
    /// the way is nothing it shows.
    pub(super) fn heard_watch(&mut self, notice: ConnectNotice) {
        match notice {
            ConnectNotice::NearbyWatching => self.watching(),
            ConnectNotice::NearbyFound(m) => self.found_nearby(m),
            ConnectNotice::NearbyGone(fingerprint) => self.gone_nearby(&fingerprint),
            ConnectNotice::NearbyEnded(why) => self.watch_ended(why),
            ConnectNotice::NearbyAway => self.watch_ended(Said::from(connect::daemon_away()).into()),
            // `heard` sends only a watch's notices here.
            other => unreachable!("not a watch's notice: {other:?}"),
        }
    }

    /// The daemon watches now: none is known yet.
    fn watching(&mut self) {
        if self.open {
            self.nearby.told = true;
            self.nearby.looking = true;
            self.nearby.found = Some(Ok(Vec::new()));
        }
    }

    /// A machine the daemon found, or whose announcement changed.
    fn found_nearby(&mut self, m: yori_client::Nearby) {
        if self.open
            && self.nearby.told
            && let Some(Ok(list)) = &mut self.nearby.found
        {
            found_in(list, m);
        }
    }

    /// A machine that announces no longer.
    fn gone_nearby(&mut self, fingerprint: &Fingerprint) {
        if self.nearby.told
            && let Some(Ok(list)) = &mut self.nearby.found
        {
            list.retain(|m| m.fingerprint != *fingerprint);
        }
    }

    /// The watch ended, or the daemon went away while it watched: nobody
    /// looks, and why is said.
    fn watch_ended(&mut self, why: NotLooking) {
        if self.open {
            self.nearby.told = false;
            self.nearby.looking = false;
            self.nearby.found = Some(Err(why));
        }
    }

    /// What the one look made with the card closed found, or why it
    /// failed: listed, and the pairing `connect.pair` asked for carried
    /// on. An open card lists what its daemon tells, never a look's.
    pub(super) fn looked(&mut self, found: Result<Vec<yori_client::Nearby>, NotLooking>, out: &mut Heard) {
        if self.open {
            return;
        }
        self.nearby.looking = false;
        self.nearby.found = Some(found.map(listed_nearby));
        if let Some(who) = self.nearby.pair.take() {
            self.pair_after_look(&who, out);
        }
    }

    /// The one look `connect.pair` asked for with the card
    /// closed: paired with if listed, else said.
    fn pair_after_look(&mut self, who: &str, out: &mut Heard) {
        let listed = match self.nearby.why() {
            Some(why) => Err(connect::cant_look(why.clone()).into()),
            None => match self.busy() {
                Some(why) => Err(why),
                None => self.pair_listed(who),
            },
        };
        match listed {
            Ok(effects) => out.effects.extend(effects),
            Err(why) => self.said = Some(connect::not_adding(Theirs::name(peer_text(who)), why).into()),
        }
    }
}

/// `m` in the list the daemon tells: listed again where it was, taken off
/// once it announces no address, and added while there is room.
fn found_in(list: &mut Vec<NearbyMachine>, m: yori_client::Nearby) {
    let at = list.iter().position(|known| known.fingerprint == m.fingerprint);
    let listed = (!m.addresses.is_empty()).then(|| NearbyMachine {
        name: peer_text(&m.name),
        fingerprint: m.fingerprint,
        addresses: m.addresses,
    });
    match (at, listed) {
        (Some(at), Some(m)) => list[at] = m,
        (Some(at), None) => drop(list.remove(at)),
        (None, Some(m)) if list.len() < MAX_NEARBY_KEPT => list.push(m),
        (None, _) => {}
    }
}

/// What a look found, as the card lists it: those with an address, at
/// most [`MAX_NEARBY`].
fn listed_nearby(found: Vec<yori_client::Nearby>) -> Vec<NearbyMachine> {
    found
        .into_iter()
        .filter(|m| !m.addresses.is_empty())
        .take(MAX_NEARBY)
        .map(|m| NearbyMachine { name: peer_text(&m.name), fingerprint: m.fingerprint, addresses: m.addresses })
        .collect()
}
