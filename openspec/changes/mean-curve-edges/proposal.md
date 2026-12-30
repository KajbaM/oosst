# No false jumps at the ends of a mean curve

## Why

The scope graphs of History show the mean of all shots of the scope. The traces of the shots do not start and end at the same time. At the ends of the window, some shots have no sample, and the curve then jumps to the mean of the other shots. In a demo with seven shots, the mean distance changed by some millimetres in the first and in the last 30 ms. A shooter can read this as a movement of the gun, but no shot has it.

## What Changes

- A mean curve and the mean shift curve have no value where fewer than half of the shots have a sample.
- The first and the last sample of a trace are valid for one gap limit (2.5 sample periods) outside of the trace, so a trace that ends one frame early stays in the mean.

## Capabilities

### Modified Capabilities

- `analysis-parity`: FR-PAR-005.

## Impact

`crates/oosst-core/src/metrics/scope.rs`. The graphs Distance, Coordination, Shift and Speed, and the curves of a model session. No stored data changes.
