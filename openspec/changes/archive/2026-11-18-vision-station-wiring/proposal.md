## Why

The station runs the core tracker, but it loses information from the vision pipeline. Rejected samples, interpolation joins, provisional samples and debug data do not leave the camera thread. The station also uses its own luma decoder and the frame arrival time. Milestone M6 cannot close until these gaps close.

## What Changes

- Use the core luma extractor in the station. Add a Y16 bit-depth setting (FR-CAP-004).
- Use the driver timestamp, corrected to mid-exposure, as the frame time (FR-CAP-003).
- Send rejected samples and their reject reasons to the session actor (FR-TRK-001).
- Put the `interpolated_join` flag on the wire. Draw the join dashed in the live trace (FR-DET-010).
- Send provisional samples and `aim.retract` to clients with `spike_delay: false` (FR-DET-009).
- Add the debug channel: vectors per frame, mask PNG at no more than 5 fps, and a UI overlay (FR-DET-012).
- Add D2 and D3 parameters and the debug overlay to Settings, Detection (FR-SET-004).

Out of scope:
- Per-equipment scoping of detection settings (`profiles-and-session-setup`).
- Validation on a real camera and the performance budgets (hardware, `openspec/GAPS.md`).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: FR-CAP-003, FR-CAP-004.
- `detection`: FR-DET-009, FR-DET-010, FR-DET-012.
- `tracking`: FR-TRK-001.
- `settings`: FR-SET-004.

## Impact

- `crates/oosst-station/src/camera/platform.rs`, `camera.rs`, `main.rs` (camera to actor forwarding), `session_actor`, `hub.rs`, `ws.rs`, `protocol.rs`.
- `crates/oosst-core/src/settings` (Y16 bit depth, D2 and D3 keys if missing).
- `web/src`: live trace renderer, preview overlay, `DetectionSettings.tsx`.
- Protocol: new optional fields on `aim`, provisional samples, debug messages. Update `oosst-spec/docs/17-api-and-protocol.md` in the same change.
