# Design T5s.2 — Worktree selection and order

Gate [M5s](../gates/M5s.md) · **Built** (2026-12-19)

## Promises

1. Every linked row has a checkbox and Space toggles it. Select ready adds
   eligible rows without losing existing checks. The Ready filter shows
   only ready rows. The selection count and review include hidden checks.
2. Start largest first by repository total, then by folder size within each
   repository. Freeze the order after the first nonempty settled list.
   Keep it for All, Ready, review, progress and results. Size updates,
   removals and new arrivals preserve the order of remaining rows.
3. Only Ready folders can be removed together. Each exception still
   requires its own confirmation or is skipped with a reason.

## State

Extend the existing [cleanup design](worktree-cleanup.md). All state is
tab-local or cached with the machine listing in memory. Each checked path
holds repository, head, creation time, facts (including comparison and
uncommitted count), eligibility and size. Ignore size changes for identity.
The review snapshots checks in full list order once and can only narrow.
No disk writes or additional peers.

One tab per machine owns the ordering in its listing. On opening, rank
the cached list if settled. While sizes are pending, keep the initial
size sort until the matching settled list arrives. Unknown is settled.
At each refresh use the last full row positions by repository and folder
path. Append new entries in their groups, then new groups. Forget removed
paths and release the order on close. Filters retain full-list order with
totals for just their own rows. No timers or extra reads.

## Messages and transitions

Use existing List and Remove messages and daemon authority. Ready alone
drives the filter, badge, shortcut and optional merged branch deletion.
Refresh the selection on lists. At review and before each dispatch skip
changed or missing candidates. Only an explicit confirmation starts
ordinary removal, once per Ready item. Refresh once after all answers.

## How it fails

Follow T5s.1 for cancellation, restart, authority, late reads, missing
answers, failed writes and verification. A disconnect or list error stops
pending batch requests. The path-based API cannot detect same-count
edits or prevent changes after a read. Older daemons use the same
messages. No state survives a closed tab.

## Review

Independent app reviewer, 2026-12-19. Approved selection and ordering.
Count hidden selections, never infer refusal reasons from Git text, and
require a separate owner decision on Q2.

The reviewer approved the revised size order. Rebuild from the raw
listing on reopen and keep any existing review in its snapshot order.

## Individual exceptions under the existing Q2 rule

Without a change to Q2, the batch still removes only Ready rows.
For unchanged folders that need an individual decision (uncommitted
changes or unmerged commits), keep these checks and offer **Review next**
from the results. It ends the batch and opens the existing single-folder
dialog with its own fresh read, loss details, confirmation, refusal and
force safeguards. Never chain removal or promote an exception into a
batch. Never offer that shortcut for locked, active, missing, unreadable,
replaced or failed items.

Keep the remaining checks in the tab and expose **Review next** directly
in the toolbar for a selection containing only these exceptions. Each
click picks the first such check in full list order. Recheck the stored
identity against the latest list before opening. Keep the other checks
on cancel or failure. Show All when opening this way so the chosen folder
is visible. A failed list or change cannot silently target a different
folder. Closing the tab forgets the selection. This uses individual
cleanup unchanged and adds no permission to discard anything.

Independent app reviewer, 2026-12-19. Approved Review next as navigation
under Q2. Identity is checked at handoff. The individual dialog continues
to refresh by path and can offer ordinary removal after a failed read.
