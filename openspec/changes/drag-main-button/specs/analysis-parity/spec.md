## MODIFIED Requirements

### Requirement: FR-PAR-003 Zoom shortcuts
The Live view SHALL zoom to a ring with the number keys (1 to ring 1 … 9 to ring 9, 0 to ring 10), to a ring on a double-click on it, and to a rectangle with Shift + drag. A double-click on the background or Esc SHALL reset the zoom. The browser option "Smooth zoom" (`oosst.v1.view.live.smooth_zoom`, default on) SHALL animate the zoom change. Only the main mouse button SHALL drag.

Priority: S (Should) · Milestone: M5 · Ref: 13 §5.1 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses 0, then 9, then Esc in the zoom mode `fit_black`
- **THEN** 0 gives the mode `manual` with the ring-10 zoom, 9 gives a smaller zoom, and Esc gives the mode `fit_black` again

#### Scenario: Ring and rubber-band zoom
- **WHEN** the user presses 0 or drags a rectangle
- **THEN** the view zooms smoothly to ring 10 or to the rectangle

#### Scenario: Smooth zoom option and reduced motion
- **WHEN** the browser asks for reduced motion, or the user clears "Smooth zoom"
- **THEN** the zoom changes in one step, and the cleared option is stored as `false` and stays after a reload

#### Scenario: Other mouse buttons
- **WHEN** the user drags the target with the right or the middle mouse button, or clicks with the right button in the shot correction mode
- **THEN** the view and the shot point do not move
