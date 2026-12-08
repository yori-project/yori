//! What the card wants the client crate (or the bridge) to do.

use std::path::PathBuf;
use std::time::Duration;
use yori_client::Fingerprint;

/// What the card wants the client crate (or the bridge) to do.
#[derive(Debug, Clone, PartialEq)]
pub enum ConnectEffect {
    /// Have this machine's daemon watch the machines nearby and tell each
    /// as it finds it and as it goes, until [`ConnectEffect::StopLooking`].
    /// Answered [`ConnectNotice::NearbyNotTold`](super::ConnectNotice::NearbyNotTold) by a daemon that doesn't.
    WatchNearby,
    /// Look for machines nearby, for at most [`NEARBY_WAIT`](super::NEARBY_WAIT), `after` this
    /// long (the next look, [`LOOK_EVERY`](super::LOOK_EVERY) after the last); it replaces a
    /// look not yet started. Only for a daemon that doesn't tell them.
    LookNearby {
        /// How long to wait first.
        after: Duration,
    },
    /// The card closed: the daemon's watch ends, and no more looks.
    StopLooking,
    /// Read `~/.ssh/config`'s hosts for suggestions, and find the `yori`
    /// to run `yori connect` with.
    Prepare,
    /// Pair with the machine at `address`: one nearby, which announced
    /// `fingerprint`, or one anywhere by its `y1:` address, through its
    /// relay.
    Pair {
        /// The pairing.
        id: u64,
        /// Where.
        address: String,
        /// Who it must be, when it announced itself nearby.
        fingerprint: Option<Fingerprint>,
    },
    /// Open this machine's own pairing window: for anywhere when it uses a
    /// relay, else (or when that is refused) for its networks. Answered
    /// [`ConnectNotice::WindowOpened`](super::ConnectNotice::WindowOpened).
    OpenWindow {
        /// The pairing.
        id: u64,
    },
    /// The person's answer to the code shown last.
    Answer {
        /// The pairing.
        id: u64,
        /// Only true is a yes.
        yes: bool,
    },
    /// Stop a pairing (dropping it closes a window; a dial records nothing).
    Stop {
        /// The pairing.
        id: u64,
    },
    /// Dial the machine of a pasted key from now on.
    Add {
        /// Its key, as pasted.
        key: String,
        /// What to call it.
        name: String,
        /// Where.
        addresses: Vec<String>,
    },
    /// Read run `run`'s events file as it grows, every [`FOLLOW_EVERY`](super::FOLLOW_EVERY).
    Follow {
        /// The run.
        run: u64,
        /// Its events file.
        file: PathBuf,
    },
    /// Its terminal ended: read the rest of run `run`'s events file, say
    /// it with the last word, and remove the file.
    Unfollow {
        /// The run.
        run: u64,
    },
}
