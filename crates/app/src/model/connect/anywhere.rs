//! Add a machine from anywhere (the board `AddMachineAnywhere`): a machine
//! outside this machine's networks, reached through its relay, in the same card
//! and the same pairing as one nearby.
//!
//! - **Paste** ([`Page::Anywhere`]): what to run on the other machine
//!   (`yori pair --anywhere`), and the `y1:` address it shows, read as it
//!   is typed by the client crate's one rule ([`yori_client::read_key_address`]).
//! - **Reaching**, **Check**, **Done**, **Mismatch**: a pairing of kind
//!   [`PairKind::Anywhere`] as it goes, the code compared as any pairing's.
//!   Paired, the card stays open on Done, saying how the machine is
//!   reached from now on (a pairing nearby closes it). The person's "They
//!   don't" ends it at once ([`Stage::Mismatch`]), and nothing its daemon
//!   says next undoes that.
//! - **Show**: this machine's own window, opened for anywhere when it
//!   uses a relay ([`ConnectEffect::OpenWindow`]): its `y1:` address to
//!   pair with and the time it has left. A window for its networks is
//!   the card's pairing step as before.

use super::{Connect, ConnectEffect, FieldId, Page, PairKind, Pairing, Stage, capital};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// What the other machine runs to wait at its relay and show its `y1:` address.
pub const PAIR_ANYWHERE_COMMAND: &str = "yori pair --anywhere";

/// The address field's help while it is empty or reads as an address.
pub const TRUSTS_NOTHING: &str = "Pasting it trusts nothing yet: the six digits you both compare next decide.";

/// A step of adding a machine anywhere, as the card shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// The command to run there, and the address pasted.
    Paste,
    /// Dialing it through its relay, before its code.
    Reaching,
    /// Its code to compare.
    Check,
    /// Paired.
    Done,
    /// The person here said the codes don't match.
    Mismatch,
    /// It ended unpaired otherwise (it wasn't reached, or the other side
    /// said no), and why, in its words.
    Failed,
    /// This machine's window for anywhere, waiting for a device.
    Show,
}

impl View {
    /// Its name in `state` (`connect.shows`), as the board names it.
    pub fn id(self) -> &'static str {
        match self {
            View::Paste => "paste",
            View::Reaching => "reaching",
            View::Check => "check",
            View::Done => "done",
            View::Mismatch => "mismatch",
            View::Failed => "failed",
            View::Show => "show",
        }
    }
}

/// What the card keeps for adding a machine anywhere beyond its field and
/// its pairing: in memory only.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Anywhere {
    /// This machine's window as its daemon opened it, once it says.
    pub window: Option<OpenWindow>,
    /// The line last put on the clipboard: its Copy says "Copied" until
    /// the card moves to another step.
    pub copied: Option<String>,
}

/// This machine's pairing window, as its daemon opened it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenWindow {
    /// Its pairing ([`Pairing::id`]).
    pub id: u64,
    /// For anywhere: this machine's `y1:` address. `None`: a window for
    /// its networks only.
    pub anywhere: Option<KeyAddress>,
    /// When it closes by itself, as its daemon said.
    pub ends: Option<Instant>,
}

/// A `y1:` address, and its relay as a person reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyAddress {
    /// As its daemon wrote it.
    pub text: String,
    /// Its relay, as the client crate reads the address (`None` if it
    /// doesn't read as one).
    pub relay: Option<String>,
}

/// The address field's help line, and whether it warns (amber).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Help {
    /// The line.
    pub text: String,
    /// What's typed isn't a `y1:` address.
    pub warns: bool,
}

impl Connect {
    /// The step of adding a machine anywhere the card shows, if it shows one.
    pub fn anywhere_view(&self) -> Option<View> {
        let Some(p) = &self.pairing else { return (self.page == Page::Anywhere).then_some(View::Paste) };
        match (&p.kind, &p.stage) {
            (PairKind::Anywhere { .. }, Stage::Waiting) => Some(View::Reaching),
            (PairKind::Anywhere { .. }, Stage::Code { .. }) => Some(View::Check),
            (PairKind::Anywhere { .. }, Stage::Paired(_)) => Some(View::Done),
            (PairKind::Anywhere { .. }, Stage::Mismatch(_)) => Some(View::Mismatch),
            (PairKind::Anywhere { .. }, Stage::Failed(_)) => Some(View::Failed),
            (PairKind::Window, Stage::Waiting) => self.window_anywhere().map(|_| View::Show),
            _ => None,
        }
    }

    /// The card's title, as the board's for each step.
    pub fn title(&self) -> String {
        let with = self.pairing.as_ref().and_then(Pairing::with);
        match (self.anywhere_view(), with) {
            (Some(View::Paste), _) => "Add a machine from anywhere".into(),
            (Some(View::Done), Some(name)) => format!("Added {name}"),
            (Some(View::Reaching | View::Check | View::Mismatch | View::Failed), Some(name)) => {
                format!("Adding {name}")
            }
            (Some(View::Reaching | View::Failed), None) => "Adding a machine".into(),
            _ if self.window_anywhere().is_some() => "Let another device add this one".into(),
            _ => "Add a machine".into(),
        }
    }

    /// "Pair" under Not nearby, and "Try again": the address to paste,
    /// with the keyboard in its field. What was typed stays, so it can be
    /// paired again while the other machine's window is open.
    pub fn to_paste(&mut self) -> Result<(), String> {
        if let Some(why) = self.busy() {
            return Err(why);
        }
        self.pairing = None;
        self.anywhere.copied = None;
        self.show_page(Page::Anywhere);
        Ok(())
    }

    /// The paste step's Pair (or Enter in its field): this machine's
    /// daemon dials the address through its relay. Refused, in the client
    /// crate's words, while what's typed isn't a `y1:` address.
    pub fn pair_anywhere(&mut self) -> Result<Vec<ConnectEffect>, String> {
        if let Some(why) = self.busy() {
            return Err(why);
        }
        let address = self.field(FieldId::AnywhereAddress).trim().to_string();
        let relay = yori_client::read_key_address(&address).map_err(|why| sentence(&why))?;
        let id = self.fresh();
        self.pairing = Some(Pairing { id, kind: PairKind::Anywhere { relay }, stage: Stage::Waiting, note: None });
        self.editing = None;
        self.anywhere.copied = None;
        Ok(vec![ConnectEffect::Pair { id, address, fingerprint: None }])
    }

    /// Back to the list (the ←, Done): a pairing not yet ended is
    /// stopped, as closing the card stops it.
    pub fn back(&mut self) -> Vec<ConnectEffect> {
        let stop = self.pairing.take().filter(|p| !p.is_over()).map(|p| ConnectEffect::Stop { id: p.id });
        self.anywhere.copied = None;
        self.show_page(Page::List);
        stop.into_iter().collect()
    }

    /// The address field's help: why what's typed isn't a `y1:` address,
    /// in amber, or that pasting it trusts nothing.
    pub fn address_help(&self) -> Help {
        let typed = self.field(FieldId::AnywhereAddress).trim();
        match yori_client::read_key_address(typed) {
            Err(why) if !typed.is_empty() => Help { text: sentence(&why), warns: true },
            _ => Help { text: TRUSTS_NOTHING.into(), warns: false },
        }
    }

    /// Whether what's typed reads as a `y1:` address: Pair is enabled.
    pub fn address_reads(&self) -> bool {
        yori_client::read_key_address(self.field(FieldId::AnywhereAddress)).is_ok()
    }

    /// This machine's window opened, as its daemon said: for anywhere,
    /// the card shows its address.
    pub(super) fn window_opened(&mut self, id: u64, anywhere: Option<String>, ends: Option<Instant>) {
        if !self.pairing.as_ref().is_some_and(|p| p.id == id && p.kind == PairKind::Window) {
            return;
        }
        let anywhere = anywhere.map(|text| KeyAddress { relay: yori_client::read_key_address(&text).ok(), text });
        self.anywhere.window = Some(OpenWindow { id, anywhere, ends });
    }

    /// The window shown now, once its daemon said it is for anywhere.
    pub fn window_anywhere(&self) -> Option<(&KeyAddress, Option<Instant>)> {
        let window = self.shown_window()?;
        Some((window.anywhere.as_ref()?, window.ends))
    }

    /// Whether the window shown now is one for this machine's networks,
    /// as its daemon said (until it says, it might be either).
    pub fn window_for_networks(&self) -> bool {
        self.shown_window().is_some_and(|w| w.anywhere.is_none())
    }

    /// The window the card's pairing is, once its daemon said what it is.
    fn shown_window(&self) -> Option<&OpenWindow> {
        let id = self.pairing.as_ref().filter(|p| p.kind == PairKind::Window)?.id;
        self.anywhere.window.as_ref().filter(|w| w.id == id)
    }

    /// When the show step's time left says something new, while it shows
    /// one: a frame then.
    pub fn next_tick(&self, now: Instant) -> Option<Instant> {
        if self.anywhere_view() != Some(View::Show) {
            return None;
        }
        let left = self.window_anywhere()?.1?.checked_duration_since(now).filter(|d| !d.is_zero())?;
        let to_next = match left.subsec_nanos() {
            0 => Duration::from_secs(1),
            nanos => Duration::from_nanos(u64::from(nanos)),
        };
        Some(now + to_next)
    }

    /// `state`'s `connect.anywhere`: the address typed reads or why not,
    /// the window's address shown, and the line copied.
    pub(super) fn anywhere_json(&self) -> Value {
        let help = self.address_help();
        let window = self.window_anywhere().map(|(at, _)| json!({"address": at.text, "relay": at.relay}));
        json!({
            "reads": self.address_reads(),
            "help": help.text,
            "warns": help.warns,
            "window": window,
            "copied": self.anywhere.copied,
        })
    }
}

impl Pairing {
    /// The person here said the codes don't match: a pairing anywhere
    /// ends at once, unmatched (the board's mismatch step); nothing can be
    /// paired after a no, whatever its daemon says next.
    pub(super) fn said_no(&mut self) {
        if let (PairKind::Anywhere { .. }, Stage::Code { peer, .. }) = (&self.kind, &self.stage) {
            self.stage = Stage::Mismatch(peer.clone());
        }
    }
}

/// The reaching step's line: the name isn't known until the machine
/// answers, so it says the relay the address reads.
pub fn reaching_line(relay: &str) -> String {
    format!("Reaching it through {relay}…")
}

/// The check step's line over the code.
pub fn answered_line(peer: &str, fingerprint: &yori_client::Fingerprint) -> String {
    format!("{peer} ({fingerprint}) answered through its relay, and shows this code too.")
}

/// The done step's line under "Paired with …".
pub fn reached_line(relay: &str) -> String {
    format!(
        "It's reached through its relay, {relay}, from anywhere, and goes direct by itself whenever the two machines \
         can reach each other. Its relay stays on: Settings › Machines."
    )
}

/// The mismatch step's line.
pub fn mismatch_line(peer: &str) -> String {
    format!(
        "Something other than {peer} may have answered. Pair again while its window is open, or run \
         {PAIR_ANYWHERE_COMMAND} on it again."
    )
}

/// The show step's line: where this machine (`this`) waits and for how
/// long, `left` as its daemon counts it (`4:51`).
pub fn waiting_line(this: &str, relay: Option<&str>, left: Option<Duration>) -> String {
    let at = relay.map(|r| format!(", {r},")).unwrap_or_default();
    let how_long = match left {
        Some(left) => format!("for {} more or one pairing", minutes_seconds(left)),
        None => "for one pairing".into(),
    };
    format!(
        "{this} waits at its relay{at} {how_long}. The relay passes encrypted packets and can't read them; you'll \
         both compare six digits here."
    )
}

/// `left` as `m:ss`, whole seconds rounded up, so it reads 0:00 only once over.
fn minutes_seconds(left: Duration) -> String {
    let secs = left.as_secs() + u64::from(left.subsec_nanos() > 0);
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// `why` (the client crate's, or the daemon's) as a sentence:
/// capitalised, with its full stop.
pub fn sentence(why: &str) -> String {
    let why = capital(why.trim_end_matches('.'));
    format!("{why}.")
}

#[cfg(test)]
mod tests;
