//! Forwards (product.md, Forward): the ports of machines this home owns
//! that this device's daemon forwards here. They are the daemon's: it
//! holds them, outliving the app, and tells this app the ones it holds
//! now and at each change ([`ForwardsNotice::Told`]); the app keeps none
//! of its own and decides nothing about them. Who may open one, and
//! whether anything listens there, is the daemon's to say, in its words.
//!
//! The model runs nothing: what to ask goes out as a [`ForwardsEffect`],
//! saying who asked ([`Asker`]), and the answer comes back as a
//! [`ForwardsNotice`] for that asker.

pub mod loopback;
pub mod state;

use super::layout::PaneId;
use super::machines::MachineId;
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::refusals;
use loopback::LoopbackLink;
use yori_client::forwards::{Forward, Forwarded};

/// The forwards this device's daemon holds, as it last told them: `None`
/// until it has told (it tells once connected, and at each change).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Forwards {
    /// The forwards it last told, or `None` before it has.
    pub told: Option<Vec<Forward>>,
}

impl Forwards {
    /// The forwards held now (none while not told).
    pub fn list(&self) -> &[Forward] {
        self.told.as_deref().unwrap_or_default()
    }

    /// The forward of `machine`'s `port`, if one is held.
    pub fn of(&self, machine: &MachineId, port: u16) -> Option<&Forward> {
        self.list().iter().find(|f| f.port == port && &MachineId::of(&f.fingerprint) == machine)
    }

    /// The forwards of `machine`, in the order told.
    pub fn of_machine<'a>(&'a self, machine: &'a MachineId) -> impl Iterator<Item = &'a Forward> + 'a {
        self.list().iter().filter(move |f| &MachineId::of(&f.fingerprint) == machine)
    }
}

/// Who asked for a forward, and so where its answer goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asker {
    /// A port chip on a pane's bar, or its row in the ports menu: the
    /// browser opens at the forward; a refusal is the pane's note.
    Chip(PaneId),
    /// A link to the machine's loopback clicked in a pane: the browser
    /// opens at the link through the forward; a refusal is the pane's
    /// note.
    Link(PaneId, LoopbackLink),
    /// A Yori Browser preview pane waiting on a forward for `(browser_pane, remote_port)`.
    Preview(PaneId, u16),
    /// The machine's card: what came of it is said on the card.
    Card,
    /// A command (`forward.open`, `forward.stop`): a refusal is said in
    /// the footer.
    Command,
}

/// What a click on a forward or a port hits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    /// A pane's port chip: opens the port in the external system browser.
    Port(PaneId, u16),
    /// A pane's port preview icon: opens the port in an embedded Yori Browser pane.
    PreviewPort(PaneId, u16),
    /// "+N" after a pane's chips: the menu of the rest opens.
    MorePorts(PaneId),
    /// A forward's Open on its machine's card: its page here.
    Open(MachineId, u16),
    /// A forward's Stop on its machine's card.
    Stop(MachineId, u16),
    /// A card's "Forward a port…": its field takes a port.
    ForwardAPort(MachineId),
}

/// What the app asks this device's daemon about forwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForwardsEffect {
    /// Forward `port` of `machine` here (the one held, if it is).
    Open {
        /// The machine whose port it is.
        machine: MachineId,
        /// The port on it.
        port: u16,
        /// Who asked.
        asker: Asker,
    },
    /// Stop forwarding `port` of `machine`.
    Stop {
        /// The machine whose port it is.
        machine: MachineId,
        /// The port on it.
        port: u16,
        /// Who asked.
        asker: Asker,
    },
}

impl ForwardsEffect {
    /// What to tell the asker when the daemon couldn't be asked this, and
    /// `why`.
    pub fn unanswered(self, why: Said) -> ForwardsNotice {
        match self {
            ForwardsEffect::Open { machine, port, asker } => {
                ForwardsNotice::Opened { machine, port, asker, result: Err(why) }
            }
            ForwardsEffect::Stop { machine, port, asker } => {
                ForwardsNotice::Stopped { machine, port, asker, result: Err(why) }
            }
        }
    }
}

/// What this device's daemon said about forwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForwardsNotice {
    /// The forwards it holds, now (`None` while it hasn't told).
    Told(Option<Vec<Forward>>),
    /// How a forward asked for went: the forward, or why not, in the
    /// daemon's words.
    Opened {
        /// The machine whose port it is.
        machine: MachineId,
        /// The port on it.
        port: u16,
        /// Who asked.
        asker: Asker,
        /// The forward, or why not.
        result: Result<Forwarded, Said>,
    },
    /// How stopping one went.
    Stopped {
        /// The machine whose port it is.
        machine: MachineId,
        /// The port on it.
        port: u16,
        /// Who asked.
        asker: Asker,
        /// Stopped, or why not.
        result: Result<(), Said>,
    },
}

/// A forward as its machine's card says it: `3000 → localhost:3001`.
pub fn forward_text(f: &Forward) -> String {
    format!("{} → localhost:{}", f.port, f.local)
}

/// `typed` as a port: a number from 1 to 65535, or why not.
pub fn port_number(typed: &str) -> Result<u16, Said> {
    typed.parse::<u16>().ok().filter(|p| *p != 0).ok_or_else(|| refusals::not_a_port(Theirs::typed(typed)).into())
}

/// The page of `port` on this device: `http://localhost:3000`.
pub fn page_here(port: u16) -> String {
    format!("http://localhost:{port}")
}

#[cfg(test)]
pub(crate) mod tests;
