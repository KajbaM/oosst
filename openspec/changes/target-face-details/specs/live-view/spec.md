## MODIFIED Requirements

### Requirement: FR-LIVE-001 Live target rendered exactly from its definition, with zoom modes
The Live view SHALL draw the card, the black, the rings, the inner ten ring and the ring numbers from the target definition. The user SHALL be able to hide the rings, the inner ten ring and the numbers. The view SHALL offer the zoom modes `fit_card`, `fit_scoring`, `fit_black` (default), `fit_9` and `auto`, plus a manual zoom.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.1, §10.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user selects the zoom modes `fit_card`, `fit_scoring`, `fit_black` and `auto` on the 10 m air pistol target
- **THEN** `fit_scoring` gives the zoom 1, `fit_card` a zoom below 1 and `fit_black` a zoom above 2, and `auto` zooms in for a tight hold and out to below 1.5 for a hold of ±60 mm

#### Scenario: Double-click on a ring
- **WHEN** the user double-clicks outside the rings in the mode `fit_scoring`, then double-clicks the centre of the target
- **THEN** the double-click outside the rings keeps the mode `fit_scoring`, and the double-click on the centre zooms to ring 10 (zoom above 10, mode `manual`)

#### Scenario: Rubber-band zoom
- **WHEN** the user drags a rectangle on the live target
- **THEN** the view zooms to that rectangle with a smooth animation, and a double-click on the background resets the zoom

#### Scenario: Live shot on the live trace
- **WHEN** the user creates a free-training session and selects Simulate shot
- **THEN** the session is RUNNING, the shot table has 1 row, and the shot position is equal to the aim sample at the shot time

#### Scenario: Edited custom target
- **WHEN** a session with a custom target ended, the user makes the black of this target smaller and starts the next session, while the Live view stays open (`web/e2e/modes.spec.ts`)
- **THEN** the Live view draws the new face

#### Scenario: Inner ten ring
- **WHEN** the Live view shows the 10 m air pistol target, then the 10 m air rifle target (`web/src/ringNumbers.test.ts`)
- **THEN** the air pistol target has a dashed ring of 5.0 mm in the 10, and the air rifle target has none, because its inner ten is the 10 dot

#### Scenario: Ring numbers
- **WHEN** the Live view shows the 10 m air pistol target with a scale of 4 units for each mm, then of 12 units for each mm (`web/src/ringNumbers.test.ts`)
- **THEN** the numbers 1 to 9 are in the middle of their ring bands on the four axes, and the 10 shows only at the larger scale

#### Scenario: The user hides the inner ten ring and the numbers
- **WHEN** the user clears "Show inner ten ring" and "Show ring numbers" in the display options (`web/e2e/live.spec.ts`)
- **THEN** the target has no inner ten ring and no numbers, and this browser keeps both values
