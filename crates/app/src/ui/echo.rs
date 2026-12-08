//! The app's voice: one backend per platform,
//! here and nowhere else, as `sound.rs` is the bell's. On macOS the
//! system's speech synthesizer (`AVSpeechSynthesizer`) speaks in the
//! Mac's own voice, speed and volume; speaking never waits, the system
//! speaks by itself. Elsewhere the app has no voice, and the model never
//! asks for one (`Workspace::echo_available`).

use std::time::{Duration, Instant};

/// How long a read may take to start: the synthesizer says it isn't
/// speaking for a moment after it is asked to (about a quarter of a
/// second, measured), so silence only counts as finished once it has
/// been heard speaking, or this long after the read.
const START: Duration = Duration::from_secs(3);

/// Speaks what the model says to read aloud.
#[derive(Default)]
pub struct Voice {
    /// When the read being spoken was asked for, and whether it has been
    /// heard speaking since.
    asked: Option<(Instant, bool)>,
    /// The system's synthesizer, made when first spoken with.
    #[cfg(target_os = "macos")]
    synthesizer: Option<objc2::rc::Retained<objc2_avf_audio::AVSpeechSynthesizer>>,
}

#[cfg(target_os = "macos")]
impl Voice {
    /// Speak `text` in the voice whose identifier is `voice` (`None`, or
    /// one the system no longer has: the system's own), in place of
    /// anything being spoken, without waiting.
    pub fn read(&mut self, text: &str, voice: Option<&str>) {
        use objc2_avf_audio::{AVSpeechSynthesisVoice, AVSpeechSynthesizer, AVSpeechUtterance};
        use objc2_foundation::NSString;
        self.stop();
        self.asked = Some((Instant::now(), false));
        // SAFETY: plain Objective-C calls on objects made here and kept
        // alive by `self`; the utterance is retained by the synthesizer.
        unsafe {
            let synthesizer = self.synthesizer.get_or_insert_with(|| AVSpeechSynthesizer::new());
            let utterance = AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(text));
            // The voice, speed and volume the person chose for spoken
            // content, where the system has them for us.
            utterance.setPrefersAssistiveTechnologySettings(true);
            if let Some(voice) =
                voice.and_then(|id| AVSpeechSynthesisVoice::voiceWithIdentifier(&NSString::from_str(id)))
            {
                utterance.setVoice(Some(&voice));
            }
            synthesizer.speakUtterance(&utterance);
        }
    }

    /// Stop speaking, at once.
    pub fn stop(&mut self) {
        use objc2_avf_audio::AVSpeechBoundary;
        self.asked = None;
        if let Some(synthesizer) = &self.synthesizer {
            // SAFETY: a live synthesizer of our own.
            unsafe {
                synthesizer.stopSpeakingAtBoundary(AVSpeechBoundary::Immediate);
            }
        }
    }

    /// Whether the synthesizer says it is speaking now.
    fn speaking(&self) -> bool {
        // SAFETY: a live synthesizer of our own.
        self.synthesizer.as_ref().is_some_and(|s| unsafe { s.isSpeaking() })
    }
}

#[cfg(not(target_os = "macos"))]
impl Voice {
    /// No voice here: nothing is spoken.
    pub fn read(&mut self, _text: &str, _voice: Option<&str>) {
        self.asked = None;
    }

    /// Nothing to stop.
    pub fn stop(&mut self) {}

    /// Never speaking.
    fn speaking(&self) -> bool {
        false
    }
}

/// The voices the settings tab offers, `(identifier, name)`: the system's
/// ordinary voices in the languages the person has the Mac in, none of
/// the novelty ones, by name. A name two voices share (a
/// voice in two regions, or at two qualities) says which it is.
#[cfg(target_os = "macos")]
pub fn voices() -> Vec<(String, String)> {
    use objc2_avf_audio::{AVSpeechSynthesisVoice, AVSpeechSynthesisVoiceQuality, AVSpeechSynthesisVoiceTraits};
    // SAFETY: class methods and getters of the system's own voice objects.
    let found: Vec<(String, String, String, &'static str)> = unsafe {
        // The languages the person has the Mac in, most wanted first (the
        // synthesizer's own "current language" can be another: it said
        // Japanese on a Mac set to British English).
        let mut languages: Vec<String> = objc2_foundation::NSLocale::preferredLanguages()
            .iter()
            .filter_map(|l| l.to_string().split(['-', '_']).next().map(str::to_string))
            .collect();
        if languages.is_empty() {
            let current = AVSpeechSynthesisVoice::currentLanguageCode().to_string();
            languages.push(current.split(['-', '_']).next().unwrap_or("en").to_string());
        }
        AVSpeechSynthesisVoice::speechVoices()
            .iter()
            .filter(|v| !v.voiceTraits().contains(AVSpeechSynthesisVoiceTraits::IsNoveltyVoice))
            .map(|v| {
                let quality = match v.quality() {
                    AVSpeechSynthesisVoiceQuality::Enhanced => "enhanced",
                    AVSpeechSynthesisVoiceQuality::Premium => "premium",
                    _ => "",
                };
                (v.identifier().to_string(), v.name().to_string(), v.language().to_string(), quality)
            })
            .filter(|(_, _, spoken, _)| {
                spoken.split(['-', '_']).next().is_some_and(|l| languages.iter().any(|x| x == l))
            })
            .collect()
    };
    named(found)
}

/// No voices where the app has none.
#[cfg(not(target_os = "macos"))]
pub fn voices() -> Vec<(String, String)> {
    Vec::new()
}

/// `(identifier, name)` for each voice of `found` (its identifier, name,
/// language and quality), in name order: a name only one has is as it
/// is, and one several share adds what tells them apart, the language
/// and then the quality (`Daniel (en-GB)`, `Zoe (en-US, premium)`).
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))] // only macOS has voices to name
fn named(mut found: Vec<(String, String, String, &'static str)>) -> Vec<(String, String)> {
    found.sort_by(|a, b| (&a.1, &a.2, a.3, &a.0).cmp(&(&b.1, &b.2, b.3, &b.0)));
    found.dedup_by(|a, b| a.0 == b.0);
    let shared = |name: &str| found.iter().filter(|v| v.1 == name).count() > 1;
    found
        .iter()
        .map(|(id, name, language, quality)| {
            let label = match (shared(name), quality.is_empty()) {
                (false, _) => name.clone(),
                (true, true) => format!("{name} ({language})"),
                (true, false) => format!("{name} ({language}, {quality})"),
            };
            (id.clone(), label)
        })
        .collect()
}

impl Voice {
    /// Whether the read it was given has finished by itself, asked at
    /// `now`: it is silent, having been heard speaking (or given long
    /// enough to start). Never while nothing was asked for.
    pub fn finished(&mut self, now: Instant) -> bool {
        let Some((at, started)) = self.asked else { return false };
        let done = finished(self.speaking(), started, now.duration_since(at));
        self.asked = if done { None } else { Some((at, started || self.speaking())) };
        done
    }
}

/// Whether a read has finished: silent now, and either heard speaking
/// before or asked for at least [`START`] ago.
fn finished(speaking: bool, started: bool, since: Duration) -> bool {
    !speaking && (started || since >= START)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_are_named_apart_where_they_share_a_name() {
        let found = vec![
            ("v.samantha".to_string(), "Samantha".to_string(), "en-US".to_string(), ""),
            ("v.eddy.us".to_string(), "Eddy".to_string(), "en-US".to_string(), ""),
            ("v.eddy.gb".to_string(), "Eddy".to_string(), "en-GB".to_string(), ""),
            ("v.eddy.gb.e".to_string(), "Eddy".to_string(), "en-GB".to_string(), "enhanced"),
            ("v.samantha".to_string(), "Samantha".to_string(), "en-US".to_string(), ""),
        ];
        let names: Vec<(String, String)> = named(found);
        let as_strs: Vec<(&str, &str)> = names.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!(
            as_strs,
            [
                ("v.eddy.gb", "Eddy (en-GB)"),
                ("v.eddy.gb.e", "Eddy (en-GB, enhanced)"),
                ("v.eddy.us", "Eddy (en-US)"),
                ("v.samantha", "Samantha"),
            ]
        );
    }

    #[test]
    fn a_read_has_finished_once_silent_after_speaking_or_after_long_enough_to_start() {
        let soon = Duration::from_millis(250);
        // Asked a moment ago and not yet speaking: still starting.
        assert!(!finished(false, false, soon));
        assert!(!finished(true, false, soon));
        assert!(!finished(true, true, Duration::from_secs(60)));
        // Heard speaking, now silent: finished.
        assert!(finished(false, true, soon));
        // Never heard speaking (a read too short to catch): finished in the end.
        assert!(finished(false, false, START));
        // Nothing asked for: nothing to finish.
        assert!(!Voice::default().finished(Instant::now()));
    }
}
