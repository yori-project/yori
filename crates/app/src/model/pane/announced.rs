//! A brief note in a pane: a change of control, how an ask ended, or keys going nowhere.

use super::Pane;
use super::control_words::control_news;
use super::remark::Remark;
use crate::language::Said;
use yori_client::ControlNews;

/// How long a pane's note about control shows ("a one-line
/// note in the pane for 3 s").
pub const ANNOUNCED: std::time::Duration = std::time::Duration::from_secs(3);

/// A brief note in a pane, at the bottom of its terminal:
/// a change of control, how an ask ended, or keys going nowhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announced {
    /// What it says.
    pub says: Remark,
    /// When it was said: it goes [`ANNOUNCED`] after.
    pub at: std::time::Instant,
    /// Said in the needs-you colour: keys typed went nowhere.
    pub needs_you: bool,
}
impl Pane {
    /// The note shown now, if it is recent.
    pub fn announcement(&self) -> Option<&Announced> {
        self.announced.as_ref().filter(|a| a.at.elapsed() < ANNOUNCED)
    }

    /// Say `words` in the pane for [`ANNOUNCED`].
    pub fn announce(&mut self, words: impl Into<Said>) {
        self.announced =
            Some(Announced { says: Remark::plain(words), at: std::time::Instant::now(), needs_you: false });
    }

    /// Say that keys typed went nowhere, as `says` has it, for [`ANNOUNCED`].
    pub fn announce_lost_keys(&mut self, says: Remark) {
        self.announced = Some(Announced { says, at: std::time::Instant::now(), needs_you: true });
    }

    /// What the daemon told that is news to this pane's person
    /// ([`Presence::news`](yori_client::Presence::news) decides): said in the pane for 3 s, naming the
    /// terminal by its address, else "this terminal".
    pub(super) fn say_news(&mut self, news: ControlNews) {
        let said = control_news(&news, self.address.as_deref());
        self.announce(said);
    }
}
