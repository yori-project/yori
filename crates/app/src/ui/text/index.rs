//! Which characters each installed face has, worked out on a thread of
//! its own and published face by face, so the window only ever searches
//! ranges. Its own module as the fonts thread's side of fallback.

use super::region::Region;
use std::sync::Arc;

/// What the index says of a character.
pub(super) enum Lookup {
    /// This face has it: the first in fallback order.
    Found(fontdb::ID),
    /// No installed face has it.
    Missing,
    /// No face looked at so far has it, and some are still to be.
    NotYet,
}

/// What a face is to the characters asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// An emoji face.
    Emoji,
    /// Made for the region the text is written for: a monospace face, or not.
    Own { monospaced: bool },
    /// Any other.
    Other,
}

/// A character asked for.
#[derive(Debug, Clone, Copy)]
pub(super) struct Wanted {
    pub(super) c: char,
    /// Colour emoji faces first.
    pub(super) emoji: bool,
    /// For a terminal: the region's monospace faces before its others.
    pub(super) terminal: bool,
}

/// The installed faces in the order fallback tries them.
pub(super) struct Order {
    pub(super) region: &'static Region,
    pub(super) emoji: Vec<fontdb::ID>,
    /// Those that say they are made for the region, and whether monospace.
    pub(super) own: Vec<(fontdb::ID, bool)>,
    pub(super) rest: Vec<fontdb::ID>,
}

/// One face looked at: which, what it is, and the code points it has, as
/// sorted ranges.
pub(super) type Scanned = (fontdb::ID, Kind, Vec<(u32, u32)>);

/// Which characters each installed face has, as ranges of code points,
/// worked out from each face's character map once, on a thread of its own,
/// in the order fallback tries the faces, and published face by face (the
/// region's own all at once), so the window only ever searches ranges.
pub struct Index {
    pub(super) scanned: std::sync::Mutex<Vec<Scanned>>,
    pub(super) done: std::sync::atomic::AtomicBool,
}

impl Index {
    /// Start looking at `order`'s faces, calling `wake` as more are known. A
    /// face that says it is the region's own but lacks its letters is looked
    /// at last.
    pub(super) fn start(db: fontdb::Database, order: Order, wake: Option<Arc<dyn Fn() + Send + Sync>>) -> Arc<Index> {
        Index::run(wake, move |index, wake| {
            let ranges = |id| db.with_face_data(id, coverage).unwrap_or_default();
            let publish = |faces: Vec<Scanned>| index.scanned.lock().unwrap_or_else(|e| e.into_inner()).extend(faces);
            for id in order.emoji {
                publish(vec![(id, Kind::Emoji, ranges(id))]);
            }
            let own = order.own.into_iter().map(|(id, monospaced)| (id, Kind::Own { monospaced }, ranges(id)));
            let (own, misnamed): (Vec<Scanned>, Vec<Scanned>) =
                own.partition(|(_, _, ranges)| order.region.written_with(|c| covers(ranges, c)));
            publish(own);
            wake();
            for (n, id) in order.rest.into_iter().enumerate() {
                publish(vec![(id, Kind::Other, ranges(id))]);
                if n % 32 == 31 {
                    wake();
                }
            }
            publish(misnamed.into_iter().map(|(id, _, ranges)| (id, Kind::Other, ranges)).collect());
        })
    }

    /// Run `scan` on the fonts thread, which publishes faces into the
    /// index and calls its `wake` as more are known. However `scan` ends,
    /// even by panicking, the index is then done and the window woken, so
    /// characters waiting on it get their answer (their box, if no face
    /// published so far has them) rather than waiting for ever.
    pub(super) fn run(
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
        scan: impl FnOnce(&Index, &dyn Fn()) + Send + 'static,
    ) -> Arc<Index> {
        let index = Arc::new(Index {
            scanned: std::sync::Mutex::new(Vec::new()),
            done: std::sync::atomic::AtomicBool::new(false),
        });
        let finished = Finished { index: index.clone(), wake };
        // If no thread starts, the closure (and `finished` with it) is
        // dropped here, so the index is done: no fallback, every character
        // its box.
        let _ = std::thread::Builder::new().name("yori-app-fonts".into()).spawn(move || {
            let wake = || {
                if let Some(wake) = &finished.wake {
                    wake();
                }
            };
            scan(&finished.index, &wake);
            // `finished` drops here, or while unwinding.
        });
        index
    }

    /// The first face in fallback order that has the character and is
    /// `usable`, as far as is known.
    pub(super) fn find(&self, wanted: Wanted, usable: impl Fn(fontdb::ID) -> bool) -> Lookup {
        // Read first: once done, every face has been published.
        let done = self.done.load(std::sync::atomic::Ordering::SeqCst);
        let scanned = self.scanned.lock().unwrap_or_else(|e| e.into_inner());
        let first = |kind: Kind| {
            let mut faces = scanned.iter().filter(|face| face.1 == kind);
            faces.find(|(id, _, ranges)| covers(ranges, wanted.c) && usable(*id)).map(|face| face.0)
        };
        let own = |monospaced| first(Kind::Own { monospaced });
        let colour = if wanted.emoji { first(Kind::Emoji) } else { None };
        let text = || own(wanted.terminal).or_else(|| own(!wanted.terminal)).or_else(|| first(Kind::Other));
        match colour.or_else(text) {
            Some(face) => Lookup::Found(face),
            // Only an emoji face has it (`✅` with no selector): drawn
            // from that face rather than as the box.
            None if done => first(Kind::Emoji).map_or(Lookup::Missing, Lookup::Found),
            None => Lookup::NotYet,
        }
    }
}

/// Whether `ranges`, sorted, have `c`.
fn covers(ranges: &[(u32, u32)], c: char) -> bool {
    let i = ranges.partition_point(|&(start, _)| start <= c as u32);
    i > 0 && ranges[i - 1].1 >= c as u32
}

/// Marks the index done and wakes the window when dropped: when the fonts
/// thread's scan ends, or unwinds from a panic.
struct Finished {
    index: Arc<Index>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Drop for Finished {
    fn drop(&mut self) {
        self.index.done.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(wake) = &self.wake {
            wake();
        }
    }
}

/// The code points a face's character map has, as sorted ranges.
fn coverage(data: &[u8], index: u32) -> Vec<(u32, u32)> {
    let Some(font) = swash::FontRef::from_index(data, index as usize) else { return Vec::new() };
    let mut points: Vec<u32> = Vec::new();
    font.charmap().enumerate(|c, glyph| {
        if glyph != 0 {
            points.push(c);
        }
    });
    points.sort_unstable();
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    for c in points {
        match ranges.last_mut() {
            Some((_, end)) if *end + 1 >= c => *end = (*end).max(c),
            _ => ranges.push((c, c)),
        }
    }
    ranges
}
