# Input and observer review on dev

21 December 2026 · [Locked scope](gates/M10f.md) · [Reviewed design](designs/panel-continuity.md)

## Decisions

This comparison predates the [revised CPU policy and Mac checks](panel-cpu.md).
Default builds still hide panels. No release inputs, guest APIs, grants,
credentials, daemon, CLI, relay or protocol changes.

The owner delegated the choice of the warning. The coordinator requested
a local instruction without any of the rejected input. The warning and
its dismissal are app UI. No input content is added to diagnostics.

## Before and after

- S-090 had once failed on a duplicate viewer attachment. Eight unmodified
  runs passed here. A deterministic workspace test nevertheless captured
  an Attach for the same terminal before Detach of the previous pane.
  A viewer can open a temporary layout before the owner creates the
  first shared tabs. The app now adopts the existing local panes by
  machine, session and terminal. It keeps focus on the original terminal
  even if tab order changes. It clears the temporary viewing flag.
  New terminals still attach. Omitted ones detach. Review identified
  a lost-terminal case that detached without leaving. A failing test
  confirmed that too. The old reverse mapping now survives until cleanup.
- The previous host sent a second delayed synthetic commit to the scratch
  terminal after Hide. An empty mark, a lifecycle callback and a change
  of focus cannot prove a commit is fresh. Tests also caught continued
  preedits rebinding after a same-length edit. Keep separate input state
  per window for native and automation callbacks, with the original
  edit revision and no saved text. Suppress ambiguous commits and
  show **Input not sent**. Dismissal and ordinary keys clear the notice
  without arming the input method.
- For recovery, the producer must end the canceled sequence and begin a
  new marked composition. Confirm it to resume direct commits. This
  relies on ordered delivery. The published window library can announce
  permission changes ahead of buffered input. It exposes no token that
  distinguishes a delayed commit from a new direct commit with identical
  events. A direct-only input method cannot supply the required preedit.
  Ordinary keys still work. Switch input methods to compose and confirm
  a character if necessary. Arbitrarily reordered callbacks remain a
  platform limitation.
- S-090 now rejects multiple delayed commits, checks that dismissing the
  notice gives no authority, and confirms a new composition followed by a
  direct commit. The viewer must see the resulting terminal marker and
  the later post-capture marker with no private fragments. Folder,
  revocation and stale machine-switch checks remain. The released
  daemon is unchanged. These composition events come from automation.
- A separate private display check uses a canceled automation preedit,
  real Fcitx 5 and Mozc keyboard conversion, then delayed automation
  commits. The reading program must receive exactly `xyz` during
  recovery. Tests also cover the reverse order with a native clear.
  Independent reviews checked the design, adoption, cleanup, producer
  separation, warning and keyboard evidence.

## Matrix case 13

The earlier Wayland failure showed only ｎ in a focused driving pane
after the warm-up. It preceded conversion and had no focused panel.
Five baseline runs per backend passed. The previous warm-up could send
another n before checking for a delayed response. The test now checks
the observed mark before sending another warm-up key. Compositor
roundtrips alone cannot establish what Mozc has consumed.

The first conversion retains the rapid six-key path on X11 and
Wayland. The diagnostic pass observes changes between taps under a
single original ten-second deadline. It requires no specific
intermediate glyphs. Both require にほん, conversion, then exactly
日本 in the terminal. The driver test checks both cadences. On timeout
the bounded trace includes focus, driving state, mark lengths and
partial or completed byte counts. No retry or longer timeout.
The historical trace cannot identify which component lost progress.
Later passes do not prove the historical timeout is resolved.

## Reproduction

Run in private scratch homes with four nextest threads and the released
Yori 0.1.27 binary. Run each command to completion before the next.
Use `just check` separately in Notebook and the registry. In the app run

```sh
just check
just panels-disabled
just panel-demo
just panel-proof
just registry-proof
YORI_SMOKE_MATRIX=1 just app-smoke both 10 --exact input_matrix mozc::native_composition_does_not_release_canceled_automation
```

The demo scenario uses the released daemon with synthetic GitHub replies.
The panel and registry proofs use controlled fixtures and private displays.
No public service, publisher account or production installation is needed.
Keep the local screenshots and machine-specific process audit out of the
repository.

## Verification on dev

- Serialized checks passed for Notebook (20 tests), the registry (8,
  one staging test ignored) and the app (1,300, with 68 skipped).
  Dependency checks passed with 29 existing duplicate-version warnings.
  Both Linux guest builds matched the pinned fixtures byte for byte.
- The feature-off build exposed neither panel command and made no
  IPv4 or IPv6 connect or sendto calls in the traced test. The panel
  and registry proofs used the same opt-in host, SHA-256
  `929b5a6ff618726b5bdce52aa57e9235449fb95fc8ab2ed578ce6f27f42503e6`.
  Notebook and Results ran in the same process before the restart
  check, with zero remote machines, zero panes and no daemon socket.
  Release, registry and publisher inputs were fixtures.
- S-090 passed, followed by eight consecutive stress passes with the
  released daemon. The mixed-input smoke test initially tried to
  click a private control by label. That label is intentionally absent
  from the ordinary automation surface. The test uses Escape instead.
- Twelve targeted tests passed on each Linux backend. Ten further runs
  per backend passed both case 13 and mixed input. Each backend logged
  20 rapid conversions and 20 diagnostic conversions. Each matrix
  reported 19 passes and three Mac-only cases. Pinyin, Hangul and
  Unikey were unavailable on both backends.
- Ten consecutive rounds passed all three Linux lifecycle tests
  (stopped launcher, stalled close with draft retention and failed
  exchanges). The before and after process inventories matched exactly.
  Eight unattributed older processes were left untouched. No extra
  panel process or sandbox launcher remained. Native Mac cleanup
  evidence is still deferred.

## Source review recheck on 21 December

Independent design and implementation reviews covered the two
corrections below. Scope, guest pins, grants, CPU limits and default
exposure are unchanged. Tests used private Linux homes.

### Approval refresh

Before the fix, an explicit fetch error returned invalid policy,
and reopening the directory offline returned interrupted despite a
valid cache. An offline lookup also overwrote an existing interruption
marker. The app now holds the same lock through download, reports
unavailable on that error and does not fall back during that review.
The next offline lookup can use the authenticated, unexpired cache.
An existing interruption still blocks offline use.

The tests inject fetch results at the adapter boundary for a failed
body read and an unexpected status such as HTTP 429. No public server
was queried. Connection failures, 404 and 5xx remain offline as before.
The tests check lock contention, the marker during and after failure
and a later review after reopening the real directory. Complete bytes
require a durable guard before inspection. An unwritable guard, a
modified signature, rollback and candidate damage all fail closed.
A valid signed block survives offline use.

### Outside composition

A first scenario run without proof of terminal focus passed on the old
app. With an observed terminal mark required, S-090 reproduced loss of
`に` in Notebook. The app now distinguishes a real end of that mark from
a local display reset. A fresh marked start may bind the panel whether
focus changed before or after the empty preedit. Unmarked late commits
remain blocked, including the second one that used to slip through.
A native permission reset cannot supply the end. The local warning,
private edit revisions and independent input sources remain in force.

S-090 checks the exact title and excludes the character from the
observer's terminal. These transitions use controlled automation
events. Real Mozc conversion is checked separately on both backends.
The outside mark clears in the terminal. A subsequent private clear
must stay in the panel. The first test draft inverted the latter
assertion and was corrected during review.

### Final Linux build

The full smoke run exposed clipped compact status text at 960 px on
both backends. The opt-in Extensions button took 32 px from the row.
The footer now uses the avatar's space for a compact message when
needed, also reserving it when a pill and compact message coincide.
The three buttons keep their hit areas. The unchanged chat smoke
test and an X11 screenshot confirmed the complete message.

After the layout fix, `just check` passed 1,308 tests with 68 skipped
and the same 29 dependency warnings. Default exposure and network
checks passed. S-090 passed against the released 0.1.27 daemon.
Both fixture proofs reported the same host SHA-256,
`e1d98fcbbc03de12d828062a9062f2c4338cfad654385e92e58264ac11c6649e`.
Notebook and Results ran before restart in one process, with zero
remote machines, zero panes and no local daemon socket.

The full `YORI_SMOKE_MATRIX=1 just app-smoke both 1 --nocapture` run
was **not clean**. X11 passed 56 of 59, Wayland 57 of 59. Chat and
both input checks passed. Each matrix had 19 passes, three Mac-only
cases and no Pinyin, Hangul or Unikey engine. Neither the earlier
case 13 timeout nor the duplicate attachment recurred.

- Both backends timed out in `splits` waiting for two panes after
  closing a watched pane. A confirmation was visible. The smoke test
  expects immediate closure, while S-142 requires a question.
- Both timed out in `windows` after reopening. The test requires all
  panes running. The last states included four exited panes on X11
  and six on Wayland.
- X11 also failed `m6::presence` reading a missing rectangle. The
  screenshot showed the requested avatar outside the three drawn
  initials. The earlier full X11 run passed that check.

For comparison, an isolated build of the unchanged app at `f0867a6`
using its own lockfile, the same released daemon and private displays
passed chat and failed `splits` and `windows` at the same ten-second
waits on both backends. The first isolated presence check passed.
A five-run baseline stress check reproduced the missing rectangle
on X11 in its first round. The backtrace leads to `person_card`
in `tests/smoke/m6.rs`, which clicks a specific person even when
that avatar is in the overflow. All three failures remain outside
the two corrections. No change to the close contract, restoration,
presence, smoke assertions or deadlines.

All ten rounds of three lifecycle tests passed on the final build.
The inventory before and after the runs matched exactly. All eight
unattributed processes were left untouched, with no new panel or
sandbox launcher left over. Native Mac validation remains deferred.
