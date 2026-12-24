//! The quick actions in the window's model: those read from `actions.toml`
//! and the person's icons for them.

use crate::model::quick_actions::QuickActions;
use crate::model::quick_actions::icon_file::ActionIcon;

/// What is known of the quick actions.
#[derive(Debug, Default)]
pub struct QuickActionsRead {
    /// The actions, and what each surface shows, as last read.
    pub file: QuickActions,
    /// The person's icons for them.
    pub icons: Vec<ActionIcon>,
}
