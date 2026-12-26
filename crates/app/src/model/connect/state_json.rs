//! The card as `state` says it.

use super::super::machines::MachineId;
use super::{Added, Asked, Connect, FieldId, Installing, Nearby, Pairing, Run, RunEnd, Stage, nearby_row};
use crate::language::{Languages, Said};
use serde_json::{Value, json};
use std::collections::BTreeSet;

impl Connect {
    /// `state`'s `connect` (scenarios.md, "App people"): every key always
    /// there, `null` or empty when there's nothing. `hosts` are the SSH
    /// hosts not yet added; `paired`, the machines this home has paired.
    pub fn to_json(&self, languages: &Languages, hosts: &[String], paired: &BTreeSet<MachineId>) -> Value {
        let shown = |said: &Said| languages.show(said).text().to_string();
        let code = self.pairing.as_ref().and_then(|p| match &p.stage {
            Stage::Code { code, .. } => Some(code.clone()),
            _ => None,
        });
        json!({
            "card": self.open,
            "shows": self.shows(),
            "page": self.page.id(),
            "nearby": nearby_json(&self.nearby, &shown, paired),
            "hosts": hosts,
            "pairing": self.pairing.as_ref().map(|p| pairing_json(p, &shown)),
            "code": code,
            // Never the password.
            "fields": self
                .fields
                .iter()
                .filter(|(k, _)| **k != FieldId::Password)
                .map(|(k, v)| (k.id().to_string(), json!(v)))
                .collect::<serde_json::Map<_, _>>(),
            "editing": self.editing.map(FieldId::id),
            "suggestions": self.hosts,
            "program": self.yori.as_ref().map(|p| p.display().to_string()),
            "bootstrap": self.bootstrap.as_ref().map(|b| json!({"dest": b.dest, "name": b.name, "command": b.command})),
            "run": self.run.as_ref().map(|run| run.to_json(&shown)),
            "added": self.added.as_ref().map(|added| added_json(added, &shown)),
            "refused": self.refused.as_ref().map(shown),
            "anywhere": self.anywhere_json(languages),
        })
    }
}

/// `connect.nearby`: how looking goes, and the machines listed, each
/// marked if it is paired.
fn nearby_json(n: &Nearby, shown: &impl Fn(&Said) -> String, paired: &BTreeSet<MachineId>) -> Value {
    let state = match (&n.found, n.looking) {
        (Some(Ok(_)), _) => "found",
        (Some(Err(_)), _) => "failed",
        (None, true) => "looking",
        (None, false) => "not-looked",
    };
    json!({
        "state": state,
        "looking": n.looking,
        "told": n.told,
        "lan_off": n.lan_off(),
        "machines": nearby_row::nearby_json(n.machines(), paired),
        "why": n.why().map(shown),
    })
}

/// `connect.pairing`: its kind, with whom, its stage and what the stage holds.
fn pairing_json(p: &Pairing, shown: &impl Fn(&Said) -> String) -> Value {
    let (stage, code, lets_in, answered, peer, end) = match &p.stage {
        Stage::Waiting => ("waiting", None, None, None, false, None),
        Stage::Code { code, lets_in, answered, peer_said_yes, .. } => {
            ("code", Some(code.clone()), Some(shown(lets_in)), *answered, *peer_said_yes, None)
        }
        Stage::Paired(name) => ("paired", None, None, None, false, Some(name.clone())),
        Stage::Failed(why) => ("failed", None, None, None, false, Some(shown(why))),
        Stage::Mismatch(_) => ("mismatch", None, None, Some(false), false, None),
    };
    json!({
        "kind": p.kind.id(),
        "with": p.with(),
        "stage": stage,
        "code": code,
        "lets_in": lets_in,
        "answered": answered,
        "peer_said_yes": peer,
        "paired": if stage == "paired" { end.clone() } else { None },
        "why": if stage == "failed" { end } else { None },
        "note": p.note.as_ref().map(shown),
    })
}

/// `connect.added`: a pasted key being added, added, or why not.
fn added_json(a: &Added, shown: &impl Fn(&Said) -> String) -> Value {
    match a {
        Added::Adding => json!({"state": "adding", "text": null}),
        Added::Done(t) => json!({"state": "done", "text": shown(t)}),
        Added::Failed(t) => json!({"state": "failed", "text": shown(t)}),
    }
}

impl Run {
    /// `state`'s `connect.run`.
    fn to_json(&self, shown: &impl Fn(&Said) -> String) -> Value {
        let state = match &self.end {
            None => "running",
            Some(RunEnd::Done { .. }) => "done",
            Some(RunEnd::Failed { .. }) => "failed",
        };
        let (done, failed) = match &self.end {
            Some(RunEnd::Done { name, result, rtt_ms, warning }) => (
                json!({"name": name, "result": result, "rtt_ms": rtt_ms, "warning": warning.as_ref().map(shown)}),
                Value::Null,
            ),
            Some(RunEnd::Failed { why, said, undone }) => {
                (Value::Null, json!({"why": why.as_ref().map(shown), "said": shown(said), "undone": undone}))
            }
            None => (Value::Null, Value::Null),
        };
        let exit_code = match &self.exited {
            Some(Installing::Done) => Some(0),
            Some(Installing::Failed(code, _)) => *code,
            _ => None,
        };
        json!({
            "dest": self.dest,
            "name": self.name,
            "pane": self.pane.to_string(),
            "state": state,
            "reaching": self.reaching(),
            "steps": self.steps().into_iter().map(|s| json!({
                "step": s.step.id(),
                "label": shown(&s.label.into()),
                "state": s.state.id(),
                "detail": s.detail,
            })).collect::<Vec<_>>(),
            "summary": self.summary,
            "plan": self.kind.as_ref().map(|k| json!({"kind": k, "items": self.plan, "note": self.note})),
            "question": self.question.as_ref().map(|(q, text)| json!({"id": q.id(), "text": text})),
            // What ssh asks for, its prompt only.
            "asks": self.asks,
            "auto": self.auto,
            "answering": self.answering.map(Asked::id),
            "done": done,
            "failed": failed,
            "exit_code": exit_code,
            "events": self.file.is_some(),
        })
    }
}
