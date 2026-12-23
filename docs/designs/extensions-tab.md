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
Keep the replacement confirmation. (Where a review is shown changed on
23 December: see the last section.) No private screenshots or search text in state.

A failed load keeps refresh available. Ignore stale replies. Restart
forgets the view. Existing signing, isolation and storage rules govern
all packages.

## Checks

Extend S-090 with Settings navigation and reopening a draft. Check
narrow panes, shortcuts and release review in a scratch app.

Review clarified that the narrow section button gets its keys first.
Load on transition only. While the window owns a running extension, even
hidden, keep it available through Jump anywhere.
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

## One place to install, one place to run

Owner request, 23 December 2026: "I dont get the private panel page". The
right of the window was a running extension, an install form and a review
in turn. It now only ever shows a running extension, under its name.

1. Review, permissions, installation, failure and removal are on the
   extension's page in Settings, as is the URL form. What there is to
   decide comes first. The team and fingerprints follow under
   **Details**. Every check and confirmation is unchanged.
2. Jump anywhere lists installed extensions by name instead of
   **Private panel**, and `extensions.open <repository>` replaces
   `panel.open`. With none installed, nothing is added.

**States.** The stages of a panel stay as they were. One rule divides
them: an extension is *running* if it is open or has stopped with a draft
to recover. The side panel draws only that. Anything else but closed is
drawn on the page.

**Transitions.** Installing keeps the page until the extension's first
view arrives, then closes Settings, so a failure is explained where it
was started, with the kept release to reopen. Leaving the page ends an
unfinished review and its grants. A worker already opening or removing
goes on: the extension then appears without taking the keys, and a
failure is said in the window. A removal reads the list again. A removal
from beside the panes that fails keeps the draft and says why.

**By name.** A running extension comes back. Otherwise the section loads,
then goes to the extension's page and its review, never at the same time,
because both hold the policy's lock. A blocked release stops at its page.
The names are read off the UI thread each time Jump anywhere opens. They
are authenticated and read without a lock, which is safe because a
manifest is only replaced whole.

**Checks.** S-090, `just registry-proof`, `just panel-proof` and
`just portable-lifecycle` walk the whole path, and the last screen of a
review is reached by keyboard at 640×400.
