//! Forwards as the automation socket's `state` says them (client.md,
//! "Automation surface"): those this device's daemon holds, as it told
//! them, and what each machine's card last said of one.

use super::forward_text;
use crate::language::Languages;
use crate::model::machines::MachineId;
use crate::model::workspace::Workspace;
use serde_json::{Value, json};

/// `state`'s `forwards`: whether the daemon has told them, each one held
/// (its machine by id and name, its port there and here, whether anything
/// listens there, its words), and what each card said last.
pub fn forwards_json(w: &Workspace) -> Value {
    let forwards = &w.machines.forwards;
    let list: Vec<Value> = forwards
        .list()
        .iter()
        .map(|f| {
            let machine = MachineId::of(&f.fingerprint);
            let name = w.machines.get(&machine).map_or(f.machine.as_str(), |m| m.name.as_str());
            json!({
                "machine": machine.as_str(),
                "machine_name": name,
                "port": f.port,
                "local": f.local,
                "listening": f.listening,
                "text": forward_text(f),
            })
        })
        .collect();
    let said: Vec<Value> = w
        .machine_settings
        .cards
        .iter()
        .filter_map(|(machine, card)| {
            let said = card.forward.as_ref()?;
            let name = w.machines.get(machine).map(|m| m.name.as_str());
            Some(json!({"machine": machine.as_str(), "machine_name": name, "text": Languages::english(&said.text), "refused": said.refused}))
        })
        .collect();
    json!({"told": forwards.told.is_some(), "list": list, "said": said})
}
