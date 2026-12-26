//! What a run makes of each event its `yori connect` writes: where it has
//! got, its plan and question, and how it ended.

use super::plain_why::plain_why;
use super::{Asked, Run, RunEnd, RunEvent, RunStep};
use crate::language::Said;
use yori_client::peer_text;

impl Run {
    /// It has got to `step` (never back).
    fn reached(&mut self, step: RunStep) {
        self.at = self.at.max(step);
    }

    /// One of its events: none once it has ended.
    pub(super) fn heard(&mut self, event: RunEvent) {
        if self.end.is_some() {
            return;
        }
        match event {
            RunEvent::Reaching { .. } | RunEvent::Other => {}
            RunEvent::Looked { summary } => self.looked(&summary),
            RunEvent::Plan { kind, items, note } => self.planned(kind, &items, note),
            RunEvent::Question { id, text } => self.asked(&id, &text),
            RunEvent::Answer { id, yes } => self.answered(&id, yes),
            RunEvent::Step { step, state } => self.stepped(&step, &state),
            RunEvent::Done { result, name, rtt_ms, warning } => self.done(result, name, rtt_ms, warning),
            RunEvent::Failed { why, undone } => self.failed(&why, undone),
        }
    }

    /// It has looked at the machine: what it found, and the go-ahead next.
    fn looked(&mut self, summary: &str) {
        self.summary = Some(peer_text(summary)).filter(|s| !s.trim().is_empty());
        self.reached(RunStep::GoAhead);
    }

    /// Its plan: its kind, its lines and the line after them.
    fn planned(&mut self, kind: String, items: &[String], note: Option<String>) {
        self.reached(RunStep::GoAhead);
        self.kind = Some(kind);
        self.plan = items.iter().map(|i| peer_text(i)).collect();
        self.note = note.map(|n| peer_text(&n)).filter(|n| !n.trim().is_empty());
    }

    /// It asks a question (one it doesn't know is left unasked).
    fn asked(&mut self, id: &str, text: &str) {
        let Some(asked) = Asked::parse(id) else { return };
        if asked == Asked::GoOn {
            self.reached(RunStep::GoAhead);
        }
        // `--yes` answers it at once: no buttons.
        if !self.auto {
            self.question = Some((asked, peer_text(text)));
        }
        self.answering = None;
    }

    /// A question answered: the go-ahead given goes on to copying.
    fn answered(&mut self, id: &str, yes: bool) {
        let asked = Asked::parse(id);
        if self.question.as_ref().map(|(q, _)| Some(*q)) == Some(asked) {
            self.question = None;
        }
        if self.answering == asked {
            self.answering = None;
        }
        if asked == Some(Asked::GoOn) && yes {
            self.reached(RunStep::Copy);
        }
    }

    /// A step begun or done (`restart` says an old daemon starts again).
    fn stepped(&mut self, step: &str, state: &str) {
        if step == "restart" {
            self.restart = true;
        }
        let Some(at) = RunStep::of(step) else { return };
        // Past the go-ahead: any question before is answered.
        if self.question.as_ref().is_some_and(|(q, _)| *q == Asked::GoOn) {
            self.question = None;
        }
        match state {
            "done" => self.reached(at.next().unwrap_or(at)),
            _ => self.reached(at),
        }
    }

    /// Added: what it's called here, and its warning in the card's words.
    fn done(&mut self, result: String, name: Option<String>, rtt_ms: Option<f64>, warning: Option<String>) {
        let name = name.map(|n| peer_text(&n)).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| self.short());
        self.question = None;
        self.end = Some(RunEnd::Done {
            name: name.clone(),
            result,
            rtt_ms: rtt_ms.filter(|ms| ms.is_finite() && *ms >= 0.0).map(|ms| ms.round() as u64),
            warning: warning.map(|w| plain_why(&peer_text(&w), &self.dest, &name)),
        });
    }

    /// Failed: why, in its words and the card's, and what it took back.
    fn failed(&mut self, why: &str, undone: Option<String>) {
        let why = peer_text(why);
        self.question = None;
        self.end = Some(RunEnd::Failed {
            said: plain_why(&why, &self.dest, &self.short()),
            why: Some(Said::AsSent(why)),
            undone: undone.map(|u| peer_text(&u)).filter(|u| !u.trim().is_empty()),
        });
    }
}
