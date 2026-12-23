# Extensions verification on dev

20 December 2026 · [M10f](gates/M10f.md) · [Design](designs/registry.md)

This is the pre-correction baseline. See [subsequent checks](panel-corrections.md)
for the current build, fixture provenance and outstanding limits.

## Scope and baseline

API 4's usability baseline passed 1,273 app checks and 18 Notebook checks.
It had no Extensions page. The new scratch proof failed on the unknown
`extensions.open` command. The repeated invalid, missing and expired
policy regression failed before enforcement. Later runs exposed
unreachable compact removal, an unhandled model command and obsolete
executable retention. Each case passed after correction.

## Scratch app

Run `just registry-proof` on the dev Linux x86-64 harness with Xvfb.
The driver uses a disposable home, no daemon path, no personal profiles
and a recording-only browser adapter. It writes screenshots underneath
`target/registry-proof/`. Run `just panel-proof` to check the generic
guest boundary and `just panel-demo` for S-090. Use the released
`YORI_BIN` for S-090. Do not point the harness at a real app home.

The registry and two-guest proofs used the same app SHA-256
`8b19e36687c640681fe09c15d34ea9d6459a14d39ec24b842b38cb1e2014613e`.
Within one running process the registry walkthrough used actual compiled
Rust Notebook bytes, native input and rendering, Linux isolation,
verified signed metadata and an encrypted scratch draft. The public
registry, GitHub responses, authority, publisher, clock, storage key and
browser handoff were simulated. No report was sent.

- Started unlisted. Opened the sidebar grid, rejected mismatched catalog
  bytes, searched for missing and matching terms, pressed Enter for
  details and Escape to go back. Approved the exact listing in the
  next signed generation. The earlier install review could no longer
  start a guest. Re-reviewed and granted only private storage.
- A hidden draft stayed hidden on returning from Extensions. Installed
  showed the saved release. Updates showed the replacement. Review
  started with no grants. A truncated executable left the prior signed
  index and encrypted draft byte-identical. Retrying restored the draft
  with the new verified digest and removed the previous executable.
- Report preview opened no link. The explicit public browser action
  produced a title and editable body with public metadata only.
  Security produced the fixed private advisory path. Known blocked
  releases were denied through Discover and mixed-case URL review.
- Restarted offline at 640 × 400. Installed allowed removal or a fresh
  update check. Cancel returned to details. The URL path displayed
  Remove on page one. Next, Previous, Cancel and Confirm removal worked
  with zero remaining cached executables and no guest or daemon.
- Screenshots include `invalid.png`, `discover.png`, `details.png`,
  `review.png`, `beside.png`, `jump.png`, `updates.png`,
  `failed-update.png`, `report.png`, `blocked.png`, `offline.png`, `blocked-url.png` and `remove.png`.

## Checks and remaining limits

App formatting, Clippy, dependency checks and 1,278 tests passed with
66 skipped. The display matrix passed 11 tests each on X11 and Wayland.
The earlier [intermittent Wayland IME timeout](panel-verification.md)
remains unexplained. Passing reruns do not establish its resolution.
Notebook passed 18 tests, lint, dependency checks and reproducible builds.
The separate two-plugin proof checked zero remote machines, panes and
local daemon processes or sockets, including draft restore and grant
refusal. S-090 passed with the unchanged released 0.1.27 daemon,
including a stale transfer after a machine change.

Apple silicon app and test targets passed cross-target Clippy.
Operator fixtures included an arm64 structural check only. Real Mac
launch, signing, notarisation, Keychain and OS isolation, live release
installation, GitHub-hosted workflow runs, publishing setup and owner
acceptance remain unverified. No production credentials, push, release,
publication, installation on a personal device, sync or Preview work.
