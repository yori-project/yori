# Design T9f.1: the daily report

Gate: [M9f](../gates/M9f.md) · Status: **Reviewed** (2026-12-23)

On each UTC day the app is used, it sends one small anonymous report to
Yori's collector ([its design](usage-collector.md)), unless turned off.

## Promises

1. With `usage_reports = false` nothing is sent, no usage ID is kept or
   asked of a daemon, and the collector's host is never contacted.
2. `usage_reports` is on by default. While it can't be known, nothing is
   sent: a value that isn't `true` or `false`, a `settings.toml` that can't
   be read or isn't TOML, or a link to a file that isn't there. This differs
   from the other settings, which keep what applied before. Unknown isn't
   off: the usage ID is kept, so a file caught half saved doesn't make a new
   install.
3. A report holds what "Messages" lists and nothing else. The setting's row
   says so in words and links to the privacy policy.
4. Only builds made by the release workflow can report. Any other build has
   no collector address in it.
5. A day of use is one with a key press or click in one of the app's
   windows. Being open isn't use.
6. An install counts once a day however often it sends: the collector keeps
   the last report for an install and day.
7. Reporting never delays the window, never shows an error, and never keeps
   the app from quitting.

## State

| Who | What | Where | Written | Forgotten | Bound |
|---|---|---|---|---|---|
| App | The install's usage ID: 16 random bytes | `usage.json` in `YORI_APP_HOME` | at the first report, before it is sent | the file is deleted while the setting is off | one |
| App | The last usage ID each owned machine told, by the app's machine id | `usage.json` | when a report asks for it | when the machine is no longer listed, or with the file | the machines listed |
| App | The UTC day last reported | `usage.json` | after the collector accepts a report | with the file | one date |
| App | Whether it was used today | memory | at the first key press or click of the day | at the next UTC day | one date |

`usage.json` has a format number, is private to the user (0600) and is
written atomically. One that can't be read is replaced, so the install then
counts as a new one.

## Messages

`POST /v1/report` over HTTPS, JSON:

```json
{
  "install": "9f2c…32 hex digits",
  "machines": [
    { "id": "41ab…32 hex digits", "sessions": 3 },
    { "id": "c07d…32 hex digits" },
    { "sessions": 12 }
  ]
}
```

- `machines` has one entry for each machine the person owns: this one and
  those paired as an owner. A machine shared with them is left out, and so
  is this one where it runs no daemon (always on Windows): the sidebar's
  own list, `visible_owned`.
- No `sessions`: the machine wasn't reached. No `id`: its daemon never told
  one (too old, or never reached).
- `sessions` counts every session the machine lists.
- At most 256 machines are sent.
- The app sends no version, OS or date. The collector uses its own clock.
- The `User-Agent` is `yori`, with no version.

`204` means accepted. Anything else is a failure. Redirects aren't
followed.

## Transitions

1. First key press or click of a UTC day, with reporting on and the day not
   yet reported: ask each owned machine the app is connected to for its
   usage ID, and wait for those still being dialed, at most 60 seconds. The
   app connects to 32 machines at most; the rest report as not reached.
2. No usage ID yet: make one and write it only if there is no file
   (**to disk**), then read back what is there.
3. The UTC day has changed since step 1: drop the report.
4. Send, with a 15 second limit, on a thread of its own.
5. Accepted: write the day (**to disk**), unless the setting has changed
   since step 1. Failed: try again after 15 minutes, then every hour while
   the app is open that day. A day that ended unreported is dropped.
6. The setting goes off, in the app or in the file: stop any wait, ignore
   the result of any send, delete `usage.json`. A report already on the wire
   can't be recalled.
7. Every start with the setting off deletes `usage.json` if it is there, so
   turning it off while the app is closed, or a delete that failed, is
   caught up with.
8. The setting goes on again: step 1 at the next key press or click, with a
   new ID.

The deciding part (is a report due, and what does it hold) is a pure
function of the setting, the saved state, the clock and the machine list.
Sending and files sit behind it.

## Where it goes in the app

- The setting: a row in `model/settings`, a switch in the settings tab, and
  the fail-closed rule of promise 2.
- The address: `option_env!("YORI_USAGE_COLLECTOR")`, set only for
  tags by `desktop-builds.yml`, which builds the app for every platform it
  ships on. Builds with the `harness` feature read it from the
  environment instead, and only a loopback address, for scenarios.
- HTTPS: `ureq` and `rustls`, already used for panels, become dependencies
  on every target the app ships for, not only the two panels support.

## The privacy policy

`docs/PRIVACY.md` in this repository, written with this task: what is sent,
why, what is stored and for how long (the time a report arrived included),
who can read it, and how to turn it off. The setting's row, the README and
the website link to it. The release check refuses a build that has a
collector address while that file or the README's link is missing. The
website's link is published with the release, and is on its checklist.

## How it fails

- **Killed after sending, before the day is written:** sent again at the
  next start; the collector replaces the first (promise 6).
- **Killed after making the ID, before sending:** the same ID is used next
  time.
- **`usage.json` can't be written:** nothing is sent, so an ID that changes
  at every start is never reported.
- **The network or collector is down:** retried as step 4, silently.
- **Two copies of the app with one app home:** only one can make
  the file, so both send the same install ID; the last report of the day
  counts.
- **An older daemon:** its machine is counted without an ID.
- **A send that crosses midnight:** counts for the day it arrives. Accepted.
- **A hostile collector or network:** the reply's status is read and its
  body ignored. TLS is checked against the system's roots.
- **Off and on again in one day:** that install counts twice that day.
  Accepted: keeping the old ID would break promise 1.

## Tests

- S-183: off in Settings, off in the file and off while the app was closed
  each send nothing to a loopback collector and leave no `usage.json`. An
  unreadable value, a broken file and a dangling link send nothing and keep
  it. Turning off while a send is under way leaves no file.
- S-184: a day of use sends one report with exactly the fields above, for an
  owned machine reached, one not reached, one with an old daemon, and none
  for a shared one, nor for this one in remote-only mode. An untouched open app sends nothing.
- Unit tests for what is due across a UTC midnight, a failure and a restart.
- The release check: a non-release build holds no collector address, and a
  release build is refused without the privacy policy.

## Questions for the owner

None.

## Review

Independent review, 2026-12-23. It found that a half-saved settings file
would have made a new install, a dangling settings link would have turned
reporting on, a send under way could bring back a deleted ID, Windows would
have reported a machine that isn't there, and no design covered the privacy
policy. All fixed above, with midnight, file permissions, two copies' first
use and the machines never dialed. The author checked the changes.
