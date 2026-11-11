# M0–M6 open gaps

This file lists the M0–M6 gaps that no OpenSpec change covers yet. Status was checked against the code on 2026-11-09. Evidence from before the migration stays in `oosst-spec/docs/traceability.md`.

## Gaps covered by changes

| Change | Requirement ids |
| --- | --- |
| `vision-station-wiring` | FR-CAP-003, FR-CAP-004, FR-DET-009, FR-DET-010, FR-DET-012, FR-TRK-001, FR-SET-004 |
| `calibration-versions` | FR-CAL-001, FR-CAL-011, FR-CAL-012, FR-CAL-014, FR-CAL-015, FR-DATA-001, FR-DATA-007 |
| `calibration-wizard` | FR-CAL-002, FR-CAL-004, FR-CAL-005, FR-CAL-006, FR-CAL-007, FR-CAL-010, FR-SIM-001 |
| `profiles-and-session-setup` | FR-PRO-001, FR-PRO-002, FR-CAP-007, FR-SES-001, FR-SCO-006, FR-SHOT-004 |
| `runtime-and-storage-gaps` | FR-NET-002, FR-NET-005, FR-DATA-003, FR-SHOT-008, FR-SES-005, FR-EXT-002, NFR-MAIN-003, NFR-INST-002 |
| `live-ui-polish` | FR-LIVE-001, FR-LIVE-002, FR-PAR-002, FR-PAR-003, FR-SHOT-013, FR-SES-004, FR-MET-004, FR-SIM-003, FR-UI-003, FR-UI-005, FR-REP-001, FR-SET-001 |

## Gaps that need hardware

Do these items on real devices or on the reference laptop. The simulator cannot close them.

- FR-CAP-001, FR-CAP-005: Windows enumeration and KS controls (deferred, Q-PLAT-2).
- FR-CAP-002: MJPEG bandwidth estimate and the ENOSPC path on a real camera.
- FR-CAP-008, NFR-REL-003: unplug tests with the WN camera and microphone (Q-CAP-3, Q-CAP-4).
- FR-CAP-009: detect a stream that PipeWire moves to another source.
- FR-CAP-010: 5 ms audio clock residual on hardware.
- FR-DET-001, FR-DET-005: validation on real frames and MJPEG, and on a recorded real-camera dataset.
- FR-SHOT-006: NFR-LAT-004 latency measurement.
- NFR-ACC-001: golden datasets from real devices.
- NFR-PERF-001: 250 fps for 10 minutes on the reference laptop.
- NFR-PERF-002: vision time per frame. Not met (marginal) on the development machine.
- NFR-PERF-005: render time on the reference laptop and a 2019 tablet.
- NFR-REL-001: power-cut test.

## Gaps found during implementation

These items have no change yet.

- FR-CAP-002: the fallback camera mode is MJPG 640x480 at 30 fps. A camera without a 30 fps mode (the WN Camera VGA has only 100 fps) fails to open. Pick a supported mode instead.
- FR-CAP-003: the station does not report the difference between arrival time and frame time. Add its mean and maximum to diagnostics, so the hardware check can measure it.
- A9, FR-DATA-003: `aim.v1` storage writes only valid trace points. Store one record per processed frame, with the reject flags (docs/16 §5). Raw pixels of the stored samples are kept since `calibration-versions` group 4.

## Gaps moved to later milestones

- NFR-DATA-002: `.oosst` file version checks. The `.oosst` format is M8 (FR-DATA-004, FR-DATA-005).
- FR-PAR-001: session timeline transport for persisted replay (M8, FR-REP-003).
- FR-REP-001: compare tools (M8, FR-HIST-005).
- FR-UI-003: Ctrl+P for the PDF report (M8).
- FR-UI-001, FR-UI-004, FR-COACH-003: role badge, pairing toasts, coach grid (M7).
- FR-MOD-001, FR-MET-001: mode UI and metric options (M7, M8).

## Gaps closed before migration

The code closes these items. Their traceability rows are out of date.

- FR-DET-001: the station uses D1 (`camera/platform.rs`).
- FR-DET-007, FR-DET-008: the station runs the core tracker and gates.
- FR-TRK-002: episodes are stored in the `episode` table.
- FR-CAP-003 (core part): frames pass through the core timestamp repair.

## Unclear

- FR-SCO-010: "full display and scope modes" is not precise enough to test. `live-ui-polish` adds a `docs/21` entry.

## Flaky tests

- E2E FR-UI-002 (`web/e2e/ui.spec.ts:211`) fails in about 1 of 6 runs with "Target page, context or browser has been closed", also with one worker, in about 550 ms and with no source line. It did not fail in 45 runs with tracing on. When it fails, the `equipment-switch` Playwright project does not run, because it depends on `shared-station`. Suspect: the mocked WebSocket (`page.routeWebSocket`) during `page.reload()`.
- `nfr_rel_003_camera_and_microphone_disconnects_are_detected_and_recovered` (`crates/oosst-station/tests/device_recovery.rs:166`) fails at random under `cargo xtask ci`: `audio.running` is still true when `audio.link.status` is already `lost`. It passed 10 of 10 runs alone. The two fields are not updated in one step.
