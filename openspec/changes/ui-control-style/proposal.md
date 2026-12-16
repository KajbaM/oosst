## Why
A UI review by the project owner on 2026-12-16 found these problems of the controls and the History session page:

1. Buttons, inputs and selects have different heights and fonts across the app. A native select uses the font of the browser. Controls in one row do not align.
2. The action row of the History session page: the "Shot delay (µs)" input and the "Export" select use a large native font, and their heights are not the height of the buttons next to them.
3. The History session page shows the totals three times: in the summary grid under the title, in the Statistics panel (FR-PAR-007) and in the tile row of the statistics.
4. Tables are clipped, for example the series table of the History session page ("MPI X" is cut).

The change `ui-settings-consistency` made one field component for the settings pages only. The project owner decided on 2026-12-16: one style for buttons, inputs and selects in the whole app, with design tokens; one place for the totals; no clipped tables.

## What Changes
- New requirement FR-UI-009: one control style.
  - Design tokens for the control height, the font, the padding and the border of a button, an input and a select (`web/src/theme.css`).
  - One style sheet rule set for each kind of control. A select has the app font, not the browser font.
  - Controls in one row align on one line.
  - A style check fails for a control rule with a size or a font literal outside the tokens.
- Fix the action row of the History session page: Shot group, the shot delay input with its unit, Apply delay, Export and Delete session in one aligned row.
- The History session page shows the totals and the group values only in the session info panel (FR-PAR-007). The header keeps the title, the date, the discipline and the ISSF conformity. The values of the tile row that the info panel does not have (best shot, worst shot, score SD and pace) move into the info panel. Remove the summary grid values and the tile row.
- Each table scrolls inside its panel and clips no text. FR-REP-009 keeps the row action column visible.
- Update docs/design 13 §6 and §12.

Out of scope: the settings field component (done in `ui-settings-consistency`), new colours or a new theme, and the layout of the Progress view (change `history-progress-tab`).

## Impact
Requirements: FR-UI-009 (new), FR-PAR-007 (modified). Code: `web/src/theme.css`, the style sheets of `web/src/`, `web/src/HistoryView.tsx`, `web/src/SessionStats.tsx`, the table components, a new style check in the web tests, a new `web/e2e/controlStyle.spec.ts`. No change to the station or the protocol.
