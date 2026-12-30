# Design T5x.2: Layout files

Gate: [M5x](../gates/M5x.md) · Status: **Partly built** (2026-12-29; what
is built and what is left is at the end)

A person's window is arranged from a file. This is the overview, with how a
layout is applied, switched and got away from. It is built in four parts, each
reviewed and merged alone:

| Part | What | Design | A person sees | Scenarios |
|---|---|---|---|---|
| **T5x.2a** | The saved state moves to `window-state.json` | [layout-state.md](layout-state.md) | Nothing | S-250 |
| **T5x.2b** | The solver, the focus and the blocks | [layout-blocks.md](layout-blocks.md) | Nothing, but the extension's card 2 px lower | None new; the recorded frames |
| **T5x.2c** | The format, switching, the reset key and the card | this, [layout-format.md](layout-format.md), [layout-reading.md](layout-reading.md), [layout-no-place.md](layout-no-place.md) | **Layouts**, with one `panes` at most | S-243, S-244, S-245, S-246; S-242's card |
| **T5x.2d** | More than one `panes`, `terminal`, Focus and Agents | [layout-views.md](layout-views.md) | The rest | S-242 whole, S-249 |

How it all looks, T5x.3, is in [layout-look.md](layout-look.md) and the designs
it lists. S-247 is T5x.4's and S-248 is T5x.5's. Paths are in `crates/app/src`
unless they say otherwise.

## Promises

Each part's design has its own. Those of the whole:

1. **The default layout looks and works as it does now**, in every theme, but
   for the open extension's card.
2. **A saved file applies by itself**, in every window that uses it, and a wrong
   one changes nothing on screen (Q8).
3. **The reset key works** whatever the layout is, whatever is open over it, and
   whatever has the keyboard in Yori's windows, as far as the system gives Yori
   the key (Q9).
4. **Switching ends nothing** and resizes each terminal at most once (Q13).
5. **Something with no place starts nothing** (Q17).
6. **Drags are the window's** until "Save to layout", and a later edit of the
   same field in the file wins (Q11).
7. **Nothing about a layout leaves the device**, but what the person copies.

## State

| What | Where | Written by | Forgotten |
|---|---|---|---|
| A person's layouts | `layouts/<name>/` in the config folder | the person; Yori when asked | by the person |
| Yori's layouts | in the app | | |
| A layout as last read, with its text's places | memory, for each name in use | the config thread | when no window uses it |
| The layout a window shows, and the last tree that worked | the window's state | applying | with the window |
| A window's layout name | its `layout` in `window-state.json`; none for `yori` | the saver | with the window |
| Its changes: layout, node, field, `narrow` entry, value, and the file's value then | the same, `layout_changes` | drags, hiding, folding | when the file's value differs, the node has gone from the file, or once saved to it |
| Which layouts have had their one notice (question 8) | the same file, by name | the notice | never |

At most 1,000 changes are kept for a window, those of the layout it showed
longest ago going first. Yori's own
sidebar keeps its width and fold in `sidebar_width` and `sidebar_visible`, which
older versions read, and not a second time in `layout_changes`.

## Reading and applying

The config thread reads the config folder when it changes, 40 ms after it
settles (`config.rs`). It is told which layouts are in use: at most one for each
of 8 windows (`MAX_WINDOWS`).

- **Watching.** `layouts` joins `FOLDERS`, and each folder in use is watched too:
  the watchers go one level down today (`config/watch.rs`).
- **Reading.** Names are listed; files are read only for layouts in use. One
  whose bytes haven't changed isn't parsed again.
- **Applying.** `Notice::Loaded` brings each tree or its error. A window that uses
  a new tree takes it with its own changes over it. Placing, sizing and drawing
  happen in one turn of the event loop.

**A wrong file.** Each window that uses it keeps its last tree and shows the card.
The card goes when it is closed or the file is mended, and comes back only for
another error. A file or folder that has gone is the same, saying so.

**At launch** the saved state is read before the config folder, so that the
layouts in use are known (today the config comes first, `ui/event_loop.rs`).
With a wrong file the window shows Yori's layout and the card. Its own name and
changes stay saved, and the moment the file is right it is shown. *The other
choice* was a copy of the last tree that worked, kept in the app's state: the
person's window comes back, but from a file they can't see or edit. Q8 says the
default.

## Switching

`layout.switch [name]` needs no block. A name switches directly. Without
one, **Switch layout** opens the [layout list](layout-picker.md) in Jump
anywhere. Settings → Appearance offers the same choices under Theme.

1. The layout is read, if no window uses it. An error is the card, and nothing
   changes.
2. The window takes the tree, with the changes kept for that layout and node.
3. Open menus close. Drags and dialogs stay active. The focus follows layout-blocks.md.
4. The placement is made once, and the terminals sized from it.

**At most one resize:** the app sends each pane's latest size at most once a frame
(`workspace/geometry.rs`). A pane with no place gets none, and none on coming back
at the same size.

A new window takes the layout, and its changes, of the one it was opened from
(`WindowState::opened_from`).

**Dragging** an edge changes `size` in the window's changes, live. Hiding is
`block.hide <id>`, and `block.show <id>` brings one back; Jump anywhere lists the applicable action for each id, including groups and floats.

**"Save as layout"** (`layout.save-as [name]`) writes what the window shows, the
person's changes in it, as `layouts/<name>/`, and the window shows that.
**"Duplicate layout"** (`layout.duplicate [name]`) writes the file as it is, and
the window keeps its changes over the copy. Either way nothing on screen moves,
and both work from Yori's own layout. Without a name, Jump anywhere's field takes
one. Under a name there is already, the person is asked before its file goes, so
"Save to layout" is saving under the layout's own name: its other windows then
take the new file. A name Yori keeps for its own is refused. T5x.5 gives the
buttons. Over the layout already shown, saving clears the changes the file
now contains and duplicating keeps them. Neither leaves a second copy in the saved state.

Each request carries its own id and the window's layout revision. A later
pick, reset, reload of changed contents or another save supersedes that
request for display. A completed write is reported separately if the layout
cannot be shown. The verified copy keeps scroll positions, blocks held open
and edits made since submission. Only changes incorporated into the file
are cleared. The 1,000 changes retained per window include those only a
later release can read. The oldest understood changes go first.

**A layout that hides who drives or the microphone** gets a line at the
first pick that hides them, checked after placement. The saved window
settings keep the names in `warned_layouts` across windows and launches.

## The reset key

Ctrl+Alt+Shift+Escape shows Yori's layout in the window that has the keyboard, and
at the next launch too. Blocks the person had hidden in *Yori's* layout come back,
or there might be no way back; the sidebar's width and fold stay. Changes to the
person's own layout are kept for when they pick it again. A window without tabs
stays, with the panes' empty card.

**Before the input method.** Checked in the vendored winit (`vendor/winit/src/
platform_impl`):

| System | Where a key may stop before Yori today | Can it be caught first |
|---|---|---|
| macOS | `keyDown:` gives the event to `interpretKeyEvents` first, and sends no `KeyboardInput` if the input method used it (`macos/view.rs`) | Yes: at the top of `keyDown:` |
| X11 | `process_xevent` gives it to `XFilterEvent` first and drops what that takes (`x11/event_processor.rs`) | Yes: before the filter, by the event's own key and modifiers |
| Windows | `WM_KEYDOWN` comes all the same, perhaps as a key the input method has marked | Yes: by the scan code, in `WM_KEYDOWN` and `WM_SYSKEYDOWN` |
| Wayland | The compositor may give the keyboard to the input method, which passes on what it doesn't use | **No.** winit sends all it gets |

So winit gets one more small patch, listed in `YORI_PATCHES.md`:
`Window::set_key_before_ime(physical key, modifiers)`. That one press is sent as a
`KeyboardInput` and never given to the input method; nor is its release. Nothing
else about input methods changes.

- **Then first of all in the app:** at the start of `App::key` (`ui/keys.rs`),
  before dialogs, fields and a browser pane. Its release and repeats are swallowed.
  An open composition is ended without its text. The handover's review window has
  no layout, and ignores it.
- **By the key's place and the modifiers held**, so a keyboard layout can't change
  it. With Super held too it isn't the reset.
- **`keys.toml` can't take it.** Without ⌘ a Mac refuses it already. Elsewhere `cmd`
  is Ctrl+Shift, so `cmd-alt-escape` is this key, and `bind` (`model/keymap.rs`)
  refuses it by name.
- **Where the system or a Wayland input method keeps it**, Jump anywhere and the
  card have "Reset layout". The guide says so.

## The order of the work

T5x.2a, b, c, d in turn. Each is a branch with its own review, and leaves `main`
fit to release.

**a** is one step. **b:** 1. the recording; 2. the solver, its cost first; 3.
placement and the stored focus; 4. `ShownPane` and `type_into`; 5. state and hits
by node; 6. `files`, `empty`, `head`, stacks, floats, folds; the recording goes
with the last commit. **c:** 1. `place_for`, `refuse` and the card; 2. the reader,
the schema and Yori's file, and `yori()` goes; 3. watching and applying; 4.
switching, changes, the reset key; 5. saving and duplicating; the guide. **d** is
in layout-views.md.

## How it fails

- **A crash while a layout is applied:** applying writes nothing. A layout that
  crashed Yori on being picked usually isn't there at the next launch. If one
  crashes it at launch, moving its folder away gives the default.
- **An editor that saves in two writes:** 40 ms of quiet comes first. A half file
  read all the same is an error until the rest is read.
- **Two windows on one layout, one saves its changes:** the other takes the new
  file, and its own drags of the same fields are dropped, as for any edit.
- **A disk failure or a layout deleted in use** leaves the last tree in
  place. Save failures appear in the originating window, in a dismissible
  notice when the footer cannot be seen.
- **The network, the daemon, an older peer:** not touched. No message is added.

**Not covered:** the web demo's branch, which changes the same files in `ui/`.

## Tests

Each part's are in its design. For this one:

- **S-244:** a file broken while open, a relaunch, a mend; the reset key from a
  dialog, a field, a composing input method, a browser pane, every block hidden,
  and a window without tabs.
- **S-245:** two windows, two layouts, a drag in each, a relaunch, then an edit of
  one dragged field in the file.
- **S-246:** a program prints numbered lines while the layout is switched ten times
  with someone watching: no line missing, no reattach, one resize at most each.
- **Yori's layout narrowed step by step and widened again** (Q12) ends as it began.
- **The reset key, by hand**, as injected events pass by the input method: on macOS
  with a Japanese and a Chinese one composing; on X11 with two input methods; on
  Windows with its own; on Wayland under two desktops, noting which keep the key.
  And on each whether the system takes it.
- **Measured** before b and after d: the time to build a frame with one window, and
  with four and 200 sessions; `idle` with `YORI_SMOKE_MEASURE`; from a save to its
  frame; the largest file read; the worst tree placed.

## Questions for the owner

All answered as recommended (2026-12-28), in the gate's **Open during build**. Each answer is one function or one default, so
another answer changes that and its tests:

| Row | Question | What depends on it |
|---|---|---|
| 2 | What a second `panes` shows; which tab the strip highlights | `tab_shown_by` (d) |
| 3 | How a stack is turned | `switcher` left out (c) |
| 4 | How a terminal is chosen | The empty block's button (d) |
| 5 | Where a picked agent opens | `pick_goes_to` (d) |
| 6 | Which agents a list shows | `agents_listed_by_default` (b, c) |
| 7 | A file an agent asked for, with nowhere to go | `place_unasked` (c) |
| 8 | One line when a layout hides who drives | `hides_quietly` (c) |

## Review

Independent review, 2026-12-28: **not ready**. Each claim was checked in the code
before it was acted on, and every one held. Three answers differ from what the
review asked for, under "Changed".

**Blockers, all accepted:**

- **A second attachment is refused by the daemon.** One attachment and one screen
  for each terminal, with views (layout-views.md). It also mends two panes on one
  terminal, which fails today.
- **An older version closes a window without tabs, and its file then won.** Merged
  by window id (layout-state.md).
- **A full disk, then a visit to the stale copy, lost everything since.** A save id
  and hashes tell which copy was used; the replaced state is kept and it is said.
- **Focus and placement fed each other.** The solver reads the stored focus only
  (layout-blocks.md, "Placement"). T5x.1's promise of no kept places is replaced by
  a kept one that can't be stale.
- **The solver is cubic.** Running sums, and a counted limit.

**Accepted and in the designs:** save ids, the unreadable file, the lock, windows
without tabs; typing that doesn't compile when wrong, and the paste that comes
late; the limit on terminals; the rules that make Yori's file give Yori's tree
(worked out by a script for 15 pairs of
inset and gap, node by node; the placed rectangles wait for the build); a fixed `head`; fields refused where
they mean nothing; capped notices; the schema and guide written once; words from
the file kept in the fence; the missing rows of the no-place table; the key before
the input method; the four parts; `note`, names' case, worked examples and plainer
field names.

**Changed:**

- **"Written once" for the schema** would leave an old one after an update. Each has
  a number in its name, and each number is written once.
- **The input method on Wayland** can't be passed by a patch to winit: a compositor
  that gives it the key never gives it to us. Said, with the other ways to reset.
- **The solver's order**, found while writing the rule for `priority`. Q12 has all shrink before one folds. Today's solver gives
  each fixed node all it wants in turn. Yori's tree can't show the difference; a
  person's can, so the rule is new.

**Rejected:** none.

**Withdrawn from the first draft:** "the asker is told" for `yori open`. The daemon
has answered before the app acts, and there is no message back.

## What is built

Parts a through d read a person's layouts as they are saved. A window can
switch with `layout.switch` or Jump anywhere, hide and show blocks by id,
save or duplicate its layout, and reset with the key or `layout.reset`.
A wrong file keeps the last tree that worked and shows the card. The
person's changes stay with the window. The guide and schema live beside
the layout folders.

Windows remember stack turns (`stack_turns`), group tabs (`block_tabs`)
and terminal choices (`block_terminals`) as described
in [layout-views.md](layout-views.md). Saving and duplicating preserve the
root look, including relative picture names. The new layout folder needs
its own pictures. Only the layout file is written.

S-242 covers picking agents without changing tabs and the missing block
card. The smoke check `layout_files` also
checks the clipboard and the terminal count. S-243 answers a join request
with only panes showing. The pane bar still says who drives. S-244 tries
the reset key in a dialog, a browser tab and Jump anywhere with every
block hidden. S-245 checks two windows across a relaunch and a file edit.
S-246 switches ten times while a shell prints continuously. Both people
check consecutive lines and unchanged attachment counts. The driver also
checks pane and terminal identity and the resize count. A second sequence
switches between Focus and Agents, then checks the earlier scrollback.
S-249 checks one shared size. The X11 check `layout_views_look` samples
both kinds of view before and after a program changes its background.

**Still open**

- An input method that takes the key keeps it until the winit change above.
  Injected keys cannot prove the composing cases.
- The exceptions in [what has no place](layout-no-place.md).

**Settled:** a drag under way isn't ended by a switch; a layout's notices join
the problems the footer counts.
