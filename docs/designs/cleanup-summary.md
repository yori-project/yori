# Design T5s.1 — Cleanup summary

Gate [M5s](../gates/M5s.md) · Status **Built** (2026-12-19)

## Promises

1. Keep the [batch results](worktree-cleanup.md) and each row's status.
   Put the verified count and estimated space saved before the machine
   name so a long name cannot crowd them out.
2. Only verified removals contribute. Use their last known sizes from
   the review. Actual free space can differ. Show the number of missing
   sizes alongside a partial estimate. With no measurements say the size
   is unknown. With no removals show just the count.
3. Keep the same requests, eligibility, confirmations and individual flow.

## State

Derive the summary from the tab's existing review items, bounded by that
review. Dismissing the results drops it. No new stored state or writes.

## Messages

Expose the same text in the app's automation state as
`worktrees.batch.result` when done, null otherwise. No daemon, relay
or peer changes.

## Transitions

When the review reaches Done, total the sizes of rows marked Removed
using the selection's size units and saturating sum. For example,
“2 of 3 removed · about 4.2 GB freed”. Retain the full selection as
the denominator. S-121 checks a measured removal in the app.

## How it fails

Refused, skipped, individual, interrupted and unverified rows contribute
nothing. Existing verification handles competing changes, missing or
stale lists, disconnection, handover and older peers. A restart loses
the review as before. No additional disk or network operations can fail.

## Questions for the owner

None. This summarizes the existing size total and verified results.

## Review

Independent cleanup reviewer, 2026-12-19. Approved under M5s. Cover
mixed outcomes and missing sizes, and qualify partial estimates.
