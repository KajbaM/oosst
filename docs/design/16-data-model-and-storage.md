# 16 — Data Model and Storage

This document defines the persistent data model, the storage layout, the binary encodings for high-rate time series, and the export and import formats. The model is **stream-based and event-sourced**. Future sensors (heart rate, breathing, accelerometer/vibration, trigger force) are added as new **stream kinds**, without changing the schema (`18-extensibility-and-future-sensors.md`).

---

## 1. Principles

1. **Record everything; derive the rest.** Raw detections, audio events, and calibration and user actions are recorded. Scores, metrics and statistics are **derived** and can be recomputed.
2. **One time base.** Every timestamp is `t_us`: int64 µs on the session's monotonic clock. Each session also stores the wall-clock (UTC) time of its start.
3. **Crash-safe.** Each shot is committed immediately. Stream data is flushed at least every 1 s. If the app crashes, a session loses at most 1 s of trace data and no accepted shots. During a commit that takes longer than 100 ms, it can lose more trace data (§5.1, NFR-REL-001).
4. **Portable files.** The library is a single SQLite database. A session can be exported as one self-contained SQLite file (`.oosst`). SQLite is readable from Rust, TypeScript (sqlite-wasm), Python and other tools.
5. **Soft deletes plus audit.** Undo, delete, promote and retroactive calibration are recorded and reversible.
6. **Versioned schema.** `PRAGMA user_version` holds the schema version, and migrations are forward-only scripts. `PRAGMA application_id` = `0x4F4F5354` ("OOST"). Each migration runs in one transaction with its `user_version` change and adds a `schema_migration` row. Before the station migrates an existing library, it writes a copy to `backups/pre-migration-v<old>.db`. When the disk has no room for it, the oldest automatic backups go first, but the newest one stays; when their size is not sufficient, all stay (`backup-room`, 2026-12-24). A library with a newer `user_version` is refused without changes. Version history: 1 = the first station schema (`session` with the snapshot JSON, `shot`, `aim_sample`); 2 = the tables of §4 (see §4.7a); 3 = the `shooter` table (§4.1); 4 = `equipment_profile.projectile_mm` (§4.7a); 5 = the tables `calibration_profile`, `calibration_version` and `calibration_event` (§4.1, §4.7a); 6 = the interpolation record keys of `shot.interp_json` (§4.3); 7 = the `paired_client` table (§4.5); 8 = the `mode_preset` table (§4.2); 9 = the `annotation` table (§4.3); 10 = the `target_definition` table (§4.2); 11 = `shot.fire_mode` and the fingerprints by fire kind; 12 = `paired_client` accepts the role `owner` (§4.5); 13 = the shot rows hold the only stored copy of the shot texts (ADR-024); 14 = two indexes for a large library (§4.7a). The migration to version 6 sets `seq_a`, `seq_b` and `weight` to `null` in the stored shots.

## 2. Storage locations

| Mode | Location |
|---|---|
| Windows | `%LOCALAPPDATA%\OOSST\` (the library); the settings files are in `%APPDATA%\OOSST\`. Without these variables, `data\` beside the executable. |
| Linux | `$XDG_DATA_HOME/oosst/` (default `~/.local/share/oosst/`) |
| Portable | `./data/` next to the executable, if `--portable` is given or a file named `portable` exists beside the executable |

*Implementation (2026-11-21, NFR-INST-007):* the Linux packages do not change the locations. The deb installs the executable to `/usr/bin/oosst-station`, the desktop file to `/usr/share/applications/oosst.desktop` and the icon to `/usr/share/icons/hicolor/scalable/apps/oosst.svg`; the AppImage and the archive run from any folder. The library stays in `$XDG_DATA_HOME/oosst/` and the settings in `$XDG_CONFIG_HOME/oosst/`; an uninstall does not delete them. *Implementation (2026-11-27, NFR-INST-003, A-PORT-1):* `crates/oosst-station/src/locations.rs` resolves the folders once at start. `--portable` or a file `portable` beside the executable puts the settings files and the library in `data/` beside the executable (for an AppImage, beside the AppImage file). `station.portable` in the stored settings puts only the library there. `station.data_dir` puts the library in that folder and wins over the portable folder. The `OOSST_HISTORY_PATH`, `OOSST_SETTINGS_PATH` and `OOSST_APP_SETTINGS_PATH` variables win over all. The station logs the folders at start; Settings → Station → Data shows the library path.

*Implementation (2026-12-20, FR-HUB-001):* a hub (`oosst-station --hub`) puts its settings files and its library in the subfolder `hub/` of the settings folder and of the OS or portable library folder, for example `~/.local/share/oosst/hub/`. Thus a station and a hub on one computer do not share a library. A `station.data_dir` in the settings of the hub is used without a subfolder (`multi-station-hub` design decision 6).

*Implementation (2026-12-23, FR-DATA-009):* `replay`, `check-images` and `record-raw --simulate` do not use the locations of the table. They keep the library and the settings in a new folder `oosst-dataset-<uuid>` in the temporary folder of the OS, and delete it at the end. So they use the default settings and do not change the data of the user. The `OOSST_*_PATH` overrides still win. `record-raw` with a real camera uses the locations of the table, because it needs the camera settings and the calibration.

*Implementation (2026-12-08, NFR-INST-001, ADR-022):* the Windows msi installs for the current user only: the executable, the docs and the simulator scenario to `%LOCALAPPDATA%\Programs\OOSST\`, and the start menu entries "OOSST" and "OOSST simulator" to the start menu of the user. It does not change the data locations of the table, and an uninstall does not delete them. The installed station is not portable.

Contents:
- `oosst.db`: the library database, in WAL mode.
- `oosst.db.lock`: an empty file. The running station holds a lock on it (NFR-REL-013). `oosst.db.port`: the port of the running station.
- `backups/`: the backups (§8).
- `oosst.db.import-<uuid>/`: the files of an import in progress (`17` §4).
- `logs/`: the log files, `oosst.log` and up to four older files of 5 MB (FR-DATA-010, `14` §11).

The settings folder has these files. In portable mode, it is the same folder:
- `settings.v2.json`: the app settings (§4.5).
- `station-settings.v1.json`: the camera store: the selected camera, the saved modes, control values and calibrations of each camera, and the current equipment profile (§4.7a). A station of 0.10.0 or older also kept `trace.outside_hold_ms` here. At the first start, the station moves this value to `settings.v2.json`, when that file has no value for it.
- `<name>.damaged.json`: the copy of a settings file that the station could not use completely (NFR-REL-009).

A hub also has `hub-stations.v1.json` and `hub-tokens.v1.json` in its library folder (`17` §4.9). Exports are browser downloads, so the station has no export folder.

## 3. Entity overview

```
Shooter 1─* Session *─1 EquipmentProfile 1─* CalibrationProfile 1─* CalibrationVersion
Session 1─* Phase, Series, Shot, Episode, SoundEvent, Annotation, AuditEntry, Stream, Attachment
Stream 1─* StreamChunk
Series 1─* Shot ; Episode 0..1─1 Shot
TargetDefinition (built-in JSON + custom rows) ; ModePreset (built-in JSON + custom rows)
```

## 4. Tables (logical schema)

The types use SQLite affinities. `id` columns are UUID v7, stored as TEXT, so they sort by creation time. Timestamps named `*_utc` are ISO-8601 UTC text. `t_*_us` are session-clock integers.

### 4.1 People and equipment
**shooter**

| Column | Type | Notes |
|---|---|---|
| id | TEXT | |
| name | TEXT | |
| handedness | TEXT | `right`/`left` |
| dominant_eye | TEXT | |
| birth_year | INT? | |
| notes | TEXT | |
| prefs_json | TEXT | Display preferences, default discipline |
| created_utc | TEXT | |
| archived | INT | |

**equipment_profile**

| Column | Type | Notes |
|---|---|---|
| id | TEXT | |
| shooter_id | TEXT? | NULL = shared |
| name | TEXT | |
| gun_type | TEXT | `air_pistol`, `air_rifle`, `pistol_22`, `rifle_22`, `pistol_cf`, `other` |
| camera_json | TEXT | Device identity (name, vendor:product, serial, bus path), format, resolution, fps, **control values** (§4.7) |
| detection_json | TEXT | `08-vision-pipeline.md` §11 |
| audio_json | TEXT | `09-shot-detection-and-av-sync.md` §10 |
| fingerprints_json | TEXT | Per fire kind: `{dry, live}` (FR-SHOT-005). Version 11 keeps a template that does not move under `retired.<fire_mode>`; it is not used. |
| projectile_mm | REAL? | Projectile override (§4.7a) |
| notes | TEXT | |
| created_utc | TEXT | |
| updated_utc | TEXT | |

**calibration_profile**

| Column | Type | Notes |
|---|---|---|
| id | TEXT | |
| equipment_id | TEXT | |
| target_id | TEXT | |
| distance_m | REAL? | NULL until sessions record a range setup |
| print_scale | REAL? | NULL until sessions record a range setup |
| current_version_id | TEXT? | NULL = empty profile (no version yet) |
| created_utc | TEXT | |

**calibration_version**

| Column | Type | Notes |
|---|---|---|
| id | TEXT | |
| profile_id | TEXT | |
| created_utc | TEXT | |
| reason | TEXT | `wizard`, `nudge`, `last_shot`, `mpi`, `hole`, `manual`, `import` |
| params_json | TEXT | orientation, scale, roll, zero, av_offset, lens, reference_px |
| parent_id | TEXT? | |

**calibration_event** (the version changes of the session stream, `10` §8)

| Column | Type | Notes |
|---|---|---|
| id | TEXT | |
| session_id | TEXT | |
| t_us | INT | Session clock. The version is in force from this time until the next event. |
| version_id | TEXT | |

### 4.2 Definitions
**target_definition**: id, name, json (`07-targets-and-scoring.md` §3 schema), version, created_utc, updated_utc.
*Implementation (2026-11-21, FR-SCO-008, schema version 10):* only custom targets are rows (`id`, `name`, `json`, `version` from 1, `created_utc`, `updated_utc`); the built-in targets stay in the application bundle. The `json` is the validated document with `id` = the row id (`custom_<uuid>`). A saved session keeps its own copy in `session.target_json`.

**mode_preset**: id, name, source, json (`12-sessions-modes-and-workflow.md` schema).
*Station (2026-11-17, FR-MOD-005, schema version 8):* the table holds only custom and imported presets. The built-in presets stay in the application bundle and are not mirrored into the table.

| Column | Type | Notes |
|---|---|---|
| id | TEXT | Primary key. `custom_<uuid>` (32 lowercase hex digits), so a custom id never hides a built-in id. The `id` of the document has the same value. |
| name | TEXT | The `name` of the document |
| source | TEXT | `custom` (created in the station) or `imported` (`POST /api/v1/presets/import`) |
| json | TEXT | The `oosst.preset.v1` document. The station writes it only after the core parser and validator accept it. |
| created_utc | TEXT | |
| updated_utc | TEXT | |

A session keeps its own copy in `session.mode_preset_json`. A change or a delete of a custom preset does not change a stored session.

### 4.3 Sessions

**session**

| Column | Type | Notes |
|---|---|---|
| id | TEXT | |
| shooter_id | TEXT | |
| equipment_id | TEXT | |
| calibration_profile_id | TEXT | |
| discipline_id | TEXT | Discipline (`data/disciplines.json`); determines the nominal distance, projectile and presets |
| target_id | TEXT | Initial target. Phases may switch targets (`12` §3.1); each shot stores its own `target_id`. |
| distance_m | REAL? | Practice distance. The station does not write it yet: always NULL. |
| print_scale | REAL? | k = distance / nominal distance. The station does not write it yet: always NULL. |
| projectile_mm | REAL | Effective projectile diameter. Precedence: session override > equipment override > discipline > target default (FR-SCO-006). |
| fire_mode | TEXT | `dry`, `air`, `cartridge`, `mixed`, or NULL without a shot. Derived from the shots (FR-SHOT-015): one value when all accepted shots have it, `mixed` when they differ. |
| mode_preset_json | TEXT | Snapshot of the preset |
| settings_json | TEXT | Snapshot of the relevant settings. *Station (2026-11-15, FR-PAR-019):* the effective settings at `session.new`. `station.lane_name` holds the lane name of that time: the setting, else the host name. `station.lane_number` holds the lane number. A later lane change does not change them. History reads the lane from here, so no migration is necessary. |
| started_utc | TEXT | |
| mono_origin_ns | INT? | Host monotonic time at t=0. The station does not write it: always NULL. |
| ended_utc | TEXT? | |
| duration_us | INT? | Active time, excluding pauses |
| status | TEXT | `created`, `running`, `paused`, `ended`, `recovered` (`12` §2; RECOVERED is terminal), `discarded` (deferred delete, see `discard_after_utc`) |
| preview | INT | Preview mode currently on (FR-PAR-008) |
| discard_after_utc | TEXT? | Set when the user discards the current session or deletes a saved session from History (`status='discarded'`); the row is deleted after this time (undo window `session.discard_undo_s`, default 10 s). Expired rows are deleted at startup. |
| title | TEXT | 1 to 120 characters (FR-SES-008) |
| notes | TEXT | Up to 2000 characters |
| tags_json | TEXT | JSON array of up to 20 tags. Each tag has 1 to 40 characters. |
| conditions_json | TEXT | Location, temperature, mood or sleep, free form. JSON object of up to 20 entries. Each name has 1 to 40 characters. Each value is a string of up to 200 characters. |
| summary_json | TEXT | Derived cache: the core session summary (`12` §7). It keeps `issf_conform` and the conformity reasons `nonconformities` (FR-MOD-007). A recompute of the shot parts keeps them, because they come from the session timeline. |
| computed_with | TEXT | Core library version that computed the cache |

*Station (2026-11-18, FR-SES-008):* one core validator (`oosst_core::session::SessionMetaPatch`) checks the title, notes, tags and conditions for `session.new`, `session.update` and `PATCH /api/v1/sessions/{id}` (`17` §4.4). The limits count characters, not bytes. A title or a tag that has only white space is refused. The session snapshot holds the same values in `title`, `notes`, `tags` and `conditions`. Each save writes the columns from the snapshot. *2026-12-29 (FR-SES-013):* this includes `shooter_id`, because the shooter of a session can change after its start.

**phase**: id, session_id, kind (exactly the `12` §3.1 enum: `free`, `calibration`, `preparation`, `sighting`, `preparation_sighting`, `match`, `timed_series`, `duel`, `final_stage`, `break`; plus `target_swap` for automatic target-change breaks), index, target_id, t_start_us, t_end_us, params_json.

**pause_interval**: id, session_id, t_start_us, t_end_us (NULL while paused; a recovered session gets its last stored time, *2026-12-25*). Pauses are intervals, not phases.

**series**: id, session_id, phase_id, index, kind (`match`, `sighter`, `practice`, `calibration`, the same enum as shot kinds), window_index (INT?; for windowed phases the series equals the window, `12` §4), t_start_us, t_end_us, summary_json. Series rows are derived by the session actor.

**shot**

| Column | Type | Notes |
|---|---|---|
| id | TEXT | |
| session_id | TEXT | |
| series_id | TEXT | |
| episode_id | TEXT? | |
| number | INT | Running number within its kind |
| number_in_series | INT | |
| kind | TEXT | `match`, `sighter`, `calibration`, `practice` |
| status | TEXT | `valid`, `deleted`, `unscored`, `excluded` |
| out_of_window | INT | 1 if fired outside an allowed timing window. The effect on totals follows the phase policy (`12` §3.1). |
| target_id | TEXT | Target face this shot was scored on |
| source | TEXT | `audio`, `promoted`, `manual`, `simulator` (Q-DATA-6) |
| sound_event_id | TEXT? | |
| fire_mode | TEXT? | `dry`, `air` or `cartridge` (FR-SHOT-015, version 11). NULL reads as the session fire mode (older data). |
| t_shot_us | INT | |
| t_onset_us | INT | Sound onset. A shot without a sound has the shot time. |
| av_offset_us | INT | The A/V offset that the decision used (`09` §6.1): the offset of the calibration version, else of the app settings. 0 for a shot without a sound. Rows written before 2026-12-23 have the offset of the app settings. |
| interp_json | TEXT | Interpolation record (`09` §7 step 5): `{pos_approx, timing_approx, seq_a, seq_b, weight}`. `seq_a` and `seq_b` are the frame seqs of the bracketing samples. `weight` is (t_shot − t_a)/(t_b − t_a). It is 1 or more when the recoil correction applied: both samples are then before the shot (FR-SHOT-016). A `pos_approx` position has one sample: `seq_a` = `seq_b` and `weight` = 0. A shot without camera samples has `null` for the three keys. A recompute keeps the high bits of the stored seqs, because `aim.v1` keeps only the low 16 bits. |
| calib_version_id | TEXT | |
| x_mm, y_mm | REAL | |
| score_int | INT | |
| score_tenths | INT | Decimal score in tenths, 0–109 (10.6 → 106). **Never stored as a float** (`07` §4.2). |
| counted_tenths / counted_int | INT | Values used for totals: equal to the score, or 0 under the `zero` out-of-window policy, or 0 if not valid |
| inner_ten | INT | |
| ring | INT | |
| direction_deg | REAL | |
| dist_mm | REAL | |
| created_utc | TEXT | |

**shot_metric** (derived, key/value for extensibility): shot_id, key (for example `aiming_time_s`, `p10_0`, `p10a0`, `s1_mm_s`, `s2_mm_s`, `da_mm`, `l250_mm`, …, see `11-metrics-and-analytics.md`), value REAL, computed_with TEXT. The primary key is (shot_id, key).

**episode**: id, session_id, t_start_us, t_end_us, shot_id?, kind (`shot`\|`nonshot`), stored INT, quality_json (valid fraction, gaps, rejected count).

**sound_event**: id, session_id, t_onset_us, features_json, similarity REAL?, decision (`accepted`\|`rejected`), reason TEXT (enum in `09` §5.3; NULL when accepted), shot_id?, snippet_attachment_id?. *Added 2026-11-18 (FR-SHOT-010):* `features_json` of an audio decision also has `envelope: {rate_hz, t0_us, values}`, the envelope window of `09` §5.3. *Added 2026-12-17 (FR-SHOT-015, FR-SHOT-005):* `detail_json` also has `fire_kind` (`dry` or `live`), `fire_mode`, `similarity_dry` and `similarity_live` (`null` without the fingerprint of that fire kind).

**annotation**: id, session_id, shot_id?, t_us?, author_role (`shooter`\|`coach`\|`viewer`), client_name, text, created_utc.

*Station (2026-11-18, FR-COACH-005, schema version 9):*
- `annotation.session_id` refers to `session(id)` with `ON DELETE CASCADE`. `shot_id` refers to `shot(id)` with `ON DELETE SET NULL`.
- `author_role` comes from the role of the client (`17` §2): `owner` gives `shooter`, `coach` gives `coach`. A `viewer` cannot write an annotation.
- `client_name` is the `hello` client name of the WebSocket client. Over REST it is the name of the paired client, else the lane name of the station.
- One core validator (`oosst_core::session::validate_annotation`) checks the text for the commands and the REST routes (`17` §3.9, §4.4). The text has 1–2000 characters and not only white space. The limit counts characters, not bytes. `t_us` is not negative.
- An edit changes only `text`. The shot and the time do not change.

**audit_entry**: id, session_id, created_utc, actor (always the text `station`; the client is not stored), action (`undo`, `delete`, `restore`, `change_kind`, `exclude`, `include`, `rescore`, `recalibrate` or `import_copy`), payload_json.

### 4.4 Streams (time series)
**stream**

| Column | Type | Notes |
|---|---|---|
| id | TEXT | |
| session_id | TEXT | |
| kind | TEXT | Registered kind, for example `aim.v1` (§5) |
| source_json | TEXT | Device id, name, adapter, firmware |
| layout | TEXT | `irregular`\|`uniform`\|`cbor` |
| rate_hz | REAL? | Required for `uniform` |
| meta_json | TEXT | Units, scale factors, channel names |
| clock_json | TEXT | `{offset_us, drift_ppm, method, residual_us}`. Maps the source clock to the session clock. A sensor stream has more keys (see below). |
| created_utc | TEXT | |

**stream_chunk**: stream_id, chunk_index INT, t0_us INT, t1_us INT, n INT, codec (`raw`\|`zstd`), calib_version_id TEXT? (set for `aim.*` streams; a chunk never spans a calibration-version change), data BLOB. The primary key is (stream_id, chunk_index), with an index on (stream_id, t0_us).

*Sensor streams (2026-12-25, `sensor-streams`, FR-SEN-004):*
- Each device and kind has one stream row. `source_json` is `{adapter, device_id, name, firmware}`; `adapter` is the transport, for example `simulator`. `rate_hz` is the rate that the device declares.
- `meta_json` has the values that the device declares (for example `acc_lsb_per_g` and `gyro_lsb_per_dps`) and `lost_samples`: the samples that the device, the link, the time check or the full queue lost in this session.
- `clock_json` is `{method, offset_us, drift_ppm, residual_us, offset_known, offset_error_us, quality, restarts, segments, segments_joined}` (`18` §3). A segment is `{t_dev_us, t_us, drift_ppm, quality}` and starts at the device time `t_dev_us` and the session time `t_us`. It gives the device time of each sample again (A9).
- The open chunk goes into the library with each commit, as for `aim.v1`, so a crash loses no more sensor data than aim data. A loss, a pause and a time that is more than half a period from the uniform time start a new chunk.
- While the History writer cannot write, up to 240 000 sensor samples wait in the session actor. After that, the queues of the streams drop their oldest batches and count them.
- Only the role `owner` gets the stored streams with the tag `physiology`, also in a session file (FR-SEN-040).

**attachment**: id, session_id, kind (the station writes only `audio_snippet`), t_us?, mime, meta_json, data BLOB.

### 4.5 Settings and system
- **App settings file** (A12): the station keeps the app settings layer in `settings.v2.json` of the settings folder (`schema` `oosst.settings.v2`, change `simple-shot-trigger`). When the file does not exist, the station reads `settings.v1.json` (`oosst.settings.v1`) and converts the shot keys (appendix A, "Conversion"). It writes only `settings.v2.json` and keeps `settings.v1.json` unchanged for a rollback to an older station. An older station does not read `settings.v2.json`. *Changed 2026-12-25 (change `settings-new-defaults`):* the file and the settings export have only the values that differ from the defaults, with `changes_only: true`. A new default of a later version then applies to each unchanged setting. From a document without this mark (0.8.6 or older), the core function `settings::drop_former_defaults` removes each value that is equal to a former default of `robust-detection`, and the station logs the key.
- **Per-client view settings** are in the browser (localStorage), not in the library. The paired clients are in `paired_client`.
- **paired_client** (FR-NET-003, FR-NET-006, ADR-012; added 2026-11-13, schema version 7): client_id TEXT PRIMARY KEY, client_name TEXT, role TEXT (`coach`\|`viewer`; `owner` only for the owner claim of a `--headless` station, schema version 12, `17` §2), token_hash BLOB (SHA-256 of the 128-bit client token; the token itself is never stored), created_utc, last_seen_utc. Revoke deletes the row.
  - *Station (2026-11-13):* the table refuses each other role, and a `token_hash` that is not 32 bytes. `token_hash` is unique. The hash is the SHA-256 of the token text (base64url without padding). Pairing completion writes the row through the history writer. A new pairing of a known `client_id` replaces its row, so the old token stops working. `last_seen_utc` gets the pairing time. *(2026-11-15)* The station reads the table once at start and checks tokens in memory. Each use of a token updates `last_seen_utc` through the history writer, at most once per minute for each client.
- **app_setting**: key TEXT PRIMARY KEY, value_json TEXT, updated_utc TEXT. The table has the data of the station that is not a user setting: the rows of the next bullets.
- *Added 2026-12-23 (FR-HUB-007):* the collection journal of a hub has one `app_setting` row for each collected session, with the key `hub.collected/<station id>/<session id>` and the value `{station_utc, hub_utc}`: `updated_utc` of the station session and of the hub copy after the import (`17` §4.9). `hub_utc` is `null` for a conflict. The rows are in the library, so a restored backup has the journal that belongs to its sessions. A station has no such rows. No migration is necessary.
- *Added 2026-12-25 (FR-SEN-002):* each selected external sensor has one `app_setting` row with the key `sensor.selected/<device id>` and the value `{transport, name}`. The device id can be a hardware address, so it is in no log line and not in the diagnostics.
- *Added 2026-12-28 (FR-REP-012):* the imported comparison results are one `app_setting` row with the key `comparisons.imported` and the document (`oosst.comparisons.v1`, `11` §6.2). A row that is not valid counts as absent, and the station logs a warning. No migration is necessary.
- The station id (`17` §3.2) is the `app_setting` row with the key `station.id`. The station writes it once.
  - *Station (2026-11-15, FR-NET-004):* at start the station makes a UUID and inserts it through the history writer only when the row does not exist. Then it reads the row. `value_json` is the JSON text of the UUID, for example `"01a1e0a4-…"`. A stored value that is not a UUID text is not replaced: the station logs a warning and runs without an id. No migration is necessary, because the table `app_setting` exists since schema version 2.
- **schema_migration**: version, applied_utc.

### 4.6 Integrity rules
- Every row that belongs to a session is deleted together with the session (`ON DELETE CASCADE`). Discarding a session is a hard delete after confirmation. The 10-second "undo discard" is implemented with `session.discard_after_utc`, as a deferred delete: the command `session.discard.undo` clears it. A delete from History (FR-REP-008, `17` §4.4) uses the same column. Its snapshot keeps the earlier status (`ended` or `recovered`), so `POST /api/v1/history/sessions/{id}/restore` can put that status back. Rows whose time has expired are deleted immediately, and on startup.
- `shot.status='deleted'` rows are excluded from all statistics but stay visible in "show deleted".
- Changes to `shot.number` (renumbering after undo or delete) are derived. The stored `number` is assigned at creation; display numbering is recomputed from valid shots ordered by time.

### 4.7a Station key columns (schema version 2)
The station keeps these columns in addition to §4.3–§4.4. They are station keys or compatibility data, not new domain data.

| Table | Column | Use |
|---|---|---|
| session | `input_mode`, `snapshot_json`, `target_json`, `core_version`, `updated_utc` | The last session snapshot (`17` §3.4) and the target definition of the session. Readers of version-1 sessions use them. From version 13, `snapshot_json` has an empty shot list, and the shot rows hold the shots (ADR-024). |
| shot | `display_number`, `episode_start_us`, `snapshot_json` | Display number in the kind (§4.6), the trace episode start, the full shot record of `17` §3.6. From version 13, this is the only stored copy of the shot record (ADR-024). |
| series | `run` | Engine run (phase occurrence). Unique key (session, run, kind, index). |
| phase | `index` | Engine run index. `params_json` holds `phase_index` and `label`. |
| episode, sound_event | `number` | Station episode id and sound event id (unique per session) |
| sound_event | `detail_json` | Decision source, message, aim at decision, promoted flag, audio candidate id |
| audit_entry | `ref` | Station key: `audit:<n>`, `correction:<n>`, `recompute:<n>`, `recalibrate:<n>`, `import_copy:<n>` |

- Version-1 traces stay in the table `aim_sample`. They are read-only, except for the zero translation of a stored-session correction (`10` §6.7). Sessions recorded with version 2 store `aim.v1` chunks (Q-DATA-4).
- Shot fingerprints are stored in `fingerprints_json` of the current `equipment_profile` row (FR-SHOT-005, Q-DATA-8). Fingerprints stored before this change are in the default profile row and stay there.
- `equipment_profile` (version 4): `projectile_mm` (REAL, NULL = no override) is the projectile override of the equipment (FR-PRO-002). `camera_json` has `device_id`, `identity`, `mode` and `controls` (§4.7). `detection_json` is a merge patch of the `equip` settings except `audio.*` and `shot.*`. `audio_json` is a merge patch of the `equip` settings in `audio.*` and `shot.*`. `gun_type` is `other` when not given.
- The current equipment profile is saved as `selected_equipment_id` in the station settings file. At startup, an empty `camera_json` of the default profile gets the control values, mode and identity that the settings file holds for the selected camera. The settings file keeps these values.
- `session` (version 2 columns, written since FR-SES-001): `shooter_id`, `equipment_id` and `discipline_id` come from `session.new` (`17` §4.4). `equipment_id` is the current profile when the request has none. *Changed 2026-12-17 (change `simple-shot-trigger`, FR-SHOT-015):* `session.new` has no `fire_mode`. The session actor derives `fire_mode` from the accepted shots (`09` §5.1b); a session without a shot has NULL. NULL in sessions recorded before.
- Calibration tables (version 5, FR-CAL-015):
  - The key of `calibration_profile` is (`equipment_id`, `target_id`, `distance_m`, `print_scale`). NULL counts as one value in this key.
  - `calibration_version` rows are never changed or deleted. Triggers refuse `UPDATE` and `DELETE`. A change adds a row whose `parent_id` is the current version, then moves `current_version_id`.
  - `params_json` is the core type `CalibrationParams`: `orientation` {rotate, mirror_h, mirror_v}, `scale` {mode, s_locked, r_ref_mm, measured_at, frame_px} (`frame_px`: raw [width, height] of the scale lock, since 2026-12-27; absent in older versions), `roll_deg`, `zero_mm` [x, y], `av_offset_us`, `lens` (NULL or {focal_mm, pixel_pitch_mm, k1, focal_px}), `reference_px` (NULL or [u0, v0]) and `camera_id` (the camera that the values belong to, since 2026-12-23; absent in older versions). A missing key takes the settings default.
  - `calibration_event` rows cascade with their session. An aim sample at time t resolves to the version of the last event with `t_us` ≤ t.
  - The correction of a stored session (`17` §4.4 `POST …/correct-shot`) adds a `last_shot` version for each version in force in the scope, with Z + Δ and the copied version as parent. It does not move `current_version_id`, so the live calibration does not change. It adds one event per new version, at the time of the copied event or at the cut-off time when that is later. Events at the same time resolve by insertion order, so the new event wins. Of the events at one time, only the last one is in force. A later correction copies only that one, so the number of versions does not double with each correction (change `history-versions-in-force`). Then the station sets `calib_version_id` of all shots and `aim.*` chunks of the session again. The cut-off is the start of an episode, and a chunk never spans an episode boundary, so no chunk spans the new event.
  - The migration to version 5 gives each equipment × target pair of the stored sessions one profile and version zero, with `reason` = `import`. A session without `equipment_id` uses the default profile. The values come from `settings_json` of the newest session of the pair: `orientation`, `calibration.scale_mode`, `calibration.scale_locked_px_per_mm`, `calibration.roll_deg`, `calibration.zero_mm`, `lens` and `av_offset_us`. Missing values take the defaults. `created_utc` of version zero is the start of the first session of the pair.
  - The migration also sets `session.calibration_profile_id`, writes one event at `t_us` = 0 per session, and sets `calib_version_id` on its shots and `aim.*` chunks.
  - The camera calibrations of the station settings file (scale and zero per camera and target) are not in the library. The migration does not read them.
  - At startup, the station imports the camera calibrations of the selected camera from the station settings file. Each becomes an `import` version of the current equipment profile and its target: the current version (else the calibration values of the app settings) with `scale.mode` = `locked`, `s_locked` and `zero_mm` from the camera calibration. The station skips a target whose current version already has these values. Simulator mode imports nothing.
  - A change of the camera calibration (scale lock, zero entry, nudge, last-shot correction) updates the settings file and creates a version in the same way. The settings file keeps the image size and the tracker radius.
  - The recalibration of a stored session (`17` §4.4 `POST …/recalibrate`) adds a `manual` version for each version in force in the scope, with the change applied, in the same way as the correction. A restore adds events of the earlier version at the same times. Then the station recomputes the samples and shots in scope from the raw detections (§6) and adds an `audit_entry` with `ref` = `recalibrate:<n>` and `action` = `recalibrate`.
  - A retroactive zero correction of the live session adds a `last_shot` copy with Z + Δ of each version whose event is before the time of the correction, in the same way. A version event that follows a correction is never earlier than the correction.
  - Camera samples store `u_px`, `v_px` and `r_px` in `aim.v1`. `stream.meta_json.raw_frame` is `{width_px, height_px, auto_px_per_mm}`: the raw frame and the scale estimate of an `auto` scale that the camera path used. A stream without `raw_frame` has no raw detections.
  - A camera session writes a `calibration_event` at t = 0 and one at each version change. The first event sets `session.calibration_profile_id`. `shot.calib_version_id` and `stream_chunk.calib_version_id` are the version of the last event with `t_us` ≤ `t_shot_us` or `t0_us`. The aim writer closes the open chunk at each event. Simulator-input sessions have no events.
- `shooter` (version 3): `handedness` and `dominant_eye` are `right` or `left` (default `right`). `prefs_json` defaults to `{}`. `archived` is 0 or 1. Archiving keeps the row, so the sessions of an archived shooter stay readable (FR-PRO-001).
- Version 11 (change `simple-shot-trigger`, A12): in one transaction, the column `shot.fire_mode` (NULL = the session fire mode) and the fingerprints of each equipment profile by fire kind (core `migrate_fingerprints`). `dry` takes the `dry` template. `live` takes the template of the fire mode of the gun type of the profile (`09` §5.1b), else the template of the other live fire mode. A template that does not move goes to `retired.<fire_mode>` and is not used. The station logs each moved and each retired template (A10). A station of an older version refuses version 11 ("Install a newer station").
- Version 12 (change `raspberry-pi-station`, A12, FR-NET-003, Q-PI-4): `paired_client.role` also accepts `owner`, for the owner claim of a `--headless` station (`17` §2). SQLite cannot change a check, so the migration makes the table again with the new check and copies each row. A station of an older version refuses version 12 ("Install a newer station").
- Version 13 (change `session-shots-from-rows`, A12, NFR-REL-002, ADR-024): `session.snapshot_json` has an empty shot list (`"shots":[]`), and `shot.snapshot_json` is the only stored copy of each shot record. The read of a stored session (`history/stored.rs`) takes the shots from the shot rows, by `t_us` and then by `number`, the order that the actor keeps. In one transaction, the migration writes each shot record of the session text into its shot row and then empties the shot list. A session keeps its shot list when a shot has no shot row, when its shots are not in the order of the read, or when its text does not parse. The read accepts both forms, and the station logs the kept sessions (A10). A station of an older version refuses version 13 ("Install a newer station").
- Version 14 (change `history-large-library`, A12, NFR-PERF-013): the indexes `attachment_session` on `attachment(session_id)` and `stream_session` on `stream(session_id)`. The data does not change. Each table whose rows go away with a session has an index on the reference to it. A station of an older version refuses version 14 ("Install a newer station").
- A stored session is converted on read only (`settings_json`, change `simple-shot-trigger`): the core function `settings::migrate_shot` converts the shot gates and delays of each fire mode with the session fire mode as the source, and keeps each value (A9). The row is not written again. A shot without `fire_mode` reads as the session fire mode. A snapshot with one `shot_delay_us` reads it as the delay of both fire kinds (`shot_delays_us`, `17` §3.4).

### 4.7 Camera control persistence
`equipment_profile.camera_json.controls` is a map from stable control key to value. The key is the numeric V4L2 control id as decimal text, for example `10094850` for the exposure time (*refined 2026-12-23*, FR-CAP-007). The id of a function is the same for each camera, kernel version and platform: on Windows the station uses the V4L2 id of the same function for a KS property. The driver name is not a part of the key, because it can change between kernel versions. When the device opens or reopens, the station **re-applies all stored controls in a defined order**: auto modes off first, then manual values. It then reads them back and reports any mismatch in the UI.

## 5. Stream encodings

### 5.1 Chunk container (all layouts)
Each `stream_chunk.data` holds a 32-byte header followed by the payload. Everything is little-endian.

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | magic `OSC1` (0x4F 0x53 0x43 0x31) |
| 4 | 2 | version = 1 |
| 6 | 2 | record_size (0 for `cbor`) |
| 8 | 4 | n (record count) |
| 12 | 4 | flags (bit 0: payload zstd-compressed) |
| 16 | 8 | t0_us (int64, session clock) |
| 24 | 8 | reserved (0) |

Chunk duration target: 1 s, or ≤ 512 records for irregular streams. The writer closes a chunk at 1 s, at an episode boundary, or at a session pause. A chunk never spans a calibration-version change.

Crash safety (§1.3): the station writes the open chunk at every commit, under its final `chunk_index`, and replaces it until the chunk closes. The session actor commits at least every `storage.stream_flush_ms` (default 1000 ms). A crash therefore loses only the samples after the last commit.

The session actor has two kinds of write (FR-DATA-002, OpenSpec change `actor-flush-load`):

- **Full write:** the session snapshot without the shot list (`snapshot_json`, ADR-024), the rows that changed, the new samples and the new attachments. The size of the session text does not grow with the shot records. The actor makes a full write after each change of the session state (a shot, an edit, a lifecycle change, a sound event, an episode end), and each tenth periodic write.
- **Light write:** the new samples of the open chunks, `duration_us` and `updated_utc` only. The actor makes a light write when `storage.stream_flush_ms` has passed and the state did not change since the last full write. Its cost does not grow with the number of shots.

A recovered session therefore has all shots and samples up to the last write, and its snapshot is at most 10 × `storage.stream_flush_ms` old in the fields that change without a state change (clock, timer, aiming state). After a failed write, the actor goes back to the state of the last full write, which is also the stored state.

*Session list (2026-12-25, NFR-PERF-013):* the session list and the progress view read each stored text, but they make no values of the parts that they do not use: the metrics of each shot record, the sounds, the episodes, the phases and the edit records. These parts are most of the text. The read still checks their JSON syntax, so damaged text gives an unreadable session.

*Reads of a time range (2026-12-25, NFR-PERF-017, `history-sample-range`):* a reader of many ranges of one session reads the times of all `aim.v1` chunks one time. These readers are the metrics of all shots, the traces, the episodes, the recompute job and the shot delay. For each range, the reader then selects the chunks from the first to the last one that overlap the range, by the primary key. A query with only `t0_us ≤ end` reads all chunks from the start of the session for each shot. The start of a range gives no lower limit for `t0_us`. An imported session can have a chunk that is longer than the target, because the import does not check it. The start times also go back after a camera frame with a wrong time stamp.

*Unreadable session (2026-12-23):* the data of one session can be damaged, for example after a disk error. The station then starts without a change of this session. `GET /api/v1/history/sessions` lists it from the columns of its row with the status `unreadable`, and the progress view leaves it out. The detail of the session gives an error that names it. A restore of a backup brings the session back. After `DELETE /api/v1/history/sessions/{id}`, the station deletes the session at its next start when its data is not valid JSON. The import refuses a session file with unreadable data. A damaged column does not stop the list (2026-12-25): a wrong time or wrong data gives an unreadable session, and a wrong byte in another text shows as `U+FFFD`.

The actor does not wait for the commit of a write (`14` §5.2, ADR-025). A write contains the samples up to its start, and the next write starts at most `storage.stream_flush_ms` − 150 ms later, or at the end of the write when that is later. So a crash loses at most 1 s of trace when each commit takes at most 100 ms, and else at most 1 s plus the time of the last two commits (NFR-REL-001, approved by the project owner on 2026-12-21). A published shot, edit or lifecycle change is always stored, because the station publishes it after its commit.

The chunk duration target is `storage.chunk_target_ms`. The writer closes a chunk before the first record that is at least the target after the chunk's `t0_us`, or when an irregular or CBOR chunk holds 512 records, whichever comes first (Q-DATA-3). Compression is applied to the payload only, never to the header: the pure core (`oosst-core::stream`) encodes and decodes uncompressed payloads, and the station storage adapter compresses with zstd when `storage.compress = zstd`, sets flag bit 0 and stores `codec = zstd`. Readers decompress, clear the bit and decode. Readers reject unknown versions, unknown flag bits and a non-zero reserved field with a clear error (NFR-DATA-002).

### 5.2 Layouts
- **irregular**: each record starts with `dt_us: u32`, the offset from the chunk t0. This is not a delta from the previous record, so any record can be located directly. The kind-specific fields follow.
- **uniform**: record i has time `t0_us + round(i·1e6/rate_hz)`. Records hold only the kind-specific fields. A chunk's `t0_us` is the exact time of its first record, so decoded times do not depend on chunk boundaries when `1e6/rate_hz` is an integer; otherwise they can differ by the ±0.5 µs rounding (Q-DATA-3).
- **cbor**: the payload is a CBOR array of maps with key `t` (µs offset from t0). For low-rate or variable-length data (≤ 50 Hz).

### 5.3 Registered kinds (v1)

**`aim.v1`** (irregular, 28 bytes, one per processed camera frame):

| Off | Type | Field |
|---|---|---|
| 0 | u32 | dt_us |
| 4 | f32 | x_mm (as recorded; NaN if not valid) |
| 8 | f32 | y_mm |
| 12 | f32 | u_px (raw image) |
| 16 | f32 | v_px |
| 20 | u16 | r_px × 32 (fixed point; max 2047 px) |
| 22 | u8 | conf × 255 |
| 23 | u8 | methods bitmask |
| 24 | u16 | flags (bit table in `08-vision-pipeline.md` §8.1) |
| 26 | u16 | camera frame seq, low 16 bits (for drop analysis). A sample without a camera has its own sample number. |

*Refined 2026-12-22 (FR-DATA-003, A9).* A camera sample has the confidence and the method mask of its detection. A break marker (not valid) has 0 in both fields. A sample without a camera detection (the simulator) has the confidence 255 and the mask 0. Files from before this change have 255 and 0 for each sample, so with the mask 0 the confidence is not known.

*Refined 2026-12-22 (FR-DATA-003, A9, `aim-record-per-frame`).* While the session runs, each processed camera frame has one record:
- A sample of a live trace or of a held run has `VALID` and the other flags of the tracker sample.
- A rejected sample has `REJECTED` or `SPIKE` with its reason flags, and x and y are NaN. The raw detection, the confidence and the methods are stored when the frame had a detection.
- A valid sample that is in no trace has `VALID` and `OFF_TRACE`. Examples are a sample outside the canvas while the trace is held, and a sample without a calibration (x and y are NaN).
- A **break marker** has the flag `REJECTED` only, and x, y, u and v are NaN. It is not a frame. It has the time and the frame number of the next trace sample, and it says that the trace has a break before that sample.

The trace readers (replay, metrics, recompute) use the samples with `VALID` and without `OFF_TRACE`, and only a break marker breaks a trace. A gap in the frame numbers of the records shows the frames that the pipeline dropped. A frame with a time before the last record is not stored, and the station logs it. `stream.meta_json.recorded` is `processed_frames`. In an older stream it is `accepted_trace`: this stream has the trace samples and the break markers only, and its frame number counts the valid samples.

At 100 fps this is 2.8 kB/s, about 10 MB per hour before compression. zstd typically reduces it by 2–3×.

*Refined 2026-11-16 (FR-TRK-002, ADR-014).* The station records the samples of each live trace and also the samples of each held run (`08` §7). A held run is a segment of its own: its `episode_start_us` is the time of its first sample. History finds the samples of a shot from its `episode_start_us` through the end of its post-shot window, so a promoted shot of a held run gets the samples of that run. *Refined 2026-12-23 (FR-REP-002):* a promoted shot of an older session has no samples of its own. When the stored trace ends more than 1 s before the shot, the station gives no trace and no trace metrics for the shot.

**`audio.env.v1`** (uniform, 500 Hz, 2 bytes): u16 envelope level, linear in full scale × 65535 (after the high-pass filter). Used for timeline lanes. The envelope is the peak follower of `09` §3 step 2. Bin k holds the samples with index · 500 / rate = k (integer division). A record holds the largest envelope value of its bin, rounded and limited to 65535. The time of a record is the time of the first sample of its bin, from the audio clock model (`09` §2). The audio worker thread makes the records, never the audio callback. It sends them through a bounded queue that drops the oldest record when full and counts it (`envelope_drops` in the audio status, A10). The session actor keeps the records while the session is `created` or `running`. The writer starts a new chunk at the measured time of a record that is more than half a period (1 ms) from its uniform time. A gap, a dropped record or clock drift causes this.

**`sys.perf.v1`** (cbor, 1 Hz): `{t, cap_fps, proc_fps, drop, cpu, lat_ms_p50, lat_ms_p95, temp?}`. Diagnostics. Text keys; the writer emits them in this order. `t` and `drop` (dropped frames since session start, cumulative) are unsigned integers in shortest form. The other fields are float32: `cap_fps` and `proc_fps` in frames/s, `cpu` in percent of one core, latencies in ms, `temp` in °C (omitted or `null` when unknown). Readers accept any key order and float16/32/64 or integer numbers, and skip unknown keys. Indefinite lengths and duplicate keys are rejected. (Q-DATA-2) The station writes one record for each `perf` message (`17` §3.9) while the session is `created` or `running`. `cap_fps`, `proc_fps` and `cpu` come from `cap_fps`, `proc_fps` and `cpu_pct`. `lat_ms_p50` and `lat_ms_p95` come from `lat_capture_ms.p50` and `lat_capture_ms.p95`. An unknown value is NaN. `drop` adds the increments of the cumulative camera drop counter (`drops_total`) after the first record of the session. A counter that goes down (a restarted pipeline) adds its new value.

**Sensor kinds** (`18-extensibility-and-future-sensors.md`, FR-EXT-001):
- `hr.bpm.v1` (irregular, 8 bytes): dt_us u32, bpm u16, flags u16 (contact, energy, etc.).
- `hr.rr.v1` (irregular, 8 bytes): dt_us u32 (time of the beat), rr_ms f32.
- `imu.v1` (uniform): ax, ay, az, gx, gy, gz as i16, with scales in meta_json (`acc_lsb_per_g`, `gyro_lsb_per_dps`).
- `resp.v1` (uniform): f32 respiration signal (arbitrary units, or chest expansion in mm).
- `trigger.force.v1` (uniform): f32 force in newtons.
- `ecg.v1` (uniform): i16 µV.
- `resp.rate.v1` (irregular, 12 bytes): dt_us u32, rate f32 in breaths/min, flags u16, u16 zero. A reader refuses a record whose last two bytes are not zero. *(Added 2026-12-25, `sensor-streams`.)*

The core registry (`oosst_core::stream::descriptors()`, WASM `stream_kinds_json`) also lists each kind's channels in record order. Each channel has a name, a storage type, a unit, a scale (a fixed factor, or `1 / meta_json[key]` for LSB keys) and semantic tags (`18` §1 X1). The channel sizes add up to the fixed record size.

Readers **must** ignore unknown kinds gracefully. The generic timeline viewer can still plot any uniform or irregular numeric stream if its `meta_json` declares the channel names and scales.

## 6. Recomputation

The core library has deterministic, pure functions, for example:
- `score_shot`: `07-targets-and-scoring.md`.
- `shot_metrics` and `group_analysis`: `11-metrics-and-analytics.md`.

The core has no function that applies the calibration timeline to the raw samples at read time. *Open (`21` Q-DATA-9):* the station rewrites the stored `aim.v1` chunks after a correction.

A **recompute job** re-derives all caches for a session (`POST /api/v1/sessions/{id}/recompute`, `17` §4.4). It uses only stored inputs: the raw detections with the calibration timeline, the shot positions, the target definition of each shot, the projectile diameter and the stored samples. When the session has raw detections and calibration events, the job first recomputes each sample from its raw detection with the version in force at its time, and each shot position from the recomputed samples at the shot time (`10` §6.7). It rescores each shot and counts it by the stored out-of-window policy of its phase; a session without a stored policy keeps the stored counting decision (*2026-12-23*). It then rebuilds the totals, the series rows and the shot metrics, stamps `computed_with` and adds an `audit_entry` (`rescore`). The session timeline (rejections, pauses, active time) stays as stored. An exclusion or a kind change in History derives only the summary and the shot metrics again, with the stored control time and without a `rescore` entry. An active session is not recomputed. At startup, the station recomputes ended and recovered sessions whose `computed_with` differs, when the writer is idle. It does not start such a recompute while a session is created, running or paused, because the saves of the session would wait for it (*2026-12-25*, `history-writer-guard`). It does the same after the restore of a backup. The import of a session file recomputes such a session before it answers (*2026-12-22*, `import-recompute`). This automatic job is not a change of the user: the session keeps its stored control time and its `updated_utc`, which the range hub compares (*2026-12-30*, `quiet-recompute`). The job runs after a request of the owner, a shot correction, a retroactive calibration and a change of the shot delay in History, and for a session that another core version derived (`computed_with` differs). A change of the `metrics.*` settings does not start it: a stored session keeps its values (FR-MET-002). The result must be identical across platforms for the same core version. This is guaranteed by the determinism rules in `14-system-architecture.md` §1, principle 8: IEEE-754 f64 basic operations, the pure-Rust `libm` for all transcendental functions, seeded `ChaCha8` PRNGs, and deterministic iteration order. A stored input that the job does not recompute keeps its exact f64 value: the JSON reader rounds each number to the nearest f64 (`serde_json` feature `float_roundtrip`).

## 7. Export and import

| Format | Content | Use |
|---|---|---|
| **`.oosst` session file** | SQLite file with the same schema, containing exactly one session and its dependencies: shooter (minimal), equipment snapshot, calibration versions, target definition, streams, attachments | Backup, sharing with a coach, loading in browser-only analysis mode |
| **CSV (shots)** | One row per shot: session id, date, shooter, discipline, phase, series, number, kind, status, t_s, x_mm, y_mm, dist_mm, direction_deg, score_int, score_dec (formatted from tenths, for example "10.6"), inner_ten, out_of_window, and every metric key | Spreadsheets |
| **CSV (results)** | One row per session of the result list of the hub, in the order of the ranking: event, ranked_by, place, shooter, lane, date, shots, total_int, total_dec, inner_tens, series_int, series_dec, session_id. A series cell has the series totals with a space between them (FR-HUB-012, *2026-12-29*). | Results of a competition |
| **CSV (trace)** | shot, t_s, rel_s, x_mm, y_mm, flags and kind for the selected episode(s) | Ad-hoc analysis |
| **JSON (summary)** | Session metadata, series, shots and metrics. No raw streams. | Integrations |
| **PDF report** | Printable session report (`13-ui-ux-specification.md` §8) | Coaching records |
| **PNG/SVG** | Target with shots and/or a trace | Sharing |
| **Settings JSON** | Global settings + equipment profiles (optional) + presets | Settings import/export |

Import:
- `.oosst` files are merged into the library. A UUID conflict with an identical session is a no-op; a conflict with a different session prompts the user. A file without physiology streams keeps the ones of the stored session (*2026-12-31*, `import-keeps-heart-rate`), because a normal export leaves them out. A file from before an update is identical too, when only the new core version changed the derived values: the `updated_utc` is equal and the `computed_with` is not (*2027-01-02*, `import-after-update`). The file of a session that the user deleted replaces its rows without a question, also before the end of the undo time (*2026-12-31*, `import-after-delete`).
- Settings JSON is validated against the schema before it is applied.

*Sessions with a target swap (2026-12-23, FR-DATA-004, FR-MOD-008, `export-target-faces`):* each drawing shows a shot only on the face that it was shot on (`12` §3.4). The SVG has the faces side by side, 10 mm apart, each at true size. The PDF report has one target per face, with the group values of that face, and each series uses its own face. The PNG is the target of the History view: the face of the selected shot with its shots.

*Implementation (2026-11-20, FR-DATA-004, `m8-exports`):* the core module `export` writes the shots CSV, the trace CSV and the JSON summary; the browser calls it through WASM (`shots_csv_json`, `trace_csv_json`, `summary_json`). The CSV files follow RFC 4180 with CRLF line ends. *Decimal comma (2026-12-26, `csv-decimal-comma`):* the entries "Shots (CSV, decimal comma)" and "Trace (CSV, decimal comma)" have a semicolon between the fields, a decimal comma in each number and the UTF-8 mark at the start. A spreadsheet of a region with a decimal comma needs this form: it can put a line with commas in one column. LibreOffice with a Slovenian region reads "1.250" mm as 1250 and the score "10.6" as text (tested 2026-12-26). The user selects the form, because the browser does not know the region of the spreadsheet. The shots CSV has the columns of the table above, then one column per metric key in registry order. `date` is the session start in UTC, `phase` is the number of the phase in the session, from 1 (a target change is an engine run but not a phase, *2027-01-01*), and a deleted shot has an empty number. The trace CSV has the columns `shot, t_s, rel_s, x_mm, y_mm, flags, kind` (`kind` since 2026-12-25, because each kind of shot starts at number 1); `flags` is `break` on the first sample after a gap. The summary has `schema` `oosst.summary.v1` and `core_version`. The SVG is the target face in true nominal mm with one circle of the projectile diameter per valid shot. The PDF report is in `13-ui-ux-specification.md` §8. The shots CSV, the JSON summary and the PDF report wait until the browser has the metrics of the session (*2026-12-23*).

*Implementation (2026-11-21, FR-DATA-004, FR-DATA-005, `m8-oosst-archive`):* the `.oosst` file is made in memory (*2026-12-24*, `export-full-disk`: an export must work on a full disk) with the migrations to the current schema version, then the rows are copied with `ATTACH`: the session, every table with a `session_id` column, `shot_metric` and `stream_chunk` of its shots and streams, and the shooter, equipment profiles, custom targets and calibration profiles with their versions. A session with a target swap has the custom target and the calibration profile of each face (*2026-12-23*). The import checks the application id, the schema version (an older file is migrated in a temporary copy) and that the file has exactly one session. *2026-12-25* (`session-file-limits`): the list of tables comes from the library and never from the file, and a file with a view, a trigger or a virtual table that no library has is refused. Two sessions with the same id are identical when the session row (without `discard_after_utc` and, since 2026-12-04, without `updated_utc`) and the SHA-256 of every child row are equal. A new session is added in one transaction with deferred foreign keys; a stored dependency with the same id is kept. *2026-12-25* (`target-swap-calibration`): when the library has another calibration profile with the same key (equipment, target, distance, print scale), the versions of the file join that profile, and its `current_version_id` stays. A different session with the same id gives a conflict; the user selects Replace, Copy or Cancel (`21` Q-DATA-12).

*Values of a file (2026-12-25, FR-DATA-005, `session-file-values`):* SQLite stores a value of each type in each column, and one session with a wrong value stops the complete session list. Thus the import first runs `PRAGMA integrity_check` and reads each value of the file. It refuses a file with a value of another type than its column, a text that is not UTF-8, a `*_json` column without JSON, no value in a required column, or a target definition that `07` §3 does not allow. After the migration it decodes each part of the `aim.v1` and `audio.env.v1` streams, and it checks the header and the compression of the other streams. *2026-12-30 (`extreme-numbers`):* it also refuses a number above 2^53, in a column, in JSON or as a time in a stream, and a `raw_frame` that it cannot read. A sum of two such times has no overflow, and a browser reads each such integer exactly. It also checks each target definition of a target swap in the session data (`faces`). The error names the column, the target or the stream. *2027-01-01 (`import-damaged-header`):* it also refuses a file with a wrong write version, text encoding or schema version in the header, because `PRAGMA integrity_check` does not read these fields, and a shot or a phase with a number that the statistics of the core cannot read.

*Implementation (2026-11-28, FR-DATA-005, `import-as-copy`):* Copy imports the session of the file as a new session and does not change the stored session. In the import transaction, the station fills a temporary table `id_map(old, new)` with a new UUID v7 for the session and for every `id` of its session tables. The copy maps the `id` column and each column of `ID_COLUMNS` (`history/archive.rs`) through this table: `session_id`, `shot.series_id`, `shot.episode_id`, `shot.sound_event_id`, `series.phase_id`, `episode.shot_id`, `sound_event.shot_id`, `sound_event.snippet_attachment_id`, `annotation.shot_id`, `shot_metric.shot_id` and `stream_chunk.stream_id`. A top-level `session_id` in `session.snapshot_json` and in `audit_entry.payload_json` gets the new id. Library references (shooter, equipment profile, target, calibration profile and versions, discipline) keep their ids; the import adds missing library rows as for a new session. A test fails when a session table gets a column that ends in `_id` and is in neither list. Version-1 samples in `aim_sample` get only the new `session_id`. The copy keeps the title and the seed of the source. It gets the audit entry `import_copy` with `{"source_id": <old id>}`.

*Implementation (2026-11-20, FR-SET-011, `m8-settings-transfer`):* the settings JSON has `schema` `oosst.settings_export.v1`, the app settings layer, the custom and imported presets and, on request, the equipment profiles (`17` §4.2). The station validates the whole file before it applies any part. The settings write and the library rows are two stores: an I/O error after the settings write leaves the settings applied and is logged.

### 7.1 Compatibility of the versions 1.x

*Added 2027-01-01 (proposal for 1.0.0; the project owner accepts it with the release conditions).* The rule for each version 1.x is:

- **A newer station reads the files of each older version.** This includes the published versions 0.8.0 and newer. A change of a format comes with a conversion and a test that reads an older file.
- **An older station does not read a newer file.** It refuses the file, changes nothing, and tells the user the reason. A return to an older version needs the backup `backups/pre-migration-v<n>.db` (project owner, 2026-12-21).
- **A new release does not change a stored score or metric without a note.** A correction of a formula gets an entry in the changelog, because the station derives the values again (§6).
- **A major version can remove a conversion.** The release notes then name the last version that can convert the file.

| Format | Version in the file | A newer station with an older file | An older station with a newer file | Tests |
|---|---|---|---|---|
| Library `oosst.db` | `user_version` | Migrates it after a backup | Refuses it, "Install a newer station" | NFR-DATA-001, NFR-DATA-002 |
| Session file `.oosst` | `user_version` | Migrates a copy, then imports it | Refuses it, "Install a newer station" | NFR-DATA-002 |
| Stream chunk | Container version | Reads it | `UnsupportedVersion`, "update OOSST" | NFR-DATA-002 |
| App settings `settings.v2.json` | `oosst.settings.v2` | Converts `settings.v1.json`. A missing key has its default | Refuses another schema, uses the defaults and shows a banner. The next save keeps the file as `settings.v2.damaged.json` | NFR-REL-009, FR-SET-001 (`app_settings.rs`) |
| Settings export | `oosst.settings_export.v1` | Converts it, without the former defaults | Refuses it with the list of the problems | FR-SET-011 (`settings_transfer.rs`) |
| Target and preset files | `oosst.target.v1`, `oosst.preset.v1` | Reads them | Refuses them and names the schema | FR-SCO-008, FR-MOD-005 |
| Result comparison | `oosst.comparisons.v1` | Reads it | Refuses it and names the schema | FR-REP-012 |
| Recording | `oosst.dataset.v1` | Reads it | Refuses it and names the schema | FR-DATA-009 |
| Files of the hub | `oosst.hub_stations.v1`, `oosst.hub_tokens.v1` | Reads them | Refuses them and keeps them as `.damaged.json`; the user adds and pairs the lanes again | FR-HUB-002, FR-HUB-003, NFR-REL-009 |
| View settings of a browser | Key prefix `oosst.v1.view.` | Uses each valid value, else the default | The same | FR-SET-006 |

The CSV files, the JSON summary, the PDF report and the images are for other programs. In 1.x, a CSV file and the JSON summary keep each column and each key. New ones come at the end.

**Hub and lanes.** Install the same version on the hub and on all lanes (`docs/user/use/range-hub.md`). During an update the versions are different for some time. The protocol permits it (`17` §5), and the collection of sessions continues when the hub has the same schema version as the lanes, or a newer one. So update the hub first. *Checked on 2027-01-01* with released binaries, random sessions and sudden ends: a hub of this version with lanes of 0.9.0 and 0.10.0, and a hub of 0.10.0 with lanes of 0.9.0 and of this version. Each finished session of the lanes was on the hub with the same shots and totals.

## 8. Retention, backup, privacy
- All data stays local. There is **no telemetry**.
- Automatic daily backups (`storage.backups_keep`, default 7). "Backup now", "Restore" and "Delete" of a backup are in Settings → Station → Data. Manual backups, safety backups and the copies of an update (kind `update`) are complete copies of the library and stay until the owner deletes them (`delete-backup`, 2026-12-24). After a delete of the backup of the day, the station writes no other one on this day until its next start.
  *Implementation (2026-11-21, FR-SET-009):* backups are `VACUUM INTO` copies in `backups/oosst-<YYYYMMDDTHHMMSSZ>-<auto|manual|safety>.db` next to the library. The station writes one automatic backup per UTC day; only the newest `storage.backups_keep` automatic backups stay. The backup just written always stays, also when a wrong clock gives it an older name. With `storage.backups_keep` 0 the station writes no automatic backup. A restore copies a backup into the live library with the SQLite online backup API after a safety backup, then migrates it and reloads the custom targets. *Added 2026-12-23 (`library-backup-safety`):* the station writes a backup to `<name>.part`, flushes it and renames it, so each file in the list is complete. The daily check runs each minute, but not during an open session; after an error the next try comes after one hour. A backup uses its own read connection, not the History writer. A restore checks the backup (`PRAGMA quick_check`), migrates a copy of it, changes the open sessions of the copy to `recovered`, deletes its discarded sessions, and puts the paired clients and the station id of the live library into it. Then it copies the result into the live library in one step and applies the equipment profile and the calibration versions, as a start does. "Delete all sessions" needs the typed word `DELETE` and writes a safety backup first; shooters, equipment, calibration, presets, targets and settings stay. Restore and delete are refused while a session is open.
- **Damaged library** *(added 2026-12-24, NFR-REL-010)*: when the library does not open, the station stops with a message and does not change the library. `oosst-station restore-library` then does these steps:
  1. It refuses a library in use, a good library (`PRAGMA quick_check`), and a library without a good backup.
  2. It makes a copy of the newest good backup beside the library and migrates it. The paired clients and the station id come from the damaged library. When the paired clients are not readable, no client stays paired, because a revoked client must not return (FR-NET-006).
  3. It renames the damaged library to `oosst.damaged-<n>.db`, together with its `-wal` and `-shm` files. A WAL file that stays would go into the backup.
  4. It gives the copy the name of the library.
  - *2026-12-26 (`start-error-page`):* the restore holds the lock of the library (NFR-REL-013). After an error of step 3 or 4, all files get their old names again. After a power cut between the steps, the next start gives the copy the name of the library.
  - The command runs only when the user starts it, because the sessions after the backup are not in it (Q-DATA-14). The button on the page of a failed start does the same (NFR-INST-011).
  - A library file with less than 512 bytes and without WAL content is damaged when a good backup exists (2026-12-25). SQLite takes such a file as a new database, so the station would start with an empty library. A library file with 0 bytes and with WAL content is always damaged (2026-12-26). SQLite deletes the WAL file when it opens such a file, so the station and `restore-library` do not open it.
- Session deletion is permanent after confirmation.
- Storage estimate: a 90-minute session at 100 fps is about 15 MB of aim data, plus ≤ 25 MB of audio snippets, plus small rows.
