## Why

A browser can lose the pixels of all canvases, for example when the graphics driver starts again after a sleep of the laptop, or when a tablet has little memory. The browser then gives an empty canvas back and sends the event `contextrestored`. The page did not read this event. The target of a stored session, the charts and the lanes of the hub stayed empty until the user changed something. The Live target also used its cached layers, which were empty too, so it showed the trace without the target face.

The charts of the session statistics also kept the colours of the old theme after a change of the theme, because only the other charts started again.

## What Changes

- Each canvas picture draws again after `contextrestored`, with new cached layers.
- The trend chart of the session statistics starts again after a change of the theme.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-018 (new), pictures after a loss of the canvas.

## Impact

- `web`: `canvasRestore.ts` and each view that draws on a canvas. No change of the station.
