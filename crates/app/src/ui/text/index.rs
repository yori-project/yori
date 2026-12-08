//! Which characters each installed face has, worked out on a thread of
//! its own and published face by face, so the window only ever searches
//! ranges. Its own module as the fonts thread's side of fallback.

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

/// One face looked at: which, whether an emoji face, and the code points
/// it has, as sorted ranges.
type Scanned = (fontdb::ID, bool, Vec<(u32, u32)>);

/// Which characters each installed face has, as ranges of code points,
/// worked out from each face's character map once, on a thread of its own,
/// in the order fallback tries the faces (colour emoji faces first), and
/// published face by face, so the window only ever searches ranges.
pub struct Index {
    /// The faces looked at so far: which, whether an emoji face, and its ranges.
    pub(super) scanned: std::sync::Mutex<Vec<Scanned>>,
    pub(super) done: std::sync::atomic::AtomicBool,
}

impl Index {
    /// Start looking at `order`'s faces (emoji faces, then the rest),
    /// calling `wake` as more are known.
    pub(super) fn start(
        db: fontdb::Database,
        order: (Vec<fontdb::ID>, Vec<fontdb::ID>),
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Arc<Index> {
        Index::run(wake, move |index, wake| {
            let (emoji, rest) = order;
            let faces = emoji.into_iter().map(|id| (id, true)).chain(rest.into_iter().map(|id| (id, false)));
            for (n, (id, is_emoji)) in faces.enumerate() {
                let ranges = db.with_face_data(id, coverage).unwrap_or_default();
                index.scanned.lock().unwrap_or_else(|e| e.into_inner()).push((id, is_emoji, ranges));
                if n % 32 == 31 {
                    wake();
                }
            }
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

    /// The first face in fallback order that has `c`, as far as is known.
    pub(super) fn find(&self, c: char, emoji: bool) -> Lookup {
        // Read first: once done, every face has been published.
        let done = self.done.load(std::sync::atomic::Ordering::SeqCst);
        let scanned = self.scanned.lock().unwrap_or_else(|e| e.into_inner());
        let c = c as u32;
        let has = |ranges: &[(u32, u32)]| {
            let i = ranges.partition_point(|&(start, _)| start <= c);
            i > 0 && ranges[i - 1].1 >= c
        };
        let hit = if emoji { scanned.iter().find(|f| f.1 && has(&f.2)) } else { None };
        match hit.or_else(|| scanned.iter().find(|f| !f.1 && has(&f.2))) {
            Some(face) => Lookup::Found(face.0),
            // Only an emoji face has it (`✅` with no selector): drawn
            // from that face rather than as the box.
            None if done => match scanned.iter().find(|f| f.1 && has(&f.2)) {
                Some(face) => Lookup::Found(face.0),
                None => Lookup::Missing,
            },
            None => Lookup::NotYet,
        }
    }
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
