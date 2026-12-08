//! Agents in the app: the sounds and tab marks their reports make, each
//! person's own seen turn, and the agents view (app-agents.md).

mod sounds_by_setting;
mod status;
mod view;

pub(super) use sounds_by_setting::AGENTS_SOUND_BY_THE_NOTIFY_SETTING_PANE_OR_NOT;
pub(super) use status::{
    A_FINISHED_TURN_IS_SEEN_PER_PERSON, AN_AGENT_NEEDING_YOU_OR_FINISHING_SOUNDS_AND_MARKS_ITS_TAB,
};
pub(super) use view::THE_AGENTS_VIEW_LISTS_EVERY_AGENT_MOST_URGENT_FIRST;
