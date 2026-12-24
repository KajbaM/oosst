# Proposal: quiet-confidence-warning

## Why

Settings → Detection warns "100 % of frames are below the minimum confidence. Improve lighting" when the camera sees only blank paper. The detectors find very weak discs in the noise and in the light gradient of the paper. The light and the limit are correct, so the warning gives wrong advice. The rotation field also shows "Range 0 to 65535", which has no meaning for a list of four angles.

## What Changes

- The tracker counts the rejected discs with a confidence below 0.05 as faint discs (`rej_faint`): the image has no target.
- The confidence warning does not count faint discs. Without a target the page shows the note "No target in view".
- A field with a list of options shows its default and no range.

## Capabilities

### Modified Capabilities

- `detection`: FR-DET-014.
- `settings`: FR-SET-001.

## Impact

- `crates/oosst-core/src/vision/tracker.rs` and `tracker_io.rs`, `web/src/DetectionSettings.tsx`, `web/src/TrackingSettings.tsx`, `web/src/SettingsField.tsx`.
- The performance answer of the camera has the new counter `tracker.rej_faint`. The sample flags, the gates and the stored data do not change.
- Docs: `docs/design/08` §6.1, `docs/design/13` §7.3.
