## Why
The project owner asked on 2026-12-27 for sessions that start with sighters. The first shots of a training are for the sight picture and the zero, and they must not change the result. Before, the user had to select "Sighters off" first, and the first shots counted when the user forgot it. The state was also difficult to see from the shooting position.

## What Changes
- The new setting `session.start_with_sighters` is on by default. Free training then starts with the sighter toggle on. The user switches the sighters off when the training starts to count.
- A match mode does not change: its phases tell the shot kind.
- The target shows a triangle in the top right corner while the next shot is a sighter, as electronic targets do. In History and in the shot drawer of the Coach view, the target shows the triangle when the selected shot is a sighter. The triangle inverts the colour of the target below it, so it is black on the paper and white on the black.
- The session snapshot has the new field `shot_kind`: the kind of the next shot.

## Impact
Capabilities: sessions (FR-SES-005), live-view (new FR-LIVE-010). Code: `crates/oosst-core/src/settings/analysis.rs`, `crates/oosst-core/src/session/engine.rs`, `crates/oosst-station/src/session_actor/`, `web/src/targetRenderer.ts`, `web/src/TargetView.tsx`. Stored sessions do not change. The helpers of tests that count practice shots switch the setting off.
