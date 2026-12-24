# Design T5t.5: Adding and editing languages

Gate: [M5t](../gates/M5t.md) · Status: **Draft**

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
3. A file with anything in it is never written to.
4. Taking the `# ` off a text's line, and nothing else, gives a file with no
   problem in it.
5. If the file can't be made or opened, the person is told why, and where the
   file is if it was made.

## State

Nothing new is kept. The file is the person's from the moment it is made:
Yori doesn't update it, and only ever reads it again.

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
- Each text is on one line of its own, its value exactly as the pack built in
  writes it, taken by the parser's positions. `{why:message}`, which only
  `en.toml` may say, is written `{why}`.
- A text the pack lacks, or every text of a language only the person has, is
  its English, to be translated. In `en.toml` the "English:" lines are left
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

An older app reads the file as it reads any other. One that lacks a text says
that text isn't known only once it is no longer a comment.

## Transitions

| What happens | What follows |
|---|---|
| `language.edit` | The language chosen in Settings is asked for, even while it waits for its font. While an answer is awaited, asking again does nothing. |
| The config thread is asked | A file with anything in it: its path. None, or an empty one: the file is written whole to a new file beside it, then put in place (`write_atomic`; **on disk** before the answer); the folder is read again. |
| The path arrives | The editor opens it: the `editor` setting's, else the catalog's first one if it is installed, by its own command, as a pin's folder opens on this machine. With neither, the system's own way to open a text file (question 1). |
| It can't be made or opened | The footer says why. |

**Adding a language** needs nothing more: the person makes an empty
`languages/fr.toml`, chooses "fr (fr) · your file" in Settings, and "Edit
language file" fills it.

## How it fails

- **Killed while writing:** the file is there whole or not at all. What is
  left beside it starts with a dot, and such files aren't read.
- **The disk is full, or the folder can't be written:** nothing is made, and
  the footer says so.
- **The person's editor makes the same file at that moment:** the last look
  and the rename are apart by an instant, in which a file with words in it
  could be replaced. So a file that isn't there is put in place without
  replacing one (a hard link of the new file, then the new file's own name
  removed; where a file system has no hard links, made in place, new only).
  Only an empty file is replaced.
- **`languages/ja.toml` is a link to nothing, a folder or a pipe:** it is not
  read and not written: the same words as when it is read.
- **Two apps at once:** both make the same file; one finds it there.
- **A language only the person has, whose file is deleted meanwhile:** the
  app is in English, `language` still says `fr`, and the file is made again.
- **The editor isn't installed, or fails to start:** said as for a pin's
  folder, with the file's place.
- **A newer Yori with more texts:** they aren't in a file made before. They
  show from the pack, and the guide says how to find them.

Not covered: the network, other machines and handing over play no part.

## The guide

`docs/languages.md`, linked from `docs/README.md` and from the pack folder's
own README, for a person who doesn't build Yori: change a word, add a
language, values, plural forms, what the font region does, how problems are
said, and how to give a translation to Yori. What the file may hold is said
there once; `client.md` keeps how the app behaves.

## Tests

- Pure: the file made for `en`, `ja`, and a language Yori lacks reads with no
  problem; so does it with every comment taken off, and then each text says
  what it said before. Each breaks if a text is missed.
- Config: made when there is none or it is empty; one with a single character
  is untouched; a link to nothing, a folder and a full folder are refused.
- Model: the editor that opens it, for each of the cases above.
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
   already chosen that program. **Owner:** —

## Review

Not yet.
