# Privacy policy: anonymous usage reports

On each day you use the Yori app, it sends the Yori project one small
anonymous report, unless you turn that off. This page says what is in it,
why, what is kept and for how long, and who can read it. It covers these
reports only.

## Turn it off

Open **Settings → General** and switch off **Anonymous usage reports**, or
write this in the app's `settings.toml` (Settings shows where it is):

```toml
usage_reports = false
```

The switch counts at once, and the file as soon as the app has read it. From
then on the app starts no report, doesn't contact the service that takes
them, and deletes the ID it reported under. If you turn reports on again it
makes a new one. A report already being sent when you turn them off can't be
called back.

If the app can't tell what you chose, because the file can't be read or the
value is neither `true` nor `false`, it sends nothing. If the file is missing
or says nothing about reports, they are on, but only once the app has found
that twice, at least ten seconds apart: a file that is being saved or synced
can be missing for a moment.

## What is sent

A report goes out after you press a key or click in the app, once on each day,
counted in UTC. If it can't be delivered, the app tries again later that day.
An app that is open but not used sends nothing, and neither does one that
only a program controls, through Yori's automation socket. This is a whole
report:

```json
{
  "install": "9f2c0000000000000000000000000001",
  "system": "macos",
  "version": "0.1.31",
  "machines": [
    { "id": "41ab0000000000000000000000000001", "sessions": 3, "system": "linux", "version": "0.1.31" },
    { "id": "c07d0000000000000000000000000001" },
    { "sessions": 12 }
  ]
}
```

- **`install`**: a random ID for this copy of the app.
- **`system`**: which system the app runs on: `macos`, `linux` or `windows`.
- **`version`**: which release of Yori the app is, left out when it isn't a
  published one.
- **`machines`**: one entry for each machine you own, at most 256. A machine
  someone else shares with you isn't in it, nor is this computer while
  Yori's background service isn't available on it.
  - **`id`**: a random ID for that machine, left out when the app doesn't
    know one.
  - **`sessions`**: how many sessions it has, left out when the app couldn't
    reach it.
  - **`system`** and **`version`**: the same two things about that machine.
    Each is left out when the app couldn't reach the machine or doesn't know
    it, and the version when that machine doesn't run a published release.

`system` and `version` are sent from Yori 0.1.31 on. Releases before it send
neither, for the app or for any machine.

The IDs are random numbers made only for this. They aren't made from, and
the report doesn't hold, your name, your machines' names, addresses or keys,
or anything typed, run or shown in a terminal. The system is only ever one
of those three words: never its version, which Linux distribution it is, or
what model of computer you have.

The report is sent over HTTPS. As with any web request, the service sees the
network address it comes from: see below for what happens to it.

## Why

To know roughly how many people use Yori, how many machines they have, how
many sessions run on each, and which systems and releases of Yori are in use.
The machine IDs are there so that a machine you use from two computers counts
once. The results are estimates: anyone can send a false report.

## What is kept, where, and for how long

The reports are stored in Google Cloud, in London.

- **Reports** are deleted 90 days after the day they are for, typically
  within a day of that. With each one the service stores its day, when it is
  to be deleted, and the time it was written.
- **Totals** for each day, week and month, such as how many copies of the app
  were in use and how many ran each system and release, are kept for good.
  They hold counts and no IDs.
- **Your network address** is never stored or logged. The service holds it in
  memory only, to limit how many reports one sender can make, for up to about
  an hour, or until the next report after that.

On your side, the app keeps its ID, your machines' IDs and the day it last
reported in `usage.json` in its state folder. Each machine keeps its own ID,
which it tells only to its owners; turning reports off in the app doesn't
delete that one.

## Who can read it

Only the owner of the Yori project can read reports and totals. The service's
public address only takes reports: nothing can be read through it.

## Check it yourself

The app's code is in
[this repository](https://github.com/yori-project/yori), and the service's in
[yori-usage](https://github.com/yori-project/yori-usage). Only the released
app can send reports: a build you make yourself has no address to send them
to. Questions are welcome as
[issues](https://github.com/yori-project/yori/issues), which are public.
