# Design T10h.5: The setup screen

Gate: [M10h](../gates/M10h.md) (Q1, Q9, Q10) · Status: **Built** (model, setup screen, Settings → Machines & General rows, Undo notice, rail mark, daemon re-scan, and keyboard navigation)

Each machine's daemon says which **setup steps** it has and what state each
is in, and does the work. This app shows them and sends the person's
answer. It needs a daemon with the `setup` capability.

## Promises

1. One screen, one decision: what is new, which machines, **Set up** or
   **Not now**.
2. It never takes a key or click meant for a terminal, and no stray key
   can agree to anything.
3. It opens by itself at most once for each step on this device. A release
   with nothing to set up shows nothing.
4. Only machines the person ticked are set up. A machine they unticked is
   told **Not now**. One that wasn't reachable is told nothing.
5. A machine that needs setup and hasn't been answered for has a mark,
   **Set up**, until it is answered on any device.
6. A later feature's step appears with no change to this app.

## What it looks like

A card over the window with the scrim other dialogs use, terminals running
behind it. From the top: a title, one line for each step (icon, title,
line), the machines, then **Not now** and **Set up**. **See changes** is a
quiet link beside the buttons. The title is "Set up Yori", and "New in Yori"
when it opens by itself after the first time. With nothing ticked **Set up**
is dimmed and does nothing.

**See changes** shows, for each ticked machine, every file and all that is
added to it, long lines wrapped, and scrolls.

A machine's row: checkbox, name, and one of: the agents found there;
"Offline: you can set it up when it's back"; "Checking what it needs…" until a
machine just connected has told; "Update Yori on this machine first"; and once started a spinner, a tick, or the reason with **Retry**. A
reason too long for its row is whole in its tooltip. The machines scroll
where the window has no room for all. While one works the only button is
**Continue in background**, which closes the screen. Once none does it is
**Done**, whether each row succeeded, failed or went offline.

Machines on different releases may have the same step at different
revisions. Those are different lines, each naming its machines, so nobody
agrees to words they weren't shown.

## State

| What | Where | Bound |
|---|---|---|
| Each owned machine's steps, as its daemon last said | memory, kept over a disconnect but used only while connected | what a daemon may send |
| The open screen: steps, rows, ticks, which ticks the person changed, answers sent | memory | one screen, in the window in front when it opened |
| `setup_shown`: step ids and revisions the screen has opened for, on any machine | `layout.json`'s `window`, optional | 64 in all, oldest dropped |

An answer is never kept here. The daemon's is the only one.

## Messages

Through `yori-client`: watch setup, plan, answer. The app watches each
machine it owns whose daemon has the capability, and no others. An older one
is asked again when it next connects.

Every word on the screen, the mark, the notice and the settings row is in
the language files, English and Japanese (owner, 2026-12-28), a known
step's title and line by its id and each reason by its name. Titles and
lines also come from the daemon, for a step this app doesn't know yet. For a step and revision this app knows, its
own language pack's words are used, so they are translated; otherwise the
daemon's English is shown as sent, on one line, control characters removed.
Why something failed comes as a reason and a file, which the app words.

## Transitions

**Opening by itself.** When a machine says `needs setup` for a step at a
revision that `setup_shown` has for no machine (Q9: once for each step):

- on this device's first launch, or if the person hasn't pressed a key or
  clicked since the app started and no dialog is open, or when the first
  machine in an app that had none has just been paired, open the screen
  for those steps, and record them as it opens. The first launch counts for
  this machine and the pairing for that one: any other that comes back
  meanwhile is only marked;
- otherwise only mark the machine. The step isn't recorded, so the screen
  opens at the next start that allows it.

An update of this computer ends by reopening the app, so its new steps are
met at a start. An update of servers alone, and a machine paired after
the first (Q10), give a mark.

**First launch.** The Quick Start guide opens at once and waits for nothing.
When this machine says it needs setup, the screen opens and the guide is
hidden until it closes. A key or click before that doesn't stop the screen:
nobody has work in a terminal yet.

**Answering.** When the screen opened by itself, only a click answers, and
none counts for its first half second, as when somebody asks to join. Keys
do nothing but Escape. When the person opened it, from a mark or the
**Set up your machines** command (`setup.open`), Enter is **Set up**, then
**Continue in background** or **Done**, and Escape closes it.

**While it is open:**

| What happens | Result |
|---|---|
| A machine connects and needs setup | its row can be ticked, but isn't |
| A machine connects with nothing to set up | its row goes |
| A machine disconnects | its row says offline; its tick is back if it is before **Set up** |
| Another device sets a machine up | its row shows it working, then set up |
| Another device says **Not now** for it | it can still be ticked: the later answer stands |
| Escape, or the window closes | nothing is answered; marks remain |

**Set up.** Send each ticked machine one answer that covers every step
shown for it that it needs, or that the person ticked it for, and `not now` to each the person unticked
by hand. A machine that became available while the screen was open and was
left alone, or was offline at that moment, gets neither: it keeps its mark,
and its row says it needs setup. Rows then follow what each daemon says. The screen can be closed at any time; the work goes on.

**Not now.** Send `not now` to every machine that could be ticked when the
screen opened. One that was offline then, even if it is back now, is told
nothing and keeps its mark.

An answer carries every step for a machine at once, and the daemon queues
the work: it never refuses one as busy.

**Retry.** Sends again what failed or was refused. Where the step changed
since it was shown, it opens the screen anew with the new words instead, and
sends nothing until the person agrees to those.

**The mark.** A **Set up** button on the machine's sidebar row, tinted with
the accent (it isn't an alarm); its label is "studio needs setup". A click
opens the screen for that machine alone, ticked.

**An agent added by itself.** One notice: "Set up Codex on studio". Once
shown, the daemon is told for that agent, so other devices don't repeat it.

## How it fails

- **App killed with the screen open:** nothing was answered. It doesn't open
  again; the marks remain.
- **Killed or cut off after Set up:** the daemons carry on, and say how it
  ended when next connected.
- **`layout.json` can't be written:** the screen may open once more.
- **Cut off before the daemon's yes arrives:** the row says so, with
  **Retry**, until the machine is back and tells: one that took the answer
  is shown at work or set up.
- **The step changed since it was shown** (`StepChanged`, or a new revision
  told): the row says "This has changed: look at it again", with **Retry**.
- **Another person answers at the same time:** the later answer stands, and
  every row follows the daemon.
- **Older daemon:** listed only when the screen is open for another
  machine. Never marked: the app can't know what it needs.
- **Hostile daemon you own:** text is bounded and shown as text; at most 64
  steps; its steps are sent only its own answers. It can mark itself, and by
  inventing steps can open the screen at each start. `setup_shown` is one list
  for every machine, so by inventing more than 64 it can push out another's,
  and the screen then opens once more for that. Removing the machine ends it.
- **Two windows, or two apps of one home:** one screen for the app; a
  second app sees the answers through the daemon.
- **Windows:** the same, with no row for this computer.

## Tests

- Model tests: each row of the tables; typing before a machine connects;
  Tab, arrows and Enter on a screen that opened by itself; a click in its
  first half second; a late machine with each button; two revisions of one
  step; a slow daemon at first launch.
- Scenarios: first launch; an update with a stand-in step; one with none;
  two machines with one offline, which is later marked, set up from its
  mark, and cleared; one failing then retried; two steps on one machine;
  pairing on a remote-only app; an older daemon. They use the stand-in
  step: real agents are proven by T10h.9's clean accounts.
- Smoke: the screen at the smallest window, and in Japanese.

A preview build's home never offers the agents step (its daemon doesn't
list it outside the real home), so demos use a new account or the
stand-in step.

## Remaining checks

- End-to-end app scenarios and smoke checks (model and drawing tests are built and passing).

## Starting commands

T10h.1 needs one change here: each of the app's three ways of starting a
command through a login shell puts `YORI_PROGRAMS` back at the front of
`PATH` first, and the shell that follows a command is started with Yori's
integration. The daemon's repository says how.

## Questions for the owner

Both answered 2026-12-28, in the gate's **Open during build**: a person who is
typing isn't interrupted, and the first machine paired in an app with none
opens the screen.

## Review

Round 1, independent reviewer, 2026-12-28. Found that keys and early
clicks could agree by accident; that one answer for each step would be
refused as busy; that opening after a pairing contradicted Q10; and that
first launch, late machines, mixed revisions and finished rows were
undefined. The daemon designs' reviewer, round 2, found that remembering
shown steps for each machine reopened the screen for a machine that came
back later. All changed above. The mock was made after these rounds.
