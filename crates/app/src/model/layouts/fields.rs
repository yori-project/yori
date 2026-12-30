//! What each field of a node can hold, and the reading of it.

use super::json::Value;
use super::{Distance, Least, Padding, SwitcherAt};
use crate::model::blocks::{Extent, LayoutPiece, Length, Near, Side, WithoutRoom};

/// The most of any length.
pub(super) const MOST_PIXELS: f64 = 10_000.0;
/// The most a node weighs beside its siblings.
pub(super) const MOST_WEIGHT: f64 = 1000.0;
/// The highest priority.
pub(super) const MOST_PRIORITY: f64 = 100.0;

/// The longest name of a node, in characters.
pub(super) const LONGEST_ID: usize = 64;

/// The words of the fields that take one of a few.
pub(super) const SWITCHERS: &[&str] = &["top", "bottom", "none"];
pub(super) const LISTS: &[&str] = &["all", "window"];
pub(super) const SHOWS: &[&str] = &["picked", "chosen"];
pub(super) const ACROSS: &[&str] = &["left", "right"];
pub(super) const DOWN: &[&str] = &["top", "bottom"];
pub(super) const PLACES: &[&str] =
    &["top-left", "top", "top-right", "left", "center", "right", "bottom-left", "bottom", "bottom-right"];

/// Smallest positive input, including subnormal lengths.
pub(super) const SMALLEST: f64 = 1e-45;

fn bounded(value: Value, low: f64, high: f64) -> Option<f32> {
    value.number().filter(|n| (low..=high).contains(n)).map(|n| n as f32)
}

pub(super) fn pixels(value: Value) -> Option<f32> {
    bounded(value, 0., MOST_PIXELS)
}

pub(super) fn width(value: Value) -> Option<f32> {
    bounded(value, SMALLEST, MOST_PIXELS)
}

fn share(value: Value) -> Option<f32> {
    bounded(value, SMALLEST, 1.)
}

impl crate::model::blocks::Block {
    pub(crate) fn has_content_height(self) -> bool {
        matches!(self, Self::Machines | Self::Files | Self::Agents | Self::Account)
    }
}

pub(super) fn size(value: Value) -> Option<Length> {
    if let Some(px) = pixels(value) {
        return Some(Length::Fixed(px));
    }
    if value.word().as_deref() == Some("rest") {
        return Some(Length::Rest(1.0));
    }
    if let Some(content) = value.only("content") {
        return share(content).map(|share| Length::Content { share });
    }
    bounded(value.only("rest")?, SMALLEST, MOST_WEIGHT).map(Length::Rest)
}

pub(super) fn least(value: Value) -> Option<Least> {
    let inside = || value.only("inside").and_then(pixels).map(Least::Inside);
    pixels(value).map(Least::Whole).or_else(inside)
}

pub(super) fn distance(value: Value) -> Option<Distance> {
    match value.word().as_deref() {
        Some("gap") => Some(Distance::Gap),
        Some("inset") => Some(Distance::Inset),
        _ => pixels(value).map(Distance::Pixels),
    }
}

/// One distance for every side, or one each.
pub(super) fn padding(value: Value) -> Option<Padding> {
    if let Some(each) = distance(value).map(Some) {
        return Some(Padding { left: each, top: each, right: each, bottom: each });
    }
    let mut padding = Padding::default();
    for (side, value) in value.fields()? {
        let side = match side.as_str() {
            "left" => &mut padding.left,
            "top" => &mut padding.top,
            "right" => &mut padding.right,
            "bottom" => &mut padding.bottom,
            _ => return None,
        };
        // Given twice, it says two things.
        if side.replace(distance(value)?).is_some() {
            return None;
        }
    }
    Some(padding)
}

pub(super) fn extent(value: Value) -> Option<Extent> {
    let of_it = || value.only("share").and_then(share).map(Extent::Share);
    width(value).map(Extent::Fixed).or_else(of_it)
}

pub(super) fn without_room(value: Value) -> Option<WithoutRoom> {
    match value.word().as_deref() {
        Some("shrink") => Some(WithoutRoom::Shrink),
        Some("fold") => Some(WithoutRoom::Fold),
        Some("close") => Some(WithoutRoom::Close),
        _ => value.only("cover").and_then(pixels).map(|under| WithoutRoom::Cover { under }),
    }
}

pub(super) fn priority(value: Value) -> Option<u8> {
    let whole = |n: &f64| (0.0..=MOST_PRIORITY).contains(n) && n.fract() == 0.0;
    value.number().filter(whole).map(|n| n as u8)
}

pub(super) fn edge(value: Value) -> Option<Side> {
    match value.word()?.as_str() {
        "left" => Some(Side::Left),
        "top" => Some(Side::Top),
        "right" => Some(Side::Right),
        "bottom" => Some(Side::Bottom),
        _ => None,
    }
}

pub(super) fn pieces(value: Value, allowed: &[LayoutPiece]) -> Option<Vec<LayoutPiece>> {
    let mut pieces = Vec::new();
    let mut seen = Vec::new();
    for item in value.list()? {
        if !item.is_text() {
            return None;
        }
        let piece = serde_json::from_str(item.written()).ok()?;
        if !allowed.contains(&piece) {
            return None;
        }
        if piece != LayoutPiece::Spacer {
            if seen.contains(&piece) {
                return None;
            }
            seen.push(piece);
        }
        pieces.push(piece);
    }
    Some(pieces)
}

pub(super) fn switcher(value: Value) -> Option<SwitcherAt> {
    match value.word()?.as_str() {
        "top" => Some(SwitcherAt::Top),
        "bottom" => Some(SwitcherAt::Bottom),
        "none" => Some(SwitcherAt::Nowhere),
        _ => None,
    }
}

pub(super) fn every_agent(value: Value) -> Option<bool> {
    match value.word()?.as_str() {
        "all" => Some(true),
        "window" => Some(false),
        _ => None,
    }
}

pub(super) fn shows_chosen(value: Value) -> Option<bool> {
    match value.word()?.as_str() {
        "picked" => Some(false),
        "chosen" => Some(true),
        _ => None,
    }
}

/// One of the nine places of [`PLACES`], across and down.
pub(super) fn place(value: Value) -> Option<(Near, Near)> {
    let at = PLACES.iter().position(|place| value.word().as_deref() == Some(place))?;
    let near = [Near::Start, Near::Middle, Near::End];
    Some((near[at % 3], near[at / 3]))
}

/// A node's name: 1 to [`LONGEST_ID`] of a few plain characters.
pub(super) fn id(value: Value) -> Option<String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    value.word().filter(|id| (1..=LONGEST_ID).contains(&id.len()) && id.chars().all(plain))
}
