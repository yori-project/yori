//! The effects while this machine's daemon isn't connected: a refresh
//! connects again, and every dialog, edit, listing and read is told it
//! couldn't be done, never kept for later.

use super::Carrier;
use crate::bridge::connect;
use crate::bridge::notice::Notice;
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::files::Refusal;
use crate::model::workspace::Effect;
use yori_client::UsageFacts;

impl Carrier {
    /// `effect` with no client of this machine's daemon.
    pub(super) fn not_connected(&mut self, effect: Effect) {
        if matches!(effect, Effect::Refresh) && !self.connecting {
            self.connecting = true;
            self.tasks.push(tokio::spawn(connect(self.options.clone(), self.remote_only, self.connected_tx.clone())));
        }
        if let Effect::Connect(effect) = effect {
            self.pairings.run(effect, None, &self.options, &self.notify, &mut self.tasks);
            return;
        }
        // The Share dialog is told it isn't connected.
        if let Effect::Share(effect) = effect {
            self.invitations.run(effect, |_| None, &self.notify, &mut self.tasks);
            return;
        }
        // A history tab is told it can't read.
        if let Effect::History(effect) = effect {
            self.hearing.run(effect, |_| None, &self.notify, &mut self.tasks);
            return;
        }
        // Nor can a chat open, or anything be asked of one.
        if let Effect::Chat(effect) = effect {
            self.chatting.not_connected(effect, &self.notify, &mut self.tasks);
            return;
        }
        // A viewer's text is worked on here, and asks nothing of the daemon.
        if let Effect::ViewerWork(work) = effect {
            self.viewer_work(work);
            return;
        }
        // An editor opens on this machine, and asks nothing of the daemon.
        if let Effect::Open { argv, path } = effect {
            self.open(argv, path);
            return;
        }
        self.refuse_unconnected(effect);
    }

    /// Git, an edit, a listing or a read with no daemon: the window is told
    /// so.
    fn refuse_unconnected(&mut self, effect: Effect) {
        // Nor is git: it is said not to have run.
        if let Effect::Git { pane, machine, job } = effect {
            let notify = self.notify.clone();
            let result = Err(refusals::not_connected().into());
            self.tasks.push(tokio::spawn(async move { notify.send(Notice::Git { pane, machine, job, result }).await }));
            return;
        }
        // An edit is never kept for later, and
        // every listing and read is answered.
        let why = refusals::not_connected().into();
        let told = refusal(effect, why);
        if let Some(notice) = told {
            let notify = self.notify.clone();
            self.tasks.push(tokio::spawn(async move { notify.send(notice).await }));
        }
    }
}

/// What the window is told of `effect` refused for `why`: an edit, a
/// listing, a read, a machine's setting, its worktrees or its forwards
/// answered, or nothing for any other.
fn refusal(effect: Effect, why: Said) -> Option<Notice> {
    match effect {
        Effect::ForkConversation(fork) => Some(Notice::ForkRefused { pane: fork.pane, why }),
        Effect::Arrange { op, .. } => Some(Notice::Arranged { op, result: Err(why) }),
        Effect::EndChecked { ending, .. } => {
            Some(Notice::EndChecked { ending, outcome: crate::model::workspace::EndOutcome::NotAnswered(why) })
        }
        Effect::MovePrivate { op, .. } => Some(Notice::MovedPrivate { op, result: Err(why) }),
        Effect::EditPins { op, .. } => Some(Notice::PinsEdited { op, result: Err(why) }),
        Effect::ListFolder { machine, path, asker } => {
            Some(Notice::Listed { machine, path, asker, result: Err(Refusal::Other(why)) })
        }
        Effect::FileOp(asked) => Some(unconnected_file_op(asked, why)),
        Effect::ReadFile { pane, .. } => Some(Notice::Read { pane, result: Err(why) }),
        Effect::WriteFile { pane, generation, .. } => Some(Notice::Written {
            pane,
            generation,
            result: Err(crate::model::workspace::WriteError { message: why, changed_on_disk: false }),
        }),
        other => machine_refusal(other, why),
    }
}

/// Refusals for per-machine settings, worktrees and forwards.
fn machine_refusal(effect: Effect, why: Said) -> Option<Notice> {
    match effect {
        Effect::SetSsh { machine, ssh } => Some(Notice::SshSet { machine, ssh, result: Err(why) }),
        Effect::SetRelay { machine, on } => Some(Notice::RelaySet { machine, on, result: Err(why) }),
        Effect::SetHomeRelay { machine, relay } => Some(Notice::HomeRelaySet { machine, relay, result: Err(why) }),
        Effect::NameMachine { machine, name } => Some(Notice::Named { machine, name, result: Err(why) }),
        Effect::Forget { machine, .. } => Some(Notice::NotForgotten { machine, why }),
        Effect::UsageFacts { machine } => Some(Notice::UsageFacts { machine, facts: UsageFacts::default() }),
        Effect::Worktrees(asked) => Some(Notice::Worktrees(asked.unanswered(why))),
        Effect::Forwards(asked) => Some(Notice::Forwards(asked.unanswered(why))),
        Effect::Setup(asked) => Some(Notice::Setup(asked.unanswered(why))),
        _ => None,
    }
}

/// `effect` refused, as its machine isn't connected.
pub(super) fn unconnected_file_op(effect: crate::model::workspace::files::FileOpEffect, why: Said) -> Notice {
    use crate::model::workspace::files::{DropOutcome, FileOpEffect, FileOpError, FileOpNotice};
    let err = FileOpError { already_exists: false, message: why.clone() };
    Notice::FileOp(match effect {
        FileOpEffect::CreateFile { op, machine, parent, .. } => {
            FileOpNotice::CreatedFile { op, machine, parent, result: Err(err) }
        }
        FileOpEffect::CreateFolder { op, machine, path, parent, pin } => {
            FileOpNotice::CreatedFolder { op, machine, path, parent, pin, result: Err(err) }
        }
        FileOpEffect::RenamePath(asked) => FileOpNotice::RenamedPath { asked, result: Err(err) },
        FileOpEffect::DeletePath(asked) => FileOpNotice::DeletedPath { asked, result: Err(err) },
        FileOpEffect::UploadDrop { machine, dest_folder, .. } => {
            FileOpNotice::UploadedDrop { machine, dest_folder, outcome: DropOutcome::stopped(why) }
        }
        FileOpEffect::ProbeTerminalFile { machine, host_pane, at, .. } => {
            FileOpNotice::ProbedTerminalFile { machine, host_pane, at, result: Err(why) }
        }
    })
}

#[cfg(test)]
mod tests;
