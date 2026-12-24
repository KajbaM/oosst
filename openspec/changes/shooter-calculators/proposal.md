## Why

The project owner asked for more capable calculators in the Tools view (2026-12-24). The review found three questions of a shooter that the tools did not answer:

- Which lens do I buy? The lens calculator gave a focal length such as 47.3 mm, but no shop sells this lens. The user had to try each real focal length by hand, and the tool did not show the vertical field of view.
- At which distance do I put a target that I have? The reduced-distance calculator worked only from the distance to the target size.
- How many clicks does my sight need? No tool answered this question, although the station knows the centre of each group.

## What Changes

- The lens calculator has a table of the usual focal lengths. For each lens, it shows the black diameter in px, the field of view, the room for the aim and a result. One lens is the first choice. A click on a lens uses its focal length in the calculator.
- The reduced-distance calculator has the part "I have a printed target". It gives the practice distance for a measured black diameter.
- A new tool "Sight adjustment" gives the clicks that move the group to the centre. The user enters the group centre, or takes it from the last session.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tools`: FR-TOOL-006 (new, lens comparison), FR-TOOL-007 (new, distance for an existing card), FR-TOOL-008 (new, sight adjustment).

## Impact

- `oosst-core`: `geometry/calculators.rs` with three pure functions, and the settings `tools.sight.click_mm` and `tools.sight.click_distance_m`.
- `oosst-wasm`: three functions for the Tools view.
- Web UI: `LensTable.tsx`, `SightTool.tsx` and the changed tools. No change of the station and of the stored data.
