# Design T9f.2: the usage collector

Gate: [M9f](../gates/M9f.md) · Status: **Reviewed** (2026-12-23)

A small private service that takes the app's daily reports
([usage-report.md](usage-report.md)) and turns them into totals.

## Promises

1. It stores a report's fields and when it arrived, and nothing else about
   the sender: no address, no headers. The time is there because the store
   stamps every record; only the day is used.
2. No log it or its host keeps holds a sender's address.
3. A report expires 90 days after its day. The host typically deletes it
   within a day of that. No backup is made. Totals are kept.
4. One install counts once a day: a later report that day replaces the
   earlier.
5. Nothing it stores can be read over the public address. Only the owner's
   cloud account reads records and totals.
6. Its code is public.

## Shape

One Rust program in a repository of its own, `yori-usage`, with two parts:

- **`collect`**: the web service. `POST /v2/report` is its only route, beside
  `POST /v1/report` for the releases before 0.1.31.
- **`totals`**: a job, started once a day by the host's scheduler or by the
  owner. It has no public address. It computes the totals of finished days, stores them and prints them.

It runs on Google Cloud Run, with Firestore for storage, in a cloud project
of its own, apart from the relays, so neither's access reaches the other.
The project is `yori-usage-prod`. The infrastructure is OpenTofu in
`yori-infra`. The app uses the address
Cloud Run gives the service, because Yori has no domain yet. Moving it later
takes an app release, and older releases then stop being counted.

## State

| What | Where | Written | Forgotten | Bound |
|---|---|---|---|---|
| A record: day, install ID, machine IDs, session counts, the install's and its machines' systems and releases, and the time it expires | Firestore `reports/<day>-<install>` | when a report is accepted | 90 days after its day, by Firestore's expiry | one per install and day |
| Totals of a day, a week (Monday to Sunday) and a month | Firestore `totals/<period>` | by `totals`, once the period has ended | never | about 430 a year |
| Each address's recent reports, for the rate limit | memory, one instance; IPv6 addresses by their /64 | on each request | after an hour, or a restart | 100,000 addresses, the oldest dropped |

## Totals

For each period:

- **Installs**: distinct install IDs.
- **People, estimated**: installs joined when they reported the same machine
  ID, then the groups counted.
- **Machines**: distinct machine IDs, and apart from them the entries
  without an ID in each install's last report of the period, added up. The
  last, so a machine that gained an ID meanwhile isn't counted twice.
- **Machines per person** and **sessions per machine**: each as a spread
  (0, 1, 2, 3 to 5, 6 to 10, 11 to 20, more) and a median. A machine's
  sessions are its highest count in the period; one never reached is left
  out.
- **Systems and releases**: how many installs and machines ran each, as
  [usage-system.md](usage-system.md) counts them.
- **Came back**: of the installs in the period before, how many are in this
  one.

Computing a period again gives the same totals while its records are there.
A period with a day more than 90 days ago is never computed, whatever
records are still there: expired ones stay readable until deleted.

## Messages

`POST /v2/report`, as the app's design says, and `POST /v1/report`, the same
without a `system` or `version` anywhere. Accepted: `204`. Refused,
storing nothing: `400` for a body that isn't exactly that shape (an unknown
field too), `413` over 32 KiB, `429` over 300 reports an hour from one
address. The address is the one Google's front end adds to
`X-Forwarded-For`, never one the sender wrote there; which entry that is
must be confirmed with a forged header before anything relies on it. A session count is a whole number up to 100,000, and at most 256
machines are taken. New fields come with a new route, as `/v2` did, never quietly.

## How it fails

- **Killed before the write:** no `204` was sent, so the app sends again.
- **The same report twice, or two at once:** one record, the last to arrive.
- **`totals` misses a day:** the next run computes every finished period
  that has none and still has its records.
- **False reports:** anyone can send them. The rate limit slows one address,
  not many. An office or carrier sharing one address with more than 300
  reports an hour loses the rest until they retry. Totals are estimates, and `totals` prints the count of new
  installs a day so a flood shows.
- **A flood:** one instance (the host may briefly run a second), a £10
  monthly budget alert, and refused
  requests cost no storage. Real reports may be lost meanwhile.
- **Request logs:** Cloud Run logs each request with its address by default.
  An exclusion on the project's log sink drops them, and the deployment is
  checked by sending a report and searching the logs and
  traces for the sender's address.
- **Someone reads the store:** they see random IDs, counts, systems and releases. Someone who
  also has a machine's home or an app's home could match its ID.

## Tests

- After a report the store holds exactly its fields, its day and its expiry; the program's
  log holds no address.
- Every refusal above stores nothing.
- Two reports from an install in a day count once; two installs sharing a
  machine are one person and one machine.
- A forged `X-Forwarded-For` doesn't move a sender to another limit.
- Totals from a fixed set of records, a machine gaining an ID included, including across a month's end.
- After deployment, by hand: promises 2, 3 (the expiry rule is on) and 5.

## Questions for the owner

1. **Creating things outside this repository:** the public repository
   `yori-usage`, and a new cloud project on the existing billing account
   with a budget alert. Recommended as above. The alternative is the relays'
   cloud project: one fewer to run, but its deployer could then read
   reports. Also in the gate's Open during build, as T9f.2-1.
   **Answered:** as recommended (owner, 2026-12-23). Both were made that day.

## Review

Independent review, 2026-12-23. Machines would have been counted twice when
their daemon gained an ID, the rate limit would have refused whole offices,
the store keeps a report's time, and expired records stay readable: all
fixed above. `totals` became a job, so the public service has one route.
Which `X-Forwarded-For` entry to trust, and whether traces hold an address,
couldn't be confirmed from the documentation: both are tested at deployment.
The author checked the changes.
