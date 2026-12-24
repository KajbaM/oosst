# UI general: delta of robust-detection

## MODIFIED Requirements

### Requirement: FR-UI-008 Simple and advanced mode
The UI SHALL have a simple and an advanced mode, chosen per browser (`oosst.v1.view.ui_mode`, default `simple`). The simple mode SHALL hide the settings that the schema marks `advanced`, on every page, and the technical views. A Settings group without visible content SHALL have no tab. A hidden setting SHALL still apply, and its group SHALL show how many hidden settings are not the default.

Priority: S (Should) · Milestone: M9 · Ref: 13 §1

#### Scenario: Hidden parts in the simple mode
- **WHEN** the browser is in the simple mode (`web/e2e/uiMode.spec.ts`)
- **THEN** the UI hides the advanced settings, the driver details of the camera controls, the debug view, the detection method statistics, the simulator controls and the technical cards of Diagnostics

#### Scenario: Default is simple
- **WHEN** a browser with no stored mode opens Settings → Calibration (`web/e2e/uiMode.spec.ts`)
- **THEN** the page shows the basic settings and no Kalman, D2 or D3 parameter, and `oosst.v1.view.ui_mode` is `simple` after the first change of the mode switch back and forth

#### Scenario: Advanced mode shows everything
- **WHEN** the user turns on the advanced mode and reloads the page
- **THEN** every setting of the schema has a control again, and `oosst.v1.view.ui_mode` is `advanced`

#### Scenario: Hidden changed settings are visible as a count
- **WHEN** `kf.q` is not its default and the browser is in the simple mode
- **THEN** each group of the Settings view shows "Advanced settings changed: 1" (the Detection group has no tab in the simple mode) with a link that turns on the advanced mode, and the tracker uses the stored `kf.q`

#### Scenario: Live display options and Tools
- **WHEN** the browser is in the simple mode and opens the Live "Display options" panel and the Tools page, then turns on the advanced mode (`web/e2e/uiMode.spec.ts`)
- **THEN** in the simple mode each panel shows only the settings with the level `basic` in the schema, and in the advanced mode it shows all its settings again

#### Scenario: Every setting has a level
- **WHEN** the settings coverage test runs
- **THEN** it fails for a key of the served settings schema without `x-oosst-level` `basic` or `advanced`

#### Scenario: No empty tab in the simple mode
- **WHEN** the browser is in the simple mode and opens Settings, and then `/#settings/detection` (`web/e2e/uiMode.spec.ts`, `web/src/settingsGroups.test.ts`)
- **THEN** the tabs are Camera, Calibration, Sound, Library and Station, each with content, and the link shows Calibration, which has the same target tools; the advanced mode shows all seven tabs

#### Scenario: Hub settings
- **WHEN** the browser is in the simple mode and opens the Settings of the hub page, then turns on the advanced mode there (`web/e2e/hub.spec.ts`)
- **THEN** the page first hides the mDNS setting, and it shows the mDNS setting after the switch
