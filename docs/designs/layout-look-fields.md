# Design T5x.3: The fields of a look

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-29)

Part of [layout-look.md](layout-look.md). It adds two things to a layout's file:
`look`, on any node, and `window`, beside `root`. Paths are in `crates/app/src`.

`format` stays 1. An older Yori names both as fields it doesn't know and shows
the arrangement without them (layout-format.md, "How the format grows").

## `look`

On the root it is the whole window's. Every field may be left out.

| Field | Value | Reaches what is inside? |
|---|---|---|
| `theme` | `"dark"`, `"light"`, `"system"`, or a theme's name; or `{ "dark": name, "light": name }` | Yes |
| `colors` | A theme's colours by name, each with a new one | Yes, name by name |
| `sizes` | A theme's numbers by name: `pane.radius`, `pane.gap`, `pane.padding_x`, `pane.padding_y`, `pane.bar_height`, `chrome.inset`, `chrome.radius` | Yes, name by name |
| `terminal-font`, `ui-font`, `heading-font` | A font (below) | Yes, field by field |
| `each-pane` | A box for every pane of a `panes`, and for a `terminal` (below) | Yes, field by field |
| `background` | `"none"`, a layer, or a list of up to 8, the first at the back | No |
| `border` | `{ "width": 0 to 32, "color": … }` | No |
| `corners` | 0 to 200, or any of `top-left`, `top-right`, `bottom-right`, `bottom-left` | No |
| `shadow` | A shadow, a list of up to 4, or `"none"` | No |
| `blur-behind` | 0 to 64: how much what is drawn behind this node is blurred | No |

**Why two kinds.** Colours and fonts are how things in a place look, so they
reach everything in it, and the nearest node wins (Q6). A box is one thing in
one place: a border on the window isn't a border on each block. A float takes
from the node it floats over.

**[P6] The file says `color`,** as it says `center` already, and as the people
and agents who write such files will type. A theme's names stay as theme files
have them, so that one name works in both.

### A colour

- `"#RRGGBB"` or `"#RRGGBBAA"`;
- a theme's name for one, by its table and key: `"ui.accent"`,
  `"look.background"`, `"chrome.sidebar.current"`;
- `{ "color": either of these, "opacity": 0 to 1 }`;
- `{ "dark": a colour, "light": a colour }`. With one of the two missing, the
  field is as if it weren't there in that light.

A name gives the colour as it is **at that node**, changes included. Inside
`colors` itself it gives the colour as it came to the node, before this node's
own changes, so no two can point at each other.

### `colors` and `sizes`

```json
"colors": { "ui.accent": "#FF8A5B", "look.palette": ["#101010", "…15 more"] }
```

The names are the theme file's tables and keys joined by a dot: `[ui]`,
`[chrome]`, `[chrome.sidebar]`, `[chrome.strip]`, `[look]`, `[syntax]` and
`[members]` in `colors`; the numbers of `[pane]` and `[chrome]` in `sizes`.
Lists (`look.palette`, and the three of `[members]`) are given whole, each entry
a colour.

**One setter.** `Theme::apply` (`model/theme/apply.rs`) sets a theme file's
values by table and key. It is split into reading TOML and `Theme::set(table,
key, value)`, which layouts call too, so a new theme key works in layouts the
day it exists, with the same limits and words. A test goes through every key of
the shipped theme file by both ways and compares.

A `[chrome]` value for a theme that has no floating cards takes no effect and
says nothing: which theme it is, is the person's choice.

### A layer

One of three, each with `opacity` from 0 to 1 where left out is 1:

- **A colour,** as above.
- **An image:** `{ "image": "images/hills.png" }`, with

  | Field | Value | Left out |
  |---|---|---|
  | `fit` | `"cover"` (fills, cut at the sides), `"contain"` (whole, with bars), `"stretch"`, `"tile"`, `"center"` (its own size) | `"cover"` |
  | `at` | The nine places floats have: which part stays in view | `"center"` |
  | `scale` | 0.05 to 20, for `tile` and `center` | 1 |
  | `blur` | 0 to 64 pixels, worked out once when it is read | 0 |
  | `plays` | `"always"`, `"focused"`, `"never"` | `"always"` |

- **A gradient:** `{ "gradient": "linear", "angle": 0 to 360, "stops": […] }`,
  where 0 goes up and 90 to the right; or `{ "gradient": "radial", "from": [x,
  y], "radius": r, "stops": […] }`, with `from` as shares of the box (`[0.5,
  0.5]` left out) and `radius` as a share of the way to its furthest corner (1
  left out). A stop is `{ "color": …, "at": 0 to 1 }`: 2 to 8 of them, in order;
  without `at` they are spread evenly.

`{ "dark": …, "light": … }` may stand for one layer or for the whole list.

### `border`, `corners` and `shadow`

A border lies inside the edge and takes no room, as Yori's do today: turning one
on moves nothing. A shadow is `{ "x": -200 to 200, "y": -200 to 200, "blur": 0
to 200, "spread": -100 to 100, "color": … }`, 0 where left out. It isn't drawn
under its own box, so a see-through block has no dark patch in it.

### A font

| Field | Value | Left out |
|---|---|---|
| `family` | A font on this device, or one Yori ships, by name | The setting's |
| `file` | One in the layout's folder; not with `family` | |
| `bold`, `italic`, `bold-italic` | More files, with `file` | The same file, its weight changed where it can be |
| `size` | 6 to 72 for terminals, 9 to 24 for `ui-font`, 9 to 72 for headings | The setting's |
| `weight` | 100 to 900 | 400; 600 for headings |
| `line-height` | 0.8 to 3, in sizes | 1.55 for terminals; Yori's own for the others |
| `cell-width` | 0.5 to 3, in the font's own widths; terminals only | 1 |

Headings are what is drawn semibold today: the names of machines and dialogs,
and an empty view's title. The interface's rows have fixed heights, which is why
its sizes stop where the setting's do.

### `each-pane`

`background`, `border`, `corners`, `shadow` and `blur-behind`, as above, and:

| Field | Value | Left out |
|---|---|---|
| `focused` | The same fields again, for the pane with the keyboard | Yori's ring |
| `program-background` | 0 to 1: how solid the backgrounds that programs draw are | 1 |

It is every pane's box: terminals, files, settings and the rest are panes alike.
A web page draws its own background and stays solid. The space inside a pane,
its bar's height and the gaps are the theme's numbers, in `sizes`.

**[P8] A program's own colours stay solid** unless `program-background` says
otherwise. An empty cell already draws nothing (`ui/terminal/draw.rs`), so a
see-through pane shows the picture behind plain text, while a program that
paints its whole screen covers it. That is right for a coloured bar and may not
be for an editor, so it is a number and not a rule.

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
card's colour over rows that scrolled past, which would show on a picture. A
card with a `background` cuts its rows at their view instead, as lists that
aren't in a column do already.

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
wrong. They are lowered to types in which the wrong can't be said:

- `Look { theme, colors, sizes, fonts, each_pane, own: OwnBox }`, `None` for a
  part not given;
- `Paint::{Color, Image, Gradient}`, `ByScheme<T>`, `ColorRef::{Fixed, Named}`.

`resolve_look(tree, settings_theme)` is pure: it walks the tree once and gives
each node its theme, its fonts and its box. It runs when the tree, the theme or
light and dark change, not for each frame. Nodes that change nothing share their
parent's `Rc`, so a layout without a look has one of each.

The schema gets the same types. The colour names are listed in it, for
completion in an editor, and made from the theme's own list of keys.

`layout-format.md`'s first promise is reworded in the first slice: *no string in
it is run or fetched, and the only files it opens are images and fonts in its
own folder.* The test that lists every field as naming no program, script or
address stays as it is.

## Examples

**A small one.** Yori's arrangement over a gradient, following light and dark:

```json
{
  "format": 1,
  "root": {
    "type": "row",
    "look": {
      "background": {
        "dark": { "gradient": "linear", "angle": 160, "stops": [{ "color": "#1B1030" }, { "color": "#0A0A12" }] },
        "light": { "gradient": "linear", "angle": 160, "stops": [{ "color": "#FFE9D6" }, { "color": "#DDE9FF" }] }
      },
      "each-pane": { "background": { "color": "ui.pane", "opacity": 0.75 } }
    },
    "children": [
      { "type": "machines", "size": 260, "drag-edge": "right" },
      { "type": "column", "children": [{ "type": "tabs" }, { "type": "panes" }] }
    ]
  }
}
```

**A rich one.** An amber screen at night: a pinned theme, its own fonts, a glow
around the pane with the keyboard, a log in a frosted float, a window without a
bar:

```json
{
  "format": 1,
  "note": "Late shift. The fonts are in fonts/, with their licence.",
  "window": { "behind": "blur", "if-no-blur": "solid", "title-bar": "hidden" },
  "root": {
    "type": "row", "id": "window", "padding": 24,
    "look": {
      "theme": "dark",
      "colors": {
        "ui.accent": "#FFB000",
        "ui.current": { "color": "#FFB000", "opacity": 0.18 },
        "ui.text": "#FFE2A8",
        "look.foreground": "#FFC857",
        "look.background": "#140C02",
        "look.cursor": "ui.accent",
        "syntax.keyword": "#FF7A3D"
      },
      "sizes": { "pane.gap": 20, "pane.padding_x": 20, "pane.padding_y": 16, "pane.radius": 2 },
      "terminal-font": {
        "file": "fonts/terminal.ttf", "bold": "fonts/terminal-bold.ttf",
        "size": 15, "line-height": 1.3, "cell-width": 1.05
      },
      "ui-font": { "family": "IBM Plex Sans", "size": 13, "weight": 500 },
      "heading-font": { "file": "fonts/heading.otf", "size": 20, "weight": 700 },
      "background": [
        { "color": "#0B0700", "opacity": 0.82 },
        { "image": "images/grain.png", "fit": "tile", "scale": 0.5, "opacity": 0.12 },
        {
          "gradient": "radial", "from": [0.7, 0.1], "radius": 0.9,
          "stops": [{ "color": "#FFB00033" }, { "color": "#FFB00000" }]
        }
      ],
      "each-pane": {
        "background": { "color": "look.background", "opacity": 0.7 },
        "border": { "width": 1, "color": { "color": "ui.accent", "opacity": 0.25 } },
        "program-background": 0.8,
        "focused": {
          "border": { "width": 2, "color": "ui.accent" },
          "shadow": [
            { "blur": 28, "color": "#FFB00066" },
            { "y": 12, "blur": 40, "color": "#00000099" }
          ]
        }
      }
    },
    "children": [
      {
        "type": "agents", "id": "agents", "size": 280, "min": 200, "drag-edge": "right",
        "look": {
          "background": { "color": "ui.window", "opacity": 0.5 },
          "border": { "width": 1, "color": "ui.border" },
          "corners": { "top-left": 28, "top-right": 2, "bottom-right": 28, "bottom-left": 2 }
        }
      },
      {
        "type": "panes", "id": "work", "gap": 20,
        "floats": [
          {
            "type": "terminal", "id": "log", "shows": "chosen",
            "at": "bottom-right", "x": 24, "y": 24, "width": 440, "height": 220,
            "look": {
              "theme": "light",
              "terminal-font": { "size": 11 },
              "each-pane": {
                "background": { "color": "ui.pane", "opacity": 0.55 },
                "corners": 18,
                "blur-behind": 24,
                "shadow": { "y": 16, "blur": 48, "color": "#00000080" }
              }
            }
          }
        ]
      }
    ]
  }
}
```

**Scene,** which ships (`layouts/scene/` in the app's sources). The picture is
question 10's:

```json
{
  "format": 1,
  "root": {
    "type": "row", "id": "window", "padding": 16,
    "look": {
      "background": {
        "dark": { "image": "images/hills-night.svg", "at": "bottom" },
        "light": { "image": "images/hills-day.svg", "at": "bottom" }
      },
      "terminal-font": {
        "file": "fonts/IBMPlexMono-Regular.ttf", "bold": "fonts/IBMPlexMono-Bold.ttf",
        "italic": "fonts/IBMPlexMono-Italic.ttf", "bold-italic": "fonts/IBMPlexMono-BoldItalic.ttf",
        "line-height": 1.5
      },
      "sizes": { "pane.gap": 14, "pane.radius": 16 },
      "each-pane": {
        "background": { "color": "ui.pane", "opacity": 0.72 },
        "blur-behind": 18,
        "border": {
          "width": 1,
          "color": { "dark": "#FFFFFF24", "light": "#FFFFFF99" }
        },
        "shadow": { "y": 10, "blur": 32, "color": { "dark": "#00000073", "light": "#3A4A6B40" } }
      }
    },
    "children": [
      {
        "type": "column", "id": "sidebar", "size": 250, "min": 200, "max": 400,
        "if-no-room": "fold", "drag-edge": "right", "head": ["logo", "collapse"], "card": true,
        "look": {
          "background": { "color": "ui.window", "opacity": 0.6 },
          "blur-behind": 24
        },
        "children": [
          { "type": "machines", "id": "machines" },
          { "type": "agents", "id": "agents", "gap": 12, "lists": "window" },
          { "type": "account", "id": "account", "gap": 0 }
        ]
      },
      {
        "type": "column", "id": "main", "gap": 14, "min": 360,
        "children": [
          { "type": "tabs", "id": "tabs" },
          {
            "type": "row", "id": "beside", "min": 0,
            "children": [
              { "type": "panes", "id": "panes", "min": 360 },
              { "type": "chat", "id": "chat", "min": 360 },
              { "type": "shells", "id": "shells", "min": 360 },
              { "type": "extension", "id": "extension", "priority": 1, "if-no-room": { "cover": 684 } }
            ]
          }
        ]
      }
    ]
  }
}
```
