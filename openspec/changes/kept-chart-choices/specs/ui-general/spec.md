## MODIFIED Requirements

### Requirement: FR-UI-002 Per-client view settings in localStorage
The UI SHALL store each view setting of a client in the localStorage of that browser under a key that starts with `oosst.v1.view.`, and SHALL use the schema default for a stored value that is not valid.

Priority: M (Must) · Milestone: M5 · Ref: 13 §1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user changes the zoom mode, the group overlay, the distance mode and the interpolated pieces in the Live view, and reloads the page
- **THEN** each localStorage key other than `oosst.v1.client_id` starts with `oosst.v1.view.`, for example `oosst.v1.view.live.zoom_mode` is `fit_9`, and after the reload the view has the stored values

#### Scenario: Invalid stored value
- **WHEN** `oosst.v1.view.live.zoom_mode` has the value `nonsense` and the page loads
- **THEN** the zoom mode is the schema default `fit_black`

#### Scenario: Choices of the History charts
- **WHEN** the user selects a histogram of a metric in the Charts panel, and a value and a grouping in the Progress tab, and loads the page again (`web/e2e/analysisCharts.spec.ts`, `web/e2e/historyProgress.spec.ts`)
- **THEN** each chart has the same choices, and a stored metric that the core does not have gives the default
