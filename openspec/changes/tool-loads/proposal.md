## Why

The Tools view read the disciplines one time. After one failed read, the calculators stayed empty until the user opened the view again. The image size and the focal length of the equipment replaced a value that the user typed before they arrived. The hub showed "No station found" together with the error of a failed station list, and it sent a new read each 2 s also when the hub did not answer the read before it.

## What Changes

- The Tools view, the latency test, the Diagnostics view, the hub view, the readiness checks and the quick tags read with `useLoad` (change `view-loads`).
- The Tools view reads the disciplines again 5 s after a failed read, as it does for a target.
- A value that the user types in the lens calculator stays.
- The hub shows "No station found" only after a good answer.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tools`: FR-TOOL-002 has two more scenarios.

## Impact

- `web/src`: `tools/ToolsView.tsx`, `tools/LensTool.tsx`, `tools/toolFields.tsx`, `tools/LatencyTool.tsx`, `hub/HubView.tsx`, `coach/NotesPanel.tsx`, `DiagnosticsView.tsx`, `readinessPoll.ts`. No change of the API.
