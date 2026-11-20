# Design

## Context

See `proposal.md` for the reason.

Current state:

- `GET /api/v1/sessions/{id}/episodes` returns the episode rows with `metrics` for stored non-shot episodes (`history::query::episode_metrics`).
- `LiveTrace::load_recorded(points, shot_us)` loads a recorded shot. It needs a shot time. `time_color` and the renderers accept a trace without a shot (`shot_t_us = None`), as in live tracking.
- `recordedShot.ts` loads a shot into a WASM `LiveTrace` and gives the `TargetView` renderers.

## Goals / Non-Goals

**Goals:**

- The episode replay uses the same model, renderers and transport as a shot replay.

**Non-Goals:**

- A shot-like analysis of an episode (lanes, shift curve).

## Decisions

1. **Core loader.** `LiveTrace::load_recorded_episode(points)` shares the checks and the loading of `load_recorded` through a private function with `shot: Option<i64>`. The episode trace is finished and has no shot. WASM: `load_episode_json(points_json)`.

2. **Episode route.** `GET /api/v1/history/sessions/{id}/episodes/{number}` reads the episode row, refuses a shot episode or an episode without samples (404), reads the samples with `aim::read_points(start, end)`, and adds the metrics of `episode_metrics` with the stored metric settings. Access: read, as the shot detail.

3. **Web.** `web/src/recordedEpisode.ts` has `useRecordedEpisode(sessionId, number, target)`, the twin of `useRecordedShot`. `web/src/EpisodeList.tsx` shows the panel from `GET /api/v1/sessions/{id}/episodes` (non-shot, stored rows only), with a Replay button per row. History keeps `episodeNumber` in state: selecting an episode clears the shot, and selecting a shot clears the episode. With an episode, `TargetView` gets the episode model renderers and no shots.

4. **No new ADR.**

## Risks / Trade-offs

- [History grows] → The episode list is its own component. The History wiring is a few lines.

## Migration Plan

None.
