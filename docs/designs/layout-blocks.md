# Design T5x.2: Blocks anywhere, any number of times

Gate: [M5x](../gates/M5x.md) · Status: **Draft, not reviewed**

T5x.1 arranged the window from a tree, but only from Yori's own. This is what
the solver, the blocks and the model need before a tree can come from a file
([layout-format.md](layout-format.md)): nodes anywhere, blocks repeated, blocks
missing. [layout-files.md](layout-files.md) has how layouts are applied and
switched. Paths are in `crates/app/src`.

## Promises

1. **Every place comes from the solver**, for any tree the reader accepts: no
   negative or non-finite rectangle, and no block left without a place because
   of what its sibling is.
2. **A terminal is never sized by a block that isn't there.** With no place it
   keeps the size it has.
3. **Keys go only to something on screen.** What is typed, pasted or said never
   reaches a terminal the layout doesn't show.
4. **Each block answers for itself:** its scroll, its fold and its width are
   its own, by window and node, and a click, wheel or drag acts on the block
   under the pointer.
5. **One terminal has one size** (Q18): that of the block with the focus, or
   the last to have it. The others crop.
6. **An idle window still wakes for nothing**, whatever its layout.

## The solver

| Today | Why it fails | Change |
|---|---|---|
| `place` leaves any row or column with a `Content` child unplaced, and `arrange_inside` fills the one column named (`model/blocks/arrange.rs`) | `panes` beside such a child has no place | Two passes over any tree. The first gives every node that needs no content its place. The second takes the contents' lengths and fills the rest |
| Terminals are sized from the first pass, which T5x.1 keeps free of rows, for windows nobody draws | `panes` beside a content-sized node needs that node's rows | The second pass runs in `measure` only where `panes` or `terminal` waits for it. Yori's tree never does, so it costs nothing there |
| `NodeId(&'static str)` | Can't hold an id from a file | `NodeId(Arc<str>)`: cheap to clone, compared by its text. `Place` is then `Clone`, not `Copy` |
| `Places::at_right` is `slot.x > 0` (`places.rs`), used by `over`, `edge` and `width_at` | Wrong for a sidebar in the middle, and there is no "at the foot" | The solver knows on which side of the node its `rest` sibling is. `Place` keeps that side; the edge, its handle and the drag use it, in rows and columns |
| A lone weight of 0 divides by 0 (`gives_way`, `share_the_rest`) | No size | The reader refuses it. The solver's tests state it as a condition |
| Rows and columns need a `Rest` child (`Holds`, `model/blocks.rs`) | A file may have none | The room over is left at the end |
| `OwnParts` are asked for one column | Any column may have a `head` | By node, as now, for each column that has one |
| No stack, no floats | | `Holds::Stack` places the child shown and closes the others. Floats are placed after their node, in its content, and drawn after the whole tree |

**A size that changes with the panes' width** could go round: an agents block
beside `panes` is as tall as its rows, whatever its width, so no second pass
changes the first. The rule for content is that it depends on rows and never
on the space given. The note's line count is the one exception. It is
wrapped to its column's width between the passes, as now.

**Folding any block.** The rail is one drawing of the whole sidebar
(`ui/sidebar/rail.rs`). Folded, a node becomes a strip as wide as the rail, or as
tall as the strip in a column, with one group for each block in it: `machines`
its chips, `agents` its button with the count, `account` its buttons, any
other an icon with its name as the tip. A press on a group unfolds it. Yori's
sidebar gives the groups the rail has now, in their order.

**Under the system's window buttons** (macOS draws them over the content,
`platform.rs`, `window_buttons`). Today the sidebar keeps its rows below them
(`model/sidebar_top.rs`). In a layout without one, the block at the top left is
under them. The rule becomes the window's: a block whose slot meets the
buttons starts below them, and the band beside the buttons moves the window.
`tabs` keeps its place and starts to their right.

**The extension's card** is drawn from the window's top, right and height, and
not from its slot (`ui/panel/surface.rs`, `draw`: 54 px down, `height - 64`).
It moves into its slot. In Yori's layout its top then moves down 2 px, level
with the panes' (56), and its foot stays. **It is the one thing in the default
layout that changes**, and T5x.1's design left it for this task.

## No `panes`: what goes wrong today

Three faults, each found in the code, none reachable with Yori's tree:

- `scene::geometry` fills a missing `panes` with an empty rectangle
  (`unwrap_or_default`, `ui/scene.rs`). `relayout` would then size every pane
  of every tab to 1 × 1, and each terminal this person drives with it.
- A pane attaches with its own size (`attach_if_ready`,
  `model/workspace/tabs/rebuild.rs`), and a terminal nobody drives takes the
  size of whoever attaches. Panes nothing shows would shrink it.
- `layout.focused()` is the active tab's pane whether or not it is drawn (about
  90 uses in 50 files). Keys would go to a terminal nobody sees.

So `Geometry::pane_area` becomes `Option<Rect>`, and the model asks two
functions in place of the layout: **`focused_pane()`**, which is none unless
that pane has a place, and **`shown_panes()`**, the panes that have one. A pane
with no place is never resized, and doesn't attach until something shows it.
One attached already stays so, since switching reattaches nothing (Q13).

`restore_if_ready` waits for a geometry, which it still gets. It opens a first
terminal when there is no tab, and `new_window` starts one too
(`model/workspace/start.rs`, `windows.rs`). With no `panes` neither starts
anything. A new window opens all the same: that is how someone gets a second
agents window. `close_empty_windows` closes a window for having no tab. It
must close one only when its last tab goes while its layout has `panes`.

## The focus

Each window has at most one focused block, `Focus { node, pane }`. A click in
a block that takes keys moves it there. The commands that move between panes
go on, past the last pane, to the next block that shows a terminal.

- **After a switch**, the focus stays on its pane if the new layout shows it.
  Else it goes to the first `panes` or `terminal` in reading order, else to
  nothing. With nothing, a key that isn't a command does nothing.
- **What follows the focused pane** follows the new function: `chat`, `shells`,
  the microphone, which pauses where nothing has the focus (`mic_reconcile`),
  what is looked at (`looked_at`), and what counts as viewed (`viewed_panes`).
  An agent in a hidden tab therefore notifies, as it should.
- **Commands about a tab or a split**, asked with the focus in a `terminal`
  block, are refused and say so. Closing "the pane" there must not close one
  the person isn't looking at.

## `terminal`

A `terminal` block has **a pane of its own**, in no tab, attached for itself.

*Options.* A) Show the pane its tab has (one screen drawn twice; but the
terminal must then be in a tab of this window, so looking at an agent would add
tabs, and where the terminal is in no tab, change a shared session's
structure: `open_terminal_tab`). B) A pane of its own. **Recommended: B.** It
is what two windows showing one terminal do now, so its size, cropping and
who drives work already (`pane/size.rs`, D26), and looking never changes the
tabs. It costs one attachment and one screen for each block, within
`MAX_ATTACHED`.

- **Size** (Q18): the daemon gives a terminal the size of whichever of a
  person's panes last typed in it, or was resized while looked at (D26). So
  when the focus moves to a pane whose terminal another pane sizes, the app
  says it is looked at, then sends its size again. `set_cells` leaves out a
  size already sent, so this is a call of its own. No message is new. It is
  sent only where this person drives.
- **Its pane ends** when the block goes, or another terminal is picked: the app
  detaches, and the program runs on. Closing it never ends the program, and it
  doesn't count as "the last pane" for the rule that does.
- `window_of_pane` finds a pane by its tab. A block's pane is found by its
  window and node, in one place that both go through.
- **`picked`** is the agent last picked in an `agents` block of the window.
  **`chosen`** is one the person chooses for that block. Both are saved with
  the window, by machine and terminal, never in the file: an id means nothing
  on another person's machine, and would tell them about this one.
- **With nothing to show** it says so ("Pick an agent"). When its terminal ends
  it keeps the last screen, as a pane does.

## `files`

The folder trees and pins, which are rows of `machines` today, as a list of
their own: every machine with its trees. `machines` keeps them too unless it
says `"folders": false`. Showing a pin or a folder goes to the first block
that has it: `files`, then `machines`. Both draw the same rows
(`ui/files/`, `ui/sidebar.rs`), so there is one place for each rule about them.

## Repeated blocks

| State | Today | Becomes |
|---|---|---|
| Scroll of a list, the strip, a chat, the shells | One each in the window (`sidebar_scroll`, `agents_scroll`, `strip_scroll`, `Panels`, `ShellPanel`) | By node, in `WindowState.blocks: HashMap<NodeId, BlockState>`, dropped with the node |
| Fold and width | `sidebar_visible`, `sidebar_width`, `sidebar_asked_open` | The same map |
| What is drawn, and how far it scrolls | `Scene`'s `chat_most`, `shells_most`, `strip_most`, `tabs`, `new_tab`, `jump` | By node in the scene |
| What a click hit | `Hit` has a `Target` and no block | `Hit` also has its node, set once by whoever draws the block. Hover compares both |
| What a menu hangs from | The first hit with that target | The hit with that target **and** node, kept when it opens |
| Typing in a chat or a field | One in the window | One still, and it remembers its node, so one cursor shows |
| A folded machine or folder, an agent's group | One for the app | The same: it is about the machine, not the block |

- **`machines`, `agents`, `files`, `account`, `tabs`** repeated show the same
  rows, each at its own scroll. "Show this machine" scrolls the first one
  that isn't folded or hidden, in reading order.
- **`chat`, `shells`, `extension`** repeated show the same one, with one
  composer. Opening either of chat and shells still closes the other.
- **`panes`** repeated is question 1 in layout-files.md. Recommended: each has
  a tab of its own.
- **A pane drawn twice** (one tab in two `panes`) has one screen. Its frame is
  brought up to date once, and each place draws its own crop: `Pane::crop`
  takes the cells of the place, not the pane's.

## Everywhere the code assumes one

Each is to take a node or go through all of them. The commits in
layout-files.md follow this list, and the last one greps for what is left:
no name of a node in Yori's tree outside `model/blocks/` and tests.

| Assumes one | Where |
|---|---|
| Tree for the app | `Workspace::blocks` (`model/workspace.rs`), set in `workspace/start.rs` and `ui/settings_apply.rs` |
| Everything, by fixed ids | `workspace/arranging.rs`: all of it |
| Sidebar: width, fold, "asked open" | `workspace/sidebar_fit.rs`, `windows/window_state.rs`, `windows/saved.rs`, the `state` JSON |
| Sidebar: where its rows start | `model/sidebar_top.rs`, from `PANES`' top. With no `panes`, from its own top margin |
| Sidebar: showing a machine, pin or section, the folders on screen | `workspace/reveal.rs`, `workspace/files.rs` |
| Sidebar: how many buttons fit a pin's row | `workspace/quick_actions/more.rs`, `ui/files/pin_row.rs` |
| Sidebar: drawing | `ui/sidebar.rs`, `sidebar/rail.rs`, `sidebar/note.rs`, `sidebar_card.rs`, `logo.rs`, `footer.rs` |
| Sidebar: wheel, edge, drops | `ui/sidebar_pointer.rs` (`list_at` goes by height alone), `sidebar_drop.rs`, `scroll.rs` |
| Sidebar: its edge's handle, as tall as the window | `ui/scene/frame.rs` |
| Sidebar: the agents' spinner | `ui/about_to_wait.rs`: "not the rail" becomes "an agents block has a place and isn't folded" |
| Strip | `ui/chrome.rs` (`strip_band_rect`), `ui/scene/tab_strip.rs`, `scene/tab_strip/ends.rs` (its end reaches the window's right and top), `strip_dragging.rs`, `pointer_up.rs`, `window_events.rs` |
| Panes: one area | `Geometry::pane_area`, used in `workspace/geometry.rs`, `bar.rs` (zoom), `input.rs` (dividers), `command.rs`, `files/viewer_tabs.rs`, `browser/sync.rs`, `ui/scene/frame.rs`, `ui/scene/pane_card.rs` |
| Panes: a tab shown is a tab seen | `bell.rs`, `looking.rs`, `notify.rs`, `windows.rs` (`shown_panes`, `viewed_tabs`), `windows/terminal_windows.rs` |
| Chat, shells | `ui/scene.rs` (`geometry`), `ui/chat.rs`, `ui/shells.rs`, `workspace/chat.rs`, `chat/reading.rs`, `shells.rs`, `ui/scene_build.rs` (`keep_what_was_drawn`) |
| Extension | `ui/panel/surface.rs`, `WindowState::panel` |
| Quick start's card | `ui/quick_start.rs`: beside the first `machines`, else in the middle |
| Menus under a button | `scene_build.rs` (`settle_more_menu`, `settle_group_menu`), `scene/frame.rs` (`switcher_anchor`), the new-tab menu and the person card |
| A question asked in a pane | `scene/frame.rs`, `prompt_place`: drawn in its pane or not at all. With its pane not shown, it goes in the middle of the window (Q7) |
| Automation's rectangles | `ui/automation_rects.rs` |

**`state`** keeps every key it has, filled from the first block of that kind,
so existing tests and scripts read on. Each entry of `blocks` gains `scroll`,
`focused` and, for `terminal`, its `pane`. `state.layout` is new (the name,
whether it is the default, and the error).
