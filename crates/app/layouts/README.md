# Window layouts

Yori embeds seven read-only layouts in picker order. **Yori** is the
default, followed by **Focus**, **Agents**, **Scene**, **Zen Cockpit**,
**Command Deck** and **Glass**. **Duplicate to edit** makes a writable copy.
The [authoring guide](guide-1.md) explains their differences and the file format.

## Add a built-in layout

Create `<name>/layout.json` with a relative schema reference and a short
note. Register it in `model::layouts::SHIPPED`. That reserves its folder name
regardless of case. Add labels to both language packs and `names::display`.
Update the guide and picker expectations. Run the schema and duplication
tests. Every template must pass the schema and reader without notices.

## Extend the format

Define where the reader accepts a field, how it is placed and the default
when absent. Extend the schema rules, agreement tests and guide examples.
No field can run a program or open an address.

Run `just layout-schema` to regenerate the JSON Schema. Once a pair has
shipped, give both files a new number when either changes. Update the
embedded paths and all built-in schema references together.
