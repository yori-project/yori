//! Single worker and a coalesced, ordered draft queue per live instance.
use super::{
    Delivery, Stage,
    package::Package,
    protocol::{Field, Request, View},
};
use crate::language::messages::extensions as says;
use std::{
    sync::{
        Arc, Mutex,
        mpsc::{self, SyncSender},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Start {
    Open,
    Remove,
}

pub(super) enum Work {
    SaveDraft,
    RevokeStorage,
    Submit(Request),
    Remove,
}
#[derive(Default)]
pub(super) enum Draft {
    #[default]
    Empty,
    Queued(Vec<Field>),
    Closed,
}
/// How a worker's panel ended.
pub(super) enum Served {
    /// Its window let go of it.
    Closed,
    /// It was removed.
    Removed,
}
pub(super) type Latest = Arc<Mutex<Draft>>;

/// Disconnected once a worker has ended and let go of its panel's files.
pub(super) type Ended = Mutex<mpsc::Receiver<()>>;
/// One exchange in flight, a save and the panel's end.
pub(crate) const CLOSING: Duration = Duration::from_secs(6);

pub(crate) struct Session {
    pub(super) instance: Arc<()>,
    pub(super) sender: Option<SyncSender<Work>>,
    pub(super) worker: Option<std::thread::JoinHandle<()>>,
    pub(super) latest: Latest,
}

impl Session {
    /// `last` is this window's previous worker, which may still be closing.
    /// The new one takes its place and first waits for it.
    pub(super) fn start(
        package: Arc<Package>,
        start: Start,
        last: &mut Option<Ended>,
        deliver: impl Fn(Delivery) -> bool + Send + 'static,
    ) -> Stage {
        let (sender, requests) = mpsc::sync_channel(3);
        let (running, ended) = mpsc::channel();
        let before = last.replace(Mutex::new(ended));
        let instance = Arc::new(());
        let latest = Latest::default();
        let mut session =
            Self { sender: Some(sender), instance: instance.clone(), latest: latest.clone(), worker: None };
        let worker = std::thread::Builder::new().name("panel".into()).spawn(move || {
            let _running: mpsc::Sender<()> = running;
            if let Some(Ok(before)) = before.map(Mutex::into_inner) {
                // If it takes longer, its lock refuses what cannot be shared.
                let _ = before.recv_timeout(CLOSING);
            }
            let reply = |result| deliver(Delivery { instance: instance.clone(), result });
            let result = match start {
                Start::Open => super::serve(&package, requests, latest, |view| reply(Ok(super::Response::View(view)))),
                Start::Remove => remove_cache(&package).map(|()| Served::Removed),
            };
            match result {
                Ok(Served::Closed) => {}
                Ok(Served::Removed) => {
                    reply(Ok(super::Response::Removed));
                }
                Err(why) => {
                    reply(Err(why));
                }
            }
        });
        let Ok(worker) = worker else { return Stage::Stopped(says::not_started()) };
        session.worker = Some(worker);
        Stage::Pending(session)
    }

    pub(super) fn edited(&self, view: &View) -> bool {
        let Ok(mut latest) = self.latest.lock() else { return false };
        match *latest {
            Draft::Closed => return false,
            Draft::Empty if !self.enqueue(Work::SaveDraft) => return false,
            _ => {}
        }
        *latest = Draft::Queued(view.fields());
        true
    }

    pub(super) fn send(&self, work: Work) -> bool {
        let Ok(latest) = self.latest.lock() else { return false };
        !matches!(*latest, Draft::Closed) && self.enqueue(work)
    }

    fn enqueue(&self, work: Work) -> bool {
        self.sender.as_ref().is_some_and(|sender| sender.try_send(work).is_ok())
    }

    pub(super) fn submit(self, work: Work) -> Stage {
        if self.send(work) { Stage::Pending(self) } else { Stage::Stopped(says::stopped()) }
    }
}

/// The app retains draining workers independently of individual windows.
/// Dropping a session only closes its sender, never blocks input.
#[derive(Default)]
pub(crate) struct Workers(Vec<std::thread::JoinHandle<()>>);

impl Workers {
    pub fn track(&mut self, stage: &mut Stage) {
        let (Stage::Ready(session, _) | Stage::Pending(session)) = stage else { return };
        if let Some(worker) = session.worker.take() {
            self.reap();
            self.0.push(worker);
        }
    }

    fn reap(&mut self) {
        for worker in self.0.extract_if(.., |worker| worker.is_finished()) {
            if worker.join().is_err() {
                eprintln!("yori-app: panel worker failed during shutdown");
            }
        }
    }

    pub fn finish(mut self) {
        let deadline = Instant::now() + CLOSING;
        while !self.0.is_empty() {
            self.reap();
            if self.0.is_empty() {
                break;
            }
            if Instant::now() >= deadline {
                eprintln!("yori-app: panel shutdown timed out, last changes may not be saved");
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64")))]
use super::runtime::remove_cache;

#[cfg(not(any(all(target_os = "linux", target_arch = "x86_64"), all(target_os = "macos", target_arch = "aarch64"))))]
fn remove_cache(_: &Package) -> Result<(), super::Message> {
    Err(says::not_here())
}
