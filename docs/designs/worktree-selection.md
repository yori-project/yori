# Design T5s.2 — Worktree selection and order

Gate [M5s](../gates/M5s.md) · **Reviewed** (2026-12-19)

## Promises

1. Every linked row has a checkbox and Space toggles it. Select ready adds
   eligible rows without losing existing checks. The Ready filter shows
   only ready rows. The selection count and review include hidden checks.
2. Start largest first by repository total, then by folder size within each
   repository. Freeze the order after the first nonempty settled list.
   Keep it for All, Ready, review, progress and results. Size updates,
   removals and new arrivals preserve the order of remaining rows.
3. Checking a row never authorizes removal. Pending Q2, offer normal removal
   of named branches, keeping branches on every non-ready item. Skip
   active, locked, unreadable, missing or risky detached items with a reason.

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
changed or missing candidates. Name risks and kept branches per row.
Only a separate button starts ordinary removal, once per item. Refresh
once after all answers and verify as before.

Pending Q2, a second review may offer force after an explicit refusal
for an unchanged dirty named branch. Use the final fresh, complete list
to check refusals. Show the loss count and folder, initially unchecked.
Allow individual opt-in only, then a separate discard button naming the
count. Never use Enter, the ordinary Confirm action or a blanket toggle
to force. Keep branches, recheck before sending, never retry a force.
Retain earlier results. Verify the second pass with one more list.

## How it fails

Follow T5s.1 for cancellation, restart, authority, late reads, missing
answers, failed writes and verification. A disconnect or list error stops
pending requests and disables force. No force from a changed candidate,
an unconfirmed request or a truncated read. The existing path-based API
cannot detect same-count edits or prevent edits or replacement after a
read. The discard warning applies to all changes in each chosen folder.
Older daemons use the same messages. No state survives a closed tab.

## Questions for the owner

See M5s Q2.

## Review

Independent app reviewer, 2026-12-19. Approved selection and ordering.
Count hidden selections, never infer refusal reasons from Git text, and
require a separate owner decision on Q2.

The reviewer approved the revised size order. Rebuild from the raw
listing on reopen and keep any existing review in its snapshot order.
