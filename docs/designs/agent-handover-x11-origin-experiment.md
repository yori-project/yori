# Native creation identity and X11 producer experiment

Gate: [M10e B5](../gates/M10e.md) · Status: **Broader proposal deferred**
Date: 2026-12-20. DEV TEST ONLY. No production adoption, UI activation,
cached-source edit, publication, installation, external contact or new worktree.
The [origin contract](agent-handover-native-origin-contract.md) and its
[independent review](agent-handover-native-origin-review.md) remain controlling.

## Scope and review request

The actionable request is now the narrower
[XIM channel experiment](agent-handover-xim-channel-experiment.md), which
requires no public API/common-window-identity change. The broader envelope
and E2 proposal below remain deferred, not authorized implementation scope.
Keep the exact archive/provenance plan below; do not wait for other platforms
to evaluate the independently testable XIM producer/channel hypothesis.

This is a concrete experiment, not an assertion that X11 lifetime attribution
is solved. Goodall owns common identity and X11 changes only. The coordinator
routes the common interface to the separate Wayland and Mac/Windows designers;
their designs and backend files are not edited here. No dependency source is
patched before this design's independent approval.

Two separately reported results are required:

- E1: reproduce lost creation identity in actual XIM callback/channel delivery,
  then preserve it through the dependency's producer and output queue.
- E2: test a creation-request sequence boundary before X11 raw-event filtering
  or origin assignment. Sequence validity is a prerequisite, not inferred from
  an E1 pass. If it cannot be established, report E2 unresolved and stop that
  patch; do not turn token tagging into a claimed raw-attribution fix.

Cold first-IME enable and native platform acceptance are separate, unchanged
blockers. Existing failed evidence is retained. No app binary is activated.

## Exact source and staging layout

Everything new lives below `target/native-toolkit/` in this worktree; this
document is the only tracked design addition. The source is the unmodified
cached crates.io archive `winit-0.30.13.crate`, not a Git checkout or beta.
Archive SHA-256:
`a6755fa58a9f8350bd1e472d4c3fcc25f824ec358933bba33306d0b63df5978d`.
Its packaged VCS record names `e9809ef54b18499bb4f2cac945719ecc2a61061b`.
Neither identifier establishes behavior; they identify the inspected input.

| Relative staging path | Purpose |
|---|---|
| `upstream/winit-0.30.13.crate` | Byte-identical retained source archive |
| `upstream/winit-0.30.13/` | Pristine extraction, never patched |
| `sources/x11-baseline/` | Independent copy with regression instrumentation only |
| `sources/x11-experiment/` | Independent copy for reviewed common/X11 patch |
| `packages/baseline/`, `packages/experiment/` | Distinct actual disposable archives/checksums |
| `consumers/baseline/`, `consumers/experiment/` | Fresh archive extractions and minimal typed consumer |
| `cargo-homes/baseline/`, `cargo-homes/experiment/` | Private offline registry seeds, not shared overlays |
| `provenance/`, `logs/` | Input/output inventories, exact commands and separate results |
| `tooling/` | Typed Rust staging/test orchestration, if existing tooling cannot suffice |

Copy bytes, never hardlink writable caches. Record input archive and all-file
inventories, exact experiment patch, baseline instrumentation patch, toolchain,
Cargo features, each consumer lockfile and archive checksum. Preserve the
original cache, app manifests/lock, prior package snapshots and native evidence.
Production `Cargo.toml` SHA-256 at assessment:
`01e1a596556f39b4963c01e75081e75243c796f507b772cfcad41e76df36d2bf`;
production `Cargo.lock`:
`a665bd1041ca7fa28b8eaaebcef8743853cc0cf5e72cf05d425388ebbf1bfe5f`.

The minimal consumer depends on `winit = "=0.30.13"` with only `x11,rwh_06`,
through its own disposable package source. No path dependency to patched
source or app is used. Its lock/checksum substitution is recorded as DEV TEST
ONLY; no archive is represented as an authentic published replacement.
Package-local private producer tests run from the extracted archive too, not
only the editable source tree. The consumer checks public event-origin wiring;
it is not Yori and cannot launch agents, connect daemons or activate review UI.

## Common creation identity: retained allocation, not a history counter

Propose an opaque `CreationId` owning an `Arc` to a private allocation. Clone
retains that same allocation; equality is allocation identity, not raw native
handle or allocation contents. Hash uses the allocation identity consistently.
No numeric counter, wraparound rule, random collision assumption, retired set
or window-count cap. A pending event retains a token, not an OS window.

Allocate the token before native creation can invoke callbacks. The native
instance, its producer/context data and every pending event/command own clones.
An old allocation cannot be reused while any such reference remains. Once
all producers and queues relinquish it, normal reference counting reclaims it.
Tests must prove those references actually cover every tested queue; merely
declaring this type does not establish native callback lifetime safety.

For this disposable experiment, propose an explicit, breaking API envelope:
`Window::creation_id()` returns the token; `Event::WindowEvent` carries both
the existing raw-derived WindowId and CreationId; `ApplicationHandler` receives
both. The common dispatcher forwards the token unchanged. Debug shows no input
text. This is NOT a production API decision or a facade that invents a token
when dispatching. Retaining WindowId separately avoids confusing native handle
lookup with origin. No numeric serialization or synthetic token constructor.

The X11-only build wires every compiled window-event constructor and queued
redraw/activation path to the instance token. A missing producer is a compile
error, not a default origin. Other backend compilation/porting belongs to its
own reviewed slice; the experiment cannot claim cross-platform completion.
The coordinator must settle this common envelope with the other designers
before parallel edits to shared dependency files.

## E1: XIM producer and buffer correction

Pinned source facts: `ImeContextClientData` contains a raw window ID and sender;
the real preedit callbacks send `(ffi::Window, ImeEvent)`; EventProcessor drains
that channel and derives WindowId from the raw value. Its composing flag is
global. `ImeRequest::Allow/Position` also queue raw window IDs. Recreating an
XIC on permission change currently uses the raw-window context map again.

Reviewed experiment changes would be:

1. Store the instance CreationId in UnownedWindow and XIM context client data
   before calling XCreateIC. Pass the same token through XIC recreation and
   input-method reconstruction; neither operation creates a new window token.
2. Actual callback/channel records carry raw ID, CreationId and payload. The
   consumer compares the token with the live binding before touching composing
   state or emitting a WindowEvent. A stale callback cannot affect B's state.
3. Compose tracking is associated with the producing identity, not a global
   old-End/new-Start flag. Delayed A End must not cancel B's subsequent Update.
4. Queued Allow/Position, redraw and activation retain origin as well. Check
   identity before changing an XIC or operating on a potentially reused XID.
5. Retirement removes only the matching binding/context. Late old destruction
   must not remove a replacement. Native XIC destruction's existing callback
   validity rule must be audited; Arc does not make a freed FFI pointer valid.

Typed package unit tests invoke the actual preedit_start/draw/done callback
functions with valid fixture-owned ImeContextClientData, then the actual
channel-drain/emission path. If needed, extract that existing drain into a
named production helper without changing baseline behavior. Never substitute
a test-only sender that attaches a generation after the callback.

Baseline: create A producer with raw XID R, enqueue its callbacks, retire its
binding, create B producer with the same R, enqueue B, then drain. Assert old
and fresh outputs cannot identify B as the same source. The uncorrected raw
identity path must fail this contract. The trace adapter reports actual
producer identity, not a manually selected expected generation.

Corrected: old A is discarded or remains explicitly A; B commits/updates once
with B's token. Check stale commands, A-End/B-Update interleaving, callbacks
during construction, failed initialization, and reclamation using Weak token
references after producer and channel records are dropped. Repeat raw reuse
without a history table; every replacement is accepted.
These are real dependency producer tests with controlled inputs, NOT a native
IME/server reproduction. A missing red baseline is a failed experiment.

## E2: raw X event attribution before token assignment

Pinned entry order is `process_event -> process_xevent -> XFilterEvent`, before
event-type dispatch. Thus filtering only output events is too late: an old raw
key could already operate on a replacement XIC. `with_window` currently uses
the current raw-ID map; DestroyNotify removes that map/context by raw ID.

Candidate rule for the isolated 64-bit Linux experiment: capture the full
CreateWindow request sequence from its x11rb cookie. Store it with the raw XID
and CreationId before installing producers. An event for that raw XID must
have a validated, comparable server sequence at least as new as that creation
request BEFORE XFilterEvent, state mutation, context lookup or token stamping.
An older event is retired input and is discarded, not assigned B's token.
The token then survives all downstream buffering and callbacks unchanged.

This rule depends on an actual native ordering fact: a server event generated
before B's creation must retain an earlier sequence through Xlib delivery.
Installed Xlib headers describe serial as the last server-processed request;
x11rb exposes a u64 request sequence. That alone does not prove shared Xlib/XCB
sequence reconstruction, replayed XIM events, extension cookies or wraparound.
Do NOT use nearest-current-sequence reconstruction for an arbitrarily delayed
old event. Numeric comparisons on fabricated fixture serials are not proof.

Audit/verification must enumerate the recipient before filtering: core key,
client-message, selection requestor, map/configure/reparent/destroy subject,
property/visibility/expose window; XI2 uses its event surface, not root/child.
GenericEvent cookie ownership/data must remain valid while inspected. Device
events have no window origin; any derived window event needs the validated
focus binding, not an unqualified current raw active_window value.

The raw-event test must retain an actual dependency-received A event before
process_xevent, recreate raw ID R as B, then resume that event through the real
entry point. Baseline must demonstrate stale attribution/state change; the
corrected path must reject it before XFilterEvent and deliver a genuinely new
B event exactly once. Include stale DestroyNotify so B cannot be removed.
Do not obtain a green result solely by injecting a new token at a test sink.

A disposable X11 server/connection fixture, if approved with this design,
can capture real sequence values, retain events and explicitly request reuse
of the released resource ID. It is not an existing/live desktop connection.
No server is launched during design. If the experiment is limited to headless
callback tests, E2's native sequence premise remains unverified: report that
limitation rather than claiming a corrected native raw path.

Test core and XI2 ordering, XIM-forwarded/replayed input, mixed Xlib/XCB
requests, and protocol sequence rollover. Missing validity for one class is
an E2 blocker, not permission to drop arbitrary fresh input or refuse windows.
Broader 32-bit/long-running sequence handling is not claimed from a 64-bit run.

## Execution plan after independent producer approval

Use distinct short scratch YORI homes, never HOME/CODEX_HOME; offline Cargo,
NEXTEST_TEST_THREADS=4, one Cargo job, capped recipes and separate target
directories for each baseline/experiment/consumer. Copy seeds privately, never
modify original caches. First resolve offline availability; missing dev crates
or tools are reported, not installed/downloaded or silently removed from gates.

1. Verify pristine archive/inventory and unchanged production hashes.
2. Stage baseline instrumentation/tests, package it, and run the typed producer
   regression from its fresh archive extraction. Preserve expected red output.
3. Only then apply reviewed producer fixes in the experiment source, preserving
   the same behavioral assertion and recording any API-only trace adaptation.
4. Package/re-extract independently. Run producer tests, consumer compile,
   applicable fmt/check/clippy and approved scratch-native cases. Review the
   complete dependency diff and new-file/function sizes independently.
5. Record reproduced facts, corrected disposable behavior, unresolved native
   attribution/first-IME facts and shipping prerequisites in separate sections.
   Preserve failing runs; do not retry into acceptance or activate the app.

## Current disposition

No staging copy, dependency patch, package build or test has run yet. Common
envelope and E1 are ready for independent technical review; E2 explicitly
requires the sequence/replay premise to be established. B5 authorizes this
bounded experiment, not that premise or any shipping result. Common allocation
and X11 files remain owned here; other designers' files remain untouched.
