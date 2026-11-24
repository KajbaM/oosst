# Proposal

## Why

FR-EXT-006 asks for one device-manager UI pattern for the camera, the microphone and later sensors (docs/18 §7, X9). The station lists every input through the source adapters (`GET /api/v1/devices/sources`, FR-EXT-002), but no view showed this list (`openspec/GAPS.md`).

## What Changes

- Settings → Devices shows one card per source: connection state, battery and signal when reported, errors, devices (transport, availability), streams (rate) and the number of controls (`web/src/DeviceManager.tsx`). A new source kind needs no UI change. The card reads the sources again every 5 s.
- The camera and microphone sections keep the device selection and the control editing. Clock quality is not shown yet (docs/18 §7 note).
- Concrete scenarios replace the placeholder of FR-EXT-006. `LIMIT` in `xtask/src/placeholders.rs` goes down by 1.

## Capabilities

### Modified Capabilities

- `extensibility`: FR-EXT-006.

## Impact

`web/src/DeviceManager.tsx`, `CameraSettings.tsx`, `i18n.ts`, `styles.css`, `web/e2e/deviceManager.spec.ts`, docs/18 §7.
