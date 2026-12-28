# Design T5x.1: Blocks, with no visible change

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-28)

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
| Chat and helper shells | `ui/chat.rs`, `ui/shells.rs` `place` | one slot, right of the panes, chat first |
| The open extension | `ui/panel/surface.rs` `beside`, `draw` | the window's right edge, 54 px down |
| The quick start card | `ui/quick_start.rs` | right of the sidebar |
| The strip's empty end | `ui/scene/tab_strip/ends.rs` | reaches the window's right edge |

## Promises

1. Every frame is the same as before: the same items and the same hits, in
   the same order, in both shipped themes, with the sidebar full, narrowed
   and as the rail.
2. One function decides where blocks go. Nothing else works out a block's
   place from the window's size or another block's width.
3. A block draws, and takes clicks, scrolling and drops, only inside the
   rectangle it was given, wherever that is. Menus, tooltips and dialogs
   aren't blocks and go over them as they do now.
4. The function is pure: a tree, a window's size and what the blocks ask for
   go in, rectangles come out. It is tested with no window.
5. A terminal is resized exactly when it was before, and to the same size.
6. A frame takes no longer to build, beyond the measurement's noise, and an
   idle window still wakes for nothing.

## State

| What | Where | Written by | Bound, and when it goes |
|---|---|---|---|
| Yori's tree | the app's code | nobody | fixed |
| What blocks ask for (`Asks`, below) | made for each solve | `measure` | goes with the solve |
| `Placed`: each block's rectangle, whether it is folded, and the edges that drag | memory, in each window's state beside `Geometry` | `measure` | one entry for each node; replaced by the next solve |
| The sidebar's chosen width, and full or rail | as today, in `layout.json` | as today | as today |

`Geometry` keeps its fields. `pane_area`, `strip_right`, `chat` and `shells`
are filled from `Placed`, so all that sizes panes stays as it is.

### The tree

`model::blocks` holds three things: the tree (`Node`, `Block`, `Extent`), the
function (`place`), and Yori's own tree (`yori`).

```
row
├── column "sidebar"          its width: the person's, 200 to 400; folds to the rail
│   ├── machines              the rest of the height
│   ├── agents                its content's height, within its share
│   └── account               fixed
└── column
    ├── tabs                  fixed
    └── row
        ├── panes             the rest; at least 360 beside chat or shells
        ├── chat | shells     fixed, or all but the panes' least when expanded
        └── extension         fixed
```

`files` isn't a block of its own yet: the folder tree is part of the
machines' rows. Taking it apart changes what a person sees, so it is T5x.2's.

An **extent** along its parent is one of:

- `Fixed(px)`;
- `Rest(weight)`: a share of what the others leave;
- `Content { share }`: its content's length. When its siblings' content
  doesn't leave that much, it still gets the smaller of its content and
  `share` of the whole. This is today's rule for the agents (0.4), said for
  any block.

### What blocks ask for

`Asks` holds what only the model or the UI knows: which optional blocks are
open and whether the chat is expanded; the heights of the machines' and the
agents' rows; the note's lines; the sidebar's chosen width; the window's own
buttons; and the theme's insets, gap and strip height, as numbers.
`model::blocks` never sees a `Workspace` or a `Theme`, so it needs neither to
be tested.

## Messages

None between programs. The automation socket's `state` gains `blocks`: for
each block in the window its `kind`, `rect` and `folded`. Every key there now
stays, with the values it has now.

## Transitions

**A solve**, in `measure`, for each window, where `geometry` is called now:

1. **Widths.** Outermost first. The sidebar takes its chosen width, less
   where the window is narrow, then folds: `shown_sidebar`'s rule, moved. The
   chat or shells take theirs, or are told there is no room.
2. **The note is wrapped** to the sidebar's width, which gives its height.
   Text is measured in the UI, so this is a step between the two halves of
   the solve and not inside the function.
3. **Heights.** The strip, then the panes; then the sidebar's rows, which
   start level with the panes or under the window's buttons; then machines
   and agents share what is left.
4. `Placed` is kept, `Geometry` is filled from it, and `set_geometry` does as
   it does now: nothing at all when it is unchanged.

| Then | Reads |
|---|---|
| Drawing a frame | each block is drawn from its rectangle, in today's order |
| The wheel, or a drop from the system | `Placed::block_at(x, y)`, once dialogs, the open extension and the browser have had it, as now |
| Dragging the sidebar's edge | the pointer's distance from the sidebar's outer side, whichever side that is; below 160 it folds |
| Showing a machine or pin | the machines block's height |

**The open extension's card isn't level with the panes.** It is drawn 54 px
from the window's top; in the shipped themes the panes start at 56. Its block
has the row's place, and the card is still drawn where it is now, since
promise 1 comes first. T5x.2 puts it in its block's place, as it must once
that place can be anywhere.

**In a narrow window the extension covers the panes** (under 684 px of
content) instead of taking their room. That stays: its block is then marked
as over the panes, and the panes keep the row.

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
3. `measure` solves, and `Geometry` is filled from it.
4. The sidebar is drawn from its rectangle, not from x = 0, one file at a
   time.
5. The wheel, drops, the edge, showing a row and the quick start card ask
   `Placed`.
6. Chat, shells and the extension; then the old rules are deleted.

## How it fails

- **A crash or a restart:** nothing new is saved, so nothing can be lost or
  half written.
- **A window too small for its blocks:** no rectangle is negative. The
  sidebar folds, chat and shells close and say why, and the panes get what is
  left, as now.
- **A second window, or one on another scale:** each window has its own
  `Placed`, solved in logical pixels.
- **The window's buttons are mismeasured** (macOS): the rows are held to
  `ROWS_TOP_MOST`, as now.
- **A stale `Placed`:** the pointer can move before the next frame. Hits
  already follow the last scene drawn, and `Placed` is replaced in the same
  step, so the two never disagree.
- **The network, a hostile peer, a disk, an older version, a handover:** not
  touched. No message or file changes.

**Not covered:** other branches. `feat/wasm-web-demo` also changes the UI's
core and isn't merged, so whichever lands second has conflicts in `ui/`. The
commits above are kept small for that reason.

## Tests

- **The same frames** (promise 1): both themes, at 1440 × 900, 960 × 640 and
  700 × 500, each with the sidebar full and as the rail, and with nothing
  open, chat, chat expanded, shells, and an extension. Scenes are compared
  rather than only pictures: a difference is named, and hits, which a picture
  doesn't show, are compared too. Shots of the same set are compared byte for
  byte once, before the merge.
- **The function** (promise 4): the table of extents; narrow windows; no
  negative rectangle, and no two blocks of a row or column overlapping, over
  a sweep of sizes.
- **Wherever a block is** (promise 3): a tree only tests have, with the
  sidebar on the right and the agents over the machines. Every row's hit is
  inside its block, the wheel scrolls the block under the pointer, a drop
  lands on the row it is over, and the edge drags the right way.
- **Sizes sent to terminals** (promise 5): opening and closing each panel,
  folding the sidebar and resizing give the same `Resize` effects as before.
- **Frame times** (promise 6): `state`'s `perf` from the same smoke check
  before and after, and the `idle` check.

## Questions for the owner

None. The extension card's 2 px is settled by promise 1 here and by T5x.2.

## Review

_Not yet reviewed._
