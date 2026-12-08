//! A pane's answers to its program's queries: their budget, and how they split.

/// The most answer bytes a pane sends its program at once: a burst
/// this big goes at once, then [`REPLY_RATE`] a second. Real programs ask
/// a few hundred bytes' worth (a whole 256-colour palette is about 8 KiB);
/// past it, answers are dropped and counted, so a program that floods
/// queries without reading its input can't make the app send more than
/// this, however much it writes.
pub const REPLY_BURST: usize = 32 << 10;
/// See [`REPLY_BURST`]: bytes a second, refilled continuously.
pub const REPLY_RATE: usize = 16 << 10;

/// A pane's budget for answers: a token bucket of [`REPLY_BURST`] bytes,
/// refilled at [`REPLY_RATE`].
#[derive(Debug, Clone)]
pub struct ReplyBudget {
    bytes: f64,
    at: Option<std::time::Instant>,
}

impl Default for ReplyBudget {
    fn default() -> ReplyBudget {
        ReplyBudget { bytes: REPLY_BURST as f64, at: None }
    }
}

impl ReplyBudget {
    /// Whether `len` more bytes may go at `now` (and if so, they're spent).
    pub fn spend(&mut self, now: std::time::Instant, len: usize) -> bool {
        if let Some(at) = self.at {
            let refill = now.saturating_duration_since(at).as_secs_f64() * REPLY_RATE as f64;
            self.bytes = (self.bytes + refill).min(REPLY_BURST as f64);
        }
        self.at = Some(now);
        if self.bytes >= len as f64 {
            self.bytes -= len as f64;
            true
        } else {
            false
        }
    }
}

/// `bytes` (answers one after another) split into whole answers: each
/// starts at an ESC that isn't the end of the one before (`ESC \`).
pub fn split_answers(bytes: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..bytes.len() {
        if bytes[i] == 0x1b && bytes.get(i + 1) != Some(&b'\\') {
            out.push(&bytes[start..i]);
            start = i;
        }
    }
    if start < bytes.len() {
        out.push(&bytes[start..]);
    }
    out
}
