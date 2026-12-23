## MODIFIED Requirements

### Requirement: FR-LIVE-001 Live target rendered exactly from its definition, with zoom modes
The Live view SHALL draw the target card, the black and the ring circles from the diameters of the target definition, and SHALL offer the zoom modes `fit_card`, `fit_scoring`, `fit_black` (default), `fit_9` and `auto`, plus a manual zoom.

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
