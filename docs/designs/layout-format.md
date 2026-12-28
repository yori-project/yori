# Design T5x.2: The layout file

Gate: [M5x](../gates/M5x.md) · Status: **Draft, not reviewed**

What a layout file holds, how it is read and checked, its schema, and how it
grows. [layout-files.md](layout-files.md) says how a layout is applied and
switched, and [layout-blocks.md](layout-blocks.md) what the blocks need so
that a file can put them anywhere. Paths are in `crates/app/src` unless they
start with `docs/`.

## Promises

1. **A layout runs nothing.** No field names a program, a script or an
   address, and no string in it is opened, fetched or run (Q2).
2. **Any arrangement in the bounds is accepted.** No block is required, any
   may repeat, and a tree Yori wouldn't choose isn't an error (Q5).
3. **Reading a file a stranger wrote is safe.** It takes bounded time and
   memory, never waits, and reads nothing outside the layout's folder.
4. **An error says what is wrong, where and what would be right**: the line
   and column, the node, and the values allowed.
5. **Nothing Yori doesn't know is lost.** Unknown fields and block kinds are
   named, take no effect, and stay as they are when Yori writes the file (Q8).
6. **The schema and the reader agree**, but for the four rules a schema can't
   say (below).
7. **A layout that says less follows the theme.** A gap or padding left out is
   the theme's, so a layout looks right in any theme.

## The folder

`layouts/<name>/layout.json` in the config folder. The folder's name is the
layout's only name, so there is nothing to keep in step with it. It is 1 to 64
characters, with no control character or path separator and no dot at its
start. `yori`, `focus`, `agents` and `scene`, in any case, are Yori's own: a
folder so named is left out and named in the problems, as a theme file called
`dark` is (`config.rs`, `load_theme`).

Yori writes two files of its own in `layouts/`, and again whenever they differ
from the build's: `layout.schema.json` and `GUIDE.md`. They are where "Copy
for agent" points, so they must be on the disk and match the running version.

## The file

| Field | Value | Left out |
|---|---|---|
| `format` | `1` | An error |
| `$schema` | A string for editors. Never fetched or opened | Nothing |
| `root` | A node | An error |

### A node

| Field | On | Value | Left out |
|---|---|---|---|
| `type` | all | `row`, `column`, `stack`, or a block | An error |
| `id` | all | 1 to 64 of `a-z`, `0-9`, `-`, `_`; unique in the file | Made from its type (below) |
| `size` | all | pixels; `"rest"`; `{"rest": weight}`; `{"content": share}` | Its type's |
| `least`, `most` | all | pixels, or `{"inside": pixels}`: besides its own margins | Its type's least; no most |
| `gap` | all | pixels, `"gap"` or `"inset"`: between it and the sibling before it | `"gap"` |
| `padding` | all | one length, or `left`, `top`, `right`, `bottom` | 0; `"inset"` for the root |
| `hidden` | all | `true`, `false` | `false` |
| `edge` | all | `true`: the edge towards its `rest` sibling can be dragged | `false` |
| `without-room` | all | `"shrink"`, `"fold"`, `"close"`, `{"cover": pixels}` | Its type's |
| `claim` | all | 0 to 255: who takes room first, lowest first | By distance from the panes |
| `narrow` | all | a list of `below` (window width) with any of `size`, `folded`, `hidden` | Yori's rule (Q12) |
| `floats` | all | nodes over this one | None |
| `children` | row, column, stack | nodes | An error |
| `head` | column | any of `"logo"`, `"collapse"`, in order | None |
| `card` | row, column | `true`: the sidebar's card behind it | `true` where it holds `machines`, `files`, `agents` or `account` itself |
| `first`, `switcher` | stack | an id; `"top"`, `"bottom"`, `"none"` | The first child; `"top"` |
| `folders` | `machines` | `false`: no folder trees in the rows | `true` |
| `shows` | `terminal` | `"picked"`, `"chosen"` | `"picked"` |

`"gap"` and `"inset"` are the theme's numbers (`LookNumbers`,
`model/blocks/yori.rs`). `size`, `least` and `most` run along the parent: a
width in a row, a height in a column. They include the padding and not the
gap.

**A node in `floats`** has `width` and `height` (pixels, or
`{"share": 0 to 1}` of the node under it) in place of `size`, and `at`:
one of nine places (`"top-left"`, `"center"`, `"bottom"` and so on), with `x`
and `y`, the pixels in from that place's sides. It is held inside the node
under it. Later floats are over earlier ones. A float's `narrow` can hide it.

**What a type is, left alone:**

| Type | In a row | In a column | Least | Without room |
|---|---|---|---|---|
| `panes`, `terminal` | rest | rest | 200 | shrink |
| `machines`, `files` | 260 | rest | 160 | fold |
| `agents` | 300 | its content, 0.4 | 160 | fold |
| `chat`, `shells` | 360 | rest | 280 | close |
| `extension` | its pages' width | rest | that width | close |
| `tabs` | rest | the theme's strip | the strip | shrink |
| `account` | 260 | its height | its height | fold |
| `row`, `column`, `stack` | rest | rest | what its children need | shrink if it holds panes or a terminal, else fold |
| `empty` | rest | rest | 0 | shrink |

`chat`, `shells` and `extension` have room only while one is open, as now.

**Ids.** A node without one is called by its type, or `type-2`, `type-3` in
reading order where that is taken. Drags and hidden blocks are kept by id
(Q11), so the guide asks for an `id` on any node someone will change. A
number moves when a node is added before it. The kept change then finds
another value in the file and is dropped, never applied to the wrong node
unless both said the same.

### Choices

- **One tree, or slots with rules:** a tree. It is the gate's (Q5), and the
  solver's own shape.
- **`gap` on each node, or once on its parent:** on each node, which is what
  the solver has (`Node::gap`). The sidebar has 12 px over the agents and none
  over the account, which one number on the parent can't say.
- **Floats in one list for the window, or on the node they float over:** on
  the node. A block pinned to the panes' corner then stays there when a
  sidebar is dragged.
- **Comments:** none. JSON has none, and a dialect would fail in the editors
  the schema is for. An unknown field, such as `"note"`, is kept and named.

## Examples

Yori's own (`layouts/yori/layout.json` in the app's sources):

```json
{
  "$schema": "../layout.schema.json",
  "format": 1,
  "root": {
    "type": "row", "id": "window", "padding": 0,
    "children": [
      {
        "type": "column", "id": "sidebar", "size": 260, "least": 200, "most": 400,
        "without-room": "fold", "claim": 0, "edge": true, "head": ["logo", "collapse"],
        "padding": { "left": "inset", "top": "inset", "bottom": "inset" },
        "children": [
          { "type": "machines", "id": "machines", "least": 0 },
          { "type": "agents", "id": "agents", "least": 0, "gap": 12 },
          { "type": "account", "id": "account", "gap": 0 }
        ]
      },
      {
        "type": "column", "id": "main", "least": { "inside": 392 }, "gap": "inset",
        "padding": { "top": "inset", "right": "inset", "bottom": "inset" },
        "children": [
          { "type": "tabs", "id": "tabs" },
          {
            "type": "row", "id": "beside", "gap": "inset", "least": 0,
            "children": [
              { "type": "panes", "id": "panes", "least": 360 },
              { "type": "chat", "id": "chat", "least": 360, "claim": 1 },
              { "type": "shells", "id": "shells", "least": 360, "claim": 2 },
              { "type": "extension", "id": "extension", "claim": 0, "without-room": { "cover": 684 } }
            ]
          }
        ]
      }
    ]
  }
}
```

**The gap beside a dragged edge.** The dragged node's slot takes the first
4 px of it and its neighbour the rest, so the handle sits in the gap. That is
what `SHORT_OF_EDGE` does in `yori.rs` today, as a rule for any edge. With it
this file gives `yori()`'s numbers in every theme, and a test compares the two
trees.

The smallest:

```json
{ "format": 1, "root": { "type": "panes" } }
```

Agents first, with chat at the foot and the machines in a stack:

```json
{
  "format": 1,
  "root": {
    "type": "row",
    "children": [
      {
        "type": "stack", "id": "lists", "size": 320, "least": 220, "most": 520, "edge": true,
        "first": "agents",
        "narrow": [{ "below": 900, "size": 240 }, { "below": 640, "hidden": true }],
        "children": [{ "type": "agents", "id": "agents" }, { "type": "machines", "id": "machines" }]
      },
      {
        "type": "column",
        "children": [
          { "type": "terminal", "id": "picked", "shows": "picked" },
          { "type": "chat", "size": 260, "least": 160 }
        ]
      }
    ]
  }
}
```

Panes under two floating blocks, the tabs at the foot:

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

## Reading

Off the window's thread, on the config thread, in this order. The first step
that fails ends it.

1. **Open.** The folder `layouts/<name>` may be a link, so that a person can
   keep their layouts elsewhere. **Nothing in it may be:** `layout.json` is
   opened from the folder's handle without following a link, and must be a
   regular file. `files::read_raw` follows links (`config/files.rs`), so this
   is a function of its own, built on the same checks.
2. **Size.** At most 4 MiB, by reading one byte more, as `read_raw` does. The
   1 MiB of `MAX_FILE` stays for the other files.
3. **Text.** UTF-8, then JSON.
4. **Nodes.** Read from the top, counting as it goes: it stops at the 1,001st
   node, or below the 32nd level, before going further in. Floats count in
   both. Each node is read as a map of raw values, so every field has its
   place in the text, a field given twice is found, and an unknown one is kept
   as written. That needs serde_json's `raw_value` feature, which isn't on.
5. **Each field**, by its type and limits.
6. **The whole tree:** ids are unique, `first` names a child, a row, column or
   stack has at least one child.

Then the tree is **lowered** to `blocks::Node` with the theme's numbers, a
pure function run again when the theme changes, as `apply_theme` calls
`yori()` today (`ui/settings_apply.rs`).

**Why not follow links inside the folder.** A layout is copied from others. A
`layout.json` that links to a private file would have that file's text put in
"Copy for agent". *Options:* A) follow them as the other config files do (a
leak by one press); B) follow them where they stay in the folder (safe, more
to get right, and of little use); C) refuse them, and say that the folder may
be the link. **Recommended: C.** The cost is real: some tools for keeping
config files link each file, and those people must link the folder.

### Limits

| What | Limit | Why |
|---|---|---|
| Pixels | 0 to 10,000 | Finite sums at any scale. |
| Weight | Over 0, to 1,000 | A lone 0 divides by 0 (`gives_way`, `arrange/lengths.rs`). |
| Share | Over 0, to 1 | |
| `narrow` | 16 entries | |
| Layouts listed | 256 | Names only are read; a file is read when a window uses it. |

JSON has no infinity or NaN, and serde_json refuses `1e999`. The limits
refuse the rest. `least` over `most` is an error. **A size under `least` isn't:**
the least wins, as in the solver.

### What isn't an error

| In the file | What happens | Said |
|---|---|---|
| A block kind this version doesn't know | It takes no room, nor its children | A notice names it and its line |
| A field it doesn't know | Nothing | A notice, with the nearest known name |
| No child of a row is `rest` | Room is left at its end | |
| Leasts wider than the window | The rule for a narrow window (Q12) | |
| Every block hidden | An empty window; the reset key works | |

A notice is a line in the problems (`Loaded.problems`), so `account` and
Settings show it. It isn't an error card: the layout works.

### What an error says

One sentence, then where. The first error only: later ones often follow from
it.

> **Your layout "work" has a mistake.** `size` of `lists` is "wide". It can be
> a number of pixels, "rest", {"rest": 2} or {"content": 0.4}.
> `layouts/work/layout.json`, line 12, column 17 (`root.children[0].size`)

The words are messages with English and Japanese texts like all others
(`languages/`). A type error carries the path, the line and the column,
which `Problem` has only the line of (`model/mod.rs`). So a layout's error is
a type of its own, and only it knows how to say itself.

## The schema

`layouts/layout.schema.json`, beside the shipped layouts in
the app's sources and built into the app, like the themes.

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

- **Four rules only the reader has:** unique ids, `first` naming a child, a
  field given twice, and the bounds on nodes, depth and bytes. JSON Schema
  has no way to say them across a tree.
- **Two things only the schema refuses:** a block kind and a field this
  version doesn't know. The reader takes them, so that later files open (Q8).
  The schema marks them, because in an editor they are nearly always typing
  mistakes, and a later Yori brings a later schema.

A table test holds a file for each rule and says which of the two refuses it.

## How the format grows

- **A new field or block kind needs no new `format`.** An older Yori names it
  and goes on. T5x.3 adds `look` to any node, and the images and fonts in the
  folder; T5x.4 adds `pieces` to `panes`, `tabs`, `machines`, `agents` and
  `account`, and lets `logo` and `collapse` go in any bar.
- **`head` and `card` stay.** T5x.4 makes `head` take any piece, and `card` is
  the short form of the look it stands for.
- **`format` rises only when a file would mean something else** to an older
  Yori. A later number is an error saying which Yori reads it. Every version
  reads all earlier formats.
- **A field's meaning and default never change** within a format. A golden
  copy of each release's shipped layouts is read by every later one, as
  `golden/0.1.1/layout.json` is for the saved state.

## Writing

Yori writes a layout only when asked ("Save to layout", "Duplicate", and the
editor in T5x.5). It replaces the text of the values that changed, at the
places the reader kept, and touches no other byte: order, spacing and unknown
fields stay. It writes a new field after the node's last one. The result is
read again before it is saved; if it doesn't give the tree meant, nothing is
written. It is saved whole or not at all (`write_atomic`), and only if the
file still holds what was last read; otherwise it says that the file changed.
