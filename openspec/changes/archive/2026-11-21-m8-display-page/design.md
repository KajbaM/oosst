# Design

## Context

`oosst_core::display::DisplaySettings` is the per-browser target display object. `display_settings_json` validates it, and `stored_display_settings_json` reads a stored object with a schema default for each field that is not valid. `drawShots` draws a shot with `projectile × scale / 2` px.

## Decisions

1. **Fields.** `shot_marker: ShotMarker` and `trace_heading_ms: u32` from `crate::settings::DisplaySettings::default()` (A3). `validate` checks `trace_heading_ms` with `Settings::validate_leaf("display.trace_heading_ms", …)`.
2. **Marker.** `true_calibre`: the radius is `projectile × scale / 2` as now (`drawShots`). `fixed_px`: the radius is 8 px at every zoom (`FIXED_MARKER_PX`), so the number inside stays readable. The canvas has `data-shot-marker` for tests.
3. **Heading.** The renderer draws the trace samples newer than `latest − trace_heading_ms` again with two times the line width, in the colour of each sample. Only the live trace has a heading; a replay and History do not. The canvas has `data-trace-heading-ms`.
4. **Controls.** The display options of the target view get the two controls with `data-setting-key`, like the other display keys.

## Risks / Trade-offs

- The fixed marker size is not a setting. A user who needs another size needs a new schema key (docs/21).
