## Why
The settings pages show every setting to every user: the Kalman filter, the release-quality weights, the sound gates G1 to G7, the driver control ids, the detector parameters and the simulator controls. A new shooter needs few of them. The project owner asked on 2026-12-16 for a simple and an advanced mode, chosen per browser, with Simple as the default.

## What Changes
- New requirement FR-UI-008: a simple and an advanced mode.
  - The mode is a view setting of the browser (`oosst.v1.view.ui_mode`, default `simple`).
  - A switch in the settings header changes the mode.
- The core settings schema marks each setting `basic` or `advanced` (`x-oosst-level`, A3). The UI reads the mark; it has no list of its own.
- In the simple mode, the UI hides:
  - the advanced settings on every page, also in the Live "Display options" panel and on the Tools page (added 2026-12-16);
  - the driver details of the camera controls;
  - the debug view;
  - the detection method statistics;
  - the simulator controls;
  - the technical cards of Diagnostics.
- A hidden setting still applies. A group with a hidden setting that is not the default shows "Advanced settings changed: N", with a link that opens the advanced mode (A10).
- The coverage test fails for a schema key without a level.

## Impact
Capabilities: ui-general (new FR-UI-008), settings (FR-SET-001 coverage). Code: `oosst-core` settings schema, the generated schema, `web/src/` settings pages, Diagnostics, the Live "Display options" panel and the Tools page.
