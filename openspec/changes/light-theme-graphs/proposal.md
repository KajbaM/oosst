# Proposal: light-theme-graphs

## Why

In the light theme, the lines of all charts kept the pale colours of the dark theme, so they were hard to see. The legend of the Live graphs showed other colours than the lines. The date and the target of the selected session in History had a contrast of 4.39:1, and 4.5:1 is necessary.

## What Changes

- `theme.css` has the colours of the chart series and marks for both themes. Each series has a contrast of 3:1 to the page and the panels.
- The charts read these tokens. A change of the theme draws them again.
- The small text of the selected session has more contrast.

## Capabilities

### Modified Capabilities

- `ui-general`: FR-UI-006.

## Impact

- `web/src/theme.css`, `web/src/theme.ts` (`canvasColor`), `web/src/laneData.ts`, `web/src/LiveGraphs.tsx`, `web/src/AnalysisGraphs.tsx`, `web/src/AnalysisCharts.tsx`, `web/src/ScopeGraphs.tsx`, `web/src/TimelineLanes.tsx`.
- The colours of the dark theme do not change, except the raw speed line, which was too dark.
- The target face and the trace on it do not follow the theme.
- Docs: `docs/design/13` §12.
