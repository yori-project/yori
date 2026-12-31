# Design T5x.5 — Settings → Layouts

Gate [M5x](../gates/M5x.md) Q8, Q11, Q14–17 · Status **Reviewed** (2026-12-30)

## Promises

1. Layouts follows Appearance. Both offer the same per-window layout list.
   Duplicate to edit forks a shipped layout. No editor operation writes one.
2. Select blocks in the miniature using the window's solved slots. The
   **All blocks** list includes hidden nodes. Drag in the live window or
   list to move a block. Each edit updates the file and window immediately.
3. Save to layout explicitly includes window changes. Ordinary edits leave
   unrelated window changes alone. Undo writes back the preceding verified
   text. Reset runs the existing window reset without changing a file.
4. S-248 starts in Yori, duplicates, adds and removes blocks, sets the
   agents list, size and edge and the terminal choice through Settings,
   exercises Undo and compares the result with the shipped Agents tree
   after lowering. The result must also pass the numbered schema.

## Edit in the window

The owner chose the live overlay on 2026-12-30. Layouts opens with a
picker, a solved miniature and copy actions. Edit in window and a successful
Duplicate to edit enter the overlay. Keep the Settings pane quiet while
editing. Draw the live blocks once, then a theme scrim, block targets,
a toolbar, a movable inspector and its menus. Use the same solved slots
for the miniature and the direct targets. The **All blocks** list includes
groups and unplaced nodes. Hovering a group highlights its subtree. The
**Pieces** menu has a sample, ordered switches, arrows and a chooser.

Only the window with the active Layouts tab or its continuation owns the
overlay. Switching layouts clears history and selection and keeps the
current mode. Only **Edit in window** and **Duplicate to edit** start
editing. While browsing without visible Panes, show just the floating
picker, the edit or copy action and Done. The bar takes clicks within its
own bounds. People can still click, scroll and type in Agents and move
or resize the window. Restoring Panes brings back the landing card.
Keep the layout list open while its bar or Settings is visible in any
group of that window. Close it when a tab switch hides the picker.
A duplicate that finishes after switching away cannot start editing
over another tab.

During editing, keep the full overlay and Undo even after the last Panes
goes away. Back to Settings leaves editing. Without visible Panes, Done
closes Settings. Escape first cancels a drag, then dismisses a layout
message, then closes a menu, then follows the button. Keep the recovery
chord. Only during editing, discard the underlying hit list and intercept
motion, releases, wheel, keys and composed text. Naming, confirmation
and dropdowns take priority.
While picking or naming, keep app shortcuts inside the editor. Jump anywhere
accepts paste and composed text. Suppress file drops and leave terminals
unfocused. Leaving Layouts ends live editing. Moving Settings to another
window starts with a fresh editor.

Show selectable ancestors in the inspector header. Until moved by hand,
choose the wide dock with less overlap with the selection and handles,
right on ties. Clamp below the toolbar and dock at the bottom on narrow
windows. Clip and scroll its body and menus independently.

Pressing a surface or tree row starts a potential move. Keep All blocks
open through a drop between rows. The miniature only selects. Show a legal edge
and destination until release. The toolbar menu also offers Move beside
with a side and a tree of legal targets. The edge plus carries an explicit side
into the existing insertion rule. Select the new node after acceptance.
Offer a handle only where adjacent open blocks share room. A folded rail
or a panel covering its neighbour has no shared divider on either side.
Switching from Rest to Fixed on a folded block uses the usual initial
size. For open blocks Fixed starts at the solved length before the
node’s own inset, excluding surrounding padding and gaps.
Clamp the divider delta against both neighbours’ size limits. Ignore a
drag with no feasible delta. When one neighbour uses Rest, write the
other. When both use Rest, write the selection. Otherwise write both
in one verified edit and Undo step. Retire matching window sizes on each
written node at its own breakpoint. Past the drag threshold, preview the
clamped divider and selected pixel length. Commit whole pixels on release
as a separate snapshot even after a nudge.

For a piece drag, show the destination in the sample and a line before
or after the target row, kept inside the scroll view even on a partially
visible row. The entire row accepts the drop. Clear feedback
on release or cancellation. Cancel stale gestures and cancel on resize.
Show window overrides separately from file status and keep unrelated ones.

## State and messages

One Settings tab owns selection by node id, the add choices and bounded
undo history in memory. History belongs to a window, layout name and exact
accepted text. Keep up to 16 snapshots, each within the 4 MiB reader limit.
A switch in that window or unrelated file change invalidates stale history.
Consecutive fixed-size nudges of the same block at the same breakpoint
share the snapshot before the first nudge. A drag carries
its source and revision until release. Nothing new persists beyond the
existing format 1 file and window state. No network, daemon or relay change.

The existing copy queue carries a validated name, source bytes, request
identity, and for an in-place save the exact expected bytes and operation.
Only one editor write is outstanding. Reuse the config thread's verified
write and completion path. In-place edits leave assets where they are.

## Agent requests

1. `layouts` reads the addressed window's `showing` and the picker's current
   ordered names as `built_in` and `custom`. Return `dir`, `guide` and
   `schema` under the app's config folder. Use the same seven reserved
   names as the picker, independent of language.
2. `check-layout` takes exactly one string, `text` or a custom folder
   `name`. On the socket connection thread, validate the name before
   opening each component under the config folder without following links.
   Skip linked folders before matching the name without regard to case,
   even though the picker accepts them. Notices use the folder's spelling.
   Read the file afresh so a just-written layout can be checked before
   the watcher sees it. Use the layout reader for either source.
3. Return `ok` with English `notices` and a positive `more_notices` when
   truncated. On failure return `ok: false` and English `error`, with
   `path` and one-based `line` and `column` wherever the reader gives a
   location. Columns count Unicode characters, including for JSON syntax
   errors. No guessing positions for missing or oversized files.

The reader limits text to 4 MiB. Allow twice that plus 1 KiB on the wire
for JSON quoting and the request envelope, retaining 1 MiB for other
commands. Discard longer lines through the newline. Validation opens no
assets and neither command writes, switches layouts or retains state.
A concurrent edit can change the next result. Lost replies can be retried.
Older apps report an unknown command. The daemon has no role in these reads.

## Transitions

- Pick through the existing drop-down. Duplicate uses the file as written,
  Save as uses the window, both through the existing naming field and
  replacement confirmation. Q17 still governs opening Settings.
- When the Layouts tab loses its visible panes, browsing continues in the
  floating picker and editing continues in the overlay. Keep **Done** and
  any **Undo** in reach while scrolling. Restoring Panes during editing
  enables **Back to Settings** again.
- Scale the window placement into the picture, including groups, stacks,
  floats and folded slots. Label the nodes and distinguish the selection.
  Hidden, inactive and closed blocks remain selectable in the list.
- Drop beside a sibling on the matching axis, otherwise wrap the target
  and source in a row or column. Reject cycles. Add a new block beside
  the selection (including beside the whole root). A picked terminal gets the name
  picked when available. Remove a subtree and newly empty wrappers.
  Removing the entire tree leaves an empty block. Keep unrelated fields,
  remove obsolete edge, gap or stack choices and reject illegal placements.
- Offer fixed pixels or rest and legal adjacent edges in rows and columns,
  hidden, lists, shows, folders and card where applicable. Offer each
  kind's piece vocabulary in current order, including column heads and
  pane bars. Toggle membership, step with arrows or drag a piece across
  the sample to move it in one edit, preserving repeated spacers. Offer
  a single remaining piece directly and hide Add piece when none remain.
  The sample counts extra pieces when their labels would no longer fit.
  Removing pieces also removes their drop priorities. An empty bar is [].
  Default order removes the field and any bar drop order. A selected
  choice writes only if it clears a window change. Show content sizing
  and use the dragged length for pixel steps, rounded to whole pixels.
  In a column, Machines, Files, Agents and Account can also choose a
  Content cap in ten percent steps. Preserve an existing share until chosen.
  Size and visibility follow the same narrow rule as a window drag at
  this width. Editing either clears only its matching window override.
  Leave out choices the reader would skip, such as a second tabs block
  or another terminal showing the picked agent.
- Patch the reader's source ranges, retaining notes, unknown values and
  look. The file is strict JSON. Save to layout uses the existing Q11
  changes and preserves those without a writable field in the window.
  Reread the candidate before staging. Compare the approved bytes and
  install through the existing atomic replacement path. Apply the verified
  result to the originating window if still current, with the normal file
  watcher for other windows. Advance history only on success. Undo uses
  the same checks in reverse. Selection falls back to the root if gone.

## How it fails

The [reader and writer](layout-reading.md) own byte, depth, node and
asset limits, links, displaced files, crash recovery and older versions.
A failed verification, stale file, full queue or disk error reports the
failure and keeps the last good view and Undo. A late reply cannot switch
a window back or reverse another writer. Restart reads the installed file
and forgets in-memory history. A daemon handover or disconnect changes no
local file operation. Layouts carry no commands or authority.

## Review

The independent overlay review on 2026-12-30 confirmed the gate scope.
Keep background tabs out of edit mode. Capture input across transitions.
Late writes cannot reopen Settings. Explain changes kept in the window.

Independent agent review, 2026-12-30. Pin implicit names where a structural
edit could redirect a selection or override. Preserve unknown siblings.
Recognize a watcher echo before the reply without recording it twice.
Retire only saved changes that still match, leaving newer drags alone.
Exercise these races and invalid moves in tests.

Independent agent review, 2026-12-31. Keep the reserved names and case
rules in sync. Test links at every level, bound large requests before
building arbitrary JSON trees and keep the connection usable after errors.
