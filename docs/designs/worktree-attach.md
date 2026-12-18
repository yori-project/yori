# Keeping terminal attachment responsive during a worktree refresh

This is a performance fix for opening terminals from the sidebar (M5q,
T5q.8) and the same operation on remote-only devices (M9e, T9e.4).
The existing worktree behaviour in S-115, S-118 and S-121 stays in place.

## Promises

1. The app can start and attach a terminal while the daemon is still reading
   Git worktrees for a sidebar count or worktrees tab.
2. Only the daemon decides who can list or remove worktrees. A refresh
   cannot dial a forgotten machine again or redirect a removal.
3. Both the initial list and its measured sizes still reach the existing
   listing model. The triggers, coalescing and generation checks stay the same.

## State and messages

Requests on one connection are ordered. A refresh can occupy that connection
for seconds. The bridge gives the read its own client for the duration of
the request and its optional size reply. Use the same local home, or the
same machine fingerprint, home and dial limit as the terminal client.
The existing client handles authentication, subscriptions and compatibility.
Keep removals on the established client. There are no new messages, writes
or changes to the daemon.

## Transitions and failures

The model already allows one list request at a time per machine. Watch the
terminal client's connection while dialing and reading. If it is lost or
replaced, drop the reader. Report one failed list if the first answer is
still outstanding. Once answered, only a matching measurement can update
that list. Closing the app drops all tasks. Connection limits, older peers
and Git failures use the usual list error, keeping the last known count.
Never retry a failed refresh on the terminal connection.

## Verification

Hold a worktree reply open while an attach goes through the bridge.
Check the terminal request arrives before releasing the list. Check that
disconnecting releases the waiting reader and that a failed list finishes
the model's request. Exercise the worktree scenarios against real daemons.

## Review

An independent design review on 2026-12-19 identified that a pending size
reply could keep an extra connection open after the next refresh. Keep
at most one pending measurement per machine. A newer successful list
supersedes it. A failed refresh leaves the previous sizes eligible to arrive.
