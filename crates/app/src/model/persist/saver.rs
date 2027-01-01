//! The state's saver: its own thread, which writes only the newest of the
//! states waiting.

use super::Saved;
use super::store::{Saving, Store};
use crate::language::{Languages, Said};

/// Saves the state on a thread of its own, so the window never waits on the
/// disk; when several are waiting, only the newest is written. Dropping it
/// writes what's waiting first: once it is dropped, the last save is on the
/// disk.
pub struct Saver {
    tx: Option<std::sync::mpsc::Sender<Saved>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Saver {
    /// Save into `store` from now on. `tell` hears what is wrong with
    /// saving each time that changes, `None` once nothing is.
    pub fn start(store: Store, tell: impl Fn(Option<Said>) + Send + 'static) -> std::io::Result<Saver> {
        let (tx, rx) = std::sync::mpsc::channel::<Saved>();
        let thread = std::thread::Builder::new().name("yori-app-layout".into()).spawn(move || {
            let mut store = store;
            let mut told = None;
            while let Ok(mut saved) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    saved = newer;
                }
                let problem = save(&mut store, saved);
                if problem != told {
                    if let Some(why) = &problem {
                        eprintln!("yori-app: {}", Languages::english(why));
                    }
                    told.clone_from(&problem);
                    tell(problem);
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

/// Save `saved` into `store`: what is wrong with that, if anything is.
fn save(store: &mut Store, saved: Saved) -> Option<Said> {
    match store.save(saved) {
        Ok(Saving::Written { replaced, copy_behind }) => {
            for note in replaced {
                eprintln!("yori-app: the layout: {note}");
            }
            copy_behind
        }
        Ok(Saving::LeftAlone) => None,
        Err(why) => Some(why),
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

#[cfg(test)]
mod tests;
