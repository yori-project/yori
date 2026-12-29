//! Whether what is drawn over an area leaves a piece of it free, at a cost
//! that stays near how much is drawn: a layout may have a thousand floats.

use crate::model::layout::Rect;
use std::ops::Range;

/// Whether `over` leaves a piece of `area` free that is `w` by `h`.
///
/// A free piece can be moved up and left until it meets the area's edge or
/// the end of something over it, so only pieces that start at those are tried:
/// row by row, with how much covers each start in the row kept as it changes.
pub(super) fn has_opening(area: Rect, over: &[Rect], (w, h): (f32, f32)) -> bool {
    let over: Vec<Rect> = over.iter().map(|r| r.shared(area)).filter(|r| r.w > 0.0 && r.h > 0.0).collect();
    let lefts = starts(area.x, over.iter().map(Rect::right), |x| area.right() - x >= w);
    let tops = starts(area.y, over.iter().map(Rect::bottom), |y| area.bottom() - y >= h);
    if lefts.is_empty() || tops.is_empty() {
        return false;
    }
    let mut changes = Vec::new();
    for r in &over {
        let columns = covered(&lefts, r.x, r.right(), w);
        let rows = covered(&tops, r.y, r.bottom(), h);
        if !columns.is_empty() && !rows.is_empty() {
            changes.push((rows.start, 1, columns.clone()));
            changes.push((rows.end, -1, columns));
        }
    }
    changes.sort_by_key(|(row, ..)| *row);
    let mut changes = changes.into_iter().peekable();
    let mut cover = Cover::none_over(lefts.len());
    (0..tops.len()).any(|row| {
        while let Some((_, by, columns)) = changes.next_if(|(at, ..)| *at == row) {
            cover.add(by, &columns);
        }
        cover.least() == 0
    })
}

/// Where a piece may start along one side, in order: at `first` or at one of
/// `ends`, where it fits.
fn starts(first: f32, ends: impl Iterator<Item = f32>, fits: impl Fn(f32) -> bool) -> Vec<f32> {
    let mut starts: Vec<f32> = std::iter::once(first).chain(ends).filter(|at| fits(*at)).collect();
    starts.sort_by(f32::total_cmp);
    starts.dedup();
    starts
}

/// Those of `starts` from which a piece `length` long meets what goes from
/// `from` to `to`.
fn covered(starts: &[f32], from: f32, to: f32, length: f32) -> Range<usize> {
    starts.partition_point(|at| from - at >= length)..starts.partition_point(|at| *at < to)
}

/// How many things cover each of a row's places, as a tree of halves: each
/// half keeps what covers all of it, and the least that covers any place in it.
struct Cover {
    halves: Vec<Half>,
    places: usize,
}

#[derive(Clone, Copy, Default)]
struct Half {
    whole: i32,
    least: i32,
}

impl Cover {
    fn none_over(places: usize) -> Cover {
        Cover { halves: vec![Half::default(); 2 * places.next_power_of_two()], places }
    }

    fn least(&self) -> i32 {
        self.halves[1].least
    }

    /// `by` more cover the places `of`.
    fn add(&mut self, by: i32, of: &Range<usize>) {
        self.add_in(1, 0..self.places, by, of);
    }

    fn add_in(&mut self, half: usize, places: Range<usize>, by: i32, of: &Range<usize>) {
        #[cfg(test)]
        crate::model::counted::count(|costs| &mut costs.covers_weighed);
        if of.end <= places.start || places.end <= of.start {
            return;
        }
        if of.start <= places.start && places.end <= of.end {
            self.halves[half].whole += by;
            self.halves[half].least += by;
            return;
        }
        let middle = places.start + places.len().div_ceil(2);
        self.add_in(2 * half, places.start..middle, by, of);
        self.add_in(2 * half + 1, middle..places.end, by, of);
        let least = self.halves[2 * half].least.min(self.halves[2 * half + 1].least);
        self.halves[half].least = self.halves[half].whole + least;
    }
}

#[cfg(test)]
mod tests;
