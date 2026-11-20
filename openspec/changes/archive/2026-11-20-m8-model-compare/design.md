# Design

## Context

See `proposal.md` for the reason.

- `t_shot = t_onset + av_offset_us + shot_delay_us[fire_mode]` (docs/09 §6.1). Shot rows keep `t_onset_us` and `source`; the snapshot keeps `fire_mode`. The session settings keep `shot.delay_us`.
- `history::recompute::rederive` rescores the shots from their positions, derives totals and metrics again and adds a rescore audit entry per changed shot.
- `oosst_core::live::position_at(points, t_us)` interpolates the aim of a trace at a time.
- `scope_curves_json` gives the scope curves of a set of traces (`m8-scope-graphs`).

## Goals / Non-Goals

**Goals:**

- The delay job reuses the recompute job for scores, totals, metrics and audit.

## Decisions

1. **Delay job.** `history::delay::run(connection, id, delay_us)` in one transaction: refuse an active session (`correction::ended_session`); the old delay is `snapshot.shot_delay_us`, else the stored `shot.delay_us` of the session fire mode, else 0; delta = new − old. For each shot with `source` = `audio` and a `t_onset_us`: the new time is `t_us + delta`; the position is `position_at` over the shot's stored samples; without a position the shot is skipped. The job writes the snapshot (`exclusion::save`), then calls `recompute::rederive` with the stored control time. The answer is `{delay_us, moved, skipped, recompute}`.

2. **Route.** `POST /api/v1/sessions/{id}/shot-delay` with `{delay_us}` (−20 000 to 20 000, the `shot.delay_us` range). Owner access, like recompute. 404 unknown, 409 active, 400 range.

3. **Model in the scope graphs panel.** A "Model" select lists the other saved sessions (`GET /api/v1/history/sessions`). For the selected model, the panel reads its detail (`GET /api/v1/history/sessions/{id}`), its valid shots and their traces (the traces route), and calls `scope_curves_json`. The model series is drawn dashed with the model title in the legend.

4. **History control.** The session header gets a number input "Shot delay (µs)" with the stored value and an Apply button, for the owner role (`CONTROL_COMMANDS.historyShotDelay` = `session.discard`, an owner command). After the answer, History reads the session again.

5. **No new ADR.**

## Risks / Trade-offs

- [A wrong delay moves shots out of the stored follow-through] → The job uses only stored samples; a shot without a sample at the new time is skipped and listed.

## Migration Plan

`shot_delay_us` is a new optional snapshot field. Older snapshots have none; the stored settings give the old delay.
