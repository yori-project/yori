# Gate M8f: Forwards (the app)

Status: **Locked** (2026-12-11)
Owner sign-off: Matthew Hammond, 2026-12-11 (locked)

See [../stage-gates.md](../stage-gates.md) for how gates work.

## Goal

An agent on one of the person's machines starts a server; the pane it
runs in shows the port, and one click opens it in the person's browser on
this device, whatever path reaches the machine. What a forward is, who may
open one and how it is kept from slowing typing are the daemon's gate for
this milestone, restated here where the app depends on them: an Owner of
the machine only; the machine's loopback only; a plain forward, daemon
to daemon, on a connection of its own that yields to every terminal's
traffic; held by this device's daemon, which listens on this device's
loopback at the machine's port number when free, so a forward outlives
the app and every client of the home sees the same ones.

## In scope

- Roadmap task: **T8f.4**, forwards in the app: the port chip, the
  machine card's forwards, links to the machine's loopback.

## Explicitly out

- Everything the daemon's and relay's gates own (above).
- A browser inside the app: a forward opens in the person's default
  browser.

## Questions

### Q1. Where does a terminal's port show?

- **Proposal:** in the pane bar, after the branch: a chip for each port
  the pane's terminal listens on, as its daemon tells it (`3000 ↗`; past
  two, `3000 ↗ +2`, the rest in its menu). Clicking it opens a forward
  (Q4) and the browser at `http://localhost:<local port>`; once a forward
  is open the chip shows the local port when it differs (`3000 → 3001 ↗`).
  On a pane of this machine itself the chip opens the browser at the port
  directly, with no forward. Shown only to an Owner of the machine (the
  daemon tells nobody else). It drops whole in a narrow pane, before the
  branch.
- **Alternatives:** A) only in the machine card (two clicks away from the
  agent that started it). B) a notification when a port opens (noise for
  every test server an agent starts).
- **Owner's answer:** as proposed (2026-12-11).
- **Proven by:** S-161: a server started in a pane shows its chip within a
  second; one click opens the page.

### Q2. Where are the open forwards listed, and how are they ended?

- **Proposal:** on the machine's card, a **Forwards** section: each open
  forward as `3000 → localhost:3000`, whether its port is listening, an
  Open button and a Stop button; and "Forward a port…" to open one by
  number. Jump anywhere has `forward.open` and `forward.stop`.
- **Alternatives:** A) a tab of its own (a list of three items rarely
  needs one).
- **Owner's answer:** as proposed (2026-12-11).
- **Proven by:** S-162: open by number; stop ends its connections.

### Q3. What does a link to the machine's loopback open?

- **Proposal:** a link (OSC 8) in a pane of another machine whose host is
  that machine's loopback (`localhost`, `127.0.0.1`, `[::1]`) opens
  through a forward of its port, opened if there is none, the link's path
  and query kept. Today such a link opens on this device's own loopback,
  where the server isn't. Copy link copies it as written. For a person
  who isn't an Owner of the machine, it opens as today.
- **Alternatives:** A) as today (the link leads to nothing, or to a
  different server that happens to use the port here).
- **Owner's answer:** as proposed (2026-12-11).
- **Proven by:** S-163: ⌘-click on such a link opens the machine's page.

### Q4. What does opening a forward do while the machine's daemon is older?

- **Proposal:** nothing is offered: no chip, no Forwards section, and a
  loopback link opens as today, for a machine whose daemon lists no
  `forward` capability; its card says "Update build to forward ports" with
  the update pill's action.
- **Alternatives:** A) offer it and fail (a button that never works).
- **Owner's answer:** no check (2026-12-11): the owner runs every daemon
  and updates them together. The app offers forwards on every machine
  without asking for the capability; an older daemon refuses in its own
  words, which the app says.
- **Proven by:** nothing: no check is built.

### Q5. Are forwards kept across the app's restart?

- **Proposal:** yes, as the daemon's gate proposes: each forward is this
  device's own, kept in `layout.json` with its machine and ports, and
  opened again when the app starts (the same local port when free), so a
  bookmarked page still works after Reopen Yori.
- **Alternatives:** A) ended with the app.
- **Owner's answer:** settled by the daemon's gate (a plain forward,
  daemon to daemon, 2026-12-11): a forward is this device's daemon's, so
  it outlives the app; the app shows the daemon's forwards, is told when
  they change, and keeps none of its own.
- **Proven by:** S-164: a forward opened in the app still serves its page
  after Reopen Yori.

## Acceptance

The stage is done when all of these hold:

- [x] Designs: no separate design documents; the gate is the design
      (the owner, 2026-12-11: "we discussed the design well"). A builder
      writes any choice the gate leaves open into Open during build
- [x] Scenarios S-161 to S-164 pass
- [x] Docs updated: the glossary (forward, port), client.md (the chip,
      the card, links), app-requirements.md where its rules change
- [ ] Owner demo: from a laptop off the tailnet, an agent on a server
      starts a dev server; the chip opens it in the browser through the
      relay, while typing in another pane stays as quick as before

## Open during build

Questions found while building. Each one blocks the work that depends on it.
The recommendation is the right option, never the built one
([../stage-gates.md](../stage-gates.md), "What a good recommendation
looks like"); what was built while waiting goes in its own column.

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|
| 1 | Q1 puts the chips "after the branch"; the diff sits right after the branch. Do the chips go between the branch and the diff, or after the diff? | A) after the diff, the branch and its diff kept together as one piece of git. B) between the branch and the diff. **Recommend A**: the diff belongs to the branch (both git, both open git views); a port is another kind of thing, and splitting the pair makes both harder to read. | A | T8f.4 builder, 2026-12-11 |  A, as recommended (2026-12-12). |
| 2 | A bar drops its pieces whole until its title fits whole, then shortens the title (the part 2 rule). A program whose title is long, such as a shell that sets none and shows its whole command line, so drops every chip at any width, with the branch and the buttons. Should the title shorten before the chips drop? | A) as now: pieces drop first, the title shortens last. B) a title wider than the room it would leave shortens first, to a least share of the bar (say a third), and only then do pieces drop in their order. **Recommend B**: a long title says nothing the first words don't, while the chips, the branch and the split are what a person reaches for; one rule for every piece, not a special case for chips. It changes the part 2 bar rule, so it is the owner's call. | A (the rule as it is); S-161 to S-164 title their shells, as a shell set up for work is → updated to B after the answer; S-161 to S-164 run plain shells | T8f.4 builder, 2026-12-11 |  B, as recommended (2026-12-12): the title shortens first, to a least share of the bar, then pieces drop. |
| 3 | `forward.open <machine> <port>` (Jump anywhere, scripts): does it also open the page in the browser? | A) it opens the forward only; the chip, a card's Open or a link opens the page. B) it opens the page too. **Recommend A**: a command that a script or a test runs should not start a browser; a person who wants the page clicks the chip or Open, one click away. | A | T8f.4 builder, 2026-12-11 |  A, as recommended (2026-12-12). |

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
