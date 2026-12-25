//! What the app says, made into words for one frame.

use super::Theirs;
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

    /// The same, shortened to `text` to fit where it is drawn. The values
    /// keep what is left of them at its start and its end.
    pub fn cut_to(self, text: String) -> Shown {
        if text == self.text {
            return self;
        }
        let start = shared(self.text.chars(), text.chars());
        let end = shared(self.text[start..].chars().rev(), text[start..].chars().rev());
        let mut origin = self.origin.within(&(0..start));
        if let Origin::Message { values, .. } = &mut origin {
            let from = self.text.len() - end;
            for (at, value) in self.origin.values_within(&(from..self.text.len())) {
                let to = text.len() - end;
                values.push((at.start + to..at.end + to, value));
            }
        }
        Shown { text, origin, cut: true }
    }

    /// What stands between two things said one after the other
    /// ("kai asks · pair/2"), if these words are that.
    pub fn gap(&self) -> Option<Range<usize>> {
        let Origin::Message { name: "words.joined", values } = &self.origin else { return None };
        let [(first, _), (last, _)] = values.as_slice() else { return None };
        (first.end <= last.start).then_some(first.end..last.start)
    }

    /// Where the values in them stand, first to last, if they are a message.
    pub fn values(&self) -> Vec<Range<usize>> {
        let Origin::Message { values, .. } = &self.origin else { return Vec::new() };
        let mut places: Vec<Range<usize>> = values.iter().map(|(at, _)| at.clone()).collect();
        places.sort_by_key(|at| at.start);
        places
    }

    /// Where the first value in them stands, if they are a message with one.
    pub fn first_value(&self) -> Option<Range<usize>> {
        self.values().into_iter().next()
    }

    /// The same with a capital first letter, as a button says it. A name
    /// they start with stays as the person or the program wrote it.
    pub fn capitalised(&self) -> Shown {
        if self.origin.starts_with_theirs() {
            return self.clone();
        }
        let mut letters = self.text.chars();
        let Some(first) = letters.next() else { return self.clone() };
        let capital: String = first.to_uppercase().collect();
        if capital.len() != first.len_utf8() {
            return self.clone();
        }
        Shown { text: capital + letters.as_str(), ..self.clone() }
    }

    /// The same in capitals.
    pub fn to_uppercase(&self) -> Shown {
        let capitals = |words: &str| words.to_uppercase();
        let mut origin = self.origin.clone();
        origin.moved(&self.text, &capitals);
        Shown { text: capitals(&self.text), origin, cut: self.cut }
    }

    /// The same without the space after them.
    pub fn trim_end(&self) -> Shown {
        let text = self.text.trim_end();
        Shown { text: text.to_string(), origin: self.origin.within(&(0..text.len())), cut: self.cut }
    }

    /// What stands at `place` in the words.
    pub fn part(&self, place: Range<usize>) -> Shown {
        Shown { text: self.text[place.clone()].to_string(), origin: self.origin.within(&place), cut: self.cut }
    }

    /// The same in `lines`, the words as wrapped, in their order.
    pub fn split(&self, lines: Vec<String>) -> Vec<Shown> {
        let mut from = 0;
        lines
            .into_iter()
            .map(|line| match self.text[from..].find(&line) {
                Some(at) => {
                    let part = from + at..from + at + line.len();
                    from = part.end;
                    Shown { text: line, origin: self.origin.within(&part), cut: self.cut }
                }
                None => self.clone().cut_to(line),
            })
            .collect()
    }
}

/// How many bytes `one` and `other` start with alike.
fn shared(one: impl Iterator<Item = char>, other: impl Iterator<Item = char>) -> usize {
    one.zip(other).take_while(|(a, b)| a == b).map(|(a, _)| a.len_utf8()).sum()
}

impl Origin {
    /// Whether the words from here start with what a person or a program
    /// wrote.
    fn starts_with_theirs(&self) -> bool {
        match self {
            Origin::Theirs => true,
            Origin::AsSent => false,
            Origin::Message { values, .. } => {
                values.iter().any(|(at, value)| at.start == 0 && !at.is_empty() && value.starts_with_theirs())
            }
        }
    }

    /// The values' places once `change` has been made to `words`, which they
    /// are places in, piece by piece.
    fn moved(&mut self, words: &str, change: &impl Fn(&str) -> String) {
        let Origin::Message { values, .. } = self else { return };
        for (at, value) in values {
            value.moved(&words[at.clone()], change);
            let start = change(&words[..at.start]).len();
            *at = start..start + change(&words[at.clone()]).len();
        }
    }

    /// Where the words in `part` of these came from.
    fn within(&self, part: &Range<usize>) -> Origin {
        match self {
            Origin::Message { name, .. } => Origin::Message { name, values: self.values_within(part) },
            other => other.clone(),
        }
    }

    /// What `part` holds of each value, placed from its start.
    fn values_within(&self, part: &Range<usize>) -> Vec<(Range<usize>, Origin)> {
        let Origin::Message { values, .. } = self else { return Vec::new() };
        values
            .iter()
            .filter_map(|(at, value)| {
                let kept = at.start.max(part.start)..at.end.min(part.end);
                let inside = value.within(&(kept.start.checked_sub(at.start)?..kept.end.checked_sub(at.start)?));
                (!kept.is_empty()).then(|| (kept.start - part.start..kept.end - part.start, inside))
            })
            .collect()
    }
}

/// No words at all.
impl Default for Shown {
    fn default() -> Shown {
        Shown::new(String::new(), Origin::Theirs)
    }
}

/// The same in every language, so made into words without one.
impl From<Theirs> for Shown {
    fn from(theirs: Theirs) -> Shown {
        Shown::new(theirs.0, Origin::Theirs)
    }
}

#[cfg(test)]
mod tests;
