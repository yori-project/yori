//! The effects that ask a machine's daemon to read or edit something and
//! tell the window its answer: a folder's listing, a viewer's file, an
//! edit to the pins or to a session's structure, git, and what's installed;
//! and an editor opened on this machine.

use super::Carrier;
use crate::bridge::answers::{as_sent, unconnected};
use crate::bridge::notice::Notice;
use crate::bridge::{GIT_WAIT, open_apart, read, run_git, write_file};
use crate::language::messages::refusals;
use crate::language::{Message, Theirs};
use crate::model::changes::GitJob;
use crate::model::files::{Asker, Refusal};
use crate::model::layout::PaneId;
use crate::model::machines::MachineId;
use crate::model::workspace::Effect;
use std::path::PathBuf;
use std::time::Duration;
use yori_client::{Arrange, Exec, PinEdit, SessionId, UsageFacts};

/// Parameters for saving an edited viewer file to its machine's daemon.
struct WriteRequest {
    machine: MachineId,
    pane: PaneId,
    path: String,
    bytes: Vec<u8>,
    unchanged: Option<yori_client::files::Stamp>,
    generation: u64,
}

/// How soon a program that can't open what it was given ends: one that ends
/// later was in use.
const GIVES_UP_WITHIN: Duration = Duration::from_secs(10);

impl Carrier {
    /// A read or an edit asked of a machine, or an editor opened.
    pub(super) fn asking_effect(&mut self, effect: Effect) {
        match effect {
            e @ (Effect::ReadFile { .. } | Effect::WriteFile { .. } | Effect::HighlightFile { .. }) => {
                self.viewer_file_effect(e)
            }
            Effect::ListFolder { machine, path, asker } => self.list_folder(machine, path, asker),
            Effect::EditPins { machine, op, edit } => self.edit_pins(machine, op, edit),
            e @ (Effect::GitCheck { .. } | Effect::GitRead { .. } | Effect::Git { .. }) => self.git_effect(e),
            Effect::Open { argv, path } => self.open(argv, path),
            Effect::Look { machine, exec } => self.look(machine, exec),
            Effect::Arrange { machine, op, session, edit } => self.arrange(machine, op, session, edit),
            Effect::UsageFacts { machine } => self.usage_facts(machine),
            _ => unreachable!("only the effects `carry_out_connected` routes to `asking_effect` reach it"),
        }
    }

    /// Whether a machine has git, a read of a folder there, or a job.
    fn git_effect(&mut self, effect: Effect) {
        match effect {
            Effect::GitCheck { machine } => self.git_check(machine),
            Effect::GitRead { machine, folder } => self.git_read(machine, folder),
            Effect::Git { pane, machine, job } => self.git(pane, machine, job),
            _ => unreachable!("only git's effects reach `git_effect`"),
        }
    }

    /// A machine's usage ID and system, each none where its daemon can't
    /// tell it (it is older than that, or no longer connected).
    fn usage_facts(&mut self, machine: MachineId) {
        let (c, notify) = (self.clients.of(&machine), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let facts = match c {
                Some(c) => c.usage_facts().await.unwrap_or_default(),
                None => UsageFacts::default(),
            };
            notify.send(Notice::UsageFacts { machine, facts }).await;
        }));
    }

    fn viewer_file_effect(&mut self, effect: Effect) {
        match effect {
            Effect::ReadFile { machine, pane, path, known } => self.read_file(machine, pane, path, known),
            Effect::WriteFile { machine, pane, path, bytes, unchanged, generation } => {
                self.write_file(WriteRequest { machine, pane, path, bytes, unchanged, generation })
            }
            Effect::HighlightFile { pane, path, lines, generation } => {
                self.highlight_file(pane, path, lines, generation)
            }
            _ => unreachable!("only viewer file effects reach `viewer_file_effect`"),
        }
    }

    /// A folder's listing, from its machine's daemon, for `asker`.
    fn list_folder(&mut self, machine: MachineId, path: String, asker: Asker) {
        let (c, notify) = (self.clients.of(&machine), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => c.list_folder(&path).await.map_err(listing_refused),
                None => Err(Refusal::Other(refusals::machine_not_connected().into())),
            };
            notify.send(Notice::Listed { machine, path, asker, result }).await;
        }));
    }

    /// A viewer's file: read there, then decoded and
    /// highlighted on a blocking thread, never the window's.
    fn read_file(&mut self, machine: MachineId, pane: PaneId, path: String, known: Option<yori_client::files::Stamp>) {
        let (c, notify) = (self.clients.of(&machine), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => read(&c, path, known).await,
                None => unconnected(),
            };
            notify.send(Notice::Read { pane, result }).await;
        }));
    }

    /// Save an edited file to its machine's daemon atomically.
    fn write_file(&mut self, req: WriteRequest) {
        let (c, notify) = (self.clients.of(&req.machine), self.notify.clone());
        let WriteRequest { pane, path, bytes, unchanged, generation, .. } = req;
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => write_file(&c, path, bytes, unchanged).await,
                None => Err(crate::model::workspace::WriteError {
                    message: refusals::machine_not_connected().into(),
                    changed_on_disk: false,
                }),
            };
            notify.send(Notice::Written { pane, generation, result }).await;
        }));
    }

    /// Re-highlight a large edited file on a blocking thread.
    pub(super) fn highlight_file(&mut self, pane: PaneId, path: PathBuf, lines: Vec<String>, generation: u64) {
        let notify = self.notify.clone();
        self.tasks.push(tokio::spawn(async move {
            let done = tokio::task::spawn_blocking(move || {
                let lang = crate::model::highlight::language_of(&path)?;
                let spans = crate::model::highlight::highlight(lang, &lines)?;
                Some((spans, lang.name()))
            })
            .await;
            if let Ok(Some((spans, language))) = done {
                notify.send(Notice::Highlighted { pane, generation, spans, language }).await;
            }
        }));
    }

    /// One edit to a machine's pins; its answer comes after
    /// the pins that show it.
    fn edit_pins(&mut self, machine: MachineId, op: u64, edit: PinEdit) {
        let (c, notify) = (self.clients.of(&machine), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = match &c {
                Some(c) => c.edit_pins(edit).await.map_err(as_sent),
                None => unconnected(),
            };
            if let (Ok(()), Some(c)) = (&result, &c) {
                notify.send(Notice::Pins { machine, pins: c.pins().now() }).await;
            }
            notify.send(Notice::PinsEdited { op, result }).await;
        }));
    }

    /// Git on the pane's machine, through an exec there: the
    /// model bounds how many run at once.
    fn git_check(&mut self, machine: MachineId) {
        let (c, notify) = (self.clients.of(&machine), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => match tokio::time::timeout(GIT_WAIT, c.has_git()).await {
                    Ok(r) => r.map_err(|e| e.to_string()),
                    Err(_) => Err("the machine didn't answer".to_string()),
                },
                None => Err("that machine isn't connected".to_string()),
            };
            notify.send(Notice::GitChecked { machine, result }).await;
        }));
    }

    /// An editor opening a pin's folder, on this machine:
    /// apart from the app (its own process group, no input or
    /// output), reaped on a thread of its own.
    pub(super) fn open(&mut self, argv: Vec<String>, path: String) {
        let notify = self.notify.clone();
        self.tasks.push(tokio::spawn(async move {
            if let Some(why) = why_not_opened(&argv, path).await {
                notify.send(Notice::NotOpened(why.into())).await;
            }
        }));
    }

    /// What's installed of the catalog's programs, through an
    /// exec there.
    fn look(&mut self, machine: MachineId, exec: Exec) {
        let (c, notify) = (self.clients.of(&machine), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => match tokio::time::timeout(GIT_WAIT, c.exec(exec)).await {
                    Ok(Ok(out)) => crate::model::catalog::parse_look(&out),
                    Ok(Err(e)) => Err(e.to_string()),
                    Err(_) => Err("the machine didn't answer".to_string()),
                },
                None => Err("that machine isn't connected".to_string()),
            };
            notify.send(Notice::Looked { machine, result }).await;
        }));
    }

    fn git_read(&mut self, machine: MachineId, folder: PathBuf) {
        let (c, notify) = (self.clients.of(&machine), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => match tokio::time::timeout(GIT_WAIT, c.git(&folder)).await {
                    Ok(r) => r.map_err(|e| e.to_string()),
                    Err(_) => Err("the machine didn't answer".to_string()),
                },
                None => Err("that machine isn't connected".to_string()),
            };
            notify.send(Notice::GitRead { machine, folder, result }).await;
        }));
    }

    /// The changes view's and the switcher's git: one
    /// read at a time per view and one change after another,
    /// which the model bounds.
    fn git(&mut self, pane: Option<PaneId>, machine: MachineId, job: GitJob) {
        let (c, notify) = (self.clients.of(&machine), self.notify.clone());
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => run_git(&c, &job).await,
                None => unconnected(),
            };
            notify.send(Notice::Git { pane, machine, job, result }).await;
        }));
    }

    /// One edit to a session's structure, on its machine's
    /// client; its answer goes to that machine's list task.
    fn arrange(&mut self, machine: MachineId, op: u64, session: SessionId, edit: Arrange) {
        let (c, notify, answers) = (self.clients.of(&machine), self.notify.clone(), self.answers.clone());
        let key = machine;
        self.tasks.push(tokio::spawn(async move {
            let result = match c {
                Some(c) => c.arrange(&session, edit).await.map_err(as_sent),
                None => unconnected(),
            };
            let tx = answers.lock().unwrap().get(&key).cloned();
            let unheard = match tx {
                Some(tx) => tx.send((op, result)).await.err().map(|e| e.0),
                None => Some((op, result)),
            };
            // No list task to say it after its list: said at once.
            if let Some((op, result)) = unheard {
                notify.send(Notice::Arranged { op, result }).await;
            }
        }));
    }
}

/// Why a daemon didn't list a folder, as the tree keeps it: its words,
/// and whether it said the folder isn't there. Only the daemon's own
/// reason says so; its words are never read for it.
fn listing_refused(e: yori_client::Error) -> Refusal {
    match e {
        yori_client::Error::NotThere(_) => Refusal::NotThere(as_sent(e)),
        e => Refusal::Other(as_sent(e)),
    }
}

/// Start `argv`, an editor opening `path`: why it didn't, once that is known.
async fn why_not_opened(argv: &[String], path: String) -> Option<Message> {
    let ended = match open_apart(argv) {
        Ok(ended) => ended,
        Err(why) => return Some(refusals::editor_not_opened(Theirs::path(path), Theirs::error(why))),
    };
    // Started through a login shell, a program that isn't there any more only
    // shows in how that ends.
    match tokio::time::timeout(GIVES_UP_WITHIN, ended).await {
        Ok(Ok(status)) if !status.success() => Some(refusals::editor_gave_up(Theirs::path(path))),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
