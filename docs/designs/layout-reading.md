# Design T5x.2c: Reading, checking and writing a layout

Gate: [M5x](../gates/M5x.md) · Status: **Partly built** (2026-12-29; what
is built and what is left is at the end)

Part of [layout-files.md](layout-files.md). [layout-format.md](layout-format.md)
says what the fields mean. Paths are in `crates/app/src`.

## Promises

1. **Reading a file a stranger wrote is safe:** bounded time and memory, no
   waiting, and nothing read outside the layout's folder.
2. **An error says what is wrong, where, and what would be right.**
3. **Yori never writes through a link**, over a file it didn't write, or over a
   change it hasn't read.
4. **A file is written only when the person asks**, and keeps every byte that
   wasn't changed.

## The folder

`layouts/<name>/layout.json` in the config folder. The folder's name is the
layout's only name: 1 to 64 characters, no control or bidirectional character,
no path separator, no dot at its start.

**How names compare:** without regard to case, on every system, by each
character's simple lower case and nothing else. Nothing is made of accents
written in two ways: a name is always taken from the folder's listing, so it
is as the system gives it. Of two folders that compare the same, the first in
byte order is used and the other named in the problems. `yori`, `focus`,
`agents` and `scene` are Yori's own, and such a folder is left out and named.

**The schema and the guide** are written into `layouts/` when Yori starts, as
`layout-schema-<n>.json` and `guide-<n>.md`. `<n>` goes up when either changes.
Each is installed once, from a complete synchronized temporary file with
no replacement. A layout's `$schema` keeps naming the version it was written
by. Duplicate preserves that reference, including its absence. Deleting a
reference file lets the next start supply it again.

## Reading

Bounds are checked before narrowing to single precision. Positive weights, widths and shares start at `1e-45`.

On the config thread, never the window's. The first step that fails ends it.

1. **Open, following no link inside the folder.** The folder may itself be a
   link, so that people can keep their layouts elsewhere.
   - *Linux and macOS:* the folder is opened, then `layout.json` from its handle
     with `O_NOFOLLOW`, `O_NONBLOCK` and `O_NOCTTY`.
   - *Windows:* `layout.json` is opened with `FILE_FLAG_OPEN_REPARSE_POINT`,
     which gives a link itself and not its target. It is refused if its
     attributes say reparse point. Then the opened file's final path must be
     directly in the opened folder's final path, in case the folder was changed
     between the two.
   - On each, the opened thing must be a regular file, checked by its handle.
   `files::read_raw` follows links (`config/files.rs`), so this is a function of
   its own.
2. **Size:** at most 4 MiB, by reading one byte more.
3. **Text:** UTF-8, then JSON.
4. **Nodes**, from the top, counted as they are met. It stops at the 1,001st, or
   below the 32nd level, before going in. Floats count in both. Each node is
   read as a map of raw values (serde_json's `raw_value`, not on today), so
   every field has its place in the text, one given twice is found, and an
   unknown one is kept as written.
5. **Each field**, by its type, limits, and whether it means anything there.
6. **The tree:** ids are unique, and `first` names a child.

Then it is **lowered** to `blocks::Node` with the theme's numbers: a pure
function, run again when the theme changes, as `apply_theme` calls `yori()`.

**Why no links.** A layout is copied from others. One whose `layout.json` links
to a private file would have it copied for an agent at one press. *Options:* A)
follow links, as for the other config files; B) follow them within the folder
(of little use); C) refuse. **Recommended: C.** It costs people whose tools link
each file; the error tells them to link the folder.

| What | Limit | Why |
|---|---|---|
| Pixels | 0 to 10,000 | Finite sums at any scale |
| Weight | `1e-45` to 1,000 | A lone 0 has no share |
| Share | `1e-45` to 1 | |
| `narrow` | 16 entries | |
| Layouts listed | 256 | Names only; a file is read when a window uses it |

JSON has no infinity or NaN, serde_json refuses `1e999`, and the limits refuse
the rest.

### What isn't an error

| In the file | What happens | Said |
|---|---|---|
| A block kind or field this version doesn't know | It takes no room, or does nothing | A notice |
| `note` | Nothing | Nothing |
| A block this **build** doesn't have yet: `terminal`, a second `panes` | As an unknown kind | "needs a later Yori" |
| No sibling is `rest` | Room is left at the end | |
| Leasts wider than the window | The rule for a narrow window (Q12) | |
| Every block hidden | An empty window; the reset key works | |

**The third row is what keeps T5x.2c whole on its own.** Until T5x.2d the reader
passes over a `terminal` and every `panes` after the first. The rest of the
layout works, nothing is sized twice or attached twice, and the file is right as
it stands once T5x.2d is there. If nothing is left that a person can use, the
card says so at once, by the same rule as for any unknown kind: **a file whose
every block is unknown is an error**, since the window would be empty by no
choice of theirs.

**At most five notices for a file**, then "and 37 more", counted. One line each,
with the line number. They go with the problems (`Loaded.problems`), so
`account` and Settings show them, and there is no card: the layout works.

### What an error says

The first error only: later ones often follow from it.

> **Your layout "work" has a mistake.** `size` of `lists` is "wide". It can be
> a number of pixels, "rest", {"rest": 2} or {"content": 0.4}.
> `layouts/work/layout.json`, line 12, column 17 (`root.children[0].size`)

The words are messages, in English and Japanese like the rest. `Problem` has a
line only (`model/mod.rs`), so a layout's error is a type of its own. It keeps
the words it took from the file **apart from Yori's**, as values and not as a
finished sentence, so that the card can shorten them and "Copy for agent" can
put them in its fence (layout-no-place.md).

## Writing

Only for "Save as layout", "Duplicate layout" and T5x.5's editor.

- **It replaces the text of the values that changed**, at the places the reader
  kept. Order, spacing, notes and unknown fields stay. A new field goes after
  the node's last.
- **The result is read again** before it is saved. If it doesn't give the tree
  meant, nothing is written.
- **An existing file** requires a fresh snapshot on the config thread,
  including for an inactive layout. Only a regular file of at most 4 MiB
  readable as UTF-8 can be offered for replacement. A refusal leaves the
  person's changes in their window.
- **A portable name** excludes `< > : " | ? *`, a final dot, spaces at either
  end and reserved device basenames, including before an extension.
- **All writes** open `layouts` and each named directory using directory
  handles. A link or reparse point is refused. Every temporary file gets
  a random name and is created exclusively and synchronized before use.
  Creation fails if the destination appears.
- **Replacement** compares the exact approved bytes after staging. Unix
  exchanges the two entries atomically, checks the displaced file and
  preserves it beside the new one on conflict. Windows locks the approved
  handle against writes and deletion, moves it to a unique recovery name,
  then installs without replacement. If another creation prevents restoring
  the old name, its recovery file stays. A conflict reports the recovery path.

## Tests

- **The reader:** one file for each rule, with the line, column and path it
  gives, and the schema's verdict beside it. Every shipped layout, every example
  in layout-format.md and in the guide.
- **Hostile files:** random bytes; 100,000 brackets; 1,001 nodes; 33 levels;
  4 MiB and one byte; a FIFO; a `layout.json` that is a link, or becomes one
  while it is read; 1,000 unknown fields (five notices and a count).
- **It runs nothing** (Q2): the schema's fields are compared with a list in the
  test, each marked as naming no program, script or address. A new field can't
  be added without answering that.
- **Yori's file gives `yori()`:** the lowered trees are equal, `claim` by its
  order, and **the placed rectangles are equal too**: insets of 0, 3, 4, 10 and
  24; gaps of 0, 1, 10 and 32; widths from 1 to 2,600 in steps of 7 and heights
  of 1, 400 and 900; the sidebar full, folded, dragged and held; each of chat,
  shells and the extension.
- **Writing** keeps every byte outside the changed values. An edit before
  the final comparison stops the write. An edit caught by the exchange
  survives in the reported recovery file. A substituted link is never followed.
- **By hand on Windows:** a link and a junction for `layout.json`, and for the
  folder.

## What is built

Reading and checking, with every limit and refusal, on the three systems; the
folder watched; names listed; a layout saved or duplicated. At launch Yori
supplies the numbered schema and guide before watching the folder. A duplicate keeps
the source text, including its schema reference if present. Yori's own
layout names the current schema.

- **Save as layout** collects all edits against one reading of the source
  and applies them from the end. The config thread checks the result once,
  including the 4 MiB limit and the intended tree. A failed check cancels
  the save. Changes without a field at their site stay in the window.

- **What the JSON parser says** of a file that isn't JSON is shown in its own
  words, which are English.
- **A file that isn't JSON at all** has its place from the parser; every other
  mistake has the place of the value it is about.
