# Proposal: late-answers

## Why

A camera can answer after some seconds. The Camera page did not expect that:

- After a change of the camera, the page showed the controls and the modes of the former camera until the new one answered. A change in that time went to the wrong camera.
- A late answer of the former camera replaced the controls of the selected camera.
- A slider moved back when the answer of an older change arrived.
- A control change was lost without a message when the user left the page in the first 180 ms.

The calibration profiles and the what-if panel had the same type of defect.

After a failed read, five pages showed "Loading..." without an end.

## What Changes

- The page removes the data of the former camera, profile or session at once and ignores its late answers.
- The answer of an older control change does not move a newer value.
- A control change that waits goes to its camera when the user leaves.
- The control list shows "Loading camera controls..." during the first read. Before, it said that the camera has no controls.
- After a failed read, the page shows the error only.

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-002, FR-CAP-006.
- `settings`: FR-SET-005.
- `shot-detection`: FR-SHOT-012.
- `nfr-usability`: NFR-USA-005.

## Impact

- `web/src/CameraControls.tsx`, `CameraSettings.tsx`, `CalibrationSettings.tsx`, `CalibrationProfiles.tsx`, `coach/WhatIfPanel.tsx`, `ShooterProfiles.tsx`, `EquipmentProfiles.tsx`, `PresetLibrary.tsx`, `HistoryView.tsx`, `i18n.ts`.
- No change of the API or of the station.
