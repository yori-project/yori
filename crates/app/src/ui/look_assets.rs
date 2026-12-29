//! One picture in flight across the app. A timed-out job loses its
//! receiver, so even a very late answer cannot replace a newer picture.
mod decode;
mod texture;
mod webp;

type GpuProxy = Arc<std::sync::Mutex<winit::event_loop::EventLoopProxy<UserEvent>>>;
use super::{UserEvent, event_loop, gpu::Gpu};
use crate::config::layout_files::{self, ReadPicture, Stamp};
use crate::language::{Said, Theirs, messages::layouts as says};
use crate::model::layouts::Folder;
use std::collections::HashMap;
use std::sync::{Arc, Weak, mpsc};
use std::time::{Duration, Instant};
pub(super) use texture::Texture;
use texture::Upload;

const WAIT: Duration = Duration::from_secs(10);
const MAX_STUCK: u8 = 2;
const MAX_MEMORY: u64 = 256 << 20;

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub(super) struct Key {
    pub folder: Folder,
    pub path: String,
    pub revision: u64,
}

#[derive(Default)]
pub(super) struct Assets {
    pub revision: u64,
    thread: Option<mpsc::Sender<Job>>,
    active: Option<Active>,
    stuck: u8,
    cache: HashMap<((u64, u64), String), Weak<Texture>>,
    live: Vec<Weak<Texture>>,
}

struct Active {
    key: Key,
    due: Instant,
    reply: mpsc::Receiver<Answer>,
}
struct Job {
    upload: Upload,
    key: Key,
    previous: Option<Arc<Texture>>,
    reply: mpsc::Sender<Answer>,
}
pub(super) type Answer = Result<Arc<Texture>, Failure>;

#[derive(Debug, Copy, Clone, PartialEq)]
pub(super) enum Failure {
    Missing,
    Large,
    Invalid,
    Gpu,
    Slow,
    Stopped,
}

impl Assets {
    pub fn due(&self) -> Option<Instant> {
        self.active.as_ref().map(|a| a.due)
    }
    pub fn idle(&mut self) {
        if self.thread.take().is_none() {
            return;
        }
        self.cache.retain(|_, t| t.strong_count() != 0);
        self.live.retain(|t| t.strong_count() != 0);
    }

    pub fn request(&mut self, key: Key, gpu: &Gpu, proxy: &GpuProxy, now: Instant) {
        let (tx, rx) = mpsc::channel();
        self.active = Some(Active { key: key.clone(), due: now + WAIT, reply: rx });
        if self.stuck >= MAX_STUCK {
            let _ = tx.send(Err(Failure::Stopped));
            event_loop::send(proxy, UserEvent::Picture);
            return;
        }
        self.cache.retain(|_, t| t.strong_count() != 0);
        let previous = self.cache.get(&(key.folder.identity, key.path.clone())).and_then(Weak::upgrade);
        self.live.retain(|t| t.strong_count() != 0);
        let used: u64 = self.live.iter().filter_map(Weak::upgrade).map(|t| t.bytes).sum();
        let upload =
            Upload { device: gpu.device.clone(), queue: gpu.queue.clone(), available: MAX_MEMORY.saturating_sub(used) };
        let job = Job { upload, key, previous, reply: tx };
        let worker = self.thread.get_or_insert_with(|| worker(proxy.clone()));
        if worker.send(job).is_err() {
            event_loop::send(proxy, UserEvent::Picture);
            self.thread = None;
        }
    }

    pub fn received(&mut self, now: Instant) -> Option<(Key, Answer)> {
        let active = self.active.as_ref()?;
        let result = match active.reply.try_recv() {
            Ok(answer) => answer,
            Err(mpsc::TryRecvError::Disconnected) => Err(Failure::Invalid),
            Err(mpsc::TryRecvError::Empty) if now < active.due => return None,
            Err(mpsc::TryRecvError::Empty) => {
                self.thread = None;
                self.stuck += 1;
                Err(if self.stuck >= MAX_STUCK { Failure::Stopped } else { Failure::Slow })
            }
        };
        let key = self.active.take()?.key;
        if let Ok(texture) = &result {
            let path = (key.folder.identity, key.path.clone());
            let weak = Arc::downgrade(texture);
            if !self.live.iter().any(|t| t.ptr_eq(&weak)) {
                self.live.push(weak);
            }
            self.cache.insert(path, Arc::downgrade(texture));
        }
        Some((key, result))
    }
}

fn worker(proxy: GpuProxy) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    let run = move || {
        for job in rx {
            let answer = isolated(|| job.load());
            if job.reply.send(answer).is_ok() {
                event_loop::send(&proxy, UserEvent::Picture);
            }
        }
    };
    if let Err(error) = std::thread::Builder::new().name("layout pictures".into()).spawn(run) {
        tracing::warn!(%error,"could not start the picture reader");
    }
    tx
}

fn isolated<T>(read: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).unwrap_or(Err(Failure::Invalid))
}

impl Job {
    fn load(&self) -> Answer {
        let stamp = self.previous.as_ref().map(|t| &t.stamp);
        let read = layout_files::read(&self.key.folder, &self.key.path, stamp).map_err(|e| match e {
            layout_files::Failure::Missing => Failure::Missing,
            layout_files::Failure::Large => Failure::Large,
        })?;
        match read {
            ReadPicture::Unchanged => self.previous.clone().ok_or(Failure::Missing),
            ReadPicture::Bytes(stamp, bytes) => self.upload.load(stamp, &bytes).map(Arc::new),
        }
    }
}

impl Failure {
    pub fn said(self, file: &str) -> Said {
        let file = Theirs::path(crate::model::layouts::shown_word(file));
        match self {
            Self::Missing => says::picture_missing(file),
            Self::Large => says::picture_large(file),
            Self::Invalid => says::picture_invalid(file),
            Self::Gpu => says::picture_failed(file),
            Self::Slow => says::picture_slow(file),
            Self::Stopped => says::picture_stopped(),
        }
        .into()
    }
}

#[cfg(test)]
mod tests;

#[cfg(all(test, target_os = "linux"))]
mod hostile;
