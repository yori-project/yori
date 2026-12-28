//! The one way bytes get to a terminal's program. What is typed, pasted,
//! said or run goes through [`Workspace::type_into`], which takes a pane that
//! is on screen and nothing else. What isn't typed has a function of its
//! own here for each kind.

use super::super::layout::PaneId;
use super::super::placement::ShownPane;
use super::Workspace;
use super::effect::Effect;
use super::paste::PASTE_END;
use std::ops::Deref;

/// Bytes on their way to a terminal's program: made here only.
///
/// ```compile_fail
/// yori_app::model::workspace::Typed(b"rm".to_vec());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed(Vec<u8>);

impl Typed {
    /// The bytes themselves, to send.
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

impl Deref for Typed {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

#[cfg(test)]
impl From<&[u8]> for Typed {
    fn from(bytes: &[u8]) -> Typed {
        Typed(bytes.to_vec())
    }
}

impl Workspace {
    /// `pane`, if it is on screen now, in whichever window has it.
    pub fn shown_pane(&self, pane: PaneId) -> Option<ShownPane> {
        let window = self.layout.window_of_pane(pane)?;
        self.placement_of(window)?.shown(pane)
    }

    /// Hand `bytes` to the program of `to`. Whether they were: not if the
    /// window was arranged anew since `to` was asked for.
    pub(super) fn type_into(&mut self, to: &ShownPane, bytes: Vec<u8>) -> bool {
        if !self.shown_pane(to.pane()).is_some_and(|now| to.is_still(&now)) {
            return false;
        }
        self.effects.push(Effect::Input { pane: to.pane(), bytes: Typed(bytes) });
        true
    }

    /// Keys for `pane`'s program, sent only while the pane drives and is on
    /// screen. They bring its view back to the live screen. Whether they
    /// were sent.
    pub fn keys_to(&mut self, pane: PaneId, bytes: Vec<u8>) -> bool {
        let Some(to) = self.shown_pane(pane) else { return false };
        if !self.is_sent_to(pane, &bytes) {
            return false;
        }
        if let Some(p) = self.panes.get_mut(&pane) {
            p.scroll_to_bottom();
        }
        self.type_into(&to, bytes)
    }

    /// Tell `pane`'s program what it asked its terminal for, on screen or
    /// not, while the pane drives: its queries' answers, where the pointer is,
    /// and that it has the keyboard or has lost it. Nothing a person wrote
    /// goes this way.
    pub fn report_to(&mut self, pane: PaneId, bytes: Vec<u8>) {
        if self.is_sent_to(pane, &bytes) {
            self.effects.push(Effect::Input { pane, bytes: Typed(bytes) });
        }
    }

    /// End the bracketed paste `pane`'s program is in the middle of.
    pub(super) fn end_paste_in(&mut self, pane: PaneId) {
        self.effects.push(Effect::Input { pane, bytes: Typed(PASTE_END.to_vec()) });
    }

    /// The Add a machine card's answer for its own run. The run's terminal may
    /// be in a tab nobody sees: its question is in the card. Whether it was
    /// sent.
    pub(super) fn answer_cards_run(&mut self, bytes: Vec<u8>) -> bool {
        let Some(pane) = self.connect.run.as_ref().map(|run| run.pane) else { return false };
        let sent = self.is_sent_to(pane, &bytes);
        if sent {
            if let Some(p) = self.panes.get_mut(&pane) {
                p.scroll_to_bottom();
            }
            self.effects.push(Effect::Input { pane, bytes: Typed(bytes) });
        }
        sent
    }

    /// Whether `bytes` for `pane` go to its program: while it drives. An
    /// earlier refusal that was about one input only is over then: these may
    /// well get through, and a new one says if not.
    fn is_sent_to(&mut self, pane: PaneId, bytes: &[u8]) -> bool {
        let Some(p) = self.panes.get_mut(&pane) else { return false };
        if !(p.status.takes_keys() && p.is_driving()) || bytes.is_empty() {
            return false;
        }
        if std::mem::take(&mut p.error_passes) {
            p.error = None;
        }
        true
    }
}

#[cfg(test)]
mod tests;
