//! The **Share dialog** (the Share board): where
//! an Owner of a session's machine makes a key code for it and sees who has
//! access. This is what it holds and says; `model::workspace::share` does
//! what its controls do, and `ui::share` draws it.
//!
//! Nothing is made until "Make key code" is clicked, with the
//! choices "They can" (watch only, the default; watch and drive when
//! handed control) and "Invite works for" (10 minutes, the default; an
//! hour: the daemon's range), and "They join from" (the machine's networks,
//! the default, or anywhere through its relay: [`join_from`]). Changing a
//! choice once a code is shown takes that code away. The app waits on
//! every invite it made while it runs: someone proving the code is
//! asked about in this dialog, opened again over the window if it was
//! closed, with the six digits to compare, "Let in" and "Refuse"; nothing
//! typed answers it. The code is the machine's; it is never written to a
//! log or a file of the app's.

mod access_read;
mod effect;
mod invitation;
pub mod join_from;
mod notice;
mod people;

use super::machines::MachineId;
use super::role_words::a_role;
use crate::language::messages::sharing;
use crate::language::messages::words;
use crate::language::{Message, Said, Theirs};
pub use access_read::AccessRead;
pub use effect::{Asker, ShareEffect};
pub use invitation::Invitation;
pub use notice::{Changed, ShareNotice};
pub use people::{Kind, Person, doing, doing_of, people};
use std::time::{Duration, Instant, SystemTime};
use yori_client::{Fingerprint, Invite, InviteEnd, JoinId, Role, SessionId, Trusted, Untrusting};

/// How often, at most, who has access to a machine is read again while a
/// dialog or a card wants it, as people come and go.
pub const READ_EVERY: Duration = Duration::from_secs(1);

/// How long an invite works: the daemon's range, 1 s to an hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Works {
    /// 10 minutes, the default (`yori invite`'s).
    TenMinutes,
    /// An hour, the most the daemon allows.
    OneHour,
}

impl Works {
    /// How long, as the daemon is asked.
    pub fn duration(self) -> Duration {
        match self {
            Works::TenMinutes => Duration::from_secs(600),
            Works::OneHour => Duration::from_secs(3600),
        }
    }

    /// As the dialog says it.
    pub fn words(self) -> Message {
        match self {
            Works::TenMinutes => sharing::ten_minutes(),
            Works::OneHour => sharing::one_hour(),
        }
    }
}

/// `482 · 913`: six digits as people compare them.
pub fn shown_digits(digits: &str) -> String {
    match digits.len() {
        6 if digits.bytes().all(|b| b.is_ascii_digit()) => format!("{} · {}", &digits[..3], &digits[3..]),
        _ => digits.to_string(),
    }
}

/// The line the joiner runs: `yori join <code> --at <address>`,
/// as `yori invite` prints it.
pub fn join_line(code: &str, at: &str) -> String {
    format!("yori join {code} --at {at}")
}

/// That a key code of `machine` lets nobody in, and how that came (the
/// daemon's value, worded here).
pub fn code_ended(how: InviteEnd, machine: &str) -> Message {
    let why: Said = match how {
        // The invite outlives the connection; nobody here waits on it now.
        InviteEnd::Disconnected => return sharing::code_waits(Theirs::name(machine)),
        InviteEnd::Used { by } => sharing::code_used(Theirs::name(by)).into(),
        InviteEnd::Expired => sharing::code_expired().into(),
        InviteEnd::Revoked => sharing::code_revoked().into(),
        InviteEnd::Failed => sharing::code_failed().into(),
        InviteEnd::SessionEnded => sharing::session_ended().into(),
        InviteEnd::Said(why) => Said::AsSent(why),
    };
    sharing::code_ended(why)
}

/// `ends in 8 min`, `ends in 40 s`, `ended`: how long an invite has left.
pub fn ends_in(expires: SystemTime, now: SystemTime) -> Message {
    match expires.duration_since(now) {
        Ok(left) if left.as_secs() >= 60 => sharing::ends_in_minutes(left.as_secs().div_ceil(60)),
        Ok(left) if left.as_secs() > 0 => sharing::ends_in_seconds(left.as_secs()),
        _ => sharing::ended(),
    }
}

/// What was put on the clipboard from the key code panel, while it is
/// still what the panel shows: its button says "Copied".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    /// The line the joiner runs.
    Line,
    /// A code for anywhere's `y1:` address alone.
    Address,
}

/// Someone who proved a key code, asked about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The invitation they joined with (its ask).
    pub ask: u64,
    /// Which join, to answer.
    pub join: JoinId,
    /// The name they offer: a label.
    pub name: String,
    /// Their key's fingerprint.
    pub fingerprint: Fingerprint,
    /// The six digits their screen should show.
    pub digits: String,
    /// The role they would have.
    pub role: Role,
    /// When it was put in front of the person: "Let in" and "Refuse" take
    /// no click until [`ANSWER_AFTER`] later, so a click meant for what
    /// was under the pointer when the dialog opened by itself answers
    /// nothing.
    pub shown_at: Option<Instant>,
    /// The person closed the dialog with it up: it waits for them to open
    /// that session's dialog again, never opening it by itself again.
    pub deferred: bool,
}

/// How long after a join is put in front of the person its buttons take
/// a click.
pub const ANSWER_AFTER: Duration = Duration::from_millis(500);

impl Question {
    /// Whether "Let in" and "Refuse" take a click now.
    pub fn answerable(&self, now: Instant) -> bool {
        self.shown_at.is_some_and(|at| now >= at + ANSWER_AFTER)
    }

    /// What the dialog asks: "kai (4f2c…a91e) wants to join api as
    /// an editor. Does their screen show 482 · 913?"
    pub fn text(&self, session: &str) -> Message {
        sharing::question(
            Theirs::name(&self.name),
            Theirs::id(self.fingerprint.short()),
            Theirs::name(session),
            a_role(self.role),
            Theirs::code(shown_digits(&self.digits)),
        )
    }
}

/// Asking first, in a member's row, before removing them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removing {
    /// Whom: their fingerprint, as asked.
    pub who: String,
    /// What removing them ends, as the daemon said.
    pub preview: Untrusting,
}

impl Removing {
    /// "Remove kai from api? They are disconnected from it now: watching
    /// api/1, driving api/1."
    pub fn text(&self, session: &str) -> Message {
        let (name, session) = (Theirs::name(&self.preview.name), Theirs::name(session));
        let watching = self.preview.watching.iter().map(|t| sharing::watching(Theirs::id(t.to_string())).into());
        let driving = self.preview.driving.iter().map(|t| sharing::driving(Theirs::id(t.to_string())).into());
        match Said::list(watching.chain(driving)) {
            None => sharing::remove_absent(name, session),
            Some(doing) => sharing::remove_present(name, session, doing),
        }
    }
}

/// Who has access, as the session's machine last said (`Trust`, `Invites`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    /// Its devices and members.
    pub trusted: Trusted,
    /// Its live invites, every session's.
    pub invites: Vec<Invite>,
}

impl Access {
    /// The role `who`'s grant gives them in `session`, if it gives one.
    pub fn role_in(&self, who: &Fingerprint, session: &SessionId) -> Option<Role> {
        let member = self.trusted.members.iter().find(|m| &m.fingerprint == who)?;
        member.sessions.iter().find(|g| &g.session == session).map(|g| g.role)
    }
}

/// What the dialog says last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// What happened: "kai joined api".
    Happened(Said),
    /// Why something was refused, or ended.
    Refused(Said),
}

impl Told {
    /// Its words.
    pub fn words(&self) -> &Said {
        match self {
            Told::Happened(words) | Told::Refused(words) => words,
        }
    }
}

#[cfg(test)]
impl crate::language::InEnglish for Option<Told> {
    type Words = Option<String>;

    fn in_english(self) -> Option<String> {
        self.map(|told| told.words().in_english())
    }
}

/// The Share dialog, while it's open.
#[derive(Debug, Clone, PartialEq)]
pub struct Share {
    /// The session's machine.
    pub machine: MachineId,
    /// Its name.
    pub machine_name: String,
    /// The session.
    pub session: SessionId,
    /// Its name.
    pub session_name: String,
    /// "They can": Viewer by default.
    pub role: Role,
    /// "Invite works for".
    pub works: Works,
    /// "They join from": the machine's networks by
    /// default.
    pub from: yori_client::JoinFrom,
    /// "Make key code" was clicked: the ask, until its machine answers.
    pub making: Option<u64>,
    /// The key code shown: its invitation's ask.
    pub code: Option<u64>,
    /// What was copied from the code shown, if anything.
    pub copied: Option<Copied>,
    /// Its machine's home relay as a person reads it, or why it has none,
    /// as its client last told it when "Anywhere" was chosen; `None` until
    /// told.
    pub relay: Option<Result<String, yori_client::NoRelay>>,
    /// Someone asks to join, with the digits to compare.
    pub question: Option<Question>,
    /// What happened last, said in the dialog: "kai joined api", or why
    /// something was refused.
    pub said: Option<Told>,
    /// A member's row asks first before they are removed.
    pub removing: Option<Removing>,
    /// Rows with a change under way, by key, each with the number of the
    /// ask it waits on (their buttons wait).
    pub busy: Vec<(Fingerprint, u64)>,
    /// How far the dialog is scrolled, in logical pixels, where the window
    /// is shorter than it.
    pub scroll: f32,
}

impl Share {
    /// The dialog for `session` on `machine`, nothing made.
    pub fn new(machine: MachineId, machine_name: String, session: SessionId, session_name: String) -> Share {
        Share {
            machine,
            machine_name,
            session,
            session_name,
            role: Role::Viewer,
            works: Works::TenMinutes,
            from: yori_client::JoinFrom::Networks,
            making: None,
            code: None,
            copied: None,
            relay: None,
            question: None,
            said: None,
            removing: None,
            busy: Vec::new(),
            scroll: 0.0,
        }
    }

    /// Where its machine is, as the dialog names it: "this machine", or the
    /// machine's name.
    pub fn where_said(&self, this_machine: bool) -> Said {
        if this_machine { words::this_machine().into() } else { Theirs::name(&self.machine_name).into() }
    }

    /// Whether `who`'s row waits on an answer.
    pub fn is_busy(&self, who: &Fingerprint) -> bool {
        self.busy.iter().any(|(key, _)| key == who)
    }

    /// Whether this dialog asked `ask` and waits on it.
    pub fn waits_on(&self, ask: u64) -> bool {
        self.busy.iter().any(|(_, a)| *a == ask)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod tests_support;
