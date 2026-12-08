//! What the app keeps of what each machine's daemon offers: the features
//! it asks every daemon about (this machine's too), and what a machine's
//! view keeps of them. One list, so a feature the model reads of a
//! machine is always one it was asked about.

use super::machines::MachineView;
use yori_client::Feature;

/// The features the app asks each machine's daemon about: those
/// [`MachineView::take_features`] keeps, and chat. One left out reads as
/// never offered.
pub const ASKED: [Feature; 6] =
    [Feature::Sessions, Feature::Update, Feature::Shared, Feature::Worktrees, Feature::Conversation, Feature::Chat];

impl MachineView {
    /// Keep what its daemon offers, as `can` says when it is reached.
    pub fn take_features(&mut self, can: &impl Fn(Feature) -> bool) {
        self.sessions_feature = can(Feature::Sessions);
        self.update_feature = can(Feature::Update);
        self.shared_feature = can(Feature::Shared);
        self.worktrees_feature = can(Feature::Worktrees);
        self.conversation_feature = can(Feature::Conversation);
    }
}
