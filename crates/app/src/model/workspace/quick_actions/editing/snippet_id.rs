//! An action that runs a hand-written snippet with no id: the snippet gets
//! one in `snippets.toml` first, then the action is written naming it (M5v
//! open question 7A).

use super::op::QuickOp;
use crate::model::quick_actions::Does;
use crate::model::snippets::{Change as SnippetChange, Snippet, Text as SnippetText};
use crate::model::workspace::Workspace;

/// An edit waiting for its snippet's id.
#[derive(Debug, Clone)]
pub(in crate::model::workspace) struct PendingSnippet {
    /// The snippet as seen before it had one.
    snippet: Snippet,
    /// What is done then.
    op: QuickOp,
}

impl Workspace {
    /// Whether `op` has to wait for a snippet's id, which is asked for now.
    pub(in crate::model::workspace::quick_actions) fn start_snippet_id_step(&mut self, op: &QuickOp) -> bool {
        let QuickOp::Save { draft, definition, .. } = op else { return false };
        let Does::Snippet { id, .. } = &definition.does else { return false };
        if !id.starts_with('~') {
            return false;
        }
        let Some(snippet) = self.snippets.find(id).cloned() else {
            self.refuse_quick_op(format!("Snippet '{id}' not found"), Some(*draft));
            return true;
        };
        let text = match SnippetText::new(&snippet.name, &snippet.command) {
            Ok(text) => text.running(snippet.targeting.clone()),
            Err(why) => {
                let shown = self.languages.show(&why).text().to_owned();
                self.refuse_quick_op(shown, Some(*draft));
                return true;
            }
        };
        self.quick_actions.pending_snippet = Some(PendingSnippet { snippet: snippet.clone(), op: op.clone() });
        self.quick_actions.writing = true;
        self.snippets.queue_edit_for_quick_action(SnippetChange::Edit { from: snippet, to: text });
        true
    }

    /// `snippets.toml` was written, or wasn't: whether that was for a quick
    /// action, which is written now.
    pub(in crate::model::workspace) fn finish_pending_snippet_save(&mut self, result: Result<(), String>) -> bool {
        let Some(PendingSnippet { snippet, mut op }) = self.quick_actions.pending_snippet.take() else { return false };
        self.quick_actions.writing = false;
        let same = |s: &&Snippet| {
            !s.handle.starts_with('~')
                && s.name == snippet.name
                && s.command == snippet.command
                && s.targeting == snippet.targeting
        };
        let found = self.snippets.list.iter().find(same).map(|s| s.handle.clone());
        let missing = || "snippet was given an id, but could not be found after reload".to_string();
        match result.and_then(|()| found.ok_or_else(missing)) {
            Err(why) => {
                self.refuse_quick_op(why, op.form().map(|f| f.draft));
                let waiting = self.take_waiting_after_draft();
                self.stay_with_the_draft(waiting);
            }
            Ok(handle) => {
                if let QuickOp::Save { definition, .. } = &mut op
                    && let Does::Snippet { id, .. } = &mut definition.does
                {
                    *id = handle;
                }
                self.apply_quick_op(op);
            }
        }
        true
    }
}
