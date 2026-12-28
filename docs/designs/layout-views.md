# Design T5x.2d: One terminal in several places

Gate: [M5x](../gates/M5x.md) · Status: **Draft**, reviewed once, not ready
then; revised 2026-12-28 and not reviewed again

Part of [layout-files.md](layout-files.md), and the last to be built: more than
one `panes`, the `terminal` block, and the shipped layouts that need them. Until
it is merged the reader takes neither (layout-format.md). Paths are in
`crates/app/src` unless they say otherwise.

## Promises

1. **A terminal is attached once** for each machine connection, however many
   places show it.
2. **It has one size** (Q18): that of the place with the keyboard, or the last
   to have been typed in. The others crop.
3. **Looking at an agent never changes the tabs**, here or for anyone else.
4. **Closing a place that only looks never ends a program.**

## Why a second attachment can't work

An earlier draft gave each `terminal` a pane with its own attachment. The daemon
refuses it: "already attached on this connection" (`crates/daemon/src/attach.rs`
in the daemon's repository, with a test in `tests/sharing.rs`), and the app has
one client for each machine (`Clients`, `bridge/run.rs`). Size, looking and
driving are also kept by connection there.

*Options.* A) A second connection for each place (more channels and another
reader of everything; and the daemon would see the person twice). B) Show only
the tab's pane (the agent must then be in a tab of this window, so looking adds
tabs, and can change a shared session's). C) **One attachment and one screen for
each terminal, owned by the app, with any number of views.** **Recommended: C.**

**It is already needed.** A shared session's structure can have one terminal in
two panes, and the model allows it (`workspace/ending/tests.rs`). Each `Pane` has
its own screen and attaches for itself (`attach_if_ready`), so the second gets
that refusal and shows "couldn't attach". This design mends that too.

## State

| What | Holds | Kept |
|---|---|---|
| `LiveTerminal`, by `LiveId` | Attachment, screen, frame, status, presence, size sent, title, bells, predictions, replies, find, selection, scroll | While it has a view |
| Which `LiveId` a machine and terminal have | | The same |
| `Pane`, by `PaneId` | Its place in a tab, and its `LiveId` | With its tab |
| `View` | A pane or a `terminal` node; its cells | With either |
| What a `terminal` block shows | The machine and terminal | Its window's `block_terminals`, on this device |

- **The effects of an attachment** (`Attach`, `Input`, `Resize`, `LookingAt`,
  `Take` and the rest) name a `LiveId`; the bridge's `panes` map does too.
  `Start` keeps its `PaneId`.
- **A terminal not started yet** has a `LiveId` and no name. If its answer names
  a terminal that has one already, its pane joins that one.
- **Scroll, selection and find are the terminal's**, so the same in each place.
  Q18 says the others show the same screen. A scroll for each would need a
  second screen fed the same bytes, for little.
- **`machines` and `terminal_windows`** go by panes, as now. A `terminal` block
  gives no terminal a window.

## Transitions

**Attach** when the first view is placed. **Detach** when the last view goes. A
pane in a tab counts, shown or not, so a hidden tab stays attached as it does
now. Two views closed and opened in one turn change nothing: views are settled
once, at the end of it.

**The size** is decided by one pure function, `sizing_view(live)`: the view with
the keyboard in the window used last; else the one last typed in; else the first
placed; else none, and nothing is sent. When it changes, the app sends its size
once. The connection is the same, so there is no lead to pass between places.
Other devices and people are the daemon's to weigh, as now (D26).

**Looking** is said once for the terminal: some shown view is looked at.

**Drawing.** The frame is brought up to date once. Each view crops it by its own
cells (`Pane::crop` takes them as an argument), with the cursor where it falls.
A click is turned into a cell by the view it was in.

**Ending.** ⌘W in a tab's pane follows today's rule, which counts panes in tabs
only (`workspace/tabs/closing.rs`). A block showing that terminal then has its
last screen and says how it ended. With the keyboard in a `terminal` block, ⌘W
and splits are refused, and it says why: what they would act on isn't what the
person is looking at. "Show nothing here" empties the block.

## `terminal`

- **`picked`** follows the agent last picked in the window. **`chosen`** is one
  the person chose for that block (**question 4**). Neither is in the file: an id
  means nothing on another machine, and would tell others about this one.
- **Where a pick opens** in a layout with both is **question 5**, one function,
  `pick_goes_to(tree)`. If it is the `terminal`, the panes stay as they are.
  "Open in the panes", in the agent row's menu and in Jump anywhere, does the
  other on purpose. If the terminal is in no tab, that adds one, as a click does
  today.
- **At most 64 terminals** are attached for `terminal` blocks alone, in the whole
  app. A machine's connection has 256 channels (`MAX_CHANNELS`), shared with
  chats, transfers and commands, and a file could ask for a thousand. Over that a
  block says "Too many terminals are shown", and the first 64 in reading order
  win. One attached for a tab costs nothing more, and `attach_refused` still
  counts all.
- **With nothing to show** it says "Pick an agent" or "Choose a terminal".

## More than one `panes`

**Question 2** decides what the second shows. The recommended answer is built so
that the other is one line: each `panes` node has a `shown_tab`, and
`tab_shown_by(node)` answers with it, or with the window's one.

- **The `panes` used last** is where a new tab, a picked tab and a tab's keys go.
- **The strip** highlights that one's tab. A tab another `panes` shows has the
  lighter mark that tabs have under the pointer, and a press on it moves the
  keyboard there instead of showing it twice.
- **At first** the second shows the same tab. So it does when its own tab closes.
- **A tab nothing shows** is sized by the `panes` it was last in. One tab in two
  is sized as any terminal in two places.
- **Zoom** is the block's. **Next pane** goes on into the next block.
- **Saved** with the window by node. `selected` stays the last used one's, for
  older versions.

## How it fails

- **The attachment drops** (network, a restart): once for the terminal, and every
  view says so.
- **A view is closed while the attach is on its way:** if it was the last, the app
  detaches when it is answered.
- **The terminal is taken from this person:** all its views say what one does.
- **A crash:** views are worked out again from tabs and layouts.

## The shipped layouts

| Layout | | Waits |
|---|---|---|
| **Yori** | With T5x.2c | |
| **Focus** | `panes` alone | A shorter pane bar, T5x.4 |
| **Agents** | `agents` listing all, 320 wide with a drag edge, and a `terminal` showing the pick | Its pieces, T5x.4 |
| **Scene** | Ships with T5x.3 | It is an image, a font and see-through terminals; without them it is Yori under another name |

## The order of the work

1. `LiveTerminal` taken out of `Pane`, one view each, nothing visible.
2. Two panes of one structure on one terminal, with a test that fails today.
3. `terminal`. 4. More than one `panes`. 5. The reader takes both; Focus and
   Agents ship; the guide.

## Tests

- **One attach:** a structure with a terminal in two panes, against the
  harness's daemon: both draw, one channel is open. Close one, then the other.
- **S-249:** one agent in `panes` and in `terminal`, the keyboard moved between
  them, one much smaller: the size follows once each time, and the other crops.
- **S-242**, whole, with the Agents layout: picked agents show, no tab is added
  here or in a shared session, and the terminal is typed into.
- **Each of Focus and Agents** narrowed step by step and widened (Q12), and S-246
  again with both.
- **The limit:** 65 `terminal` blocks, on 65 terminals.
- **Every ending** in `ending/tests.rs`, with a block looking on.
