//! What a machine's client says with each list the model is given:
//! whether its daemon says who ends terminals, and each terminal taken off
//! (who removed it, who had ended it). Told just before the list, so the
//! model has them when a watcher's pane goes with it, and read after the
//! list was taken: the client tells a removal before its list changes, so
//! every removal a list already lacks is told before it (one still listed
//! is kept by the model for the list without it).

use super::Notify;
use super::notice::Notice;
use crate::model::machines::MachineId;
use yori_client::{Client, Feature, RemovalList};

/// The news one machine's list task tells before each list.
pub(super) struct ListingNews {
    machine: MachineId,
    removals: RemovalList,
    /// Whether its daemon checks ends, as last told.
    told_checks: Option<bool>,
    /// Whether its daemon supports microphone pass-through, as last told.
    told_mic: Option<bool>,
    /// Whether its daemon supports `"file-ops"`, as last told.
    told_file_ops: Option<bool>,
}

impl ListingNews {
    /// The news of `client`'s machine, `machine` to the model, from now on.
    pub(super) fn of(client: &Client, machine: MachineId) -> ListingNews {
        ListingNews { machine, removals: client.removals(), told_checks: None, told_mic: None, told_file_ops: None }
    }

    /// Tell `listing` (a list just taken), and before it what came with it:
    /// whether its daemon checks ends (when that changed: a new
    /// connection's welcome says), and the removals waiting now.
    pub(super) async fn tell(&mut self, client: &Client, notify: &Notify, listing: Notice) {
        let checks = client.can(Feature::CheckedEnd);
        let known = client.can(Feature::Shared) && client.can(Feature::AgentHandover);
        notify.send(Notice::SessionPrivacyKnown { machine: self.machine.clone(), known }).await;
        if self.told_checks != Some(checks) {
            self.told_checks = Some(checks);
            notify.send(Notice::ChecksEnds { machine: self.machine.clone(), checks }).await;
        }
        let mic = client.can(Feature::Mic);
        if self.told_mic != Some(mic) {
            self.told_mic = Some(mic);
            notify.send(Notice::MicSupported(self.machine.clone(), mic)).await;
        }
        let file_ops = client.can(Feature::FileOps);
        if self.told_file_ops != Some(file_ops) {
            self.told_file_ops = Some(file_ops);
            let notice = crate::model::workspace::files::FileOpNotice::Capability {
                machine: self.machine.clone(),
                supported: file_ops,
            };
            notify.send(Notice::FileOp(notice)).await;
        }
        while let Some(removal) = self.removals.try_next() {
            notify.send(Notice::Removed { machine: self.machine.clone(), removal }).await;
        }
        notify.send(listing).await;
    }
}

#[cfg(test)]
mod tests;
