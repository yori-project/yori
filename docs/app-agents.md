# Agents in the app

The agent catalog and what people see of agents: the app's side of
agents. How they report their status, who can answer one and how they
orchestrate are the daemon's.

## The agent catalog

Status: **Built** in the app; its marks and the
new-tab menu are as the owner answered.

Yori supports many agents, not one or two (owner requirement 18). The
catalog is a data file in the app, `crates/app/catalog/catalog.toml`,
with an entry per program: `id`, `name`, `kind` (`agent` or `editor`),
`match` (the foreground program names that are it), `detect` (a command
name), `start` (its argv), for an editor `remote` (its argv for a folder
on another machine, run here: `{ssh}`, `{port}` and `{folder}` each put
in one argument), its own `mark` (letters
and two colours) and its official `icon` where its owner publishes one
the app can draw (D24 as changed 2026-11-10 and 2026-11-21),
an SVG or PNG file within the bounds client.md sets (Program icons).
The catalog has thirteen agents and one editor (twelve agents and one
editor in the first catalog), each with a row in
`crates/app/assets/icons/SOURCES.md`.
`YORI_TEST_CATALOG`, which only the scenario harness sets (and only its
`harness` builds of the app read), names a file of
more entries (the stand-in agent).

- **Recognised** from the daemon's report of each terminal's foreground
  program, by whole names: an interpreter's script first,
  then the name it was started as. The daemon knows nothing of the
  catalog, so a new entry needs no daemon change.
- **Detected** per machine by one exec there, through its login shell so
  its `PATH` applies, looking each `detect` name up with `command -v`: once
  when the machine is reached, again when the window gains focus an hour
  after the last look. Only on machines this home is an Owner of (no one
  else may run an exec there). A name answered with anything but an
  absolute path isn't counted as installed. A name the login shell
  doesn't find is looked for again along the `PATH` of an interactive
  shell, which reads `~/.zshrc` or `~/.bashrc` where the
  login shell run with `-c` doesn't (client.md, "Program icons and the
  agent catalog").
- **Started** only when a person picks one, through that machine's login
  shell by the path detection found, replacing the shell, so it is the
  terminal's foreground program.
- **A conversation**: an agent entry may have
  `conversation` and `resume`, both or neither, each its argv pieces
  after `start` with `{conversation}`, an argument of its own, for the
  id (the catalog check refuses one alone, the placeholder inside
  another argument or more than once, an editor with them, and an id
  over 32 characters). Each start of such an agent from the catalog
  (the new-tab menu, a pin's quick action) gets a new random UUID
  (version 4), put in the command with `conversation` and said as a
  value of its own on `Create` or `Start`. The daemon keeps it with the terminal, refuses a second
  terminal of it on the machine, and records it with the folder in the
  session history, whose Resume button runs `start` and
  `resume` with that id (client.md, The session history tab). In the
  first catalog only the first agent has them, the only one checked
  that takes an id to start with.
- **A first prompt**: an agent entry may have `prompt`, its argv pieces
  after `start` and `conversation` with `{prompt}`, an argument of its own,
  for the text. A snippet for that agent (client.md, "Where one runs")
  starts it so. The pieces before it must make the program take whatever
  follows as a prompt, never as an option or a command of its own, checked
  against the program itself before an entry has them. Where a program looks
  for its commands even after them, `prompt_pad_single_word = true` puts a
  space after a prompt of one word, which no command has. `resume` never has
  a prompt. An agent without the form starts with none, and a snippet types
  into it only once it is open. `shell` is no entry's id: a snippet's
  `target` has it for the machine's own shell.
- The **new-tab menu** (the strip's `+`, `tab.new-menu`) offers a terminal,
  then the agents installed on the focused pane's machine, numbered 1–9.
  The pin quick actions offer the **favourite agent** (the `agent`
  setting) where it is installed, else the most-used
  installed one on that machine (noting the fallback in its tooltip;
  counted in `window-state.json`).
- The sidebar's **agents section** lists every agent (a catalog agent in
  the foreground, or a program that reports), on every machine and in
  sessions shared with you, with its mark, its line, where it runs, and
  "unreachable" when it is, grouped by state, most urgent first: Needs
  you, Finished, Working, Idle and Exited (client.md). A
  terminal whose own program was the agent stays listed as exited; one
  where the shell came back leaves the list.

## Fork conversation

Choose **Fork conversation** in the terminal pane menu or Jump anywhere
(`terminal.fork-conversation` in `keys.toml`, no default key or arguments).
A machine owner can fork a live, owner-started Codex or Claude Code
conversation in a private session. The original keeps running. The new
private tab starts on the same machine in the same folder. Both programs
can edit the same files. A turn in progress may be missing from the
agent's saved history.

The menu remembers the pane, machine and exact terminal you clicked.
Changing focus leaves the target unchanged. If that terminal disappears
or is replaced, the row dims. Jump anywhere uses the focused pane when
you run the command. The app sends the terminal's stable ID, the new
pane's size and `keep_terminals`. The daemon identifies the conversation
and starts the native fork.

A definite refusal closes the pending tab and shows the reason in the
footer. With an older peer the client asks for an update before sending
anything. If the answer is lost or the new terminal can't be confirmed,
the tab explains that the outcome is unknown. A fork may already exist.
Check that machine's sessions before trying again. Yori never retries
automatically.

## What people see

| Daemon state | UI word | Colour |
|---|---|---|
| `blocked`, `error` | **Needs you** | red |
| `done` or `idle` after a turn this person hasn't seen | **Finished** | green |
| `working` | **Working** | amber |
| `done` or `idle`, seen or before any turn has ended | **Idle** | grey ring |

The state a person is shown is worked out in one place, the client
crate (`yori_client::agents::State`), from the record, its turns and
their own seen turn, so the app and the command line can't disagree
(D27): **Needs you** while blocked or failed, seen or not; **Finished**
while done or idle and a turn ended they haven't seen; **Working**;
**Idle**; and **Exited** for a terminal that isn't running (exited, lost
or unreachable). A catalog agent that doesn't report keeps the
app's reading of its title's spinner: Working or Idle, and **Needs you**
once it rings the bell while its title shows no spinner (many agents can
be set to ring when they stop to ask), until its tab is viewed or its
title shows a spinner again. That
one is the app's alone, like the bell mark: read from the pane's own
screen in the order the program wrote its title and bell, never sent to
the daemon nor shared with another device, and only where the app has a
pane for the terminal; it notifies as an agent needing you does
("<agent> in api/1 needs you"), and its bell sounds once, as any bell. A
program that reports is unchanged: its record decides.

- The sidebar's agents section lists every agent, most urgent first, with
  its icon, grouped by state; the pane bar's dot takes its state's
  colour, dulled; the rail's Agents count turns the needs-you red while
  any needs you. Tabs and session rows keep their marks only.
- The **Agents view** is a tab of its own listing every agent,
  most urgent first, with what it is doing, where, whose it is, how long,
  and one button: Answer, Ask to drive, Take, Review or Open (client.md).
- **Seen is per person** (built). A turn counts
  as seen by a person once one of their clients has viewed its tab
  (selected in a window that has the system's focus, not minimised or
  hidden) after it ended, or a `yori attach` window of theirs had the
  focus while attached (its outer terminal's focus reports; one that
  sends none counts as focused); the client says so (`Seen`), and the
  daemon keeps the highest turn each person has seen (never lowered,
  never past the turns counted: one seen before the listing says that
  turn is kept, and told once it does), told only to that person, and kept in
  `terminals.state` across restarts and crashes. Kai seeing it doesn't
  clear it for Mia, and nobody is told whether anyone else has seen it.
- An agent's sounds under "until seen" are armed again, and the bell mark
  its status set goes, once the turn that sounded is seen on any of your
  devices; the bell keeps its own rules, the app's (client.md, "The bell's
  sound and mark").
- **Notifications** (built): when an agent of
  yours (or one in a terminal you drive) needs you, or finishes a turn
  you haven't seen (a helper's Finished only where you drive it or once
  its parent has ended: while the parent runs it waits on it), while its tab
  isn't viewed in that app; one a terminal at a time, a newer replacing it;
  withdrawn once that turn is seen on any of your devices, its state moves
  on, its tab is viewed or it goes; a click goes to its pane (where the
  system confines `notify-send`, as Ubuntu does, they show but can't be
  clicked or withdrawn: client.md, "Notifications"). The facts are its
  machine's listing (state, turns, seen, who started and who drives it);
  when to show and withdraw is each app's (D27). Each person sets their own
  (`notify`: mine, all or off). macOS's own framework, `notify-send` on
  Linux (client.md, "Notifications"). Sounds play by their own rules
  (client.md, "The bell's sound and mark", "Agents' sounds"). Since 0.4.2 two more come from the app's own panes, under the same
  setting and only out of view: a title-read agent needing you by its bell
  (above), and a program's own `OSC 9` or `OSC 777` (any program, never a
  progress report `OSC 9;4`, no sound), each withdrawn once its tab is
  viewed.

## Opening files and Changes

From a terminal on an owned machine, `yori open src/main.rs:14-19`
asks connected owner apps to show those lines. Each device opens beside
the terminal if there is room. A helper shell can use its nearest open
ancestor. A shared session, a narrow pane, a missing host or an explicit
tab request gives a separate tab. A shared terminal keeps its width.
The daemon supplies the caller and session, including on paired machines.
The client listens on owned machines supporting `agent-tools`. An offline
device misses the request.

Typing stays where it was. An explicit focus request works only from the
terminal with the keyboard, in its own window. Zoom stays put. A mark
on the tab points to a hidden request and clears when the pane is visible.
A line tint selects nothing and clears on edit. Opening the same file
reuses its viewer. In a focused editor, a refresh keeps the selection,
caret and scroll position within the new text. A dirty viewer stays put.
Closing the terminal tab or replacing the split gives a focused, dirty
or saving viewer its own tab, even after you confirm a terminal end.
Other attached viewers close. A local divider never changes the shared
layout. Only standalone viewer tabs return at launch.

Use `yori diff src/main.rs` to open Changes at that file, even if it was
deleted. Opening from another folder in that checkout reuses its Changes
view once Git identifies the root. Changes always opens in a tab.
If you're already working in Changes, the requested jump waits until
you leave the tab so staging keys still act on your selection.
