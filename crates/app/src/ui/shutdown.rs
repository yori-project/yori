//! Ending the app once its event loop has: in which order what it holds is
//! let go of, and how long that takes at most. Its own module as a start
//! waits that long for an app that is closing.

use super::App;
use super::browser_host::HELPERS_STOP_WITHIN;
use crate::leaving::LEAVES_WITHIN;
use crate::model::persist::StateLock;
use crate::model::workspace::QUIT_WAITS;
use crate::panel::PANELS_END_WITHIN;
use std::time::Duration;

/// What has no bound of its own takes far less than this: the last writes to
/// the disk, and threads that end once told to.
const THE_REST: Duration = Duration::from_secs(1);

/// The longest an app that is quitting keeps the saved state: each wait on
/// the way, by the bound that wait itself goes by. One added to a quit is
/// added here.
pub(super) const CLOSES_WITHIN: Duration = QUIT_WAITS
    .saturating_add(LEAVES_WITHIN)
    .saturating_add(HELPERS_STOP_WITHIN)
    .saturating_add(PANELS_END_WITHIN)
    .saturating_add(THE_REST);

/// End `app`, whose event loop ended with `result`, and start the new one if
/// that was asked for.
pub(super) fn shutdown(
    mut app: App,
    result: Result<(), winit::error::EventLoopError>,
    lock: StateLock,
) -> Result<(), String> {
    app.workspace.mic_turn_off(None);
    app.sync_mic();
    app.save_now();
    for thread in app.shooting.drain(..) {
        let _ = thread.join();
    }
    let reopen = std::mem::take(&mut app.reopen);
    let workers = std::mem::take(&mut app.panel_workers);
    // Dropping the app writes the last save, stops the socket's threads
    // and removes it, and ends the client thread (every terminal keeps running).
    let end = move || {
        drop(app);
        workers.finish();
    };
    let_go(end, lock, || {
        result.map_err(|e| format!("the window's event loop: {e}"))?;
        reopen.start_if_asked()
    })
}

/// `end` what this app has, then let go of the state, `then` go on: a new app
/// reads the state, answers at the socket and runs the extensions in this
/// one's place, so nothing of this one's may be left once it has the lock,
/// and it is started only once it can have it.
fn let_go<T>(end: impl FnOnce(), lock: StateLock, then: impl FnOnce() -> T) -> T {
    end();
    drop(lock);
    then()
}

impl App {
    pub(super) fn save_now(&mut self) {
        self.save_due = None;
        self.last_save = Some(std::time::Instant::now());
        self.workspace.layout_changed = false;
        // Written on the saver's thread: the window never waits on the disk.
        self.saver.save(self.workspace.saved());
    }

    pub(super) fn quit(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        self.quitting = true;
        self.save_now();
        event_loop.exit();
    }
}

#[cfg(test)]
mod tests;
