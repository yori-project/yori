//! A chat's entries as the panel lays them out: each
//! day's heading, the lines between messages (who joined and left, a
//! restart, history not passed on), the lines under them (items refused,
//! items a later release kept replaced here), and messages grouped by sender, each
//! group under its sender's name and time, the person's own on the right.
//! Times are the entry's own (the machine's for an ordered entry, the
//! sender's otherwise), by this machine's clock and time zone.

use super::Chat;
use super::words::{self, Mark, Run};
use yori_client::chat::DeviceKey;
use yori_client::history::words::Local;
use yori_client::session_chat::{Entry, Happened, MessageNumber, Placed, shown};

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// A day's heading: "TODAY", "YESTERDAY", "WEDNESDAY 11 NOVEMBER 2026".
    Day(String),
    /// A line between messages, centred, with its mark.
    Line {
        /// Its words.
        runs: Vec<Run>,
        /// The mark before it.
        mark: Mark,
    },
    /// Messages of one sender in a row.
    Group(Group),
}

/// Messages of one sender, one after another on one day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The person's own, drawn on the right as "you".
    pub mine: bool,
    /// Who sent them, as drawn.
    pub who: Face,
    /// The first message, by its number: its sender's person card is what
    /// the group's avatar opens, drawn at the group. `None` for the
    /// person's own messages being sent.
    pub first: Option<MessageNumber>,
    /// The first one's time: "14:02".
    pub time: String,
    /// The terminal the first was sent from, by its title (shown).
    pub terminal: Option<String>,
    /// Each message.
    pub bubbles: Vec<Bubble>,
}

/// One message's bubble.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bubble {
    /// What it says, safe to show (`session_chat::shown`).
    pub text: String,
    /// The same as runs, its `http(s)://` addresses links.
    pub runs: Vec<Run>,
    /// What's said under it: not sent, maybe not sent, sending.
    pub note: Option<&'static str>,
    /// The note is a warning (not sent, maybe not sent).
    pub warn: bool,
}

/// How a sender is drawn: their name, initials and colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// Their name ("you" for the person's own).
    pub name: String,
    /// Their initials.
    pub initials: String,
    /// Their colour: an entry of the theme's member colours.
    pub colour: usize,
}

/// How the rows name and draw devices.
pub struct Naming<'a> {
    /// A device in a line: its name and fingerprint.
    pub who: &'a dyn Fn(&DeviceKey) -> Vec<Run>,
    /// A sender's face.
    pub face: &'a dyn Fn(&DeviceKey) -> Face,
    /// The session's name.
    pub session: &'a str,
    /// Now, by this machine's clock (ms since 1970): which day is today.
    pub now: u64,
}

/// The rows of `chat`, top to bottom.
pub fn rows(chat: &Chat, naming: &Naming) -> Vec<Row> {
    let mut out = Vec::new();
    if chat.entries_let_go() {
        let words = format!("Earlier messages are kept: `yori chat {}` reads them all", naming.session);
        out.push(Row::Line { runs: words::plain(words), mark: Mark::Dots });
    }
    let mut day = None;
    for entry in chat.entries() {
        let local = Local::of(when(entry));
        if day != Some(local.date()) {
            day = Some(local.date());
            out.push(Row::Day(day_heading(&local, naming.now)));
        }
        push_entry(&mut out, chat, entry, naming, &local);
    }
    push_sending(&mut out, chat, naming);
    if let Some(words) = chat.status.as_ref().and_then(|s| s.restarted).and_then(words::restart_waiting) {
        out.push(Row::Line { runs: words::plain(words), mark: Mark::None });
    }
    if chat.refused > 0 {
        let words = "Something the machine passed didn't prove itself and was left out";
        out.push(Row::Line { runs: words::plain(words), mark: Mark::Dots });
    }
    out.extend(chat.replaced.iter().map(|words| Row::Line { runs: words::plain(words.as_str()), mark: Mark::Dots }));
    out
}

/// An entry's time: the machine's for an ordered one, else its sender's.
pub fn when(entry: &Entry) -> u64 {
    match (&entry.what, entry.placed) {
        (_, Placed::Ordered { at, .. }) => at,
        (
            Happened::Message { sent_at, .. }
            | Happened::NotSent { sent_at, .. }
            | Happened::MaybeNotSent { sent_at, .. },
            _,
        ) => *sent_at,
        _ => 0,
    }
}

fn day_heading(local: &Local, now: u64) -> String {
    let today = Local::of(now).date();
    let yesterday = Local::of(now.saturating_sub(24 * 60 * 60 * 1000)).date();
    match local.date() {
        d if d == today => "TODAY".into(),
        d if d == yesterday => "YESTERDAY".into(),
        _ => local.day_heading().to_uppercase(),
    }
}

fn push_entry(out: &mut Vec<Row>, chat: &Chat, entry: &Entry, naming: &Naming, local: &Local) {
    if let Some((runs, mark)) = words::line(&entry.what, naming.who) {
        out.push(Row::Line { runs, mark });
        return;
    }
    let (number, text, terminal, note) = match &entry.what {
        Happened::Message { number, text, terminal, .. } => (number, text, terminal, None),
        Happened::NotSent { number, text, terminal, .. } => (number, text, terminal, Some(words::NOT_SENT)),
        Happened::MaybeNotSent { number, text, terminal, .. } => (number, text, terminal, Some(words::MAYBE_NOT_SENT)),
        _ => return,
    };
    let sender = number.sender;
    let bubble = bubble(shown(text), note, note.is_some());
    let mine = chat.is_this_home(&sender);
    let face = if mine { Face { name: "you".into(), ..(naming.face)(&sender) } } else { (naming.face)(&sender) };
    if let Some(Row::Group(group)) = out.last_mut()
        && group.who == face
        && group.mine == mine
    {
        group.bubbles.push(bubble);
        return;
    }
    let terminal = terminal.as_deref().map(|t| shown(t).replace('\n', " "));
    out.push(Row::Group(Group {
        mine,
        who: face,
        first: Some(number.clone()),
        time: local.time(),
        terminal,
        bubbles: vec![bubble],
    }));
}

/// The messages being sent, the person's own, at the end.
fn push_sending(out: &mut Vec<Row>, chat: &Chat, naming: &Naming) {
    let Some(this) = chat.names.as_ref().map(|n| n.this_home()) else { return };
    for sending in &chat.sending {
        let bubble = bubble(shown(&sending.text), Some(words::SENDING), false);
        match out.last_mut() {
            Some(Row::Group(group)) if group.mine => group.bubbles.push(bubble),
            _ => {
                let who = Face { name: "you".into(), ..(naming.face)(&this) };
                let time = Local::of(naming.now).time();
                out.push(Row::Group(Group {
                    mine: true,
                    who,
                    first: None,
                    time,
                    terminal: None,
                    bubbles: vec![bubble],
                }));
            }
        }
    }
}

/// A bubble of `text`, `note` under it (a warning when `warn`).
fn bubble(text: String, note: Option<&'static str>, warn: bool) -> Bubble {
    Bubble { runs: words::linked(&text), text, note, warn }
}
