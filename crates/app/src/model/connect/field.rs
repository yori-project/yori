//! The card's text fields, and typing into the one being edited.

use super::{Connect, MAX_FIELD, Page};
use crate::language::Message;
use crate::language::messages::{connect, machines};

/// One of the card's text fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FieldId {
    /// "Or an address": where ssh goes (`user@host`, or a host of the ssh config).
    Address,
    /// The pasted device key (Advanced).
    Key,
    /// Where to dial the machine of a pasted key (a host, with a port if it isn't 4710).
    KeyAddress,
    /// What to call it here.
    KeyName,
    /// The `y1:` address of a machine anywhere.
    AnywhereAddress,
    /// What ssh asks the SSH run for (a password, a key's passphrase),
    /// typed into its terminal and gone: never in `state`.
    Password,
}

impl FieldId {
    /// Its label, as drawn and as its field is named.
    pub fn label(self) -> Message {
        match self {
            FieldId::Address => machines::ssh_address(),
            FieldId::KeyName => connect::call_it(),
            FieldId::Key => connect::device_key(),
            FieldId::KeyAddress => connect::address(),
            FieldId::AnywhereAddress => connect::paste_address(),
            FieldId::Password => connect::password(),
        }
    }

    /// Its id in `state`.
    pub fn id(self) -> &'static str {
        match self {
            FieldId::Address => "address",
            FieldId::Key => "key",
            FieldId::KeyAddress => "key_address",
            FieldId::KeyName => "key_name",
            FieldId::AnywhereAddress => "anywhere_address",
            FieldId::Password => "password",
        }
    }

    /// The fields of `page`, in order (Tab moves through them).
    pub fn of(page: Page) -> &'static [FieldId] {
        match page {
            Page::List => &[FieldId::Address],
            Page::Advanced => &[FieldId::Key, FieldId::KeyAddress, FieldId::KeyName],
            Page::Anywhere => &[FieldId::AnywhereAddress],
        }
    }
}
impl Connect {
    /// Text typed (or pasted, or committed by an input method) into the
    /// field being edited: control characters are dropped, and it stops at
    /// [`MAX_FIELD`] characters.
    pub fn type_text(&mut self, text: &str) {
        let Some(field) = self.editing else { return };
        let now = self.fields.entry(field).or_default();
        let room = MAX_FIELD.saturating_sub(now.chars().count());
        now.extend(text.chars().filter(|c| !c.is_control()).take(room));
    }

    /// Backspace in the field being edited.
    pub fn backspace(&mut self) {
        if let Some(field) = self.editing
            && let Some(now) = self.fields.get_mut(&field)
        {
            now.pop();
        }
    }

    /// Tab: the next field of the page (wrapping), or the first.
    pub fn next_field(&mut self, back: bool) {
        let fields = FieldId::of(self.page);
        let at = self.editing.and_then(|f| fields.iter().position(|x| *x == f));
        let n = fields.len();
        let next = match at {
            Some(i) if back => (i + n - 1) % n,
            Some(i) => (i + 1) % n,
            None => 0,
        };
        self.editing = Some(fields[next]);
    }
}
