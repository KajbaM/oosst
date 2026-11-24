# Proposal

## Why

FR-SET-005 asks for a calibration page with the profiles, the versions, the wizard and the manual edit (docs/13 §7.4). Settings → Calibration had the manual orientation and roll, the wizard and a version list of the current profile only. The profile list, the current values and the diff against the previous version (docs/13 §7.5) were missing (`openspec/GAPS.md`).

## What Changes

- Settings → Calibration shows a profile selector with every calibration profile (equipment and target), the current values of the selected profile (scale, zero, roll, A/V offset) and its version history (`web/src/CalibrationProfiles.tsx`).
- Each version opens a table of the changed fields against its parent version (`web/src/calibrationDiff.ts`).
- The scope rules stay in the `calibration.default_scope` setting of the Sessions form.
- Concrete scenarios replace the placeholder of FR-SET-005. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.

## Capabilities

### Modified Capabilities

- `settings`: FR-SET-005.

## Impact

`web/src/CalibrationProfiles.tsx`, `calibrationDiff.ts`, `CalibrationSettings.tsx`, `i18n.ts`, `styles.css`, `docs/13` §7.4. No station change; the routes exist (`17`).
