//! What a launch makes of the two files of the saved state: which it goes
//! by, whether they are merged, what this run may write, and what it says.
//! A function of their texts alone.
//!
//! `window-state.json` is the state. `layout.json` is a copy for older
//! versions, which write it back when they are used: then it differs from
//! every copy the state knows of, and the two are merged ([`merged`]).

use super::Saved;
use super::merge::{LeftOut, Merged, UsedOn, merged};
use super::read::{NotUsable, read};
use super::stamp::{CopyMark, Stamped, is_save, sha256_of};

/// What was found at a file's place.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Found {
    /// No file.
    Nothing,
    /// A file with this in it.
    Text(String),
    /// One the system didn't give, and why.
    Unreadable(NotUsable),
}

/// What this run may write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Writes {
    /// The state, then its copy.
    Both,
    /// The state alone: the copy is a file this version can't read.
    StateOnly,
    /// Nothing: the state is in a file this version can't read.
    Nothing,
}

/// One of the two files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum File {
    /// `window-state.json`.
    State,
    /// `layout.json`.
    Copy,
}

/// What a launch has to say of the files.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Notice {
    /// This file can't be used, so nothing is saved in this run.
    NothingSaved(File, NotUsable),
    /// The copy can't be used, so it isn't written in this run.
    CopyLeftAlone(NotUsable),
    /// An older version was used on a stale copy, written then (ms since
    /// 1970) if that is known, and what was since is put back.
    Guessed(Option<u64>),
}

/// The state's file as it was before a merge that had to guess, or that left
/// something out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Replaced {
    /// The save it is kept under.
    pub save: String,
    /// What it held.
    pub text: String,
}

/// What a launch goes by.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Launch {
    /// The state; `None` opens a fresh window.
    pub saved: Option<Saved>,
    /// What this run may write.
    pub writes: Writes,
    /// The copies `window-state.json` goes on knowing of: the one on the
    /// disk, or, while that can't be read, those it knew.
    pub copies: Vec<CopyMark>,
    /// What must be set aside before anything is written.
    pub replaced: Option<Replaced>,
    /// What didn't fit.
    pub left_out: LeftOut,
    /// What to say.
    pub notice: Option<Notice>,
}

/// What a launch makes of `state` and `copy`, as they were found.
pub(super) fn launch(state: &Found, copy: &Found) -> Launch {
    match usable(state) {
        Ok(None) => without_state(copy),
        Ok(Some((text, state))) => with_state(text, state, copy),
        Err(why) => without_writing(File::State, why, usable(copy).ok().flatten().map(|(_, copy)| as_found(copy))),
    }
}

/// The state in `found`, with its text; none where there is no file.
fn usable(found: &Found) -> Result<Option<(&str, Stamped)>, NotUsable> {
    match found {
        Found::Nothing => Ok(None),
        Found::Text(text) => read(text).map(|stamped| Some((text.as_str(), stamped))),
        Found::Unreadable(why) => Err(why.clone()),
    }
}

/// With no `window-state.json`: a first launch, or the first one after an
/// older version, whose file is the state until the next save.
fn without_state(copy: &Found) -> Launch {
    match usable(copy) {
        Ok(None) => written_both(None, Vec::new()),
        Ok(Some((text, copy))) => {
            let mark = CopyMark { save: copy.save.clone(), sha256: sha256_of(text), at: None };
            written_both(Some(as_found(copy)), vec![mark])
        }
        Err(why) => without_writing(File::Copy, why, None),
    }
}

/// With `state`, read from `text`.
fn with_state(text: &str, state: Stamped, copy: &Found) -> Launch {
    let (copy_text, copy) = match usable(copy) {
        Ok(None) => return written_both(Some(state.saved), Vec::new()),
        Ok(Some(copy)) => copy,
        Err(why) => {
            return Launch {
                writes: Writes::StateOnly,
                notice: Some(Notice::CopyLeftAlone(why)),
                ..written_both(Some(state.saved), state.copies)
            };
        }
    };
    let sha256 = sha256_of(copy_text);
    if let Some(known) = state.copies.iter().find(|known| known.sha256 == sha256) {
        let known = known.clone();
        return written_both(Some(state.saved), vec![known]);
    }
    let mark = CopyMark { save: copy.save.clone(), sha256, at: None };
    let guessed = copy.save.is_none() || copy.save != state.save;
    let used = if guessed { UsedOn::AStale } else { UsedOn::TheLatest };
    let started_from = state.copies.iter().find(|known| known.save.is_some() && known.save == copy.save);
    let Merged { saved, left_out } = merged(&state.saved, copy.saved, used);
    let keeps = guessed || left_out != LeftOut::default();
    Launch {
        replaced: keeps.then(|| Replaced { save: kept_under(text, &state), text: text.to_string() }),
        left_out,
        notice: guessed.then(|| Notice::Guessed(started_from.and_then(|known| known.at))),
        ..written_both(Some(saved), vec![mark])
    }
}

fn written_both(saved: Option<Saved>, copies: Vec<CopyMark>) -> Launch {
    Launch { saved, writes: Writes::Both, copies, replaced: None, left_out: LeftOut::default(), notice: None }
}

fn without_writing(file: File, why: NotUsable, saved: Option<Saved>) -> Launch {
    Launch { writes: Writes::Nothing, notice: Some(Notice::NothingSaved(file, why)), ..written_both(saved, Vec::new()) }
}

/// The state of a `layout.json` that is gone by alone. One from before
/// saves had ids is an older version's, which can't have a window without
/// tabs: it lists one whose only tab isn't kept across launches (settings),
/// and doesn't open it again.
fn as_found(copy: Stamped) -> Saved {
    let mut saved = copy.saved;
    if copy.save.is_none() {
        saved.drop_windows_without_tabs(|_| false);
    }
    saved
}

/// What `state`, read from `text`, is set aside under: its save, or, where
/// it has none that can name a file, the start of its hash.
fn kept_under(text: &str, state: &Stamped) -> String {
    match &state.save {
        Some(save) if is_save(save) => save.clone(),
        _ => sha256_of(text)[..super::stamp::SAVE_DIGITS].to_string(),
    }
}

#[cfg(test)]
mod tests;
