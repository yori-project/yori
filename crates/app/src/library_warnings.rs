//! The libraries' warnings in the app's log. The client crate says what
//! goes wrong that it handles itself (a reading it couldn't keep, say)
//! through `tracing`; without a subscriber those warnings were dropped.
//! They go where the app's own lines go, stderr, never into a terminal
//! the app shows.

use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::fmt::MakeWriter;

/// From now on, write every library's warnings and errors to stderr. Called
/// once, as the app starts.
pub fn log_library_warnings() {
    tracing::subscriber::set_global_default(subscriber(std::io::stderr))
        .expect("the app sets the libraries' log once, as it starts");
}

/// What writes the libraries' warnings and errors, one plain line each
/// (no colour codes, no time: the log's reader adds its own), to `writer`.
fn subscriber<W>(writer: W) -> impl tracing::Subscriber + Send + Sync
where
    W: for<'w> MakeWriter<'w> + Send + Sync + 'static,
{
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_max_level(LevelFilter::WARN)
        .with_ansi(false)
        .without_time()
        .finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A writer the test reads back.
    #[derive(Clone, Default)]
    struct Lines(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Lines {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_librarys_warnings_are_written_and_its_chatter_is_not() {
        let lines = Lines::default();
        let writer = lines.clone();
        tracing::subscriber::with_default(subscriber(move || writer.clone()), || {
            tracing::warn!(target: "yori_client::history", "a reading was left as it is");
            tracing::info!(target: "yori_client::history", "connected");
        });
        let written = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
        assert_eq!(written, " WARN yori_client::history: a reading was left as it is\n");
    }
}
