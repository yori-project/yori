# Panel continuity under M10f

[Locked scope](../gates/M10f.md) · Reviewed · 21 December

The later [CPU decision](../panel-cpu.md) supersedes the original
hold and authorises native Mac validation. No process renewal or retry.
Default exposure stays off.

1. Private input cancellation must stay bound to the originating edit
   revision, even through an empty preedit. Reject unprovable callbacks
   and keep native and synthetic lifecycle signals separate. A fresh
   direct commit needs a trustworthy observed origin transition.
   No text comparison, timer, inferred key or replay. Test late commits,
   overlapping cancellation, direct input and new composition.
   If native provenance cannot be established with the published input
   library, document the exact indistinguishable traces and fail closed.
2. Diagnose the real matrix with the existing virtual keyboard and
   input method. Record only controlled test milestones. Synchronize
   on observed state rather than artificial delays. Keep timeouts,
   real keys, conversion and byte checks intact. Isolate the observer
   attachment race by tracing the app's attachment lifecycle. Serialize
   conflicting app actions only if the cause is established. No relay,
   client, protocol or daemon change. Require the same observer to see
   the later markers without private input. No retries to mask failure.

Retain diagnostics only in private test homes. Recheck both backends,
both daemonless examples and registry against the same build, the
released-daemon scenario, normal gates and process inventory. Keep
hostile paths and deterministic interleavings as regressions.

## Review decisions

The observer opens a temporary read-only layout before the owner
publishes a structure. Rebuilding with fresh pane IDs can attach first
and detach second. On adoption, rebind local panes by exact machine,
session and terminal. Keep the tab showing its focused terminal.
Remove the temporary flag. Let ordinary rebuild attach new terminals
and detach gone ones. No new authority or changes to attachment calls.

The virtual keyboard's roundtrip is with the compositor only. Require
the original rapid sequence with final composition, conversion and
byte checks. Also observe real preedit changes after individual taps
in a separate diagnostic with one deadline. Intermediate glyphs are
observations, never the product contract. Never type a compensating key.
Native lifecycle callbacks can be synthesized ahead of buffered text.
They cannot certify the origin of automation callbacks or retire a
pending private edit by counting one commit. Separate input producers.

## Cancellation and recovery

The owner's delegate chose a local, text-free re-entry warning.
A canceled producer must see an end (empty preedit or rejected final
commit) and a new nonempty composition before its direct commits may
resume. Never advance on an empty commit or synthetic permission reset.
A continued preedit before that end cannot follow focus. A commit
without the fresh start remains blocked however many arrive. Retain
edit revision across preedit updates. Other input producers have
independent state and cannot advance this one. Keep a blocked warning
local and clear it after successful recovery. There is no producer
token for arbitrary reordered native callbacks. Do not claim such
provenance or import changes from another checkout.

## Source review recheck

Keep the approval directory locked across recovery, download and
acceptance. An explicit fetch error means unavailable for that review.
Never use the cache for that failure. The existing adapter classifies
connection failures, 404 and 5xx as offline. Offline lookups retain
their existing clock and signature checks.
Neither path creates nor removes an interruption. Once bytes arrive,
persist the interruption guard before checking them. Leave it in place
through any failure, including signature rejection and rollback.
Only successful durable acceptance retires it. Recovery must still
reject damaged candidates and enforce signed blocks.

An observed empty preedit ends an outside mark but its commit may
still follow. Remember that distinction across focus changes. Allow
outside delivery while still outside. With panel focus, block an
unmarked late commit, warn locally and require a new marked start.
A new nonempty preedit after that end may bind the focused field.
A lifecycle reset clears display marks only and cannot supply the
observed end. Preserve canceled private input barriers, edit revisions
and producer separation. Exercise both orders of focus and empty
preedit, a late commit, a synthetic reset and a fresh composition.

### Extensions button and existing footer messages

The full Linux chat smoke check found a regression with the opt-in
Extensions button. Keep all three buttons and their hit areas.
When a compact status would no longer fit beside the avatar, give it
the avatar's space. Use the measured text width. When an update pill
and a compact message coincide, always reserve the space for them
and the pill's optional link. Retain the avatar otherwise. No changes to
chat, its text, the default build or the smoke assertion.
