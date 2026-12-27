## Why

A review of the Tools view on 2026-12-27 found two defects:

- The lens calculator starts with an image size of 640 × 480 px for each camera. It reads `camera.width` and `camera.height`, but the Camera page keeps the mode in the camera store of the equipment profile.
- "Use the group of the last session" keeps the selected discipline. A group of a 25 m session then gives the clicks for 10 m.

## What Changes

- The lens calculator starts with the mode of the selected camera. The scenario is in the open change `robust-detection`, because that change has the requirement FR-TOOL-004.
- The sight adjustment tool selects the discipline of the session when it takes the group.

## Capabilities

### Modified Capabilities
- `tools`: discipline of the group (FR-TOOL-008).

## Impact

- Web: `ToolsView.tsx`, `SightTool.tsx`. No change of the station, the API or the file formats.
