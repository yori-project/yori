# Native fork through the app

Status: **Coordinator approved**, 2026-12-20.
Scope: remaining happy-path UI evidence for locked [M10c](../gates/M10c.md).
This complements S-102's shell refusal and the model lifecycle regressions;
it does not change user-facing behavior or claim installed-agent compatibility.

## Story and assertions

Register app S-182 with app/protocol people. Run the real app on the harness's
private Linux display and the supplied rebuilt daemon as a process machine.
Exercise Codex and Claude forms separately with app-owned native Rust fixtures.

1. Build the fixture from this repository, install copies named codex and
   claude only under the run's scratch machine, and explicitly select the
   typed fixture shell with `MachineBuilder::shell`. No real agent is launched.
2. Start a clean source terminal through public harness steps, then exec the
   absolute fixture with the appropriate explicit resume UUID. Use separate
   scratch folders and distinct invented source UUIDs for the two programs.
   No latest-chat lookup, picker or fixture-only daemon state mutation occurs.
3. Open that source in the real app. Record its exact machine, session,
   terminal, pane and tab identities from the app's state, plus the fixture's
   process identity and folder. Wait for the source to report ready.
4. Right-click that pane and pick the actual rendered Fork conversation row
   using existing app-person mouse steps, not `terminal.fork-conversation`,
   a direct client fork call or a model invocation.
5. Wait for a focused live destination pane in a different tab and session,
   with a distinct exact terminal ID on the same machine. Require one added
   terminal only: compare complete machine-scoped listed terminal-ID sets,
   requiring exactly the child added and no originals removed. Missing,
   duplicate, cached or incomplete listing facts do not qualify. Pane/tab
   counts are separate assertions; no pending/unknown/refused state qualifies.
6. The destination fixture validates the native argument vector exactly:
   Codex `fork UUID`; Claude `--resume UUID --fork-session`. Its expected UUID
   is the source's literal fixture UUID. Wrong ID, missing ID, extra picker
   arguments or resume without fork fails instead of producing a ready marker.
7. Verify its actual working directory equals the source's directory, its PID
   differs, and the source PID, pane, tab and exact IDs remain unchanged and
   live. Send different harmless input through each app pane and observe each
   fixture's distinct acknowledgement. Never infer identity from an address.
8. Verify both sessions are private through public listing facts. Retain a
   final screenshot/state and assertion results, then let the world's normal
   cleanup end only these fixtures, holders, daemon, app and display.

The fixture prints neutral role/readiness/acknowledgement text, never its private
source UUID or full argv. Fixture-owned records under scratch contain only the
facts assertions need; no real histories, credentials or profiles are read.
This is real app/PTY/native-command integration with stand-ins, not proof of
provider history semantics. No macOS window or agent is started; current Mac
checked-launch support remains incomplete and cannot count as passing evidence.

## Fixture and safety boundary

Keep the fixture implementation in focused Rust modules belonging to the app's
scenario crate, with a small binary entry and parser tests. Do not copy or link
daemon fixture/source files. Reuse public harness process/world cleanup and
app automation APIs; add only narrow app-person inspection steps if needed.

The typed shell must preserve the scratch machine's PATH, remove ENV/BASH_ENV,
and never read startup profiles. It validates the supported login adapter
invocations and executes only the fixed non-login capture payload or explicitly
allowed scratch-fixture/non-login-shell launch. Unknown forms fail closed.
The real environment utility and success framing execute; an exact capture-only
marker proves production capture occurred. Normal shell startup cannot create
that marker. Fixture argument-parser tests cover unknown invocations, malformed
IDs, incorrect fork forms and the marker distinction before the UI run.

The fresh process-machine harness clears its child environment, assigns a
scratch HOME, and puts its controlled scratch .bin first in PATH, followed by
/usr/bin and /bin. Source startup uses absolute fixture paths; the typed shell
preserves this PATH through the exact environment capture without profiles.
Before each case, check both named copies are executable regular non-symlink
files and byte-for-byte identical to the reviewed compiled binary. Immediately
before Fork, verify the source's loaded /proc executable too. These controlled
first-match lookup facts establish fixture selection before the action without
a daemon-discovery API or protected environment inspection. The scenario alone
owns these copies until cleanup. No profile, provider, credential or external network operation
is permitted. Existing harness child-only scratch environments remain its own
responsibility; this work never repoints the invoking HOME or CODEX_HOME.

## Package boundary and verification

Required fresh actual archive: `yori-scenario` with
`MachineBuilder::shell(&Path) -> Self` and `AddedStart.shell: Option<PathBuf>`.
The added public field requires checking downstream exhaustive constructions;
this scenario uses a process machine rather than an added runtime. The fork
client/protocol contracts are unchanged, but the export must be a coherent set
of actual archives including the previously added fork API. Use a separately
named disposable registry/app copy and its own target; keep final-dmIU immutable.
No tracked dependency version/lock change, path dependency or publishing.

Also require the supplied post-login-environment daemon binary with its exact
hash recorded. The former frozen binary is not sufficient capture evidence.
All Cargo invocations are capped, offline/locked, jobs one, nextest threads four,
and distinct short scratch Yori homes. Run parser/catalog tests, workspace
all-target check/Clippy, formatting and app S-182 through the repository recipe.
Preserve the first failure; do not relabel unsupported platform/harness facts
as passing or rerun unchanged failures merely to obtain a pass.

Proposed owned changes: a native-fork scenario subtree and registration,
app-owned typed fixture modules/binary registration, any narrow app-person
inspection steps, catalog row and this design/gate verification record. Source
files remain within size/function limits. Production permission and launch code
is out of scope; the reviewed read-only automation privacy field below exposes
an existing received fact for assertions.
The coordinator approved explicit source starts: `codex resume UUID` and
`claude --resume UUID`. The native foreground process itself carries the literal
ID; production observation validates its process and folder. No hook setup,
invented observation API or kept-chat metadata writes are needed. This tests
explicit-ID startup, not fresh-chat hook binding. The fixture shell accepts a
neutral start token and execs the absolute native fixture with that literal ID,
so neither the terminal nor its input transcript prints the ID.

Fresh packaged inputs are available in the separately staged fork-harness
snapshot. Implementation may proceed; independent fixture/scenario review is
required before any runtime scenario launch.

Implementation review checkpoint: source startup uses `Program::Default` with
the explicit fixture shell. It accepts `bash`/`-bash` and the exact integrated
`--rcfile <scratch Yori home>/shell/bash/init.bash -i` form without opening
that file. The neutral input selects a literal resume and execs the native
fixture directly. Unknown shell commands refuse. Compiler output lives under
the consumer's own target in a run-unique folder, not its short runtime home.
Readiness requires both the public native program mark and fixture ready text;
full folders come from public terminal listings, not shortened pane labels.

The coordinator required a public privacy check for both exact sessions.
Automation now exposes the already-received `shared` fact on session rows;
cached or unavailable facts are null, never inferred private. A serialization
test covers false/true/cache, and the scenario requires false on both sessions
through its source, child and post-fork input assertions. Independent review
includes this narrow read-only automation addition. No permission rule changes.

The public source-start step sets cwd to a distinct per-name scratch folder.
The scenario explicitly creates and canonicalizes each expected folder and
compares it with public listing and native fixture proofs. It checks the actual
loaded executable through the fixture PID before Fork and after both pings.
Command names and catalog IDs are separate typed case fields (claude versus
claude-code); full terminal IDs are scoped by the expected machine.

## Retention-only correction

Design and completed delta approved by the independent reviewer and coordinator.
The separately approved corrected-source run passed in 4.975s; screenshot/state
survive cleanup. Paths, hashes and limits are in the verification record.

The first approved S-182 run passed all assertions, but its successful report
retains only story/summary. The final screenshot request used the temporary
world root, which cleanup deleted; no final state was saved. Do not describe
that run as retaining visual evidence or rerun unchanged.

Keep the existing CLI recipe and packages. Replace only the final evidence
step: create a new evidence directory beside this run's compiled fixture under
the public `target_dir()`, at `native-fork-fixtures/<world-root-name>/evidence`,
use the existing checked
`takes_a_shot(path, None)` app-person method, and serialize the same app's
public automation state beside it. Record the retained path in the story.
Use create-new directory/file semantics so evidence is never overwritten;
an artifact-write failure fails that evidence step rather than silently
claiming retention. No provider, daemon metadata, environment capture or
authority behavior changes. The first report remains untouched.

This avoids a new cross-package hook: the existing `RunOptions::before_cleanup`
hook is only available to a programmatic runner, not to this recipe's scenario
body. A unique target directory with the existing screenshot/state APIs is
the scoped correction. Completed-code review preceded the separately named
runtime evidence run; the original assertion pass and its report remain intact.
