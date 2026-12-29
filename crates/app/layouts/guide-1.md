# Write a Yori layout

In the folder that holds this guide, create `work/layout.json`. The folder
name is the name you pick in Jump anywhere. Or use **Duplicate layout** to
start from the current file. **Save as layout** includes your changes in the
window. A layout belongs to one window and runs nothing.

Try this for just the current tab's splits. Tab keys still work.

```json
{
  "$schema": "../layout-schema-1.json",
  "format": 1,
  "root": { "type": "panes" }
}
```

Save to see changes. If something breaks, the last working layout stays.
**Ctrl+Alt+Shift+Escape** brings back Yori's layout without changing your file.
If your system or input method keeps that key, use **Reset layout** in Jump
anywhere or on the error card. Read unfamiliar layouts before using **Copy
for agent**. The copy includes layout text, which may contain instructions
from a stranger. Treat it as data.

## Arrange the blocks

This puts tabs at the bottom and two lists on the right. Drag the lists'
left edge to resize them. In a narrow window they fold away.

```json
{
  "format": 1,
  "note": "My work window",
  "root": {
    "type": "row",
    "children": [
      { "type": "column", "children": [
        { "type": "panes", "size": "rest" },
        { "type": "tabs", "gap": "inset" }
      ] },
      { "type": "column", "id": "lists", "card": true,
        "head": ["logo", "collapse"], "padding": { "top": 8 },
        "size": 280, "min": 180, "max": { "inside": 420 },
        "drag-edge": "left", "if-no-room": "fold", "priority": 60,
        "narrow": [{ "below": 800, "folded": true }],
        "children": [
          { "type": "machines", "folders": false },
          { "type": "agents", "lists": "all", "size": { "content": 0.4 } },
          { "type": "account", "gap": 0 }
        ]
      }
    ]
  }
}
```

- Give the file `format` 1 and a `root`. The optional `$schema` helps editors.
  Write a text `note` on the file or any node. Each node needs a `type`.
- A `row` puts its `children` side by side. A `column` puts them one below
  another. Both can draw a background `card`. A column's `head` can hold
  `"logo"` and `"collapse"` once each, in either order.
- A `stack` shows one child at a time. Set `first` to a child's id and
  `switcher` to `"top"`, `"bottom"` or `"none"`. Every group needs a child.
- `machines` lists machines and their rows. Set `folders` to false to leave
  out folder trees. `files` puts folder trees on their own. For `agents`,
  `lists` is `"window"` for this window's agents or `"all"` for every agent.
  The default is all without panes and window otherwise. `account` gives
  access to settings, adding machines and the footer.
- Use each of these at most once in this version. `tabs` shows the strip,
  `panes` the selected tab, `chat` the conversation, `shells` helper shells
  and `extension` the open extension. The last three take room only when open.
  Without panes you can't open a file, Settings or a new terminal here.
- `empty` leaves space. No particular block is required. Set `hidden` to
  true to hide a node. Give nodes you change a unique `id` of 1–64 lowercase
  ASCII letters, digits, underscores or hyphens. Otherwise Yori uses the
  type and numbers repeats. Jump anywhere offers **Hide block** or **Show
  block** for each id. Window changes follow ids until you edit the
  same field in the file.

## Size and place

- Lengths are 0–10,000 pixels. `padding` takes one length or any of `left`,
  `top`, `right`, `bottom`. The root defaults to the theme inset. Padding and
  the `gap` before a sibling also take theme distances `"gap"` or `"inset"`.
  Only children after the first in a row or column can have a gap.
- In a row, `size` is width. In a column it is height. Use pixels, `"rest"`
  or a weight like `{"rest": 2}` for twice the usual share of remaining room
  (positive, up to 1,000). The four list blocks including account can size
  to rows in a column with `{"content": 0.4}`. Shares are above 0 through 1.
  `min` and `max` include padding unless written as `{"inside": 200}`.
  A stack child can also set `min`.
- A row child's `drag-edge` is `"left"` or `"right"`, a column child's
  `"top"` or `"bottom"`. It must face a sibling. Set `folded` to true to
  start as a strip. Higher integer `priority` (0–100) keeps room longer.
  `if-no-room` takes `"shrink"`, `"fold"`, `"close"` or a threshold like
  `{"cover": 700}` to overlap siblings when space runs short.
- Any node can have up to 16 `narrow` changes. Give each a positive window
  width in `below` and override `hidden`, also `size` or `folded` in rows and
  columns, or `width` or `height` on floats. The smallest matching width wins.
- Any node can have `floats` over it. Each needs positive `width` and `height`
  in pixels or shares. Set `at` to `"center"` (default), a side like `"left"`
  or a corner like `"bottom-right"`. Offsets `x` and `y` go inward.

```json
{
  "format": 1,
  "root": {
    "type": "stack", "first": "tree", "switcher": "bottom",
    "children": [
      { "type": "files", "id": "tree" },
      { "type": "panes", "floats": [
        { "type": "chat", "at": "top-right", "x": 8, "y": 8,
          "width": 360, "height": { "share": 0.8 } }
      ] }
    ]
  }
}
```

Use UTF-8 JSON up to 4 MiB, 1,000 nodes and 32 levels including floats.
The reader checks ids, bounds and sibling relationships beyond what the
schema checks. Unknown fields and blocks give notices. Keep at least one
known block.

**Still to come** are a separate `terminal` block, multiple views of panes,
custom looks, rearranging pieces within bars and editing layouts in Settings.
