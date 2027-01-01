# Design T5x.2b: Blocks anywhere, and Yori unchanged

Gate: [M5x](../gates/M5x.md) · Status: **Built** (2026-12-29; what
building it settled is at the end)

Part of [layout-files.md](layout-files.md). T5x.1 arranged the window from a
tree, but only from Yori's own. This is what the solver, the focus and the
blocks need before a tree can come from a file: nodes anywhere, blocks missing,
lists repeated. A person sees no change. More than one `panes`, and `terminal`,
are [layout-views.md](layout-views.md)'s. Paths are in `crates/app/src`.

## Promises

1. **Every place comes from the solver**, for any tree the reader accepts. No
   number is negative or not finite.
2. **Arranging is fast for the worst file allowed**, so the reset key is always
   read.
3. **Placement never decides its own input.** One change gives one
   arrangement, and nothing flips from frame to frame.
4. **What is typed, pasted or said reaches only a terminal on screen**, and
   code that would break this doesn't compile.
5. **A terminal nothing shows keeps its size.**
6. **Each block answers for itself:** its scroll, fold and width are kept by
   window and node.
7. **The default window looks and works as it did**, but for the extension's
   card, and an idle window wakes for nothing.

## The solver

| Today | Why it fails | Change |
|---|---|---|
| A row or column with a `Content` child is left unplaced, and `arrange_inside` fills the one named (`blocks/arrange.rs`) | `panes` beside such a child has no place | Two passes over any tree: what needs no content, then the rest with the contents' lengths |
| The second pass isn't done for windows nobody draws | Their terminals may depend on it | Done there only where `panes` or `terminal` waits for it. In Yori's tree none does |
| `NodeId(&'static str)` | Can't hold an id from a file | `NodeId(Arc<str>)`; `Place` is `Clone` |
| `at_right` is `slot.x > 0` (`places.rs`) | Wrong for a sidebar in the middle, and there is no "at the foot" | `Place` says which side its edge is on, from the file (`drag-edge`) |
| A fixed node is given all it wants before the next is looked at (`room_for` counts no other fixed node's least) | Q12 wants all to shrink to their least before one folds | First the lowest priorities fold, close or cover until the leasts fit; then the room over goes to each in turn, up to its size |
| `lengths` is cubic in siblings (below) | A valid file hangs the app | Running sums |
| `Asks::of`, `Places::spot` look through a list | 1,000 nodes, asked for each | Looked up by the node's number in its tree |
| A `Rest` child is required; a lone weight of 0 divides by 0 | A file may have no rest | The room over stays at the end. The reader refuses 0 |
| `OwnParts` for one column | Any may have a `head` | By node |
| No stack, no floats | | `Holds::Stack` closes all but the child shown. Floats go after their node, in its content |

### Fast for any file

For each rest node `gives_way` adds up all weights and, in `room_for`, asks each
sibling's `gap_of`, which goes through them all twice (`arrange/lengths.rs`).
That is n × n × 2n: 16 million steps for 200 siblings, two thousand million for
1,000.

- **Sort the siblings once** by turn and priority. Then keep running sums, as
  each is given its length: what is taken, the leasts and gaps still to come,
  the weights and contents left. "All but this one" is a subtraction. The gap
  rule (the first that takes room has none) needs only which is first now.
- **Sharing the rest** goes in rounds today, each over all the rest. Sorted by
  the share at which each meets its least or its most, one walk settles all.
- So a parent costs its sort, and a tree n log n.
- **Rearranging happens on a change**, never because a frame is drawn (below).

*Kept the same:* the old solver stays in the tests until T5x.2b is merged, and
random trees of up to 60 siblings must agree to 0.01 px, where at most one
fixed sibling in a parent gives way (with more, Q12's order is new). Yori's tree
must agree to the bit, as the recorded frames are exact. By hand it does: beside
an extension, which can't shrink or fold, chat is still the first to close.

### Content, heads and folds

- **A content's length depends on its rows, never on the room given.** The
  note's lines are the exception, as now: wrapped to the column's width
  between the passes.
- **A `head` has a fixed height**, from the theme and the window's buttons
  alone. Today the rows start by the panes' top (`model/sidebar_top.rs`), which
  is circular where the panes' top depends on the column. It becomes
  two insets and the strip's height (what the panes' top is in Yori's
  layout in every theme), the logo's row under it, and lower where the
  window's buttons reach past it, to `ROWS_TOP_MOST`.
- **Folded**, a node is a strip with one group for each block in it: `machines`
  its chips, `agents` its button with the count, `account` its buttons, any
  other an icon with its name. A press unfolds it. Yori's sidebar gives what
  `ui/sidebar/rail.rs` draws now. Floats over a folded or hidden node aren't
  drawn.
- **Under macOS's window buttons**, a block whose content meets the measured
  room for them starts below it, even after a short sibling. Its slot stays
  put. The band beside the buttons moves the window. `tabs` starts to their right.
- **The extension's card** is drawn from the window's sides (`ui/panel/
  surface.rs`, `draw`: 54 px down). It moves into its slot, so in Yori's layout
  its top goes down 2 px, level with the panes' at 56. **It is the one visible
  change**, and T5x.1 left it for here.

## Placement

What a window shows feeds the solver, and the solver's result says what is
shown. Kept apart, they can't chase each other:

| Goes in | Comes out |
|---|---|
| The layout's tree and the window's changes; the window's size and buttons; the theme's numbers; **the stored focus**; which chat, shells and extension are open; the contents' lengths | A `Placement`: where each node is, which are folded or closed, and which panes are shown |

**The stored focus** is the pane, and its node, the person last chose. Only
they change it: a click, a command, a switch of tab, or the pane closing.
`chat_shown` and `shells_shown` read it and **never the placement**. Today they
read `layout.focused()`, which is that (`workspace/chat.rs`, `shells.rs`).

**Who has the keyboard** comes out: the stored focus if the placement shows it,
else nobody. Nothing that goes in reads it.

**When the panes lose their room.** Take 700 px, `panes` (min 360, folds) and
`chat` (360, shrinks, priority 1). With chat open the panes fold. If the fold
took the focus away, chat would close, the panes would come back, and so on at
every frame. Here the stored focus stays on the pane, so chat stays open and
the panes stay folded. The keyboard is nobody's until the person unfolds the
panes, closes chat, clicks a block or widens the window. A key that isn't a
command goes nowhere, and the folded panes blink once.

**A panel closed for want of room** (`chat_without_room`) does change what goes
in. It only ever takes one away, so arranging again can happen at most once
for each of the three, in the same turn, and ends.

### Kept, and never stale

T5x.1 kept no places in the model, since a kept copy was wrong just when it
mattered: a machine shown from the rail, before the next frame. A placement is
now kept in the window's state, for speed and so that all code sees one. It
stays safe because:

- **What goes in is private** to `model/placement/`, and can only be changed by
  functions there, each of which drops the kept placement. There is no other
  way to change it, so none to forget.
- **It is made when next asked for**, not at the next frame. So opening the
  sidebar and scrolling to a machine works as it does now.
- **The contents' lengths** depend on rows, which change in many places. They
  are measured whenever the rows are laid out, and a different length drops it.
  `reveal_machine` and the others that need them ask for them first.
- **Tests make it again at every use** and fail if it differs.

The scene keeps the placement it was drawn from, and the pointer goes by that
one, as now.

## Typing

`layout.focused()` is used in some 50 files, and about 40 more places go through
the active tab's own `focus`. One missed would send keys to a hidden terminal.
So the wrong call is made impossible:

1. **The tab's focus is private** to `model/layout/`. Outside, there is
   `stored_focus()`, which is for the solver, the saved state and moving between
   panes, and says so.
2. **`ShownPane`** is a pane, its node and the placement it is from. Only a
   `Placement` can make one. It isn't cloned or kept in any state.
3. **One function makes `Effect::Input`**, `type_into(&ShownPane, bytes)`, in
   `model/typing.rs`. The effect's bytes have a private constructor there. It
   refuses a `ShownPane` from an older placement. Today `Input` is made in
   `drive.rs`, `paste.rs` (three times) and `snippets/run.rs`, for any pane.

What has waited is asked again **when it is sent**:

| | Now | Then |
|---|---|---|
| A paste | ⌘V reads the clipboard on a thread and sends to the pane it began with (`PasteTo::Pane`, `ui/paste.rs`) | The pane must be shown when the text comes, else nothing is sent and it says so |
| A long paste, in pieces (`pump_paste`) | Goes on while it drives | Each piece asks. Hidden midway, it is cut off with the end mark (`cut_paste`), so the program isn't left in paste mode |
| Text from an input method | To the focused pane | The same rule |
| A snippet or quick action | `Plan::Here` goes to the focused pane | To the pane with the keyboard only. A new tab's command is part of its start, and types nothing |
| Automation | Keys and text as a person's | The same path, so the same rule. No request can name a pane that isn't shown to type into |
| The microphone | `mic_reconcile` on a change of focus | On every new placement: with its pane hidden it pauses |

**Not typing**, and not held to it: a program's own queries answered by its
screen (`screen_replies.rs`) and the paste's end mark. They have
functions of their own that take no text from outside.

## What is shown

**A pane is on screen when a person can see it**, which `Placement` decides from
its rectangle and nothing else does. Of its cells, the part that is inside the
window, and inside the slot of every node its block is in, must have a piece
free of all that is drawn over it, at least 2 columns by 1 row. Drawn over it is
every block of a later float but `empty`, every card of one, and a `chat`,
`shells` or `extension` that covers its neighbour. A theme can make those
see-through; they count all the same, so one layout works alike in every theme.

- **It is asked of each pane**, so of two beside each other a float can hide one.
- **What isn't on screen** has no keyboard, takes nothing typed, pasted or said,
  isn't attached and isn't resized. One in a tab behind is sized as if its tab
  were shown, by the same rule.
- **What is asked about a terminal** (whether to end it, who asks to drive it)
  is drawn over every float: in the terminal, or in the middle of the window
  where the terminal isn't on screen, or shows too little to read it over. A
  question about any other view, or about none, goes by the same rule. The card
  of who asks says there which terminal it is about; its buttons answer for that
  terminal, and so does ⌘Y unless someone asks for the focused one.

`shown_panes()` and `viewed_panes()` come from placements, not from active
tabs, so an agent in a tab nothing shows, or in a pane under a float, still
notifies, and `looked_at` says
nobody looks. `Geometry::pane_area` becomes optional. Today a missing `panes`
is an empty rectangle (`unwrap_or_default`, `ui/scene.rs`), and `relayout` would
size every pane to 1 × 1.

- **A pane with no place is never resized.** One not attached yet **waits** to
  be until something shows it: an attach carries a size, and a terminal nobody
  drives takes it. A pane is judged only once it is in its tab.
- **After a switch** the stored focus stays if its pane is shown; else it goes to
  the first `panes` in reading order, else to nothing.

## State by node

| State | Today | Becomes |
|---|---|---|
| Scroll of a list or the strip | `sidebar_scroll`, `agents_scroll`, `strip_scroll` | By node, in the window's `blocks`; dropped with the node |
| Fold and width | `sidebar_visible`, `sidebar_width`, `sidebar_asked_open` | The same |
| What is drawn, and how far it scrolls | `chat_most`, `shells_most`, `strip_most`, `tabs`, `new_tab` in `Scene` | By node in the scene |
| What a click hit | `Hit` has a target only | And its node. Hover compares both, and a menu hangs from the hit with both |
| A folded machine or folder | One for the app | The same: it is about the machine |

`machines`, `files`, `agents`, `account` and `tabs` repeated show the same rows,
each at its own scroll. Showing a machine scrolls the first that isn't folded.
`chat`, `shells` and `extension` repeated show the same one, with one composer.

**`files`** is the folder trees and pins, rows of `machines` today, as a list of
their own. A visible `files` list opens home for owned machines and shows it
under each expanded machine. It leaves the saved folders button alone. Only
`machines` with folders enabled offers that button and menu item. With
`"folders": false` it shows sessions alone.

**`agents` and which agents.** Today only the window's own (`in_window`,
`model/sidebar/agents_panel.rs`). `lists` on the block says `"window"` or
`"all"`. What it means left out is **question 6** (recommended:
all where the layout has no `panes`, else the window's), one function,
`agents_listed_by_default(tree)`.

## Everywhere the code assumes one

Each takes a node, or goes through all. The last commit has no name of a node in
Yori's tree outside `model/blocks/` and tests.

| Assumes one | Where |
|---|---|
| Tree for the app | `Workspace::blocks`, `workspace/start.rs`, `ui/settings_apply.rs` |
| Everything, by fixed ids | `workspace/arranging.rs` |
| Sidebar: width, fold | `workspace/sidebar_fit.rs`, `windows/window_state.rs`, `windows/saved.rs`, `state` |
| Sidebar: its rows' top | `model/sidebar_top.rs` |
| Sidebar: showing a machine, pin or section | `workspace/reveal.rs`, `workspace/files.rs` |
| Sidebar: buttons that fit a pin's row | `workspace/quick_actions/more.rs`, `ui/files/pin_row.rs` |
| Sidebar: drawing | `ui/sidebar.rs`, `sidebar/rail.rs`, `sidebar/note.rs`, `sidebar_card.rs`, `logo.rs`, `footer.rs` |
| Sidebar: wheel, edge, drops | `ui/sidebar_pointer.rs`, `sidebar_drop.rs`, `scroll.rs`, `scene/frame.rs` |
| Sidebar: the agents' spinner | `ui/about_to_wait.rs`: "an agents block is shown and not folded" |
| Strip | `ui/chrome.rs`, `scene/tab_strip.rs`, `scene/tab_strip/ends.rs`, `strip_dragging.rs`, `pointer_up.rs`, `window_events.rs` |
| Panes: one area | `workspace/geometry.rs`, `bar.rs`, `input.rs`, `command.rs`, `files/viewer_tabs.rs`, `browser/sync.rs`, `scene/frame.rs`, `scene/pane_card.rs` |
| Panes: a tab shown is a tab seen | `bell.rs`, `looking.rs`, `notify.rs`, `drive.rs`, `windows.rs`, `agent_tools.rs`, `windows/terminal_windows.rs` |
| Chat, shells | `ui/scene.rs`, `ui/chat.rs`, `ui/shells.rs`, `workspace/chat.rs`, `chat/reading.rs`, `shells.rs`, `ui/scene_build.rs` |
| Extension | `ui/panel/surface.rs`, `WindowState::panel` |
| Menus and cards under a button | `scene_build.rs`, `scene/frame.rs`, `ui/quick_start.rs`, the new-tab menu, the person card |
| Automation's rectangles | `ui/automation_rects.rs` |

`state` keeps every key, filled from the first block of that kind. Each of
`blocks` gains `scroll` and `keyboard`.

## Tests

- **The default is the same:** T5x.1's recorded frames and input (removed in
  76431fa) come back from history, recorded again from `main`, and hold after
  every commit. The extension's card is the only difference, listed by item.
- **The solver:** random trees, from 1 × 1 up: finite, inside the parent,
  siblings apart but for `cover`. **Its cost:** 1,000 siblings of each size, the
  32-deep tree and the widest, counted in steps (at most 40 for each node), and
  under 5 ms each on the build machine, optimised.
- **No flip:** the 700 px example, and random trees with chat, shells and an
  extension open: arranging twice gives the same, with at most three closings.
- **Typing:** a paste whose pane is hidden before the clipboard answers; one
  hidden midway; a composed text; a snippet; automation; a microphone that is
  on. Nothing but the end mark arrives. `ShownPane`'s privacy has a
  test that must not compile.
- **Sizes:** a layout without `panes`, driven terminals and one not attached:
  no `Resize`, no `Attach`.
- **Frame times and `idle`**, before and after.

## What building it settled

- **A pass over the lists costs the same however many there are.** A file may
  have near 1,000 of them. Each kind's rows are built once for a frame, for a
  change of focus and for scrolling to a row, and shared by all the lists of that
  kind; the window is arranged once in a pass, and once more where a list is
  folded. The tests count both for the largest layouts, and no time. Drawing
  still takes as long as what is in view. What is over a pane is weighed at a cost
  near the number of floats, which the tests count too.
- **A placement is kept by comparing all it was made from**, not by a list of
  what might change it.
- **Yori's sidebar keeps its two saved fields**, its width and its fold, which
  older versions read.
- **Only the first `tabs`, `chat`, `shells` and `extension` is
  drawn.** A second one takes no room, and a notice says it needs a later Yori.
- **An empty list of agents closes** only where its size is its content.
- **A folded block without icons** shows the first two letters of its name.
- **A block dragged under 80 % of its least folds**, as the sidebar did.
- **A hidden block is no place for anything**, as if it weren't in the layout.
- **A hidden root** is an empty window, not a mistake.
