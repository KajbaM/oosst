## Why

A new user can open the station on a phone and select "Try a demo". A check of this step on 2026-12-25 with a window of 390 × 844 px showed two defects:

- The demo started, but the target was not on the screen. The top bar, the session bar, the demo notice and the display controls of the target took more than the first 1000 px of the page. The user saw a text about "the line on the target" and no target.
- The text of the button "Display options" was at the top of the button on a touch screen.

`docs/design/13-ui-ux-specification.md` §5.1 already says that the target goes on top on a narrow screen.

## What Changes

- At 760 px width and less, the display controls of the Live target are below the target.
- At this width, the start of the demo moves the page to the demo notice. The notice and the full target then show together.
- The text of "Display options" is in the middle of the button.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui-general`: FR-UI-007, the order of the phone layout. FR-UI-010, the first picture of the demo on a phone.

## Impact

- `web/`: `styles.css`, `StartGuide.tsx`. No change of the station, the protocol or the stored data.
