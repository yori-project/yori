//! The chat panel shown, as `state` says it (docs/client.md, "Chat in the
//! app"; the automation socket's): how it shows, where this home stands,
//! its rows, cards, banner, composer and people exactly as drawn, every
//! chat the app opened with its unread count, and the chat buttons on the
//! panes of the tab shown.

use super::super::super::chat::cards::{self, Here};
use super::super::super::chat::people::{Around, Person, people};
use super::super::super::chat::rows::{self, Face, Naming, Row};
use super::super::super::chat::words::{self, Mark};
use super::super::super::chat::{ChatKey, Watch};
use super::super::Workspace;
use crate::language::Said;
use serde_json::{Value, json};
use yori_client::Fingerprint;
use yori_client::chat::DeviceKey;
use yori_client::session_chat::Standing;

impl Workspace {
    /// `key`'s chat's people, with the session's presence and `now` (this
    /// machine's clock, ms since 1970).
    pub fn chat_people(&self, key: &ChatKey, now: u64) -> Vec<Person> {
        let Some(chat) = self.chats.get(key) else { return Vec::new() };
        let listed = self.sessions_of(&key.machine).iter().find(|s| s.id == key.session);
        let here: Vec<Fingerprint> = listed
            .map(|s| super::super::super::presence::session_people(s, &key.machine))
            .unwrap_or_default()
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        let machine = self.chat_machine_name(key);
        people(chat, &Around { machine: (&key.machine, &machine), here: &here, now, owner: self.chat_owner(key) })
    }

    /// `key`'s chat's rows, as drawn.
    pub fn chat_rows(&self, key: &ChatKey, people: &[Person], now: u64) -> Vec<Row> {
        let Some(chat) = self.chats.get(key) else { return Vec::new() };
        let names = chat.names.as_ref();
        let who = |d: &DeviceKey| names.map(|n| n.of_device(d));
        let face = |d: &DeviceKey| face_of(chat.names.as_ref(), people, d);
        let session = self.chat_session_name(key);
        rows::rows(chat, &Naming { who: &who, face: &face, session: &session, now })
    }

    /// Where `key`'s chat is, for its cards' and banner's words.
    pub fn chat_here(&self, key: &ChatKey) -> (String, String, bool) {
        (self.chat_session_name(key), self.chat_machine_name(key), self.chat_owner(key))
    }

    /// `state`'s `chat`: the panel shown (null for none), every chat
    /// opened, and the chat buttons of the tab shown.
    pub fn chat_json(&self, now: u64) -> Value {
        let chats: Vec<Value> = self
            .chats
            .iter()
            .map(|(k, c)| {
                json!({
                    "machine": k.machine.as_str(),
                    "session": k.session.as_str(),
                    "session_name": self.chat_session_name(k),
                    "unread": c.unread(),
                    "standing": c.standing().map(standing_word),
                    "watch": self.watch_json(&c.watch),
                })
            })
            .collect();
        json!({ "shown": self.chat_shown_json(now), "chats": chats, "buttons": self.chat_buttons_json() })
    }

    /// Each pane of the tab shown whose bar has a chat button, with it.
    fn chat_buttons_json(&self) -> Vec<Value> {
        let panes = self.layout.active().map(|t| t.root.panes()).unwrap_or_default();
        let buttons = panes.into_iter().filter_map(|id| Some((id, self.panes.get(&id)?)));
        buttons
            .filter_map(|(id, pane)| {
                let button = self.chat_button(pane)?;
                Some(json!({
                    "pane": id.to_string(),
                    "session": pane.session.as_ref().map(|s| s.as_str()),
                    "unread": button.unread,
                    "pressed": button.pressed,
                }))
            })
            .collect()
    }

    fn watch_json(&self, watch: &Watch) -> Value {
        match watch {
            Watch::Opening => "opening".into(),
            Watch::Open => "open".into(),
            Watch::Over(why) => json!({ "over": self.languages.show(why).text() }),
        }
    }

    fn chat_shown_json(&self, now: u64) -> Value {
        let Some((key, panel)) = self.chat_shown() else { return Value::Null };
        let Some(chat) = self.chats.get(&key) else { return Value::Null };
        let people = self.chat_people(&key, now);
        let (session, machine, owner) = self.chat_here(&key);
        let here = Here { session: &session, machine: &machine, owner };
        let says = |said: Said| self.languages.show(&said).text().to_string();
        json!({
            "machine": key.machine.as_str(),
            "session": key.session.as_str(),
            "session_name": session,
            "shows": panel.shows.as_str(),
            "view": panel.view.as_str(),
            "typing": self.chat_typing(),
            "at_newest": panel.at_newest(),
            "standing": chat.standing().map(standing_word),
            "watch": self.watch_json(&chat.watch),
            "can_write": chat.can_write(),
            "away": chat.away,
            "up_to_date": chat.up_to_date,
            "unread": chat.unread(),
            "banner": cards::banner(chat, &here).map(&says),
            "hint": says(words::hint(chat, &session, &machine).into()),
            "composer": chat.composer.text(),
            "said": chat.said.clone().map(&says),
            "card_said": chat.card_said.clone().map(&says),
            "rows": self.chat_rows(&key, &people, now).iter().map(|row| row_json(row, &says)).collect::<Vec<_>>(),
            "cards": cards::cards(chat, &here).iter().map(|c| json!({
                "words": says(c.words.said.clone()),
                "buttons": c.buttons.iter().map(|b| says(b.label.clone().into())).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "people": people.iter().map(|p| person_json(p, now, &says)).collect::<Vec<_>>(),
        })
    }
}

/// How a sender is drawn: their person's initials and colour, their
/// device's name (its fingerprint where this home names it nothing).
pub fn face_of(names: Option<&yori_client::session_chat::DeviceNames>, people: &[Person], device: &DeviceKey) -> Face {
    let name = names.map(|n| n.of_device(device));
    let called = name.as_ref().and_then(words::name_of).or_else(|| name.as_ref().map(|n| n.fingerprint.short()));
    let person = people.iter().find(|p| p.devices.iter().any(|d| &d.key == device));
    match person {
        Some(p) => {
            Face { name: called.unwrap_or_else(|| p.name.clone()), initials: p.initials.clone(), colour: p.colour }
        }
        None => {
            let called = called.unwrap_or_default();
            let colour = name.map_or(0, |n| super::super::super::presence::pick(&n.fingerprint));
            Face { initials: super::super::super::presence::initial(&called), name: called, colour }
        }
    }
}

fn row_json(row: &Row, says: &dyn Fn(Said) -> String) -> Value {
    match row {
        Row::Day(day) => json!({ "day": says(day.clone().into()) }),
        Row::Line { words, mark } => json!({ "line": says(words.said.clone()), "mark": match mark {
            Mark::None => Value::Null,
            Mark::Lock => "lock".into(),
            Mark::Dots => "dots".into(),
        }}),
        Row::Group(g) => json!({
            "who": says(g.called()),
            "mine": g.mine,
            "time": g.time,
            "terminal": g.terminal,
            "bubbles": g.bubbles.iter().map(|b| json!({ "text": b.text, "note": b.note.clone().map(|note| says(note.into())) })).collect::<Vec<_>>(),
        }),
    }
}

fn person_json(p: &Person, now: u64, says: &dyn Fn(Said) -> String) -> Value {
    json!({
        "name": says(p.called()),
        "you": p.you,
        "role": p.role.map(|r| format!("{r:?}").to_lowercase()),
        "initials": p.initials,
        "devices": p.devices.iter().map(|d| json!({
            "name": words::name_of(&d.name),
            "fingerprint": d.name.fingerprint.hex(),
            "dot": format!("{:?}", d.dot).to_lowercase(),
            "now": words::device_now(&d.now, now).map_or_else(String::new, |now| says(now.into())),
            "add": matches!(d.now, super::super::super::chat::people::Now::Add { .. }),
        })).collect::<Vec<_>>(),
    })
}

/// Where this home stands, as `state` names it (as `yori chat --json`).
fn standing_word(standing: Standing) -> &'static str {
    match standing {
        Standing::Inside => "inside",
        Standing::Waiting => "waiting",
        Standing::Unopened => "unopened",
        Standing::Behind => "behind",
        Standing::Joining => "joining",
        Standing::Offered { the_machine: true, .. } => "offered_by_the_machine",
        Standing::Offered { .. } => "offered",
        Standing::NeedsUpdate => "needs_update",
        Standing::MachineWaits { .. } => "machine_waits",
    }
}
