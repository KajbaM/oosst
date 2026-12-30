# Only the main mouse button drags in the target view

## Why

Each mouse button moved the target. A small movement during a click with the right button moved the view, and the view kept its new position. In the shot correction mode, a click with the right button moved the shot point to the pointer.

## What Changes

- Only the main button of the mouse, a touch or the tip of a pen drags the target, draws the zoom rectangle and moves the shot point.

## Capabilities

### Modified Capabilities

- `analysis-parity`: FR-PAR-003.

## Impact

`web/src/TargetView.tsx`.
