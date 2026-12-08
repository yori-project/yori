//! The glyph atlas: glyphs and SVG marks rasterised into one RGBA texture,
//! packed in shelves, and when it fills, started again and the frame built
//! again, at most once a second for a glyph left out. Its own module as the
//! bounded cache every frame places its glyphs through.

use crate::ui::text::FontId;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The atlas's side, in pixels: 16 MB of RGBA, its bound.
pub(super) const ATLAS: u32 = 2048;

/// Glyphs rasterised into one RGBA texture, packed in shelves: coverage
/// in alpha for text, the glyph's own colours for emoji and SVG marks.
/// Bounded: when it fills, it starts again and the frame is built again
/// (`draw`).
pub(super) struct Atlas {
    pub(super) texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    pub(super) packer: Packer,
}

/// A glyph in the atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum GlyphKey {
    /// A font's glyph: its font, glyph id and size (quarter pixels).
    Glyph(FontId, u16, u32),
    /// An SVG mark ([`Gpu::mark_ids`]'s number for it), its width and
    /// height in device pixels, and whether it is dulled: one per size and
    /// scale, so it is sharp at each.
    Mark(u32, u32, u32, bool),
}

/// What the atlas knows of a glyph.
#[derive(Clone, Copy)]
pub(super) enum Slot {
    /// Rasterised and placed.
    Placed(Placed),
    /// Nothing to draw (blank, or too big for the atlas).
    Blank,
    /// Left out by a frame that needed more than the atlas holds.
    Dropped,
}

/// Glyph sets kept in [`Packer::settled`], at most: past that, no frame
/// starts the atlas again for a dropped glyph until new glyphs fill it.
const SETTLED_KEPT: usize = 64;

/// A glyph set that has had its fresh start may have another once this
/// long has passed since the last (checked on the next frame drawn): at
/// most one a second, so a glyph left out isn't left out for good.
const RETRY_AGAIN: Duration = Duration::from_secs(1);

/// Where glyphs go in the atlas and when it starts again, apart from the
/// texture so a test can use a tiny one. Frames are built through
/// [`build_frame`], which counts the glyphs each build asks for.
pub(super) struct Packer {
    /// The atlas's side, in pixels.
    side: u32,
    /// Each glyph asked for since the atlas last started, and the build
    /// that last asked for it.
    pub(super) glyphs: HashMap<GlyphKey, (Slot, u64)>,
    x: u32,
    y: u32,
    row: u32,
    /// How many times it has filled up (or retried) and started again.
    pub(super) cleared: u64,
    /// While set (a frame's second build), a full atlas drops glyphs
    /// rather than starting again under the frame's feet.
    no_restart: bool,
    /// Glyphs dropped because one frame needed more than the atlas holds.
    pub(super) dropped: u64,
    /// The current build, counting from 1.
    build: u64,
    /// Distinct glyphs the current build has asked for.
    needed: usize,
    /// Which they are, as an order-free fingerprint of the set.
    print: u64,
    /// The current build asked for a glyph a frame dropped.
    wants_dropped: bool,
    /// The current build dropped a glyph.
    dropping: bool,
    /// How many glyphs the build that last dropped some needed: a later
    /// frame needing fewer that asks for a dropped glyph starts the atlas
    /// again once for it ([`Packer::retry`]).
    dropped_at: Option<usize>,
    /// The glyph sets (fingerprints) of frames that dropped glyphs or had
    /// their fresh start since a frame with a set not among them last
    /// filled the atlas: each gets one fresh start, so frames that take
    /// turns (one too big, one wanting what it dropped) don't start the
    /// atlas again each time. At most [`SETTLED_KEPT`].
    settled: Vec<u64>,
    /// When a frame last had a fresh start for its dropped glyphs.
    retried_at: Option<Instant>,
}

impl Packer {
    pub(super) fn new(side: u32) -> Packer {
        Packer {
            side,
            glyphs: HashMap::new(),
            x: 1,
            y: 1,
            row: 0,
            cleared: 0,
            no_restart: false,
            dropped: 0,
            build: 0,
            needed: 0,
            print: 0,
            wants_dropped: false,
            dropping: false,
            dropped_at: None,
            settled: Vec::new(),
            retried_at: None,
        }
    }

    /// A build of a frame begins.
    fn begin(&mut self) {
        self.build += 1;
        self.needed = 0;
        self.print = 0;
        self.wants_dropped = false;
        self.dropping = false;
    }

    /// What the atlas knows of `key`, counting it for this build: `None`
    /// when it is new (to be rasterised, then [`Packer::reserve`]d).
    pub(super) fn lookup(&mut self, key: GlyphKey) -> Option<Option<Placed>> {
        let (slot, used) = self.glyphs.get_mut(&key)?;
        if *used != self.build {
            *used = self.build;
            self.needed += 1;
            self.print = self.print.wrapping_add(fingerprint(key));
        }
        Some(match *slot {
            Slot::Placed(p) => Some(p),
            Slot::Blank => None,
            Slot::Dropped => {
                self.wants_dropped = true;
                None
            }
        })
    }

    /// Remember what `key` is.
    pub(super) fn set(&mut self, key: GlyphKey, slot: Slot) {
        if self.glyphs.insert(key, (slot, self.build)).is_none_or(|(_, used)| used != self.build) {
            self.needed += 1;
            self.print = self.print.wrapping_add(fingerprint(key));
        }
    }

    /// A place for a new `w` × `h` glyph, starting the atlas again when it
    /// is full (unless this build mustn't; then it is dropped). `None`
    /// when it isn't drawn, remembered as such.
    pub(super) fn reserve(&mut self, key: GlyphKey, w: u32, h: u32) -> Option<(u32, u32)> {
        if w + 2 > self.side || h + 2 > self.side {
            self.set(key, Slot::Blank);
            return None;
        }
        if self.x + w + 1 > self.side {
            self.x = 1;
            self.y += self.row + 1;
            self.row = 0;
        }
        if self.y + h + 1 > self.side {
            if self.no_restart {
                // This frame alone needs more than the atlas holds: draw
                // what fits rather than move glyphs it has placed already.
                // Remembered as dropped, so the frames after don't start
                // the atlas again for it, except once for a frame needing
                // fewer glyphs (`retry`).
                self.dropped += 1;
                self.dropping = true;
                self.set(key, Slot::Dropped);
                return None;
            }
            // Full: start again. `draw` builds the frame again, so glyphs
            // placed earlier in it get their new places.
            self.restart();
        }
        let at = (self.x, self.y);
        self.x += w + 1;
        self.row = self.row.max(h);
        Some(at)
    }

    fn restart(&mut self) {
        self.glyphs.clear();
        self.cleared += 1;
        self.x = 1;
        self.y = 1;
        self.row = 0;
        self.dropped_at = None;
    }

    /// After a build that didn't start the atlas again: whether to start
    /// it again for a dropped glyph this frame wants (and do so). Only when
    /// the frame needs fewer glyphs than the one that dropped it, so they
    /// may now fit, and once for each set of glyphs ([`Packer::settled`]),
    /// then again only once [`RETRY_AGAIN`] has passed since the last fresh
    /// start (at `now`): a frame like the last, or frames taking turns with
    /// the one that dropped it, start it again at most once a second.
    fn retry(&mut self, now: Instant) -> bool {
        let new_set = self.settled.len() < SETTLED_KEPT && !self.settled.contains(&self.print);
        let again = self.retried_at.is_some_and(|at| now.saturating_duration_since(at) >= RETRY_AGAIN);
        let due = self.wants_dropped && self.dropped_at.is_some_and(|n| self.needed < n) && (new_set || again);
        if due {
            if new_set {
                self.settled.push(self.print);
            }
            self.retried_at = Some(now);
            self.restart();
        }
        due
    }

    /// A frame's last build has ended; `overflowed` if its first build
    /// filled the atlas and started it again.
    fn end(&mut self, overflowed: bool) {
        if overflowed && !self.settled.contains(&self.print) {
            // New glyphs filled the atlas: every set may have its fresh start again.
            self.settled.clear();
        }
        if self.dropping {
            self.dropped_at = Some(self.needed);
            if self.settled.len() < SETTLED_KEPT && !self.settled.contains(&self.print) {
                self.settled.push(self.print);
            }
        }
    }
}

/// Build a frame with `build` (which places its glyphs through `packer`):
/// again, never starting the atlas again, if it started again part way
/// through (what was placed before then has moved) or a dropped glyph is
/// worth a fresh atlas at `now` ([`Packer::retry`]).
pub(super) fn build_frame<C, T>(
    ctx: &mut C,
    packer: fn(&mut C) -> &mut Packer,
    now: Instant,
    mut build: impl FnMut(&mut C) -> T,
) -> T {
    let cleared = packer(ctx).cleared;
    packer(ctx).begin();
    let mut out = build(ctx);
    let p = packer(ctx);
    let overflowed = p.cleared != cleared;
    if overflowed || p.retry(now) {
        p.no_restart = true;
        p.begin();
        out = build(ctx);
        packer(ctx).no_restart = false;
    }
    packer(ctx).end(overflowed);
    out
}

/// One glyph's share of a build's [`Packer::print`] (a SplitMix64 finaliser
/// of the key; the sum over a set is the same in any order).
fn fingerprint(key: GlyphKey) -> u64 {
    let bits = match key {
        GlyphKey::Glyph(FontId(font), glyph, size) => u64::from(font) << 48 | u64::from(glyph) << 32 | u64::from(size),
        // A mark's: its own top bit, never a glyph's (a font's id is far below 2^15).
        GlyphKey::Mark(id, w, h, dulled) => {
            1 << 63
                | u64::from(id & 0x3fff) << 49
                | u64::from(dulled) << 48
                | u64::from(w & 0xffff) << 16
                | u64::from(h & 0xffff)
        }
    };
    let mut z = bits.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[derive(Clone, Copy)]
pub(super) struct Placed {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) u: u32,
    pub(super) v: u32,
    pub(super) colour: bool,
}
