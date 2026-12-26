//! What the model asks of a session's chat, and what comes back: the
//! bridge carries each [`ChatEffect`] out on the client of the session's
//! machine (`bridge::chat`) and says each [`ChatNotice`].

use super::ChatKey;
use crate::model::machines::MachineId;
use yori_client::SessionId;
use yori_client::chat::{DeviceKey, Refusal};
use yori_client::session_chat::{ChatEvent, DeviceNames, NotAccepted, NotAdded, NotSent, Said};

/// What the model asks of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatEffect {
    /// Open the session's chat (`Client::chat`), as this home, telling at
    /// most the last [`super::entries::MOST`] entries kept: a chat opened
    /// before is opened anew.
    Open(ChatKey),
    /// Send `text`, the app's message `id`.
    Send {
        /// The chat.
        key: ChatKey,
        /// The app's own number for it.
        id: u64,
        /// What it says.
        text: String,
    },
    /// Add a waiting device, at the person's word.
    Add {
        /// The chat.
        key: ChatKey,
        /// The device.
        device: DeviceKey,
    },
    /// Accept the welcome offered by `device`, at the person's word.
    Accept {
        /// The chat.
        key: ChatKey,
        /// The device whose welcome it is.
        device: DeviceKey,
    },
    /// Drop the stuck chat, at the person's word.
    Drop(ChatKey),
    /// This person read the chat through the item ordered `through`.
    Read {
        /// The chat.
        key: ChatKey,
        /// The order read through.
        through: u64,
    },
    /// Which sessions of `machine` this home holds a chat of
    /// (`Client::chats_held`): those are opened when the app starts.
    Held(MachineId),
    /// The app's log says this line, once per machine: it watches no more
    /// chats there by itself.
    Capped(String),
}

/// The client's answer to a request, or why it couldn't be asked (the
/// client's error, in its words).
pub type Outcome<T, E> = Result<Result<T, E>, crate::language::Said>;

/// What a chat said.
#[derive(Debug)]
pub enum ChatNotice {
    /// What the chat told.
    Event {
        /// The chat.
        key: ChatKey,
        /// What it told.
        event: ChatEvent,
    },
    /// The chat couldn't be opened, and why in words.
    NotOpened {
        /// The chat.
        key: ChatKey,
        /// Why.
        why: crate::language::Said,
    },
    /// What this home calls each device, read as the chat opened.
    Names {
        /// The chat.
        key: ChatKey,
        /// The names.
        names: DeviceNames,
    },
    /// Message `id` was answered.
    Sent {
        /// The chat.
        key: ChatKey,
        /// The app's own number for it.
        id: u64,
        /// Its answer.
        outcome: Outcome<Said, NotSent>,
    },
    /// An add was answered.
    Added {
        /// The chat.
        key: ChatKey,
        /// Its answer.
        outcome: Outcome<(), NotAdded>,
    },
    /// An acceptance was answered.
    Accepted {
        /// The chat.
        key: ChatKey,
        /// Its answer.
        outcome: Outcome<(), NotAccepted>,
    },
    /// A drop was answered.
    Dropped {
        /// The chat.
        key: ChatKey,
        /// Its answer.
        outcome: Outcome<(), Refusal>,
    },
    /// Which sessions of `machine` this home holds a chat of.
    Held {
        /// The machine.
        machine: MachineId,
        /// Those sessions, or why they couldn't be read.
        sessions: Result<Vec<SessionId>, crate::language::Said>,
    },
}
