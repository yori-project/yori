//! "They join from" in the Share dialog: the place
//! chosen, a code made for the other place taken away (it works only
//! from where it was made), and the machine's home relay read for the
//! line under the choice.

use super::super::super::machines::MachineId;
use super::super::super::share::{ShareEffect, join_from};
use super::super::{Effect, Workspace};
use crate::language::messages::sharing;
use crate::language::{Said, Theirs};
use crate::model::no_relay::no_relay;
use yori_client::{JoinFrom, NoRelay};

impl Workspace {
    /// "They join from" chosen: a code shown is taken away, and "Make key
    /// code" offered again. Choosing anywhere reads the machine's home
    /// relay, so the line under the choice names it as its daemon told.
    pub fn share_choose_from(&mut self, from: JoinFrom) {
        let Some(share) = self.win_mut().share.as_mut().filter(|s| s.making.is_none() && s.from != from) else {
            return;
        };
        share.from = from;
        let machine = share.machine.clone();
        self.share_take_code_away();
        if from == JoinFrom::Anywhere {
            self.effects.push(Effect::Share(ShareEffect::ReadRelay { machine }));
        }
    }

    /// The line under "They join from", while the dialog is open. The
    /// relay is the one the code shown waits at, where it is a code for
    /// anywhere, else the machine's home relay as last told.
    pub fn share_where_line(&self) -> Option<Said> {
        let share = self.win().share.as_ref()?;
        if let Some(why) = self.share_no_relay() {
            return Some(why);
        }
        let relay = self.share_anywhere().and_then(|address| join_from::relay_of(&address));
        let relay = relay.or_else(|| share.relay.clone().and_then(Result::ok));
        Some(join_from::where_line(share.from, &share.machine_name, relay.as_deref()).into())
    }

    /// Why no code for anywhere can be made, while anywhere is chosen and
    /// the machine told it has no relay.
    pub fn share_no_relay(&self) -> Option<Said> {
        let share = self.win().share.as_ref().filter(|s| s.from == JoinFrom::Anywhere)?;
        let why = share.relay.clone()?.err()?;
        Some(sharing::no_code_anywhere(no_relay(Theirs::name(&share.machine_name), why)).into())
    }

    /// The `y1:` address of the code shown, where it is a code for
    /// anywhere, as its machine gave it.
    pub fn share_anywhere(&self) -> Option<String> {
        self.share_code()?.invite.anywhere.clone()
    }

    /// `machine`'s home relay, as its client was told it.
    pub(super) fn on_share_relay(&mut self, machine: &MachineId, address: Option<Result<String, NoRelay>>) {
        let Some(share) = self.win_mut().share.as_mut().filter(|s| &s.machine == machine) else { return };
        share.relay = match address {
            Some(Ok(address)) => join_from::relay_of(&address).map(Ok),
            Some(Err(why)) => Some(Err(why)),
            None => None,
        };
    }
}
