# T10f.1 — Private panel

Historical design. See [T10f.2](mac-panel.md) for Mac safeguards and
[T10f.3](reusable-panels.md) for current packages, views and snapshots.

[Gate M10f](../gates/M10f.md) · Status: **Built** (2026-12-19 UTC)

## Promises and threat model

1. One optional panel per app window. Its lifetime, draft, controls and
   pending action are independent of terminal focus, grants, shared
   structure (D23), reconnect and daemon handover (D27). No daemon changes.
2. Only one locally pinned executable runs. No clipboard, files, scripts,
   credentials, terminal streams, network or app commands for the guest.
3. Treat URLs, server, asset, process and output as hostile. Trust the
   local build and pin, app, OS and system sandbox. Kernel or sandbox bugs,
   covert timing channels, local screen recording and authorised local
   automation operators are outside this boundary. Never log field text,
   raw child errors or signed redirect URLs.

## Implementation proposal and state

Demo build only. A window owns a visible/hidden flag and install form,
pending request, running view or stopped message in RAM. Escape hides,
Jump anywhere → Private panel reopens. No automatic install or reload.
One worker owns a child and its pipes, sleeps waiting for a button, and
terminates on channel closure or failure. One request in flight, one view.
Window identity and a fresh instance token keep replies bound to origin.
Drop stale replies. Window closure loses state. No panel data in layout,
session, clipboard, history or ordinary automation state. Only controlled
harness runs expose test controls.

## Messages and transitions

1. Edit the suggested URL, explicitly Install. Accept exactly
   https://github.com/yori-project/yori-notebook-plugin . Fetch the fixed
   /releases/download/v0.1.0/panel-v1-x86_64-unknown-linux-musl by HTTPS
   GET off the UI thread. No credentials or proxy. Allow one HTTPS redirect
   to release-assets.githubusercontent.com only, no userinfo or port
   changes. Bound time, headers and body (2 MiB). Only 200 and the locally
   pinned SHA-256 for that target proceed. A labelled harness fixture
   replaces transport only. No writes to the app home.
2. Linux x86-64 only. Pass the verified static ELF bytes and syscall
   filter via private anonymous file descriptors to /usr/bin/bwrap.
   Set close-on-exec on all other nonstandard descriptors before launch.
   Use new user, PID, IPC, mount, UTS and network namespaces, disable
   further user namespaces, clear environment, drop capabilities, new
   session, no controlling terminal, stdin/out pipes and null stderr.
   Mount only the verified bytes as /panel in an otherwise empty read-only
   root, no proc, devices, host libraries or sockets. Apply seccomp before
   entry, check architecture, default deny. Permit only the static runtime's
   memory, local signal, thread setup, time, I/O on inherited descriptors
   and exit needs plus execve for /panel, the sole executable. No opening
   paths, socket creation, process creation, tracing or process signalling.
   Enforce no new privileges, 64 MiB address space, five CPU seconds total
   and no core files. Kill on parent death. Never launch outside isolation.
3. Exchange a single UTF-8 JSON line per turn (4096 bytes excluding LF).
   Both directions include "api":1 and "turn":u64 starting at zero and
   increasing by one, echoed by the reply. Bound both pipe directions and
   the whole exchange by a deadline. First input adds {"action":0,"text":""},
   later one displayed nonzero u16 action and current field text. Additional
   reply fields {"title":"…","text":"…","buttons":[{"id":1,"label":"…"}]}.
   Reject unknown fields, controls in strings, empty title or labels,
   duplicate IDs. Up to 256 bytes per string and 1…8 buttons.
4. Native single-line editor with backspace and IME commit. Reject
   oversized input visibly as a whole. Enter activates the first button.
   Click other buttons. Bind clicks to the displayed turn. While waiting,
   disable edits and further actions. Escape always hides. Hold key releases
   too. Hide then reopen in the same window over another machine to continue.
   Members see only their own app.

## How it fails

No durable writes. Restart and other windows start empty. Bad URL, missing
asset, timeout, wrong digest, missing sandbox or unsupported platform
refuse installation. A stale turn, malformed response, resource limit,
worker failure, EOF or crash stops the panel. Kill and reap on failure
or window close. No fallback to source, terminal or another window.
Network loss after install has no effect. A pending bounded operation may
finish on close but cannot reopen a window. Exercise sandbox denials with
a separate static test probe, and the real package through S-090.

## Questions for the owner

Trust answered in the gate. No new authority requested.

## Review

Round 1 (2026-12-19 UTC), independent reviewer. Clarified hide vs close,
stale actions and key releases. Owner replaced the Wasm design before code.

Round 2 (2026-12-19 UTC), independent reviewer cleared native design.
Both sandbox layers mandatory. Close setup descriptors, discard host cwd,
set hard and soft limits. The empty root restricts execve paths. Use one
absolute deadline per exchange (including sandbox startup for turn zero),
never extended by partial I/O. Reject missing LF, duplicate fields and
overflow. Detect idle EOF at the next action. Test refusal without isolation.

### Catalog extension for local gates

Session guidance requested local gate validation. The adapter is a builder choice. The published 0.1.27 catalog
API hard-codes the built set. In the test adapter, require a local
milestone absent from that set to have a matching gate heading, an actual
Locked or Done status and a roadmap entry. Leave planned ranges such as
M10 alone. To request all the published checks, represent a verified
local gate's built state with a recognised milestone token in memory
only. Never edit the catalog on disk, suppress diagnostics or drop rows.
Test missing and unlocked gates and prove the checker still catches a
missing scenario, wrong story or missing kind.

Round 3 (2026-12-19 UTC), independent reviewer cleared the test adapter
subject to exact heading and status checks, rejection of ambiguous gates,
and tests for all three published checks. The shared checker consults
the milestone solely for built status and diagnostics.

### Review follow-up and live example

The implementation review found a missing input boundary. A composition
started in the panel can finish after Hide. In each window, remember a
panel preedit without retaining its text. When leaving the editor via
Hide or submission, cancel that producer's composition. Suppress
ambiguous callbacks, including repeated direct commits. See the
[21 December follow-up](panel-continuity.md) for the ordered recovery
boundary and local warning. Ordinary keys continue working.

S-090 runs the real Notebook with two invented notes, including a
draft across a machine switch. Test IME and keys, including a delayed
commit after Hide. Check the viewer during and after editing, separated
by real terminal output. Optionally record PNGs with the existing shots
facility on the run's own display. A demo recipe runs this scenario.
An interactive launch on an explicitly chosen private test display uses
new scratch homes and the same fixture. No network service or new guest
capability. Keep the live GitHub path separate and unpublished.

Round 4 (2026-12-19 UTC), independent reviewer cleared the follow-up.
Preserve the marker through empty preedit and OS disable, and guard input
received while a new view is pending. Test delayed commit after Hide.

### Implementation review

Independent reviewers checked the host isolation, Notebook contract,
package transport and window input routing. The original privacy check
looked only for a card label after hiding. The stronger test reproduced
a late commit in the viewer's terminal. A per-window composition marker
and OS input reset addressed the finding. The reviewer checked the fix.

The sandbox review confirmed the mandatory launch controls by inspection.
The isolation probe now checks process creation directly. Host tests
cover incomplete output, launcher failure, child reaping, the launcher's
hard limits and an expired deadline. The clock starting before spawn was
checked by code inspection. The transport tests distinguish size refusal
from a digest mismatch, cover a missing asset and refuse a second redirect.
Live download requires a separately authorised release. This review
covers the pinned Linux demonstration only.
