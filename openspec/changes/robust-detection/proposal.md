# Proposal: robust-detection

## Why

The project owner reported on 2026-12-22 that the recommended cascade mode decreases the confidence very much, that the size warning for a disc of 339 px is wrong, and that some settings tabs are empty in the simple mode. The owner wants defaults that give robust tracking.

Measurements with synthetic discs (paper 200, black 25, blur σ 1 px, noise σ 4) show the causes:

| Case | D1 only: confidence, error | Cascade before: confidence, error |
|---|---|---|
| Locked radius 1 % too large, r 79 px | 0.96, 0.01 px | 0.26, 0.98 px |
| Locked radius 5 % too large, r 150 px | 0.81, 0.00 px | 0.40, 0.00 px |
| Camera tilt 10°, r 150 px | 1.00, 0.01 px | 0.50, 0.01 px |
| Paper 70, black 40 | 0.50, 0.01 px | 0.25, 0.01 px |
| r 170 px at 640 px, no locked scale | no detection | 0.97, 0.00 px (D3) |

- With a locked scale, D2 held the locked radius. Its tolerance was 0.51 px at 640 px. A small change of the distance made the fit fail or moved the centre. In a session of the owner, the locked radius was 66.8 px and the median real radius was 79.3 px.
- The tolerance and the confidence did not scale with the disc size, so a large disc got a lower confidence.
- When D2 failed, the cascade cut the D1 confidence by half, below the gate.

## What Changes

- D2 measures the radius of a disc with enough visible edge. It holds the locked radius only for a partial disc.
- The D2 tolerance and confidence scale with the disc radius. The cascade keeps the D1 centre when a less confident D2 moves it.
- The size score accepts a radius error of 10 % without a loss.
- New defaults: `d1.r_max_pct` 45 (was 25), `d2.min_gradient` 4 (was 8), `gate.radius_pct` 20 (was 8), `gate.jump_pct` 3 (was 0.5).
- The size warning has only a minimum of 60 px. The lens calculator has no upper limit except the image width.
- The confidence warnings use `gate.min_confidence`, not a fixed 0.5.
- The simple mode shows no tab for a settings group without visible content.

## Capabilities

### Modified Capabilities

- `detection`: FR-DET-001, FR-DET-002, FR-DET-005, FR-DET-006, FR-DET-008.
- `nfr-accuracy`: NFR-ACC-003 has no upper size limit.
- `tools`: FR-TOOL-004.
- `ui-general`: FR-UI-008.

## Impact

- `crates/oosst-core/src/vision/`, `settings/detection.rs`, `geometry/reduced.rs`, `wizard/scale.rs`; `crates/oosst-station/src/camera*`; `web/src/`; docs 06, 08, 10, 13, 17 and appendix A; user guide.
- A value that the user changed stays. "Reset defaults" gives the new values.
- A replay of a stored session keeps its stored detections (A9).
