//! The layout's saver: its own thread, which writes only the newest of the
//! layouts waiting.

use super::Saved;
use super::store::{Saving, Store};

/// Saves layouts on a thread of its own, so the window never waits on the
/// disk; when several are waiting, only the newest is written. Dropping it
/// writes what's waiting first.
pub struct Saver {
    tx: Option<std::sync::mpsc::Sender<Saved>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Saver {
    /// Save into `store` from now on.
    pub fn start(store: Store) -> std::io::Result<Saver> {
        let (tx, rx) = std::sync::mpsc::channel::<Saved>();
        let thread = std::thread::Builder::new().name("yori-app-layout".into()).spawn(move || {
            let mut store = store;
            while let Ok(mut saved) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    saved = newer;
                }
                match store.save(saved) {
                    Ok(Saving::Written { replaced }) => {
                        for note in replaced {
                            eprintln!("yori-app: the layout: {note}");
                        }
                    }
                    Ok(Saving::LeftAlone) => {}
                    Err(e) => eprintln!("yori-app: saving the layout: {e}"),
                }
            }
        })?;
        Ok(Saver { tx: Some(tx), thread: Some(thread) })
    }

    /// Save `saved` soon.
    pub fn save(&self, saved: Saved) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(saved);
        }
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
