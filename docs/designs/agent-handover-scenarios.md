# S-181: Hand over at any time

Status: **Draft**; acceptance specification for
[T10e.1](agent-handover.md) and [M10e](../gates/M10e.md).
The concrete three-call contract is independently approved;
the owner approved B1/B2 on 2026-12-19. Execution evidence is recorded separately.

## Preparation and review

1. An owner opens a private terminal on a second isolated machine, in a
   repository with staged and unstaged edits. A fixture program writes a
   distinctive line and keeps running. Select part of that line.
2. Open Hand over to another agent. It shows the source machine and
   folder. No text has been sent, no program started and no tab closed.
3. Include selected text. The selection appears once, not all scrollback.
   Enter a task and next steps, edit the included text, and include the
   observed Git summary. The source remains unchanged.
4. Copy the reviewed brief. Only the deliberate copy changes the clipboard;
   no terminal Input/Send effect follows it. Cancel discards draft state.
5. Reopen and include recent text. It includes a bounded tail, reports any
   truncation, preserves Unicode boundaries, and excludes terminal control
   characters. Selection and recent text are distinct explicit choices.
6. Change focus or windows while a draft exists. Its context source stays
   the original machine/session/terminal. A missing source never means the
   newly focused pane. Closing the draft never closes that source.
7. A Viewer, Editor, shared-session Owner, disconnected machine, exited
   source and source without a folder each receive a specific explanation.
   No context read across machines, start, copy or input occurs on refusal.
8. Inspect automation state, Debug representations and saved layout after
   editing. None contains task, terminal context, Git context or next steps.
9. Change source eligibility after opening and before context/Copy. Preserve
   edits, refuse the action and never substitute another focused pane.
10. Complete an asynchronous editor paste after cancellation/reopening or a
    window change. It cannot reach the new draft or any terminal. Type IME
    text and Enter with the editor open; no terminal input is emitted.
11. Make clipboard writing fail. Keep the draft, report failure and never
    say copied. A successful Copy matches exactly the reviewed text.
12. Start IME preedit, then close, hide, reopen or reinspect review before
    its Commit. No stale commit reaches either terminal or a replacement
    draft. Enter/Escape during composition do not edit or close review;
    subsequent deliberate editor/terminal input still works.

## Launch and delivery

These are acceptance cases, not claims supported by ordinary Start/Input.

1. Choose one of two installed stand-in catalog agents on the source
   machine. Review and explicitly start it. Verify the exact folder and
   host, exact returned destination IDs and new tab, with source unchanged.
2. The chosen program's actual argv, terminal listing and session history
   contain no brief. A second start click while starting does nothing.
3. The user confirms the visible intended agent prompt is ready and explicitly
   requests paste. The daemon/holder checks exact launch, live process and
   privacy. Merely opening or focusing delivers nothing; paste adds no Enter.
   Success means bytes sent, not task acceptance. Disclose normal agent/output
   history retention after paste, distinct from memory-only draft/request.
4. Share or revoke the source after the app last checked it, before start;
   the daemon refuses. Change the folder before start; require fresh review.
5. Share or revoke the destination after the app last checked it, before
   delivery; the daemon refuses with zero bytes delivered.
6. Delay shell startup; then exit the agent into a shell before delivery.
   Neither shell receives the brief, even if the last app listing said the
   expected agent. A kept-terminal replacement is also refused.
7. Disconnect after a request but before its response. Reconnecting does
   not replay content or start a duplicate. An ambiguous result is explicit.
8. An older daemon explains the missing capability. Existing edits remain
   intact, but context/Copy/start require source observation. No unchecked Start/Input/Send substitutes for the
   protected workflow. A manually performed ordinary paste must not be
   reported as checked handover delivery.
9. Close brief/Escape during dispatched start/paste is refused. Closing
   the window is not cancellation: late work can complete and is never
   replayed. StartUncertain preserves review and explains a child may exist.
10. Rebind the destination pane to another terminal/session while retaining
    its PaneId and live state. Show and Paste refuse instead of confirming
    the wrong visible prompt for the checked target.
11. Return exact Started IDs before listing. Rebuild twice, deliver an older
    listing, then the listing containing those IDs. Keep the destination
    pane/tab IDs and source throughout, without detach, lookup or retry.

## Evidence to collect

- Model tests: source identity binding, optional context, bounds, Unicode,
  cancellation, unavailable capability and absence of content-bearing effects.
- UI smoke: opening from the source, multiline editing, IME, deliberate
  Copy, Escape, selecting the agent and every failure explanation.
- Full scenario: two scratch machines, app actor and bounded stand-ins.
  Record exact destination folder/host, source still running, argument and
  history checks, and daemon-enforced refusal races.
- Input matrix on supported platforms before stage sign-off. Linux X11
  smoke is the development check; report platforms not executed honestly.
