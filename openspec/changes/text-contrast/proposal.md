# Proposal: text-contrast

## Why

NFR-USA-004 asks for a contrast of at least 4.5:1 for each text in both themes. The test checked 6 pairs of colour tokens, but the style sheets use about 70 tokens for text. A scan of the rendered views on 2026-12-22 found 51 text styles below the limit: 9 in the dark theme and 42 in the light theme. The lowest contrast was 2.09:1 (the unit "s" in the head of the shot table, light theme). The label "NOMINAL X / MM" was grey text on the target paper.

## What Changes

- Light theme: 34 text colours are darker, most of them by 1 to 7 points of lightness.
- Dark theme: 16 text styles with the darkest greys use the lighter grey `--n-57`.
- The axis labels of the target and the idle label of the sound envelope have a background of their own.
- The token test checks the text colour of each CSS rule. A new browser test checks the rendered text of the main views in both themes.

## Capabilities

### Modified Capabilities

- `nfr-usability`: NFR-USA-004.

## Impact

- `web/src/theme.css`, `web/src/styles.css`, `web/src/AudioSettings.css`, `web/src/StatusFooter.css`, `web/src/ShortcutHelp.css`, `web/src/themeTokens.test.ts`, `web/e2e/contrast.spec.ts`.
- Colours only. No layout and no behaviour changes, except the padding around these labels.
