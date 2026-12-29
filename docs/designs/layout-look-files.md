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
instead. On Windows a name that means a device there (`con`, `nul`, `com1`) is
refused too.

**Opened as `layout.json` is:** each folder from the handle of the one before,
and the file from the last, following no link at any step, and only a regular
file, checked by its handle (`config/layouts/unix.rs`, `windows.rs`). What opens
`layout.json` today takes one name; it learns to take several.

Yori's own layouts have theirs in the app, by the same paths.

## Images

**Kinds:** those the file viewer shows (`model/viewer/image.rs`): PNG, JPEG,
WebP, GIF, BMP, ICO, and SVG by the viewer's own bounded renderer. They are told
by their first bytes and not by their name. Unlike in the viewer, text in an SVG
isn't drawn: it would look different on each device.

| What | Limit | Why this number |
|---|---|---|
| One file | 32 MiB | A full-size photograph is under half |
| Its size in pixels | 16,384 a side, and 256 MiB once decoded | The viewer's, checked from the header before any pixel |
| An SVG | 2 MiB, and the viewer's limits on its elements | The viewer's |
| Kept on the GPU | 4,096 on the longer side, or what the GPU takes | Two pixels for each of a 2,048-point window |
| In one layout | 16 files | |
| All in use | 256 MiB on the GPU, smaller copies included | Two pictures of the largest size and square, with room over; a wide one takes about half |
| Time | 10 s each | A slow disk; a picture takes well under one |

A picture is made smaller once, when it is read, with smaller copies beside it
so that it doesn't shimmer when a window is narrow. Its own `blur` is worked out
then too, so a blurred background costs a frame no more than a sharp one.

**The asset thread.** One thread, made for the first look that names a file. It
opens, decodes, scales and hands over pixels, one file at a time, so the most
memory in use is one decoded picture. The window never waits for it. A decoder
that panics is caught there (the app doesn't abort on a panic) and that file
gets a notice. A decoder that doesn't return can't be stopped from outside; past
10 s its result is dropped, a new thread takes the next file, and no more than
two such threads are left before images are off until Yori starts again, with a
notice.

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
| One glyph, drawn | The atlas's own limit, as today |

**A font file is a stranger's too, and it can hold a program.** TrueType fonts
carry small instructions that nudge outlines onto pixels ("hinting"), run by the
library that draws them, which stops loops after a count. Yori turns this off
for a font from a layout's folder (`hint(false)` in `ui/text.rs`), so a layout
still runs nothing. **[P12]** Its small text is a little softer on a screen of
ordinary density, and the same on a dense one. Fonts the person installed, and
Yori's, are drawn as today.

Shaping (which glyph follows which) is by rules in the font with a fixed limit
on steps, in a library written without unsafe reads, as it is for any font on
the device today. Programs' text already reaches it; what is new is that the
rules come from a stranger.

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

GIF, WebP and PNG can move, and the decoders Yori has read all three as frames
(`AnimationDecoder` in `image` 0.25.10; the viewer shows only the first today).

- **Frames are decoded as they are needed,** by a thread for that picture, which
  keeps two: the one shown and the next. A long animation takes no more memory
  than a short one. The end starts it again, as many times as the file says.
- **[P10] At most 30 a second, and four at once.** A file that asks for more is
  shown at 30, at its own speed, leaving frames out. The first four nodes in the
  file play; others show their first frame, and a notice says so. An animation
  is kept at 1,920 a side at most.
- **A late frame** is shown late, and the next is counted from it: a heavy file
  slows down and never piles up. One that takes over a second to decode three
  times running stops, with a notice.
- **[P11] It stops while the window can't be seen,** and with `"plays":
  "focused"` while it hasn't the focus. macOS and X11 tell Yori when a window is
  covered; Windows and Wayland tell nothing of the kind in winit 0.30.13. On
  Windows Yori stops when the window is minimised, which it asks at each frame.
  On Wayland a hidden window isn't given its next frame, and the animation waits
  for it.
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
| is small and unpacks to gigabytes | The 256 MiB the decoders are told; WebP, whose decoder isn't, by its header's size |
| has a million frames | Two in memory, 30 a second |
| never ends, or is a pipe or a device | Only a regular file, 32 MiB and one byte read |
| is a link to a private file | Not followed |
| makes a decoder panic | Caught on the asset thread |
| is a font whose outlines are huge | The atlas's limit for a glyph; it isn't drawn |
| is a font whose rules go round for ever | The shaper's limit on steps |
| is a font whose `a` looks like `b` | Not held: a font can lie, as any theme can hide. Requests for access use the person's own font (layout-look.md, P5) |
| is an SVG that names an address or a file | The viewer's renderer loads neither |

That last-but-one is worth a word in the guide: **a stranger's terminal font can
show a command other than the one that runs.** What is copied is still the true
text.
