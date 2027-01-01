# Design T5x.3: The fields of a look

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-29)

Part of [layout-look.md](layout-look.md). It adds two things to a layout's file:
`look`, on any node, and `window`, beside `root`. Paths are in `crates/app/src`.

`format` stays 1. An older Yori names both as fields it doesn't know and shows
the arrangement without them (layout-format.md, "How the format grows").

**It is built in parts** (layout-look-build.md). Until a field's part is built,
Yori says that it is for a later version and goes on, as it does for a block it
can't draw yet. In the first, `look` is on the root alone.

## `look`

On the root it is the whole window's. Every field may be left out.

| Field | Value | Reaches what is inside? |
|---|---|---|
| `theme` | `"dark"`, `"light"`, `"system"`, or the name of a theme's file, as in settings; or `{ "dark": name, "light": name }` | Yes |
| `colors` | A theme's colours by name, each with a new one | Yes, name by name |
| `sizes` | A theme's numbers by name: `pane.radius`, `pane.gap`, `pane.padding_x`, `pane.padding_y`, `pane.bar_height`, `chrome.inset`, `chrome.radius` | Yes, name by name |
| `terminal-font`, `ui-font`, `heading-font` | A font (below) | Yes, field by field |
| `each-pane` | A box for every pane of a `panes`, and for a `terminal` (below) | Yes, field by field |
| `background` | `"none"`, a layer, or a list of up to 64, the first at the back | No |
| `border` | `{ "width": 0 to 200, "color": … }` | No |
| `corners` | 0 to 10,000, or any of `top-left`, `top-right`, `bottom-right`, `bottom-left` | No |
| `shadow` | A shadow, a list of up to 16, or `"none"` | No |
| `blur-behind` | 0 to 200: how much what is drawn behind this node is blurred | No |

**Why two kinds.** Colours and fonts are how things in a place look, so they
reach everything in it, and the nearest node wins (Q6). A box is one thing in
one place: a border on the window isn't a border on each block. A float takes
from the node it floats over.

**What is inherited is worked out where it is used.** An `each-pane` on the root
that says `"ui.pane"`, or gives a colour for light and dark, takes both from the
node the pane is in: over a float with a light theme, its light one.

**[P6] The file says `color`,** as it says `center` already, and as the people
and agents who write such files will type. A theme's names stay as theme files
have them, so that one name works in both.

### A colour

- `"#RRGGBB"` or `"#RRGGBBAA"`;
- `"none"`: nothing at all;
- a theme's name for one, by its table and key: `"ui.accent"`,
  `"look.background"`, `"chrome.sidebar.current"`;
- `{ "color": either of these, "opacity": 0 to 1 }`;
- `{ "dark": a colour, "light": a colour }`. With one of the two missing, the
  field is as if it weren't there in that light.

**A name gives the node's final colour**: its own `theme` and all its `colors`
included. So with `"ui.accent": "#FFB000"` beside `"look.cursor": "ui.accent"`,
the cursor is amber, in either order.

- **A key that names itself** gets the colour as it came to the node:
  `"ui.accent": { "color": "ui.accent", "opacity": 0.5 }` is the accent, half as
  strong.
- **A loop of two or more** is an error, naming the first of them in the file.
- **On a list or the tab strip, `ui.*` is the colour that block is drawn with.**
  Yori's themes give the sidebar and the strip some of their own
  (`[chrome.sidebar]`, `[chrome.strip]`), and a name follows them there.

### `colors` and `sizes`

```json
"colors": { "ui.accent": "#FF8A5B", "look.palette": ["#101010", "…15 more"] }
```

The names are the theme file's tables and keys joined by a dot: `[ui]`,
`[chrome]`, `[chrome.sidebar]`, `[chrome.strip]`, `[look]`, `[syntax]` and
`[members]` in `colors`; the numbers of `[pane]` and `[chrome]` in `sizes`.
Lists (`look.palette`, and the three of `[members]`) are given whole, each entry
a colour.

**The order for the sidebar and the strip,** the last that says it winning: the
theme's `[ui]`; the theme's `[chrome.sidebar]` or `[chrome.strip]`; the layout's
`ui.*`; the layout's `chrome.sidebar.*` or `chrome.strip.*`. So changing
`ui.current` changes the current row everywhere, though the theme has one of its
own for the sidebar, and `chrome.sidebar.current` changes it there alone.

**What programs draw with has no opacity** (`[look]`): a terminal's colours are
solid values it can ask for, so an opacity given to one is passed over, as in a
theme file. See-through terminals are `each-pane`'s `background`.

**One setter.** `Theme::apply` (`model/theme/apply.rs`) sets a theme file's
values by table and key. It is split into reading TOML and `Theme::set(table,
key, value)`, which layouts call too, so a new theme key works in layouts the
day it exists, with the same limits and words. A test goes through every key of
the shipped theme file by both ways and compares.

### A layer

One of three, each with `opacity` from 0 to 1, where left out is 1:

- **A colour,** as above.
- **An image:** `{ "image": "images/hills.png" }`, with

  | Field | Value | Left out |
  |---|---|---|
  | `fit` | `"cover"` (fills, cut at the sides), `"contain"` (whole, with bars), `"stretch"`, `"tile"`, `"center"` (its own size: below) | `"cover"` |
  | `at` | The nine places floats have: which part stays in view | `"center"` |
  | `scale` | 0.01 to 100, for `tile` and `center` | 1 |
  | `blur` | 0 to 1: how far it is blurred, as a share of its own longer side. Worked out once, when it is read | 0 |
  | `plays` | `"always"`, `"focused"`, `"never"` | `"always"` |

  **Its own size:** at a `scale` of 1, one pixel of the file is one point of the
  window, by the file's own size, turned the right way up. A picture kept
  smaller on the GPU (layout-look-files.md) is drawn no smaller for it. A
  drawing (SVG) has the size it says.
- **A gradient:** `{ "gradient": "linear", "angle": any number of degrees,
  "stops": […] }`, where 0 goes up and 90 to the right; or `{ "gradient":
  "radial", "from": [x, y], "radius": r, "stops": […] }`, with `from` as shares
  of the box (`[0.5, 0.5]` left out) and `radius` as a share of the way to its
  furthest corner (1 left out). A stop is `{ "color": …, "at": 0 to 1 }`: 2 to
  64 of them, in order; without `at` they are spread evenly between those that
  have one. Two at one place make a hard edge.

`{ "dark": …, "light": … }` may stand for one layer or for the whole list.

### `border`, `corners` and `shadow`

A border lies inside the edge and takes no room, as Yori's do today: turning one
on moves nothing. A shadow is `{ "x": -1,000 to 1,000, "y": -1,000 to 1,000,
"blur": 0 to 400, "spread": -400 to 400, "color": … }`, 0 where left out. It
isn't drawn under its own box, so a see-through block has no dark patch in it.

### A font

| Field | Value | Left out |
|---|---|---|
| `family` | A font on this device, or one Yori ships, by name | The setting's |
| `file` | One in the layout's folder; not with `family` | |
| `bold`, `italic`, `bold-italic` | More files, with `file` | The same file, its weight changed where it can be |
| `size` | 6 to 72 for terminals, 9 to 24 for `ui-font`, 9 to 72 for headings | The setting's |
| `weight` | 100 to 900 | 400; 600 for headings |
| `line-height` | 0.5 to 5, in sizes | 1.55 for terminals; Yori's own for the others |
| `cell-width` | 0.25 to 5, in the font's own widths; terminals only | 1 |

Headings are what is drawn semibold today: the names of machines and dialogs,
and an empty view's title. The interface's rows have fixed heights, which is why
its sizes stop where the setting's do.

### `each-pane`

`background`, `border`, `corners`, `shadow` and `blur-behind`, as above, and:

| Field | Value | Left out |
|---|---|---|
| `focused` | The same fields again, for the pane with the keyboard. One given there wins over a plain one, even of a nearer node | Yori's ring |
| `program-background` | 0 to 1: how solid the backgrounds that programs draw are | 1 |

It is every pane's box: terminals, files, settings and the rest are panes alike.
A web page draws its own background and stays solid. The space inside a pane,
its bar's height and the gaps are the theme's numbers, in `sizes`.

**What is behind a terminal.** Today the whole terminal is filled whenever its
background differs from `ui.pane` (`ui/terminal/draw.rs`), and an empty cell
draws nothing. Where `each-pane.background` is given:

- the terminal's **own background isn't painted**, so what is seen is the
  layout's;
- one that **a program set itself** is, at `program-background`: that is, where
  the terminal's differs from the `look.background` it was given;
- so is the background of any cell that has one.

Where it isn't given, all is as today.

**[P8] A program's own colours stay solid** unless `program-background` says
otherwise. That is right for a coloured bar and may not be for an editor that
paints its whole screen, so it is a number and not a rule.

## What the box is

**A node's box is what is inside its `padding`**, which is where the sidebar's
card is drawn today. So `padding` is the air around a box. For air inside it,
put the box on a node around the one with the padding. The root is the
exception: its background covers the window to its edges, padding and gaps
included.

**[P7] What is behind shows through.** Blocks are drawn over what they are in. A
background with an `opacity` shows its parent's, then its parent's, down to the
root and, in a see-through window, to the desktop.

**What a field left out leaves.** Each part keeps what Yori draws there now,
alone:

| Node | Its box today | With only `border` given |
|---|---|---|
| Root | The theme's desk | The desk, with a border |
| A row or column with `card` | The chrome's card, its radius | The card, with a border |
| `tabs` | A pill for each session | The same pills on nothing, with a border around the strip |
| `panes`, `terminal` | Nothing; each pane has its card | A border around them all |
| A pane (`each-pane`) | `ui.pane`, `ui.border`, `pane.radius`, `ui.focus` | The card, with this border |
| `chat`, `shells`, `extension` | Their card | Their card, with this border |
| Any other | Nothing | The border alone |

`"card": true` stays, the short form of that look.

**The lists cover what scrolls out.** `sidebar_card.rs` paints bands in the
card's colour over rows that scrolled past, and then the desk again above and
below the card. Either would show on a picture. **Rows are cut at their view
instead, and no desk is painted, wherever the card or anything it is in has a
`background`**, the root's included. Lists that aren't in a column are cut
already.

**[P9] Corners don't cut what is inside.** A block near a round corner of the
box around it is drawn whole. Cutting it would need the inside drawn apart and
put back for each such box, at each frame. Give the block corners of its own, or
its box some padding.

**Not here:** one `opacity` for a whole block with its text. The gate doesn't
ask for it, and `opacity` on each colour says most of it.

## `window`

Beside `root`, since only a window has one:

| Field | Value | Left out |
|---|---|---|
| `behind` | `"see-through"`, `"blur"` | A solid window |
| `if-no-blur` | `"see-through"`, `"solid"` | `"see-through"` |
| `title-bar` | `"hidden"`, `"shown"` | As the system has it |

`"behind"` shows only where the root's background lets it. So with `behind`
given and no `background` on the root, the root has none, and not the theme's
desk. What each system can do is in
[layout-look-window.md](layout-look-window.md).

## Reading it

`read.rs` and `fields.rs` (`model/layouts/`) take the fields as they take the
others: each with its place in the text, limits, and a sentence for what is
wrong.

**A look must open in an older Yori,** or no field here can ever learn a new
word. A wrong value refuses a whole file (Q8), so in a `look` and in `window`:

| In the file | Here |
|---|---|
| A field Yori doesn't know, however deep | Named in a notice, and left out |
| A layer of a kind it doesn't know (`{ "pattern": … }`) | Named, and that layer is left out |
| A word it doesn't know, where a field takes words (`"fit": "zoom"`, `"gradient": "conic"`, a colour's name) | Named, and that field, colour or layer is left out |
| A wrong type, a number out of its range, a `#` colour that isn't one, a loop, two kinds in one layer | The card, and the last look that worked |

They are lowered to types in which the wrong can't be said: `Paint::{Color,
Image, Gradient}`, `ByScheme<T>`, `ColorRef::{Fixed, Named}`.

`resolve` is pure: from a look, the person's theme and light or dark, it gives
the theme, the fonts and the boxes to draw with. It runs when one of those
changes, not for each frame.

The schema gets the same types. The colour names are listed in it, for
completion in an editor, and made from the theme's own list of keys.

`layout-format.md`'s first promise is reworded in the first slice: *no string in
it is run or fetched, and the only files it opens are images and fonts in its
own folder.* The test that lists every field as naming no program, script or
address stays as it is.
