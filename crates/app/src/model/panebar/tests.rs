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
    assert_eq!(fit(&w, 60.0 + 80.0 + 70.0).dropped, [Piece::Folder]);
    assert_eq!(fit(&w, 60.0 + 80.0 + 69.0).dropped, [Piece::Folder, Piece::Members]);
    // The bell and "cropped" go before anything else.
    w.pieces.push((Piece::Cropped, 100.0));
    assert_eq!(fit(&w, 60.0 + 80.0 + 120.0).dropped, [Piece::Cropped]);
}

#[test]
fn the_order_is_the_gates() {
    // Close and the chat button aren't in it: they never drop.
    let order: Vec<&str> = DROP_ORDER.iter().skip(2).map(|p| p.as_str()).collect();
    assert_eq!(order, ["folder", "diff", "members", "ports", "branch", "invite", "zoom", "split"]);
}
