//! Tests of when a report is due: across a UTC midnight, failures, a
//! restart, and the setting changing meanwhile.

use super::*;
use UsageReports::{Off, On, Unknown};

const TODAY: UtcDay = UtcDay(20_810);
const TOMORROW: UtcDay = UtcDay(20_811);

fn reporter(consent: UsageReports) -> Reporter {
    let mut reporter = Reporter::new();
    reporter.set_consent(consent);
    reporter
}

/// A reporter whose report of today is on its way, and the round it is for.
fn sending() -> (Reporter, u64) {
    let mut r = reporter(On);
    let round = r.used(TODAY, None).unwrap();
    assert!(r.gathered(round, TODAY));
    (r, round)
}

#[test]
fn a_report_is_due_once_a_day_and_again_the_next() {
    let (mut r, round) = sending();
    assert_eq!(r.used(TODAY, None), None, "one is under way");
    assert_eq!(r.accepted(round), Some(TODAY));
    assert_eq!(r.used(TODAY, Some(TODAY)), None, "reported");
    assert!(r.used(TOMORROW, Some(TODAY)).is_some());
}

#[test]
fn after_a_restart_only_an_unreported_day_is_due() {
    assert_eq!(reporter(On).used(TODAY, Some(TODAY)), None);
    assert!(reporter(On).used(TODAY, None).is_some());
    assert!(reporter(On).used(TOMORROW, Some(TODAY)).is_some());
}

#[test]
fn nothing_is_due_while_off_or_unknown_or_before_the_setting_is_told() {
    for mut r in [reporter(Off), reporter(Unknown), Reporter::new()] {
        assert_eq!(r.used(TODAY, None), None, "{r:?}");
    }
}

#[test]
fn a_report_gathered_past_midnight_is_dropped() {
    let mut r = reporter(On);
    let round = r.used(TODAY, None).unwrap();
    assert!(!r.gathered(round, TOMORROW));
    assert!(r.used(TOMORROW, None).is_some(), "the new day's own is due");
}

#[test]
fn a_new_days_first_use_takes_over_from_yesterdays_report() {
    let (mut r, yesterdays) = sending();
    let round = r.used(TOMORROW, None).unwrap();
    assert_eq!(r.accepted(yesterdays), None);
    assert!(r.gathered(round, TOMORROW));
}

#[test]
fn a_failure_is_tried_again_after_15_minutes_then_every_hour_that_day() {
    let (mut r, mut round) = sending();
    let mut now = Instant::now();
    for minutes in [15, 60, 60] {
        r.failed(round, now);
        let due = now + Duration::from_secs(minutes * 60);
        assert_eq!(r.retry_at(), Some(due));
        assert_eq!(r.retry(due - Duration::from_millis(1), TODAY), None);
        assert_eq!(r.used(TODAY, None), None, "a click doesn't hurry it");
        round = r.retry(due, TODAY).expect("due");
        assert!(r.gathered(round, TODAY), "gathered afresh");
        now = due;
    }
    r.failed(round, now);
    assert_eq!(r.retry(now + LATER_RETRY, TOMORROW), None, "a day that ended is dropped");
    assert_eq!(r.retry_at(), None);
}

#[test]
fn a_change_of_the_setting_ends_a_wait_and_a_send() {
    for consent in [Off, Unknown, On] {
        let (mut r, round) = sending();
        r.set_consent(consent);
        assert_eq!(r.accepted(round), None, "{consent:?}: its answer is ignored");
        let (mut r, round) = sending();
        r.failed(round, Instant::now());
        r.set_consent(consent);
        assert_eq!(r.retry_at(), None, "{consent:?}");
        let mut r = reporter(On);
        let round = r.used(TODAY, None).unwrap();
        r.set_consent(consent);
        assert!(!r.gathered(round, TODAY), "{consent:?}");
    }
}
