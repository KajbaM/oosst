## MODIFIED Requirements

### Requirement: FR-SET-001 Settings UI validated by the served JSON Schema
The settings forms SHALL take the fields, ranges and defaults from the generated settings JSON Schema, which is equal to the schema that the station serves at `/api/v1/settings/schema`, SHALL check each input with the core validator before they send it, and each schema key SHALL have a UI control or a documented exemption (coverage test).

Priority: M (Must) · Milestone: M5–M9 · Ref: 14 §6, 19 §6 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user opens the "D1 · threshold blob" form, types an even opening kernel, then types valid values and selects Apply
- **THEN** the form shows the schema default and range ("Default 7. Range 0 to 50."), the core validator refuses the even kernel with an alert and Apply stays disabled, and after Apply `GET /api/v1/settings/app` has the new values; "Reset group to defaults" gives the defaults back

#### Scenario: One schema for the station and the UI
- **WHEN** `cargo xtask ci` runs
- **THEN** it fails when `web/src/generated/settings.schema.json` is not equal to the schema of the core settings, which the station serves

#### Scenario: Station refuses an invalid patch
- **WHEN** a client sends `PATCH /api/v1/settings/app` with `gate.min_confidence` 2
- **THEN** the station answers 400 with an error that names the maximum, and the stored settings do not change

#### Scenario: Every setting is wired
- **WHEN** the settings coverage test runs
- **THEN** each key in the served settings schema has a UI control or a documented exemption, and the test fails for a key with neither

#### Scenario: Stored start values and hub buffers
- **WHEN** the stored app settings have `station.port`, `station.open_browser` false, `network.aim_replay_buffer_s` 60 and `network.client_queue_max_mb` 8, and the station starts without `--port` (`crates/oosst-station/tests/start_settings.rs`, `crates/oosst-station/src/hub_tests.rs`)
- **THEN** the station answers on the stored port without opening a browser, the hub keeps 60 s of aim samples and 8 MB per client, and a later patch of `network.client_queue_max_mb` changes the client queue bound at once

#### Scenario: Preview JPEG quality
- **WHEN** `preview.jpeg_quality` changes from the schema default 70 to 40 (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the next encoded preview frame uses quality 40 (live), and a lower quality gives a smaller JPEG; an MJPEG camera frame goes to the preview as the camera sent it

#### Scenario: Camera driver buffers
- **WHEN** `camera.buffer_count` changes from the schema default 4 to 6 (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the next V4L2 capture stream opens with 6 driver buffers

#### Scenario: Preview limits of this browser
- **WHEN** this browser sets `preview.max_fps` 10 and `preview.max_width` 320 in Settings → Camera (`crates/oosst-station/tests/preview_limits.rs`, `web/e2e/previewLimits.spec.ts`)
- **THEN** the preview stream sends at most 10 frames per second, each at most 320 px wide; `max_width` 5000 gives 400; a client that shares the capture keeps its stream when the first client leaves
