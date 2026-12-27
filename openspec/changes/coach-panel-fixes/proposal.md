## Why

A review of the Coach view on 2026-12-27 found three defects:

- On a station that cannot connect a sensor, the layout editor does not show the sensor panel. A move of the panel next to it needs two clicks, and the first click shows no effect.
- The what-if panel reads the settings one time. After a change on the Sound page of another browser, it shows and compares the old values.
- A refused Apply of the what-if shows the JSON text of the answer.

## What Changes

- A move passes a panel that the editor does not show.
- The what-if panel uses the shared settings of the page. A typed value stays.
- The what-if panel shows the text of a refusal.

## Capabilities

### Modified Capabilities
- `coach-view`: move of a panel (FR-COACH-001).
- `shot-detection`: values of the what-if panel (FR-SHOT-012).

## Impact

- Web: `coach/layout.ts`, `coach/CoachView.tsx`, `coach/WhatIfPanel.tsx`. No change of the station, the API or the stored layout.
