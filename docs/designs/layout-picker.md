# Design T5x.5 — Picking a layout

Gate [M5x](../gates/M5x.md) · Status **Built** (2026-12-30)

## Promises

1. The pickers show Yori, Focus, Agents, Scene, Zen Cockpit, Command Deck,
   Glass and the detected folder names. The same language pack supplies
   the shipped names in each.
2. The pick changes only this window, through [Switching](layout-files.md#switching).
   It never writes a setting or changes how a running terminal is attached.
3. Jump anywhere offers one **Switch layout** command. Every matching
   layout is reachable in its list, by keyboard or pointer.

## State and messages

The window holds its open drop-down's offered names or Jump anywhere's
mode, query, selection and first visible result in memory. The mode is
one of ordinary search, choosing a terminal, naming a copy or choosing a
layout. Closing the list drops this state. The existing window save owns
the pick. No new files, network messages or daemon state are involved.

## Transitions

- Settings → Appearance → Layout opens on the layout showing in the window.
- `layout.switch [name]` with a name keeps the direct path. Without one,
  including a click or Enter on the command, it opens a fresh search in
  Jump anywhere with the current layout marked. Extra arguments give usage.
- Typing filters from the top. A wheel or trackpad scrolls the list of
  nine visible rows. Scrolling a selection out of view clears it so Enter
  cannot run an unseen command. Arrow keys resume in the visible rows.
  Holding Enter as the list opens cannot choose the first layout.
  A reload refreshes the same mode and clamps the first row. A click or
  Enter picks by name and closes the list. Escape cancels.

## How it fails

A changed list invalidates a drop-down pick. A layout that disappears
while selected in Jump anywhere leaves no replacement selected. A refused
switch gives the existing reason. File errors, restart and concurrent
windows follow the existing [layout file rules](layout-files.md).

## Verification

S-246 switches from Jump anywhere while a terminal is shared. The
`layout_pickers` smoke check uses both pickers and verifies the settings
file stays unchanged. Model tests cover scrolling past the ordinary
search limit, reloading and keeping the other window unchanged.

## Review

An independent agent reviewed the design on 2026-12-30 and identified
two risks with Enter. The transitions above cover both.
