use super::super::Workspace;
use crate::model::handover::Draft;
use crate::model::handover::ownership::{ClipboardTarget, Operation, ReviewId};

impl Workspace {
    pub(crate) fn handover_draft(&self, review: ReviewId) -> Option<&Draft> {
        self.view_of(review.window())
            .and_then(|view| view.handover.as_ref())
            .filter(|draft| draft.review_id() == review)
    }

    pub(crate) fn handover_draft_mut(&mut self, review: ReviewId) -> Option<&mut Draft> {
        self.windows
            .get_mut(&review.window())
            .and_then(|view| view.handover.as_mut())
            .filter(|draft| draft.review_id() == review)
    }

    pub(crate) fn with_handover_window<R>(&mut self, review: ReviewId, f: impl FnOnce(&mut Self) -> R) -> Option<R> {
        self.handover_draft(review)?;
        let previous = self.layout.current();
        if !self.enter(review.window()) {
            return None;
        }
        let result = f(self);
        self.enter(previous);
        Some(result)
    }

    pub(crate) fn perform_handover(&mut self, review: ReviewId, operation: Operation) -> Result<(), String> {
        self.with_handover_window(review, |workspace| match operation {
            Operation::Include(context) => workspace.include_handover(context),
            Operation::Start => workspace.start_handover(),
            Operation::Paste => workspace.paste_handover(),
        })
        .unwrap_or_else(|| Err("the original handover review is no longer open".into()))
    }

    pub(crate) fn handover_pasted(&mut self, target: ClipboardTarget, text: Result<String, String>) {
        let mut changed = false;
        self.change_view(target.review.window(), |view| {
            let Some(draft) = &mut view.handover else { return };
            if draft.review_id() != target.review
                || draft.generation != target.generation
                || draft.phase.busy()
                || draft.editor.marked.is_some()
            {
                return;
            }
            match text {
                Ok(text) => draft.insert(&text),
                Err(why) => draft.notice = Some(why),
            }
            changed = true;
        });
        if changed {
            self.version += 1;
        }
    }
}
