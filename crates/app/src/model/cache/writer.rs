//! The cache's writer: its own thread, which does only the newest of the
//! jobs waiting for one machine.

use super::super::machines::MachineId;
use super::Cached;
use super::disk::{forget, write};
use std::path::PathBuf;

/// What the cache's thread does next.
enum Job {
    Write(Cached),
    Forget(MachineId),
}

impl Job {
    fn machine(&self) -> &str {
        match self {
            Job::Write(c) => &c.machine,
            Job::Forget(m) => m.as_str(),
        }
    }
}

/// Writes the cache on a thread of its own; of several waiting for one
/// machine, only the newest is done (a write, or forgetting it). Dropping
/// it does what waits.
pub struct Writer {
    tx: Option<std::sync::mpsc::Sender<Job>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Writer {
    /// Write into `dir` from now on.
    pub fn start(dir: PathBuf) -> std::io::Result<Writer> {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let thread = std::thread::Builder::new().name("yori-app-cache".into()).spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut waiting = vec![first];
                while let Ok(more) = rx.try_recv() {
                    waiting.retain(|c| c.machine() != more.machine());
                    waiting.push(more);
                }
                for job in waiting {
                    match job {
                        Job::Write(cached) => {
                            if let Err(e) = write(&dir, &cached) {
                                eprintln!("yori-app: keeping {}'s sessions for the next launch: {e}", cached.name);
                            }
                        }
                        Job::Forget(machine) => {
                            if let Err(e) = forget(&dir, &machine) {
                                eprintln!("yori-app: forgetting {}'s sessions: {e}", machine.as_str());
                            }
                        }
                    }
                }
            }
        })?;
        Ok(Writer { tx: Some(tx), thread: Some(thread) })
    }

    /// Write `cached` soon.
    pub fn write(&self, cached: Cached) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Job::Write(cached));
        }
    }

    /// Remove `machine`'s file soon.
    pub fn forget(&self, machine: MachineId) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(Job::Forget(machine));
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
