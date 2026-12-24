## Why

The project owner asked for optimization (2026-12-24). In the Live view, the script time of the browser was 280 ms for each second, also with an empty trace. The profile showed the cause: for each drawn frame, the core checks four display settings against the settings schema, and each check generated the complete schema of all settings again. One frame took 3.7 ms for this check. A tablet with a slower processor used nearly all its time for it.

## What Changes

- The core generates the settings schema once. Each check then reads the same schema and copies nothing.

Measured with the simulated shooter in Chromium on the development computer, for each second of the view:

| View | Main thread before | Main thread after |
|---|---|---|
| Live | 333 ms | 135 ms |
| Live, processor 4 times slower | 923 ms | 510 ms |
| Coach | 328 ms | 143 ms |
| History with a replay | 294 ms | 181 ms |

2000 checks took 7.65 s before and 3 ms after (debug build).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-005, a scenario for the check of the display settings.

## Impact

- `oosst-core`: `settings/mod.rs` and `settings/validate.rs`. No change of the settings, the schema or the messages. The station also checks single settings faster.
