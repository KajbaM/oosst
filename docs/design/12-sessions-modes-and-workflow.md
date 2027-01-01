# 12 — Sessions, Modes and Workflow

This document defines the session lifecycle, phases and series, shot classification, timed modes and drills, and the built-in mode presets. Presets are data (`data/presets/*.json`, schema `oosst.preset.v1`). Users can copy and edit them.

Rules data is from the ISSF Rule Book, Edition 2025 (effective 19 October 2026): rules 6.11 (competition procedures), 6.17 (finals), and 8.7/8.11 (pistol events).

---

## 1. Concepts

| Term | Meaning |
|---|---|
| **Session** | One training or competition-simulation run by one shooter with one equipment profile and one target. **A session never starts automatically**; the user starts it from the New session dialog. |
| **Phase** | A stage of the session with its own rules: preparation, sighting, match, final stage, timed series, free training, calibration, break. A session runs its phases in order. |
| **Series** | A group of shots for display and totals (for example 10 shots, or 5 in 25 m events). Phases or a fixed series size define the boundaries. |
| **Shot kind** | `match`, `sighter`, `practice` (free training) or `calibration`. Derived from the phase; can be changed later (with an audit entry). |
| **Shot status** | `valid`, `deleted` (undo/delete; recoverable), `unscored` (no position), `excluded` (user-excluded from statistics). Separately, the flag **`out_of_window`** marks shots fired outside an allowed timing window; its effect is set by the phase policy (§3.1). |
| **Episode** | One continuous aiming period (`08-vision-pipeline.md` §7). It ends with a shot or without one ("aimed, not fired"). |

## 2. Session lifecycle

```
                 session.new                    first phase starts (auto or "Start")
  [no session] ─────────────▶ CREATED ─────────────────────────────────▶ RUNNING ◀──┐
                                 │ cancel                                  │  │       │ resume
                                 ▼                                         │  └──▶ PAUSED
                              (deleted)                       session.end │ / last phase complete (auto_end)
                                                                           ▼
                                                     ENDED ──(discard + confirm)──▶ deleted
  on startup: RUNNING/PAUSED from a crash ──▶ RECOVERED (shown as ended, flagged)
```

- **CREATED:** settings are fixed and the calibration check runs. The first phase starts automatically (`start: auto`) or when the shooter presses **Start** (`start: manual`). Match presets wait for Start.
- **RUNNING:** shots are accepted according to the active phase.
- **PAUSED:**
  - No shots are accepted; sounds are logged with reason `paused`.
  - The session's active time stops.
  - Phase timers stop when `pause_stops_timer = true`. This is the default for every preset. When a timed **match** phase is paused, the summary marks it "paused, not ISSF-conform".
- **ENDED:** everything has already been persisted continuously. **Discard** deletes the session permanently after a confirmation. A 10-second undo toast is shown before the deletion commits.
- The session timer shows active time, excluding pauses.
- **Preview mode** (FR-PAR-008) is a toggle available in CREATED and RUNNING. Tracking, the trace display and episodes run normally, but **no shots are registered**: sounds are logged with reason `preview`, and timers keep running. Typical uses are camera and lighting setup, hold practice, and demonstrations. Episodes recorded in preview mode are stored as non-shot episodes with the flag `preview`. The preview at the shot time counts, not the preview at the decision (Q-SES-3, *2026-12-25*).

## 3. Phases

### 3.1 Phase definition (`oosst.preset.v1` → `phases[]`)

| Field | Type | Meaning |
|---|---|---|
| `kind` | enum | `free`, `calibration`, `preparation`, `sighting`, `preparation_sighting`, `match`, `timed_series`, `duel`, `final_stage`, `break` |
| `label` | string | Shown in the top bar |
| `duration_s` | number? | Phase time limit (null = unlimited) |
| `max_shots` | int? | The phase completes when this many shots of its kind are valid |
| `series_size` | int? | Display and totals grouping |
| `shot_kind` | enum | Kind assigned to shots in this phase |
| `accept_shots` | bool | `false` for pure preparation (dry handling): sounds are logged and ignored |
| `windows` | object? | For `timed_series` / `duel` / `final_stage` (§3.2) |
| `end_when` | string[] | Any of `time`, `shots`, `manual` |
| `out_of_window_policy` | enum | `flag` (**training default**): the shot is valid, counts with its real score, and is marked. `zero` (ISSF behaviour): the shot is valid and shown with its real score, but counts as 0 in totals (`counted_tenths = counted_int = 0`). `reject`: no shot is created; the sound event is rejected with reason `out_of_window`. |
| `target_id` | id? | Target face for this phase. Default: the session target. The session's initial target defaults to the **first phase's** `target_id` (no swap before the first phase). When a later phase's target differs from the previous phase, the station inserts a **target-swap break** (§3.4). |
| `signals` | array | Voice, beep and light cues (§3.3) |

### 3.2 Window types

| Type | Parameters | Behaviour |
|---|---|---|
| `series` | `count`, `shots`, `ready_s`, `attention_delay_s`, `open_s`, `between_s` | Repeats `count` times: "READY", wait `ready_s`, "ATTENTION", wait `attention_delay_s`, **window opens** (green or "target faces") for `open_s`, then closes (red). Shots inside the window are valid; others follow `out_of_window_policy`. Then `between_s` until the next series. |
| `duel` | `series`, `shots_per_series`, `hidden_s` (7.0), `visible_s` (3.0), `ready_s`, `attention_delay_s`, `between_series_s` | Each series: "READY" → "ATTENTION" → 5 cycles of hidden 7 s and visible 3 s. **One shot per visible window.** A second shot in the same window is out of window. |
| `final_series` | `stages[]` (each `{shots, time_s}`), `load_to_start_s` (5), `between_s`, optional `elimination_after_shots[]` | For each stage: "LOAD" → +`load_to_start_s` → "START" → `time_s` → "STOP" → `between_s`. The 10 m finals use 2 × {5 shots, 250 s}, then 14 × {1 shot, 50 s}. The elimination points are informative markers (no opponents). |

The following fields may be given as `{"random": [min_s, max_s]}`: `series.ready_s`, `series.attention_delay_s`, `series.open_s`, `series.between_s`, `duel.ready_s`, `duel.attention_delay_s` and `duel.between_series_s`. All other durations are fixed numbers: phase `duration_s`, `duel.hidden_s`, `duel.visible_s` and all `final_series` fields. The station draws a uniform value per occurrence (seeded PRNG, `14` §1) and records it in the session.

**Windowed-phase rules:**
- **Implicit cues.** Each window type emits its standard cues automatically, so presets do not list them in `signals`:
  - `series`: voice `ready` at series start, voice `attention` when `ready_s` ends, light green and beep `short` at window open, light red at window close.
  - `duel`: voice `ready`, then voice `attention`, then per cycle light red (hidden) and light green (visible).
  - `final_series`: voice `load`, voice `start` at window open, voice `stop` at window close.
- **End and quota.** In phases with `windows`, `end_when: time` means "the window schedule has completed", and `duration_s` must be null. The phase's shot quota is `max_shots`, or the sum of the windows' shot counts if `max_shots` is null.
- **Extra shots.** Shots beyond a window's shot count, and shots while no window is open, are out-of-window shots, handled by the policy.

The preset `discipline` field accepts an exact discipline id, a list of ids, a prefix wildcard (for example `10m_*`), or `*` for any discipline. `shot_kind` may be `null` when `accept_shots` is false.

### 3.3 Signals
- A signal is `{at, offset_s, type, value}`.
  - `at` is one of `phase_start`, `phase_end` (negative offsets count down to the end), `window_open`, `window_close` or `series_start`.
  - `type` is `voice`, `beep` or `light`.
  - `value` is a voice clip id, a beep pattern or a light colour.
- **Voice:** prerecorded clips ("Load", "Start", "Stop", "Ready", "Attention", "Preparation time begins", "Sighting time", "Match begins", "Thirty seconds") are shipped with the UI. Speech synthesis is the fallback.
- **Light:** a full-window frame in green or red, plus a large text label.
- Signals play on the **shooter display client** by default. Each client can choose: play, mute, or visual only.
  - *Refined 2026-11-15 (FR-NET-003, FR-MOD-004).* The default choice of a client comes from `display.signals`. A value other than null applies to each client. The value null (the schema default) gives `play` on the station computer (the `owner` client) and `visual` on a paired `coach` or `viewer` client. The client takes its role from `welcome.data.role` (`17` §3.2). Each client can change its choice in the view setting `live.signals` (`13` §1.1). The web client derives the default in `web/src/signalChoice.ts` from the schema, so the default is defined once (A3).
- **Voice clip ids** (English text). The repository ships the clips, or generates them with text-to-speech at build time. If a clip is missing, speech synthesis is used at runtime. *Implementation (ADR-015):* the product ships no recorded clips; each voice cue uses the speech synthesis of the browser, with the text of the catalogue key `signals.voice.<clip id>`:

  | Clip id | Text |
  |---|---|
  | `load` | "Load" |
  | `start` | "Start" |
  | `stop` | "Stop" |
  | `unload` | "Unload" |
  | `ready` | "Ready" |
  | `attention` | "Attention" |
  | `preparation_begins` | "Preparation time begins" |
  | `preparation_and_sighting_begins` | "Preparation and sighting time begins" |
  | `sighting_begins` | "Sighting time begins" |
  | `match_begins` | "Match begins" |
  | `ten_minutes` | "Ten minutes remaining" |
  | `five_minutes` | "Five minutes remaining" |
  | `one_minute` | "One minute remaining" |
  | `thirty_seconds` | "Thirty seconds" |
  | `change_target` | "Change target" |
  | `end_of_hold` | "End of hold" |

- **Beep pattern ids:** `short` (100 ms at 1 kHz), `long` (500 ms at 1 kHz), `double` (2 × 100 ms, 100 ms gap), `triple`.
  - *Refined 2026-11-17 (Q-MOD-13).* `triple` is 3 × 100 ms at 1 kHz with 100 ms gaps.
- *Refined 2026-11-17 (FR-MOD-004, ADR-015): client output.*
  - The client converts `signal.cue.t_us` to its clock with the ping/pong offset (`17` §3.9) and starts the output at that time. When a new clock sample moves the time by more than 2 ms before the cue time, the client schedules the cue again.
  - Beeps use Web Audio. The ±20 ms rule applies to the scheduled start of a beep and of a light frame. Speech synthesis has a start delay that the client cannot control, so voice cues have a lower accuracy.
  - *Added 2026-12-26 (`cue-hidden-page`):* a browser makes the timers of a hidden page up to 1 s late. So an event of the audio clock (`BeepPlayer.callAt`) starts a voice or light cue when it comes before the timer. This needs the sound to be on.
  - A light cue shows a frame in green or red around the window for 1 s.
  - A cue that comes before the first clock sample of the session waits for the sample. A cue that comes more than 500 ms after its time is not played, for example a replay after a reconnect.
  - The browser starts audio only after a user gesture. Until then, the live view shows "Turn on sound", and the client does not play beeps.
  - The client counts each cue that it does not play, with a reason, and the live view shows the count (A10).
  - *Implementation state (2026-11-17):* the web client plays beeps and light frames (`web/src/cueScheduler.ts`, `web/src/signalAudio.ts`). It speaks voice cues with speech synthesis at the cue time (`web/src/signalVoice.ts`). The text of a clip id comes from the message catalogue under `signals.voice.<clip id>` (FR-UI-005).
  - The live view shows the text of a voice cue as a large label for 2 s. Without speech synthesis, the client shows the label and counts the cue as not played (`no_voice`). A speech error is counted as `voice_failed`.
  - A light cue shows the frame and a label with its colour ("Green light" or "Red light").
  - The client applies its signal choice play, visual or mute (`13` §1.1).

### 3.4 Target-swap break
When a phase's `target_id` differs from the current target (for example the 25 m Pistol precision → rapid stage), the station does the following before the phase starts:
1. Inserts a `target_swap` break with voice `change_target`, asking the shooter to replace the target face.
2. Loads the calibration profile for (equipment, new target, distance).
3. Prompts a 1-second steady aim to **re-lock the scale**, because the reference diameter changes (500 mm vs 200 mm).
4. Continues when the shooter confirms (or with `timer.skip`).

Every shot stores its own `target_id`.

The station loads the targets of all phases before it creates the session. When it cannot load a target, it refuses the session with an error that names the target. While the session is open, the target library refuses a change or a delete of each of these targets.

*Implementation (2026-12-23, FR-MOD-008, FR-SCO-009, `history-target-swap`):* `session.target_json` has the face at the start of the session. At the first swap, the snapshot gets `faces`, a list of `{target_id, projectile_mm, target}`. It has the first face and each later face, with the effective projectile diameter and the target document. The history jobs, the shot metrics and the replay use the face of each shot. A session stored before this field gets a later face from the target library. When the library does not have the face, the shot keeps its stored score and metrics.

*Implementation state (2026-11-17, FR-MOD-008):*
- At the break, the session actor loads the calibration profile for (equipment, new target). It creates an empty profile when none exists, as `session.new` does. The profile has no distance yet (`distance_m` is null).
- The camera path follows the session target. From the first frame of the break, it uses the current version of the new profile.
- The snapshot has `target_swap {from, to, profile_id, scale}` while the break runs (`17` §3.4).
- `scale` is true in a simulator session, because the scale of the simulator applies. In a camera session, `scale` is true when the selected camera has a calibration for the new target.
- In a camera session, the swap dialog offers the wizard single step `scale_lock` inside the break (§3.5). The accepted result is a version with reason `wizard` that applies from now. *Changed 2026-12-24 (`wizard-without-scale`):* the step also runs when the camera has no scale for the new target. Its accept gives the camera this scale, and Confirm becomes available.
- Confirm (`target.confirm`) needs `scale`. Without it, the station refuses `target.confirm`, and `actions.target_confirm` is false.
- `timer.skip` always continues. Without `scale`, the station writes a warning `swap_without_scale` to the log and to the snapshot `warnings`, and it counts it in `swap_skips_without_scale` (A10).
- When the library does not store the profile of the new target, the break continues without `profile_id`. The station writes a warning `swap_profile_failed` to the log and to the snapshot `warnings`, and it counts it in `swap_profile_failures` (A10).
- The end-of-session summary names the target of a warning with the name of `GET /api/v1/targets`, as the New session dialog does.

### 3.5 Calibration phase of the calibration wizard
The calibration wizard (`10` §6, `13` §7.5) runs inside a camera session. The session actor owns the wizard and gives it the camera samples of the session.
- Without an active session, the wizard start creates a camera session from the `quick_zero_then_free` preset. The first phase of this preset is a calibration phase.
- During a session, the wizard start puts the session into a calibration phase. The engine ends the active free phase. Then it runs a calibration phase (`kind: calibration`, `shot_kind: calibration`, `end_when: [manual]`), and then a new run of the free phase. The engine adds this calibration phase to the phases of the session once.
- Only a free phase can change to a calibration phase. Match, sighting, timed and break phases refuse it (ISSF rules). The session must run: a paused or created session refuses the wizard.
- Exception (FR-MOD-008): in a `target_swap` break (§3.4), the wizard single step `scale_lock` runs without a calibration phase. The break stays. Other steps and the chained wizard are refused in the break. The step ends when the break ends.
- Shots in a calibration phase have kind `calibration`. They are not in the match or practice results.
- When the wizard stops, the calibration phase ends and the session continues with the next phase.
- The station sends a `signal.cue {type, value, t_us}` message on the `timer` channel ≥ 200 ms in advance (`17` §3.5). Each client schedules it on its own clock, using the ping/pong offset (`17` §3.8), so cues are synchronised within ±20 ms.

## 4. Shots, series and numbering
- **Numbering:**
  - Match shots are numbered 1…N in time order among `valid` match shots. Sighters are numbered S1…Sn. Practice shots are numbered 1…N within the session.
  - Deleted shots keep their row (shown with "show deleted") but take no number.
- **Series assignment:**
  - In **windowed phases** (`timed_series`, `duel`, `final_stage`) each window is one series: `series_index = window_index`.
  - Otherwise series are count-based: `series_index = floor((n−1)/series_size) + 1`, where n counts valid shots of the phase.
  - A series is full with the shot count of its window, or with `series_size` shots. A shot outside the window can come on top (*2026-12-27*).
  - A new phase starts a new series. The views add the phase to the name of a series when more than one phase has series of its kind. Series rows (`16` §4.3) are derived by the session actor.
- **Sighter toggle** in free training: a button or shortcut marks subsequent shots as sighters until it is switched off. The state at the shot time counts, also for a shot that the user promotes later (*2026-12-25*). This mirrors the electronic-target "sighting" switch. With `session.start_with_sighters` (default on), a session whose first phase is `free` starts with the toggle on (*2026-12-27*).
- **Undo** soft-deletes the last valid shot (any kind). It does not take an excluded shot (*2026-12-25*). **Restore** reverses it. **Delete** works on any shot. In a phase without windows, the shots above the quota of the phase are extra shots in time order, for example after a restore into a full match (Q-MOD-4, *2026-12-25*).
- **Exclude** (`shot.exclude`) sets the status `excluded` on a valid or unscored shot, with an audit entry. The shot keeps its row, its number and its series. It does not count in totals, scores or statistics. **Include** (`shot.include`) sets the status back to `valid` (or `unscored` without a position), with an audit entry. A deleted shot cannot be excluded. A restore after a delete gives `valid` or `unscored`. *Added 2026-11-12 (FR-SES-005).*
- **Kind changes** after the fact are allowed, with an audit entry, for example a sighter recorded as a match shot.
- **Per-shot rescoring** happens automatically on recalibration, scoring-model change or target change (target change only with an explicit confirmation; rarely needed).

## 5. Built-in presets

The data is in `data/presets/`. **Timing values follow ISSF; everything is editable.**

| Preset id | Phases (summary) | Totals |
|---|---|---|
| `free_training` | `free` (unlimited, series 10, sighter toggle) | Discipline default |
| `quick_zero_then_free` | `calibration` (5 shots, then MPI zero proposed, FR-CAL-018) → `free` | — |
| `issf_10m_ap_qualification` | `preparation_sighting` 15 min (unlimited sighters) → `match` 60 shots / 75 min (series of 10 for display), no sighters after match start | Integer |
| `issf_10m_ar_qualification` | As above | **Decimal** |
| `issf_10m_final` (AR/AP) | `preparation_sighting` 5 min → `final_stage`: 2 × 5 shots in 250 s each ("LOAD" +5 s "START" … "STOP") → `final_stage`: 14 × 1 shot in 50 s each. Elimination-point markers after shots 12, 14, …, 24 (informative; no opponents). | Decimal |
| `issf_25m_pistol_precision_stage` | `preparation` 3 min (no live shots) → `sighting` 1 series of 5 shots in 240 s → `timed_series` 6 × 5 shots in 240 s each | Integer |
| `issf_25m_pistol_rapid_stage` | `preparation` 3 min → `sighting` 1 duel series (5 shots) → `duel` 6 series × 5 shots (hidden 7.0 s / visible 3.0 s, ISSF rule 8.7.6.4) on the **rapid-fire target face** (`target_id`) | Integer |
| `issf_25m_pistol_full` | Precision stage (precision face) + target-swap break + rapid stage (rapid-fire face) | Integer |
| `issf_25m_rapid_fire_single_target` | Per stage (×2): `preparation` 3 min → `sighting` 5 shots in 8 s → `timed_series` 2 × 8 s, 2 × 6 s, 2 × 4 s (5 shots each). **Single-target simplification:** ISSF uses 5 targets per series; the camera sees one, so all 5 shots go to the same target. | Integer |
| `issf_25m_standard_pistol` | `preparation` 3 min → `sighting` 5 shots in 150 s (once) → `timed_series` 4 × 5 in 150 s → 4 × 5 in 20 s → 4 × 5 in 10 s | Integer |
| `issf_50m_pistol_qualification` | `preparation_sighting` 15 min → `match` 60 shots in 90 min (series of 10) | Integer (inner-ten count shown) |
| `drill_shot_after_beep` | 10 × {random wait 4–8 s → beep → window 10 s, one shot} | Discipline default |
| `drill_hold_no_shot` | 10 × {aim 8 s holding (no shot expected) → beep → rest 10 s}. Analyses non-shot episodes: hold stability. | — |
| `drill_duel_cycles` | Practice duel cycles: hidden 7 / visible 3 × 5, repeated 6 times | Integer |

Finals exist in ISSF only for 10 m AR/AP, 50 m 3P, 25 m RFP and 25 m Pistol (women). The 25 m finals use hit/miss scoring (hit ≥ 10.2 for 25 m Pistol, ≥ 9.7 for RFP; `07-targets-and-scoring.md` §4.6). A preset `issf_25m_finals_hit_miss` can be added later; it is not required for v1.

## 6. Custom presets and drills
- The **preset editor** (Settings → Library → Presets) edits every field of §3: phases, windows and signals.
  - *Refined 2026-12-25 (FR-MOD-005).* A number field accepts a decimal point or a decimal comma. The fields for a random time (`min-max`) and for a list open the full keyboard of a phone, because a decimal keypad has no "-" and no list separator.
- A timeline preview shows the total duration and the signal times.
  - *Refined 2026-11-17 (FR-MOD-005).* The core calculates the preview with `oosst_core::session::preset_timeline`. It uses the run plan and the schedule builder of the engine, so the preview and the engine agree. The function is pure (A1).
  - `oosst-wasm` exports it as `preset_timeline_json(preset_json, session_target_id)`. The output is `{ok, problems, timeline}`. `timeline` is null when the preset is not valid.
  - Each time is a range `{min_us, max_us}` in µs. The two values are equal for fixed durations. For a random duration, `min_us` uses the minimum of each range and `max_us` uses the maximum.
  - `timeline.steps[]` is the run plan: `step`, `kind` (phase kind or `target_swap`), `phase_index`, `label`, `target_id`, `end_when`, `start` (from the session start), `duration` and `windows[]`. Each window has `series_index`, `cycle`, `capacity`, `open` and `close`, from the step start.
  - `duration` is null when the step has no time limit: a target swap, or a phase that ends only on shots or manually. A phase with `shots` or `manual` in `end_when` can end before its limit.
  - `timeline.signals[]` has every cue of the engine, also the implicit window cues and `change_target`. Each cue has `step`, `type`, `value`, `implicit`, `offset` (from the step start) and `at` (from the session start). `offset` and `at` are null for a `phase_end` cue of a step without a time limit: the cue comes when the step ends.
  - `timeline.total` is the sum of the step limits. A step without a time limit counts as 0. Then `timeline.open_ended` is true, and the session can take longer.
- Validation catches problems such as a window shorter than 1 s or missing shot limits.
  - *Added 2026-12-23 (FR-MOD-005).* A preset has at most 100 phases. A phase has at most 1000 windows and 100 signals, and a window has at most 1000 shots. For a duel, the number of windows is `series` × `shots_per_series`. A duration and the size of a signal offset are at most 24 h. Without these limits, one large count stops the station and the editor while they build the schedule.
  - *Refined 2026-11-17 (FR-MOD-005).* `oosst-wasm` exports the core validator as `validate_preset_json(preset_json)`. The output is `{ok, problems}`. Each problem has `path` and `message`. `path` is the JSON path of the field, for example `phases[0].windows.open_s`. `path` is null when the JSON does not parse. The station validates again on save.
- Presets are exported and imported as JSON.

## 7. Session summary (at end, and in History)
- Totals per phase and series (integer and decimal), X count, and count per ring.
- Average score per shot; best and worst series.
- Group statistics per series and session (`11-metrics-and-analytics.md`).
- Metric averages: T, 10.0, 10a0, S1, S2, DA, …
- Counts: non-shot episodes, deleted shots, rejected sounds by reason, out-of-window shots.
- Active time, pause time, and an ISSF-conformity flag (paused or modified timing).

*Implementation (2026-11-19, FR-SES-004):* the end-of-session dialog shows the summary statistics below the totals:
- A group statistics table. It has one row for each core series and one row for the session, with the shots, MPI x/y, ES, MR, R50 and SD x/y in mm.
- The trace group values `ef_trace`, `aim_stability` and `aim_accuracy` (`11` §4).
- The metric averages of the session: the mean, SD, range and n of each registered metric.
- A session without shots, for example the hold drill, shows the list of its non-shot episodes in place of the totals and the statistics (*2027-01-01*).

The scope is the shots that count in the statistics (FR-SES-005). The core computes all values through WASM (A2). The session values come from `session_statistics_json` with the recorded metric rows. Each series row comes from `group_summary_json` over the shots of that core series.

## 7a. Ranking of several sessions
*Added 2026-12-29 (FR-HUB-009).* The hub ranks the sessions of its lanes. The core has the rule (`oosst_core::session::rank`). The order is the total of the counted values (§4), the largest first. Equal totals follow rule 6.15.1 of the general technical rules of the ISSF (edition 2025, second print, effective 1 July 2026):

| Step | Integer scores | Decimal scores |
|---|---|---|
| 1 | Number of inner tens | – |
| 2 | Total of the last 10 shots, then of the 10 shots before them, and so on | The same, with decimal totals |
| 3 | Each shot from the last one back; an inner ten is better than another ten | Each decimal score from the last shot back |
| 4 | The decimal score of each shot from the last one back | – |

- The shots of one kind count: match, else practice, else sighter. Deleted, unscored and excluded shots do not count. *2027-01-01:* When the next shot is a match or practice shot, the sighters do not count any more, also before the first shot. The session bar uses the same rule. Calibration shots never count (FR-CAL-010).
- The 10-shot series of step 2 do not depend on the series size of the preset.
- Two results that are equal in all steps have the same rank. The next rank is then free (1, 2, 2, 4).
- Two results with a different number of shots are compared in the same way. A missing shot counts as 0.
- The ranking is a help for the range. The jury decides the official result.

## 8. Station runtime rules (M4)

The station session actor uses the core engine (`oosst_core::session`) for all rules in this document. These rules refine the station behaviour:
- **Session clock.** `t_us` starts at 0 when the session is created and includes pauses. The session timer shows the active time from the core.
- **Start.** A preset with `start: auto` (for example `free_training`, the default preset) starts its first phase when the user creates the session in the New session dialog. A preset with `start: manual` waits for **Start**.
- **Order of the shot gates.** For each shot decision (simulator, camera or audio), the station first asks the engine (G1 and the out-of-window policy). Then it checks the station gates: an aim is available, 300 ms of tracking after start or resume, and the re-arm latch (`08` §7). A refused decision gets the engine reason (`no_session`, `paused`, `preview`, `phase_closed`, `out_of_window`) or the station reason `not_aiming`. The station logs each decision as a sound event and counts it per reason. The engine and the station gates use the same reasons, and one count has both (*2026-12-25*).
- **Shot at the end of a phase.** *Added 2026-12-23 (Q-SES-3).* The phase at the shot time counts, not the phase at the decision time. A shot before the end of the last phase counts, although the end of this phase ended the session before the decision. The shot has the target of its phase, also after a target change. After the end, the tracking has stopped: the shot belongs to the aiming run at its time, and one run gives one shot. A pause is different: a decision that comes while the session is paused is refused.
- **Promote.** `shot.promote` makes a shot from a rejected decision at its own time and aim. It overrides the station gates, but not the session rules: the engine still refuses a shot at that time when the session is paused, was in preview at that time, or the reject policy applies. A promote is also possible after the end of the session, for an event before the end.
- **Rescore.** A shot placement correction (FR-CAL-011) sends the new score to the engine as a `rescore` input with an audit entry. The engine then derives the counted values and the totals again.
- **Cancel and discard.** Cancel (CREATED) and a committed discard delete the stored session and its samples. A new session cancels a session that waits for Start (*2026-12-25*). When the station stops during the undo window, it deletes the discarded session at the next start.

## 9. Requirements cross-reference
FR-SES-* (`openspec/specs/sessions/`), FR-MOD-* (`openspec/specs/modes/`) and FR-PAR-008 (`openspec/specs/analysis-parity/`) implement this document.
