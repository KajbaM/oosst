# Appendix A — Configuration Reference

This appendix lists **every setting**, with its type, default, range, scope and whether it applies live. The implementation defines these in one settings schema in `oosst-core::settings` (`14-system-architecture.md` §6). This list and that schema must stay in sync. A CI check (`xtask/src/settings_check.rs`) compares the key, the scope and the apply rule of each row with the generated schema. It does not compare the default and the range.

**Scopes** (later layers override earlier ones):

| Scope | Meaning |
|---|---|
| **App** | Global station setting |
| **Equip** | Equipment profile |
| **Calib** | Calibration profile |
| **Session** | Snapshot or override when the session is created |
| **Client** | Per-browser view setting (localStorage) |

**Apply:** **L** = live, **R** = re-open device or restart component (the UI says so).

**UI coverage (FR-SET-001, `19` §6):** each key has a UI control or an exemption with a reason in `web/src/settingsCoverage.test.ts`. The generic forms of Settings (`web/src/SettingsForm.tsx`) show many keys. They take the range and the default from the schema, and the core validator checks each value.

## Command line and environment

An option of the command line has priority over an environment variable, and a variable has priority over a stored setting. `oosst-station --help` explains each option and command. `docs/dev/README.md` has the environment variables of the files and the port, and `19` has the variables of the tests.

| Option | Effect |
|---|---|
| `--port <PORT>` | `station.port` for this start |
| `--open` / `--no-open` | `station.open_browser` for this start |
| `--tray` / `--no-tray` | Status icon on the desktop |
| `--portable` | Settings and library beside the executable (`16` §2) |
| `--headless` | A station without a screen (`17` §2) |
| `--firstboot <FILE.toml>` | The lane of the first start, only with `--headless` (`17` §2) |
| `--simulate <SCENARIO.json>` | Simulated camera and microphone (`19` §4) |
| `--hub` | Range hub (`14` §7), not with `--simulate` |
| `--version`, `--help` | Print a text and exit |

| Command | Effect |
|---|---|
| `record-raw --out <DIR> --duration <SECONDS> [--target <ID>]` | Records a dataset (`19` §3) |
| `replay <DIR> --emit <FILE>` | Plays a dataset and writes the result (`19` §3.2) |
| `check-images <DIR> [--out <DIR>]` | Runs the detection on the images of a dataset (`19` §3.2) |
| `reset-owner [--hub]` | Deletes the owner clients of a `--headless` station (`17` §2) |
| `restore-library [--hub]` | Replaces a damaged library with its newest good backup (`16` §8) |

## Station and network

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `station.port` | int | 8080 | 1024–65535 (auto-fallback 8081–8089) | App | R |
| `station.open_browser` | bool | true | | App | R |
| `station.log_level` | enum | `info` | error, warn, info, debug, trace | App | L |
| `station.data_dir` | path | OS default (`16` §2) | | App | R |
| `station.portable` | bool | false | | App | R |
| `network.lan_enabled` | bool | false | | App | R |
| `network.mdns` | bool | true (when LAN is enabled) | | App | R |
| `network.pairing_ttl_s` | int | 300 | 60–1800 | App | L |
| `network.qr_host` | string | null (first LAN address of the rank order) | IPv4 address or LAN host name, without a port | App | L |
| `network.client_queue_max_mb` | int | 4 | 1–64 | App | L |
| `network.aim_replay_buffer_s` | int | 120 | 30–600 | App | R |
| `network.owner_claim_minutes` | int | 30 | 0–120 (0 = no claim) | App | R |

*Added 2026-11-19 (FR-SET-008).* `network.qr_host` selects the host of the URL QR code and the pairing QR code (`17` §4.8).

**A stored value that the station does not accept** (NFR-REL-022). The setting has its default, and all other values apply. A message names each refused setting. The next change of a setting keeps the former file as `settings.v2.damaged.json` (NFR-REL-009). After a downgrade to version 0.9.0 or older, the station refuses a complete file with an unknown key and uses the defaults.

## Camera

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `camera.device_id` | string | First camera | Enumerated | Equip | R |
| `camera.format` | enum | Best for fps (prefers GREY > MJPEG > YUYV) | Enumerated | Equip | R |
| `camera.width` / `camera.height` | int | 640 / 480 | Enumerated | Equip | R |
| `camera.fps` | number | Highest available at the resolution | Enumerated | Equip | R |
| `camera.buffer_count` | int | 4 | 2–8 | Equip | R |
| `camera.controls` | map | {} (driver defaults) | Enumerated per device | Equip | L |
| `camera.reapply_on_open` | bool | true | | Equip | L |
| `camera.y16_bits` | int | 10 | 8–16. Significant bits of a Y16 sample (docs/08 §2) | Equip | L |

The Camera page does not write `camera.device_id`, `camera.format`, `camera.width`, `camera.height`, `camera.fps` and `camera.controls`. It stores the selected camera, its mode and its control values in the equipment profile and the camera store (`16` §2, §4.7). The format, the size and the rate of this table select the start mode of a camera without a saved mode.

## Orientation and calibration

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `orientation.rotate` | enum | 0 | 0, 90, 180, 270 | Calib | L |
| `orientation.mirror_h` / `mirror_v` | bool | false | | Calib | L |
| `calibration.scale_mode` | enum | `locked` (after the wizard; `auto` before) | locked, auto, manual | Calib | L |
| `calibration.scale_locked_px_per_mm` | number | — | > 0 | Calib | L |
| `calibration.roll_deg` | number | 0 | −45…45 | Calib | L |
| `calibration.zero_mm` | [x, y] | [0, 0] | ±500 | Calib | L |
| `calibration.nudge_step_mm` | enum | 0.5 | 0.1, 0.25, 0.5, 1, 2 | Client | L |
| `calibration.default_scope` | enum | `from_now` | from_now, series, session | App | L |
| `calibration.mpi_shots` | int | 5 | 3–20 | App | L |
| `calibration.hole_detection.enabled` | bool | **false** | | Equip | L |
| `calibration.hole_detection.lambda` | number | 0.5 | 0.1–1 | Equip | L |
| `calibration.hole_detection.k` | int | 3 | 1–10 | Equip | L |
| `lens.focal_mm` / `lens.pixel_pitch_mm` | number? | null | | Equip | L |

## Detection (`08-vision-pipeline.md`)

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `detector.fusion` | enum | `cascade` | single, cascade, consensus | Equip | L |
| `detector.primary` | enum | `D1` | D1, D2, D3 | Equip | L |
| `detector.consensus_set` | set | {D1, D2, D3} | at least one of D1–D3 | Equip | L |
| `detector.cascade_refine` | bool | true | `cascade`: D2 refines the initial estimate; off = initial estimate at full confidence | Equip | L |
| `detector.cascade_fallback` | bool | true | `cascade`: D3 runs when D1 finds nothing; off = no D3 | Equip | L |
| `detector.noise_filter` | enum | `auto` | auto, off, light, strong | Equip | L |
| `d1.threshold_mode` | enum | `otsu` | fixed, otsu, adaptive | Equip | L |
| `d1.threshold` | int | 80 | 0–255 | Equip | L |
| `d1.adaptive_c` | int | 7 | 0–50 | Equip | L |
| `d1.k_close` | int/`auto` | auto | 1–31, odd | Equip | L |
| `d1.k_open` | int | 3 | 1–15, odd | Equip | L |
| `d1.min_circularity` | number | 0.75 | 0.3–1 | Equip | L |
| `d1.max_eccentricity` | number | 0.6 | 0–0.95 | Equip | L |
| `d1.radius_limits` | enum | `auto` | auto, manual | Equip | L |
| `d1.r_min_pct` / `d1.r_max_pct` | number, % of image width | 0.8 / 45 (auto ±25 % when the scale is locked) | 0.1–80, min ≤ max | Equip | L |
| `d2.rays` | int | 90 | 24–360 | Equip | L |
| `d2.search_band` | number | 0.35 | 0.1–0.6 | Equip | L |
| `d2.min_gradient` | number | 4 | 1–100 | Equip | L |
| `d2.ransac_iters` | int | 40 | 0–200 | Equip | L |
| `d2.inlier_tol_pct` | number, % of image width | 0.08 | 0.01–0.4 | Equip | L |
| `d2.fixed_radius` | enum | `auto` | auto, on, off | Equip | L |
| `d3.min_gradient` | number | 20 | 1–255 | Equip | L |
| `d3.max_peaks` | int | 5 | 1–20 | Equip | L |
| `d3.min_contrast` | int | 25 | 0–255 | Equip | L |
| `gate.min_confidence` | number | 0.5 | 0–1 | Equip | L |
| `gate.radius_pct` | number | 20 | 1–50 | Equip | L |
| `gate.jump_pct` | number, % of image width | 3 | 0.05–8 | Equip | L |
| `gate.v_max_mm_s` | number | 2000 | 100–20000 | Equip | L |
| `gate.spike_filter` | bool | true | | Equip | L |
| `tracking.roi_factor` | number | 2.0 | 1.2–5 | Equip | L |
| `tracking.acquire_after_ms` | int | 100 | 20–2000 | Equip | L |
| `tracking.acquire_downscale` | int | 2 | 1, 2, 4 | Equip | L |
| `tracking.acq_frames` | int | 3 | 1–20 | Equip | L |
| `kf.q` | number | 50 | 0.1–10000 | Equip | L |

**% of image width** (change `detection-relative-units`, FR-DET-001, FR-DET-002, FR-DET-008). `d1.r_min_pct`, `d1.r_max_pct`, `d2.inlier_tol_pct` and `gate.jump_pct` are lengths in % of the image width W. The core converts each value to px with the width of each frame: px = pct · W / 100 (`08` §4). The defaults give 10.24 px, 576 px, 1.024 px and 38.4 px at 1280 px (`robust-detection`, 2026-12-22; before: 320 px and 6.4 px for the second and the last). The schema marks these keys with `x-oosst-unit: "pct_width"`. Settings → Detection shows the unit next to each field and the px value of the active camera mode.

- **Conversion (A12).** The core function `settings::migrate_units` converts the former keys `d1.r_min_px`, `d1.r_max_px`, `d2.inlier_tol_px` and `gate.jump_px` of a stored document. A value equal to the former default becomes the new default. Another value converts with the width of the saved camera mode, else with 1280 px. A converted value outside the range of the new key is clamped to the nearest limit, and the log shows the clamped value (owner decision 2026-12-19). The app settings file keeps the schema id `oosst.settings.v2`: the migration finds the former keys by their names, so the schema id does not change (A12, owner decision 2026-12-19). The stored settings of a session convert with the width of the session frames and keep the former defaults as px values. The station logs each converted key with the old and the new value (A10).
- **Former defaults (A12, change `settings-new-defaults`).** Four defaults changed after 0.8.6: `d1.r_max_pct` 25 → 45, `d2.min_gradient` 8 → 4, `gate.jump_pct` 0.5 → 3 and `gate.radius_pct` 8 → 20. In a settings file or a settings export without `changes_only: true`, the core function `settings::drop_former_defaults` removes a value that is equal to the former default.

## Trace and episodes

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `trace.gap_break_ms` | int/`auto` | auto = max(40, 3.5 × frame period) | 10–500 | Equip | L |
| `trace.interp_max_ms` | int/`auto` | auto = 2.5 × frame period | 0–200 | Equip | L |
| `trace.trace_gap_ms` | int | 1500 | 200–10000 | Session | L |
| `trace.trace_min_duration_ms` | int | 2000 | 0–30000 | Session | L |
| `trace.post_shot_ms` | int | 1500 | 500–5000 | Session | L |
| `trace.store_nonshot` | bool | true | | Session | L |
| `trace.outside_hold_ms` | int | 1500 | 100–10000 | App | L |
| `trace.rapid_fire_shot_s` | int | 10 | 0–60 | Session | L |
| `trace.recoil_correction` | bool | false | | Session | L |

`trace.outside_hold_ms` is the continuous time the aim must stay outside the whole target canvas (or be lost) before a held trace is released and another shot can be accepted (FR-LIVE-002, `17` §4.2). A trace without a shot ends after this time, but not before 300 ms: the decision of a shot from before the loss comes later than the shot (`08` §7).

`trace.rapid_fire_shot_s` is the longest time for each shot of a rapid-fire window. The shots of such a window need no target exit between them (FR-TRK-006, `08` §7). 0 = each shot needs a target exit.

`trace.recoil_correction` takes the position of a live shot from the aim before the shot when the next frame shows a sudden movement (FR-SHOT-016, `09` §7). It can hide a trigger jerk, so it is off by default. A shot with the label dry never uses it.

## Audio and shot detection (`09-shot-detection-and-av-sync.md`)

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `audio.device_id` | string | Camera's mic, else default | Enumerated | Equip | R |
| `audio.channel_mode` | enum | `max` | max, mix | Equip | L |
| `audio.hp_hz` | number | 1000 | 0–8000 | Equip | L |
| `audio.abs_threshold_db` | number | −30 | −80…0 | Equip | L |
| `audio.snr_margin_db` | number | 20 | 0–60 | Equip | L |
| `audio.onset_fraction` | number | 0.3 | 0.05–0.9 | Equip | L |
| `audio.max_rise_ms` | number | 3 | 0.2–20 | Equip | L |
| `audio.refractory_ms` | int | 500 | 50–5000 | Equip | L |
| `audio.rel_margin_db` | number | 12 | 0–40 | Equip | L |
| `audio.fingerprint_min` | number | 0.6 | 0–1 | Equip | L |
| `audio.save_snippets` | enum | `accepted+rejected` | off, accepted, accepted+rejected | App | L |
| `shot.min_tracking_before_ms` | int | 300 | 0–5000 | Equip | L |
| `shot.confirm_window_ms` | int | 60 | 10–300 | Equip | L |
| `shot.confirm_speed_mm_s` | number | 300 | 10–5000 | Equip | L |
| `shot.gates.session` / `level` / `refractory` / `aiming` / `relative_level` / `fingerprint` / `recoil` | bool | `09` §5 table (G1 to G7) | | Equip | L |
| `shot.delay_us.dry` / `live` | int | 0 | −20000…20000 | Calib | L |
| `shot.untaught_fire_kind` | enum | `live` | `live`, `dry` | Equip | L |
| `av_offset_us` | int | 0 (until the tap test) | −200000…200000 | Calib | L |

*Changed 2026-12-17 (change `simple-shot-trigger`, FR-SHOT-004, FR-SHOT-007, FR-SHOT-015).* One gate set `shot.gates.*` replaces the gate sets `shot.gates.dry`, `shot.gates.air` and `shot.gates.cartridge` with the codes G1 to G7. `shot.delay_us.dry` and `shot.delay_us.live` replace the delays of `dry`, `air` and `cartridge`. `shot.untaught_fire_kind` is the fire kind of a shot before the user teaches (`09` §5.1b). `audio.abs_threshold_db`, `audio.refractory_ms` and `shot.untaught_fire_kind` are basic settings (FR-UI-008); the gate switches and the delays are advanced.

- **Conversion (A12).** The core function `settings::migrate_shot` converts a stored document (`09` §5.1b, design decision 6 of the change). Each gate takes the value of its stage in the gate set of the source fire mode: the fire mode of the newest session (of the library, or of the equipment profile for its layer), else `dry`. `shot.gates.recoil` always takes the G7 value of the `cartridge` set. A value equal to the former default is dropped, so the new default applies. `shot.delay_us.live` takes the delay of the fire mode of the gun type (`air` without a profile). A delay of 0 is dropped. An imported settings file uses `dry` as the source. The station logs each converted key with the old and the new value (A10).
- **Settings file.** The app settings file is `settings.v2.json` with `schema` `oosst.settings.v2`. When it does not exist, the station reads `settings.v1.json` (`oosst.settings.v1`) and converts it. The station writes `settings.v2.json` and does not change `settings.v1.json`, so a station of an older version can still use the v1 file after a rollback. An older station does not read the v2 file. `OOSST_APP_SETTINGS_PATH` names one file; a v1 file there is kept as a copy with the extension `.v1.json` before the first save.

## Metrics (`11-metrics-and-analytics.md`)

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `metrics.control_time_ms` | int | 1000 | 200–5000 | Session (recomputable) | L |
| `metrics.s2_window_ms` | int | 250 | 50–1000 | Session | L |
| `metrics.aiming_zone` | enum | `card` | card, scoring_area, black_x2, episode | Session | L |
| `metrics.ten_a_center` | enum | `mpi_session` | mpi_session, mpi_series, mpi_causal, aap | Session | L |
| `metrics.da_mode` | enum | `center_to_shot` | center_to_shot, aap_to_shot, mpi_to_shot | Session | L |
| `metrics.speed_smoothing_ms` | int | 20 | 0–100 | Session | L |
| `metrics.followthrough_ms` | int | 500 | 100–1500 | Session | L |
| `metrics.release_quality_weights` | object | `11` §3.2 | | App | L |
| `analysis.probability.sigma_ammo_mm` | number | 0 | 0–20 | Client | L |
| `analysis.probability.samples` | int | 10000 | 1000–100000 | Client | L |
| `analysis.moving_average_window` | int | 5 | 2–20 | Client | L |
| `analysis.aiming_time_bucket_s` | number | 2 | 0.5–10 | Client | L |
| `analysis.min_n_correlation` | int | 5 | 3–20 | Client | L |

## Session

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `session.default_preset` | id | `free_training` | Preset ids | App | L |
| `session.start_with_sighters` | bool | true | Free training starts with the sighter toggle on (applies to the next session) | App | L |
| `session.pause_stops_timer` | bool | true | | Session | L |
| `session.discard_undo_s` | int | 10 | 0–60 | App | L |
| `session.out_of_window_policy` | enum | Preset value | flag, zero, reject | Session | L |
| `session.preview_mode` | bool | false | | Session | L |
| `station.lane_name` / `station.lane_number` | string / int | hostname / 1 | lane number 1–999 | App | L |
| `live.auto_replay.enabled` | bool | true | | Client | L |
| `live.auto_replay.pause_ms` | int | 1000 | 0–10000 | Client | L |
| `live.auto_replay.speed_pct` | int | 100 | 10–400 | Client | L |
| `live.replay_loop.before_ms` | int | 3000 | 100–30000 | Client | L |
| `live.replay_loop.after_ms` | int | 1500 | 0–10000 | Client | L |
| `audio.preset` | enum | `standard` | standard, ultra_sensitive, live_cartridge, custom | Equip | L |

## Display (per client)

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `display.theme` | enum | `dark` | dark, light | Client | L |
| `display.language` | enum | `en` | Available catalogues | Client | L |
| `display.score_mode` | enum | Session totals mode | decimal, integer | Client | L |
| `display.color_mode` | enum | `time` | time, speed, score_zone, group_distance | Client | L |
| `display.palette` | enum | `default` | default, cvd_safe | Client | L |
| `display.trace_color_preset` | enum | `oosst_default` | oosst_default, custom (an older stored value loads as `oosst_default`, `21` Q-UX-2) | Client | L |
| `display.trace_colors` | object | Preset: before / after colours + intervals [{begin_ms, end_ms, colour}] (`13` §10.2) | begin/end −10000…+10000 ms; each interval begins before it ends; at most 16 intervals | Client | L |
| `display.trace_heading_ms` | int | 0 (off; classic style = 100) | 0–500 | Client | L |
| `display.speed_max_rings_per_s` | number | 6 | 1–30 | Client | L |
| `display.trace_line_width_px` | number | 2 | 1–6 | Client | L |
| `display.shot_marker` | enum | `true_calibre` | true_calibre, fixed_px | Client | L |
| `display.show_shots` | enum | `series` | none, series, session, last, selected. The old view value `all` reads as `session` | Client | L |
| `display.group_overlay` | set | {mpi, enclosing_circle} | mpi, enclosing_circle, extreme_spread, r50 | Client | L |
| `display.scope` | enum | `series` | series, session | Client | L |
| `display.zoom` | enum | `fit_black` | fit_card, fit_scoring, fit_black, fit_9, auto | Client | L |
| `display.smooth_zoom` | bool | true | Animates zoom changes; off when the browser asks for reduced motion (FR-PAR-003) | Client | L |
| `display.ghost_previous` | bool | true | | Client | L |
| `display.smoothing` | enum | `off` | off, one_euro (min_cutoff 8 Hz, β 0.02; core constants, `08` §6.5) | Client | L |
| `display.spike_delay` | bool | true | | Client | L |
| `display.show_interpolated` | enum | `dashed` | hidden, dashed, solid | Client | L |
| `display.on_target_glow` | bool | true | | Client | L |
| `display.distance_mode` | bool | false | | Client | L |
| `display.signals` | enum | `play` (shooter display) / `visual` (others) | play, visual, mute | Client | L |
| `display.paper_color` | string | `#edece5` | `#rrggbb`; target paper on the canvas | Client | L |
| `display.show_rings` | bool | true | | Client | L |
| `display.show_inner_ten` | bool | true | Dashed ring of the inner ten | Client | L |
| `display.show_ring_numbers` | bool | true | Score of each ring, where it has space | Client | L |
| `display.show_scores` | bool | false | Score labels next to the shots | Client | L |
| `display.fade_colors` | bool | false | 100 ms colour change around time-colour boundaries | Client | L |
| `display.speed_scale` | enum | `auto` | auto, fixed (0 to `display.speed_max_rings_per_s`) | Client | L |
| `display.max_trace_s` | float | 0 (unlimited) | 0–120 s | Client | L |
| `display.show_aap` | bool | true | Live average aiming point of the control window | Client | L |

## Preview and UI

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `preview.max_fps` | int | 25 | 1–60 | Client | L |
| `preview.max_width` | int | 640 | 160–1920 | Client | L |
| `preview.jpeg_quality` | int | 70 | 30–95 | App | L |
| `ui.footer.fps_warn_pct` | int | 95 | 50–100 | App | L |
| `ui.footer.latency_warn_ms` | int | 60 | 10–500 | App | L |
| `ui.footer.tracking_warn_pct` | number | 98 | 50–100 | App | L |
| `ui.footer.cpu_warn_pct` | int | 80 | 10–100 | App | L |
| `ui.footer.calibration_age_warn_days` | int | 14 | 1–365 | App | L |
| `ui.footer.flicker_warn_pct` | float | 2.0 | 0.5–20.0 | App | L |

## Tools (per client, `13-ui-ux-specification.md` §9)

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `tools.discipline` | string | `10m_air_pistol` | A discipline id of `disciplines.json` | Client | L |
| `tools.practice_distance_m` | number | 5.0 | 1.0–50.0; at most the nominal distance of the discipline | Client | L |
| `tools.eye_offset_m` | number | 0.7 | 0.0–2.0 (eye to muzzle, `10-coordinates-and-calibration.md` §7) | Client | L |
| `tools.eye_height_m` | number | 1.60 | 0.2–2.2 | Client | L |
| `tools.lens.pixel_pitch_um` | number | 3.0 | 0.5–20.0; the start value is `lens.pixel_pitch_mm` when it is set | Client | L |
| `tools.lens.black_px` | int | 100 | 20–600 | Client | L |
| `tools.sight.click_mm` | number | 1.0 | 0.01–100; how far one click of the sight moves the impact at `tools.sight.click_distance_m`, mm | Client | L |
| `tools.sight.click_distance_m` | number | 10.0 | 1–300; the distance of `tools.sight.click_mm`, m | Client | L |
| `tools.print.style` | enum | `plain_black` | plain_black, full (FR-PAR-010) | Client | L |
| `tools.print.outer_rings` | bool | true | Ring lines outside the black in the plain style | Client | L |
| `tools.print.paper` | enum | `a4` | a4, a3, letter, custom | Client | L |
| `tools.print.custom_width_mm` / `tools.print.custom_height_mm` | number | 210 / 297 | 100–1000 / 100–1500 | Client | L |
| `tools.print.copies` | enum | `one` | one, fill | Client | L |
| `tools.print.ruler_measured_mm` | number | 100.0 | 90.0–110.0 (printer correction 100 / value) | Client | L |
| `tools.print.scale_source` | enum | `distance` | distance (the Reduced distance tool), manual | Client | L |
| `tools.print.manual_k` | number | 0.5 | 0.02–1.0 | Client | L |

## Sensors (`18-extensibility-and-future-sensors.md`)

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `sensors.enabled` | bool | false | False: no port, no radio, no sensor in the list (FR-SEN-002) | App | L |
| `sensors.live_max_hz` | int | 100 | 10–200 (a faster stream sends the smallest and largest value of each interval, FR-SEN-005) | App | L |
| `sensors.arrival_latency_ms` | int | 30 | 0–500 (for a sensor that sends no time of its own, `18` §3) | App | L |

## Coach

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `coach.quick_tags` | list | flinch, good follow-through, late, breathing, trigger | Up to 20 different tags of 1–40 characters, in display order (FR-COACH-005) | App | L |

## Storage

| Key | Type | Default | Range / values | Scope | Apply |
|---|---|---|---|---|---|
| `storage.backups_keep` | int | 7 | 0–60 | App | L |
| `storage.chunk_target_ms` | int | 1000 | 100–10000 | App | L |
| `storage.compress` | enum | `zstd` | none, zstd | App | L |
| `storage.stream_flush_ms` | int | 1000 | 100–5000 | App | L |
| `storage.min_free_mb` | int | 1024 | 0–1000000 | App | L |
