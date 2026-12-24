//! One machine's worktrees tab: which card the keys are on,
//! which worktree's files show, Clean up's dialog and what the last
//! removal did. What it lists is its machine's [`super::listing::Listing`],
//! which the icon on its sidebar row reads too.

use super::batch::Batch;
use super::clean_up::{CleanUp, Stage};
use super::detail::Detail;
use super::listing::Listing;
use super::rows::{CARD_GAP, Row};
use crate::language::messages::{panes, words, worktrees};
use crate::language::{Said, Theirs};
use crate::model::layout::TabId;
use crate::model::machines::MachineId;
use crate::model::viewer::Viewer;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A worktrees tab.
#[derive(Debug, Clone)]
pub struct View {
    /// The machine.
    pub machine: MachineId,
    /// Its name, for the tab ("studio · worktrees").
    pub machine_name: String,
    /// Its tab.
    pub tab: TabId,
    /// The worktree the keys are on.
    pub selected: Option<PathBuf>,
    /// The worktree whose files show.
    pub detail: Option<Detail>,
    /// How far the list is scrolled, in rows.
    pub scroll: usize,
    /// Selection and review are private to this tab.
    pub(crate) batch: Batch,
    /// Clean up's dialog, while open.
    pub clean_up: Option<CleanUp>,
    /// What the last removal did, said once a list showed it gone.
    pub said: Option<Said>,
    /// The file whose text is being read, as its machine was asked: one
    /// read at a time for the tab, whichever worktree shows, so an answer
    /// is never taken for another file's or another worktree's.
    text_reading: Option<String>,
    /// It is shown, as of the last turn: shown again, it asks again.
    pub shown: bool,
}

impl View {
    /// The tab of `machine`, named `machine_name`.
    pub fn new(machine: MachineId, machine_name: String, tab: TabId) -> View {
        View {
            machine,
            machine_name,
            tab,
            selected: None,
            detail: None,
            scroll: 0,
            batch: Batch::default(),
            clean_up: None,
            said: None,
            text_reading: None,
            shown: false,
        }
    }

    /// Its tab's title: "studio · worktrees".
    pub fn title(&self) -> Said {
        words::joined(Theirs::name(&self.machine_name), panes::worktrees()).into()
    }

    /// The same rows drive drawing, navigation and automation.
    pub(crate) fn rows<'a>(&self, listing: &'a Listing) -> &'a [Row] {
        if self.batch.ready_only { listing.ready_rows() } else { listing.rows() }
    }

    /// Move the selection by `step` rows of `rows` (its worktrees only),
    /// staying at the ends, and keep its card whole in view in a list
    /// `room` tall.
    pub fn step(&mut self, rows: &[Row], step: isize, room: f32) {
        let worktrees: Vec<(usize, &Path)> =
            rows.iter().enumerate().filter_map(|(i, r)| Some((i, r.line()?.path.as_path()))).collect();
        if worktrees.is_empty() {
            return;
        }
        let at = self.selected.as_deref().and_then(|s| worktrees.iter().position(|(_, p)| *p == s));
        let next = match at {
            Some(at) => (at as isize + step).clamp(0, worktrees.len() as isize - 1) as usize,
            None => 0,
        };
        let (row, path) = worktrees[next];
        self.selected = Some(path.to_path_buf());
        self.scroll = scroll_showing(rows, self.scroll, row, room);
    }

    /// A list came for this tab's machine, or `listing` says why not, at
    /// `now`: a worktree no longer listed is let go of; a dialog checking
    /// what would go gets on once the list is one asked for since; and a
    /// removal waiting on such a list is said, or not.
    pub fn on_listed(&mut self, listing: &Listing, now: Instant) {
        self.refresh_batch(listing);
        self.settle_dialog(listing, now);
        if listing.problem.is_some() {
            return;
        }
        let listed = |path: &Path| listing.find(path).is_some();
        if self.selected.as_deref().is_some_and(|p| !listed(p)) {
            self.selected = None;
        }
        if self.detail.as_ref().is_some_and(|d| !listed(d.path())) {
            self.detail = None;
        }
        if self.clean_up.as_ref().is_some_and(|d| !d.is_removing() && !listed(&d.lose.path)) {
            self.clean_up = None;
        }
    }

    /// Keep checks attached to the same worktrees across list updates.
    pub(crate) fn refresh_batch(&mut self, listing: &Listing) {
        self.batch.refresh(listing);
        self.scroll = self.scroll.min(self.rows(listing).len().saturating_sub(1));
        if self.batch.ready_only {
            if self.selected.as_ref().is_some_and(|path| !listing.is_ready(path)) {
                self.selected = None;
            }
            if self.detail.as_ref().is_some_and(|d| !listing.is_ready(d.path())) {
                self.detail = None;
            }
        }
    }

    /// What `listing` means to the dialog, at `now`. Checking: once the
    /// list is one asked for no earlier than it began to, it gets on (or,
    /// the list unread, says so, offering no force). Its removal answered
    /// "removed": [`View::settle_removal`].
    pub fn settle_dialog(&mut self, listing: &Listing, now: Instant) {
        let Some(dialog) = self.clean_up.as_mut() else { return };
        if matches!(dialog.stage, Stage::Removed(_)) {
            return self.settle_removal(listing);
        }
        if !dialog.checks_from().is_some_and(|from| listing.is_fresh(from)) {
            return;
        }
        match &listing.problem {
            Some(why) => dialog.unlisted(why.clone()),
            None => dialog.checked(now, yori_proto::timers::get().double_click),
        }
    }

    /// A removal the machine answered "removed" is said only when a list
    /// its daemon read after the removal shows the worktree gone,
    /// whichever of the two arrived first; a list from before it says
    /// nothing either way. With no such list, and none on its way after
    /// one couldn't be had, the dialog says so.
    fn settle_removal(&mut self, listing: &Listing) {
        let Some(dialog) = self.clean_up.as_mut() else { return };
        let Stage::Removed(removed) = &dialog.stage else { return };
        match listing.list.as_ref().filter(|list| list.is_after(removed)) {
            Some(_) if listing.find(&dialog.lose.path).is_some() => {
                dialog.stage = Stage::Failed(
                    worktrees::still_lists(Theirs::name(&self.machine_name), Theirs::name(&dialog.lose.name)).into(),
                );
            }
            Some(_) => {
                self.said = Some(dialog.done_words(&removed.branch).into());
                self.clean_up = None;
            }
            None => {
                if let Some(why) = listing.problem.as_ref().filter(|_| !listing.reading) {
                    dialog.unlisted(why.clone());
                }
            }
        }
    }

    /// The file to read now for the text shown, unless a read is under
    /// way (the one wanted follows it).
    pub fn want_text(&mut self) -> Option<String> {
        let (_, viewer) = self.detail.as_ref()?.text.as_ref()?;
        if self.text_reading.is_some() || !viewer.reading {
            return None;
        }
        self.text_reading = Some(viewer.path.clone());
        self.text_reading.clone()
    }

    /// The read under way was answered: `take` gives the answer to the
    /// text shown, if that is the file it was for and still wants it. The
    /// file to read next, if another was chosen meanwhile.
    pub fn on_text_read(&mut self, take: impl FnOnce(&mut Viewer)) -> Option<String> {
        let asked = self.text_reading.take()?;
        let shown = self.detail.as_mut().and_then(|d| d.text.as_mut());
        if let Some((_, viewer)) = shown.filter(|(_, viewer)| viewer.path == asked && viewer.reading) {
            take(viewer);
        }
        self.want_text()
    }
}

/// How far a list of `rows`, `room` tall and scrolled to `scroll`, is to
/// be scrolled to show the card at row `selected` whole: as it is where
/// the card already fits; up to the card, with its repository's heading
/// when that is just above it; or down only as far as its foot needs.
fn scroll_showing(rows: &[Row], scroll: usize, selected: usize, room: f32) -> usize {
    let heading_above = selected > 0 && rows[selected - 1].line().is_none();
    let mut scroll = scroll.min(if heading_above { selected - 1 } else { selected });
    let to_its_foot = |from: usize| rows[from..=selected].iter().map(Row::height).sum::<f32>() - CARD_GAP;
    while scroll < selected && to_its_foot(scroll) > room {
        scroll += 1;
    }
    scroll
}

#[cfg(test)]
mod tests {
    use super::super::clean_up::WouldLose;
    use super::super::listing::tests::{listed, listed_at, repository, worktree};
    use super::*;
    use crate::language::InEnglish as _;
    use yori_client::worktrees::{BranchOutcome, Generation, Removed};

    fn studio() -> (View, Listing) {
        let trees = vec![worktree("/h/fix", "fix"), worktree("/h/links", "feat/links")];
        let mut listing = Listing::default();
        listing.want_read();
        listing.on_read(
            Ok(listed(vec![repository("/h/api", trees), repository("/h/web", vec![worktree("/h/site", "site")])])),
            Instant::now(),
        );
        (View::new(MachineId::new("s"), "studio".into(), TabId(1)), listing)
    }

    #[test]
    fn the_keys_move_between_worktrees_past_each_repositorys_heading() {
        let (mut v, listing) = studio();
        assert_eq!(v.title().in_english(), "studio · worktrees");
        let mut seen = Vec::new();
        for step in [1, 1, 1, 1, -1, -5] {
            v.step(listing.rows(), step, 600.0);
            seen.push(v.selected.clone().unwrap().display().to_string());
        }
        assert_eq!(seen, ["/h/fix", "/h/links", "/h/site", "/h/site", "/h/links", "/h/fix"]);
    }

    #[test]
    fn the_selected_card_stays_whole_in_view_however_short_the_list() {
        use super::super::rows::{CARD, CARD_GAP, REPOSITORY};
        let (mut v, listing) = studio();
        let rows = listing.rows();
        // Room for a heading and one card, not for two cards.
        let room = REPOSITORY + CARD + CARD_GAP;
        let shown_whole = |v: &View| {
            let selected = rows.iter().position(|r| r.line().is_some_and(|l| Some(&l.path) == v.selected.as_ref()));
            let selected = selected.unwrap();
            let down_to_its_foot: f32 = rows[v.scroll.min(selected)..=selected].iter().map(Row::height).sum();
            v.scroll <= selected && down_to_its_foot - CARD_GAP <= room
        };
        for step in [1, 1, 1, -1, -1, 1, 1] {
            v.step(rows, step, room);
            assert!(shown_whole(&v), "{:?} is cut off with the list at row {}", v.selected, v.scroll);
        }
        // Back at a repository's first card, its heading is in view too.
        v.step(rows, -5, room);
        assert_eq!((v.selected.as_deref(), v.scroll), (Some(Path::new("/h/fix")), 0));
        // With no room at all, the selected card is at the top.
        v.step(rows, 1, 0.0);
        assert_eq!(v.scroll, 2);
    }

    /// The dialog for `/h/fix`, its removal answered `branch`, the
    /// daemon's `generation`th list or removal.
    fn removed(v: &mut View, listing: &Listing, branch: BranchOutcome, generation: u64) {
        let (_, fix) = listing.find(Path::new("/h/fix")).unwrap();
        let mut dialog = CleanUp::open(WouldLose::of(fix, None), 0);
        dialog.stage = Stage::Removed(Removed { branch, generation: Generation::new(generation) });
        v.clean_up = Some(dialog);
    }

    fn list_again(listing: &mut Listing, list: yori_client::worktrees::Worktrees) {
        listing.want_read();
        listing.on_read(Ok(list), Instant::now());
    }

    /// `/h/api`'s worktree `/h/links` with `/h/fix`, or without, as the
    /// daemon's `generation`th list.
    fn api_at(generation: u64, with_fix: bool) -> yori_client::worktrees::Worktrees {
        let mut trees = vec![worktree("/h/links", "feat/links")];
        trees.extend(with_fix.then(|| worktree("/h/fix", "fix")));
        listed_at(generation, vec![repository("/h/api", trees)])
    }

    #[test]
    fn a_removal_is_said_only_once_a_list_shows_the_worktree_gone() {
        let (mut v, mut listing) = studio();
        let now = Instant::now();
        removed(&mut v, &listing, BranchOutcome::Deleted { branch: "fix".into() }, 5);
        v.selected = Some("/h/fix".into());
        // A list the daemon read before the removal settles nothing,
        // though it comes after the answer, with the worktree or without.
        for with_fix in [true, false] {
            list_again(&mut listing, api_at(4, with_fix));
            v.on_listed(&listing, now);
            assert!(v.said.is_none() && v.clean_up.as_ref().unwrap().is_removing(), "{with_fix}");
            v.selected = Some("/h/fix".into());
        }
        // An ask failed, and another follows it: still waiting.
        listing.want_read();
        listing.want_read();
        listing.on_read(Err("the machine didn't answer".into()), Instant::now());
        v.on_listed(&listing, now);
        assert!(v.clean_up.as_ref().unwrap().is_removing(), "one more is on its way");
        // That one failed too, and nothing follows: nothing is claimed.
        listing.on_read(Err("the machine didn't answer".into()), Instant::now());
        v.on_listed(&listing, now);
        assert_eq!(v.said, None);
        let failed = v.clean_up.as_ref().unwrap().said().unwrap().in_english();
        assert_eq!(failed, "couldn't list the worktrees again: the machine didn't answer");
        // A list read after the removal that still has it: nothing is
        // claimed either.
        list_again(&mut listing, api_at(4, true));
        removed(&mut v, &listing, BranchOutcome::NotAsked, 5);
        list_again(&mut listing, api_at(6, true));
        v.on_listed(&listing, now);
        assert_eq!(
            (v.said.clone(), v.clean_up.as_ref().unwrap().said().in_english().as_deref()),
            (None, Some("studio still lists fix"))
        );
        // Gone from a list read after it: said, the dialog closed, the
        // row let go of.
        removed(&mut v, &listing, BranchOutcome::Deleted { branch: "fix".into() }, 7);
        list_again(&mut listing, api_at(8, false));
        v.on_listed(&listing, now);
        assert_eq!(v.said.as_ref().in_english().as_deref(), Some("Removed fix. Deleted branch fix."));
        assert!(v.clean_up.is_none() && v.selected.is_none());
    }

    #[test]
    fn a_dialog_gets_on_only_with_a_list_asked_for_since_it_began_checking() {
        let (mut v, mut listing) = studio();
        let now = Instant::now();
        let same = listing.list.clone().unwrap();
        let (_, fix) = listing.find(Path::new("/h/fix")).unwrap();
        let lose = WouldLose::of(fix, None);
        // An ask is under way as it opens: its answer is older than the dialog.
        listing.want_read();
        v.clean_up = Some(CleanUp::open(lose, listing.fresh_from()));
        listing.want_read();
        listing.on_read(Ok(same.clone()), Instant::now());
        v.on_listed(&listing, now);
        assert!(matches!(v.clean_up.as_ref().unwrap().stage, Stage::Checking { .. }), "still checking");
        listing.on_read(Ok(same), Instant::now());
        v.on_listed(&listing, now);
        assert_eq!(v.clean_up.as_ref().unwrap().stage, Stage::Asking);
        // A check whose list can't be read says so, and offers no force.
        let checking = Stage::Checking { refused: Some("git said no".into()), fresh_from: listing.fresh_from() };
        v.clean_up.as_mut().unwrap().stage = checking;
        listing.want_read();
        listing.on_read(Err("the machine didn't answer".into()), Instant::now());
        v.on_listed(&listing, now);
        let dialog = v.clean_up.as_ref().unwrap();
        assert_eq!(dialog.button(), crate::model::worktrees::clean_up::Button::Remove);
        assert_eq!(
            dialog.said().in_english().as_deref(),
            Some("couldn't list the worktrees again: the machine didn't answer")
        );
    }
}
