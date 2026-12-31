# The native app

Status: **Draft**, except what's marked Built: the app's window, sidebar, tab strip, panes and automation socket ("The app (part 1)"), its terminal rendering ("Rendering"), its input ("Input in part 1"), Jump anywhere, the settings tab and themes ("Jump anywhere, settings and themes in part 1"), installing and launching it ("Installing the app"), presence, control, the Share dialog and the session history tab, the agents section, the Agents view and notifications, and chat in the app ("Chat in the app").
Owner requirements: app-requirements.md (numbers in brackets below refer to them).
Open details: open-questions.md.
Part 1 of the app (the foundation: window, sidebar, tab strip, panes,
rendering, input, Jump anywhere, settings, themes, installing) runs on
macOS and Linux.

The app reaches daemons through the client crate, `yori-client`.

## Shape

It should feel like a terminal, not a dashboard [3]. The window is:

```
┌──────────────┬───────────────────────────────────────────────┐
│ sidebar      │ tab strip (global, grouped by session)        │
│              ├───────────────────────┬───────────────────────┤
│ machines ★   │╭ pane bar ───────────╮│╭ pane bar ───────────╮│
│  folders     ││                     ││                      ││
│  pins/groups ││   terminal          │││   terminal           ││
│  sessions    ││                     │││                      ││
│ agents       │╰─────────────────────╯│╰─────────────────────╯│
│ ⚙  + machine │                       │                       │
└──────────────┴───────────────────────┴───────────────────────┘
```

- **No global top bar and no global footer** [3]. Connection details live
  on the machine's row in the sidebar; who's in a session and the invite
  button live in pane bars.
- **Rounded panes** [2]: each pane is a rounded card (radius about 10 px)
  with a small gap between panes and around the edge. The terminal fills
  the card under its pane bar.

## Sidebar: the one navigation [4]

From top to bottom, starting level with the top of the panes' cards
beside it (the owner, 2026-11-12: no row above; Jump anywhere is at the
tab strip's right end, Tab strip below), 44 px from the window's top
(`state`'s `sidebar.rows_top`). On macOS that band is under the window's
own buttons; the app measures them (`window.buttons`; none in full
screen, where macOS takes them off the window) and starts the rows 8 px
below them should they ever reach lower, at most 88 px down:

1. **Machines.** One row per machine ("This machine" for the one the
   app runs on): name, state (local, direct with
   latency, relay, offline), the **star** for your key machine [14], and a
   button that shows or hides its folders. Under each machine:
   - **Folders** (the file viewer [5]): a lazy tree of that machine's
     folders, starting at the machine’s default folder. Clicking a file opens it in a viewer tab.
     Any folder can be pinned.
   - **Pins and groups** [5, 6]: pinned folders, and groups made by
     dragging a pin onto another pin (drag out to ungroup; double-click to
     rename a group). Clicking a pin shows its folder's files under it
     (above its sessions), a tree as the folders' is, and clicking it again
     hides them.
     Hovering a pin or group shows its quick actions [7]: new terminal tab
     here, the favourite agent here, else the most-used (with that
     agent's icon), and open in
     an editor (the catalog's editor; for another machine, over SSH by its
     SSH address, asking for one first). Under each pin,
     the sessions in its folder.
   - **Sessions** on that machine, each with its agent's mark and the
     people in it (agent states are the agents section's).
2. **Shared with you**: sessions on other people's machines you've joined.
3. **Agents** [11]: every agent across machines and shared sessions, most
   urgent first, each with its icon [8], task title, state and age.
   Clicking one goes to its pane.
4. **Footer row** (inside the sidebar, not a window footer): this
   machine's avatar (the person's once there are accounts), settings and
   add a machine. Beside the avatar only what needs saying: an update to
   install, what went wrong last, or that the daemon isn't connected (in
   the needs-you colour when unavailable); while all is well, "Yori" and
   the app's version (`v0.4.24`).

The sidebar can collapse to an icon rail.

### The sidebar in part 2

Status: **Built**. Its screens
with no board (the rail, a machine not answering or offline, exited and
`lost (kept)` rows, a machine that no longer trusts this one, leaving a
shared session) are still for the owner to settle, and may change with
the answers.

- **Every machine**: this machine, then each machine this
  home is an Owner of, in the order they were added unless a row was
  dragged (this device's own, kept in `window-state.json` with the star and
  which machines are collapsed). The app keeps a client (`connect_to`) of
  each, and of each machine that shares sessions with it: dialed at
  launch, again 250 ms doubling to 30 s while it can't be reached, never
  again once it refuses this home's key. This home keeps that it did, so
  after a relaunch too it is "doesn't trust this machine" at once, never
  dialed and never "offline"; when the window gains focus one this home owns
  is asked for again, and dialed only if it was recorded again meanwhile
  (paired again). At most 8 machines are dialed at once, first dials and
  each client's own redials alike (`Options::dialing`). At most 32 clients
  are kept, a soft limit (the owner's): the starred machine, every machine
  with a tab open (kept even past 32: tabs are bounded on their own), then
  the expanded ones in the sidebar's order; the rest are "not checked" until
  expanded or given a tab. A machine new to this device past the 32nd, in
  its order, starts collapsed; one it knew keeps whether it was collapsed
  (`window-state.json` keeps which machines it has listed). Which machines this
  home dials is read at launch and again whenever its daemon says they
  changed (`Change::Machines`; the client crate's
  `Client::machine_list` reads them again and tells the app), so `yori
  machines rm`, `yori machines name` or `yori connect` typed in a Yori
  terminal shows at once, the window staying focused; it is read again when
  the window gains focus and after the app itself changes them only for a
  daemon that didn't say. A connected machine wakes nothing while idle: a
  round trip is redrawn only when it moves by a tenth and 2 ms (the owner's
  rule), and otherwise the latest is shown in whatever frame is drawn next.
- **Each row** (its star just after its name, filled on the
  starred machine and an outline on the others only while hovered; at
  its right its folders button, remote desktop button on owned reachable
  machines, then `>_`, a terminal in its home) says
  its state: an icon (a laptop
  for this machine, a server for one with an SSH address, a desktop for
  the others) in its state's colour, and words only when
  something needs you: connected (this machine, or another
  reached) is the dot alone; else
  "connecting…", "not answering",
  "offline · seen 3 min ago" (redrawn only when the words
  change, a frame then and only then; never "never seen"). When it was
  last reached is the later of when this run's client of it last heard
  it and when this home's daemon says a client of the home last reached
  it (`Machine::last_seen`, kept across the app's and the daemons'
  restarts and crashes, so a machine reached yesterday says "offline ·
  seen 1 day ago" right after the app opens). The words are coarse ("seen
  just now" under a minute, then whole minutes, hours, "seen 1 day ago" and
  days: `yori_client::seen_words`, which `yori machines` says too), so the
  row changes at most once a minute. While the row is hovered, its star and
  buttons drawn beside the name, the age is short ("offline · now" under a
  minute, then "offline · 3m ago", "5h ago", "2d ago":
  `model::machines::seen_short`; the owner, 2026-11-12: "Shorter: offline ·
  2d ago"), so the name keeps its room in the 262 px sidebar; the card in
  Settings, the tooltip, Jump anywhere and `yori machines` keep the words.
  ("just now" was too long there for an eight-letter name.) **The name stays
  readable**: its words give way before it (`model::machine_row_fit`). The
  row shows the longest of its words' forms that fits whole beside the
  name's first 12 characters (all of a shorter name): the full words, the
  age in short, then the state's word alone ("offline"); hovered, from the
  age in short. Where none fits, it shows no words, and the name has the
  room. The words are never cut; the name is cut only past its least, or
  where it has the row alone. Whenever the row says less than when (the
  state's word alone, or nothing), its tooltip leads with the full words
  ("offline · seen 3 min ago · v0.3.0"), and with the whole name before
  them when the name is cut. In the default 260 px sidebar an
  eight-letter name keeps "offline" beside it; at the least, 200 px, the
  words go to the tooltip. `state`'s `sidebar.machines[].drawn` has the
  name and words as drawn. Just "offline" for one no client of this home has reached
  since its daemon kept it. "doesn't trust this machine" with
  "Remove…", which asks first (a question is drawn whole, in as many lines
  as it takes) and then forgets it (`machine.remove`; the
  sidebar offers it only for a machine that refuses this one, the
  settings tab's Machines section for every machine; its panes are detached, "detached:
  build doesn't trust this machine"), or "not checked". A machine being dialed again
  after it was offline stays "offline" until it is reached. Its tooltip says
  only how it is reached and which Yori it runs: connected, its path and
  round trip first: `direct · LAN · 2 ms · v0.3.0` (a private address on a
  subnet of this machine's own), `direct · 203.0.113.24 · 38 ms · v0.3.0`
  (any other, a VPN's too), `through relay.example.org · 142 ms · v0.3.0`,
  `moving to direct · was through relay.example.org · v0.3.0`, and while
  direct paths are off `through relay.example.org · 9 ms · direct paths are
  off`, nothing after it (the board's) (the round trip rounded to 1 ms, "<1
  ms" under it; the release with a `v`, no commit); otherwise the last
  version known, then why for one that failed with an error or doesn't trust
  this machine (`v0.3.0 · connection refused`), but not for one just
  offline, nothing answering at any address (`v0.3.0`; the
  client's `Error::NoAnswer`, `MachineState::Offline`'s `silent`), and no
  tooltip with nothing known. The fingerprint, the addresses and the
  whole version are on its card in Settings → Machines. This machine's row reads **This
  machine**, never "local"; its name is in its tooltip
  (`mac-studio · v0.3.0`) and Jump anywhere finds it by either. Its + (left of the star: "New terminal on
  studio") opens a new session with the user's shell in its home, in a
  tab of its own. Clicking a row collapses or expands what's under it,
  and only that: a collapsed machine stays connected (the
  32 kept are the starred one, those with tabs, then the expanded ones,
  then the collapsed ones, in the sidebar's order); pressing and dragging
  it moves it. The star (filled
  on the starred machine, outline on the others: "Star build") sets where
  ⌘N starts a session, in that machine's home folder; this machine is
  starred unless another is. A starred machine not answering
  starts nothing and says why; ⌘T and splits stay on the focused pane's
  machine.
- **Under each machine**, with no guide
  line and not set in (the machine's row is a header; icons 6 px in,
  text 26 px, as the machine's own): first, when its daemon keeps any
  tab or pinned item **kept unseen** (a later release's, which it writes
  back as it was without showing it: `Structure::kept_unseen` summed
  over its sessions, `Pins::kept_unseen`), one plain row in the label
  colour saying how many, "2 tabs and 1 pinned item only a newer Yori
  shows" (either part alone when the other is none:
  `model::machines::KeptUnseen`; `state`'s machine `kept_unseen`,
  null when nothing is), so its owner knows they wait for a release that
  shows them; while its folders are shown, its
  home's contents; then its pins and groups, always; then, with no
  label, its sessions in no pin's folder. A pin in a group, a session's
  terminals and each level of the tree are set in 12 px.
  A session whose terminal is in a pin's folder (or under it, resolved,
  the deepest pin when pins nest) is drawn under that pin instead, lined
  up with it, in every state; it moves when its terminal's
  folder does, and a collapsed group hides it with its pins.
- **Worktrees**: on each machine's own
  row, left of its folders and terminal buttons, the **worktrees icon**
  (the branch icon the tab's own strip has) with, beside it, how many
  linked git worktrees its daemon lists there, drawn only while that is
  at least one; a click opens that machine's worktrees tab (Files and
  git, A machine's worktrees). There is no row of its own for it under
  the machine. Only a machine this home owns has the icon: a session
  shared with you gives none. The row asks its machine's daemon when the machine is
  reached (so once after the app opens and once after a machine not
  answering is reached again; collapsed or not, since the icon is on
  the machine's own row) and when the window gains focus, never on a
  timer, one ask of a machine at a time.
- **Terminals, flat**: no session-with-terminals look;
  every terminal is a row of its own, under its pin (the deepest whose
  folder holds its folder) or under its machine, as described here for a
  session; its words are its agent's title, else its own title, else its
  program's name (`model::sidebar::terminal_line`), after its session's
  name when not under a pin. Clicking one opens the tab it's in and
  focuses its pane, split or not (`Target::SessionTerminal`;
  `open_terminal`); `sidebar.sessions[].rect` is its first row's,
  `terminals[].rect` each one's.
  A helper (`yori run`) gets its row only while a pane shows it; until
  then it is reached from its parent's pane bar. One whose parent isn't
  listed, or is lost, always has its row (`Workspace::helper_hidden`). The
  agents section, the Agents view and the rail's count also leave out
  tucked helpers unless they need you (`Needs you`) or have a pane open.
- **Sessions**, in its daemon's order (the first 500, then "N
  more"): the mark of the agent running in it (a plain
  shell's `>_`), as tall as its text's capitals, full strength
  while it runs, dulled once it doesn't (no dot); then, on one line cut
  where it must, "yori · <its agent's title>" (the title its
  program set, its leading spinner and `✳` dropped, unless it only
  repeats the program's or the session's name), under a pin just the
  title, else its name; "+1" after it for each more agent it runs; then
  either everyone else in it as avatars in their member colours, three
  then "+N" (Presence, below), or its state in
  words. Only "lost (kept)" has a second line ("comes back when build
  next starts"). A session's terminals, listed under it, each show their
  own mark under its text. A session of several terminals lists them under it. A
  machine not answering keeps its sessions, drawn at half strength.
  Clicking a session goes to its tab or opens its terminals in one, on
  its machine; `session.open <id> [machine]` does the same.
- **Not answering**: each pane on that machine says, where the pane
  bar's note goes, "build isn't answering", then "build is offline:
  reconnecting…", and "not connected: keys not sent" once keys pass the
  bound, until it is heard again; nothing is said when it heals. Keys
  typed one at a time can fill the client crate's queue of calls
  (`Attachment::QUEUE`, 1024; `Error::Busy`) before they reach the 64 KiB
  bound: while the machine isn't answering, that says "not connected:
  keys not sent" too, since that's what it means to the person typing. Keys
  typed one at a time while the machine isn't answering don't go as one
  message each: the client crate merges them, in order, into messages of at
  most 8 KiB, and holds back the last one (still filling) until the machine
  is heard again, so 5,000 single keys arrive as one message once it heals
  rather than trickling in. Nothing is merged across another call, nor after
  a signal key (Ctrl-C, Ctrl-\, Ctrl-Z: a terminal throws away what follows
  one in the same write), and while the machine answers each input goes as
  it came. The keys passed to the connection during an outage, and any typed
  after, go as soon as the machine is heard again: within 2 s of "direct" at
  150 ms each way. The
  footer says it only for a command refused because of it, and only until
  that machine's state changes.
- **Shared with you**: one row per session joined on a machine that
  gives this home only roles: "kai-box · pairing", "watch only" for a
  Viewer, and the machine's state. Clicking it opens its terminals,
  watching (a machine not reached yet says so). Hovered, "Leave…" asks,
  then gives up this home's access there (`LeaveForGood`; joining
  again needs a new invite) and
  forgets the machine if it shares nothing else; it is refused, saying
  why, while that machine isn't connected. When the access is removed
  (the machine closes the connection saying so) its rows go, nothing of
  it is left under "Shared with you", its panes are detached and say
  "detached: your access to kai-box was removed" (never left
  "reconnecting"), its row in `sidebar.machines` is "doesn't trust this
  machine", and it isn't dialed again, after a relaunch either: this home
  keeps what it said, and `yori machines` says
  the same. Its entry in the machines this home dials stays until `yori
  machines rm kai-box`; joining it again with a new invite records it
  again.
- **A machine forgotten**: once this home no
  longer dials it, however that happened (`yori machines rm`, `yori
  connect --uninstall`, at the command line or in a Yori terminal, or
  "Remove…" and "Leave…" here), the app lets go of it within a second of
  hearing: its row goes, with its sessions, pins and folder tree; its rows
  in the agents section and in Jump anywhere go; the star, if it was
  starred, comes back to this machine; what the app knew of its files,
  git and installed programs is forgotten, and its launch-cache file is
  removed. Every pane on it is detached and its attachment dropped, and
  the app's client of it is closed at once (`Client::close_now`, as soon as
  the machine is no longer kept), whatever still holds it: a git read or a
  listing under way there is answered `Closed` rather than keeping the
  connection open, so within 2 s of the removal that machine's `yori net`
  lists no connection from this home (the close tells it at once, rather
  than leave it to the idle timeout). Removed from outside the window (the command
  line), its tabs stay where they were, in their groups ("api · build"),
  each pane "detached: build was removed", keeping its last screen and
  taking no keys; its viewer and changes tabs stay too, and "Reload" and
  staging are refused saying "build was removed". Closing one goes from
  this device only, nothing sent (this home can't reach its structure any
  more); none of them comes back at the next launch, and if the machine is
  recorded again meanwhile (paired, connected) its tabs come back from its
  structure in place of those kept. "Remove…" and "Leave…" close its panes
  as their questions say, since the
  person chose that here; the rest is the same. A `yori attach --on build`
  window is left as it is: its own command, which goes on until it ends or
  its connection does. Renamed meanwhile (`yori machines name`), its
  row, its groups' labels and its panes' notes take the new name at once;
  given an SSH address there (`yori machines ssh`), its pins' editor button
  uses it at once.
- **Agents**: a
  panel at the sidebar's foot, just above the footer, as tall as its rows
  until it would meet the machines' rows; from then it keeps that room
  (at least 40% of the height) and scrolls on its own, the wheel over it
  scrolling it. A selected session's agents' rows are highlighted.
  Headed **Your Agents** (the machines have no heading; **Shared with you**;
  the heading semibold and bright), which, clicked,
  opens the Agents view (below). Its rows are grouped by **agent state**,
  most urgent first, each group only when it has any, small and plain case
  in its own colour after its own still icon, the first right under the
  heading: **Needs you** (the needs-you red, an exclamation mark),
  **Finished** (the finished green, a check), **Working** (the accent, a
  lightning bolt), **Idle** (grey, a pause) and **Exited** (grey, a square;
  once called "Done", which meant exited). Its rows come from the one list
  the Agents view and the rail read too (`model::agent_list`, D27): every
  agent (a terminal whose program has a status record of its
  own, in the catalog or not, or whose foreground program is a catalog
  agent) on every machine the app keeps a client of and in sessions shared
  with you. A reporting agent's group is its state as the daemon's listing
  and this person's seen turn say it; a catalog agent that doesn't
  report keeps the reading of its title's spinner (a braille
  pattern, or `◐◓◑◒`, `|/-\`: `model::sidebar::is_spinner`), Working while
  it shows one, Idle otherwise, and **Needs you** once it rings the bell
  while not working (its title has no spinner), until its tab is viewed
  (selected in a focused window that is shown) or its title shows a
  spinner again. That reading is weighed against the
  pane's own screen's title, in the order the program wrote it with its
  bells, never the daemon's listed title (another channel, which can lag
  the bell); so it comes only from terminals the app has a pane for, as
  the bell's sound does, and a bell while the terminal is in the tab being
  viewed (in any of its panes) is seen at once. Its last spinner, its
  waiting title and its bell in one piece of output need you; a bell then a
  spinner don't. It is this app's alone, in memory, as the bell mark is: never sent
  to the daemon, never shared with another device (another app of yours
  with a pane for it reads its own); closing the last pane that shows it
  forgets it. Its bell still sounds and marks the tab exactly as any
  terminal's bell does (nothing more sounds), and a program that reports status is
  unchanged: its record decides, its bells only mark. The
  Agents view, the pane bar's dot and the rail's count read the same
  state. Each row: its 16 px mark (the catalog's, or
  our generic agent mark for a reporter outside the catalog), its line (its
  message while it needs you, else its title, else the terminal's title,
  else the program's name), where it runs ("review · build"), and
  "unreachable" when it can't be reached. A working row shows our spinner
  (eight dots, the lit one turning eight times a second; the window redraws
  for it only while such a row is shown) and how long it has been working
  ("2m 13s": from its machine's `since` while it reports, else from when
  this app first saw the spinner; `sidebar.agents[].held_secs`). A
  terminal whose own program was the agent stays listed, exited (the app
  remembers the agent it last saw there this run); one where the shell
  came back leaves the list. Clicking a row goes to its pane. Empty, the
  section isn't drawn.
- **A narrow window**:
  the sidebar gives way before the panes do. Shown, it is the person's
  width while that leaves the panes 392 px (a 360 px settings card and
  16 px either side: `model::settings_width`); else as wide as leaves
  them that, down to its 200 px least; narrower, the rail. Widening the
  window brings the chosen width back: what shows is worked out from the
  choice and the window each time (`model::workspace::sidebar_fit`),
  never stored, so `window-state.json` keeps the width and shown-or-rail the
  person chose and a narrow window never writes over them. Dragging the
  edge sets the width chosen. Asked for where even 200 px would leave the
  panes less than 392 (⌘⇧B on the rail, a click on the rail's machines or
  sections, the edge dragged out of it), the sidebar shows at 200 px
  anyway, until ⌘⇧B closes it or the window has room for it again.
  `state`'s `window.sidebar` (and each `windows[]`'s) says what shows,
  `visible` and `width`, and `chosen`, the person's `visible` and
  `width`; `sidebar.rail` is what shows.
- **The rail**: ⌘⇧B toggles between the full sidebar and the 44 px
  rail (dragging the edge below 160 px snaps to it), whatever the
  window's width: from level with the
  panes' top, as the sidebar's rows (no logo: below macOS's
  window buttons; no Jump anywhere since 2026-11-12, which is at the tab
  strip's end in both), each
  machine as its state dot over its first two letters (this machine its
  dot alone; the starred one marked; its tooltip the row's name, then
  the row's tooltip: `build · 18 ms · v0.3.0`, `This machine · v0.3.0`),
  "Shared with you" and Agents with their counts (the Agents count in the
  needs-you red while any agent needs you, its tooltip "Agents · 6, 1 need
  you"), and "+ Add machine" and settings at the foot (the gear
  with an accent dot at its top right while the update pill shows; the
  gear still opens the settings); clicking a machine opens
  the full sidebar at its row, clicking Agents opens the Agents view
  (below). Every machine is also in Jump anywhere.
- **Direct paths off** (the `PathOnCard` board): while
  this machine's daemon says its networks can't be read
  (`DirectPaths::OffNetworksUnreadable`, told as it changes), a quiet
  note sits above the footer, bordered, an information mark before it:
  "Direct paths are off: this machine's networks can't be read. Every
  machine is reached through its relay, and a move is noticed only when
  the relay stops answering." The rows leave it room
  (`model::sidebar_note`; `sidebar.note` in `state`).
- **The footer** has settings and "+ Add machine", which opens Add a
  machine's card (Connect a machine, below).
- **The update pill** is right of the
  footer's gear while there is something to update: a newer release is
  out than this machine's daemon runs (the daemon notices it and tells
  the app, `Release`; the app asks and times nothing), or
  a machine this home owns runs an older release than this machine and
  can be updated from here now (reached now, and as its card offers;
  one that is offline, has no SSH address or otherwise can't be updated
  shows only its own row's and card's words, and never holds the pill
  up).
  20 px high, fully rounded, in the accent with the text-on-accent
  colour, 11 px semibold (no board: built from the Workspace board's
  tokens). While it shows, "+ Add machine" is its plus alone, as in the
  rail, and the footer's note comes after the pill, shortened to fit.
  - **Offer:** "Update 0.4.18" for a newer release, "Update" when only
    machines are behind. Pointing at it says what a click updates:
    "Updates this machine to 0.4.18, then studio and build" (the
    servers Update all can update now; more than three are counted,
    "… and 2 more"; "to the latest release" when no newer one is
    known).
  - **A click** runs Update all (Settings → General, below): the same run,
    whichever started it. While it runs the pill says "Updating 1 of
    3…" at half strength and a click does nothing: 1 is this machine,
    and the count goes up as each server's update ends.
  - **Once every machine has been tried**, if this machine was updated,
    the app reopens by itself on the new build, as a click on "Reopen
    Yori" does (below). A machine that
    wasn't updated (it couldn't be updated from here, or its update
    failed) doesn't hold it up. The run isn't kept across the reopen, so
    the new app doesn't say why: a machine still behind shows its row's
    **Update**, and an update over SSH that failed keeps its tab. Where
    the app doesn't quit (a harness build), the pill says "Reopen Yori",
    with "1 not updated" beside it, in the accent, when any machine
    wasn't; a click on those words shows Settings → General, which says why
    for each. If this machine's own update failed, nothing else was
    updated, the app doesn't reopen, and the pill says "Update failed"
    in the needs-you red; a click shows Settings → General with why, and the
    pill offers the update again.
  - **Reopen Yori:** a click saves the layout as quitting does, quits,
    and starts the installed app in this one's place, once this one has
    written its layout and closed its automation socket: on Linux the
    `yori-app` this app was started from, by its path (an install swaps
    the new build in there), with this app's environment; on macOS the
    `Yori.app` it runs from, opened as a new instance (`open -n`), the
    homes this app was given (`YORI_HOME`, `YORI_APP_HOME`,
    `YORI_CONFIG_HOME`) passed on. Every terminal keeps running in its
    daemon, and the new app reattaches them as after any reopen. Update
    all ending asks for the same reopen. A harness build starts nothing
    and doesn't quit: it counts each ask (`state`'s `reopens`), and the
    pill stays.
  - `state`'s `update_pill` says `shown`, its `state` (`offer`,
    `updating`, `reopen`, `failed`, or null), `words`, `tooltip`,
    `clickable`, the `version` offered, what a click `updates` (machine
    names, this machine first), `at` and `of` while updating,
    `not_updated` and the words `beside` it; and as drawn, `rect`,
    `drawn` (its words), `beside_rect` and `dot` (the rail's).
- **Only the rows in view are drawn**, one partly in view covered
  where it isn't; the wheel over the sidebar scrolls them.
- **The seam** for the rest of part 2 is `model::machines`: per machine,
  its id (its fingerprint), its `Reach`, its sessions and its pins; every
  effect that names a terminal or session names its machine, and the
  bridge gives it to that machine's client (refusing one it has no
  client of). This machine's id is `"local"` until its daemon says its
  key. `Workspace::tabbed` and `keep_machines()` let tabs that hold no
  panes (the cached, dimmed ones) count as tabs for what is kept.
  Every machine's tabs come from its structure, and
  `window-state.json` keeps only this device's own (The app (part 1), the
  layout).

### The Agents view (built)

Built in `model/agents_view.rs`, `model/workspace/agents_view.rs` and
`ui/agents_view.rs`. **A tab of its own, "Agents"**, this device's own, never in a
session's structure and in no session's group of the strip: it sits at
the strip's end with the settings tab (the Agents view first), its icon
the agents section's two eyes. One per window: opened again, it is
selected. It opens from the agents section's heading, the rail's Agents
and Jump anywhere's "Agents view" (`agents.view`; no key of its own); a
click on a notification whose agent is no longer listed opens it too
("Notifications", below). It is
closed like any tab (⌘W, its x), can't be split, and isn't kept in
`window-state.json` as a tab (as the settings tab isn't): the next launch opens
without it.

- **What it shows**: the board's title, **Agents**, and its line, "Every
  agent on your machines and in sessions shared with you, most urgent
  first."; at their right (under them where they don't fit, and the
  toggle under the choice where both don't) the choice **By urgency** /
  **By machine** (32 px segments, radius 7, in a radius-10 group of the
  dialog colour) and the toggle **Mine only** beside it, a group of its
  own, a check before its words while it is on. Then the groups, each
  headed "TITLE · count" (the UI size, capitals, 0.8 px apart): by
  urgency **Needs you**, **Finished**, **Working**, **Idle** and
  **Exited**, each in its colour as the agents section has them, each only
  when it has rows; by machine, one group a machine in the sidebar's
  order, headed in grey with its name, its rows by state most urgent
  first. In a group (and in a state of a machine's group), the one in
  that state longest first (`yori_client::agents::urgency`), else as the
  sidebar lists them. It lists the one list the agents section has
  (`model::agent_list`, D27): every agent on every machine the app keeps
  a client of and in sessions shared with you. **Mine only** keeps the
  agents your person started, and their helpers (started by their
  parent's starter). Both choices are this device's own, kept in
  `window-state.json` (`window.agents_order`, `window.agents_mine_only`;
  neither written while it is the default).
- **A row** (radius 12, the dialog colour on the strip's divider colour,
  padding 14 × 16; the selected colour while hovered): the state's dot
  (10 px, its group's colour; by machine, its state's), the program's mark
  (16 px, as the agents section draws it, dulled once exited), the line
  (14 px, 500 weight; as the agents section's) over where it runs
  ("api · studio", the session and, off this machine, the machine's name;
  muted), who, how long, and one bordered 32 px button. **Who**: who
  started it ("started by you", "kai’s agent"), then who drives ("you
  drive", "kai drives") and who else watches ("kai, mia watching"; past
  two, "kai, mia +2 watching"), each after " · "; nothing for what isn't
  known. A helper says whose in place of who started it:
  "helper of refactor auth", its parent's line (its agent's title, else
  its title, else its address). "Mine only" keeps helpers of yours: they
  are started by their parent's starter.
  **How long** in this state (mono 12 px, from its machine's `since`):
  "<1m", "14m", "1h 5m" (whole hours "3h"), then days "2d"; nothing once
  exited, or where it isn't known. It moves on once a minute, and only
  while the view is shown: the window then has a due time for the next
  row's change (`age_due` in `ui/mod.rs`), and none otherwise. The rows'
  columns line up: the widest button, who's widest words (150 to 260 px),
  how long's 56 px.
- **The button** (D26): needs you, and you may drive it now (you
  drive, or nobody does): **Answer**, which goes to its pane, focused;
  someone else drives: **Ask to drive** where you're an Editor, **Take**
  where you're an Owner (a machine this home owns), each doing what the
  pane bar's "ask" and "take" do, the daemon deciding, then going to its
  pane; a Viewer's: **Open**. Finished: **Review** (goes to its pane, where
  viewing it sees the turn). Working, Idle, Exited: **Open**. A click
  anywhere else on the row goes to its pane. Going to a pane this window
  has none of opens its session's tab as a row of the agents section does
  (`Workspace::open_terminal`), and the take or the ask waits until that
  pane is attached; one already taken or asked for asks nothing again.
- **Empty**: "No agents on your machines or in sessions shared with
  you."; with agents that **Mine only** hides every one of, "No agents
  started by you. Turn off Mine only to see every agent."
- **Narrow**: a row keeps at least 200 px for its line; where it would
  have less it drops who, then how long (every row alike, so the columns
  stay lined up): with the sidebar at 260 px, a 960 px window shows
  everything, the sidebar at 400 px drops who, a 640 px window drops both.
  The title's line is cut to fit.
- **Live**: drawn from the listing each frame, so a row moves group as
  its agent's state changes (the daemon's events), and the wheel over the
  view scrolls its groups under the header, held within what there is.

## Tab strip [10]

One strip across the top of the content area, showing **tabs from every
session**, grouped: each session's tabs sit together behind a small label
with the session name (and the machine, when not this one). Switching tabs
switches sessions as needed. It is the only thing above the panes, and it
is thin (about 30 px).

**Several windows** (built; below, "The
window"): each window has its own strip, showing only the tabs it holds,
its groups in the app's order. **Dragging a tab
out** (built; `ui/dragout.rs`): once the
pointer is more than 40 px above or below the strip, or outside the
window, the tab is out (over the window's own panes too, so a maximised
or full-screen window can drag one out). The strip closes up where it was
and the tab follows the pointer anywhere in the window; beyond its edge
there is only the pointer. Over another of the app's windows (macOS and
X11, which say where windows are), that window draws the gap in its strip
where the tab would land; let go there it moves into that window, at the
gap, else where its session's group is there, and that window comes
forward; the window it left closes if that was its last tab. Let go
anywhere else, it opens in a window of its own, at the source window's
size and with its sidebar, placed so the tab lies under the pointer, and
takes the focus. A window's only tab let go outside every window goes
back. On Wayland a window learns nothing of where it or the others are: let
go outside its window, a tab opens a new window wherever the compositor
puts it, and moving into another window is `tab.to-window`. Escape, or the
window losing the focus, puts it back; the 9th window is refused and the
tab goes back. `state`'s `drag` has `out` and, out, a `target` of
`"new_window"`, `{"window", "strip", "before"}` or `null` (it goes back);
`windows[].screen` is each window's area on the screen (none on Wayland).
A pane to a tab of its own, and panes moved within their tab, in a solo
session, are built in the one window (below), and so is a session's Owner
taking a shared session's pane into a private session (below).

**Two homes** (built; `model/workspace/tabs.rs`): a
session's tabs and splits are its machine's structure only while it is
**shared**, as its daemon says (`Session::shared`, never worked out
here); a **solo** session's are this device's own, kept in `window-state.json`
(`layouts`), never sent. Every edit to a solo session (a split, a new tab,
closing a pane or a tab, moving a tab, a divider's ratio) is drawn and
kept here at once, as soon as the terminal it starts has started, and is
never refused for its machine not answering (a split and a new tab still
need it, to start their terminal; closing, moving and ratios don't). A
terminal new to a solo session (another device's split, `yori new`, one
started at the command line) gets a tab of its own at the end of its
session's group; "new" is one this device has
neither placed nor seen listed, so a pane closed here stays closed, and a
helper stays in no tab until opened. A pane whose terminal
leaves the list leaves its tab, as on a machine. While a session is shared
this device keeps a copy of its structure as its own, so when it goes solo
(the last other person leaves or is removed) nothing moves and each device
carries on alone. A member's device is told a session is solo only as their
role there is taken away (its machine drops the structure before it closes
their connection): from then on what their device shows of it is its own, as
a forgotten machine's tabs are. It
stays as that copy last had them (or side by side, as they saw it if no
Owner's device had given it tabs), to be detached saying why, never dropped
first; it never follows the session's terminals or gains a tab; each pane or
tab closed goes at once, sending nothing; and its copy leaves `window-state.json`
with the last one closed. When it becomes shared its machine has no tabs of
it: an Owner's device that keeps a layout of it gives it that as its first
(`Begin`), once, before any edit of its own waiting there; the first the
daemon hears from wins. What this person closes in a shared session leaves
this device's copy as the close is sent (and is in it again if the machine
refuses), so a session they emptied, its terminal still running, is given
nothing back, now or at the next launch; one emptied by anyone else is, by
each device that still keeps a layout. Until then a member (Viewer or Editor) opening it
sees its terminals side by side, read-only, in their strip only. A solo
session this strip showed before two homes (a group of `window-state.json`'s, its
machine's structure now dropped) shows its terminals
side by side; one never opened here stays out of the strip until opened, as
before. A session its machine hasn't listed yet (one just started
there) is this device's own until it is. Every daemon that can connect
has every feature the app uses (sessions, updates, two homes,
worktrees, conversations, chat and the rest, all there since 0.1.1), so
the app asks none of them and has no path for a daemon without one.

Built: the app's tabs are each
shared session's structure (kept by the session's machine), and each solo session's this device's own (above). The strip shows every session with tabs, on every machine
the app keeps a client of, as one group of tabs behind
its label, the session's name, then ` · ` and the machine's name where
it isn't this one; a group of one tab keeps its label. The strip draws
less (`model::strip_names`): a
session whose shown terminal isn't in a pin's folder says where that
terminal is now (its folder's last part, `~` at home, so never the
person's user name), one in a pin's folder its session's name; and a
machine's name only where another group in the strip says the same, then
on each of those not on this machine. The label stays what a click and
`state` go by. Groups are in
this device's own order: a session's group comes at the end when it
first appears, and dragging a group by its label moves it. Tabs within
a group are in the structure's order, the same on every device, and
dragging a tab moves it within its group only. ⌘1–9 select the strip's
first nine tabs across groups; the previous and next tab keys cross
groups and wrap; `tab.next-session` and `tab.previous-session`
(provisional keys ⌘⌥] and ⌘⌥[ on the Mac, Ctrl+Shift+Alt+PageDown and
PageUp elsewhere) go to the next or previous group's first tab. Jump
anywhere lists every open tab, one on another machine saying where.

The app draws its own edits at once (a split, a new tab, closing a pane,
moving a tab, a divider's ratio), each with ids it makes, and, for a
shared session, sends them to the session's machine one at a time in order, each once every
terminal it names has started; what the window shows is the daemon's
last structure with the edits not yet answered drawn over it. An edit
the daemon refuses is dropped, so it is undone in the next frame, and
the pane bar says why for 5 s (`that pane was closed on desktop`). An
edit to a shared session is never kept for later: while a machine isn't
answering, or hasn't since launch, its shared sessions' tabs are read-only
and an edit there is refused at once, saying why. A session with no structure (started at
the command line) gets one tab of its terminals side by side the first
time it's opened, written to its structure; a session with tabs shows
them on every device without being opened. Closing a pane or a tab ends
nothing. A Viewer closing a session's last tab only hides its group from
this strip; a session with no structure that a Viewer opens shows its terminals side by side, read-only, in their strip only. At most 128 tabs are open on a device: the
129th is refused, saying so, and tabs past it that other devices opened
aren't drawn. A connection has 256 channels, shared by attached
terminals, file transfers, commands run there, chat watches, invites
waited on and pairing: before a terminal starts or a listed one attaches
the app counts what it holds open on that machine (its attached panes and
the terminals it asked to start, its chat watches opening or open, the
Share dialog's invites, and on this machine the nearby watch and a
pairing under way), and at 256, or at 512 terminals in all, it says
"close some panes first: at most 256 channels are open to one machine
(its terminals, chats, invites and pairing), and 512 terminals in all"
and sends nothing: a new session, tab or split is refused where it was
asked, a listed terminal's pane says it. A terminal that started always
attaches. A request that holds a channel only while it runs (a file read
or saved, a command such as a git read) isn't counted: near 256, as many
of those as are running at once can meet the machine's own refusal, each
said where it was asked. The settings tab sits at the strip's end, after every
group.

**Each tab is its icon**, the selected one too: 12 px,
10 px either side, so 32 px wide. The icon is the tab's focused pane's
program's mark (the pane bar's, but at full strength, not dulled), else
`>_`; a settings tab's is the gear, a file's the page. Every tab's icon
and title are in the text colour (`text`), the group labels in the
sidebar rows' colour (`secondary`): brighter than the board's muted tabs
and label-coloured labels, as the owner asked (2026-11-12: "brighten the
tabs up making the text more white and the icons not faded out"); in
Yori Light those are its darkest text colours, for contrast. The
selected tab shows by its background (`selected`). There is no state dot; the only mark a tab
has is the **bell mark**, below. Hovered (or being
dragged), a tab widens to show its title after its icon (up to 200 px)
and a small x at its end, 16 px, which closes the tab: each of its panes
as ⌘W closes it (so its terminals end as closing panes ends them, Closing
and ending below). Its label is "Close tab api ⌘W", the key named only
for a tab of one pane, where ⌘W does the same. A title in a tab drops the
symbols a program puts first: an agent's `✳` or spinner, a `*`, spaces
(any leading symbol that isn't ASCII, and `*`; a leading `~`, `/` or `.`
stays). Group labels ("api · build") are as they were. `state`'s
`tabs[].rect` is the tab as drawn, 32 px wide unless hovered.

**The strip's right end** (the owner, 2026-11-12): `+` comes right
after the last tab, and **Jump anywhere's box** sits at the strip's right
end, a card of its own 10 px from the window's edge and 36 px high (the
Float look; before, the board's 26 px ⌘K button 8 px in),
its magnifier and key, "⌘K" or "Ctrl+Shift+K", in the muted
colour; its label "Jump anywhere ⌘K"); its key and what it does are
unchanged. When the strip's labels and tabs, each tab counted as its
icon whatever is hovered, wouldn't fit beside `+` and the box with its
words, the box is its magnifier alone (26 × 26, the same label as its
tooltip) before anything else gives way; hovering a tab never changes
it. `state`'s `strip.jump` is its rectangle and whether it's `compact`.

When the strip is full (its look as the
owner answered): the hovered tab shrinks to 72 px with its title
ellipsised (the others are their icons only), then labels
to 6 characters, then the strip scrolls sideways
(the wheel or trackpad over it, or a tab or a group dragged to either
end), each end fading when there's more beyond it; the selected tab is
always in view, but for while a tab or a group is dragged, below.
Dragging a tab never moves the window; only the strip's empty end past
`+` does.

**While a tab is dragged, or a group by its label**, the strip scrolls only
while the pointer is at or past one of the ends of the part the tabs scroll
in (`state`'s `strip.rect`: at or left of its left edge, at or right of its
right edge, at any height), towards the tabs out of view there, and only
while there's more beyond that end. It scrolls steadily, 360 px a second
(ten tabs) however far past the end the pointer is, for as long as it
stays there, the pointer moving or not: a step each display refresh, on
a timer that runs only while it lasts, a late step counting for at most
100 ms. As it scrolls, a dragged tab's slot moves on over the tabs that
come into view (a pointer past an end counts as on the strip's last pixel
there), and a dragged group moves on over the groups that do. The strip
never scrolls because of where the dragged tab or group landed: the
selected tab is not kept in view during a drag, so nothing slides under a
pointer that hasn't moved. Once it's dropped the selected tab is brought
into view as ever (a group's first tab is the selected one: pressing its
label shows it). `state`'s `strip.drag` says what's dragged: `{"tab":
"t8"}` (once lifted), `{"group": "t2"}` (its first tab), or `null`.

**What drags shows it** (the owner's
request): over a tab, a tab group by its label, a pin, a group of pins, a
machine's row and a pane's bar (where its pane can be dragged) the
pointer is the open hand; while one is dragged, the closed hand. Nothing
else is drawn. One rule says what drags (`Target::draggable`, and
`Workspace::pane_lifts` for a bar). `state`'s `window.cursor` is the pointer
(`grab`, `grabbing`, `pointer`, …).

**Dragging a tab**: a press shows the
tab and lifts nothing; moved more than 4 px, it lifts. Lifted, it shows
its title, is drawn on the selected fill with the focus ring's border at
60%, and follows the pointer along the strip, held where it was taken.
The other tabs of its group make way: a faint slot (the selected fill at
35%, the focus ring's border at 20%) opens where it would land, by where
the pointer is among the group's other tabs as they lie without it, so
nothing moves under the pointer as the slot opens. It lands there when
let go, before the tab after the slot or at its group's end (the
session's order, as `MoveTab`, refused as before for a Viewer or a
machine not answering). Over another session's group the slot goes back
where the tab was, and let go there it stays, the footer saying "a tab
stays in its session's group". Escape, or the window losing the focus,
puts it back with nothing changed. `state`'s `drag` is
`null`, or what is lifted (`kind` `tab` or `pane`, `id`, `rect`) and where
it would land (`target`: `{"strip": before}`, a tab's id or `null` for its
group's end; `"back"`; `{"pane", "side"}`, `side` one of `left`, `right`,
`up`, `down`, `swap`; `{"private": true, "before"}` for an Owner's pane
of a shared session over a strip, `before` the first tab of the group its
new session's group would land before, or `null` after every session's
group; or `null`); a tab being dragged's `tabs[].rect` is
its slot. A group dragged by its label still
moves as it passes over another group, lifted on its backdrop, its border
the focus ring's at 20% (as the focused pane's border was before it went
to full strength); a machine not answering dims its tabs' icons (their
dots, when tabs had dots), and one shown from the launch cache dims its
whole group.

**The launch cache**: the app keeps each machine's last
session list, with each session's structure and whether it was shared, and
its pins, in `YORI_APP_HOME/machines/<machine's fingerprint>.json` (0600,
written on a thread of its own each time the machine lists its sessions), at
most 1 MiB a machine (sessions left out from the last, those with no tabs
first, until it fits; a bigger file is never read) and 64 machines (the
least recently written dropped first). A session kept there is the
app's own record of it, never one its daemon said: it keeps no role (until
its machine answers, this home's role there is the one the machine gave
when it let this home in), and one an app from before sessions could be solo wrote, which
doesn't say whether it was shared, is read as shared, its kept tabs its
machine's. At launch each is shown, dimmed
and read-only (a solo session's tabs, this device's own, dimmed but not
read-only), its panes saying what they wait for ("connecting to the
daemon…", "build isn't answering"), until that machine answers; then it
is replaced whole by what the machine says, and the panes attach. A machine with tabs in the strip, cached ones too, is kept connected even past the 32 clients. Their dots followed the sidebar's colours: the dulled working colour while not answering, grey while offline, refusing this machine or not reached yet; now tabs have no dots, and such a machine's tabs' icons are dimmed.

## Pane bar [15]

A quiet bar (40 px, over a 1 px rule) at the top of every pane. It must
never compete with the terminal for attention:

- **Neutral.** No bright colours: lime stays on the focused pane's ring.
  State is an 8 px dot in a dulled colour; the diff numbers are dulled
  green and red. Icons are 12 px and dim, and brighten on hover.
- **Soft pills for what's clickable** (the Float look): the
  branch, the diff and who drives each sit on a soft pill in the pane's
  colour lightened a little; the buttons sit together on one rounded
  track, each round. The title is semibold in the text colour, the folder
  in the bar's muted grey.
- **Small words**: the title 12 px, the
  folder, branch and other words 11.5 px, the diff's counts 11 px mono.

Left to right:

- the **program icon** [8] (from the agent catalog), small and desaturated;
- a **state dot** (running, or the agent state) and the **title**;
- the **folder**, the **branch** [13] (click: branch switcher) and the
  **diff** as `+48 −12` (click: changes view);
- **who drives**, on a pill with their dot, its action ("Ask", "Take",
  "Cancel", "Hand back") a small solid button inside it;
- the session's **members** as 22 px avatars, overlapping, dimmed while
  they look elsewhere;
- icon-only actions on one track: **invite** (opens Share), split, zoom,
  close.

When the pane is narrow, items drop out whole in a fixed order rather
than wrapping (below).

Part 1 has a minimal pane bar: the state dot and title, the
folder, who drives (only when it isn't you), "screen is 120×40, cropped"
when watching, and the split and close actions. In a narrow pane the
folder drops first, then the title shortens.

### The pane bar in part 2

Built, with its git reads (the
Workspace board's two bars). `model::panebar` says what a bar shows.
`ui::panebar` draws it at 40 px by default, with padding 0 8px 0 10px
and gap 8px. A theme or layout can set `pane.bar_height` from 0 to 10,000.
From the left:

- the **program's icon**, 12 px: the catalog's mark for a program the
  catalog knows while it runs (the daemon's foreground program,
  `Terminal::program`, matched by name, below), dulled, else the
  **terminal window** icon (a rounded box with a prompt chevron, 11 px, in
  the bar's muted colour), a plain shell's too.
- the **state dot** and the **title** (the program's, else its command),
  then what's wrong if anything (part 1's notes, "build isn't
  answering", refused edits). For an agent the dot takes its
  state, dulled as the bar's are:
  needs you `#9D5A5A`, finished `#4CC38A`, working `#A88550`, idle as
  running's; Yori Light `#B04848`, `#2E9E6A`, `#A8742A` (the theme's
  `bar_needs_you`, `bar_finished`, `bar_working`);
- no path: how another machine is reached is its sidebar row's and its
  card's to say, never a pane's (the path chip once drawn on every
  pane of another machine is gone);
- the **folder** (`~` for its own machine's home, never another
  machine's: this machine's, or another's as its daemon resolved it in
  listing its `~`. When a pane attaches on a machine this home is an
  Owner of whose home the app doesn't know yet, the app asks that machine
  for its `~` listing, the folder tree's own owner-only request within
  its bounds, once a connection, and again after a reconnect only if the
  home is still unknown; it expands and shows nothing in the sidebar.
  Until it answers, and always on a machine that only shares sessions
  with this home, the whole path), the
  **branch** (the commit's first seven
  digits when `HEAD` is detached) and the **diff** `+48 −12` (11 px mono,
  the theme's dulled `bar_added` and `bar_removed`): lines added and
  removed in tracked files against `HEAD`, staged and not. They are plain
  text, brighter (the branch) or underlined (the diff) when hovered;
  clicking the branch opens the branch switcher, the diff the changes
  view (below). The branch has the branch icon (the changes
  view's: two commits and a branch, 12 px) before it and a small down
  chevron (7 px) after it, both in its colour, so it reads as something
  that opens a list; they drop with it.
- the **port chips** (built, M8f; `model::panebar::ports`): after the
  diff, a soft pill for each TCP port the pane's terminal listens on,
  as its machine's daemon tells it (`Terminal::ports`, kept current in
  its session list, each port once however many addresses it listens
  at): `3000 ↗`. Past two, the first and `+2`, whose menu (the pane
  menu's look, at the pointer) has the rest, a row each. Shown only on
  a machine this home is an Owner of: the daemon tells nobody else, and
  a session shared with you shows none. One click opens the port in the
  person's default browser: on this machine's own pane at
  `http://localhost:<port>`, directly; on another machine's, this
  device's daemon is asked for a forward of it (`Client::forward`, the
  one it holds if it does) and the browser opens at
  `http://localhost:<local port>` once it answers. A forward listening
  here at another port, because this one is taken, shows it,
  `3000 → 3001 ↗`, and the footer says why in the daemon's words. A
  refusal ("nothing listens on build:3000", "only an owner of this
  machine can open its ports", an older daemon's own) is the pane's
  note for 5 s, as every refusal on a bar is. Nothing is checked first
  (Q4): the daemon decides. Each chip is a button, `Open port 3000 of
  build`, and so is each row of the menu; `+2` is `More ports of
  build`.

From the right: **close**, **zoom** (the corner arrows; drawn only on a
pane in a tab of more than one pane, or on the zoomed one:
`state`'s `panes[].bar.zoomable`) or, in its place on a pane of a solo
session's split that isn't zoomed, **move to a tab of its own** (a tab
over a pane, an arrow rising out of it; `panes[].bar.to_tab`; a shared
session's panes, which can't leave their tab but by its Owner's private
move, keep zoom), and **split**, the
**members** (everyone watching the terminal, as avatars in their colours,
you last, only when someone else is there: Presence below;
part 2 drew everyone else as initials in one neutral colour), and
**who drives**, in the hand-off board's words (Presence and
control, below), its dot in their colour ("kai drives · ask"). A Viewer
can't drive, so its pane says only who drives ("kai drives"), and ⌘J
there drives nothing and says why in the footer, "viewers can't drive",
the daemon's own words, without asking it; the role is the one the
session's machine says this home has there now (`Session::role`),
else, until it has answered since launch, the one it gave
at joining, never from a client's guess. The bell's mark and "cropped" stay
as part 1 drew them. The **invite** button (the person with a plus,
"Invite people ⌘S") is drawn before split on a session's
pane on a machine this home is an Owner of, never in a session shared
with you; it opens the Share dialog (below). In a narrow pane it drops
after the branch, before zoom and split (`Piece::Invite`; ⌘S still opens
the dialog). `state`'s `panes[].bar.invite`. The **chat button** is drawn
left of invite, and never drops: see "Chat in the app" below.

**A narrow pane**: a title wider than the room left for it shortens
first, to an ellipsis, down to a least share of the bar (a third,
`model::panebar::TITLE_LEAST_SHARE`). Once it would be pushed below that
share, pieces drop whole, never wrap, in this order: the bell's mark and
"cropped" (part 1's), then the folder, the diff, the members, the port
chips (all of them, `+N` too), the branch, invite, zoom and split. Once
every droppable piece is gone, the title and the note shorten in
whatever room remains (the title first, to at least 8 characters, then
the note). The icon, the dot, who drives, the chat button and close
never drop. `state`'s `panes[].bar.dropped` lists what a drawn bar left
out, in that order.

**Zoom**: the corner arrows, or `pane.zoom` (provisional keys
⌘⇧↩ on macOS, Ctrl+Shift+Alt+Enter on Linux), fill the tab with that pane
until it is zoomed again or another pane is focused; the arrows stay in
the title's colour meanwhile, and the tooltip says "Zoom back". It is this
device's own, never in a structure; the terminal follows the zoomed pane's
size only when this pane drives it.

**A pane to a tab of its own, and panes moved**, in a solo session, this
device's own edits of its own layout: nothing is sent, and the pane keeps
its id, its terminal, its attachment, its screen and its scroll.
- **By its bar**: pressing on the bar where nothing is a button (the
  icon, the dot, the title, the note, the folder, the empty middle) and
  moving more than 4 px lifts the pane; a click there only focuses it. It
  dims to half strength in its place, and a tab of its icon and title
  follows the pointer. A zoomed pane's zoom ends as it lifts.
  - **Over the strip**, its session's group makes way as for a tab: let go
    there, it becomes a tab of its own at the slot (over another group, or
    the strip's ends, at its group's end), selected, its pane focused.
  - **Over another pane of its tab**, the part it would take is drawn in
    the accent (16% fill, 75% border): the half nearest the edge the
    pointer is near, or the whole pane in its middle half each way. Let
    go there, it goes beside that pane on that side (splitting it in half)
    or the two swap places; focus goes with it. A split that would leave
    a pane under 20 columns by 5 rows is refused, saying so.
  - **Anywhere else**, it goes back. Escape, or the window losing the
    focus, puts it back.
- **A tab of one pane**: its bar drags its tab, as dragging the tab does.
- **`pane.to-tab [pane] [before tab]`**, "Move pane to a new tab"
  in Jump anywhere, rebindable, with no default key, and the bar's button:
  the pane becomes a new tab right after its tab (or before the tab
  named). In a tab of one pane it's refused: "it's its tab's only pane".
- **A shared session's panes stay in their tabs**: the pane doesn't
  lift, and its bar says why for 5 s, "api is shared: its panes stay in
  their tabs"; `panes[].bar.movable` is `true` or those words. The one exception is the private move, next.

**The Owner's private move** (built; `model/workspace/private.rs`): a
session's Owner takes a pane's terminal out of a **shared** session into
a private session of their own. The session's machine decides all of it
(who may, every refusal and its words, the new session's name, an agent's
helpers going with it, closing the others' panes); the app asks (`Client::move_to_private`) and shows what it is
told.
- **Only a pane of a split**: a tab's only pane never
  goes private, whatever else its session has. Its bar drags its tab, as
  everywhere; "Move pane to a private session" there is refused at
  once, "it's its tab's only pane", as `pane.to-tab` is, and nothing is
  asked; its machine's daemon refuses any client that asks (`api/2 is its
  tab's only pane: it can't leave api`).
- **By its bar**: a pane of a shared session's split lifts for an Owner
  of that session, by the role its machine says this app has there
  (`panes[].bar.private` is `true`), as a solo session's pane lifts. Over
  another pane nothing takes it (a shared session's panes stay put); over
  the strip a slot for a group of its own opens between the sessions'
  groups, at the boundary nearest the pointer. Let go there, its machine is
  asked; anywhere else, or on Escape, it goes back. An Editor's or a
  Viewer's pane doesn't lift, in the words above, and neither does an
  Owner's while its machine isn't answering, saying that.
- **"Move pane to a private session"** (`pane.to-private [pane]`) in Jump
  anywhere, rebindable, with no default key: the focused pane's (or the
  named one's) machine is asked, whoever picks it and whatever the
  session, but for a tab's only pane.
- **Nothing is drawn until its machine has done it.** A refusal is said
  on the pane's bar for 5 s in the machine's words ("only an owner of api
  can move api/2 to a private session", "api isn't shared: api/2 is
  private already", "api/4 is a helper of api/3: it moves only with it",
  "api/t, a helper of api/3, is its tab's only pane: api/3 can't leave
  api" (the app checks nothing of helpers itself);
  from the client crate, "that machine's yori is older: it can't move a
  terminal to a private session (update it)"), and nothing changes.
- **Where it lands**: once its machine lists the terminal in its new
  session (`api-2`, a solo session, so its layout is this device's own)
  and the old session's tabs no longer show it, the new session gets one
  tab of that terminal, in the window it was asked from, shown, its pane
  focused; its group where it was let go on the strip, or, by the
  command, right after the group it left. It is **the same pane**: the
  terminal keeps its id, so its attachment, screen and scrollback carry
  on, nothing detaches, and typing goes on. An agent's helpers go with it
  and, as helpers do, get no tab until opened. The tab it left closes up
  as when a pane closes. On the Owner's other devices the pane closes with
  the session's tabs, and the new session is in the sidebar.
- **The others are told nothing**: their pane on it goes as the shared session's tabs lose
  it, as any pane closed elsewhere does, focus going as then. No
  bar and no footer says why or who moved it, the new session is never
  named to them or listed, and no session's history records the move.

**A machine not answering**: its panes' bars keep their place; the
dot turns the dulled working colour (`unreachable`), the note says "build
isn't answering", and the branch, diff and port chips keep their last
values at half strength until it is heard again.

**Branch and diff are read** by an exec on the terminal's
machine (`Client::git`), which its daemon allows an Owner of the
machine only: a shared session's panes show no branch or diff, and the
daemon would refuse anyway. Whether a machine has git is checked first
(`Client::has_git`), and again when the window gains focus; a machine
without git shows no branch or diff anywhere, and says nothing. A folder
outside a repository shows none either. For **shown panes only**
(`model::git`), a read is asked for when a pane attaches, when its folder
changes, when a pane that was hidden is shown again, when the window
gains focus, after the app itself changes the repository, and
once a pane's output has been quiet for 2 s after some, at most once
every 5 s per repository. One read per repository at a time (one asked
meanwhile follows it); at most 4 in flight per machine, at most 64
waiting, oldest first, past which a new one isn't queued. The daemon
ends a read after 10 s; one that fails keeps the fields as they were.
Nothing is read on a timer: an idle window reads nothing and wakes for
nothing (the only deadline is a pane's 2 s of quiet, or a read held back
by its 5 s, each only while one is pending).

### Find in a terminal (built)

⌘F (Ctrl+Shift+F on Linux and Windows; `terminal.find`) on the focused
terminal pane opens its **find field** at its terminal's top right,
under the pane bar: the file viewer's field (the dialog's colours,
a magnifier, the words, then "3 of 20", "no matches", or what's wrong
with a pattern, such as "unclosed group", with nothing found), then
**Match case** ("Aa") and **Regex** (".*"), lit while on, the previous
and next match, and close. Every match in view is lit behind the text
in the accent at 25 %, the current one at 55 %, as the viewer's.

It finds as typed, plain text with case ignored unless asked, in the
pane's own screen and its history (the history the daemon sent when it
attached, then what came since), at most 100 000 matches; a regular
expression matches each line on its own. Nothing is asked of the
daemon: the search is the client crate's (`yori_client::find`, which
the viewer's find uses too) over the lines the pane holds;
`model::pane_find` keeps each pane's find and `ui::terminal::find`
draws it. The match gone to is the one it was while it still matches,
else the first at or after the view's top, else the last above it; the
pane's own view scrolls to show it, a third of the way down.

While the field is open on the focused pane it takes the keys, none
reaching the program: Enter or ⌘G (`terminal.find-next`) goes to
the next match and Shift+Enter or, on the Mac, ⌘⇧G
(`terminal.find-previous`; off the Mac Ctrl+Shift+G is ⌘G already) the
previous, wrapping, each scrolling the view to it; ⌘F again selects the
field's words, so what is typed next replaces them; Escape closes it.
The app's other keys still run, and a paste or an input method's text
goes into the field. Plain Ctrl+F stays the program's, and with the
field closed so do Ctrl+Shift+G and ⌘G. A pane keeps its words while it
lives: ⌘F opens the field with them selected, found again. ⌘F and ⌘G
are one key each wherever find works: the viewer's while a viewer or a
changes view has the focus, a terminal pane's otherwise
(`model::find_keys`), and anywhere else they are a program's.

Output is found again as it comes, at most every 200 ms, and the count
follows it; a view on a match doesn't follow the output, so it stays on
the match. Escape or close takes the field and the lit matches
away and leaves the view where it is; the wheel, or a key typed to the
program, brings it back to the live screen as before. In a
full-screen program (the alternate screen) find sees only what the
program shows, found again as it draws; the history under it is out of
reach until it ends. `state` says each pane's `find`.

## Presence and control

- Every member has a stable colour, used for their avatar, their driver
  chip and the ring on the pane they drive.
- Show which pane each person is looking at (a small avatar in the pane bar).
- Requests to drive appear as a card the driver accepts with one key (⌘Y)
  or turns down ("Not now"). Control changes are announced in the pane,
  briefly, never with modal dialogs.

### Control (built; D26)

The Handoff board.
`model::workspace::drive`, `model::pane`, `model::panebar::control`,
`ui::scene::ask_card`. The daemon decides every move (D3) and tells
how control moved and to whom (D27);
the app asks and words what happened, guessing none of it.

- **Between people, not windows** (D26): every window of this machine's
  owners types into a terminal at once (this app, a `yori attach` window,
  the app on another of the owner's devices), the terminal following the
  size of the one that last typed (or was resized while looked at). One
  person drives when other people are there. A pane whose person drives
  is a driving pane, whichever window leads.
- **The pane bar's words**: "kai drives · ask" (an Editor), "kai
  drives · take" (an Owner), "kai drives" (a Viewer), "asked kai ·
  cancel" while this pane asks, "you drive · hand back" while others
  watch, nothing while you drive alone, and "nobody drives · type to
  drive" when nobody does: the first key typed then takes it and is sent
  (D26). The last word is a link doing what ⌘J does, brighter when
  hovered (`Target::DriveLink`). `state`'s `panes[].bar.driver` says the
  words, `bar.link` the link's.
- **Keys into a pane another person drives** go nowhere and say so in the
  needs-you colour: the bar's words become "kai drives:
  your keys go nowhere · ⌘J take" (an Editor's "· ⌘J ask"; a Viewer's
  "you're watching: kai drives"), its dot the needs-you colour, and the
  same line shows as the pane's note for 3 s. Nothing is predicted there.
  `bar.needs_you`, `panes[].announced.needs_you`. A paste (⌘V) and an input
  method's text go as keys do: while driving, as the first key when nobody
  drives, and nowhere, said so, into a pane another person drives, where
  nothing is composed either. A first key that loses to another person's
  (theirs reached the daemon first) is said the same way, once the daemon
  says that pane's keys went nowhere (`Event::KeysGoNowhere`, once a
  streak).
- **⌘J** (`drive.take-or-hand-back`) does the one thing the bar
  offers: an Owner takes at once; an Editor asks (and takes what nobody
  drives); while asking (from this window or another of yours) it
  cancels; the driver hands back (`HandBack`): the daemon gives it to
  whoever drove before this pane's person did, if they still watch and
  may drive, else to nobody. The app
  keeps no "who drove before". An Owner who'd rather ask has `drive.ask` in Jump
  anywhere.
- **The driver's card**: inside the driver's pane, at its bottom
  right over the terminal, 280 px wide or the pane's width less 16 px: the
  first asker's 28 px avatar in their colour, "**kai** asks to drive" with
  their fingerprint's ends, "and 2 others" when more ask (its tooltip names
  them), "Hand over" (the accent) and "Not now", and "⌘Y hands over from
  the keyboard". It takes no key from the program: Escape and Enter reach
  the program; the buttons are clicked, and **⌘Y** (`drive.hand-over`)
  hands over to the first asker of the focused pane, saying "nobody asks
  to drive this pane" with none. The askers come in the order the daemon
  keeps their asks, one per person (`Present`'s `ask_order`). The card goes
  when the ask ends. Clicks on the rest of it do nothing. For a terminal nobody
  can see in this layout, or with too little in view to read the card over, it is
  in the middle of the window and says which terminal it is about ("api/1 · zsh");
  ⌘Y answers it there unless someone asks for the focused pane too.
  `panes[].card`. An ask on a pane not shown: its tab's label shows the
  asker's avatar in place of its icon (`tabs[].asker`) and the footer says
  "mia asks to drive api/1".
- **Handing over to anyone**: `drive.hand-over <person>` in Jump
  anywhere, one entry per person who watches the focused pane's terminal
  and may drive ("Hand over to kai"; two of one name told apart by their
  fingerprint's ends). `drive.not-now [person]` turns an ask down from
  the keyboard.
- **Announcements**: a one-line note at the bottom of the pane's
  terminal for 3 s, the card's style without buttons, worded from what
  the daemon says moved control (`Event::ControlMoved`): "kai
  took control" (taken from you), "matt handed you control: your keys go
  here" (handed to you by someone else), "kai handed back: you drive"
  (handed back to you, whichever of kai's windows, or of yours, it went
  through), "laptop made you a viewer: you watch api/1" (you were lowered;
  "an owner made you a viewer" when that owner's device isn't in the
  session), "nobody drives api/1
  now" (someone else stopped, left, was lowered or handed back to nobody;
  never for a program that ended); how this pane's ask ended, "kai said not
  now", "kai didn't answer", "alice drives now: you asked them instead"; and
  to the driver, "mia asked to drive: no answer, so the ask ended". What
  your own person did, from any window, says nothing.
  `panes[].announced`. A daemon's refusal (the 10 s after a "Not now",
  `Event::NotNow { by, seconds }`: "kai said not now: ask
  again in 7 s") is the pane's error, as any refusal.
- **The ring**: the driver's colour at 33% on a
  pane someone else drives, the accent at 40% on one you drive while
  others watch.
- **Who is you** (D26): as the daemon says it (`you` in `Present` and
  `MemberInfo`): every connection of
  this machine's owners (its own socket and its devices, one person) to
  an Owner of the machine, else the connections of the same key. The
  client crate's `Member::is_you` carries it, so the app's avatars,
  ring, bar and hand-over list, and `yori attach` the same.
- **Narrow places**: the action and the
  pane a line names are never cut. Too narrow, the bar's words go shorter
  ("mia drives · ⌘J take" for the needs-you line, still in its colour),
  then the words before the link shorten with the link whole; a note says
  the same shorter or wraps to two lines; the footer says "kai asks ·
  api/1" for "kai asks to drive api/1". `state` has what was drawn:
  `panes[].bar.drawn_driver`, `panes[].announced.drawn` (its lines) and
  `footer_drawn`.

### The Share dialog (built)

**Its look** (the Share board): no border on the card; the key
code panel a soft card, the key code a box for each of its parts
(`otter`, `lamp`, `49`, `river`) under a KEY CODE label; "They can" and
"Invite works for" each two segments on a track ("Watch only", "Watch
and drive"; a click still finds the long words, "Watch and drive when
handed control"), a member's role the same; People with access on a
soft card; the section labels in spaced capitals; every button a pill.
`model::share` says what the dialog holds, `model::workspace::share`
what its controls do, `bridge::share` asks the session's machine, and
`ui::share` draws it. The daemon decides every change (D3).

- **Where it opens**: the pane bar's invite button, ⌘S
  (Ctrl+Shift+S, `session.share`) and Jump anywhere, for the focused
  pane's session, only where this home is an Owner of its machine (its
  grant, as the workspace knows it). In a session shared with you there
  is no button, and ⌘S says "only an owner of kai-box shares its
  sessions", whole in the pane's 3 s note and as "owners only" in the
  narrow footer, without asking the daemon. A card over the window with a
  scrim (620 px, radius 18), taking every click and key;
  Escape, the close button and a click outside close it. Where the
  window is shorter than it, it scrolls (the wheel over it).
- **Another machine's session**: the same dialog, through the
  client this app keeps of that machine; its title line says the machine
  ("studio · 2 terminals"; the board's "started 3h ago" isn't said: the
  daemon doesn't list when a session started). Not answering, it says
  "studio isn't answering: sharing waits until it does" and makes nothing.
- **Key code only**: no "Invite link / Key code" choice until M8.
- **Choices first**: "They can" (Watch only, the default; Watch and
  drive when handed control) and "Invite works for" (10 minutes, the
  default; 1 hour), then "They join from", then the key code panel with
  "Nothing is made until you ask. The key code then works once." and
  "Make key code". Opening it makes nothing. Changing a choice while a
  code shows takes that code away (`InviteRemove`) and offers "Make key
  code" again.
- **They join from** (the ShareAnywhere board): two
  segments, "studio's networks" (the default) and "Anywhere, through its
  relay", and the line under them: "For someone on a network studio is
  on: their machine finds it there, or dials it by name.", or "For
  someone on any network. studio waits at its relay, relay.example.org,
  while the invite lives. The relay only passes encrypted packets between
  the two machines: it can't read anything, and it can't let anyone in."
  The relay named is the one a code for anywhere shown waits at (read
  from its `y1:` address by the client crate), else the machine's home
  relay as its client was last told it (`Client::home_relay`, read as
  "Anywhere" is chosen, `ShareEffect::ReadRelay`); until either is told,
  the line says "studio waits at its relay while the invite lives." The
  code is asked for the place chosen (`Client::invite`'s `JoinFrom`). A
  machine its client was told has no relay (`Err(NoRelay)`) makes
  none for anywhere: the line says why ("studio has no
  relay yet: …: no code for anywhere can be made.") and Make key code
  says it again; one that refuses anyway is said in its words as other
  refusals are. Choosing the other place while a code shows
  takes that code away, as it works only from where it was made.
- **The code**: "They run:", the code, and the whole line the
  joiner runs (`yori join otter-lamp-49-river --at studio.example`: this
  machine by its name, another by the address this home dials it at
  first, as `yori machines` lists it) with "Copy" beside it, which puts
  that line on the system clipboard (the app's own write) and says
  "Copied" only once the write succeeded. Under it: "Works for 10
  minutes, once. Or another address of studio they can reach. Give it to
  them alone: the six digits you both compare are what let only them in."
  A code for anywhere has the "anywhere" pill by KEY CODE and a quiet
  ring (`dialog_border`) around its panel; its line is `yori join <code>
  --at <y1: address>` as its machine gave it (`Invite::anywhere`), then
  "studio's y1: address, its key and its relay, is in that line." with
  "Copy address", which copies the `y1:` address alone; and "Works for 10
  minutes, once, from anywhere. Give it to them alone: …". Reopening the
  dialog shows a code this app made and still waits on, with the place
  it was made for. `state`'s `share` says `from` (`networks` or
  `anywhere`), `where_line`, `copied_address`, and the code's `anywhere`
  address.
- **The join**: the app waits on every invite it made while it runs.
  When someone proves the code, the dialog opens again over the window if
  it was closed, the question in place of the code panel, its border the
  accent: "kai (4f2c…a91e) wants to join api as an editor. Does their
  screen show 482 · 913?", the digits large, "Let in" and "Refuse".
  Only a click answers, and "Let in" and "Refuse" take none until half a
  second after the question shows (drawn dimmed until then), so a click
  meant for what was under the pointer as the dialog opened by itself
  answers nothing; no key typed before or after answers it; Escape
  refuses. A join never opens its dialog over something the person is
  doing (another session's dialog, a Remove being asked, Jump anywhere, a
  card, a question, a field being typed in): it waits, the footer says
  "kai wants to join api", and it is asked once nothing is open, or when
  that session's dialog is opened. Closing the dialog with a question up
  leaves it waiting for that dialog to be opened again. A join that ends
  first (the joiner gave up or timed out), or an invite taken away, takes
  its question with it. "Let in" says "kai joined api", and the list
  gains them; a refusal says "kai wasn't let in". If the connection to the
  machine ends, the invite is waited on again once it answers (the client
  crate's `InviteWait`, as `yori invite` does), and nothing is said unless
  it really ended. Quitting the app stops waiting.
- **People with access**: you ("owner · this machine", or "owner ·
  studio"), the machine's other devices ("Owner"), each member with a
  role in this session (avatar in their colour, name, "editor · here ·
  driving api/1 · key 4f2c…a91e", the role choice "Can drive" / "Watch
  only" and "Remove"), then each unused invite ("Key code, unused", "can
  drive · ends in 8 min", "Revoke"); with nobody else, "Nobody else has
  access yet: make a key code above to let someone in." Read when it
  opens, after every change it makes, and each time its machine says who
  has access changed (the client
  crate's `access_changes`, from `AccessChanged`, heard for the open
  dialog's machine, `ShareEffect::Hear`, again each time its machine is
  reached; read once per machine with any person card on it, "The person
  card" below), by this home or
  another owner, of invites or of members connected or not, within a
  moment and with nothing else happening; one read at a time, the next
  after it. Nothing is polled, and neither the window's focus nor the
  session's listing reads it. An invite's "ends in" counts down from the time
  left as its machine said it (`InviteInfo::expires_in`), so
  this machine's clock running ahead of it changes nothing.
- **Changing and removing**: the role choice sends `MemberRole`
  (the row waits until it's answered); "Remove" asks first in the row,
  from `Untrust`'s preview ("Remove kai from api? They are disconnected
  from it now: watching api/1, driving api/1."), with "Remove kai from
  api" and "Keep", and removes them from this session only; "Revoke" takes
  an unused invite away at once. A member lowered to Viewer while driving
  stops at once, and their pane says "laptop made you a viewer: you watch
  api/1" (the owner named only if their device is in the session, else
  "an owner made you a viewer"). Each row's ask is numbered, and its
  answer reaches the dialog of the window it was asked from, in front or
  not, while that dialog waits on it: one closed meanwhile and opened
  again, on this session or another, takes none. A person card offers the
  same role choice and Remove for a member (Presence, "The person card").
- **The footer line**: "One person drives at a time; everyone else watches
  until handed control. Who drove, and when, is in the session's
  history.", "session's history" a link in the
  secondary text colour, underlined (the text's colour hovered), that closes the dialog
  and opens the session's history tab (its label `Open
  the session's history`).
- **Security**: the code is in the dialog and on the clipboard only
  when copied; never in a log, the app's files or `window-state.json` (the
  `share` smoke check and S-061 look).
- **A member's role in the app** follows the session's machine: the role
  its daemon says this home has in that session now and keeps current
  (`Session::role`, from `SessionInfo::role` and `Change::Role`); until
  it has answered since launch (the launch cache keeps no role), the one
  the machine gave when it let this home in.

`state`'s `share` (null while closed): `machine`, `machine_name`,
`session`, `session_name`, `they_can`, `works_for`, `making`, `code`
(`{code, line, role, invite}`), `copied`, `question` (`{name,
fingerprint, digits, text}`), `said`, `unreachable`, `read`, `people[]`
(`kind`, `name`, `role`, `doing`, `sub`, `fingerprint`, `colour`,
`initials`, `invite`, `removing`, `busy`), and `waiting[]` (joins
waiting to be asked about: `name`, `fingerprint`, `deferred`);
`question.answerable` says its buttons take a click.

### The session history tab (built)

It shows the daemon's record (the client crate's
`session_history` and `history_news`), drawn to the Session history
board: a centred column (at most 860 px) in the
pane's card, the title 20 px, each day's entries on one soft card under
the day's label, and at each entry's right a tag for its kind
(`history::happened::kind`: access, invite, drive, terminal or session, from
the entry's own kind, never its words).
`model::history` holds a tab, `model::workspace::history` opens, closes
and feeds it, `bridge::history` asks the session's machine, and
`ui::history` draws it. Every entry is the daemon's values, worded by
`history::happened` from the language packs: in English the same lines
`yori history` prints (D27), but that a count's thousands aren't set
apart. The app works nothing out.

- **Where it opens**: Jump anywhere's "Session history"
  (`session.history`) for the focused pane's session, and the Share
  dialog's footer link. Only where this home is an Owner of the
  session's machine (as ⌘S checks: a courtesy; the daemon decides,
  and a refusal shows in the tab in its words). In a session shared
  with you Jump anywhere doesn't offer it, and `session.history` run
  anyway says "only an owner of kai-box reads its sessions' history",
  whole in the pane's 3 s note and as "owners only" in the narrow
  footer, without asking the daemon. `session.history <session id>
  [machine]` opens another session's (the automation socket's; Jump
  anywhere's takes none).
- **Its place**: a tab of its own, "api · history" (the session's name as
  listed now), a clock as its icon, in the session's group of the strip
  after the session's tabs and its changes and history tabs, as the
  changes view's (at the strip's end where the session has no tab here).
  One per session: opening it again goes to it. This device's own: never
  in the session's structure nor `window-state.json`, so it isn't there after
  a relaunch. Closing it (⌘W, its x) ends it; nothing else does.
- **What it shows**: "History of api" and "studio · newest first" ("this
  machine" for this one's), then the entries newest first under each
  day's heading ("WEDNESDAY 11 NOVEMBER 2026", the board's section label:
  11 px, upper case, spaced 0.8 px, the label colour), each its time
  (`14:02`, 11.5 px mono, the label colour), the avatars of whom it
  names (`words::people`, the one who did it first on top, up to three,
  18 px, overlapping by 6 px, ringed in the card's colour), each in their
  member colour (those in the session now as presence draws them; each
  one no longer there their own pick if it is free, else the next free
  one, so no two people of the tab share one while the palette lasts;
  the machine's own socket is the machine's key) with their initials (two letters where two people of the tab
  would show the same), then its words (13 px, the text colour), wrapped
  where the tab is narrow, the time and avatars staying. An avatar's
  tooltip names them. The dropped entries' entry (always the oldest
  left) is a quiet note at the very bottom, "Earlier history was dropped
  (1000 entries)" (12 px, the label colour, under a divider). An empty
  history says "Nothing is recorded in api's history yet: who joins, who
  drives and the terminals that start and end show here as they
  happen."; any refusal, the daemon's words (in the
  needs-you colour after entries already shown).
- **Paging**: it reads the newest 200 (`PAGE`), then "Show earlier" (a
  bordered button after the last entry, "Reading…" while a read is
  under way) reads the 200 before the oldest shown (`before`). One read
  at a time; a newer read of the newest overtakes one under way, whose
  answer is let go.
- **Live**: while a tab of a machine is open, the app hears that
  machine's history news (`history_news`, through the client it keeps
  of it: `HistoryEffect::Hear`, heard first, then read, so nothing
  between is missed; an entry both give is shown once), and each new
  entry of the tab's session shows at the top as it happens. After a
  reconnect (`ReadAgain`), or the machine reached again by a client of
  its own, the newest 200 are read again. Nothing is polled; closing its
  machine's last tab stops hearing it (`Unhear`).
- **Moving in it**: the wheel over the list, and while it's focused the
  arrows, Page Up and Page Down, Home and End; no key reaches a program.
- **Resume** (`model::resume`, `model::workspace::resume`,
  `ui::history`'s `resume`): a bordered button, as "Show earlier", at the
  right of each terminal's start that has an agent's conversation and its
  folder, before the entry's kind tag, its words wrapping
  short of it. It shows only while no terminal of that machine runs that
  conversation, as the machine's listing tells it
  (`Terminal::conversation`; the app works nothing out, D27), so every
  start of a conversation not running has one, all resuming the same
  conversation. A click runs the agent's catalog `start` and `resume`
  with the recorded id through the machine's login shell, in the
  recorded folder (the one the agent's program started in, as its
  holder said: where it keeps its conversation), saying the conversation
  on the start: in a new tab of
  that session while the session runs (`Start`), else in a new session
  on that machine (`Create`, named after the folder as any new
  session); the new tab is focused. Dimmed, its tooltip saying why, while
  the agent isn't installed there ("yori-fake-agent isn't installed on
  studio", as the new-tab menu finds it), its machine hasn't been looked
  at yet, or the catalog has no such agent with a `resume` form; a click
  then does nothing. While a Resume from the tab is starting, its buttons
  say "Resuming…" and send nothing more, until the machine answers that
  start (or its tab closes). A start the machine refuses closes its
  tab, and the history tab, focused, says why in the daemon's words, as
  its other refusals ("that conversation is running in api/2"), until the
  tab next reads its entries (a read's answer replaces it, whatever it
  says, as a read replaces what the tab said before) or the next Resume.

`state`'s `history` (null unless a history tab is shown): `machine`,
`machine_name`, `session`, `session_name`, `entries[]` newest first,
exactly as drawn (`number`, `at` in ms since 1970, `day`, `time`,
`text`, `people[]`: `name`, `initials`,
`colour` as hex, and `resume`: null, or `program`, the agent's catalog
id, and `can_run`, false while dimmed or while a Resume from the tab is
starting), `more`, `loading` and `said`
(why it can't read or resume, or that nothing is recorded yet; null
otherwise). A history tab's `kind` in `tabs` is `history`. Buttons:
`Show earlier`, `Resume` (a dimmed one by its tooltip), and the Share
dialog's `Open the session's history`.

### Chat in the app (built)

The panel can be open, show its people, be closed or be expanded. `model::chat` holds a session's chat as the client
crate tells it (`session_chat`), `model::chat::panel` a window's panels,
`model::workspace::chat` opens, reads and notifies, `bridge::chat` keeps
each chat's `SessionChat` on the client of the session's machine, and
`ui::chat` draws it. The app works nothing out of what the machine knows
(D27): where this home stands, who each device is and how many messages
its person hasn't read are the status's.

- **Where it opens**: `chat.toggle` (⌘⇧C, Ctrl+Shift+Alt+C; Jump
  anywhere's "Chat") for the focused pane's session opens its panel with
  the composer taking the keyboard, and closes an open one whose composer
  has it; a pane's chat button opens its session's panel, its pane
  focused, or closes it when pressed; a session's unread count in the
  sidebar (the lime pill at the right of its first terminal's row) goes
  to the session with its panel open; so does a chat notification's
  click. A tab with no session
  (settings, a viewer, the Agents view) has none. A chat a person opens
  so is always watched.
- **What it watches by itself**, panels closed, for their counts,
  notifications and standing: on each machine as it is reached, every
  chat the client crate says this home holds there
  (`Client::chats_held`), then every session the machine lists to this
  app with the role Viewer or Editor, or with the role Owner and
  `shared`, from the listing that first says so, with or without a pane.
  An owner's client, watching a shared session that has no chat, opens
  one (only an owner's device may), so a member's chat opens from their
  join whoever confirmed it (the Share dialog, `yori invite`, another
  owner's device), and a dropped or restarted chat opens again at once.
  A member's client watching one with no chat stands "no chat yet" until
  an owner's does. At most 64 on a machine (`MOST_OWN`), the held chats
  first, then the listing's order, nothing before the held answer: only
  watches opening or open count (one whose session left the rule too,
  while it is watched), each chat once, and a chat a person opened never
  does. Past 64 a session's chat is watched once a person
  opens it, or once a slot frees (a watch ends) at the machine's next
  listing or reach; the app's log says so once per machine
  ("yori-app: studio has more chats than the app watches by itself (64):
  the rest are watched once opened"). A watch of its own that ended is
  opened again when its machine is reached again, within the 64, while
  its session is listed, or when its session stops and starts meeting the
  rule (a member invited again),
  never by a listing that changes nothing.
- **Its states**, per window and session, in memory only: closed (the
  default), open (360 px beside the panes, 10 px from them) or expanded
  (the panes keep 360 px; the chat's column at most 760 px, centred).
  Its header's buttons expand (or put it back beside the panes) and
  collapse it, which closes it (`chat.expand`, `chat.collapse`). A window
  without room for 360 px of panes beside it closes it, and it stays
  closed when the window widens; the footer says "make the window wider
  to chat" ("too narrow to chat" where that doesn't fit).
- **The chat button**: in the pane bar's action
  group, left of invite, "Chat ⌘⇧C" (its name and tooltip); the
  session's unread count on the lime pill, or a grey mark at none;
  pressed while the session's panel is open in the window. On every pane
  of the session, each with the same count, where the chat's last status
  told where this home stands (any standing, "no chat yet" too), or where
  the session's listing gives this app a role once the app has reached that
  machine, and only while the session is shared (an owner's once someone
  has joined, a member's from their join); else not there. It never drops
  in a narrow pane, as close doesn't.
- **The chat view**: "Chat · api" and "3 people · end-to-end encrypted";
  the people strip ("you, kai, sam", "5 devices ›", which opens people
  and devices); the entries in the client crate's order
  (`session_chat::in_order`), each day under its label ("Today",
  "Yesterday", else the date, drawn in capitals), messages grouped by sender under the name
  and the first one's time (the machine's for an ordered entry, the
  sender's otherwise), the person's own on the right as "you", the
  terminal one came from after the time ("from "agent at work""), its
  words through `session_chat::shown`; lines for who joined and left (a
  lock before them), a restart ("The chat started over: kai let you
  into the new one"), a rejoin, older chats let go, and history not
  passed on ("2 of sam's earlier messages weren't passed on", dots before
  it); "Not sent: say it again" and "May not have been sent: say it again
  if nobody saw it" under this home's bubbles that weren't; "Sending…"
  under one being sent. A message's plain `http://` and `https://`
  addresses (nothing else) are links, in the focus colour and
  underlined: ⌘-click (Ctrl-click on Linux) opens one in the browser on
  release, as a terminal's link opens; a plain click is a click on the list.
  At most 1,000 entries (`Backlog::Last(1000)`), then "`yori chat api` shows
  earlier messages".
- **Cards** at the list's end: an offered welcome, "kai's laptop
  4f2c…a91e wants to let you into this chat." with Accept, and the
  session's machine's own apart, to an owner of it "studio is your
  machine and relays this chat. If studio lets you in, studio can read
  this chat from now on: accept only if you chat from studio or trust it
  with this chat.", to anyone else "studio, the machine that relays this
  chat, wants to let you in. Accepting lets studio read this chat.";
  each waiting device this home's client doesn't add by itself
  (`ChatStatus::adding`), to an owner of the session's machine in the
  chat, "sam's build-box 9c1d…2e7f was let into the session another way
  and waits to join the chat." with "Add to chat" and "Not now" (which
  puts the card away until the device stops waiting); a stuck chat
  (`WhyWaits::is_stuck`) that has waited an hour, to an owner, "studio
  can't have this chat back now (its disk can't read the chat's files):
  chat waits. It has waited 3h 0m. Dropping it starts a new chat at once;
  what each home kept stays." with "Drop this chat". Each button asks once ("Accepting…", "Adding…",
  "Dropping…") and a refusal is said on the first card.
- **The banner** above the composer (`warning` at 10%): "studio isn't
  answering: new messages wait until it does." while the machine is
  away; why the chat is over here; or where this home stands when it
  isn't in the chat (waiting, unopened, joining, behind, needs update,
  the machine waiting).
- **The composer**: "Message api…" (or what it waits for), Enter sends,
  Shift+Enter starts a line, Backspace, Delete, Left, Right, Home and End
  edit, ⌘V pastes every line, PageUp and PageDown scroll the list, Escape
  gives the keyboard back to the panes; a click on it takes the keyboard,
  a click anywhere else gives it back; no key reaches a program while it
  has it. Send is dimmed while the home isn't in the chat or the machine
  is away. A message over 4 KiB isn't sent ("A message is at most 4
  KiB"); one the machine refuses comes back into an empty composer, why
  under it in the needs-you colour.
- **People and devices**: each person (the machine's owners as one,
  named after the machine, "you" when this home is an owner; each member
  by their device's name here, else its fingerprint), their role as the
  status's `roles` says, then each device: its dot (`running` while a
  window of it is in the session, as presence has it; else `label`,
  "away"; the accent while it waits), its name and fingerprint, and
  "this device", "joined 14:01" (today), "waits", "being let in", "held
  back until 14:05", or Add.
- **Read and unread**: the chat is seen
  while its panel is open on the chat, and drawn beside the panes, for
  the shown tab's session of a window that can be seen, one of the app's
  windows focused; with its newest entry in view and the machine having
  said this home is in the chat, the app says its person read through
  the newest ordered entry (`SessionChat::read`), once each time that
  grows. The count on the row and the chat buttons is
  `ChatStatus::unread`, the machine's, plus one for a restart not seen
  yet.
- **Notifications**: a message another device sent, kept after the
  chat was up to date, in a chat not seen, shows one titled "kai in api"
  over its first line and "on studio" (`kind` `chat`), under the
  `notify` setting (none when it's off); the session's next replaces it;
  it is withdrawn once its chat is seen or its count falls to 0 (read on
  any of the person's devices). A count still at 0 withdraws nothing: the
  machine tells a message first, and its count after.
- **How it fails**: a machine not reached opens no chat ("that machine
  isn't connected: the chat opens once it is") and the chat opens when it
  is; a watch that ends without saying why, or whose machine is reached
  again, opens again while the session is listed (the app's own within
  the 64). An older owner app opens no chat by itself: a member waits at
  "no chat yet", button and banner, until an owner opens it by hand (the
  chat button, ⌘⇧C, `yori chat`). An older member app shows no button
  until ⌘⇧C. Nothing on the wire changed, so either is let in as before
  once it watches.

`state`'s `chat`: `chats[]` (every chat opened: `machine`, `session`,
`session_name`, `unread`, `standing`, `watch`: `opening`, `open` or
`{over}`), `buttons[]` (each pane of the tab shown whose bar has a chat
button: `pane`, `session`, `unread`, `pressed`) and `shown` (null unless
a panel shows here): `machine`, `session`, `session_name`, `shows`
(`open`, `expanded`), `view` (`chat`, `people`), `typing`, `at_newest`,
`standing` (`inside`, `waiting`, `unopened`, `behind`, `joining`,
`offered`, `offered_by_the_machine`, `needs_update`, `machine_waits`),
`watch`, `can_write`, `away`, `up_to_date`, `unread`, `banner`, `hint`,
`composer`, `said`, `card_said`, `rows[]` (each `{day}`, `{line, mark}`
or `{who, mine, time, terminal, bubbles[]: {text, note}}`), `cards[]`
(`words`, `buttons[]`) and `people[]` (`name`, `you`, `role`,
`initials`, `devices[]`: `name`, `fingerprint`, `dot`, `now`, `add`).
Buttons: a pane bar's `Chat ⌘⇧C` (`Chat Ctrl+Shift+Alt+C` on Linux),
`Expand chat`, `Back beside the panes`, `Collapse chat`, `People and devices`,
`Back to the chat`, `Message`, `Send`, `Accept`, `Add to chat`, `Not
now`, `Add`, `Drop this chat`, a link's `Open https://…` (it opens
counted in `links`, as a terminal's), and a row's `1 unread in the chat`.

When a chat replaces items a later Yori kept in this home's chat files
(`ChatEvent::Replaced`), the chat says so in one line under its entries
for each write it is told of, marked with dots as a refused item is: "1
item from a newer Yori was replaced here", "2 items from a newer Yori
were replaced here". Writes the client crate counted rather than told
(`Replaced::More`, when the app falls behind in reading) get one line
together, of every item they replaced. The app's log says every one,
with the items where they were told ("yori-app:
the chat of session … on … replaced items a later Yori kept in its
files: …").

### Presence (built)

The Workspace, Share and Handoff boards. `model::presence`
works out people, colours and avatars; `model::panebar` and the sidebar
draw them.

- **People, not connections**. A person is a device key: one
  avatar, however many connections they have (the app, a `yori attach`
  window). A connection on a machine's own socket proves no key: it is
  that machine's owner, and counts as the machine's key. Their name
  is what the session's machine's trust store calls their key (a device name
  such as `laptop`, or the name a joiner offered), or the name said on that
  machine's own socket; account names come with M8.
- **Member colour**. The theme's `[members]` has eight colours, each
  with a dulled version for the pane bar and the colour its initials are
  drawn in: the boards' three first (`#5AA9FF`, `#4CC38A`, `#C9A0FF`), then
  five more (`#5FD4D9`, `#F28DB2`, `#A8D46F`, `#8C9EFF`, `#EBD29E`). The
  dulled versions are lifted most of the way to the full ones (`#559BE6` for
  `#5AA9FF`, brighter than the board's `#4A7BAA`: the owner asked for them
  brightened); Yori Light's are darkened a little to read on light. A
  person's colour is the entry their fingerprint picks (its 16 hex digits as
  a number, modulo 8), the same on every machine, in every session, for
  everyone who sees them, yours too. Where two people of one session pick
  the same entry, they are taken in the order their fingerprints sort and
  the later one takes the next free entry, so every client of the session
  works out the same answer from the session's listing, with nothing on the
  wire; a colour moves only when someone with the same one arrives. Past
  eight people nothing is free, and a ninth keeps their own pick. The accent
  is never a person's colour in the shipped themes: only "you drive" uses
  it. A person's own theme may make its accent one of the member colours;
  each person still keeps the colour their fingerprint picks everywhere, so
  there someone can be drawn in that accent. Initials are drawn in
  the entry's `text` where that reaches 4.5:1 on the colour and its
  dulled version, else in the theme's own `text` (Yori Light: its dark
  text for all eight).
- **Avatar**. One initial, upper case: the first letter of the name;
  two (the first letters of its first two words, split at spaces, `-`,
  `_` and `.`; a name of one word, its first two letters) only where two
  people of the session would show the same letter. Its tooltip says the
  name, the role and the fingerprint's ends, `kai · editor · 4f2c…a91e`
  (`laptop (you) · owner · …` for you); the role shows only there and in
  the Share dialog and the person card, never in how an avatar looks.
  Clicking one opens that person's card (below; on a pane bar it also
  focuses its pane, as the bar does); "+N" opens a short list of the rest.
- **Looking at**. This window's person looks at the terminal
  of the focused pane of the tab shown, while the window isn't minimised
  or hidden (whether it has the system's focus doesn't count); nowhere
  while a tab that isn't a terminal's (settings, a viewer, the changes
  view, Connect a machine) is shown. The workspace says where whenever it
  changes (`Effect::LookingAt`), and the pane's attachment tells the
  daemon once it has stayed 150 ms (`Attachment::look`); a `yori
  attach` window looks at its terminal while attached. Only minimised or
  hidden (the Mac's Hide) counts as not shown: a window that is covered,
  occluded or on another Space still looks. The
  window asks whether it is minimised on its focus, size and occlusion
  events, and on a redraw while it counts as minimised (so restoring it
  is seen). Known limits: Wayland can't tell a
  minimised window at all, so there the window looks while it is open;
  on X11, a window minimised from the taskbar while unfocused sends none
  of those events, so it may still look until its next one. A periodic
  check would wake an idle app, so there is none. A person looks at every terminal any of their
  clients looks at.
- **The pane bar**: everyone watching its terminal, up to three
  14 px avatars in their dulled colours, overlapping by 4 px, then
  "+N" (its tooltip names the rest: `and mia, you`); those looking at it
  now at full strength, the rest at the board's 70%. You are drawn last,
  and only when someone else is there: a pane only you are in shows no
  avatars, as before. In a narrow pane the avatars drop whole, in their
  place in the pane bar's order (above). Who drives, when it isn't you, has its 5 px dot in their dulled
  colour.
- **The ring** (the hand-off board's 2 px inset ring): a pane
  someone else drives has a ring in their colour at 33%; one you drive
  while anyone else watches, the accent at 40%; a pane only you are in,
  no ring, so working alone looks as before. Your own key driving from
  another connection (your `yori attach` window) is you driving: the
  accent's ring (a person is their key).
- **The sidebar**: a session's row shows everyone else in it (from
  its machine's listing: whoever watches or drives any of its
  terminals) as 16 px avatars in their colours, three then "+N"; a row
  under "Shared with you" shows its machine's owner, in the colour of
  that machine's key (the board's "K").
- **What it tells whom** is the daemon's to decide: a member sees who is
  in the sessions their grant gives them, and who looks at a terminal
  only while watching it. A pane bar never names the machine or session a
  person looks at instead: away from this terminal is all it says.

`state` says it all (scenarios.md, "App people"): `panes[].bar.members[]`
(`name`, `initial`, `colour`, `dulled`, `palette`, `looking`, `you`,
`role`, `fingerprint`, `tooltip`, `drawn`), `panes[].bar.more`,
`driver_colour` and `ring` (`{colour, alpha, driver}` or null);
`sidebar.sessions[].members[]` the same with `more`;
`sidebar.shared[].owner`. Each pane bar's drawn avatars have a `rect`,
and its "+N" `more_rect`, where they are drawn.

### The person card (built)

A click on a person's avatar opens their card, over the window at the
avatar: on a pane bar, a sidebar session or terminal row, the "Shared
with you" owner, the driver's ask card, the chat's sender groups and its
people view, and the session history tab's entries. The chat's people
strip stays the button to the people view; the footer's own avatar and
the Share dialog's rows open nothing new. "+N" (a pane bar's, a sidebar
row's) opens a short list of the people past the three drawn, each name
opening that person's card in the list's place.

- **What it says**: the avatar (28 px, in the colour and initials the
  avatar clicked has), the name ("you" for you; the machine's name for
  its owners drawn as one person), one line, then `key 4f2c…a91e`. The
  line: a member `editor · here · watching`; one of the owners' keys
  drawn as itself (a paired device "laptop", or a connection on the
  machine's own socket) `studio · owner · here · driving api/1`; the
  owners drawn as one person `owner · here · watching`; an Owner's view
  of someone with no role in the session now `no access to api now`; a
  member's view of someone nothing gives a role (a past chat sender) `no
  role in api now`. *Here* is the Share dialog's ("here · driving api/1",
  "here · watching", "not here"); opened from a pane bar of someone
  looking at that pane's terminal it adds "· looking at it".
- **Where the role comes from** (the daemon's, never guessed): the
  machine's own key and the owners drawn as one are owners; for an Owner
  of the machine, once who has access is read, its trusted devices are
  owners and a member's grant in the session is their role; otherwise the
  session's listing, then the chat's roles.
- **Buttons, for an Owner looking at a member** with a grant in the
  session: the role choice "Can drive" / "Watch only" ("Changing…" while
  it waits) and "Remove from api…", asked first with the daemon's preview
  ("Remove kai from api? They are disconnected from it now: watching
  api/1.", "Remove kai from api" and "Keep"), as the Share dialog's. A
  removal done closes the card and the window's footer says "kai was
  removed from api"; a refusal is said in the card. While the machine
  can't be asked, the buttons are dimmed and say "studio isn't answering"
  or "studio can't be reached now"; a Remove being asked waits too, and
  removes nothing until it can be asked again. Each ask is numbered, and
  its answer acts only on the card of the window that asked, still
  waiting for it.
- **One per window, kept current**: drawn below the avatar it was opened
  from (moved in where the window has no room), wherever that is drawn
  now, and closed once it isn't (its pane closed or its tab not shown,
  the chat panel closed, the rail, the row, entry or group gone or
  scrolled out of view, "+N" with nobody past three). It is that copy of
  the avatar: the same person drawn on another row, history entry or
  chat group doesn't keep it open. It follows the session's listing and, for an Owner, every
  change of who has access its machine tells, within a second. Opening it
  closes Jump anywhere, the menus, the SSH card, the switcher and a
  drop-down; any of them, the Share dialog or Add a machine opening
  closes it. A click outside it only closes it. While it is open nothing
  reaches a program: Escape closes it (first backing out of a Remove
  being asked), an app key closes it and runs, any other key, and an
  input method's text, is dropped.
  It lives in memory only.
- **Who has access is read once per machine** for every Share dialog and
  card that wants it (`Workspace::access_reads`): made and dropped by the
  workspace's turn, heard as its machine says it changed (one hearing per
  machine), one numbered read at a time (only the awaited one's answer is
  taken), at most one a second, none while the machine can't be asked
  and one once it can again.
  Members never read it (the daemon refuses them).

`state`'s `person_card`: null while nothing is open; `{"list": {"people":
[{name, fingerprint, colour, initials, you}]}}`; or `{"card": {machine,
machine_name, session, session_name, fingerprint, you, owners, name,
initials, colour, line, key, controls, said}}`, where `controls` is null
or `{role, changing, asking, removing, dimmed}` (`asking` the question's
words while asked).

## Files and git [5, 13]

- **File viewer tab:** from any machine this home owns: text highlighted and
  edited in place, pictures, and SVG and Markdown previews; opened from the
  sidebar, a file path in a terminal, or a file dropped on the window.

### Files in part 2

Only an Owner of a machine browses its files: machines under
"Shared with you" have no folders button, `file.open` there says "only
an owner of kai-box can use its files", and the daemon refuses anyway.

- **Folders under each machine.** The folders button shows or hides a
  machine’s folders. They start hidden, including on This machine. Yori
  saves the switch on this device in `window-state.json` under `files`.
  A separate `files` block shows folders independently of this switch.
  Both lists start at the default folder and always show pins, without a
  "Pinned" label or a "~ (all folders)" row. "Show hidden files" in a row’s
  menu or `folder.hidden` shows or hides hidden entries.
- **Default folder.** Settings → Machines lets an owner enter a path for
  each machine or choose a local folder with the system picker. The path is
  kept on this device in `window-state.json`. The default is `~`. If the path
  cannot be listed, **Go to ~** leaves the saved default alone.
- **Folder mode.** In Settings → Appearance, **Browse** opens one folder
  at a time, with a clickable path for each machine and open pin. A drop on
  a path segment goes to that folder. Browsing in a `files` block leaves
  the folders switch in `machines` alone. The insertion line when reordering
  machines stays in the list under the pointer.
- **Tree**, the default mode, lists folders lazily. A machine’s daemon lists a folder
  (`Client::list_folder`) when it is expanded, at most 4 listings in
  flight per machine and 64 waiting (the oldest waiting goes), at most
  64 folders expanded (the oldest collapses). Folders first, then files,
  by name; hidden entries only once shown for that machine; 500
  rows a folder, then "N more"; a cut listing says "showing 10 000 of
  more". Read again when expanded, when the window gains focus (the
  expanded folders on screen) and on `folder.refresh`, never on a
  timer. A hovered folder has Pin (Unpin once pinned), New terminal tab
  here and Copy path; a file has Copy path, and a click opens it.
- **A row's menu**: a right click (a Control-click on macOS) on an owned
  machine's row, a pin, a folder or a file opens it at the pointer, looking
  and closing as the pane menu does; a click on one of the row's own buttons
  (its star, a quick action) opens none, and a session shared with you has
  none. By row: show or hide its files, "New file…" and "New folder…" (in
  that folder, a file's in the one it is in), "Rename…" and "Delete…" (a
  folder or file), hidden files, "Refresh", a terminal there, an editor, a
  pin, "Copy path". A pin’s menu offers both "Unpin" and "Delete…". Deleting
  the folder also removes its pin. New file, New folder, Rename and Delete are dimmed on a
  machine whose daemon hasn't the `file-ops` capability, whose tooltip says
  to update it, and on one that can't be reached.
- **Naming a file or folder**: in a field in the tree itself. For a new entry
  the folder it goes in is opened (never closed) and the field is its first
  row; a rename's takes the row's place, a file's name selected up to its
  extension. An empty name, `.`, `..` or one with a `/` is refused at once;
  what the daemon refuses ("main.rs already exists") is said under the
  field, which stays open with what was typed. Enter sends once however often
  it is pressed, an unchanged name just closes the field, and a click
  elsewhere or Escape cancels it. An answer reaches only the field that asked. A new
  file opens in a viewer; a new folder is opened.
- **Renamed, moved, deleted**: viewers on the entry, or in it, follow it to
  its new path with their unsaved edits, and are highlighted and previewed
  by the new name; a read still on its way to the old path is dropped.
  Folders open in the tree follow too. Delete asks first, naming the entry
  and its machine; it then closes the clean viewers on what went and keeps
  the unsaved ones.
- **Dragging in the tree**: a file or folder dragged more than 4 px moves
  into the folder it is let go on (a file's row stands for the folder it is
  in, a pin's for its folder, the machine's for its home), whose row is
  outlined meanwhile. Nothing is ever replaced. A folder dropped in itself,
  a row dropped on another machine and one dropped where no folder is are
  refused saying why. Escape, or the window losing focus, puts it back.
- **Files dropped from the system**: on the sidebar they are added to the
  folder under them, outlined while they are held, with folders' contents; at most 500
  files and folders and 256 MiB in one drop, over which nothing is added,
  and links are left out and counted. What exists already stays as it is (a
  folder that does is left out whole) and the rest still goes in: the message
  says how many were added, which exist already and what failed. Anywhere else in the window
  each file opens in a viewer on this machine, and a folder says to drop it
  on the sidebar. X11, macOS and Windows say where the pointer is during
  such a drag; the window library has no file drops on Wayland, so none
  arrive there.
- **File viewers**. `file.open <machine> <file> [line[-end_line]] [--split|--tab] [--background]`
  opens a foreground tab by default, as does a click. On the same machine it joins
  the focused session's group, else the strip's end under "files · build" ("files" for
  this machine). Read whole by its daemon, or its first 8 MiB
  by one without `file-ops`, decoded
  and highlighted on the bridge's thread, never the window's: a NUL in
  the first 8 KiB is "binary file, 2.3 MB: not shown"; a file an
  older daemon cut shows its first 8 MiB and "cut: the file is 40 MB"; UTF-8 (a BOM
  dropped), UTF-16 with a BOM, else UTF-8 with U+FFFD and "not valid
  UTF-8"; control characters escaped (`\x1b`), tabs as four-column
  stops, lines cut at 10 000 characters. Highlighting (tree-sitter, the
  grammars `model/highlight.rs` lists, coloured by the theme's
  `[syntax]` roles) up to 1 MiB, larger files plain, saying so. Its 21
  languages, each by the file's name:
  Rust, C, C++, Go, Python, JavaScript, TypeScript, TSX, JSON, TOML,
  YAML, Bash, HTML, CSS, Markdown, Java, Ruby, Lua, SQL, Make and
  Dockerfile (`Dockerfile` or `Containerfile`; else, when the name's
  suffix isn't another of these languages' (`dockerfile.rs` is Rust,
  `Dockerfile.md` Markdown) nor `.dockerignore` or `.containerignore`,
  which are never Dockerfiles, a name ending `.dockerfile` or
  `.containerfile` or starting `Dockerfile.` or `Containerfile.`; any
  case). Embedded code in `RUN`, HTML and Markdown stays plain.
  Showing a viewer, asking again or focusing the window refreshes clean files up to 1 MiB,
  including visible splits. Unchanged stamps keep the buffer and still apply requested locations.
  `viewer.reload` reads any size. The wheel, arrow and page keys scroll. Drag to select,
  ⌘C copies and ⌘A selects all. ⌘F (`viewer.find`) finds as typed, or on Enter
  over 1 MiB ("Enter to find"), up to 100 000 matches. Enter or ⌘G steps to the next.
  ⌘F and ⌘G follow focus between viewers, Changes and terminals (see "Find in a terminal").
  ⌘W closes just the viewer after confirming any discarded edits. At 32 viewers the least
  recently shown hidden clean viewer closes. Standalone viewer tabs return at launch
  (`window-state.json`) once their machine lists its sessions.
  Use `--split` beside the focused terminal and `--background` to keep typing there.
  Asked for at a line, a file with a preview opens as its source there.
  One-based inclusive lines get a tint without selection. See [agent requests](app-agents.md#opening-files-and-changes).
  Automation exposes `viewers[]` with `host_pane`, `host_terminal` and `ratio` (null in a tab),
  `highlight_lines` (zero-based inclusive pair or null), `selection`, `top` and `dirty`. The singular `viewer` follows focus.
- **Pictures in a viewer**: PNG, JPEG, WebP, GIF (its first frame; the bar
  says how many it has), BMP and ICO, known by their first bytes, never by
  name. Decoded off the window's thread, at most 16 384 px a side and
  256 MiB decoded, worked out from the header before anything is decoded; a GIF's
  frames are counted from its block headers alone. One that can't be shown
  says why. A checkerboard is under what is transparent. It opens fitted to
  the pane, never enlarged; `-`, `+`, ⌘+ and ⌘- (Ctrl+Shift elsewhere) and
  the wheel with the link key step the zoom, and ⌘0 or a click on the zoom goes
  between Fit and 100 %. Larger than the pane, it moves with a drag or the
  wheel, and never out of sight. Only a viewer on screen keeps its picture on
  the GPU.
- **SVG and Markdown previews**: `.svg`, `.md` and `.markdown` files open as
  a preview, with Preview and Source in the pane bar
  (`viewer.toggle-preview`); the preview shows unsaved edits, worked out off
  the window's thread when it is next shown and not at each key. Neither
  fetches anything.
  - An SVG is at most 2 MiB, 10 000 elements (what filters, masks and clip
    paths hold counts too) and 4096 px a side drawn; one with too many or too heavy
    filters is refused as well. One refused, or broken, shows its source and says why in the
    bar. Its text is drawn with the fonts the app already has loaded. It is
    drawn again, sharp, after a zoom.
  - Markdown is CommonMark with tables, task lists and strikethrough, at most
    512 KiB (over that, its source) and nested 64 deep, what is deeper being drawn
    at that depth. An HTML block is shown as written and a picture as its
    description. A link opens on this device when it is `http`, `https` or
    `mailto`; one to a file, from the document's own folder, opens in a viewer
    on the same machine; any other scheme is refused, saying so. ⌘F finds in the words
    shown; in an SVG's preview it turns to the source.
- **Pins and groups**, as the board
  draws them, kept by each machine's daemon (`Client::edit_pins`): an
  edit shows at once and a refusal undoes it, saying why. A new pin is
  sent absolute once its machine's daemon has listed its home (the app's
  own `HOME` may not be the daemon's), else as typed for that daemon to
  resolve; until the daemon has
  kept it, its click and quick actions say it's "still being pinned" and
  start nothing. Clicking a pin (`pin.files <machine> <pin>`, "Show or
  hide a pin's files") shows its folder's files under it, before the
  sessions in it, and opens no tab: drawn as the folders' tree draws
  home's, from the pin's folder (a pin outside home, or reached through
  a link, alike), its folders expanded on their own (`folder.toggle
  <machine> <path> <pin>`), its folder listed again at each opening.
  Clicking it again hides them and forgets what it expanded. Its tooltip
  says which ("Pin ci on build: show its files", "…: hide its files").
  Any number of pins may be open, with the folders shown or not;
  a folder drawn in several places is listed once, and all of a
  machine's places share its bounds (64 expansions, an open pin one of
  them; 4 listings in flight and 64 waiting, a pin's "missing" check
  the first to give way). Which pins are open is this app's, in memory:
  each launch starts with every pin closed. A closed pin whose machine
  can't be listed now (offline, not answering, this machine's daemon
  away) says why and opens nothing; an open one keeps its rows while its
  machine is away and is read again when it answers again (another
  machine's reach coming back, this machine's client connecting again),
  never on a timer. A pin unpinned while open, here or on another
  device, closes. A pin whose daemon says its folder isn't there is
  marked "missing", and its click opens it with the daemon's words in
  its note row; a folder that lists again unmarks it. Only the daemon's
  own reason marks a pin missing, never its words. The new terminal tab
  in the pin's folder is its quick action (`pin.open`, "New terminal tab
  in a pin"), in the session on that machine named after its folder (the
  most recently used, if several), else in a new session started there;
  a missing one says so. Its row has no
  count (its sessions are under it) and is marked by a filled
  pushpin, which unpins it at a click, asking nothing. Drag a pin onto another to
  make a group "Group" (or join one), onto its machine's row to leave its
  group; drag a pin or a group between rows to move it there (a pin row's
  top or bottom third, a group row's top half, places it before or after, an
  accent line showing where; the middle joins; a group moves only among the
  top level, and a click still folds it); double-click a group to rename it
  in place; click it to collapse it. A group's row has no words but its name
  and no quick actions (it only arranges pins).
- **Quick actions**: on a hovered pin, left to
  right, the **editor** first, then New terminal tab here, then the
  **favourite agent**, else the **most-used agent** (its own mark, 14 px
  on the 22 px button: "Start <agent> in <folder> on <machine>"); the
  editor's button shows its own mark, else the code icon ("Open <folder> in
  <editor>"). A group has none (`pin.open` and the editor
  still open each of its pins one by one). The **favourite agent** is the
  `agent` setting's (`settings.toml`, a catalog agent's id; the settings
  tab's "Favourite agent" row, which lists "Most used" and the agents
  installed on this machine (every catalog agent until its look is
  back), or `agent.favourite <id | most-used>`): a pin
  offers it on each machine where it is installed, and falls back to the
  most-used agent where it isn't (the button's tooltip saying `<favourite>
  isn't installed there`), or while none is picked ("Most
  used", no line in the file). On a device where no favourite agent is set
  yet and two or more catalog agents are installed on that machine, the
  first click on a pin's agent button opens the **preferred agent picker**
  (tooltip "Choose preferred agent for <folder> on <machine>") so you can
  pick your preferred agent (saved to `settings.toml` as `agent` and
  started immediately) or choose "Use the most used"; subsequent clicks
  quick-start right away. The new-tab menu lists every installed
  agent either way.
  The most-used agent is the catalog agent started most often on
  that machine from this device (`window-state.json`'s `agent_starts`, counting
  starts from the pins and the new-tab menu) among those installed there,
  the first in catalog order among equals, or the first installed before
  any start; it starts in a new tab in the pin's folder, in the session
  the pin's New terminal tab here would use. The editor is the `editor` setting's
  (`settings.toml`, a catalog editor's id; unset, the catalog's first
  editor), installed on this machine, where it always runs: apart from
  the app (its own process group), through the login shell, with or without
  a daemon connected; one that can't start, or fails within 10 seconds, is
  said in the footer with the folder. A pin of this
  machine opens with the editor's own command. A pin of **another
  machine** (one this home is an Owner of) opens with
  the editor's `remote` form from the catalog, that machine's **SSH
  address** (below) put in for `{ssh}`, its port for `{port}` and the
  pin's folder there (absolute) for `{folder}`, each within its own
  argument, never split or read by a shell (an argument with `{port}`,
  left out when there's none, holds neither of the others); an editor with no remote form draws no button
  there. With no SSH address the button is drawn, its tooltip "Open ci in
  <editor>: needs an SSH address for build", and clicked it opens the
  SSH address card; with an address that has a port while the editor's
  form has no `{port}`, the button is drawn dulled and does nothing but
  say "<editor> can't take a port: give build a Host in ~/.ssh/config
  and use that" (its tooltip says the same). A button whose
  program isn't installed isn't drawn.
- **The SSH address card** (no board: built from Jump anywhere's card
  and the Connect screen's field): over the window, a scrim behind it, "SSH address for build",
  what it is for ("How this machine reaches build over SSH to open its
  folders in <editor>: user@host, or a host from your ssh config."), one
  field (its address, or empty), the `Host` names of `~/.ssh/config`
  without wildcards as suggestions ("From your ssh config:", read again
  each time it opens, as the Connect screen reads them; a click fills the
  field), and a footer saying its keys ("enter to save   esc to close")
  beside its button ("Save and open", or
  "Save" from Jump anywhere). Enter, or the button, records it through
  this machine's daemon (`Client::set_ssh`, which decides): one the
  daemon would refuse is refused in the card, in the needs-you colour,
  saying why (printable ASCII with no spaces, no leading dash, not only
  hex digits, at most 255 bytes; a longer paste is kept whole, and
  refused when saved), as is the
  daemon's own refusal, and the card stays; recorded, it closes and what
  it was opened for opens with the new address. It records the address
  with the port the machine had while the address is the one it had
  ("Port 2222 is kept with this address."), and with none once it changes
  ("Port 2222 goes with a new address."): a port is given with `yori
  machines ssh --port`, or by a `Host` in the ssh config. Escape or a
  click outside closes it, recording nothing. It has the keyboard while
  open (a paste and an input method's text go into its field). Changing
  or clearing an address later: Jump anywhere's "SSH address for build…"
  (`machine.set-ssh <machine>`), which opens the same card, the machine's
  card in the settings tab's Machines section (its SSH address field and
  Clear), or the command line (`yori machines ssh`).

### Git in part 2

Built. `model::changes` says what a
changes view shows and asks git for, `model::switcher` the branch
switcher, `ui::changes` draws both; every read and change is a git exec
on the repository's machine through the client crate (`Client::git_changes`,
`git_write`, `git_write_list`, `git_discard`, `git_branches`, `git_blob`,
`git_sizes`), which its
daemon allows an Owner of the machine only, so a shared session's panes
offer none of it.

**The changes view** opens from the pane bar's diff (or `changes.open`)
as a tab of its own after its session's tabs, titled "api · changes";
this device's own, never in a structure nor in `window-state.json`; one
per repository. Left, the board's card: the **branch button** (the
branch, or "detached at 3f2a9c1"; "↑2 ↓0 vs origin/feat" against its
upstream, as the repository already knows it, nothing fetched; it opens
the switcher), **Uncommitted / Branch vs main** (the branch against its
merge base with `origin/HEAD`, else `main`, else `master`, read-only),
the **Staged** and **Not staged** lists (each file's checkbox stages or
unstages it whole; "new" beside a new file, `old → new` and "renamed"
for a rename, "binary" for a binary file, `+9 −4` otherwise), and the
**commit message** with **Commit 1 staged file**. Right, the file shown:
its path and counts, **Unified / Side by side** (remembered on this
device, `window.diff_layout`), **Stage file** ("Unstage file" in the
staged list), then each hunk's header with **Stage hunk**, its lines
numbered on both sides, the changed words of a removed line and the added
line beside it marked (`diff_*` theme colours), and unchanged lines
between hunks folded ("12 unchanged lines", a click opens them, read from
the old side's blob). A binary file says its sizes, never drawn; a file
over 2 000 changed lines is folded until "Show them"; a read cut at 1 MiB
says so; only the rows in view are drawn. No git on the machine: the
view says "git isn't installed on studio".

It is **read** when opened or shown again, when the window gains focus,
and after each change from it, one read at a time; never on a timer.
**Changes** run one after another, each followed by a read, and the pane
bars of that repository read again: a hunk with `git apply --cached`
(`-R` to unstage), its patch made from the hunk as read and refused,
staging nothing, if the index or the file changed since ("changed since
it was read: read again"), and so refused in the view while the last
change is still running or not read again yet ("git is still making the
last change: try again once it shows"), never queued with the blobs from
before it; a file with `git add` or `git reset`; a commit with `git
commit -F -` (hooks run; 60 s), never `-a`, `--no-verify` or `--amend`,
except Commit ▸ Amend, below.

**Stage all and Unstage all.** An icon at the right of "NOT STAGED · 5"
(two boxes, the front one ticked; "Stage all") stages every file that
list shows as last read, each as its checkbox would, in one change:
never a conflict, never a file that appeared since the read. One at the
right of "STAGED · 3" (the front box dashed; "Unstage all") unstages
every file listed there, each as its checkbox would (a rename's old name
too), the work tree untouched, before the first commit too. Each is one
exec with the paths on its input (`Client::git_write_list`), one entry
in the queue and one read after; git runs it in batches, so a batch that
fails leaves the others done, and the read after shows what is staged.
Neither is drawn while its list is empty or outside Uncommitted. Each is
dimmed, its tooltip saying why: the machine can't be reached (the
machine's own words: "studio is offline"); the read was cut ("not every
change is listed: use a terminal"); Stage all, a repository of its own
listed ("inner is a repository of its own: use a terminal", which its
checkbox says too); the paths don't fit one exec's 1 MiB input ("too
many files at once: use a terminal"). Nothing is said when it works; a
listed file gone since the read is passed over ("1 listed file was gone:
read again"), and one whose name isn't UTF-8 is never sent ("1 listed
file's name isn't UTF-8: use a terminal").

**Discard** throws away a Not staged file's or hunk's changes, so the
work tree matches the index and a file's staged part stays; Staged has
none. A hovered Not staged row shows one icon at its end: **Discard
changes** (an eraser) for a changed file (content, mode, binary, link,
or a file turned link, whose two rows both offer it), **Delete file** (a
bin) for a new one, **Restore file** (a page, an arrow rising from its
foot) for a deleted one; a hovered hunk of a changed text file shows
**Discard hunk** (the eraser) left of Stage hunk. Whether a file or hunk
is offered is the client crate's answer from the read
(`Changes::discard_file`, `discard_hunk`): never a conflict, a
submodule, a repository of its own, a file marked to be added, a rename,
a name that isn't UTF-8, a file the cut ended in or past, one over 64
MiB, or one the read couldn't check. Each asks first, every time, except
Restore file, which throws nothing away: "Discard the changes to
src/main.rs? This can't be undone." [Discard changes], "Delete
notes.txt? It was never committed, so this can't be undone." [Delete
file], "Discard this hunk of src/main.rs? This can't be undone."
[Discard hunk], each with Cancel; a path in a question is quoted as git
quotes it, its control and format characters written out (`\u{202e}`).
Confirming sends what was clicked on, checked by the crate against the
read: a file changed since is refused, changing nothing ("src/main.rs
changed since it was read: read again"), as is a hunk of a file whose
line endings or filter don't give its bytes back ("… discard the whole
file"); a write that fails after the file was set aside keeps its copy
and names it ("… couldn't be written; your version was kept as …"); and
a hunk is refused while a change runs or its read isn't in ("git is
still making the last change: try again once it shows"). There is no
undo and no Discard all. While a question is open no row or hunk shows
its icon, and only the row under the pointer shows one. The icons and
the git menu's rows are dimmed with the machine's own words while it
can't be reached, before any other reason. What the file list or the
diff scrolls partly out of view is clicked only where it shows: a row,
its checkbox and icons, a heading's icon and a hunk's buttons are cut to
the list or the diff, so nothing hidden lies over the buttons around
them.

**The git menu and the sync button** offer push, pull and fetch. After
the branch button, the **sync button** says "↓3 ↑2" against the upstream (these counts
move here from the branch button): a click pulls with `--ff-only` when
behind, then pushes when ahead, or fetches when neither; with no
upstream it is **Publish branch** (`git push -u` to `origin`, else the
only remote, else a picker of the remotes). The **"⋯" button** opens
the git menu, in the pane menu's look: **Pull** (`--ff-only`), **Push**
(never forced, in any form) or **Publish branch**, **Fetch** (`git
fetch`, nothing pruned), then **Stage all**, **Unstage all** and the
selected Not staged file's own **Discard changes**, **Delete file** or
**Restore file** (as the icons; "Discard changes" dimmed "select a file in
Not staged first" with none), then **Commit ▸** (Commit; **Amend last
commit**, what is staged with the message field's text, else the last
message; **Undo last commit**, `git reset --soft HEAD~1`, its message
back in the field; both dimmed once the commit is on the upstream,
and Undo on a merge commit, which "can't be undone here"),
**Branch ▸** (Switch and Create, the switcher's; **Rename branch…**,
`git branch -m`; **Delete branch…**, `-d`, never `-D`; **Merge into
current…**, `git merge --no-edit`, aborted at once when it conflicts;
Publish branch) and **Stash ▸** (Stash and Stash including new files,
`-u`, each with an optional message; Apply latest, Pop latest; Apply…,
Pop…, Drop…, picked from at most 50, Drop asking first). A submenu
opens beside its row on hover, → or Enter; a dimmed row says why in its
tooltip. Pull, push, fetch and publish never prompt
(`GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`,
`SSH_ASKPASS_REQUIRE=never`) and end after 120 s; any of them failing
says git's reason under the header with **Run in a terminal**: a new
terminal tab in the view's session, in the repository's top folder,
running the same git command and then the person's shell. Every action
joins the view's queue, one at a time, each followed by a read; the sync
button says "Pulling…", "Pushing…" or "Fetching…" while one runs, and
nothing cancels it. A **Conflicts** list sits above Staged while there
are any ("conflict", the diff with git's markers, its checkbox stages it
whole and so marks it resolved; the commit button says "Resolve 2
conflicts first"); a stash applied or popped with conflicts leaves them,
as git does, and says so. Commands: `git.pull`, `git.push`,
`git.publish`, `git.fetch`, `git.sync`, `git.stash [message]`,
`git.stash-all [message]`, `git.stash-apply [n]`, `git.stash-pop [n]`,
`git.stash-drop [n]`, `git.rename-branch <name>`, `git.delete-branch
[branch]`, `git.merge [branch]`, `changes.amend`, `changes.undo-commit`,
`changes.menu`. Built (`model::git_menu` says the rows
and why one is dimmed, `model::git_actions` what the sync button runs
and what an action said, `model::git_picker` the pickers; `ui::gitmenu`,
`ui::gitpicker` and `ui::changes::head` draw them). Each action is one exec
through `Client::git_write` (`git::Action`: `remote`, `stash`, `branch`,
`last_commit`), and each read brings what the rows need with it
(`Changes::facts`: the remotes, the stashes, whether `HEAD` is on its
upstream or is the first commit; `Changes::conflicts`). What is built
more exactly than the paragraph above says: a stash's message and a
branch's new name are typed in one small field under the header (Enter
runs it, Escape doesn't; Rename starts from the branch's name); what an
action said is under the header too, a success in the running colour;
Amend and Undo are refused by git's own exec again if the commit reached
the upstream since the last read; a push the remote rejects says git's
reason and "pull first"; a merge or a pop counts only the conflicts it
made itself (with files already unmerged, git's own refusal is said and
nothing is aborted); `git.stash-apply` and `git.stash-pop` with no `n`
take the latest, `git.stash-drop` with none asks which; a merge with
nothing to merge says "Already up to date with main", not "Merged
main"; a stash's message is at most 64 KiB (it is an argument of the
exec, whose arguments are bounded), refused before git runs; and a `git.*`
command run from a terminal's pane opens that repository's changes view
and runs there once it has read. An undone
commit's whole message goes back in the field, its line breaks drawn as
"⏎".

**Syntax highlighting in the diff** (the file viewer's highlighter).
When a file is shown, both its sides are read whole (the old: `HEAD`'s blob,
the index's, or the merge base's; the new: the index's, the work tree's
file, or the branch's), at most 1 MiB each (a larger side is plain, "not
highlighted: over 1 MiB"), and highlighted off the window's thread as the
viewer highlights, the language from the path. The diff is drawn at once,
plain, and coloured when both are read; every line's text takes its
`[syntax]` role's colour, the line's tint and the changed words' marks stay
behind it, and `diff_added_text` and `diff_removed_text` colour only a file
not highlighted. Folded lines opened later are coloured from the old side.
Each side is one more exec on the repository's machine (`git cat-file
blob`, or the work tree's file; a link as where it points), which says
its size first, so a side over 1 MiB is never sent. A side is kept by its
blob and language (8 a view), so a read after a change asks only for the
sides that changed. An unchanged line takes the old side's colours (side
by side, the right column's takes the new side's), or the other side's
when its own isn't highlighted; a renamed file's old side is read as its
old name's language. As built: a line whose text
isn't its side's line (the file changed since the diff was read) stays
plain; in a highlighted line, the text outside every span and the `+` or `-`
take the card's `text` colour; a side that couldn't be read says "not
highlighted: " and why in the header, and is asked for again when the view
next reads.

**The branch switcher** opens from the bar's branch, the changes view's
branch button or `git.switch-branch` with no argument: the current
branch, local branches by most recent commit, remote-only ones (at most
200 each), filtered as typed, and "Create branch …". Switching runs `git
switch` (`-c` to create), never forced and never with a stash; with
changed files, or another terminal in the checkout, it asks first
("Switch to main? 3 uncommitted files come with you.", "At least …" when
the read was cut; "A terminal in web · studio works here.", or "… and 2
more work here."); git's own refusal is said and nothing changes. A
paste (⌘V) goes into its filter, and into the commit message while it's
being written, never the terminal behind.

**Commands** (all in Jump anywhere): `changes.open`, `changes.stage-hunk
[path n]`, `changes.unstage-hunk`, `changes.stage-file [path]`,
`changes.unstage-file`, `changes.commit [message]`, `changes.next-file`,
`changes.previous-file`, `changes.next-hunk`, `changes.previous-hunk`,
`changes.layout`, `changes.compare`, `changes.stage-all`,
`changes.unstage-all`, `changes.discard-file [path]` and
`changes.discard-hunk [path n]` (each asking as its icon does; no plain
key), `git.switch-branch [branch]`,
`git.create-branch <branch>`. With a changes view focused, plain keys act
on it (provisional): `n`/`p` hunks, `]`/`[`
files, `s`/`u` stage and unstage the hunk, `S`/`U` the file, `c` the
message, ↑ ↓ PageUp PageDown scroll.

### A machine's worktrees

Built, then changed as the owner asked (the icon, only what can be
cleaned up, cards, sizes). `model::worktrees` says what a worktrees tab shows and
asks for, `ui::worktrees` draws it. **Its look** (the
Worktrees, A worktree's files and Clean up boards): a pane card with the
title "Worktrees on <machine>" and its summary; each worktree a soft
card, its branch on a tag, its marks and how many changes aren't
committed as tinted tags, its size in mono, the terminals working there
as outlined tags beside Clean up; a shown worktree's tree and file on
soft cards beside the list, a lime bar on its card; Clean up's dialog
over a scrim, what would go and what git said each on a box. **The list is the daemon's**
(`Client::worktrees`): the app runs no git
to list worktrees and works none of their facts out (D27). Only a machine
this home owns has the tab: `worktrees.open kai-box` says "only an owner
of kai-box lists its worktrees", and asks nothing of that machine.

**The tab** opens from the worktrees icon on a machine's row in the sidebar or
`worktrees.open [machine]` (with no machine: the focused pane's, when
this home owns it, else this machine), titled
"studio · worktrees", at the strip's end before the Agents view and
settings, in a group of its own with that label; one per machine; this
device's own, never in a structure nor in `window-state.json`, so it
isn't there after a relaunch. It isn't split.

**The list**, on the left (the whole tab until a
worktree is shown): a line ("3 linked worktrees in 2 repositories ·
searched 3m ago", and that the search was cut short when the daemon says
so; what the last Clean up did, or why the machine couldn't be asked, in
its place), then **only what can be cleaned up**: each repository that
has a linked worktree, a heading (its folder's name, "bare" for a bare
repository, its path, and at the right "2 worktrees · 19.3 GB": how many
it has and the disk they use together, or "measuring…" while any of them
isn't measured) over its linked worktrees, each a **card** as wide as
the list, in the changes view's card look (the pane's fill, border and
radius). The daemon omits main checkouts and empty groups. Rank by
measured repository total, then folder size, largest first. Unknowns go
last and ties keep daemon order. All and Ready share that order. Use a
checkbox or Space for [cleanup](worktree-cleanup.md). Each card shows
only facts from the daemon.

- line 1: its folder's name, its branch (or "detached at 3f2a9c1"; one
  cut to fit is whole in its tooltip, as a cut repository's path is), its
  marks (**locked**, **folder gone**, **nothing to lose**:
  `Worktree::has_nothing_to_lose`, never for one that couldn't be read
  or compared), and at the right its **size on disk** ("104 MB", "19.2
  GB": `model::worktrees::rows::disk_size`, whole megabytes under a
  gigabyte, one decimal from a gigabyte, powers of 1000), or
  "measuring…" while its daemon measures it, or "size unknown" once its
  daemon has said it couldn't (`DiskSize`);
- line 2: what removing it would lose, "3 uncommitted · 1 ahead · 3 files
  +5 −2" (against the default branch; "nothing to compare with"
  when the daemon sent no comparison), or just "merged" when it has
  nothing to lose, or, for a worktree git couldn't read, "git couldn't
  read it: " and git's reason;
- line 3: when it was **made** and its **last commit**, as the sidebar's
  coarse ages ("2d ago": `model::machines::seen_short`; the exact time
  in each one's tooltip), each, as the list's "searched 3m ago", the age
  its daemon gave against its own clock as it answered
  (`Worktrees::age`) and the time gone by since the list came, measured
  here (`Listing::age`): this device's clock is never compared with that
  machine's, and an age still moves between lists, at each redraw; and the
  **terminals working there**, each named as the branch switcher names its
  place ("web · studio"), from the terminal ids the daemon sent;
- **Clean up**, a bordered button at its foot, on every card.

A click on a card selects it and shows its files. ↑ and ↓ keep the
selected card whole in view, by the cards' real height in the list's
(`View::step`: with its repository's heading when it is that
repository's first). The selected card has
the selected fill, and the focused pane's border while its tab has the
focus; the one whose files show has an accent bar at its left; a hovered
one is filled lighter.

**Sizes**. The daemon sends a list immediately. When sizes are missing,
it measures in the background and sends the list once more, including
any failures (`ListedWorktrees::measured`). The app accepts that update
only for the list it still holds (`Worktrees::is_again`,
`Listing::on_measured`). A later list could reuse the same path for a
different worktree. The tab fixes the order when the first nonempty
list settles. New folders follow others in their group. New groups
come last. Reopening ranks everything again. An unmeasurable folder
says "size unknown". No timers or extra reads (D27).

**A worktree's files**, beside the list once one is shown, as the
changes view's two cards. Left, its **file tree**: the sidebar's folder
tree (`model::files`: listed lazily by the machine's daemon, four
listings in flight) starting at the worktree's folder, walked and drawn
by the code that walks and draws the sidebar's (`model::folder_rows`,
`ui::files::tree_entry`: 500 rows a folder, then "N more"; a cut listing says
"showing 10 000 of more"), hidden entries
shown but git's own `.git`; each changed file marked **A**, **M**, **D**
or **new** (not tracked; a rename is **R**), each folder with how many
changed files it holds, and every folder holding one opened when the
changes are first read (one closed by hand stays closed; a deleted
file, and a folder gone with its files, is drawn where it was). A
folder that is itself the change (a submodule at another commit) is
marked as a file is, and a click on it shows its diff as well as
opening it. The marks are worked out once, when the changes are read.
Right,
the selected file: a changed one as its **diff against the merge base**
with the default branch, what isn't committed included
(`Client::git_changes` with `Compare::WorkingTree` and the worktree's
`compared_with` from the list: the daemon found that base for its
counts, and the app never finds one, D27; each
list that says another is followed, the changes read again from it; the
changes view's
own diff: Unified or Side by side, syntax highlighted from each side's
whole file (the merge base's blob and the work tree's file), folds read
with `git_blob`, a binary file's sizes, a big file folded; where the
daemon says it compared the worktree with its own last commit (no
default branch, histories that share nothing) only what isn't committed
is listed, and with nothing (a branch with no commit) every file is
new, so what isn't committed is always marked; a worktree git couldn't
read there has no diff, and says why, over as many lines as it takes), a
new file
whose content the read didn't carry (past its first 200 new files, or
where it was cut at 1 MiB) and an unchanged one as its text, as the
file viewer shows it (`Client::read_file`, highlighted, "unchanged ·
read-only"). The first changed file shows at once, as a click would show
it (a new one listed by name only as its text, "new · read-only"). Read-only: nothing
is staged here. A worktree whose folder is gone has no tree, and says so.

**When it asks**: its machine's `Worktrees` when the tab opens or
is shown again, when the window gains focus, and after each Clean up the
machine answered; the shown worktree's changes, open folders and text
with them; one ask of a machine at a time (the sidebar's icon shares it),
an ask wanted meanwhile following it; never on a timer. A worktree no
longer listed is let go of.

**Clean up** opens a dialog in the pane menu's look over the tab, and
asks the machine for its list again: until that list comes the dialog
offers nothing to press ("Checking…" where Remove goes, and Enter does
nothing), so what it says would go is what is there now, not what was
listed when the window last had the focus; and every list that comes
while it is open says it again (the lines, the default button, the
branch's box unless the person set it). It says: "Remove yori-links?",
its path, then what would go, from the daemon's facts: "11 uncommitted
changes would be lost", "3 commits aren't on main: the branch keeps
them" ("no branch keeps them" for a detached one), that git couldn't
read it or that it couldn't be compared with a default branch (so what
it would lose isn't known), and the terminals working there as the
branch switcher says them ("A terminal in web · studio works here.", "…
and 2 more work here."); then **Also delete branch feat/links if
merged**, ticked only for a worktree with nothing to lose; and
**Cancel** beside **Remove**, which is the filled, default button
(Enter) only for a worktree with nothing to lose: otherwise Enter
cancels, as Escape and a click outside do. Remove asks the daemon
(`Client::remove_worktree`), never forced. When the machine answers no
(git's own reason, when git refuses: uncommitted changes, a submodule, a
lock), the dialog stays and says its words, asks for the list once more
("Checking…" again), and only when that list has said again what would
go does the button become **Remove anyway** (`force`): git's words name
one reason, and what was written there since the dialog opened must be
named before anything is forced. Remove anyway is a second, separate
click, never the first and never the default: it takes no press for a
double-click's time after it appears, so the second press of a
double-click on Remove never forces. A machine that wasn't asked (it
can't be reached, a path the protocol can't carry: the client crate's
`Error::NotAnswered`), or whose answer never came, says why and keeps
**Remove**; so does a list that couldn't be read after a refusal. While
a removal is under way the dialog can't be closed nor another worktree's
opened ("fix is still being removed: wait for it"), so its answer is
always said; if its tab is closed meanwhile the list is still asked for
again, and the sidebar's row counts right. Nothing is said to have gone
until a list the daemon read after the removal shows the worktree gone
(`Worktrees::is_after` the removal's answer, the daemon's own marker,
whichever of the two arrived first: a list it read before the removal
says nothing either way, and the app counts no asks to tell): then the
dialog closes and the list's heading says "Removed yori-links. Deleted
branch feat/links." ("Kept feat/links: " and git's reason for a branch
it kept); if no such list can be read, or it still has the worktree, the
dialog stays and says so. A main checkout is never offered: it has no
card, and `worktrees.clean-up` with its path says "/src/api isn't a
worktree studio lists", asking nothing (the daemon refuses it too).

**Commands** (both in Jump anywhere): `worktrees.open [machine]`,
`worktrees.clean-up [path]` (the worktree at that path in the tab the
commands act on, the focused one, else the one opened last; with no
path, the selected one; it opens the dialog, which asks first). With a
worktrees tab focused, plain keys are its own and reach no program: ↑ ↓
move between the cards, Enter shows the selected one, Delete (or
Backspace, the Mac's delete key) opens Clean up for it, Page Up and
Page Down scroll the list; the wheel scrolls the list, the tree, the
diff or the text under it (nothing, over the dialog).

## Extensibility [12]

M10f brings [extensions](private-panel.md) forward. Settings → Extensions
reviews and installs them, and Jump anywhere opens an installed one by its
name, at the right of this window.
General views, viewports and user-defined agents stay in M10 (D15).
The app renders the guest’s controls even with no daemon or panes.

## Keys

| Action | macOS | Linux and Windows |
|---|---|---|
| Jump anywhere | ⌘K | Ctrl+Shift+K |
| The new-tab menu: a terminal or an agent (provisional) | ⌥⌘T | Ctrl+Shift+Alt+T |
| New tab / new session in this window | ⌘T / ⌘⇧N | Ctrl+Shift+T / Ctrl+Shift+Alt+N |
| New window, with a new session in it / close window | ⌘N / ⌘⇧W | Ctrl+Shift+N / Ctrl+Shift+Alt+W |
| Move tab to new window | ⌘⌥N | Ctrl+Shift+Alt+M |
| Next / previous window | ⌘\` / ⌘⇧\` | none (the window manager's) |
| Split right [9] | ⌘D | Ctrl+Shift+D |
| Split down | ⌘⇧D | Ctrl+Shift+Alt+D (provisional, Q-KEY-4) |
| Previous / next pane [9] (reading order, wrapping within the tab) | ⌘[ / ⌘] | Ctrl+Shift+[ / Ctrl+Shift+] |
| Previous / next tab | ⌘⇧[ / ⌘⇧] | Ctrl+Shift+Alt+[ / Ctrl+Shift+Alt+] (provisional, Q-KEY-4) |
| Previous / next session's tabs (provisional) | ⌘⌥[ / ⌘⌥] | Ctrl+Shift+Alt+PageUp / Ctrl+Shift+Alt+PageDown |
| Close pane | ⌘W | Ctrl+Shift+W |
| Zoom pane, or zoom it back (provisional) | ⌘⇧↩ | Ctrl+Shift+Alt+Enter |
| Move pane to a new tab (`pane.to-tab`; Jump anywhere, rebindable) | none | none |
| Move pane to a private session (`pane.to-private`; Jump anywhere, rebindable) | none | none |
| Select tab 1–9 | ⌘1–9 | Ctrl+Shift+1–9 |
| Drive: take, ask, or hand back | ⌘J | Ctrl+Shift+J |
| Hand over to the asker | ⌘Y | Ctrl+Shift+Y |
| Share session: the Share dialog (`session.share`) | ⌘S | Ctrl+Shift+S |
| Session history: the focused pane's session's history tab (`session.history`, Jump anywhere only) | none | none |
| Quick start: interactive first-launch guide (`quick-start.open`, Jump anywhere only; opens automatically on a fresh install with no saved windows until dismissed) | none | none |
| Set up your machines: the setup screen (`setup.open`, Jump anywhere only) | none | none |
| Chat: the focused pane's session's chat panel, open with its composer (`chat.toggle`) | ⌘⇧C | Ctrl+Shift+Alt+C |
| Expand the chat panel, or put it back beside the panes; collapse it, which closes it (`chat.expand`, `chat.collapse`; Jump anywhere, rebindable) | none | none |
| New browser tab (`tab.new-browser`) | ⌘B | Ctrl+Shift+B |
| Collapse the sidebar to the rail, or open it (`sidebar.toggle`) | ⌘⇧B | Ctrl+Shift+Alt+B |
| Settings | ⌘, | Ctrl+Shift+, (provisional: Ctrl+, would take a Ctrl key from programs) |
| Copy the selection / paste / select all | ⌘C / ⌘V / ⌘A | Ctrl+Shift+C / Ctrl+Shift+V / Ctrl+Shift+A |
| Echo: read the selection aloud; with nothing selected, stop the voice (`echo.selection`) | ⌘E | none (no voice there) |
| Stop the voice, while it reads | Esc | none |
| Microphone pass-through: toggle live microphone for the active remote Linux terminal (`mic.toggle`) | ⌘⇧M | Ctrl+Shift+M |
| Create a snippet from the selection (`snippet.create`; the pane menu, Jump anywhere, rebindable) | none | none |
| Run a snippet (picked in Jump anywhere; "Snippets") | none | none |
| Start / end of the line: Ctrl+A / Ctrl+E to the program | ⌘← / ⌘→ | none (Home, End; bind in `keys.toml`) |
| Delete to start of line: Ctrl+U to the program | ⌘⌫ | none (Ctrl+U) |
| Scroll the view to the previous / next prompt the shell marked (OSC 133) | ⌘↑ / ⌘↓ | Ctrl+Shift+Alt+Up / Ctrl+Shift+Alt+Down |
| Scroll the view up / down a line | ⌘⇧↑ / ⌘⇧↓ | none (the wheel; bind in `keys.toml`) |
| Scroll the view up / down a page | ⌘PageUp / ⌘PageDown (fn⌘↑ / fn⌘↓) | Ctrl+Shift+PageUp / Ctrl+Shift+PageDown |
| Scroll the view to the top / back to the live screen | ⌘Home / ⌘End (fn⌘← / fn⌘→) | none (bind in `keys.toml`) |

Rules: ⌘ on macOS is Ctrl+Shift elsewhere, with the same key; plain Ctrl,
Alt and Ctrl+number always reach the program; every action is also in
Jump anywhere (⌘K); keys are rebindable in `keys.toml`, which stores only
the user's overrides so changed defaults reach existing users. `keys.toml`
(in the config folder, `~/.config/yori/`) holds the app's bindings (`[app]`,
command ids as in Jump anywhere) and `yori attach`'s prefix key (`[attach]`,
a Ctrl key, default Ctrl-]), which `yori attach` reads once M3 has merged.

Built: the defaults are data files in the app
(`crates/app/keymaps/macos.toml`, and `linux.toml` for Linux and Windows),
read by the same parser as `keys.toml`, whose overrides apply over them.
The Linux map is provisional: where macOS
adds ⇧ to a ⌘ key, it adds Alt, since ⌘ is already Ctrl+Shift there. Keys
match by the key's place on a US keyboard (its physical code); maps per
keyboard layout come when keymaps are settled. A ⌘ key with no binding
does nothing.

**Line keys, scroll keys and text keys**.
The line keys (`input.line-start`, `input.line-end`,
`input.delete-to-line-start`) send the control bytes Ctrl+A, Ctrl+E and
Ctrl+U to the focused pane's program (as they are, not through the
encoder, so a program using the progressive keyboard protocol gets the
byte, not its code), by the rules typed keys go by: while it drives, or as
the first key when nobody drives (D26); into a pane someone else drives
they go nowhere, and the pane says so. They are bound on the Mac only:
off the Mac `cmd-left` is Ctrl+Shift+Left, a program's key, and Home, End
and Ctrl+U are there already. For the same reason the line scroll and
top / bottom have no default off the Mac (Ctrl+Shift with the arrows,
Home and End stays the program's), and
the prompt keys there add Alt. The scroll keys (`scroll.previous-prompt`,
`scroll.next-prompt`, `scroll.line-up`, `scroll.line-down`,
`scroll.page-up`, `scroll.page-down`, `scroll.top`, `scroll.bottom`)
move only the pane's own view (each client's own scroll), so they
work while watching and send nothing; in a viewer tab they scroll the
file, the prompt keys going to its top and end. Line keys and text keys
are only a terminal's: where a field, a card or a menu has the keyboard
(Jump anywhere, find, a group's name), or a viewer, a changes view or a
worktrees tab has the focus, their keys are as if unbound (⌘⌫ in a field doesn't wipe the
shell's line). Prompts are the ones the shell marks with OSC 133 (fish does by
itself; bash and zsh need a shell integration script). Without marks,
⌘↑ and ⌘↓ don't move. A redraw (opening a terminal that is already
running) may not carry the marks of the prompts before it. A **text
key** sends text of the user's own, as typed (never as a paste), with
`{ send = "…" }` in place of a command id; TOML's escapes write control
keys (`\r` is Enter, `\u0003` Ctrl+C):

```toml
[app]
"cmd-shift-g" = { send = "git status\r" }
"cmd-left" = ""                     # unbind a line key
```

A text key's text is at most 64 KiB (a longer one is refused when
`keys.toml` is read), and holding the key sends it once.
The same is `input.send <text>` through the automation socket's `do`; Jump
anywhere doesn't list it, since it needs the text. A command kept under a
name, pasted and submitted, is a snippet ("Snippets"), not a text key.

### Input in part 1

Status: **Built** (`crates/app/src/ui/input.rs`,
`ui/clipboard.rs`, and the input half of `ui/mod.rs`).

- **Every key exactly as a terminal sends it**, through
  libghostty-vt's encoder in the focused pane's modes: each winit key
  event (or `input` key) becomes the encoder's event, with the physical
  key, the modifiers with their sides (macOS says which side; on X11 and
  Wayland the side is the one whose key was last pressed), the text the
  layout typed without Ctrl, the key's unshifted character, and the
  modifiers the layout used up (Shift when it changed the text; on the
  Mac, an Option that types characters). Releases go to the encoder too
  (only the progressive protocol reports them), except a key the app
  took. Ctrl+number sends the classic bytes (Ctrl+2 NUL, Ctrl+3–7 ESC
  to US, Ctrl+8 DEL). On Linux and Windows Ctrl+Shift is the app's ⌘,
  but only for chords with a binding: every other Ctrl+Shift key
  (Ctrl+Shift+Left, Ctrl+Shift+F5, an unbound Ctrl+Shift+letter) goes to
  the program. On the Mac a ⌘ key with no
  binding still does nothing, and neither does any other key with
  ⌘ held (⌘+F13, ⌘ and a keypad key). Off the Mac, a key with Super (the
  Windows key) held is the app's in the same way: no binding uses Super
  there (`cmd` is Ctrl+Shift), so it does nothing, runs nothing
  (Super+Ctrl+Shift+D isn't Ctrl+Shift+D's split) and never types its
  letter. So off the Mac a Super+key never
  reaches a program, not even one that asked the progressive protocol
  for every key (its press, repeats and release are all the app's). Super or ⌘ alone still reaches the
  encoder, which sends nothing for it unless the program asked the
  progressive protocol for every key.
- **Ctrl with a non-ASCII character**: outside
  the progressive protocol, Ctrl with a key that typed one non-ASCII
  character sends that character as typed (Ctrl+ä is `ä`; Ctrl+ü on a
  German layout's `[` key is `ü`, not ESC), as classic terminals do; on
  a letter key it stays the letter's control byte (Ctrl+С on a Russian
  layout is `^C`). A program that asks for the protocol gets its codes
  (`CSI 228;5u`).
- **Caps Lock and Num Lock**: read from each
  platform, since winit's modifiers don't carry them (`ui/locks.rs`).
  On X11, XKB's state over a connection of the app's own to the
  window's display (connecting and the first answers on a thread of its
  own, so the window never waits on the X server), asked once and then
  told each change of its locked
  modifiers; on Wayland, a keyboard of the app's own on the window's
  connection, whose `modifiers` events carry the compositor's XKB state;
  on the Mac, the key event's own flags (Caps Lock; a Mac has no Num
  Lock). Caps Lock is XKB's `Lock` modifier and Num Lock its `Mod2`
  (libxkbcommon's names for them). Both are read before each key,
  without waiting, and given to the encoder: they're the progressive
  protocol's lock bits (Caps Lock 64, Num Lock 128), set as its
  specification says (and libghostty-vt writes them): on every key that
  isn't text from the first flag on, so with Num Lock on (as many Linux
  desktops start) flag 1 gives Up as `CSI 1;129A`, Escape as
  `CSI 27;129u` and F1 as `CSI 1;129P`; on text keys only with flag 8
  (every key as an escape code). A program that asks for the protocol
  has to mask them. Legacy keys never carry them. Where they can't be
  read, both are off.
- **The keypad**: with Num Lock on, its keys
  type their digits and signs, in application keypad mode (DECKPAM)
  too, as mode 1035 (on by default) says. A keypad key that types no
  character (Num Lock off, or Shift reversing it) is its other key, by
  its place: 7 Home, 8 Up, 9 PageUp, 4 Left, 5 Begin, 6 Right, 1 End,
  2 Down, 3 PageDown, 0 Insert, `.` Delete (libghostty-vt's `NumpadEnd`
  and the rest), so it sends that key, never its digit. A program that
  turns 1035 off gets application keypad sequences in DECKPAM for the
  digits and signs (`ESC O q`, `ESC O k`), Num Lock or not; the keypad's
  other keys still send what End, the arrows and the rest send, in the
  cursor-key mode (`CSI F`, or `ESC O F` under DECCKM).
- **Layouts**: what the layout types is sent as typed. A dead
  key types nothing (the encoder hears it as composing) and the next key
  sends the composed letter. AltGr on Linux is the layout's own level,
  not a modifier: AltGr+Q on a German layout sends `@`. **Option-as-Alt**
  (`option_as_alt`: `off`, the default, `left`, `right`, `both`) is the
  Mac's; elsewhere Alt is always Alt (ESC and the key). On the Mac,
  outside the progressive protocol and modifyOtherKeys 2, Option+Left,
  Option+Right and Option+Delete send `ESC b`, `ESC f` and `ESC d`
  (jumping and deleting by word in shells, as Option+Backspace already
  sends `ESC DEL`), regardless of `option_as_alt`.
- **Input methods**: winit's input-method events (macOS marked
  text, XIM on X11, text-input-v3 on Wayland), allowed in the window
  with the terminal purpose, only while the focused pane drives (off
  while it's watched); the candidate window goes to the cursor's cell,
  given again whenever the cursor moves. The text being composed is
  drawn at the cursor, over the terminal, underlined and cut at the
  pane's edge, and never sent; committed text is sent once, as typed
  (never as a paste). While a composition is showing, keys are the
  input method's: one the OS still delivers is dropped, so an Escape
  that cancels a composition doesn't reach the program, and the next one
  does. A composition left in a pane that loses the focus, or stops
  driving, is dropped and the input method reset, so it never keeps
  that pane's keys. On the Mac, Option keys that are Alt are told to
  the window too (winit's Option-as-Alt), so Option+E is `e` after ESC,
  not the accent's dead key.
- **Selection and the clipboard**: a drag selects (by cells of the
  pane's own view), a double click a word, a triple click a line; ⌘A the
  screen and its scrollback; a click alone clears it. The selection is
  drawn behind the text in the theme's selection colour, without shaping
  rows again. ⌘C copies it as plain text (nothing without one); ⌘V reads
  the clipboard on a thread of its own (at most 16 MiB and 3 s, else it
  says why and pastes nothing; the window never waits on it) and sends
  it as a paste in the program's modes (bracketed when it asked; unsafe
  control bytes replaced; line breaks become CR otherwise), in pieces of
  at most 64 KiB, the brackets around the whole, a few pieces each turn
  of the window's loop, only while driving. One paste at a time (another
  meanwhile says one is still being sent), and a held ⌘V pastes once. A
  paste cut off (a piece refused, or control moving elsewhere) sends no
  more; a bracketed one cut off while this person still drives is
  ended with its closing bracket, so the program never stays in paste
  mode. The
  clipboard is X11's selection or Wayland's data-control protocol on
  Linux, with XWayland's X11 clipboard where the compositor has no
  data-control, and the general pasteboard on
  macOS. Programs' clipboard writes (OSC 52) reach it while the setting
  `clipboard_writes` allows and the pane drives,
  at most one a display refresh (the latest); reads are never answered.
- **Mouse**: when the program asked for reports and the pane
  drives, presses, releases, drags (and motion, if it asked for every
  motion) go to it in its format, the wheel as buttons 4 and 5 (at most
  10 a scroll); a drag or release outside the
  pane is reported at its edge, so the program always hears the
  release. Shift+click and Shift+drag still select. A click with the
  link key on a link is never reported.
- **Links**: text a program marks as a link (OSC 8; text
  that only looks like an address isn't one). While the link key
  alone is held, ⌘ on macOS and Ctrl elsewhere (not the Ctrl+Shift that
  stands for ⌘ in keys), the link under the pointer is marked: a
  single underline in each of its cells' text colour, over every cell
  of it shown, across the rows it wraps over, in the scrollback and a
  cropped pane too, and the pointer is a hand. Pressing or
  letting go of the key with the pointer still shows or takes the mark
  away; with no key held a link has no mark. A press on a marked link
  holds it, and letting go on the same link opens it on this machine,
  whatever its scheme: its target, as one argument and never
  through a shell, to `open` on macOS or `xdg-open` elsewhere, started
  apart from the app and never waited for. An opener that can't be
  started is said once in the app's log; nothing is shown. It works in
  every pane, driving or watching, of any machine: opening sends
  nothing to the terminal. **A file** is the exception to all of this (M5w;
  `model::link::file_path`): a `file://` link, or a path as plain text
  (`src/main.rs`, `./a.rs:42`, `~/b.md:3:7`, `c.rs:10-20`, `d.rs(4,2)`), in a
  pane of a machine this home owns, is marked the same and opens in a viewer,
  beside the terminal or, with no room or in a shared session, in a tab, at
  the line named. Its machine is asked first, for the first byte of it: in
  the folder the shell says it is in, then in the one the session started
  in. With no such file a message says "no file at …" and nothing opens. Only the lines
  under the pointer are looked at, never the whole scrollback. A `file://`
  link naming another host than that machine or `localhost` opens nothing and
  says there is no such file: it is never given to this device's opener.
  In a session shared with you, files open nothing either: they are its owners'.
  **A link to the loopback of another machine
  this home owns** (built, M8f; `model::forwards::loopback`): an `http`
  or `https` link whose host is `localhost` (or `localhost.`),
  `127.0.0.1` or `[::1]`, in a pane of another machine this home is an
  Owner of, leads to that machine's server, not this device's: it opens
  through a forward of its port (80 or 443 when it names none), asked of
  this device's daemon as a port chip does, the link opened once it
  answers at the forward's port here with everything else kept (its
  user, path, query and fragment). The link is read as a browser reads
  it (the URL standard), so the host is the one the browser would go
  to, whatever the link's spelling (`LOCALHOST`, `127.1` and
  `%6cocalhost` are the loopback; `http://example.com\@localhost:3000`
  and `http://localhost:3000@example.com` are example.com, and open as
  written), and the link opened is the browser's reading of it, the
  port changed; a refusal is the pane's note. Other loopback addresses
  (`127.0.0.2`, `[::ffff:127.0.0.1]`) and `0.0.0.0` aren't the
  addresses a forward reaches, so they open as written too. Any other
  link, a link in this machine's own pane, and one in a session shared
  with you open as written. A harness build opens nothing: it counts
  (`state`'s `links`), and runs only the stand-in its test names
  (`YORI_TEST_LINK_OPENER`).
- **Alternate scroll** (mode 1007): on the
  alternate screen, when the program hasn't asked for mouse reports, the
  wheel sends cursor-up and cursor-down keys (`ESC [ A` and `ESC [ B`,
  or `ESC O A` and `ESC O B` in application cursor mode), one a row it
  turns, so pagers and manual pages scroll. At most 10 a display
  refresh, however many scroll events a trackpad's fling makes in it:
  what's asked for past that is dropped, not carried forward, so a
  pager stops when the fingers do. These keys aren't timed as typing
  (keypress to frame counts keys pressed). On by
  default, as in other terminals; a program turns it off with `CSI ? 1007
  l` (the redraw keeps that, so the app's pane knows after attaching).
  Only a pane that drives sends them: a pane you only watch scrolls its
  own view, as Shift+wheel always does. Otherwise the wheel scrolls the
  pane's own view.
- **Focus reports** (mode 1004): the pane with the keyboard hears `CSI I`
  when it gets it (the window gaining focus, or focus moving to it) and
  `CSI O` when it loses it, while driving.
- **Bell:** the pane bar shows "bell" with an accent dot for 1.5 s. The
  bell also plays a sound and marks its tab: see "The bell's
  sound and mark".
- **`keys.toml`**: as part 1 built it, with `edit.copy`,
  `edit.paste` and `edit.select-all` added to the defaults. Maps per
  keyboard layout wait for keymaps.

The manual input matrix for each platform is
[engineering/input-matrix.md](engineering/input-matrix.md).

## Screens and sizes

The same model for the app, the CLI and, later, mobile:

- **Every client runs libghostty-vt and is sent bytes.** Attaching sends a
  redraw, then live output; the client feeds both to its own screen and
  draws from it. Before applying a redraw (on attaching, or a `Screen`
  after falling behind) the client prepares the receiver itself: the app
  and mobile start the pane from a fresh screen (the app feeding it the
  terminal's history first, when it asked for it, then `end_history`, and
  the redraw onto that same screen), except that the app,
  reconnecting to the same terminal (a daemon restart), keeps its copy's
  scrollback and prepares it as `yori attach` prepares a window (leaves
  and clears its alternate screen), so `just install` doesn't wipe
  history; `yori attach` clears its own alternate screen.
  The daemon sends every receiver the same redraw.
- **The terminal has its driver's size.** A pane whose size differs fits
  it on this device: the app and mobile scale or pan it (and say "screen
  is 120×40"; in part 1 the app crops it as `yori attach` does and draws a
  smaller one from the top left; scaling isn't built);
  `yori attach` in a smaller terminal draws the part that
  fits, following the cursor. Only
  while driving does the window's size reach the terminal, held at the
  1000 × 500 ceiling; `Attached` and `Presence` say the size it really
  is, and a `Screen` (after falling behind) is followed by a `Presence`.
- **Each client's own:** scroll position, selection, zoom and typing
  prediction (below) never reach the daemon or anyone else. Typing stays
  one driver per terminal.
- **Falling behind** gets the latest redraw, never a backlog: each
  terminal is on a channel of its own, whose credit the client grants back
  as it feeds what it was sent to its screen (protocol version 4). If mobile bandwidth needs it, compression per
  channel comes later.

## Rendering [1]

- **Terminal core:** libghostty-vt (D14), in our own wrapper, `yori-vt`.
- **Toolkit:** winit for windows, input and input methods, and wgpu for
  drawing, with our own small UI layer and text rendering (D21, which
  superseded GPUI's D7 after its spike, partly failed): Metal on macOS,
  Vulkan on Linux (X11 and Wayland); on the dev server, which has no GPU, Mesa's software Vulkan. Every widget
  (sidebar, tabs, panes, pane bar, Jump anywhere, settings) is ours, and
  glyphs come from our own atlas, shaped and rasterised by a permissive
  text library. `shot` renders offscreen into a wgpu
  texture on every platform.
- **Resize:** content reflows on resize the way the terminal core does it,
  with no flicker or torn frames while dragging a split or the window edge.
  A scenario measures this.
- **Damage tracking:** only changed rows are re-shaped; unchanged rows reuse
  cached glyph runs. Box-drawing and block characters are drawn as shapes so
  they join perfectly.
- **Frame pacing:** output from all panes is coalesced into one redraw per
  frame, except output right after a keypress, which draws immediately.
  Synchronized output (mode 2026) holds the frame until the program finishes.
- **Idle:** no timers or redraws when nothing changes; off-screen terminals
  don't render. Budget: an idle window with 10 terminals under 0.5% CPU.
- **Fonts:** a bundled monospace font and a symbols fallback for icon glyphs.
  D32: JetBrains Mono for terminals and Manrope for the
  UI (IBM Plex Sans as the setting `ui_font`), bundled under OFL-1.1; other characters, in terminals and UI
  text alike, from the OS's fallback fonts; ligatures off; the symbols
  font waits (Q-FONT-1).

### Terminal rendering in part 1

Status: **Built** (`crates/app/src/model/render.rs`,
`ui/terminal.rs`, `ui/text.rs`, `ui/boxdraw.rs`, `ui/gpu.rs`).

- **From the render state.** Each pane keeps a `yori_vt::RenderState`
  in its `Frame`, brought up to date from its screen at the start of each
  frame, for the panes shown only. A row the render state marks dirty is
  copied out (its cells' text, width, style, resolved colours and
  hyperlink mark) and compared with the copy kept for its `RowId`; only a
  row whose cells really changed gets a new version, and only a new
  version is shaped again (`RowCache`). libghostty-vt marks every row
  dirty when the screen scrolls; the comparison keeps that to the new
  rows. The frame's dirty marks are cleared as soon as the rows are
  copied. `state` counts the rows shaped (`perf.rows_shaped`).
- **Glyphs.** One shaped run per row and font: a change of bold or
  italic, or a character from a fallback font, starts a new run (harfrust,
  ligatures and contextual alternates off). Each glyph is placed at its
  cell's left edge, never at the shaper's advance; a wide character (CJK,
  emoji) takes its two cells, centred in them, and any glyph wider than
  its cells is scaled down to fit. Box drawing (U+2500–257F), block
  elements and shades (U+2580–259F), braille (U+2800–28FF) and the
  powerline triangles (U+E0B0–E0B3) are drawn as shapes on whole pixels,
  so lines meet across cells at the 1.55 line height, double
  lines included.
- **Styles.** Bold and italic (the font's faces), faint (the text at half
  opacity), inverse (text and background swapped, the defaults too),
  invisible (no text or lines), strikethrough, overline, and underlines
  single, double, curly, dotted and dashed, in their own colour (SGR 58)
  or the text's. A link (OSC 8) has no mark of its own (`state` says which
  cells are part of one) but while the link key marks it (Links, in "Input
  in part 1"). Blinking text (SGR 5) is drawn steady: only the
  cursor blinks. Glyphs
  are clipped to the cells shown, so a wide glyph in the last column of a
  cropped pane, or an italic or emoji overhang, stays inside the pane.
- **Colours.** Every pane's screen is set up with the theme's look
  (`set_default_colors`: text, background, cursor, and the palette: the
  theme's 16 (Yori Light's, or the person's theme's); Yori
  Dark's 16, its INFO, WARN and failure colours among them, some of them
  placeholders until a whole palette is chosen, with the usual
  6×6×6 cube and greys above). Default colours are resolved when drawn,
  and compared every frame, since libghostty-vt marks nothing dirty for
  them: a program's OSC 10, 11 or 12 is drawn at once with no reshaping;
  a program's own default background fills the terminal's whole area.
- **Fonts and fallback.** The four JetBrains Mono faces and three
  weights each of Manrope and IBM Plex Sans are built into the app (`crates/app/fonts/`,
  THIRD_PARTY_NOTICES.md); `terminal_font` may name another installed
  family. A character the terminal's face lacks comes from the installed
  fonts (fontdb): colour emoji faces first for emoji (a presentation
  selector, a keycap, or a wide pictograph), then the faces made
  for the region of the app's language (else of the locale, `LANG`), other CJK
  faces, symbol and maths faces, monospace faces, the
  common sans faces, and every other. The window's thread never reads
  font files to find out: the first time a character needs a fallback, a
  thread of its own works out every installed face's coverage from its
  character map, once, in that order, and publishes it face by face; the
  window only searches ranges, at most 64 new characters a frame; if
  that thread fails part way, what it published is kept and the rest
  is answered with the box. The face found is read into memory on
  another thread of its own the first time it is needed (once a file,
  for a collection's faces), never on the window's; its characters draw
  nothing until it is read, and come from the next face that has them if it
  can't be. The terminal
  font chosen at start is read before the first frame. A
  character not answered yet (still being worked out, its face still
  being read, or past the
  frame's 64) is left out for now and its row is
  shaped again on a later frame, so a flood of characters no font has
  never stalls the window. What each character is
  drawn in is kept (up to 16,384, then forgotten at once); the bold or
  italic face of the same family is used where it has the character, and a
  variable font is set to the weight asked for; a
  character no font has keeps the box (`state`'s `fonts.uncovered`).
  A character that only a colour emoji face has (`✅` with no selector)
  is drawn from that face rather than as the box.
  UI text (the sidebar, the strip, menus, hints, the pane bar) falls
  back the same way, character by character: a character IBM Plex Sans
  lacks, such as `⌘` in "⌘K" or `✳` in a tab an agent titles "✳ <its
  name>", is drawn from the first installed font that has it, in the same
  order and through the same bounded lookups, its mark or selector kept with
  it; an emoji is one with a presentation selector or keycap, or a
  pictograph from U+1F000. A label with a character not answered yet draws
  the box for now and is shaped (and measured) again on a later frame, as a
  row is; one no font has keeps the box and is in `fonts.uncovered`. The
  window and `shot` draw UI text the same way.
  Colour emoji (bitmap or layered) keep their own colours. Emoji take the
  cells libghostty-vt gives them: without grapheme clustering (mode 2027,
  the program's to turn on) `❤️` takes one cell and is drawn scaled into
  it.
- **The glyph atlas.** One 2048 × 2048 RGBA texture (16 MB, its bound),
  coverage in alpha for text and the pixels themselves for emoji and SVG
  program marks, packed in shelves and keyed by font, glyph and size (a
  mark by its file, its size in device pixels and whether it is dulled).
  When it fills it starts again and the frame is built again; if one frame alone needs more than
  it holds, that frame draws what fits rather than move glyphs it has
  placed, and the glyphs it left out are remembered as not drawn, so
  later frames like it don't rebuild it each time. A later frame needing
  fewer glyphs than that one did and wanting one left out starts the
  atlas again once to draw it (a screen cleared and a dropped character
  typed). Each set of glyphs gets that fresh start once until a set not
  seen since fills the atlas, and one that drops glyphs on it lowers the
  bar to its own need; after that a set may have another once a second
  has passed since the last (on the next frame drawn), so a glyph left
  out isn't left out for good and the fresh starts stay at most one a
  second, even when a too-big frame and a small one take turns
  (`perf.atlas`).
- **The cursor.** Its shape as the program sets it (block, bar,
  underline; DECSCUSR), else the setting's (`cursor_style`,
  `cursor_blink`, through `Screen::set_default_cursor`, so a program's
  reset goes back to the setting), in the look's cursor colour (or the
  program's, OSC 12) with the text under a block in `cursor_text`. It is
  drawn as the program left it in every pane while the window has focus,
  whoever drives; as a hollow block while
  the window doesn't have the keyboard. It isn't drawn while the program
  hides it, while the view is scrolled away from it, or while the
  terminal isn't running. The focused pane's cursor blinks (530 ms) only
  while the program asks, the window has focus and there was output or
  input in the last 30 s; then it stays on and nothing more is drawn.
  (The tests' short timers shorten the 30 s: testing.md, "Timers in
  tests"; `state`'s `window.cursor_blink` says whether it blinks and is
  on.)
- **Frame pacing.** Output from any shown pane asks for a frame, at
  most one per display refresh (the monitor's rate where winit says it,
  else 60 Hz), presented through wgpu's FIFO (vsync'd) queue; on Wayland
  winit also waits for the compositor's frame callback, so a hidden window
  draws nothing. A key sent to a pane's program waits up to 2 ms for its
  echo: output arriving in that pane within 2 ms is drawn at once, never
  coalesced. Such an echo's frame isn't held back by the app's own pacing,
  so while someone types into a flood the app may ask for more than one
  frame a refresh; the FIFO present queue bounds what reaches the screen
  to one a refresh. `state`'s `perf.key_ms` is keypress to the frame drawing the
  echo, timed from the key event's arrival (winit gives no OS timestamp)
  to the frame's submission (wgpu doesn't say when it reaches the
  screen).
- **Synchronized output.** Every screen follows mode 2026: while a
  program holds the frame the pane keeps drawing the frame from when the
  hold began (`drawn.held` in `state`); a hold older than 1 s is ended by
  the app. A timer runs only while a shown pane is held.
- **Idle.** No frames and no timers when nothing changes: the timers are
  the layout's write, the cursor's blink and the 1 s hold limit, each only
  while needed. Panes of tabs not shown, and windows hidden or minimised
  (winit's `Occluded`), feed their screens and draw nothing. `state`
  says it: `perf.frame_wanted` (a frame asked for and not drawn yet),
  `perf.wakes_in_ms` (when the window next wakes for a timer of its own,
  `null` with none), `perf.reads_pending` (how many answers are still
  to come to reads the window started by itself: whether a machine has
  git and a pane's repository, what's installed on a machine, a
  folder's listing; each may draw a frame when it comes) and
  `perf.machine_changes` (how often a machine's
  row changed, its state or a round trip that really moved, each drawn),
  so a check counts the frames of a quiet time only once nothing is
  pending, and allows one for each such change. And it says why each of
  the last 8 frames was drawn: `perf.frame_causes`, each
  `{"frame": its number as `perf.frames` counts, "why": [...]}`, what
  asked for it in a few words (a notice's kind, such as "notice: a git
  read's answer" or "pane: output"; a window event; a timer; "automation:
  do pane.split-right"; "the display server (exposed)" for a frame the
  app didn't ask for; "the model changed" for a window that had drawn an
  older model), so a frame nobody expected explains itself.
- **Resizing and watching.** A driving pane's screen is resized and
  reflowed at once, every frame of a drag; the daemon hears the latest
  size after each frame, at most once a frame per pane (and before any
  key typed in that pane after it), and the daemon's word on an earlier
  size, arriving late, doesn't shrink the screen back.
  `perf.torn_frames` counts frames that drew a driving pane from a screen
  not at the pane's size (0 expected): it holds by construction, since
  the screen is resized with the pane, and catches anything moving it off
  that size (a stale size from the daemon, or resizing only once the
  daemon confirms, which the app never does). A watching pane shows the terminal at its
  driver's size: cropped to follow the cursor when bigger, from the top
  left when smaller.
- **Scrollback**. The wheel and trackpad (three rows a notch, or the
  trackpad's pixels in rows; fractions of a notch, which X11's smooth
  scrolling gives, add up rather than each being rounded) scroll the view of the pane under the
  pointer; output doesn't move a view scrolled up, and a key sent to the
  program brings it back to the live screen. A reconnect (a daemon
  restart) keeps the scrollback (below). **History**: a pane attaching its
  terminal (each pane does once) asks for what scrolled off before it came
  (`attach_with_history`), so its scrollback starts with the terminal's
  newest 10,000 lines (at most 4 MiB), on this machine or another; the
  pieces count in the window's per-pane turn, as output does, and the pane
  shows the screen once the last has come.
- **One pane's flood doesn't hold up another.** What each pane's
  attachment hears comes to the window in a queue of the pane's own; the
  window takes from them in turns, at most 64 KB of output from each a
  turn, drawing and reading input between turns.
- **`state`** has, for each pane, `drawn` (the rows the last frame drew,
  cropped, the cursor as drawn, the fonts its rows used and the cells no
  font has, and, when asked with `"styles": true`, each row's runs of one
  style with their colours and attributes), `terminal_rect`, `scroll`;
  and `cell`, `fonts.fallbacks` and `fonts.uncovered` for the window.
  `shot` brings the shown panes' frames up to date first, so it draws the
  terminals as they are.

### How the app uses `yori-vt`

Each pane keeps its own `yori_vt::Screen`, fed the terminal's bytes, and
one `RenderState`. Nothing here depends on winit or wgpu:
the app's `ui` layer maps winit's types to these.

- **Setting up a pane:** `Screen::set_render_holds(true)` (synchronized
  output), `Screen::set_default_colors` (the theme's colours and
  palette, again whenever the theme changes; the foreground and
  background together, since libghostty-vt reports neither while one is
  unset) and `Screen::set_default_cursor` (the setting's cursor shape and
  blink: shown until a program sets its own, and what its reset,
  `CSI 0 q`, goes back to), for every screen a pane makes
  (`ScreenSetup`). A change of the default or cursor colours alone (OSC
  10, 11, 12) marks no row dirty: compare `state.colors()` each frame
  (built so: the app's `Frame` counts such a change as a change of look).
- **Each frame:** with the pane's screen locked, `state.update(&mut
  screen)`; then, without the lock, `state.dirty()` (`Clean` skips the
  pane), `state.rows()` and for each row `row.id()`, `row.is_dirty()`,
  `row.selection()` and `row.cells()` (text, `Width`, `Style`, resolved
  `fg` and `bg`, `selected`, `hyperlink`), `state.cursor()` and
  `state.colors()`; after drawing, `state.frame_done()`. Shaped rows are
  cached by `RowId`; a row that isn't dirty and whose id is still present
  reuses its cache. Dirty marks are conservative (every row is dirty
  after a scroll), so a row's cells can be compared with the cache before
  re-shaping (built so: the app copies a dirty row's cells,
  compares them with its copy for the row's id, and calls `frame_done`
  as soon as they're copied). Use one `RenderState` per screen: anything else
  that reads a render state from it (another `RenderState`,
  `Screen::redraw`) makes the next update a full one.
- **Synchronized output:** while `screen.render_hold()` is set the
  update keeps the frame from when the hold began; after 1 s the app
  calls `screen.end_render_hold()`. The update after a hold is full.
- **Scrollback:** `screen.scroll_viewport(Scroll::Rows(n))`,
  `Scroll::Bottom` when a key is sent; `screen.scrollbar()` and
  `screen.viewport_at_bottom()`. Output doesn't move a view scrolled up.
- **Selection:** `screen.select(from, to, rectangle)` while
  dragging, `select_word` and `select_line` for double and triple
  clicks, `select_all` for ⌘A, `selection_text()` for ⌘C,
  `clear_selection()`; positions are cells of the view.
- **Keys:** a `KeyEncoder` (built: one for the window, set
  from the focused pane's screen before each key); before encoding,
  `keys.set_modes_from(&screen)` (application cursor and keypad keys,
  the progressive keyboard protocol's flags, Alt's ESC, backspace mode)
  and `keys.set_option_as_alt(..)` from the setting (the Mac's only).
  A `KeyEvent` carries the physical `Key` (winit's `KeyCode`), `Mods`
  with their sides, the modifiers the layout `consumed`, the `text` it
  typed without Ctrl and Alt, the `unshifted` character, and
  `composing`. While an input method composes, keys go to it, not the
  encoder; committed text is sent as typed. ⌘ (Super) keys never
  reach the encoder: the app keeps them, bound or not (off the Mac
  too). `Mods` carries `caps_lock` and `num_lock`
  from the platform (`ui/locks.rs`).
- **Traditional bytes unless asked**:
  unless the program turned on the progressive keyboard protocol or
  modifyOtherKeys 2, the encoder sends what classic terminals send:
  Ctrl+[ ESC, Ctrl+I TAB, Ctrl+M CR, Ctrl+Shift+letter that letter's
  control byte (Ctrl+Shift+A `\x01`), Ctrl+@ NUL, Ctrl+Enter and
  Shift+Enter CR, Ctrl+Tab TAB; every other Ctrl+letter is its control
  byte too, so the byte-exact `keys-reach-program` check holds; and
  Ctrl with a key that typed one non-ASCII character, not on a letter
  key, that character as typed. A program that
  asks for the protocol gets its escape codes for all of these.
- **Mouse:** one `MouseEncoder` per pane, `set_modes_from(&screen)`
  and `set_geometry` on every resize; `screen.mouse_tracking()` says
  whether clicks go to the program (Shift+drag still selects). Wheel
  events are buttons 4 to 7. `screen.alternate_scroll(rows, max)` is the
  wheel as cursor keys while the screen wants alternate scroll (the
  alternate screen, mode 1007 on, no mouse reports), else `None`.
- **Paste and focus:** `screen.encode_paste(text)` (bracketed when
  the program asked; unsafe control bytes replaced) and
  `screen.focus_report(gained)` (only when the program asked).
  `paste_is_safe` says whether a paste has line breaks.
- **Clipboard writes:** `screen.set_clipboard_writes(allowed)`
  (from the setting, in `ScreenSetup`); each write the program makes
  then comes back from `take_events` as `Event::ClipboardWrite(text)`
  (plain text for the standard clipboard only, at most
  `MAX_CLIPBOARD_WRITE`). Off for a new screen, so the daemon's never
  pass writes on; reads are never answered, whatever the setting.
- **Answers:** the budget and the hold during a paste are
  the workspace's (`Workspace::send_replies`), on top of
  `screen.set_answers(Some(Answers { scheme,
  cell_pixels, version }))` (in `ScreenSetup`, again whenever the theme,
  the terminal font or the window's scale changes); after each feed and
  resize, `screen.take_replies()` gives what the program's queries got
  (at most `MAX_PENDING_REPLIES` bytes wait; more are dropped and
  counted), and `screen.color_scheme_report()` is mode 2031's report
  when the program asked for it. Off for a new screen, so the daemon's
  screens never answer anything.
- All of these bytes go to the terminal only while driving.

## Typing latency

- **Local echo prediction** for remote terminals: draw a typed printable
  character before the echo arrives, only after the program has echoed
  recently (which hides passwords and editor normal mode), and drop all
  predictions on any mismatch. Watchers never see predictions.
- Target: keypress to pixels under 10 ms locally, and the prediction path
  within the same budget on remote machines.

### Prediction in the app

Status: **Built** (`crates/app/src/model/predict.rs`, drawn by
`ui/terminal.rs`).

- **What's guessed.** While a pane drives, each key it sends is also
  guessed at, where it's safe: a printable character (ASCII, and the
  Latin, Greek and Cyrillic letters: one cell wide for sure, in legacy
  or enhanced CSI u encodings) appended into open space (allowing
  right-side prompts and TUI borders past a blank cell, faint
  autosuggestion ghost text, and wrapping onto a blank next row) or
  inserted mid-line (shifting trailing text right when room remains);
  Backspace (at end of line or mid-line), forward Delete, word deletion
  (`Ctrl+W` and `Alt/Option+Backspace`), delete-to-line-start
  (`⌘Backspace` / `Ctrl+U`), and delete-to-line-end (`Ctrl+K`); and
  cursor motion by character (`Left`/`Right`), word (`Alt/Option+Left/Right`,
  `Alt+B`/`Alt+F`, `Ctrl+Left`/`Ctrl+Right`), and line (`⌘←`/`⌘→`,
  `Ctrl+A`/`Ctrl+E`, `Home`/`End`), including editing and crossing
  soft-wrap boundaries across continuation rows. Every other key (Enter,
  Esc, Tab, Up/Down arrows, Ctrl-C/D/R/Z, pastes) guesses nothing.
- **When it's drawn.** Guesses are grouped into bursts: at an OSC 133
  `B` shell prompt on the primary screen (emitted automatically by Yori's
  `zsh` and `bash` shell integration, or by the user's own shell), a
  burst draws from the very first character (0 RTT wait) and disarms
  immediately on Enter, Esc, Ctrl-C, or any other non-predicted key
  before a remote command can prompt for a password. Inside a coding
  agent reporting `Idle` or `Done` (`AgentStatus`), alphanumeric/space
  prompt starts also draw from the first character (leaving `/`, `!`,
  `@`, and `Blocked` permission prompts silent until echoed). Everywhere
  else (bare shells without OSC 133, `vim` insert mode, other TUIs), a
  burst draws as soon as one of its keys is echoed where typed (including
  keys typed before that echo). Advanced editing
  and jump shortcuts (mid-line insert, Delete, word/line delete, word/line
  motion) only activate once the burst is confirmed or at an OSC 133 `B`
  prompt (keeping `Ctrl+A` prefix keys in `tmux`/`screen` silent). Any
  non-predicted key starts a new burst, and if the program moves the
  cursor between bursts a fresh unconfirmed burst starts. A wrong
  character echoed at a guessed cell drops all guesses and locks guessing
  until a non-predicted key and frame change (hiding `*`-echoing password
  prompts); an undrawn miss drops quietly without counting a rollback.
  Never predicted while the daemon reports PTY `NoEcho` (canonical echo
  off), while libghostty-vt flags password input, while the cursor is
  hidden, while scrolled back, during a paste, while the machine isn't
  answering, or when not driving. Switching between primary and alternate
  screens resets active guesses; on alternate screen and mouse-enabled
  TUIs, burst confirmation keeps non-echoing command modes silent while
  echoing insert/prompt modes predict locally.
- **Where.** `local_echo` in `settings.toml` and the settings tab:
  `remote` (the default) on another machine's terminals whose network
  round trip or observed keypress-to-echo latency is 15 ms or more
  (covering LAN machines under load, with 5 s hysteresis), `always`
  everywhere, `off` never.
- **Confirmed or rolled back.** Each time output reaches the pane's
  screen the guesses are checked against it, in order: one its cell
  shows is confirmed; one still to come (its cell blank, the cursor not
  past it) waits; anything else is wrong, and every guess goes at once
  (the pane then shows only what the program drew). Guesses made before
  a key that guesses nothing (Enter) stay drawn until the screen next
  changes, then go unless confirmed, so the echo replaces them without a
  flicker even when it scrolls the screen.
- **Look** (as the owner answered): a guessed
  character is drawn as the program would draw it (in the look of the
  cell before it), with a 1 px underline in the theme's muted colour once
  it has waited 30 ms for its echo, so on a fast link nothing is ever
  marked; the cursor is drawn after the last guess. The guesses are drawn
  in rows of their own (the frame's row with them put in, shaped once per
  change), never in the pane's screen.
- **Only a drawing aid.** Nothing is sent that wouldn't be anyway (the
  keys go exactly as without it), and no guess reaches the daemon,
  another member or the pane's own screen. Watchers never predict.
- **Cost.** Nothing while idle: no timer runs while a pane has no guess;
  with guesses, one wake when the oldest would be given up on and one to
  mark each (30 ms after its key). A key drawn as predicted is drawn in
  the next frame at once, not waiting for its echo; `state` gives its
  times as `perf.predicted_key_ms` (p95 under 10 ms), each pane's
  guess as `panes[].predicted` and its rollbacks as `panes[].rollbacks`.

## Icons

Rules: every icon has exactly one meaning and is used for nothing else;
every icon-only button has a tooltip naming the action and an accessible
label naming the action and its target ("Open acme-web in <editor>"); no
typed characters standing in for icons (`>_` and `</>` are drawn
strokes, not text); one stroke, 1.5 px at 1×, no fills but
the filled pushpin and star, and the settings sections' `◐` half and
`♪` head; an **app's own icon always means "start or
open that app here"**. Add an icon to this table before using it.

| Icon | Where | Meaning | Tooltip |
|---|---|---|---|
| `>_`, a chevron and an underscore, no box | pin and group quick actions; a hovered folder in the tree; new-tab menu | Open a new terminal tab in this folder | "New terminal tab here" (a folder's: "New terminal in api on studio") |
| Pushpin, its head outlined / filled | a hovered folder in the tree | Pin this folder / unpin it | "Pin api on studio" / "Unpin api on studio" |
| Two pages, one over the other | a hovered folder or file in the tree | Copy its path | "Copy path of api on studio" |
| Eye, plain / struck through | machine row, while its folders are shown | Show or hide hidden files | "Show hidden files on studio" / "Hide hidden files on studio" |
| `>_`, small (11 px, muted) | pane bar; a session row and a terminal row with no agent; a tab, 12 px, as its icon | The pane's (session's, terminal's, tab's focused pane's) program is a plain shell, or one the catalog doesn't know: not a button | none |
| `</>`, two angle brackets and a slash | pin and group quick actions, for an editor with no mark of its own | Open this folder in the editor | as the editor's own icon's |
| A four-point spark, stroked, in the program's catalog colour | wherever a program's mark goes, for one with no mark file | That program (as its mark) | as its mark's |
| The agent's own icon | pin quick actions; new-tab menu | Start that agent in a new tab in this folder | "Start <agent> here" |
| The editor's own icon | pin quick actions | Open this folder in that editor (another machine's over SSH); dulled when it can't open them | "Open ci in <editor>", with ": needs an SSH address for build" or ": <editor> can't take a port: …" |
| The program's own mark, small (12 px): dulled in the pane bar, full in a tab (since 2026-11-12) | pane bar; tabs, as the tab's icon | The catalog program running in that pane (the tab's focused pane): not a button | none (its name is the bar's or tab's title) |
| The agent's own mark (16 px) | agents section rows | That agent: the row goes to its pane | none (the row has its name) |
| The agent's own mark (14 px; 12 px on a terminal's row) | session rows and their terminals' rows | The agent running there: not a button | none (the row has its name) |
| Star, filled | machine row | This is your key machine; new sessions start here | "New sessions start here" |
| Star, outline | machine row | Make this your key machine | "Start new sessions here" |
| Folder | machine row | Show or hide this machine's folders | "Show folders on studio" / "Hide folders on studio" |
| Pushpin, filled, tilted 45° | pin row | Unpin this folder | "Unpin api on studio" |
| Laptop / desktop / server, in the state's colour | machine row; the rail | This machine / another / one reached over SSH, and how it's reached: not a button | the row's |
| Plus | machine row | A new terminal in that machine's home | "New terminal on studio" |
| Rounded box with a header line | group row | A group of pins | none |
| Speech bubble, with the unread count's pill beside it while there is one | pane bar, left of invite | Open or close this session's chat panel | "Chat ⌘⇧C" |
| Person with a plus | pane bar | Invite people to this session | "Invite people ⌘S" |
| Box split down the middle | pane bar | Split this pane | "Split ⌘D" |
| Corner arrows | pane bar, only in a tab of more than one pane or zoomed, and in a solo session's split only zoomed | Zoom this pane, or zoom it back | "Zoom ⌘⇧↩" / "Zoom back ⌘⇧↩" |
| A tab over a pane, an arrow rising out of it | pane bar, in zoom's place on a solo session's split | Move this pane to a tab of its own, right after its tab | "Move pane to a new tab" |
| Cross | pane bar | Close this pane | "Close pane ⌘W" |
| Cross, small (7 px, 1.5 px strokes) | a hovered tab, at its end | Close this tab: each of its panes as ⌘W | "Close tab api ⌘W" (the key only for a tab of one pane) |
| Branch: two commits and a branch | pane bar, before the branch; the changes view's branch and its commit field | The branch (with the bar's chevron: a list to switch it from): not a button by itself | none (the branch is "Switch branch from main") |
| Two rounded boxes, one behind the other, the front one ticked | the changes view, at the right of "NOT STAGED · n" | Stage every file listed | "Stage all"; dimmed, why |
| The same two boxes, the front one with a dash | the changes view, at the right of "STAGED · n" | Unstage every file listed | "Unstage all"; dimmed, why |
| An eraser: a slanted block over a line | a hovered Not staged row's end; a hovered hunk's header | Throw away these not-staged changes | "Discard changes" / "Discard hunk"; dimmed, why |
| A bin: a lid and a body with two lines | a hovered new file's row in Not staged | Delete this new file | "Delete file"; dimmed, why |
| A page, an arrow rising from its foot | a hovered deleted file's row in Not staged | Bring the deleted file back from the index | "Restore file"; dimmed, why |
| Chevron, pointing down (7 px) | pane bar, after the branch | The branch opens a list | none (as the branch's) |
| Magnifier | the tab strip's right end (since 2026-11-12; before, the sidebar's top and the rail) | Jump anywhere | "Jump anywhere ⌘K" |
| Two people | the rail | "Shared with you", with its count | "Shared with you · N" |
| Rounded square with two eyes | the rail | The agents section, with its count | "Agents · N" |
| Plus | the rail | Add a machine | "Add a machine" |
| Cross (9 px, 1.5 px strokes) | Add a machine's card, at its title's end | Close the card | "Close the card" |
| Gear: a toothed wheel round a hole | sidebar footer; the rail | Settings | "Settings ⌘," |
| `◎`, a ring round a smaller one | the settings' section list and narrow menu (the `Settings` board) | General: not a button by itself | none (the row has its name) |
| `◐`, a ring, its left half filled | the settings' section list and narrow menu | Appearance: not a button by itself | none (the row has its name) |
| `›_`, the terminal icon | the settings' section list and narrow menu | Terminal: not a button by itself | none (the row has its name) |
| `♪`, a note, its head filled | the settings' section list and narrow menu | Agents & sounds: not a button by itself | none (the row has its name) |
| `▭`, a rectangle wider than it is tall | the settings' section list and narrow menu | Machines: not a button by itself | none (the row has its name) |
| three lines of text, the last shorter | the settings' section list and narrow menu; a snippet's chip in Jump anywhere | Snippets: not a button by itself | none (the row has its name) |
| three lines of text and a plus | the pane menu | "Create snippet" | none (the row has its name) |
| a bin | a snippet's row in Settings | asks to delete the snippet | "Delete snippet Start the web server" |

## Program icons and the agent catalog [8, 18]

Status: **Built** (`crates/app/catalog/catalog.toml`,
`model/catalog.rs`, `model/workspace/agents.rs`, `ui/newtab.rs`; SVG marks,
the official ones too: `model/icon.rs`). The marks
and the new-tab menu had no board; they are as the owner answered.

The catalog is a data file in the app (app-agents.md has its fields): agents,
editors and tools, each with how it is recognised (`match`,
and for tools optional script extensions `match_ext`), detected
(`detect`, omitted for tools), started (`start`, omitted for tools; and
an editor's `remote` form for another machine's folders;
an agent's `conversation` and `resume` forms: each start of
it then gets a new id, which the session history's Resume carries on,
`model::catalog::conversation`; and its `prompt` form, for a first prompt,
`model::catalog::prompt`) and drawn (`mark`, and its official
`icon` where there is one). The pane bar, tab strip and sidebar terminal
rows pick the icon from the terminal's foreground program, which the
daemon reports by name (its `name`, and an interpreter's `script`), matched in order: exact `script`, script
extension `match_ext` (case-insensitive after the last `.`), exact
`name`, then version-stripped `name` (trailing digits and dots). Tools
show their mark only while running (never remembered when exited, and
falling back to `>_` rather than the agent spark if their icon is
missing), and never appear in Your Agents, the Agents view, the new-tab
menu or pin quick actions. `YORI_TEST_CATALOG` adds entries
after the shipped ones, read only by a build with the harness's `harness`
feature (the harness's builds; never the shipped app, built alone).

- **What's installed** on each machine this home is an Owner of is looked
  up by one exec there (`command -v` for each entry's `detect`, through its
  login shell), once when it is reached and again when the window gains
  focus an hour after the last look (`model::catalog::Installs`;
  `Effect::Look`). A login shell run with `-c` isn't interactive, so zsh
  doesn't read `~/.zshrc` nor bash `~/.bashrc`, where many put
  `~/.local/bin` on `PATH`: a name it doesn't find as a path is looked
  for again along the `PATH` of an interactive `$SHELL`
  (`$SHELL -i -c`, a POSIX shell only: fish reads its config either way),
  with nothing on its input and its errors dropped, stopped after 5 s
  (within the look's 10 s), and read from one marked line only, so what
  an rc file prints never counts. That `PATH` is searched by `/bin/sh`,
  so an rc file's alias or function of the name never counts either.
- **The new-tab menu**: the strip's `+` and `tab.new-menu` (provisional
  keys ⌥⌘T on macOS, Ctrl+Shift+Alt+T on Linux) open a card under the `+`:
  "New tab on build", then **Terminal** (⌘T's key), then each agent
  installed on the focused pane's machine in catalog order with its mark
  and its number 1–9; "looking for agents on build…" until the look is
  back, "no agents found on build" when none is. ↑ and ↓ move, Enter or a
  click picks, 1–9 pick that agent, Escape or a click outside closes it,
  and an app key closes it and runs. ⌘T still opens a terminal tab at once.
  An agent picked starts in a new tab of the focused pane's session, in its
  folder (a new session on the starred machine with no pane focused),
  through that machine's login shell by the path found. `agent.start <id>`
  does the same.
- **Marks** (D24 as changed 2026-11-10): each
  program's **official mark**, its owner's own published mark taken
  only from that owner's site or repository and converted mechanically
  where it breaks the SVG bounds, recorded in `assets/icons/SOURCES.md`
  (where from, its hash, the date, and the terms as checked, which none
  met); where the owner publishes no file the app can draw, **our own mark**:
  a four-point spark, stroked, in its catalog colour (it was
  its letters on a rounded square), 16 px in the agents section and the
  menu, 14 px on session rows and quick actions, 12 px in the pane bar and
  tabs, dulled in the pane bar (full in a tab since the owner asked,
  2026-11-12): its colour at 63% of its saturation and 72.5% of its
  brightness. An editor with no mark file shows the code icon on a pin's
  quick actions. **Your own marks**: an SVG or PNG at
  `$YORI_CONFIG_HOME/icons/<catalog id>.svg` or `<catalog id>.png`
  (`model::own_icons`) is drawn in place of that program's mark
  everywhere, within exactly the bounds below; read at launch and again
  when the window gains focus (a changed file is drawn anew, a removed
  one gives the mark back), never fetched; one out of bounds isn't drawn,
  saying why (at launch, and in the footer on focus). All fourteen
  shipped catalog programs ship their official mark (`SOURCES.md`). A tab
  shows its focused pane's mark between its dot and its title.
- **SVG and PNG marks**: an entry's `icon` names an SVG or PNG file in
  `assets/icons/`, bundled into the app (`model::icon::BUNDLED`). It is
  read when the catalog is, and used only within the bounds:
  - SVG: at most 64 KiB, its elements nested at most 32 deep;
  - only `svg`, `g`, `defs`, `path`, the basic shapes (`rect`, `circle`,
    `ellipse`, `line`, `polyline`, `polygon`), gradients and their stops,
    `clipPath`, bounded `mask` and `filter` with safe primitives
    (`feGaussianBlur`, `feDropShadow`, `feOffset`, `feFlood`,
    `feColorMatrix`, `feBlend`, `feComposite`, `feMerge`, `feMergeNode`),
    `title` and `desc`, and `<metadata>`, which is skipped with
    everything in it (so long as nothing in it is SVG's own, or has the
    name of an element resvg knows); no `<style>` in any namespace,
    anywhere, since resvg applies a style sheet whatever its namespace;
  - only the attributes of geometry, fill and stroke (no dashes),
    opacity, transforms, clip paths, masks, filters, gradients and their
    stops, `id`, `href`, `xml:space`, and the root's size
    (`model::icon::ATTRIBUTES`): no `style` or `class`, so no CSS;
    `mask=` and `filter=` accept only a single internal `url(#id)`
    reference (inline CSS filter functions are refused);
  - at most 16 elements with a `clip-path` (none on or in a
    `<clipPath>`), at most 8 with a `mask` (never nested, no filters
    inside a mask), at most 16 with a `filter`, at most 16 primitives per
    filter and 64 in all, and blur `stdDeviation` at most 64;
  - no `href` or `url()` but to an id in the file, and no processing
    instruction; a bare `<!DOCTYPE …>` line (the standard SVG 1.1 one) is
    tolerated, but a DTD with an internal subset or any entity
    declaration is refused, so no entity is ever expanded and nothing
    outside the file is read;
  - at most 64 moves, arcs or closings in a row in a path, since resvg
    and its rasteriser read each that draws nothing one call deeper;
  - as resvg reads it: no dashed stroke; clip paths at most 2 deep;
    nothing drawn (strokes, clip paths and filter regions included) more
    than 8 times its own size from its box; and something drawn when it
    is rasterised once at 16 px;
  - PNG: at most 256 KiB and 2048 × 2048 pixels, decoded with bounded
    memory via the already-pinned `png` crate, something drawn (at least
    one non-transparent pixel), and area-averaged in premultiplied alpha
    into the target box keeping its shape.

  One that breaks them, or can't be read, isn't drawn: the entry keeps
  our own mark and the catalog's problems say why ("its icon x.svg isn't
  drawn, filter= must name an id in the file, not an effect: its own mark
  is"). It is drawn in place of the spark in every place our own mark is
  (the agents section, the new-tab menu and the quick actions at 16 px or
  14 px, the pane bar and the tabs at 12 px), scaled to fit its box
  keeping its shape, centred, and dulled in the pane bar pixel by pixel
  as our own marks' colours are (a dimmed tab's at its alpha too). resvg
  0.49.0, default features off (no text, no fonts, no images), rasterises
  SVG marks and `model::icon` resamples PNG marks at the window's scale
  (its box in whole device pixels, its size the box's rounded: 12 px is
  15 at 1.25×, 18 at 1.5× and 24 at 2×; 14 px is 18, 21 and 28; 16 px is
  20, 24 and 32), once per size, into the glyph atlas, its place in the
  atlas found before it is rasterised. Besides the official marks,
  `assets/icons` holds `yori.svg`, our own (the app's icon), which no
  shipped entry uses and the smoke checks' stand-in agent draws
  (SOURCES.md).
  `state` names a drawn mark's file (`panes[].bar.icon.svg`,
  `sidebar.agents[].mark_svg`).

## Connect a machine

Status: **Built** (a card; one list, and an SSH install followed step
by step; a machine from anywhere;
`crates/app/src/model/connect.rs` and `connect/anywhere.rs`,
`ui/connect.rs`, `bridge/connect.rs`).
It is a card, not a page, and
the UI says "device key", product.md's word, never "machine key".

"+ Add machine" (`machine.connect`) opens **Add a machine**, a card over
the window as Jump anywhere's is (its scrim, card, border and radius;
about 480 px wide, near the top, as tall as what it holds), not a tab:
its title and a close ✕ ("Close the card"), then one list, no tabs. Escape,
the ✕ or a click outside closes it; while it's open it takes every key and
click (⌘V pastes into its field; typing on the list goes into its address
field; any other bound app key closes it and runs), and nothing reaches a
program. What it shows is kept for the next time it opens. The daemon of
this machine does everything: it looks nearby, dials, pairs and records;
`yori connect` installs over SSH; the card only shows what they say and
passes on the person's answers. Small headings are the sidebar's group
labels (spaced dim capitals).

- **Waiting nearby** (a quiet "looking…" beside it while the daemon
  looks): the machines announcing themselves on this network, each
  listed as this machine's daemon finds it and taken off as it goes
  (D27). The daemon looks for as long as
  the card is open and tells (`client.watch_nearby()`, kept while the
  card is open and dropped when it closes, which ends the daemon's
  looking): the card asks once, and nothing asks again or waits on a
  timer, so a machine shows as soon as it announces. Once the daemon
  says it looks, the list is what it has told: with none, "Nothing
  waiting nearby" (below) at once. What it told is forgotten when the
  card closes (the daemon tells no more of it), and told again when it
  opens. A card opened before the daemon was reached has it watch once
  it is; a watch the daemon refuses, or one whose looking ended by
  itself (`NearbyEnded`: what looks on the network for the daemon
  stopped), says why, not looking, with Look again
  (`connect.look-again`), which asks it to watch afresh. While the
  connection to the daemon is away nobody looks, and the card says so
  ("Couldn't look nearby: this machine's daemon isn't answering", no
  "looking…", nothing listed), never "Nothing waiting nearby"; it
  lists again by itself once the daemon watches again. Nothing is
  looked at by a timer: a card just opened always has the daemon watch,
  and with the card closed `connect.pair <name>` and
  `connect.look-again` look once (`client.nearby()`, at most 5 s), a
  look the watch replaces when the card opens. Each is a row of its name, its
  address and its fingerprint's ends, and Add (`connect.pair <name>`),
  which pairs with it by the fingerprint it announced (another key is
  refused). Every daemon announces itself while it listens, so a
  machine this home has paired already is listed too: its row says a
  quiet "paired" (in the board's muted text) in place of Add, with
  nothing to click, so the person sees it is nearby and already theirs.
  Paired means this home's daemon lists it among the machines it dials as
  their owner, matched by the fingerprint it announced, never by its name;
  one that only shares sessions with this home, or that no longer trusts it
  (pairing again lets this home back in), keeps Add. The machines that can
  be added come first, then the paired ones, each in the order found;
  `state` says which is which (`nearby.machines[].paired`). The rows have
  the room the rest of the card leaves in the window, measured as drawn: as
  many as fit, one at least, paired ones counted among them, and the
  rest counted ("and 2 more nearby"). `connect.pair <name>` with the card closed, when nothing is
  watched and so nothing is known, asks the daemon once (one look,
  `client.nearby()`) and pairs with the machine if that look lists it;
  if it doesn't, or the look fails, the footer says so ("Not adding
  build: …"); the card opened meanwhile drops the ask (the person adds
  from its list). With no machine announcing itself, the card says
  so: "Nothing waiting nearby. On the
  other machine, open Yori and choose *Let another device add this one*,
  or run this there:" and `yori pair`, copyable (a small copy button,
  "Copy yori pair"). When this machine's daemon doesn't look (`lan =
  false`, told by its refusal) it says so in plain words, with the line
  to add, `lan = true`, copyable; no switch (turning it on restarts the
  daemon, which is the person's to do). Another failure is said as it
  came, with Look again.
- **Not nearby** (the board `AddMachineAnywhere`): one
  row, "From anywhere, through its relay" / "Pair by the y1: address it
  shows, then compare six digits.", and Pair (named by the row's first
  line), which opens the paste step below. While this machine's daemon says it
  has no relay, the row says why ("This machine
  has no relay yet: …: a machine anywhere can't be added from here.";
  `state`'s `connect_anywhere_unavailable`) and has no Pair, and "Let
  another device add this one" opens the window for its networks.
- **Your SSH hosts**: the `Host` names without wildcards of this
  machine's `~/.ssh/config` (`Match` and `Include` aren't followed; at
  most 12) that no machine here has as its SSH address (`host` or
  `user@host`), each with Add ("Add <host> over SSH"), which runs the
  SSH install below for it. Shown only when there's one.
- **Or an address**: one field ("SSH address", `user@host`) with the
  same hosts as suggestions under it while it has the keyboard ("Use
  <host>"), and Add ("Add address", or Enter): the SSH install for it.
  An address that is empty, has spaces or starts with a dash is refused
  before anything runs, said under it.
- At the foot, two small links: **Let another device add this one**
  (`pairing.open`): this machine's own pairing window, in the card. On
  a machine that uses a relay (`client.home_relay()`) it is a window
  for anywhere (`client.open_pairing_anywhere()`; the show step below);
  on one that uses none, or when that window is refused, it is the
  window for its networks (`client.open_pairing()`), as before:
  "Waiting for a device… This machine shows as laptop." with our
  spinner, until one dials, then its code (below); Stop ends it.
  Which it opened is told before anything else
  (`ConnectNotice::WindowOpened`); until then the waiting line shows
  without the hint of where to add it from.
  And **Advanced**: a device key, its address and a name, and Add
  ("Add device", `connect.add-key <key> <address> [name]`), which this
  home dials from then on (`client.add_machine`), named after its host
  when no name is given; Back returns to the list.

**The pairing step** replaces the list while it runs: "Asking
build…" (Cancel) while dialing; then "Same code on both screens?", the
code large in the dashed box, one line of what it lets in ("desk will be
able to run anything on this machine as you, and this machine on desk.";
one-way, only the half that applies: "This machine will be able to run
anything on build as alice." or "desk will be able to run anything on
this machine as you."), and **They match** / **They don't**
(`connect.answer yes|no`); then "Waiting for desk to say yes…". The other
side answers where it runs (`yori pair` there, or its app); its yes
first shows as "desk says they match." under the answers, never above,
so they don't move under a click as it comes. The box
names the other device, never this machine. Paired, the machines this home
dials are read again, so it shows in the sidebar at once, and the card
closes itself, the footer saying "Paired with build: it's in the sidebar
now". Failed, "Nothing was added: why" and Close,
which puts the list back. One pairing at a time; closing the card stops one
not yet ended.

**It goes on by itself**: Add is the go-ahead, so the
plan's "Go on?" and lingering are answered yes by `--yes` (the plan shown
as it runs, under *The plan*), and a server's host key is trusted the
first time it's seen (`--accept-new-host-key`; one that changes later is
still refused). A **Cancel** link stays under the steps while it runs (it
sends Ctrl-C to its terminal, which takes back what it did). Only ssh
asking for a password or a key's passphrase stops it: the card says what
ssh asks (its prompt line, read from the run's terminal) with a field of
its own, drawn as dots, and **Send** (or Enter), which types it into that
terminal with Enter and forgets it; it is never written down, logged or
put in `state` (`connect.run.asks` is the prompt only). Anything else ssh
asks (a security key's touch) has "Answer in a terminal".

**The SSH install**: Add on a host or an address opens a new
session on this machine in a tab of its own, behind the card (not shown
or focused; its tab and pane bar "Adding <dest>"), running
`yori connect <dest> [--name <name>] --yes --accept-new-host-key --events
<file>` with the `yori` the app starts the
daemon with (`Options::find_yori`), the file one of the app's own in its
state folder (`YORI_APP_HOME`), unique to the run. ssh's own questions
are still asked in that real terminal. The bridge reads
the file every 100 ms while the run is under way (only then), one JSON
event a line (`yori connect`'s events: `reaching`, `looked`, `plan`, `question`,
`answer`, `step`, `done`, `failed`), and once the terminal has ended
reads it to its end and removes it. The card shows the run as a short
list of steps, each ticked once done, the current one with our spinner:
*Reaching build* → *Looking* (then the summary it printed) → *Your
go-ahead* → *Copying Yori* (*Updating*) → *Starting it* (*Restarting*) →
*Trusting this machine* → *Connecting* (Copying and Starting are left
out when there's nothing to install).

- While reaching, a small line: "If SSH needs anything else of you:" and **Answer in a terminal**, which closes the card and
  shows the run's tab; the card opens again by itself once the run moves
  on (or ends). No password field in the card.
- Your go-ahead shows the plan's numbered lines and the line after them,
  and **Install** / **Cancel** (`connect.go-on yes|no`); lingering's
  question is "Keep its terminals running after you log out?" with
  **Keep them running** / **Not now** (`connect.linger yes|no`). Each
  types `y` or `n` and Enter into the run's terminal; "Answered: going
  on…" until `yori connect` takes it.
- Failed (`failed`): the step turns red with one plain line made
  from why ("SSH refused the key for deploy@build", "No Linux build to
  send: run `just server-builds` here", "build wasn't found: check its
  address", "Cancelled: nothing was changed on …"; else as it said),
  what it took back under it, **Try again** (a new run to the same
  address), **Show details** (its tab, which is kept) and Back (the list).
- Done (`done`): the machines are read again, the card closes itself
  and the footer says "build is connected", or, with the UDP warning,
  "build is added. UDP 4710 isn't reachable on build: open it in its
  firewall"; the run's tab is closed once its terminal has ended.
- A `yori connect` that writes no events (or a terminal that ends
  without saying) is settled by how its terminal ended: exit 0 is done,
  anything else failed ("yori connect ended with exit code 2: Show
  details says why"). One run at a time; closing the card leaves it
  running in its tab, and opening it again shows it.

**A machine from anywhere**:
each step titles the card as the board does and has a ← (Back) before
its title, which returns to the list and stops a pairing not yet ended.

- **Paste** ("Add a machine from anywhere"): two numbered steps on soft
  cards. 1: "On the other machine, wherever it is, run" `yori pair
  --anywhere` in a box with Copy ("Copied" once it is on the clipboard,
  until the card moves to another step) and "It waits for 5 minutes and
  shows its y1: address: its key and its relay." 2: "Paste the address
  it shows", a field two lines high (`y1:…@relay.example.org` while
  empty; typing and ⌘V go into it), read as it is typed by the client
  crate's `read_key_address`, the rule `client.pair` reads one by: while
  it isn't a `y1:` address its border is amber and its help says why in
  the client crate's words ("That isn't a y1: address: it is y1:, the
  key's 52 letters, @ and the relay."), else "Pasting it trusts nothing
  yet: the six digits you both compare next decide." At the foot, "Or let
  it add this one" (the window, as the foot's link) and **Pair**
  (pressable only once the address reads; Enter too), which dials it
  (`client.pair(<address>)`, through its relay).
- **Reaching** ("Adding a machine"): "Reaching it through
  relay.example.org…" and "It must answer with the key in the address."
  The machine's name isn't known until it answers, so the relay the
  address reads is said.
- **Check** ("Adding travel-air"): "travel-air (7a1e 03c9 5bd2 e640)
  answered through its relay, and shows this code too.", the code a box
  a digit, "Same code on both screens?", They match / They don't
  (`connect.answer`), and "travel-air lets this machine in as its owner:
  it can run anything there as matt."
- **Done** ("Added travel-air"): the machines are read again and the
  card stays open: "Paired with travel-air" / "This machine is an owner
  of it now.", how it is reached from now on, and Done (the list).
- **Mismatch**: "They don't" ends it at once, whatever the daemon says
  next: "The codes didn't match: nothing was paired", what may have
  happened, and Try again (the paste step, the address kept). Ended
  otherwise (not reached, or the other side said no): "Nothing was
  paired" and why, in its words, with Try again.
- **Show** ("Let another device add this one", a window for anywhere):
  "On the other machine, wherever it is, run" `yori pair <this machine's
  y1: address>` with Copy, "laptop waits at its relay for 4:51 more or
  one pairing. …" (the time left
  from the daemon's own, `Pairing::ends`, a frame a second while
  shown), "It is let in here as an owner of this machine." and Stop
  waiting. A device that dials in shows its code as above.

`state`'s `connect` (scenarios.md, "App people") has all of it: `shows`
names the step (`paste`, `reaching`, `check`, `done`, `mismatch`,
`failed`, `show`), `page` is `anywhere` on the paste step,
`fields.anywhere_address` the address typed, `pairing.kind` `anywhere`
and `pairing.stage` `mismatch`, and `anywhere` holds whether the address
reads (`reads`), its `help` and whether it `warns`, the window's
`address` and `relay` (`window`), and the line `copied`.

### The setup screen (built)

One card over the window for what Yori may set up on your machines: what it
gives, the machines with a checkbox each, **Not now** and **Set up**. **See
changes** shows every file and all that would be added to it on each ticked
machine. Each machine's daemon says what it has to set up and does the work;
the app shows that and sends the answers
([designs/setup-screen.md](designs/setup-screen.md)).

- **When.** By itself, once for each step on this device, and never over
  what a person is doing: then the machine is only marked, and the screen
  opens at a later start. Opened that way it takes no key but Escape, and no
  click in its first half second. The quick start guide is hidden behind it
  until it closes. `setup.open` opens it at any time.
- **The mark.** A machine that needs setup has **Set up** on its sidebar row
  until it is answered on any of your devices. A click opens the screen for
  that machine.
- **Answers.** A ticked machine is set up, one unticked by hand is told **Not
  now**, and one that was offline is told nothing and keeps its mark. Closing
  the screen answers nothing. The work goes on with the screen closed.
- **Failures.** The row says which file and why, with **Retry**.

`state`'s `setup` is null while it is closed, else whether it opened
`by_itself`, its `steps`, its `rows` (`machine`, and `state`: `ticked`,
`unticked`, `unavailable`, `working`, `done`, `declined` or `failed`) and
whether `changes` are shown. The steps it has opened for are `window-state.json`'s
`window.setup_shown`.

## Settings

App settings live in `settings.toml`: theme (light, dark, or system), font
and size, UI zoom, Option-as-Alt (macOS), notification sounds, local echo
(remote, always, off), minimum contrast, clipboard writes by programs,
anonymous usage reports (on by default, D35; "Usage reports").

Part 1 builds the theme, terminal font and size, UI font
size, Option-as-Alt (`off`, `left`, `right` or `both`; default `off`),
cursor style and blink default, and clipboard writes by programs; the rest
wait. Local echo came next (`local_echo`: `remote`, the
default, `always` or `off`; the settings tab's "Local echo" row).
Then the favourite agent (`agent`: a catalog agent's id, a pin's
agent quick action where it is installed; unset, the default, the
most-used agent; the settings tab's "Favourite agent" row lists "Most
used" then every catalog agent, over as many lines as they need, and
choosing "Most used" takes the line out of the file; `agent.favourite
<id | most-used>` writes it too). Then the bell's sound
(`bell_sound`: a system sound's name, default `"Glass"` on macOS and
`"complete"` on Linux, or `"off"`; its row "Bell sound" since 0.4.2;
"The bell's sound and mark"). Clicking a choice in any sound row played
it once, until one Sounds switch replaced the rows; now each sound is
a drop-down list under the
switch again ("Agents' sounds"). Then an agent's sounds
(`needs_you_sound`, default `"Blow"` on macOS and `"dialog-warning"` on
Linux; `finished_sound`, default `"Glass"` and `"complete"`; each a
system sound's name or `"off"`) and `agent_sound_repeat` (`"until_seen"`,
the default, or `"every"`), each with its row ("Agents' sounds").
Then `notify` (`"mine"`, the default, `"all"` or `"off"`; the settings
tab's "Notifications" row, after the agents' sounds; "Notifications",
below). Then `keep_terminals` (`true`, the default, or
`false`; the settings tab's "Keep terminals" row, after "Local echo": a
switch, and under it "They come back as shells after a reboot. Closing one still ends it."). Every
terminal the app starts (a new tab, a new session, a split, a pin's or
agent quick action's start) is started with `keep` set to it, `false`
too, so the setting wins over its machine's `keep_by_default`; a change
applies to terminals started after it, and marks no running one. The
"Keep terminal" command (`terminal.keep`, Jump anywhere and `keys.toml`,
no key by default) flips the focused pane's terminal, its label "Don't
keep terminal" when it is kept; a refusal shows as any refused command
does, in the daemon's words. Nothing else shows whether a terminal is
kept, beyond a lost one's "lost (kept)". `settings.toml`,
`keys.toml`, `snippets.toml` ("Snippets"), `actions.toml` and
`icons/actions/` ("Quick actions"), `themes/` and `languages/` live in
`~/.config/yori/` (`$XDG_CONFIG_HOME` honoured), holding only what
differs from the defaults (and `usage_reports` once it was switched); the settings tab (⌘,) and edits by hand both
apply at once, and a bad value is reported with its line while the rest
applies.

### Usage reports

Status: **Built** (M9f). On each UTC day the app is used it sends one
anonymous report ([the privacy policy](PRIVACY.md), [its
design](designs/usage-report.md), [systems and
releases](designs/usage-system.md)).

- **The setting**: `usage_reports` in `settings.toml`, `true` by default;
  General's last row, "Anonymous usage reports", says what is sent, with a
  "Privacy policy" button that opens the policy in the browser and a switch.
  Unlike every other setting it doesn't keep what applied before when it
  can't be read (a value that is neither, a file that isn't TOML or can't be
  read, a link to nothing): it is then unknown, nothing is sent, the switch
  shows off, and the usage ID is kept. Left out (no file, or no such line) it
  shows on, but nothing is sent until a second read, 10 s or more after the
  first, agrees (`config/confirming.rs`): the file may be missing only while
  it is saved or synced. That read draws nothing unless the file changed.
  The switch writes `true` or `false`, never takes the line out. Turned off there, reports are off from the press, before it is
  saved.
- **Use** is a key press, a click or text from an input method in any window,
  from the window system, counted once it has done its work. Being open
  isn't, nor is the automation socket's input (but in a `harness` build).
- **What it holds**: the app's usage ID, and each machine the person owns
  with its own usage ID and session count. This machine is among them only
  while it runs a daemon that isn't unavailable. The first use of the day
  waits for the list of machines, however long the daemon takes to connect,
  then asks the connected ones for their IDs and waits up to a minute for
  those still being dialed. One not reached is reported without sessions, under the ID it last
  told.
- **Systems and releases**: the app's own system and release, and those of
  each machine reached: the system its daemon tells with its usage ID, and
  the release it said on this connection, never the last one known. The
  system is `macos`, `linux` or `windows`. A build that isn't a release says
  no version, and one that isn't three numbers of at most five digits is left
  out. What isn't known is left out.
- **When it fails** it is tried again after 15 minutes, then every hour of
  that day, and never shown.
- **`usage.json`** in `YORI_APP_HOME` (0600) keeps the app's usage ID, the
  machines' and the day last reported. Turning reports off deletes it.
- **Where to**: the collector's `/v2/report`. The address is built into a version tag's builds alone. Any
  other build has none and never reports. A `harness` build reads
  `YORI_USAGE_COLLECTOR` when it starts and takes only an `http` address on
  this machine.

### The bell's sound and mark

Status: **Built** (`model/workspace/bell.rs`,
`ui/sound.rs`, the dot in `ui/scene.rs`).

A bell (BEL) from any pane the app holds (every tab in the strip, on
every machine, sessions shared with you included) plays the
`bell_sound` setting, whether or not the pane is in view, and marks
its tab unless that tab is being viewed.

- **Viewed** means the tab is selected while the window has focus (not
  minimised or hidden). Where the window's layout hides one of its panes, as
  under a float, that pane isn't viewed: it marks the tab and notifies.
- **The bell mark**: a filled dot, about 5 px, in the theme's accent
  colour, at the top-right corner of the tab's icon; the tab stays 32 px
  wide. It goes when the tab is viewed. A bell in the viewed tab adds
  no mark.
- **Once until seen**: after a terminal's sound, its later bells
  are silent (its tab is still marked) until its tab has been viewed after
  not being viewed. A terminal in the viewed tab sounds once, then not
  again until its tab has been left (another tab selected, or the window
  unfocused) and viewed again. No timer. All of it is this app's, in
  memory, and never sent to the daemon.
- **The sound**: `bell_sound` in `settings.toml`, default
  `"Glass"`; `"off"` plays nothing (the mark still shows). On macOS it
  names a system sound (`/System/Library/Sounds`), played by name through
  `NSSound`, at the alert volume, without waiting (each sound kept while
  the app runs, so none is let go while it plays; one still playing starts
  again). On Linux it names a
  freedesktop sound-theme event (default `complete`), played by running
  `canberra-gtk-play --id=<name>` when that is on `PATH`, else nothing. A
  name the OS doesn't have plays nothing and is logged once. In the
  settings tab as "Bell sound" since 0.4.2 (it was `settings.toml` only): a
  choice of the same few system sounds and Off as the agents' sounds,
  clicking one played it once (until one Sounds switch replaced the
  row); now a drop-down list of every system sound ("Agents' sounds").
- The pane bar's brief "bell" (above) stays as it was.
- **An agent known only from its title** (a catalog agent that doesn't
  report) that rings while not working needs you, in the agents section,
  the Agents view and the pane bar's dot, with a notification while out of
  view (Notifications, below). Its bell sounds and marks as above, once: no
  second sound.
- Only the program's live output rings: a bell in history shown before
  attaching, or in a reattach's redraw, was rung before and never sounds.
- `state`: `tabs[].bell`, `panes[].bell_unseen`, and `sounds`
  (`played`, `last`, `muted_until_seen`, and `plays_with`: `system`,
  `stand-in` or `harness`). A harness build counts its sounds there and
  plays none, except through the stand-in its test names
  (`YORI_TEST_SOUND_PLAYER`, an absolute path, run as `<it> <name>`;
  never `canberra-gtk-play` or `NSSound`), so a smoke check can hear what
  was asked for without a sound reaching the desktop.

### Agents' sounds

Status: **Built** (`model/workspace/bell.rs`, `Heard`
in `model/pane.rs`, the rows in `ui/form.rs`); for the agents
the `notify` setting covers, pane or not
(`model/workspace/bell/agent_sound.rs`); its sound rows' drop-down lists
(`model/workspace/dropdown.rs`, `ui/dropdown.rs`,
`ui/system_sounds.rs`).

An agent's status reports play sounds from the terminal's own
record only, never a sub-task's, for **the agents the `notify`
setting covers** (the "Notifications" row): under
`"mine"` (the default) those this person started or drives, under
`"all"` every agent the app hears of, under `"off"` none, an open pane's
neither. Under `"mine"` a helper's "finished" is silent while its parent
runs, unless this person drives it or has a pane for it (its parent waits
on it, as for notifications); its "needs you" sounds. Who started and
drives a terminal, and its parent, are read from its machine's listing
of the terminal, never its agent record. A terminal shown **live** in a
pane (its attachment up) sounds from that attachment's status; any
other (no pane, or a pane starting, reconnecting, detached or failed)
from its machine's listing, on the changes a notification is shown for
(below), so a turn already seen on another of the person's devices
doesn't sound from the listing, and a machine's first listing sounds
nothing. A status a pane is told on attaching or catching up sounds only
for a change from what the app already heard of the terminal (one made
while its link was down), never otherwise. Each change sounds
once, whichever channel hears it first and however many panes show it:
the app keeps, per terminal, the last record any channel took.

- **Needs you**: its state becomes `blocked` or `error`, whether or
  not the pane is in view; once each time it enters. `needs_you_sound`,
  default `"Blow"` on macOS, `dialog-warning` on Linux.
- **Finished**: a turn ends into `done` or `idle`, whether or not
  the pane is in view. `finished_sound`, default `"Glass"` on macOS,
  `complete` on Linux.
- **Repeats**: `agent_sound_repeat`, `"until_seen"` (the
  default: once per terminal until seen, as the bell) or `"every"` (each
  change, at most one status sound per terminal every 2 s); the settings
  tab's row "Repeat agent sounds" (Once until seen, Every time).
  `"until_seen"` is armed again once the turn that sounded (for
  "finished" the one that ended; for "needs you" the one that ended into
  the ask, as a turn ends when the agent leaves `working`, or the one under
  way if that was seen already) is **seen** on any of the person's devices, as the daemon keeps seen per person and
  lists it, or its tab is viewed here; so a sound in front of the
  person is armed again at once. The bell mark a status sound set goes
  the same way, while a bell's mark goes only when its tab is viewed
  here. A terminal with no pane has no tab to mark.
- **Seen**: whenever the tab viewed (selected, the
  window focused and shown) has a pane whose agent has ended a turn its
  daemon doesn't list as seen by this person, the pane's attachment says
  so (`Attachment::seen`), once a turn (again after a reattach if the
  daemon still doesn't have it).
- Both set the bell mark, as the bell does. While a terminal has a
  status record, its bells set the mark but don't sound.
- Each sound is a system sound's name or `"off"`, played as the bell's
  is. A pane sounds only for changes heard while attached, never the
  status it gets on attaching, a reconnect or a restart: each redraw
  forgets the pane's status until the daemon says it again.
- **The settings tab**: one switch, "Sounds"
  (`sounds`, default on), silences the bell's and the agents' sounds,
  which keep what they are for when it is on again. Under it, "Bell sound"
  (`bell_sound`), "Needs you sound" (`needs_you_sound`) and "Finished sound"
  (`finished_sound`) are each a **drop-down list**, as Echo voice's is: a
  button saying the sound set ("Off" for `"off"`), which opens a list under
  it (above, where the window has no room below) of Off, every system sound
  by name (sorted, each once), then a name set in the file that is none of
  those (a sound set by hand, or no longer installed, still shows and stays
  picked). Picking one (a click, or Enter) closes the list, writes it and
  plays it once, the one already set too and whatever the Sounds switch
  says; Off is written and plays nothing (`Workspace::preview_choice`). Then
  "Repeat agent sounds".
  - **The system sounds** are read once as the app opens, on its main
    thread before the first window, as the voices are
    (`ui/system_sounds.rs`): on macOS each file `NSSound` plays (`aiff`,
    `aif`, `aifc`, `caf`, `wav`, `mp3`, `m4a`, `snd`, `au`) in
    `/System/Library/Sounds` and `~/Library/Sounds`, by its stem (a name
    in both is listed once and plays the person's own; `/Library/Sounds`
    plays when set by hand but isn't listed); on Linux each `oga`, `ogg`
    or `wav` file at `sounds/<theme>/<profile>/<file>` under
    `$XDG_DATA_HOME` and each `$XDG_DATA_DIRS` folder (their defaults
    when unset), by its stem, a sound event's name. A link to a file is
    followed, a dangling one skipped, a link to a folder never followed.
    Only a name `bell_sound` accepts is listed. A folder that can't be
    read lists nothing from it, said once in the log. Every installed
    theme is listed, but libcanberra plays only from the desktop's theme
    and those it inherits: a name only another theme has plays nothing,
    said once in the log, as any missing sound is. A harness build lists
    `harness-chime` and `harness-ping`.
  - **A drop-down list** (the sound rows' and Echo voice's alike): ten
    rows at once, scrolled by the wheel and kept in view by the arrow
    keys; ↑ ↓ move, Enter picks, Escape or a click outside closes it, and
    an app key closes it and runs. One is open at a time in a window:
    opening one closes any other and the pane and new-tab menus; with one
    open, a click on another row's button opens that row's list in its
    place, and on its own button closes it. Only the button under the
    pointer lights. A list opened under a row covers the rows below it
    (acceptable). It closes with the
    window's focus, and whenever the window shows a tab other than
    settings (the settings tab closed, or another shown by a key, a click
    or automation), so no list takes another tab's keys. Settings showing
    another section keeps it open, its row out of view, until a pick,
    Escape or a click outside ("Keep it open").
  - Before 0.4.2 the bell's sound had no row; then one Sounds switch
    replaced the rows, leaving each sound to `settings.toml`, until the
    drop-down lists came.
    The `settings` smoke check proves the switch is written and plays
    nothing, and that each list opens under its own button, another
    row's takes its place, a pick is written and heard once (picked
    already, the switch off, by a click or by ↓ and Enter), Off heard
    not, and a list closes once another tab is shown.
- `state`: `panes[].agent` (`state`, its word or `null` for no record,
  and `turn`; `null` until the daemon has said one), the sounds in
  `sounds`, as the bell's, with `sounds.system`, the system sounds the
  rows offer; and `dropdown`, null or the open list: its `row`
  (`"echo_voice"`, `"bell_sound"`, `"needs_you_sound"`,
  `"finished_sound"`, or `"snippet_machine"` or `"snippet_target"` in a
  snippet's form), its `items` by name as shown, `selected`, `top`
  and `rows` (how many show at once). A button is labelled "<row>:
  <shown>" ("Bell sound: Glass"), each row of its list "<row> option:
  <name>" ("Bell sound option: Glass").

### Notifications

Status: **Built** (`model/workspace/notify.rs`,
`ui/notify.rs`, the row in `ui/form.rs`). The owner checked macOS's half
on the Mac, ad hoc signed: the prompt, a notification, its click and its
withdrawal.

The OS's own message when an agent needs you, or finishes a turn, or a
program asks for one (`OSC 9`, `OSC 777`), while you can't see it;
clicking it goes to its pane. Sounds play as above ("The bell's
sound and mark"), whether or not one shows; an agent's for the same
agents ("Agents' sounds", above).

- **When**: an agent's own state becomes blocked or failed (needs
  you), or one of its turns ends into done or idle that this person hasn't
  seen (finished): the same changes its sounds play for, read from its
  machine's listing (`TerminalInfo::agent`, every agent the app hears of,
  pane or not), against the last listing the app had: never on a
  machine's first listing (the app launching or first reaching it), nor
  an unreachable terminal coming back as it was; an agent new to a later
  listing (a new terminal, or a new program's record) counts from idle,
  so one whose first report asks notifies. A listing may hold several
  changes (at most ten reach it a second): needing you again with a turn
  ended since is a new ask.
  None while its terminal's tab is **viewed** in this app (selected, the
  window focused and shown). One a terminal at a time: a newer one
  replaces it.
- **For whom**: `notify` in `settings.toml`, the settings tab's
  "Notifications" row (Mine, All, Off; "Which agents alert you.
  Mine: those you started or drive."; once "Mine: agents you
  started or drive. Shown while out of view."): `"mine"` (the
  default) for agents
  your person started (`started_by` is you) and agents in terminals you
  drive, `"all"` for every agent the app hears of, `"off"` for none. A
  change applies at once, and what no longer fits it is withdrawn. It
  chooses whose agents sound too ("Agents' sounds").
  Under `"mine"` a helper's Needs you notifies; its Finished doesn't while
  its parent's terminal runs (listed running, or unreachable: its holder
  runs on), since the parent waits on it, unless you drive the helper. Once
  the parent has ended or been removed (an `--outlive` helper carries on),
  its Finished notifies as any agent's of yours. The parent's state is the
  same listing's, the daemon's fact; a turn that ended while the parent
  ran stays quiet.
- **Words**, the app's: `api/1 needs you` or `api/1 finished` (its
  address), over its line (its message while it needs you, else its
  title, else its terminal's title, else its program's name: the agents
  section's line) and `on <machine>` (its machine's name here, this
  one's too).
- **Withdrawn** when its state moves on (answered, working again, or
  its terminal ended), the turn it was for is **seen** on any of your
  devices (its machine's listing says so), its tab is viewed here, it no
  longer notifies you (under "mine", someone else took the drive of
  another's agent), or its terminal is removed. An unreachable terminal
  keeps it: its machine doesn't know that anything moved on. A needs-you that came with no turn ended
  since the last seen (done, then blocked) has no turn of its own to be
  seen: only its state moving on, or viewing it here, withdraws it. Quitting
  the app withdraws its own.
- **Clicked**: the window comes forward (out of being minimised;
  on Wayland by the activation token the notification server gave, the
  only way a compositor raises a window) and goes to the agent's pane, as
  the Agents view's row does (its tab opened and attached where this
  window has none); one whose agent is no longer listed opens the Agents
  view; one withdrawn as it was clicked still goes. A window opened in the
  background (`YORI_APP_BACKGROUND`, the checks' and the harness's) never
  comes forward. Each running app of yours shows its own, and the
  daemon's seen withdraws each.
- **On macOS**: the system's user-notification framework
  (`objc2-user-notifications`), only for the installed app (an app bundle;
  run any other way, none show, said once in the log). Permission is
  asked the first time one would show, never at launch; refused (or
  turned off in System Settings), none show, said once, and the sounds
  and marks still do. Each by its number (`yori-notification-<n>`), so it
  is replaced and withdrawn; shown as a banner and in the list while the
  app is in front (on another tab); a click comes back through its
  delegate.
- **On Linux**: `notify-send` when it is on `PATH` (none, said once
  in the log, when it isn't): `notify-send --app-name=Yori --print-id
  --action=default=Open [--replace-id=<id>] --activation-token-fd=3 --
  <title> <body>`, waited on in a thread of its own, one a notification
  shown; the body's `&`, `<` and `>` escaped, as servers may read it as
  markup. Withdrawn by SIGINT (notify-send 0.8 closes its notification
  then); a replaced one's waiter ends by SIGTERM, which leaves the
  notification, now its successor, shown. Ubuntu confines
  `/usr/bin/notify-send` (AppArmor) to showing: there it can't ask for an
  action or close one, so its notifications can't be clicked or
  withdrawn (it ends at once, and the next for that terminal still
  replaces it by its id), and the app says so once in the log.
- **A title-read agent's bell**: an agent known only from its title (above,
  the agents section) that rings the bell while not working, in a tab not
  viewed: "<catalog name> in api/1 needs you" (its catalog name and address)
  over its line (its title) and "on <machine>", under the same `notify`
  setting and "mine" rule; withdrawn once its tab is viewed or its title
  shows a spinner again (and if the terminal reports, ends, or no pane here
  shows it any more). Only from terminals this app has a pane for, as the
  bell; this app's alone, never sent to the daemon. Clicking it goes to
  its pane, as the others do. `kind`: `bell_needs_you`.
- **Programs' own**: `OSC 9 ; <text>` and `OSC 777 ; notify ; <title>
  ; <body>` from any program in a terminal this app has a pane for,
  driving or watching (each pane's own screen reads them in the program's
  live output, `yori_vt::Event::Notify`; every app with a pane for the
  terminal hears it, so no protocol addition; history and redraws replay
  them and never notify). Shown under the
  same `notify` setting (under "mine": a terminal your person started or
  you drive) while its tab isn't viewed: its title (else the terminal's
  address) over its text, then "<address> on <machine>" (or "on
  <machine>" when the title is the address), each cleaned and bounded as
  a status report's text (`yori_client::agent_text`: control and format
  characters dropped, a title at most 120 characters, the text 300, cut
  with `…`); at most one a terminal every 2 s, later ones dropped; never in
  place of an agent's own notification shown for that terminal (its
  status's, or its bell's), which keeps its own rules for going; withdrawn
  once its tab is viewed, or the terminal is removed; no sound (only the
  bell sounds). `OSC 9 ; 4` is a progress report, never a notification: well
  formed, libghostty-vt passes it elsewhere; a form it can't read as
  progress (`OSC 9;4`, `OSC 9;4;5`) reaches the notification callback as the
  text `4…` and is dropped in `yori_vt`. Clicking it goes to its pane.
  `kind`: `program`.
- **A harness build** shows none and counts them (`state`'s
  `notifications`), as with sounds; it runs only the stand-in its test
  names (`YORI_TEST_NOTIFY_SEND`, an absolute path, taking `notify-send`'s
  options), never `notify-send` itself.
- `state`: `notifications` (`setting`; `shown`, `withdrawn` and `clicked`
  since the app opened; `last` and `showing[]`, each `id`, `machine`,
  `terminal` (null for a chat's), `session` (a chat's, else null),
  `kind` (`needs_you`, `finished`, `bell_needs_you`, `program`, `chat`:
  "Chat in the app"), `title`, `body` and
  `desktop_id` (the desktop's own id for it, once it gave one);
  `shows_with`: `macos`, `notify-send`, `stand-in`, `harness` or `none`),
  and the input event `{"type": "notification", "action": "click", "id":
  <n>}` (as the OS says the person clicked one).

### Echo and the pane menu

Status: **Built** (`model/workspace/echo.rs`,
`ui/echo.rs`, `ui/panemenu.rs`, the echo mark in `ui/scene.rs`, the
voice's row in `ui/form/sections.rs`, its drop-down list in
`model/workspace/dropdown.rs` and `ui/dropdown.rs`).

The pane menu, the new-tab menu and the drop-down lists share the menus' look
(the Menus board, `ui::menu_look`): a card with a faint edge and
radius 14, 34 px rows lit as a soft pill, each key on a keycap, the
new-tab menu's header in spaced capitals; each of the pane menu's rows
has its icon.

**Echo** (`echo.selection`, ⌘E): the app reads the focused pane's
selection aloud, in the Mac's voice. Not "local echo", which is typing
drawn before a program's echo of it (Prediction, below): the two share
only the word.

- **What is read**: the pane's own selection, a
  terminal's or a viewer's, as copy reads it, at the moment the command
  runs. With none, what the pane's program last copied (OSC 52): a
  program that takes the mouse (an agent on its full screen) selects by
  itself and copies what it selected, so that copy is its selection. It
  stays so until the program copies something else, and is read again
  when Echo is asked for once the voice was stopped or has finished; the app can't tell when the program's
  selection is taken away, so an old copy is still read.
  Only from a pane that drives, and only while "Programs may copy"
  (`clipboard_writes`) is on, since the app takes no copies otherwise;
  at most 256 KiB of it is kept. Never the system clipboard itself, so
  nothing copied elsewhere is ever read.
- **What is spoken**: the selection made into sentences. Rows the
  terminal wrapped come joined, as copy has them; rows a program broke to
  fit the width (a row followed by one that isn't blank) are joined by a
  space; a blank row is a pause. Box-drawing, block and marker
  characters that aren't words (`│`, `─`, `⏺`, `❯`, a spinner's dots, a
  font's private icons) are left out, so a row of nothing else is a
  pause too. Code, paths and numbers are read as the voice reads them. At
  most the first 20,000 characters.
- **One voice**: an echo of something else
  while it speaks stops what it was reading and reads the new text. An
  echo of the very text it is reading, from the same pane, stops it:
  the key reads, and pressed again while it still reads, stops; once
  stopped or finished it reads again. With nothing selected, and
  nothing the pane's program has copied, the key stops the voice if it
  speaks, and otherwise does nothing.
- **What stops it**: Escape, while it speaks, in whichever pane has
  the focus; that Escape reaches no program, and the next one does. Where
  a menu, a dialog or a field is open, Escape closes that and the voice
  goes on. Also the key or "Echo" asked for what it is reading, "Stop
  echo" in the pane menu, and a click on the echo mark.
- **What doesn't**: showing another tab, pane or session, the
  window losing the focus, a new selection, the terminal ending or its
  pane closing. It finishes what it was given. Quitting the app stops it.
- **The echo mark**: while the voice speaks, the tab holding the
  pane it read from shows a small speaker, in the accent colour, in
  place of its icon (the bell mark's dot stays on it); someone asking to
  drive keeps their avatar there instead. A
  click on it stops the voice and doesn't show that tab; hovering says
  "Stop echo". It follows the pane to another tab, and goes when the
  voice stops or finishes. If that pane closes, the voice goes on with no
  mark.
- **The voice**: macOS's speech synthesizer
  (`AVSpeechSynthesizer`). `echo_voice` in `settings.toml` is `"system"`
  (the default: no voice chosen by Yori) or a system voice's identifier
  (`"com.apple.voice.compact.en-GB.Daniel"`); one the Mac no longer has
  reads in the system's voice. The settings tab's row "Echo voice" is a
  drop-down list (the sound rows' kind, "Agents' sounds"): a button
  saying the voice set, which opens a list under it of System and the
  Mac's ordinary voices in the languages the Mac is set to (its
  preferred languages), by name, never the novelty ones; a name two voices share says which
  (`Eddy (en-GB)`, with its quality when that is what differs); a voice
  set in the file and not listed is one more choice. Picking one says
  "Echo reads your selection in this voice." once, in it: an echo like
  any other (Escape stops it), with no tab marked. Speed and volume are
  the system's. Speaking never waits for the voice; the app asks it four
  times a second, only while it reads, whether it has finished.
- **Linux**: no voice. The command does nothing, the menu has no
  "Echo" and the settings tab no "Echo voice".

**The pane menu**: a right click in a terminal's pane or a viewer's
opens it at the pointer (moved to stay inside the window), and gives
that pane the focus. A Control-click on macOS is a right click.

- **A program that asked for the mouse** never gets the right click:
  it is the app's, in every pane, so the menu opens in an
  agent's full screen as it does in a shell. Its other buttons and the
  wheel go to the program as before. The selection stays as it was.
- **Its rows**: on a file, "Open in Yori editor" first; on a link, "Copy link", with a divider under
  it, which puts the link's target on the clipboard, as written (a link
  to another machine's loopback too);
  "Copy", "Paste", "Create snippet"; "Echo" and, only while the voice
  speaks, "Stop echo"; "Split right", "Split down",
  [Fork conversation](app-agents.md#fork-conversation) in a terminal;
  "Keep terminal" ("Don't keep terminal" on a kept one). Each shows its
  key ("Stop echo": Esc) and runs its command on that pane. A row that
  would do nothing is dimmed and can't be picked: "Copy" and "Create
  snippet" with nothing selected, "Echo" with nothing selected and
  nothing the program has copied, "Paste" where typing goes nowhere (a
  viewer, a terminal someone else drives), a split where `pane.split-…`
  would be refused (no room, a viewer, a session that can't be changed),
  "Fork conversation" without a live terminal and its ID, "Keep
  terminal" where the terminal has ended or isn't listed yet.
- **Its look**: the new-tab menu's, 220 px wide: the dialog's fill
  and border, radius 10, rows of 30 px with the selected fill, a hairline
  between its four groups.
- **Closing it**: a pick, Escape, a click anywhere outside it (which does
  nothing else), or the window losing the focus. The arrow keys move over
  the rows that aren't dimmed and Enter picks; an app key closes it and
  runs. While it is open no other key, and no input method's text,
  reaches the pane.
- `state`: `echo` (`available`, `speaking`, `text`, `pane`, null for a
  voice's preview, `echoes`: the echoes asked for since the app opened,
  a harness build speaking none, and `voices`: the identifiers the
  settings tab offers, a harness build's being two of its own),
  `tabs[].echo`, `settings.values.echo_voice`, `dropdown` (null, or the
  open list: `row` `"echo_voice"` for the voice's, its `items` by name,
  `selected`, `top` and `rows`; "Agents' sounds"), and `pane_menu` (null, or
  `pane`, `x`, `y`, `items` with each one's `label`, `key` and `dimmed`,
  and `selected`). The input event `{"type": "echo", "action":
  "finish"}` is the voice finishing, which a harness build's never does
  by itself.

### Microphone pass-through

Built in M10i ([gate](gates/M10i.md)). Streams this device's microphone into
the currently focused eligible remote Linux terminal over the `yori-mic/1`
QUIC datagram channel (Opus CBR 24 kbit/s, 20 ms mono frames, band-limited
resampling).

- **Global follow-active-pane toggle**: a single app-level pill at the tab
  strip's right end directly left of Jump anywhere (visible whenever any
  remote machine advertises `"mic"`, or while active/errored), toggled by
  click, `⌘⇧M` (`Ctrl+Shift+M` on Linux/Windows), or Jump anywhere
  (`mic.toggle`). Turning it ON opens OS capture once and automatically
  routes live audio to whichever eligible remote Linux terminal has focus
  across panes, tabs, and machines, flushing the previous terminal before
  starting the next. Focusing a file viewer, Changes view, Settings, local
  terminal, watching/Viewer pane, or pre-upgrade (`!mic_ready`) terminal
  pauses remote streaming cleanly and resumes when an eligible remote
  terminal regains focus. Switching OS app focus away keeps the mic live.
- **Pane bar indicator (`Piece::Mic`)**: remote Linux terminals draw a
  per-pane mic button showing `live`, `starting`, `reconnecting`,
  `live_elsewhere` (your other device/window, click to take over),
  `other_live` (another shared-session member in their colour),
  `listening_muted` (remote process recording while your mic is off),
  `unavailable` (`!mic_ready`), or `off`. While hot (`live`, `starting`,
  `reconnecting`, `other_live`), `Piece::Mic` is pinned and never drops in
  narrow panes; while `off`, it drops beside `Invite`. Local terminals draw
  no pass-through button.
- **Human-only initiation & lifecycle safety**: only a direct click,
  shortcut, or Jump anywhere command turns the mic ON (automation `do`
  refuses `mic.toggle` outside `harness` builds). Echo is stopped and
  suppressed while live. Machine disconnect, sleep/screen lock, quit,
  pinned-device loss, permission revocation, or a 5 s `reconnecting` grace
  timeout turns the mic completely OFF and never silently resumes.
- **Settings**: `mic_device` in `settings.toml` (`"system"` default or a
  device name) with a dropdown (`DropdownRow::MicDevice`), an opt-in local
  **Test microphone** level meter, and OS permission guidance.
- `state`: `mic` (`visible`, `toggled_on`, `state`, `pause_reason`, `pane`,
  `machine`, `target`, `level`, `device`, `testing_meter`, `switched_count`,
  `alsa_plugin_missing`, `shared_machine_editors`) and `panes[].bar.mic`
  (`state`, `hot`, or `null` on local/unsupported panes).

### Languages

The app's words come from language packs, one TOML file per language
([languages.md](languages.md) has the form). English is the default,
whatever the system's language, and Japanese is built in too. `language`
in `settings.toml` chooses one by its tag (`"ja"`). Settings → General lists
them first, after a globe, and so does the quick start's first card (three
lines of them, with the one chosen; Settings has them all): each by its own name with its tag beside
it, `日本語 (ja)`, those built in before the person's own. One whose words a
file of the person's changes says so (`日本語 (ja) · your file`): its own file,
or an `en.toml` with a text the language lacks. So a file can't pass for a
language Yori wrote: no file changes how languages are listed, and a long
name is cut before its tag and that mark, whole in a tooltip. A file in `languages/` in the config
folder, named after its language's tag (`ja.toml`, `pt-BR.toml`), changes a
language's texts or adds a language, and applies again as it is edited, in
every window, with no restart.

- Each text comes from the first that has it: the person's file for the
  language, the pack built in, the person's `en.toml`, the English built in.
- A text that can't be used is reported with its line and the next in that
  order shows: one Yori doesn't have, one whose values differ from the
  English, one with characters that draw nothing, or how languages are
  listed. A file that stops being
  TOML keeps what it said until it reads again. At most 20 problems are said
  of a file, then "and N more".
- A language no pack has is a problem on its line in `settings.toml`, and
  the app is in English until a file for it appears.
- At most 64 files are read, 1 MiB each.

**"Edit language file"** (`language.edit`; the Edit button under the language
in Settings) opens the file of the language `settings.toml` names. With none,
or an empty one, it is made first: every text as Yori has it, its English
beside it, all in comments, so it changes nothing until a line is taken out
of them. A file with anything in it is never written to. It opens in the
`editor` set, else the catalog's first if that is installed, else in what the
system opens text files with (`open -t` on macOS, Notepad on Windows,
`xdg-open` elsewhere). If the `editor` set isn't here, or what opens the file
can't start or gives up within 10 seconds, the footer says so and where the
file is. A harness build counts what the system would have opened, as it does
links, and runs only their stand-in. The daemon is needed only to have looked once, since
the app started, at which editors are installed; until it has, the footer
says that isn't known yet, and where the file is.

Everything the app itself says is in packs; what a daemon or git says is in
English in every language. The automation socket's errors and the log are
always in English.

A line breaks where Unicode's rules (UAX #14) let it, in one place for the
whole app (`ui/text/wrap.rs`): in Japanese between letters, but never before a
closing mark; a word wider than its line goes over several.

**A language written with characters that Chinese, Japanese and Korean share**
names its region (`font_region`), and those characters are drawn from a font
made for that region, in terminals too. On Linux, Japanese needs one to be
used: with none installed the app stays in the language it is in and asks
whether to download Noto Sans JP (9.6 MB) from its publisher, at a
fixed version. A no puts the
setting back. The font is used only if its SHA-256 is the one built into the
app, is kept in `YORI_APP_HOME/fonts/`, and the app then changes to Japanese
with no restart. `state` has `language.chosen`, `language.in_use` and
`language.font` (`looking`, `asking`, `downloading` or null).

### Layouts

A layout of the person's own is `layouts/<name>/layout.json` in the config
folder ([layout-format.md](designs/layout-format.md) has every field; Yori's
own is `crates/app/layouts/yori/layout.json`). This one has the terminals over
the tabs, and the lists on the right:

```json
{
  "format": 1,
  "root": {
    "type": "row",
    "children": [
      { "type": "column", "children": [{ "type": "panes" }, { "type": "tabs" }] },
      {
        "type": "column", "id": "right", "size": 260, "drag-edge": "left",
        "children": [
          { "type": "machines", "padding": { "top": 8 } }, { "type": "agents" }, { "type": "account" }
        ]
      }
    ]
  }
}
```

- **Pick a layout** in Settings → Layouts or Appearance, or choose **Switch layout** in Jump anywhere.
  The searchable list marks the current layout and keeps every match. All three lists offer
  Yori, Focus, Agents, Scene, Zen Cockpit, Command Deck and Glass, followed by your
  layouts by folder name. Each window remembers its pick, sizes and folds across
  launches. Editing a size in the file overrides a drag.
- **[Edit in window](designs/layout-editor.md)** starts editing in Settings → Layouts.
  Use **Duplicate to edit** for a built-in layout. Browsing a layout without
  `panes` leaves a floating picker. Choose a layout with panes to return to Settings.
  Select blocks directly, through **All blocks** or in the miniature. Click a parent
  in the inspector heading to select it. The inspector moves aside until you drag it.
  Drag a block in the live window or the list to move it. Drag a double arrow to
  resize adjacent open blocks or click **+** to add a neighbor.
  **Pieces** marks where a drop will go. Edits save immediately. **Undo** restores
  the previous file. **Save to layout** includes window changes. **Back to Settings**
  exits. With no panes, **Done** closes Settings. Escape cancels a drag or menu first.
- **Saved, it applies at once.** A file with a mistake changes nothing: a card
  says what is wrong and where, and copies it for an agent.
- **"Save as layout…"** in Jump anywhere makes what the window shows, sizes
  dragged and all, a layout of your own under the name you type, and shows it.
  **"Duplicate layout…"** copies its file as it is, to edit. Both work from Yori's
  own layout. Replacing an existing file asks for confirmation. The read-only
  names `yori`, `focus`, `agents`, `scene`, `zen-cockpit`, `command-deck` and
  `glass` are reserved regardless of case.
- **Ctrl+Alt+Shift+Escape** shows Yori's own layout again, whatever is open or
  has the keyboard. Jump anywhere and the card have "Reset layout" too.
- **A terminal is typed into only while some of it can be seen.** One that a
  layout leaves no size, puts past the window's edge or covers with a float has
  no keyboard and keeps its size. A question about it is asked in the middle of
  the window.
- **Something the layout has no block for** starts nothing, and the card names
  the block.

### Jump anywhere, settings and themes in part 1

Status: **Built** (`crates/app/src/model/jump.rs`,
`model/settings.rs`, `model/theme.rs`, `config.rs`, `ui/jump.rs`,
`ui/form.rs`). Jump anywhere is drawn to the Jump anywhere
board: the search field on a dark box with esc's keycap, the results
under four labels, "Sessions and tabs", "Snippets", "Quick actions", then "Commands"
(`model::jump_order`: each group keeps the order it had, the best match
or the last used first), each with its kind's chip and a command's key
on a keycap, the selected one lime as the sidebar's current row.

- **Jump anywhere** (⌘K; its box at the tab strip's right
  end, Tab strip above): a card over the window with a search
  field and up to nine rows at once: this machine's sessions (and a
  session's terminals when it has several, as the sidebar lists them),
  the open tabs, the person's snippets ("Snippets"), user-defined quick actions
  ("Quick actions"), every command that
  runs alone with its key, the
  themes ("Theme: Yori Light", "Theme: follow the system"), each pin of
  every machine this home owns ("ci · build", "pin · ~/code/ci", with a
  pushpin: picked, its files show, the full sidebar unfolds its machine
  and group, and its row stays at the top of the rows until they are
  scrolled; a pick that can't open it changes nothing and says why),
  each other machine's SSH address card ("SSH address for build…", saying the
  address it has; `machine.set-ssh`), and forwards (M8f): "Forward a
  port of build…" for each other machine this home owns (`forward.open
  build`: its card's port field) and "Stop forwarding build:3000" for
  each forward this device's daemon holds (`forward.stop build 3000`),
  as commands. Typing
  filters by subsequence, spaces and case aside, with a score of our
  own: the start of the name, then the starts of its words and runs of
  letters, then what was picked most recently (this run only), then the
  list's own order; the letters that matched are drawn brighter. In a
  language other than English, a command is also found by its English
  title and by its id (`pane.split-right`), whatever is drawn. With
  nothing typed, what was used last comes first. Wheel or trackpad scrolling clears a
  selection that leaves view. ↑ and ↓ wrap and reveal the selection. Enter or a click
  picks. Escape, ⌘K again or a click outside closes.
  Keys never reach a program while it's open, nor does the pointer
  (motion, buttons or the wheel: the same under the end-terminal
  question; a button held over a program that has the mouse when one
  opens is released to it at once, where the pointer was, so it isn't
  left dragging); an input method composes
  into the field; ⌘V pastes the clipboard's first line; any other bound
  app key closes it and runs. A tab is shown; a session goes to its tab
  or opens; a terminal goes to its pane or opens its session; a command
  runs as its key would; a theme is written to `settings.toml`. A pick
  that can't run (Show tab 9 with two tabs) keeps the card open and says
  why in its footer, changing nothing. Bounded:
  at most 10,000 sessions and terminals searched, each name by its first
  200 characters, a query of at most 200 characters, 50 results kept, of
  which each label has room for 10 of its own, so many matching
  sessions never hide a snippet or a command;
  each name scored once a keystroke, by one walk of its first 200
  characters, or at most three where it matches. While it's open, what's listed
  stays where it is when the session list changes, and what's new comes
  after it, so nothing moves under the pointer.
- **The settings tab** (⌘, or the sidebar's gear): a tab of its
  own after the one shown (a gear in the strip). "Settings" and where the
  file is at its top; its sections at the left, the chosen one the
  accent's pill: General, Appearance, Terminal, Agents & sounds,
  Machines, Snippets, Quick actions and Extensions (as regrouped), each with its glyph before its
  name in an 18 px column, 10 px before the name (the `Settings` and
  `SettingsNarrow` boards; Icons, below): `◎`, `◐`, `›_`, `♪` and `▭`,
  in `label` (`text_on_accent` on the chosen one's pill), as the narrow
  menu's rows draw them and its button (in `muted`). In a pane narrower than 656 px
  (32 px padding, the 200 px list, 32 px, a 360 px card, 32 px:
  `model::settings_width`; the `SettingsNarrow` board) the list is a button
  at the top instead, 44 px, naming the section with a chevron; the pane's
  padding is 20 px at the top and 16 px at the sides, 16 px between the
  header, the button and the section, which is the pane's width, its name
  not drawn under the button (what it holds is, but for Machines). A click
  on the button opens its menu under it, a 44 px row for each section,
  the one shown in the accent with a tick; a click on a row picks it, a
  click anywhere else only closes it. The button then has the keys, its
  2 px accent ring 2 px outside it: ↑, ↓, Enter or Space open the menu
  on the section shown; open, ↑ and ↓ move (held at the ends, the row
  lifted and ringed in the text colour), Home and End go to the first
  and last, Enter or Space pick, Escape closes it (the button keeping
  the keys), Tab closes it and lets them go, an app chord closes it and
  runs, and nothing else reaches past it. A click anywhere but the
  button lets the keys go; a window widened past it closes the menu.
  `state`'s `settings.menu` says `narrow`, the button's `focused`
  (it has the keys) and `expanded`, and each of `options` (`section`,
  `name`, `selected`: shown, `active`: the keys' row); the button is
  labelled "Settings section: General", each row "Settings: General".
  It opens on General, and the
  choice is kept for this run; "Settings: Machines" in Jump anywhere
  (`settings.machines`) opens it on Machines (below). Each of the others
  is a card of rows, a setting's name and what it does at the left and
  its control at the right (pills on a track, a switch, round − and +,
  a field, a drop-down): General has the language and its file ("Languages", above), Yori's version and Update all, Keep
  terminals and Programs may copy. Appearance has Theme (Dark, Light, System, then your themes),
  Layout for this window, the interface font and its size.
  Terminal has the terminal font (click, type, Enter applies), its
  size, cursor style, cursor blink, Option as Alt (the Mac's) and local
  echo; Agents & sounds the favourite agent, notifications, Sounds (one
  switch: `sounds`), Bell sound, Needs you sound and Finished sound
  (drop-down lists), how agents' sounds repeat and the Echo voice. A
  row's words are drawn whole at any width: wrapped into the room its
  control leaves beside them, or, where that is under 180 px, over the
  card's width with the control under them at the left, 10 px below
  (one line of words keeps a row 62 px); `state`'s `settings.rows` has
  each row's `label` and `help` and, as `drawn`, its label and lines. A
  section scrolls under the top, as
  Machines does: the wheel or
  trackpad over it, and, while the tab is shown, ↑ and ↓, Page Up and Page
  Down (and Space), Home and End, as in a viewer; held within what there
  is, and only what is in view can be clicked (`state`'s
  `settings.scroll`). The tab can't be split or saved and closes like a pane (⌘W).
  Layout belongs to the window. For changes written to `settings.toml` by the config thread, the top
  right says "Saving…", then "Saved" only once it was written (Machines
  says each change's outcome on its card), or "couldn't save: …" and why (the file isn't TOML, or couldn't be written); the
  form shows the settings that apply, which change once the file has.
  The files' problems are listed under where the file is, and in the sidebar's
  footer; a change that couldn't be saved says so in the footer too.
  A theme picked in Jump anywhere keeps the card open until it's
  saved (that write, by its id, not another change's): then it
  closes, or says why not.
- **The Machines section** (no board, its look
  approved by the owner from shots;
  `model/workspace/machine_settings.rs`, `ui/machines.rs`): nothing of it
  is in `settings.toml`; each change goes to this machine's daemon at
  once, which decides (the trust store), and the section follows its list
  of machines (`Client::machine_list`), so a change made
  elsewhere shows at once. First **this machine**, read-only: its name,
  "local", its fingerprint in four groups with **Copy**, and "Other
  machines call it this. Set `name` in `config.toml` to change it." Then
  "Machines this home dials" and **one card per machine**, in the
  sidebar's order (those under Machines, then those under Shared with
  you), the starred one marked with the star: in two columns 12 px apart
  where the section's column holds two 360 px cards side by side (732 px:
  `model::settings_width::machine_card_columns`; the `RelayToggle`
  board), each card as tall as the tallest in its row, else in one.
  Before the cards, this
  machine's own relay: "This machine is reached through
  relay.example.org (network.relay in its config.toml). Each machine
  below says whether this home reaches it from anywhere.", or "This
  machine uses no relay …" (`HomeRelay`, told to this machine's own
  client). Each card, top to bottom: the state dot, the **name** (a
  field) and the state in the sidebar's words, and while it answers its
  **path line** under the name (the path's mark and "direct · LAN · 2
  ms", "direct · 203.0.113.24 · 38 ms", "through relay.example.org · 142
  ms") ("offline · seen 2 days ago" from the time this
  home's daemon keeps, as the row says it, or just "offline", "doesn't trust
  this machine", "not checked"); "Only this machine calls it that; it's
  reached by its key."; **Fingerprint** (Copy: the whole fingerprint, in
  four groups; "Copied" beside it until something else is done on a card); **Addresses**, each on a line, in the
  order dialed; **Gives this home** ("owner of that machine", or "Editor
  in pairing · Viewer in api"); **SSH address**, a field, its port shown
  ("port 2222", not edited here: `yori machines ssh --port` or a `Host`
  in the ssh config) and **Clear**; **Reach from anywhere** (the
  `RelayToggle` board): a switch at the right and the words under it, as the
  home lists the machine's relay (`Machine::relay`). On an owner's answering
  machine the switch turns its relay through that machine's client
  (`Client::set_relay`: the home decides first, then the machine); "Asking
  studio-mini…", then "✓ studio-mini is dialed through its relay
  as well from now on" or "… only at its addresses from
  now on", or the refusal in its words in the needs-you colour (off is
  refused while this device reaches it through its relay). A machine with no
  relay has its switch dimmed and says why (`model::no_relay`: "lab-pi uses
  no relay (network.relay is "off" there)", "lab-pi has no relay yet: Yori's
  hosted relay has no name yet …"). A machine only
  its relay reaches (`relay_only`) shows on, ringed in amber, and a click
  opens the warning "Only its relay reaches travel-air" (why it stays on;
  "Keep it on", its close button, Escape or a click outside close it). One
  told of no relay, or not answering, has its switch dimmed; a machine this
  home is only a member of has none ("Only an owner of kai-box turns it on
  or off."); **Forwards**, on a machine this home owns (below); and the
  foot. Labels go above their
  values in a card narrower than 440 px inside. Only the cards in view are
  drawn; the wheel scrolls the section under the headings, held within
  what there is, and a card whose question opens is brought into view.
  - **Renaming**: clicking the name field gives it the keyboard
    (nothing else does: keys never reach a program, a paste and an input
    method's text go into it, the app's own chords still run and put it
    back); Enter applies, Escape or a click anywhere else puts the name
    back, so nothing is renamed by accident. Trimmed, it is sent by the
    machine's fingerprint, never its old name (`Client::name_machine`,
    `MachineName`), so a rename made elsewhere meanwhile can't send it to
    another machine; the same name sends nothing. The field holds at most
    256 characters. The daemon's rules decide: it keeps the name cleaned
    (`/` and `:` made `-`, control and other unsafe characters, such as
    bidi overrides, dropped, cut at 64 characters) and refuses one that
    is blank, reads as a key, or is another machine's name. Its refusal
    is said under the field in its words ("another machine is already
    called \"studio\""), in the needs-you colour, the person's text kept
    to fix; "Renaming…" while it's asked, then "Renamed". The name shown
    is always the one the daemon keeps, never the text as typed: its list
    of machines, which follows, sets it in the sidebar, tab labels, panes'
    notes, Jump anywhere and the card at once, as `yori machines` says it
    (a list heard while the rename is being asked is never taken for one
    made elsewhere). Renamed
    elsewhere while being typed: the person's text stays and the
    card says "renamed to dev elsewhere"; Enter still applies theirs,
    Escape takes the new name. This machine's own name isn't changed
    here.
  - **The SSH address**: the field works as the SSH address card's:
    the same check (`SshAddress::problem`, refused under the field before
    anything is sent), `Client::set_ssh`, `~/.ssh/config`'s `Host` names
    as suggestions under it while it has the keyboard ("From your ssh
    config:"), the port kept while the address is the one it had ("Port
    2222 is kept with this address.") and dropped with a new one ("Port
    2222 goes with a new address."). Enter applies ("Saving…", then
    "Saved"), Escape or a click elsewhere puts it back, the daemon's
    refusal is said under it; **Clear** takes the address away
    (`set_ssh(None)`, "Cleared"). Only an answer to an address sent from
    the card (Enter or Clear) is said on it; the Jump anywhere card stays
    as it is, its answers its own.
  - **Forwards** (built, M8f; `ui::machines::forwards`): a section of
    its own before the foot, on a machine this home is an Owner of. Each
    forward this device's daemon holds of the machine's ports, as it
    tells them (`Client::forward_list`, now and at each change; none
    while this device's daemon doesn't answer, as its forwards end with
    it, and the next daemon's own once one does; the app keeps none of its own,
    so a forward opened by `yori`, another window or before Reopen Yori is
    there too): `3000 → localhost:3001 · listening` (or "nothing listens
    there"), then **Open** (the browser at `http://localhost:3001`) and
    **Stop** (`Client::stop_forward`; the daemon ends the forward's
    connections with it). None: "No port of build is forwarded here."
    **Forward a port…** at the section's right gives a field the
    keyboard, a port by number, as the name field works: Enter asks this
    device's daemon (`Client::forward`), "Forwarding…" while it does; a
    number that isn't a port (1 to 65535) is refused under it before
    anything is asked, the text kept to fix. The section says what the
    daemon answered: "Forwarded 3000 to localhost:3001", or its words
    when it listens at another port, and the field gives the keyboard
    back; or its refusal in the needs-you colour ("nothing listens on
    build:3000"), the field keeping the keyboard and the port, to fix or
    send again, as the name field does. No page opens from it: Open does
    that. "Stopped forwarding 3000" after Stop. The buttons are `Forward a
    port of build…`, `Open build:3000` and `Stop forwarding build:3000`.
  - **Removing or leaving**: a machine this home owns, or one that
    refuses this home: **Remove…**. A machine that only shares sessions
    with this home: **Leave…**, and beside it, while it isn't connected,
    **Remove anyway…**. Each asks first on the card itself (its foot turns
    into the question, the needs-you colour; **Cancel**, or Escape,
    cancels, and closing the tab closes it; Enter does nothing there): "Remove build? This home stops
    reaching it; its 2 open panes here close. Its sessions keep running
    there. This home's chats of its sessions are deleted at once. To use
    it again, pair or connect it again." (the panes'
    sentence left out with none open; "its open pane here closes" for
    one), confirmed by **Remove**; "Leave pairing and api on kai-box? You
    stop watching; joining again needs a new invite. This home stops
    reaching kai-box. This home's chats of its sessions are deleted at
    once.", by **Leave**: every session it shares is left for
    good (`LeaveForGood`), then it is forgotten;
    "Stop reaching kai-box? Your access there stays until you leave from
    a connected machine or its owner removes you. This home's chats of
    its sessions are deleted at once.", by **Remove** (only
    `MachineRemove`). Leaving a machine that isn't connected is refused
    at once, saying why ("couldn't leave: kai-box isn't connected now, and
    leaving gives up your access there, which it has to do"). Confirmed,
    its panes close here, as the sidebar's "Remove…" closes them
    ("Removing…" meanwhile, the foot's buttons gone); the rest is the same
    letting go. A question the card no longer offers when it's answered
    (the machine reconnected or refused this home meanwhile) is closed,
    nothing done, saying so. A refusal is
    said on the card's foot. A card whose machine is removed, here or
    elsewhere, goes, its question and its field with it.
  - **Versions and updating**: every card, this
    machine's too, has a **Yori** row: the build its daemon says
    (`Client::build`, as each connection's welcome says it: a hand-over,
    a restart or an update reconnects, and the new welcome says the new
    build; a 0.1.1 daemon's welcome says none, and its client fills it from
    that daemon's status, asked once, on an Owner's connection), shown by
    the version crate's one rule: "0.2.0 (a1b2c3d)" for a released build,
    "0.2.0 (a1b2c3d, local build)" for a local one, the release alone for
    a daemon that doesn't say how it was made (0.1.2 and earlier), or "not
    known yet" (a member's card of a 0.1.1 machine). A machine not
    reached now keeps the build it last said; reached on a connection
    that says none, it is not known. This machine's reach is always
    local, so its card goes by what its client is told: while its daemon
    restarts or is stopped, it keeps what it last said.
    Under it, how it compares with **this app's** version, by
    release alone: "Behind this app's 0.2.1 (…)." (needs-you colour) for
    an older release, "Not this app's 0.2.1 (…)." (accent) for a newer
    one, nothing for the same. The app and `yori` are built from two
    repositories, so their commits never match and say nothing of each
    other: the card shows the daemon's commit and whether it is a local
    build, and never compares them with the app's.
    Under the comparison, the **files its daemon didn't read** at its
    start, one line each, in `yori holders`' words (`Client::files_not_read`:
    said on each connection; while a daemon runs only the chat relay's
    entries change, and a 0.1.3 daemon tells them as they do): "sessions file left as it is: a later release
    wrote it (file major 2)", "… left as it is: it needs features the
    running daemon lacks: groups", "… was damaged and set aside: its copy
    is at <path>", "… was damaged and couldn't be set aside: left as it
    is". Nothing while its client hasn't been told (a member's, or of a
    0.1.1 daemon, which can't say them), and nothing when there are none.
    A machine not reached now keeps the lines it last said, dimmed, under
    "As last seen 3 min ago:", its time worded as the card's meta line
    words it ("As last seen:" while that line gives none); reached again,
    it shows nothing until its daemon says them. This machine's lines
    stay so while its daemon restarts or is stopped, timed from when its
    connection was lost.
    Its buttons (beside the version on a wide card with nothing under it,
    else on a row under it): **Update to match this app** (a machine
    whose version isn't the app's; this machine only when the app is a
    release: `yori update <its version>`) and **Update to a version…**, which
    turns into a field ("the latest release" when empty; a version like `0.2.0`,
    a leading `v` allowed; anything else refused under it; Enter updates,
    Escape puts it back). Another machine must be this home's own ("… only
    shares sessions with this home: its owner updates it"). **An update
    asks the machine's own daemon** (`Update`,
    Owner of the machine) whenever it can be asked: it is reached;
    this machine's always. Its daemon starts `yori update [<version>]` itself,
    detached, which restarts it in place; the app asks how it went
    (`LastUpdate`, every 2 s, riding out the restart) until it has ended.
    No tab, no SSH: the card says "Updating to 0.2.0…", then "Updated to
    0.2.0 (a1b2c3d)" or the daemon's reason ("isn't signed by Yori's
    release key"). Its version is the one its daemon's new welcome says,
    never the update's report. Matching this app asks
    for the app's release. Only what a daemon can't do goes over SSH, as a
    run of its own in a new session on this machine, its tab behind the
    settings tab: matching this app when the app is a local build (`yori
    connect <ssh> [--port <p>] --yes`, which sends the static build `just
    server-builds` made of it), and any update of another machine not
    reached now (`yori connect` again, or `ssh [-p <p>] -- <ssh>
    .local/bin/yori update [<version>]`); then the card says "Updated"
    (its tab closes) or why not, its tab kept. Neither possible, the card
    says why ("… isn't reached now, and has no SSH address to update it
    over"). One update at a time per machine.
    Updating this machine updates `yori` (its daemon restarts in place)
    and, where `Yori.app` is installed, the app: reopen it to run the new
    one.
    The **sidebar**'s machine row has **Update** (accent) while it runs
    another version than this app and can be updated so (as "Update to
    match this app"), "Updating…" while it is. **Settings → General** starts
    with **Yori**: "This app is 0.2.0 (a1b2c3d). Update all updates this
    machine, then every server." (or, when this machine's daemon runs
    another version, "… Reopen Yori to match.") and **Update all**: this
    machine's `yori update` to the latest release (asked of its daemon, as
    above), then, once that ended well, every machine this home owns that
    can be updated and is reached now (an offline one is left out, though
    it has an SSH address: its card can still try it) to the release this
    machine runs now (not this app's, which is the old build until
    reopened); it says "Updating this machine, then 2 servers", then how it
    went, and "Reopen Yori to use the new app"; once every server has been
    tried it says how many machines weren't updated, with why for each
    ("This machine updated; 1 not updated: build isn't reached now, …").
    This machine's update failing leaves
    the servers as they are, saying so. A machine that can't be updated
    from here, or whose update fails, never stops the others. The run
    is one record, which the sidebar's update pill reads and starts too
    (above); another can't start until every machine of the last has
    been tried. `machine.update <machine>
    [<version>]`, `machine.match <machine>` and `machine.update-all` do
    the same from a command; `settings.machines.app` says the app's
    `version`, `shown`, `updating` and `said`; `state`'s `settings.machines` has each
    card's (and `this`'s) `version`: `runs`, `shown`, `compared`
    (`same`, `behind`, `different`, `unknown`), `offers` (`match`,
    `version`), `why_not`, `updating` and `said`.
  - **Security**: nothing new. The three requests are an Owner of
    the machine's only, decided by the daemon from the transport, and go
    only to this machine's own daemon (its local socket). A name is a
    label: the field never changes which key is dialed. Names and
    addresses are drawn as text, control characters never reaching the
    screen (typed ones are left out).
- **`settings.toml`**: read and watched by the config
  thread (`config.rs`), each file at most 1 MiB, at most 64 themes,
  each name one line of at most 64 characters. Only a regular file is
  read: a FIFO, a device or a folder in its place is never waited on,
  is reported, and changes nothing (the form won't write over it). The
  thread sleeps in the OS's file notifications (inotify on Linux, kqueue
  on macOS; no timer) and reads the folder again once changes have
  settled (40 ms), and when the window gains focus (a backstop for a
  link to a file elsewhere). A setting the file leaves out is the
  default; a bad value is reported with its line and keeps the value
  that applied before; a file that isn't TOML at all (a half-written
  save) changes nothing, is reported with its line, and is never written
  over by the form. A change from the form edits the person's own text,
  read afresh: only that setting's line changes (comments, other lines,
  settings this version doesn't know, all kept; the line keeps its
  indent and its own comment, and the file its CRLF line endings), a value equal to the
  default takes the line out, so a changed default reaches everyone, and
  the new text goes to a file beside it, flushed, then renamed over it
  (through a link, over the file it points at, its permissions kept).
  What the file says applies at once, everywhere: the window, every
  pane's defaults and cursor, the fonts (a new terminal font found and
  read on a thread of its own; one that isn't installed draws
  JetBrains Mono and says so), and Option as Alt, told to the window in
  the same step the key encoder starts using it, so the two never
  disagree. `keys.toml` is watched and applied the same way.
- **Themes**: Yori Dark and Yori Light ship, one look in
  two: dark or light cards set in from the window's edge on a desk of
  their own colour, 10 px apart, the current row, the shown tab and the
  chosen settings section the lime accent's pill. A theme's `[chrome]`
  table sets the desk, the inset and the cards' corners, and
  `[chrome.sidebar]` and `[chrome.strip]` the sidebar's and the tab
  strip's own UI colours; a theme without `[chrome]` draws them flush. A file in `themes/` is a theme of the
  person's, over Yori Dark, called by its `name` (else its file name),
  chosen by its file name (`theme = "mine"`), and applied again as it
  changes; Yori's own names (`dark`, `light`, `system`) can't be used.
  `theme = "system"` follows the OS's appearance where it says (macOS);
  winit can't say on Linux, so there it is Yori Dark. A theme has four
  colours for dialogs besides the Workspace's (`dialog`,
  `dialog_border`, `field`, `divider`). Switching sets every pane's
  default colours, cursor colour and palette (`set_default_colors`);
  colours a program set itself (OSC 4, 10, 11, 12) stay, and the frame's
  own comparison of colours (above) draws the change at once. A theme is
  dark or light by its terminals' background: a program that turned on
  mode 2031 is sent the report (`CSI ? 997 ; 1 n` dark, `; 2 n` light)
  when that changes, while its pane drives.
- **Programs' queries**: while a pane drives, its own
  libghostty-vt answers what the program asks, sent as the pane's input
  after the output that asked; a watching pane's answers are dropped,
  and the daemon's screens answer nothing (a daemon test proves it),
  except the status query (`ESC ] 7501 ; ? ST`), which only the daemon
  answers and the panes never do.
  Display facts wait for later (Q-DISP-1).
  Answered:
  - status: operating status (`CSI 5 n`), the cursor's place (`CSI 6 n`,
    `CSI ? 6 n`), and whether the window may be seen;
  - device attributes: primary (`CSI c`: a VT220 with ANSI colour,
    `CSI ? 62 ; 22 c`), secondary (`CSI > c`) and tertiary (`CSI = c`);
  - the terminal's name and version (`CSI > q`): `yori <version>`;
  - modes (DECRQM, `CSI ? n $ p` and `CSI n $ p`), settings (DECRQSS:
    the cursor's style, SGR, margins), and the progressive keyboard
    protocol's flags (`CSI ? u`);
  - colours: palette entries (OSC 4), text, background and cursor (OSC
    10, 11, 12) and the same through OSC 21: the theme's, or what the
    program set;
  - sizes: the text area and a cell in pixels (`CSI 14 t`, `CSI 16 t`),
    in cells (`CSI 18 t`, `CSI 19 t`), and in-band size reports when a
    program turns on mode 2048 (again on each resize);
  - the colour scheme (`CSI ? 996 n`), and mode 2031's report when it
    changes.

  Never answered, as Yori doesn't do them: clipboard reads (OSC 52 is
  ignored; OSC 5522's is refused), the window title (`CSI 21 t`), the
  screen's checksum (DECRQCRA), XTGETTCAP (libghostty-vt's list is its
  own terminal's), the APC protocols (Kitty graphics, and the glyph
  protocol, which is turned off), drag and drop (OSC 72), and ENQ.
  Bounded: each pane's answers come out of a budget of 32 KiB at
  once and 16 KiB a second after; answers past it are dropped whole and
  counted (`replies_dropped` in `state`), so a program that floods
  queries without reading its input gets no more than that. Answers due
  while a paste is being sent into the pane, mode 2048's size reports
  among them, wait until it has ended (its closing bracket first).

### Snippets

Status: **Built** (`crates/app/src/model/snippets.rs`,
`model/workspace/snippets.rs`, `config/snippets.rs`, `ui/snippets.rs`;
designs: [snippets](designs/snippets.md),
[where they run](designs/snippet-targets.md)).

A **snippet** is a command kept under a name and run by picking that name in
Jump anywhere. They are this device's own, in `snippets.toml` in the config
folder:

```toml
[[snippet]]
id = "4f2c91d077aba91e"   # the app's; leave it out of one you write
name = "Start the web server"
command = "npm run dev"
machine = "build"         # optional: the machine it runs on
target = "shell"          # optional: "shell", or an agent's id
new_tab = true            # optional: never in the pane in front
```

**They are plain text.** Anyone who can read this user's files can read them,
and so can a program this user runs. Don't keep a password or a key in one.
The app makes the file readable by this user only (0600), and leaves the
permissions of one already there.

- **Running one.** Pick it in Jump anywhere, under "Snippets": its row has
  the start of its command, and the one selected shows up to three lines of
  it under the results. Enter, or a click, hands the whole command and one
  Enter to the focused terminal, on whichever machine it is, and the card
  closes; one that says where it runs goes there ("Where one runs", below).
  It goes as a paste does, so a program that asks for bracketed paste
  takes it as one. With nobody driving, it takes the terminal, as a first key
  does (D26).
- **What is already typed on the line stays, and the command joins onto
  it**: the app can't tell what is there. With `rm ` typed, a snippet `ls`
  runs `rm ls`.
- **It goes to whatever runs in the pane**, a shell or not, unless it says
  what it is for. Where that is known and isn't a shell, the footer names it:
  "run in Vim".
- **Refused, with nothing sent**, the card staying open and its footer saying
  why: someone else drives, or this person only watches; there is no
  terminal, or it has ended; its machine isn't answering (it never runs
  later, once the machine is back); a paste is still being sent; or it has
  several lines, or a tab, and the program hasn't asked for bracketed paste,
  so its lines would run one by one. Once it is handed over, a later refusal
  by the daemon shows on the pane, as for typed keys; and one handed over in
  the moment before the app knows its machine stopped answering waits as
  typed keys do, and runs if that connection comes back.
- **A held Enter runs nothing**: only a new press does. When the snippet
  selected changes in the file while the card is open, where it runs
  included, nothing is selected until the person moves or types.
- **Making one.** Select the command in a terminal or a viewer and pick
  "Create snippet" in the pane menu: Settings opens on Snippets with the
  command filled in and Name waiting; saved, the keyboard goes back to that
  pane. Or "New snippet" in Settings → Snippets, where a row opens the one it
  shows and its bin asks to delete it.
- **The form.** Name is one line; Enter goes on to Command. Tab goes from
  Name to Machine, Target, "Always open a new tab" while it is shown, and
  Command, and Shift+Tab back. In Command, Enter is a new line and Tab a tab.
  Enter, Space or ↓ opens the list of Machine or Target, whose keys are every
  drop-down list's, and Enter or Space turns the switch. Nothing typed or
  composed under an open list reaches a field, and ⌘Enter still saves.
  ⌘Enter (Ctrl+Enter off the Mac) or "Save" saves, Escape or "Cancel" leaves.
  Selecting, copying, pasting and undo are the file editor's, and an input
  method composes in either field. Beside the rows where the section is at
  least 732 px wide, else over them. With no form open, ↑ and ↓ move over
  "New snippet" and the rows, Enter opens one and Delete asks to delete it.
- **A draft is never dropped unasked**: another snippet, another section,
  closing Settings or its window and quitting (including ⌘Q on the Mac) ask
  "Discard …?" first, in the window that shows Settings.
- **By hand.** An edit of the file shows at once, in Settings and in an open
  Jump anywhere. A bad entry is reported with its line and costs only itself;
  a file that can't be read keeps the snippets there were. An edit in the app
  changes only that entry's own text: comments, other fields and line ends
  stay. A save is refused, the draft kept, where the entry changed in the
  file since the form opened, or the file can't be read.
- **Bounds**: a name of 200 characters, one of a kind letter case aside; a
  command of 65,523 bytes, so that it goes as one input; a file of 1 MiB.

#### Where one runs

A snippet that says nothing of it runs in the focused pane, whatever is there,
and never opens a tab. The form has three controls for the rest, and the file a
key for each:

- **Machine** (`machine`): "Current machine", the focused terminal's (with
  none focused, the machine starred), or one this home owns. The form writes
  the machine's fingerprint, so a rename changes nothing; by hand its name
  does too. A snippet for a machine never runs on another.
- **Target** (`target`): "Focused pane"; "Shell" (`"shell"`); or an agent of
  the catalog, by its id. With a machine picked that has been looked at, the
  list has the agents installed there. A pane in front, on the right machine,
  whose program is that shell or agent takes the command as above; otherwise
  a new tab opens for it.
- **Always open a new tab** (`new_tab`), for a shell or an agent: one opens
  even with a matching pane in front.

What Enter would do is said in Jump anywhere's footer before it is pressed:
"run in new shell on build", "start Claude Code on build"; the row says what
isn't the default ("build", "Shell · build"). Both come from the plan that
Enter then carries out (`Workspace::snippet_plan`), so they can't disagree.

- **The new tab** opens after the focused one, in its session and folder,
  where the focused pane is on that machine and its session may be changed;
  else in a new session there, in the home folder.
- **A new shell** is the machine's own, a login and interactive one, so its
  startup files, aliases and `PATH` apply. The shell stays, to go on in, once
  the command ends or Ctrl+C stops it (Ctrl+C stops the whole snippet, as at
  a prompt). The command isn't in its history, and one that runs `exit` ends
  the tab.
- **A new agent** gets the command as its first prompt, one argument on its
  command line (the catalog's `prompt`; [app-agents.md](app-agents.md)), so
  it is never taken for an option or a command of the agent's.
- **Refused, with nothing opened or sent**, in the footer: no machine of that
  name, or more than one; a machine shared with this person, where they can't
  start a terminal; one that isn't answering, or whose programs are still
  being looked up; an agent that isn't installed there, or can't be given a
  prompt as it starts (open it, then run the snippet again); a matching pane
  that is still starting, or that someone else drives; and an agent waiting
  for an answer, which the command would otherwise give.
- **Others can see a command that opens a tab**: it is in that terminal's
  listing and its session's history, and in the machine's list of processes,
  where typed keys aren't. In a shared session its members see the tab.
- **By hand.** A key of the wrong type or an empty one drops that entry,
  reported with its line, rather than run it somewhere else. A machine or an
  agent there is none of is kept, warned about in Settings and refused when
  run. `new_tab = true` with no `target` means a shell.
- An app older than these keys ignores them, and runs the snippet in the
  focused pane.

### Quick actions

Status: **Built** (`crates/app/src/model/quick_actions.rs`,
`model/workspace/quick_actions.rs`, `config/quick_actions.rs`,
`config/action_icons.rs`, `ui/quick_actions.rs`,
`ui/quick_actions_settings.rs`; [design](designs/quick-actions.md)).

A **quick action** is something the app does with one press. Each is defined
once and placed on any of five surfaces. They are this device's own, in
`actions.toml` in the config folder:

```toml
[[action]]
id = "4f2c91d077aba91e"   # yours to choose: letters, digits, - and _
label = "Run quick checks"
kind = "snippet"          # snippet | agent | panel | extension | builtin | group
snippet = "9b1e0c55d2f7a830"
in_pane = "send"          # send | split-right | split-down | new-tab
icon = "beaker"           # one of the app's, or a file: "deploy.svg"
tint = "lime"
machines = ["build"]      # left out: every machine

[surfaces]
top_bar = []
pane_bar = []
new_tab_menu = ["4f2c91d077aba91e"]
show_detected_agents = true

[surfaces.sidebar]
pin = ["builtin:open-editor", "builtin:new-terminal", "builtin:favourite-agent"]
folder = ["builtin:pin-toggle", "builtin:new-terminal", "builtin:copy-path"]
file = ["builtin:copy-path"]
```

- **What one does** is in the field named after its kind: a snippet's id; an
  agent's catalog id, or `favourite`; a panel (`changes`, `worktrees`,
  `history`, `chat`, `agents`, `settings`, `folders`); an extension's
  repository, `owner/name`; a built-in (`new-terminal`, `open-editor`,
  `copy-path`, `pin-toggle`, `split-down`, `keep-terminal`, `find`); or a
  **group** (`items = ["agent:claude-code", "panel:changes", "id1", "builtin:new-terminal"]`,
  up to 12 non-group entries — user action ids, built-ins, or direct
  `agent:<id>`, `panel:<name>`, `snippet:<id>`, `extension:<owner>/<name>`
  targets — flat 1-level nesting).
- **`in_pane`** is where a snippet or an agent goes from a pane's bar or the
  top bar. An agent can't be sent: it opens a tab unless told otherwise.
- **`machines`** names the machines it shows on, each by its whole name, letter
  case aside. This machine goes by its own name, not "This machine".
- **A surface's list** holds actions' ids, the app's own buttons as
  `builtin:<name>`, or direct `agent:`/`panel:`/`snippet:`/`extension:`
  targets. One left out has its default, the sidebar's three above and none for
  `top_bar`, `pane_bar` and `new_tab_menu`; `[]` shows nothing.
- **Top bar (beside `⌘K`).** Actions and hover-dropdown groups placed on
  `top_bar` sit at the right end of the tab strip immediately to the left of
  Jump anywhere (`⌘K`), acting on the focused pane (or starred machine when no
  pane is focused). Groups show icon + short label + `▾` when room allows,
  fall back to icon + `▾` when tighter, and collapse to a single `⚡` overflow
  button if tabs crowd the strip.
- **A snippet's icon** is `bolt`, `play`, `beaker`, `rocket`, `bug`, `wrench`,
  `database`, `server`, `git`, `refresh`, `eye`, `shield`, `package`, `flame`,
  `trash` or `star`, tinted `lime`, `blue`, `purple`, `amber`, `coral`, `green`
  or `neutral` in the theme's own colours (`blue` and `purple` are colours a
  theme file may set). Or it is a file in `icons/actions/` in the config
  folder, in its own colours: an SVG or PNG within the bounds a program's mark
  has, its name up to 64 letters, digits, spaces, `-`, `_` and `.`. At most 64
  files and 64 MiB of pixels are read.
- **Left-hand sidebar rows (Pins, Folders, Files).** Up to four buttons appear
  inline on hover (three when the sidebar is under 220 px); extra buttons fold
  under `···` with a popover ending in "Customise sidebar actions…". Snippets
  and agents launch in a new terminal in the row's folder (for a file row, the
  folder holding it; `open-editor` opens the local file itself or its folder on
  another machine).
- **Pane bar action track.** Placed quick actions sit at the left of the action
  track, separated by a 1 px divider from helper shells, Chat and the pane
  buttons. Active toggles (an open extension, Chat on that session, or open
  Folders for that machine) light up in the soft accent. When a pane narrows
  and has two or more quick actions, inline buttons fold into a single `⚡`
  popover button (`Quick actions (N)`) right after diff counts drop and before
  members, ports, branch, invite, zoom and split; a single quick action stays
  inline until the overflow button's turn. An extension button on a pane bar
  toggles an open approved extension hidden (keeping its draft) and restores it
  on the next press; unapproved or uninstalled extensions stop at Settings →
  Extensions review.
- **Tabs `+` menu.** Lists `QUICK ACTIONS · <MACHINE>` above `NEW TAB` (with
  `Terminal` selected by default so Enter never runs a command by habit),
  numbered continuously `1–9` skipping Terminal and dimmed rows, followed by
  `Customise quick actions…`.
- **Snippets on a pane vs in a new terminal.** Sending a snippet from a pane
  bar (`in_pane = "send"`) always targets that pane (single input + Enter,
  bracketed-paste guard for multiline/tab, and Q8 driving checks: dimmed with
  `"<driver> drives — ask or take control to send"` or `"viewers can't drive"`
  while view-only panels stay enabled), and never silently opens a tab on
  another machine. If a snippet has T5u.2 targeting (`machine`, `target`, or
  `new_tab`), a quick action honours it: a machine-pinned snippet dims on any
  other machine, a `new_tab` or mismatched `Shell`/`Agent` snippet dims on
  `Send to pane`, and opening an agent-targeted snippet in a new tab, split,
  sidebar row or `+` menu starts that agent with the command as its first
  prompt rather than passing the prompt to a shell. Opening a shell snippet in
  a new tab or split runs `<shell> -l -i -c <command>` for POSIX shells,
  `fish -l -c <command>` for fish, and `/bin/sh -l -c <command>` on shared
  machines or unknown shells. Commands run in a new terminal appear in that
  machine's process list and terminal command line; do not put secrets in them.
- **Quick action groups.** A `kind = "group"` action uses the same bundled
  glyph + tint / custom SVG/PNG icon picker as snippets and can be placed on
  any surface. On pane bars and left-hand sidebar rows, group buttons carry a
  subtle `▾` caret and open their vertical dropdown immediately on hover (with
  a hover bridge between the button and card so moving into the list never
  closes it); clicking pins the dropdown open for keyboard navigation
  (`↑`/`↓`/`Enter`/`Esc`). Inside the Tabs `+` menu, narrow pane-bar `⚡`
  popover, or sidebar `···` popover, a group row shows `›` and opens a vertical
  flyout submenu beside the card on hover or `→`/`Enter` (`←`/`Esc` to return).
  Each sub-action keeps its own icon, `in_pane` mode, `machines` filter, D26
  driving rules, and M10f extension consent in the surface's context. Deleting
  a member action names affected groups in the confirmation prompt and removes
  it from their `items`.
- **Settings → Quick actions.** A switch of the six surfaces (`Top bar`,
  `Pane bar`, `Tabs +`, `Pin`, `Folder`, `File`) over a slice of a window with
  that surface lit. Under it, the surface's entries, each group open with its
  entries indented in it, and beside them a panel: what can be added, or the
  selected entry's name, target, icon, tint, surfaces (`Show on`) and machines
  (`Only on`). Entries are dragged into order, into, out of and between
  groups, onto one another to make a group, from the panel into the list, and
  back onto the panel to remove; `⌥↑`/`⌥↓`, Delete and each row's `···` do the
  same. Every edit is saved at once and undone with ⌘Z (Ctrl+Z); only a new
  action waits for Create, and leaving it asks, as a snippet's draft does. A
  group is the same group on every surface that has it, and its panel says
  which. Choosing a hand-written snippet without an `id` assigns one in
  `snippets.toml` first. `Add your own SVG or PNG` opens the system file
  chooser, or `icons/actions/` where Linux has none. Delete asks, naming the
  surfaces and groups the action leaves.
- **Jump anywhere (`⌘K`) and commands.** User-defined quick actions appear
  under "Quick actions" (between "Snippets" and "Commands"), omitting actions
  hidden by `machines` and listing dimmed actions with their reason.
  `quick_action.run <id>` runs a user or `builtin:` action as Jump anywhere
  would, and `quick_action.add-icon <path>` copies a validated SVG/PNG into
  `icons/actions/`.
- **By hand.** An edit shows at once. An entry that can't be used is said with
  its line and costs only itself; a wrong icon or tint costs only the look. A
  file that can't be read changes nothing until it is mended. Nothing is taken
  out of the file for being unknown.
- **Bounds**: 64 actions, 12 on a surface, labels as snippets' names; a file of
  1 MiB. A new file is readable by this user only (0600).

## The app (part 1)

Status: **Built**: the window, the sidebar,
the tab strip, the panes and their minimal bar, the layout kept across
launches, and the automation socket. `cargo run -p yori-app` runs it.
Terminals are drawn from libghostty-vt's render
state ("Terminal rendering in part 1" above); Jump anywhere, the
settings tab and themes are in "Jump anywhere, settings and themes
in part 1" above.

**The window**:
the sidebar on the left, 260 px by default and dragged between 200 and
400 px at its edge, ⌘⇧B to hide it (part 2: ⌘⇧B collapses it to the rail;
a narrow window shows it narrower, then as the rail: "A narrow window",
above); then the content area with 8 px around
its edge (none on the sidebar's side, which has its own padding), the 30 px
tab strip, 6 px, and the panes. Nothing spans the top or bottom. On macOS
the title bar is the OS's transparent one over the sidebar; on Linux winit
draws no decorations, and the window manager or compositor may add its own
frame. The window moves only from the empty band above the sidebar's rows (the
rail's, above its first machine) and the tab strip's empty end past `+`,
dragged there, but for Jump anywhere's box at the strip's right end
(the box moved there 2026-11-12). The OS never moves it by itself on
macOS, so dragging a tab under the transparent title bar moves the tab, not
the window. The window opens at its last size and place (where the platform
says the place: not on Wayland), at least 640 × 400.

**Several windows** (built;
`model/workspace/windows.rs`, `ui/windows.rs`): up to 8, each the same app
with its own sidebar (shown, rail or hidden, its width, its scroll), strip
(its tabs, its scroll, the tab it shows), panes, size and place. The app
keeps one of everything else: connections, settings, the sounds, the
launch cache, `window-state.json`, and one settings tab, Agents view and history
tab, in whichever window they were opened. Which window holds a tab is this
device's own, never in a structure, never sent.
- **What each sidebar lists**: every window's lists the
  same machines, pins, Shared with you and settings, but under each
  machine only the terminals shown in that window, and the agents section
  and the Agents view only the agents shown in it (the owner, 2026-11-12:
  "I only want to see what is open in that window", so a session with
  tabs in two windows lists each terminal in its own). A terminal shown in
  no window is listed where its session's tabs are, and one of a session
  open in no window in the focused window's (with no window of the app
  focused, the one focused last's), so one window lists what it always
  did.
- **What's open over a window is that window's**: Jump anywhere, a
  menu (the pane menu, the new-tab menu, a drop-down list), the branch
  switcher, a question, the Share dialog, the SSH address card, Add a
  machine's card and the footer's last refusal are drawn over the window
  they were opened from and take its keys and clicks, never another's;
  acting in another window leaves them open. File problems and "a newer
  build is installed" are every window's. A frame is asked only of the
  windows a change shows in: a pane's output of the window showing it,
  a machine's, a session's or a setting's change of every window. Each
  terminal's window is kept as a fact of the model, set when it is shown
  and kept until it is gone.
- **Where a tab goes**: one made here (⌘T, ⌘⇧N, `+`, a pin, a row
  with no tab, a viewer, Jump anywhere opening a session) opens in the
  window it was asked from. One new from elsewhere (a member, another
  device, a terminal new to a solo session) goes to the window that held
  one of its panes, else the window of the tab before it in its group,
  else the one after, else the window focused last.
- **Going to a tab in another window**: Jump anywhere, a sidebar row,
  a notification's click, an Agents view row, ⌘, and `session.history`
  bring its window forward and show the tab there; nothing moves. Jump
  anywhere lists every window's tabs, numbered within their window, one
  in another window saying "· other window" after its place, and a row
  "Move tab to window: …" for each other window, named by the tab it
  shows (`tab.to-window`).
- **Keys**: ⌘N a new window, with a new session in
  it, 24 px down and right of the one it came from, at its size; ⌘⇧N a new
  session in this window; ⌘T a new tab, as before; ⌘⌥N moves the tab
  shown to a new window of its own (refused for a window's only tab:
  "it's this window's only tab"); ⌘⇧W closes the window; ⌘\` and ⌘⇧\`
  the next and previous window on the Mac. ⌘1–9 and the tab keys act
  within the focused window. Linux, by its map's rule: Ctrl+Shift+N,
  Ctrl+Shift+Alt+N, Ctrl+Shift+Alt+M,
  Ctrl+Shift+Alt+W, and no keys between windows (the window manager's).
- **Closing**: a window that isn't the last closes
  with its tabs, as ⌘W closes each pane, ending the terminals nobody else
  is on; it asks first when any would end ("Close 4 tabs? 3 terminals
  end."), and closes at once when none would. Closing the last window
  quits, as before: nothing ends, every window is saved. A quit asked
  for while something just closed is still ending waits for it, 2 s at
  most, and for no machine that isn't answering; the next launch finishes
  what is left ("Closing and ending"). A snippet not
  saved yet is asked about before either ("Snippets"). A window left
  with no tab (its last tab closed, closed elsewhere, or moved away) closes
  at once, unless it is the only one. Having no tab isn't a reason by
  itself: a window saved without one stays, until it has had one.
- **Relaunching**: `window-state.json` (format 3) keeps every window, back to
  front, each with its size, place (none on Wayland), full screen, sidebar,
  tabs and the tab it shows; the app-wide parts, and the front window's
  size and sidebar, stay where format 2 had them. Every window opens again,
  the front one in front; a window none of whose tabs come back doesn't, nor
  one that held only tabs not kept across launches (settings).
  A format 2 file is read as one window, then written as 3; an older build
  leaves a format 3 file alone, as it does any newer one.
- **Bounds**: 128 tabs on the device, across every
  window; at most 8 windows, the 9th refused: "at most 8 windows are open".
- **Viewed and looking at**: every shown window's selected tab is
  viewed (its bell mark goes, its sounds re-arm, its agents' turns are
  seen) while one of the app's windows has the focus; looking at is each
  shown window's selected tab's focused pane.
- **The platforms**: each window is titled by its selected
  tab, for the Dock's list, Mission Control and taskbars. On the Mac the
  OS's own window tabs are off (no "Merge All Windows").
- **The automation socket**: `state` has `windows[]` (`id`,
  `current`, `focused`, `shown`, `size`, `position`, `full_screen`,
  `title`, `sidebar`, `tabs`, `selected`), `tabs[].window` and
  `limits.windows`; `window` is the window the request acted in, with its
  `id`. Every request, and each `input` event, takes `"window"` (`"w2"`),
  else acts in the focused window, else the one focused last. An input
  event `{"type": "window", "action": "close" | "minimise" | "restore"}`
  stands for the OS's own, and `{"type": "window", "action": "resize",
  "width": 960, "height": 640}` (logical pixels) for a person dragging the
  window's edge. `do` has `window.new`, `window.close [window]`,
  `window.next`, `window.previous`, `window.focus <window>`,
  `tab.to-new-window [tab]` and `tab.to-window <window> [tab]`.
- **Where a window's blocks are**: `state`'s `blocks` lists that window's
  tree as it was drawn, each row and column before what is in it: `id`;
  `kind` (`row`, `column`, `machines`, `agents`, `account`, `tabs`,
  `files`, `panes`, `chat`, `shells`, `extension`, `empty`, `stack`); `slot`, its part of the window,
  margins included, which is what the pointer goes by; `content`, the slot
  less its margins, where all but the extension draw (its card is placed
  from its slot's right and the window's top); and `folded`. In a folded column (the rail) what is in it has null
  for both rectangles. A block that is closed, or has no room, isn't
  listed. A list also has `scroll`, how far it is scrolled, and the panes
  that the keyboard types in have `keyboard` true. The tree is
  `model::blocks` ([window-blocks.md](designs/window-blocks.md)).
- **A window's layout** is `state`'s `window.layout`: `name`, the person's
  pick; `showing`, the one whose blocks show (`yori` until the pick's file has
  been right once); `names`, all there are; and `card`, null or its `layout`,
  `title`, `sentence` and `place`. `do` has `layout.switch [name]` (opens the list without a name),
  `layout.save-as [name]`, `layout.duplicate [name]` and `layout.reset`.

**The sidebar** is this machine only: the logo and the Jump
anywhere button (its key shown; it opens Jump anywhere; both gone
from there since, and the button at the tab strip's end
since 2026-11-12), the *Machines*
label, this machine's row (its name, "local"), and under it, on a tree
guide, its sessions, each with a state dot (running, exited, unreachable,
lost) and, when not running, the state in words. A session of several
terminals lists them under it; one whose program ended stays listed,
exited, until it is removed. Clicking a session goes to the tab that
shows it, or opens its terminals (exited ones too, each with its last
screen) in a new tab, side by side. The
session of the focused pane is the selected row. The footer has settings
(the settings tab), the update pill while there is something to
update (above), and, quietly, what went wrong, never a bar: the last refused
command, until the next one runs (one saying a machine can't be reached
now, "lab isn't answering", only until that machine's state changes,
however the window came to say it); otherwise what's wrong in
the person's files (a bad line in `settings.toml`, `keys.toml`,
`snippets.toml`, `actions.toml` or a language file, a file of
the saved windows it can't read or write), the one problem or how many there are, until
they're fixed; otherwise, once a newer build has been installed over the one
running, "quit and reopen Yori to use the new build", until it's quit.
What is cut to fit is whole in a tooltip.
`state`'s `problems` lists them all, `footer` says what the footer shows,
and `new_build` whether a newer build is installed.

**The tab strip**: one thin row of this device's tabs, each with a
state dot (its focused pane's) and its title (the focused pane's title
when its program set one, else its session's name), `+` at the end
(each tab is now its icon only, its title shown hovered:
Tab strip, above).
Tabs are reordered by dragging; ⌘T, ⌘N, ⌘1–9 and the previous and next
keys as in the table above. ⌘T starts a terminal in the focused pane's
session, as a split does; ⌘N a new session. The tabs are now the
sessions' structures, grouped by session behind labels (Tab strip,
above).

**Panes** are rounded cards (radius 10 px, a 1 px border; the
focused pane's border is the accent at full strength, once at 20% over
the card), with the
theme's gap between them: 10 px, the Float look's one gap between
every card (`gap` in `crates/app/themes/yori-dark.toml`).
Splits nest; a split that would make a pane smaller than 20 columns by 5
rows is refused, saying so. ⌘[ and ⌘] move in reading order: by top edge,
then left edge, so a pane spanning two rows comes before what's right of
it on the lower row; they wrap within the tab. Dividers (the gap) drag,
within the same smallest size, and double-clicking one evens it. A new
pane starts a new terminal in the focused pane's folder (as its program
reported it, else the home folder).

**The pane bar**, 24 px: the state dot and the title (the program's,
else its command), then what's wrong if anything ("exited with code 3",
"reconnecting…", "unreachable", "lost", "ended while Yori was closed"),
the folder (the one the program last reported, OSC 7, else the one its
foreground process is in, so a shell that reports none still follows its
`cd`, else the one it started in; `~` for home), and on the right who drives when it isn't you ("alice drives ·
take"), "screen is 120×40, cropped" while watching a bigger screen, and
the split and close buttons, each with its tooltip. In a narrow pane the
folder drops first, then the title shortens. The title and the folder
are the daemon's, as it lists the terminal, so every client shows the same;
the pane's own screen doesn't set them.

**Closing and ending**: ⌘W closes the pane, and when
it was the last pane here on its terminal it ends the terminal first,
closes the pane for good once the machine lists the terminal ended, and
removes it once the pane's close is done, whatever runs there and kept or
not. With nobody else on it, it asks nothing. With someone else on it, as
the listing says (another person, one of your other devices, or another
window of this app's own device), it asks first in the pane, naming them:
"kai is watching: end it for everyone?" with "End for everyone" and Cancel
("your laptop is watching: end it there too?" for your own device,
"another window here is watching" for a window on this device; "kai and
2 others" past three names). The question follows the listing while it is
open: it names whoever comes or goes, says "Nobody else is watching now:
end it?" with End once they have all left, and goes when the terminal
does. Cancel changes nothing. The daemon checks the end: when someone it
wasn't told about is on the terminal, nothing ends, the pane comes back as
it was, in its own tab and window, and the app asks again naming them
there, showing that tab and bringing its window forward. A pane is hidden
while its end is answered, keeping its screen, and its tab and window
stay for it (a window whose last pane is closed closes once the end is
done); an end that fails brings it back saying why in its bar. A
question about a machine that isn't answering has its confirm dimmed,
saying why. When more people come while it asks,
the next Enter only marks them "(new)" in its words, and a further Enter
confirms; a question raised by the daemon's refusal, not by the person's
own key, takes Enter only once its pane is focused (its button works
whenever it is clicked). Closing a tab asks once for all of its watched
terminals ("kai is watching 2 of this tab's terminals: end them for
everyone?"), showing the tab first, in its own window (brought forward),
a terminal shown in several of its panes counted once (ended once, all
those panes coming back if it is refused), and the refusals
of one tab's close come back as one question; a refusal arriving while another question is
open brings its pane back with "kai is watching" in its bar. Closing a
window never asks about or ends a terminal someone else is on: it leaves
it running. A Viewer's close, an Editor's close of a terminal someone else
started, and closing a pane whose holder or machine isn't answering end
nothing. Closing a live helper's pane whose parent is still reachable
(listed and not lost) tucks it back into its parent's shells bar without
ending it; closing an exited or lost helper's pane removes it as any
other terminal does, an orphaned helper (whose parent is gone or lost)
ends or is removed as any other terminal does, "End terminal" still ends
a helper when asked explicitly, and the shells side panel offers End
(for running helpers, asking first when someone else is watching),
Remove (for exited or lost helpers), and Clear exited; its heading, where
it is cut to fit, is whole in its tooltip. On a machine whose daemon can't check an end, the question
names those its listing shows, and confirming ends the terminal as before,
unchecked. Quitting the app ends nothing. Someone whose pane goes because
another ended its terminal is told who in the footer, as the daemon says:
"kai ended `cargo run` in api", "your desktop ended …" for one of their
own other devices; from a daemon that doesn't say who ends terminals,
"`cargo run` in api ended". Nothing is said when they ended it on this
device, or, from a daemon that says who, when its program exited by
itself. An exited pane stays with its last screen until closed, and closing
it removes the exited terminal. A close that isn't
done when the app goes (a program slow to stop, a crash) is remembered in
`window-state.json` (`closing`) and finished at the next launch: its pane
stays away, and once its machine answers the terminal is ended if nobody
else is on it and its session isn't shared (somebody may have worked in it
since, and left). If it isn't ended, the pane is back, with nothing asked; for
a window's close the pane stays closed and the terminal keeps running, as when
the app does finish it. With no other tab, a new one opens only once it is
clear that none comes back; a window whose only tab may come back is there,
empty, until then. Closing the last pane that shows a
session leaves the session, so the app is no longer listed among its
members; a pane opened on that session meanwhile attaches only once the
daemon has answered the `Leave`. A pane whose attachment is closed by
the daemon says "detached: its terminal keeps running" (or, when the
daemon said why, "detached: your access to pair was removed"), and one
that
can't attach again after a restart says why. "End terminal" asks first,
in the pane: "End `cargo run` in api? Its program is stopped.", with End
and Cancel (Enter and Escape); with someone else on it, it names them:
"End `cargo run` in api? kai is watching: it ends for everyone.", checked
by the daemon as a close's end is, and closes nothing.

**Driving** (D26): the daemon decides; the first to attach a
terminal nobody drives drives it, and so does the first key typed into
it by anyone who may drive. Driving is between people, not windows: the
app, every `yori attach` window and the app on another device of this
machine's owners all type into a terminal their person drives, and
nothing is held for a window that went. A pane whose keys go nowhere says so (Control, above); ⌘J
takes control (an Owner gets it at once), asks, or hands it back; a
Viewer's ⌘J says "viewers can't drive". A driving pane's size reaches the
terminal, sent as the pane is resized, the terminal following the window
that last typed (or was resized while focused); a watching pane shows the
terminal at its real size, cropped to follow the cursor when it's bigger,
from the top left when smaller.

**Each pane's screen**: a `yori_vt::Screen` of its own, at the
terminal's size, fed every redraw and output its attachment hears, on
the window's thread; a reconnect's redraw keeps the scrollback.
Only once bytes are in the screen does the pane grant the client crate
credit for them (`fed`, redraws included), so a pane that can't keep
up holds the daemon back. Every queue between the window and the client
thread is bounded and none drops terminal bytes: when the window falls
behind, a pane stops reading its attachment and feeds nothing, its
channel's credit runs out, and the daemon sends the latest redraw once
it has caught up. Each pane's attachment has a queue of its own to the window (64
notices), taken from in turns, so one pane's flood never holds up
another's echo.
Panes in a tab not shown keep feeding their screens and draw nothing.

**The layout** is saved to `window-state.json` in `YORI_APP_HOME` at most
once a second after a change, and on quitting, with a copy for older
versions ("Going back a version", below). It
keeps only this device's own: the window, the sidebar, the strip's groups in
this device's order, groups a Viewer hid, the tab shown and each tab's
focused pane (format 2); and each solo session's
tabs, splits, ratios and terminals (`layouts`: by machine and session, each
tab as the launch cache writes a structure's, and the terminals placed or
seen there), with a copy of each shared session's. A shared session's are
its structure, on its machine. On launch the strip shows a solo session's
tabs from here and a shared session's from what the launch cache kept (Tab
strip, above); once this machine has listed its sessions each pane attaches
to its terminal; one that exited meanwhile (still listed, exited) shows its
last screen and how it ended, and a pane whose terminal has gone says "ended
while Yori was closed" until the daemon takes it
out of its tab. A part 1 `layout.json` (format 1) is still read: at the
first launch with structure each of its tabs becomes its session's (this
device's own for a solo session; written to a shared session's structure
if that has none yet); where it has, the machine's
wins and the tab kept here is dropped, saying so once in the footer
("the tabs kept here for docs were dropped: this machine already has its
own"); panes whose terminals have gone are left out; then it
is saved in today's format. With no tab at all once this machine
has answered, one tab opens with a new terminal in the home folder. A `window-state.json` this
version can't read (a newer format, one that lists in its `required` a
feature this release lacks, or damaged) is left as it is and
never written over: the window opens as `layout.json` has it, or fresh if
that can't be read either, nothing is saved in that run, and
the sidebar's footer says why ("… is from a newer Yori (a, b), so it's
left as it is and changes aren't saved"). While the state can't be written
at all the footer says that too. Writing happens on a thread of its own,
so the window never waits on the disk.

**Going back a version** loses no window, tab or split. Versions before
`window-state.json` know only `layout.json`, so each save writes that
after `window-state.json`, with the same content but `closing`, which an older
version can't finish, and the same `save` (a random id for each save). `window-state.json` also has `copies`: the `save`,
the SHA-256 and the time of the `layout.json` last known to be on the disk
and of the one about to be written. If the first write fails, the second
isn't tried. At a launch:

| `window-state.json` | `layout.json` | Then |
|---|---|---|
| none | none | A first launch |
| none | there | It is read, and the next save writes both |
| there | gone, or one of `copies` | `window-state.json` is read |
| there | changed, with `window-state.json`'s `save` | An older version was used: its windows and tabs are taken, and what it can't hold (a window without tabs, keys it doesn't know) comes from `window-state.json` |
| there | changed, with any other `save` or none | An older version was used on a copy that was behind, so what it lacks may be closed or never known: the windows and tabs of both are taken |
| there | can't be read | `window-state.json` is read, `layout.json` isn't written in this run, and the footer says so |
| can't be read | can be read | `layout.json` is read, and neither is written in this run |
| can't be read | gone, or can't | A fresh window, and neither is written in this run |

When both are taken, the footer says so once ("An older Yori was used with
windows saved at 14:02. What you had since is put back, so a tab you closed
may be there again.") and how many windows and open files didn't fit, if any,
and before the next save the `window-state.json` that
was there is kept beside it as `window-state.<save>.json`, the newest three
of them; until that is done nothing is saved. While `layout.json` can't be
written, each save tries again and the footer says "layout.json couldn't be
written, so an older Yori would show your windows as they were at 14:02".

**One app at a time** has that folder: it locks `window-state.lock` there
before it reads either file, and lets go once its last save is on the disk
and its socket and threads are gone, before "Reopen Yori" starts the new
one. The system lets go for an app that crashed. A folder that can't be locked
(some network drives) doesn't stop the app: it goes on without, and its log
says so.

**Opening Yori while it runs** brings the running app's front window forward,
out of being minimised, and the second start ends at once with success. It
asks the running app over the automation socket, which only this person's
programs can open, with a request that does nothing else (`raise`). What the
app says decides:

| The running app | The second start |
|---|---|
| brings its window forward | ends |
| says it is closing, or can't be reached (starting, or nearly ended) | waits for the lock and opens, or asks again, for as long as closing can take (12.4 s, the bounds of what it waits for added up) |
| says nothing for 5 s, or is a version from before `raise`, or that wait runs out | shows a small window, "Yori is already running, but it isn't answering.", in the app's language and theme, and ends with an error once it is closed (its button, Enter, Space or Escape) |

How far a window comes forward is the system's to say. **X11**: the window
manager is asked, and may only mark the window. **Wayland**: only with the
token a launcher gives (`XDG_ACTIVATION_TOKEN`; the installed launcher asks for
one, `StartupNotify=true`); without one, as from a terminal, the window asks
for attention. **macOS**: Finder and the Dock bring a running app forward by
themselves and start no second one; from a terminal the app activates itself,
which macOS may refuse. **Windows** has no automation socket: each window of a
running app carries a property named after its `YORI_APP_HOME`, gone once the
app is closing, and the second start raises the frontmost such window itself,
as Windows lets the program a person just started. The launch's own tokens
don't reach the daemon, its terminals or what the app opens, and on X11 the
second start itself tells the desktop that the launch is over. An app opened in the background
(`YORI_APP_BACKGROUND=1`, every test's) answers and raises nothing.

**What a later release wrote** in either file of this format (3) is
kept: a later release adds to the format only what an earlier one can
pass over, and lists in `required` (written empty by this release) any
feature a reader must have. Every key this release doesn't know, at
any depth, goes back on the item at the same key when it writes the
file again (a list's item by its key: a group by its machine and
session, a viewer by its machine and path, a window by its id, a tab
and each of its splits and panes by id); an item this release removed
goes with its keys. A word it can't read (the changes view's layout,
the Agents view's order) reads as the default and is written back as it
was until one is chosen here. A tab of a solo session that it can't
show (a kind of part it doesn't know, an id or ratio it can't read) is
kept unshown in its place, after the tab it followed (or the nearest
earlier one still there, else first), and its session's entry stays
while it holds one. What this release writes at the key of something it
kept without understanding replaces it, and the app's log says so
("yori-app: the layout: the tab … of session … on …, as a later Yori
kept it, was replaced by this one's"), so no change is dropped
silently. The file 0.1.1 writes is kept as a test's golden copy
(`crates/app/golden/0.1.1/layout.json`), read and written back
unchanged. So are both files as 0.2.0, which knows only
`layout.json`, left them after it was used between two launches of this
one (`crates/app/golden/0.2.0/`): with the latest copy, and with a stale
one.

**The log** is the app's stderr: its own lines start `yori-app:`, and
the libraries' warnings and errors (the client crate's, which it says
through `tracing`) are written there too, one plain line each
(`library_warnings.rs`); neither ever reaches a terminal the app
shows.

**Drawing.** winit's event loop waits for events: output and input ask
for a frame, at most one per display refresh while output keeps coming,
and an idle window wakes for nothing (the only timers are `window-state.json`'s
write, the cursor's blink and the synchronized-output limit, each only
while needed; while a pane's queue still holds output the loop goes
straight round). Text is IBM Plex Sans and JetBrains Mono, bundled (D32),
shaped by harfrust with ligatures off and rasterised by swash into our own
glyph atlas; one instanced wgpu pipeline draws rounded rectangles, lines,
triangles and glyphs (coverage, or colour for emoji and SVG program
marks, which resvg rasterises into the same atlas), for the window and
for `shot`. Terminals are drawn from the render state ("Terminal
rendering in part 1" above).

**Starting the daemon** goes through the client crate: if it can't
be reached, the window says why in place of the panes ("`yori` isn't
installed: run `just install`"), and the app tries again when its window
next gains focus.

### Installing the app

Status: **Built**. `just install` builds the
app in release mode and installs it (through `yori-app-install`, a helper run
from the build and never installed; `crates/app/src/install/`) with the
`yori` it runs (the one `YORI_INSTALL_FROM` or `YORI_BIN` names, else the
latest release's), then restarts the daemon onto that `yori`:

- **macOS:** `~/Applications/Yori.app` (`apps_dir`, `YORI_APPS_DIR`):
  `Contents/MacOS/yori-app`, `Info.plist` (identifier
  `io.github.matthammond96.yori`) and `Resources/Yori.icns`. The new
  bundle is made in a folder of its own beside the old one and signed ad
  hoc there (`codesign --sign -`, then checked with `codesign --verify
  --strict`; real signing is M9), then swapped in with one rename
  (`renamex_np`'s `RENAME_SWAP`), and the old bundle removed. Its
  `LSEnvironment` sets `YORI_APP_YORI` to the `yori` installed with it, so
  the app opened from Finder finds that one. Work folders
  (`.yori-install-<pid>-<n>`) that a crashed install left, older than this
  one and of a process that no longer runs, are removed first.
- **Linux:** first the icon (`icons/hicolor/{128x128,256x256,512x512}/apps/yori.png`
  and `scalable/apps/yori.svg`) and a launcher, `applications/yori.desktop`
  (`TryExec` the installed binary; `Exec=env YORI_APP_YORI=<folder>/yori
  <folder>/yori-app`, so the app finds the `yori` installed with it;
  `StartupWMClass=yori`, the window's app id and class, and
  `StartupNotify=true`), in `$XDG_DATA_HOME`, else `~/.local/share`; then,
  last, `yori-app` in the install folder beside `yori`. Each is written
  beside the old one and
  renamed over it, so if anything fails the old binary is still there,
  and the error names the path it couldn't write. Half-written files a
  crashed install left beside them are removed the same way.
- **`YORI_APP_YORI`** is read only by the app, once at launch (before
  `YORI_BIN`, either taken only if it names a file then), and the app
  passes neither it nor `YORI_BIN` to anything it starts, so they never
  reach the daemon or its terminals (where they would make `just
  scenarios` or `just app-smoke`, run in a terminal of a desktop-launched
  app, use the installed `yori`). The holder strips both from every
  terminal and exec too, however its daemon was started.
- **A trial install**: when `HOME` isn't
  this user's home in the user database (`getpwuid`), the install folder
  isn't `~/.local/bin`, or `YORI_HOME` isn't `~/.yori` (one definition,
  `yori`'s too: the published crate `yori-install-folders`, whose rule the
  app's installer follows with its own folders as data), the app's folders
  must be given as absolute folders (`YORI_APP_HOME`, and `XDG_DATA_HOME`
  on Linux or `apps_dir`/`YORI_APPS_DIR` on macOS), and none of them, nor
  the install folder, may be at or inside one of the app's real default
  folders (`~/.local/bin`, `~/.local/share`, `~/Applications`, the app's
  state folder, of the real home or of `HOME`, which may be someone's real
  home, and `$XDG_STATE_HOME/yori` too when that is set, since an app
  started without it uses the one in the home), nor be or hold the real
  home, nor hold `HOME` (nor be it, unless this user owns it). Folders are
  compared by what they are (device and inode), so a link, a bind mount or
  a macOS firmlink to a real folder is that folder, and `link/../x` is
  where the link points, then up; a link to a folder not there yet is
  followed as far as its target exists, and parts that don't exist yet
  compare as written. A trial's `YORI_CONFIG_HOME`, when given, is checked
  the same way against the real `~/.config/yori` (and
  `$XDG_CONFIG_HOME/yori` when that is set): the
  install doesn't write it, but the trial app started after it writes its
  settings there. Otherwise nothing is installed and the recipe says why
  (`yori-app-install check`, before anything is written). `YORI_HOME` is
  `yori`'s: the `yori` being installed checks it and the install folder
  itself (`yori check-install`), and the recipe runs both checks before
  stopping, so one run names everything to set. A relative folder is
  always refused, the install folder's too. An install of `yori` alone
  (`YORI_INSTALL_FROM` without `YORI_INSTALL_APP_FROM`) runs `yori`'s
  check alone. `just install --real` passes `--real` to both checks and
  every step of the app's (`yori-app-install --real`): "The folders given
  are your real setup, not a trial install: install there even outside
  the defaults (a relative or empty folder is still refused)". It is then
  a real install, so it updates the agents' instructions; a folder it
  writes that isn't given still needs an absolute `HOME` to be found
  under.
- **Agent setup (`yori setup-agents` and the setup screen):** `yori-app-install`
  delegates real installs to `<yori> setup-agents` so `yori-setup` in the
  daemon is the single writer for agent MCP entries, instructions, hooks, and
  tab-title settings. In the running app, the setup screen (`ui/setup.rs`),
  machine rail accent mark (`ui/sidebar/rail.rs`), Settings → Machines setup
  rows (`ui/machines/setup.rs`), Settings → General `command` row, and footer
  **Undo** notice let an owner review, apply, undo, or remove setup steps on
  every connected machine ([designs/setup-screen.md](designs/setup-screen.md)).
- **The icon** is the sidebar's logo mark (the accent square with its `y`
  at weight 600) drawn from the bundled font at install,
  824 of every 1024 pixels as the Mac's icon grid has it; no image is
  kept in the repository.
- **A running app is never stopped**: it keeps running from
  the old binary or bundle, reconnects when the daemon restarts, and
  if its automation socket answers (asked without blocking, for at most a
  second), `just install` prints "quit and reopen
  Yori to use the new build". The app says the same in the sidebar's
  footer: whenever a pane is redrawn from the daemon (every attach and
  reattach, so after the restart), the daemon lists its sessions, or the
  window gains focus, it checks, with one `stat`, whether the file at its
  own path is still the one it runs; never on a timer. Reopened, it restores
  its layout with every terminal still running.
- Nothing is replaced if the app can't be installed (it goes before
  `yori`), and nothing is left half written. `yori-app --version` checks
  a build without opening a window. `YORI_INSTALL_APP_FROM` installs a
  given app binary (the `install` smoke check); `YORI_INSTALL_FROM` alone
  installs only `yori`, as the restart tests and scenarios do.

## Automation surface (for tests and agents)

A local control socket (`YORI_APP_HOME/app.sock`) for scenario tests and
for agents that change what a person sees:

- `do <command> [args]`: run any command in Jump anywhere, by id.
- `state`: JSON of what's on screen (sidebar contents, tabs, panes, focus,
  members, drivers, agent states).
- `shot [--pane id]`: a PNG of the window or a pane, rendered offscreen.
- `input`: synthetic keys and pointer events in window coordinates.

It must never be the only way to do something a person can do. Always on,
mode 0600 in a 0700 folder; `input` reaches the same code the OS's events
reach, never through the OS, so a test never needs focus.

Status: **Built**. One JSON request a line, one JSON reply a line,
each with `"ok"` (and `"error"` when false). Each connection processes requests
in order. Layout checks run on its thread. Other requests run on the window's
event loop. A `shot` is drawn there, then read back, encoded and written on a
thread of its own. Lines can hold 1 MiB, or 8 MiB plus 1 KiB for a quoted
layout text check. The app discards oversized lines through the newline.
Oversized lines, invalid UTF-8 and malformed JSON each get one error reply
and the connection carries on. At most 16 connections at
once; one more is told so and closed. A second app with the same
`YORI_APP_HOME` asks over it for the window and ends ("Opening Yori while it
runs"); a socket nothing answers on is replaced. An app that is closing answers
`"closing": true` with its error.

- `{"cmd":"layouts"}` returns the layouts folder (`dir`), paths to the
  `guide` and `schema`, the layout actually `showing` in this window, and
  the picker’s `built_in` and `custom` names in order. Use these names with
  `{"cmd":"do","command":"layout.switch","args":["focus"]}`.
- `{"cmd":"check-layout","name":"work"}` checks the custom file on disk.
  Links under the config folder are refused. Alternatively send
  `{"cmd":"check-layout","text":"…"}` with up to 4 MiB of UTF-8 layout text.
  Neither changes the window. Success includes English `notices` and, when
  truncated, a `more_notices` count. A mistake includes an English `error`
  and, when located, `path`, `line` and `column` (both numbers start at 1).
  A JSON syntax error has an empty path. Checking reads no fonts or images.
- `{"cmd": "state"}`: the `language` (`chosen`, `name`, and `own_file`:
  whether a file of the person's changes it), the window (size, scale, focus, the sidebar's
  width, and `buttons`: where macOS draws its window buttons over it, as
  measured, null elsewhere), the daemon (connecting, connected, or why
  it's unavailable), the sidebar (this machine; each session's id, name,
  state, terminals, whether a tab shows it, and its row's rectangle), the
  tabs (id, title, session, state, shown, focus, panes, rectangle), every
  pane (id, tab, terminal, session, focused, shown, rectangle, its size in
  cells and the terminal's, state, note, exit code, title, folder,
  driving, driver, cropped, marked text, bells and whether the bell's
  mark shows, its selection's text, whether its program has the mouse,
  whether it's on the alternate screen (`alternate_screen`), cursor, its
  screen's `rows`, its `terminal_rect`, its `scroll` position, and `drawn`:
  what the last frame drew of it), the focus, a question being asked
  (`prompt`: its `text`, `confirm` and `cancel` labels, its `pane`, its
  `kind`, `end-watched` for one about ending a terminal someone else may
  be on, else `other`, and `dimmed`, why its confirm does nothing now, or
  null), the last message, the labelled buttons with their
  rectangles, what the pointer is over, the fonts (and fallback fonts,
  and characters no font has) and adapter in use, the terminal `cell`,
  any problems in the config files, and `perf` (frames drawn, frame time
  p50, p95 and max in ms, rows drawn and shaped, keypress to frame,
  resizes sent, torn frames, the refresh, the glyph atlas). It also has
  `jump` (while Jump anywhere is open: the query, the results listed,
  each with its kind, id, title, key, matched letters and rectangle, the
  one selected, how many match, and why the last pick didn't run),
  `settings` (the settings tab's pane, the values that apply, the file,
  the last write's status, whether one is being written, the font being
  typed, and the themes there are; also `section`, `app` or
  `machines`, and `machines`: `this` (name, fingerprint), `cards` (each
  card's id, name, state, meta, starred, fingerprint, addresses, gives,
  ssh, `offers` (`remove`, `leave`, `remove-anyway`), `said` (how the last
  change to its name, SSH address and foot went: text and refused),
  `asking` (question, text, confirm), removing, copied), `typing` (the
  field with the keyboard: machine, field, text, saving, elsewhere) and
  `scroll`; and `menu` and `rows`, the narrow tab's button and every
  row as drawn: "Jump anywhere, settings and themes in part 1"),
  `quick_actions` (`items`, each `id`, `label` and `kind`; `surfaces`, each
  surface's list as the file names it; `show_detected_agents`; `icons`;
  `file`),
  `snippets` (`items`, each `id`, `name`, `command`, `machine` and `target`,
  as in the file or null, and `new_tab`; `file`; `status`,
  `saved`, `couldn't save: …` or null; `saving`; `selected`, the row the
  arrow keys are on; and `form`, null while none is open: `editing` (the id
  it changes, or null), `from` (the pane it was made from, or null), `name`,
  `command`, `machine`, `target`, `new_tab`, `field` (what has the keys:
  `name`, `machine`, `target`, `new_tab` or `command`), `selection` and
  `marked` (null while no text field has them), `changed`, `error` and
  `rects`, each field's text as drawn),
  `agents_view` (null while it isn't open:
  `tab`, `pane`, `shown`, `order` (`urgency` or `machine`), `mine_only`,
  `empty` (its words, or null), `groups` (each `group`: the state's word or
  `machine`, `machine`, `title`, `count` and `rows`: each as the agents
  section's row, with `who`, `age`, `button`, `role`, and as drawn `rect`
  and `button_rect`), `dropped` (`who`, `age`: what a narrow view left out)
  and `scroll`), `theme` (its name, scheme, the
  choice, the OS's appearance, its UI colours and look), each tab's
  `kind`, and `window.option_as_alt` (what the window was last told).
  It also has `sidebar.machines[].worktrees` (the count
  beside the worktrees icon on its row; null: no icon), the tab kind `worktrees`, and `worktrees`
  (null while no worktrees tab is open; else the one the commands act
  on): `pane`, `machine`, `machine_name`, `title`, `shown`, `listed`,
  `reading`, `reads` (asks answered), `measured` (how many lists came
  again by themselves with sizes measured since), `problem`, `searched_at`, `cut`,
  `said` (what the last Clean up did), `selected` (a path), `rows` (in
  the order drawn, initially biggest first, each
  `kind` `repository` with `path`, `name`, `bare`, `worktrees` (how many
  it has), `size` (the bytes they use together, null while any isn't
  measured) and `words` ("2 worktrees · 19.3 GB"), or `worktree` with
  `path`, `name`, `head`, `marks`, `size` (bytes, or null while it isn't
  measured, or it couldn't be), `size_words` ("104 MB", "measuring…",
  "size unknown"), `merged` (its second
  line says only that), `made` and `last_commit` (`short`,
  `exact`, or null), `against` (`base`, `ahead`, `behind`,
  `files_changed`, `insertions`, `deletions`, or null), `uncommitted`,
  `unreadable`, `terminals`, `selected`, `shown`), `detail`
  (the worktree whose files show, or null: `path`, `gone`, `reading`,
  `read`, `problem`, `unreadable`, `compared_with`, `layout`, `tree` (each `path`, `name`,
  `folder`, `expanded`, `depth`, `mark`, `changed`, or a `note`, or
  `more` with its `folder`), `file`,
  `diff` (`path`, `change`, `added`, `removed`, `binary`, `hunks`,
  `rows`, `lines`) or `text` (`path`, `state`, `error`, `lines`, `notes`,
  `top`)) and `dialog` (Clean up's, or null: `path`, `name`, `question`,
  `lines`, `branch`, `delete_branch`, `button`, `default` (`remove` or
  `cancel`), `said`, `removing`, `ready`: whether its first button takes
  a press now); `detail.compared_with` says what the daemon compared
  the worktree with, which its diff starts from (`with`: `merge-base`
  with `branch` and `commit`, `head` or `nothing`; null for one git
  couldn't read), and
  `dialog.button` is `Checking…` while the dialog waits for its list.
  Forwards (M8f): each `panes[].bar.ports[]` (`port`, `local`: where its
  forward listens here when that differs, else null, `text`: `3000 ↗` or
  `3000 → 3001 ↗`, `in_menu`: whether it is in `+N`'s menu rather than
  drawn), `panes[].bar.more_ports` (`+2`, or null), `ports` among
  `panes[].bar.dropped`; and `forwards`: `told` (whether this device's
  daemon has told them yet), `list` (each forward it holds: `machine`
  (its id), `machine_name`, `port`, `local`, `listening`, `text`
  (`3000 → localhost:3001`)) and `said` (what each card said last of a
  forward: `machine`, `machine_name`, `text`, `refused`).
  `{"cmd": "state", "texts": true}` adds, in a harness build only,
  `texts`: every text drawn, with its words, where they came `from`
  (`message` with its name and values, `theirs` or `as_sent`),
  its rectangle, whether it was `cut` and whether a `tooltip` has the rest.
  Each of `buttons` has the name of its `message`, the same in every language.
  `{"cmd": "state", "styles": true}` adds each pane's drawn rows as runs
  of one style (text, cells, colours, attributes, underline and its
  colour).
- `{"cmd": "do", "command": "pane.split-right", "args": []}`: the command
  ids are `jump`, `tab.new`, `session.new`, `tab.select-1`…`9`,
  `tab.next`, `tab.previous`, `pane.split-right`, `pane.split-down`,
  `pane.next`, `pane.previous`, `pane.close`, `terminal.end`,
  `drive.take-or-hand-back`, `edit.copy`, `edit.paste`,
  `edit.select-all`, `echo.selection`,
  `sidebar.toggle`, `settings.open`,
  `session.open <session id> [machine]` and `theme.switch <dark | light | system |
  a theme's file name>` (written to `settings.toml`, applied once
  it is); `language.edit` ("Languages"); `machine.star <machine>`, `machine.collapse <machine>`,
  `machine.remove <machine>` (asks first; any machine: one that refuses
  this home with the sidebar's question, a connected one that only shares sessions refused saying to leave it, one
  that only shares sessions and isn't connected with the card's "Stop
  reaching…", any other with the card's "Remove…" question, over the
  panes), `machine.rename <machine> <name>` (sent by its fingerprint; a
  refusal comes in the footer, or on its card), `settings.machines` (the
  settings tab on Machines), `agents.view` (the Agents view), `session.leave
  <machine> <session id>` (asks first) and `machine.connect` (a machine by
  its name or id, its fingerprint); `pairing.open`, `connect.pair
  <machine nearby>`, `connect.answer yes|no`, `connect.look-again`,
  `connect.install <ssh address> [name]` and `connect.add-key <key>
  <address> [name]` (Connect a machine); `agent.favourite <catalog
  id | most-used>` (written to `settings.toml` as `agent`,
  applied once it is); `snippet.run <id>` and `snippet.create`
  ("Snippets"); `worktrees.open [machine]` and
  `worktrees.clean-up [path]`; `forward.open <machine> [port]` (with a
  port, asks this device's daemon for the forward and opens no page; with
  only the machine, its card's port field, Settings → Machines opening
  only for a card that takes one, never for this machine or one shared
  with this home) and `forward.stop <machine>
  <port>`, a refusal said in the footer. A command that can't run
  says why and changes nothing.
- `{"cmd": "shot", "path": "/abs/file.png", "pane": "p2"}`: the window, or
  one shown pane, drawn offscreen into a wgpu texture with the window's
  own drawing code, written as a PNG to `path` (by default
  `YORI_APP_HOME/shots/`); the reply gives the path, size and time taken.
- `{"cmd": "input", "events": [...]}`, each event one of:
  `{"type": "key", "key": "cmd-d"}` (a key as `keys.toml` writes it; as
  the OS would send it: `"code"` the physical key by its W3C name
  when it isn't the chord's, `"text"` what the layout typed, `"unshifted"`,
  `"right": ["alt"]` for right-hand modifiers, `"super": true` for the
  Super key off the Mac, `"locks": ["caps", "num"]` for the lock keys,
  `"dead": true`, and `"action"` `press`, `repeat` or `release`; a
  keypad key with Num Lock off by its other key's code, `NumpadEnd`), `{"type": "text", "text":
  "ls\n"}` (each character a key press on a US layout; `\n` is Enter),
  `{"type": "ime", "preedit": "にほ"}` and `{"type": "ime", "commit":
  "日本"}` (an input method's events; an empty preedit ends a
  composition), `{"type": "pointer", "action": "down" | "up" | "move" |
  "click" | "double-click" | "triple-click", "x": 10, "y": 20}` (logical
  pixels; `"button"` `left`, `middle` or `right`, and `"mods":
  ["shift"]`; the pointer moves there first, but a press or release
  where it already is moves nothing, as the OS says those with no
  motion of their own), `{"type": "scroll", "x": 10, "y": 20, "rows": -3}`
  (the wheel or trackpad over the pane there, by rows, up negative, and
  `"mods": ["shift"]` for Shift+wheel), and
  `{"type": "focus", "focused": true}` (the window gaining focus, which
  reaches the daemon again if it couldn't be, and reads the config
  folder again; the session list is always current), `{"type": "appearance",
  "dark": false}` (the OS's appearance changing, which `theme =
  "system"` follows), and `{"type": "notification", "action":
  "click", "id": 3}` (the person clicking the app's notification of that
  number in `state`'s `notifications`), and `{"type": "files", "action":
  "over" | "leave" | "drop", "x": 10, "y": 20, "paths": ["/tmp/a.txt"]}`
  (files dragged from the system over that point, taken away again, or let go
  there together; `leave` needs neither a point nor paths).
- `{"cmd": "raise", "token": "…"}`: the front window comes forward, by the
  activation token if there is one; counted in `state`'s `raises`, the window
  in `raised`.
- `{"cmd": "quit"}`: what closing the window does (the layout is saved;
  every terminal keeps running); like it, it waits for the answer about a
  snippet not saved yet.
- `{"cmd": "hold-listing", "machine": "studio"}` and `{"cmd":
  "take-listing", "machine": "studio"}` (a machine by name or id), for
  tests only: hold keeps that machine's listings aside, the latest one
  heard waiting and nothing of it taken in; take takes in the latest and
  holds no more. Refused, saying it is for tests, by an app not started by
  a test (`YORI_TEST_STARTED` unset).
