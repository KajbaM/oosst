## Why

A user who follows one metric must select it again after each reload of the page. The charts of History start with their first choice each time: the value and the grouping of the Progress chart, the chart and the values of the Charts panel, the metric of the trend chart, and the tab of the scope graphs.

## What Changes

- The browser keeps these choices as view settings.
- A stored metric that the core does not have any more gives the first choice.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `ui-general`: one more scenario for the view settings (FR-UI-002).

## Impact

- Web: `chartChoices.ts` (new), `ProgressPanel.tsx`, `AnalysisCharts.tsx`, `SessionStats.tsx`, `ScopeGraphs.tsx`. No change of the station.
