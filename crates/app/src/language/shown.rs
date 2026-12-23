//! What the app says, made into words for one frame.

use std::ops::Range;

/// Words to draw, and where they came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    text: String,
    origin: Origin,
    cut: bool,
}

/// Where words came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// A text of the packs.
    Message {
        /// Which: `footer.connecting`.
        name: &'static str,
        /// The values in it, in bytes of the words, and where each came from.
        values: Vec<(Range<usize>, Origin)>,
    },
    /// What a person or a program wrote.
    Theirs,
    /// A sentence the daemon or the client crate made.
    AsSent,
    /// English still in the code.
    Unmoved,
}

impl Shown {
    pub(super) fn new(text: String, origin: Origin) -> Shown {
        Shown { text, origin, cut: false }
    }

    /// The words.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where they came from.
    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    /// The name of the message they are, if they are one (`footer.connecting`).
    pub fn message(&self) -> Option<&'static str> {
        match self.origin {
            Origin::Message { name, .. } => Some(name),
            _ => None,
        }
    }

    /// Whether they were cut to fit.
    pub fn is_cut(&self) -> bool {
        self.cut
    }

    /// The same, shortened to `text` to fit where it is drawn. What is left
    /// of each value is no longer known, so none is kept.
    pub fn cut_to(self, text: String) -> Shown {
        if text == self.text {
            return self;
        }
        let origin = match self.origin {
            Origin::Message { name, .. } => Origin::Message { name, values: Vec::new() },
            other => other,
        };
        Shown { text, origin, cut: true }
    }
}

impl From<String> for Shown {
    fn from(words: String) -> Shown {
        Shown::new(words, Origin::Unmoved)
    }
}

impl From<&String> for Shown {
    fn from(words: &String) -> Shown {
        Shown::from(words.clone())
    }
}

impl From<&str> for Shown {
    fn from(words: &str) -> Shown {
        Shown::from(words.to_string())
    }
}
