## Why

A review of the changes of 2026-12-27 found wrong values:

- The statistics compare each series with the default size of 10 shots. So each full series of a 25 m preset (5 shots) shows as "partial", and the share image never has the fact "best series" for such a session.
- The running series has a low total because it is not full, so the statistics mark it as the worst series.
- The share image cuts the picture of the target at the top and at the bottom. A shot at 12 or 6 o'clock can be outside the image.
- The share image counts a ten that counts 0 in the result (policy `zero`).
- The session bar shows "SIGHTERS" after the end of a free training session, because the switch stays on.
- The graph "Intervals" shows decimal scores in the integer mode.
- The noise after an accepted trigger can become a tap of the next wizard step or a calibration shot (corrected in the open change `trigger-accept`).

## What Changes

- Each shot has the optional field `series_size`: the size of a full series in its phase. The station reads it from the stored preset for an older session. The statistics use it for `complete`.
- The worst series is a complete series.
- The share image fits the picture into the shorter side of its panel, and counts tens with the counted values.
- The badge "SIGHTERS" shows while the next shot is a sighter. The switch shows only in a phase that has it.
- The graph "Intervals" follows the switch Decimal | Integer (FR-SCO-010).

## Capabilities

### Modified Capabilities
- `sessions`: a complete series has the size of its phase (FR-SES-007).
- `replay`: the picture, the best series and the tens of the share image (FR-REP-010).

## Impact

- Core: `session_stats.rs`, `highlights.rs`, `wizard/mod.rs`.
- Station: `ShotView.series_size` in the snapshot, the shot messages and the History detail. It is optional, so the schema versions do not change.
- Web: the session bar, the scope graphs and the share image.
