# Design T5s.1: Worktree cleanup

Gate [M5s](../gates/M5s.md) · Status **Built** (2026-12-19)

[T5s.2](worktree-selection.md) supersedes this original design's ordering
and selection rules.

## Promises

1. A machine's tab groups compact rows by repository. Ready counts and
   selection use the same rule. Measured sizes can reorder rows without
   changing what was selected. A total identifies missing sizes.
2. Review names each selected folder and branch. The set can only shrink.
   Only clean, merged, present, unlocked worktrees with no reported
   terminals qualify. Keep branches unless explicitly asked to delete
   merged branches. No force, retries or implicit confirmation.
3. One list request for review and one for verification cover a batch.
   Each removal has a visible outcome. A success needs the daemon's
   answer and a later list without that path. Individual cleanup stays
   available separately.

## State

All new state lives in the app's worktrees tab and machine listing in
memory. Cache Ready rows with their headings when a list arrives. Key
selection by full path and remember repository, full typed head, creation time
and merge-base branch and commit. Track the filter separately from
keyboard focus and file preview. The review holds a snapshot and per-item states, the branch
choice, scroll and phase. The list bounds both selection and review.
Closing the tab drops everything specific to it. No disk writes by the
app, settings, daemon changes or relay state.

## Messages

Use existing owner-only List and Remove with the machine, pane, path,
force false and delete-branch choice. The daemon and Git retain authority.
Existing peers need no new fields. Expose Ready, selection, review phase
and outcomes in the app's automation state.

## Transitions

1. Toggle individual Ready rows or select all Ready. Drop selections that
   disappear, change identity or cease to qualify. The filter hides empty
   groups. Clear selection independently of the file preview.
2. Review snapshots the selection and requests a list. Wait for a read
   requested since opening, including behind an outstanding read. Mark
   missing, changed or ineligible rows skipped. Cancel sends no removal.
   Only the separate removal button starts the queue. Enter and repeated
   clicks on Review cannot confirm. An individual
   dialog and a batch cannot run in the same tab.
3. Send one removal at a time. Match its answer by machine, pane and
   current path. Revalidate immediately before dispatch against the latest list,
   including measured replies. A failed read stops pending requests.
   Record refusals and continue. Stop issuing removals if unavailable or
   unanswered. Keep the dialog open during removal and verification.
4. Ask for one final list after the last answer. Wait for that request,
   then require a later daemon generation for each positive answer and
   absence of the path. Report unresolved items separately. Surface Git's
   branch outcome. Dismiss results to return to the refreshed list.

## How it fails

- Closing or killing the app stops the queue. An in-flight operation can
  finish. Reopening reads current state without replay. No rollback.
- A failed review read sends nothing. An interrupted removal has unknown
  outcome. A missing, failed, truncated or older verification cannot prove
  absence. Late size updates only affect the matching listing.
- Another client can change a worktree after review. The review is a snapshot. The existing API accepts a path and cannot
  bind it to the reviewed identity or guarantee no terminal starts later.
  Git can refuse a dirty or locked folder and only deletes a merged
  branch when asked. Never escalate a refusal.
- The existing client validates responses. A dishonest owner machine can
  misstate its own files. No peer can add a path to a confirmed batch.
  Out-of-order or duplicate responses cannot advance another removal.
- Disk failures and unsupported peer requests surface as refusals or
  missing answers. After daemon handover, stale generations cannot verify
  a removal. The app makes no assumption about the machine's clock.

## Questions for the owner

See the gate.

## Review

Independent design reviewer, 2026-12-19. Accepted with clarifications
on the full worktree identity, measured updates, explicit confirmation
and handling of unavailable lists. The path-only race remains documented.
