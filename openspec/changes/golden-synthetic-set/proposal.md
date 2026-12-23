# Proposal: golden-synthetic-set

## Why

docs/19 §3.4 asks for six golden datasets before release 1.0. Only the first one exists. The replay gate then does not protect the detection of a partial target, the spike filter, the gaps from lost frames and the rejection of other sounds in the complete station.

## What Changes

- Two synthetic datasets: `synthetic_ap10_edge` (partial target at the frame edge, spikes, lost frames) and `synthetic_ap10_neighbour` (neighbour shots and handling noise).
- Their scenarios in `testdata/scenarios/`.
- A new scenario field `camera.spikes` for single wrong frames.

## Capabilities

### Modified Capabilities

- `simulator`: FR-SIM-001.
- `data-storage`: FR-DATA-009.

## Impact

- Core simulator: `scenario.rs`, `render.rs`. A scenario without `camera.spikes` gives the same frames as before.
- `cargo xtask golden` replays three datasets, so it takes about 1 minute longer.
- The repository gets 13 MB of test data.
- The datasets 4 to 6 of docs/19 §3.4 need real devices.
