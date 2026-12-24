## Why

The target on the screen has no inner ten ring and no ring numbers. The user cannot see if the aim is in the inner ten, and must count the rings to read a value. The ring lines in the black are almost black. The project owner asked for an option for both items. `docs/design/13` §10.1 describes them already, but the renderer did not draw them.

## What Changes

- The inner ten shows as a dashed ring, when the target has a ring for it.
- The numbers 1 to 9 show in their ring bands. The 10 shows only when it has space.
- Two display options hide them: `display.show_inner_ten` and `display.show_ring_numbers`. Both are on by default, and the simple mode shows them.
- The ring lines in the black are light grey.
- The 25 m rapid fire target shows its white aiming lines.
- The composite of the Coach view uses the same options. The previews of the target library and of the target editor show all items. The small lanes of the hub show no numbers.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `live-view`: FR-LIVE-001 has the inner ten ring, the numbers and the options.

## Impact

`web/src/targetRenderer.ts`, the new `web/src/ringNumbers.ts`, the display settings of `oosst-core` and the settings schema. The scoring, the vision and the target print do not change.
