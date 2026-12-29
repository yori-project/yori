//! What is wrong with a layout's file, where, and what would be right. The
//! words taken from the file are kept apart from Yori's own: a layout may be
//! a stranger's.

use crate::language::messages::layouts as says;
use crate::language::{Message, Said, Theirs};

/// The longest word of a file shown, in characters.
pub const LONGEST_WORD: usize = 40;

/// The first thing wrong in a layout's file.
#[derive(Debug, Clone, PartialEq)]
pub struct Mistake {
    /// What.
    pub wrong: Wrong,
    /// Where, if it is somewhere in the text.
    pub at: Option<At>,
}

/// A place in a layout's text.
#[derive(Debug, Clone, PartialEq)]
pub struct At {
    /// From 1.
    pub line: usize,
    /// From 1, in characters.
    pub column: usize,
    /// Its way down the tree: field names (spelled out) and indices.
    pub path: String,
}

/// What is wrong.
#[derive(Debug, Clone, PartialEq)]
pub struct Wrong {
    /// Its kind, in one word of Yori's.
    pub kind: &'static str,
    /// When it was met.
    pub step: Step,
    /// One line about it. The words in it that came from the file are cut and
    /// spelled out ([`shown_word`]).
    pub says: Message,
}

/// The steps from a layout's file to what a window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Getting the text, and the JSON in it.
    Reading,
    /// What it says.
    Checking,
    /// Finding something its place in a window.
    Placing,
}

impl Step {
    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Step::Reading => "reading",
            Step::Checking => "checking",
            Step::Placing => "placing",
        }
    }
}

/// A word of the file's in a sentence.
fn theirs(word: &str) -> Theirs {
    Theirs::code(shown_word(word))
}

/// What keeps a file from being read at all.
impl Wrong {
    fn reading(kind: &'static str, says: Message) -> Wrong {
        Wrong { kind, step: Step::Reading, says }
    }

    /// The file or its folder isn't there.
    pub fn gone() -> Wrong {
        Wrong::reading("missing-file", says::gone())
    }

    /// It is a link.
    pub fn link() -> Wrong {
        Wrong::reading("link", says::is_a_link())
    }

    /// It is a folder, a device or the like.
    pub fn not_a_file() -> Wrong {
        Wrong::reading("not-a-file", says::not_a_file())
    }

    /// It is over [`super::MAX_FILE`].
    pub fn too_big() -> Wrong {
        Wrong::reading("too-big", says::too_big())
    }

    /// It isn't UTF-8.
    pub fn not_text() -> Wrong {
        Wrong::reading("not-utf-8", says::not_text())
    }

    /// The system can't read it, and says `why`.
    pub fn cant_read(why: impl ToString) -> Wrong {
        Wrong::reading("unreadable", says::cant_read(Theirs::error(why)))
    }

    pub(super) fn not_json(why: String) -> Wrong {
        Wrong::reading("not-json", says::not_json(Theirs::error(why)))
    }
}

/// What is wrong in what a file says.
impl Wrong {
    fn checking(kind: &'static str, says: Message) -> Wrong {
        Wrong { kind, step: Step::Checking, says }
    }

    pub(super) fn not_an_object() -> Wrong {
        Wrong::checking("not-an-object", says::not_an_object())
    }

    pub(super) fn newer() -> Wrong {
        Wrong::checking("newer-format", says::newer())
    }

    pub(super) fn missing(field: &'static str) -> Wrong {
        Wrong::checking("missing-field", says::missing(Theirs::code(field)))
    }

    /// `value` isn't what `field` takes, on `node` if it is one's.
    pub(super) fn value(field: &str, node: Option<&str>, value: &str, takes: Message) -> Wrong {
        let (field, value) = (Theirs::code(field), theirs(value));
        let says = match node {
            Some(node) => says::value_of(field, theirs(node), value, takes),
            None => says::value(field, value, takes),
        };
        Wrong::checking("wrong-value", says)
    }

    pub(super) fn twice(field: &str) -> Wrong {
        Wrong::checking("field-twice", says::twice(theirs(field)))
    }

    pub(super) fn means_nothing(field: &'static str, node: &str) -> Wrong {
        Wrong::checking("field-means-nothing", says::means_nothing(Theirs::code(field), theirs(node)))
    }

    pub(super) fn id_taken(id: &str) -> Wrong {
        Wrong::checking("id-twice", says::id_taken(theirs(id)))
    }

    pub(super) fn no_such_child(id: &str) -> Wrong {
        Wrong::checking("no-such-child", says::no_such_child(theirs(id)))
    }

    pub(super) fn least_over_most(node: &str) -> Wrong {
        Wrong::checking("min-over-max", says::least_over_most(theirs(node)))
    }

    pub(super) fn nothing_beside(node: &str) -> Wrong {
        Wrong::checking("edge-with-nothing-beside", says::nothing_beside(theirs(node)))
    }

    pub(super) fn too_many_nodes() -> Wrong {
        Wrong::checking("too-many-blocks", says::too_many_nodes())
    }

    pub(super) fn too_deep() -> Wrong {
        Wrong::checking("too-deep", says::too_deep())
    }

    pub(super) fn nothing_known() -> Wrong {
        Wrong::checking("no-known-block", says::nothing_known())
    }
}

impl From<Wrong> for Mistake {
    /// It is about the file, and nowhere in its text.
    fn from(wrong: Wrong) -> Mistake {
        Mistake { wrong, at: None }
    }
}

/// Something in a file this version passes over.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    /// Its line, from 1.
    pub line: usize,
    /// What it is.
    pub of: NoticeOf,
}

/// What this version passes over. A `String` is a word of the file's.
#[derive(Debug, Clone, PartialEq)]
pub enum NoticeOf {
    /// An unknown word for a field in a look.
    Word(String),
    /// A name no theme defines.
    Colour(String),
    /// A block's type that isn't known.
    Type(String),
    /// A field that isn't known.
    Field(String),
    /// A block that only a later version draws, or draws again.
    Later(&'static str),
}

/// A word of a file's, as it is shown: at most [`LONGEST_WORD`] characters,
/// with what can't be seen, or turns the text round, spelled out.
pub fn shown_word(word: &str) -> String {
    let mut shown: String = word.chars().take(LONGEST_WORD).flat_map(spelled).collect();
    if word.chars().nth(LONGEST_WORD).is_some() {
        shown.push('…');
    }
    shown
}

/// `c`, or its code where it can't be seen.
pub fn spelled(c: char) -> Vec<char> {
    if is_unseen(c) { format!("\\u{{{:x}}}", c as u32).chars().collect() } else { vec![c] }
}

/// Whether `c` can't be seen: a control character, one that changes the
/// direction of the text around it, or a tag, which can spell out hidden
/// words.
pub fn is_unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}')
        || matches!(c, '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}

impl super::Layout {
    /// File notices and failures shared by all windows showing this layout.
    pub fn problems(&self, name: &str, runtime: impl Iterator<Item = Said>) -> Vec<Said> {
        use super::read::MOST_NOTICES;
        let mut problems: Vec<_> = self.notices.iter().map(|n| n.said(name)).collect();
        let name = shown_word(name);
        for failure in runtime {
            let file = Theirs::path(format!("layouts/{name}/layout.json"));
            let problem = crate::language::messages::config::of_file(file, failure).into();
            if !problems.contains(&problem) {
                problems.push(problem);
            }
        }
        let more = self.more_notices + problems.len().saturating_sub(MOST_NOTICES);
        problems.truncate(MOST_NOTICES);
        if more > 0 {
            problems.push(says::more_notices(Theirs::name(name), more as u64).into());
        }
        problems
    }
}

impl Notice {
    /// One line about it, in the layout `name`.
    pub fn said(&self, name: &str) -> Said {
        let (name, line) = (Theirs::name(shown_word(name)), Theirs::number(self.line));
        match &self.of {
            NoticeOf::Word(word) => says::unknown_word(Theirs::code(shown_word(word)), name, line).into(),
            NoticeOf::Colour(word) => says::unknown_colour(Theirs::code(shown_word(word)), name, line).into(),
            NoticeOf::Type(kind) => says::unknown_type(name, line, Theirs::code(shown_word(kind))).into(),
            NoticeOf::Field(field) => says::unknown_field(Theirs::code(shown_word(field)), name, line).into(),
            NoticeOf::Later(kind) => says::needs_later(name, line, Theirs::code(*kind)).into(),
        }
    }
}
