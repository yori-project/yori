# Design T5x.3: Building the look

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-29)

Part of [layout-look.md](layout-look.md): the order of the work and what proves
it. Each slice is merged alone, and gives the owner something to use that day.
Paths are in `crates/app/src` unless they say otherwise.

| Slice | What the owner can do after it |
|---|---|
| **T5x.3a1** The window's background | Put a picture or a gradient behind everything, see it through the terminals, change any colour or the theme, each for light and dark |
| **T5x.3a2** Any block | The same on any node, each terminal in its block's colours |
| **T5x.3b** Boxes | Borders, corners, shadows, a look for the pane with the keyboard, frosted glass, the spaces and sizes of panes |
| **T5x.3c** Fonts, and Scene | Any font, size, line height and cell width, for each block; pick Scene |
| **T5x.3d** The window | A see-through or blurred window, and no title bar |
| **T5x.3e** Moving pictures | An animated background |

Why this order: the first has what is seen most, with one theme for each window,
and the asset thread that c and e need. Fonts come after boxes because they
touch how terminals are sized, which is the part that can break something. The
window comes fourth because it differs on each system and must be tried on each.

**After each slice** the time to build a frame and `idle` are measured with
Yori's own layout, beside the numbers from before the first. The frames T5x.1
was held to were removed with it, so they are recorded again before the first
change.

## T5x.3a1 The window's background

On the root: `background` (colour, picture, linear and radial gradient),
`theme`, `colors`, and `each-pane` with `background` and `program-background`.
Each colour, layer and list for light and dark. What gives access, in the
person's own theme. A `look` on another node, and each field of a later slice,
gets the notice that it is for a later Yori.

- **New:** `model/look.rs` and `model/look/` (the types, `colours.rs`,
  `resolve.rs`), `model/layouts/read/look.rs` (reading them),
  `config/layout_files.rs` (paths and opening), `ui/look_assets.rs` and
  `ui/look_assets/` (the thread, decoding, scaling), `ui/gpu/paint.rs` with its
  shader, `ui/dressed.rs` (the look each window is drawn in).
- **Changed:** `model/theme/apply.rs` (the shared setter), `config/watch.rs`
  (the folders of the files named), `ui/scene/frame.rs`, the pane's card,
  `ui/list_cards.rs` (rows cut), `ui/terminal/draw.rs` (what is behind a
  terminal), `ui/settings_apply.rs` (a theme for each window), `ui/gpu.rs`.
- **First, alone, with nothing new to see:** the frames recorded; then one
  function for a pane's card, which eight files draw by hand today
  (`pane_card.rs`, `viewer.rs`, `browser.rs`, `form.rs`, `history.rs`,
  `changes.rs`, `worktrees.rs`, `agents_view.rs`).

**Tests that can fail:**

- every key of the shipped theme file, set by the theme's reader and by a
  layout's: the same theme (fails if either gains a key alone);
- names: the final colour in either order, a key naming itself, a loop, a name
  in each light; the four steps of the order for the sidebar and the strip;
- a look with a field, a kind and a word nobody knows opens, with a notice for
  each;
- every path in a table of 30 (`..`, links, a folder that is a link, a pipe,
  `con.png`, mixed case), on each system;
- **S-251, a stranger's look:** files that lie about their size, unpack to
  gigabytes, end early; a drawing with another inside; a decoder that panics and
  one that never returns (by hooks); the worst JPEG, with Yori's peak memory
  under 1 GiB more than before; 64 layers over 64 panes. Yori goes on, and each
  has its notice;
- a photograph lying on its side is turned; a picture in the middle at `scale` 1
  has the file's own size, though it is kept smaller;
- behind a terminal: `look.background` unlike `ui.pane`, `ui.pane` with an
  opacity, and a background the program set. The pixel under an empty cell is
  the picture's and the pane's colours mixed as worked out, but for the last;
- no desk is painted beside a sidebar's card over a picture;
- light and dark switched, and a picture saved again: no frame without a
  picture;
- **each place that gives access,** in a layout that sets every colour the same:
  the same pixels as in Yori's own layout;
- a look picked, then `layout.reset`: the frame from before, the same bytes;
- Yori's own frames, the same bytes.

**By hand, on each system:** a phone's photograph; the picture changed while
Yori shows it; light and dark switched by the system; an editor that paints its
whole screen, with `program-background` at 1 and at 0.6.

## T5x.3a2 Any block

`look` on any node: `theme` and `colors` for all in it, `background` for itself,
`each-pane` for its panes. Drawing takes a node's theme where it takes the
window's, and each terminal is told its own colours.

**Tests that can fail:** nearest wins, in a tree of three levels worked out by
hand; a nearer `theme` drops the changes further out; an outer `each-pane` with
a name and with two lights, used inside a node with another theme; two terminals
side by side that ask for their colours get two answers; **S-252, every field
and back:** a layout that uses every field so far against its approved shot,
then `layout.reset`, and the frame is the same bytes as before (Q6). It grows
with each slice, and a test fails if the schema has a field it doesn't use.

## T5x.3b Boxes

`border`, `corners`, `shadow`, `blur-behind`, the rest of `each-pane` with
`focused`, `sizes`, and a picture's own `blur`. The theme's numbers get wider
limits in the shared setter, for theme files too: 32, 18 and 24 for the gap, the
radius and the inset hold back more than Yori needs.

- **New:** `ui/gpu/blur.rs` and its shader; shadows and corners in `paint.wgsl`.
- **Changed:** `ui/pane_card.rs`, the cards of `chat`, `shells` and the
  extension, `ui/list_cards.rs`, `ui/switcher_row.rs`; for `sizes`,
  `model/layouts/lower.rs`, `model/workspace/geometry.rs` and `ui/chrome.rs`,
  since a gap or a padding by node changes what the solver is given and the size
  of terminals.

**Tests that can fail:** a shot of each field against its approved one, at 1x
and 2x; the pixel in the middle of a see-through box with a shadow has none of
it; a change of `sizes` resizes a shared terminal once (S-253's first half); an
outer `focused` border wins over a nearer plain one; the default frames, the
same bytes.

**By hand:** the costs in layout-look-drawing.md, measured on a laptop's own
graphics on macOS and Windows, with the numbers put in place of the estimates.

## T5x.3c Fonts, and Scene

With it, the line about text that is hard to read (question 9): `readable.rs`,
and the names kept so that it is said once.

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
- a font with no letters, one with absurd measures, one cut short, one with a
  glyph a million units wide, one whose rules panic (by a hook) and one that is
  slow: a notice, and the setting's font;
- text hard to read is found over a white picture with light text, and not over
  a dark one; the line shows at the first pick and not at the second;
- a font with instructions, from a folder, draws the same as with them taken
  out;
- ten switches between two layouts with fonts, and the memory held at the end is
  that after the first;
- S-252 with the fonts.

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
