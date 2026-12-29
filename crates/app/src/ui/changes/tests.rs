use crate::model::changes::{GitDone, GitJob, Hit, List};
use crate::model::commands::{Command, Git};
use crate::model::git_actions as actions;
use crate::model::keymap::Platform;
use crate::model::layout::{PaneId, Rect};
use crate::model::theme::Theme;
use crate::model::workspace::tests::{T, connected_one, live};
use crate::ui::scene::{Item, Look, Scene, Target, build};
use crate::ui::text::Fonts;
use std::collections::BTreeMap;
use yori_client::git::diff::{Change, FileDiff, Hunk, Line, LineKind};
use yori_client::git::{Changes, ChangesRead, Compare, File, FileKind, IndexEntry, Status, WorkTree};

fn diff(path: &str, change: Change) -> FileDiff {
    let line = |kind, text: &str| Line { kind, text: text.into(), no_newline: false, raw: None };
    let lines = vec![line(LineKind::Removed, "old"), line(LineKind::Added, "new")];
    let hunk = Hunk { old_start: 1, old_len: 1, new_start: 1, new_len: 1, section: String::new(), lines };
    FileDiff {
        path: path.into(),
        from: None,
        change,
        old_id: Some("1111".into()),
        new_id: Some("2222".into()),
        mode: Some("100644".into()),
        binary: false,
        hunks: vec![hunk],
        whole: true,
    }
}

fn listed(path: &str, unstaged: char) -> File {
    let index = Some(IndexEntry { mode: "100644".into(), id: "1111".into() });
    File { path: path.into(), from: None, staged: '.', unstaged, kind: FileKind::Changed, index }
}

/// A changes view of `/r` opened from a terminal there, `read` read.
fn opened(read: Changes) -> (T, PaneId) {
    let (mut w, pane) = connected_one();
    live(&mut w, pane, "/r");
    w.run(Command::Git(Git::OpenChanges), &[]).unwrap();
    let view = w.layout.stored_focus().unwrap();
    let local = w.machines.local_id().clone();
    let job = GitJob::Changes { folder: "/r".into(), compare: Compare::Uncommitted };
    w.on_git_done(Some(view), &local, job, Ok(GitDone::Changes(ChangesRead::Repository(Box::new(read)))));
    (w, view)
}

fn scene(w: &T, hover: Option<Target>, pointer: (f32, f32)) -> Scene {
    let theme = Theme::dark();
    let terminals = crate::ui::terminal::Terminals::default();
    let look = Look {
        languages: &crate::language::Languages::default(),
        theme: &theme,
        dressed: None,
        mono_size: 13.0,
        ui_size: 13.0,
        cell: (8.0, 20.0),
        platform: Platform::Mac,
        focused: true,
        hover,
        hover_in: None,
        pointer,
        terminals: &terminals,
        blink_on: true,
        dragging: None,
        form: None,
        files: Default::default(),
        find: None,
        link: None,
    };
    build(w, &look, &mut Fonts::bundled())
}

fn rect_of(s: &Scene, target: &Target) -> Rect {
    s.hits.iter().find(|h| &h.target == target).map(|h| h.rect).unwrap_or_else(|| panic!("no {target:?}"))
}

#[test]
fn a_heading_scrolled_out_of_the_list_leaves_the_buttons_above_it_clickable() {
    let mut read = Changes::default();
    *read.status_mut() = Status { root: "/r".into(), branch: Some("main".into()), ..Status::default() };
    *read.staged_mut() = vec![diff("a.txt", Change::Modified)];
    *read.unstaged_mut() = (1..=5).map(|n| diff(&format!("f{n}.txt"), Change::Modified)).collect();
    let (mut w, view) = opened(read);
    w.changes.get_mut(&view).unwrap().list_scroll = 3;
    let s = scene(&w, None, (-1.0, -1.0));
    let buttons = [
        Target::Changes(view, Hit::Actions(actions::Hit::Menu)),
        Target::Changes(view, Hit::Compare(Compare::Uncommitted)),
        Target::Changes(view, Hit::Compare(Compare::Branch)),
    ];
    for button in buttons {
        let r = rect_of(&s, &button);
        let at = s.hit(r.x + r.w / 2.0, r.y + r.h / 2.0).map(|h| h.target.clone());
        assert_eq!(at, Some(button));
    }
}

#[test]
fn a_type_changes_two_rows_show_one_discard_on_the_row_under_the_pointer() {
    let mut read = Changes::default();
    let files = vec![listed("turned", 'T')];
    *read.status_mut() = Status { root: "/r".into(), branch: Some("main".into()), files, ..Status::default() };
    *read.unstaged_mut() = vec![diff("turned", Change::Deleted), diff("turned", Change::New)];
    *read.work_ids_mut() = BTreeMap::from([("turned".to_string(), WorkTree::Link { id: "4444".into() })]);
    let (w, view) = opened(read);
    let row = Target::Changes(view, Hit::File(List::Unstaged, "turned".into()));
    let rows: Vec<Rect> =
        scene(&w, None, (-1.0, -1.0)).hits.iter().filter(|h| h.target == row).map(|h| h.rect).collect();
    assert_eq!(rows.len(), 2, "listed twice");
    let second = rows[1];
    let s = scene(&w, Some(row), (second.x + 10.0, second.y + second.h / 2.0));
    let discards: Vec<Rect> =
        s.hits.iter().filter(|h| matches!(&h.target, Target::Changes(_, Hit::Discard(_)))).map(|h| h.rect).collect();
    assert_eq!(discards.len(), 1, "one icon: {discards:?}");
    assert!(discards[0].y >= second.y && discards[0].bottom() <= second.bottom(), "on the row under the pointer");
}

/// The smallest area drawing is cut to around `(x, y)`: what shows of a
/// list or a diff.
fn clip_at(s: &Scene, (x, y): (f32, f32)) -> Rect {
    let clips = s.items.iter().filter_map(|i| if let Item::Clip(Some(r)) = i { Some(*r) } else { None });
    let around = clips.filter(|r| r.contains(x, y)).min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
    around.unwrap_or_else(|| panic!("nothing cut around {x}, {y}"))
}

/// The click areas of `s` that `pick` picks and that lie partly out of `area`.
fn out_of(s: &Scene, area: Rect, pick: impl Fn(&Target) -> bool) -> Vec<(Target, Rect)> {
    let out = |r: Rect| r.y < area.y || r.bottom() > area.bottom() || r.x < area.x || r.right() > area.right();
    s.hits.iter().filter(|h| pick(&h.target) && out(h.rect)).map(|h| (h.target.clone(), h.rect)).collect()
}

#[test]
fn a_row_scrolled_partly_out_of_the_list_is_clicked_only_where_it_shows() {
    let mut read = Changes::default();
    let files = (1..=30).map(|n| listed(&format!("f{n}.txt"), 'M')).collect();
    *read.status_mut() = Status { root: "/r".into(), branch: Some("main".into()), files, ..Status::default() };
    *read.unstaged_mut() = (1..=30).map(|n| diff(&format!("f{n}.txt"), Change::Modified)).collect();
    let worked = WorkTree::File { id: "2222".into(), executable: false };
    *read.work_ids_mut() = BTreeMap::from([("f1.txt".to_string(), worked)]);
    let (mut w, view) = opened(read);
    // Under the empty Staged list's heading and its own, the first row
    // straddles the list's top.
    w.changes.get_mut(&view).unwrap().list_scroll = 2;
    let row = Target::Changes(view, Hit::File(List::Unstaged, "f1.txt".into()));
    let shown = rect_of(&scene(&w, None, (-1.0, -1.0)), &row);
    // Hovered on what shows of it, so it offers its Discard.
    let s = scene(&w, Some(row.clone()), (shown.x + 40.0, shown.bottom() - 1.0));
    let next = rect_of(&s, &Target::Changes(view, Hit::File(List::Unstaged, "f2.txt".into())));
    let list = clip_at(&s, (next.x + 1.0, next.y + next.h / 2.0));
    assert!(shown.h > 0.0 && shown.y == list.y, "the first row shown only in part: {shown:?} in {list:?}");
    rect_of(&s, &Target::Changes(view, Hit::Discard("f1.txt".into())));
    let of_the_row = |t: &Target| matches!(t, Target::Changes(_, Hit::File(..) | Hit::Check(..) | Hit::Discard(_)));
    assert_eq!(out_of(&s, list, of_the_row), vec![]);
}

#[test]
fn a_hunk_scrolled_partly_below_the_diff_is_clicked_only_where_it_shows() {
    let mut file = diff("long.txt", Change::Modified);
    let one = file.hunks[0].clone();
    file.hunks = (0..60).map(|n| Hunk { old_start: 1 + 10 * n, new_start: 1 + 10 * n, ..one.clone() }).collect();
    let mut read = Changes::default();
    let files = vec![listed("long.txt", 'M')];
    *read.status_mut() = Status { root: "/r".into(), branch: Some("main".into()), files, ..Status::default() };
    *read.unstaged_mut() = vec![file];
    let (mut w, view) = opened(read);
    w.changes.get_mut(&view).unwrap().selected = Some((List::Unstaged, "long.txt".into()));
    let of_a_hunk = |t: &Target| matches!(t, Target::Changes(_, Hit::Hunk(_) | Hit::StageHunk(_)));
    // Each step moves the hunks a row up, so one of them straddles the edge.
    for scroll in 0..4 {
        w.changes.get_mut(&view).unwrap().scroll = scroll;
        let s = scene(&w, None, (-1.0, -1.0));
        let card = rect_of(&s, &Target::Changes(view, Hit::Diff));
        let body = clip_at(&s, (card.x + card.w / 2.0, card.bottom() - 2.0));
        assert_eq!(out_of(&s, body, of_a_hunk), vec![], "scrolled {scroll}");
    }
}
