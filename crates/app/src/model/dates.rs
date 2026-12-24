//! A day as a heading says it, in the language shown.

use crate::language::messages::dates;
use crate::language::{Message, Theirs};
use yori_client::history::words::Local;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// The day of `when`: today or yesterday by `now` (ms since 1970), or its
/// date.
pub fn day(when: &Local, now: u64) -> Message {
    if when.date() == Local::of(now).date() {
        dates::today()
    } else if when.date() == Local::of(now.saturating_sub(DAY_MS)).date() {
        dates::yesterday()
    } else {
        date(when)
    }
}

/// The date of `when`: "Wednesday 11 November 2026".
pub fn date(when: &Local) -> Message {
    dates::date(weekday(when), Theirs::number(when.day), month(when), Theirs::number(when.year))
}

fn weekday(when: &Local) -> Message {
    let days = [
        dates::sunday,
        dates::monday,
        dates::tuesday,
        dates::wednesday,
        dates::thursday,
        dates::friday,
        dates::saturday,
    ];
    days[when.weekday as usize % days.len()]()
}

fn month(when: &Local) -> Message {
    let months = [
        dates::january,
        dates::february,
        dates::march,
        dates::april,
        dates::may,
        dates::june,
        dates::july,
        dates::august,
        dates::september,
        dates::october,
        dates::november,
        dates::december,
    ];
    months[when.month.saturating_sub(1) as usize % months.len()]()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Said;

    #[test]
    fn a_day_is_today_yesterday_or_its_date() {
        // Noon UTC on Wednesday 11 November 2026, and days before it.
        let noon = 1_794_398_400_000;
        let says = |ago: u64| Said::from(day(&Local::of(noon - ago * DAY_MS), noon)).in_english();
        assert_eq!(says(0), "Today");
        assert_eq!(says(1), "Yesterday");
        for ago in [2, 40, 200, 400] {
            assert_eq!(says(ago), Local::of(noon - ago * DAY_MS).day_heading());
        }
    }
}
