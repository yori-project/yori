//! Bridge execution for `FileOpEffect`: creates files/folders, renames,
//! deletes, uploads dropped OS files/folders, and probes terminal file paths.

mod probe;
mod upload;

use super::answers::as_sent;
use super::notice::Notice;
use crate::language::Theirs;
use crate::language::messages::files;
use crate::model::workspace::files::{FileOpEffect, FileOpError, FileOpNotice};
use std::sync::Arc;
use yori_client::{Client, Error};

/// Run `effect` on `client` and report back via a [`Notice::FileOp`].
pub(super) async fn run(client: Arc<Client>, effect: FileOpEffect) -> Notice {
    let notice = match effect {
        FileOpEffect::CreateFile { op, machine, path, parent } => {
            let made = client.create_file(&path).await;
            let result = made.map(|w| w.path.display().to_string()).map_err(map_error);
            FileOpNotice::CreatedFile { op, machine, parent, result }
        }
        FileOpEffect::CreateFolder { op, machine, path, parent, pin } => {
            let result = client.create_folder(&path, false).await.map(drop).map_err(map_error);
            FileOpNotice::CreatedFolder { op, machine, path, parent, pin, result }
        }
        FileOpEffect::RenamePath(asked) => {
            let renamed = client.rename_path(&asked.from, &asked.to).await;
            let result = renamed.map(|p| p.display().to_string()).map_err(map_error);
            FileOpNotice::RenamedPath { asked, result }
        }
        FileOpEffect::DeletePath(asked) => {
            let result = client.delete_path(&asked.path, asked.is_folder).await.map_err(map_error);
            FileOpNotice::DeletedPath { asked, result }
        }
        FileOpEffect::UploadDrop { machine, dest_folder, sources } => {
            let outcome = upload::upload(&client, &dest_folder, sources).await;
            FileOpNotice::UploadedDrop { machine, dest_folder, outcome }
        }
        FileOpEffect::ProbeTerminalFile { machine, host_pane, candidates, display, at } => {
            let result = probe::first_file(&*client, candidates, display).await;
            FileOpNotice::ProbedTerminalFile { machine, host_pane, at, result }
        }
    };
    Notice::FileOp(notice)
}

fn map_error(err: Error) -> FileOpError {
    match err {
        Error::AlreadyExists(path) => {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            FileOpError { already_exists: true, message: files::already_exists(Theirs::name(name)).into() }
        }
        other => FileOpError { already_exists: false, message: as_sent(other) },
    }
}
