//! Which of the places a path printed in a terminal may lead to is a file.

use crate::bridge::answers::as_sent;
use crate::language::messages::files;
use crate::language::{Said, Theirs};
use std::num::NonZeroU64;
use std::path::PathBuf;
use yori_client::{Client, Error};

/// Where the files may be: a machine's daemon.
pub(super) trait Machine {
    /// The file at `path`, as the machine has its path.
    async fn file_at(&self, path: &str) -> Result<PathBuf, Error>;
}

impl Machine for Client {
    /// Reads as little of the file as its daemon can: an older one reads it
    /// whole.
    async fn file_at(&self, path: &str) -> Result<PathBuf, Error> {
        let read = match self.read_file_up_to(path, NonZeroU64::MIN).await {
            Err(Error::Unsupported(_)) => self.read_file(path).await,
            read => read,
        };
        read.map(|file| file.path)
    }
}

/// The first of `candidates` that is a file on `machine`. One that can't be
/// read may still be found by the next; `display` is the path as printed.
pub(super) async fn first_file(
    machine: &impl Machine,
    candidates: Vec<String>,
    display: String,
) -> Result<String, Said> {
    let mut refused: Option<Said> = None;
    for candidate in candidates {
        match machine.file_at(&candidate).await {
            Ok(path) => return Ok(path.display().to_string()),
            Err(Error::NotThere(_)) => {}
            Err(why) => refused = refused.or_else(|| Some(as_sent(why))),
        }
    }
    Err(refused.unwrap_or_else(|| files::no_file_at(Theirs::path(display)).into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A machine whose one file is `/repo/src/main.rs`, and that refuses to
    /// read anything in `/private`.
    struct OneFile;

    impl Machine for OneFile {
        async fn file_at(&self, path: &str) -> Result<PathBuf, Error> {
            match path {
                "/repo/src/main.rs" => Ok(path.into()),
                _ if path.starts_with("/private") => Err(Error::Refused("permission denied".into())),
                _ => Err(Error::NotThere("nothing there".into())),
            }
        }
    }

    async fn found(candidates: &[&str]) -> Result<String, String> {
        let candidates = candidates.iter().map(|c| c.to_string()).collect();
        first_file(&OneFile, candidates, "src/main.rs".into()).await.map_err(|why| why.in_english())
    }

    #[tokio::test]
    async fn the_sessions_folder_is_tried_where_the_terminals_has_no_such_file() {
        let file = Ok("/repo/src/main.rs".to_string());
        assert_eq!(found(&["/repo/sub/src/main.rs", "/repo/src/main.rs"]).await, file);
        assert_eq!(found(&["/private/src/main.rs", "/repo/src/main.rs"]).await, file, "nor one it can't read");
    }

    #[tokio::test]
    async fn a_file_that_is_nowhere_is_said_as_printed_and_a_refusal_as_sent() {
        assert_eq!(found(&["/a/src/main.rs", "/b/src/main.rs"]).await, Err("no file at src/main.rs".into()));
        assert_eq!(found(&["/private/src/main.rs", "/b/src/main.rs"]).await, Err("permission denied".into()));
    }
}
