//! Syntax highlighting in the diff: each side of the file
//! shown is read whole and highlighted as the file viewer highlights
//! (`model::highlight`), the language from its path, and a diff's line
//! takes the colours of the line it is in its side. The diff is plain
//! until every side it needs is in, so it never shows half coloured, and
//! a line whose text isn't its side's line (the file changed since the
//! diff was read) stays plain rather than take another line's colours.
//!
//! A side is kept by the blob it is and the language it was read as:
//! the same blob is the same text, so a read after staging a hunk asks
//! only for the side that changed. The model reads nothing: each side to
//! read goes out as a [`GitJob::Syntax`], and comes back highlighted,
//! off the window's thread, through [`View::on_syntax`].

pub mod state;

use super::sides::sides;
use super::{Cell, GitDone, GitJob, List, View};
use crate::language::messages::{changes, files};
use crate::language::{Said, Theirs};
use crate::model::highlight::{self, Language, Span};
use crate::model::viewer::too_big_to_highlight;
use std::path::{Path, PathBuf};
use yori_client::git::changes::Side;
use yori_client::git::diff::FileDiff;
use yori_client::git::side::SideText;

/// The most sides kept highlighted, per view: the oldest goes first.
const SIDES_KEPT: usize = 8;

/// What a highlighted side is kept under: its blob (for the work tree's
/// file, the blob git would store), and the language it was read as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideKey {
    /// The blob's id.
    pub id: String,
    /// The language its path says.
    pub language: Language,
}

/// One side to read whole and highlight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SideAsk {
    /// The repository's top folder.
    pub root: PathBuf,
    /// Where its text is.
    pub source: Side,
    /// What it is kept under.
    pub key: SideKey,
}

/// One side as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SideSyntax {
    /// Highlighted: its lines, and each line's spans.
    Highlighted {
        /// The side's lines, as a diff has them (no line ends).
        lines: Vec<String>,
        /// Each line's spans, byte ranges of it.
        spans: Vec<Vec<Span>>,
    },
    /// Not highlighted, and why, as the file's header says it.
    Plain(Said),
}

impl SideSyntax {
    /// `text` highlighted as `language`. Takes a while for a big side:
    /// run off the window's thread.
    pub fn of(language: Language, text: SideText) -> SideSyntax {
        let SideText::Whole(text) = text else { return SideSyntax::Plain(too_big_to_highlight()) };
        let lines: Vec<String> = text.strip_suffix('\n').unwrap_or(&text).split('\n').map(str::to_string).collect();
        match highlight::highlight(language, &lines) {
            Some(spans) => SideSyntax::Highlighted { lines, spans },
            None => SideSyntax::Plain(files::cant_highlight(Theirs::name(language.name())).into()),
        }
    }

    /// The spans of its line `number` (from 1), if that line is `text`.
    fn line(&self, number: u32, text: &str) -> Option<&[Span]> {
        let SideSyntax::Highlighted { lines, spans } = self else { return None };
        let at = (number as usize).checked_sub(1)?;
        (lines.get(at)? == text).then(|| spans.get(at).map(Vec::as_slice)).flatten()
    }
}

/// A side as kept: read, or why its read failed.
type Kept = Result<SideSyntax, Failed>;

/// A side's read that failed.
#[derive(Debug, Clone)]
struct Failed {
    /// Why.
    why: Said,
    /// [`View::version`] then: the side is asked for again once the
    /// view has read again, never on a timer.
    version: u64,
}

/// A view's highlighted sides.
#[derive(Debug, Clone, Default)]
pub struct Syntax {
    /// The sides in, oldest first.
    sides: Vec<(SideKey, Kept)>,
    /// The sides asked for and not in yet.
    asked: Vec<SideKey>,
}

/// How far a file's highlighting is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Highlight {
    /// Nothing colours it: no language its path says, no side read highlighted.
    Plain,
    /// A side it needs isn't in yet: plain until it is.
    Reading,
    /// Coloured.
    Highlighted,
}

impl Highlight {
    /// `state`'s word for it.
    pub fn word(self) -> &'static str {
        match self {
            Highlight::Plain => "plain",
            Highlight::Reading => "reading",
            Highlight::Highlighted => "highlighted",
        }
    }
}

/// Where a diff's line is drawn: which side's colours an unchanged line takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    /// The one column of a unified diff, and the left one side by side:
    /// the old side's, as folded lines opened later are.
    Old,
    /// The right column side by side: the new side's.
    New,
}

/// The highlighting of one file's diff: its old side's and its new side's.
#[derive(Debug, Clone, Copy)]
pub struct FileSyntax<'a> {
    /// Each side in (the old, the new): `None` for a side with nothing to read.
    sides: [Option<&'a Kept>; 2],
    /// A side it needs isn't in yet.
    reading: bool,
}

impl<'a> FileSyntax<'a> {
    /// How far it is.
    pub fn state(&self) -> Highlight {
        if self.reading {
            Highlight::Reading
        } else if self.sides.iter().flatten().any(|k| matches!(k, Ok(SideSyntax::Highlighted { .. }))) {
            Highlight::Highlighted
        } else {
            Highlight::Plain
        }
    }

    /// What the file's header says of sides that aren't highlighted, each once.
    pub fn notes(&self) -> Vec<Said> {
        let mut notes: Vec<Said> = Vec::new();
        for kept in self.sides.iter().flatten().filter(|_| !self.reading) {
            let note = match kept {
                Ok(SideSyntax::Highlighted { .. }) => continue,
                Ok(SideSyntax::Plain(why)) => why.clone(),
                Err(failed) => changes::not_highlighted(failed.why.clone()).into(),
            };
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        notes
    }

    /// The spans of `cell`'s text, drawn in `column`: those of its line
    /// in that column's side, else in the other side (an unchanged line
    /// is in both, and one side may not be highlighted). `None` for a
    /// line that isn't highlighted: drawn as a diff with no highlighting is.
    pub fn line(&self, cell: &Cell, column: Column) -> Option<&'a [Span]> {
        if self.reading {
            return None;
        }
        let [old, new] = self.sides;
        let of = |kept: Option<&'a Kept>, number: Option<u32>| kept?.as_ref().ok()?.line(number?, &cell.text);
        match column {
            Column::Old => of(old, cell.old).or_else(|| of(new, cell.new)),
            Column::New => of(new, cell.new).or_else(|| of(old, cell.old)),
        }
    }
}

impl Syntax {
    /// Those of the sides `needed` not read or asked for yet, now asked
    /// for; a side whose read failed before the view's `version` is one
    /// of them.
    fn want(&mut self, version: u64, needed: [Option<(SideKey, Side)>; 2]) -> Vec<(SideKey, Side)> {
        self.sides.retain(|(_, kept)| !matches!(kept, Err(failed) if failed.version != version));
        let mut asks = Vec::new();
        for (key, source) in needed.into_iter().flatten() {
            if self.kept(&key).is_none() && !self.asked.contains(&key) {
                self.asked.push(key.clone());
                asks.push((key, source));
            }
        }
        asks
    }

    /// A side came back, or why it couldn't be read.
    fn on_side(&mut self, key: SideKey, kept: Kept) {
        self.asked.retain(|k| *k != key);
        self.sides.retain(|(k, _)| *k != key);
        let over = (self.sides.len() + 1).saturating_sub(SIDES_KEPT);
        self.sides.drain(..over);
        self.sides.push((key, kept));
    }

    /// The highlighting of `file` (in `list`).
    pub fn of(&self, list: List, file: &FileDiff) -> FileSyntax<'_> {
        let needed = needed(list, file);
        let sides = [0, 1].map(|i| needed[i].as_ref().and_then(|(key, _)| self.kept(key)));
        let reading = needed.iter().zip(&sides).any(|(n, s)| n.is_some() && s.is_none());
        FileSyntax { sides, reading }
    }

    fn kept(&self, key: &SideKey) -> Option<&Kept> {
        self.sides.iter().find(|(k, _)| k == key).map(|(_, kept)| kept)
    }
}

/// What to read to highlight `file` (in `list`): its old side and its new
/// side, each with what it is kept under. `None` for a side that isn't
/// there, or whose path says no language the viewer highlights; neither
/// for a file with no lines to draw.
fn needed(list: List, file: &FileDiff) -> [Option<(SideKey, Side)>; 2] {
    if file.binary || file.hunks.is_empty() {
        return [None, None];
    }
    let (old, new) = sides(list, file);
    let side = |source: Side, id: &Option<String>, path: &str| {
        let language = highlight::language_of(Path::new(path))?;
        (source != Side::None).then_some((SideKey { id: id.clone()?, language }, source))
    };
    // A renamed file's old side is read as the language its old name says.
    let old_path = file.from.as_deref().unwrap_or(&file.path);
    [side(old, &file.old_id, old_path), side(new, &file.new_id, &file.path)]
}

impl View {
    /// The sides of the file shown to read and highlight (when a
    /// file is shown), those not read or asked for yet.
    pub fn want_syntax(&mut self) -> Vec<GitJob> {
        let Some((list, file)) = self.file() else { return Vec::new() };
        let asks = self.syntax.want(self.version, needed(list, file));
        // A file shown was read, so its repository's top folder is known.
        let Some(root) = self.root() else { return Vec::new() };
        asks.into_iter().map(|(key, source)| GitJob::Syntax(SideAsk { root: root.clone(), source, key })).collect()
    }

    /// A side asked for came back.
    pub fn on_syntax(&mut self, key: SideKey, result: Result<GitDone, Said>) {
        let read = result.and_then(|done| match done {
            GitDone::Syntax(side) => Ok(side),
            other => Err(other.unexpected()),
        });
        self.syntax.on_side(key, read.map_err(|why| Failed { why, version: self.version }));
    }

    /// The highlighting of the file shown, if one is.
    pub fn file_syntax(&self) -> Option<FileSyntax<'_>> {
        self.file().map(|(list, file)| self.syntax.of(list, file))
    }
}

#[cfg(test)]
mod tests;
