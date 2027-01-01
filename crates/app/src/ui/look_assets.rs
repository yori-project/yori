//! One picture in flight across the app. A timed-out job loses its
//! receiver, so even a very late answer cannot replace a newer picture.
pub(in crate::ui) mod animation;
mod decode;
pub(in crate::ui) mod font_file;
mod mipmaps;
mod soften;
mod texture;
mod webp;
mod worker;

pub(super) type GpuProxy = Arc<std::sync::Mutex<winit::event_loop::EventLoopProxy<UserEvent>>>;
use super::{UserEvent, event_loop, gpu::Gpu};
use crate::config::layout_files::Stamp;
use crate::language::{Said, Theirs, messages::layouts as says};
use crate::model::{layouts::Folder, look::Source};
use std::collections::HashMap;
use std::sync::{Arc, Weak, mpsc};
use std::time::{Duration, Instant};
use texture::Upload;
pub(super) use texture::{PER_FRAME, Texture};
use worker::Job;

const WAIT: Duration = Duration::from_secs(10);
const MAX_STUCK: u8 = 2;
type Location = (Option<(u64, u64)>, Source);

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub(super) struct Key {
    pub folder: Folder,
    pub source: Source,
    pub revision: u64,
}

#[derive(Default)]
pub(super) struct Assets {
    pub fonts: font_file::Loader,
    pub revision: u64,
    pub hidden_frame: Option<Instant>,
    side: u32,
    thread: Option<mpsc::Sender<Job>>,
    active: Option<Active>,
    stuck: u8,
    cache: HashMap<Location, Weak<Texture>>,
    live: Vec<Weak<u64>>,
    animation_upload: Weak<u64>,
    decoders: Vec<Weak<()>>,
    pub motion: super::reduced_motion::Preference,
}

struct Active {
    key: Key,
    due: Instant,
    side: u32,
    stage: Stage,
}

enum Stage {
    Reading(mpsc::Receiver<worker::Reply>),
    Pixels { batch: mipmaps::Mipmaps, upload: Option<Upload> },
}

impl Key {
    fn location(&self) -> Location {
        (self.folder.identity(), self.source.clone())
    }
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
    SlowAnimation,
}

impl Assets {
    #[cfg(any(windows, feature = "harness"))]
    pub(super) fn discard_textures(&mut self) {
        self.active = None;
        self.cache.clear();
        self.live.clear();
    }

    pub fn due(&self) -> Option<Instant> {
        self.active.as_ref().map(|a| a.due)
    }
    pub fn uploading(&self) -> bool {
        matches!(self.active.as_ref().map(|a| &a.stage), Some(Stage::Pixels { .. }))
    }

    pub fn plan<'a>(&mut self, keys: impl Iterator<Item = &'a Key>, limit: u32) -> bool {
        let unique = keys.map(|k| (k.folder.identity(), &k.source)).collect::<std::collections::HashSet<_>>();
        let side = mipmaps::side(unique.len(), limit);
        std::mem::replace(&mut self.side, side) != side
    }

    pub fn idle(&mut self) {
        self.thread = None;
        self.prune();
    }

    fn prune(&mut self) {
        self.cache.retain(|_, t| t.strong_count() != 0);
        self.live.retain(|t| t.strong_count() != 0);
    }

    fn previous(&self, key: &Key) -> Option<Arc<Texture>> {
        self.cache.get(&key.location())?.upgrade().filter(|texture| texture.side == self.side)
    }

    pub fn request(&mut self, key: Key, proxy: &GpuProxy, now: Instant) {
        let (tx, rx) = mpsc::sync_channel(1);
        self.active = Some(Active { key: key.clone(), side: self.side, due: now + WAIT, stage: Stage::Reading(rx) });
        if self.stuck >= MAX_STUCK {
            let _ = tx.send(Err(Failure::Stopped));
            event_loop::send(proxy, UserEvent::Picture);
            return;
        }
        self.prune();
        let previous = self.previous(&key).map(|t| t.stamp.clone());
        let job = Job { side: self.side, key, previous, reply: tx };
        let worker = self.thread.get_or_insert_with(|| worker::start(proxy.clone()));
        if worker.send(job).is_err() {
            event_loop::send(proxy, UserEvent::Picture);
            self.thread = None;
        }
    }

    /// Only a frame passes a GPU. Other turns can expire jobs and collect
    /// replies, but cannot spend another frame's upload allowance.
    pub fn received(
        &mut self,
        now: Instant,
        wanted: impl FnOnce(&Key) -> bool,
        gpu: Option<&Gpu>,
    ) -> Option<(Key, Answer)> {
        let mut active = self.active.take()?;
        let current = active.side == self.side && wanted(&active.key);
        let result = if now >= active.due {
            Err(self.expired(&active))
        } else if !current {
            // Keep the single worker busy until this decode returns or
            // expires. Never queue a backlog of superseded decodes.
            if let Stage::Reading(rx) = &active.stage
                && matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty))
            {
                self.active = Some(active);
            }
            return None;
        } else {
            match self.advance(&mut active, gpu) {
                Some(answer) => answer,
                None => {
                    self.active = Some(active);
                    return None;
                }
            }
        };
        current.then_some((active.key, result))
    }

    fn expired(&mut self, active: &Active) -> Failure {
        if let Stage::Reading(rx) = &active.stage
            && matches!(rx.try_recv(), Err(mpsc::TryRecvError::Empty))
        {
            self.thread = None;
            self.stuck += 1;
        }
        if self.stuck >= MAX_STUCK { Failure::Stopped } else { Failure::Slow }
    }

    fn advance(&mut self, active: &mut Active, gpu: Option<&Gpu>) -> Option<Answer> {
        if let Stage::Reading(rx) = &active.stage {
            let pixels = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => return Some(Err(Failure::Invalid)),
                Ok(Err(failure)) => return Some(Err(failure)),
                Ok(Ok(None)) => return Some(self.previous(&active.key).ok_or(Failure::Missing)),
                Ok(Ok(Some(pixels))) => pixels,
            };
            active.stage = Stage::Pixels { batch: pixels, upload: None };
        }
        let gpu = gpu?;
        match self.upload(active, gpu) {
            Ok(None) => None,
            Ok(Some(texture)) => {
                let texture = Arc::new(texture);
                self.cache.insert(active.key.location(), Arc::downgrade(&texture));
                Some(Ok(texture))
            }
            Err(e) => Some(Err(e)),
        }
    }

    fn upload(&mut self, active: &mut Active, gpu: &Gpu) -> Result<Option<Texture>, Failure> {
        let Stage::Pixels { batch, upload } = &mut active.stage else { unreachable!("only decoded batches upload") };
        let upload = match upload {
            Some(upload) => upload,
            None => upload.insert(self.begin_upload(gpu, batch)?),
        };
        upload.advance(gpu, batch)
    }

    fn begin_upload(&mut self, gpu: &Gpu, batch: &mipmaps::Mipmaps) -> Result<Upload, Failure> {
        self.prune();
        let used: u64 = self.live.iter().filter_map(Weak::upgrade).map(|bytes| *bytes).sum();
        if used + batch.bytes() > mipmaps::MAX_MEMORY {
            return Err(Failure::Gpu);
        }
        let upload = Upload::start(gpu, batch)?;
        self.live.push(Arc::downgrade(&upload.bytes));
        Ok(upload)
    }

    // Only one replacement at a time in addition to first frames and
    // the four current frames. Dropping a partial upload releases its turn.
    fn begin_animation_upload(
        &mut self,
        gpu: &Gpu,
        batch: &mipmaps::Mipmaps,
        budget: u32,
    ) -> Result<Option<Upload>, Failure> {
        if budget < batch.levels[0].width() * 4 || self.animation_upload.strong_count() != 0 {
            return Ok(None);
        }
        let upload = self.begin_upload(gpu, batch)?;
        self.animation_upload = Arc::downgrade(&upload.bytes);
        Ok(Some(upload))
    }

    fn decoder_guard(&mut self) -> Result<Option<Arc<()>>, Failure> {
        if self.stuck >= MAX_STUCK {
            return Err(Failure::Stopped);
        }
        self.decoders.retain(|worker| worker.strong_count() > 0);
        if self.decoders.len() >= animation::LIMIT + usize::from(MAX_STUCK) {
            // Cancelled readers own their bytes until their threads exit.
            return Ok(None);
        }
        let guard = Arc::new(());
        self.decoders.push(Arc::downgrade(&guard));
        Ok(Some(guard))
    }
}

impl From<crate::config::layout_files::Failure> for Failure {
    fn from(error: crate::config::layout_files::Failure) -> Self {
        use crate::config::layout_files::Failure as Read;
        match error {
            Read::Missing => Self::Missing,
            Read::Large => Self::Large,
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
            Self::SlowAnimation => says::animation_slow(file),
            Self::Stopped => says::picture_stopped(),
        }
        .into()
    }
}

#[cfg(test)]
pub(super) mod tests;

#[cfg(all(test, target_os = "linux"))]
mod hostile;

/// A single upload per distinct picture used in this light, across all nodes.
pub(super) fn requested<'a>(
    folder: &Folder,
    revision: u64,
    layers: impl Iterator<Item = &'a crate::model::look::Paint<crate::model::theme::Rgba>>,
) -> Vec<Key> {
    let paths = layers
        .filter_map(|p| match p {
            crate::model::look::Paint::Image(image) => Some(&image.source),
            _ => None,
        })
        .collect::<std::collections::BTreeSet<_>>();
    paths.into_iter().map(|path| Key { folder: folder.clone(), source: path.clone(), revision }).collect()
}
