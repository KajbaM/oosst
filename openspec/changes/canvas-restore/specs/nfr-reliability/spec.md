## ADDED Requirements

### Requirement: NFR-REL-018 Pictures come back after a loss of the canvas
When the browser gives an empty canvas back (event `contextrestored`), the UI SHALL draw each target, chart and preview again from its data, without an action of the user. The UI SHALL NOT use a cached layer from before the loss.

Priority: S (Should) · Milestone: - · Origin: `canvas-restore`

#### Scenario: History after a loss of all canvases
- **WHEN** all canvases of the History view are empty and the browser sends `contextrestored` (`web/e2e/scopeGraphs.spec.ts`)
- **THEN** the target and each chart have the same pixels as before

#### Scenario: Loss of a cached layer
- **WHEN** the browser sends `contextrestored` for a layer that is not in the page (`web/src/canvasRestore.test.tsx`)
- **THEN** each picture draws again
