## MODIFIED Requirements

### Requirement: FR-UI-007 Responsive layouts
The UI SHALL have responsive layouts for a laptop (1366×768), for a tablet (Coach view in landscape and portrait, touch controls of 44 px or more, touch zoom) and for a phone viewer (390 px, one column).

Priority: M (Must) · Milestone: M7 · Ref: 13 §11 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Tablet coach layout
- **WHEN** the Coach view opens at 1024×768 or 1180×820, in landscape or portrait
- **THEN** all panels of the layout are usable without horizontal page scroll, and each touch control is at least 44 px

#### Scenario: Touch zoom
- **WHEN** the user pinches on the live target on a touch device
- **THEN** the target zooms and pans, and a double tap resets the zoom

#### Scenario: Phone viewer
- **WHEN** the UI opens at a phone width of 390 px
- **THEN** it shows the live target, the last shot and the shot table in one column

#### Scenario: Laptop
- **WHEN** the Live view opens at 1366×768
- **THEN** the target, the control metrics, the graphs, the shot log and the session controls fit the viewport without page scroll

#### Scenario: Top bar with a running session
- **WHEN** a session runs and the user opens History at 1366×768 (`web/e2e/responsive.spec.ts`)
- **THEN** the top bar shows the session status and keeps the height that it has in the Live view, and at 768 px, 1024 px and 1180 px width it needs two rows at most

#### Scenario: Live view of the owner on each screen size
- **WHEN** the owner opens the Live view of a running session at 1366×768, 1180×820, 1024×768, 768×1024 and 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** the page has no horizontal scroll, each metric tile and each view tab shows its full text, and the series totals and the loop panel stay on the screen

#### Scenario: Time labels of the graphs
- **WHEN** the Live graphs show an aiming trace (`web/e2e/ui.spec.ts`)
- **THEN** no time label is cut at the bottom or at the right side of a graph
