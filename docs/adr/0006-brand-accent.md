# 6. Miftah's own accent color

- Status: accepted
- Date: 2026-10-30

## Context

The plan was to follow the Windows accent color. The maintainer chose a brand color instead: the
neon green of the app icon, `#09ff00`, in both light and dark themes. White text on it is
unreadable (1.4:1), and on a light surface the neon itself is too pale for text or thin lines
(1.2–1.3:1 against the 4.5:1 that WCAG AA asks for text).

## Decision

- `--accent` is `#09ff00` in light and dark. It fills buttons, the chosen option and lit keys, always
  with black text (`--on-accent`, 15:1).
- `--accent-text` is the accent as text or a thin line on a surface: the selected tab's underline,
  the second keyboard's characters and the outline of an edited key. It is `#0b7a00` in light
  (4.8–5.3:1, the same hue) and the neon itself in dark (9–12:1).
- Filled accent areas get a `--accent-text` edge so they stay visible on a light surface. Hovered
  accent buttons use `--accent-hover`, a slightly darker neon (black text 11.7:1).
- A Windows contrast theme replaces all of these with system colors (S54): Highlight for the accent
  and HighlightText on it. Accent fills set `forced-color-adjust: none`; otherwise the browser
  paints a Canvas patch behind their HighlightText label and it disappears in themes such as Night
  sky and Desert.

## Consequences

- Miftah looks the same on every machine and matches its icon. It no longer follows the Windows accent.
- Components never use `--accent` for text or lines; they use `--accent-text`.
