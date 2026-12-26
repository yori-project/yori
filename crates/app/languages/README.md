# Language packs

The app's own words, one file per language, named after its tag
(`en.toml`, `pt-BR.toml`). They are built into the app. `en.toml` has every
text; whatever another pack lacks shows in English and stops nothing.
`just languages` lists what each pack lacks and what can't be used in it.

A person changes or adds a language without a build, with a file of the same
form in `languages/` in their config folder; "Edit language file" makes it
(`docs/client.md`, "Languages").
`settings.language_named` and `settings.language_own`, which list the
languages and mark those a file changes, are only read from the packs here.

The form of a file, values and counts included, is in
[the guide for whoever translates](../../../docs/languages.md).

## How to add a text

Add its line to `en.toml`, in the area it belongs to. The build makes a
function of it, `language::messages::<area>::<key>`, which takes its values,
so code can't ask for a text that isn't there or forget a value. Someone's
own words are `Theirs`, and `{why:message}` in `en.toml` is a value that is
itself a message.

## How to add a language

1. Copy `en.toml` to `<tag>.toml` and translate it. Leave out what you
   haven't translated.
2. Add it to `SHIPPED` in `src/language/languages.rs`.
3. Run `just languages`.

It is then in Settings and on the quick start, in the order of `SHIPPED`. A
language with one form for every number needs no forms: a plain string with
its `{count}`.
