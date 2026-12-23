# Proposal: microphone-with-session

## Why

With real devices, no part of the station started the microphone. After each start of OOSST the user had to open Settings, Sound and click "Start capture". Without this click, a camera session recorded no shots, and only a banner told it. The simulator starts its microphone itself, so no test showed the defect. NFR-PERF-006 asks for a running microphone in a session that starts at once.

The readiness checklist also showed "No microphone is selected" before the first capture, although `auto` was selected and the microphone was connected.

## What Changes

- A camera session opens the selected microphone when no capture runs, as it opens the camera (FR-CAP-009). After a failure the station tries again each second.
- When the user stops the capture, a session does not open it again. The banner then tells the user to click "Start capture".
- An idle microphone that is connected is `ok` in the readiness checklist: "Selected. It opens when a session starts." (FR-PRO-003).

## Capabilities

### Modified Capabilities

- `capture`: FR-CAP-009.
- `nfr-performance`: NFR-PERF-006.
- `profiles`: FR-PRO-003.

## Impact

- Station: `audio.rs`, `main.rs` (input loop), `readiness_api.rs`. Web: `readiness.ts`, `deviceBanners.ts`, `i18n.ts`.
- API: `GET /api/v1/audio` has `stopped_by_user`. The microphone item of the readiness has `running`, `present` and `stopped_by_user`.
- docs/21 A-RDY-6 records the default: the microphone opens with the session, not at the start of the station.
