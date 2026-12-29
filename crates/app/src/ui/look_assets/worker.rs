//! The reader cannot own or submit GPU resources. Each job has a private
//! reply channel, so dropping it also discards a late result.
use super::{Failure, GpuProxy, Key, Stamp, decode, mipmaps::Mipmaps};
use crate::config::layout_files::{self, ReadPicture};
use crate::ui::{UserEvent, event_loop};
use std::sync::mpsc;

pub(super) type Reply = Result<Option<Mipmaps>, Failure>;
pub(super) struct Job {
    pub key: Key,
    pub side: u32,
    pub previous: Option<Stamp>,
    pub reply: mpsc::SyncSender<Reply>,
}

pub(super) fn start(proxy: GpuProxy) -> mpsc::Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    let run = move || {
        let mut last = None;
        for job in rx {
            let answer = isolated(|| job.load(&mut last));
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

pub(super) fn isolated<T>(read: impl FnOnce() -> Result<T, Failure>) -> Result<T, Failure> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).unwrap_or(Err(Failure::Invalid))
}

// Requests are sorted by source. Keep just one scaled original, never its mipmaps.
pub(super) struct Original {
    key: Key,
    side: u32,
    stamp: Stamp,
    pixels: Result<decode::Pixels, Failure>,
}

impl Job {
    pub(super) fn load(&self, last: &mut Option<Original>) -> Reply {
        if let Some(source) = last.as_ref()
            && source.key.folder == self.key.folder
            && source.key.revision == self.key.revision
            && source.side == self.side
            && source.key.source.path == self.key.source.path
        {
            return self.variant(source);
        }
        *last = None;
        let read = layout_files::read(&self.key.folder, &self.key.source.path, self.previous.as_ref()).map_err(
            |e| match e {
                layout_files::Failure::Missing => Failure::Missing,
                layout_files::Failure::Large => Failure::Large,
            },
        )?;
        match read {
            ReadPicture::Unchanged => Ok(None),
            ReadPicture::Bytes(stamp, bytes) => {
                let pixels = isolated(|| decode::decode(&bytes, self.side));
                let source = last.insert(Original { key: self.key.clone(), side: self.side, stamp, pixels });
                self.variant(source)
            }
        }
    }

    fn variant(&self, original: &Original) -> Reply {
        if Some(&original.stamp) == self.previous.as_ref() {
            return Ok(None);
        }
        Ok(Some(Mipmaps::from_pixels(
            original.stamp.clone(),
            original.pixels.clone()?,
            self.side,
            self.key.source.blur(),
        )))
    }
}
