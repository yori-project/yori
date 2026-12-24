# Design T9f.4: systems and versions in the usage report

Gate: [M9f](../gates/M9f.md) · Status: **Draft** (2026-12-24)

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
older client ignores it. `Client::usage_id()` becomes
`Client::usage_facts()`, giving the ID, or none, and the system, or none;
a word that isn't one of the three is taken as none.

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
- A machine's `version` is the release its daemon says it is on connecting,
  which the app already shows. The app's is its own.
- Any of the four is left out when it isn't known. A machine that wasn't
  reached has neither.
- The `User-Agent` stays `yori`.

The collector takes `/v1/report` exactly as before, and `/v2/report` as
above: `400` for a `system` that isn't one of the three words, or a
`version` that isn't three numbers of at most five digits joined by dots.
Both routes store one kind of record and share one rate limit. An install
that changes route within a day still has one record, the last to arrive.

## Totals

Each period adds, for installs and for machines, how many ran each system
and each release, and how many said none. An install or a machine counts
once, under the last it said in the period. A machine reported by two
installs counts once, under the later record. Machines without an ID count
from each install's last report. Releases are listed newest first; past 20
the rest are added up as "other", since anyone can send made-up ones.

Totals stored before this have none of it and stay as they are.

## Transitions

1. The collector with both routes is deployed and checked, before any app
   that sends to `/v2` is tagged.
2. The daemon and client are released, then the app with its new privacy
   policy. Its release notes say what was added.
3. `/v1` stays while any release that sends to it is still in use.

## How it fails

- **The collector is rolled back:** `/v2` answers `404`, a failed report,
  tried again that day and then dropped.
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
  unknown word and an unreached machine. S-184 checks the whole report.
- The release check looks for the `/v2` address, and still refuses a
  release without the privacy policy.

## Questions for the owner

None. The owner asked for the system and the versions on 2026-12-24.

## Review

Not yet.
