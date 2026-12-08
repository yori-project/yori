//! A machine waiting nearby as Add a machine lists it: every daemon announces
//! itself while it listens, so one this home has paired already is listed too,
//! marked so, with nothing to add.

use super::NearbyMachine;
use crate::model::machines::MachineId;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// A machine waiting nearby, as the list shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NearbyRow<'a> {
    /// What it announced.
    pub machine: &'a NearbyMachine,
    /// This home has paired it already: listed with "paired", no Add.
    pub paired: bool,
}

/// `machines` as the list shows them: those not among `paired` first (the
/// ones that can be added), then the paired, each in the order found.
pub fn nearby_rows<'a>(machines: &'a [NearbyMachine], paired: &BTreeSet<MachineId>) -> Vec<NearbyRow<'a>> {
    let mut rows: Vec<NearbyRow> = machines
        .iter()
        .map(|machine| NearbyRow { machine, paired: paired.contains(&MachineId::of(&machine.fingerprint)) })
        .collect();
    // Stable: each keeps the order found.
    rows.sort_by_key(|row| row.paired);
    rows
}

/// `state`'s `connect.nearby.machines`: `machines` as the list shows them.
pub fn nearby_json(machines: &[NearbyMachine], paired: &BTreeSet<MachineId>) -> Value {
    let rows = nearby_rows(machines, paired).into_iter().map(|row| {
        json!({
            "name": row.machine.name,
            "fingerprint": row.machine.fingerprint.to_string(),
            "addresses": row.machine.addresses,
            "paired": row.paired,
        })
    });
    Value::Array(rows.collect())
}
