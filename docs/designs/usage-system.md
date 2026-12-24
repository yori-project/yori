# Design T9f.4: systems and versions in the usage report

Gate: [M9f](../gates/M9f.md) · Status: **Reviewed** (2026-12-24)

The daily report also says which system the app and each machine run, and
which release of Yori. It adds to [usage-report.md](usage-report.md),
[usage-collector.md](usage-collector.md) and the daemon's usage ID design,
whose promises all still hold.

## Promises

1. A system is one of three words: `macos`, `linux`, `windows`. Never its
   version, distribution, processor or the machine's model.
2. A version is a published release's number, `0.1.31`. A build that isn't
   a release's says none, so a commit is never sent.
3. Nothing new is asked of a machine unless a report is due, and only of
   machines the person owns.
4. An app that sends them comes with the privacy policy that lists them.
   Releases before it send what their own policy said, and still count.
5. The totals say how many apps and machines run each system and release.

## State

| Who | What | Where | Written | Forgotten | Bound |
|---|---|---|---|---|---|
| Collector | An install's and its machines' systems and releases, in the day's record | Firestore `reports` | with the report | with the record, 90 days after its day | two short words for each |
| Collector | How many of each, in the totals | Firestore `totals` | by `totals` | never | three systems, 20 releases and the rest together |

The app and the daemon keep nothing new.

## Messages

**Daemon to an owner's client.** `UsageIdReport` gains
`optional string system = 2`: the system the daemon was built for, told
even when it can't keep an ID. A daemon before 0.1.31 leaves it out. An
older client ignores it. The client crate gains `Client::usage_facts()`,
giving the ID, or none, and the system, or none; a word that isn't one of
the three is taken as none. `Client::usage_id()` stays as it is, since
published versions of the app are built on it.

**App to collector.** `POST /v2/report`:

```json
{
  "install": "9f2c…32 hex digits",
  "system": "macos",
  "version": "0.1.31",
  "machines": [
    { "id": "41ab…32 hex digits", "sessions": 3, "system": "linux", "version": "0.1.31" },
    { "id": "c07d…32 hex digits" }
  ]
}
```

- The app's `system` is the one it was built for. A machine's is what its
  daemon said; this computer's too.
- A machine's `version` is the release its daemon said on this connection
  (never the last one known), and only when that build is a release. The
  app's is its own, never one a test gives it.
- The app sends only a version the collector takes: three numbers of at
  most five digits joined by dots. Any other is left out, so one odd daemon
  can't have the whole report refused.
- Any of the four is left out when it isn't known. A machine that wasn't
  reached has neither. One that connected a moment ago may lack its version.
- The `User-Agent` stays `yori`.

The collector takes `/v1/report` exactly as before, and `/v2/report` as
above: `400` for a `system` that isn't one of the three words, or a
`version` that isn't three numbers of at most five digits joined by dots.
Both routes store one kind of record and share one rate limit. An install
that changes route within a day still has one record, the last to arrive.

## Totals

Each period adds, for installs and for machines, how many ran each system
and each release, and how many said none.

- An install counts under its last record of the period.
- A machine with an ID counts once. Its version is the one in the last
  record that reached it (has `sessions`), or none if that says none: a
  local build after a release is a local build. Its system is the last one
  any record says. Of two records for the same day, the one of the higher
  install ID is the later, so the answer is always the same.
- Machines without an ID count from each install's last record.
- The 20 releases with the most are listed, newest first, and the rest are
  added up as "other". By count and not by age, so made-up releases can't
  push the real ones out.

Totals stored before this have none of it and stay as they are.

## Transitions

1. The collector's two parts are deployed together from one image and
   checked, before any app that sends to `/v2` is tagged.
2. The daemon and client are released, then the app with its new privacy
   policy. Its release notes say what was added. Every release opens the
   policy on `main`, so it says from which release the additions are sent
   and that earlier ones send neither.
3. `/v1` stays while any release that sends to it is still in use.

## How it fails

- **The collector is rolled back:** `/v2` answers `404`, a failed report,
  tried again that day and then dropped. `totals` before this can't read
  a record that has the new fields, so it is never rolled back past this
  while one is kept.
- **An old daemon, or one answering late:** the machine is sent without a
  system. It is still counted.
- **A hostile daemon:** it can say another of the three words, or another
  release number. It can't put text of its own in a report: the app sends
  only the three words and a version it could read as three numbers.
- **Few people on a system or release:** someone who can read the records
  (the owner alone) could tell a known person's install by a rare
  combination. Accepted: the records already hold random IDs, are deleted
  after 90 days, and nobody else reads them.

## Tests

- Collector: each route takes its own shape and refuses the other's new
  fields, bad words and bad versions, storing nothing. Totals over records
  of both kinds, an update within a period, a machine two installs report,
  and more than 20 releases.
- Daemon: an owner is told the system, with and without an ID; a member is
  refused. The older golden bytes are unchanged.
- App: what a report holds for a release, a local build, an old daemon, an
  unknown word, a version of six digits and an unreached machine. S-184 checks the whole report.
- The release check looks for the `/v2` address, and still refuses a
  release without the privacy policy.

## Questions for the owner

None. The owner asked for the system and the versions on 2026-12-24.

## Review

Independent review, 2026-12-24. One machine with an odd version would have
had the whole report refused; two installs' word about one machine, and a
missing version, had no one answer; made-up releases could hide the real
ones; an older `totals` can't read the new records; a published client call
would have gone; an unreached machine would have been given its last known
release; and the policy is read by older releases too. All fixed above. The
author checked the changes.
