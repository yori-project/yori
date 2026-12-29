# Design T5x.3: The look

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-29)

A layout says how the window looks, as well as where things are: images,
gradients, colours, fonts, borders, corners, shadows, see-through terminals and
windows, for the whole window or for any one block (Q6). This is the overview.
The rest is by topic:

| Design | What it settles |
|---|---|
| this | What wins, what is said, what the default costs, what fails |
| [layout-look-fields.md](layout-look-fields.md) | Every field, what is inherited, what a name means |
| [layout-look-examples.md](layout-look-examples.md) | Three full examples: a small one, a rich one, and Scene |
| [layout-look-files.md](layout-look-files.md) | Images and fonts: from where, which kinds, their bounds, animation |
| [layout-look-drawing.md](layout-look-drawing.md) | What the GPU draws, in what order, at what cost; the size of a cell |
| [layout-look-window.md](layout-look-window.md) | See-through, blurred and bar-less windows on each system |
| [layout-look-build.md](layout-look-build.md) | The slices, their files, tests and checks by hand |

Paths are in `crates/app/src` unless they say otherwise. **[P1]**, **[P2]** and
so on mark what a person would notice and the gate doesn't settle; the list is
below.

## Promises

1. **Nothing here is forced.** Any look the fields can say is drawn, on any
   block, however unwise. Yori may say a thing once; it refuses only what it
   can't read or hold.
2. **Yori's own look doesn't change**, pixel for pixel, in every theme, and
   doesn't get slower.
3. **A look runs nothing and fetches nothing.** It opens files in the layout's
   own folder, as images and fonts only.
4. **A stranger's file can't hurt.** Every image and font is bounded in size,
   memory and time, and a bad one costs only itself.
5. **Themes stay the only colour system.** A layout changes a theme's values by
   the theme file's own names, read by the same code.
6. **Switching back gives the exact first look**, and frees what the layout
   held.
7. **An answer that gives someone access is never dressed by a layout.** It is
   drawn in the person's own theme.

## What wins

For any one value, the first of these that says it:

| | Colours, and a theme's numbers | Fonts | Backgrounds, borders, corners, shadows |
|---|---|---|---|
| 1 | `colors` or `sizes` on the nearest node that has it, up to the nearest `theme` | The field on the nearest node that has it | The node's own field |
| 2 | The nearest node's `theme` | | |
| 3 | The person's theme, from settings | The person's font, size and weight, from settings | What Yori draws there today, from the theme in force |
| 4 | Yori Dark, for what a theme file leaves out (as today) | The font Yori ships (as today) | |

The sidebar and the tab strip have colours of their own in a theme; a layout's
`ui.*` goes over those too (layout-look-fields.md, "`colors` and `sizes`").

- **[P1] A nearer `theme` starts clean.** `colors` and `sizes` changed further out don't
  reach into a node that names a theme of its own: they were chosen for another
  theme.
- **[P2] The person's size setting still counts.** A size in a layout is what it
  looks like at Yori's own setting (13), and grows and shrinks with the setting:
  a layout's 13 is drawn at 18 by someone who set 18, and its 15 at 20.8. A
  layout can choose any size, and someone who needs larger text keeps it.
- Everything else in settings (the cursor's blink, sounds, keys) isn't a look
  and isn't touched.

**Light and dark** come from the person's theme, or from the nearest `theme`,
before any change of colour, so a layout's own colours can't turn a node from
dark to light and choose a second set. Any colour, layer or list of layers can
be given for each.

**What programs are told.** A program that asks for its colours, or whether the
screen is dark, is answered from the colours its own pane is drawn with, after
the layout's changes. Each window keeps its own colour and cell-pixel answers
at its own scale. A pane inherits them on creation and on moving. A layout
choosing `system` follows OS appearance even with a fixed personal theme. One shown in two
places answers for the place that sets its size (layout-views.md).
Only views with visible cells can supply that size. A decorative float with
an opaque fill or a full-opacity picture counts as cover. A transparent
empty block does not. When no view qualifies, the last used window supplies
the defaults until one does. Each copy compares the program's background
with the default supplied to that shared screen before drawing its own
background.

## State

| What | Where | Bound | Forgotten |
|---|---|---|---|
| The look as written | The tree the config thread made | The layout's 4 MiB and 1,000 nodes | With the layout |
| Each node's theme and fonts, worked out | The window, by node | One for each node that changes something | When the layout or the theme changes |
| The bytes of its files | The asset thread, while decoding | 64 MiB for a picture | Once decoded; fonts keep theirs |
| Images on the GPU | The app, shared by its windows | 256 MiB for the layouts in use | When no window uses the layout |
| Fonts | `Fonts` | 16 files and 64 MiB a layout | The same; their glyphs leave the atlas |
| Which layouts have had their line about reading | `window-state.json`, by name | One name each | Never |

Nothing new is kept on disk but that one name, and nothing is sent.

## Applying

The look goes the way the tree does (layout-files.md): the config thread reads
the file 40 ms after it settles, and the window takes it in one turn.

1. The text is read and checked; the files it names are listed.
2. The window takes the tree, theme and measurements together. A picture
   still loading keeps its previous pixels for the same file, folder and
   blur only. Pictures arriving or failing never change the measurements.
3. The asset thread reads and decodes the files, fonts first, one at a time.
   Only the pictures of the light or dark in force are read.
4. **[P3] Fonts land together**, not one by one, so the terminals are resized
   once. While one isn't read yet, the window keeps what it shows, and then
   changes in one go: some tens of milliseconds for a usual font. At launch
   there is nothing to keep, so after 300 ms the text shows in the setting's
   font, and no terminal is told a size until the layout's fonts are in or
   refused. The preview leaves screens, attachments and in-band reports at
   their committed sizes. A read still pending after two seconds is refused
   for that revision. Its late answer cannot cause a second resize.
   Pointer actions wait for the new frame to be presented. Before sending
   a queued size the app checks the measuring view, its revision, the
   attachment and who still drives.
5. A file with the same size, time and file id isn't read again. Saving
   `layout.json`, or anything else in the config folder, reads no image.

The folders of the files named are watched with the layout's own, without
following a link to one, so painting over an image shows at the save, with the
old one on screen until then.

**A wrong value** keeps the last look that worked and shows the card, as a wrong
tree does. **A file that is missing or can't be used** is a notice: the rest of
the look applies. The line is the same as between an unknown field and a broken
one (Q8), and so is the one for words and kinds a later Yori may know
(layout-look-fields.md, "Reading it").

## What is said

In the terms of the card and the notices there are (layout-reading.md):

| What | Where | Words |
|---|---|---|
| A colour no theme has | Notice | `No theme has a colour called "ui.acent".` |
| Not a colour | The card | `"#12345" isn't a colour: write "#RRGGBB", "#RRGGBBAA" or a theme's name for one, such as "ui.accent".` |
| Colours that name each other | The card | `"ui.accent" and "look.cursor" each take the other's colour.` |
| Another kind of layer, or a word a later Yori may know | Notice | `This version of Yori has no gradient called "conic".` |
| More painted than a frame can hold | Notice | `This layout paints more than Yori draws at once, so some of its backgrounds aren't shown.` |
| Out of range | The card | `"opacity" is from 0 to 1, not 60.` |
| Two kinds in one layer | The card | `A layer is a colour, an image or a gradient: this one has "image" and "gradient".` |
| A path that leaves the folder | The card | `"../cat.png" isn't in the layout's folder. Put the image beside layout.json.` |
| No such file | Notice | `images/hills.png isn't in the layout's folder, so it isn't shown.` |
| Not a picture Yori reads | Notice | `images/hills.tiff isn't an image Yori shows: PNG, JPEG, WebP, GIF, BMP, ICO or SVG.` |
| Too large | Notice | `images/hills.png is 20,000 px wide; the most is 16,384.` |
| A web font | Notice | `fonts/hand.woff2 is packed for web pages. Yori reads .ttf, .otf and .ttc.` |
| No such font on this system | Notice | `This device has no font called "Example Mono", so the terminals use yours.` |
| No such theme | Notice | `There is no theme called "dusk", so your own is used.` |
| Can't be see-through or blurred | Notice | `Windows can't be blurred here, so this one is see-through.` |

Each layout shows at most five notices across reading and painting, then a
count of the rest. Windows sharing a failure report it once. Nested mistakes
name the field and array index. Names from the file follow the fence rules
of layout-no-place.md, so each word above that a stranger wrote is at most 40
characters, unseen ones spelled out. Messages are made by code, so the language
packs translate them (D36).

## Text that is hard to read

**[P4] Said once, never prevented.** When a person picks a layout whose
terminals or lists would be hard to read, one quiet line says so, that once, by
the rule the gate has for a layout that hides who drives (question 8):

> The terminals' text may be hard to read over this layout's background.

*How it is worked out.* For the terminals, the lists and the interface's plain
text, the text's colour is compared with what is behind it: the colours over
each other, with an image as a grid of 32 by 32 averages made when it was
decoded. It waits for the images, and is said where more than a quarter of the
area has a contrast under 3 to 1. Each newly visible region is checked,
including a terminal that replaces Settings. The warning is saved as soon
as it appears. Reopening or reloading a layout does not count as picking
it. A program's own colours aren't looked at.

*What it can't know.* What is behind a see-through window. Nothing is said for
one, and the guide explains `opacity`.

*Other choices.* Nothing at all: someone who takes a stranger's layout may think
Yori is broken. Changing the text's colour by itself: it would be Yori's taste
over the layout's. This is question 9.

## What a layout doesn't dress

**[P5]** What gives someone or something access is drawn in the person's own
theme and font, whatever the layout says. Over a custom look the person's
card and inline questions have an opaque personal backing. All of it, as the code has it today:

| What | Where it is drawn |
|---|---|
| Jump anywhere offers to hand over control | `ui/jump.rs` |
| Someone asks to drive a terminal | `ui/scene/driver_card.rs` |
| A person's card, including the role choice | `ui/person_card.rs` |
| Share: letting someone in, roles, codes and keys | `ui/share.rs` |
| Add a machine, with what its remote step asks | `ui/connect.rs` |
| A machine's SSH address | `ui/sshcard.rs` |
| The warning that a machine's relay stays on | `ui/machines/relay_warning.rs` |
| An agent wants to use a web page's pane | `ui/browser_agent_ui.rs` |
| An extension's review before it is installed, and its access page | `ui/panel/surface/extensions/review.rs`, `permissions.rs` |
| The question before a remote-control program is installed | `ui/scene/pane_overlays.rs` |
| The small card for a mistake (layout-no-place.md) | `ui/layout_card.rs` |

Each is drawn through one function, `person_look()`, so that the list and the
answer can change in one place. The banner and the review lie inside a pane:
they get a solid ground of the person's `ui.pane`, whatever is behind the pane.
Their pixels and hit targets go above every layout float, together with
the extension access page. A later question cancels actions it covers.

They already open over any layout (Q7). A layout could otherwise paint "Allow"
as "Deny", or hide the words over it by making both one colour, and a layout may
be a stranger's. **Menus, Jump anywhere, Settings and the other dialogs take the
look of the root**, the windows' own controls among them. This is question 11,
open: it is built as recommended here until the owner says otherwise.

The reset key needs no pixel, so it works under any look.

## What the default costs

Yori's file has no `look`, so:

- there is one theme and one set of fonts, the ones of today, behind the same
  references: no node is asked twice;
- the second pipeline, its textures and the asset thread aren't made until the
  first layout that needs them, and are dropped with the last;
- the scene has the same items in the same order, so the frame is the same
  bytes;
- the window is opaque, made as it is today.

It is proven, not said: the frames recorded for T5x.1 must be the same bytes
after each slice, and the time to build a frame, `idle` and the memory at rest
are measured before the first and after the last.

## How it fails

| When | What happens | Holds |
|---|---|---|
| Killed while decoding | Nothing was written. The next start reads again | 4 |
| An image takes too long, or its decoder panics | It is dropped at 10 s, or caught, with a notice (layout-look-files.md) | 4 |
| A file changes while it is read | The bytes read are used, and the watch brings the new ones | 4 |
| A file is replaced by a link | It isn't followed; a notice | 3, 4 |
| The GPU has no room for a picture, or refuses it | It is made inside wgpu's scopes for "out of memory" and "validation", since an error outside one ends the app. The layer is left out with a notice | 4 |
| A layout paints the window thousands of times over | A budget for each frame (layout-look-drawing.md) | 4 |
| The images together pass 256 MiB | Each distinct picture gets an equal allowance, with room for a complete swap (layout-look-files.md) | 4 |
| Two windows with two layouts | Each has its own look; what they share by path and bytes is held once | 6 |
| A layout from a later Yori | Fields it doesn't know are named and left out; an older Yori does the same with `look` | |
| A shared terminal, watched by others | They see the cells. A look is never sent | |
| The system stops blurring or drawing see-through | The desktop's to draw; the text stays as it is | |

Not covered: **a GPU that is lost while Yori runs.** Nothing makes the device
again today, with or without a look; it is a task of its own. Nor a picture that
shows something a person doesn't want to see, and a layout made to look like
another program. Neither of those two can be told by a program, and the reset
key undoes both.

## What a person would notice

| | Decided | In |
|---|---|---|
| P1 | A node that names a theme starts from it clean | this |
| P2 | Layout sizes grow with the person's own size setting | this |
| P3 | A layout with fonts of its own shows once they are read, all at once | this |
| P4 | One line, once, where text would be hard to read | this, question 9 |
| P5 | Requests for access keep the person's own theme | this, question 11 |
| P6 | The file's words are `color` and `center`; a theme's names stay as they are | fields |
| P7 | A background with see-through parts shows what is behind that block, down to the window | fields |
| P8 | A program's own background colour covers the picture, unless told otherwise | fields |
| P9 | Rounded corners don't cut what is inside a block | fields |
| P10 | An animation plays at 30 frames a second at most, four at once | files |
| P11 | An animation stops while its window is hidden, and follows the system's "reduce motion" | files |
| P12 | Folder fonts look slightly softer at small sizes | files |
| P13 | A font that changes the cell resizes shared terminals too | drawing |
| P14 | On two systems the window blinks once when see-through is turned on | window |
| P15 | Where a window can't be blurred, it is see-through unless the layout says solid | window |
| P16 | With the title bar hidden, empty places move the window | window |

## Questions for the owner

Also in the gate's **Open during build**, rows 9 to 12.

1. **Should Yori say once when a layout's text is hard to read?** (row 9)
   *Recommended:* yes, one quiet line the first time such a layout is picked.
   Nothing is changed or forbidden. Without it, someone who picks a layout made
   by another person may think Yori is broken.
2. **What does Scene look like?** (row 10) *Recommended:* a calm landscape of
   hills and sky, drawn for Yori, by day in a light theme and by night in a dark
   one, with see-through terminals over it and IBM Plex Mono, the sister of a
   font Yori has. Being drawn as shapes it is sharp on any screen and is nobody
   else's picture. You approve the shot before it ships. A photograph is more
   striking on one screen, softer on a large one, and needs its owner's licence.
3. **May a layout change how questions that give access look?** (row 11)
   *Recommended:* no, for those and the mistake card only; yes for menus, Jump
   anywhere, Settings and everything else. It is the one limit in this design. A
   layout from a stranger could otherwise hide what you are agreeing to.
4. **How do you close a window whose title bar is hidden, on Windows and
   Linux?** (row 12) *Recommended:* the layout can place close, minimise and
   maximise buttons as pieces like the logo, or leave them out; the keys and
   Jump anywhere have all three either way. Always drawing them would force a
   part of Yori on the layout. On the Mac the three buttons go with the bar in
   the same way.

## Review

Independent review, 2026-12-29: **sound, but not ready to build**. Each of its
15 points was checked in the code first, and all held. What changed most: a name
gives the final colour; a look with words from a later Yori opens; a layout's
`ui.*` reaches the sidebar; a picture's size and blur have fixed units; a budget
for painting; the true cost in memory; every place that gives access is listed;
and the first slice is cut in two.

**Not taken:** leaving out corners given one by one and the blur property on
X11, as unlikely to be missed. The first costs nothing beside even corners, and
freedom is the aim. The second is tried by hand and dropped if it doesn't work.
