//! What each field of a node can hold, and the reading of it.

use super::json::Value;
use super::{Distance, Least, Padding, SwitcherAt};
use crate::model::blocks::{Extent, HeadPiece, Length, Near, Side, WithoutRoom};

/// The most of any length.
const MOST_PIXELS: f32 = 10_000.0;
/// The most a node weighs beside its siblings.
const MOST_WEIGHT: f32 = 1000.0;
/// The highest priority.
const MOST_PRIORITY: f64 = 100.0;

/// The words of the fields that take one of a few.
pub(super) const SWITCHERS: &[&str] = &["top", "bottom", "none"];
pub(super) const LISTS: &[&str] = &["all", "window"];
pub(super) const SHOWS: &[&str] = &["picked", "chosen"];
pub(super) const ACROSS: &[&str] = &["left", "right"];
pub(super) const DOWN: &[&str] = &["top", "bottom"];
pub(super) const PLACES: &[&str] =
    &["top-left", "top", "top-right", "left", "center", "right", "bottom-left", "bottom", "bottom-right"];

/// The number `value` is as it is kept: a small enough one is 0 then.
fn number(value: Value) -> Option<f32> {
    value.number().map(|number| number as f32)
}

pub(super) fn pixels(value: Value) -> Option<f32> {
    number(value).filter(|px| (0.0..=MOST_PIXELS).contains(px))
}

/// A window's width: one of 0 is no window's.
pub(super) fn width(value: Value) -> Option<f32> {
    pixels(value).filter(|px| *px > 0.0)
}

fn share(value: Value) -> Option<f32> {
    number(value).filter(|share| *share > 0.0 && *share <= 1.0)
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
    let weight = number(value.only("rest")?)?;
    (weight > 0.0 && weight <= MOST_WEIGHT).then_some(Length::Rest(weight))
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

pub(super) fn head(value: Value) -> Option<Vec<HeadPiece>> {
    let mut head = Vec::new();
    for piece in value.list()? {
        let piece = match piece.word()?.as_str() {
            "logo" => HeadPiece::Logo,
            "collapse" => HeadPiece::Collapse,
            _ => return None,
        };
        if head.contains(&piece) {
            return None;
        }
        head.push(piece);
    }
    Some(head)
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

/// A node's name: 1 to 64 of a few plain characters.
pub(super) fn id(value: Value) -> Option<String> {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    value.word().filter(|id| (1..=64).contains(&id.len()) && id.chars().all(plain))
}
