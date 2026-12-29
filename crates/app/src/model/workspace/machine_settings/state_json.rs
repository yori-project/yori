//! The Machines section as the app's state reports it (`settings.machines`):
//! each card as drawn, with what it says.

use super::super::Workspace;
use super::update::{app_version, version_shown};
use super::{CardLine, CardState, Foot, RelayNote, foot, gives, grouped, relay_row};
use crate::language::Said;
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
                "said": self.line_json(self.machine_settings.all_said.as_ref()),
            },
            "this": {
                "name": local.name,
                "fingerprint": grouped(&local.id),
                "version": self.version_json(local, &this_card, now),
                "home_relay": self.home_relay_json(local, &this_card),
                "default_folder": self.default_folder_json(local, &this_card),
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
        let said = |line: &Option<CardLine>| self.line_json(line.as_ref());
        let shown = |said: &Said| self.languages.show(said).text().to_string();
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
            "meta": m.meta(now).as_ref().map(shown).unwrap_or_default(),
            "starred": self.machines.starred().id == m.id,
            "fingerprint": grouped(&m.id),
            "addresses": m.addresses,
            "gives": shown(&gives(m)),
            "ssh": m.ssh.as_ref().map(|s| json!({"address": s.address, "port": s.port})),
            "offers": offers,
            "said": {
                "name": said(&card.name),
                "ssh": said(&card.ssh),
                "home_relay": said(&card.home_relay),
                "foot": said(&card.foot),
            },
            "asking": card.asking.map(|q| json!({"question": q.as_str(), "text": self.card_question(&m.id, q).as_ref().map(shown), "confirm": shown(&q.confirm().into())})),
            "removing": card.removing,
            "copied": card.copied,
            "version": self.version_json(m, &card, now),
            "path": self.languages.show(&m.words(now)).text(),
            "home_relay": self.home_relay_json(m, &card),
            "default_folder": self.default_folder_json(m, &card),
            "relay": self.relay_json(m, &card),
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
            "why_not": self.can_update(m).err().map(|why| self.languages.show(&why).text().to_string()),
            "updating": card.updating.is_some(),
            "said": self.line_json(card.update.as_ref()),
            "files_not_read": self.files_json(m, now),
        })
    }

    /// What a card says under one of its parts: its words as drawn, and
    /// whether it was refused.
    fn line_json(&self, line: Option<&CardLine>) -> serde_json::Value {
        line.map_or(
            serde_json::Value::Null,
            |line| serde_json::json!({"text": self.languages.show(&line.text).text(), "refused": line.refused}),
        )
    }

    /// The files a card says its daemon didn't read, as drawn under its
    /// version: `null` for none shown; as last seen, under its `heading`.
    fn files_json(&self, m: &MachineView, now: std::time::SystemTime) -> serde_json::Value {
        use serde_json::json;
        match m.files_shown() {
            None => serde_json::Value::Null,
            Some(FilesShown::Now(lines)) => json!({"lines": lines, "as_last_seen": null}),
            Some(FilesShown::AsLastSeen(lines)) => {
                json!({"lines": lines, "as_last_seen": {"heading": self.languages.show(&m.files_as_last_seen(now)).text()}})
            }
        }
    }

    /// A card's "Reach from anywhere", as drawn.
    fn relay_json(&self, m: &MachineView, card: &CardState) -> serde_json::Value {
        use serde_json::json;
        let row = relay_row(m);
        let shown = |words: Said| self.languages.show(&words).text().to_string();
        let note = match &card.relay {
            Some(RelayNote::Asking) => json!({"asking": true}),
            Some(RelayNote::Said(said)) => self.line_json(Some(said)),
            None => serde_json::Value::Null,
        };
        json!({
            "switch": row.switch.map(|s| json!({"on": s.on, "enabled": s.enabled, "label": shown(s.label)})),
            "help": shown(row.help),
            "warns": row.warns,
            "note": note,
        })
    }

    /// A card's configured home relay (`network.relay`), as drawn.
    fn home_relay_json(&self, m: &MachineView, card: &CardState) -> serde_json::Value {
        use serde_json::json;
        let said = self.line_json(card.home_relay.as_ref());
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

    /// A card's configured default starting folder for the sidebar.
    fn default_folder_json(&self, m: &MachineView, card: &CardState) -> serde_json::Value {
        use serde_json::json;
        let configured = self.default_folder(&m.id);
        json!({
            "value": if configured.is_empty() { serde_json::Value::Null } else { json!(configured) },
            "custom": !configured.is_empty(),
            "said": self.line_json(card.default_folder.as_ref()),
        })
    }
}
