# Design

## Context

See `proposal.md` for the reason.

- `GET /api/v1/history/sessions` lists up to 500 sessions with the group analysis of their valid shots (`series_tenths`, `mean_radius_mm`). It has no shooter or fire mode.
- `shot_metric(shot_id, key, value)` keeps the stored metric values of each shot.
- The History library has the scope group (`historyScope.ts`, view setting `history.scope`).
- `GET /api/v1/shooters` lists the shooters.

## Goals / Non-Goals

**Goals:**

- Date grouping, bests and volume in the core (A2), so the PDF report and later views use the same rules.

## Decisions

1. **Progress route.** `GET /api/v1/history/progress` reads the same sessions as the list (not discarded, at most 500, newest first). Each entry: `id`, `title`, `date` (the UTC day of `started_utc`), `shooter_id`, `discipline_id`, `preset_id`, `preset_name`, `fire_mode`, `shots`, `total_tenths`, `average_tenths`, `series_tenths`, `mean_radius_mm`, `complete` (all phases ended), and `metrics` (`avg(value)` per key from `shot_metric` of the valid shots). Read access.

2. **Core progress module.** `progress::group(points: [{date, value}], grouping) -> [{start, n, mean}]` with the groupings `session` (one point per entry, in date order), `week` (ISO week from Monday) and `month`. Dates are `YYYY-MM-DD` and the core uses civil-day arithmetic. `progress::personal_bests(entries) -> [{discipline_id, preset_id, best_total, best_series, best_average_10}]`, each with the value and the session id and date; "best average per 10 shots" is total / shots × 10 of a session with at least 10 shots; the best total uses only complete sessions. `progress::training_volume(entries, today, weeks) -> {days: [{date, shots}], dry_pct, live_pct}` over the last `weeks` weeks; `dry` counts `fire_mode` = `dry`, live counts `air` and `cartridge`.

3. **Shooter filter.** The scope group gets "Shooter" (from `GET /api/v1/shooters`, only shooters with listed sessions). The value is a new field of the `history.scope` view setting; old stored values without it decode as "All shooters".

4. **Progress panel.** In the History library, under the session list: a progress chart (value select: average score, total, mean radius, or any metric; grouping select), the personal bests table and a 26-week calendar grid (a cell per day, shade by shots). It uses the sessions that pass the History filters.

5. **No new ADR.**

## Risks / Trade-offs

- [The metric means come from the stored values] → A session saved before a metric existed has no mean for it; the chart leaves out such sessions.

## Migration Plan

None. New fields and a new route.
