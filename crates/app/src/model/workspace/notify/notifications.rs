//! The notifications themselves: what one says and does, those shown now, and
//! the changes the window takes to show or withdraw them.

use super::TerminalKey;
use crate::language::messages;
use crate::language::{Languages, Said};
use crate::model::machines::MachineId;
use crate::model::settings::Notify;
use std::collections::{BTreeMap, BTreeSet};
use yori_client::{AgentState, SessionId, TerminalId};

/// What a notification says an agent did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It became blocked on a person, or failed.
    NeedsYou,
    /// One of its turns ended into done or idle, not yet seen.
    Finished,
    /// An agent known only from its title rang the bell while not
    /// working.
    BellNeedsYou,
    /// A program asked for one (`OSC 9`, `OSC 777`).
    Program,
    /// A chat message came in a chat the person can't see.
    Chat,
}

impl Kind {
    /// As `state` says it.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::NeedsYou => "needs_you",
            Kind::Finished => "finished",
            Kind::BellNeedsYou => "bell_needs_you",
            Kind::Program => "program",
            Kind::Chat => "chat",
        }
    }
}

/// One notification of this app's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    /// This app's own number for it, never used again: a newer one for the
    /// same terminal has a new number and replaces it.
    pub id: u64,
    /// Its agent's machine.
    pub machine: MachineId,
    /// What it is about: an agent's terminal, or a session's chat.
    pub about: About,
    /// What it says.
    pub kind: Kind,
    /// Its first line: "api/1 needs you", "api/1 finished".
    pub title: String,
    /// Its agent's line, then where it runs ("on studio").
    pub body: String,
    /// What a click on it does, where the desktop names it: "Open".
    pub opens: String,
    /// The desktop's own id for it, once the desktop gave one
    /// (`notify-send`'s `--print-id`).
    pub desktop: Option<String>,
    /// The turn whose being seen, on any of this person's devices, withdraws
    /// it: the one that ended into it. `None` when that turn was seen
    /// already (an agent asking again with no turn ended since): then only
    /// its state moving on, or viewing it here, does.
    pub(super) turn: Option<u64>,
}

/// What a notification is of.
pub(super) struct Subject {
    pub(super) machine: MachineId,
    pub(super) about: About,
    pub(super) kind: Kind,
}

/// What a notification says, before it is put into words: the desktop keeps
/// the words it was given, so they are those of the language shown then.
pub(in super::super) struct Says {
    /// Its first line.
    pub(in super::super) title: Said,
    /// The lines under it.
    pub(in super::super) lines: Vec<Said>,
}

/// What a notification is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum About {
    /// An agent's terminal (or a program's own, in its terminal).
    Terminal(TerminalId),
    /// A session's chat.
    Chat(SessionId),
}

impl About {
    /// Its id, as the window's notifier names what a notification is about.
    pub fn as_str(&self) -> &str {
        match self {
            About::Terminal(t) => t.as_str(),
            About::Chat(s) => s.as_str(),
        }
    }
}

/// What the window is asked to do with the OS's notifications, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// Show `note`, in place of the one numbered `replaces` (its
    /// terminal's last, still shown).
    Show {
        /// What to show.
        note: Note,
        /// The one it replaces.
        replaces: Option<u64>,
    },
    /// Take the one numbered `id` away.
    Withdraw {
        /// Which.
        id: u64,
    },
}

/// The notifications this app shows, and what it last heard of each agent.
#[derive(Debug, Default)]
pub struct Notifications {
    /// Which agents notify (the `notify` setting).
    pub setting: Notify,
    /// How many it has shown since it opened (`state`'s `notifications`).
    pub shown: u64,
    /// How many of those it has withdrawn.
    pub withdrawn: u64,
    /// How many of those the person clicked.
    pub clicked: u64,
    /// The last one shown.
    pub last: Option<Note>,
    /// Those shown now, one a terminal at most.
    pub(super) showing: BTreeMap<TerminalKey, Note>,
    /// The chats' shown now, one a session at most.
    pub(in super::super) chats: BTreeMap<(MachineId, SessionId), Note>,
    /// Each running terminal's own record as its machine last listed it
    /// (its state and turns): what a new listing is compared with. Kept
    /// while it doesn't run (an unreachable spell), so coming back says
    /// nothing new; gone with the terminal or its record.
    pub(super) heard: BTreeMap<TerminalKey, (AgentState, u64)>,
    /// The machines listed since the app first heard of them: an agent
    /// that appears in a later listing (a new terminal, or a record of a
    /// new program) is compared with an idle record, not taken as heard.
    pub(super) listed: BTreeSet<MachineId>,
    /// The terminals of the notifications withdrawn lately, by number, so
    /// a click on one the desktop hadn't taken away yet still goes to its
    /// pane (the last [`RECENT`]).
    pub(super) recent: BTreeMap<u64, TerminalKey>,
    /// What the window is to do, oldest first.
    pub(super) pending: Vec<Op>,
    /// The last number given.
    pub(super) next: u64,
    /// When each terminal's program last had a notification of its own
    /// shown ([`PROGRAM_NOTE_EVERY`]).
    pub(super) program_last: BTreeMap<TerminalKey, std::time::Instant>,
}

/// A terminal's program shows at most one notification of its own in this
/// long; those it asks for sooner are dropped, so a program printing them
/// in a loop starts no flood of notifications (as an agent's sounds under
/// "every").
pub const PROGRAM_NOTE_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// How many withdrawn notifications a click can still go through.
pub(super) const RECENT: usize = 32;

impl Notifications {
    /// Those shown now.
    pub fn showing(&self) -> impl Iterator<Item = &Note> {
        self.showing.values().chain(self.chats.values())
    }

    /// Take what the window is to do.
    pub fn take(&mut self) -> Vec<Op> {
        std::mem::take(&mut self.pending)
    }

    /// `machine` was let go: its notifications are withdrawn, and what its
    /// agents were last listed as forgotten.
    pub(in super::super) fn forget_machine(&mut self, machine: &MachineId) {
        let keys: Vec<TerminalKey> = self.showing.keys().filter(|(m, _)| m == machine).cloned().collect();
        for key in keys {
            self.withdraw(&key);
        }
        let chats: Vec<(MachineId, SessionId)> = self.chats.keys().filter(|(m, _)| m == machine).cloned().collect();
        for key in chats {
            self.withdraw_chat(&key);
        }
        self.heard.retain(|(m, _), _| m != machine);
        self.program_last.retain(|(m, _), _| m != machine);
        self.listed.remove(machine);
    }

    /// Withdraw the chat note of `key` (a session on a machine), if one
    /// is shown.
    pub(in super::super) fn withdraw_chat(&mut self, key: &(MachineId, SessionId)) {
        if let Some(note) = self.chats.remove(key) {
            self.withdrawn += 1;
            self.pending.push(Op::Withdraw { id: note.id });
        }
    }

    /// A new notification of `of`, its words in the language shown now.
    pub(super) fn note(&mut self, of: Subject, says: &Says, languages: &Languages) -> Note {
        let Subject { machine, about, kind } = of;
        self.next += 1;
        let words = |said: &Said| languages.show(said).text().to_string();
        Note {
            id: self.next,
            machine,
            about,
            kind,
            title: words(&says.title),
            body: says.lines.iter().map(words).collect::<Vec<_>>().join("\n"),
            opens: words(&messages::words::open().into()),
            desktop: None,
            turn: None,
        }
    }

    /// Show a notification about session `session`'s chat on `machine`,
    /// in place of the one shown for it, if any.
    pub(in super::super) fn show_chat(
        &mut self,
        machine: &MachineId,
        session: &SessionId,
        says: &Says,
        languages: &Languages,
    ) {
        let of = Subject { machine: machine.clone(), about: About::Chat(session.clone()), kind: Kind::Chat };
        let note = self.note(of, says, languages);
        let replaces = self.chats.insert((machine.clone(), session.clone()), note.clone()).map(|old| old.id);
        self.shown += 1;
        self.last = Some(note.clone());
        self.pending.push(Op::Show { note, replaces });
    }

    pub(super) fn withdraw(&mut self, key: &TerminalKey) {
        if let Some(note) = self.showing.remove(key) {
            self.withdrawn += 1;
            self.pending.push(Op::Withdraw { id: note.id });
            self.recent.insert(note.id, key.clone());
            while self.recent.len() > RECENT {
                self.recent.pop_first();
            }
        }
    }
}
