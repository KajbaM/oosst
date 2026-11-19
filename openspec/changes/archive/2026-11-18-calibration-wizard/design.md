## Context

Core functions exist: orientation transform and inverse, `roll_from_horizontal_sweep`, `vertical_sweep_ok`, `tap_test` (median and MAD), MPI zero, and scale from the black diameter. The station has REST routes for scale and zero only. The simulator refuses `orientation.rotate` other than 0 and draws no ring numbers.

## Goals / Non-Goals

**Goals:**
- Each step runs against the simulator in tests and in E2E.
- Each step result is a calibration version with the matching reason.

**Non-Goals:**
- Live-fire hole detection (M10).
- Lens calibration.

## Decisions

1. **One wizard state machine in the core.** Steps, transitions and acceptance rules are pure functions of samples, sound events and time (rule A1, A2). The station feeds inputs and stores results. The UI shows state. Alternative: wizard logic in the web UI. Rejected by rule A2.
2. **The wizard runs inside a session (decided 2026-11-11).** The session actor owns the wizard and feeds it the camera samples and sound events of the session (A5). Starting the wizard with no active session creates a session from the bundled `quick_zero_then_free` preset, whose first phase is a calibration phase. Starting it during a session puts the session into a calibration phase. Shots in a calibration phase have kind `calibration` and are excluded from results. A wizard result is a version with reason `wizard`; during a session it applies from the current time ("from now"), and the session records the version event, so earlier samples keep their version.
   - Simulator mode: wizard versions are stored only when the station library is not the user's default library (tests and e2e use a temporary library). With the default library in simulator mode the wizard shows the result and states that it is not stored.
3. **Video onset per tap uses per-frame samples.** It uses the frame time from `vision-station-wiring` and linear interpolation between bracketing frames (docs/09 §6.2).
4. **Simulator scenarios cover each step.** Add scripted sweep, tap and calibration-shot scenarios with known truth values. Tests compare wizard results against the truth values.

## Risks / Trade-offs

- [The tap test needs accurate frame times] → Run this change after `vision-station-wiring`. Test with simulated jitter.
- [MPI zero shots inside a running session] → Use a calibration phase. The engine already supports phases.
- [Wizard scope grows] → Keep the image-quality step as a placeholder screen in this change.

## Migration Plan

No data migration. Versions use the tables from `calibration-versions`.
