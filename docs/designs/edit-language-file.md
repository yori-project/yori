# Design T5t.5: Adding and editing languages

Gate: [M5t](../gates/M5t.md) · Status: **Reviewed** (2026-12-24)

Written before the task's first line of code, reviewed by someone who didn't
write it, and kept true as the task is built: a fix that needs a new
mechanism changes this file first (`docs/stage-gates.md`, step 4).

Files in `languages/` are already read, watched, reported and marked
([language-packs.md](language-packs.md)). This task adds the way in: "Edit
language file" (Q6), which makes a file ready to be edited and opens it, the
guide for whoever translates, and S-200.

## Promises

1. "Edit language file" opens the file of the language chosen, in the
   person's editor on this machine (Q6).
2. With no file yet, or an empty one, it is made first: every text a person
   may change, as Yori says it now, with its English beside it. Every one is
   a comment, so making the file changes no word shown and marks no language
   as the person's.
3. A file with anything in it is never written to. The one gap: words saved
   into an *empty* file in the instant between the last look at it and the
   rename ("How it fails").
4. Taking the `# ` off a text's line, and nothing else, gives a file with no
   problem in it, whatever the language.
5. If the file can't be made, or what should open it can't be started or gives
   up within 10 seconds, the person is told why, and where the file is if it
   was made. A program that starts and then shows nothing can't be told apart
   from one that works.
6. None of it needs the daemon to be connected. Which editors are installed is
   known from a look the daemon carried out since the app started; until then
   the person is told that isn't known yet, and where the file is.

## State

Nothing new is kept. The file is the person's from the moment it is made: Yori doesn't update it, and only ever reads it again.

### The file made

For a language Yori has, here Japanese:

```toml
# Yori in 日本語 (ja). To change a text, take the "# " off its line and edit it.
# It shows as soon as the file is saved. Whatever is left as a comment stays
# as Yori has it. Keep each {value}: Yori puts something in its place.

# name = "日本語"
# font_region = "JP"

[footer]
# English: "Settings {keys}"
# settings = "設定 {keys}"
```

- Areas are real headers, since a text belongs to the header above it. An
  area with no texts under it is no fault.
- Each text is on one line of its own, written from the pack as it was read:
  texts hold no line breaks. `{why:message}`, which only `en.toml` may say,
  is written `{why}`.
- A text the pack lacks or can't use, or every text of a language only the
  person has, is its English, to be translated. A form of the English that
  the language couldn't use is left out: one the language doesn't have
  (`one` in Korean), and one without the number where it stands for several
  (`one` in French, which is also 0). `other` always stays. In `en.toml` the "English:" lines are left
  out, being the same.
- The two texts that list languages (`settings.language_named`,
  `settings.language_own`) are left out: a file can't change them.
- The notes at the top are in English in every language: they are for whoever
  edits a file whose keys are English too.

## Messages

None to or from the daemon. Within the app:

- `language.edit`, "Edit language file", is a command: in Jump anywhere, and
  a button under the language row in Settings. It takes no argument.
- `Request::LanguageFile(tag)` asks the config thread, which alone writes in
  the config folder, to make the file if there is need.
- `Notice::LanguageFile(result)` answers with the file's path, or why it
  couldn't be made. It comes after the `Loaded` that has read the file.

An older app reads the file as it reads any other. A text it doesn't have is
reported only once it is no longer a comment.

## Transitions

| What happens | What follows |
|---|---|
| `language.edit` | The tag `language` holds in `settings.toml` is asked for, even while it waits for its font or no pack has it. Asked twice, it opens twice. |
| The config thread is asked | A regular file with anything in it, one too large or not UTF-8 included, so that it can be put right: its path. None, or an empty one: the text is written whole to a new file beside it and flushed (**on disk**), then put in place as below; the folder is read again. |
| Putting it in place | With no file there, a hard link gives the new file its name, which fails if one has come meanwhile: that one is opened. With an empty one, or on a file system with no hard links, it is looked at once more and the new file renamed over it. |
| The path arrives | What opens it, below, is started apart from the app. |
| It can't be made or opened | The footer says why. |

What opens it, the first that holds:

| When | What |
|---|---|
| `editor` is set, and is an editor installed here | It, by its own command, as a pin's folder opens on this machine |
| `editor` is set to anything else, or what is installed isn't known yet | Nothing: the same words as for a pin ("which editors are installed isn't known yet" for the second), and where the file is |
| `editor` isn't set, and the catalog's first editor is installed | That one |
| Otherwise | The system's own way to open a text file (question 1): `open -t` on macOS, `xdg-open` on other Unix systems, Notepad on Windows |

`Effect::Open` is carried out on the client's thread, which today drops it
while the daemon isn't connected. It asks nothing of a daemon, so it is
carried out there too, for a pin's folder as well. Its program is waited for
on the thread that already reaps it: a failed exit within 10 seconds is told,
with the path.

A harness build never starts the system's opener: it goes through the
stand-in that links use, or is only counted.

**Adding a language** needs nothing more: the person makes an empty
`languages/fr.toml`, chooses "fr (fr) · your file" in Settings, and "Edit
language file" fills it.

## How it fails

- **Killed while writing:** the file is there whole or not at all. What is
  left beside it starts with a dot, and such files aren't read.
- **The disk is full, or the folder can't be written:** nothing is made, and
  the footer says so.
- **Something else makes the same file at that moment:** the hard link fails,
  and that file is opened as it is. Where the rename is used instead, words
  saved in the instant after the last look are lost: only into a file that was
  empty, or on a file system with no hard links.
- **`languages/ja.toml` is a link to nothing, a folder or a pipe:** it is not
  read and not written: the same words as when it is read.
- **Two apps at once:** both make the same file; one finds it there.
- **A language only the person has, whose file is deleted meanwhile:** the
  app is in English and Settings lights none, since `language` still says
  `fr`. "Edit language file" makes `fr.toml` again, not `en.toml`.
- **A newer Yori with more texts:** they aren't in a file made before. They
  show from the pack, and the guide says how to find them.

Not covered: the network, other machines and handing over play no part.

## The guide

`docs/languages.md`, linked from `docs/README.md` and from the pack folder's
own README, for a person who doesn't build Yori: change a word, add a
language, values, plural forms, what the font region does, how problems are
said, how to find texts newer than the file, and how to give a translation to
Yori. The form of a pack moves there from the README, which keeps what only
someone building Yori needs; `client.md` keeps how the app behaves.

## Tests

- Pure: the file made for `en`, `ja`, `fr`, `ru`, `ko` and `ar` reads with no
  problem; so does it with the `# ` off every text's line, and then for `en`
  and `ja` each text says what it said before. Each breaks if a text is
  missed.
- Config: made when there is none or it is empty; one with a single character
  is untouched, and so is one that comes meanwhile; a link to nothing, a
  folder and a folder that can't be written are refused.
- Model: each row of "What opens it".
- Bridge: opened with no daemon; a program that fails is told, one that
  succeeds isn't.
- Smoke: the button in Settings, in the test language too.
- **S-200**: a new language's file appears in Settings and shows as it is
  saved; one line in `ja.toml` changes that text alone; a text no pack has is
  in English; a bad line is reported with its number and the rest applies.
  It starts from "Edit language file".

## Questions for the owner

1. **What opens the file when the person has no editor Yori knows?** The
   catalog has one editor today, so this is most people. A) What the system
   opens text files with (`open -t` on macOS, `xdg-open` elsewhere). B) Say
   that no editor is installed, and where the file is. C) Yori's own file
   viewer, which edits files under pins only, so the folder would have to be
   pinned. *Recommendation:* **A**: it works for everyone, and the person has
   already chosen that program. **Owner:** A
   (2026-12-25).

## Review

2026-12-24, an independent reviewer, against the gate and the code. Three
must-fix findings, all taken:

- nothing opened, or said so, with no daemon: `Effect::Open` was dropped;
- a login shell and `xdg-open` start well and fail after: the exit is heard;
- English forms put as they are into French, Russian or Chinese files gave
  problems in lines the person hadn't written: forms are fitted.

All seven smaller ones were taken: the tag comes from the setting; what opens
the file is one table; one way to put the file in place, its gap said; Windows;
the harness never starts a real program; and a file Yori can't read still
opens. So were four nits.

2026-12-24, the code, by an independent reviewer against this design: nothing
must be fixed, and no words can be lost beyond the gap in promise 3. All seven
findings were taken: a failed start names the file, an earlier refusal goes
once the file opens, editors not looked for yet aren't said to be missing,
S-200 waits for its editor, the guide says `other` is required, a folder that
can't be written has its test, and three stale passages.

2026-12-25, what the system opens, with S-197 and S-198, by an independent
reviewer: nothing must be fixed. Six findings were taken: S-197 took names
from `state`, which repeats some words as drawn; it could pass while a view
was still reading, or on a message two views have; text sent by a daemon
passed unsaid; S-198 took 、 for kanji, and never asked that a line wrap; and
`state`'s `links` counts files too. A failed open no longer names an editor.
Left: on a desktop with no program for text, `xdg-open` may end in a browser.
