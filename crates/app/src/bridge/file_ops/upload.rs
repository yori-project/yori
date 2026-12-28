//! Files and folders dropped from the OS onto a folder of the sidebar, copied
//! there. One drop is one upload, whatever was dropped: its bounds are over
//! all of it, an item whose name is taken is left out and the rest goes on,
//! and what became of it is said once. Symlinks are never followed.

mod local;

use crate::bridge::answers::as_sent;
use crate::language::messages::files;
use crate::language::{Said, Theirs};
use crate::model::workspace::files::DropOutcome;
use crate::model::workspace::files::entry_path::join_tree_path;
use crate::model::workspace::files::ops::{MAX_DROP_BYTES, MAX_DROP_ENTRIES};
use bytes::Bytes;
use local::{Item, Kind, Plan, plan, read_no_link};
use std::path::PathBuf;
use yori_client::{Client, Error};

/// Where the items go: a machine's daemon.
trait Destination {
    async fn add_folder(&self, path: String) -> Result<(), Error>;
    async fn add_file(&self, path: String, bytes: Bytes) -> Result<(), Error>;
}

impl Destination for Client {
    async fn add_folder(&self, path: String) -> Result<(), Error> {
        self.create_folder(path, false).await.map(drop)
    }

    async fn add_file(&self, path: String, bytes: Bytes) -> Result<(), Error> {
        self.write_file_create_new(path, bytes).await.map(drop)
    }
}

/// Copy `sources` into `folder` on `client`'s machine.
pub(super) async fn upload(client: &Client, folder: &str, sources: Vec<PathBuf>) -> DropOutcome {
    let planned = tokio::task::spawn_blocking(move || plan(&sources, MAX_DROP_ENTRIES, MAX_DROP_BYTES)).await;
    match planned {
        Ok(Ok(plan)) => send(client, folder, plan, MAX_DROP_BYTES).await,
        Ok(Err(why)) => DropOutcome::stopped(why),
        Err(e) => DropOutcome::stopped(as_sent(e)),
    }
}

/// Send each item of `plan`, reading at most `most` bytes in all: a file may
/// have grown since it was planned.
async fn send(to: &impl Destination, folder: &str, plan: Plan, most: u64) -> DropOutcome {
    let mut outcome = DropOutcome { links: plan.links, failed: plan.unread, ..DropOutcome::default() };
    let mut left = most;
    // Folders not added: what is in them has nowhere to go.
    let mut left_out: Vec<String> = Vec::new();
    for item in plan.items {
        if left_out.iter().any(|folder| item.path.starts_with(folder.as_str())) {
            continue;
        }
        let (path, kind) = (item.path.clone(), item.kind);
        match send_one(to, folder, item, &mut left).await {
            Ok(()) => outcome.added += 1,
            Err(NotSent::Stop(why)) => {
                outcome.stopped = Some(why);
                break;
            }
            Err(not_sent) => {
                if kind == Kind::Folder {
                    left_out.push(format!("{path}/"));
                }
                if let NotSent::Item(why) = not_sent {
                    outcome.failed.push((path, why));
                } else {
                    outcome.taken.push(path);
                }
            }
        }
    }
    outcome
}

/// Why an item wasn't added.
enum NotSent {
    /// Something there has its name.
    Taken,
    /// It can't be: the others may.
    Item(Said),
    /// Nor can any other.
    Stop(Said),
}

/// Add `item` to `folder`, taking what it holds from the bytes `left`.
async fn send_one(to: &impl Destination, folder: &str, item: Item, left: &mut u64) -> Result<(), NotSent> {
    let there = join_tree_path(folder, &item.path);
    let sent = match item.kind {
        Kind::Folder => to.add_folder(there).await,
        Kind::File => {
            let most = *left;
            let read = tokio::task::spawn_blocking(move || read_no_link(&item.local, most)).await;
            let bytes = read.map_err(as_sent).flatten().map_err(NotSent::Item)?;
            let bytes = bytes.ok_or_else(|| NotSent::Stop(too_many_bytes()))?;
            *left -= bytes.len() as u64;
            to.add_file(there, bytes.into()).await
        }
    };
    sent.map_err(|why| match why {
        Error::AlreadyExists(_) => NotSent::Taken,
        why @ (Error::Refused(_) | Error::NotThere(_)) => NotSent::Item(as_sent(why)),
        why => NotSent::Stop(as_sent(why)),
    })
}

fn too_many_bytes() -> Said {
    files::drop_too_big(Theirs::number(MAX_DROP_BYTES >> 20)).into()
}

fn too_many_items() -> Said {
    files::drop_too_many(Theirs::number(MAX_DROP_ENTRIES)).into()
}

#[cfg(test)]
mod tests;
