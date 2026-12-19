# Gate M5s: Worktree cleanup

Status: **Locked** (2026-12-19)

Owner sign-off received 2026-12-19.

See [stage gates](../stage-gates.md).

## Goal

Review several finished worktrees on one machine and clean them up together
without waiting for a new inventory before and after every removal.

## In scope

- T5s.1 Worktree list, selection, review, progress and results.
- T5s.2 Mixed selection, stable initial size order and individual review.

## Explicitly out

- Automatic cleanup, bulk force, cross-machine batches and changes to individual cleanup.

## Questions

### Q1. How should the list and review work?

- **Proposal** Use compact rows grouped by repository, checkboxes, a Ready
  filter, Select ready, a running size total and one review with progress
  and individual results.
- **Alternative** Retain taller cards with the same actions. Fewer items fit.
- **Owner's answer** Approved as proposed.
- **Proven by** S-115, S-116, S-117, S-121

### Q2. What belongs in a batch?

- **Proposal** Only clean, merged worktrees. Skip locked and active ones.
  Recheck once before removing, never force, verify once afterwards. Keep
  branches by default with an option to delete merged branches. Handle
  exceptions individually.
- **Alternatives** Always retain branches, or allow clean unmerged worktrees
  after a warning and keep those branches.
- **Owner's answer** Approved as proposed.
- **Proven by** S-117, S-118

## Acceptance

- [x] Independent design review before implementation
- [x] S-115, S-116, S-117, S-118 and S-121 pass with JSON report
- [x] Worktree docs updated
- [ ] Owner demo of selecting, reviewing and removing several finished worktrees

## Open during build

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|
| 1 | Which non-ready items may a batch remove? | Keep unmerged branches and skip active, locked, missing, unreadable and at-risk detached worktrees. After a refusal for a dirty folder offer an individual opt-in in a fresh review, or leave force to single cleanup. | Selection, stable order and individual confirmation under Q2 | App / 2026-12-19 | Pending |

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
| Q1 | Largest first and only Ready rows selectable | Alphabetical repository and folder order, every linked row selectable. Ready stays a shortcut. | 2026-12-19 | The owner wants to select mixed batches and keep rows in order through removals. |
| Q1 | Alphabetical | Largest first once the first sizes settle. Preserve relative order through later measurements and removals. | 2026-12-19 | The owner wants the initial size ranking without later jumps. |
