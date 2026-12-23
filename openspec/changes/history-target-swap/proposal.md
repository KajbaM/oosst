# Proposal: history-target-swap

## Why

After a target swap, the history jobs used the wrong face for the shots of the second stage. `session.target_json` has the first face, but the jobs compared the target of a shot with the last target of the session. Thus a recompute, a shot correction, a delay change or a recalibration gave the rapid stage of a 25 m Pistol session the scores of the precision target. The automatic recompute after a station update did the same without a user action. The export of such a camera session to an `.oosst` file failed with a foreign key error, because the file had only the calibration profile of the first target.

## What Changes

- The snapshot of a session with a target swap has `faces`: the document and the projectile diameter of each face.
- Each history job, the shot metrics, the episode metrics and the replay use the face of the shot.
- A shot on a face that the station does not know keeps its stored score and metrics.
- The `.oosst` file has the calibration profile, the equipment profile and the custom target of each face.
- The history page shows the selected shot on its own face.

## Capabilities

### Modified Capabilities

- `scoring`: FR-SCO-009.
- `data-storage`: FR-DATA-005.

## Impact

- `oosst-station`: `history/faces.rs` (new), `history/recompute.rs`, `history/mod.rs`, `history/correction.rs`, `history/query.rs`, `history/archive.rs`, `session_actor/lifecycle.rs`, `session_actor/view.rs`.
- `web`: `sessionFace.ts` (new), `HistoryView.tsx`.
- `docs/design/12` §3.4, `docs/design/16` §7, `docs/design/17` §4.
- The recompute after the update corrects the sessions that an earlier recompute changed. No schema change.
