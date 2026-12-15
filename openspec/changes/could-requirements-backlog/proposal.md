## Why
Six requirements with priority C (Could) are not built. They were part of the milestone umbrella changes of M8 and M9. An umbrella change holds only acceptance tasks and id lists (`spec-consolidation` task 2.3). This change holds the six requirements until the project owner decides each one.

## What Changes
- Move these ADDED requirements from `m8-analytics-history-exports-tools` and `m9-hardening-release` into this change, without a change of text:
  - FR-CAL-008 Optional radial lens-distortion correction (docs/10 §4.4 does not define the lens calibration step).
  - FR-DET-004 D4 detector (scope decision; needs accuracy criteria).
  - FR-PAR-020 Experimental scores (scope decision).
  - FR-SCO-007 Hit/miss evaluation for finals modes (docs/12 §5: not required for v1).
  - FR-SHOT-014 Live-fire A/V drift monitor (needs live-fire recoil data).
  - FR-NET-007 Optional self-signed HTTPS (not built; `network.https` is a known gap).
- No code changes.
- Owner decisions (2026-12-15, task 1.1): FR-SCO-007 stays here. FR-SHOT-014 moved to `m10-hole-detection`. FR-PAR-020, FR-CAL-008, FR-DET-004 and FR-NET-007 moved to `remove-could-requirements` (docs/21 §12).

## Impact
Capabilities: calibration, detection, analysis-parity, scoring, shot-detection, network. The main specs do not change until the owner decides a requirement and a feature change builds it.
