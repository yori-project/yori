//! What the app says, before it is in any language.

/// One text of the packs, with the values put into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Which text: its place in [`TEXTS`](super::messages::TEXTS).
    pub(super) text: usize,
    /// Its values, in that text's order.
    pub(super) values: Vec<Value>,
}

impl Message {
    /// Made only by [`messages`](super::messages)' functions.
    pub(super) fn new(text: usize, values: Vec<Value>) -> Message {
        Message { text, values }
    }
}

/// A value put into a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Value {
    /// How many.
    Count(u64),
    /// What someone wrote, or another message.
    Said(Box<Said>),
}

/// Anything the app may show. It isn't words until
/// [`Languages`](super::Languages) makes it so, and has no way to be read as
/// words before that: code can't decide by them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// A text of the packs.
    Message(Message),
    /// What a person or a program wrote.
    Theirs(Theirs),
    /// A sentence of Yori's own that the daemon or the client crate made.
    AsSent(String),
    /// English still in the code, not yet in a pack.
    Unmoved(String),
}

#[cfg(test)]
impl Said {
    /// Its words in the shipped English, for a test to compare.
    pub fn in_english(&self) -> String {
        super::Languages::english(self)
    }
}

/// A result whose refusal a test compares in the shipped English.
#[cfg(test)]
pub trait InEnglish<T> {
    /// The same result, its refusal in words.
    fn in_english(self) -> Result<T, String>;
}

#[cfg(test)]
impl<T> InEnglish<T> for Result<T, Said> {
    fn in_english(self) -> Result<T, String> {
        self.map_err(|why| why.in_english())
    }
}

impl From<Message> for Said {
    fn from(message: Message) -> Said {
        Said::Message(message)
    }
}

impl From<Theirs> for Said {
    fn from(theirs: Theirs) -> Said {
        Said::Theirs(theirs)
    }
}

impl From<String> for Said {
    fn from(words: String) -> Said {
        Said::Unmoved(words)
    }
}

impl From<&str> for Said {
    fn from(words: &str) -> Said {
        Said::Unmoved(words.to_string())
    }
}

/// What a person or a program wrote, shown as it is in every language. Each
/// constructor is named for what it holds, so none is a way round the packs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theirs(pub(super) String);

impl Theirs {
    /// The keys of a command, as the keymap writes them (`⌘,`).
    pub fn keys(label: impl Into<String>) -> Theirs {
        Theirs(label.into())
    }

    /// The initials of a person's or a machine's name.
    pub fn initials(initials: impl Into<String>) -> Theirs {
        Theirs(initials.into())
    }

    /// The app's own name, the same in every language.
    pub fn app_name() -> Theirs {
        Theirs("Yori".into())
    }

    /// A name: a session's, a terminal's, a machine's, a person's, an
    /// extension's, a theme's or a font's.
    pub fn name(name: impl Into<String>) -> Theirs {
        Theirs(name.into())
    }

    /// A number that isn't how many: a tab's place, a port, a size.
    pub fn number(number: impl ToString) -> Theirs {
        Theirs(number.to_string())
    }

    /// What stands in a file or on a command line: a key, a value, a word.
    pub fn code(code: impl Into<String>) -> Theirs {
        Theirs(code.into())
    }

    /// What the system or a library said went wrong, in its own words.
    pub fn error(why: impl ToString) -> Theirs {
        Theirs(why.to_string())
    }

    /// Where a folder or a file is.
    pub fn path(path: impl Into<String>) -> Theirs {
        Theirs(path.into())
    }

    /// A machine's address.
    pub fn address(address: impl ToString) -> Theirs {
        Theirs(address.to_string())
    }

    /// The id of a command, a window or a terminal, as `keys.toml` and the
    /// socket write it.
    pub fn id(id: impl Into<String>) -> Theirs {
        Theirs(id.into())
    }

    /// What the person is typing.
    pub fn typed(words: impl Into<String>) -> Theirs {
        Theirs(words.into())
    }

    /// A release's number (`v0.4.24`).
    pub fn release(version: impl Into<String>) -> Theirs {
        Theirs(version.into())
    }
}
