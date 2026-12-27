# Design T10g.4 and T10g.5 — Agent tools in the app

Gate [M10g](../gates/M10g.md) · Status **Built** (2026-12-27)

## Promises

1. Each owner device chooses placement independently. No file or viewer
   enters session structure. Shared terminals keep their size.
2. Agent opens preserve keyboard focus unless the exact caller has it
   and explicitly asks to transfer it. Zoom survives. Unseen requests
   mark their tab.
3. A location tints lines without selecting text. A new request, host
   loss or capacity pressure cannot discard edits.
4. One viewer per machine and file, one Changes view per resolved checkout.
   Explicit user opens and agent requests share presentation code.

## State

The workspace maps machine and terminal to a viewer pane, right axis and
fraction (initially half). Only the drawn layout contains this split.
Standalone tabs continue to use layout.json. Attachments, attention,
pending locations, line tints, read coalescing and Changes targets are
in memory only. Existing viewer and tab limits apply. Each viewer has one
latest location and at most one follow-up read. Changes keeps one target
until the matching read completes and it can move the selection safely.
There is no new durable write.

## Messages

The bridge follows ownership in the home's machine list. It keeps one
subscription per owned machine and retries unanswered subscriptions
with the redial backoff. Refusal or shutdown ends the watch. The client
sends WatchAppActions on capable connections, including reconnects.
OpenAsked carries the daemon's optional caller id plus a file or Changes
request. The app uses that machine's listing and existing owner-only
file and git operations. No relay changes or delivery receipts.
`file.open <machine> <file> [line[-end_line]] [--split|--tab] [--background]`
retains the user's foreground tab default. State exposes viewers, hosts
and inclusive highlighted lines separately from selection.

## Transitions

1. Resolve caller session and walk parents to the nearest open terminal,
   bounded by the listing. Group by the original caller. Check focus
   against the actual focused window and caller, never an ancestor.
   Leave other windows alone. Preserve zoom even for explicit focus.
2. Reuse a matching viewer first. Otherwise try the host window's geometry
   with a local right split unless a tab was requested. Missing host,
   shared session or inadequate space gives a tab. Before replacement
   promote a focused, dirty or saving viewer in its window. Evict only
   hidden clean viewers with no save in flight.
3. Rebuild from terminal structures and wrap only matching solo leaves.
   Reconcile missing hosts before replacing the layout, preserving the
   same viewer pane and its focus on promotion. Sharing removes local
   splits before resizing. Divider drags update only the local fraction.
   Session operations count terminal panes. Closing a viewer asks before
   discarding edits and returns to its host. Closing a terminal tab
   excludes attached viewers from the end question and the close batch.
   Rebuild selects only newly promoted tabs that had focus as splits.
4. Refresh visible viewers on focus and re-ask. Keep dirty buffers intact.
   Clamp one-based locations against loaded text, including unchanged
   reads, scroll when measured and move the caret only in clean buffers on a
   user jump or in an unfocused viewer. A changed file gets fresh undo
   history. Remap selection endpoints by line and character column,
   retain the viewport and clamp the tint to the remaining lines.
   Recheck focus when a background read returns. A later request
   during a read schedules another read and supersedes the location.
5. Match Changes by machine and resolved root. Reconcile previously
   unknown roots after git answers, retaining the established view.
   Select the requested entry, including a deletion, after listing.
   If a focused view already has a selection, wait until it leaves
   the screen before moving to the latest target.

## How it fails

A crash loses transient presentation and unsaved buffers as for existing
viewers. Save failures retain edits and use existing conflict handling.
Delayed results for closed panes are ignored. Repeated events coalesce
reads, and existing file size bounds and view limits constrain input.
Disconnects, queue loss, handover and older peers can lose an open.
There is no replay or polling. Independent devices need no ordering.
Missing files and git failures use existing view errors. An absent diff
entry leaves the normal list visible. Malformed command arguments fail
before opening anything.

## Questions for the owner

None beyond the locked answers.

## Review

Independent design review by claude-opus-5-6 on 2026-12-27 accepted the
resolutions below. Implementation review caught the pane bar counting
a viewer as a terminal and called for more bridge and Changes coverage.
The latest review identified draft loss on terminal confirmation and
caret movement on changed reads. Independent sign-off on the fixes
is pending. See [verification](agent-tools-verification.md).

### Review resolutions

- Guard ordinary reads again on receipt. Drop their contents if the
  buffer became dirty, is saving or was saved during the read. Only
  confirmed reload can replace edits. Queue it behind a refresh only
  for the confirmed generation. Clamp jumps against retained text and
  refresh after a concurrent save. Apply a location immediately to
  dirty or large buffers with no refresh. Preserve focused or dirty
  cursors and selection on agent re-ask. Clear the tint on edit.
- Wrap exactly one occurrence, preferring the focused host on open,
  then a visible occurrence, then strip order. Keep the same occurrence
  across rebuilds while available, falling back to another if it closes.
  Only machine and terminal identify the attachment.
- Loss of the last layout occurrence (background tabs count), including
  optimistic hiding or sharing, detaches immediately. Promote dirty,
  focused or saving viewers and close the others. A refused end never
  recreates a split.
  Promotion preserves edits even at the tab limit. Refuse new tabs
  there. Whole-window close retains the existing window policy.
- Measure in the host and viewer's own window. Zoom vetoes a split
  focus transfer even when requested. User split commands use the
  focused terminal of that machine, falling back to a tab.
