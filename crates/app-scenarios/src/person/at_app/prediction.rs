//! Local echo: what the app draws as predicted before the echo comes back, and
//! the time from each predicted key to its frame.

use super::app_state::pane_of;
use crate::person::at_app::TheirApp as _;
use crate::person::at_app::expectations::AppExpecting as _;
use anyhow::{Result, bail};
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

/// An app person and local echo: what is drawn as predicted, and how soon.
pub trait PredictionSteps {
    /// What they typed into `t` and its echo hasn't come back for is
    /// exactly `text`, drawn as predicted (`panes[].predicted`).
    fn sees_predicted(&self, t: &Terminal, text: &str) -> Expect<'_>;

    /// Nothing they typed into `t` is drawn as predicted now
    /// (`panes[].predicted` is null).
    fn sees_nothing_predicted(&self, t: &Terminal) -> Expect<'_>;

    /// The time from each predicted keypress to the frame that drew it
    /// (`perf.predicted_key_ms`; under 10 ms at p95, a budget
    /// on the Mac, reported on Linux), recorded in the story. The numbers
    /// are recorded, not checked (not enforced until M9); it fails
    /// only when the window drew frames and none of them a predicted key.
    /// A window that drew no frame at all (on a Mac, the person's display
    /// covers it, and macOS draws nothing hidden) has nothing to time: the
    /// story says so.
    fn records_prediction_times(&self) -> impl Future<Output = Result<()>> + Send;
}

impl PredictionSteps for Person {
    fn sees_predicted(&self, t: &Terminal, text: &str) -> Expect<'_> {
        let (t, text) = (t.clone(), text.to_string());
        self.drawn_expect(format!("sees {text:?} predicted in {t}"), "panes[].predicted", move |s| {
            (pane_of(s, &t)?["predicted"] == text.as_str()).then_some(())
        })
    }

    fn sees_nothing_predicted(&self, t: &Terminal) -> Expect<'_> {
        let t = t.clone();
        self.drawn_expect(format!("sees nothing predicted in {t}"), "panes[].predicted", move |s| {
            pane_of(s, &t)?["predicted"].is_null().then_some(())
        })
    }

    async fn records_prediction_times(&self) -> Result<()> {
        let result = async {
            let perf = self.app()?.state().await?["perf"].clone();
            let ms = perf["predicted_key_ms"].clone();
            let drew = perf["frames"].as_u64().is_some_and(|n| n > 0);
            if drew && !ms["keys"].as_u64().is_some_and(|n| n > 0) {
                bail!("expected: {self} had predicted keys drawn\nnone was: `perf.predicted_key_ms` is {ms}");
            }
            Ok(drew.then_some(ms))
        }
        .await;
        let what = match &result {
            Ok(None) => "had nothing drawn to time: their window drew no frame (hidden on this display)".to_string(),
            Ok(Some(ms)) => format!(
                "had predicted keys drawn in p50 {:.1} ms, p95 {:.1} ms, max {:.1} ms ({} keys)",
                ms["p50"].as_f64().unwrap_or(f64::NAN),
                ms["p95"].as_f64().unwrap_or(f64::NAN),
                ms["max"].as_f64().unwrap_or(f64::NAN),
                ms["keys"],
            ),
            Err(_) => "had predicted keys drawn".to_string(),
        };
        self.steps().record_now(self.name(), what, result.map(drop))
    }
}
