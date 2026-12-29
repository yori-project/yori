# Design T5x.3: Building the look

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-29)

Part of [layout-look.md](layout-look.md): the order of the work and what proves
it. Each slice is merged alone, and gives the owner something to use that day.
Paths are in `crates/app/src` unless they say otherwise.

| Slice | What the owner can do after it |
|---|---|
| **T5x.3a** Backgrounds and colours | Put a picture or a gradient behind everything, see it through the terminals, and change any colour, for the window or one block |
| **T5x.3b** Boxes | Borders, corners, shadows, a look for the pane with the keyboard, frosted glass |
| **T5x.3c** Fonts, and Scene | Any font, size, line height and cell width, for each block; pick Scene |
| **T5x.3d** The window | A see-through or blurred window, and no title bar |
| **T5x.3e** Moving pictures | An animated background |

Why this order: the first has what is seen most, and the asset thread that c and
e need. Fonts come after boxes because they touch how terminals are sized, which
is the part that can break something. The window comes fourth because it differs
on each system and must be tried on each.

## T5x.3a Backgrounds and colours

`look` with `theme`, `colors`, `sizes`, `background`, and `each-pane` with its
`background` and `program-background`.

- **New:** `model/look/` (`node_look.rs` the types, `resolve.rs`,
  `colour_ref.rs`, `readable.rs`), `model/layouts/look/` (reading them),
  `config/layout_files.rs` (paths and opening), `ui/look_assets/` (`thread.rs`,
  `decode.rs`, `fit.rs`), `ui/gpu/paint.rs` and `paint.wgsl`,
  `ui/scene/node_box.rs`.
- **Changed:** `model/theme/apply.rs` (the shared setter), `config/watch.rs`
  (the folders of the files named), `ui/scene/frame.rs`, `layers.rs` and
  `pane_card.rs` (the box of a node), `ui/list_cards.rs` (rows cut instead of
  covered), `ui/settings_apply.rs` (colours for each terminal), `ui/gpu/`.
- **First commits, alone, with nothing new to see:** the asset path and the
  shared setter; then one function for a pane's card, which eight files draw by
  hand today (`pane_card.rs`, `viewer.rs`, `browser.rs`, `form.rs`,
  `history.rs`, `changes.rs`, `worktrees.rs`, `agents_view.rs`).

**Tests that can fail:**

- every key of the shipped theme file, set by the theme's reader and by a
  layout's: the same theme (fails if either gains a key alone);
- nearest wins: a tree of three levels, each kind of field, worked out by hand;
  a nearer `theme` drops the changes further out;
- every path in a table of 30 (`..`, links, a folder that is a link, a pipe, a
  device's name, mixed case), on each system;
- **S-251, a stranger's look:** files that lie about their size, unpack to
  gigabytes, end early, and one that makes the decoder panic (by a hook). Yori
  goes on, its memory stays under the limit, and each has its notice;
- the frames recorded for T5x.1, the same bytes;
- a pixel under an empty cell is the picture's and the pane's colours mixed as
  worked out; one under a program's own background is the program's;
- text hard to read is found over a white picture with light text, and not over
  a dark one; the line shows at the first pick and not at the second.

**By hand, on each system:** a photograph of 40 megapixels; the picture changed
while Yori shows it; light and dark switched by the system; an editor that
paints its whole screen, with `program-background` at 1 and at 0.6.

## T5x.3b Boxes

`border`, `corners`, `shadow`, `blur-behind`, and the rest of `each-pane` with
`focused`.

- **New:** `ui/gpu/blur.rs` and its shader; shadows and corners in `paint.wgsl`.
- **Changed:** `ui/pane_card.rs`, the cards of `chat`, `shells` and the
  extension, `ui/list_cards.rs`, `ui/switcher_row.rs`.

**Tests that can fail:** a shot of each field against its approved one, at 1x
and 2x; the pixel in the middle of a see-through box with a shadow has none of
it; a blur is worked out once for ten frames of typing in front of it, and ten
times for ten behind (counted); the default frames, the same bytes.

**By hand:** the costs in layout-look-drawing.md, measured on a laptop's own
graphics on macOS and Windows, with the numbers put in place of the estimates.

## T5x.3c Fonts, and Scene

- **New:** `ui/text/font_set.rs`, `ui/look_assets/font_file.rs`,
  `layouts/scene/` with its pictures, fonts and licence (the fonts take about
  0.6 MB, to be measured).
- **Changed:** `ui/text.rs` (sets, letting go, no hinting),
  `ui/terminal/draw.rs` and its row caches, and each use of `App::cell`, which
  is removed so that the compiler finds them all; `model/pane/size.rs`' callers;
  `model/layouts.rs` (Scene is shipped); `THIRD_PARTY_NOTICES.md` and D32's list
  of fonts.

**Tests that can fail:**

- a click, a selection and a scroll land on the right cell in two panes with two
  fonts;
- **S-253, a font in a shared terminal:** the driver picks a layout with a
  larger one. The harness's daemon counts one resize; someone watching has the
  new size; then the watcher picks one, and none is counted;
- a font with no letters, one with absurd measures, one cut short: a notice, and
  the setting's font;
- a font with instructions, from a folder, draws the same as with them taken
  out;
- ten switches between two layouts with fonts, and the memory held at the end is
  that after the first;
- **S-252, every field and back:** a layout that uses every field against its
  approved shot, then `layout.reset`, and the frame is the same bytes as before
  (Q6). It grows with d and e. A test fails if the schema has a field the layout
  doesn't use.

**By hand:** Scene for a day's work, in light and dark, on a dense and an
ordinary screen; Japanese and emoji in it. **The owner approves its shot.**

## T5x.3d The window

- **New:** `ui/window_kind.rs`, `ui/window_edges.rs` (resizing), the sixth patch
  to winit with its entry in `YORI_PATCHES.md`.
- **Changed:** `ui/surface.rs` (the mode, the clear colour, making a window
  again), `ui/platform.rs`, `ui/scene/` (what moves the window), the commands.

**Tests that can fail:** what is asked against what each system can do gives the
right kind, for every pair, as a table; a smoke check on X11 under a compositor
turns it on and off, with the terminal, the focus and half-typed text the same
after; the shot keeps its opacity; a drag from a gap moves and one from a
`drag-edge` resizes.

**By hand,** as a run of Yori can't see its own desktop:

| On | What |
|---|---|
| macOS | Half see-through white is white; blur on and off; the buttons go and come back with no gap at the top; full screen and back |
| Windows 10 and 11 | See-through; the blink; the blur on 11 and the notice on 10; the line at the top; snapping; two windows, one of each |
| X11 | With and without a compositor; under two window managers |
| Wayland | Under two desktops, and one without the blur protocol; resizing by the edges |

If a system fails its row, that system is solid with a notice, and the slice
ships for the others.

## T5x.3e Moving pictures

- **New:** `ui/look_assets/animation.rs`, `ui/reduced_motion.rs`.
- **Changed:** `ui/frame_pacing.rs`, `ui/gpu.rs` (the last frame again with one
  picture changed).

**Tests that can fail:** with a clock given by the test, frames come at the
file's own times and at most 30 a second; a thousand frames hold the memory of
two; hidden, `idle` counts no wake; without an animation `idle` is as before the
slice; a step builds no scene (counted); a fifth picture stands still.

**By hand:** a minute of battery's use on a laptop, with and without; covered,
minimised, and on another desktop, on each system.

## Along with them

- **The schema and the guide** gain each slice's fields in the same change. The
  guide has a chapter on looks: where to begin, `opacity` and reading, sizes of
  pictures, licences of fonts, and what a stranger's font can do.
- `docs/product.md`: **Look**, in the glossary, with the first slice; "Its look
  is to come" goes.
- **"Save to layout"** keeps a look byte for byte, as it keeps every field it
  didn't change. **"Duplicate layout"** copies the pictures and fonts named.
- **Notices** go to the language packs with the slice that adds them.
