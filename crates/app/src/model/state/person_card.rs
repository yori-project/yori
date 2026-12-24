//! The window's person card, or "+N"'s list, as `state` says it.

use super::super::person_card::{Controls, Open, Stage};
use super::super::presence::called;
use super::super::share::Removing;
use super::super::workspace::Workspace;
use crate::language::Said;
use serde_json::{Value, json};

/// `person_card`: null while nothing is open; `{"list": {"people": […]}}`
/// for "+N"'s list; else `{"card": {…}}`, null once whom it is of isn't
/// drawn at its place.
pub(super) fn person_card_json(w: &Workspace) -> Value {
    match &w.win().person_card {
        None => Value::Null,
        Some(Open::List { more }) => {
            let people: Vec<Value> = w
                .more_people(more)
                .iter()
                .map(|(_, a)| {
                    json!({
                        "name": w.languages.show(&called(&a.name)).text(),
                        "fingerprint": a.key.map(|k| k.to_string().replace(' ', "")),
                        "colour": a.colour,
                        "initials": a.initials,
                        "you": a.you,
                    })
                })
                .collect();
            json!({"list": {"people": people}})
        }
        Some(Open::Card(card)) => json!({"card": card_json(w, card)}),
    }
}

/// One person's card: whom, what it says, and its controls.
fn card_json(w: &Workspace, card: &super::super::person_card::PersonCard) -> Value {
    let Some((drawn, shown)) = w.person_card_shown() else { return Value::Null };
    let says = |said: &Said| w.languages.show(said).text().to_string();
    let controls = match &shown.controls {
        Controls::None => Value::Null,
        Controls::Member { role, dimmed } => json!({
            "role": format!("{role:?}").to_lowercase(),
            "changing": matches!(card.stage, Stage::Changing { .. }),
            "asking": match &card.stage {
                Stage::Asking(preview) => {
                    let removing = Removing { who: drawn.key.to_string(), preview: (**preview).clone() };
                    Some(says(&removing.text(&shown.session).into()))
                }
                _ => None,
            },
            "removing": matches!(card.stage, Stage::Previewing { .. } | Stage::Removing { .. }),
            "dimmed": dimmed.as_ref().map(says),
        }),
    };
    let machine_name = w.machines.get(&drawn.machine).map(|m| m.name.clone());
    json!({
        "machine": drawn.machine.as_str(),
        "machine_name": machine_name,
        "session": drawn.session.as_str(),
        "session_name": shown.session,
        "fingerprint": drawn.key.to_string().replace(' ', ""),
        "you": drawn.you,
        "owners": drawn.owners,
        "name": says(&shown.name),
        "initials": shown.initials,
        "colour": shown.colour,
        "line": says(&shown.line),
        "key": says(&shown.key),
        "controls": controls,
        "said": card.said.as_ref().map(says),
    })
}
