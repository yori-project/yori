//! "Update all": this
//! machine to the latest release first (`yori` and, where it is installed,
//! the app), then, once that has ended well, every machine this home owns
//! that can be updated, to the release this machine runs now. A machine
//! that can't be updated, or whose update fails, never stops the others;
//! this machine's own update failing leaves them all as they are.
//! Only a server reached now is tried: an offline one's update over SSH
//! would wait on a host that may be off, and the run, over only once
//! every machine has been tried, would never offer to reopen.
//!
//! Settings → General's **Update all**, `machine.update-all` and the
//! sidebar's update pill (`update_pill.rs`) all start the same run, kept
//! here until the next one: the App section says how it went, with why
//! for each machine that wasn't updated, and the pill reads its progress.
//! Once it is over with this machine updated, the app reopens by itself
//! on the new build.

use super::Workspace;
use super::machine_settings::{CardLine, Update};
use crate::language::Languages;
use crate::language::Said;
use crate::model::machines::{MachineId, MachineView};

/// How one machine's update goes in a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tried {
    /// A server, until this machine's own update has ended well.
    Waiting,
    /// Its update is under way.
    Updating,
    /// Its update ended well.
    Updated,
    /// It wasn't updated, and why.
    NotUpdated(String),
}

impl Tried {
    /// How an update that ended went.
    fn of<T>(ended: &Result<T, String>) -> Tried {
        match ended {
            Ok(_) => Tried::Updated,
            Err(why) => Tried::NotUpdated(why.clone()),
        }
    }

    fn ended(&self) -> bool {
        matches!(self, Tried::Updated | Tried::NotUpdated(_))
    }
}

/// One run of "Update all".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRun {
    /// This machine's own update.
    pub this: Tried,
    /// Each other machine this home owns that could be updated when the
    /// run began, in the sidebar's order.
    pub servers: Vec<(MachineId, Tried)>,
    /// Those that couldn't be updated from here at all, each with why.
    pub left_out: Vec<(MachineId, String)>,
    /// It has just ended with this machine updated: the window reopens
    /// the app, once ([`Workspace::take_reopen_due`]).
    reopen_due: bool,
}

impl UpdateRun {
    /// Every machine has been tried, or this machine's own update failed
    /// (the others are then left as they are).
    pub fn over(&self) -> bool {
        match self.this {
            Tried::NotUpdated(_) => true,
            Tried::Updated => self.servers.iter().all(|(_, tried)| tried.ended()),
            Tried::Waiting | Tried::Updating => false,
        }
    }

    /// How many machines it updates, this one included.
    pub fn machines(&self) -> usize {
        1 + self.servers.len()
    }

    /// Which of them it is on now, counted from 1: this machine, then one
    /// more for each server whose update has ended.
    pub fn position(&self) -> usize {
        if !self.this.ended() {
            return 1;
        }
        let ended = self.servers.iter().filter(|(_, tried)| tried.ended()).count();
        (2 + ended).min(self.machines())
    }

    /// Each machine that wasn't updated, with why, once this machine's
    /// own update has ended well.
    pub fn not_updated(&self) -> Vec<(&MachineId, &str)> {
        let failed = self.servers.iter().filter_map(|(id, tried)| match tried {
            Tried::NotUpdated(why) => Some((id, why.as_str())),
            _ => None,
        });
        self.left_out.iter().map(|(id, why)| (id, why.as_str())).chain(failed).collect()
    }
}

impl Workspace {
    /// Start "Update all". Refused while a run isn't over, or while this
    /// machine is being updated from its card.
    pub fn update_all(&mut self) -> Result<(), Said> {
        if self.machines.remote_only {
            let why =
                "this device runs in remote-only mode: update each Linux server from Settings → Machines".to_string();
            self.machine_settings.all_said = CardLine::refused(why.clone());
            return Err(why.into());
        }
        let local = self.machines.local_id().clone();
        let running = self.machine_settings.run.as_ref().is_some_and(|run| !run.over());
        if running || self.updating(&local) {
            let why = if self.updating(&local) {
                "this machine is being updated already".to_string()
            } else {
                "the last Update all is still updating its servers".to_string()
            };
            self.machine_settings.all_said = CardLine::refused(why.clone());
            return Err(why.into());
        }
        let mut run = UpdateRun { this: Tried::Updating, servers: Vec::new(), left_out: Vec::new(), reopen_due: false };
        for m in self.machines.owned().filter(|m| m.id != local) {
            match self.can_update_now(m) {
                Ok(()) => run.servers.push((m.id.clone(), Tried::Waiting)),
                Err(why) => run.left_out.push((m.id.clone(), Languages::english(&why))),
            }
        }
        if let Err(why) = self.update_machine(&local, Update::To(None)) {
            self.machine_settings.all_said = CardLine::refused(why.clone());
            return Err(why);
        }
        let text = match run.servers.len() {
            0 => "Updating this machine…".to_string(),
            1 => "Updating this machine, then 1 server…".to_string(),
            n => format!("Updating this machine, then {n} servers…"),
        };
        self.machine_settings.all_said = Some(CardLine { text: text.into(), refused: false });
        self.machine_settings.run = Some(run);
        Ok(())
    }

    /// Why "Update all" and the update pill leave `m` out, if they do: it
    /// can't be updated from here (`can_update`), or it isn't reached now.
    pub fn can_update_now(&self, m: &MachineView) -> Result<(), Said> {
        self.can_update(m)?;
        m.reach.refusal(&m.name).map_or(Ok(()), |why| Err(why.into()))
    }

    /// Whether "Update all" is updating this machine now: the App section
    /// offers no other until it has ended.
    pub fn updating_this_machine_for_all(&self) -> bool {
        self.machine_settings.run.as_ref().is_some_and(|run| run.this == Tried::Updating)
    }

    /// An update of `machine` ended: if the run was waiting for it, this
    /// machine's sends the servers after it (or, failed, leaves them), a
    /// server's is kept, and once every machine has been tried the App
    /// section says how the run went.
    pub(super) fn update_all_heard(&mut self, machine: &MachineId, ended: &Result<Option<String>, String>) {
        // A run that is over hears nothing more, and is kept as it ended.
        let Some(mut run) = self.machine_settings.run.clone().filter(|run| !run.over()) else {
            return;
        };
        if machine == self.machines.local_id() && run.this == Tried::Updating {
            self.machine_settings.all_said = self.this_machine_ended(&mut run, ended);
        } else if let Some((_, tried)) = run.servers.iter_mut().find(|(id, t)| id == machine && *t == Tried::Updating) {
            *tried = Tried::of(ended);
        }
        if run.over() && run.this == Tried::Updated && !run.servers.is_empty() {
            self.machine_settings.all_said = self.said_of(&run);
        }
        run.reopen_due = run.over() && run.this == Tried::Updated;
        self.machine_settings.run = Some(run);
    }

    /// Whether the app should reopen now on the build this machine was
    /// updated to: "Update all" has just ended with it updated, every
    /// server that could be tried having answered. True once a run.
    pub fn take_reopen_due(&mut self) -> bool {
        self.machine_settings.run.as_mut().is_some_and(|run| std::mem::take(&mut run.reopen_due))
    }

    /// This machine's own update ended: failed, the servers are left as
    /// they are; done, they follow it to the release it runs now. What
    /// the App section says of it.
    fn this_machine_ended(&mut self, run: &mut UpdateRun, ended: &Result<Option<String>, String>) -> Option<CardLine> {
        run.this = Tried::of(ended);
        match ended {
            Err(why) => CardLine::refused(format!(
                "This machine's update didn't finish ({why}); the servers were left as they are"
            )),
            Ok(v) => {
                let to = v.as_deref().map(yori_version::Version::parse).filter(|v| v.released);
                self.servers_follow(run, to.map(|v| v.release.to_string()))
            }
        }
    }

    /// This machine updated: each server follows it now, to the release
    /// it runs (`to`), else to match this app.
    fn servers_follow(&mut self, run: &mut UpdateRun, to: Option<String>) -> Option<CardLine> {
        let mut started = 0;
        let mut refused = Vec::new();
        for (server, tried) in &mut run.servers {
            let update = to.clone().map_or(Update::Match, |v| Update::To(Some(v)));
            *tried = match self.start_server(server, update) {
                Ok(()) => Tried::Updating,
                Err(why) => Tried::NotUpdated(Languages::english(&why)),
            };
            match tried {
                Tried::NotUpdated(why) => refused.push(why.clone()),
                _ => started += 1,
            }
        }
        match (started, refused.first()) {
            (_, Some(why)) => CardLine::refused(format!("This machine updated; a server couldn't start: {why}")),
            (0, None) if run.left_out.is_empty() => CardLine::done("Updated: reopen Yori to use the new app"),
            (0, None) => self.said_of(run),
            (n, None) => CardLine::done(format!(
                "This machine updated; {n} server{} updating, each in its tab. Reopen Yori to use the new app",
                if n == 1 { "" } else { "s" }
            )),
        }
    }

    /// Start `server`'s update, if it can still be updated now: it may
    /// have gone offline while this machine updated.
    fn start_server(&mut self, server: &MachineId, update: Update) -> Result<(), Said> {
        let m = self.machines.get(server).ok_or("that machine is no longer dialed")?;
        self.can_update_now(m)?;
        self.update_machine(server, update)
    }

    /// How a run that updated this machine went, once every server has
    /// been tried: with why for each machine that wasn't updated.
    fn said_of(&self, run: &UpdateRun) -> Option<CardLine> {
        let not = run.not_updated();
        if not.is_empty() {
            return CardLine::done("Updated this machine and every server: reopen Yori to use the new app");
        }
        let whys: Vec<String> = not
            .iter()
            .map(|(id, why)| {
                let name = self.machines.get(id).map_or(id.as_str(), |m| m.name.as_str());
                // Most reasons already start with the machine's name.
                if why.starts_with(name) { why.to_string() } else { format!("{name}: {why}") }
            })
            .collect();
        CardLine::refused(format!(
            "This machine updated; {} not updated: {}. Reopen Yori to use the new app",
            not.len(),
            whys.join("; ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Effect;
    use super::super::tests::{T, with_machines};
    use super::*;
    use crate::model::machines::Reach;
    use yori_client::SshAddress;

    /// This machine and build: reached, with an SSH address to update it
    /// over.
    fn with_build() -> (T, MachineId, MachineId) {
        let (mut w, build, _) = with_machines();
        let local = w.machines.local_id().clone();
        let m = w.machines.get_mut(&build).unwrap();
        m.reach = Reach::online(Default::default());
        m.ssh = Some(SshAddress { address: "deploy@build".into(), port: None });
        w.take_effects();
        (w, local, build)
    }

    fn offline() -> Reach {
        Reach::Offline { why: "timed out".into(), silent: true, last_seen: None }
    }

    /// No update of a server was started: no tab, no request.
    fn no_server_tried(w: &mut T) -> bool {
        !w.take_effects().iter().any(|e| matches!(e, Effect::Start { .. } | Effect::UpdateMachine { .. }))
    }

    #[test]
    fn update_all_leaves_out_a_server_that_is_offline_though_it_has_an_ssh_address() {
        let (mut w, local, build) = with_build();
        w.machines.get_mut(&build).unwrap().reach = offline();
        w.update_all().unwrap();
        assert_eq!(w.take_effects(), [Effect::UpdateMachine { machine: local.clone(), version: None }]);
        w.on_updated(&local, Ok("0.3.0+bbbbbbb".into()));
        assert!(no_server_tried(&mut w));
        let run = w.machine_settings.run.clone().unwrap();
        assert!(run.over(), "every machine tried");
        assert_eq!(run.not_updated(), [(&build, "build is offline")]);
        assert!(w.take_reopen_due(), "the app reopens");
    }

    #[test]
    fn a_server_that_goes_offline_while_this_machine_updates_is_not_tried() {
        let (mut w, local, build) = with_build();
        w.update_all().unwrap();
        w.take_effects();
        w.machines.get_mut(&build).unwrap().reach = offline();
        w.on_updated(&local, Ok("0.3.0+bbbbbbb".into()));
        assert!(no_server_tried(&mut w));
        assert!(w.machine_settings.run.clone().unwrap().over());
        let said = w.machine_settings.all_said.clone().unwrap();
        assert!(said.refused && said.text.in_english().contains("1 not updated: build is offline"), "{said:?}");
    }

    #[test]
    fn the_app_reopens_once_every_server_tried_has_answered_and_never_when_this_machine_failed() {
        let (mut w, local, build) = with_build();
        w.update_all().unwrap();
        w.on_updated(&local, Ok("0.3.0+bbbbbbb".into()));
        assert!(!w.take_reopen_due(), "build is still updating");
        // Its update failing still ends the run: reopen, with build counted.
        w.on_updated(&build, Err("no such release".into()));
        assert!(w.take_reopen_due());
        assert!(!w.take_reopen_due(), "once a run");
        // Another run, in which this machine's own update fails: no reopen.
        w.update_all().unwrap();
        w.on_updated(&local, Err("isn't signed by Yori's release key".into()));
        assert!(w.machine_settings.run.clone().unwrap().over());
        assert!(!w.take_reopen_due());
    }
}
