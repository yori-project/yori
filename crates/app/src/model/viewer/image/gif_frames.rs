//! How many frames a GIF has, from its blocks alone: no pixel is decoded, so
//! an animation of many large frames costs no more than its bytes.

/// The signature, then the logical screen descriptor.
const HEADER: usize = 6 + 7;
/// An image descriptor after its introducer: place, size and flags.
const IMAGE_DESCRIPTOR: usize = 9;
const EXTENSION: u8 = 0x21;
const IMAGE: u8 = 0x2C;

/// Frame count (at least one) and the optional number of repetitions after the first play.
pub(crate) fn gif_frames(bytes: &[u8]) -> (u32, Option<u16>) {
    let mut blocks = Blocks { bytes, at: 0, repeats: None };
    let mut frames = 0;
    if blocks.skip_with_colours(HEADER, 10).is_some() {
        while blocks.next_block(&mut frames).is_some() {}
    }
    (frames.max(1), blocks.repeats)
}

struct Blocks<'a> {
    bytes: &'a [u8],
    at: usize,
    repeats: Option<u16>,
}

impl Blocks<'_> {
    /// Go past the next block, counting it when it is an image; none at the
    /// file's end or at what isn't a block.
    fn next_block(&mut self, frames: &mut u32) -> Option<()> {
        let introducer = *self.bytes.get(self.at)?;
        self.at += 1;
        match introducer {
            // Its label, then its data.
            EXTENSION => {
                // No extension means play once. An explicit zero means repeat forever.
                let extension = &self.bytes[self.at..];
                if let Some([lo, hi, ..]) = extension
                    .strip_prefix(b"\xff\x0bNETSCAPE2.0\x03\x01")
                    .or_else(|| extension.strip_prefix(b"\xff\x0bANIMEXTS1.0\x03\x01"))
                {
                    self.repeats = Some(u16::from_le_bytes([*lo, *hi]));
                }
                self.at += 1;
            }
            IMAGE => {
                self.skip_with_colours(IMAGE_DESCRIPTOR, IMAGE_DESCRIPTOR - 1)?;
                // The code size its pixels start with, then the pixels.
                self.at += 1;
                self.bytes.get(self.at)?;
                *frames = frames.saturating_add(1);
            }
            _ => return None,
        }
        self.skip_data()
    }

    /// Go past a descriptor of `len` bytes, and the colour table its flags
    /// (its byte `flags_at`) say follows it.
    fn skip_with_colours(&mut self, len: usize, flags_at: usize) -> Option<()> {
        let flags = *self.bytes.get(self.at + flags_at)?;
        self.at += len;
        if flags & 0x80 != 0 {
            self.at += 3 << ((flags & 0x07) + 1);
        }
        (self.at <= self.bytes.len()).then_some(())
    }

    /// Go past a run of data: pieces each after its length, up to an empty one.
    fn skip_data(&mut self) -> Option<()> {
        loop {
            let len = usize::from(*self.bytes.get(self.at)?);
            self.at += 1 + len;
            if len == 0 {
                return Some(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_gif_frames(bytes: &[u8]) -> u32 {
        gif_frames(bytes).0
    }

    /// A GIF of `frames` pictures 65535 across and down, whose pixels are
    /// left out: any decoder would refuse it, or run out of memory.
    fn gif(frames: usize) -> Vec<u8> {
        let mut out = b"GIF89a\xff\xff\xff\xff\x80\0\0".to_vec();
        out.extend([0; 6]);
        for _ in 0..frames {
            out.extend([EXTENSION, 0xF9, 4, 0, 10, 0, 0, 0]);
            out.extend([IMAGE, 0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0x81]);
            out.extend([0; 12]);
            out.extend([2, 3, IMAGE, IMAGE, IMAGE, 0]);
        }
        out.push(0x3B);
        out
    }

    #[test]
    fn frames_are_counted_from_the_blocks_alone() {
        assert_eq!(count_gif_frames(&gif(1)), 1);
        assert_eq!(count_gif_frames(&gif(5_000)), 5_000);
    }

    #[test]
    fn a_broken_file_counts_what_it_has() {
        let whole = gif(3);
        for len in 0..whole.len() {
            assert!((1..=3).contains(&count_gif_frames(&whole[..len])), "cut at {len}");
        }
        assert_eq!(count_gif_frames(b"GIF89a"), 1);
    }
}
