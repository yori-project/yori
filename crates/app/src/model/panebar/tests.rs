//! The pane bar's tests: what it says and what fits.

use super::*;

fn widths() -> Widths {
    Widths {
        fixed: 60.0,
        title: 80.0,
        note: 0.0,
        pieces: vec![
            (Piece::Folder, 50.0),
            (Piece::Branch, 40.0),
            (Piece::Diff, 40.0),
            (Piece::Members, 30.0),
            (Piece::Ports, 10.0),
            (Piece::Invite, 20.0),
            (Piece::Zoom, 20.0),
            (Piece::Split, 20.0),
        ],
        pin_mic: false,
    }
}

#[test]
fn a_wide_bar_shows_everything_and_a_narrowing_one_drops_pieces_whole_in_the_fixed_order() {
    let w = widths();
    let all = 60.0 + 80.0 + 230.0;
    assert!(fit(&w, all).dropped.is_empty());
    assert_eq!(fit(&w, all - 1.0).dropped, [Piece::Folder]);
    assert_eq!(fit(&w, all - 51.0).dropped, [Piece::Folder, Piece::Diff]);
    assert_eq!(fit(&w, all - 91.0).dropped, [Piece::Folder, Piece::Diff, Piece::Members]);
    // The port chips go whole, before the branch.
    assert_eq!(fit(&w, all - 121.0).dropped, [Piece::Folder, Piece::Diff, Piece::Members, Piece::Ports]);
    let narrowest = fit(&w, 100.0);
    assert_eq!(
        narrowest.dropped,
        [
            Piece::Folder,
            Piece::Diff,
            Piece::Members,
            Piece::Ports,
            Piece::Branch,
            Piece::Invite,
            Piece::Zoom,
            Piece::Split
        ]
    );
    assert!(narrowest.shown.is_empty());
    // Then the title shortens in what's left: never below nothing.
    assert_eq!(narrowest.text, 40.0);
    assert_eq!(fit(&w, 10.0).text, 0.0);
}

#[test]
fn a_piece_that_isnt_there_isnt_said_to_drop() {
    let mut w = widths();
    w.pieces.retain(|(p, _)| !matches!(p, Piece::Branch | Piece::Diff | Piece::Invite | Piece::Ports));
    // Remaining pieces: Folder(50), Members(30), Zoom(20), Split(20) = 120.
    // After Folder drops, `used` = 60 + 70 = 130. At 195 (`130 + 195/3 = 195`)
    // Members stays while the title shortens to its least share; one pixel
    // narrower, Members drops.
    assert_eq!(fit(&w, 195.0).dropped, [Piece::Folder]);
    assert_eq!(fit(&w, 194.0).dropped, [Piece::Folder, Piece::Members]);
    // The bell and "cropped" go before anything else.
    w.pieces.push((Piece::Cropped, 100.0));
    assert_eq!(fit(&w, 60.0 + 80.0 + 120.0).dropped, [Piece::Cropped]);
}

#[test]
fn a_long_title_shortens_before_pieces_drop() {
    // A plain shell's command line (wider than the whole bar) in a pane
    // with folder, branch, diff, port chips and buttons keeps every piece
    // at an ordinary width, shortening the title first.
    let mut w = widths();
    w.fixed = 104.0;
    w.title = 900.0;
    let pieces: f32 = w.pieces.iter().map(|(_, px)| *px).sum();
    // Room where `fixed + pieces` leaves at least `TITLE_LEAST_SHARE` of
    // the bar for the title (104 + 230 = 334 <= 600 * 2/3 = 400): nothing drops.
    let ordinary = fit(&w, 600.0);
    assert!(ordinary.dropped.is_empty(), "nothing drops at ordinary width: {ordinary:?}");
    assert_eq!(ordinary.text, 600.0 - (w.fixed + pieces));
    assert!(ordinary.text >= 600.0 * TITLE_LEAST_SHARE, "title keeps its least share: {}", ordinary.text);
}

#[test]
fn pieces_drop_in_order_once_a_long_title_hits_its_least_share() {
    let mut w = widths();
    w.title = 900.0;
    // `fixed` (60) + all pieces (230) = 290.
    // `TITLE_LEAST_SHARE` (a third) stays for the title, so pieces fit while
    // `used <= (1 - TITLE_LEAST_SHARE) * room`, i.e. `room >= 435`.
    let edge = fit(&w, 435.0);
    assert!(edge.dropped.is_empty(), "{edge:?}");
    assert_eq!(edge.text, 145.0);
    // One pixel narrower: title would fall under its least share, so Folder drops first.
    let folder = fit(&w, 434.0);
    assert_eq!(folder.dropped, [Piece::Folder]);
    assert!(folder.text >= 434.0 * TITLE_LEAST_SHARE, "title stays at or above its least share: {}", folder.text);

    // Narrowing step by step drops pieces in DROP_ORDER, never fewer as
    // room shrinks, and never pushes `text` below its least share while
    // droppable pieces remain.
    let mut prev = Vec::new();
    for room in (0..=450).rev().step_by(5) {
        let room = room as f32;
        let f = fit(&w, room);
        assert!(f.dropped.len() >= prev.len(), "narrower ({room}) dropped fewer: {prev:?} -> {:?}", f.dropped);
        assert!(f.dropped.starts_with(&prev), "drop order changed at {room}: {prev:?} -> {:?}", f.dropped);
        if !f.shown.is_empty() {
            assert!(
                f.text + 1e-3 >= room * TITLE_LEAST_SHARE,
                "at {room} title fell below its least share while {:?} stayed: {}",
                f.shown,
                f.text
            );
        }
        prev = f.dropped;
    }

    // Once every droppable piece is gone, the title gets whatever room
    // remains (even below its least share), and never below zero.
    let bare = fit(&w, 80.0);
    assert!(bare.shown.is_empty());
    assert_eq!(bare.dropped.len(), w.pieces.len());
    assert_eq!(bare.text, 20.0);
    assert_eq!(fit(&w, 10.0).text, 0.0);
}

#[test]
fn a_short_title_does_not_reserve_more_than_its_own_width() {
    let mut w = widths();
    w.title = 20.0;
    // `fixed` (60) + all pieces (230) + `title` (20) = 310.
    // A third of 310 is ~103, much wider than the title; nothing drops
    // because the 20 px title fits whole without crowding pieces.
    let f = fit(&w, 310.0);
    assert!(f.dropped.is_empty(), "short title should not force drops: {f:?}");
    assert_eq!(f.text, 20.0);
    // One pixel narrower: Folder drops so the short title stays whole.
    assert_eq!(fit(&w, 309.0).dropped, [Piece::Folder]);
}

#[test]
fn a_note_leaves_the_title_its_least_share_before_pieces_drop() {
    let w = Widths {
        fixed: 60.0,
        title: 400.0,
        note: 80.0,
        pieces: vec![(Piece::Folder, 50.0), (Piece::Branch, 40.0)],
        pin_mic: false,
    };
    // `used` = 150, `note` = 80, `title_floor` = 120 at room = 360 -> 350 <= 360: nothing drops.
    let wide = fit(&w, 360.0);
    assert!(wide.dropped.is_empty(), "{wide:?}");
    assert_eq!(wide.text, 210.0);
    // At room = 330: `title_floor` = 110, 150 + 110 + 80 = 340 > 330 -> Folder drops.
    let tighter = fit(&w, 330.0);
    assert_eq!(tighter.dropped, [Piece::Folder]);
    assert_eq!(tighter.text, 230.0);
}

#[test]
fn the_order_is_the_gates() {
    // Close and the chat button aren't in it: they never drop.
    let order: Vec<&str> = DROP_ORDER.iter().skip(2).map(|p| p.as_str()).collect();
    assert_eq!(
        order,
        [
            "folder",
            "diff",
            "quick_actions_inline",
            "members",
            "ports",
            "branch",
            "mic",
            "invite",
            "quick_actions_menu",
            "browser",
            "zoom",
            "split",
        ]
    );
}

#[test]
fn dropping_inline_quick_actions_leaves_the_overflow_menu_until_its_turn() {
    let w = Widths {
        fixed: 60.0,
        title: 80.0,
        note: 0.0,
        pieces: vec![
            (Piece::Diff, 40.0),
            (Piece::QuickActionsInline, 100.0),
            (Piece::Branch, 40.0),
            (Piece::Invite, 20.0),
            (Piece::QuickActionsMenu, 35.0),
            (Piece::Split, 20.0),
        ],
        pin_mic: false,
    };
    // Full width (60 + 80 + 40 + 100 + 40 + 20 + 20 = 360): inline shown, menu absent.
    let wide = fit(&w, 360.0);
    assert!(wide.shown.contains(&Piece::QuickActionsInline));
    assert!(!wide.shown.contains(&Piece::QuickActionsMenu));
    assert!(wide.dropped.is_empty());

    // Diff drops first, inline still fits at 320.
    let no_diff = fit(&w, 320.0);
    assert_eq!(no_diff.dropped, [Piece::Diff]);
    assert!(no_diff.shown.contains(&Piece::QuickActionsInline));

    // One pixel narrower: inline drops and folds into the narrower menu trigger (35 px),
    // saving 65 px so branch, invite, menu and split all stay.
    let folded = fit(&w, 319.0);
    assert_eq!(folded.dropped, [Piece::Diff, Piece::QuickActionsInline]);
    assert!(!folded.shown.contains(&Piece::QuickActionsInline));
    assert!(folded.shown.contains(&Piece::QuickActionsMenu));
    assert!(folded.shown.contains(&Piece::Branch));
    assert!(folded.shown.contains(&Piece::Invite));

    // Narrower still: Branch and Invite drop before the menu trigger, which drops before Split.
    let tight = fit(&w, 165.0);
    assert_eq!(
        tight.dropped,
        [Piece::Diff, Piece::QuickActionsInline, Piece::Branch, Piece::Invite, Piece::QuickActionsMenu,]
    );
    assert_eq!(tight.shown, [Piece::Split]);
}

#[test]
fn a_single_quick_action_stays_inline_instead_of_folding_into_same_width_menu() {
    let w = Widths {
        fixed: 60.0,
        title: 80.0,
        note: 0.0,
        pieces: vec![
            (Piece::QuickActionsInline, 35.0),
            (Piece::Branch, 40.0),
            (Piece::QuickActionsMenu, 35.0),
            (Piece::Split, 20.0),
        ],
        pin_mic: false,
    };
    // Dropping Branch frees space; the single quick action stays inline (not replaced by ⚡).
    let narrow = fit(&w, 195.0);
    assert_eq!(narrow.dropped, [Piece::Branch]);
    assert!(narrow.shown.contains(&Piece::QuickActionsInline));
    assert!(!narrow.shown.contains(&Piece::QuickActionsMenu));
}
