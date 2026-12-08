//! Installed font files read into memory on a thread of their own, one at
//! a time, waking the window as each is read. Its own module as the one
//! place a font file is read while the app draws.

use std::path::PathBuf;
use std::sync::Arc;

/// Installed font files read into memory on a thread of their own, one
/// at a time, waking the window as each is read.
pub(super) struct Reader {
    pub(super) requests: std::sync::mpsc::Sender<PathBuf>,
    pub(super) results: std::sync::mpsc::Receiver<(PathBuf, Option<Vec<u8>>)>,
    /// How many files it was asked for, and how many it has read and
    /// woken the window for: idle when they are equal (tests wait for that).
    #[cfg(test)]
    pub(super) asked: usize,
    #[cfg(test)]
    pub(super) served: Arc<std::sync::atomic::AtomicUsize>,
}

impl Reader {
    /// Start the thread; it ends when the reader is dropped.
    pub(super) fn start(wake: Option<Arc<dyn Fn() + Send + Sync>>) -> Option<Reader> {
        let (requests, asked) = std::sync::mpsc::channel::<PathBuf>();
        let (read, results) = std::sync::mpsc::channel();
        #[cfg(test)]
        let served = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        #[cfg(test)]
        let serving = served.clone();
        std::thread::Builder::new()
            .name("yori-app-font-files".into())
            .spawn(move || {
                for path in asked {
                    let data = std::fs::read(&path).ok();
                    if read.send((path, data)).is_err() {
                        break;
                    }
                    if let Some(wake) = &wake {
                        wake();
                    }
                    #[cfg(test)]
                    serving.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            })
            .ok()?;
        Some(Reader {
            requests,
            results,
            #[cfg(test)]
            asked: 0,
            #[cfg(test)]
            served,
        })
    }
}
