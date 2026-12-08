//! What the client crate (or the bridge) says for the card.

use super::RunEvent;
use yori_client::{Fingerprint, Machine, PairingEvent};

/// What the client crate (or the bridge) said, for the card.
#[derive(Debug)]
pub enum ConnectNotice {
    /// The daemon watches the machines nearby now: none is known yet,
    /// and each it finds follows.
    NearbyWatching,
    /// The daemon found a machine nearby, or what one it found announces
    /// changed.
    NearbyFound(yori_client::Nearby),
    /// The machine nearby with this fingerprint announces no longer.
    NearbyGone(Fingerprint),
    /// The daemon's watch ended, and why (it refused, or it couldn't be
    /// asked). Nothing more is told.
    NearbyEnded(String),
    /// The daemon doesn't tell the machines nearby (it is older): it is
    /// asked instead, as before.
    NearbyNotTold,
    /// The daemon that was asked tells the machines nearby now (it was
    /// replaced by a newer one): said as a look begins, so the card has
    /// it watch instead and looks no more.
    NearbyTells,
    /// The connection to the daemon ended while it watched: nobody looks,
    /// and nothing it found is known, until it watches again
    /// ([`ConnectNotice::NearbyWatching`]).
    NearbyAway,
    /// A look nearby has started.
    LookStarted,
    /// The machines nearby, or why looking failed.
    Nearby(Result<Vec<yori_client::Nearby>, String>),
    /// What [`ConnectEffect::Prepare`](super::ConnectEffect::Prepare) found.
    Prepared {
        /// `~/.ssh/config`'s hosts without wildcards.
        hosts: Vec<String>,
        /// The `yori` to run.
        yori: Option<std::path::PathBuf>,
    },
    /// A pairing's news.
    Pairing {
        /// The pairing.
        id: u64,
        /// What.
        event: PairingEvent,
    },
    /// This machine's window is open, before any of its news.
    WindowOpened {
        /// The pairing.
        id: u64,
        /// For anywhere: this machine's `y1:` address. `None`: for its
        /// networks.
        anywhere: Option<String>,
        /// When it closes by itself, as its daemon said.
        ends: Option<std::time::Instant>,
    },
    /// A pairing couldn't start, or ended with nothing more said, and why.
    PairingEnded {
        /// The pairing.
        id: u64,
        /// Why.
        why: String,
    },
    /// A pasted key was added, or why not.
    Added(Result<Machine, String>),
    /// What a run's events file said since the last read.
    Run {
        /// The run.
        run: u64,
        /// Its events, in order.
        events: Vec<RunEvent>,
        /// The file has been read to its end after the terminal ended:
        /// nothing more comes.
        last: bool,
    },
}
