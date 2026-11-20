# Design

## Context

`web/src/styles.css` defines a few tokens (`--surface`, `--line`, `--muted`, …) but most rules write colours directly. Other style sheets do the same. The view settings use `useViewSetting` with the schema default (`viewSettings.ts`, A3).

## Decisions

1. **Generated tokens.** A one-time script (`web/tools/theme/tokens.mjs`) finds each colour literal in the style sheets, gives it a token name, writes `theme.css` and replaces the literal with `var(--token)`. Neutral colours (HSL saturation below 0.25) get names of a neutral scale by lightness (`--n-05` … `--n-95`); other colours get `--c-<hue name>-<lightness>`. The existing named tokens stay and are moved into `theme.css`. The script is kept for review; it is not part of the build.
2. **Light values.** For a neutral colour, the light value has the same hue and saturation and the lightness 1 − L. For another colour, the light value keeps the hue and has the lightness `min(L, 0.42)`, so the text and the marks keep a contrast of about 4.5:1 on the light background. `rgba()` values follow the same rule for their colour part and keep their alpha.
3. **Token check.** `web/src/themeTokens.test.ts` reads every `*.css` file of `web/src` except `theme.css` and fails on a colour literal.
4. **Charts.** A helper `chartColors()` reads `--chart-axis`, `--chart-grid` and `--chart-text` with `getComputedStyle`. The chart components build their axes with it and rebuild when the theme changes (an `oosst-theme` window event).
5. **Theme setting.** `useViewSetting('ui', 'theme', codec, defaultAt('display.theme'))`. The App sets `document.documentElement.dataset.theme`. The top bar has the select with `data-setting-key="display.theme"`.

## Risks / Trade-offs

- A mechanical light theme can have places with low contrast. The Playwright test checks the main surfaces; a later design review can tune single tokens in `theme.css` without code changes.
