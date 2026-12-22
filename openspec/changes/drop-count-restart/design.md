# Design

## Context

`CameraSettingsStore::start_performance` makes new `PipelineCounters` for each start of the camera pipeline. A reconnect of the camera is a new start. The soak test reads `pipeline_drops` at the end of the run, after the reconnect of the scenario at 120 s.

## Goals / Non-Goals

**Goals:**

- The soak sees each pipeline drop of the run, also the drops before a reconnect.

**Non-Goals:**

- Change the meaning of `pipeline_drops`, of the `perf` channel or of the session stream `sys.perf.v1`. The session stream already counts the drops over a restart.
- Show the new count in the UI.

## Decisions

### D1: A separate count since the station start

The new counters of a start get the drops of the earlier counters of the same camera in `pipeline_drops_before`. The field `pipeline_drops_since_station_start` is `pipeline_drops_before` + `pipeline_drops`.

Alternative: the soak test adds the values of its 30 s samples. Rejected: the drops between the last sample and the reconnect stay invisible.

Alternative: `pipeline_drops` does not go back to zero. Rejected: the UI shows `pipeline_drops` as a rate of `captured`, which goes back to zero.

### D2: The soak fails without the field

The soak reads the field with `expect`. A station without the field makes the soak fail, so a later change cannot remove the check without a failure.

## Risks / Trade-offs

- The old capture thread can count one more drop after the new start reads its count. The new count then misses this drop. The camera closes before it opens again, so this case does not occur in the soak.
- The open changes `ci-release-process` and `session-shots-from-rows` also modify NFR-REL-002 (and the first also NFR-PERF-001) with the old field. Their archive must keep `pipeline_drops_since_station_start`.
