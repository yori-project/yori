# Design T5x.1: Blocks, with no visible change

Gate: [M5x](../gates/M5x.md) · Status: **Built** (2026-12-28)

The window's arrangement moves out of the code that draws it. A tree of
blocks and one pure function give every block its rectangle; everything that
draws, or asks what is under the pointer, reads that. The tree is Yori's own,
built into the app: no file is read, and nothing looks different. No daemon,
protocol, client crate or saved file changes.

## Where the arrangement is today

| Rule | Where | What it assumes |
|---|---|---|
| The sidebar's width, the content's margins, the strip's height, side panels | `ui/scene.rs` `geometry`, `ui/chrome.rs` | sidebar left, tabs on top, panels right |
| Machines over agents, and how they share the height | `model/sidebar/agents_panel.rs` `split` | one column, the window's full height |
| Where the rows start | `model/sidebar_top.rs` `rows_top` | level with the panes, clear of the window's buttons |
| Drawing the sidebar, its rail, logo, note, card and footer | `ui/sidebar.rs`, `ui/sidebar/`, `ui/logo.rs`, `ui/sidebar_card.rs`, `ui/footer.rs` | its left edge is x = 0 |
| The wheel, and files dropped from the system | `ui/scroll.rs`, `ui/sidebar_drop.rs` | `x < width` is the sidebar |
| Dragging the sidebar's edge | `ui/pointer_move.rs`, `ui/scene/frame.rs` | the pointer's x is the width |
| Showing a machine or pin, and scrolling to it | `model/workspace/reveal.rs` | `split` of the window's height |
| The sidebar's width rule | `model/workspace/sidebar_fit.rs`, `model/settings_width.rs` | 392 px kept for all that is beside it |
| Which folders are on screen, so read again | `model/workspace/files.rs` `folders_on_screen` | `split` of the window's height |
| How many buttons a row shows | `model/workspace/quick_actions/more.rs`, `ui/files/pin_row.rs` | the sidebar's width |
| Whether a working agent's spinner wakes the app | `ui/about_to_wait.rs` | the sidebar isn't the rail |
| Where the note wraps | `ui/sidebar/note.rs` | the sidebar's card |
| The strip starting after the window's buttons; the rail's card level with the panes | `ui/chrome.rs` | the rail is on the left |
| Chat and helper shells | `ui/chat.rs`, `ui/shells.rs` `place` | one slot, right of the panes, chat first |
| The open extension | `ui/panel/surface.rs` `beside`, `draw` | the window's right edge, 54 px down |
| The quick start card | `ui/quick_start.rs` | right of the sidebar |
| The strip's empty end | `ui/scene/tab_strip/ends.rs` | reaches the window's right edge |

## Promises

1. Every frame is the same as before: the same items and the same hits, in
   the same order, in both shipped themes. So is what input does: the wheel,
   a drop and a drag at any point do what they did there.
2. One module decides where blocks go. Nothing else works out a block's
   place from the window's size or another block's width.
3. A block's content is drawn, and takes clicks, scrolling and drops, only
   inside its slot, wherever that is. Three things cross slots, and are named
   in the code as doing so: a draggable edge, 3 px each side of it; the
   strip's empty end, which moves the window from its top to its right edge;
   and the open extension's card, 2 px above its slot. Menus, tooltips and
   dialogs aren't blocks, and go over them as now.
4. What decides is pure: a tree, numbers and what the blocks ask for go in,
   places come out. It is tested with no window.
5. A terminal is resized exactly when it was before, and to the same size.
6. A frame takes no longer to build, beyond the measurement's noise, with one
   window or several, and an idle window still wakes for nothing.
7. A place is never out of date: whoever acts on the model's state works it
   out from that state, and whoever acts on what a person sees reads the
   places that were drawn.

## State

| What | Where | Written by | Bound, and when it goes |
|---|---|---|---|
| Yori's tree | the app's code | nobody | fixed |
| The look's numbers the tree needs (insets, gap, strip height) | the model, in place of `content_margins` | the theme, when it is applied | one for the app |
| The places drawn | memory, in each window's `Scene` | the frame that drew them | replaced with the scene |
| The sidebar's chosen width, full or rail, and whether it was asked open in a narrow window | as today | as today | as today |

**No place is kept in the model.** It asks for them when it needs them, as it
calls `split` and `sidebar_shown` today. A kept copy would be wrong at the
moments it matters: showing a machine from the rail opens the sidebar,
unfolds the machine and holds the scroll within the new height, all before
the next frame.

`Geometry` keeps its fields, filled from the places. Its one `pane_area` and
its `chat` and `shells` serve a tree with one of each. T5x.2, which allows
several, replaces them with places by node (Q18).

### The tree

`model::blocks` holds the tree (`Node`), what places it (`arrange`), and
Yori's own tree (`yori`).

```
row
├── column "sidebar"     200 to 400, the person's width; folds to the rail
│   ├── machines         the rest
│   ├── agents           its content, within its share
│   └── account          fixed
└── column               at least 392
    ├── tabs             fixed
    └── row
        ├── panes        the rest; at least 360 beside chat or shells
        ├── chat         360, or all but the panes' least when expanded
        ├── shells       360
        └── extension    394
```

Every node has an **id**, unique in its tree; a **size**; a **least** and a
**most**; and what it does **without room**. All the numbers above are values
in `yori()`, none a rule for one kind of block, so a person's tree (Q5, Q12)
sets the same fields.

- **Size** along its parent: `Fixed(px)`, `Rest(weight)`, or
  `Content { share }`: its content's length, but where its siblings' content
  doesn't leave that much, the smaller of its content and `share` of what
  its parent has to give. The agents' `share` is 0.4.
- **Without room**: `Shrink` to its least; `Fold`, to its folded size;
  `Close`, saying why; or `Cover` its neighbour, which keeps its room.

A least, a most and "without room" hold for all three sizes:

- `Fixed` nodes are given theirs first, then those as long as their content,
  each in the order of claim and leaving the leasts of those that come after.
- `Rest` nodes share what is then left. One held to its least or its most is
  taken out, and the others share again. Where their leasts together are more
  than is left, the last to claim folds, closes or covers first; those that
  `Shrink` are given theirs in the order of claim, and the last goes short.
- A slot never runs out of its parent's, however narrow the window, but for
  one: a sidebar held open (`Held`) is its least in any window, as it was.

Room is given in the tree's order of claim, which `yori()` states: the
sidebar first, against the content column's least (392, whether or not chat
is open); then the extension, which covers the panes where the row has less
than 684; then chat; then shells. So an open extension can close chat, and a
chat with no room still keeps shells out of that frame, as now.

### Slots and content

Each node gets two rectangles:

- its **slot**: siblings' slots tile their parent, margins included, so every
  point of the window is in exactly one block's slot, but for a block that
  covers another;
- its **content**: the slot less the look's insets, where it draws.

`Geometry::pane_area` is the panes' content. The pointer asks for slots.
`state` gives both.

### The sidebar column's own parts

The logo, the collapse button, the card, the note and the band that moves the
window belong to the **column**, not to a block: they are its top inset, its
foot and its background. Machines and agents each clip and cover their own
rows, instead of one routine that knows their order.

- The column's top inset is a number passed in: level with the panes, or
  under the window's buttons (`rows_top`, moved).
- The note is a part of the foot, above `account`. What machines and agents
  share is the column less its top inset, the note and `account`; the 12 px
  between them is there only when there are agents.
- **Folded**, the column has one slot, the rail, drawn as now. Its children
  have none: they report `folded`.

`files` isn't a block of its own yet: the folder tree is part of the
machines' rows. Taking it apart changes what a person sees, so it is T5x.2's.

## Messages

None between programs. The automation socket's `state` gains `blocks`, in the
order drawn: each node's `id`, `kind`, `slot`, `content` and `folded`. Every
key there now stays, with the values it has now.

## Transitions

**Arranging** has two parts, because one needs no rows:

1. **The outside**: the widths, the strip and the panes. It takes the
   window's size, the look's numbers, the sidebar's choice, the window's
   buttons and which panels are open. `measure` does this for every window,
   as `geometry` does today, and terminals get their sizes from it.
2. **The inside of a column**: machines and agents. It also takes the heights
   of their rows and of the note. It is worked out only for a window being
   drawn, or when something asks, so a window nobody is drawing never lays
   out its rows.

The note is wrapped to the column's width between the two. Text is measured
in the UI, so its line count stays in the window's state, as now.

| Then | Asks |
|---|---|
| Building any scene, `rebuild` included | the model, just before, and the places are kept in the scene |
| Opening the sidebar, showing a machine, pin or section, the folders on screen, how many buttons fit | the model, from its state then |
| The wheel, a drop, a drag's start: what is under the pointer | the scene last drawn in that window |
| How far a list may scroll once the wheel is over it | the model |
| Whether a working agent's spinner is drawn | whether any window's scene shows an agents block unfolded |

**What each part of the sidebar does with the wheel and with files from the
system** stays as it is, and is now said by the slot:

| Over | Wheel | Files let go |
|---|---|---|
| The logo's band, machines | machines | the folder under them, else "drop on a folder" |
| Agents, and the note and `account` while there are agents | agents | "drop on a folder" |
| The note and `account` with no agents | machines | "drop on a folder" |
| The rail | nothing | opened in the window |

**Dragging the sidebar's edge** uses the pointer's distance from the column's
outer side, whichever side that is. Below 160 it folds.

**The open extension's card isn't level with the panes.** It is drawn 54 px
from the window's top; in the shipped themes the panes start at 56. Its slot
is the row's, and the card is still drawn where it is now, since promise 1
comes first. T5x.2 puts it in its block's place, as it must once
that place can be anywhere.

**In a narrow window the extension covers the panes** (under 684 px of
content) instead of taking their room. That stays: it is what `Cover` means. The
places are kept in the order drawn, so the block at a point is the topmost.

**Flush chrome goes from what is moved.** The geometry has a second set of
rules for a theme without `[chrome]`. No theme can ask for it: both shipped
themes set it, and a person's theme starts from Yori Dark. The solver takes
insets as numbers, so a layout with none (T5x.3) needs no second set.

## The order of the work

Each step is a commit that passes on its own, and the frames recorded in step
1 are never recorded again.

1. **The proof first.** A test builds the scene of a fixed set of windows and
   compares every item and hit with a recorded copy. Frame times are
   recorded.
2. `model::blocks`, with its tests, used by nothing.
3. `measure` arranges the outside, and `Geometry` is filled from it; the
   model's own questions (`sidebar_shown`, `split`) are answered by it.
4. The sidebar is drawn from its rectangle, not from x = 0, one file at a
   time.
5. The wheel, drops, the edge and the quick start card read the scene's
   places.
6. Chat, shells and the extension; then the old rules are deleted.

## How it fails

- **A crash or a restart:** nothing new is saved, so nothing can be lost or
  half written.
- **A window too small for its blocks:** no rectangle is negative. The
  sidebar folds, chat and shells close and say why, and the panes get what is
  left, as now.
- **A second window, or one on another scale:** each window's places are its
  scene's, in logical pixels.
- **The window's buttons are mismeasured** (macOS): the rows are held to
  `ROWS_TOP_MOST`, as now.
- **A window measured but not yet drawn again** (a resize, a theme change, a
  second window): the pointer goes by the scene still on screen, hits and
  places alike, and the model by its state. Neither reads the other's.
- **The network, a hostile peer, a disk, an older version, a handover:** not
  touched. No message or file changes.

**Not covered:** other branches. `feat/wasm-web-demo` also changes the UI's
core and isn't merged, so whichever lands second has conflicts in `ui/`. The
commits above are kept small for that reason.

## Tests

- **The same frames** (promise 1). Scenes are recorded and compared, so that
  a difference is named, and hits are compared too. Both themes, at
  1440 × 900, 960 × 640 and 700 × 500, with the sidebar full and as the rail,
  and nothing open, chat, chat expanded, shells, and an extension. Then each
  rule that set misses: a chosen width of 400 at 700 px (narrowed); a window
  too narrow for the sidebar, with and without it asked open; the window's
  buttons, full and rail; the note; agents past their share, and none; chat
  with the extension, with room and without; chat with shells; a person's
  theme with other insets and gaps.
- **The same input** (promise 1). Over a grid of points in the same windows,
  what the wheel scrolls, what a drop does and what a press starts are
  recorded and compared.
- **What the recording holds fixed**, or it isn't the same twice: the time
  and the time zone, which ages, chat days and the spinner read; pin ids,
  made by the test and not at random; bundled fonts only; and the look's
  numbers, set as the app sets them, since they are 0 in a bare model.
- **When the recording goes:** with the last commit of this task, once shots
  of the gate's set are the same byte for byte before and after. Later tasks
  change the look on purpose. The tests below stay.
- **Arranging** (promise 4): each size with each least, most and "without
  room"; no negative rectangle, and slots that tile the window, over a sweep
  of sizes.
- **Wherever a block is** (promise 3): a tree only tests have, with the
  sidebar on the right and the agents over the machines. Every row's hit is
  in its slot, the wheel scrolls the list under the pointer, a drop lands on
  the row it is over, and the edge drags the right way.
- **Never out of date** (promise 7): from the rail, a machine far down the
  list is shown at the right scroll; the sidebar is opened in a window too
  narrow for it; a second window is resized and clicked before it is drawn.
- **Sizes sent to terminals** (promise 5): opening and closing each panel,
  folding the sidebar and resizing give the same `Resize` effects as before.
- **Frame times** (promise 6): with one window, and with four and 200
  sessions, before and after, and the `idle` smoke check.

## Questions for the owner

One, for T5x.2, and nothing here waits for it: where the logo, the collapse
button and the note about direct paths go in a layout that takes the sidebar
apart. It is in the gate's **Open during build**.

## Review

Independent review, 2026-12-28, against the gate and the code: ready after
changes, all made here.

- Places were to be kept in the model from the last `measure`, and would have
  been stale when a machine is shown from the rail, when the sidebar is
  opened in a narrow window, and in `rebuild`. The model now works them out
  when it asks, and the scene keeps those it drew (promise 7).
- The sizes couldn't say Yori's own rules, which would have been written for
  each kind of block and replaced in T5x.2. Nodes now have an id, a least, a
  most and what they do without room, and the order of claims is stated.
- A block's rectangle was undefined: slots and content are now apart, with
  the three things that cross slots named.
- The wheel and drops would have changed over the logo, the note and the
  footer. What each does is now stated and recorded.
- The recorded set missed the narrow window, the buttons, the note, full
  agents and panels together, and what must be held fixed wasn't said.
- The table missed six places, and parts of the sidebar belonged to nothing.
- Laying out every window's rows each frame would have cost time: only the
  outside is worked out for windows not being drawn.

## As built

- **The spinner** wakes the app by the rule it had: an agent works in the
  current window, whose sidebar the model says isn't the rail. The table under
  Transitions asks every window's scene instead, which would wake an app that
  doesn't wake today, against promise 6.
- **The extension's card** is 394 px from the right of its slot, as it was. In
  a theme whose gap is more than its inset, the slot is narrower than that and
  the card also reaches into the gap at its left.
- **The recording is gone**, with everything it held. Before that, shots of
  the gate's set were taken from the real app twice before the change and
  once after it: all 48 are the same byte for byte.

## For T5x.2

Found in this task's review. Nothing in Yori's own tree meets the first
four; a person's tree can.

- **A content-sized node beside `panes`** leaves `panes` with no place: a
  column with one waits for its rows (`arrange_inside`), and only the sidebar
  is asked again. The terminals would be resized to 1 × 1.
- **`NodeId(&'static str)`** can't hold an id read from a file.
- **`Places::at_right`** is `slot.x > 0`, which is wrong for a sidebar that is
  at neither side of the window: its edge would be dragged from the wrong
  side.
- **A `Rest` of weight 0** alone among its siblings has no share to work out,
  and its least is ignored: a layout file must refuse the weight.
- **Showing a machine from the rail** can store a scroll that is too large:
  `reveal_machine` opens the sidebar and works out the most it scrolls while
  the note's line count is still the one it had wrapped to the rail's width.
  Older than this work.
