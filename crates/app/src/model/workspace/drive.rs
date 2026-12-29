//! Driving from the app (D26): ⌘J does the
//! one thing the pane bar offers, ⌘Y hands over to the first who asks,
//! the card's "Not now" turns an ask down, `drive.ask` asks without
//! taking, `drive.hand-over <person>` hands over to anyone who watches and
//! may drive, and handing back gives control to whoever drove before, as
//! the daemon keeps it. The daemon decides every one (D3)
//! and tells how control moved; refusals come back in its words. Keys
//! typed into a pane someone else drives go nowhere and say so; with
//! nobody driving, the first key takes it and is sent (D26).

use super::super::layout::PaneId;
use super::super::pane::{DriveAction, Offer, Pane, Remark, called};
use super::{Effect, Workspace};
use crate::language::messages::{panes, refusals};
use crate::language::{Said, Theirs};
use yori_client::{Member, Role};

impl Workspace {
    /// The focused pane, if its terminal runs, or why not.
    fn drivable_pane(&self) -> Result<&Pane, Said> {
        self.drivable(self.keyboard_pane())
    }

    fn drivable(&self, pane: Option<PaneId>) -> Result<&Pane, Said> {
        let Some(pane) = pane.and_then(|p| self.panes.get(&p)) else {
            return Err(refusals::no_terminal().into());
        };
        if !pane.status.takes_keys() {
            return Err(refusals::not_running().into());
        }
        Ok(pane)
    }

    /// ⌘J: the driver hands back (the daemon gives control
    /// to whoever drove before, if they still watch and may drive, else to
    /// nobody); while asking it cancels; else an Owner takes
    /// and an Editor asks (taking what nobody drives). A Viewer is refused
    /// here, in the daemon's own words;
    /// the daemon refuses it anyway.
    pub(super) fn take_or_hand_back(&mut self) -> Result<(), Said> {
        let pane = self.drivable_pane()?;
        let id = pane.id;
        if pane.is_driving() {
            self.effects.push(Effect::HandBack { pane: id });
            return Ok(());
        }
        if self.watches_only(pane) {
            return Err(refusals::cant_drive().into());
        }
        if pane.is_asking() {
            self.effects.push(Effect::CancelAsk { pane: id });
            return Ok(());
        }
        // An Editor's take is an ask while someone drives: the daemon decides.
        self.effects.push(Effect::Take { pane: id });
        Ok(())
    }

    /// `drive.ask`: ask, never take, for an Owner who'd
    /// rather; an Editor's ⌘J does the same.
    pub(super) fn ask_to_drive(&mut self) -> Result<(), Said> {
        let pane = self.drivable_pane()?;
        if pane.is_driving() {
            return Err(refusals::drive_already().into());
        }
        if self.watches_only(pane) {
            return Err(refusals::cant_drive().into());
        }
        if pane.is_asking() {
            return Err(refusals::asking_already().into());
        }
        let id = pane.id;
        self.effects.push(Effect::Ask { pane: id });
        Ok(())
    }

    /// ⌘Y and `drive.hand-over [person]`: to `who`
    /// (their name, and their fingerprint's ends where two share it), who
    /// watches the focused pane's terminal and may drive; with nobody
    /// named, to the first who asks ([`Workspace::pane_answered`]).
    pub(super) fn hand_over(&mut self, who: Option<&str>) -> Result<(), Said> {
        self.give(self.pane_answered(who), who)
    }

    /// The card's "Hand over": `pane`, to the first who asks.
    pub fn hand_over_in(&mut self, pane: PaneId) -> Result<(), Said> {
        self.answer_in(pane, |w| w.give(Some(pane), None))
    }

    /// The card's "Not now": turn down the first who asks to drive `pane`.
    pub fn not_now_in(&mut self, pane: PaneId) -> Result<(), Said> {
        self.answer_in(pane, |w| w.turn_down(Some(pane), None))
    }

    /// A click on the driver's card of `pane`, which is chosen if a person can
    /// see it: the keyboard stays where it is for one they can't.
    fn answer_in(&mut self, pane: PaneId, answer: impl FnOnce(&mut Self) -> Result<(), Said>) -> Result<(), Said> {
        if self.is_shown(pane) {
            self.focus(pane);
        }
        self.run_checked(answer)
    }

    /// The pane an answer to an ask is about: the focused one, or, where
    /// nobody asks for that and nobody is named, the one whose card is in the
    /// middle of the window. Nothing falls back to a pane whose card is over
    /// it (product.md, "Unknown input never falls back to the current thing").
    fn pane_answered(&self, who: Option<&str>) -> Option<PaneId> {
        let focused = self.keyboard_pane();
        if who.is_some() || focused.is_some_and(|pane| self.is_asked_for(pane)) {
            return focused;
        }
        self.asked_for_without_room().or(focused)
    }

    fn give(&mut self, pane: Option<PaneId>, who: Option<&str>) -> Result<(), Said> {
        let pane = self.drivable(pane)?;
        if !pane.is_driving() {
            return Err(refusals::you_dont_drive().into());
        }
        let to = match who {
            Some(who) => self.person_watching(pane, who)?.id,
            None => pane.askers().first().map(|m| m.id).ok_or_else(refusals::nobody_asks)?,
        };
        let id = pane.id;
        self.effects.push(Effect::Give { pane: id, to });
        Ok(())
    }

    /// `drive.not-now [person]`: turn down `who`'s ask, else the first's.
    pub(super) fn not_now(&mut self, who: Option<&str>) -> Result<(), Said> {
        self.turn_down(self.pane_answered(who), who)
    }

    fn turn_down(&mut self, pane: Option<PaneId>, who: Option<&str>) -> Result<(), Said> {
        let pane = self.drivable(pane)?;
        if !pane.is_driving() {
            return Err(refusals::you_dont_drive().into());
        }
        let askers = pane.askers();
        let by = match who {
            Some(who) => {
                let named = self.person_watching(pane, who)?;
                askers
                    .iter()
                    .find(|m| m.id == named.id)
                    .map(|m| m.id)
                    .ok_or_else(|| refusals::not_asking(Theirs::name(&named.name)))?
            }
            None => askers.first().map(|m| m.id).ok_or_else(refusals::nobody_asks)?,
        };
        let id = pane.id;
        self.effects.push(Effect::NotNow { pane: id, by });
        Ok(())
    }

    /// Who watches `pane`'s terminal and may drive, called `who` (a name,
    /// then the fingerprint's ends where two share it): never you.
    fn person_watching(&self, pane: &Pane, who: &str) -> Result<Member, Said> {
        let candidates = self.may_be_handed(pane);
        let (name, ends) = match who.rsplit_once(' ') {
            Some((name, ends)) if ends.contains('…') => (name, Some(ends)),
            _ => (who, None),
        };
        let named: Vec<&Member> = candidates
            .iter()
            .filter(|m| m.name == name && ends.is_none_or(|e| m.fingerprint.is_some_and(|f| f.short() == e)))
            .collect();
        match named.as_slice() {
            [one] => Ok((*one).clone()),
            [] if pane.presence.watchers.iter().any(|m| m.name == name && m.role == Role::Viewer) => {
                Err(refusals::is_viewer(Theirs::name(name)).into())
            }
            [] => Err(refusals::nobody_called(Theirs::name(name)).into()),
            _ => Err(refusals::several_called(Theirs::name(name)).into()),
        }
    }

    /// Those `pane`'s terminal could be handed to: everyone else who
    /// watches it and may drive, one connection per person.
    pub fn may_be_handed(&self, pane: &Pane) -> Vec<Member> {
        let local = self.machines.local_id();
        let mut out: Vec<Member> = Vec::new();
        for m in &pane.presence.watchers {
            let yours = m.is_you
                || super::super::presence::key_of(m, &pane.machine)
                    .is_some_and(|k| &super::super::machines::MachineId::of(&k) == local);
            if yours || m.role == Role::Viewer || out.iter().any(|o| o.name == m.name && o.fingerprint == m.fingerprint)
            {
                continue;
            }
            out.push(m.clone());
        }
        out
    }

    /// Whether `pane`, or another with its terminal, is shown now: in the tab
    /// shown, where a person can see it.
    pub fn is_shown(&self, pane: PaneId) -> bool {
        self.is_among(pane, self.placement().in_view())
    }

    /// Whether `pane`, or another with its terminal, is one of `panes`.
    pub(super) fn is_among(&self, pane: PaneId, panes: &[PaneId]) -> bool {
        panes.iter().any(|one| *one == pane || self.panes.are_one(*one, pane))
    }

    /// Whom `tab`'s label shows asking to drive: the first
    /// asker of a pane of it this app drives, while the tab isn't shown.
    pub fn tab_asker(&self, tab: super::super::layout::TabId) -> Option<super::super::presence::Avatar> {
        if self.layout.active().is_some_and(|t| t.id == tab) {
            return None;
        }
        let panes = self.layout.tab(tab)?.root.panes();
        let pane = panes.iter().filter_map(|p| self.panes.get(p)).find(|p| !p.askers().is_empty())?;
        let first = pane.askers().first().map(|m| (*m).clone())?;
        let session = super::super::panebar::session_people(self, pane);
        super::super::presence::avatars(&[first], &[], &session, &pane.machine, self.machines.local_id()).pop()
    }

    /// A key typed into `pane`, which doesn't drive (D26): with nobody driving
    /// and this app able to drive there, it takes it and is sent; with someone
    /// else driving it goes nowhere and the pane says so, in the needs-you
    /// colour, for 3 s. Whether it was sent.
    pub(super) fn typed_while_not_driving(&mut self, pane: PaneId, bytes: Vec<u8>) -> bool {
        let Some(p) = self.panes.get(&pane) else { return false };
        if !p.status.takes_keys() || bytes.is_empty() {
            return false;
        }
        if self.takes_typing(pane) {
            let Some(to) = self.shown_pane(pane) else { return false };
            if let Some(p) = self.panes.get_mut(&pane) {
                p.scroll_to_bottom();
            }
            return self.type_into(&to, bytes);
        }
        self.say_keys_go_nowhere(pane);
        false
    }

    /// Whether what is typed into `pane` (keys, a paste, an input
    /// method's text) reaches its program now: it drives, or nobody does
    /// and this app may drive there, so the first of it takes it (D26).
    pub fn takes_typing(&self, pane: PaneId) -> bool {
        self.panes.get(&pane).is_some_and(|p| p.status.takes_keys() && p.presence.takes_typing(!self.watches_only(p)))
    }

    /// What was typed into `pane` (keys, a paste, an input method's text)
    /// went nowhere, someone else driving it: the pane says so, in the
    /// needs-you colour, for 3 s.
    pub fn say_keys_go_nowhere(&mut self, pane: PaneId) {
        let Some(p) = self.panes.get(&pane) else { return };
        if !p.status.takes_keys() {
            return;
        }
        let said = self.keys_go_nowhere(p);
        if let Some(p) = self.panes.get_mut(&pane) {
            p.announce_lost_keys(said);
        }
    }

    /// What a pane someone else drives says when keys are typed into it: "kai
    /// drives: your keys go nowhere · ⌘J take" (an Editor's "· ⌘J ask"; a
    /// Viewer's "you're watching: kai drives"), and the same said shorter where
    /// it doesn't fit, its action kept: "kai
    /// drives · ⌘J take".
    pub fn keys_go_nowhere(&self, pane: &Pane) -> Remark {
        let who = called(pane.presence.driver.as_ref().map(|d| d.name.as_str()));
        let short = Some(panes::drives(who.clone()).into());
        let action = match self.role_in_pane(pane) {
            Some(Role::Viewer) => return Remark { words: panes::watching(who).into(), short, offer: None },
            Some(Role::Editor) => DriveAction::Ask,
            _ => DriveAction::Take,
        };
        let keys = self.keymap.label(super::super::commands::Command::TakeOrHandBack).map(Theirs::keys);
        Remark { words: panes::keys_go_nowhere(who).into(), short, offer: Some(Offer { action, keys }) }
    }
}

#[cfg(test)]
mod tests;
