//! Reading the selection aloud.
//!
//! **Echo**: `echo.selection` has the app speak the focused
//! pane's selection (its own selection, never the clipboard), made
//! into sentences first ([`spoken_text`]). One voice for the app; a
//! new read takes the place of the one being spoken. Nothing stops
//! it but Escape, "Stop echo", the tab's echo mark and the key with
//! nothing selected: not another tab, pane or selection, nor
//! the pane it was read from closing. The model only says what to
//! speak ([`Say`]); the window's backend speaks it (`ui/echo.rs`) and
//! says when the voice has finished. Only where the app has a voice
//! (macOS).
//!
//! **Echo mark**: while the voice speaks, the tab holding the pane the
//! text was read from shows it; a click there stops the voice.
//!
//! The echo is this app's, in memory: nothing of it is sent to a daemon.

use super::Workspace;
use crate::language::Said;
use crate::model::keymap::Platform;
use crate::model::layout::{PaneId, TabId};

/// The most characters one read speaks: the first of them.
pub const MAX_SPOKEN: usize = 20_000;

/// What a voice says when it is picked in the settings tab.
pub const PREVIEW: &str = "Echo reads your selection in this voice.";

/// What the window's voice is to do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Say {
    /// Speak this, in place of anything being spoken.
    Echo(String),
    /// Speak this in the voice named (`None`: the system's), in place of
    /// anything being spoken: a voice picked in the settings tab, heard
    /// once before the setting is written.
    Preview(String, Option<String>),
    /// Stop speaking.
    Stop,
}

/// What is being read aloud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Echoing {
    /// The text as spoken.
    pub text: String,
    /// The pane it was read from: its tab shows the echo mark.
    /// None for a voice's preview, which no pane's text is.
    pub pane: Option<PaneId>,
}

/// The app's voice, as the model knows it.
#[derive(Debug, Default)]
pub struct Echo {
    /// What is being read, until the voice stops or finishes.
    now: Option<Echoing>,
    /// How many reads the app asked the voice for since it opened
    /// (`state`'s `echo.echoes`: the harness can't hear).
    pub echoes: u64,
    /// What the window's voice has yet to be told, oldest first.
    pending: Vec<Say>,
    /// The voices the settings tab offers, `(identifier, name)`.
    voices: Vec<(String, String)>,
    /// The `echo_voice` setting, as the window last read it: `None` for
    /// the system's voice.
    pub voice: Option<String>,
}

impl Echo {
    /// What is being read, if anything is.
    pub fn echoing(&self) -> Option<&Echoing> {
        self.now.as_ref()
    }

    /// The voices the settings tab offers, `(identifier, name)`, as the
    /// window found them when it opened.
    pub fn voices(&self) -> &[(String, String)] {
        &self.voices
    }

    /// Say which voices the settings tab offers.
    pub fn set_voices(&mut self, voices: Vec<(String, String)>) {
        self.voices = voices;
    }

    /// Take what the voice has yet to be told.
    pub fn take(&mut self) -> Vec<Say> {
        std::mem::take(&mut self.pending)
    }
}

/// blank is one line, its rows joined by a space (a program broke them to
/// fit the width; rows the terminal wrapped come already joined); a blank
/// row parts two lines, where the voice pauses. Box-drawing, block and
/// marker characters that aren't words are left out, so a row of nothing
/// else (a rule, a box's edge) is a blank one. At most the first
/// [`MAX_SPOKEN`] characters.
pub fn spoken_text(text: &str) -> String {
    let mut out = String::new();
    let mut parted = false;
    for row in text.lines() {
        let kept: String = row.chars().map(|c| if is_mark(c) { ' ' } else { c }).collect();
        let words: Vec<&str> = kept.split_whitespace().collect();
        if words.is_empty() {
            parted = !out.is_empty();
            continue;
        }
        if parted {
            out.push_str("\n\n");
        } else if !out.is_empty() {
            out.push(' ');
        }
        parted = false;
        out.push_str(&words.join(" "));
    }
    match out.char_indices().nth(MAX_SPOKEN) {
        Some((end, _)) => out[..end].trim_end().to_string(),
        None => out,
    }
}

/// Whether `c` draws a frame or marks a row and isn't a word: box
/// drawing, blocks and shapes, the media and dingbat marks programs lead
/// rows with, spinners' dots, and a font's private icons.
fn is_mark(c: char) -> bool {
    matches!(
        c,
        '\u{2500}'..='\u{25FF}'
            | '\u{23E9}'..='\u{23FA}'
            | '\u{2700}'..='\u{27BF}'
            | '\u{2800}'..='\u{28FF}'
            | '\u{E000}'..='\u{F8FF}'
            | '\u{F0000}'..='\u{FFFFD}'
    )
}

impl Workspace {
    /// Whether the app has a voice here: on macOS only.
    pub fn echo_available(&self) -> bool {
        self.keymap.platform() == Platform::Mac
    }

    /// `echo.selection`: with a selection in the focused
    /// pane, read it, in place of anything being read; with none,
    /// stop the voice if it speaks. Nothing where the app has no voice.
    pub(super) fn echo_selection(&mut self) -> Result<(), Said> {
        if !self.echo_available() || self.mic.is_hot() {
            return Ok(());
        }
        let Some(pane) = self.layout.focused() else { return Ok(()) };
        // The app's own selection; else what the pane's program last
        // copied: its selection for as long as it copies
        // nothing else, so it is read again each time it is asked for.
        let selected = self.selection_text().or_else(|| self.panes.get(&pane).and_then(|p| p.echo_copy.clone()));
        let Some(text) = selected.map(|t| spoken_text(&t)).filter(|t| !t.is_empty()) else {
            self.stop_echo();
            return Ok(());
        };
        // Asked for what it is reading now, from the same pane: it
        // stops. Anything else is read in its place.
        if self.echo.now.as_ref().is_some_and(|now| now.pane == Some(pane) && now.text == text) {
            self.stop_echo();
            return Ok(());
        }
        self.echo.echoes += 1;
        self.echo.pending.push(Say::Echo(text.clone()));
        self.echo.now = Some(Echoing { text, pane: Some(pane) });
        Ok(())
    }

    /// A voice picked in the settings tab is heard once, saying
    /// [`PREVIEW`] (`voice`: its identifier, `None` for the system's), in
    /// place of anything being read. An echo like any other, with no pane:
    /// counted, stopped by Escape, and no tab marked.
    pub fn echo_preview(&mut self, voice: Option<String>) {
        if !self.echo_available() || self.mic.is_hot() {
            return;
        }
        self.echo.echoes += 1;
        self.echo.pending.push(Say::Preview(PREVIEW.into(), voice));
        self.echo.now = Some(Echoing { text: PREVIEW.into(), pane: None });
    }

    /// Stop the voice (Escape, "Stop echo", the echo mark).
    /// Whether it was speaking.
    pub fn stop_echo(&mut self) -> bool {
        if self.echo.now.take().is_none() {
            return false;
        }
        self.echo.pending.push(Say::Stop);
        true
    }

    /// The voice finished what it was given: nothing is being read.
    pub fn echo_finished(&mut self) {
        self.echo.now = None;
    }

    /// Whether `tab` has the echo mark: the voice speaks, and the
    /// pane its text was read from is in this tab (wherever it has moved
    /// to since; none, once that pane has closed).
    pub fn tab_echo(&self, tab: TabId) -> bool {
        let Some(reading) = &self.echo.now else { return false };
        reading.pane.is_some_and(|pane| self.layout.tab(tab).is_some_and(|t| t.root.contains(pane)))
    }
}

#[cfg(test)]
mod tests;
