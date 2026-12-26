//! The anonymous usage report: what turns it off, and what one holds.

use crate::prelude::*;
use anyhow::Context as _;
use serde_json::{Value, json};

/// `person` uses their app, and one more report reaches `collector`.
async fn a_use_is_reported(person: &Person, collector: &UsageCollector) -> Result<Request> {
    let before = collector.requests().len();
    person.uses_the_app().await?;
    person.sees_reports(collector, before + 1).await
}

/// Nothing of the usage report is kept, however much `person` uses the
/// app, and nothing is sent.
async fn nothing_is_kept_or_sent(person: &Person, collector: &UsageCollector) -> Result<()> {
    person.sees_no_usage_kept().await?;
    person.uses_the_app_unreported(collector).await?;
    person.sees_no_usage_kept().await
}

/// S-183: nothing is reported once usage reports are turned off, or while the setting can't be read.
// Alice's app reports to the run's stand-in collector. Nothing in her
// settings.toml says so, and reports are on once that is read twice. Her
// first press of the day turns them off in Settings, which can't be saved,
// and her next does it again, saved: nothing is ever sent. On again, she uses the app, and while that report waits for its answer
// she follows the link to the privacy policy and turns reports off: the
// usage ID goes, and the answer doesn't bring it back. On again, she is a
// new install, whose report says which system and release of Yori her app and
// her laptop run, and nothing else. She turns them off in the file, which
// then goes missing for a moment, and then in the file while the app is closed: each time the ID
// goes and nothing is sent. With the day still unreported (the collector
// refuses it), a value that is no switch, a half-saved file and a link to a
// file that isn't there each send nothing and keep the ID: once the file
// reads again, the report comes from the same install.
#[scenario(id = "S-183", tags = ["app"])]
async fn nothing_is_reported_once_turned_off_or_while_the_setting_cant_be_read(w: &mut World) -> Result<()> {
    let collector = UsageCollector::starts().await?;
    let alice = a_new_person_reporting_to(w, &collector).await?;
    turned_off_by_the_days_first_press(&alice, &collector).await?;
    let first = turned_off_in_settings_mid_send(&alice, &collector).await?;
    turned_on_again_is_a_new_install(&alice, &collector, &first).await?;
    turned_off_in_the_file(&alice, &collector).await?;
    turned_off_while_the_app_is_closed(&alice, &collector).await?;
    each_unreadable_setting_keeps_the_install(&alice, &collector).await
}

/// Alice, her app open for the first time, on her laptop.
async fn a_new_person_reporting_to(w: &mut World, collector: &UsageCollector) -> Result<Person> {
    let laptop = w.machine("laptop").await?;
    let alice = w.person("alice").on(&laptop).app().await?;
    alice.reports_usage_to(collector)?;
    alice.opens_app().await?;
    Ok(alice)
}

/// Reports are on by themselves; then Alice's first press of the day is the
/// one that turns them off, and nothing is ever sent: neither when it can't
/// be saved, nor when it is. She turns them on again.
async fn turned_off_by_the_days_first_press(alice: &Person, collector: &UsageCollector) -> Result<()> {
    alice.sees_reports_on_by_default().await?;
    alice.does("settings.open", &[]).await?;
    turned_off_but_not_saved(alice, collector).await?;
    presses_in_settings(alice, "Anonymous usage reports: on").await?;
    alice.sees_button("Anonymous usage reports: off").await?;
    nothing_is_kept_or_sent(alice, collector).await?;
    anyhow::ensure!(collector.requests().is_empty(), "the press that turned reports off was reported");
    presses_in_settings(alice, "Anonymous usage reports: off").await?;
    alice.sees_button("Anonymous usage reports: on").await?;
    Ok(())
}

/// Alice presses the button `label` of Settings, which may be below the
/// window's edge.
async fn presses_in_settings(alice: &Person, label: &str) -> Result<()> {
    alice.scrolls_to(label).await?;
    alice.clicks(label).await
}

/// Alice turns reports off in Settings, which can't be saved: they are off
/// all the same, though the switch shows what the file says.
async fn turned_off_but_not_saved(alice: &Person, collector: &UsageCollector) -> Result<()> {
    alice.has_settings_that_save(false).await?;
    presses_in_settings(alice, "Anonymous usage reports: on").await?;
    alice
        .sees_that("is told it couldn't be saved", |s| {
            s["settings"]["status"].as_str().is_some_and(|status| status.starts_with("couldn't save"))
        })
        .await?;
    nothing_is_kept_or_sent(alice, collector).await?;
    alice.sees_button("Anonymous usage reports: on").await?;
    alice.has_settings_that_save(true).await
}

/// Alice turns reports off in Settings, whose row leads to the privacy
/// policy, while a report waits for its answer: gives that report.
async fn turned_off_in_settings_mid_send(alice: &Person, collector: &UsageCollector) -> Result<Request> {
    collector.answers(Answer::Withheld);
    let under_way = a_use_is_reported(alice, collector).await?;
    alice.does("settings.open", &[]).await?;
    reads_the_privacy_policy(alice).await?;
    presses_in_settings(alice, "Anonymous usage reports: on").await?;
    alice.sees_button("Anonymous usage reports: off").await?;
    alice.sees_no_usage_kept().await?;
    // The answer, come after all, brings nothing back.
    collector.answers(Answer::Taken);
    nothing_is_kept_or_sent(alice, collector).await?;
    Ok(under_way)
}

async fn reads_the_privacy_policy(alice: &Person) -> Result<()> {
    presses_in_settings(alice, "What is sent, why, and how long it's kept").await?;
    alice
        .sees_that("sees the privacy policy opened in the browser", |s| {
            s["links"]["last"].as_str().is_some_and(|url| url.ends_with("/docs/PRIVACY.md"))
        })
        .await
}

/// Alice turns reports on again in Settings: her next isn't `first`'s
/// install.
async fn turned_on_again_is_a_new_install(alice: &Person, collector: &UsageCollector, first: &Request) -> Result<()> {
    presses_in_settings(alice, "Anonymous usage reports: off").await?;
    alice.sees_button("Anonymous usage reports: on").await?;
    let second = a_use_is_reported(alice, collector).await?;
    anyhow::ensure!(first.report["install"] != second.report["install"], "the ID turned off came back");
    is_the_report_of_her_laptop_alone(alice, &second).await
}

/// Whether `sent` is Alice's report of her app and her laptop, and nothing
/// else.
async fn is_the_report_of_her_laptop_alone(alice: &Person, sent: &Request) -> Result<()> {
    let kept = alice.sees_usage_kept(true).await?;
    let runs = UsageFactsTold::by(&yori_scenario::yori_binary().await?).await?;
    let laptop = reached(Some(&id_with(&sent.report, 1)?), 1, &runs);
    is_the_report_of(sent, &kept["install"], &alice.usage_facts_of_the_app().await?, &[laptop])
}

/// Reports are turned off in `settings.toml`, the app open; the file then
/// missing for a moment, as while it is synced, doesn't turn them on.
async fn turned_off_in_the_file(alice: &Person, collector: &UsageCollector) -> Result<()> {
    alice.leaves_the_usage_setting(UsageSetting::Off).await?;
    nothing_is_kept_or_sent(alice, collector).await?;
    alice.leaves_the_usage_setting(UsageSetting::Missing).await?;
    nothing_is_kept_or_sent(alice, collector).await?;
    alice.leaves_the_usage_setting(UsageSetting::Off).await?;
    nothing_is_kept_or_sent(alice, collector).await
}

/// Reports, on again and one sent, are turned off in `settings.toml` while
/// the app is closed.
async fn turned_off_while_the_app_is_closed(alice: &Person, collector: &UsageCollector) -> Result<()> {
    alice.leaves_the_usage_setting(UsageSetting::On).await?;
    a_use_is_reported(alice, collector).await?;
    alice.sees_usage_kept(true).await?;
    alice.quits_app().await?;
    alice.leaves_the_usage_setting(UsageSetting::Off).await?;
    alice.opens_app().await?;
    nothing_is_kept_or_sent(alice, collector).await
}

/// With the day still unreported, each setting that can't be read sends
/// nothing and keeps the install; every report of the story is counted.
async fn each_unreadable_setting_keeps_the_install(alice: &Person, collector: &UsageCollector) -> Result<()> {
    collector.answers(Answer::Refused);
    alice.leaves_the_usage_setting(UsageSetting::On).await?;
    let refused = a_use_is_reported(alice, collector).await?;
    for unreadable in [UsageSetting::NotASwitch, UsageSetting::HalfSaved, UsageSetting::DanglingLink] {
        an_unreadable_setting_keeps_the_install(alice, collector, unreadable, &refused).await?;
    }
    alice.sees_reports(collector, 7).await?;
    Ok(())
}

/// While `unreadable`, nothing is sent and `refused`'s install is kept;
/// once the file reads again the report comes from it.
async fn an_unreadable_setting_keeps_the_install(
    alice: &Person,
    collector: &UsageCollector,
    unreadable: UsageSetting,
    refused: &Request,
) -> Result<()> {
    let install = &refused.report["install"];
    alice.leaves_the_usage_setting(unreadable).await?;
    alice.uses_the_app_unreported(collector).await?;
    let kept = alice.sees_usage_kept(false).await?;
    anyhow::ensure!(kept["install"] == *install, "{unreadable:?} made a new install");
    alice.leaves_the_usage_setting(UsageSetting::On).await?;
    let again = a_use_is_reported(alice, collector).await?;
    anyhow::ensure!(again.report["install"] == *install, "{unreadable:?} made a new install");
    Ok(())
}

/// S-184: a day of use sends one report, holding exactly the machines a person owns, their sessions, and the system and release each and the app run.
// Alice's laptop owns studio (two sessions), old, whose daemon is a
// release from before usage IDs (one session), and away, whose daemon is
// down; kai-box only shares a session with her. Her app, open and
// untouched, reports nothing and keeps no ID. She presses a key: one
// report, with her laptop, studio, old without an ID, away without
// sessions, nothing of kai-box, and nothing else in it. More use that day
// sends nothing, nor does the app opened again. Bob's app runs with no
// daemon of its own, as on Windows: it reports studio, under the ID
// Alice's reported, and not the machine it is on. Each app says its own
// system and release, and each machine reached what its daemon tells: old,
// from before daemons told their system, its release alone.
#[scenario(id = "S-184", tags = ["app", "network"])]
async fn a_day_of_use_sends_one_report_of_the_machines_a_person_owns(w: &mut World) -> Result<()> {
    let machines = AlicesMachines::set_up(w).await?;
    let collector = UsageCollector::starts().await?;
    let alice = an_untouched_app_reports_nothing(w, &machines, &collector).await?;
    let studios_id = the_first_use_reports_each_owned_machine(&alice, &machines, &collector).await?;
    more_use_that_day_reports_nothing(&alice, &collector).await?;
    with_no_daemon_only_owned_machines_are_reported(w, &machines, &studios_id, &collector).await
}

/// The machines of S-184: Alice's laptop, those it owns, and kai-box,
/// which only shares a session with her.
struct AlicesMachines {
    laptop: Machine,
    studio: Machine,
    old: Machine,
    away: Machine,
    kai_box: Machine,
    /// What each machine's daemon tells of itself, but old's.
    runs: UsageFactsTold,
    old_runs: UsageFactsTold,
}

impl AlicesMachines {
    async fn set_up(w: &mut World) -> Result<AlicesMachines> {
        let machines = AlicesMachines::start(w).await?;
        machines.are_paired_and_running(w).await?;
        machines.kai_shares_a_session(w).await?;
        machines.away.daemon_crashes().await?;
        Ok(machines)
    }

    /// Each with its daemon, old's from before usage IDs, and nothing on it.
    async fn start(w: &mut World) -> Result<AlicesMachines> {
        let before_ids = release_before_usage_ids().await?;
        Ok(AlicesMachines {
            laptop: w.machine("laptop").await?,
            studio: w.machine("studio").await?,
            old: w.machine("old").running(&before_ids).await?,
            away: w.machine("away").await?,
            kai_box: w.machine("kai-box").await?,
            runs: UsageFactsTold::by(&yori_scenario::yori_binary().await?).await?,
            old_runs: UsageFactsTold::by(&before_ids).await?,
        })
    }

    /// The laptop owns studio, with two sessions, old, with one, and away.
    async fn are_paired_and_running(&self, w: &mut World) -> Result<()> {
        for machine in [&self.studio, &self.old, &self.away] {
            w.pairs(&self.laptop, machine).await?;
        }
        let at_studio = w.person("sam").owner_on(&self.studio).await?;
        at_studio.start(&self.studio, "api", Program::Shell).await?;
        at_studio.start(&self.studio, "web", Program::Shell).await?;
        let at_old = w.person("lee").owner_on(&self.old).await?;
        at_old.start(&self.old, "logs", Program::Shell).await?;
        Ok(())
    }

    async fn kai_shares_a_session(&self, w: &mut World) -> Result<()> {
        let kai = w.person("kai").owner_on(&self.kai_box).await?;
        let pair = kai.start(&self.kai_box, "pair", Program::Shell).await?;
        let invite = kai.invites(&pair, Role::Viewer).await?;
        w.person("alice").cli().on(&self.laptop).joins_with(&invite, &pair).await?;
        Ok(())
    }
}

/// Alice's app, open and showing every machine, but not used.
async fn an_untouched_app_reports_nothing(
    w: &mut World,
    machines: &AlicesMachines,
    collector: &UsageCollector,
) -> Result<Person> {
    let alice = w.person("alice").on(&machines.laptop).app().await?;
    alice.reports_usage_to(collector)?;
    alice.leaves_the_usage_setting(UsageSetting::On).await?;
    alice.opens_app().await?;
    for machine in [&machines.studio, &machines.old, &machines.kai_box] {
        alice.sees_machine(machine, MachineState::Direct).await?;
    }
    let says_offline_within = yori_proto::timers::get().handshake_time + CHECK_TIMEOUT;
    alice.sees_machine(&machines.away, MachineState::Offline).within(says_offline_within).await?;
    alice.sees_no_usage_kept().await?;
    anyhow::ensure!(collector.requests().is_empty(), "an untouched app reported");
    Ok(alice)
}

/// Alice's first use sends one report, of exactly the machines she owns:
/// gives the ID studio is reported under.
async fn the_first_use_reports_each_owned_machine(
    alice: &Person,
    machines: &AlicesMachines,
    collector: &UsageCollector,
) -> Result<Value> {
    let sent = a_use_is_reported(alice, collector).await?;
    let kept = alice.sees_usage_kept(true).await?;
    let studios_id = id_with(&sent.report, 2)?;
    let laptop = reached(Some(&id_with(&sent.report, 1)?), 1, &machines.runs);
    let studio = reached(Some(&studios_id), 2, &machines.runs);
    let (old, away) = (reached(None, 1, &machines.old_runs), json!({}));
    is_the_report_of(&sent, &kept["install"], &alice.usage_facts_of_the_app().await?, &[laptop, studio, old, away])?;
    Ok(studios_id)
}

async fn more_use_that_day_reports_nothing(alice: &Person, collector: &UsageCollector) -> Result<()> {
    alice.uses_the_app_unreported(collector).await?;
    alice.quits_app().await?;
    alice.opens_app().await?;
    alice.uses_the_app_unreported(collector).await
}

/// Bob's first use, with no daemon at his desk, sends one report: of
/// studio, under the ID Alice's had, and not of the desk.
async fn with_no_daemon_only_owned_machines_are_reported(
    w: &mut World,
    machines: &AlicesMachines,
    studios_id: &Value,
    collector: &UsageCollector,
) -> Result<()> {
    let bob = bobs_app_runs_without_a_daemon(w, &machines.studio, collector).await?;
    let sent = a_use_is_reported(&bob, collector).await?;
    let kept = bob.sees_usage_kept(true).await?;
    let studio = reached(Some(studios_id), 2, &machines.runs);
    is_the_report_of(&sent, &kept["install"], &bob.usage_facts_of_the_app().await?, &[studio])?;
    bob.sees_reports(collector, 2).await?;
    Ok(())
}

/// Bob's app at a desk with no daemon, an owner of `studio`.
async fn bobs_app_runs_without_a_daemon(w: &mut World, studio: &Machine, collector: &UsageCollector) -> Result<Person> {
    let desk = w.machine("desk").await?;
    w.pairs(&desk, studio).await?;
    // The app takes its machine's home for its own, so no daemon may hold it.
    desk.daemon_crashes().await?;
    let bob = w.person("bob").on(&desk).app().await?;
    bob.reports_usage_to(collector)?;
    bob.runs_without_a_daemon()?;
    bob.leaves_the_usage_setting(UsageSetting::On).await?;
    bob.opens_app().await?;
    bob.sees_machine(studio, MachineState::Direct).await?;
    Ok(bob)
}

/// A machine reached, as a report has it: one that told `id`, if any, with
/// `sessions` and what its daemon `runs`.
fn reached(id: Option<&Value>, sessions: u64, runs: &UsageFactsTold) -> Value {
    let mut machine = json!({ "sessions": sessions });
    if let Some(id) = id {
        machine["id"] = id.clone();
    }
    running(machine, runs)
}

/// `entry` with the system and the release of what it `runs`, where told.
fn running(mut entry: Value, runs: &UsageFactsTold) -> Value {
    if let Some(system) = runs.system {
        entry["system"] = system.into();
    }
    if let Some(release) = &runs.release {
        entry["version"] = release.as_str().into();
    }
    entry
}

/// Whether `sent` is `install`'s report, posted where reports go, of what its
/// app `runs` and exactly `machines`, in any order, and nothing else.
fn is_the_report_of(sent: &Request, install: &Value, runs: &UsageFactsTold, machines: &[Value]) -> Result<()> {
    anyhow::ensure!(sent.head.starts_with("post /v2/report http/1.1\r\n"), "{}", sent.head);
    anyhow::ensure!(sent.head.contains("\r\nuser-agent: yori\r\n"), "{}", sent.head);
    let in_order = |machines: &[Value]| {
        let mut machines = machines.to_vec();
        machines.sort_by_key(Value::to_string);
        machines
    };
    let expected = running(json!({ "install": install, "machines": in_order(machines) }), runs);
    let mut report = sent.report.clone();
    report["machines"] = in_order(report["machines"].as_array().context("no machines")?).into();
    anyhow::ensure!(report == expected, "the report is {report}, not {expected}");
    Ok(())
}

/// The usage ID of the machine `report` gives one and `sessions` sessions.
fn id_with(report: &Value, sessions: u64) -> Result<Value> {
    let machine = report["machines"]
        .as_array()
        .and_then(|machines| machines.iter().find(|m| m["id"].is_string() && m["sessions"] == sessions));
    machine.map(|m| m["id"].clone()).with_context(|| format!("no machine has an ID and {sessions} sessions: {report}"))
}
