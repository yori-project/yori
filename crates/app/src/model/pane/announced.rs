//! A brief note in a pane: a change of control, how an ask ended, or keys going nowhere.

use super::Pane;
use yori_client::ControlNews;

/// How long a pane's note about control shows ("a one-line
/// note in the pane for 3 s").
pub const ANNOUNCED: std::time::Duration = std::time::Duration::from_secs(3);

/// A brief note in a pane, at the bottom of its terminal:
/// a change of control, how an ask ended, or keys going nowhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announced {
    /// What it says.
    pub text: String,
    /// When it was said: it goes [`ANNOUNCED`] after.
    pub at: std::time::Instant,
    /// Said in the needs-you colour: keys typed went nowhere.
    pub needs_you: bool,
    /// What it says where it doesn't fit, its action kept: "mia drives · ⌘J
    /// take".
    pub short: Option<String>,
}
impl Pane {
    /// The note shown now, if it is recent.
    pub fn announcement(&self) -> Option<&Announced> {
        self.announced.as_ref().filter(|a| a.at.elapsed() < ANNOUNCED)
    }

    /// Say `text` in the pane for [`ANNOUNCED`].
    pub fn announce(&mut self, text: impl Into<String>, needs_you: bool) {
        self.announced = Some(Announced { text: text.into(), at: std::time::Instant::now(), needs_you, short: None });
    }

    /// As [`Pane::announce`], with what it says where it doesn't fit.
    pub fn announce_short(&mut self, text: impl Into<String>, short: impl Into<String>, needs_you: bool) {
        self.announce(text, needs_you);
        if let Some(a) = self.announced.as_mut() {
            a.short = Some(short.into());
        }
    }

    /// What the daemon told that is news to this pane's person
    /// ([`Presence::news`](yori_client::Presence::news) decides): said in the pane for 3 s, in the client
    /// crate's words ([`ControlNews::words`]), naming the terminal by its
    /// address, else "this terminal".
    pub(super) fn say_news(&mut self, news: ControlNews) {
        let what = self.address.as_deref().unwrap_or("this terminal");
        let text = news.words(|p| yori_client::called(p.map(|p| p.name.as_str())), what);
        self.announce(text, false);
    }
}
