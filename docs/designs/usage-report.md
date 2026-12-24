# Design T9f.1: the daily report

Gate: [M9f](../gates/M9f.md) · Status: **Built** (2026-12-23)

On each UTC day the app is used, it sends one small anonymous report to
Yori's collector ([its design](usage-collector.md)), unless turned off.

## Promises

1. With `usage_reports = false` nothing is sent, no usage ID is kept or
   asked of a daemon, and the collector's host is never contacted. The
   settings tab's switch counts from the press, before it is saved. Only a
   report whose connection is being made or used by then is excepted.
2. `usage_reports` is on by default. While it can't be known, nothing is
   sent: a value that isn't `true` or `false`, a `settings.toml` that can't
   be read or isn't TOML, or a link to a file that isn't there. This differs
   from the other settings, which keep what applied before. Unknown isn't
   off: the usage ID is kept, so a file caught half saved doesn't make a new
   install. A missing file, or one without the setting, is unknown too until
   a read 10 seconds or more after the first still finds that: a file being
   saved, synced or checked out is missing or cut short for a moment. `true`
   and `false` apply at once.
3. A report holds what "Messages" lists and nothing else. The setting's row
   says so in words and links to the privacy policy.
4. Only builds made by the release workflow can report. Any other build has
   no collector address in it.
5. A day of use is one with a key press or click in one of the app's
   windows, from the window system, while reports are on. Being open isn't
   use, nor is what a program sends through the automation socket.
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
| App | The consent: the setting, and how often it changed | memory, shared by the window and the sending threads | when the switch goes off, or the file is read | with the app | one |
| App | Since when `settings.toml` has said nothing of the setting | memory | at the first read that finds nothing | at a read that finds something | one time |

`usage.json` has a format number, is private to the user (0600) and is
written atomically. One that can't be read is replaced, so the install then
counts as a new one.

## Messages

`POST /v2/report` over HTTPS, JSON:

```json
{
  "install": "9f2c…32 hex digits",
  "system": "macos",
  "version": "0.1.31",
  "machines": [
    { "id": "41ab…32 hex digits", "sessions": 3, "system": "linux", "version": "0.1.31" },
    { "id": "c07d…32 hex digits" },
    { "sessions": 12 }
  ]
}
```

- `machines` has one entry for each machine the person owns: this one and
  those paired as an owner. A machine shared with them is left out, and so
  is this one where it runs no daemon (always on Windows) or its daemon is
  unavailable: the sidebar's own list, `visible_owned`, less the latter.
- No `sessions`: the machine wasn't reached. No `id`: its daemon never told
  one (too old, or never reached).
- `sessions` counts every session the machine lists.
- At most 256 machines are sent.
- `system` and `version`, the app's and each machine's:
  [usage-system.md](usage-system.md) says what they hold and when they are
  left out. Releases before 0.1.31 send neither, to `/v1/report`.
- The app sends no date. The collector uses its own clock.
- The `User-Agent` is `yori`, with no version.

`204` means accepted. Anything else is a failure. Redirects aren't
followed.

## Transitions

1. First key press or click of a UTC day, with reporting on and the day not
   yet reported, once what was pressed has done its work: wait for the list
   of machines to be read, however long the daemon takes to connect. Then
   ask each owned machine the app is connected to for its usage ID, and wait
   for those still being dialed, at most 60 seconds. The app connects to 32
   machines at most; the rest report as not reached.
2. No usage ID yet: make one and write it only if there is no file
   (**to disk**), then read back what is there.
3. The UTC day has changed since step 1: drop the report.
4. Send, with a 15 second limit, on a thread of its own. The consent step 1
   began with is checked, not through any queue, before anything is written,
   and once the certificates are loaded: before the address is looked up, and
   again right before connecting.
5. Accepted: write the day (**to disk**), unless the setting has changed
   since step 1. Failed: try again after 15 minutes, then every hour while
   the app is open that day. A day that ended unreported is dropped.
6. The setting goes off, in the app or in the file: withdraw the consent,
   stop any wait, ignore the result of any send, delete `usage.json`. A
   report whose connection is being made or used can't be recalled. In the app this comes before
   the save, and no read of the file from before the save undoes it.
7. Every start with the setting off deletes `usage.json` if it is there, so
   turning it off while the app is closed, or a delete that failed, is
   caught up with.
8. The setting goes on again: step 1 at the next key press or click, with a
   new ID. The switch writes `true`, so it is on at once, not left out.
9. The file says nothing of the setting: read it again after 10 seconds, and
   it is on if it still says nothing. No one has to do anything.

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
who can read it, and how to turn it off. The setting's row and the README
link to it. The release check refuses a build that has a collector address
while that file or the README's link is missing.

## How it fails

- **Killed after sending, before the day is written:** sent again at the
  next start; the collector replaces the first (promise 6).
- **Killed after making the ID, before sending:** the same ID is used next
  time.
- **`usage.json` can't be written:** nothing is sent, so an ID that changes
  at every start is never reported.
- **The network or collector is down:** retried as step 5, silently.
- **Turning off can't be saved:** reports stay off until the settings are
  next read, and the switch shows what the file says.
- **`settings.toml` is missing or cut short for longer than 10 seconds:** a
  file that says nothing for that long counts as one that says nothing.
  Accepted: it can't be told from a new person's.
- **The daemon never connects that day:** nothing is sent, and the day isn't
  used up. Where no daemon ever runs, the list is read without one.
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
  it. Turning off while a send is under way leaves no file. With nothing in
  the file reports come on by themselves; the day's first press, turning them
  off, sends nothing, saved or not; a file missing for a moment doesn't turn them on.
- S-184: a day of use sends one report with exactly the fields above, for an
  owned machine reached, one not reached, one with an old daemon, and none
  for a shared one, nor for this one in remote-only mode. An untouched open app sends nothing.
- Unit tests for what is due across a UTC midnight, a failure and a restart;
  a consent withdrawn before the thread hears of it, and right before
  connecting; what a file that says nothing comes to, by a given clock; whose
  input is use; and machines gathered with no list, or no daemon.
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

Review of the build, 2026-12-23. A send being made ready could still connect
after reports were turned off, the press that turned them off could itself be
reported, a file missing for a moment turned them on, a program at the
automation socket counted as a person, and a report could go out before the
machines were listed or count this one with its daemon unavailable. All fixed
above, each with a test that failed before.
