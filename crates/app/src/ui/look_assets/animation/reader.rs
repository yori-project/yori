//! A single permit buys one presentable frame. Until it is consumed the
//! worker sleeps on the channel. Dropping the window disconnects the channel.
use super::super::{Key, Stamp, mipmaps::Mipmaps, worker};
use super::{Cadence, Failure, SlowFrames, Stream};
use crate::config::layout_files::{self, ReadPicture};
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::time::{Duration, Instant};

pub(super) struct Reader {
    permit: mpsc::SyncSender<()>,
    slot: Arc<Mutex<Slot>>,
}

pub(super) struct Next {
    pub batch: Mipmaps,
    pub delay: Duration,
}
type Reply = Result<Option<Next>, Failure>;

#[derive(Default)]
struct Slot {
    ready: Option<Reply>,
    waiting: bool,
}

pub(super) struct Request {
    pub key: Key,
    pub stamp: Stamp,
    pub side: u32,
    pub cadence: Cadence,
}

impl Reader {
    pub fn start(request: Request, wake: impl Fn() + Send + 'static, guard: Arc<()>) -> Result<Self, Failure> {
        let (permit, rx) = mpsc::sync_channel(1);
        let slot = Arc::new(Mutex::new(Slot::default()));
        let destination = Arc::downgrade(&slot);
        let run = move || {
            let _guard = guard;
            let result = worker::isolated(|| request.read(&rx, &destination, &wake));
            if let Err(failure) = result {
                publish(&destination, &wake, Err(failure));
            }
        };
        std::thread::Builder::new().name("layout animation".into()).spawn(run).map_err(|error| {
            tracing::warn!(%error,"could not start animation decoder");
            Failure::Invalid
        })?;
        Ok(Self { permit, slot })
    }

    pub fn advance(&self) -> Result<(), Failure> {
        self.permit.try_send(()).map_err(|_| Failure::Invalid)
    }

    pub fn pause(&self) {
        self.slot.lock().unwrap().waiting = false;
    }

    pub fn poll(&self, now: Instant, due: Instant) -> Option<Reply> {
        let mut slot = self.slot.lock().unwrap();
        slot.waiting = now >= due && slot.ready.is_none();
        slot.ready.take()
    }
}

fn publish(destination: &Weak<Mutex<Slot>>, wake: &impl Fn(), reply: Reply) {
    let Some(slot) = destination.upgrade() else { return };
    let mut slot = slot.lock().unwrap();
    slot.ready = Some(reply);
    if std::mem::take(&mut slot.waiting) {
        drop(slot);
        wake();
    }
}

impl Request {
    fn read(
        mut self,
        rx: &mpsc::Receiver<()>,
        destination: &Weak<Mutex<Slot>>,
        wake: &impl Fn(),
    ) -> Result<(), Failure> {
        let bytes = self.bytes()?;
        let (mut stream, mut slow) = Self::after_first_frame(&bytes)?;
        while destination.strong_count() != 0 {
            let start = Instant::now();
            let Some(frame) = stream.next_frame()? else {
                publish(destination, wake, Ok(None));
                return Ok(());
            };
            let Some(delay) = self.cadence.after(frame.delay().into()) else {
                slow.record(start.elapsed())?;
                continue;
            };
            let pixels = stream.scale(frame, self.side);
            let batch = Mipmaps::from_pixels(self.stamp.clone(), pixels, self.side, self.key.source.blur());
            slow.record(start.elapsed())?;
            publish(destination, wake, Ok(Some(Next { batch, delay })));
            if rx.recv().is_err() {
                break;
            }
        }
        Ok(())
    }

    fn after_first_frame(bytes: &[u8]) -> Result<(Stream<'_>, SlowFrames), Failure> {
        let start = Instant::now();
        let mut stream = Stream::open(bytes)?.ok_or(Failure::Invalid)?;
        // The asset reader has already put the first frame on the GPU.
        stream.next_frame()?.ok_or(Failure::Invalid)?;
        let mut slow = SlowFrames::default();
        slow.record(start.elapsed())?;
        Ok((stream, slow))
    }

    fn bytes(&self) -> Result<Vec<u8>, Failure> {
        let file = layout_files::read(&self.key.folder, &self.key.source.path, None).map_err(|_| Failure::Missing)?;
        match file {
            ReadPicture::Bytes(stamp, bytes) if stamp == self.stamp => Ok(bytes),
            _ => Err(Failure::Missing),
        }
    }
}
