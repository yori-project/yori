//! The machines nearby, as the daemon tells them or a look finds them.

use super::{Connect, ConnectEffect, ConnectNotice, DAEMON_AWAY, Heard, LOOK_EVERY, MAX_NEARBY, MAX_NEARBY_KEPT};
use std::time::Duration;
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
/// of and not said gone, while it watches; for a daemon that is asked
/// instead, the last look's answer, kept while the next look runs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Nearby {
    /// What was found (maybe none), or why looking failed: as the daemon
    /// tells it, or the last look's answer.
    pub found: Option<Result<Vec<NearbyMachine>, String>>,
    /// The daemon is looking ("looking…"): for as long as it watches, or
    /// while a look is under way.
    pub looking: bool,
    /// The next look is due ([`LOOK_EVERY`] after the last): only for a
    /// daemon that is asked.
    pub due: bool,
    /// The daemon watches and tells each machine as it finds it: nothing is
    /// asked again. False while the connection to it is away (nobody looks
    /// then).
    pub told: bool,
    /// The daemon doesn't tell them (it is older): it is asked instead.
    pub asked: bool,
    /// `connect.pair` with the card closed: the machine to pair with if
    /// the one look it asked for lists it.
    pub pair: Option<String>,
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
    pub fn why(&self) -> Option<&str> {
        match &self.found {
            Some(Err(why)) => Some(why),
            _ => None,
        }
    }

    /// Why none is listed to pair with: still looking, none waiting
    /// while the daemon tells, or none found by the last look.
    pub(super) fn none_listed_why(&self) -> &'static str {
        if self.looking && self.found.is_none() {
            "still looking for machines nearby"
        } else if self.told {
            "no machine is waiting nearby"
        } else {
            "no machine nearby is listed: look again"
        }
    }

    /// This machine doesn't look on the network: its daemon's `lan` is off.
    /// Told by the daemon's refusal, in its config words.
    pub fn lan_off(&self) -> bool {
        self.why().is_some_and(|why| why.contains("lan = false"))
    }
}
impl Connect {
    /// "Look again" (`connect.look-again`), where looking failed: the
    /// daemon is asked to watch again; one that doesn't tell them (and
    /// any, with the card closed: nothing watches then) is looked at
    /// now, not in [`LOOK_EVERY`].
    pub fn look_again(&mut self) -> Result<Vec<ConnectEffect>, String> {
        if self.nearby.looking {
            return Err("still looking for machines nearby".into());
        }
        self.nearby.looking = true;
        self.nearby.due = false;
        Ok(vec![if self.open && !self.nearby.asked {
            ConnectEffect::WatchNearby
        } else {
            ConnectEffect::LookNearby { after: Duration::ZERO }
        }])
    }
}
impl Connect {
    /// What the daemon tells while it watches, for a card that is
    /// open: one closed has ended its watch, and what was told on
    /// the way is nothing it shows.
    pub(super) fn heard_watch(&mut self, notice: ConnectNotice, out: &mut Heard) {
        match notice {
            ConnectNotice::NearbyWatching => self.watching(),
            ConnectNotice::NearbyFound(m) => self.found_nearby(m),
            ConnectNotice::NearbyGone(fingerprint) => self.gone_nearby(&fingerprint),
            ConnectNotice::NearbyEnded(why) => self.watch_ended(why),
            ConnectNotice::NearbyNotTold => self.not_told(out),
            ConnectNotice::NearbyTells => self.tells(out),
            ConnectNotice::NearbyAway => self.watch_ended(DAEMON_AWAY.into()),
            // `heard` sends only a watch's notices here.
            other => unreachable!("not a watch's notice: {other:?}"),
        }
    }

    /// The daemon watches now: none is known yet.
    fn watching(&mut self) {
        if self.open {
            self.nearby.told = true;
            self.nearby.asked = false;
            self.nearby.looking = true;
            self.nearby.due = false;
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
    fn watch_ended(&mut self, why: String) {
        if self.open && !self.nearby.asked {
            self.nearby.told = false;
            self.nearby.looking = false;
            self.nearby.due = false;
            self.nearby.found = Some(Err(why));
        }
    }

    /// The daemon doesn't tell: it is looked at now, and asked from then on.
    fn not_told(&mut self, out: &mut Heard) {
        if self.open && !self.nearby.asked {
            self.nearby.asked = true;
            self.nearby.told = false;
            self.nearby.looking = true;
            self.nearby.due = false;
            out.effects.push(ConnectEffect::LookNearby { after: Duration::ZERO });
        }
    }

    /// Looked at until now, and it tells: watched instead (the
    /// watch replaces the look that said so). With the card
    /// closed it is one look the person asked for, and goes on.
    fn tells(&mut self, out: &mut Heard) {
        if self.open && self.nearby.asked {
            self.nearby.asked = false;
            self.nearby.looking = true;
            self.nearby.due = false;
            out.effects.push(ConnectEffect::WatchNearby);
        }
    }

    /// A look nearby has started, for a daemon that is asked.
    pub(super) fn look_started(&mut self) {
        if self.open && self.nearby.asked {
            self.nearby.looking = true;
            self.nearby.due = false;
        }
    }

    /// What a look found, or why it failed: listed, looked again in a
    /// moment while the card is open, and the one look `connect.pair`
    /// asked for with the card closed carried on.
    pub(super) fn looked(&mut self, found: Result<Vec<yori_client::Nearby>, String>, out: &mut Heard) {
        // A look's news is for a daemon that is asked, or for the one
        // look made with the card closed: an open card whose daemon
        // tells (or is being asked to) lists what it tells, and is
        // never looked at again by a timer.
        if self.open && !self.nearby.asked {
            return;
        }
        self.nearby.looking = false;
        self.nearby.found = Some(found.map(listed_nearby));
        // Again in a moment, while the card is open.
        if self.open && !self.nearby.due {
            self.nearby.due = true;
            out.effects.push(ConnectEffect::LookNearby { after: LOOK_EVERY });
        }
        if let Some(who) = self.nearby.pair.take() {
            self.pair_after_look(&who, out);
        }
    }

    /// The one look `connect.pair` asked for with the card
    /// closed: paired with if listed, else said.
    fn pair_after_look(&mut self, who: &str, out: &mut Heard) {
        let listed = match self.nearby.why() {
            Some(why) => Err(format!("couldn't look nearby: {why}")),
            None if self.busy().is_some() => Err(self.busy().unwrap_or_default()),
            None => self.pair_listed(who),
        };
        match listed {
            Ok(effects) => out.effects.extend(effects),
            Err(why) => self.said = Some(format!("Not adding {}: {why}", peer_text(who))),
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
