# Design T5x.2: Layout files

Gate: [M5x](../gates/M5x.md) · Status: **Draft, not reviewed**

How a layout is applied, switched, kept and got away from; what happens to a
feature it has no place for; and the order of the work. Two more files belong
to this design: [layout-format.md](layout-format.md) (the file, its checks and
its schema) and [layout-blocks.md](layout-blocks.md) (what the solver and the
blocks need). Paths are in `crates/app/src` unless they start with `docs/`.

## Promises

1. **The default layout looks and works as it does now**, in every theme, but
   for the open extension's card, whose top moves down 2 px.
2. **A saved file applies by itself**, in every window that uses it, and a
   wrong one changes nothing on screen (Q8).
3. **The reset key always works**: whatever the layout, whatever is open over
   it, and whatever has the keyboard in Yori's windows (Q9).
4. **Switching ends nothing.** No terminal ends, detaches or loses its history,
   and each is resized at most once (Q13).
5. **Something with no place starts nothing.** The person is told before any
   effect, on a card, with a trace an agent can use (Q17).
6. **The card never says what a terminal shows or a file holds**, but for the
   layout's own text.
7. **No window, tab, split or drag is lost** in the move to
   `window-state.json`, by a crash in it, or by going back a version.
8. **Drags are the window's**, not the file's, until "Save to layout". A later
   edit of the same field in the file wins (Q11).
9. **Nothing about a layout leaves the device.**

## State

| What | Where | Written by | Forgotten |
|---|---|---|---|
| A person's layouts | `layouts/<name>/` in the config folder | the person; Yori when asked | by the person |
| Yori's layouts | in the app | | |
| A layout as last read, with its text's places | memory, one for each name in use | the config thread | when no window uses it |
| The layout a window shows: its name, and the last tree that worked | the window's state | applying | with the window |
| A window's layout name | `window-state.json`, its window's `layout`; absent for `yori` | the saver | with the window |
| Its changes: layout, node, field, its value, and the file's value then | the same, `layout_changes` | drags, hiding, folding, a stack's turn | when the file's value differs, or once saved to the file |
| What a `terminal` block shows | the same, `block_terminals` | picking | with the block |

At most 1,000 changes are kept for a window, the oldest going first. Yori's
own sidebar keeps its width and fold in `sidebar_width` and `sidebar_visible`,
which older versions read, and not a second time in `layout_changes`.

## Reading and applying

The config thread already reads the config folder when it changes, 40 ms after
it settles (`config.rs`). It is told which layouts are in use, at most one for
each of 8 windows (`MAX_WINDOWS`).

- **Watching.** `layouts` joins `FOLDERS`, and each folder in use is watched
  too: the watchers go one level down today (`config/watch.rs`). A system with
  no watcher reads again when a window gets the focus, as now.
- **Reading.** Names are listed; files are read only for layouts in use. One
  whose bytes haven't changed isn't parsed again.
- **Applying.** `Notice::Loaded` brings each tree or its error. A window whose
  layout has a new tree takes it, with its own changes over it. The places are
  worked out, terminals sized and the window drawn in one turn of the event
  loop.

**A wrong file.** Each window that uses it keeps its last tree and shows the
card. The card goes when it is closed or the file is mended, and comes back
only for another error. A file or folder that has gone is the same, saying so.
An error in a layout no window uses is said when someone picks it.

**At launch** the saved state is read before the config folder, so that the
layouts in use are known (now the config folder is first,
`ui/event_loop.rs`). With a wrong file, the window shows Yori's layout and the
card. It still belongs to its own layout: its name and changes stay saved, and
the moment the file is right it is shown.

*Options for launch.* A) Yori's layout (the gate's words: "none that worked"
since the launch). B) A copy of the last one that worked, kept in the app's
state (the person's window comes back, but from a file they can't see or
edit). **Built: A**, as Q8 reads.

## Switching

`layout.switch <name>`, one row for each layout in Jump anywhere, as themes
have; `layout.next`. Neither needs any block. T5x.5 adds the picker.

1. The layout is read, if no window uses it. An error is the card, and nothing
   changes.
2. The window takes the tree, with the changes kept for that layout and node.
3. Open menus and drags close; dialogs stay. The focus follows the rule in
   layout-blocks.md.
4. Places, sizes and the scene are made, once.

**At most one resize.** `relayout` pushes a size for each pane, and the app
sends the latest of each at most once a frame (`workspace/geometry.rs`), so
one turn gives one. A pane with no place in the new layout gets none, and none
on coming back if its place is the same size.

A new window takes the layout, and its changes, of the one it was opened from
(`WindowState::opened_from`).

**Dragging** changes `size` in the window's changes, live, as the sidebar's
edge does. A size from the file is applied over by a change only while the
file still holds the value it was made against. Hiding is a command,
`block.hide <id>`, and `block.show <id>` brings one back. Jump anywhere lists
both, so neither needs a block.

**"Save to layout"** (`layout.save`) writes the window's changes into its file
(layout-format.md, "Writing") and forgets them. For one of Yori's layouts
there is no file: it says to duplicate it. **"Duplicate layout"**
(`layout.duplicate <name>`) makes `layouts/<name>/` from what the window shows,
its changes in it, and shows it. Both are commands now; T5x.5 gives them
buttons.

## The reset key

Ctrl+Alt+Shift+Escape shows Yori's layout in the window that has the keyboard.
Blocks the person had hidden in *Yori's* layout come back too, or there might
be no way back. The sidebar keeps its width and fold, which can hide nothing
for good. Changes to the person's own layout stay, for when they pick it
again. The window is then on Yori's layout, at the next launch as well.

- **First of all.** It is taken at the start of `App::key` (`ui/keys.rs`),
  before dialogs, fields, an input method and a browser pane, on the press; its
  release and repeats are swallowed. A browser pane has its keys from there
  (`ui/browser_keys.rs`), so nothing gets past it. The window for reviewing a
  handover has no layout, and ignores it.
- **By the key and the modifiers held**, not by what was typed, so that a
  keyboard layout can't change it. With Super held as well it isn't the reset.
- **`keys.toml` can't take it.** On a Mac a key without ⌘ is refused already.
  Elsewhere `cmd` is Ctrl+Shift, so `cmd-alt-escape` is this key: `bind`
  (`model/keymap.rs`) must refuse it by name.
- **If the system takes the key**, Yori never sees it. So Jump anywhere has
  "Reset layout", as does the error card.

## A layout with no place for something

One table says which block each thing needs, and one function,
`place_for(need)`, is asked before anything else is done. It is asked where a
pane is made or shown (`provisional_tab`, `new_tab_after`, `split_check`,
`open_session`, `present_file`, `open_settings` and the like), not where a
command starts, so a click, a key and a notification can't differ.

| Asked for | Needs | Without it |
|---|---|---|
| New terminal, tab, split; a session | `panes` | Card. Nothing starts |
| An agent or terminal, from a row, Jump anywhere, a notification | `terminal` (picked) or `panes` | Card |
| A file, by click, key, Jump anywhere or a link | `panes` | Card |
| A file, by `yori open` or an agent | `panes` | The asker is told; no card, as the person asked for nothing |
| Settings, Machines, history, changes, worktrees, the Agents view, a browser | `panes` (each is a tab) | Card |
| Chat | `chat` | Card; its key and Jump anywhere still answer |
| Helper shells | `shells` | Card |
| An extension | `extension` | Card; it isn't started |
| Next and previous tab | `panes`, not `tabs` | With `panes` and no `tabs` they work |
| Zoom, find, copy, paste, take control | a terminal with the focus | Refused, as with no pane now |
| Showing a machine, pin or section | `files` or `machines` | Card |
| ⌘B, the sidebar | a column with `collapse` in its `head`, else the first that folds | Card |
| Add a machine, Share, Jump anywhere, the agent picker | nothing: each is a dialog | Opens |
| The new-tab menu | `panes` | Card. With `panes` and no `tabs`, opens at the panes' top |
| Rename, branch and row menus | the row or bar they open from | Not reachable; Jump anywhere lists the command |
| Someone asks to join, an extension asks for a permission, a program's question | nothing | Opens over any layout (Q7) |
| A question about a terminal not shown (end it?) | nothing | In the middle of the window |
| Who drives, who watches, the microphone, a pane's error notes | `panes` or `terminal`; the microphone's pill also `tabs` | Not drawn. Keys still work (Q7) |
| Turning on the microphone with no terminal in focus | a terminal with the focus | Refused; one that is on pauses |
| Bells, sounds, notifications, the agents' marks | nothing | Work. An agent not shown isn't seen, so it notifies |
| A refusal of what the person just did | `account` (its footer) | The small card, without a trace |
| Problems in `settings.toml`, a new build, "connecting", an update | `account` | Not drawn. In Settings and `state` |

**Refusals.** `Workspace::run` puts a refusal in the window's `message`, which
only the footer draws (`workspace/footer.rs`). `say` is also used for news.
The callers are split: `refuse`, for what the person just did, and `say`, for
the rest. With no `account` in view only the first gets a card.

### The card

> **There is nowhere to show files.** This layout has no `panes` block. Add
> one to open them.
> [Copy for agent] [Reset layout] [Close]

It is drawn over everything but a dialog, at the window's foot, and takes
neither the keyboard nor the focus. Escape closes it when nothing else is open
that Escape would close, and isn't then sent to the program. One shows at a
time, the newest; the same one again isn't stacked. It has no timer.

**Copy for agent** gives, as text:

1. What was asked, by its command or kind (`open a file`), **never its name or
   path**: a file's name can be private.
2. The error, and where it arose: the block needed, or the line, column and
   node; and the step (`reading`, `checking`, `placing`).
3. Yori's version and the system.
4. The layout's name, the path of its file, and the paths of the schema and
   the guide.
5. The file's text, whole up to 64 KiB, else the 200 lines around the error
   and a note that the rest is in the file. The gate says "text"; 4 MiB of it
   would be no use to an agent.

A layout may come from a stranger, and its text goes to an agent that can run
things. So the text comes last, in a fence longer than any in it, after a line
that says it is a file to mend and holds no instructions. That lowers the risk
and doesn't end it: the guide says to read a layout before giving it to an
agent.

## Moving the saved state

Today `layout.json` in the app's state folder holds the windows and each solo
session's tabs (`model/persist/`). An older version reads only that. If it is
missing the older version starts as on a first launch, without them.

*Options.* A) Rename it (going back loses every window and tab). B) Copy it and
leave the old one (going back gives the tabs of the day of the move). C) Write
`window-state.json`, and `layout.json` after it with the same content, as a
copy for older versions. **Recommended: C.** It is the only one that keeps
promise 7. It costs a second small write, at most once a second.

- **The content** is format 3 as now, with the new fields on each window. An
  older version carries fields it doesn't know through its own writes
  (`persist/carry.rs`), so they come back from a visit to it.
- **`window-state.json` also has `copies`**: the SHA-256 of the `layout.json`
  before this write and of the one that follows it.
- **At launch:**

| `window-state.json` | `layout.json` | Read |
|---|---|---|
| none | none | First launch |
| none | there | `layout.json`. This is the whole migration: the next save writes both |
| there | matches either of `copies`, or is gone | `window-state.json` |
| there | anything else | `layout.json`: an older version wrote it since |
| there | anything else, and can't be read | `window-state.json`; the copy is left alone and not written again |
| can't be read | any | As now: kept, never written over, and said |

- **A crash** before the first rename leaves both old. One between the two
  leaves a new file and the old copy, whose hash is the first of `copies`, so
  the new file is read. Each write is whole or not at all, as `write` is.
- **A copy that can't be written** (a full disk) is logged and tried at the
  next save. `copies` still has the last one written.
- **The end of the copy** is a later decision, for when no supported version
  reads `layout.json`. Until then the old name is still on the disk, beside
  Q3's wish that no name means two files. They are in different folders, and
  the docs say which is which.

"First launch" (the quick start) stays "neither file is there".

## The shipped layouts

| Layout | In this task | Waits |
|---|---|---|
| **Yori** | Whole | |
| **Focus** | `panes` alone | A pane bar with fewer pieces, T5x.4 |
| **Agents** | `agents`, 320 wide with an edge, and a `terminal` showing the one picked | Its pieces, T5x.4 |
| **Scene** | Not shipped yet | Its image, font and see-through terminals are T5x.3's. Shipped now it would be Yori's layout under another name |

## The order of the work

Each step is a commit, or a few, that passes on its own. Until step 10 no file
is read, and Yori's tree is the only one a person can see.

1. **The proof.** T5x.1's recorded frames and input come back from history
   (they went in 76431fa), recorded again from `main`. Shots, frame times and
   the idle check are taken.
2. The solver: `NodeId`, content anywhere, sides, stacks, floats, folded nodes.
3. `focused_pane` and `shown_panes`; `pane_area` is optional.
4. Hits and state by node: lists, then the strip, then chat, shells and the
   extension.
5. `files`, `terminal`, `empty`; `head`; the window's buttons.
6. More than one `panes`, as question 1 is answered.
7. `place_for`, `refuse` and the card.
8. The reader, the lowering, the schema and Yori's layout as a file. `yori()`
   goes once the two trees are shown equal.
9. `window-state.json`, alone in its commit.
10. Watching, applying, switching, the reset key, changes, saving and
    duplicating.
11. Focus and Agents, the guide, the scenarios and the other docs. The
    recording goes.

## How it fails

- **A crash while a layout is applied:** nothing is written by applying. The
  name is saved at the next save, so a layout that crashed Yori on being picked
  usually isn't there at the next launch. One that crashes it at launch is a
  fault in Yori. Moving its folder away gives the default, as a missing layout
  does, and the guide says so.
- **An editor that saves in two writes:** 40 ms of quiet comes first. A half
  file read all the same is an error for one turn: the last tree stays, and the
  card goes when the rest is read.
- **Two windows on one layout, one saves its changes:** the other takes the new
  file. Its own drags of the same fields are dropped, as for any edit.
- **A disk that fails:** the last tree stays, and the card says why.
- **A layout deleted while in use:** the last tree stays until the app closes.
- **The network, the daemon, an older peer:** not touched. No message is added.

**Not covered:** the web demo's branch, which changes the same files in `ui/`.

## Tests

- **S-242** an Agents-like layout: a file and a new terminal are asked for. The
  card shows, the harness's daemon counts no start, the copied text names the
  block and the layout's path, and neither the file's name nor a word from the
  terminal is in it. Then keys typed with nothing in focus reach no terminal,
  and a hidden driven terminal keeps its size.
- **S-243** only `panes`: someone else drives, nothing says so, and a request
  to join still opens.
- **S-244** a file broken while open, a relaunch, a mend; the reset key from
  each: a dialog, a field, a composing input method, a browser pane, every
  block hidden.
- **S-245** two windows, two layouts, a drag in each, a relaunch, then an edit
  of one dragged field in the file.
- **S-246** a program prints numbered lines while the layout is switched ten
  times with someone watching: no line missing, no reattach, at most one resize
  for each switch.
- **S-249** one agent in `panes` and in `terminal`, the focus moved between
  them: its size follows, and the other crops.
- **S-247 and S-248** are T5x.4's and T5x.5's. This task's part of S-248 is
  that a written file keeps every byte it didn't change.
- **The default is the same** (promise 1): the recorded frames and input at
  each step, with the extension's card the only difference, listed by item; the
  file's tree equals `yori()` for insets of 0, 3, 10 and 24; and shots
  byte for byte at the end, extension aside.
- **It runs nothing** (Q2): the schema's fields are compared with a list in the
  test, each marked as naming no program, script or address, so a new field
  can't be added without answering that.
- **The reader:** one file for each rule, with the error's line, column and
  path, and the schema's verdict beside it; every shipped layout and example in
  the design; random bytes, 100,000 brackets, 1,001 nodes, 33 levels, 4 MiB
  and one byte, a FIFO, a link inside the folder.
- **The solver:** random trees within the bounds, at sizes from 1 × 1 up: every
  number finite, no slot outside its parent, slots of a row or column never
  over each other, but for floats and `cover`.
- **The state:** every row of the launch table; a crash after each write and
  each rename; a file written by the last release's own binary, and read by it
  after this one wrote.
- **Each shipped layout narrowed step by step and widened again** (Q12) ends as
  it began.

**Measured**, before step 2 and after the last: the time to build a frame with
one window and with four and 200 sessions, and the `idle` smoke check with
`YORI_SMOKE_MEASURE`, on Yori's layout and on Agents. Also the time from a save
to its frame, and to read the largest file allowed.

## Questions for the owner

Each is in the gate's **Open during build**, rows 2 to 5.

1. **Two `panes` blocks in one window: what does each show?**
2. **How does a person turn a `stack` to its other blocks?**
3. **How does a person choose the terminal for a `terminal` block?**
4. **In a layout with both, where does an agent you pick open?**

## Review

Not reviewed yet.
