# Proposal: preset-limits

## Why

The validator had no upper limit for the counts and the times of a preset. The station and the preset editor build the full schedule of a preset. A typo such as 4000000000 windows used all the memory of the station. The settings also accepted a smallest disc radius above the largest one. The detector then refused each disc, without a message.

## What Changes

- The core refuses more than 100 phases, 1000 windows in a phase, 1000 shots in a window, 100 signals in a phase, and times above 24 h. Each problem names its field. `preset.v1.schema.json` has the same limits.
- The settings refuse a patch that puts `d1.r_min_pct` above `d1.r_max_pct`.

## Capabilities

### Modified Capabilities

- `modes`: FR-MOD-005.
- `settings`: FR-SET-001.

## Impact

- `oosst-core`: `session/preset.rs`, `session/validate.rs`, `settings/mod.rs`. `schemas/preset.v1.schema.json`.
- A stored custom preset above a limit does not start. The Presets page shows the reason.
- `docs/design/12` §6 and appendix A.
