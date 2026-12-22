# T10f.3 — reusable native panels

Historical API 3 design. See [API 4 and current approvals](panel-approval.md) for the successor.

[Gate M10f](../gates/M10f.md) · Reviewed, 2026-12-20.
Supersedes T10f.2 for package selection, view, input and snapshots.

## Promises

1. One app window owns a local guest. No machine, session, client,
   daemon, CLI, relay or terminal wire dependency in the panel contract.
   The app renders the guest's bounded components and owns focus, input,
   installation, encrypted storage, sandboxing and worker lifetime. No
   host branch on a plugin name, meaning, field ID or action ID.
2. Only an exact app-trusted package can run. No new capabilities or
   distribution approvals. No app change to add another fixture beyond
   reviewed package data and executable bytes.
3. Preserve editing, draft recovery, stable record identity and the
   machine-switch privacy guarantees in [T10f.2](mac-panel.md). Future
   machine actions would need separate approval and mediation through
   the existing client with an explicit target and daemon authority.
   There is no such operation here.

## State

Compile trusted package data into the app. One official descriptor
contains stable lowercase ID, display name, canonical GitHub repository,
exact tag, API, target-to-asset records and optional distribution evidence.
No distributed package has approval yet. Require the Mac Team ID, signed
probe with independent digest and exact final asset digest in the chosen
target before network. Keep the existing signature, notarisation and
on-launch checks. Never read policy from a response, guest or user file.

Only harness fixtures can select additional embedded descriptors.
Independently reviewed local pins bind packages and targets to distinct
assets. No fallback to live transport for fixture bytes. A live Linux
test can use only the official demo pin. Validate canonical URL, exact
version, known host target, safe asset basename, API, digest syntax,
unique IDs, repositories, targets and assets. Reject an invalid catalog.
The host presents approved choices and an exact URL, then explicit
confirmation. No directory scan. Use immutable resolved package data
for the worker, retries and removal. Treat the guest view as untrusted.

The package ID scopes private directories, writer lock and fixed internal
cache names. Retain the existing directory ID, Keychain account derived
from canonical repository and authenticated context for existing data.
Use the same encrypted file and reject unsupported snapshots without a
write. Old unreleased API 2 envelopes lack API 3 fields and must fail
visibly and remain unchanged. Never initialise an empty store on failure.
Notebook keeps its existing private record encoding. Test it separately
from the envelope. Fixtures use isolated directories or memory and never
real keys. Removal is confirmed and preserves production state.

## Messages

API 3. UTF-8 LF JSON objects, at most 2 MiB before LF. Request
{api,turn,action,fields,state}. Open once at turn and action zero with
the last snapshot's fields and opaque state, or [] and empty string.
Later turns increment u64 by one with one displayed action ID, current
fields in view order and empty state. Each field is {id,value}. Reply
{api,turn,components,state}. Persist {api,fields,state}. Reject unknown,
duplicate, positional, stale or malformed values. No guest path or RPC.
A restored reply must preserve all saved draft IDs and values exactly,
including deliberately cleared values. On mismatch fail before writing.

A view is an ordered flat array of 1–24 tagged objects with kind:
- heading and text carry label.
- input carries id, label, multiline and value.
- actions carries 1–4 items. The first action in the first such group
  is primary. Lists alone have no implicit submit.
- list carries label and items. Columns carries 1–3 lists, each with
  label and items. An item is {id,label}. Lists may be empty.

No mandatory control, no recursion. At most 8 inputs and 128 actions
total, unique nonzero u16 IDs across actions and fields. Labels are
nonblank. Labels and single-line values ≤256 UTF-8 bytes, multiline
values ≤8192 bytes with LF. State ≤640 KiB before outer escaping.
No other control characters. Check before dispatch, rendering and saving.
This leaves room for outer escaping. Keep the existing queue, deadlines,
resource limits, isolation probe and signature policy.

## Transitions and failure

Keep window and unique instance tokens on replies. Scope control hits
to a view generation, including field focus and pagination. On leaving
a field, hiding, removal or submission cancel composition. Tab follows
declared fields. Keep focus on an existing field or the first available
field. Protect the terminal even for read-only views. Paginate native
rows and reveal keyboard focus. Render guest labels only as text.
Save edits by field ID with the existing single ordered draft worker.
Reject a stale submit. Persist validated replies atomically before
enabling controls. Failure preserves the last durable snapshot. Show
late errors on reopen. Confirm discard of temporary fixtures explicitly.

Installation, timeout, reaping, network loss, disk failure, concurrent
writer and restart follow T10f.2. Stale events never target a new
package. A disconnected machine or daemon handover cannot change any of
this state. The host enforces all controls without trusting the Rust
adapter. Existing versions fail closed. No new owner decisions needed.

## Verification and review

First run a failing daemonless UI exercise and guest contract tests.
Use a scratch app with remote-only mode, empty homes and no daemon
executable or machine. Verify zero remote machines and panes, exercise
Notebook, confirm removal, then filter and expand a sample results
list in the same running process. Record executable SHA-256, PID, both
package identities and screenshots. Verify S-090 independently with
the released daemon. Test package substitutions, invalid components,
stale events, storage separation and incompatible snapshots. Inspect
dependency and diff boundaries. Native Mac acceptance remains separate.

Three independent reviewers cleared the design on 2026-12-20 with
these refinements. Use a single ID namespace, reject duplicate, unknown
and positional fields throughout. Submit the exact previous input IDs
in order. On opening enforce the eight-field limit and bounded UTF-8,
then check restored IDs and values against the returned view. Preserve
explicit blanks. Empty fields with empty state mean first use or a
stateless guest. Separate panel input ownership from the focused input.
Cancel IME across pages, fields and instance or focus changes. Invalidate
stale hits even after paging. Test with a shared synthetic key across
identities. Keep fixture and distribution roots disjoint.

The owner's baseline confirms the daemonless client can show connected
and a synthetic local row. Inspect the app process tree, daemon home for
sockets, zero remote machines and zero panes before, during and after use.
Hash the actual running Linux executable before and after and record the
same PID, package digests and successful actions. No model adjustment.

Implementation review found leaked input labels in ordinary automation,
selection loss on retry, stale hits after view changes, a delayed input
method commit that could reach the wrong editor and assumptions about
mandatory editors in tests. The app now redacts all control labels
outside fixtures, preserves package selection, binds hits and composition
to view generations and remembers the visible page across focus loss.
The starter refuses unknown state. Re-review found no remaining blocker
in the app boundary or authoring contract. Native acceptance is separate.
