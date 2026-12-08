//! The bell in the app: its mark on a tab, the sounds played, an agent's state
//! and turn, and the bells counted.

use super::app_state::pane_of;
use crate::person::at_app::expectations::AppExpecting as _;
use yori_scenario::Expect;
use yori_scenario::Person;
use yori_scenario::Terminal;

// The bell's sound and mark (S-101): `tabs[].bell`,
// `panes[].bell_unseen`, `sounds` (`played`, `last`, `muted_until_seen`).
/// An app person and the bell: its mark on a tab, the sounds played, an
/// agent's state and turn.
pub trait BellSteps {
    /// The tab holding `t`'s pane has the bell mark, or hasn't
    /// (`tabs[].bell`).
    fn sees_bell_mark(&self, t: &Terminal, marked: bool) -> Expect<'_>;

    /// The app has asked the OS for `n` sounds since it opened, the last
    /// one `last` (`sounds.played`, `sounds.last`).
    fn sees_sounds_played(&self, n: u64, last: Option<&str>) -> Expect<'_>;

    /// `t`'s pane was last told its agent is `state` (`"working"`, …;
    /// `None`: no record) at `turn` (`panes[].agent`), and
    /// has the sounds that made by then: a step to wait on before saying
    /// no sound came of it.
    fn sees_agent_state(&self, t: &Terminal, state: Option<&str>, turn: u64) -> Expect<'_>;

    /// `t`'s pane has heard `n` bells (`panes[].bells`), and has the
    /// sounds it made by then: a step to wait on before saying no sound
    /// came of the last.
    fn sees_bells(&self, t: &Terminal, n: u64) -> Expect<'_>;
}

impl BellSteps for Person {
    fn sees_bell_mark(&self, t: &Terminal, marked: bool) -> Expect<'_> {
        let what = if marked { "sees the bell mark on the tab of" } else { "sees no bell mark on the tab of" };
        let t2 = t.clone();
        self.drawn_expect(format!("{what} {t}"), "tabs[].bell", move |s| {
            let tab = pane_of(s, &t2)?["tab"].clone();
            let tab = s["tabs"].as_array()?.iter().find(|x| x["id"] == tab)?;
            (tab["bell"] == marked).then_some(())
        })
    }

    fn sees_sounds_played(&self, n: u64, last: Option<&str>) -> Expect<'_> {
        let last = last.map(str::to_string);
        self.drawn_expect(format!("hears {n} sounds"), "sounds.played", move |s| {
            let played = s["sounds"]["played"] == n;
            let named = last.as_ref().is_none_or(|l| s["sounds"]["last"] == l.as_str());
            (played && named).then_some(())
        })
    }

    fn sees_agent_state(&self, t: &Terminal, state: Option<&str>, turn: u64) -> Expect<'_> {
        let t2 = t.clone();
        let state = state.map(str::to_string);
        let what = format!("sees {t}'s agent {} at turn {turn}", state.as_deref().unwrap_or("without a record"));
        self.app_expect(what, move |s| {
            let agent = &pane_of(s, &t2)?["agent"];
            let same = agent["state"].as_str() == state.as_deref() && agent["turn"] == turn;
            same.then_some(())
        })
    }

    fn sees_bells(&self, t: &Terminal, n: u64) -> Expect<'_> {
        let t2 = t.clone();
        self.app_expect(format!("sees {n} bells rung in {t}"), move |s| (pane_of(s, &t2)?["bells"] == n).then_some(()))
    }
}
