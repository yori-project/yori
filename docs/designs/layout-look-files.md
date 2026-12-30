# Design T5x.3: Images and fonts

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-29)

Part of [layout-look.md](layout-look.md): the files a look may name, how they
are read, and how one made to do harm is held. Paths are in `crates/app/src`.

## Where they may be

**Images:** the layout's own folder, and nowhere else. **Fonts:** the same, or a
font the device has, or Yori ships, by its family's name. Never an address, and
never another folder: a layout is copied from others, and one that could name
any file would show a stranger's choice of a person's pictures in a shared
screen.

**A path** is 1 to 4 plain names joined by `/`, such as `images/hills.png`. Each
name follows the rule for layout folders (layout-reading.md): no dot at its
start, no control or bidirectional character, no `\` or `:`. So `..`, `/etc`,
`C:` and `~` can't be written, and the error says where the file should go
instead. A name that means a device on Windows (`con`, `nul`, `com1`), with any
ending (`con.png`), is refused on every system, so that a layout works on all.

**Opened as `layout.json` is** (`config/layouts/unix.rs`, `windows.rs`),
following no link inside the folder, and only a regular file, checked by its
handle:

- On Linux, macOS and Windows, each child is opened relative to the
  preceding directory handle. Windows opens reparse points themselves
  and refuses them before asking for another component.
- The directory containing the accepted `layout.json` stays open for its
  pictures. Its own name may be a link. A replacement folder can supply
  pictures only after its own layout has been accepted. A failed reload
  leaves the previous look in place.

Yori's own layouts have theirs in the app, by the same paths.

## Images

**Kinds:** those the file viewer shows (`model/viewer/image.rs`): PNG, JPEG,
WebP, GIF, BMP and ICO, told by their first bytes and not by their name; and
SVG, told by being text whose root element is `svg`.

- **Turned the right way up**, as the file's own note on orientation says: a
  phone's photographs lie on their side without it. (The viewer doesn't, today.)
- **An SVG** goes through the viewer's bounded renderer, with two differences. A
  picture packed inside it (`data:`) isn't drawn: another SVG in there would be
  read before Yori's limits on elements and depth apply. And text in it isn't
  drawn: it would look different on each device. Natural size is checked
  before rendering. Transformed pattern tiles and isolated groups share
  a 256 MiB intermediate budget. Filters, masks, clips and nested isolated
  groups are refused because their extra allocations cannot be bounded
  from a single transformed box.

| What | Limit | Why this number |
|---|---|---|
| One file | 64 MiB | Several times a full-size photograph |
| Its size in pixels | 16,384 a side, and 256 MiB as drawn (67 million pixels) | The viewer's, checked from the header before any pixel |
| An SVG | 2 MiB, and the viewer's limits on its elements | The viewer's |
| Kept on the GPU | 4,096 on the longer side, or what the GPU takes | Two pixels for each of a 2,048-point window |
| In one layout | 64 distinct file and blur pairs | Bound the queue before scheduling any work |
| All in use | 256 MiB on the GPU, smaller copies included | Includes room for the previous set during a swap; a wide one takes about half |
| Time | 10 s each | A slow disk; a picture takes well under one |
| Memory while one is read | 1 GiB over what Yori has | Below |

**The memory one takes.** The header bounds decoded pixels.
WebP chunk lengths, including frame contents, must fit the actual file before
the decoder reads any metadata. Its metadata limit is the file size limit. The worst is a JPEG of 67 million
pixels saved in steps ("progressive"): about 400 MB of its own working, then 200
MB of pixels. It is made smaller straight from those, never copied whole with an
opacity added. One file is read at a time. S-251 reads that file and asserts the
number above.

A picture is made smaller once, when it is read, with smaller copies beside it
so that it doesn't shimmer when a window is narrow. Its own `blur` is worked out
then too, so a blurred background costs a frame no more than a sharp one.

**The asset thread.** One thread, made for the first look that names a file. It
opens, decodes, turns, scales and makes the smaller copies, one file at a time.
The window never waits for it, and takes the pixels to the GPU in bands of a few
MiB a frame, as 64 MB in one go would be felt.

- **A decoder that panics** is caught there (the app doesn't abort on a panic),
  and that file gets a notice.
- **One that doesn't return** can't be stopped from outside. Past 10 s its
  result is dropped and a new thread takes the next file. If that happens again,
  no more pictures are read until Yori starts again, with a notice: so at most
  two are ever stuck, each with what one file may take.

*The other choice* was a program of its own for reading them, which can be
killed. The decoders are written in Rust and bounded by the header's size, so
what it would add is chiefly the two cases above, for a second process at each
launch with a picture. S-251 has both cases; if one is ever met in a real file,
this is the way.

**Reloads.** One bounded batch holds a picture's pixels and mip levels.
Only the window thread creates textures. It checks the request, generation
and deadline before taking a batch and before each upload, at most 4 MiB per
frame. The 256 MiB allowance covers two complete sets. Within a set the
unique picture paths share space equally, including all their mip levels.
When a picture leaves, the others can be read at a larger size even if their
files have not changed. A retained scene holds only weak picture references.

**`tile`** needs a texture of its own kind of sampling, so an image used both
ways is held once and drawn with two samplers.

## Fonts

**Kinds:** TrueType and OpenType, `.ttf`, `.otf`, and the first font in a
`.ttc`. The packed kinds made for web pages aren't read: they would add a
decompressor that strangers' files reach, and any tool that makes one also makes
the other. The notice says so.

| What | Limit |
|---|---|
| One file | 32 MiB: fonts for Japanese and Chinese reach 20 |
| In one layout | 16 files, 64 MiB |
| Families asked of the device | 8 |
| One glyph, drawn | 512 px a side, from its outline's bounds, before any pixel |
| All fonts at launch | 2 s, then commit the setting's font and ignore late answers for this revision |

**A font file is a stranger's too, and it can hold a program.** TrueType fonts
carry small instructions that nudge outlines onto pixels ("hinting"), run by the
library that draws them, which stops loops after a count. Yori turns this off
for a font from a layout's folder (`hint(false)` in `ui/text.rs`), so a layout
still runs nothing. **[P12]** Its small text is a little softer on a screen of
ordinary density, and the same on a dense one. Fonts the person installed, and
Yori's, are drawn as today.

Shaping (which glyph follows which) is by rules in the font with a fixed limit
on steps: at least 65,536 for each run of text, enough for a hostile font to
make each frame slow. It runs on the window's thread, where a panic would end
Yori. So for a font from a layout's folder both are held: a panic is caught, and
a run that takes over 50 ms three times ends it; the font is dropped with a
notice, and the setting's takes its place. The libraries that shape and read
outlines allow no unsafe code; the one that makes pixels of them (`swash`) does,
as for any font today.

**A font is checked before use:** it parses, has a character map with the
letters `a` to `z` and the digits, and its measures are finite and make a cell
of 2 to 200 px each way. Else a notice, and the setting's font.

**What a font lacks** comes from the fonts there are now (`Fonts::fallback`):
the person's, then Yori's, then the device's. A layout's own fonts aren't asked
for each other's characters.

**A font for terminals that isn't of one width** is taken: each character is put
in the middle of its cell, drawn smaller where it is wider. It looks odd, and is
the layout's to choose.

**Loading and letting go.** `Fonts` has one global set today, whose fonts are
never let go. It gets sets, by a number, each naming its regular, bold, italic
and bold italic, and the interface's three; the set in force is 0. When no
window uses a layout, its fonts' bytes are freed and their glyphs leave the
atlas. Font numbers aren't given out twice in a run, so an old glyph can't be
taken for a new one.

**Licences.** A font in a shared layout is shared too. The guide says to check
that its licence allows it and to put the licence beside it. "Duplicate layout"
copies Yori's Scene with its fonts and their licence.

## Animated images

GIF, WebP and PNG can move. A file with fewer than two frames is a still.

- **Frames are decoded as they are needed,** by a thread for that picture, which
  keeps two: the one shown and the next. A long animation takes no more memory
  than a short one. The end starts it again, as many times as the file says.
- **[P10] At most 30 a second, and four at once.** A file that asks for more is
  shown at 30, at its own speed, leaving frames out. The first four nodes in the
  file eligible to play take the slots, in window order across windows.
  Hidden windows, unfocused layers that require focus and layers absent
  from the drawn scene take no slots. Surplus layers show their first
  frame with a notice. An animation is kept at 1,920 a side at most.
- **A late frame** is shown late, and the next is counted from it: a heavy file
  slows down and never piles up. Skipped frames count towards the time to
  produce the next picture. After a second the decoder stops skipping.
  Three slow pictures running stop that layer with one notice until reload.
  A decoder waiting for a cancelled worker to exit resumes when it leaves.
  Only timed-out workers count towards the two that stop all reading.
- **[P11] It stops while Yori knows that the window can't be seen,** and with
  `"plays": "focused"` while it hasn't the focus. macOS says when a window is
  covered. X11 does only without a compositor, which is rare. On Windows and X11
  Yori stops when the window is minimised. On Wayland a hidden window isn't
  given its next frame, and the animation waits for it.
- **It follows the system's "reduce motion"**, where the first frame stays.
  macOS and Windows have the setting. On Linux Yori asks the desktop's settings
  portal, which newer desktops answer, and takes silence as "no". Nothing in
  Yori reads it today.
- **What it costs:** one timer for each window with one, and at each step the
  last frame's drawing again with one picture changed; the scene isn't built
  again (layout-look-drawing.md). A layout without one has no timer, and stays
  as idle as today.

## A hostile layout, held

| A file that… | Is held by |
|---|---|
| says it is 100,000 px wide | The header's check, before any pixel |
| is small and unpacks to gigabytes | Its header's size; the measured worst is above |
| makes a decoder never return | Dropped at 10 s; after two, no more are read |
| has a million frames | Two in memory, 30 a second |
| never ends, or is a pipe or a device | Only a regular file, 64 MiB and one byte read |
| is a link to a private file | Not followed |
| makes a decoder panic | Caught on the asset thread |
| is a font whose outlines are huge | The outline's own bounds, looked at before it is drawn to pixels |
| is a font whose rules go round for ever, or panic | The shaper's limit on steps, a budget of time, and dropping the font |
| is a font whose `a` looks like `b` | Not held: a font can lie, as any theme can hide. Requests for access use the person's own font (layout-look.md, P5) |
| is an SVG that names an address or a file | The viewer's renderer loads neither |
| is an SVG with another inside it | Nothing packed inside is read |

The font whose `a` looks like `b` is worth a word in the guide: **a stranger's
terminal font can show a command other than the one that runs.** What is copied
is still the true text.
