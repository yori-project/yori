# Design T5x.4 — Inside the blocks

Gate [M5x](../gates/M5x.md) Q15 and Open 1, 8 and 12 · Status **Built** (2026-12-30)

## Promises

1. An omitted list preserves Yori's current drawing, hit order, measurements
   and terminal sizes. S-247 checks the custom case, S-252 the format and reset.
2. A written list replaces that arrangement. Read it left to right in a bar
   and top to bottom in a list. Only available pieces occupy room or take
   clicks. Custom rows leave 4 px between visible pieces. Repeated
   `spacer`s share the remaining width equally. Other repeats fail.
3. An empty pane bar has no hit, rule or height. The cells get the whole
   saving, including the rule, in each view of a terminal. Empty strips,
   account rows and lists take no room. An empty column head reserves no row.
4. Pieces confer no authority. Window controls use the existing window
   commands. Hiding a piece never unbinds a key or changes who drives.

## State and format

The local format 1 file holds arrays of names on individual nodes. The
reader validates them before lowering to the block tree. Each placement
carries its own choices. The file's existing byte and node limits apply.
Neither the file nor any choice is sent to a machine or another window.

- In any bar and in a column's `head`, allow `logo` (the mark), `collapse`
  (that column in its head, otherwise the sidebar), `window-buttons`
  (Close, Minimize, Maximize in that order) and `spacer`. Yori's own
  `["logo","collapse"]` keeps its wordmark and the original button position.
  A column without a head still starts with its rows. A head works with or
  without a card. Only a card draws its children's rows on their behalf.
- On `panes` and `terminal`, `bar` also accepts the usual pieces, in their
  ordinary visual order here. The left holds `icon`, `state`, `title`
  (including the note), `folder`, `branch`, `diff`, `ports`. At the right
  are `driver`, `cropped`, `bell`, `members`, `quick-actions`, `shells`,
  `chat`, `invite`, `mic`, `browser`, `split`, `zoom` (including move to
  tab) and `close`. Both quick action tracks get their buttons from
  `actions.toml`. A piece never names an action.
- Only `bell`, `cropped`, `folder`, `diff`, `quick-actions`, `members`,
  `ports`, `branch`, `mic`, `invite`, `browser`, `zoom` and `split` drop.
  This is the default priority, with quick actions folding to a menu
  and the menu dropping after invite. Keep the existing title floor and
  live mic pin. With a custom bar, try droppable pieces in written order.
  An explicit `drop-order` names only droppable pieces in that bar (or
  the default bar if omitted), once each. Try only those, in order,
  folding quick actions before removing the menu at their turn. When the
  remaining controls crowd the driver, shorten the words and keep the
  action whole. If fixed controls cannot fit, keep hits inside their bar.
- On `tabs`, `pieces` also accepts `tabs` (the scrolling groups), `new-tab`,
  `quick-actions`, `jump`, `mic`. The default has the first two at the left,
  the last three at the right with the microphone inside Jump anywhere.
  A custom strip gives the microphone its own place even without Jump.
  In floating chrome the controls sit inside both rounded ends, with
  outlines around the pills. Lifting a tab preserves the width of its
  slot. With no open tabs, the `tabs` piece takes the space left by the
  controls so another window's tab can land there.
- On `account`, `pieces` also accepts `avatar`, `status`, `add-machine`,
  `settings`, here in default order. The direct paths note belongs to the
  account. The status holds updates, messages and the version.
- On `machines`, `pieces` orders the sections under each machine header.
  Default `folders` (the home tree when opened), `pins` (groups and their
  trees), `sessions` (including Shared with you after the machines).
  With both pins and sessions, matching terminals stay under their pin.
  Without pins, sessions include those terminals as flat rows.
  `folders:false` suppresses both folders and pins. On `files`, the
  default is `folders`, `pins`, with the home tree shown directly.
- On `agents`, `pieces` orders `heading`, `needs-you`, `finished`, `working`,
  `idle`, `exited` (the default order). Only a leading heading sticks
  above the scroll. Empty groups disappear. The block's scope still applies.
  A folded column keeps the requested account buttons in order and counts
  only the included agent groups and shared sessions.

## Transitions and messages

Picking or reloading reuses layout application and per-node geometry.
Width changes refit whole pieces. A change of grid size uses the normal
sizing owner and resize revision. A click dispatches the existing command
to the clicked window. There are no new wire messages or writes.

On a deliberate pick, inspect visible placements, excluding folded, hidden,
covered and inactive blocks. An empty `panes` or `terminal` block counts
where its pane bar would be visible. The pane border and the rule below
the bar do not count. Warn if no visible pane bar shows `driver`,
and if neither a visible strip nor a visible pane bar includes `mic`.
Join the applicable lines and remember the layout name in the existing
warning list, including across restarts. This checks the layout's choices
independently of today's members or microphone capability.

## How it fails

A wrong type, misplaced field, unknown piece, duplicate or invalid drop
list gets a localised field error through the existing layout card.
The schema is generated from the same vocabulary. Draft 7 cannot express
uniqueness except for spacers in an arbitrary array. The reader checks
that case. Older readers report unknown fields, and can reject new head
values. Reset remains available. A crash or failed settings write can
lose an unsaved pick or repeat a warning. Restart rereads the file.
Disconnection, daemon replacement and concurrent clients retain existing
capability checks and rendering of stale values. Only Yori draws controls
and chooses their commands.

## Questions and review

The owner's task specifies the three window commands for Open 12 and
delegates the list vocabulary. No further questions.

Independent design review, 2026-12-30. The reviewer requested explicit
overflow and click rules and separate and combined warning tests.
A partial priority list pins unlisted pieces. Shorten text first, then
omit controls that cannot fit whole. The three window targets have
separate bounds, take a press only where visible and remain underneath
dialogs and later floats, as other controls do.
