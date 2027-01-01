# Gate M5x: Layouts

Status: **Locked** (2026-12-28)
Owner sign-off: the owner, 2026-12-28 (Q1, Q2, Q5, Q6, Q7, Q10, Q14 and Q17 in
their own words; the rest locked as recommended)

See [../stage-gates.md](../stage-gates.md) for how gates work.

## Goal

A person can change how Yori's whole window is arranged, by picking a layout,
editing one in Settings, or editing a file that applies as it is saved. The
sidebar can go on the right, the agents can have a column of their own, the
tabs can go at the foot, or everything but the terminals can go away. One
layout can suit busy work across many agents and another a single terminal,
and switching between them ends nothing. A layout that is wrong never leaves
a person without a way back.

**The rule for this gate** (owner, 2026-12-28): a person is limited by their
imagination, not by Yori. The layout and theme Yori ships are the owner's own
taste. They are a default and never a limit: a part someone doesn't use can
go, and no question here is answered with "people wouldn't want that". The
only limits are those that keep the app running and a layout from running
code.

This gate builds the arrangement. The panel API, in a gate of its own after
this one, builds what else can be put in it.

## In scope

- **T5x.1 Blocks, with no visible change.** One place works out every block's
  rectangle from a tree. Drawing, clicks, scrolling, drags and the automation
  socket's `state` all use it. The sidebar's machines and agents become
  blocks of their own, as do the tabs, the panes, chat, helper shells and the
  open extension.
- **T5x.2 Layout files** ([design](../designs/layout-files.md), draft). Split in
  four after its review (2026-12-28), each reviewed and merged alone:
  - **T5x.2a The saved state** ([design](../designs/layout-state.md), built 2026-12-28) moves to
    `window-state.json`, and an older version still finds its own. Proven by S-250.
  - **T5x.2b Blocks anywhere** ([design](../designs/layout-blocks.md)). The
    solver, the focus and the blocks take any tree, with Yori unchanged. Proven
    by T5x.1's recorded frames.
  - **T5x.2c Layouts** ([format](../designs/layout-format.md),
    [reading](../designs/layout-reading.md),
    [what has no place](../designs/layout-no-place.md)). The file, its checks,
    applying it as it is saved, switching, the card and the reset key: the first
    part a person can use. Proven by S-243 to S-246, and S-242's card.
  - **T5x.2d One terminal in several places**
    ([design](../designs/layout-views.md)). More than one `panes`, `terminal`,
    and the Focus and Agents layouts. Proven by S-242 and S-249.
- **T5x.3 The look.** Images, gradients, fonts, borders, shadows and
  see-through terminals and windows, for the whole window or one block
  ([design](../designs/layout-look.md), in six slices, a1 to e).
- **T5x.4 Inside the blocks.** Which pieces the pane bar, the sidebar and the
  tab strip show, and in what order.
- **T5x.5 Settings → Layouts.** Pick, duplicate, edit and reset a layout,
  writing the same file a person would. Agents can [list and check layouts](../designs/layout-editor.md#agent-requests)
  over the local automation socket.

## Explicitly out

- Scripts or mods of any kind (Q2).
- New extension abilities: live data, commands, several extensions open at
  once, a named extension in a block. The panel API's gate settles them.
- A gallery for sharing layouts.
- Changes to the daemon, the protocol or a shared session's structure.
- How a tab's panes are split: a layout says where the panes go as a whole,
  and how each is framed.
- Custom shaders: they are code. The panel API's gate takes them up.

## Questions

### Q1. Does this come ahead of the rest of M10?

D15 puts general views last.

- **Proposal:** Yes for layouts. The panel API follows in its own gate.
- **Alternatives:** A) Wait for M10 (the window's fixed order spreads to more
  code first).
- **Owner's answer:** Yes (2026-12-28). The panel API is worked on after this.
- **Proven by:** the roadmap's order.

### Q2. How do people add things a layout can't: scripts, or extensions?

- **Proposal:** Extensions only. A layout is data and never runs anything.
- **Alternatives:** A) Unsandboxed scripts (quick to write, but one would
  reach every machine its person can).
- **Owner's answer:** Extensions only, no mods (2026-12-28). A better-scoped
  panel API together with layouts is to give the same freedom, with security
  and strong links into the app.
- **Proven by:** a layout file has no field that names a program, a script or
  an address (a test of the format).

### Q3. What is it called, and where does it live?

"Layout" isn't in the vocabulary, but the docs use it loosely for a tab's
splits, and `layout.json` holds the window's saved state.

- **Proposal:** **Layout** means only this. Each is a folder in the config
  folder, `layouts/<name>/`, holding `layout.json` and the images and fonts
  it uses, so a layout is copied or shared whole. The docs say "splits" or
  "structure" for the other meaning, and the app's saved state moves from
  `layout.json` to `window-state.json`, so no name means two files.
- **Alternatives:** A) A new word such as "arrangement" (no clash, but not
  the word people look for).
- **Owner's answer:** As proposed (2026-12-28).
- **Proven by:** the vocabulary's entry.

### Q4. JSON or TOML?

Yori's other config files are TOML.

- **Proposal:** JSON, with a schema shipped beside it. A layout is a deep
  tree, which TOML writes badly, and a schema lets editors and agents check
  one as they write it.
- **Alternatives:** A) TOML (one format everywhere, and comments; nested
  blocks are hard to read).
- **Owner's answer:** As proposed (2026-12-28).
- **Proven by:** every shipped layout passes the schema and the app's own
  reader, and a file that breaks a rule fails both.

### Q5. What can a tree hold?

- **Proposal:** `row`, `column` and `stack` (one child shown at a time),
  blocks floating over any of them, and these blocks: `machines`, `files`,
  `agents`, `tabs`, `panes`, `terminal` (one terminal: a chosen one, or the
  agent picked in `agents`), `chat`, `shells`, `extension`, `account`
  (settings, Add machine) and `empty` (only its look). **None is required,
  and any may appear more than once.** Each node may have an id, a size, a
  least and a most, `hidden`, a gap, padding, and whether its edge can be
  dragged. The bounds only stop a file from hanging the app: 1,000 nodes, 32
  deep, 4 MiB. `extension` holds whichever extension is open, until the panel
  API lets it name one.
- **Alternatives:** A) A few fixed slots, such as left, right and foot
  (can't express most layouts). B) Require the panes, and each block at most
  once (rules out an agent viewer).
- **Owner's answer:** No tabs, no machines, no
  files or only agents must all be possible; the blocks as proposed
  (2026-12-28).
- **Proven by:** S-242 (an agent viewer with no tabs, machines or panes) and
  S-243 (a single view of splits and nothing else).

### Q6. How much of the look belongs to a layout?

- **Proposal:** All of it, for the window or any one block, the nearest node
  winning: the theme or any colour in it; gradients and background images;
  terminal, interface and heading fonts, with size, weight, line height and
  cell width, from the system or the layout's folder; borders, corners,
  shadows and pane frames; see-through terminals over a background; a
  see-through or blurred window where the system can; and hiding the system's
  title bar. Images may be animated: they stop while the window is hidden,
  and cost nothing in a layout without one. What a layout leaves out comes
  from settings.
- **Alternatives:** A) A theme, spacing and still images only. B) Arrangement
  only.
- **Owner's answer:** As much as possible, background images and fonts
  included (2026-12-28).
- **Themes and layouts** (owner, 2026-12-29), for T5x.3:
  1. Themes stay the only colour system, light and dark among them.
  2. A layout's colours are changes on top of the theme, by the names theme
     files use, never in a format of their own.
  3. A layout follows light and dark unless it names a theme. A colour or an
     image it changes can be given for each.
- **Proven by:** a layout using every field, compared with its approved shot,
  and switching back returns the exact first look.

### Q7. What can a layout never hide?

- **Proposal:** Nothing. Any block or piece can go, among them who is driving,
  the microphone and a pane's own error notes, and Yori doesn't draw it
  elsewhere instead. Keys and Jump anywhere still reach what is hidden. A
  dialog that waits for an answer (someone asking to join, an extension asking
  for a permission) isn't part of a layout: it opens over any of them, only
  when there is something to answer. Nor is the small card that says why
  something the person just did couldn't happen, or why their layout file is
  wrong (Q8, Q17).
- **Alternatives:** A) Draw who is driving, a live microphone and errors over
  the panes when hidden (the first draft's proposal).
- **Owner's answer:** Hide anything (2026-12-28): someone who doesn't use
  voice, tabs, machines or files shouldn't be made to see them.
- **Consequences:** product principle 3 ("Presence is always visible")
  becomes "visible unless a person's layout hides it", and M10i's "never
  dropped while live" holds only where the layout shows the microphone. Both
  are changed when this gate locks.
- **Proven by:** S-243: only the splits show while someone else drives, and a
  request to join still opens.

### Q8. What happens when a file is wrong?

- **Proposal:** The window keeps the last layout that worked and says what is
  wrong and where, on Q17's card with its **Copy for agent**. At launch, with
  none that worked, the default shows. The file is never changed. A block kind
  this release doesn't know takes no room, is named in a notice, and is kept
  when Settings writes the file, so layouts made for the panel API open in this
  release.
- **Alternatives:** A) Refuse the file for an unknown block (one new block
  costs the whole layout).
- **Owner's answer:** As proposed (2026-12-28).
- **Proven by:** S-244: break the file while open, relaunch, mend it.

### Q9. Which key resets, and what does it do?

- **Proposal:** Ctrl+Alt+Shift+Escape on every system, which `keys.toml`
  can't take. It shows the default layout in that window and changes no file.
- **Alternatives:** A) A command in Jump anywhere only (no use when the
  problem is that nothing can be seen).
- **Owner's answer:** As proposed (2026-12-28).
- **Proven by:** S-244.

### Q10. One layout for the app, or one for each window?

- **Proposal:** One for each window, kept on this device with its saved
  state. A new window takes the layout of the window it was opened from.
  Nothing is sent to a machine or another person.
- **Alternatives:** A) One for the app (no agents window beside a bare one).
- **Owner's answer:** One for each window (2026-12-28).
- **Proven by:** S-245: two windows, two layouts, after a relaunch.

### Q11. Where does dragging an edge, or hiding a block, go?

- **Proposal:** To the app's saved state, by layout and node id, for that
  window. The
  file stays as written. Editing the same field in the file later wins.
  "Save to layout" in Settings writes them into the file.
- **Alternatives:** A) Write each drag to the file (it changes under someone
  editing it, and two windows fight over it).
- **Owner's answer:** As proposed (2026-12-28).
- **Proven by:** S-245.

### Q12. What gives way in a narrow window?

- **Proposal:** The layout says: a node may give the window width below which
  it folds, hides or changes size. A layout that says nothing gets Yori's
  rule: blocks beside the panes shrink to their least, then fold, furthest
  first. Widening brings everything back.
- **Alternatives:** A) Yori's rule for every layout (our preference in the
  way).
- **Owner's answer:** As proposed (2026-12-28).
- **Proven by:** each shipped layout, narrowed step by step and widened again.

### Q13. What does switching do to running terminals?

- **Proposal:** Only what resizing the window does today: panes this person
  drives take their new size once, after the switch. Nothing ends,
  reattaches or loses its scrollback.
- **Alternatives:** none worth offering.
- **Owner's answer:** As proposed (2026-12-28).
- **Proven by:** S-246: switch while a program prints and someone watches.

### Q14. Which layouts ship?

- **Owner's answer** (updated 2026-12-31). **Yori** is the default.
  **Focus** shows the current tab's splits. **Agents** pairs the list with
  the picked agent. **Scene** puts translucent panes over hills.
  **Zen Cockpit** has agents on the right and a floating terminal.
  **Command Deck** has two pane groups and a switchable sidebar.
  **Glass** requests desktop blur behind a frameless window.
  Each is read-only. Use **Duplicate to edit** to make a personal copy.
- **Proven by:** the owner's demo.

### Q15. What can change inside a block?

- **Proposal:** The pane bar, the tab strip and the sidebar's sections each
  take a list of pieces to show, in order. A piece left out is hidden, and a
  bar with none is gone. Narrow panes drop pieces in the list's order, unless
  the layout gives another. Which quick
  actions show stays in `actions.toml`; a layout only places their track.
- **Alternatives:** A) Show or hide only, never reorder.
- **Owner's answer:** As proposed (2026-12-28).
- **Proven by:** S-247: a pane bar with three pieces, reordered.

### Q16. How far does the Settings editor go?

- **Owner's answer** (updated 2026-12-30). Browse in Settings and edit
  over the live window. Move and resize blocks, hide them, choose pieces
  and undo. Each change applies at once to the person's copy. Everything
  the editor can do, the file can too.
- **Proven by:** S-248: build the Agents layout from Yori's in Settings
  alone, and compare the files.
  The [editor scenario](../designs/layout-editor.md) checks the numbered
  schema, equality of the lowered trees and exact file restoration by Undo.

### Q17. What happens when the layout has no place for something?

A layout may have no `panes` or `chat`, and a click or key may still ask for
a file, settings, a chat or a new terminal.

- **Proposal:** It doesn't open, and nothing starts. A small card says so in
  plain words: what couldn't open, that this layout has no place for it, and
  which block would give it one ("This layout has nowhere to show files. Add
  a `panes` block to open them."). **Copy for agent** copies all an agent
  needs to fix it: what was asked for, the error and where it arose, Yori's
  version, the layout's name, path and text, and where the schema and guide
  are. It never holds what a terminal shows or a file says. The card closes
  with Escape, and changes neither the layout nor the focus.
- **Alternatives:** A) Open it over the layout until closed (the first
  proposal: forces our features over the person's layout). B) Switch to the
  default layout (takes the window away from the person).
- **Owner's answer:** An error that is easy to understand, with a proper
  trace and a copy-for-agent button; never our features over the layout
  (2026-12-28).
- **Proven by:** S-242 asks for a file and a new terminal: the card shows, no
  terminal starts, and the copied text names the missing block and the layout's
  path.

### Q18. One terminal in two blocks of a window: which sets its size?

- **Proposal:** The block with the focus, or the last to have it. The others
  show the same screen, cropped or with room to spare.
- **Alternatives:** A) The smallest (a small preview would shrink the
  terminal being worked in).
- **Owner's answer:** As proposed (2026-12-28).
- **Proven by:** S-249: one agent in `panes` and in `terminal`.

## Acceptance

- [ ] Each task's design in `docs/designs/` reviewed before it was built
- [x] T5x.1: shots before and after are identical, byte for byte, in both
      shipped themes, with the sidebar full and as the rail, at three window
      sizes, with chat, shells and an extension open in turn
- [ ] Time to build a frame measured before and after T5x.1, and no slower
      beyond the measurement's noise; an idle window still wakes for nothing
- [ ] Scenarios: S-242 to S-249 pass (`--json` report attached)
- [ ] Docs updated: `product.md` (vocabulary), `client.md`, `decisions.md`
      (D15), `roadmap.md`, M10i's changed answer, and a guide to writing a
      layout
- [ ] Owner demo: switch between the seven layouts with agents running, edit
      one in Settings, break its file, and reset

## Open during build

| # | Question | Options and recommendation | Built meanwhile | Raised by / date | Owner's answer |
|---|---|---|---|---|---|
| 1 | Where do the logo, the collapse button and the note about direct paths go when a layout takes the sidebar apart, or drops it? (T5x.2) | **Recommended:** the logo and the collapse button are pieces a layout places in any bar or leaves out (Q15), and the note is part of `account`. A) They always go with `machines` (a layout without machines then has no logo, and one can't be had without the other). | Nothing; T5x.1 doesn't need it | Design reviewer, 2026-12-28 | As recommended (2026-12-28). |
| 2 | A layout may have two `panes` blocks in one window. What does each show? (T5x.2) | **Recommended:** each shows a tab of its own, so two tabs can be side by side. A tab picked in the strip goes to the one you used last. At first both show the same tab. The strip highlights the tab of the one you used last, and marks the other's more lightly. A) Both always show the same tab (simpler to explain, but the second one adds nothing). | Everything but the second `panes`' own tab | T5x.2's design, 2026-12-28 | As recommended (2026-12-28). |
| 3 | A `stack` shows one of its blocks at a time. How does a person turn to another? (T5x.2) | **Recommended:** a small row of names over it, which the layout can put under it or leave out, and a command in Jump anywhere either way. Opening something that lives in a hidden one, such as chat, turns to it. A) Only the command (nothing on screen says there is more). B) Always the row (Yori forcing its own part on a layout). | The stack, turned by the command | T5x.2's design, 2026-12-28 | As recommended (2026-12-28). |
| 4 | A `terminal` block can show one chosen terminal. How does a person choose it? (T5x.2) | **Recommended:** the empty block has a "Choose a terminal" button that opens Jump anywhere with terminals only, and a command changes it later. The choice is kept with the window on this device, not in the layout's file, so a shared layout says nothing about your machines. A) The file names the terminal (can be written by hand, but means nothing on another device and gives away names when shared). | A block that shows the agent picked | T5x.2's design, 2026-12-28 | As recommended (2026-12-28). |
| 5 | A layout has both `panes` and a `terminal` that shows the picked agent. Where does an agent you pick open? (T5x.2) | **Recommended:** in the `terminal`, and the panes stay as they are, so you can look through agents without losing your place. To open one in the panes on purpose, its menu and Jump anywhere have "Open in the panes". A) In both (the panes change under your work at each pick). B) In the panes only (the `terminal` then does nothing in such a layout). | Layouts with one of the two | T5x.2's design, 2026-12-28 | As recommended (2026-12-28). |
| 6 | Should an agents list show every agent, or only its window's? (T5x.2b, c) | **Recommended:** a choice on the block. When a layout doesn't say, every agent where it has no `panes`, else only the window's, as now. A) Always only the window's (a window that is just an agents list would be nearly empty). B) Always every agent (changes the window everyone has today). | The choice on the block | Reviewer of T5x.2's design, 2026-12-28 | As recommended (2026-12-28). |
| 7 | An agent asks Yori to open a file, and the window has nowhere for it. What happens? (T5x.2c) | **Recommended:** it opens in another window that has room, if there is one; else a quiet notice says so. No error card, as you asked for nothing. A) The error card (it would interrupt you for something an agent did). B) Nothing at all (the agent believes it opened, and you never hear of it). | The quiet notice | Reviewer of T5x.2's design, 2026-12-28 | As recommended (2026-12-28). |
| 8 | Should Yori say once, when a layout you pick hides who is driving, or that the microphone is on? (T5x.2c) | **Recommended:** yes, one line, the first time such a layout is picked. It changes nothing about what a layout may hide. Yori can't know who wrote a layout, so it goes by what the layout hides. A) Never (you may not notice that a layout you were given hides them). B) Every time (tiresome once you know). | Everything but the line | Reviewer of T5x.2's design, 2026-12-28 | As recommended (2026-12-28). |
| 9 | Should Yori say once when a layout's text is hard to read against its background? (T5x.3) | **Recommended:** yes, one quiet line the first time such a layout is picked. Nothing is changed or forbidden. A) Never (someone who picks another person's layout may think Yori is broken). B) Change the text's colour until it can be read (Yori's taste over the layout's). | Nothing yet | T5x.3's design, 2026-12-29 | |
| 10 | What does Scene look like? (T5x.3) | **Recommended:** a calm landscape of hills and sky drawn for Yori, by day in a light theme and by night in a dark one, with see-through terminals and IBM Plex Mono. Drawn as shapes, it is sharp on any screen. You approve the shot before it ships. A) A photograph (striking, but softer on a large screen, and its licence must allow it). B) Gradients only (light, but shows off less). | Nothing yet | T5x.3's design, 2026-12-29 | |
| 11 | May a layout change how questions that give access look: someone asking to join or drive, an extension asking for a permission? (T5x.3) | **Recommended:** no, for those and the small mistake card; yes for menus, Jump anywhere, Settings and everything else. A stranger's layout could otherwise hide what you are agreeing to. A) Yes, everything (complete freedom, and that risk). | As recommended, in one function, waiting for your answer | T5x.3's design, 2026-12-29 | |
| 12 | A layout hides the title bar. How do you close, minimise and maximise the window on Windows and Linux? (T5x.3, T5x.4) | **Recommended:** the three buttons are a piece the layout can place, like the logo, or leave out. Keys and Jump anywhere have all three either way. A) Always draw them in a corner (Yori forcing its own part on a layout). B) Only keys and Jump anywhere (nothing on screen, even for a layout that wants them). | Nothing yet | T5x.3's design, 2026-12-29 | |
| 13 | When a pick or edit in Layouts removes the panes showing Settings, where can the person finish or undo it? (T5x.5) | **Recommended** Keep only the already open editor available until Done, with the new layout live behind it. Opening Settings afresh still follows Q17. A) Let Settings disappear and require a reset before continuing to edit the file. | File editing, controls and tests independent of this transition | T5x.5 design, 2026-12-30 | Recommended, 2026-12-30. Done or Escape closes Settings. |

## Changes to locked answers

| Q | Was | Now | Date | Why |
|---|---|---|---|---|
| Open 2 | Both groups initially show the same tab | Only the first inherits the selected tab. Other groups start empty and stay empty on close until explicitly filled. | 2026-12-29 | Owner testing showed a new tab appeared twice. |
| Open 4 | Choose a terminal opens Jump anywhere | Empty blocks offer an inline menu. Chosen also offers Jump anywhere. | 2026-12-29 | The owner wants to pick directly in the block. |
| Q16 | Edit in a small picture | Select in the miniature and edit over the live window. | 2026-12-30 | See the result at full size while editing. |
| Q14 | Yori, Focus, Agents and Scene | Also ship Zen Cockpit, Command Deck and Glass. | 2026-12-31 | The owner requested examples of floating terminals, two pane groups and desktop blur. |
