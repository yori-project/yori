//! What a change of an agent's status calls for.

/// What a change of an agent's status calls for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// It stopped to ask for something, or failed.
    NeedsYou,
    /// A turn ended, and it is done or idle.
    Finished,
}

impl Heard {
    /// What `now` calls for after `before` (`None`: nothing heard since
    /// the redraw). Only a live change calls for anything: never
    /// the status a pane is told on attaching or catching up.
    pub fn of(before: Option<&yori_client::AgentStatus>, now: &yori_client::AgentStatus) -> Option<Heard> {
        use yori_client::AgentState::{Blocked, Done, Error, Idle};
        if !now.live {
            return None;
        }
        let needs_you = |s: Option<yori_client::AgentState>| matches!(s, Some(Blocked | Error));
        if needs_you(now.state) && !needs_you(before.and_then(|b| b.state)) {
            return Some(Heard::NeedsYou);
        }
        let turn_ended = before.is_some_and(|b| now.turn > b.turn);
        (turn_ended && matches!(now.state, Some(Done | Idle))).then_some(Heard::Finished)
    }
}
