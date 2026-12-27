//! Address-bar editing for interactive `Browse`-mode Browser panes.

use crate::model::browser::state::AddressEdit;
use crate::model::browser::{BrowserMode, BrowserPane};
use crate::model::layout::PaneId;
use crate::model::workspace::Workspace;

impl Workspace {
    /// Apply a keyboard or paste edit to a Browser pane's address bar.
    pub fn browser_address_edit(&mut self, pane: PaneId, edit: AddressEdit) {
        if let AddressEdit::Submit = edit {
            let Some(raw) = self
                .browsers
                .panes
                .get(&pane)
                .filter(|b| matches!(b.mode, BrowserMode::Browse))
                .map(|b| b.address.clone())
            else {
                return;
            };
            self.browser_navigate(pane, &raw);
            return;
        }
        let Some(b) = self.browsers.panes.get_mut(&pane).filter(|b| matches!(b.mode, BrowserMode::Browse)) else {
            return;
        };
        apply_address_edit(b, edit);
        self.version += 1;
    }
}

fn apply_address_edit(b: &mut BrowserPane, edit: AddressEdit) {
    match edit {
        AddressEdit::Focus => focus_address(b),
        AddressEdit::SelectAll => {
            b.editing_address = true;
            b.address_selected = !b.address.is_empty();
        }
        AddressEdit::Clear => clear_address(b),
        AddressEdit::Insert(text) => insert_address(b, &text),
        AddressEdit::Backspace => backspace_address(b),
        AddressEdit::Cancel => cancel_address(b),
        AddressEdit::Submit => {}
    }
}

fn focus_address(b: &mut BrowserPane) {
    b.editing_address = true;
    if b.url != "about:blank" {
        b.address = b.url.clone();
    }
    b.address_selected = !b.address.is_empty();
}

fn insert_address(b: &mut BrowserPane, text: &str) {
    if b.address_selected {
        clear_address(b);
    }
    b.editing_address = true;
    b.address.push_str(&text.replace(['\r', '\n'], ""));
}

fn backspace_address(b: &mut BrowserPane) {
    if b.address_selected {
        clear_address(b);
    } else {
        b.editing_address = true;
        b.address.pop();
    }
}

fn cancel_address(b: &mut BrowserPane) {
    b.editing_address = false;
    b.address_selected = false;
    b.address = if b.url == "about:blank" { String::new() } else { b.url.clone() };
}

fn clear_address(b: &mut BrowserPane) {
    b.editing_address = true;
    b.address.clear();
    b.address_selected = false;
}
