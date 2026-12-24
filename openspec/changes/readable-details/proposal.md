# Proposal: readable-details

## Why

A check of the pictures of each page found these details:

- The list of calibration versions showed values such as `1.666008023658117` mm.
- On a laptop, the user had to scroll the New session dialog to find "Create session".
- The check boxes had three colours.
- An incomplete row of statistics tiles had a large grey block.

## What Changes

- The list of calibration versions shows two decimals at most.
- The actions of a long dialog stay in view. An error of the dialog scrolls into view.
- Each check box and radio button has the one accent colour.
- Each statistics tile draws its own border.

## Capabilities

### Modified Capabilities

- `ui-general`: FR-UI-007, FR-UI-009.

## Impact

- `web/src/styles.css`, `web/src/SessionStats.css`, `web/src/App.tsx`, `web/src/ShotCorrection.tsx`, `web/src/TargetSwapDialog.tsx`, `web/src/CalibrationSettings.tsx`, `web/src/Recalibrate.tsx`.
- New: `web/src/calibrationVersionText.ts`, `web/src/showInView.ts`.
- Docs: `docs/design/13` §12.
