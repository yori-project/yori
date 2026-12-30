# Design T5x.2c: The layout file

Gate: [M5x](../gates/M5x.md) · Status: **Partly built** (2026-12-29; what
is built and what is left is at the end)

Part of [layout-files.md](layout-files.md): what a layout file holds, its
schema, and how it grows. [layout-reading.md](layout-reading.md) has how a file
is read, checked and written. Paths are in `crates/app/src`.

## Promises

1. **A layout runs nothing.** No field names a program, a script or an
   address. Only a validated picture path can open a file, inside that
   layout's own folder. Nothing is fetched or run (Q2).
2. **Any arrangement in the bounds is accepted.** No block is required, any
   may repeat, and a tree Yori wouldn't choose isn't an error (Q5).
3. **Every field has one meaning wherever it is allowed**, and is an error where
   it would mean nothing.
4. **Nothing Yori doesn't know is lost.** Unknown fields and block kinds are
   named, take no effect, and stay as they are when Yori writes the file (Q8).
5. **The schema and the reader agree**, but for the four rules a schema can't
   say (below).
6. **A layout that says less follows the theme.** A gap or padding left out is
   the theme's, so a layout looks right in any theme.

## The file

| Field | Value | Left out |
|---|---|---|
| `format` | `1` | An error |
| `root` | A node | An error |
| `$schema` | Text for editors. Never fetched or opened | Nothing |
| `note` | Text, for people. Allowed on any node too. Never shown or named | Nothing |

### A node

| Field | On | Value | Left out |
|---|---|---|---|
| `type` | all | `row`, `column`, `stack`, or a block | An error |
| `id` | all | 1 to 64 of `a-z`, `0-9`, `-`, `_`; unique in the file | Made from its type |
| `size` | not a float | pixels; `"rest"`; `{"rest": weight}`; `{"content": share}` | Its type's |
| `min`, `max` | not a float | pixels, or `{"inside": pixels}`: besides its own margins | Its type's; no `max` |
| `gap` | not a float or a first child | pixels, `"gap"`, `"inset"`: before it, after its sibling | `"gap"` |
| `padding` | all | one length, or `left`, `top`, `right`, `bottom` | 0; `"inset"` for the root |
| `hidden` | all | `true`, `false` | `false` |
| `folded` | not a float | `true`: a strip until it is unfolded | `false` |
| `drag-edge` | in a row | `"left"`, `"right"`: that edge can be dragged | None |
| | in a column | `"top"`, `"bottom"` | None |
| `if-no-room` | not a float | `"shrink"`, `"fold"`, `"close"`, `{"cover": pixels}` | Its type's |
| `priority` | not a float | 0 to 100: the higher keeps its room longer | By its place (below) |
| `narrow` | all | a list of `below` (window width) with `size`, `folded` or `hidden`; on a float `width`, `height` or `hidden` | Yori's rule (Q12) |
| `floats` | all | nodes over this one | None |
| `children` | row, column, stack | at least one node | An error |
| `head` | column | Shared controls in [layout-pieces](layout-pieces.md) | None |
| `bar`, `drop-order` | panes, terminal | Ordered controls and drop priority | Built-in bar and priority |
| `pieces` | tabs, account, machines, files, agents | Ordered controls or sections | Built-in arrangement |
| `card` | row, column | `true`: the sidebar's card behind it | `true` where it holds `machines`, `files`, `agents` or `account` itself |
| `first`, `switcher` | stack | a child's id; `"top"`, `"bottom"`, `"none"` | The first child and `top` |
| `folders` | `machines` | `false`: no folder trees in the rows | `true` |
| `lists` | `agents` | `"all"`, `"window"` | Question 6 |
| `shows` | `terminal` | `"picked"`, `"chosen"` | `"picked"` |

`"gap"` and `"inset"` are the theme's numbers (`LookNumbers`,
`model/blocks/yori.rs`). `size`, `min` and `max` run along the parent: a width
in a row, a height in a column. They include the padding and not the gap.

**What a type is, left alone:**

| Type | In a row: size, min, no room | In a column: size, min, no room |
|---|---|---|
| `panes`, `terminal` | rest, 200, shrink | rest, 200, shrink |
| `machines`, `files` | 260, 160, fold | rest, 0, shrink |
| `agents` | 300, 160, fold | content 0.4, 0, shrink |
| `account` | 260, 160, fold | its height, the same, shrink |
| `tabs` | rest, 200, shrink | the theme's strip, the same, shrink |
| `chat`, `shells` | 360, 280, close | rest, 200, close |
| `extension` | 394 less its gap, the same, close | rest, 200, close |
| `row`, `column`, `stack` | rest, what its children need that way, shrink with panes or a terminal in it, else fold | the same |
| `empty` | rest, 0, shrink | rest, 0, shrink |

`chat`, `shells` and `extension` have room only while one is open, as now.

**The rules that take an example:**

- **`min`.** `"min": 300` on a list in a row: made smaller by the window or by a
  drag, it stops at 300. A `size` under `min` isn't an error; `min` wins.
  `{"inside": 392}` on a column with 10 px of padding each side is 412.
- **`if-no-room`** is what happens once even `min` doesn't fit. A chat whose
  `size` and `min` are 360, beside panes of `min` 400, in 700 px (no gaps): `"close"` closes it and says so,
  `"fold"` makes it a strip of 44, `"shrink"` leaves it its `min` and the panes
  go short, and `{"cover": 760}` lays it over the panes while the row has less
  than 760.
- **`priority`** is who gets room first among siblings with a `size` in pixels.
  Lists A and B, both 300 with `min` 200, beside panes of `min` 400 in 850 px:
  450 is left for the two. With A at 60 and B at 50, A has 250 and B its 200.
  In 700 px not all three fit at their `min`: B folds to 44, and A has 256.
- **Left out, `priority` goes by place** (Q12: furthest goes first). Among
  siblings, the *middle* is each one that holds a `panes`; with none, each that
  holds a `terminal`; with none, each whose size is `rest`; with none, the first
  child. The nearer to a middle one, the longer it keeps its room; as near, the
  earlier in the file. One with a `priority` goes before all without.
- **`{"content": share}`** is for `machines`, `files`, `agents` and `account` in a
  column, whose rows have a length: as tall as its rows, but no more than its
  share where its siblings want room too. Anywhere else it is an error.
- **`drag-edge`** names the edge, so it is clear with `rest` on both sides or
  none. Dragging gives this node a size in pixels; siblings that are `rest` take
  up the difference, and with none it is left at the end. An edge with nothing
  beside it is an error.
- **The gap at a dragged edge.** The dragged node has the first 4 px of the gap,
  for the handle, and its neighbour the rest, even where that is under 0.
- **A folded node** is a strip: 36 px, and on each side the padding or 4 px, the
  more of the two. With a `head`, its content starts level with the panes of
  Yori's own layout.
- **`switcher`** is a row as high as the theme's strip, taken from the stack's
  own room. A child that isn't shown keeps its scroll. Jump anywhere lists the
  children even with `switcher` set to `none`. `stack.turn <node>` shows that
  child, turning any outer stacks to it too.
- **`narrow`** entries apply where the window is narrower than `below`; the
  smallest `below` wins for each field. **Against a person's drag:** the entry
  that applies has the say, and a drag made then is kept for that entry alone.
  Wider again, the size dragged there is back.

**A node in `floats`** has `width` and `height` (pixels, or
`{"share": 0 to 1}` of the node under it), and `at`: one of nine places
(`"top-left"`, `"top"`, … `"center"`), with `x` and `y`, the pixels in from
those sides. It is held inside the node under it, over earlier floats, and goes
with that node when it folds, closes or hides. A field for siblings on a float
(`size`, `min`, `gap`, `drag-edge`, `if-no-room`, `priority`) is an error: it has
none.

**Ids.** A node without one is called by its type, or `type-2`, `type-3` in
reading order where that is taken. Drags and hidden blocks are kept by id
(Q11), so the guide asks for an `id` on any node someone will change. If a
number moves, the kept change finds another value in the file and is dropped.

## Choices

- **One tree, or slots with rules:** a tree. It is the gate's (Q5), and the
  solver's own shape.
- **`gap` on each node, or once on its parent:** on each node, which is what
  the solver has (`Node::gap`). The sidebar has 12 px over the agents and none
  over the account, which one number on the parent can't say.
- **Floats in one list for the window, or on the node they float over:** on
  the node. A block pinned to the panes' corner then stays there when a
  sidebar is dragged.
- **Comments:** JSON has none, and a dialect would fail in the editors the
  schema is for. `note` is a field for them, on any node.
- **The names `min`, `max`, `if-no-room`, `priority` and `drag-edge`.** An
  earlier draft had the solver's words (`least`, `most`, `without-room`, `claim`,
  `edge`). People write these by hand, so they are the plain ones, and the
  solver keeps its own.

## Examples

Yori's own (`layouts/yori/layout.json` in the app's sources):

```json
{
  "format": 1,
  "root": {
    "type": "row", "id": "window", "padding": 0,
    "children": [
      {
        "type": "column", "id": "sidebar", "size": 260, "min": 200, "max": 400,
        "if-no-room": "fold", "drag-edge": "right", "head": ["logo", "collapse"],
        "padding": { "left": "inset", "top": "inset", "bottom": "inset" },
        "children": [
          { "type": "machines", "id": "machines" },
          { "type": "agents", "id": "agents", "gap": 12, "lists": "window" },
          { "type": "account", "id": "account", "gap": 0 }
        ]
      },
      {
        "type": "column", "id": "main", "min": { "inside": 392 }, "gap": "inset",
        "padding": { "top": "inset", "right": "inset", "bottom": "inset" },
        "children": [
          { "type": "tabs", "id": "tabs" },
          {
            "type": "row", "id": "beside", "gap": "inset", "min": 0,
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

The rules above give `yori()`'s numbers from this file, theme by theme: the
sidebar's right margin (4), the main column's left (`inset - 4`, so -4 with an
inset of 0) and least (392 and its margins), and the rail (`max(inset, 4) + 40`,
its top at `2 * inset + strip`). `claim` is the one field that differs, and only
in its number: the order among siblings of one kind of size is the same.

The smallest:

```json
{ "format": 1, "root": { "type": "panes" } }
```

Agents first, with chat at the foot and the machines in a stack (T5x.2d, for
its `terminal`):

```json
{
  "format": 1,
  "root": {
    "type": "row",
    "children": [
      {
        "type": "stack", "id": "lists", "size": 320, "min": 220, "max": 520, "drag-edge": "right",
        "first": "agents",
        "narrow": [{ "below": 900, "size": 240 }, { "below": 640, "hidden": true }],
        "children": [{ "type": "agents", "id": "agents" }, { "type": "machines", "id": "machines" }]
      },
      {
        "type": "column",
        "children": [
          { "type": "terminal", "id": "picked", "shows": "picked" },
          { "type": "chat", "size": 260, "min": 160 }
        ]
      }
    ]
  }
}
```

Panes under two floating blocks, the tabs at the foot (T5x.2d too):

```json
{
  "format": 1,
  "root": {
    "type": "column",
    "children": [
      {
        "type": "panes", "id": "work",
        "floats": [
          { "type": "agents", "at": "top-right", "x": 16, "y": 16, "width": 280, "height": { "share": 0.5 } },
          {
            "type": "terminal", "id": "log", "shows": "chosen",
            "at": "bottom-right", "x": 16, "y": 16, "width": 420, "height": 220,
            "narrow": [{ "below": 1000, "hidden": true }]
          }
        ]
      },
      { "type": "tabs" }
    ]
  }
}
```

## The schema

Beside the shipped layouts in the app's sources, and built into the app like the
themes. layout-reading.md says how it reaches the person's folder.

*Options.* A) Written by hand, with a test that both agree (two places for
each rule). B) Made from the Rust types the reader uses, by a derive, with
the limits as attributes there. C) Rust made from the schema (the reader's
errors would be the generator's). **Recommended: B.** Each rule then has one
place. A test makes it again and fails if the file in the sources differs, and
one command writes it. This adds a schema derive to the app and a validator
to its tests, both to pass D11's licence check. The build must confirm that
the derive takes a constant as a limit; if it doesn't, one test compares the
two for each.

**Where the two differ.** Q4 wants a file that breaks a rule to fail both.

- **Rules only the reader has:** unique ids, `first` naming a child, a field
  given twice, `min` over `max`, a `drag-edge` with nothing beside it, and the
  bounds on nodes, depth and bytes. JSON Schema can't say them.
- **What only the schema refuses:** a block kind and a field this version doesn't
  know. The reader takes them, so that later files open (Q8).
  The schema marks them, because in an editor they are nearly always typing
  mistakes, and a later Yori brings a later schema.

A table test holds a file for each rule and says which of the two refuses it.

## How the format grows

- **A new field or block kind needs no new `format`.** An older Yori names it
  and goes on. T5x.3a1 reads `look` on the root, with `theme`,
  `colors`, `background` and `each-pane` (`background` and `program-background`).
  Pictures are relative to the layout folder. Other nodes' looks and later
  fields get a notice ([layout-look-fields.md](layout-look-fields.md)).
  [T5x.4](layout-pieces.md) gives each bar and list its own vocabulary
  and extends `head`. The `card` field remains a short form of its look.
- **`format` rises only when a file would mean something else** to an older
  Yori. A later number is an error saying which Yori reads it. Every version
  reads all earlier formats.
- **A field's meaning and default never change** within a format. A golden
  copy of each release's shipped layouts is read by every later one, as
  `golden/0.1.1/layout.json` is for the saved state.

## What building it settled

- **`card` left out** is `true` only where every child is a list, the account
  or an `empty`: a row with `panes` beside a list isn't one card.
- **A card without a `head`** has its first list at its very top. A layout that
  wants air there gives the list a `padding` with a `top`.
- **`at` left out** on a float is `"center"`, `x` and `y` are 0, and `width` and
  `height` are needed.
- **An `id` in the file wins** over one made from a type, wherever each is.
- **A group's own least** leaves out children that close or cover, and counts
  those that fold at the width of their strip.
- **`folded` on a node**, and not only in `narrow`: a saved layout must be able
  to say that its sidebar is folded.
- **The schema** is generated in the reader's tests from its limits and
  vocabulary. `just layout-schema` writes it. Draft 7 tuple validation rules
  out a gap on the first child of a row or column. The tests check the shipped
  file and compare the reader and schema on each field in each position.
