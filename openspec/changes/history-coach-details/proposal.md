## Why

The review for the release on 2026-12-25 found two details:

- **History:** the labels in "Charts", "Scope graphs" and "Compare sessions" were larger than all other labels and touched their select boxes, for example "ChartCorrelation". The styles applied only to the Progress tab since `history-progress-tab`.
- **Coach view:** "Edit layout" offered the panel "Sensors" on each station. This version can connect simulated sensors only, so the panel told the user to select a sensor on a page that does not show sensors.

## What Changes

- The styles of the chart controls apply to each chart of the History.
- The Coach view offers and shows the panel "Sensors" only on a station that can connect a sensor. The sensor settings already have this rule.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-general`: FR-UI-009, the controls of the History charts.

The scenario for the panel "Sensors" is in the open change `sensor-streams` (FR-SEN-009), because the main specs do not have this requirement yet.

## Impact

- `web/`: `styles.css`, `coach/CoachView.tsx`, `sensors/SensorSettings.tsx`, `sensors/sensorTransports.ts`. No change of the station.
