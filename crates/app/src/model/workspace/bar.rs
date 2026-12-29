//! The pane bar's side of the window's model: when each
//! shown pane's branch and diff are read again (through
//! [`super::super::git::Git`]), and zoom, the focused pane filling
//! its tab, this device's own.

use super::{Effect, Workspace};
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::git::{Ask, QUIET, Why};
use crate::model::layout::{PaneId, Rect};
use crate::model::machines::MachineId;
use crate::model::pane::Status;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;
use yori_client::GitRead;

impl Workspace {
    /// The pane filling its tab, if one does: zoomed and still focused in
    /// the tab shown (focusing another pane ends it).
    pub fn zoomed_pane(&self) -> Option<PaneId> {
        let zoomed = self.group_zoom(self.layout.current())?;
        let tab = self.layout.active()?;
        (self.layout.stored_focus() == Some(zoomed) && tab.root.contains(zoomed)).then_some(zoomed)
    }

    /// The zoomed pane's rectangle: the whole pane area.
    pub(super) fn zoomed_rect(&self) -> Option<(PaneId, Rect)> {
        Some((self.zoomed_pane()?, self.win().geometry?.pane_area?))
    }

    /// Zoom the focused pane, or zoom it back (`pane.zoom`, the corner
    /// arrows): this device's own, never in the structure, and the
    /// terminal follows only if this pane drives it.
    pub fn toggle_zoom(&mut self, pane: Option<PaneId>) -> Result<(), Said> {
        let pane = match pane.or(self.keyboard_pane()) {
            Some(p) if self.panes.contains_key(&p) => p,
            _ => return Err(refusals::no_pane().into()),
        };
        self.require_tab_pane(pane)?;
        if self.zoomed_pane() == Some(pane) {
            self.zoom_group(None);
        } else {
            self.focus(pane);
            self.zoom_group(Some(pane));
        }
        self.relayout();
        Ok(())
    }

    /// One turn of the bar's reads, at `now`: zoom that focusing another
    /// pane ended goes; each shown pane whose terminal attached, whose
    /// folder changed or that was hidden since is read (`Shown`); one whose
    /// output has been quiet for 2 s after some is read again (`Quiet`).
    /// What to read goes out as effects. When the next turn is due for a
    /// read waiting on its time, if one is: never while nothing happens.
    pub fn bar_turn(&mut self, now: Instant) -> Option<Instant> {
        if self.group_zoom(self.layout.current()).is_some() && self.zoomed_pane().is_none() {
            self.zoom_group(None);
            self.relayout();
        }
        // Every window's tab shown, whichever window is acted in: a pane is
        // hidden only when no window shows it.
        let shown: BTreeSet<PaneId> =
            self.shown_panes().into_iter().filter_map(|pane| self.panes.name_of(pane)).collect();
        let mut quiet_due: Option<Instant> = None;
        for (id, pane) in self.panes.iter_mut() {
            if !shown.contains(id) {
                // Hidden: asked again once shown (its repository may have
                // changed meanwhile).
                pane.git_asked = None;
                continue;
            }
            let attached = matches!(pane.status, Status::Live | Status::Unreachable);
            let (Some(folder), true) = (pane.folder.clone(), attached) else { continue };
            let owns = self.machines.get(&pane.machine).is_some_and(|m| !m.is_shared());
            if !owns {
                continue;
            }
            if pane.git_asked.as_deref() != Some(folder.as_str()) {
                pane.git_asked = Some(folder.clone());
                pane.output_since = None;
                self.git.want(&pane.machine, Path::new(&folder), Why::Shown, now);
                continue;
            }
            if pane.output_since.is_some()
                && let Some(last) = pane.output_at
            {
                if now >= last + QUIET {
                    pane.output_since = None;
                    self.git.want(&pane.machine, Path::new(&folder), Why::Quiet, now);
                } else {
                    let at = last + QUIET;
                    quiet_due = Some(quiet_due.map_or(at, |d| d.min(at)));
                }
            }
        }
        let held = self.git.tick(now);
        self.take_git_asks();
        // Changes views shown again are read again.
        self.changes_turn();
        // Worktrees tabs shown again, and machines' rows expanded or
        // reached since, ask again.
        self.worktrees_turn();
        [quiet_due, held].into_iter().flatten().min()
    }

    /// The window gained focus: every shown pane's repository is read
    /// again, after checking again whether each machine has git.
    pub(super) fn bar_on_focus(&mut self) {
        self.git.on_focus();
        let now = Instant::now();
        let shown = self.shown_panes();
        let wanted: Vec<(MachineId, PathBuf)> = shown
            .iter()
            .filter_map(|id| self.panes.get(id))
            .filter(|p| p.git_asked.is_some())
            .filter_map(|p| Some((p.machine.clone(), PathBuf::from(p.folder.as_ref()?))))
            .collect();
        for (machine, folder) in wanted {
            self.git.want(&machine, &folder, Why::Focus, now);
        }
        self.take_git_asks();
    }

    /// The app itself changed the repository at `folder` on `machine`
    /// (a switch, a stage or a commit): read again now.
    pub fn git_changed(&mut self, machine: &MachineId, folder: &Path) {
        self.git.want(machine, folder, Why::Changed, Instant::now());
        self.take_git_asks();
    }

    /// Whether `machine` has git, as its check said.
    pub fn on_git_checked(&mut self, machine: &MachineId, result: Result<bool, String>) {
        self.git.on_check(machine, result);
        self.take_git_asks();
    }

    /// A read of `folder` on `machine` came back. Whether anything shown changed.
    pub fn on_git_read(&mut self, machine: &MachineId, folder: &Path, result: Result<GitRead, String>) -> bool {
        let changed = self.git.on_read(machine, folder, result, Instant::now());
        self.take_git_asks();
        changed
    }

    fn take_git_asks(&mut self) {
        for ask in self.git.take_asks() {
            self.effects.push(match ask {
                Ask::Check(machine) => Effect::GitCheck { machine },
                Ask::Read(machine, folder) => Effect::GitRead { machine, folder },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{connected_one, live};
    use super::*;
    use crate::model::pane::DriveAction;
    use crate::model::panebar::Bar;
    use std::time::Duration;

    /// What the bar says of who drives, its action with it.
    fn driver(bar: &Bar) -> Option<String> {
        bar.driver.as_ref().map(|driver| driver.whole().in_english())
    }

    fn action(bar: &Bar) -> Option<DriveAction> {
        bar.driver.as_ref().and_then(|driver| driver.offer.as_ref()).map(|offer| offer.action)
    }

    fn git_effects(effects: &[Effect]) -> Vec<String> {
        effects
            .iter()
            .filter_map(|e| match e {
                Effect::GitCheck { .. } => Some("check".to_string()),
                Effect::GitRead { folder, .. } => Some(format!("read {}", folder.display())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_shown_pane_is_read_when_it_attaches_when_its_folder_changes_and_once_quiet_after_output() {
        let (mut w, pane) = connected_one();
        let t0 = Instant::now();
        assert_eq!(w.bar_turn(t0), None);
        assert!(git_effects(&w.take_effects()).is_empty(), "not attached yet: nothing read");
        live(&mut w, pane, "/home/me/api");
        assert_eq!(w.bar_turn(t0), None);
        assert_eq!(git_effects(&w.take_effects()), ["check"]);
        let local = w.machines.local_id().clone();
        w.on_git_checked(&local, Ok(true));
        assert_eq!(git_effects(&w.take_effects()), ["read /home/me/api"]);
        w.on_git_read(&local, Path::new("/home/me/api"), Ok(GitRead::NotARepository));
        // Idle: nothing more, and no deadline.
        assert_eq!(w.bar_turn(t0 + Duration::from_secs(60)), None);
        assert!(git_effects(&w.take_effects()).is_empty());
        // Output: read again 2 s after it stops, not before.
        w.on_pane_event(pane, yori_client::Event::Output(bytes::Bytes::from_static(b"x")));
        let at = w.panes[&pane].output_at.unwrap();
        assert_eq!(w.bar_turn(at), Some(at + QUIET));
        assert!(git_effects(&w.take_effects()).is_empty());
        assert_eq!(w.bar_turn(at + QUIET), None);
        assert_eq!(git_effects(&w.take_effects()), ["read /home/me/api"]);
        w.on_git_read(&local, Path::new("/home/me/api"), Ok(GitRead::NotARepository));
        // Its folder changes: read there at once.
        w.panes.get_mut(&pane).unwrap().folder = Some("/".into());
        w.bar_turn(at + QUIET);
        assert_eq!(git_effects(&w.take_effects()), ["read /"]);
    }

    #[test]
    fn focus_checks_git_again_and_reads_every_shown_pane() {
        let (mut w, pane) = connected_one();
        live(&mut w, pane, "/r");
        w.bar_turn(Instant::now());
        let local = w.machines.local_id().clone();
        w.on_git_checked(&local, Ok(true));
        w.take_effects();
        w.on_git_read(&local, Path::new("/r"), Ok(GitRead::NotARepository));
        w.on_focus();
        assert_eq!(git_effects(&w.take_effects()), ["check"]);
        w.on_git_checked(&local, Ok(true));
        assert_eq!(git_effects(&w.take_effects()), ["read /r"]);
    }

    fn member(id: u64, name: &str, key: u64, you: bool) -> yori_client::Member {
        yori_client::Member {
            id: yori_client::MemberId::for_tests(id),
            name: name.into(),
            fingerprint: yori_client::Fingerprint::parse(&format!("{key:016x}")),
            role: yori_client::Role::Editor,
            is_you: you,
            counted_as: None,
            this_connection: false,
        }
    }

    #[test]
    fn the_bar_shows_everyone_watching_you_last_three_then_more_strength_by_looking_and_the_ring() {
        use crate::model::panebar::{Ring, bar};
        let (mut w, pane) = connected_one();
        let me = member(1, "me", 1, true);
        let p = w.panes.get_mut(&pane).unwrap();
        // Alone: no avatars and no ring, as before.
        p.presence.watchers = vec![me.clone()];
        p.presence.driver = Some(crate::model::pane::driver_for_tests("me", true, me.fingerprint));
        let alone = bar(&w, &w.seen_pane(pane).unwrap());
        assert!(alone.people.is_empty() && alone.ring.is_none(), "{alone:?}");
        // Four others join (kai on two connections), kai looking: you last.
        let (kai, kai2, mia) = (member(2, "kai", 13, false), member(3, "kai", 13, false), member(4, "mia", 4, false));
        let (bob, ana) = (member(5, "bob", 5, false), member(6, "ana", 6, false));
        let p = w.panes.get_mut(&pane).unwrap();
        p.presence.watchers = vec![me.clone(), kai.clone(), kai2.clone(), mia, bob, ana];
        p.presence.looking = vec![kai2];
        let b = bar(&w, &w.seen_pane(pane).unwrap());
        let names: Vec<&str> = b.people.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["kai", "mia", "bob", "ana", "me"]);
        assert_eq!(b.drawn().len(), 3);
        assert_eq!(b.more(), 2);
        assert_eq!(b.more_tooltip().in_english(), "and ana, you");
        assert!(b.people[0].looking && b.people[1..].iter().all(|a| !a.looking));
        let colours: std::collections::BTreeSet<usize> = b.people.iter().map(|a| a.colour).collect();
        assert_eq!(colours.len(), 5, "five people, five colours");
        // You drive while others watch: the accent's ring.
        assert_eq!(b.ring, Some(Ring::You));
        assert_eq!(b.driver_colour, None);
        // Kai drives: his colour on the dot and the ring.
        let p = w.panes.get_mut(&pane).unwrap();
        p.presence.driver = Some(crate::model::pane::driver_for_tests("kai", false, kai.fingerprint));
        let b = bar(&w, &w.seen_pane(pane).unwrap());
        assert_eq!(b.driver_colour, Some(b.people[0].colour));
        assert_eq!(b.ring, Some(Ring::Driver(b.people[0].colour)));
        // The board's words, the link last: an owner takes.
        assert_eq!(driver(&b).as_deref(), Some("kai drives · take"));
        assert_eq!(action(&b), Some(DriveAction::Take));
        // You drive while others watch: "you drive · hand back".
        let p = w.panes.get_mut(&pane).unwrap();
        p.presence.driver = Some(crate::model::pane::driver_for_tests("me", true, me.fingerprint));
        let b = bar(&w, &w.seen_pane(pane).unwrap());
        assert_eq!(driver(&b).as_deref(), Some("you drive · hand back"));
        // Nobody drives: the first key takes it (D26).
        w.panes.get_mut(&pane).unwrap().presence.driver = None;
        let b = bar(&w, &w.seen_pane(pane).unwrap());
        assert_eq!((driver(&b).as_deref(), action(&b)), (Some("nobody drives · type to drive"), None));
        // Keys typed while someone else drives: said in the needs-you colour.
        let p = w.panes.get_mut(&pane).unwrap();
        p.presence.driver = Some(crate::model::pane::driver_for_tests("kai", false, kai.fingerprint));
        assert!(w.type_bytes(b"x".to_vec()).is_none(), "nothing sent");
        let b = bar(&w, &w.seen_pane(pane).unwrap());
        assert!(b.needs_you, "{b:?}");
        assert_eq!(driver(&b).as_deref(), Some("kai drives: your keys go nowhere · ⌘J take"));
    }

    #[test]
    fn zoom_fills_the_tab_with_the_focused_pane_until_zoomed_again_or_another_is_focused() {
        let (mut w, first) = connected_one();
        // Its button only once there's another pane in the tab.
        let zoomable =
            |w: &Workspace, pane: PaneId| crate::model::panebar::bar(w, &w.seen_pane(pane).unwrap()).zoomable;
        assert!(!zoomable(&w, first), "a tab of one pane: no zoom button");
        w.run(crate::model::commands::Command::SplitRight, &[]).unwrap();
        let second = w.layout.stored_focus().unwrap();
        assert_ne!(first, second);
        assert_eq!(w.pane_rects().len(), 2);
        assert!(zoomable(&w, first) && zoomable(&w, second));
        w.run(crate::model::commands::Command::ZoomPane, &[]).unwrap();
        let area = w.win().geometry.unwrap().pane_area.unwrap();
        assert_eq!(w.pane_rects(), [(second, area)]);
        assert!(zoomable(&w, second), "zoomed: its button zooms it back");
        // Never in the structure: no edit was sent for it.
        assert!(!w.take_effects().iter().any(|e| matches!(e, Effect::Arrange { .. })));
        w.run(crate::model::commands::Command::ZoomPane, &[]).unwrap();
        assert_eq!(w.pane_rects().len(), 2);
        w.run(crate::model::commands::Command::ZoomPane, &[]).unwrap();
        w.focus(first);
        assert_eq!(w.pane_rects().len(), 2, "another pane focused: zoom ends");
        w.bar_turn(Instant::now());
        assert_eq!(w.win().zoomed, None);
        w.focus(second);
        assert_eq!(w.pane_rects().len(), 2, "and doesn't come back with focus");
    }
}
