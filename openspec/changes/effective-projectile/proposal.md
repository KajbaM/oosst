# Proposal: effective-projectile

## Why

The station scores a new shot with the effective projectile diameter of the session. Other calculations used the default diameter of the target. After a last-shot correction or a zero change in Live, the station scored the moved shots with the default diameter. For a session with a different diameter, for example centre fire at 25 m (9.65 mm, target default 5.6 mm), the scores were too low until a recompute in History. The metrics, the zone colours, the shot markers and the report also used the default. After a target swap, a correction scored the earlier shots on the new face.

## What Changes

- The corrections, the metrics, the zone colours, the shot markers, the exports and the report use the effective diameter.
- A correction and the metrics use the face that each shot was shot on.

## Capabilities

### Modified Capabilities

- `scoring`: FR-SCO-006, FR-SCO-009.

## Impact

- `crates/oosst-core/src/targets.rs`: `Target::with_projectile`.
- `crates/oosst-station/src/session_actor/` and `crates/oosst-station/src/history/`: the target of the session has the effective diameter.
- `web/src/targetFace.ts` and `web/src/App.tsx`.
- No change for a session with the default diameter. The metrics of a stored session with a different diameter change with its next recompute.
