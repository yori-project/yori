//! A chat's entries as the panel lays them out: each
//! day's heading, the lines between messages (who joined and left, a
//! restart, history not passed on), the lines under them (items refused,
//! items a later release kept replaced here), and messages grouped by sender, each
//! group under its sender's name and time, the person's own on the right.
//! Times are the entry's own (the machine's for an ordered entry, the
//! sender's otherwise), by this machine's clock and time zone.

use super::Chat;
use super::words::{self, Mark, Run, Words};
use crate::language::messages::{chat as says, panes};
use crate::language::{Message, Said, Theirs};
use crate::model::dates;
use yori_client::chat::DeviceKey;
use yori_client::history::words::Local;
use yori_client::session_chat::{Entry, Happened, MessageNumber, Placed, shown};

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// A day's heading: "Today", "Yesterday", "Wednesday 11 November 2026".
    Day(Message),
    /// A line between messages, centred, with its mark.
    Line {
        /// Its words.
        words: Words,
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

impl Group {
    /// What the group is headed: "you", or its sender's name.
    pub fn called(&self) -> Said {
        if self.mine { panes::you().into() } else { Theirs::name(&self.who.name).into() }
    }
}

/// One message's bubble.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bubble {
    /// What it says, safe to show (`session_chat::shown`).
    pub text: String,
    /// The same as runs, its `http(s)://` addresses links.
    pub runs: Vec<Run>,
    /// What's said under it: not sent, maybe not sent, sending.
    pub note: Option<Message>,
    /// The note is a warning (not sent, maybe not sent).
    pub warn: bool,
}

/// How a sender is drawn: their name, initials and colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// Their name.
    pub name: String,
    /// Their initials.
    pub initials: String,
    /// Their colour: an entry of the theme's member colours.
    pub colour: usize,
}

/// How the rows name and draw devices.
pub struct Naming<'a> {
    /// What this home calls a device.
    pub who: words::Who<'a>,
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
        let command = Theirs::code(format!("yori chat {}", naming.session));
        out.push(Row::Line { words: words::plain(says::earlier_kept(command)), mark: Mark::Dots });
    }
    let mut day = None;
    for entry in chat.entries() {
        let local = Local::of(when(entry));
        if day != Some(local.date()) {
            day = Some(local.date());
            out.push(Row::Day(dates::day(&local, naming.now)));
        }
        push_entry(&mut out, chat, entry, naming, &local);
    }
    push_sending(&mut out, chat, naming);
    if let Some(words) = chat.status.as_ref().and_then(|s| s.restarted).and_then(words::restart_waiting) {
        out.push(Row::Line { words: words::plain(words), mark: Mark::None });
    }
    if chat.refused > 0 {
        out.push(Row::Line { words: words::plain(says::left_out()), mark: Mark::Dots });
    }
    out.extend(chat.replaced.iter().map(|words| Row::Line { words: words::plain(words.clone()), mark: Mark::Dots }));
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

fn push_entry(out: &mut Vec<Row>, chat: &Chat, entry: &Entry, naming: &Naming, local: &Local) {
    if let Some((words, mark)) = words::line(&entry.what, naming.who) {
        out.push(Row::Line { words, mark });
        return;
    }
    let (number, text, terminal, note) = match &entry.what {
        Happened::Message { number, text, terminal, .. } => (number, text, terminal, None),
        Happened::NotSent { number, text, terminal, .. } => (number, text, terminal, Some(says::not_sent())),
        Happened::MaybeNotSent { number, text, terminal, .. } => (number, text, terminal, Some(says::maybe_not_sent())),
        _ => return,
    };
    let sender = number.sender;
    let warn = note.is_some();
    let bubble = bubble(shown(text), note, warn);
    let mine = chat.is_this_home(&sender);
    let face = (naming.face)(&sender);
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
        let bubble = bubble(shown(&sending.text), Some(says::sending()), false);
        match out.last_mut() {
            Some(Row::Group(group)) if group.mine => group.bubbles.push(bubble),
            _ => {
                let who = (naming.face)(&this);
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
fn bubble(text: String, note: Option<Message>, warn: bool) -> Bubble {
    Bubble { runs: words::linked(&text), text, note, warn }
}
