//! Where the tab strip's labels, tabs and dividers go, as numbers, so overflow
//! is tested without a window. Every tab is its icon only, [`TAB_ICON`] wide;
//! the hovered one widens to show its title and its close button. When the
//! strip is full the hovered tab shrinks to [`TAB_MIN`] (its title ellipsised),
//! then labels to [`LABEL_CHARS`] characters, and past that the strip scrolls
//! sideways, the selected tab always kept in view, but not while a tab
//! or a group is dragged: then it scrolls only while the pointer is at
//! or past one of its ends ([`edge`], [`edge_scroll`]). The strip ends with
//! `+` right after the tabs and Jump anywhere's box at its right end
//! (the owner, 2026-11-12), which shrinks to its icon before the tabs
//! give way ([`ends`]).

use super::columns::{columns, first_columns};

/// An icon-only tab: 10 px either side of its 12 px icon.
pub const TAB_ICON: f32 = 32.0;
/// The narrowest a tab showing its title gets before the strip scrolls.
pub const TAB_MIN: f32 = 72.0;
/// The most characters a label keeps once the strip is full, its
/// ellipsis included.
pub const LABEL_CHARS: usize = 6;
/// Between two things in the strip (the board's `gap: 4px`).
pub const GAP: f32 = 4.0;
/// A divider between groups: 1 px, with 3 px either side (the groups closer).
pub const DIVIDER: f32 = 7.0;
/// How wide each end's fade is, when there's more beyond it.
pub const FADE: f32 = 24.0;
/// How fast the strip scrolls while a tab or a group is dragged at or
/// past one of its ends, in pixels a second: ten icon-only tabs.
pub const EDGE_SCROLL: f32 = 360.0;
/// The longest one step of that scroll counts for, however late it comes:
/// a slow frame never jumps the strip.
pub const EDGE_STEP: std::time::Duration = std::time::Duration::from_millis(100);
/// The `+` after the tabs: 26 × 26.
pub const PLUS: f32 = 26.0;
/// Jump anywhere's box shrunk to its magnifier: 26 × 26.
pub const JUMP_ICON: f32 = 26.0;

/// One thing in the strip, at its natural width.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Piece {
    /// A group's label: as wide as its text, and as its shortened text.
    Label {
        /// Its whole text's width, padding included.
        natural: f32,
        /// Shortened to [`LABEL_CHARS`] characters.
        short: f32,
    },
    /// A tab, its whole title shown.
    Tab {
        /// Its width.
        natural: f32,
    },
    /// The line between two groups.
    Divider,
}

/// Where the strip's pieces go.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Each piece's left edge, from the strip's start, before scrolling.
    pub x: Vec<f32>,
    /// Each piece's width.
    pub w: Vec<f32>,
    /// Labels are shortened.
    pub short_labels: bool,
    /// Everything's width, end to end.
    pub content: f32,
    /// How far the strip is scrolled: subtract it from `x` to draw.
    pub scroll: f32,
}

impl Placed {
    /// Whether there's more than fits: the strip scrolls.
    pub fn overflows(&self, room: f32) -> bool {
        self.content > room + 0.5
    }

    /// Whether piece `i` is wholly in view in `room`.
    pub fn in_view(&self, i: usize, room: f32) -> bool {
        let x = self.x[i] - self.scroll;
        x >= -0.5 && x + self.w[i] <= room + 0.5
    }
}

fn total(widths: &[f32]) -> f32 {
    widths.iter().sum::<f32>() + GAP * widths.len().saturating_sub(1) as f32
}

/// Which way the strip scrolls for a tab or a group dragged with the
/// pointer at `x`, the strip's view from `left` to `right`: back (-1.0)
/// at or past its left end, on (1.0) at or past its right end, and not
/// at all (0.0) anywhere between them, wherever what's dragged landed
/// (the owner, 2026-11-13).
pub fn edge(x: f32, left: f32, right: f32) -> f32 {
    if x <= left {
        -1.0
    } else if x >= right {
        1.0
    } else {
        0.0
    }
}

/// How far the strip scrolls `way` ([`edge`]) in one step, `elapsed`
/// after the last: steadily, [`EDGE_SCROLL`] a second however far past
/// the end the pointer is, a late step counting for at most [`EDGE_STEP`].
pub fn edge_scroll(way: f32, elapsed: std::time::Duration) -> f32 {
    way * EDGE_SCROLL * elapsed.min(EDGE_STEP).as_secs_f32()
}

/// Place `pieces` in `room` pixels, scrolled by `scroll` (held within what
/// there is to scroll, and so that piece `keep` is in view: the selected
/// tab, or none while a tab or a group is dragged, when the strip stays
/// where it is whatever moved in it).
pub fn place(pieces: &[Piece], room: f32, scroll: f32, keep: Option<usize>) -> Placed {
    let natural = |short: bool, cap: f32| -> Vec<f32> {
        pieces
            .iter()
            .map(|p| match *p {
                Piece::Label { natural, short: s } => {
                    if short {
                        s.min(natural)
                    } else {
                        natural
                    }
                }
                Piece::Tab { natural } => natural.min(cap.max(TAB_MIN.min(natural))),
                Piece::Divider => DIVIDER,
            })
            .collect()
    };
    let widest = pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Tab { natural } => Some(*natural),
            _ => None,
        })
        .fold(TAB_MIN, f32::max);
    let mut short = false;
    let mut widths = natural(false, widest);
    if total(&widths) > room {
        // The widest tabs give way first, down to TAB_MIN: the largest cap
        // that fits, found by halving.
        let (mut lo, mut hi) = (TAB_MIN, widest);
        if total(&natural(false, lo)) > room {
            short = true;
            widths = natural(true, TAB_MIN);
        } else {
            for _ in 0..24 {
                let mid = (lo + hi) / 2.0;
                if total(&natural(false, mid)) <= room { lo = mid } else { hi = mid }
            }
            widths = natural(false, lo.floor());
        }
    }
    let mut x = Vec::with_capacity(widths.len());
    let mut at = 0.0;
    for w in &widths {
        x.push(at);
        at += w + GAP;
    }
    let content = total(&widths);
    let most = (content - room).max(0.0);
    let mut scroll = scroll.clamp(0.0, most);
    if let Some(i) = keep.filter(|i| *i < widths.len()) {
        // Clear of the ends' fades too, where there's room for that.
        let margin = if most > 0.0 { FADE.min(((room - widths[i]) / 2.0).max(0.0)) } else { 0.0 };
        let (left, right) = (x[i] - margin, x[i] + widths[i] + margin);
        if right - scroll > room {
            scroll = right - room;
        }
        if left < scroll {
            scroll = left;
        }
        scroll = scroll.clamp(0.0, most);
    }
    Placed { x, w: widths, short_labels: short, content, scroll }
}

/// Everything's width at rest, end to end: each tab its icon only,
/// whatever is hovered or dragged, each label whole. What the strip needs
/// before anything in it gives way, and so whether Jump anywhere's box
/// keeps its words ([`ends`]); hovering a tab never changes that.
pub fn resting(pieces: &[Piece]) -> f32 {
    let widths: Vec<f32> = pieces
        .iter()
        .map(|p| match *p {
            Piece::Label { natural, .. } => natural,
            Piece::Tab { .. } => TAB_ICON,
            Piece::Divider => DIVIDER,
        })
        .collect();
    total(&widths)
}

/// The strip's two ends in a strip `strip` wide, whose pieces need
/// `resting` ([`resting`]) and whose Jump anywhere box is `full` wide with
/// its words: the box's width and the room left for the pieces, which
/// `+` follows. The box keeps its words while everything fits at rest
/// with `+` and the box after it, a gap between each; otherwise it is its
/// magnifier only ([`JUMP_ICON`]), before any label shortens or the
/// strip scrolls (the owner, 2026-11-12).
pub fn ends(resting: f32, strip: f32, full: f32) -> (f32, f32) {
    let room = |jump: f32| (strip - jump - GAP - PLUS - GAP).max(0.0);
    let jump = if resting <= room(full) { full } else { JUMP_ICON.min(full) };
    (jump, room(jump))
}

/// A title as a tab shows it: without the symbols a
/// program puts first (an agent's `✳` or spinner, a `*`, spaces). Only
/// those: a leading `~`, `/` or `.` of a path stays. Unchanged if
/// nothing would be left.
pub fn tab_title(text: &str) -> &str {
    let symbol = |c: char| c.is_whitespace() || c == '*' || (!c.is_ascii() && !c.is_alphanumeric());
    let rest = text.trim_start_matches(symbol);
    if rest.is_empty() { text.trim() } else { rest.trim_end() }
}

/// `text` cut to [`LABEL_CHARS`] characters, its ellipsis among them and a
/// full-width one counted twice.
pub fn short_label(text: &str) -> String {
    if columns(text) <= LABEL_CHARS {
        return text.to_string();
    }
    format!("{}…", first_columns(text, LABEL_CHARS - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(n: usize, w: f32) -> Vec<Piece> {
        let mut out = vec![Piece::Label { natural: 60.0, short: 40.0 }];
        out.extend((0..n).map(|_| Piece::Tab { natural: w }));
        out
    }

    #[test]
    fn what_fits_is_placed_as_it_is() {
        let p = place(&tabs(3, 100.0), 800.0, 50.0, Some(1));
        assert_eq!(p.w, vec![60.0, 100.0, 100.0, 100.0]);
        assert_eq!(p.x, vec![0.0, 64.0, 168.0, 272.0]);
        assert_eq!(p.scroll, 0.0, "nothing to scroll");
        assert!(!p.short_labels && !p.overflows(800.0));
    }

    #[test]
    fn the_widest_tabs_shrink_first_down_to_their_minimum_then_labels_shorten() {
        let mut pieces = tabs(2, 80.0);
        pieces.push(Piece::Tab { natural: 300.0 });
        let p = place(&pieces, 400.0, 0.0, None);
        assert_eq!(p.w[1], 80.0, "a narrow tab keeps its width");
        assert!(p.w[3] < 300.0 && p.w[3] >= TAB_MIN, "{:?}", p.w);
        assert!(p.content <= 400.0, "{p:?}");
        // Nine tabs of 100 px in 600: at 72 px each they still don't fit
        // (60 + 9×72 + 9 gaps = 744), so the label shortens and the strip scrolls.
        let p = place(&tabs(9, 100.0), 600.0, 0.0, None);
        assert!(p.short_labels);
        assert!(p.w[1..].iter().all(|w| *w == TAB_MIN), "{:?}", p.w);
        assert_eq!(p.w[0], 40.0);
        assert!(p.overflows(600.0));
    }

    #[test]
    fn the_selected_tab_stays_in_view_however_the_strip_is_scrolled() {
        let pieces = tabs(40, 120.0);
        for selected in [1, 20, 40] {
            for scroll in [0.0, 500.0, 1e6] {
                let p = place(&pieces, 600.0, scroll, Some(selected));
                assert!(p.in_view(selected, 600.0), "{selected} at {scroll}: {p:?}");
                assert!(p.scroll >= 0.0 && p.scroll <= p.content - 600.0);
            }
        }
        let p = place(&pieces, 600.0, 0.0, Some(40));
        assert!(!p.in_view(1, 600.0), "the first is out of view once the last is shown");
    }

    #[test]
    fn with_no_tab_to_keep_in_view_the_strip_stays_where_it_is() {
        // As while a tab is dragged: wherever it landed, the strip is
        // only held within what there is to scroll.
        let pieces = tabs(40, 120.0);
        let most = place(&pieces, 600.0, 0.0, None).content - 600.0;
        for scroll in [0.0, 36.0, 500.0, most] {
            assert_eq!(place(&pieces, 600.0, scroll, None).scroll, scroll);
        }
        assert_eq!(place(&pieces, 600.0, -80.0, None).scroll, 0.0);
        assert_eq!(place(&pieces, 600.0, 1e6, None).scroll, most);
        // The last tab, out of view at the start, isn't brought into it.
        assert!(!place(&pieces, 600.0, 0.0, None).in_view(40, 600.0));
        assert!(place(&pieces, 600.0, 0.0, Some(40)).in_view(40, 600.0));
    }

    #[test]
    fn a_drag_scrolls_the_strip_only_at_or_past_an_end_and_steadily() {
        use std::time::Duration;
        // The view from 200 to 800: nothing between its ends, the last
        // pixel inside either too.
        for x in [200.5, 201.0, 500.0, 799.0, 799.5] {
            assert_eq!(edge(x, 200.0, 800.0), 0.0, "{x}");
        }
        for x in [800.0, 801.0, 5000.0] {
            assert_eq!(edge(x, 200.0, 800.0), 1.0, "{x}");
        }
        for x in [200.0, 199.0, -40.0] {
            assert_eq!(edge(x, 200.0, 800.0), -1.0, "{x}");
        }
        // The same speed however far past the end: by time alone.
        let frame = Duration::from_millis(10);
        assert_eq!(edge_scroll(1.0, frame), EDGE_SCROLL / 100.0);
        assert_eq!(edge_scroll(-1.0, frame), -EDGE_SCROLL / 100.0);
        assert_eq!(edge_scroll(0.0, frame), 0.0);
        let second: f32 = (0..100).map(|_| edge_scroll(1.0, frame)).sum();
        assert!((second - EDGE_SCROLL).abs() < 0.01, "{second}");
        // A step that comes late counts for no more than EDGE_STEP.
        assert_eq!(edge_scroll(1.0, Duration::from_secs(3)), edge_scroll(1.0, EDGE_STEP));
    }

    #[test]
    fn icon_only_tabs_keep_their_width_and_the_hovered_one_gives_way_when_the_strip_is_full() {
        let mut pieces = tabs(10, TAB_ICON);
        pieces[4] = Piece::Tab { natural: 260.0 };
        let p = place(&pieces, 800.0, 0.0, None);
        assert_eq!(p.w[4], 260.0, "room for its whole title");
        assert!(p.w.iter().enumerate().all(|(i, w)| i == 0 || i == 4 || *w == TAB_ICON), "{:?}", p.w);
        // 60 + 9×32 + 260 + 10 gaps = 648 in 500: the hovered one shrinks.
        let p = place(&pieces, 500.0, 0.0, None);
        assert!(p.w[4] < 260.0 && p.w[4] >= TAB_MIN, "{:?}", p.w);
        assert!(p.w.iter().enumerate().all(|(i, w)| i == 0 || i == 4 || *w == TAB_ICON), "{:?}", p.w);
        assert!(!p.short_labels && !p.overflows(500.0));
    }

    #[test]
    fn jump_anywhere_keeps_its_words_while_the_tabs_fit_at_rest_and_is_its_icon_before_they_give_way() {
        // A label of 60 and three icon tabs: 60 + 3×32 + 3 gaps = 168.
        let pieces = tabs(3, 200.0);
        assert_eq!(resting(&pieces), 168.0, "a hovered tab counts as its icon");
        let full = 120.0;
        // 168 + 4 + 26 + 4 + 120 = 322: it fits in 322, not in 321.
        assert_eq!(ends(168.0, 322.0, full), (full, 168.0));
        let (jump, room) = ends(168.0, 321.0, full);
        assert_eq!(jump, JUMP_ICON, "shrunk to its icon first");
        assert_eq!(room, 321.0 - JUMP_ICON - GAP - PLUS - GAP);
        assert!(room >= 168.0, "so the tabs still fit whole: {room}");
        // Narrower still: the icon stays, and the tabs give way as before.
        assert_eq!(ends(400.0, 300.0, full), (JUMP_ICON, 240.0));
        assert_eq!(ends(0.0, 10.0, full).1, 0.0, "never less than nothing");
    }

    #[test]
    fn a_tab_title_loses_the_symbols_a_program_puts_first() {
        assert_eq!(tab_title("✳ Claude Code"), "Claude Code");
        assert_eq!(tab_title("⠋ building the strip"), "building the strip");
        assert_eq!(tab_title("* vim notes.txt "), "vim notes.txt");
        assert_eq!(tab_title("  zsh"), "zsh");
        assert_eq!(tab_title("~/projects/api"), "~/projects/api");
        assert_eq!(tab_title("/"), "/");
        assert_eq!(tab_title("日本語"), "日本語");
        assert_eq!(tab_title("✳"), "✳", "nothing would be left");
    }

    #[test]
    fn a_label_shortens_to_six_characters_its_ellipsis_among_them() {
        assert_eq!(short_label("deploy · build"), "deplo…");
        assert_eq!(short_label("api"), "api");
        assert_eq!(short_label("日本語のセッション"), "日本…");
    }
}
