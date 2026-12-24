//! What waits for the person in a chat, as cards at the end of its list: an
//! offered welcome to accept, a stuck chat to drop (an owner's, once it has
//! waited an hour), each waiting device to add (an owner's, in the chat); and
//! the banner above the composer. Deciding only: the panel draws them, and
//! `state` says them.

use super::panel::Hit;
use super::words::{self, Words};
use super::{Asking, Chat, Watch};
use crate::language::messages::{chat as says, panes};
use crate::language::{Message, Said};
use yori_client::session_chat::Standing;

/// A card: its words and its buttons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// What it says.
    pub words: Words,
    /// Its buttons, the first the main one.
    pub buttons: Vec<Button>,
}

/// A card's button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    /// Its label ("Adding…" while its request is under way).
    pub label: Message,
    /// What a click on it is.
    pub hit: Hit,
    /// The main one, in the accent.
    pub primary: bool,
}

/// Where the chat is, for its cards' and banner's words.
pub struct Here<'a> {
    /// The session's name.
    pub session: &'a str,
    /// Its machine's name.
    pub machine: &'a str,
    /// This home is an owner of that machine, as the session's listing says.
    pub owner: bool,
}

/// The cards `chat` shows, in order.
pub fn cards(chat: &Chat, here: &Here) -> Vec<Card> {
    let (Some(names), Some(standing)) = (&chat.names, chat.standing()) else { return Vec::new() };
    let mut out = Vec::new();
    let asking = |a: Asking, doing: Message, label: Message| if chat.asking == Some(a) { doing } else { label };
    match standing {
        Standing::Offered { by, the_machine } => out.push(Card {
            words: words::offer(&names.of_device(&by), the_machine, here.owner, here.machine),
            buttons: vec![Button {
                label: asking(Asking::Accept(by), says::accepting(), says::accept()),
                hit: Hit::Accept(by),
                primary: true,
            }],
        }),
        Standing::MachineWaits { why, waited } if here.owner => {
            if let Some(offer) = words::drop_offer(why, waited, here.machine) {
                out.push(Card {
                    words: words::plain(offer),
                    buttons: vec![Button {
                        label: asking(Asking::Drop, says::dropping(), says::drop()),
                        hit: Hit::Drop,
                        primary: true,
                    }],
                });
            }
        }
        _ => {}
    }
    if chat.may_add(here.owner) {
        for device in chat.waiting_cards() {
            let label = asking(Asking::Add(device), says::adding(), says::add_to_chat());
            out.push(Card {
                words: words::waiting(&names.of_device(&device)),
                buttons: vec![
                    Button { label, hit: Hit::Add(device), primary: true },
                    Button { label: panes::not_now(), hit: Hit::NotNow(device), primary: false },
                ],
            });
        }
    }
    out
}

/// What the amber banner above the composer says now, if anything: the
/// machine not answering, why the chat is over here, or where this home
/// stands when it isn't in the chat (not an offer, nor a stuck chat whose
/// card says it).
pub fn banner(chat: &Chat, here: &Here) -> Option<Said> {
    if chat.away {
        return Some(words::away(here.machine).into());
    }
    if let Watch::Over(why) = &chat.watch {
        return Some(why.clone());
    }
    let standing = chat.standing()?;
    let card_says_it = matches!(standing, Standing::MachineWaits { why, waited } if here.owner && words::drop_offer(why, waited, here.machine).is_some());
    if card_says_it {
        return None;
    }
    words::banner(standing, here.session, here.machine).map(Said::from)
}
