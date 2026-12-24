# Design T10e.1: User-reviewed agent handover

Gate: [M10e](../gates/M10e.md) · Status: **Reviewed** (2026-12-19),
preparation/editor and explicit Copy approved first. Checked launch/delivery
and the concrete three-call contract were subsequently independently approved.

Review follow-up confirmed, 2026-12-20: native Commit need not have preceding
Preedit. The correction invalidates every requested editor-context reset,
including an idle context and replacement by another draft. Both
queued direct Commit and Preedit stay quarantined until the existing native
Disabled→Enabled acknowledgement; fresh text never releases quarantine.
This preserves the same reset boundary, with no invented native guarantee or
synthetic acknowledgement. Regressions precede changing routing; native reset
usability remains an acceptance gap, not a reason to weaken it.

Synthetic adapter source separation is independently accepted: native and
injected input methods own separate instances of the same composition state
machine. Context changes reset both; each source's Disabled/Enabled events
acknowledge only its own reset. Both use the same editor/terminal routing and
quarantine rules. Automation explicitly models lifecycle events for its own
sequence, never native acknowledgements or direct state clearing. Native
events cannot release injected pending text either. Cross-source regressions
cover isolation. Each source retains its own bounded preedit text; the native
preedit takes visual precedence while both are composing. A source's lifecycle
or Commit cannot clear the other's pending text. Automation accepts explicit
`ime` events with `lifecycle: "disabled"` or `"enabled"` for its own sequence.
These injections are synthetic proof, not native acceptance.

The P2 follow-up retains each source's observed Disabled boundary independently
of its pending text. Hide→Disabled→reopen→Enabled and initially/already-disabled
contexts wait for Enabled, not a second Disabled that the adapter did not
request. Without a Disabled acknowledgement, the quarantine still rejects all
text and premature Enabled. No lifecycle fact is inferred from fresh text.

Independent source review accepts the separated injection adapter but identifies
a further native request-ordering P1: an earlier Enabled can acknowledge a
later false/true reset. [Serialized reset coordination](agent-handover-ime-reset.md)
has coordinator and Volta design approval and is implemented with production
adapter-plan regressions. The finding remains open pending independent code
review; passing synthetic smoke does not establish native request ordering.

## Promises

1. A brief is always reviewed and editable by the person. It contains
   their task and next steps plus explicitly included selected or recent
   text and Git context. Context is plain text, never executable input.
2. The source stays running and open. Opening, editing, cancelling or
   failing a handover never sends input to it or ends it.
3. The chosen installed agent starts on the exact source machine and in
   the reviewed folder, in a new tab, only for private owner sessions.
4. The draft/request never goes into command arguments, settings, layout,
   logs or terminal metadata. Once explicitly pasted, the agent and normal
   terminal output history may retain it; disclose this before delivery.
   No automatic shell keystrokes.
5. Delivery requires a separate explicit user action and verified target
   identity, private ownership and live process. The user confirms the
   visible intended agent prompt is ready. No guessing from elapsed
   time, screen text, foreground names, titles or terminal modes.
6. Stale listings and a second owner sharing a session cannot bypass
   authority: the daemon rechecks at each operation that crosses it.

## State

- A window owns at most one draft in memory. Its source is an exact
  machine/session/terminal/pane identity plus the reviewed folder; never
  the pane focused later. Closing the draft or app forgets the text.
- The draft has editable task, terminal context, Git context and next
  steps; selected text wins when requested, recent text is an explicit
  alternative. Each insertion is bounded at 16 KiB and the entire brief
  at 64 KiB, truncated only at UTF-8 boundaries with a visible notice.
- Context uses this app's existing selection/screen model and already
  observed Git facts, labelled with the folder. No local Git command is
  run against a remote folder. Unknown Git facts stay unknown; no
  credentials, environment files or hidden agent transcript are read.
- The target agent is a catalog ID, checked against this machine's
  detected agents. Its command comes from existing catalog launch logic,
  independent of the brief. Exact returned destination IDs bind delivery.
- Transitions: Inspecting → Editing → Starting → ReviewingDestination →
  Sending → BytesSent. Errors keep the editable draft, and ambiguous operations never
  retries automatically. A double click while Starting sends one request.
- Brief contents are excluded from automation state and Debug output.
  Automation may expose phase, source identity and lengths, never content.
  Copy writes only on a deliberate user action, using the normal clipboard
  effect; no automatic clipboard read or persistence is added.

Editor paste uses the existing clipboard reader, bound to the original
window and a unique draft generation. Closing/reopening the draft discards
a late result. Editor keys, IME and shortcuts never reach a terminal.
The reviewed plaintext, including headings and separators, is exactly what
Copy writes within the 64 KiB total. Clipboard errors preserve edits and
never say copied. The draft itself has no Debug implementation, so its
editor's text and undo history cannot be logged through it.

## Messages and current API evidence

The published `yori-client` 0.1.27 `StartTerminal` carries session, folder,
command, size, keep and conversation. It has no source identity or
private-session precondition. `Session::role` and `Session::shared` are
daemon facts in a listing, suitable for UI availability, not authority at
a later operation. Starting in an existing session allows its current
role and sharing policy, not the narrower handover policy.

`Attachment::input` sends raw terminal input. `Client::send` is ordinary
orchestration text delivery, not a handover-specific private-owner and
launch-generation check. `Terminal::program` names a foreground program;
`Terminal::agent` is reported status. Neither is an atomic readiness
guarantee at the instant input is consumed. A shell can replace or follow
an agent between the app's check and delivery.

Required daemon addition, for its own reviewed gate: a checked start bound
to the source IDs and folder, plus a checked delivery bound to destination
IDs and launch generation/live process. Recheck transport authority and solo
state at both operations. Bind any asynchronous work to the generation,
refuse after authority/folder changes, and never fall back to ordinary
Start/Input/Send. Negotiate a capability; older daemons explain why the
operation is unavailable. Exact wire messages are the daemon's design,
not invented here or patched in through cross-repository paths.

The approved client contract supplies three methods:
`observe_handover_source` takes exact source IDs/folder and returns a
non-cloneable source descriptor; `start_handover` consumes it with typed
executable/arguments/size/keep and returns `Started` plus an opaque target;
`paste_handover` takes that target and bounded `ReviewedBrief`, returning
a byte receipt. Each method enforces capability and originating link.
`Refused` is definite; `StartUncertain`, `PasteIncomplete` and transport
loss are uncertain and never automatically retried. No unchecked fallback.

A per-draft bridge actor owns descriptors, not the cloneable app effects.
Its key is window plus draft generation. Reinspection replaces the actor,
preserves edits and requires review again. Connection changes invalidate
the bound identities. Context/Copy require successful authoritative source
observation first, followed by current local availability checks. Old peers
with unknown sharing or absent checked capability fail closed.

Installed catalog discovery supplies the absolute executable; the app
reuses its underlying typed argv helper without the login-shell wrapper.
The daemon supplies normal login environment for the direct process spawn.
No catalog duplication, guessed path or brief argument is involved.

## Transitions

1. Open from a specific source pane. Require a currently reached machine,
   listed Owner role, solo session, live terminal and known folder for
   availability; capture exact identity. These checks never claim to
   replace daemon enforcement. Observe the exact source through the daemon
   before context becomes available. Capture no text until requested.
2. Edit the brief in a memory-only form using the app's existing text
   editor primitives. Insert selected/recent text and observed Git summary
   only by explicit actions. Refresh never overwrites user edits.
3. Copy only on user request, preserving review and showing the destination
   is still to be chosen and verified. Closing a preparation draft forgets
   it, leaves clipboard ownership alone and sends no terminal input.
   Recheck current source identity, role, sharing, reachability and folder
   before each context insertion and Copy; these remain availability checks,
   not atomic authority. Read selection from the bound pane, never focus.
4. Revalidate source availability
   and request checked start with exact identity/folder and catalog argv.
   A changed folder requires a new review; never substitute home or focus.
5. Returned exact IDs create a new tab through existing layout plumbing.
   Keep the original tab open. Starting does not copy or send the brief.
6. The user confirms the visible intended agent prompt is ready and requests
   explicit delivery. The daemon/holder checks the exact launch, live process
   and private ownership before bracketed paste; never append Enter. Success
   means bytes sent, not that the agent accepted a draft or task. Refusal keeps
   the brief; uncertain outcomes never retry or fall back to shell input.

## How it fails

- App crash: the unsaved draft is forgotten; neither source nor an already
  started destination is ended. No disk write stores brief content.
- Close brief/Escape is refused during a dispatched start or paste; it is
  not a Cancel operation. Closing the entire window/app discards local
  review state, not an already dispatched daemon operation. Forget drops
  the actor's queue; an in-flight call still completes, with a late receipt
  ignored if its window/draft no longer exists. A destination may appear in
  the normal listing; the outcome must not be assumed to have had no effect.
- Network loss/delay/reordering: no queued text input is replayed. Bind all
  replies to the operation and exact identities; stale answers do nothing.
- A second client shares either session or changes the folder: the checked
  daemon operation refuses; an app listing refresh alone is insufficient.
- Agent startup, exit, replacement or kept-terminal recovery: generation
  changes invalidate delivery; never paste to a replacement login shell.
- Hostile terminal text: bound input, remove terminal control characters
  from context, preserve ordinary Unicode/newlines, show it for review.
  No content enters shell commands or logs.
- Disk failure: no draft storage; existing tab/layout failure handling
  applies to the destination; never claim the layout was saved on failure.
- Older daemon: explicit unavailable explanation; edits stay in memory,
  but context/Copy/start require the authoritative observation. No timer,
  polling or unchecked fallback.
- Daemon restart/handover: outstanding checked requests have explicit
  outcomes; never re-send content because the connection came back.
- Two windows: each draft retains its own source and destination IDs;
  changing focus never retargets a request.

## Verification: S-181

Commands, results and unrun checks are in the [verification record](agent-handover-verification.md).

Use two isolated machines and an app actor with a stand-in catalog agent.
The stand-in visibly acknowledges readiness and records received bytes;
its launch arguments and session history are inspected for absence of the
brief. Exercise selected and recent text, multibyte bounds, Git summary,
review edits, cancellation, chosen host/folder and source still running.
Share/revoke between review and start and between readiness and delivery;
all are refused by the daemon with zero bytes delivered. Exit the agent
into a shell before delivery and prove the shell receives nothing. Change
focus, close the destination, disconnect and restart; no accidental target
or replay. A daemon without capability preserves existing edits with an
explanation and emits no launch/input effect. Model tests cover
refusal and transition; UI smoke covers editing, buttons and cancellation.

## Questions for the owner

B1 and B2 in [M10e](../gates/M10e.md) were approved on 2026-12-19.
The concrete checked daemon contract is independently approved.
The app integrates through packaged dependencies, never sibling paths.

## Review

Independent coordinator review, 2026-12-19: preparation/editor and explicit
Copy approved; B1/B2 remain pending owner decision. Required fixed source
identity, content privacy, edit preservation, visible bounds and refusal
after known authority/sharing/connection changes. No fabricated capability.

Independent read-only reviewer, 2026-12-19, also approved this partial scope.
Its corrections are included above: recheck availability at context/Copy,
bind selection to the original pane, isolate editor input and delayed
clipboard results, and preserve edits on clipboard failure. Confidentiality
promises cover Yori's handover actions; ordinary person paste is not checked
delivery and may cause the receiving program to retain the text.

Implementation interpretation/review, 2026-12-19 (not a new owner decision):
the explicit-paste workflow uses the user's confirmation of the visible
intended agent prompt. The daemon/holder enforces exact launch identity,
live process and privacy at bracketed no-Enter delivery. No native draft
endpoint or automatic readiness inference is required. Acknowledgement
only confirms bytes sent. Draft/request contents are not metadata, logs or
persisted app state; pasted content may enter normal agent/output history.

Integration review, 2026-12-19: the independently approved three-call
contract requires source observation before context. Reinspection/reconnect
preserves edits but invalidates prior identities. StartUncertain is not a
no-child refusal. It withdraws only the unconfirmed local placeholder, keeps
the draft in a dedicated uncertain state and warns to inspect the normal
listing: a child may exist. It never enters generic failed-start/retry handling.
Confirmed success still attaches the exact returned IDs before a later listing.
Closing review is distinct from cancelling dispatched work.
No native provider agent is used for development evidence: packaged scratch
daemons, holders and PTYs run local stand-ins only.

Independent app review, 2026-12-19, requested two P1 corrections; its
[review artifact](agent-handover-app-independent-review.md) records the
original findings and subsequent independent re-reviews.
The review model now retains machine/session/terminal IDs with the destination
pane. Show and Paste require the pane to display those exact IDs while live;
a structure replacement cannot confirm a different prompt for the original
checked target. This is UI consistency, not a substitute for daemon authority.

IME composition belongs to a window and review generation. Closing, hiding,
reinspection, busy dispatch or loss of input focus resets that input context.
A pending commit from the invalidated context is consumed rather than sent
to a terminal or replacement draft; empty preedit does not erase ownership.
Composition keys do not independently insert text, move the editor cursor
or close review. The initial next-nonempty-preedit boundary was rejected
in re-review: a queued canceled update is not proof of a new composition.
Native input-matrix verification remains required; automated IME injection
does not prove every platform's native event sequence.

Shared start lifecycle correction, independently adapted from the coordinator's
parallel app work: exact successful starts stay in the strip's
confirmed-but-not-listed set. Rebuilding draws that place until its first
listing, without new lookup, retry or fabricated session facts. Closing its
last local tab removes it from drawing. Normal listings take over thereafter.
Source/target eligibility also requires an open layout tab, not a hidden
pane retained only while a normal close is awaiting its answer.

### IME reset correction from independent review

The implementation follows the review's required native lifecycle boundary.
An earlier re-review on 2026-12-20 resolved the observed-preedit findings;
the later direct-Commit and P2 follow-ups are recorded above. Native
verification remains outstanding. Keep invalidation
through all queued Preedit/Commit events, including
nonempty updates. Consume them without editor or terminal effects; a
discarded Commit does not itself end the reset. Use winit's native input
lifecycle as the acknowledgement boundary: after an input-context reset,
wait for Disabled, then Enabled, before accepting another IME composition
or a direct Commit. Enabled without the preceding Disabled cannot clear
the invalidation. Empty preedit alone is not a reset acknowledgement.
Preserve ordinary deliberate key input; only IME events remain quarantined.

The native adapter retains Enabled/Disabled rather than converting both
away. Other IME behavior remains unchanged. If a backend does not acknowledge
the reset, fail closed for IME delivery rather than retarget old text;
native supported-backend verification is therefore an acceptance requirement.
No timer, inferred freshness from text, or requirement for a phantom old
Commit. A successful Disabled/Enabled cancellation permits a later deliberate
Commit even when the canceled composition never committed.
An idle Disabled event does not create a pending composition to cancel.
Automation focus changes use the same synchronizer as native focus; smoke
explicitly supplies focus rather than assuming a headless window manager.

Regression matrix: close/hide/reopen/reinspection and focus loss, each with
queued nonempty preedit plus Commit before reset acknowledgement; Enabled
alone must not release quarantine; Disabled then queued text before Enabled
also remains blocked; Disabled/Enabled without any old Commit permits fresh
direct Commit and a normal fresh composition. Smoke batches enqueue the
transition and canceled update/commit together before their explicit injected
acknowledgements, instead of pretending an old event arrives after a completed
reset. Native callbacks cannot satisfy that separate synthetic boundary.
