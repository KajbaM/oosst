# Proposal

## Why

docs/13 §12 asks for a light theme with the same semantics as the dark theme, and design tokens in one file (FR-UI-006). The UI has only the dark theme: about 100 colour values are written directly in 22 style sheets, and `display.theme` is a settings coverage gap. The colour-vision-safe trace palette exists already (`display.palette`). This change also completes the "Trace and display" part of FR-SET-006 with the theme control.

## What Changes

- One token file `web/src/theme.css`. Each colour of the style sheets becomes a custom property. The dark values stay as they are now. A light value set under `:root[data-theme='light']` keeps the hue and inverts the lightness of each neutral colour, and darkens the accent and status colours for contrast on a light background.
- A Vitest check refuses a colour literal (`#rgb`, `#rrggbb`, `rgb()`, `rgba()`) in a style sheet other than `theme.css`.
- The chart axes and grids read their colours from the tokens, so they follow the theme.
- `display.theme` is a per-client view setting (`oosst.v1.view.ui.theme`, docs/13 §1 item 4) with the schema default. A "Theme" select in the top bar sets `data-theme` on the root element.
- The target canvas keeps the target-paper colours in both themes (docs/13 §12: target canvases use target-paper white and true black).
- Move FR-UI-006 from the umbrella delta spec `ui-general` to this change with concrete scenarios. FR-SET-006 gets its last open scenario done in the umbrella and moves to the main spec.

Requirement ids: FR-UI-006, FR-SET-006.

Out of scope:
- New colours or a new visual design. The light theme is a mechanical counterpart of the dark theme.
- Colours drawn on the target canvas (target face, trace, shots). They are the same in both themes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-general`: FR-UI-006 (ADDED).
- `settings`: FR-SET-006 (ADDED, from the umbrella).

## Impact

- `web/src/theme.css` (new, generated once by `web/tools/theme/tokens.mjs`), all `web/src/*.css`, the chart option builders, the top bar, `viewSettings`, i18n, `settingsCoverage.test.ts`, Vitest and Playwright tests.
- `oosst-spec/docs/13` §12 and §7.4.
