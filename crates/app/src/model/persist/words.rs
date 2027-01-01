//! What is said of the saved state's files, to the person.

use super::launch::{File, Notice};
use super::merge::LeftOut;
use super::read::NotUsable;
use super::store::{COPY_FILE, STATE_FILE};
use crate::language::messages::{config, dates};
use crate::language::{Message, Said, Theirs};
use crate::model::dates::date;
use std::path::Path;
use yori_client::history::words::Local;

/// `notice`, of the files in `folder`, said at `now` (ms since 1970).
pub(super) fn of_notice(notice: Notice, folder: &Path, now: u64) -> Said {
    match notice {
        Notice::NothingSaved(File::State, why) => nothing_saved(&folder.join(STATE_FILE), why),
        Notice::NothingSaved(File::Copy, why) => nothing_saved(&folder.join(COPY_FILE), why),
        Notice::CopyLeftAlone(why) => copy_left_alone(&folder.join(COPY_FILE), why),
        Notice::Guessed(Some(at)) => config::older_used(time(at, now)),
        Notice::Guessed(None) => config::older_used_unknown(),
    }
    .into()
}

/// What didn't fit, a sentence for each kind; the state that has it all is
/// kept at `kept`.
pub(super) fn left_out(left_out: LeftOut, kept: &Path) -> Vec<Said> {
    let LeftOut { windows, files } = left_out;
    let windows = (windows > 0).then(|| config::windows_left_out(windows as u64, shown(kept)).into());
    let files = (files > 0).then(|| config::files_left_out(files as u64, shown(kept)).into());
    windows.into_iter().chain(files).collect()
}

fn nothing_saved(path: &Path, why: NotUsable) -> Message {
    match why {
        NotUsable::NotRead(e) => config::layout_not_read(shown(path), e),
        NotUsable::Malformed(e) => config::layout_malformed(shown(path), e),
        NotUsable::Newer(needs) => config::layout_newer(shown(path), needs),
    }
}

fn copy_left_alone(path: &Path, why: NotUsable) -> Message {
    let why = match why {
        NotUsable::NotRead(e) => e.into(),
        NotUsable::Malformed(e) => e,
        NotUsable::Newer(needs) => config::from_newer(needs).into(),
    };
    config::copy_left_alone(shown(path), why)
}

/// The copy couldn't be written: the one there is from `at`, if there is
/// one.
pub(super) fn copy_behind(at: Option<u64>, now: u64) -> Said {
    let file = Theirs::path(COPY_FILE);
    match at {
        Some(at) => config::copy_behind(file, time(at, now)),
        None => config::copy_never(file),
    }
    .into()
}

/// Nothing was saved, as `path` couldn't be written.
pub(super) fn not_saved(path: &Path, why: &std::io::Error) -> Said {
    config::windows_not_saved(shown(path), Theirs::error(why)).into()
}

fn shown(path: &Path) -> Theirs {
    Theirs::path(path.display().to_string())
}

/// "14:02", with its date unless that is today's.
fn time(at: u64, now: u64) -> Said {
    let when = Local::of(at);
    let time = Theirs::number(when.time());
    if when.date() == Local::of(now).date() { time.into() } else { dates::time_on(time, date(&when)).into() }
}
