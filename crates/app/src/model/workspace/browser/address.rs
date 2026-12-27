//! Address-bar editing for interactive `Browse` and `Agent` Browser panes.

use crate::model::browser::BrowserTab;
use crate::model::browser::state::AddressEdit;
use crate::model::layout::PaneId;
use crate::model::workspace::Workspace;

impl Workspace {
    /// Apply a keyboard or paste edit to a Browser pane's active tab address bar.
    pub fn browser_address_edit(&mut self, pane: PaneId, edit: AddressEdit) {
        if let AddressEdit::Submit = edit {
            let Some(raw) =
                self.browsers.panes.get(&pane).filter(|b| b.address_editable()).map(|b| b.active_tab().address.clone())
            else {
                return;
            };
            self.browser_navigate(pane, &raw);
            return;
        }
        let Some(b) = self.browsers.panes.get_mut(&pane).filter(|b| b.address_editable()) else {
            return;
        };
        apply_address_edit(b.active_tab_mut(), edit);
        self.version += 1;
    }
}

fn apply_address_edit(t: &mut BrowserTab, edit: AddressEdit) {
    match edit {
        AddressEdit::Focus => focus_address(t),
        AddressEdit::SelectAll => {
            t.editing_address = true;
            t.address_selected = !t.address.is_empty();
        }
        AddressEdit::Clear => clear_address(t),
        AddressEdit::Insert(text) => insert_address(t, &text),
        AddressEdit::Backspace => backspace_address(t),
        AddressEdit::Cancel => cancel_address(t),
        AddressEdit::Submit => {}
    }
}

fn focus_address(t: &mut BrowserTab) {
    t.editing_address = true;
    if t.url != "about:blank" {
        t.address = t.url.clone();
    }
    t.address_selected = !t.address.is_empty();
}

fn insert_address(t: &mut BrowserTab, text: &str) {
    if t.address_selected {
        clear_address(t);
    }
    t.editing_address = true;
    t.address.push_str(&text.replace(['\r', '\n'], ""));
}

fn backspace_address(t: &mut BrowserTab) {
    if t.address_selected {
        clear_address(t);
    } else {
        t.editing_address = true;
        t.address.pop();
    }
}

fn cancel_address(t: &mut BrowserTab) {
    t.editing_address = false;
    t.address_selected = false;
    t.address = if t.url == "about:blank" { String::new() } else { t.url.clone() };
}

fn clear_address(t: &mut BrowserTab) {
    t.editing_address = true;
    t.address.clear();
    t.address_selected = false;
}
