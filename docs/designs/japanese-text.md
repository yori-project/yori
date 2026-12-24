# Design T5t.3: Japanese text

Gate: [M5t](../gates/M5t.md) (Q8, Q11) · Status: **Draft**

Draws a language whose words have no spaces and whose letters no bundled font
has: which font, where a line may break, and nothing sized by counting
characters. Built in three steps: line breaking, font choice, then the font
a Linux system lacks. The Settings row that picks a language is T5t.4's; this
task gives it what it asks and answers.

## Promises

1. One function breaks every line of the app's words, by Unicode's rules
   (UAX #14, strict): no line starts with 。, 、, 」 or a small kana, none ends
   with 「, and a Latin word stays whole while it fits a line.
2. Nothing is lost by wrapping: a word wider than its line goes over as many
   lines as it needs, never cut.
3. No height or width of the app's words comes from counting characters.
4. While the language has a font region, a character shared by Chinese,
   Japanese and Korean is drawn in that region's form wherever the system has
   a font for it, in the interface and in terminals. Without one, `LC_ALL` or
   `LANG` decides, as before.
5. A language that needs a font the system lacks is never shown without it:
   the app keeps its present language, says which font it needs and changes
   once it has it.
6. A font is downloaded only when the person says so, from Yori's own
   releases, and used only if its hash is the one built into the app.
7. English looks as it did, but for lines that now break after a hyphen.

## State

| What | Where | Written by | Bound, and when it's forgotten |
|---|---|---|---|
| The font region | `Fonts`, memory | the window, from `Languages::font_region`, whenever the languages load | one value |
| The order fallback tries faces in, and the fonts found by it | `Fonts`, memory | worked out again when the region changes | as today: 16,384 characters |
| A downloaded font | `<YORI_APP_HOME>/fonts/<name>.otf`, mode 0600 | the download, by writing beside it and renaming | two files for a region; kept until the person deletes them |
| What the download is doing | the model, memory: not needed, offered, downloading with its share done, failed with why | the model | one; gone at quit |

The files offered (name, address, size, SHA-256) are a table in the code, one
row for a region: `JP` only for now. A region with no row is never offered a
font, and its language is shown with whatever fallback finds.

## Breaking lines

- `ui/text/wrap.rs` holds the only wrap: words, face, size and width in,
  `Vec<Shown>` out. It replaces `machines::wrap`, `share::wrap` and
  `Canvas::wrap`; the chat composer, which needs places in the text, takes its
  break points from the same function.
- Break points come from `icu_segmenter`, of the same family and version as the
  plural rules the app already has, in strict mode. Its data for scripts that
  need a dictionary (Thai, Khmer, Burmese, Lao) is left out: such text breaks
  at spaces, as today.
- A piece wider than the line breaks between grapheme clusters.
- Paths, addresses and codes are values (`Theirs`). They may break where
  Unicode allows, which is after a slash or a hyphen: better than in the
  middle of a name.
- The sidebar's note is measured when drawn, and the rows stop above what was
  measured, so its guess by characters goes.
- Spaced capitals are for scripts with capitals: a heading whose words don't
  change in capitals gets no spacing.

## Choosing a font

- A face is a region's own when its family name ends with the region ("Noto
  Sans CJK JP") or when the font has a family name in that region's language
  ("游ゴシック"). This is read from the font, so no list of names decides which
  fonts exist.
- Among a region's own faces, the ones the systems ship for interfaces come
  first (Hiragino Sans, Yu Gothic UI, Noto Sans), then other sans faces, then
  the rest. Terminals keep monospace ones first.
- A medium or semibold face of the interface takes the fallback family's
  nearest weight, as terminal bold already does.
- A character whose font is still being found or read is drawn as nothing,
  not as the missing-glyph box, and drawn again when it's there. The box
  means no font has it.
- Terminals don't get wider or narrower: a character's cells are the
  terminal's to say.

## The font a system lacks

Asked when a language with a font region is chosen, or found chosen at launch:

1. The installed faces, and the ones in `fonts/`, are searched for a face of
   the region's own. Found: the language is used at once.
2. None, and the region has a row in the table: the present language stays,
   and the state is "offered", with the size. The person says yes: it
   downloads, is checked, is written, joins the fonts, and the language is
   used in every window at once.
3. `settings.toml` has the language from the moment it is chosen, so a restart
   before the font is there offers it again. Choosing another language ends
   the download.

At launch in step 2 the present language is English.

## How it fails

- **Offline, or the address answers wrongly:** failed, with why; the language
  stays; trying again starts over.
- **A wrong hash, or more bytes than the table says:** nothing is written, and
  it says the file isn't the one expected.
- **Killed while downloading:** the part written has another name, and is
  removed at the next download. **The disk is full:** as offline, with why.
- **Two windows:** one model, one download. **Two apps** can't share a home.
- **A file in `fonts/` damaged later:** it is checked when loaded; a wrong one
  counts as absent, and the font is offered again.
- **No region's face, on macOS or Windows** (both ship one): the language is
  used with whatever fallback finds.
- **Older app:** ignores `fonts/`.
- Not covered: vertical text, ruby and right-to-left languages.

## Tests

- Unit: the wrap in both languages with each forbidden start and end, a value
  that crosses a break, a word wider than a line, line feeds, nothing lost.
  The order of faces by region from invented face lists, with names in the
  region's language. The states of the download, with a server that lies about
  the size, the hash and the end.
- S-192 on Linux, with no Japanese font seen and with a local server in place
  of Yori's releases (harness builds only).
- By hand, once, on a Mac and on Windows: 直, 骨 and 刃 in Japanese forms.

## Questions for the owner

1. The two font files have to be put on Yori's releases page before a release
   that offers them: a release of their own (`fonts-1`), so an app release
   doesn't carry them each time. **Recommended**; publishing it is the owner's
   to approve.

## Review

