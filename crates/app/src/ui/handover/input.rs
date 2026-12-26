use crate::model::commands::Command;
use crate::model::handover::Hit;
use crate::model::handover::ownership::{Operation, ReviewId};
use crate::model::keymap::Platform;
use crate::ui::App;
use crate::ui::ime::ImeEvent;
use crate::ui::input::KeyPress;
use crate::ui::scene::Target;
use yori_vt::{KeyAction, MouseButton};

impl App {
    pub(in crate::ui) fn review_ime(&mut self, review: ReviewId, event: ImeEvent) {
        let Some(draft) = self.workspace.handover_draft_mut(review) else { return };
        match event {
            ImeEvent::Preedit(text) => {
                let composing = !text.is_empty();
                draft.editor.marked = composing.then_some(text);
                if let Some(win) = self.reviews.get_mut(review) {
                    win.composing = composing;
                }
            }
            ImeEvent::Commit(text) => {
                draft.editor.marked = None;
                if let Some(win) = self.reviews.get_mut(review) {
                    win.composing = false;
                    win.scroll.follow = true;
                }
                if !draft.phase.busy() {
                    draft.insert(&text);
                }
            }
        }
        self.workspace.version += 1;
        self.redraw_review(review);
    }

    pub(in crate::ui) fn review_click(&mut self, review: ReviewId, target: &Target, button: MouseButton) {
        if button != MouseButton::Left {
            return;
        }
        let result = match target {
            Target::Handover(Hit::Close) => {
                self.close_review(review);
                Ok(())
            }
            Target::Handover(Hit::Copy) => self.copy_full_review(review),
            Target::Handover(Hit::Include(kind)) => {
                if let Some(win) = self.reviews.get_mut(review) {
                    win.scroll.follow = true;
                }
                self.workspace.perform_handover(review, Operation::Include(*kind))
            }
            Target::Handover(hit) => self.review_action(review, *hit),
            _ => Ok(()),
        };
        self.review_result(review, result);
        self.workspace.version += 1;
        self.redraw_review(review);
        self.redraw_in(review.window());
    }

    pub(in crate::ui) fn close_review(&mut self, review: ReviewId) {
        self.workspace.with_handover_window(review, |workspace| workspace.close_handover());
        self.workspace.version += 1;
        self.redraw_review(review);
        self.redraw_in(review.window());
    }

    fn review_action(&mut self, review: ReviewId, hit: Hit) -> Result<(), String> {
        match hit {
            Hit::Agent => self.in_review_window(review, |w| w.choose_handover_agent()),
            Hit::Start => self.workspace.perform_handover(review, Operation::Start),
            Hit::Inspect => self.in_review_window(review, |w| w.inspect_handover()),
            Hit::ShowDestination => self.show_review_destination(review),
            Hit::Paste => self.paste_review_to_agent(review),
            Hit::Review => {
                self.focus_review_window(review);
                Ok(())
            }
            Hit::EditorPosition { line, column } => self.click_review_editor(review, line, column),
            _ => Ok(()),
        }
    }

    fn in_review_window(
        &mut self,
        review: ReviewId,
        f: impl FnOnce(&mut crate::model::workspace::Workspace) -> Result<(), String>,
    ) -> Result<(), String> {
        self.workspace
            .with_handover_window(review, f)
            .unwrap_or_else(|| Err("the handover brief is no longer open".into()))
    }

    fn show_review_destination(&mut self, review: ReviewId) -> Result<(), String> {
        let shown = self.in_review_window(review, |w| w.show_handover_destination());
        if shown.is_ok() {
            self.raise_source_window(review);
        }
        shown
    }

    fn paste_review_to_agent(&mut self, review: ReviewId) -> Result<(), String> {
        if self.workspace.handover_draft(review).is_some_and(|d| d.editor.marked.is_some()) {
            return Err("finish or cancel the active text composition before pasting".into());
        }
        self.workspace.perform_handover(review, Operation::Paste)
    }

    fn click_review_editor(&mut self, review: ReviewId, line: usize, column: usize) -> Result<(), String> {
        let had_marked =
            self.workspace.handover_draft_mut(review).is_some_and(|draft| draft.editor.marked.take().is_some());
        let had_composing = self.reviews.get(review).is_some_and(|win| win.composing);
        if had_marked || had_composing {
            self.reset_review_ime(review);
        }
        let modifiers = self.modifiers.held;
        if let Some(win) = self.reviews.get_mut(review) {
            win.selecting = true;
            win.scroll.follow = false;
        }
        if let Some(draft) = self.workspace.handover_draft_mut(review) {
            draft.confirm_close = false;
            draft.editor.click(line, column, modifiers.shift, modifiers.alt);
        }
        Ok(())
    }

    pub(in crate::ui) fn review_key(&mut self, review: ReviewId, press: &KeyPress) {
        if press.action == KeyAction::Release {
            self.app_keys.remove(&press.code);
            return;
        }
        self.app_keys.insert(press.code);
        if self.reviews.get(review).is_some_and(|win| win.composing) {
            return;
        }
        let result = if is_cut_shortcut(press, self.platform) {
            self.cut_review(review)
        } else {
            let bound = press
                .chord(self.platform)
                .and_then(|chord| self.workspace.keymap.app_command(&chord))
                .or_else(|| non_mac_clipboard_command(press, self.platform));
            match bound {
                Some(Command::Copy) => self.copy_review_shortcut(review),
                Some(Command::Paste) => self.paste_into_review(review),
                _ => {
                    self.edit_review(review, press);
                    Ok(())
                }
            }
        };
        self.review_result(review, result);
        self.workspace.version += 1;
        self.redraw_review(review);
        self.redraw_in(review.window());
    }

    fn edit_review(&mut self, review: ReviewId, press: &KeyPress) {
        if press.chord_key() == Some("escape") {
            self.close_review(review);
            return;
        }
        if let Some(win) = self.reviews.get_mut(review) {
            win.scroll.follow = true;
        }
        let Some(draft) = self.workspace.handover_draft_mut(review) else { return };
        if draft.phase.busy() {
            return;
        }
        edit(draft, press, self.platform);
    }

    fn copy_review_shortcut(&mut self, review: ReviewId) -> Result<(), String> {
        let selected = self
            .workspace
            .handover_draft(review)
            .and_then(|draft| draft.editor.selection_text())
            .filter(|text| !text.is_empty());
        if let Some(draft) = self.workspace.handover_draft_mut(review) {
            draft.confirm_close = false;
        }
        if let Some(text) = selected {
            self.write_review_clipboard(&text)?;
            if let Some(draft) = self.workspace.handover_draft_mut(review) {
                draft.notice = Some("copied selected text from the brief".into());
            }
            return Ok(());
        }
        self.copy_full_review(review)
    }

    fn copy_full_review(&mut self, review: ReviewId) -> Result<(), String> {
        let text = self
            .workspace
            .with_handover_window(review, |workspace| workspace.handover_copy())
            .unwrap_or_else(|| Err("there's no handover brief open".into()))?;
        self.write_review_clipboard(&text)?;
        if let Some(draft) = self.workspace.handover_draft_mut(review) {
            draft.confirm_close = false;
            draft.notice = Some("copied the reviewed brief; no terminal input was sent".into());
        }
        Ok(())
    }

    fn cut_review(&mut self, review: ReviewId) -> Result<(), String> {
        let mut preview = {
            let draft = self.workspace.handover_draft(review).ok_or("there's no handover brief open")?;
            if draft.phase.busy() {
                return Ok(());
            }
            draft.editor.clone()
        };
        let Some(text) = preview.cut() else { return Ok(()) };
        // Write to clipboard first so a clipboard failure never deletes brief text.
        self.write_review_clipboard(&text)?;
        if let Some(win) = self.reviews.get_mut(review) {
            win.scroll.follow = true;
        }
        if let Some(draft) = self.workspace.handover_draft_mut(review) {
            draft.editor = preview;
            draft.confirm_close = false;
            draft.notice = Some("cut text from the brief".into());
        }
        Ok(())
    }

    fn write_review_clipboard(&self, text: &str) -> Result<(), String> {
        self.clipboard
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|clipboard| clipboard.write(text))
            .map_err(|why| self.workspace.languages.show(&why).text().to_owned())
    }

    fn paste_into_review(&mut self, review: ReviewId) -> Result<(), String> {
        let draft = self.workspace.handover_draft(review).ok_or("there's no handover brief open")?;
        if draft.phase.busy() {
            return Ok(());
        }
        let target = crate::ui::PasteTo::Handover(draft.clipboard_target());
        self.start_clipboard_read(target)
    }

    fn review_result(&mut self, review: ReviewId, result: Result<(), String>) {
        if let Err(why) = result
            && let Some(draft) = self.workspace.handover_draft_mut(review)
        {
            draft.notice = Some(why);
        }
    }
}

fn is_cut_shortcut(press: &KeyPress, platform: Platform) -> bool {
    let primary = if platform == Platform::Mac {
        press.mods.super_.is_some() && press.mods.ctrl.is_none()
    } else {
        press.mods.ctrl.is_some() && press.mods.super_.is_none()
    };
    primary && press.mods.alt.is_none() && press.mods.shift.is_none() && press.chord_key() == Some("x")
}

fn non_mac_clipboard_command(press: &KeyPress, platform: Platform) -> Option<Command> {
    if platform == Platform::Mac || press.mods.ctrl.is_none() || press.mods.alt.is_some() || press.mods.super_.is_some()
    {
        return None;
    }
    if press.mods.shift.is_some() {
        return None;
    }
    match press.chord_key() {
        Some("c") => Some(Command::Copy),
        Some("v") => Some(Command::Paste),
        _ => None,
    }
}

fn edit(draft: &mut crate::model::handover::Draft, press: &KeyPress, platform: Platform) {
    let extend = press.mods.shift.is_some();
    let primary = if platform == Platform::Mac { press.mods.super_.is_some() } else { press.mods.ctrl.is_some() };
    if primary && press.mods.alt.is_none() {
        draft.confirm_close = false;
        edit_command(&mut draft.editor, press.chord_key(), extend);
        return;
    }
    if press.mods.super_.is_some() {
        return;
    }
    if move_cursor(&mut draft.editor, press.chord_key(), extend) {
        draft.confirm_close = false;
        return;
    }
    edit_key(draft, press);
}

fn edit_key(draft: &mut crate::model::handover::Draft, press: &KeyPress) {
    match press.chord_key() {
        Some("backspace") => {
            draft.confirm_close = false;
            draft.editor.backspace();
        }
        Some("delete") => {
            draft.confirm_close = false;
            draft.editor.delete_forward();
        }
        Some("enter") => draft.insert("\n"),
        Some("tab") => draft.insert("\t"),
        _ if !press.dead => draft.insert(&press.text),
        _ => {}
    }
}

fn edit_command(editor: &mut crate::model::viewer::Editor, key: Option<&str>, extend: bool) {
    match key {
        Some("a") => editor.select_all(),
        Some("z") if extend => {
            editor.redo();
        }
        Some("z") => {
            editor.undo();
        }
        Some("y") => {
            editor.redo();
        }
        Some("home") => editor.move_doc_start(extend),
        Some("end") => editor.move_doc_end(extend),
        _ => {}
    }
}

fn move_cursor(editor: &mut crate::model::viewer::Editor, key: Option<&str>, extend: bool) -> bool {
    match key {
        Some("left") => editor.move_left(extend),
        Some("right") => editor.move_right(extend),
        Some("up") => editor.move_vertical(-1, extend),
        Some("down") => editor.move_vertical(1, extend),
        Some("home") => editor.move_line_start(extend),
        Some("end") => editor.move_line_end(extend),
        Some("pageup") => editor.move_vertical(-10, extend),
        Some("pagedown") => editor.move_vertical(10, extend),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests;
