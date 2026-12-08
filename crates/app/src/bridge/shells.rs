//! Bridge helper for read-only helper shell screen snapshots.

use super::Notify;
use super::notice::Notice;
use crate::model::machines::MachineId;
use std::sync::Arc;
use yori_client::{Client, TerminalId};

/// Reads `terminal`'s screen and scrollback on `client` without attaching, and
/// delivers the result back to the UI as [`Notice::ShellRead`].
pub(super) async fn read(
    client: Option<Arc<Client>>,
    machine: MachineId,
    terminal: TerminalId,
    history: u32,
    notify: Notify,
) {
    let result = match client {
        Some(c) => match c.read(terminal.as_str(), history).await {
            Ok(Ok(screen)) => Ok(screen),
            Ok(Err(refusal)) => Err(refusal.words(terminal.as_str())),
            Err(err) => Err(err.to_string()),
        },
        None => Err("that machine isn't connected".to_string()),
    };
    notify.send(Notice::ShellRead { machine, terminal, result }).await;
}
