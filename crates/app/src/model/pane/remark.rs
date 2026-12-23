//! What a pane says of who drives it, and what may be done about it: its
//! bar's words and its notes.

use crate::language::messages::{commands, panes, words};
use crate::language::{Said, Theirs};

/// What this pane's person may do about who drives, as ⌘J does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveAction {
    /// Ask whoever drives.
    Ask,
    /// Take control from them.
    Take,
    /// End their own ask.
    Cancel,
    /// Give control back.
    HandBack,
}

impl DriveAction {
    /// `state`'s word for it (`bar.link`).
    pub fn as_str(self) -> &'static str {
        match self {
            DriveAction::Ask => "ask",
            DriveAction::Take => "take",
            DriveAction::Cancel => "cancel",
            DriveAction::HandBack => "hand back",
        }
    }

    /// Its word, at the end of a line and on its button.
    pub fn word(self) -> Said {
        match self {
            DriveAction::Ask => panes::ask(),
            DriveAction::Take => panes::take(),
            DriveAction::Cancel => panes::cancel(),
            DriveAction::HandBack => panes::hand_back(),
        }
        .into()
    }

    /// What its button's tooltip calls it.
    pub fn name(self) -> Said {
        match self {
            DriveAction::Ask => commands::ask(),
            DriveAction::Take => panes::take_control(),
            DriveAction::Cancel => panes::cancel_request(),
            DriveAction::HandBack => panes::hand_back_control(),
        }
        .into()
    }
}

/// An action a remark ends in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// What it does.
    pub action: DriveAction,
    /// The keys that do it, where the remark says them.
    pub keys: Option<Theirs>,
}

impl Offer {
    /// "take", or "⌘J take".
    pub fn words(&self) -> Said {
        match &self.keys {
            Some(keys) => panes::press(keys.clone(), self.action.word()).into(),
            None => self.action.word(),
        }
    }
}

/// What a pane says of who drives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remark {
    /// The words, without the action.
    pub words: Said,
    /// The same said shorter, for where they don't fit.
    pub short: Option<Said>,
    /// The action it ends in.
    pub offer: Option<Offer>,
}

impl Remark {
    /// `words` alone.
    pub fn plain(words: impl Into<Said>) -> Remark {
        Remark { words: words.into(), short: None, offer: None }
    }

    /// `words`, ending in `action`.
    pub fn offering(words: impl Into<Said>, action: DriveAction) -> Remark {
        Remark { offer: Some(Offer { action, keys: None }), ..Remark::plain(words) }
    }

    /// All of it: "kai drives · take".
    pub fn whole(&self) -> Said {
        self.with_offer(&self.words)
    }

    /// All of it said shorter, its action kept.
    pub fn whole_short(&self) -> Option<Said> {
        self.short.as_ref().map(|short| self.with_offer(short))
    }

    /// The words beside the action's button: with the keys that do it, if it
    /// says them.
    pub fn beside_button(&self) -> Said {
        self.with_keys(&self.words)
    }

    /// The same said shorter.
    pub fn beside_button_short(&self) -> Option<Said> {
        self.short.as_ref().map(|short| self.with_keys(short))
    }

    fn with_keys(&self, said: &Said) -> Said {
        match self.offer.as_ref().and_then(|offer| offer.keys.clone()) {
            Some(keys) => words::joined(said.clone(), keys).into(),
            None => said.clone(),
        }
    }

    fn with_offer(&self, said: &Said) -> Said {
        match &self.offer {
            Some(offer) => words::joined(said.clone(), offer.words()).into(),
            None => said.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remark_says_its_action_last_and_only_its_keys_beside_the_button() {
        let drives = Remark::offering(Theirs::name("kai drives"), DriveAction::Take);
        assert_eq!(drives.whole().in_english(), "kai drives · take");
        assert_eq!(drives.beside_button().in_english(), "kai drives", "the button says the action");
        assert_eq!(drives.whole_short(), None);
        let lost = Remark {
            words: Theirs::name("kai drives: your keys go nowhere").into(),
            short: Some(Theirs::name("kai drives").into()),
            offer: Some(Offer { action: DriveAction::Take, keys: Some(Theirs::keys("⌘J")) }),
        };
        assert_eq!(lost.whole().in_english(), "kai drives: your keys go nowhere · ⌘J take");
        assert_eq!(lost.whole_short().map(|said| said.in_english()).as_deref(), Some("kai drives · ⌘J take"));
        assert_eq!(lost.beside_button_short().map(|said| said.in_english()).as_deref(), Some("kai drives · ⌘J"));
    }
}
