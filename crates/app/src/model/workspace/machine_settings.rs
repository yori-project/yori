//! The settings tab's Machines section: one card
//! per machine this home dials, after this machine's own (read-only), in
//! the sidebar's order. A card's name and SSH address are fields: typed
//! into once clicked, Enter applies (sent to this machine's daemon, which
//! decides), Escape or a click elsewhere puts them back. Its foot removes
//! the machine, or leaves what it shares, asking first, on the card.
//! What each change came to is said on the card, under the field it came
//! from, in the daemon's words. Nothing here is kept in a file: each
//! change goes to the daemon at once (`trust.json`), and the section
//! follows the daemon's list of machines (`Change::Machines`), so a change made
//! elsewhere shows at once.

mod card_fields;
mod default_folder;
mod home_relay;
mod question;
mod relay;
mod settings_section;
pub mod setup;
mod state_json;
mod update;

use super::{Effect, Workspace};
use crate::language::Said;
use crate::language::Theirs;
use crate::language::messages::{machines, words};
use crate::model::machines::{Kind, MachineId, MachineView, Reach};
pub use question::Question;
pub use relay::{RelayNote, RelayRow, Switch, relay_row};
pub use settings_section::{Section, SectionIcon};
use std::collections::BTreeMap;
pub use update::{
    Compared, TEST_APP_RELEASE, Update, Updating, app_version, test_app_release, version_problem, version_shown,
};
use yori_client::SshAddress;

/// One of a card's fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardField {
    /// The machine's name here.
    Name,
    /// Its SSH address.
    Ssh,
    /// The version to update it to: `0.2.0`, or nothing for
    /// the latest.
    Version,
    /// A port of it to forward here, by number ("Forward a port…").
    Forward,
    /// Its configured home relay address (`network.relay` in `config.toml`).
    RelayAddress,
    /// Its default starting folder for the sidebar (`""` is `~`).
    DefaultFolder,
}

impl CardField {
    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            CardField::Name => "name",
            CardField::Ssh => "ssh",
            CardField::Version => "version",
            CardField::Forward => "forward",
            CardField::RelayAddress => "relay",
            CardField::DefaultFolder => "default_folder",
        }
    }
}

/// The most a card's field holds, as the SSH address card's: far past
/// what a name (64 characters) or an address (255 bytes) may be, so a
/// paste too long is kept and refused, never cut to look like one.
pub const MAX_TYPED: usize = super::ssh::MAX_TYPED;

/// The most a card's name field holds, in characters: past the 64 a name
/// keeps (the daemon cuts it there), so a paste isn't cut here first.
pub const MAX_NAME_TYPED: usize = 256;

/// A card's field while it has the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typing {
    /// The machine.
    pub machine: MachineId,
    /// Which field.
    pub field: CardField,
    /// What's typed: what the field held, at first.
    pub text: String,
    /// The SSH address it had when typing began: its port is kept while
    /// what's typed is that address, and dropped with a new one.
    pub had_ssh: Option<SshAddress>,
    /// Sent to the daemon, which hasn't answered yet.
    pub saving: bool,
    /// The name it was given elsewhere meanwhile: the person's text
    /// stays, and the card says so.
    pub elsewhere: Option<String>,
}

/// What a card says under one of its parts: how a change went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardLine {
    /// The words: "Renamed", or the daemon's for why not.
    pub text: Said,
    /// It was refused (drawn in the needs-you colour).
    pub refused: bool,
}

impl CardLine {
    pub(super) fn done(text: impl Into<Said>) -> Option<CardLine> {
        Some(CardLine { text: text.into(), refused: false })
    }

    pub(super) fn refused(text: impl Into<Said>) -> Option<CardLine> {
        Some(CardLine { text: text.into(), refused: true })
    }
}

/// What the foot of a card offers, by what the machine gives this home.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foot {
    /// "Remove…": a machine this home owns, or one that refuses this home.
    Remove,
    /// "Leave…": one that only shares sessions with this home, connected.
    Leave,
    /// "Leave…" and "Remove anyway…": the same, while it isn't connected.
    LeaveOrRemoveAnyway,
}

/// What one card has going on besides the machine itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardState {
    /// How the last rename went.
    pub name: Option<CardLine>,
    /// How the last change to its SSH address went.
    pub ssh: Option<CardLine>,
    /// How the last removal or leaving went (only when refused: done, the
    /// card goes).
    pub foot: Option<CardLine>,
    /// The question its foot asks, while it does.
    pub asking: Option<Question>,
    /// Removing or leaving was sent, not answered yet.
    pub removing: bool,
    /// Its fingerprint was just copied (until something else is done on it).
    pub copied: bool,
    /// An SSH address sent from this card (Enter or Clear) that the daemon
    /// hasn't answered yet: only its answer is said here.
    pub ssh_sending: bool,
    /// How the last update went, or that one runs.
    pub update: Option<CardLine>,
    /// An update under way, until it ends.
    pub updating: Option<Updating>,
    /// Its relay asked to turn, or how that went.
    pub relay: Option<RelayNote>,
    /// How the last change to its home relay address went.
    pub home_relay: Option<CardLine>,
    /// A home relay change (save or reset) sent and awaiting the daemon's reply.
    pub home_relay_sending: bool,
    /// How the last change to its default folder went.
    pub default_folder: Option<CardLine>,
    /// How the last forward opened or stopped from the card went.
    pub forward: Option<CardLine>,
}

/// The Machines section's state, kept while the window lives.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MachineSettings {
    /// Each card with something going on, by its machine.
    pub cards: BTreeMap<MachineId, CardState>,
    /// The field being typed in, if one is.
    pub typing: Option<Typing>,
    /// How far the section is scrolled, in logical pixels (held within
    /// what there is when drawn).
    pub scroll: f32,
    /// A card to bring wholly into view at the next frame: one whose
    /// question just opened.
    pub reveal: Option<MachineId>,
    /// "Update all" as last run, while it runs and once it has ended
    /// (`update_all.rs`).
    pub run: Option<super::update_all::UpdateRun>,
    /// The newest signed release this machine's daemon told.
    pub latest_release: Option<String>,
    /// The release the scenario harness tests this app with, which it
    /// compares its machines with in place of its own version: a harness
    /// build's only ([`update::test_app_release`]).
    pub compared_as: Option<String>,
    /// How "Update all" went, or that it runs.
    pub all_said: Option<CardLine>,
    /// The machine whose relay can't be turned off from here (only its
    /// relay reaches it), while the warning that says so is open.
    pub relay_warning: Option<MachineId>,
    /// What each machine's daemon says of setting it up.
    pub setup: crate::model::setup::SetupBook,
}

impl MachineSettings {
    /// The card of `machine`, made if it has none.
    pub(super) fn card(&mut self, machine: &MachineId) -> &mut CardState {
        self.cards.entry(machine.clone()).or_default()
    }

    /// The question asked on a card, if one is.
    pub fn asking(&self) -> Option<(&MachineId, Question)> {
        self.cards.iter().find_map(|(m, c)| c.asking.map(|q| (m, q)))
    }
}

/// What a machine gives this home, in words: "owner of that machine",
/// or its roles in sessions ("Editor in pairing · Viewer in api").
pub fn gives(m: &MachineView) -> Said {
    match &m.kind {
        Kind::Local => words::this_machine().into(),
        Kind::Owner => machines::owns().into(),
        Kind::Shared(_) => {
            let role = |role: Option<yori_client::Role>, session: Theirs| match role {
                Some(yori_client::Role::Viewer) => machines::viewer_in(session),
                Some(yori_client::Role::Editor) => machines::editor_in(session),
                Some(yori_client::Role::Owner) => machines::owner_in(session),
                None => machines::member_in(session),
            };
            let roles = m.shared_sessions().into_iter().map(|r| role(r.role, Theirs::name(r.name)).into());
            Said::line(roles).unwrap_or_else(|| machines::no_sessions().into())
        }
    }
}

/// A fingerprint as people read it (product.md): 16 hex digits in four
/// groups; an id that isn't one (this machine before its key is known)
/// as it is.
pub fn grouped(id: &MachineId) -> String {
    let fp = id.as_str();
    if !id.is_file_name() {
        return fp.to_string();
    }
    format!("{} {} {} {}", &fp[..4], &fp[4..8], &fp[8..12], &fp[12..])
}

/// What a card's foot offers for `m`.
pub fn foot(m: &MachineView) -> Foot {
    let refuses = matches!(m.reach, Reach::NotTrusted { .. });
    match &m.kind {
        Kind::Shared(_) if !refuses && m.reach.answers() => Foot::Leave,
        Kind::Shared(_) if !refuses => Foot::LeaveOrRemoveAnyway,
        _ => Foot::Remove,
    }
}

impl Workspace {
    /// The machines the section has a card for, in the sidebar's order:
    /// those under "Machines", then those under "Shared with you" (this
    /// machine's own card is drawn apart, first).
    pub fn machine_cards(&self) -> Vec<&MachineView> {
        let mut cards: Vec<&MachineView> = self.machines.owned().skip(1).collect();
        cards.extend(self.machines.shared());
        cards
    }

    /// `settings.machines`: the settings tab, on Machines.
    pub(super) fn open_machine_settings(&mut self) {
        self.open_settings();
        if self.settings_section == Section::Machines {
            // The `yori` an update runs, found as Add a machine's.
            self.effects.push(Effect::Connect(crate::model::connect::ConnectEffect::Prepare));
        } else {
            self.show_section(Section::Machines);
        }
    }

    /// One of the headings at the top of the settings tab picked. A snippet
    /// being written there is asked about first.
    pub fn show_section(&mut self, section: Section) {
        if self.settings_section != section && !self.draft_holds(super::AfterDraft::Section(section)) {
            if self.settings_section == Section::Layouts {
                let editor = &mut self.layouts.copies.editor;
                editor.live = false;
                editor.menu = None;
                editor.cancel_drag();
            }
            self.snippets.said = None;
            self.settings_section = section;
            if section == Section::Machines {
                // A field given the keys on the way here keeps them.
                self.effects.push(Effect::Connect(crate::model::connect::ConnectEffect::Prepare));
            } else {
                self.machine_settings.typing = None;
            }
        }
    }

    /// Whether a card has the keyboard: a field being typed in, or a
    /// question asked (Escape cancels it), while the section is shown.
    pub fn machine_settings_keys(&self) -> bool {
        self.settings_shown()
            && self.settings_section == Section::Machines
            && (self.machine_settings.typing.is_some() || self.machine_settings.asking().is_some())
    }

    /// The machines this home dials changed: a card whose machine is
    /// gone goes, its question and field with it; a name being typed while
    /// the machine was renamed elsewhere keeps the person's text, and the
    /// card says what it is called now.
    pub(super) fn follow_machines(&mut self, before: &BTreeMap<MachineId, String>) {
        let listed: Vec<MachineId> = self.machines.list.iter().map(|m| m.id.clone()).collect();
        self.machine_settings.cards.retain(|m, _| listed.contains(m));
        if self.machine_settings.typing.as_ref().is_some_and(|t| !listed.contains(&t.machine)) {
            self.machine_settings.typing = None;
        }
        let Some(t) = self.machine_settings.typing.as_mut().filter(|t| t.field == CardField::Name) else { return };
        let Some(now) = self.machines.list.iter().find(|m| m.id == t.machine).map(|m| m.name.clone()) else { return };
        let was = before.get(&t.machine);
        // Its own rename, heard before its answer (cleaned by the daemon,
        // so perhaps not as typed), is no news.
        if t.saving {
            return;
        }
        if was != Some(&now) && now != t.text.trim() {
            t.elsewhere = Some(now);
        } else if now == t.text.trim() {
            t.elsewhere = None;
        }
    }

    /// A card's Copy was clicked: it says "Copied" (this machine's too),
    /// until something else is done on a card.
    pub fn copied_fingerprint(&mut self, machine: &MachineId) {
        self.uncopy();
        self.machine_settings.card(machine).copied = true;
    }

    /// Something else was done on a card: "Copied" goes.
    fn uncopy(&mut self) {
        for card in self.machine_settings.cards.values_mut() {
            card.copied = false;
        }
    }

    /// The settings tab closed (⌘W): a question asked on a card, a field
    /// being typed in and a snippet's form go with it.
    pub(super) fn settings_closed(&mut self) {
        self.layouts.copies.editor = Default::default();
        self.cancel_card_question();
        self.machine_settings.typing = None;
        self.snippets.draft = None;
        self.snippets.said = None;
    }

    /// The section's scroll moved by `by` pixels (the wheel over it).
    pub fn scroll_machine_settings(&mut self, by: f32) {
        self.machine_settings.scroll = (self.machine_settings.scroll + by).max(0.0);
    }
}

#[cfg(test)]
mod tests;
