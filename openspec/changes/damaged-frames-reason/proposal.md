# Tell why camera frames are refused

## Why

A user tested a second camera. In some sessions, up to 30 % of its frames arrived damaged. The station refused these frames correctly, but it showed only the counter "Decode errors". The user saw a trace with gaps and could not know the reason. The log did not have the reason either.

## What Changes

- The station measures the part of the damaged frames in each 5 s.
- From 5 %, the Live view shows a banner with the part and with what helps. The warning ends below 2 %.
- The Diagnostics view and the log have the reason of the last damaged frame.

The station refuses and counts the same frames as before (FR-CAP-004).

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `capture`: new requirement FR-CAP-013.

## Impact

`crates/oosst-core/src/devices/damage.rs`, `crates/oosst-station/src/camera/` (`damage_log.rs`, `decode_ahead.rs`, `platform.rs`), `web/src/` (banner, camera page, Diagnostics), docs/08 §2, docs/13 §2, docs/17, user guide. `camera.performance` of the diagnostics gets the new field `damage`; an older UI ignores it.
