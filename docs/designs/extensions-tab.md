# Design T10f.15 · Extensions in Settings

Gate [M10f](../gates/M10f-extensions.md) · Built 22 December 2026

## Promises

1. In a supported build Extensions is a section beside Machines.
   Use the existing Settings tab, wide list, narrow menu, heading and
   scrolling. Remove the footer grid and full-window overlay.
2. Jump anywhere and the existing command open that section. Other
   builds omit the section and command.
3. Browsing preserves a private draft. Only the visible section receives
   input. Changing sections, tabs or windows cancels pending input.

## State and messages

Settings owns the section as for Machines. Each window keeps its
existing browser and private panel in memory. State reports section
`extensions`. No new tab kind, files, daemon messages or grants.

## Transitions and failures

Derive visibility from the Settings pane selected in each window at
each event boundary, including batched input. Load the verified list
on entry. Leaving invalidates any catalogue request, restores the
previous panel visibility and releases focus. Keep the private draft
in its original window even if moving or closing Settings leaves it
without tabs. Explicit window close is unchanged.

Menus and dialogs precede catalogue keys. Allow app shortcuts, keep
paste in search and send remaining keys to the section. Use the tab's
normal close. Escape backs out of details, then closes Settings.
Review or opening Private panel returns to the usual side panel by
closing Settings. Keep the replacement confirmation and allow returning
to Extensions. No private screenshots or search text in state.

A failed load keeps refresh available. Ignore stale replies. Restart
forgets the view. Existing signing, isolation and storage rules govern
all packages.

## Checks

Extend S-090 with Settings navigation and reopening a draft. Check
narrow panes, shortcuts and release review in a scratch app.

Review clarified that the narrow section button gets its keys first.
Load on transition only. Register review before closing Settings.
While the window owns a panel, including hidden work or a pending
review, keep it available through Jump anywhere → Private panel.
Explicit close still works. On restart the existing restore path drops
windows with no restored tabs.

## The extension's page

Owner request, 23 December 2026. The catalogue sits directly below the
search field; a current catalogue isn't announced, and any other status
still is, because it says why something is missing or paused.

An open extension names itself, so the section's heading and words give
way to its page. A small ← precedes the name, and its source and review
follow it as pins. Then come its origin and actions, one row of
screenshots, and everything there is to read at full height, scrolled by
Settings. Up and Down scroll this page; Tab still moves between controls.

A screenshot opens over the whole window and takes the page's keys and
the wheel until it is put away, which returns to the same place on the
page. It is never drawn past its own pixels. Pictures larger than their
share of the glyph atlas are rasterised smaller and scaled up, so a dense
display shows them instead of nothing.

Publisher text stays inert plain text. Only the page's own headings have
a line across the page above them, so a README can't imitate one.
