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

mod effect;
mod invitation;
pub mod join_from;
mod notice;
mod people;

use super::machines::MachineId;
use super::role_words::a_role;
pub use effect::ShareEffect;
pub use invitation::Invitation;
pub use notice::{Changed, ShareNotice};
pub use people::{Kind, Person, doing, people};
use std::time::{Duration, Instant, SystemTime};
use yori_client::{Fingerprint, Invite, JoinId, Role, SessionId, Trusted, Untrusting};

/// How often, at most, who has access is read again while the dialog is
/// open, as people come and go.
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
    pub fn words(self) -> &'static str {
        match self {
            Works::TenMinutes => "10 minutes",
            Works::OneHour => "1 hour",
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

/// How an invite came to let nobody in any more, as the dialog says it
/// (the daemon's value, worded here).
pub fn invite_end(how: &yori_client::InviteEnd) -> String {
    match how {
        yori_client::InviteEnd::Used { by } => format!("it was used: {by} joined"),
        yori_client::InviteEnd::Expired => "it expired".into(),
        yori_client::InviteEnd::Revoked => "it was taken away".into(),
        yori_client::InviteEnd::Failed => "3 joins with it failed, so it was revoked".into(),
        yori_client::InviteEnd::SessionEnded => "its session ended".into(),
        yori_client::InviteEnd::Disconnected => "the connection to its machine ended".into(),
        yori_client::InviteEnd::Said(why) => why.clone(),
    }
}

/// `ends in 8 min`, `ends in 40 s`, `ended`: how long an invite has left.
pub fn ends_in(expires: SystemTime, now: SystemTime) -> String {
    match expires.duration_since(now) {
        Ok(left) if left.as_secs() >= 60 => format!("ends in {} min", left.as_secs().div_ceil(60)),
        Ok(left) if left.as_secs() > 0 => format!("ends in {} s", left.as_secs()),
        _ => "ended".into(),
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
    pub fn text(&self, session: &str) -> String {
        format!(
            "{} ({}) wants to join {session} as {}. Does their screen show {}?",
            self.name,
            self.fingerprint.short(),
            a_role(self.role),
            shown_digits(&self.digits)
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
    pub fn text(&self, session: &str) -> String {
        let p = &self.preview;
        let mut doing: Vec<String> = p.watching.iter().map(|t| format!("watching {t}")).collect();
        doing.extend(p.driving.iter().map(|t| format!("driving {t}")));
        if doing.is_empty() {
            format!("Remove {} from {session}? They aren't connected to it now.", p.name)
        } else {
            format!("Remove {} from {session}? They are disconnected from it now: {}.", p.name, doing.join(", "))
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
    pub said: Option<String>,
    /// Who has access, as last read; `None` until read.
    pub access: Option<Access>,
    /// A read of who has access is under way.
    pub reading: bool,
    /// When it was last read, so it is read at most every [`READ_EVERY`].
    pub read_at: Option<Instant>,
    /// Another read is wanted once [`READ_EVERY`] has passed.
    pub read_again: bool,
    /// A member's row asks first before they are removed.
    pub removing: Option<Removing>,
    /// Rows with a change under way, by key (their buttons wait).
    pub busy: Vec<Fingerprint>,
    /// The people in the session as its listing has them, last seen: a
    /// change reads who has access again.
    pub here: Vec<Fingerprint>,
    /// How far the dialog is scrolled, in logical pixels, where the window
    /// is shorter than it.
    pub scroll: f32,
    /// What the session's listing says of its people, last seen: each key
    /// and its role there. A change (someone came or went, a role was
    /// changed, here or by another owner) reads who has access again,
    /// where its machine doesn't say when who has access changes.
    pub here_roles: Vec<(Fingerprint, Role)>,
    /// Its machine says when who has access changes: who
    /// has access is read again then, and only then, so neither the
    /// session's listing nor the window's focus reads it.
    pub hears: bool,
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
            access: None,
            reading: false,
            read_at: None,
            read_again: false,
            removing: None,
            busy: Vec::new(),
            here: Vec::new(),
            scroll: 0.0,
            here_roles: Vec::new(),
            hears: false,
        }
    }

    /// Whether a read of who has access may go now.
    pub fn read_due(&self, now: Instant) -> bool {
        !self.reading && self.read_at.is_none_or(|at| now >= at + READ_EVERY)
    }
}

#[cfg(test)]
mod tests;
