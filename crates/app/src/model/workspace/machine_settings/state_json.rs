//! The Machines section as the app's state reports it (`settings.machines`):
//! each card as drawn, with what it says.

use super::super::Workspace;
use super::update::{app_version, version_shown};
use super::{CardLine, CardState, Foot, RelayNote, foot, gives, grouped, relay_row};
use crate::language::Languages;
use crate::model::machines::{FilesShown, MachineView};
use yori_client::Build;

impl Workspace {
    /// The Machines section for `state` (`settings.machines`): this
    /// machine, then each card as drawn, with what it says, the field
    /// being typed in and the question asked.
    pub fn machine_settings_json(&self, now: std::time::SystemTime) -> serde_json::Value {
        use serde_json::json;
        let local = self.machines.local();
        let cards: Vec<serde_json::Value> = self.machine_cards().iter().map(|m| self.card_json(m, now)).collect();
        let typing = self.machine_settings.typing.as_ref().map(|t| {
            json!({
                "machine": t.machine.as_str(),
                "field": t.field.as_str(),
                "text": t.text,
                "saving": t.saving,
                "elsewhere": t.elsewhere,
            })
        });
        let this_card = self.machine_settings.cards.get(&local.id).cloned().unwrap_or_default();
        json!({
            "app": {
                "version": app_version(),
                "compared_as": self.compared_as(),
                "shown": version_shown(app_version()),
                "updating": self.updating_this_machine_for_all(),
                "said": self.machine_settings.all_said.as_ref().map(|s| json!({"text": Languages::english(&s.text), "refused": s.refused})),
            },
            "this": {
                "name": local.name,
                "fingerprint": grouped(&local.id),
                "version": self.version_json(local, &this_card, now),
                "home_relay": home_relay_json(local, &this_card),
            },
            "cards": cards,
            // This machine's own relay, and the warning open.
            "this_relay": self.machines.this_relay,
            "relay_warning": self.machine_settings.relay_warning.as_ref().map(|m| m.as_str()),
            "typing": typing,
            "scroll": self.machine_settings.scroll,
        })
    }

    fn card_json(&self, m: &MachineView, now: std::time::SystemTime) -> serde_json::Value {
        use serde_json::json;
        let said = |s: &Option<CardLine>| {
            s.as_ref().map(|s| json!({"text": Languages::english(&s.text), "refused": s.refused}))
        };
        let card = self.machine_settings.cards.get(&m.id).cloned().unwrap_or_default();
        let offers: Vec<&str> = match foot(m) {
            Foot::Remove => vec!["remove"],
            Foot::Leave => vec!["leave"],
            Foot::LeaveOrRemoveAnyway => vec!["leave", "remove-anyway"],
        };
        json!({
            "id": m.id.as_str(),
            "name": m.name,
            "state": m.shown_reach().word(),
            "meta": m.meta(now).map(|said| self.languages.show(&said).text().to_string()).unwrap_or_default(),
            "starred": self.machines.starred().id == m.id,
            "fingerprint": grouped(&m.id),
            "addresses": m.addresses,
            "gives": gives(m),
            "ssh": m.ssh.as_ref().map(|s| json!({"address": s.address, "port": s.port})),
            "offers": offers,
            "said": {
                "name": said(&card.name),
                "ssh": said(&card.ssh),
                "home_relay": said(&card.home_relay),
                "foot": said(&card.foot),
            },
            "asking": card.asking.map(|q| json!({"question": q.as_str(), "text": self.card_question(&m.id, q), "confirm": q.confirm()})),
            "removing": card.removing,
            "copied": card.copied,
            "version": self.version_json(m, &card, now),
            "path": self.languages.show(&m.words(now)).text(),
            "home_relay": home_relay_json(m, &card),
            "relay": relay_json(m, &card),
        })
    }

    /// A card's version, as `state` says it: what it runs,
    /// how that compares with this machine, what it offers, and how the
    /// last update went.
    fn version_json(&self, m: &MachineView, card: &CardState, now: std::time::SystemTime) -> serde_json::Value {
        use serde_json::json;
        let compared = self.compared(m);
        let mut offers = Vec::new();
        if self.offers_match(m) {
            offers.push("match");
        }
        if card.updating.is_none() && self.can_update(m).is_ok() {
            offers.push("version");
        }
        json!({
            "runs": m.build().map(|b| &b.release),
            "shown": m.build().map(Build::shown),
            "compared": compared.as_str(),
            "offers": offers,
            "why_not": self.can_update(m).err().map(|why| Languages::english(&why)),
            "updating": card.updating.is_some(),
            "said": card.update.as_ref().map(|s| json!({"text": Languages::english(&s.text), "refused": s.refused})),
            "files_not_read": files_json(m, now),
        })
    }
}

/// The files a card says its daemon didn't read, as drawn under its
/// version: `null` for none shown; as last seen, under its `heading`.
fn files_json(m: &MachineView, now: std::time::SystemTime) -> serde_json::Value {
    use serde_json::json;
    match m.files_shown() {
        None => serde_json::Value::Null,
        Some(FilesShown::Now(lines)) => json!({"lines": lines, "as_last_seen": null}),
        Some(FilesShown::AsLastSeen(lines)) => {
            json!({"lines": lines, "as_last_seen": {"heading": m.files_as_last_seen(now)}})
        }
    }
}

/// A card's "Reach from anywhere", as drawn.
fn relay_json(m: &MachineView, card: &CardState) -> serde_json::Value {
    use serde_json::json;
    let row = relay_row(m);
    let note = match &card.relay {
        Some(RelayNote::Asking) => json!({"asking": true}),
        Some(RelayNote::Said(said)) => json!({"text": Languages::english(&said.text), "refused": said.refused}),
        None => serde_json::Value::Null,
    };
    json!({
        "switch": row.switch.map(|s| json!({"on": s.on, "enabled": s.enabled, "label": s.label})),
        "help": row.help,
        "warns": row.warns,
        "note": note,
    })
}

/// A card's configured home relay (`network.relay`), as drawn.
fn home_relay_json(m: &MachineView, card: &CardState) -> serde_json::Value {
    use serde_json::json;
    let said = card.home_relay.as_ref().map(|s| json!({"text": Languages::english(&s.text), "refused": s.refused}));
    let (value, custom) = match &m.home_relay {
        Some(Ok(home)) => (Some(home.relay.as_str()), home.custom),
        Some(Err(yori_client::NoRelay::Off)) => (Some("off"), true),
        Some(Err(yori_client::NoRelay::Unnamed)) | None => (None, false),
    };
    json!({
        "value": value,
        "custom": custom,
        "saving": card.home_relay_sending,
        "said": said,
    })
}
