//! The session history as the app shows it.

use crate::person::at_app::expectations::AppExpecting as _;
use serde_json::Value;
use yori_scenario::Expect;
use yori_scenario::Person;

// The session history: `history` in `state` (null
// while no history tab is shown): its session, its entries newest first,
// each with its day, time, line and people (their colours), and `more`.
/// An app person and the session history as the app shows it.
pub trait HistorySteps {
    /// The history tab of the session called `session` is shown, and has,
    /// in the order they happened (oldest first, not next to each other),
    /// an entry whose line has each of `lines`; each of those says its
    /// time, and draws each person it names in a colour. It returns every
    /// entry shown, newest first, as `state` says them.
    fn sees_the_history(&self, session: &str, lines: &[&str]) -> Expect<'_, Vec<Value>>;
}

impl HistorySteps for Person {
    fn sees_the_history(&self, session: &str, lines: &[&str]) -> Expect<'_, Vec<Value>> {
        let session = session.to_string();
        let lines: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        let what = format!("sees {session}'s history say, in order: {}", lines.join(" · "));
        self.history_expect(what, move |h| {
            if h["session_name"] != session.as_str() || h["loading"] == true {
                return None;
            }
            let entries = h["entries"].as_array()?;
            let mut wanted = lines.iter().peekable();
            for e in entries.iter().rev() {
                let Some(next) = wanted.peek() else { break };
                if e["text"].as_str().is_some_and(|t| t.contains(next.as_str())) {
                    let timed = e["time"].as_str().is_some_and(|t| t.len() == 5 && t.as_bytes()[2] == b':');
                    let coloured = e["people"].as_array().is_some_and(|p| {
                        !p.is_empty() && p.iter().all(|p| p["colour"].as_str().is_some_and(|c| c.starts_with('#')))
                    });
                    if !(timed && coloured) {
                        return None;
                    }
                    wanted.next();
                }
            }
            wanted.peek().is_none().then(|| entries.clone())
        })
    }
}

/// A wait on what the history tab draws.
pub(crate) trait HistoryExpecting {
    fn history_expect<'a, T: Send + 'a>(
        &'a self,
        what: String,
        check: impl Fn(&Value) -> Option<T> + Send + Sync + 'a,
    ) -> Expect<'a, T>;
}

impl HistoryExpecting for Person {
    fn history_expect<'a, T: Send + 'a>(
        &'a self,
        what: String,
        check: impl Fn(&Value) -> Option<T> + Send + Sync + 'a,
    ) -> Expect<'a, T> {
        self.drawn_expect(what, "history", move |s| s["history"].is_object().then(|| check(&s["history"])).flatten())
    }
}
