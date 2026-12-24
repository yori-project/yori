# Gate M9f: Anonymous usage counts

Status: **Locked** (2026-12-23)
Owner sign-off: _(at the end of the stage)_

See [../stage-gates.md](../stage-gates.md) for how gates work.

## Goal

The owner can see how many people actively use the app, how many machines
they have and how many sessions each machine has, without learning who
anyone is.

## In scope

- T9f.1 The app's daily report, its consent and its setting.
- T9f.2 The counter service that turns reports into totals.
- T9f.4 The system and Yori release of the app and of each machine, in the
  report and the totals.
- The daemon's part, a random usage ID for each machine and its system, is
  asked of its repository and has its own gate there.

## Explicitly out

- Any identifier that means something elsewhere: names, addresses, device
  keys or anything made from them, session IDs.
- Paths, agents, commands, content, crash reports.
- Downloads: the releases' host already counts them.
- Reports from the daemon or the command line: only the app reports.

## Questions

### Q1. Does the app ask first?

D13 said usage reporting is off until the user turns it on.

- **Proposal:** Ask once, with Share and No thanks.
- **Alternatives:** A) On by default with a visible notice and an off
  switch: totals much closer to the truth, but it reverses D13. B) Off,
  with only a Settings switch: almost nobody would find it.
- **Owner's answer:** A, on by default with a setting to turn it off
  (2026-12-23). D35 replaces D13. No notice: the README says what is sent
  and how to turn it off, and so does the setting itself.
  A setting that can't be read counts as off.
- **Proven by:** S-183

### Q2. What does a report hold?

- **Proposal:** The install's random usage ID, and one entry for each
  machine the person owns: the machine's random usage ID and its number of
  sessions, or "not reached". Each ID is made at random for this purpose
  and used for nothing else. The install's is made with its first report
  and deleted when reporting is turned off.
- **Alternatives:** No IDs, only marks for the first use of a day, week and
  month: machines owned from two installs are counted twice.
- **Owner's answer:** Random IDs are fine for matching (2026-12-23). The
  rest: recommendation taken with the lock.
- **Proven by:** S-184

### Q3. How are duplicates matched?

- **Proposal:** Each machine's daemon makes one random usage ID and tells
  it to the machine's owners, so every install reports the same one and the
  machine counts once. Installs that own a machine in common count as one
  person, which is an estimate: two people who both own a server look like
  one. Machines where the person is only a member of a session are left out,
  because that machine's owner reports it. A machine whose daemon is too old
  to have an ID is counted without matching.
- **Alternatives:** A) A hash of the machine's device key: no daemon change,
  but anyone who already knows the key can work out the ID and find that
  machine's reports. B) Only an install ID: installs match over time, but
  their shared machines don't.
- **Owner's answer:** Matching by ID is wanted (2026-12-23). The rest:
  recommendation taken with the lock.
- **Proven by:** S-184

### Q4. What is active use, and when is it reported?

- **Proposal:** The first key press or click in the app on a UTC day. An
  app left open and untouched isn't active. The report waits up to a minute
  for machines to answer. A failed report is tried again later that day,
  never shown as an error and never delays the app.
- **Alternatives:** Every start of the app: misses an app kept open for
  days, and counts one that starts at login and is never used.
- **Owner's answer:** Recommendation taken with the lock (2026-12-23).
- **Proven by:** S-184

### Q5. What does the service keep?

- **Proposal:** One record for each install and day (its usage ID, the
  machines' usage IDs and their session counts), deleted after 90 days.
  Daily, weekly and monthly totals are kept. Addresses are never stored,
  which includes turning off the host's own request logs. Anyone can send
  false reports to an open address, so the service limits each address's
  rate in memory and the totals are estimates. Its code is public, so the
  promise can be checked.
- **Alternatives:** A) A hosted analytics product: less to run, but another
  company receives the reports. B) Keep records for ever: longer histories
  for each install, with no use named for them.
- **Owner's answer:** Recommendation taken with the lock (2026-12-23).
- **Proven by:** the service's own tests: records are gone after 90 days,
  and neither its store nor its logs hold an address

### Q6. Who sees the totals?

- **Proposal:** The owner only, to begin with.
- **Alternatives:** A public page: open about what is collected, but small
  early numbers and any false reports are public too.
- **Owner's answer:** Private. What to share publicly is chosen later
  (2026-12-23).
- **Proven by:** owner demo

## Acceptance

The stage is done when all of these hold:

- [ ] Each task's design in `docs/designs/` reviewed before it was built
- [ ] Scenarios pass (`--json` report attached):
      S-183 (nothing is sent once turned off, or while the setting can't
      be read) and S-184 (one report a day of use, holding exactly what
      the setting says, with the right machines and sessions)
- [ ] Test and development builds never report to the real service
- [ ] Docs updated: product.md's glossary, client.md, scenarios.md
- [ ] A privacy policy says what is sent, why, how long it is kept and how
      to turn it off. It is linked from the README and the setting, and
      published with the first release that can report, not after it
- [ ] A machine reported by two installs is counted once
- [ ] Owner demo: a report leaves a scratch app and the totals change

## Open during build

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|
| T9f.2-1 | May the public repository `yori-usage` and a new cloud project for the collector be created? | A project of its own, on the existing billing account with a budget alert (recommended): the relays' deployer can't read reports. Or the relays' project: one fewer to run. | Nothing | T9f.2's design / 2026-12-23 | Yes to both, as recommended (2026-12-23). |

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
| Q1 | The README and the website say what is sent | The README and the setting do | 2026-12-23 | The owner doesn't want it on the website |
| Q3, Q5 | A report holds random IDs and session counts | It also says the system (macOS, Linux or Windows) and Yori release of the app and of each machine, from 0.1.31 ([design](../designs/usage-system.md)) | 2026-12-24 | The owner wants to see which systems and releases are in use |
