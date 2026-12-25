# Yori in your language

Status: **Built**

Yori's own words come from language files. You can change any of them, or add
a language Yori doesn't have, with a text editor and nothing else.

## Change a word

1. In Settings → General, choose the language.
2. Under it, press **Edit** ("Edit language file" in Jump anywhere).

Yori makes the file if there is none, with every text in it, and opens it in
your editor, or in what your system opens text files with if Yori knows no
editor on this machine. If it can't be opened, the footer says where
the file is, to open yourself: `languages/<tag>.toml` in your config folder,
`~/.config/yori/languages/ja.toml` for Japanese
(`%APPDATA%\Yori\languages\ja.toml` on Windows).

Every text is a comment to begin with:

```toml
[footer]
# English: "Settings {keys}"
# settings = "設定 {keys}"
```

Take the `# ` off the second line, change the words between the quotes, and
save. It shows at once, in every window. Whatever you leave as a comment stays
as Yori has it, so keep only what you want to be different.

To go back, delete your line, or the whole file.

## Add a language

1. Make an empty file in `languages/` in your config folder, named after the
   language's tag: `fr.toml`, `pt-BR.toml`.
2. In Settings → General, choose it: it is listed by its tag.
3. Press **Edit**. The file now has every text in English, to translate.

Take the `# ` off `name` first and give the language's name in itself
(`"Français"`). You can stop at any time: what isn't translated is in English.

## The form

- **Values.** `{keys}` is a value Yori puts in: a name, a number, keys. Your
  text must have the same ones as the English, in whatever order your
  sentence needs. Write `{{` and `}}` for braces of your own.
- **Counts.** A text with a `{count}` may have a form for each way your
  language counts:

  ```toml
  problems = { one = "{count} problem", other = "{count} problems" }
  ```

  The forms are `zero`, `one`, `two`, `few`, `many` and `other`. Always give
  `other`: it stands for any you leave out. A language that counts one way needs no
  forms: a plain text with its `{count}`. The number itself may be left out
  only in a form that means exactly one number, as `one` does in English
  ("a problem").
- **`font_region`** says whose forms of the characters that Chinese, Japanese
  and Korean share are drawn: `"JP"`, `"KR"`, `"SC"`, `"TC"`, `"HK"`, or
  `"none"` for a language without them.
- **Areas.** A text belongs to the `[area]` above it. Keep the headers.

## When something is wrong

The footer counts the problems in your files, and Settings lists the
first four, each with its file and line. A text Yori can't use shows as if you hadn't written
it, and the rest of the file applies. If the file can't be read at all (a
quote missing, say), Yori keeps what it said before until it can.

Two texts can't be changed: how languages are listed, and the mark on those
your files change. So nobody's file can pass for a language Yori wrote.

## After an update

A newer Yori may have texts your file hasn't. They show in the language if
Yori has it, else in English. To find them, move your file out of the folder,
press **Edit** for a new one, and copy your lines over.

## Give a translation to Yori

Open a pull request that adds your file to `crates/app/languages/`; the
README there says the rest. A translation doesn't have to be complete.
