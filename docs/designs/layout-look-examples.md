# Design T5x.3: Three examples

Gate: [M5x](../gates/M5x.md) · Status: **Draft** (2026-12-29)

Part of [layout-look.md](layout-look.md). The fields are in
[layout-look-fields.md](layout-look-fields.md). The small one works whole after
the first part (a1); until the later parts, the others open with notices for
what isn't built.

**A small one.** Yori's arrangement over a gradient, following light and dark:

```json
{
  "format": 1,
  "root": {
    "type": "row",
    "look": {
      "background": {
        "dark": { "gradient": "linear", "angle": 160, "stops": [{ "color": "#1B1030" }, { "color": "#0A0A12" }] },
        "light": { "gradient": "linear", "angle": 160, "stops": [{ "color": "#FFE9D6" }, { "color": "#DDE9FF" }] }
      },
      "each-pane": { "background": { "color": "ui.pane", "opacity": 0.75 } }
    },
    "children": [
      { "type": "machines", "size": 260, "drag-edge": "right" },
      { "type": "column", "children": [{ "type": "tabs" }, { "type": "panes" }] }
    ]
  }
}
```

**A rich one.** An amber screen at night: a pinned theme, its own fonts, a glow
around the pane with the keyboard, a log in a frosted float, a window without a
bar:

```json
{
  "format": 1,
  "note": "Late shift. The fonts are in fonts/, with their licence.",
  "window": { "behind": "blur", "if-no-blur": "solid", "title-bar": "hidden" },
  "root": {
    "type": "row", "id": "window", "padding": 24,
    "look": {
      "theme": "dark",
      "colors": {
        "ui.accent": "#FFB000",
        "ui.current": { "color": "#FFB000", "opacity": 0.18 },
        "ui.text": "#FFE2A8",
        "look.foreground": "#FFC857",
        "look.background": "#140C02",
        "look.cursor": "ui.accent",
        "syntax.keyword": "#FF7A3D"
      },
      "sizes": { "pane.gap": 20, "pane.padding_x": 20, "pane.padding_y": 16, "pane.radius": 2 },
      "terminal-font": {
        "file": "fonts/terminal.ttf", "bold": "fonts/terminal-bold.ttf",
        "size": 15, "line-height": 1.3, "cell-width": 1.05
      },
      "ui-font": { "family": "IBM Plex Sans", "size": 13, "weight": 500 },
      "heading-font": { "file": "fonts/heading.otf", "size": 20, "weight": 700 },
      "background": [
        { "color": "#0B0700", "opacity": 0.82 },
        { "image": "images/grain.png", "fit": "tile", "scale": 0.5, "opacity": 0.12 },
        {
          "gradient": "radial", "from": [0.7, 0.1], "radius": 0.9,
          "stops": [{ "color": "#FFB00033" }, { "color": "#FFB00000" }]
        }
      ],
      "each-pane": {
        "background": { "color": "look.background", "opacity": 0.7 },
        "border": { "width": 1, "color": { "color": "ui.accent", "opacity": 0.25 } },
        "program-background": 0.8,
        "focused": {
          "border": { "width": 2, "color": "ui.accent" },
          "shadow": [
            { "blur": 28, "color": "#FFB00066" },
            { "y": 12, "blur": 40, "color": "#00000099" }
          ]
        }
      }
    },
    "children": [
      {
        "type": "agents", "id": "agents", "size": 280, "min": 200, "drag-edge": "right",
        "look": {
          "background": { "color": "ui.window", "opacity": 0.5 },
          "border": { "width": 1, "color": "ui.border" },
          "corners": { "top-left": 28, "top-right": 2, "bottom-right": 28, "bottom-left": 2 }
        }
      },
      {
        "type": "panes", "id": "work", "gap": 20,
        "floats": [
          {
            "type": "terminal", "id": "log", "shows": "chosen",
            "at": "bottom-right", "x": 24, "y": 24, "width": 440, "height": 220,
            "look": {
              "theme": "light",
              "terminal-font": { "size": 11 },
              "each-pane": {
                "background": { "color": "ui.pane", "opacity": 0.55 },
                "corners": 18,
                "blur-behind": 24,
                "shadow": { "y": 16, "blur": 48, "color": "#00000080" }
              }
            }
          }
        ]
      }
    ]
  }
}
```

**Scene,** which ships (`layouts/scene/` in the app's sources). The picture is
question 10's:

```json
{
  "format": 1,
  "root": {
    "type": "row", "id": "window", "padding": 16,
    "look": {
      "background": {
        "dark": { "image": "images/hills-night.svg", "at": "bottom" },
        "light": { "image": "images/hills-day.svg", "at": "bottom" }
      },
      "terminal-font": {
        "file": "fonts/IBMPlexMono-Regular.ttf", "bold": "fonts/IBMPlexMono-Bold.ttf",
        "italic": "fonts/IBMPlexMono-Italic.ttf", "bold-italic": "fonts/IBMPlexMono-BoldItalic.ttf",
        "line-height": 1.5
      },
      "sizes": { "pane.gap": 14, "pane.radius": 16 },
      "each-pane": {
        "background": {
          "dark": { "color": "ui.pane", "opacity": 0.72 },
          "light": { "color": "ui.pane", "opacity": 0.46 }
        },
        "blur-behind": 18,
        "border": {
          "width": 1,
          "color": { "dark": "#FFFFFF24", "light": "#FFFFFF99" }
        },
        "shadow": { "y": 10, "blur": 32, "color": { "dark": "#00000073", "light": "#3A4A6B40" } }
      }
    },
    "children": [
      {
        "type": "column", "id": "sidebar", "size": 250, "min": 200, "max": 400,
        "if-no-room": "fold", "drag-edge": "right", "head": ["logo", "collapse"], "card": true,
        "look": {
          "background": {
            "dark": { "color": "ui.window", "opacity": 0.6 },
            "light": { "color": "ui.window", "opacity": 0.42 }
          },
          "blur-behind": 24
        },
        "children": [
          { "type": "machines", "id": "machines" },
          { "type": "agents", "id": "agents", "gap": 12, "lists": "window" },
          { "type": "account", "id": "account", "gap": 0 }
        ]
      },
      {
        "type": "column", "id": "main", "gap": 14, "min": 360,
        "children": [
          { "type": "tabs", "id": "tabs" },
          {
            "type": "row", "id": "beside", "min": 0,
            "children": [
              { "type": "panes", "id": "panes", "min": 360 },
              { "type": "chat", "id": "chat", "min": 360 },
              { "type": "shells", "id": "shells", "min": 360 },
              { "type": "extension", "id": "extension", "priority": 1, "if-no-room": { "cover": 684 } }
            ]
          }
        ]
      }
    ]
  }
}
```
