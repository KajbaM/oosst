# Proposal

## Why

FR-TOOL-005 (latency test mode, docs/19 §7) was an open id of the M9 umbrella, and FR-SET-010 lists the latency test.

## What Changes

- The Tools view gets "Latency test" (`#tools/latency`, `web/src/tools/LatencyTool.tsx`): a disc that jumps every 500 ms (full screen on request), the four steps of the glass-to-glass check with a 240 fps phone video, and the station and browser latencies.
- FR-TOOL-005 moves from the umbrella to `openspec/specs/tools`; the umbrella `tools` delta is removed.

## Capabilities

### New Capabilities

None. `tools` gets the requirement (ADDED).

## Impact

Web `tools/LatencyTool.tsx`, `ToolsView.tsx`, `toolsModel.ts`, `Tools.css`, `App.tsx`, `i18n.ts`, `e2e/latencyTool.spec.ts`; docs/13 §9.
