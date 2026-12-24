//! A session's chat as the app shows it: everything the client crate told of it
//! (`yori_client::session_chat`), what the person is writing and sending,
//! and what they asked of it. Deciding only: the bridge opens the chat and
//! carries out each [`ChatEffect`], and what the chat says comes back as a
//! [`ChatNotice`]. [`rows`] lays its entries out as the panel shows them,
//! [`people`] who is in it, [`words`] what it says in words, [`composer`]
//! the message being written, [`panel`] the panel's state in a window.
//!
//! Nothing here works out what the session's machine knows (D27): where
//! this home stands, who each device is, and how many messages its person
//! hasn't read are the status's, as the machine said.

pub mod cards;
pub mod composer;
mod effect;
mod entries;
pub mod panel;
pub mod people;
pub mod replaced;
pub mod rows;
#[cfg(test)]
mod tests;
pub mod words;

use super::machines::MachineId;
use crate::language::{Message, Said};
use composer::Composer;
pub use effect::{ChatEffect, ChatNotice, Outcome};
use entries::Entries;
pub use entries::MOST as MOST_ENTRIES;
use std::collections::{BTreeMap, BTreeSet};
use yori_client::chat::DeviceKey;
use yori_client::session_chat::{ChatEvent, ChatStatus, DeviceNames, Entry, Happened, Placed, Standing};
use yori_client::{Role, SessionId};

/// A session's chat, by its machine and the session's id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChatKey {
    /// The session's machine, which relays its chat.
    pub machine: MachineId,
    /// The session.
    pub session: SessionId,
}

/// Every chat the app opened, while it runs.
#[derive(Default)]
pub struct Chats {
    by_key: BTreeMap<ChatKey, Chat>,
    /// The machines whose held chats were asked for since each was last
    /// reached ([`ChatEffect::Held`]).
    pub held_asked: BTreeSet<MachineId>,
    /// The machines reached since the app opened (every daemon relays
    /// chat): an owner of one may open a session's chat there.
    pub relaying: BTreeSet<MachineId>,
    /// Which sessions' chats this home holds on each machine, in the
    /// answer's order, once it came (none for an answer that failed): the
    /// app watches none of its own there before it has.
    pub held: BTreeMap<MachineId, Vec<SessionId>>,
    /// The chats the app watched by itself, held or of a session listed
    /// under the rule ([`MOST_OWN`]): a listing never opens one of them
    /// again, and a listed one goes as its session stops meeting the rule.
    pub own: BTreeSet<ChatKey>,
    /// The chats a person opened: always watched, never counted in
    /// [`MOST_OWN`].
    pub by_person: BTreeSet<ChatKey>,
    /// The machines where the app's log said it watches no more by itself.
    pub capped: BTreeSet<MachineId>,
}

/// The most chats the app watches by itself on one machine (those this
/// home holds and those of the sessions the listing gives it, whose watch
/// is opening or open): each takes one of the connection's channels, which
/// its terminals need.
pub const MOST_OWN: usize = 64;

impl Chats {
    /// The chat of `key`, if the app opened it.
    pub fn get(&self, key: &ChatKey) -> Option<&Chat> {
        self.by_key.get(key)
    }

    /// The chat of `key`, to change.
    pub fn get_mut(&mut self, key: &ChatKey) -> Option<&mut Chat> {
        self.by_key.get_mut(key)
    }

    /// The chat of `key`, made (opening) if the app hadn't opened it.
    pub fn entry(&mut self, key: &ChatKey) -> &mut Chat {
        self.by_key.entry(key.clone()).or_default()
    }

    /// Every chat opened, by key.
    pub fn iter(&self) -> impl Iterator<Item = (&ChatKey, &Chat)> {
        self.by_key.iter()
    }

    /// Forget the chats of `machine` (this home forgot it).
    pub fn forget_machine(&mut self, machine: &MachineId) {
        self.by_key.retain(|key, _| &key.machine != machine);
        self.held_asked.remove(machine);
        self.relaying.remove(machine);
        self.held.remove(machine);
        self.own.retain(|key| &key.machine != machine);
        self.by_person.retain(|key| &key.machine != machine);
        self.capped.remove(machine);
    }
}

/// Where the chat's watch is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Watch {
    /// Asked for: nothing told yet.
    Opening,
    /// Telling.
    Open,
    /// Over, and why in words: opened again at a person's word, when its
    /// machine is reached again while its session is listed, or when its
    /// session newly meets the rule the app watches by itself.
    Over(Said),
}

/// A message the person sent, until the machine orders it or says why not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sending {
    /// This app's own number for it.
    pub id: u64,
    /// What it says.
    pub text: String,
}

/// What the person asked of the chat, until it is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asking {
    /// Adding a waiting device.
    Add(DeviceKey),
    /// Accepting an offered welcome.
    Accept(DeviceKey),
    /// Dropping the stuck chat.
    Drop,
}

/// One session's chat as the app has it.
#[derive(Debug)]
pub struct Chat {
    entries: Entries,
    /// Where this home stands and who is in the chat, as last told.
    pub status: Option<ChatStatus>,
    /// The watch.
    pub watch: Watch,
    /// Everything the machine held for this home when it last answered is
    /// told: what comes after is new.
    pub up_to_date: bool,
    /// The machine isn't answering.
    pub away: bool,
    /// How many items the machine passed were refused (didn't prove
    /// themselves): said once under the list.
    pub refused: u64,
    /// A line for each write of this app's that replaced items a later
    /// release kept in the chat's files here, and for each fold of such
    /// writes, in the order told. Few: each such item is replaced once.
    pub replaced: Vec<Message>,
    /// What this home calls each device.
    pub names: Option<DeviceNames>,
    /// The message being written.
    pub composer: Composer,
    /// The messages sent and not answered yet, oldest first.
    pub sending: Vec<Sending>,
    /// Why the last message wasn't sent, under the composer.
    pub said: Option<Said>,
    /// The waiting devices whose card was put away ("Not now").
    pub dismissed: BTreeSet<DeviceKey>,
    /// What the person asked that isn't answered.
    pub asking: Option<Asking>,
    /// Why what the person asked wasn't done, on its card.
    pub card_said: Option<Said>,
    /// The order through which this app last said its person read.
    pub read_said: u64,
    /// A restart (or a rejoin) happened while the app watched, and the
    /// panel hasn't been seen since: the session's row is marked.
    pub restart_unseen: bool,
    next_send: u64,
}

impl Default for Chat {
    fn default() -> Chat {
        Chat {
            entries: Entries::default(),
            status: None,
            watch: Watch::Opening,
            up_to_date: false,
            away: false,
            refused: 0,
            replaced: Vec::new(),
            names: None,
            composer: Composer::default(),
            sending: Vec::new(),
            said: None,
            dismissed: BTreeSet::new(),
            asking: None,
            card_said: None,
            read_said: 0,
            restart_unseen: false,
            next_send: 0,
        }
    }
}

impl Chat {
    /// The chat is opened again: what the last watch told is kept until
    /// the new one tells it again; what it was doing is over.
    pub fn reopen(&mut self) {
        self.watch = Watch::Opening;
        self.up_to_date = false;
        self.away = false;
        self.asking = None;
        self.read_said = 0;
    }

    /// What the chat told: a message someone else sent that is new
    /// (the chat was up to date before it), for a notification.
    pub fn heard(&mut self, event: ChatEvent) -> Option<Entry> {
        if !matches!(event, ChatEvent::Ended(_) | ChatEvent::Failed(_)) {
            self.watch = Watch::Open;
        }
        match event {
            ChatEvent::Status(status) => self.status_heard(status),
            ChatEvent::Kept(entry) => return self.kept(entry),
            ChatEvent::Refused(_) => self.refused += 1,
            ChatEvent::AddGivenUp { .. } => {}
            ChatEvent::Replaced(replaced) => self.replaced.push(replaced::line(&replaced)),
            ChatEvent::UpToDate => self.up_to_date = true,
            ChatEvent::Away => {
                self.away = true;
                self.up_to_date = false;
            }
            ChatEvent::Ended(end) => self.over(words::end(&end)),
            ChatEvent::Failed(failure) => self.over(words::failure(&failure)),
        }
        None
    }

    fn status_heard(&mut self, status: ChatStatus) {
        self.away = false;
        let restarted_now = status.restarted.is_some() && self.status.as_ref().is_some_and(|s| s.restarted.is_none());
        self.restart_unseen |= restarted_now;
        self.status = Some(status);
    }

    fn kept(&mut self, entry: Entry) -> Option<Entry> {
        let new = self.up_to_date;
        if new && matches!(entry.what, Happened::Restarted { .. } | Happened::LetInAgain { .. }) {
            self.restart_unseen = true;
        }
        let from_another =
            matches!(&entry.what, Happened::Message { number, .. } if !self.is_this_person(&number.sender));
        self.entries.keep(entry.clone());
        (new && from_another && matches!(entry.placed, Placed::Ordered { .. })).then_some(entry)
    }

    fn over(&mut self, why: Message) {
        self.watch = Watch::Over(why.into());
        self.away = false;
        self.asking = None;
    }

    /// Whether `device` is this home's own.
    pub fn is_this_home(&self, device: &DeviceKey) -> bool {
        self.names.as_ref().is_some_and(|n| &n.this_home() == device)
    }

    /// Whether `device` is this person's: this home, or, where this home is
    /// an owner's, any owner's device, as an owner is one person. The
    /// machine's unread count leaves out the same messages.
    fn is_this_person(&self, device: &DeviceKey) -> bool {
        let Some(names) = &self.names else { return false };
        let owner = |of: &DeviceKey| {
            let roles = self.status.iter().flat_map(|status| &status.roles);
            roles.into_iter().any(|(key, role)| key == of && *role == Role::Owner)
        };
        let this = names.this_home();
        *device == this || (owner(device) && owner(&this))
    }

    /// The entries, in the order they are shown.
    pub fn entries(&self) -> &[Entry] {
        self.entries.list()
    }

    /// Earlier entries were let go to keep the list bounded.
    pub fn entries_let_go(&self) -> bool {
        self.entries.let_go()
    }

    /// The newest order the machine gave an entry here (0 for none).
    pub fn newest_order(&self) -> u64 {
        let order = |e: &Entry| if let Placed::Ordered { order, .. } = e.placed { Some(order) } else { None };
        self.entries().iter().filter_map(order).max().unwrap_or(0)
    }

    /// The count on the session's row: the machine's unread count, and one
    /// for a restart not seen yet.
    pub fn unread(&self) -> u64 {
        self.status.as_ref().map_or(0, |s| s.unread) + u64::from(self.restart_unseen)
    }

    /// Where this home stands, once told.
    pub fn standing(&self) -> Option<Standing> {
        self.status.as_ref().map(|s| s.standing)
    }

    /// Whether a message may be sent now: in the chat, the machine
    /// answering, the watch open.
    pub fn can_write(&self) -> bool {
        self.watch == Watch::Open && !self.away && self.standing() == Some(Standing::Inside)
    }

    /// The composer's text, to send: shown at once as being sent; nothing
    /// when nothing but blanks is written. Why it can't be sent instead (too
    /// long, or the chat not open to it).
    pub fn send(&mut self) -> Result<Option<Sending>, Said> {
        if self.composer.is_blank() {
            return Ok(None);
        }
        if !self.can_write() {
            return Err(words::cant_write(self).into());
        }
        if self.composer.text().len() > composer::MOST_SENT {
            return Err(words::too_long().into());
        }
        self.next_send += 1;
        let sending = Sending { id: self.next_send, text: self.composer.take() };
        self.sending.push(sending.clone());
        self.said = None;
        Ok(Some(sending))
    }

    /// The machine answered message `id`: ordered (its kept entry shows
    /// it), or not sent, its text put back for the person to try again.
    pub fn sent(&mut self, id: u64, outcome: Result<(), Said>) {
        let Some(at) = self.sending.iter().position(|s| s.id == id) else { return };
        match outcome {
            Ok(()) => {
                self.sending.remove(at);
            }
            Err(why) => {
                let sending = self.sending.remove(at);
                self.composer.put_back(&sending.text);
                self.said = Some(why);
            }
        }
    }

    /// What the person asked was answered: done, or why not on its card.
    pub fn answered(&mut self, outcome: Result<(), Said>) {
        self.asking = None;
        self.card_said = outcome.err();
    }

    /// The waiting devices this home shows a card for: those its client
    /// doesn't add by itself and the person didn't put away.
    pub fn waiting_cards(&self) -> Vec<DeviceKey> {
        let Some(status) = &self.status else { return Vec::new() };
        status.waiting.iter().filter(|d| !status.adding.contains(d) && !self.dismissed.contains(*d)).copied().collect()
    }

    /// Put away the card of waiting device `device` ("Not now").
    pub fn not_now(&mut self, device: DeviceKey) {
        self.dismissed.insert(device);
    }

    /// Cards put away for devices that no longer wait come back the next
    /// time they wait.
    pub fn settle_dismissed(&mut self) {
        let waiting: BTreeSet<DeviceKey> = self.status.iter().flat_map(|s| s.waiting.iter().copied()).collect();
        self.dismissed.retain(|d| waiting.contains(d));
    }
}
