---
title: Theme
description: Let the palette follow the terminal or pick the dark or light one, set the color mode and override single colors.
---

`[theme]` in `config.toml` picks a built-in palette and can override single colors.
`name = "auto"`, the default, follows the terminal's background: the light palette on a light
one, the dark palette otherwise. `name = "dark"` or `"light"` fixes one. Every key is listed
in the [configuration reference](../reference/config.md).

![Switching themes](../../media/themes.gif)

```toml
[theme]
name = "auto"          # "auto", "dark" or "light"
colors = "auto"        # "auto", "truecolor" or "256"
# keyword = "#7aa2f7"  # any color name below, as "#rrggbb" or 0 to 255
```

- **Palette.** With `name = "auto"`, databasetui asks the terminal for its background color
  (OSC 11) once at startup, after the first screen, and takes the light palette when it is
  light. A terminal that does not answer is read from `COLORFGBG`, and one that says nothing
  gets the dark palette. The answer comes while the app already waits for the keyboard
  protocol, so it adds no wait. The palette is chosen when the app starts: a terminal that
  switches from light to dark while it runs keeps the one it started with. The first-run
  screen writes the palette picked there.
- **Color mode.** With `colors = "auto"`, databasetui uses truecolor when `COLORTERM` is
  `truecolor` or `24bit`, or `TERM` ends in `-direct`; otherwise the 256-color palette. The
  color mode reads the environment once at startup and never queries the terminal. Over SSH
  `COLORTERM` usually does not arrive, and in tmux it depends on your configuration
  (`set -g default-terminal "tmux-256color"` plus `set -as terminal-features ",*:RGB"`);
  in those cases set `colors = "truecolor"` if your terminal supports it, or `"256"` to
  force the fallback.
- **Overrides.** Any of these names can be set to `"#rrggbb"` or to a number from 0 to
  255 (a palette index, used as is in both modes): `accent`, `on_accent`, `border`,
  `border_focused`, `text`, `dim`, `keyword`, `string`, `number`, `comment`, `identifier`,
  `null`, `selection_bg`, `cursor_line_bg`, `search_bg`, `search_current_bg`,
  `placeholder_bg`, `error`, `warning`, `ok`, `production`, `tooltip_bg`. In 256-color mode a hex color
  becomes the nearest index of the 6x6x6 cube or the gray ramp (16 to 255).
- **Mistakes.** An unknown theme name, a bad `colors`, a misspelled color or an unknown
  key shows a warning in the status bar and that field keeps its default; the rest of the
  file still applies.
