# T10f.11 · Portable panels beyond the test harness

[M10f](../gates/M10f.md) · Built · 22 December 2026

Builds on [the experiment](portable-panels.md). Its message framing,
import list, guest limits and identity rule are unchanged.

## Promises

1. A portable release is one module for Mac and Linux, signed by its
   publisher's own Ed25519 key. No Apple identity is asked of an author.
2. Module bytes are data. Only the runner built into the app is ever
   executed, inside the existing sandbox and watchdog.
3. A build without `panels` contains none of this. A `panels` build
   without a runner, probe (Mac) or approval key refuses to open a panel.
4. Native packages keep every check they have. On Linux a native package
   still runs only as a test fixture.

## State and formats

- **Release manifest.** The existing envelope and domain. Portable means
  target `wasm32-wasip1`, asset `panel-v4.wasm`, `source` with the full
  lowercase commit and no `team`. Native means `team` and no `source`.
  The assets sit on the publisher's GitHub release beside
  `yori-panel-wasm32-wasip1.json`.
- **Runner.** The build reads `YORI_PANEL_RUNNER` (an absolute path) and
  `YORI_PANEL_RUNNER_SHA256`. Both or neither, else the build fails. The
  bytes are compiled in, so the app's own signature covers them, and are
  checked against the pin before every launch. On Mac the installed copy
  must also carry the app team's Developer ID and notarisation, as the
  probe does. The harness uses the same runner and drops its fixture copy.
- **Builder.** Cargo hashes the build machine's type into the module, so
  Mac and Linux builds of one source differ by 16 bytes. The pinned
  digest is always the x86-64 Linux build's.
- **Cache.** The module is stored 0600 in the release's own folder and
  checked against the signed digest at every open.
- **Account.** Unchanged: portable domain, publisher key, repository, id.

## Transitions

1. **Which release.** An installed package fixes its kind, then a listed
   one does, and only that manifest is fetched. A new direct URL chooses
   once from the release's asset list: native if this device runs native
   panels and that manifest is there, else portable. A failure after the
   choice is final. A changed kind or publisher key is refused, naming
   the change, and the installed release stays.
2. **Listing.** The catalogue may hold both kinds. Duplicate ids and
   repositories are refused first. Then an authentic entry this device
   cannot run is left out. A malformed one refuses the whole catalogue.
3. **Open.** Lease and policy check. Module downloaded and checked, or
   read from the cache and checked, outside the policy lock. Runner
   check and probe (Mac). Then under the policy lock, recheck the policy,
   launch the sandbox, hand the module over and wait for `ready`. The
   first view and activation each recheck the policy, as today. An
   update that fails before activation keeps the old release.
4. **Remove.** Deletes the index, module and runner copy. Saved
   data stays.

## Catalogue

A portable reference adds `source` and `digest` to `plugin.toml`.

**Validating builds nothing.** Given the candidate commit, it reads that
commit's own objects. The submodule `sources/<id>` must point at `source`
with the repository as its URL. The signed manifest must name the same
source, version and digest. The published module must have that digest,
a Wasm header and a size the app accepts. This shows only that the
publisher claims this source.

**Reproducing proves the claim.** `registry reproduce <id>` reads the
committed reference, requires `source` to be a commit whose package
version matches, exports its raw blobs, and refuses Cargo configuration
files, links and dependencies outside crates.io or the export itself. It
calls the pinned toolchain's own cargo, never rustup. Fetching runs in a
sandbox with a network and no terminal, home, environment or credentials. Two
builds run in fresh sandboxes with no network. It fails unless both
equal the reference's digest. A reviewer runs it by hand after reading
the source, and a pass is required before `approve`. It is never a pull
request check and never part of signing.

**Deciding covers both kinds.** Stage, verify, approve, withdraw and
block accept portable releases exactly as native ones.

## Failure

| Failure | Result |
|---|---|
| Runner absent or differs from its pin | Refused before any sandbox starts |
| Module changed on disk | Refused. Never replaced by a download |
| Publisher key, id or kind changed | Refused as a different publisher |
| Older or equal version | Refused |
| Policy blocked, expired or changed since review | Refused before launch |
| Guest loops, grows memory or breaks framing | Runner stops it. The last view stays for recovery |
| Guest spins between requests | Existing idle CPU limit stops it |
| App killed while writing | Old release and draft remain |
| Storage allowed on Linux | Saved to an ordinary file since [T10f.12](portable-lifecycle.md) |

Limits are proven with the largest Notebook, 32 full notes, saved,
moved and reopened, not only with small edits.

## Review

Independent design reviewer, 22 December 2026. Eight findings, all
accepted: isolate the fetch step from the source's own Cargo and rustup
settings, make portable releases blockable, make the reproduced digest a
condition of approval, read the submodule from the candidate commit,
choose the kind once, name a kind change, download outside the policy
lock, and apply the app's module limits in the catalogue. Whether a
plugin may ever move its notes to a new kind or key is gate question 2.

Independent implementation review, 22 December 2026. Seven findings, all
fixed: submitted build code could read the reviewer's terminal, a
reviewer could run a pull request's own tooling, the builder followed a
link left in its output, an unused patch escaped the dependency check,
the update steps failed, two tests could not fail for the reason they
name, and a direct portable install showed a blank publisher.
