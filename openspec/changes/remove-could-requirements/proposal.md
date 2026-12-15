## Why
The project owner removed four requirements with priority C (Could) from `could-requirements-backlog` on 2026-12-15. The reasons are in docs/design/21 §12. Some of them left settings keys, code and design text behind. These parts are not used, and the settings coverage test lists them as gaps (A10, A11).

## What Changes
- Move these ADDED requirements from `could-requirements-backlog` into this change, without a change of text. They stay here only so that the change has a delta spec. `repo-cleanup` (2026-12-15) removed the archive id check, so no check needs them:
  - FR-PAR-020 Experimental Hold / Aim / Trigger-control scores.
  - FR-CAL-008 Optional radial lens-distortion correction.
  - FR-DET-004 D4 NCC disc template detector.
  - FR-NET-007 Optional self-signed HTTPS.
- Remove the settings keys `lens.k1`, `lens.focal_px`, `d4.enabled` and `network.https`, and the value `D4` of `detector.primary`, with a settings migration (A12).
- Remove `LensCorrection` (`oosst-core` `geometry/transform.rs`) and the D4 slots of the fusion.
- Remove the text of the four requirements from docs/design 03, 08, 10, 11, 13, 15 and 17, and their entries in `openspec/GAPS.md`, `web/src/settingsCoverage.test.ts` and `web/e2e/network.spec.ts`.
- The main specs get no requirement from this change.

## Impact
Capabilities: analysis-parity, calibration, detection, network (no requirement is added to the main specs). Code: `xtask`, `oosst-core` settings, geometry and vision, the generated settings schema, the web settings coverage test. A stored settings file with a removed key loads after the migration.
