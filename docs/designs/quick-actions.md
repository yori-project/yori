# Design T5v.1 to T5v.4: Customisable quick actions

Gate: [M5v](../gates/M5v.md) · Status: **Built** (2026-12-24)

A quick action is defined once in `actions.toml` and placed on sidebar rows,
pane bars and the `+` menu. The app does all of it: no daemon, protocol or
`yori-client` change. One function decides whether an action can run where it
is placed, and every surface, Settings and the run itself ask it. The daemon
still decides every write and every start (D27).

The ten things the gate didn't settle are under
[Questions for the owner](#questions-for-the-owner), each answered A by the
owner on 2026-12-24. The text marks where each applies as (question *n*).

| Task | Builds | Questions |
|---|---|---|
| T5v.1 | The model, `actions.toml`, the splicing writer, the icon loader, the glyphs and tints | 9 |
| T5v.2 | Sidebar rows and their `···` popover, the `+` menu, running in a new terminal | 1, 2, 4, 6 |
| T5v.3 | The pane bar's track, its `⚡` popover, sending to a pane, toggles | 1, 2, 4, 5 |
| T5v.4 | Settings → Quick actions, Jump anywhere, `quick_action.run` | 3, 7, 8, 10 |

## Promises

1. With no `actions.toml`, the pane bar is as it is today, the `+` menu
   gains only its footer row, and the sidebar rows keep their buttons and
   order. One difference follows from Q10: a default that can't run (no agent
   installed, no usable editor) is dimmed and says why, where today it isn't
   drawn. No scenario or smoke check asserts such a button absent: S-056
   (`pins.rs`) waits for the agent's and editor's buttons by the names they
   have when ready, S-149 (`pin_files.rs`) uses only "New terminal", and
   `agents.rs` none of a pin's. So those stay as they are and must pass
   unchanged; a dimmed button has a name of its own, never the ready one.
   S-208 checks the dimmed one.
2. An action does what its definition says, or nothing and says why. It never
   runs another target instead, and it never disappears because it can't run.
   Only its own `machines` list hides it.
3. A snippet action holds the snippet's id, never its command. It runs what
   the snippet says at the press.
4. Sending to a pane keeps every rule of [snippets](snippets.md): the whole
   command and one Enter as one input, or nothing.
5. A snippet with no command, or that is gone, never opens a terminal.
6. While someone else drives, or for a Viewer, only what types into the pane
   is dimmed for that reason. The daemon refuses the write whatever the app
   drew.
7. No action installs, approves, unblocks or grants anything to an extension.
8. A press meant for one action never runs another: not after a reload moved
   the rows, not from a held key's repeat, not from a double-click's second
   press.
9. A write changes only the entry and lists it is about. Comments, unknown
   fields and unknown kinds stay byte for byte. It never lands over a change
   the person hasn't seen, nor over a file that can't be read.
10. One bad entry costs only itself, and a broken file costs nothing already
    loaded.
11. "Saved" is said only once the file is on disk, and a draft is never
    dropped without asking.
12. An icon file outside `model::icon`'s bounds is never drawn, and says why.
    Adding one never overwrites a file.

## State

| What | Where | Written by | Bound, and when it goes |
|---|---|---|---|
| Actions and surface lists | `actions.toml` in the config folder | the config thread | 1 MiB, 64 actions, 12 entries a list |
| The same, as last read | memory: the config thread, `Workspace::quick_actions` | each read of the folder | as the file; kept while the file is broken |
| The person's icons | `icons/actions/` in the config folder | the person, "Add SVG / PNG…" | each file as `model::icon`; how many: question 9 |
| The same, parsed | memory, by name and content hash | the config thread | as the files; a file gone or changed is dropped |
| The draft: what the form says, what it started from | memory, one for the app | the form | goes with the form; a new action's once created, or discarded on a yes |
| The steps to undo and redo | memory, one list for the app | each edit written | the last 100; this run |
| The write under way, and what waits for it | memory | each edit | one at a time |
| The surface shown in Settings, the row the keys are on | memory | Settings | this run |
| The open popover: its row or pane, the action selected | memory, one for each window | a press on `···` or `⚡` | until it closes |

Nothing goes in `layout.json`, but for the count of agent starts kept there
today, which agent actions add to.

### The file

```toml
[[action]]
id = "4f2c91d077aba91e"
label = "Run quick checks"
kind = "snippet"
snippet = "9b1e0c55d2f7a830"
in_pane = "send"          # send | split-right | split-down | new-tab
icon = "beaker"           # a bundled glyph, or a file: "deploy.svg"
tint = "lime"
machines = ["macbook"]    # left out: every machine

[surfaces]
pane_bar = ["4f2c91d077aba91e"]
new_tab_menu = []
show_detected_agents = true

[surfaces.sidebar]
pin = ["builtin:open-editor", "builtin:new-terminal", "builtin:favourite-agent"]
folder = ["builtin:pin-toggle", "builtin:new-terminal", "builtin:copy-path"]
file = ["builtin:copy-path"]
```

The three sidebar lists above are the defaults. The other two default to
`[]`.

**An action**

- `id`: 16 hex digits from the system's random source. Any id of 1 to 64
  letters, digits, `-` and `_` is taken. As with snippets, an entry whose id
  is missing, unusable or already taken loads under `~` and a hash of what it
  says, until the app edits it and gives it one. Such an entry can be run and
  edited but not placed, since a list names actions by id.
- `label`: required; a snippet name's rules (200 characters, no control or
  direction characters). Two actions may share one: the id tells them apart.
- `kind` and its target field:

  | `kind` | Field | Takes |
  |---|---|---|
  | `snippet` | `snippet` | a snippet's id |
  | `agent` | `agent` | a catalog id, or `favourite` |
  | `panel` | `panel` | `changes`, `worktrees`, `history`, `chat`, `agents`, `settings`, `folders` |
  | `extension` | `extension` | a repository, `owner/name` |
  | `builtin` | `builtin` | `new-terminal`, `open-editor`, `copy-path`, `pin-toggle`, `split-down`, `keep-terminal`, `find` |

- `in_pane`: a snippet's; `send` when left out. For agents: question 5.
- `icon`, `tint`: a snippet's only; `bolt` and `lime` when left out. Ignored
  on other kinds, and kept in the file.
- `machines`: names of machines, each compared whole with `MachineView::name`,
  letter case aside (as snippet names are). This machine's is its own name, as
  its daemon gives it (`laptop`), not the "This machine" its row says, which
  matches nothing. Two machines of one name both match. An empty list is a
  problem, since the action could never show.

**A surface list**

- Drawn left to right, or top to bottom.
- An entry is an action's id or `builtin:<name>`: the seven built-ins above,
  and `builtin:favourite-agent`, which is the `agent` kind with `favourite`.
  An id can't hold a colon, so the two never clash.
- A list left out is the default. `[]` is none.

**What can't be used.** Each is reported with its line, and nothing is
removed from the file:

| Found | What happens |
|---|---|
| Not TOML, unreadable, over 1 MiB, or a link to nothing | one problem; the last actions and lists stay |
| No file | no actions, the defaults, no problem |
| An unknown `kind`, or an unknown value for a target or `in_pane` | that action isn't loaded; its places are skipped |
| An unknown `icon` or `tint` | the action loads with `bolt` or `lime` |
| An action past the 64th | not loaded |
| A list entry past the 12th, repeated, or naming nothing | not drawn |
| A list that isn't a list of text | that surface keeps what it last had |

An unknown `in_pane` drops the action rather than falling back to `send`: a
newer version's meaning must not become typing into a pane.

New files are 0600 on Unix. One already there keeps its permissions.

### Icons

- **The 16 glyphs** are drawn in code, as the window's own icons are, so they
  are ours (D12) and sharp at every scale.
- **Tints** are names for theme colours, so each theme gives its own, light
  ones too:

  | Tint | Theme colour | Tint | Theme colour |
  |---|---|---|---|
  | `lime` | `accent` | `amber` | `warning` |
  | `green` | `running` | `coral` | `needs_you` |
  | `blue` | `blue`, new | `neutral` | `secondary` |
  | `purple` | `purple`, new | | |

  The new two are the shipped palettes' own: `#5AA9FF` and `#C9A0FF` in Yori
  Dark, `#2F6FC2` and `#8A4FC2` in Yori Light. A theme file without them gets
  Yori Dark's, as for any colour it leaves out.
- **The person's files** are named in `icon` by file name. A name has 1 to 64
  letters, digits, spaces, `-`, `_` and `.`, doesn't start with a dot, and
  ends in `.svg` or `.png`, so it can't leave the folder. They are drawn in
  their own colours; `tint` doesn't apply.
- **Read** on the config thread with the folder: opened without waiting,
  regular files only, one byte past `model::icon`'s limit at most, then
  `Icon::parse`. The atlas key is `own/actions/<name>@<hash>`, so a changed
  file is drawn anew and can't clash with a program's own mark.
- **Automatic icons**: an agent's catalog mark (with the person's
  `icons/<catalog-id>` file, as today), a panel's or built-in's glyph. An
  extension gives the app no mark, only its name and repository, so its mark
  is the first letter of its name on a square, as the mockups draw it.

## Messages

Nothing between processes changes. Within the app:

- `Notice::Loaded` gains the actions, the lists and the parsed icons.
- `Request::QuickActions(change)` to the config thread, answered by
  `Notice::QuickActionsChanged(result)`, always after the `Loaded` that shows
  it. The changes, each carrying what the person last saw:

  | Change | Carries |
  |---|---|
  | `Edit` | the actions and lists before and after, and the ids given to hand-written entries it names: what differs between the two is written, as one |
  | `Reset` | one list before; its key is removed |

- `Request::AddIcon(path)`, answered with the file's name in `icons/actions/`
  or why it was refused.
- The watcher also watches `icons/actions/`, which is made at start as
  `themes/` is, and on macOS each file in it.
- `quick_action.run <id>` runs a user's action, or a `builtin:` one, as Jump
  anywhere would. It needs its id, so Jump anywhere lists the actions and not
  the command.
- `state` gains `quick_actions`: the actions, each surface's resolved buttons
  with why any is dimmed, the open popover, and the form. The scenarios read
  it.

## Transitions

### Whether an action can run

`availability(action, place)` answers *ready*, *dimmed* with a reason, or
*hidden* (the machine isn't in `machines`). It is pure, and is asked when
drawing and again at the press. A press on something dimmed says the reason
and does nothing else.

A place offers some of these:

| Place | Machine | Folder | File | Pane |
|---|---|---|---|---|
| Pin row | the pin's | the pin's | | |
| Folder row | the tree's | the row's | | |
| File row | the tree's | the one holding it | the row's | |
| Pane bar | the pane's | the pane's | | that pane |
| `+` menu, Jump anywhere, `quick_action.run` | the focused pane's, else the starred one | the focused pane's, else home | | the focused one |

A target needs some of these. One the place can't offer isn't offered for
that surface in Settings; placed there by hand, it is dimmed and reported
(question 4):

| Target | Needs | Does |
|---|---|---|
| snippet, `send` | a terminal pane | the snippets' run, on that pane |
| snippet otherwise, or on a row or the `+` menu | machine, folder | a new terminal, below |
| agent | machine, folder | starts it as the pin's button and the `+` menu do today, conversation ids and start counts included |
| `changes` | machine, folder | the changes view of that folder's repository |
| `worktrees`, `folders` | machine | that machine's |
| `history`, `chat` | a pane in a session | that session's |
| `agents`, `settings`, extension | nothing | in this window |
| `new-terminal` | machine, folder | a new tab there |
| `open-editor`, `copy-path` | folder or file | that one |
| `pin-toggle` | folder | pins or unpins it |
| `split-down`, `keep-terminal`, `find` | a pane | that pane |

Why it is dimmed, the first that holds:

| Check | Says |
|---|---|
| The snippet is gone | "Snippet '…' not found" |
| The place can't offer what it needs | "works in a terminal's pane only", or as fits |
| This build has no extensions | "Extensions is unavailable in this build" |
| It needs the machine, which isn't answering, is offline or was removed | the machine's own note |
| The agent isn't installed there, or the look isn't back | "not installed"; "looking for agents on build…" |
| It opens a tab or split, and this person is a Viewer | "viewers can't change this session" |
| It sends, and this person is a Viewer | "viewers can't drive" |
| It sends, and someone else drives | "kai drives — ask or take control to send" |
| It sends, and the pane takes no keys | the pane's status |

- With nobody driving, sending is ready for anyone who may drive, and takes
  the terminal as a first key does (D26).
- Driving never dims a panel or an extension. A panel can still be dimmed for
  its own reason: changes, worktrees and history are an Owner's to read, so
  in a session on someone else's machine they say so. "View-only panels stay
  enabled" (Q8) therefore shows for an Owner watching someone drive their own
  machine, which is how S-212 checks it.
- `favourite` is the glossary's favourite agent: where the one picked isn't
  installed, the most used there, its tooltip saying so. That is its meaning,
  not a fallback to another target. It is "not installed" only where no agent
  is.
- Two things are checked at the press and not drawn, as snippets do: several
  lines or a tab without bracketed paste, and a paste still being sent. The
  first changes with every program, and the button would flicker.
- Extensions are never dimmed for not being installed, approved or allowed.
  Pressing one goes where that is explained.

### Pressing one

1. The press names the action by id and place, never by position.
2. A double-click's second press on the same button does nothing. In a menu
   Enter and digits act on a press, never on a repeat.
3. A pane bar's button focuses its pane first, as its other buttons do. A
   row's doesn't move the focus.
4. The action is found again and `availability` asked again. Gone, changed to
   dimmed or hidden: nothing runs, and the reason is said.
5. It runs. A refusal further on (no room to split, too many tabs) is said as
   it is today.

### A snippet in a new terminal

1. Find the snippet. Gone: refused, nothing opened.
2. Find the machine's login shell, as its look found it. On a machine this
   home owns with no look back, refused ("which shell build uses isn't known
   yet") and a look is asked for. On one it doesn't own: `/bin/sh`, the tooltip
   saying so (question 2).
3. The command line is `<shell> -l -i -c <command>` for a POSIX shell,
   `fish -l -c <command>`, and `/bin/sh -l -c <command>` for any other shell
   and on a machine shared with you (question 1). So the command finds what a
   new terminal has: zsh reads `.zshrc`; bash, a login shell, reads
   `.bash_profile`, and `.bashrc` only where that sources it. The command is
   one argument, never joined into a script, so nothing in it
   is quoted or expanded by the app. It sits beside `start_argv` and shares
   its choice of shell.
4. Open it: a row's in the session named after its folder, else a new one, as
   a pin's agent is; the `+` menu's and `new-tab` in the focused pane's
   session after the tab shown; a split beside the pane. `split` gains the
   program to run and keeps its checks, made before anything opens.

When the command ends, the pane stays with its output and exit code. After a
reboot a kept terminal comes back as a plain shell: the command is never run
again.

### Extensions

- **From a pane bar**, the button toggles. Running and shown beside the panes
  in this window: hidden, still running, its draft kept, as the side panel's
  own Hide does. Otherwise it opens, as below.
- **From a sidebar row, the `+` menu or Jump anywhere** (and
  `quick_action.run`), it always opens or comes to the front, and never hides:
  these don't show whether it is open, so hiding would surprise.
- **Opening** is `extensions.open <repository>`, unchanged. Running but hidden
  comes back; installed goes to its page and review; not installed or blocked
  stops at its page. Replacing a running one asks as it does today.

Hiding belongs to the pane bar's button. `extensions.open` still only opens.

### Sidebar rows

- Hidden actions leave the list first. Then the cap is 4, or 3 when the
  sidebar is drawn under 220 px. Up to the cap, all are inline. Over it, the
  first cap − 1 are, then `···`.
- Buttons are 22 × 22 with a 2 px gap, as now. The pin's pushpin stays at the
  left. "missing" still shows on a missing pin that isn't hovered.
- The `···` popover lists the rest, then "Customise sidebar actions…", which
  opens Settings on that row's surface. Its row stays lit while it is open.
- The favourite agent's first-use picker is kept by pin today. It is kept by
  machine and folder instead, so a folder row can ask too.
- Groups of pins keep their buttons as they are.

### The pane bar

- The quick actions are the leftmost on the track, then a 1 px divider in
  `ui.border`, then helper shells, chat and the rest as today. With none
  there is no divider.
- The order in which pieces drop becomes: bell, cropped, folder, diff,
  **quick actions inline**, members, ports, branch, invite,
  **quick actions menu**, zoom, split. When the inline piece drops, the menu
  piece takes its place and its width is counted from then on. `fit` learns
  that one rule: a piece may leave a narrower one behind.
- Lit in the soft accent, as Zoom is: an extension shown in this window, the
  chat panel open on that session, the machine's folders shown. The other
  panels are tabs: pressing goes to the open one and never closes it.
- `⚡` is lit while its popover is open. Dimmed actions are listed there too.

### The `+` menu

- With no action placed: as today, then a divider and "Customise quick
  actions…".
- Otherwise: `QUICK ACTIONS · <MACHINE>`, a divider, `NEW TAB`, a divider and
  the footer. If every action placed is hidden on this machine, the first
  section is left out.
- Numbers run down both sections to 9, skipping Terminal, which keeps ⌘T, and
  anything dimmed. A digit picks the row that shows it.
- Kind hints are "snippet", "agent", "panel", "ext" and "built-in"; "local
  ext" on another machine; "not installed" in place of a number.
- `show_detected_agents = false` leaves out the agents and the notes about
  looking for them. Terminal always stays.
- Arrows move over every row, the footer too. Enter on a dimmed one says why
  and leaves the menu open. Which row starts selected: question 6.

### Menus while things change

The `+` menu and both popovers keep their selection by what the row is, not
where it is. After a reload the same row stays selected. If it went, or says
something else, nothing is selected until the person moves, and Enter does
nothing. A popover closes when its row or pane goes, or when there is room
again for all its actions inline. One menu is open at a time in a window, and
their keys never reach a program.

### Jump anywhere

- User-defined actions form a group of their own, "Quick actions", after
  Snippets and before Commands, with the same share of the results. Built-ins
  aren't listed: their commands are already.
- A dimmed action is listed with its reason, and picking it keeps Jump
  anywhere open and says it. One hidden on the focused pane's machine isn't
  listed.
- A snippet action shows the snippet's preview. As with a snippet, when what
  it would run changes, nothing stays selected.

### Settings

- `Section::QuickActions`, named "Quick actions", with the bolt, comes after
  Snippets. The header names `actions.toml`.
- The six surfaces are a segmented switch. "Customise…" rows open the one they
  belong to.
- **The preview** is a slice of a window: sidebar, top bar and a pane, quiet,
  with the surface being edited lit and drawn by the same functions as the
  real one. Hovering a group in it opens its dropdown, and what wouldn't fit
  folds as it will. Hovering a row in the list marks its button. While
  something is dragged, the preview shows the surface as it would be, let go
  now.
- **The list** has one tile for each entry of the surface. A group is open:
  its entries stand under it, indented in a darker well along a line of its
  tint, with "Add an action" last. Closed, it shows their icons in a row.
  Open and closed is kept for this run. A row's grip and its `···` show on
  hover; `···` has what the keys and the panel do too.
- **The panel** beside the list, over it where the pane is narrow, shows what
  can be added, by kind and searched, until an entry is selected. What a
  surface can't take is dimmed and says why. For an entry it has the name,
  what it does, where it runs, icon and tint (snippets and groups; the others
  use their own mark), the surfaces it shows on, "Only on", and move out,
  ungroup, remove or delete. An action on other surfaces too says "Also on
  …", under the surfaces, so picking one moves none of them: a group is one
  group wherever it is placed.
- **An edit is written at once**, and undone with ⌘Z (Ctrl+Z), redone with
  ⇧⌘Z (Ctrl+Shift+Z, Ctrl+Y), or by the Undo beside what was just said. An
  edit made while one is written waits its turn and is worked out against the
  file as it is then. Typing a name is one step. Undo is a write like any
  other: it is refused over a change the person hasn't seen. The steps are
  kept for this run, for all windows.
- Undoing a delete puts the action back last in the file, without the
  comments that were in its entry, and in its old place on every surface and
  in every group.
- **A new action** alone has Create and Cancel: nothing is written before
  Create. "New group" makes an empty group at once, its name selected.
- Editing one of the app's own entries (a panel, a snippet placed as it is)
  makes an action of the person's own in its place.
- A list left out of the file is written out in full, defaults and all, the
  first time it changes. "Reset" removes it from the file; the actions stay.
- Remove takes an entry off the surface or out of the group. "Delete
  everywhere…" asks first, naming the surfaces and groups it leaves.

**Dragging.** A press that moves 4 px lifts a row, or something in the panel.
Where it goes is judged against the list as drawn, which never moves under
the pointer:

| Let go | It |
|---|---|
| Between two entries, or on a row's top or bottom quarter | goes there |
| Among a group's entries, or on an open group's head | goes into the group, there |
| On a closed group | goes in last; after 0.55 s there the group opens |
| On the middle of an entry that isn't a group | makes a group of the two, there, open and its name selected |
| On the panel, which says "Drop to remove" | leaves the surface or group |
| Anywhere else, or Escape | goes back |

A group goes between entries only, so never into a group. A refused place is
marked red with its reason: the group has it already, it is full, there can
be no more actions, or it acts on a terminal's pane and the place is a sidebar
row. The words beside the pointer say what letting go does ("Into Tools,
after Changes"). At the page's top and foot, the page scrolls.

**Keys.** ↑ and ↓ walk the list, ← and → close and open a group, Enter edits,
Delete removes, and ⌥↑ and ⌥↓ move an entry one step, into and out of open
groups on the way. Escape ends the innermost thing: a drag, a menu, the panel.

**The draft** follows the snippets' table of transitions: leaving, quitting,
a write under way, a failed write, the question's window, held keys, pastes
and input methods. Only a new action not yet created is unsaved, so only it is
asked about. That rule lives in `workspace/snippets/leaving.rs`: it is the
settings draft's, holding either a snippet or a quick action, so there is one
draft, one question and one owner of the rule. The snippets' scenarios (S-185
to S-194) must pass unchanged.

### Writing `actions.toml`

As `snippets.toml`, on the config thread:

1. Read the file again. Unreadable or not TOML: refused.
2. Compare the entry, and each list the change touches, with what the person
   last saw. Different: refused as changed on disk.
3. Splice the file's text at `toml_edit`'s positions. Snippets found that
   writing the parsed document out again changes CRLF files, so it is used to
   find places, not to print the file. In a list, reordering puts the known
   entries in their new order into the places they held; adding goes after the
   last; removing takes the entry and its comma. Comments and entries this
   version doesn't know keep their places.
4. Parse the result. Unless it holds exactly what was meant, and every other
   entry and list as before, it is refused, saying to edit by hand. So is one
   over 1 MiB.
5. **Write** a new file beside it, synced, renamed over it.
6. Read the folder again, tell every window, then say how it went.

### Adding an icon

1. The person picks a file in the system's chooser (question 3).
2. The config thread opens it with `O_NONBLOCK | O_NOCTTY`, and reads only
   what the open file's metadata says is a regular file: never a FIFO, device
   or folder. It reads within the bounds and parses it. Refused: the form says
   why, and nothing is copied.
3. Its name is made to follow the rule above. If a file there has the same
   bytes, that one is used. If the name is taken by other bytes, `-2`, `-3`
   and so on is added.
4. **Write** a new file beside it, synced, then `hard_link` it to its name and
   remove the first. A link fails where the name is taken, so one that
   appeared meanwhile is kept and the next number is tried. A plain rename
   would write over it on Unix, so it is never used. Where the disk has no
   hard links, the name is made with `create_new`, which fails the same way,
   and written and synced there; a failed write removes it.
5. The form picks it: written at once, or with a new action's Create.

A file dropped into the folder by hand appears under "Your icons" at the next
read; one out of bounds is listed as a problem.

## How it fails

- **Killed at a write**: the old file or the new one, whole. An icon copied
  for a draft never saved stays in the folder, unused and listed. Without hard
  links an icon can be cut short: it is out of bounds, so not drawn, and says
  so.
- **The disk fails a write**: the file is as it was, the draft or order stays
  and says why.
- **Two changes at once**: one between steps 1 and 5 of a write is
  overwritten, as with `settings.toml` and `snippets.toml`.
- **The file changes under an open form**: the lists and surfaces follow, the
  draft stays, and what it says is refused.
- **Several windows**: they share one model, so all redraw from one read.
- **A snippet is edited between the look and the press**: the new command
  runs (promise 3). A menu or Jump anywhere with it selected drops the
  selection instead.
- **The driver changes between the look and the press**: the daemon refuses
  the input and the pane says so, as for typed keys. Nothing is sent again.
- **The machine goes quiet just after the check**: a sent snippet waits in the
  connection, as typed keys do, and runs if that connection comes back (M5u's
  question 2). A start that fails says so in its pane.
- **The daemon hands over**: the pane is reconnecting, so sending is dimmed.
- **An icon in use is deleted or broken**: `bolt` in the action's tint, and a
  problem. The action still runs.
- **A machine is renamed**: a `machines` list with its old name hides the
  action there. Settings shows the names on the row, and marks any that no
  machine has.
- **A hostile `actions.toml`** (copied from someone): text only. Nothing runs
  without a press, tooltips show the command with direction characters made
  visible, an extension still goes through its own review, and an icon is
  bounded before it is decoded.
- **A hostile daemon** gets the command the person chose to run there, as with
  a snippet today.
- **An older app** ignores the file. A newer one's fields and kinds survive
  this one's edits.

Said in the docs: a command run in a new terminal is an argument of its shell,
so other accounts on that machine can see it in the process list, and the
session's members see it as the terminal's command. One sent to a pane isn't
on the process list. Neither is a place for secrets.

Not covered: an OS session end or a kill of the app doesn't ask about a draft.
On macOS, ⌘Q is redirected to `UserEvent::QuitAsked` (`ui/platform/quit.rs`)
and goes through the same shared draft quit check (`may_quit()`) as closing
the last window.

## The gate's answers

| Answer | Where it is met | Proven by |
|---|---|---|
| Q1 scope and word | promises; the glossary entry is already in `product.md` | vocabulary check |
| Q2 file, ids, bounds | The file; Writing `actions.toml` | S-207, unit tests |
| Q3 five kinds | The file; Whether an action can run | S-207, S-210, S-211, S-214 |
| Q4 sidebar, cap, overflow | Sidebar rows | S-208 |
| Q5 editable defaults | The file; promise 1; Reset | S-208 |
| Q6 pane bar | The pane bar | S-209 |
| Q7 `+` menu | The `+` menu | S-210 |
| Q8 snippet on a pane | Whether an action can run | S-211, S-212 |
| Q9 new terminal | A snippet in a new terminal | S-208, S-210 |
| Q10 unavailable | Whether an action can run; Extensions | S-212, S-213, S-214 |
| Q11 icons | Icons; Adding an icon | S-215 |
| Q12 Settings, Jump anywhere | Settings; Jump anywhere | S-215, S-216, S-218 |
| Q13 Quick action groups | Quick action groups; Settings | S-217, S-218, unit tests |

Where the mockups differ, the gate is followed: the switch has Sidebar ·
Files, and the driving tooltip uses Q8's words.

## Quick action groups (Q13)

A **group** is a 6th quick action kind (`kind = "group"`) in `[[action]]`:

```toml
[[action]]
id = "agents-group"
label = "Agents"
kind = "group"
icon = "star"
tint = "purple"
items = ["claude-id", "codex-id", "builtin:new-terminal"]
```

- **Flat 1-level nesting:** `items` lists up to `MAX_PLACED` (12) non-group
  action IDs or `builtin:*` entries with no duplicates. A reference to itself
  or another group is reported and left out. Deleting a member action removes
  it from any group's `items` (and names those groups in the delete prompt);
  a group left with `items = []` stays readable in `actions.toml` and draws
  dimmed ("Group has no actions") until edited.
- **Icon & tint:** Groups use the same bundled glyph + tint / custom SVG/PNG
  icon picker as snippets.
- **Pane bars and sidebar rows:** A group button shows a subtle `▾` caret
  (`34×26` on a pane bar, `22×22` with a corner caret on a sidebar row).
  Hovering opens its vertical dropdown immediately (`pinned = false`) with an
  invisible hover bridge spanning the gap between the button and the card so
  moving down into the list never closes it (and on a sidebar row, keeping the
  row's buttons visible). Hover-open dropdowns do not place a full-screen
  blocking hit area, so sliding straight to an adjacent button or group
  switches cleanly in one motion. Clicking the trigger pins the dropdown open
  (`pinned = true`) for keyboard navigation (`↑`/`↓`/`Enter`/`Esc`).
- **Inside `+`, `⚡`, and `···` menus:** A group row shows `›` (and skips
  `1–9` keys in the `+` menu). Hovering the row (or pressing `→` / `Enter`)
  opens a vertical flyout card beside the parent menu with a horizontal hover
  bridge; `←` or `Esc` closes the flyout and returns keyboard focus to the
  parent menu.
- **Context & safety:** Every sub-action in a group is resolved in the
  surface's context (folder, pane, machine, D26 driving rules, and M10f
  extension consent). Pane-only sub-actions dim when the group is opened from
  a sidebar row. Groups do not appear directly in Jump anywhere (`⌘K`); their
  member actions are already listed individually.

## Questions for the owner

Each is in the gate's "Open during build" under the same number. The owner
answered A to all ten (2026-12-24).

1. **`-l -c` doesn't give the full `PATH` that Q9 promises.** zsh reads
   `~/.zshrc`, and bash `~/.bashrc`, only when interactive, and that is where
   many people put `PATH`, aliases and functions. The agent look already works
   round this. Checked here with a scratch home: under `zsh -l -c`, a variable
   and an alias set in `.zshrc` are both missing; under `zsh -l -i -c`, both
   are there and the exit code is kept. So a snippet that works when sent to a
   pane could say "command not found" from the sidebar. This would change a
   locked answer.
   - **A. `-l -i -c` for POSIX shells (recommended).** The command gets what a
     new terminal gives. Whatever an rc file does in every new terminal
     happens here too, so one that replaces the shell (starting a multiplexer)
     would keep the command from running.
   - B. Keep `-l -c`, and say in Settings that `.zshrc` isn't read.
   - C. Keep `-l -c` and pass the `PATH` the look found. Aliases and functions
     are still missing.
2. **Which shell on a machine shared with you?** The look runs only on
   machines you own, so an Editor's app never learns the shell there.
   - **A. `/bin/sh -l -c` (recommended).** The rule for an unknown shell
     already, and a guest can't count on the owner's shell. The tooltip says
     so.
   - B. Dim split and new-tab snippets there. An Editor may start terminals,
     so this takes away something they are allowed.
3. **How does "+ Add SVG / PNG…" pick a file?** The app has no file chooser
   on any system.
   - **A. Each system's own chooser (recommended).** What people expect. On
     macOS it needs one more feature of a crate the app has; on Linux the
     desktop portal, on Windows the common dialog, so probably a new
     dependency, checked against D11 first. Where Linux has no portal, the
     button opens the folder instead.
   - B. The button opens `icons/actions/` in the file manager. No copying, and
     nothing says why a file is refused until it is there.
   - C. Drop a file onto the form. Hard to discover, and no use from the
     keyboard.
4. **What do targets do on rows and places that lack what they need?** Q9
   names pins and folders for new terminals, not files, and Q3 doesn't say
   where row built-ins make sense.
   - **A. The two tables above (recommended).** On a file row, terminals,
     snippets and agents use the folder holding it, and `open-editor` opens
     the file itself. On another machine the editor's remote form is written
     for folders, so there it opens the folder holding the file, and the
     tooltip says so. Pane-only actions aren't offered on rows.
   - B. File rows take only `copy-path` and `open-editor`.
5. **Where does an agent start from a pane bar?** The mockups show "Split with
   Codex", but the gate gives `in_pane` to snippets only.
   - **A. Agents take `in_pane` too: `new-tab` (the default), `split-right` or
     `split-down` (recommended).** `send` isn't valid for an agent. The
     default is what starting an agent does everywhere else.
   - B. Always a new tab.
6. **Which row is selected when the `+` menu opens?** Today Enter straight
   away opens a terminal. The mockup selects the first quick action, so the
   same keys would run a snippet.
   - **A. Terminal (recommended).** No one runs a command by habit; quick
     actions have their digits, and ↑ reaches them.
   - B. The first quick action, as drawn.
7. **What about a snippet with no id?** One written by hand has none until the
   app edits it, so an action can't refer to it.
   - **A. Choosing it gives it an id in `snippets.toml`, when the action is
     saved (recommended).** The snippet is written first. If the second write
     fails, the snippet has an id and nothing else changed.
   - B. List it dimmed: "save it once in Snippets first".
8. **How are actions added to a surface, removed and deleted?** The gate has
   reordering, the form and Reset, but no delete, and an action on no surface
   would be out of reach.
   - **A. (Recommended.)** Under the surface's rows, "Not on this surface"
     lists the other actions and the built-ins that fit, each with Add. Each
     placed row has Remove, which only unplaces it. Delete is in the form,
     asks first, names the action and says which surfaces it leaves. Add,
     Remove, reorder and Reset write at once, as settings do; while a draft is
     changed they wait for it to be saved or discarded.
   - B. The same, but everything waits for one Save.
9. **How many icon files, and how much memory?** `model::icon` bounds one
   file, but a 2048 px PNG is 16 MiB once decoded, and the folder has no
   bound.
   - **A. 64 files, as themes, and 64 MiB decoded in all (recommended).** In
     name order; those past either are listed as problems.
   - B. 64 files only: up to 1 GiB of memory.
10. **Can Settings edit `machines`?** Q10 has the filter, but Q12's form
    doesn't list it.
    - **A. Yes: "Only on", a list of this home's machines (recommended).**
      Otherwise an action hidden by it can't be explained or fixed in the app.
    - B. By hand only; Settings shows it on the row.

## Review

Round 1 (2026-12-24), by an independent reviewer: five fixes, all made, and
the design approved.

1. Two tints named colours that didn't fit them. `amber` is `warning`, `coral`
   is `needs_you`, and `blue` and `purple` have the palettes' values.
2. Adding an icon could still write over a file, since a rename does on Unix,
   and could wait on a FIFO. It links instead, and opens without waiting and
   checks what it opened.
3. An extension's toggle could hide it from places that don't show it is open.
   Only the pane bar's button hides.
4. How `machines` matches wasn't said. By name, whole, letter case aside.
5. Dimming the default pin buttons might have broken scenarios that expect
   none. None does; promise 1 says which were checked.
