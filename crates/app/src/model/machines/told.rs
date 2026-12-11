//! Something a machine's client is told by itself, nothing asked (its
//! daemon's build, the files it didn't read): as told on the connection
//! now, and as last told, which a card shows as last seen while the
//! machine isn't reached.

use std::time::SystemTime;

/// What a machine's client was told of one thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told<T> {
    /// As told on its connection now; `None` while not told (no
    /// connection, or one that says nothing of it).
    now: Option<T>,
    /// As last told on any connection since the app opened.
    last: Option<T>,
    /// When what was told stopped being current: it went back to
    /// nothing, as its connection was lost.
    lost: Option<SystemTime>,
}

impl<T> Default for Told<T> {
    fn default() -> Told<T> {
        Told { now: None, last: None, lost: None }
    }
}

impl<T: Clone> Told<T> {
    /// Its client says `told` now, at `at` (`None`: not told).
    pub fn told(&mut self, told: Option<T>, at: SystemTime) {
        match &told {
            Some(_) => {
                self.last.clone_from(&told);
                self.lost = None;
            }
            None if self.now.is_some() => self.lost = Some(at),
            None => {}
        }
        self.now = told;
    }

    /// As told now.
    pub fn now(&self) -> Option<&T> {
        self.now.as_ref()
    }

    /// What a card shows: as told now while its machine is `reached`, else
    /// as last told.
    pub fn shown(&self, reached: bool) -> Option<&T> {
        if reached { self.now.as_ref() } else { self.last.as_ref() }
    }

    /// When what was last told stopped being current, if it has.
    pub fn lost(&self) -> Option<SystemTime> {
        self.lost
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn the_last_told_is_kept_with_when_it_was_lost_until_something_is_told_again() {
        let at = |s| UNIX_EPOCH + Duration::from_secs(s);
        let mut told = Told::default();
        assert_eq!((told.shown(true), told.shown(false)), (None, None), "never told");
        told.told(Some(1), at(10));
        assert_eq!((told.shown(true), told.shown(false), told.lost()), (Some(&1), Some(&1), None));
        told.told(None, at(20));
        assert_eq!((told.shown(true), told.shown(false), told.lost()), (None, Some(&1), Some(at(20))));
        told.told(None, at(30));
        assert_eq!(told.lost(), Some(at(20)), "lost when it first went");
        told.told(Some(2), at(40));
        assert_eq!((told.shown(true), told.shown(false), told.lost()), (Some(&2), Some(&2), None));
    }
}
