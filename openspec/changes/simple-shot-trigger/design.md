# Design: simple-shot-trigger

## Context

See proposal.md, "Why", for the problem and the decisions of the project owner (2026-12-16).

Current state of the code (`main` at `b311924`):

- `oosst-core::settings::shot` has `FireModeGates { dry, air, cartridge }` of `GateSet { G1..G7 }` and `FireModeDelays { dry, air, cartridge }` (`x-scope` `calib`).
- `oosst-core::audio::gates::FireMode` is `dry`, `air` or `cartridge`. The gate function takes the gate set of one fire mode. `FireMode::delay_us` reads the delay of that fire mode.
- The station takes the fire mode from `session.new`, else from the microphone (`POST /api/v1/audio/start`, docs/21 Q-SHOT-5). The session row and the snapshot keep one `fire_mode`.
- "Learn my shot" (`POST /api/v1/audio/fingerprint {fire_mode, n_shots}`) trains from the last accepted shots of one fire mode. `fingerprints_json` of the equipment profile has one template per fire mode.
- The app settings file (`oosst.settings.v1`) stores the full settings document. An equipment layer and an imported file are merge patches. A session stores its full settings in `settings_json`.
- `ShotKind` (match, sighter, calibration) is a different concept. This change uses the term **fire kind** (`live` or `dry`) for the new label, so that the two terms do not mix.

## Goals / Non-Goals

**Goals:**

- The default trigger is G1 to G5: a sound over the threshold during a running session, after the refractory time, while the gun aims at the target, and not much quieter than the earlier shots.
- One gate set with plain names. The gate switches are advanced settings.
- A deterministic live or dry label for each candidate, in the core (A1, A2, A15).
- All stored data stays readable (A12). Each converted value is logged (A10).

**Non-Goals:**

- New audio features or a new similarity formula. The label uses the similarity of docs/09 §5.1.
- A manual change of the fire kind of a stored shot (docs/21 Q-SHOT-11).
- A change of the decision protocol codes G1 to G7 and the reason codes of docs/09 §5.3.

## Decisions

### 1. One gate set with plain names

`shot.gates` becomes one object of seven booleans:

| Stage | Key | Default | UI label (advanced mode) |
|---|---|---|---|
| G1 | `shot.gates.session` | on | Only during a running session |
| G2 | `shot.gates.level` | on | Sound is loud and sharp |
| G3 | `shot.gates.refractory` | on | Wait the refractory time after a shot |
| G4 | `shot.gates.aiming` | on | Gun aims at the target |
| G5 | `shot.gates.relative_level` | on | Not much quieter than my shots |
| G6 | `shot.gates.fingerprint` | off | Sounds like a taught shot |
| G7 | `shot.gates.recoil` | on (checks only live `cartridge` candidates) | Target moves after the shot (recoil) |

- The keys are `x-oosst-level` `advanced`. `audio.abs_threshold_db`, `audio.refractory_ms` and `shot.untaught_fire_kind` are `basic`.
- The decision, the `sound` message and the `sound_event` row keep the map `gates` with the keys `G1` to `G7`. The UI shows the plain label of each code from the i18n catalogue.
- The audio presets of docs/09 §5.1a force the same stages as before: `ultra_sensitive` forces G4 and G6 on, `live_cartridge` sets `shot.gates.recoil` on.
- The simple mode hides all gate switches. G4 and G5 still apply there; the advanced mode can turn them off.
- G6 changes from "on when trained" to off, because the fingerprints now give the live or dry label. G7 keeps the behaviour of today: it is on and checks only a live candidate with the fire mode `cartridge` (the former default was on for `cartridge`, off for `air` and `dry`).
- Decision of the project owner (2026-12-16, docs/21 Q-SHOT-8): G4 and G5 stay on by default, so the default rejects handling noise and quieter neighbour shots. Alternative not taken: G1 to G3 only.

### 2. Fire kind label (core)

A new pure function `oosst_core::audio::classify`:

```
classify(features, fingerprints: {dry: Option<Template>, live: Option<Template>},
         fingerprint_min: f64, untaught: FireKind) -> Label {kind, similarity_dry, similarity_live}
```

1. No fingerprint: `kind = untaught` (`shot.untaught_fire_kind`, default `live`, decided 2026-12-16, docs/21 Q-SHOT-9).
2. One fingerprint of fire kind K: `kind = K` when its similarity ≥ `audio.fingerprint_min`, else the other fire kind.
3. Two fingerprints: the fire kind with the higher similarity. A tie gives `dry`.

- The similarity is the existing formula of docs/09 §5.1 (`libm::exp`, A15). The rule has no state and no randomness, so the live decision and the what-if replay give the same label for the same fingerprints.
- The decision thread labels the candidate after the features and before the shot time, because the delay depends on the fire kind (decision 5). This adds one or two template comparisons per candidate. The audio callback does not change (A4).
- G6, when on: a candidate is rejected with `fingerprint` when at least one fingerprint exists and the best similarity is below `audio.fingerprint_min`. Without a fingerprint G6 is `skipped`.
- G7, when on, checks only a `live` candidate with the fire mode `cartridge`. A `dry` candidate and an `air` candidate get G7 `skipped`. The decision timing of FR-SHOT-006 waits for the confirmation window only when G7 checks the candidate.
- The what-if record (docs/09 §5.3) keeps the features. The replay labels each record again with the current fingerprints, as it does for G6 today.

### 3. Fire mode of a shot and of a session

- The core maps the gun type of the equipment profile to the fire mode of a live shot: `air_pistol`, `air_rifle` give `air`; `pistol_22`, `rifle_22`, `pistol_cf` give `cartridge`; `other` gives `air` (docs/21 Q-SHOT-10). The gun types stay as docs/16 §4.1 lists them.
- A shot gets the fire mode `dry` for a `dry` label, else the fire mode of the profile. Without an equipment profile, a live shot gets `air`. The value set `dry`, `air`, `cartridge` of the decision and of `sound_event` does not change.
- The session fire mode is derived by the session actor (A5) from its accepted shots: one value when all shots have it, `mixed` when they differ, `null` without a shot. `mixed` is a new value of the session column and of the snapshot (docs/16, docs/17).
- Each `ShotView` and each `shot` row gets `fire_mode`. A missing value reads as the session fire mode (older data).
- `GET /api/v1/history/progress` entries get `dry_shots`. The training volume of FR-HIST-004 counts the dry and the live shots per shot. An older session counts all its shots with its session fire mode.

### 4. Teach runs

- `POST /api/v1/audio/fingerprint/teach {fire_kind}` starts a teach run (409 while another run is active or when the capture does not run).
- During a teach run, each candidate that passes G2 and G3 is a sample. Outside a session the sample makes no shot. In a session the candidate is also decided as usual.
- `POST /api/v1/audio/fingerprint/teach/finish` trains the template from the last 10 samples (5 to 10 needed, else 409) and stores it under `dry` or `live` in the current equipment profile. `DELETE /api/v1/audio/fingerprint/teach` cancels the run. `DELETE /api/v1/audio/fingerprint/{fire_kind}` deletes a template.
- `GET /api/v1/audio` gives `fingerprints` per fire kind and `teach` (`fire_kind`, `samples`, `needed`) in place of `training_shots` per fire mode.
- The route `POST /api/v1/audio/fingerprint {fire_mode, n_shots}` is removed.

### 5. Delays

- `shot.delay_us.dry` and `shot.delay_us.live` (`x-scope` `calib`, advanced, −20 000 to 20 000 µs, default 0).
- The session snapshot gets `shot_delays_us {dry, live}`. An older snapshot with `shot_delay_us` reads it as the delay of both fire kinds.
- `POST /api/v1/sessions/{id}/shot-delay {delay_us, fire_kind?}`: with `fire_kind` only the audio shots of that fire kind move; without it all audio shots move, as before.

### 6. Migration of stored data (A12)

A pure core function converts one settings document: `settings::migrate_shot(document, MigrateContext {source_fire_mode, live_fire_mode, keep_defaults})`. The station finds the context and logs each converted key with the old and the new value.

| Source | `source_fire_mode` | `live_fire_mode` | Former defaults |
|---|---|---|---|
| App settings file (full document) | fire mode of the newest session in the library, else `dry` | from the gun type of the current equipment profile, else `air` | dropped |
| Equipment layer (merge patch) | fire mode of the newest session with this profile, else `dry` | from the gun type of the profile | dropped |
| Imported settings file | `dry` | from the current equipment profile, else `air` | dropped |
| Stored session `settings_json` | the session fire mode | from the session equipment profile, else from the session fire mode | kept |

- Gates: each new key takes the value of its stage in the gate set of `source_fire_mode`. A value equal to the former default of that stage and fire mode is dropped, so the new default applies (the user did not choose it). A session keeps each value, so that its record stays exact (A9). Examples with the new defaults: a stored G4 or G5 `true` (former and new default) is dropped and stays on; a stored G5 `false` is kept; a stored G6 `true` (former default) is dropped and becomes off; `shot.gates.recoil` always takes the G7 value of the `cartridge` set, because G7 checks only cartridge shots: a stored `cartridge` G7 `true` (former and new default) is dropped and stays on, and a stored `cartridge` G7 `false` is kept. A stored `air` or `dry` G7 value is dropped, because G7 skips those shots. The station logs each value that changes its effect.
- Delays: `dry` takes `delay_us.dry`; `live` takes `delay_us.<live_fire_mode>`. A value of 0 is dropped (except for a session).
- The per-fire-mode keys are removed. A stored session is converted on read only; its row is not written again.
- Fingerprints (`fingerprints_json`, in the database migration): `dry` takes `dry`; `live` takes the template of `live_fire_mode`, else the template of the other live fire mode. A template that does not move goes to `retired.<fire_mode>`, is not used, and is logged.
- Database: a new `user_version` adds `shot.fire_mode` (TEXT, NULL = session fire mode) and converts the fingerprint keys, in one transaction.
- Settings file: the station writes `oosst.settings.v2` at the next save, after it keeps a copy of the v1 file as `settings.v1.json`. A station of an older version refuses v2 with "unsupported settings schema", so a rollback uses the copy.
- The simulator scenario field `shots.fire_mode` stays. It selects the synthetic sound only (docs/19 §4).

## Risks / Trade-offs

- A user who turns G4 or G5 off in the advanced mode gets handling noise or quieter neighbour shots as shots. In the simple mode, the group shows "Advanced settings changed: N" (FR-UI-008).
- A shooter who never teaches gets all shots labelled with `shot.untaught_fire_kind` (default `live`). A dry-fire shooter must teach or select Dry. The Sound page shows this choice in the simple mode.
- With only one fingerprint and G6 on, the shots of the other fire kind are rejected. The Sound page tells the user to teach both fire kinds before turning G6 on.
- Tests and the golden dataset that rely on G6 "on when trained" must turn G6 on. Tests that turn G7 on for an `air` or `dry` shot must use a `cartridge` shot, because G7 skips the others. The golden dataset is a dry scenario and has no fingerprint; with no fingerprint every label is `live`, so its delay is `shot.delay_us.live`. If `oosst-station replay` of `testdata/golden` gives another result, the implementation stops and asks the project owner (AGENTS.md rule 7).
