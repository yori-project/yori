# Design T5t.3: Japanese text

Gate: [M5t](../gates/M5t.md) (Q8, Q11) · Status: **Reviewed** (2026-12-24)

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
   a font for it, in the interface and in terminals, and what was already on
   screen is drawn again. Without one, `LC_ALL` or `LANG` decides, as before.
5. On Linux, a language whose region has a font on offer is never shown
   without a font for it: the app keeps the language in use, asks, and
   changes once the font is there. "Cancel" puts the setting back.
6. A font is downloaded only when the person says so, from Yori's own
   releases, and used only if its hash is the one built into the app.
7. English breaks where it did, and also after a hyphen or a slash inside a
   word, and beside a dash. An option such as `--json` stays whole.

## State

| What | Where | Written by | Bound, and when it's forgotten |
|---|---|---|---|
| The font region, and a generation | `Fonts`, memory | the window, from `Languages::font_region`, whenever the languages load | the generation rises when the region or the set of faces changes; the order of faces, the fonts found, the shaped text and the characters nobody has are cleared with it, and the index starts again. It is part of the terminals' `Metrics`, so their rows are shaped again |
| A downloaded font | `<YORI_APP_HOME>/fonts/` | the download, by writing beside it and renaming | one file for a region; kept until the person deletes it |
| What the download is doing | the model, memory: not needed, looking, asking (again, with why, after a failure), downloading with its share done; and the number of the attempt | the model; a result of an older attempt is ignored | one; gone at quit |

The font on offer (name, address, size, SHA-256, licence) is a table in the
code, one row for a region: `JP` only for now, the variable Noto Sans JP, one
file of 9.6 MB with every weight. Only Linux offers it: macOS and Windows ship
a Japanese font. A region with no row is shown with whatever fallback finds.

## Breaking lines

- `ui/text/wrap.rs` holds the only line breaker. It takes a run of text and a
  way to measure a piece of it, and gives each line's byte range, without the
  spaces at its end. A second function gives `Vec<Shown>` for one face, which
  is what most callers want.
- It replaces `machines::wrap`, `share::wrap`, `Canvas::wrap`, the panel's
  `visual_rows` and `mono_lines`; the chat's composer and styled runs, the
  Share dialog's footer with its link and a pane's note use the ranges. A
  note's shorter form takes the rest of its own text by range, never lines
  joined again with spaces.
- Break points come from `icu_segmenter`, of the same family and version as the
  plural rules the app already has, in strict mode. Its data for scripts that
  need a dictionary (Thai, Khmer, Burmese, Lao) is left out: such text breaks
  at spaces, as today. A break after a hyphen that starts a word is dropped,
  and one inside a name shortened in its middle (`8eac…4a4f`).
  One before a path after a space (`in /home`) is added.
- A piece wider than the line breaks between grapheme clusters.
- The sidebar's note takes a height the model needs before anything is drawn,
  to scroll. The window wraps it before each frame's layout and tells
  the model how many lines it takes; before the first frame it is one.
- Spaced capitals are for scripts with capitals: a heading gets spacing only
  if every letter in it has a case. One function says how wide such a heading
  is, for the four places that work it out.
- A least width given as a number of characters (a tab's name, a pane's
  title) counts a full-width character as two.

## Choosing a font

- A face is a region's own when it is one the systems ship for that region's
  interfaces, when its family name ends with the region ("Noto
  Sans CJK JP"), or when the font has a family name in that region's language
  ("游ゴシック") and none in another region's; and it has あ, ア, 直 and 骨 (each
  region has such a short list). This is read from the font on the index's
  thread, so no list of names decides which fonts exist.
- Among a region's own faces, the ones the systems ship for interfaces come
  first, by their whole names (Hiragino Sans, Yu Gothic UI, Noto Sans CJK),
  then other sans faces, then the rest. Terminals keep monospace ones first.
- A medium or semibold face of the interface takes the fallback family's
  nearest weight, as terminal bold already does. A variable font is set to the
  weight asked for, when shaped and when drawn, and each weight of it is a
  `FontId` of its own: some systems' only Japanese font is variable, with
  Thin as its default.
- A character whose font is still being found or read is drawn as nothing,
  not as the missing-glyph box, and drawn again when it's there. When a
  font's file can't be read, the next face that has the character is tried.
  The box means no font has it.
- Only symbols are enlarged to the height of the capitals: CJK punctuation and
  full-width forms keep their size.
- Terminals don't get wider or narrower: a character's cells are the
  terminal's to say.

## The font a system lacks

Asked on Linux when a language whose region has a row is chosen, in Settings or
by hand in `settings.toml`, or found chosen at launch:

1. The installed faces are searched for one of the region's own, then the
   file kept in `fonts/`. At launch this is done before the first frame, with
   the faces read for it anyway, so nothing shows in English first; later the
   faces are read again, off the window's thread, and the language in use
   stays until there is an answer.
2. None: a question in the front window, as the app asks other things:
   "日本語 needs a font this system doesn't have. Download Noto Sans JP
   (9.6 MB)?", with **Download** and **Cancel**, by key too. It never takes
   another question's place, and comes when that one is answered.
3. Download: the footer says how far it is. The file is checked in memory,
   written, given to the fonts from the same bytes, and the language is used
   in every window at once.
4. Cancel: the setting goes back to the language in use, so nothing asks
   again. Another language chosen meanwhile ends the download.
5. Failed: the same question again, starting with why.

While it waits, the language in use keeps reading the person's files as they
are saved. While it waits, `state` tells the language chosen and the one in use
(`language.chosen`, `language.in_use`) and what the font is doing
(`language.font`).

**Fetching.** `https.rs` gets the rule the extensions already have, and they
use it from there: one redirect, only to the host releases are served from.
Time is limited by connecting and by silence, not in all, and the body is read
in pieces to at most the table's size. The release is a prerelease of its own
(`fonts-1`), so it never becomes the latest, and its files are never replaced.

## How it fails

- **Offline, or the address answers wrongly:** failed, with why; the language
  stays; trying again starts over.
- **A wrong hash, or more bytes than the table says:** nothing is written, and
  it says the file isn't the one expected.
- **Killed while downloading:** nothing is written before all of it is
  checked. **The disk is full:** as offline, with why.
- **Two windows:** one model, one question, one download. **Two apps** with one
  home are refused on Linux, the only system that downloads.
- **A file in `fonts/` damaged later:** its bytes are checked before they are
  used, and only the table's names are read; a wrong one counts as absent.
- **A person installs a font instead:** choosing the language again finds it.
- **Older app:** ignores `fonts/`.
- Not covered: vertical text, ruby and right-to-left languages.

## Tests

- Unit: the breaker in both languages with each forbidden start and end, a
  value that crosses a break, a word wider than a line, an option, line feeds,
  nothing lost. The order of faces by region from invented face lists. A
  variable font's weights. 、 beside Latin text at its own size. A region
  changed with text on screen. The download's states, with a server that lies
  about the size, the hash, the redirect and the end, or goes silent.
- S-192 on Linux, with no Japanese font seen and with a local server in place
  of Yori's releases (harness builds only).
- By hand, once, on a Mac and on Windows: 直, 骨 and 刃 in Japanese forms.

## Questions for the owner

1. Publishing the font on Yori's releases, as a release of its own
   (`fonts-1`). **Recommended**; the owner's to approve.
2. D32 allows the font licence (OFL) for bundled fonts only. **Recommended**:
   it covers this download too, with the licence's text published beside the
   file and the font named in `THIRD_PARTY_NOTICES.md`.

## Review

2026-12-24, an independent reviewer, against the gate, the code and small
experiments with the pinned crates. Seven must-fix findings, all taken: the
app's HTTPS follows no redirect and stops after 15 s; variable fonts would be
drawn Thin; shaped text and idle terminals would keep the old region's forms;
punctuation beside Latin text would be enlarged; five more places break their
own lines; a face counted as Japanese without being asked for a single
character; and the offer had nowhere to appear and no way to be refused. Also
taken: the hyphen of an option, a height for the sidebar's note, a prerelease,
the licence, checking the bytes that are used, attempts by number, reading the
installed fonts again, whole family names, and one variable file in place of
two. Not checked by it: a real Mac or Windows.
