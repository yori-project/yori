//! Add a machine's card: opening and
//! closing it, what it asks for, and the SSH run it watches.

use super::super::connect::nearby_row::{NearbyRow, nearby_rows};
use super::super::connect::{Asked as RunAsked, ConnectEffect, ConnectNotice, Installing};
use super::super::layout::PaneId;
use super::super::machines::{Kind, MachineId, Reach};
use super::super::pane::Status;
use super::super::run::Run;
use super::Workspace;
use super::effect::Effect;
use crate::language::Said;
use crate::language::messages::{connect, machines, refusals};
use crate::model::no_relay::no_relay;
use std::collections::BTreeSet;

impl Workspace {
    /// Open Add a machine's card over the window (the menus close); opening
    /// it looks for machines nearby again.
    pub(super) fn open_connect(&mut self) {
        self.win_mut().new_tab_menu = None;
        self.win_mut().switcher = None;
        self.win_mut().person_card = None;
        // Over the window it was asked from, whatever runs
        // under it being the app's.
        self.connect_window = Some(self.layout.current());
        let effects = self.connect.opened();
        self.connect_effects(effects);
    }

    /// Close Add a machine's card (its ✕, Escape, a click outside). What
    /// it shows is kept for the next time; nothing under way is stopped
    /// but this machine's pairing window and a pairing not yet ended,
    /// which only the card can answer.
    pub fn close_connect(&mut self) {
        let effects = self.connect.close();
        self.connect_effects(effects);
    }

    /// Not nearby's Pair: the paste step, unless this
    /// machine told it has no relay, which is said instead.
    pub fn connect_to_paste(&mut self) -> Result<(), Said> {
        if let Some(why) = self.anywhere_unavailable() {
            return Err(why);
        }
        self.connect.bootstrap = None;
        self.connect.to_paste()
    }

    /// Why a machine anywhere can't be added here, while this machine's
    /// daemon says it has no relay.
    pub fn anywhere_unavailable(&self) -> Option<Said> {
        let why = self.machines.this_relay.clone()?.err()?;
        Some(connect::unavailable(no_relay(machines::this(), why)).into())
    }

    /// The paste step's Pair: this machine's daemon dials
    /// the `y1:` address typed, through its relay.
    pub fn pair_anywhere(&mut self) -> Result<(), Said> {
        if let Some(why) = self.anywhere_unavailable() {
            return Err(why);
        }
        let effects = self.connect.pair_anywhere()?;
        self.connect_effects(effects);
        Ok(())
    }

    /// The card's Back (its ←, Done): an SSH run that ended is put away;
    /// otherwise the list again, a pairing not yet ended stopped.
    pub fn connect_back(&mut self) -> Result<(), Said> {
        if self.connect.bootstrap.is_some() {
            self.connect.dismiss_bootstrap();
            return Ok(());
        }
        if self.connect.run.is_some() {
            return self.connect.dismiss_run();
        }
        let effects = self.connect.back();
        self.connect_effects(effects);
        Ok(())
    }

    /// Whether Add a machine's card is open.
    pub fn connect_shown(&self) -> bool {
        self.connect.open
    }

    /// Whether Add a machine's card is open over the window acted in: it
    /// is drawn there and takes the keys and clicks there, and only there.
    pub fn connect_here(&self) -> bool {
        self.connect.open && self.connect_window.is_none_or(|w| w == self.layout.current())
    }

    /// Add the machine using the key entered on the card.
    pub fn add_machine_by_key(&mut self) -> Result<(), Said> {
        let effects = self.connect.add()?;
        self.connect_effects(effects);
        Ok(())
    }

    /// Queue what Add a machine's card asked for.
    pub(super) fn connect_effects(&mut self, effects: Vec<ConnectEffect>) {
        self.effects.extend(effects.into_iter().map(Effect::Connect));
    }

    /// The client crate (or the bridge) answered the card: a machine
    /// recorded (paired, a pasted key, an SSH run ended) has the machines
    /// read again at once; a run that added its machine has its tab closed.
    pub fn on_connect(&mut self, notice: ConnectNotice) {
        let heard = self.connect.heard(notice);
        self.connect_heard(heard);
    }

    /// What the card wants done after it heard something.
    fn connect_heard(&mut self, heard: super::super::connect::Heard) {
        if heard.refresh {
            self.effects.push(Effect::Refresh);
        }
        self.connect_effects(heard.effects);
        if let Some(pane) = heard.close
            && self.panes.contains_key(&pane)
        {
            let _ = self.close_pane(pane);
        }
        if heard.reopen && !self.connect.open {
            self.open_connect();
        }
        if let Some(said) = self.connect.take_said() {
            self.say(said);
        }
    }

    /// An SSH run: a new session on this machine, in a tab
    /// of its own behind the card, running `yori connect <dest> [--name
    /// <name>] --events <file>` (ssh's questions still need a real
    /// terminal); the card follows it from its events.
    pub fn install(&mut self, dest: &str, name: Option<&str>) -> Result<(), Said> {
        self.place_for(crate::model::layout_card::Asked::terminal())?;
        if self.machines.remote_only {
            let device_name = self.machines.local().name.clone();
            self.connect.start_bootstrap(dest, name, &device_name)?;
            if !self.connect.open {
                self.open_connect();
            }
            return Ok(());
        }
        let (argv, file) = self.connect.run_command(dest, name)?;
        let local = self.machines.local_id().clone();
        let folder = self.home.clone();
        let pane = self.start_session(local, folder, Run::Command(argv), false)?;
        let effects = self.connect.started_run(pane, dest, name, file);
        self.connect_effects(effects);
        if !self.connect.open {
            self.open_connect();
        }
        Ok(())
    }

    /// Another window where the person can retry the remote step.
    pub fn connect_elsewhere(&self) -> Option<crate::model::layout::WindowId> {
        if self.panes_placed(self.layout.current()) {
            return None;
        }
        self.layout.recent().iter().copied().find(|id| self.panes_placed(*id))
    }

    /// Move the card without starting a remote action.
    pub fn move_connect(&mut self) -> Result<(), Said> {
        let window = self.connect_elsewhere().ok_or_else(refusals::no_such_window)?;
        self.win_mut().layout_card = None;
        self.focus_window(window)?;
        self.connect_window = Some(window);
        self.connect.refused = None;
        Ok(())
    }

    /// The card's answer to the run's question: `y` or `n`, and Enter,
    /// typed into its terminal.
    pub fn answer_run(&mut self, asked: RunAsked, yes: bool) -> Result<(), Said> {
        let bytes = self.connect.answer_run(asked, yes)?;
        if !self.answer_cards_run(bytes) {
            self.connect.unanswered();
            return Err(connect::takes_no_keys().into());
        }
        Ok(())
    }

    /// "Show details" and "Answer in a terminal": the run's tab, the card
    /// closed; after "Answer in a terminal" it comes back once the run
    /// moves on.
    pub fn show_run(&mut self, returning: bool) -> Result<(), Said> {
        let Some(pane) = self.connect.run.as_ref().map(|r| r.pane) else {
            return Err(connect::no_run().into());
        };
        if !self.panes.contains_key(&pane) {
            return Err(connect::tab_closed().into());
        }
        self.close_connect();
        if let Some(r) = self.connect.run.as_mut() {
            r.returning = returning && !r.is_over();
        }
        if let Some(tab) = self.layout.tab_of(pane).map(|t| t.id) {
            self.show_tab(tab);
        }
        self.focus(pane);
        Ok(())
    }

    /// Whether the SSH run's terminal (`pane`) shows ssh asking for a
    /// password or a key's passphrase now, its last line: the card asks for
    /// it then, the keyboard in its field; asked no more,
    /// what was typed is dropped.
    pub(in super::super) fn run_asks(&mut self, pane: PaneId) {
        let Some(run) = self.connect.run.as_ref().filter(|r| r.pane == pane && !r.is_over()) else { return };
        let Some(p) = self.panes.get(&pane) else { return };
        let rows = p.screen.rows();
        let last = rows.iter().rev().map(|r| r.trim_end()).find(|r| !r.is_empty()).unwrap_or("");
        let asks = super::super::connect::asks_secret(last).then(|| last.trim().to_string());
        if asks == run.asks {
            return;
        }
        let now = asks.is_some();
        if let Some(r) = self.connect.run.as_mut() {
            r.asks = asks;
        }
        self.connect.fields.remove(&super::super::connect::FieldId::Password);
        self.connect.editing = now.then_some(super::super::connect::FieldId::Password);
        if now && !self.connect.open {
            self.open_connect();
        }
    }

    /// The card's password sent: typed into the run's terminal with Enter,
    /// and forgotten.
    pub fn send_password(&mut self) -> Result<(), Said> {
        if self.connect.run.as_ref().is_none_or(|r| r.asks.is_none()) {
            return Err(connect::no_password().into());
        }
        let secret = self.connect.fields.remove(&super::super::connect::FieldId::Password).unwrap_or_default();
        let mut bytes = secret.into_bytes();
        bytes.push(b'\r');
        let sent = self.answer_cards_run(bytes);
        self.connect.editing = None;
        if let Some(r) = self.connect.run.as_mut() {
            r.asks = None;
        }
        if !sent {
            return Err(connect::takes_no_keys().into());
        }
        Ok(())
    }

    /// "Cancel" while the SSH run goes on: Ctrl-C in its terminal, which
    /// takes back what it did.
    pub fn cancel_run(&mut self) -> Result<(), Said> {
        if self.connect.run.as_ref().is_none_or(|r| r.is_over()) {
            return Err(connect::no_run().into());
        }
        if !self.answer_cards_run(vec![0x03]) {
            return Err(connect::takes_no_stop().into());
        }
        Ok(())
    }

    /// "Try again" on a run that failed: the same address, a new run.
    pub fn try_again(&mut self) -> Result<(), Said> {
        let Some(r) = self.connect.run.as_ref().filter(|r| r.is_over()) else {
            return Err(connect::nothing_to_retry().into());
        };
        let (dest, name) = (r.dest.clone(), r.name.clone());
        self.install(&dest, name.as_deref())
    }

    /// `~/.ssh/config`'s hosts that no machine here has as its SSH
    /// address.
    pub fn hosts_to_add(&self) -> Vec<String> {
        let added: Vec<&str> =
            self.machines.owned().filter_map(|m| m.ssh.as_ref()).map(|s| s.address.as_str()).collect();
        self.connect
            .hosts
            .iter()
            .filter(|h| !added.iter().any(|a| super::super::connect::is_host(a, h)))
            .cloned()
            .collect()
    }

    /// Waiting nearby's rows: each
    /// machine announcing itself, paired when it is among
    /// [`Workspace::paired_machines`], matched by the key it announced,
    /// never by its name.
    pub fn waiting_nearby(&self) -> Vec<NearbyRow<'_>> {
        nearby_rows(self.connect.nearby.machines(), &self.paired_machines())
    }

    /// The machines this home has paired, as its daemon lists the machines
    /// it dials: those it owns. Not one that refused this home's key:
    /// pairing again is how that one lets it back in.
    pub fn paired_machines(&self) -> BTreeSet<MachineId> {
        self.machines
            .list
            .iter()
            .filter(|m| m.kind == Kind::Owner && !matches!(m.reach, Reach::NotTrusted { .. }))
            .map(|m| m.id.clone())
            .collect()
    }

    /// How the run's terminal is doing, from its pane (`None`: no run).
    /// A tab closed before it ended is a run that didn't finish.
    pub fn installing(&self) -> Option<Installing> {
        let run = self.connect.run.as_ref()?;
        let Some(pane) = self.panes.get(&run.pane) else {
            return Some(Installing::Failed(None, Some(connect::tab_closed().into())));
        };
        Some(match &pane.status {
            Status::Exited(Some(0)) => Installing::Done,
            Status::Exited(code) => Installing::Failed(*code, None),
            Status::Failed(why) => Installing::Failed(None, Some(why.clone())),
            Status::Lost | Status::LostKept | Status::EndedWhileClosed | Status::Detached(_) => {
                Installing::Failed(None, Some(refusals::update_lost().into()))
            }
            _ => Installing::Running,
        })
    }

    /// The run's terminal ended (or its tab closed): the rest of its
    /// events are read, then it's settled.
    pub(in super::super) fn install_heard(&mut self, pane: PaneId) {
        if self.connect.run.as_ref().is_none_or(|r| r.pane != pane) {
            return;
        }
        let Some(how) = self.installing().filter(|i| *i != Installing::Running) else { return };
        let heard = self.connect.pane_ended(pane, how);
        self.connect_heard(heard);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{T, dialed, kai_gives, with_machines};
    use crate::language::InEnglish as _;
    use crate::model::connect::NearbyMachine;
    use crate::model::machines::tests_support::fingerprint;
    use crate::model::machines::{MachineId, Reach};
    use yori_client::{Gives, NoRelay};

    #[test]
    fn a_machine_anywhere_is_added_only_while_this_machine_has_a_relay() {
        // No relay yet, said, and the
        // paste step isn't opened.
        let (mut w, _, _) = with_machines();
        w.machines.this_relay = Some(Err(NoRelay::Unnamed));
        let why = w.connect_to_paste().unwrap_err().in_english();
        assert!(why.starts_with("This machine has no relay yet: Yori's hosted relay has no name yet"), "{why}");
        assert!(why.ends_with("a machine anywhere can't be added from here."), "{why}");
        assert_eq!(w.anywhere_unavailable().in_english(), Some(why));
        assert!(w.pair_anywhere().is_err());
        // Off: said so too.
        w.machines.this_relay = Some(Err(NoRelay::Off));
        assert!(w.connect_to_paste().unwrap_err().in_english().starts_with("This machine uses no relay"));
        // With one, or not told yet (the daemon decides when asked).
        for relay in [Some(Ok("relay.example.org".to_string())), None] {
            w.machines.this_relay = relay;
            assert_eq!(w.anywhere_unavailable(), None);
            w.connect_to_paste().unwrap();
        }
    }

    #[test]
    fn machines_this_home_paired_are_listed_nearby_as_paired_after_those_it_can_add() {
        // build (fp 3) and old (fp 5) are owned, kai-box (fp 4) only shares a session.
        let (mut w, build, _) = with_machines();
        w.on_machines(vec![
            dialed("build", 3, Gives::Owner),
            dialed("kai-box", 4, kai_gives()),
            dialed("old", 5, Gives::Owner),
        ]);
        // Matched by the key announced: one calling itself "build" with another key isn't build.
        let near = |name: &str, n: u8| NearbyMachine {
            name: name.into(),
            fingerprint: fingerprint(n),
            addresses: vec!["10.0.0.9:4710".into()],
        };
        w.connect.nearby.found =
            Some(Ok(vec![near("build", 3), near("kai-box", 4), near("build", 6), near("old", 5), near("studio", 7)]));
        let rows = |w: &T| -> Vec<(String, bool)> {
            w.waiting_nearby().iter().map(|r| (r.machine.fingerprint.to_string(), r.paired)).collect()
        };
        let at = |n: u8, paired: bool| (fingerprint(n).to_string(), paired);
        assert_eq!(rows(&w), [at(4, false), at(6, false), at(7, false), at(3, true), at(5, true)]);
        // One that no longer trusts this home is paired with again to let it back in.
        w.on_machine_reach(&MachineId::of(&fingerprint(5)), Reach::NotTrusted { why: "not trusted".into() });
        assert_eq!(rows(&w), [at(4, false), at(6, false), at(5, false), at(7, false), at(3, true)]);
        assert_eq!(w.paired_machines(), [build].into());
        let state = w.connect.to_json(&w.languages, &w.hosts_to_add(), &w.paired_machines());
        let listed = &state["nearby"]["machines"];
        assert_eq!((&listed[0]["paired"], &listed[4]["paired"]), (&false.into(), &true.into()));
    }
}
