# Design T5x.3: Drawing the look

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-29)

Part of [layout-look.md](layout-look.md): what the GPU does, when, and what
fonts do to a terminal's size. Paths are in `crates/app/src`.

## Today

One pipeline draws everything as small rectangles of six vectors each
(`Instance`, `ui/gpu`), in the order the scene lists them, in one pass that
starts from a solid colour. The list is split only around web pages and pictures
in the viewer (`surface_draws`). **Every frame draws the whole window**, and a
frame is drawn only when something asks for one.

So a picture behind the terminals adds what the GPU spends on it, and no work on
the processor for each key typed.

## A second pipeline

"Paint" draws the boxes the first can't: gradients, pictures, corners that
differ, and shadows. It is made with the first layout that has any
(layout-look.md, "What the default costs"), and the first pipeline, its shader
and `Instance` don't change.

*The other choice* was more kinds in the one shader. Every glyph on screen would
then carry their fields and pass their branches, in every layout, which breaks
the promise that Yori's own look gets no slower.

One paint box has its rectangle, its clip, four corners, a border, and one of:

- **a colour**;
- **a gradient**: its stops, up to 64, worked out for each pixel, so that a hard
  edge stays hard at any width. A little noise, under one step of colour, keeps
  wide dark ones from showing bands;
- **a picture**, with where its part lies and how it repeats, from a texture
  with smaller copies, its colours multiplied by their opacity beforehand, as
  the rest of the scene is;
- **a shadow**, worked out from the box's distance rather than by blurring
  anything. It is exact for straight sides and close at round corners.

A flat colour with even corners and a plain border goes to the first pipeline,
as it does now.

`surface_draws` becomes a list of steps, `Draw::{Main(range), Paint(range),
Surface(id), Snapshot}`, and the scene's `Item` gains `Paint` and `Snapshot`.
Clips stay as they are, one rectangle that doesn't nest.

## A budget for each frame

1,000 nodes with 64 layers each is a file Yori accepts, and painting the window
64,000 times would hang the GPU, or have Windows restart it, before the reset
key could help. So **a frame paints at most 64 times the window's area** beyond
what Yori draws itself. Layers are counted as they are met, from the back, by
the device pixels they touch. A second limit of 4,096 commands bounds the
number of draws and aligned uniforms even for tiny layers. One that would pass either limit is left out, with the rest, and a
notice says so. Nobody sees 64 layers through each other; a real layout uses
about three.

A frame writes the gradients and pictures into one reusable uniform buffer
per target format. Each draw uses an aligned offset and shares the binding
for its texture and sampler. The app releases those bindings after building
the frame, so that they cannot keep old pictures alive. If allocation fails,
the ordinary scene still draws and the layout reports a notice.

## The order

From the back:

1. The clear colour: the theme's desk, or nothing where the window is
   see-through.
2. The root's background, then its border. A shadow of the root has no meaning.
3. Each node, before its children: the snapshot for `blur-behind`, its shadows,
   its background's layers, its border.
4. The block itself, and for `panes` each pane's box in the same order, then the
   pane.
5. The node's floats, in the file's order.
6. What is over the panes, menus, the card, dialogs and tooltips, as today
   (`ui/scene/frame.rs`).

A `border` is drawn before what is inside, so a picture in the viewer that
reaches the edge covers it, as it does Yori's own today.

## Blurring what is behind

`blur-behind` needs what is already drawn, which a window's own picture can't be
asked for on every system. So a frame with any such box is drawn into a texture
of Yori's, and copied to the window at the end.

1. At `Snapshot` the pass ends. The part behind the box is made smaller in steps
   and larger again, up to five each way by how much blur is asked for. This is
   the usual way: its cost hardly grows with the blur.
2. The pass goes on, and the box is drawn with that picture under its
   background.

It is worked out for each frame that is drawn, which is only when something
changed. **Keeping it between frames waits for a measurement**: if Scene is slow
to type in, the items before it are compared with the last frame's and the
picture used again.

All panes of one `panes` share one, since they are side by side.

## Costs

For a window of 2,560 by 1,600 pixels. **These are estimates**, to be replaced
by measurements in the second slice:

| | Each frame reads and writes | Expected | Must be under |
|---|---|---|---|
| Nothing (Yori's own look) | As today | 0 | No change |
| A full-window picture | One pass over the pixels | 0.2 to 0.5 ms on a laptop's own graphics | 1 ms |
| Each further full-window layer | The same | The same | |
| `blur-behind` over the whole window | About three passes, and the copy | 1 to 2 ms | 3 ms |
| Building the scene with Scene, against Yori's | | A few hundredths of a ms | 5% more |
| Memory on the GPU for blurring | Two windows' worth of pixels: about 33 MB | | |

On a machine with no graphics chip, where the processor draws, a picture over
the whole window can cost 10 ms or more, and a blur several times that. It is
still drawn as the layout asks, as everything is (promise 1). wgpu says when a
device is of that kind, and a notice then says once that a blur is slow on it.

## When nothing is drawn

As today, a window with nothing new draws nothing and wakes for nothing. A still
picture, a blur and a see-through window add no frame of their own: the system
puts the window over what is behind it.

An animation asks for frames, by one timer in `frame_pacing.rs`. Its frame
doesn't build the scene: the lists sent to the GPU last time are drawn again
with one texture replaced. If anything else asked for a frame, the ordinary one
is built, and the picture comes with it.

## Text over a picture

Glyphs are drawn with their own coverage over whatever is there, so they are
right on any background.

**Small things in a pane stay solid.** Over 30 files draw with `ui.pane` or work
out a colour from it: rings, pills, fields, and the cards in Settings and
Worktrees. They use the theme's `ui.pane`, or the layout's own for it, and not
the picture, so they are solid patches on glass, as a button is. The guide says
to change `ui.pane` along with the panes.

## Fonts and themes by node

The scene is given one `Look` today, with one theme, one size and one cell. The
functions that draw take it by reference, so a node that differs gets another:
`Look::for_region` (`ui/chrome.rs`) does this already for the sidebar's and the
strip's colours. `resolve_look` gives each node its theme, and drawing takes
that where it takes `look.theme`.

Fonts are asked for by role (`Face::Ui`, `Fonts::mono`), from several hundred
places. The set in force is a value of `Fonts`, changed as a node's drawing
starts and put back as it ends, by one guard. So those places stay as they are.
Pointing and measuring go through the same guard, and a test checks that a click
lands on the character drawn there in a node with its own font.

Interface rows have fixed heights. Text of up to 24 px fits them today, because
the setting allows it, and the same limit holds here.

## The size of a cell

The cell comes from the font, its size, `line-height` and `cell-width`
(`Fonts::cell`). Today there is one for the app, `App::cell`, used in some 30
places to scroll, point, select, resize and answer programs that ask. It becomes
the cell **of a pane**, found from its node. The caches of drawn rows are kept
by it (`Metrics`), so a terminal in two places has rows for each.

Lines and blocks join at any size: Yori draws those characters itself, to the
cell (`ui/boxdraw.rs`).

**[P13] A shared terminal.** Its size in rows and columns is set by whoever
drives it, from their own pane (`model/pane/size.rs`). So:

- a layout with a larger font gives the driver's terminal fewer columns, and
  everyone watching sees it at that size, exactly as when the driver changes the
  size in settings today;
- a layout changed by someone watching resizes nothing. Their pane shows the
  same cells in their font, cropped where they don't fit, as today;
- nobody is told of a font, and nobody's font changes;
- `sizes` does the same: `pane.gap`, `pane.padding_x`, `pane.padding_y` and
  `pane.bar_height` each change the room a terminal has.

Switching a layout, its font with it, is **one resize at most** (Q13): the size
is sent once a frame, and not before both the places and the font are known.
That is what waiting for the fonts is for (P3). S-253 counts them.

**One terminal in two places** (T5x.2d) with two fonts has the size of the place
that has the keyboard or was last typed in, as that design says. The other shows
the same cells in its own font, cropped or with room left.

## For tests

`shot` makes every pixel solid today. For a see-through window it keeps the
opacity, so that a test can read it. A shot measures its chosen window and waits for that window's
pictures. Changing focus never retargets a waiting shot. Closing the window
ends the request with an error. An animation in a shot shows its first frame.

The recorded comparison checks the clear colour separately for the original
recordings. Resetting a picture layout must restore the clear colour, items,
hit targets and rendered pixels. The smoke check also counts frames presented
while a replacement loads, including during resize and surface recovery.
