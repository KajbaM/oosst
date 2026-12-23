# Proposal: export-target-faces

## Why

The SVG export, the PDF report and the History target drew each shot of a session on one target face. In a session with a target swap, a shot of the second face was then drawn on the first face, with the wrong rings, the wrong projectile and a group over two faces.

## What Changes

- The SVG has the faces side by side, each with its own shots.
- The PDF report has one target per face with the group values of that face. Each series uses its own face.
- The History target and its trace overlays show only the shots on the shown face. The PNG export is this target.

## Capabilities

### Modified Capabilities

- `data-storage`: FR-DATA-004.

## Impact

- `web`: `exports.ts`, `report/`, `HistoryView.tsx`, `sessionFace.ts`.
- docs/16 §7.
