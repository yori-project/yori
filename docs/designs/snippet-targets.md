# Design T5u.2: Snippet execution targets

Gate: [M5u](../gates/M5u.md) · Status: **Reviewed** (2026-12-25)

A snippet may optionally choose **where** and **how** it runs: a specific
owned machine, a target (**Focused pane**, **Shell**, or a catalog agent),
and whether to always open a new tab. Everything in the targeting logic lives
in the app (D27), with one small allowlist addition in `yori-daemon`'s
kept-chat recognition so newly started agent snippets keep chat recovery
across reboot.

## Promises

1. **Right machine, or nothing.** A snippet with `machine` set never runs on
   another machine. Offline, not answering, unknown, ambiguous or shared
   machines are refused with a clear reason — never queued, never redirected.
2. **Exact V1 behaviour for untargeted snippets.** A snippet with no
   `machine`, `target`, or `new_tab` takes T5u.1's exact path, refusals
   included (an exited pane still refuses, S-187).
3. **Preview and action cannot disagree.** One pure `snippet_plan` function
   produces the Jump anywhere badge, footer wording and execution plan; an
   external edit to `machine`, `target` or `new_tab` while Jump anywhere is
   open deselects the row so Enter cannot run it somewhere new.
4. **No prompt runs as an agent subcommand or option.** Verified catalog
   `prompt` forms guard against both leading `-` options and single-word
   subcommands, are passed as whole arguments through `exec`, and are never
   added to `resume`.
5. **No blind queue or accidental approval.** There is no `OSC 7501`
   ready-wait queue (Q6). Agents without a verified `prompt` form still run
   when focused and refuse if a new tab is needed. A targeted agent whose
   focused pane is `Blocked` (permission, question or auth) is refused.
6. **Interactive Shell tabs.** A new Shell tab runs through the target
   machine's interactive login shell so rc files and aliases apply, handles
   leading `-` safely, and leaves a usable interactive login shell after the
   command finishes or after Ctrl+C.
7. **Zero-loss file edits and fail-closed parsing.** Optional keys are
   omitted at their defaults; bad types drop that entry with its line number
   (never silently falling back to "any machine"); id-less entries hash the
   new fields when set so handles never collide.

## State

| What | Where | Written by | Bound, and when it goes |
|---|---|---|---|
| Optional `machine`, `target`, `new_tab` on each snippet | `snippets.toml` and `Workspace::snippets.list` | the config thread | within the 1 MiB file cap |
| Draft targeting (`machine`, `target`, `new_tab`) and keyboard focus | `Workspace::snippets.draft` | the Settings form | goes on save or confirmed discard |
| Snippet dropdown (`DropdownRow::Snippet(SnippetDropdown)`) | `Workspace` window dropdown | clicking / key-activating Machine or Target | closed on pick, Escape, outside click, draft close, or choice-list change |
| Catalog `prompt` forms | `catalog/catalog.toml` (`Entry.prompt`) | compile-time catalog parse | static |

### File format (`snippets.toml`)

```toml
[[snippet]]
id = "7a3f9c01e4b28d10"
name = "Start Mac runner"
command = "yori-mac-runner start"
machine = "9e3779b97f4a7c15"
target = "shell"
new_tab = true
```

- `machine` (optional string): saved from the UI as the owned machine's
  16-hex `MachineId` fingerprint (`"local"` is never written; saving a
  machine pick before the local key is known is refused). Hand-edited files
  may write a 16-hex id or a machine name, resolved at run time; opening and
  saving the form without changing Machine preserves the written value.
- `target` (optional string): `"shell"` (reserved word, forbidden as a
  catalog id) or a catalog agent's `id` (never a tool or editor). Omitted
  means **Focused pane**.
- `new_tab` (optional bool, default `false`): omitted when `false`. In a
  hand-edited file, `new_tab = true` with omitted `target` runs as `Shell`.
- **Fail-closed parsing:** wrong types (`machine = 123`, `new_tab = "yes"`),
  empty strings (`machine = ""`, `target = ""`), or unknown types reject that
  `[[snippet]]` entry with its line number rather than loading it untargeted.
  Unknown machine values or unknown catalog agent ids load with a warning in
  Settings and refuse cleanly on run.
- **Synthetic handles:** for id-less entries, keep the V1 hash when all three
  new fields are at defaults; include `(machine, target, new_tab)` in the
  hash whenever any of them is set so entries differing only in target get
  distinct handles.
- **Spliced edits (`edit.rs`):** new optional keys are inserted in one
  combined splice right after the `[[snippet]]` header (alongside `id` when
  added). Clearing a key removes its whole line (and any inline comment on
  that line). Round-trip verification checks all fields.

### Catalog `prompt` form (`catalog/catalog.toml`)

```toml
prompt = ["--", "{prompt}"]
prompt_pad_single_word = true   # optional bool, default false
```

- Allowed on `kind = "agent"` only, validated at parse time: `{prompt}` once
  as its own whole argument, no empty or NUL pieces.
- Appended after `start` and after `conversation` (when present) via
  `through_login_shell` (`exec "$@"` / `exec $argv`). Never added to `resume`.
- When `prompt_pad_single_word = true` and the prompt contains no ASCII
  whitespace, append one trailing space so CLIs whose parser checks
  subcommands even after `--` (verified on Claude Code: `claude -- mcp` runs
  `mcp`, whereas `claude -- "mcp "` is taken as a prompt) always treat it as
  a prompt.
- Verified entries shipped in T5u.2:
  - `claude-code`: `prompt = ["--", "{prompt}"]`, `prompt_pad_single_word = true`
  - `codex`: `prompt = ["--", "{prompt}"]`
  - `antigravity`: `prompt = ["--prompt-interactive", "{prompt}"]`

## Messages

- No protocol changes.
- In `yori-daemon`: `crates/daemon/src/holder/program/kept_chat/agents.toml`
  adds optional `prompt` prefixes (`["--"]` for `claude-code` and `codex`,
  `["--prompt-interactive"]` for `antigravity`), and `agent.interactive()`
  accepts `[...prompt, <non-empty-arg>]` and `[with_id, <uuid>, ...prompt,
  <non-empty-arg>]` while still rejecting unguarded arguments, extra flags,
  and resume+extra args. `resume_chat.rs` still resumes with `[program,
  resume, id]` only — never replaying the prompt.
- `state` JSON (`model/state/snippets.rs`) exposes `machine`, `target`, and
  `new_tab` on each item and in the open form.

## Transitions

### Pure planner: `snippet_plan(&self, snippet: &Snippet) -> Result<Plan, String>`

One pure function drives Jump anywhere's badge, footer text, and `run_snippet`:

```rust
pub enum Plan {
    /// V1 path: paste + Enter into `pane`.
    Here { pane: PaneId, program: Option<String> },
    /// Open a new interactive login shell tab on `machine`.
    NewShell { machine: MachineId, place: NewTabPlace },
    /// Open a new agent tab with its verified CLI prompt form on `machine`.
    NewAgent { machine: MachineId, agent_id: String, agent_name: String, place: NewTabPlace },
}

pub enum NewTabPlace {
    /// Focused pane is already on `machine` (and editable): new tab after it, inheriting folder.
    InFocusedSession,
    /// Focused pane is elsewhere (or none): new session on `machine` in its home folder.
    NewSession,
}
```

#### Step 1: All-default fast path
If `snippet.machine.is_none() && snippet.target == SnippetTarget::Focused && !snippet.new_tab`:
run the exact V1 focused-pane checks and return `Plan::Here` (or the exact V1
refusal).

#### Step 2: Resolve target machine `M`
- If `snippet.machine` is `Some(raw)`: resolve strictly over
  `machines.visible_owned()`:
  1. Exact 16-hex `MachineId` match wins.
  2. Otherwise exact name match: 1 match wins; 2+ matches refuse naming the
     clash; 0 matches check if it matches a shared machine (refuse naming it
     as shared) else refuse as unknown machine.
- If `snippet.machine` is `None`:
  - Use the focused terminal pane's machine if a terminal pane is focused;
  - Else use `machines.starred_now()?`.

#### Step 3: Classify focused pane (when `!effective_new_tab`)
Effective target when `target == Focused && new_tab == true` is `Shell`.

If `!snippet.new_tab`, inspect the focused pane (if it is a terminal on `M`):
- **Still coming** (`Starting`, `Attaching`, `Reconnecting`, `Unreachable`):
  refuse with the pane's own status note (never spawn a duplicate tab right
  after ⌘T).
- **Gone** (`Exited`, `Lost`, `Ended`, `Failed`, or non-terminal tab, or
  focused pane is on another machine): proceed to Step 4 (open new tab).
- **Live on `M`:**
  - `Focused`: matches → V1 typing/paste checks → `Plan::Here`.
  - `Shell`: matches iff `pane.program` is known and
    `catalog::is_shell(&program.name)` → V1 typing/paste checks → `Plan::Here`.
    (If unknown program or non-shell, proceed to Step 4.)
  - `Agent(id)`: matches iff `pane.program` is known and
    `catalog.find(program)` is an agent with `entry.id == id`.
    - If matching AND the listed terminal's `t.agent` reports
      `AgentState::Blocked`: refuse (*"`<Agent>` is waiting for your answer
      first"*).
    - Otherwise V1 typing/paste checks → `Plan::Here`.
    - If not matching: proceed to Step 4.

Note: if the focused pane **matches** machine and target but someone else
drives it, the user is a Viewer, its machine isn't answering, or
multiline/tab needs bracketed paste, refuse with that V1 reason (never
silently open a new tab around a driving conflict).

#### Step 4: Plan a new tab on `M`
- Check `M` is owned (shared machine → refuse: *"can't start a terminal on
  shared machine `<name>`"*), reachable (`self.reachable(&M)?`), has room
  (`room_for_a_terminal`, `room_for_a_tab`).
- Check `self.installs.of(&M)`:
  - If `None`: if a look is in flight (or not yet started), refuse with
    *"still checking what `<name>` has — try again in a moment"* (and trigger
    `catalog_reached(&M)` on run); if the last look failed, say so.
- Choose `place`:
  - If the focused pane is a terminal on `M` and its session is editable →
    `NewTabPlace::InFocusedSession`.
  - Otherwise → `NewTabPlace::NewSession`.
- For `Shell` (or `Focused` with `new_tab`): return `Plan::NewShell`.
- For `Agent(id)`:
  - Look up catalog entry `kind == Agent` (unknown or non-agent → refuse).
  - Require installed on `M` (else refuse: *"`<Agent>` isn't installed on
    `<name>`"*).
  - Require `entry.prompt.is_some()` (else refuse: *"`<Agent>` can't be
    started with a prompt: open it, then run this again"*).
  - Return `Plan::NewAgent`.

### Starting the new tab (`workspace/snippets/start.rs`)

- **NewShell:**
  - POSIX shells (`POSIX_SHELLS` in `catalog/start.rs`):
    ```
    [shell, "-l", "-i", "-c", "set +m 2>/dev/null; trap 'trap - INT; exec \"$0\" -l -i' INT; eval -- \"$1\"; trap - INT; exec \"$0\" -l -i", shell, command]
    ```
  - `fish`:
    ```
    [shell, "-l", "-i", "-c", "eval $argv[1]; exec $argv[2] -l -i", command, shell]
    ```
    (with `fish`'s `SIGINT` handling tested where fish is available; fallback
    to `/bin/sh` with the POSIX form for unknown shells).
  - Starts with `Run::Command(argv)` and `keep: Some(self.keep_terminals)`.
- **NewAgent:**
  - Builds `Run` with `start` + optional `conversation` (new UUID when
    supported) + `prompt` (padded if `prompt_pad_single_word` and single word).
  - Starts tab and calls `self.started_agent(&machine, &agent_id)`.
- **After-run bookkeeping:**
  - `finish_input_command` records typed input on the focused pane **only**
    when `Plan::Here` actually sent `Effect::Input` (never after opening a
    new tab).

### Form UI, controls & keyboard order

- Controls in `ui/snippets/form.rs`, in keyboard `Tab` order (amending Q21):
  1. `Name` (text input)
  2. `Machine` (dropdown: *Current machine*, then `machines.visible_owned()`;
     unknown saved value shown selected until changed)
  3. `Target` (dropdown: *Focused pane*, *Shell*, then catalog agents —
     filtered to installed agents when a specific detected machine is picked,
     still showing a saved uninstalled/unknown target selected with a quiet
     note)
  4. `Always open a new tab` (switch, shown when Target is `Shell` or
     `<Agent>` only; hidden for `Focused pane`)
  5. `Command` (multiline text input; `Tab` inserts a literal tab,
     `Shift+Tab` moves back to the previous visible control)
- Dropdown integration (`model/workspace/dropdown.rs`, `ui/dropdown.rs`,
  `ui/menu_keys.rs`):
  - Add `DropdownRow::Snippet(SnippetDropdown)` (`Machine` | `Target`) with
    owned `(String, String)` choices (picked by value, not index, and closed
    automatically if the draft closes or machine list changes).
  - Route snippet dropdown picks through `change_draft` so saving freezes
    them too.
  - Stop IME composition when opening any dropdown and include open
    dropdowns in `typing_held_off` so IME text never types under an open
    list. Clear `snippet_press` when a dropdown opens.
  - `⌘Enter` / `Ctrl+Enter` still saves the draft (not swallowed as a
    plain-Enter dropdown pick).
- Switch control (`ui/form/controls.rs`):
  - Accept an explicit `Target` argument so Settings keeps `Target::Setting`
    and Snippets uses `Target::Snippets(Hit::NewTab)`.
- All new UI labels, tooltips, badges, and refusal messages live in
  `crates/app/src/language/` packs (preserving S-197).

### Jump anywhere (`model/jump.rs`, `ui/jump.rs`)

- `Item` for snippets carries `(machine, target, new_tab)` (or a `SnippetSpec`
  tag) so changing any of them on disk while Jump anywhere is open deselects
  the row.
- Row shows a quiet target badge when non-default (e.g. `mac`, `Shell · mac`,
  `Claude Code · new tab`).
- Footer uses `snippet_plan`:
  - `Plan::Here { program: None, .. }` → `run`
  - `Plan::Here { program: Some(p), .. }` → `run in <p>`
  - `Plan::NewShell { machine, .. }` → `run in new shell on <machine>`
  - `Plan::NewAgent { agent_name, machine, .. }` → `start <agent_name> on <machine>`
  - `Err(_)` → `run` (Enter displays the exact refusal in the footer).

## How it fails

- **Machine offline / not answering / unknown / ambiguous / shared:** refused
  immediately in Jump anywhere with a clear reason; nothing queued or sent.
- **Older app (`v0.1.32`) reading a `v0.1.34+` `snippets.toml`:** `v0.1.32`
  ignores unknown keys, so it runs a pinned snippet in the focused pane.
  Forward compatibility holds from older files to newer apps only.
- **Command visibility in new tabs:** commands started via `StartTerminal`
  appear in the terminal's listing, history (truncated to 1,024 bytes), and
  the OS process list; Settings → Snippets and `docs/client.md` note this
  alongside the plain-text warning.
- **Shared sessions:** when already focused in a shared session on the target
  machine, a new tab opens in that session and is visible to its members, as
  with ⌘T. Cross-machine runs open a private new session in the target
  machine's home folder (repeated runs create separate sessions).
- **Shell running a script:** the daemon reports scripts for `node`,
  `python3`, `bun`, `deno` and `ruby`; a shell running a `.sh` script still
  reports the shell as its foreground program, so `Shell` matches it.
- **Shell history & `exit`:** commands run via `eval` in a new Shell tab are
  not added to shell history, and a snippet that explicitly runs `exit` still
  ends the tab.
- **Daemon refusal after start:** as with ⌘N / ⌘T, Jump anywhere closes once
  the start is requested and any daemon refusal shows as `Status::Failed` on
  the new pane.

## Questions for the owner

All resolved and locked in [M5u](../gates/M5u.md) (Q22–Q26, 2026-12-25).

## Review

Round 1 (2026-12-25), by Claude Opus 5.6 (independent read-only review
against `v0.1.32` app, daemon, real PTY shells and CLIs): not ready to build
before fixes; all 10 blocking issues (B1–B10) and 10 important issues
(I1–I10) folded directly into this specification and the gate amendment:

1. Amended gate M5u (B1) and kept default V1 snippets on their exact path
   with a 3-way pane-state split for targeted snippets (B2).
2. Replaced `[shell, -l, -c, command]` with the interactive rc-loading,
   Ctrl+C-safe shell form tested on zsh/bash PTYs (B3).
3. Added per-agent checked `prompt` forms with Claude Code's single-word
   subcommand guard (B4) and `yori-daemon`'s `kept_chat` allowlist update for
   reboot recovery (B5).
4. Dropped `PendingPrompt` / `OSC 7501` fallback and refused `Blocked`
   targeted agents (B6).
5. Replaced `Machines::find` with a strict `visible_owned()` resolver (B7).
6. Made TOML parsing fail-closed on bad types and hashed new fields for
   id-less entries (B8).
7. Unified badge/footer/run under `snippet_plan` and added targeting fields
   to Jump anywhere's `Item` (B9).
8. Extended `DropdownRow` and `controls::switch` for Snippets, added IME/open
   lifecycle guards, live `catalog.find(pane.program)` matching, keyboard
   focus order, and `finish_input_command` / `started_agent` fixes (B10,
   I1–I10).
