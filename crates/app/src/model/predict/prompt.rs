//! Streaming OSC 133 semantic prompt tracker for a pane's raw PTY output.
//!
//! Modern interactive shells (zsh, bash, fish, PowerShell, Starship, etc.) emit
//! OSC 133 marks around each prompt lifecycle:
//! - `133;A`: prompt drawing started
//! - `133;B`: command input started (the shell is waiting for typed input)
//! - `133;C`: command execution started
//! - `133;D`: command finished
//!
//! Tracking `133;B` lets the local-echo predictor draw even the very first
//! character of a command in 0 ms on high-latency links, while immediately
//! disarming as soon as the user presses Enter/Esc/Ctrl-C or `133;C`/`NoEcho`
//! arrives (so password prompts and modal editors never leak a single key).

/// Maximum parameter bytes tolerated inside an OSC 133 sequence before bailing.
const MAX_PARAM_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Scan {
    #[default]
    Idle,
    Esc,
    /// Matching the 4-byte prefix `133;`.
    Prefix(u8),
    /// Waiting for `A`, `B`, `C`, or `D`.
    Kind,
    /// Skipping optional `;params` until BEL (`0x07`) or ST (`ESC \`).
    Tail {
        kind: u8,
        len: u8,
    },
    /// Saw `ESC` inside `Tail`; expecting `\` to complete ST.
    St {
        kind: u8,
    },
}

/// Tracks whether a pane's interactive shell is currently parked at an OSC 133
/// command prompt, and captures the exact cursor column/row where input starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PromptTracker {
    scan: Scan,
    /// Shell emitted `OSC 133;B` and has not left input mode since.
    ready: bool,
    /// Waiting to capture `frame.cursor.position` as the prompt's input origin.
    needs_origin: bool,
    /// Exact `(col, row)` where the shell prompt ends and user input begins.
    origin: Option<(u16, u16)>,
}

impl PromptTracker {
    /// Whether the shell is known to be waiting for command-line input right now.
    pub fn is_ready(&self) -> bool {
        self.ready
    }

    /// Exact `(col, row)` where the current shell prompt's input starts, if known.
    pub fn origin(&self) -> Option<(u16, u16)> {
        self.origin
    }

    /// Capture the prompt's input origin from the up-to-date frame cursor once
    /// after `OSC 133;B` (ignored on alternate screen).
    pub fn capture_origin(&mut self, cursor: Option<(u16, u16)>, alt_screen: bool) {
        if alt_screen {
            self.disarm();
            return;
        }
        if self.ready && self.needs_origin {
            let keep_existing = matches!(
                (self.origin, cursor),
                (Some((old_col, old_row)), Some((c, r)))
                    if (r == old_row && c >= old_col)
                        || (r > old_row && r <= old_row.saturating_add(super::placement::MAX_WRAP_ROWS))
            );
            if !keep_existing {
                self.origin = cursor;
            }
            self.needs_origin = false;
        }
    }

    /// Disarm prompt-ready state locally (e.g. Enter, Esc, Ctrl-C, alt-screen,
    /// `NoEcho`, or a prediction miss) without disturbing the byte scanner.
    pub fn disarm(&mut self) {
        self.ready = false;
        self.needs_origin = false;
        self.origin = None;
    }

    /// Reset both scanner and prompt state (reconnect / full screen redraw).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Scan a raw chunk of PTY output bytes for OSC 133 marks.
    pub fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.step(b);
        }
    }

    fn step(&mut self, b: u8) {
        self.scan = match self.scan {
            Scan::Idle => idle(b),
            Scan::Esc => esc(b),
            Scan::Prefix(n) => prefix(n, b),
            Scan::Kind => kind(b),
            Scan::Tail { kind, len } => self.tail(kind, len, b),
            Scan::St { kind } => self.st(kind, b),
        };
    }

    fn tail(&mut self, kind: u8, len: u8, b: u8) -> Scan {
        match b {
            0x07 => {
                self.commit(kind);
                Scan::Idle
            }
            0x1b => Scan::St { kind },
            b if b >= 0x20 && usize::from(len) < MAX_PARAM_BYTES => Scan::Tail { kind, len: len + 1 },
            _ => Scan::Idle,
        }
    }

    fn st(&mut self, kind: u8, b: u8) -> Scan {
        match b {
            b'\\' => {
                self.commit(kind);
                Scan::Idle
            }
            0x1b => Scan::Esc,
            _ => Scan::Idle,
        }
    }

    fn commit(&mut self, kind: u8) {
        match kind {
            b'A' => {
                // Mid-line async prompt redraw (`zle reset-prompt`) re-emits
                // 133;A ... 133;B without leaving input mode; keep `origin`
                // until 133;C/D or `disarm()` clears it.
                self.ready = false;
                self.needs_origin = false;
            }
            b'B' => {
                self.ready = true;
                self.needs_origin = true;
            }
            _ => self.disarm(),
        }
    }
}

fn idle(b: u8) -> Scan {
    if b == 0x1b { Scan::Esc } else { Scan::Idle }
}

fn esc(b: u8) -> Scan {
    match b {
        b']' => Scan::Prefix(0),
        0x1b => Scan::Esc,
        _ => Scan::Idle,
    }
}

fn prefix(n: u8, b: u8) -> Scan {
    const TAG: &[u8; 4] = b"133;";
    if b == TAG[usize::from(n)] {
        if n == 3 { Scan::Kind } else { Scan::Prefix(n + 1) }
    } else if b == 0x1b {
        Scan::Esc
    } else {
        Scan::Idle
    }
}

fn kind(b: u8) -> Scan {
    match b {
        b'A' | b'B' | b'C' | b'D' => Scan::Tail { kind: b, len: 0 },
        0x1b => Scan::Esc,
        _ => Scan::Idle,
    }
}
