## Context

`LiveTrace` (core) runs in the station, where it decides if a shot belongs to the trace, and in each browser, where it draws the trace. After a shot and its post-shot window (1.5 s), the trace is held until the aim leaves the canvas for `trace.outside_hold_ms`. The project owner asked for this rule on 2026-11-03: it prevents a second shot from the sounds after a shot.

The episode tracker of the station already accepts several shots in one episode (FR-TRK-004, "Consecutive shots").

## Goals / Non-Goals

**Goals:** complete series of all bundled 25 m presets; the same rule in the station and in the browser; no change for precision shooting.

**Non-Goals:** several shots without a target exit in free training; a new trace for each shot of a series.

## Decisions

### D1: One trace for the series, not one trace for each shot
The shooter aims one time and fires 5 shots, so the series is one aiming episode. The samples of the follow-through of a shot are also the approach of the next shot. With one trace, each sample has one place in the stored stream. A new trace for each shot would cut the follow-through, or store samples two times, because the decision of a shot comes 60 to 110 ms after the shot.

### D2: The window decides, not the preset
A window is rapid fire when it has 2 or more shots and at most `trace.rapid_fire_shot_s` for each shot. Thus the presets of the user work without a new field. The bundled windows are far from the limit: 0.8 to 4 s for each shot in rapid fire, 30 and 48 s in precision series.

### D3: An end time, not a flag
The station sends the end time with the shot (`more_shots_until_us`). The browser needs no second message at the end of the window. The time contains 300 ms for the decision of a shot at the end of the window.

### D4: Metrics start after the previous shot
Without this limit, the aiming time of the fifth shot starts at the first shot, and the recoil of the previous shot is in the hold values. The limit is in the core metric function, so live values, History and the recompute are equal.

## Risks / Trade-offs

- A noise of the gun in a rapid-fire window can become a shot → the refractory time of the sound (500 ms) and the gates of the sound still apply. The user can delete the shot. The setting 0 brings the old rule back.
- The follow-through value of a shot can contain the next shot → documented in docs/11 §2.1. Recoil already marks these values.
