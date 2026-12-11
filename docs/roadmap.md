# Roadmap: the app

What is still to be built in the app, milestone by milestone. The
milestones already done stay in the project's history.
A task that changes more than one repository is in the roadmap of each:
the relay and the daemon keep their own.

## M8: Anywhere, and the cloud tier (optional for users)

Reshaped by the owner on 2026-11-17. The base app keeps working with no
account and no cloud, through the person's own network. The hosted parts
are an optional tier, built into the app (no separate download), and none
of them is trusted with content: **the cloud stores and delivers; it never
vouches for a key.** Whatever grants trust is signed by a device the
person already trusts, or confirmed by a code on both screens.

### M8c: The cloud tier (gate to come)

Accounts (sign-in, the plan), a relay without limits for an account, a
person's devices listed and signed by their own devices (never by the
service), invite links, and which of your machines are online. Replaces
the earlier plan's device certificates signed by the service, which would
let a compromised service vouch for a key.

### M8d: Chat beyond sessions (gate to come)

M8b's private and group chats outside any session, delivered through the
hosted service while machines are off. Public chats are dropped for now
(owner, 2026-11-17).

### M8e: Cloud machines (gate to come)

A machine people rent from us: a persistent cloud machine running Yori,
set up and paired for them, at a small premium. Its gate settles what we,
running the host, could see; staying up versus sleeping when idle; and
limits against abuse.

### M8f: Forwards ([gate](gates/M8f.md), preparing)

A machine's port opened in the person's own browser, from anywhere,
through the path that reaches the machine, without slowing any terminal.
The daemon's part and the relay's are in their own roadmaps.

- **T8f.4:** forwards in the app: the port chip in the pane bar, the
  machine card's forwards, links to another machine's loopback opened
  through a forward, forwards kept across the app's restart.

## M9: Release

- **Install from a release**: pulled forward as M9a, releases by version,
  built (the owner, 2026-11-10, after `yori connect` sent a server a
  stale static build whose protocol the app couldn't speak).
- Signed auto-update, packaging for macOS, Linux, Windows.
- The Windows input matrix (Linux's and macOS's come in M5).
- Performance budgets enforced in the coordinator's soak (there is no CI
  since 2026-11-13, when the owner removed it).

## M10: Extensibility (last, D15)

Looked at only after everything else. People add their own:

- **Agents:** catalog entries for agents Yori doesn't ship (detection,
  start command, status support, icon).
- **Views and viewports:** panels, panes beside terminals, overlays.

Mechanism, permissions and shared-session behaviour are settled at this
milestone's gate. *Done when:* S-090…S-094 pass.
