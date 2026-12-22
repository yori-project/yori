use super::{
    Field, Hit, Page, Panel, Stage, package,
    protocol::{Component, valid_value},
};
const BUSY: &str = "Busy · refocus and retype";
impl Panel {
    pub fn reject_busy_input(&mut self) {
        if self.focused() && !self.browser.open && matches!(self.stage, Stage::Pending(_)) {
            self.rejected_edit = Some(BUSY);
        }
    }
    pub(super) fn resume_editing(&mut self) {
        let Some(focus) = self.focus else { return };
        if focus == Field::Surface && matches!(self.page, Page::Number(1..)) {
            return;
        }
        if let (Stage::Ready(_, view), Field::Input(key)) = (&self.stage, focus)
            && !view.inputs().any(|(id, _, _)| id == key)
        {
            let last = view.inputs().last().map(|(id, _, _)| Field::Input(id));
            self.select(last.or(Some(Field::Surface)));
            return;
        }
        self.restore_focus();
    }

    pub fn primary(&self) -> Hit {
        match &self.stage {
            Stage::Install(_) => Hit::Inspect,
            Stage::Ready(_, view) => {
                let field = view.components.iter().find_map(|component| match component {
                    Component::Input { id, enter, .. } if self.focus == Some(Field::Input(*id)) => *enter,
                    _ => None,
                });
                let first = || {
                    view.components.iter().find_map(|component| match component {
                        Component::Actions { items } => Some(items[0].id),
                        _ => None,
                    })
                };
                field.or_else(first).map_or(Hit::Background, |id| Hit::Button(view.turn, id))
            }
            _ => Hit::Background,
        }
    }

    pub fn warning(&self) -> Option<&'static str> {
        self.problem.or(self.rejected_edit)
    }

    pub fn select(&mut self, field: Option<Field>) {
        self.cancel_paste();
        self.focus = field;
        if matches!(field, Some(Field::Input(_) | Field::Repository)) {
            self.rejected_edit = None;
        }
        if let Some(Field::Input(id)) = field {
            self.page = Page::Reveal(id);
        }
        self.cursor = self.field().map_or(0, |field| field.len());
    }

    pub fn begin_composition(&mut self) -> bool {
        self.reject_busy_input();
        self.cancel_paste();
        self.field().is_some() && self.rejected_edit != Some(BUSY)
    }

    fn field(&mut self) -> Option<&mut String> {
        if self.removing || self.access {
            return None;
        }
        if self.browser.open {
            return (self.focus == Some(Field::Search)).then_some(&mut self.browser.query);
        }
        match (&mut self.stage, self.focus?) {
            (Stage::Install(url), Field::Repository) => Some(url),
            (Stage::Ready(_, v), Field::Input(key)) => v.components.iter_mut().find_map(|c| match c {
                Component::Input { id, value, .. } if *id == key => Some(value),
                _ => None,
            }),
            _ => None,
        }
    }

    pub fn multiline(&self) -> bool {
        !self.browser.open
            && matches!((&self.stage,self.focus),(Stage::Ready(_,v),Some(Field::Input(key))) if v.inputs().any(|(id,m,_)|key==id&&m))
    }

    pub fn next_field(&self) -> Option<Field> {
        let Stage::Ready(_, view) = &self.stage else { return None };
        let mut fields = view.inputs().map(|(id, _, _)| Field::Input(id));
        let first = fields.next()?;
        let mut current = first;
        for next in fields {
            if self.focus == Some(current) {
                return Some(next);
            }
            current = next;
        }
        Some(first)
    }

    pub fn edit(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.reject_busy_input();
        if self.rejected_edit == Some(BUSY) && !self.browser.open {
            return;
        }
        let at = self.cursor;
        self.cancel_paste();
        let repository = self.repository_focused();
        let body = self.multiline();
        let Some(field) = self.field() else { return };
        let mut next = field.clone();
        next.insert_str(at, text);
        if repository && !valid_repository_edit(&next) {
            self.problem = Some("Enter one GitHub URL up to 256 bytes");
            return;
        }
        if !repository && !valid_value(&next, body) {
            self.rejected_edit = Some(if body {
                "Plain text · 8192 bytes max · refocus to retry"
            } else {
                "One line · 256 bytes max · refocus to retry"
            });
            return;
        }
        *field = next;
        self.cursor += text.len();
        self.edited();
    }

    pub fn step(&mut self, forward: bool) {
        self.cancel_paste();
        let at = self.cursor;
        let Some(field) = self.field() else { return };
        self.cursor = if forward {
            at + field[at..].chars().next().map_or(0, char::len_utf8)
        } else {
            field[..at].char_indices().next_back().map_or(0, |(i, _)| i)
        };
    }

    pub fn move_line(&mut self, delta: isize) {
        self.cancel_paste();
        let at = self.cursor;
        let Some(text) = self.field() else { return };
        let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let column = text[start..at].chars().count();
        let next = if delta < 0 {
            let Some(end) = start.checked_sub(1) else { return };
            text[..end].rfind('\n').map_or(0, |i| i + 1)
        } else {
            let Some(offset) = text[at..].find('\n') else { return };
            at + offset + 1
        };
        self.cursor =
            next + text[next..].chars().take_while(|&c| c != '\n').take(column).map(char::len_utf8).sum::<usize>();
    }

    pub fn delete(&mut self) {
        self.reject_busy_input();
        if self.rejected_edit == Some(BUSY) && !self.browser.open {
            return;
        }
        self.cancel_paste();
        let at = self.cursor;
        if let Some(text) = self.field()
            && at < text.len()
        {
            text.remove(at);
            self.edited();
        }
    }

    pub fn backspace(&mut self) {
        self.reject_busy_input();
        if self.cursor == 0 || self.removing {
            return;
        }
        self.step(false);
        self.delete();
    }

    fn edited(&mut self) {
        if self.browser.open {
            self.browser.page = 0;
            self.generation += 1;
            return;
        }
        self.rejected_edit = None;
        self.problem = None;
        if self.package().is_some() && !self.allowed(super::Scope::Storage) {
            return;
        }
        if let Stage::Ready(session, view) = &self.stage
            && !session.edited(view)
        {
            self.problem = Some("Cannot save this draft");
        }
    }
}

fn valid_repository_edit(text: &str) -> bool {
    text.strip_suffix('/').unwrap_or(text).len() <= package::REPOSITORY_LIMIT && !text.chars().any(char::is_control)
}

impl Panel {
    fn repository_focused(&self) -> bool {
        self.visible
            && !self.browser.open
            && !self.access
            && !self.removing
            && self.focus == Some(Field::Repository)
            && matches!(self.stage, Stage::Install(_))
    }

    pub fn edit_revision(&self) -> (u64, u64) {
        (self.generation, self.paste_revision)
    }

    // Editing back to the original value must not revive a pending read.
    pub fn cancel_paste(&mut self) {
        self.paste_revision = self.paste_revision.wrapping_add(1);
    }

    pub fn request_paste(&mut self) -> Option<u64> {
        self.cancel_paste();
        self.repository_focused().then_some(self.paste_revision)
    }

    pub fn finish_paste(&mut self, revision: u64, text: Option<&str>) {
        if revision != self.paste_revision || !self.repository_focused() {
            return;
        }
        self.cancel_paste();
        let Some(value) = text else {
            self.problem = Some("Clipboard unavailable · try again");
            return;
        };
        let Some(url) = package::canonical_repository(value) else {
            self.problem = Some("Paste one https://github.com/owner/repo URL");
            return;
        };
        self.cursor = url.len();
        self.stage = Stage::Install(url);
        self.problem = None;
    }
}
