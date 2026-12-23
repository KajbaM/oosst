# Proposal: coach-session-face

## Why

After a target swap, the Live target, the target panel and the composite of the Coach view also drew the shots of the former face, at their old coordinates on the new face. The shot drawer drew each shot and its trace on the current face, also a shot of the former face. In the Coach view, the selected shot also stayed after a session change. The drawer then opened at the shot with the same number in the new session, and a note went to this shot.

## What Changes

- The Live target, the target panel and the composite show only the shots on the current face.
- The shot drawer uses the face of the shot, as History does.
- "Adjust last shot" is available after the first shot on the new face.
- A new session clears the selected shot of the Coach view.

## Capabilities

### Modified Capabilities

- `modes`: FR-MOD-008.

## Impact

- `web`: `App.tsx`, `sessionFace.ts`, `coach/ShotDrawer.tsx`, `coach/CoachView.tsx`, `coach/CalibrationPanel.tsx`, `coach/panels.tsx`.
