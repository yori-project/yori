# Design: First-launch quick start guide and preferred agent prompt

Status: **Agreed** (2026-12-14)

Written before the task's first line of code and kept true as the task is
built. When built, user-facing behaviour lives in [client.md](../client.md)
and this file stays as the record of why.

## Promises

1. **First launch only.** A fresh install with no `layout.json` opens the
   Quick Start guide automatically at Step 1 (`connect`) alongside the first
   terminal tab. An existing install (any `layout.json` already on disk
   without `quick_start_pending: true`) does not open it automatically.
2. **Non-blocking interactive tour.** The Quick Start guide is drawn as a
   floating card anchored beside the sidebar with an accent highlight ring
   around the live sidebar control for the current step. It never places a
   full-screen scrim, never blocks clicking sidebar rows/buttons or typing
   into terminals, and hides while any modal dialog (Add a machine, Share,
   SSH address card, preferred agent picker, relay warning, Jump anywhere)
   is open.
3. **Six guided steps covering every requested workflow.**
   - Step 1 (`connect`): anchored to `+ Add machine` in the sidebar footer,
     with an **Add a machine** action button that opens the Add a machine
     card. Reflects live status when another owned machine is added.
   - Step 2 (`folders`): anchored to This machine's Folders button, with a
     **Show folders** action button (when hidden) and live status when
     folders are open.
   - Step 3 (`pins`): anchored to This machine's first pin (or first folder
     row when folders are open, else This machine's row), explaining how to
     pin folders, toggle a pin's files, and use hover quick actions; offers
     **Show folders** when hidden with no pins, and live status once pinned.
   - Step 4 (`groups`): anchored to This machine's first group (or first
     pin, else This machine's row), with an inline diagram illustrating
     dragging one pin onto another to create a group, double-clicking to
     rename, and dragging out to ungroup; shows live status once a group
     exists.
   - Step 5 (`quick-actions`): anchored to This machine's machine-row quick
     actions cluster (falling back to This machine's row), introducing
     customisable quick actions across machine rows, pins, folders, files,
     the top bar, the pane bar, and the `+` menu (including hover groups),
     with an **Open quick actions** button that opens Settings → Quick
     actions on the Machine surface and live status once open.
   - Step 6 (`quick-agent`): anchored to This machine's first pin (or This
     machine's row), listing catalog agents installed on This machine with
     their marks so the user picks their preferred agent and clicks
     **Start \<Agent\>** to save `agent = "<id>"` in `settings.toml`, mark
     the preferred agent chosen, start that agent right away (in the first
     pin's folder if one exists, else a new session in home), and complete
     the guide.
4. **Dismissed cleanly and reopenable via Jump anywhere.** Clicking **Skip**,
   **Done**, the close `✕`, or **Start \<Agent\>** dismisses the guide and
   clears `quick_start_pending` in `layout.json` so subsequent launches do
   not reopen it. Any user can reopen it anytime via Jump anywhere (`⌘K`,
   command `quick-start.open`, title `"Quick start"`), which shows the full
   sidebar, unfolds This machine, and starts at Step 1 without re-arming
   auto-open on future launches.
5. **First-click preferred agent prompt on a pin's quick agent button.**
   When a user clicks a pin's quick agent button (`Target::PinAgent`), if
   no favourite agent is set (`settings.agent` is `None`),
   `preferred_agent_asked` is `false`, and two or more catalog agents are
   installed on that machine, a modal **Preferred agent picker** opens over
   the window (like the SSH address card). Selecting an agent saves
   `agent = "<id>"` to `settings.toml`, sets `preferred_agent_asked = true`
   in `layout.json`, closes the picker, and immediately starts that agent in
   the pin's folder. Selecting **Use the most used** sets
   `preferred_agent_asked = true`, leaves `agent` unset, closes the picker,
   and starts the most-used agent there. Subsequent clicks quick-start
   immediately without prompting. When only one catalog agent is installed
   on that machine, clicking starts it immediately without a single-option
   modal.
6. **Backward and forward compatible `layout.json`.** New fields in
   `SavedWindow` (`quick_start_pending`, `preferred_agent_asked`) default to
   `false` and are skipped when `false`, preserving existing layouts and the
   0.1.1 golden layout byte-for-byte.
7. **Observable in `state`.** The automation `state` JSON exposes
   `"quick_start"` and `"agent_picker"` (each `null` when closed).

## State

- **In `Workspace`** (app-wide, in memory, persisted to `layout.json`'s
  `window`):
  - `quick_start_pending: bool` — `true` only on a fresh install (`saved`
    is `None`) or when loaded as `true` from `layout.json`. Cleared to
    `false` once dismissed or finished (`layout_changed = true`).
  - `preferred_agent_asked: bool` — `false` until the user picks a
    preferred agent (in Quick Start, the preferred-agent picker, or
    Settings / `agent.favourite`) or chooses "Use the most used". Persisted in
    `layout.json` (`window.preferred_agent_asked`).
- **In `WindowState`** (per window, in memory, never persisted):
  - `quick_start: Option<QuickStart>` — `{ step: Step, selected_agent: Option<String> }`.
    Initialized to `Some(QuickStart::new())` in the first window when
    `quick_start_pending` is `true`, and opened in the current window by
    `Command::QuickStart`.
  - `agent_picker: Option<AgentPicker>` — `{ machine: MachineId, pin: PinId, pin_name: String, machine_name: String, selected: usize }`.
    Opened when clicking a pin's quick agent button while
    `needs_preferred_agent(&machine)` is true.
- **In `settings.toml`**:
  - Uses the existing `agent` key (`Option<String>`, catalog agent id). No
    new setting key is introduced.

## Messages

No daemon or relay protocol messages are added or changed.

Inside the app:
- New command `Command::QuickStart` (`"quick-start.open"`, title
  `"Quick start"`, group `Window`, no arguments, appears in Jump anywhere).
- New `Target` variants:
  - `Target::QuickStart(quick_start::Hit)` — floating card hits (`Card`,
    `Close`, `Skip`, `Back`, `Next`, `OpenConnect`, `ShowFolders`,
    `SelectAgent(String)`, `StartAgent`, `Done`).
  - `Target::AgentPicker(agent_picker::Hit)` — modal picker hits
    (`Outside`, `Card`, `Close`, `Pick(usize)`, `MostUsed`).

## Transitions

1. **Fresh launch (`saved: None`)**: `quick_start_pending = true`,
   `preferred_agent_asked = false`, first window starts with
   `quick_start = Some(QuickStart::new())`.
2. **Existing launch (`saved: Some(s)`)**:
   `quick_start_pending = s.window.quick_start_pending`,
   `preferred_agent_asked = s.window.preferred_agent_asked`; first window
   gets `quick_start = Some(QuickStart::new())` only if
   `quick_start_pending` is `true`.
3. **Stepping through Quick Start**:
   - `Next` / `Back` change `quick_start.step` within the 5 steps.
   - `OpenConnect` opens Add a machine (`connect.open`); Quick Start hides
     while `connect_here()` is true and reappears when Add a machine closes.
   - `ShowFolders` expands This machine and turns on its folders if hidden.
   - `SelectAgent(id)` updates `quick_start.selected_agent`.
   - `StartAgent`: validates the chosen installed agent, saves `agent = id`
     to `settings.toml` (disk write), sets `workspace.agent = Some(id)` and
     `preferred_agent_asked = true`, clears `quick_start_pending` and closes
     `quick_start` (disk write to `layout.json`), and starts the agent (in
     This machine's first pin folder if any, else a new session in home).
   - `Skip` / `Close` / `Done`: clears `quick_start_pending = false`, sets
     `win_mut().quick_start = None`, marks `layout_changed = true` (disk
     write to `layout.json`).
4. **Reopening via `quick-start.open` (`⌘K` → "Quick start")**:
   - Ensures sidebar is visible (`sidebar_visible = true`), unfolds This
     machine, sets `win_mut().quick_start = Some(QuickStart::new())`. Does
     not alter `quick_start_pending`.
5. **Pin quick agent click (`Target::PinAgent { machine, pin }`)**:
   - If `needs_preferred_agent(&machine)` is true: opens
     `win_mut().agent_picker` for `(machine, pin)`.
   - Otherwise: runs `start_pin_agent(&machine, pin)` directly as before.
6. **Agent picker choice**:
   - `Pick(i)` or `Enter`: resolves the `i`-th installed agent on `machine`,
     saves `agent = id` to `settings.toml` (disk write), sets
     `workspace.agent = Some(id)` and `preferred_agent_asked = true`, closes
     `agent_picker`, and runs `start_pin_agent(&machine, pin)`.
   - `MostUsed`: sets `preferred_agent_asked = true`, closes `agent_picker`,
     and runs `start_pin_agent(&machine, pin)`.
   - `Outside` / `Close` / `Escape`: closes `agent_picker` without starting
     anything or marking `preferred_agent_asked`.

## How it fails

- **Process killed before `layout.json` saves**: on a fresh install, if the
  app is killed before finishing Quick Start, the next launch either has no
  `layout.json` or has `quick_start_pending: true`, so the guide shows again
  until dismissed.
- **`settings.toml` write fails**: `save_setting` reports the error in the
  footer (`couldn't save: …`), while the chosen agent still starts for the
  current session so the user isn't blocked.
- **Pin unpinned or machine disconnects while agent picker is open**:
  `start_pin_agent` returns its normal error message in the footer after
  closing the picker; no stale state remains.
- **No agents installed on This machine**: Step 5 explains that no catalog
  agents were found yet and offers **Done** (no broken Start button).
- **Window resized very narrow (rail mode)**: if the anchored control is not
  drawn (e.g., sidebar collapsed to rail), the floating card still renders
  cleanly beside the rail without panicking or clipping off-screen.
- **Older `layout.json` / newer `layout.json`**: unknown keys remain carried
  by `OtherKeys`; missing new bool fields default to `false` and serialize
  cleanly without changing existing files.
