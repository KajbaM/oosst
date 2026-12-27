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
- **THEN** it shows the live target, the last shot and the shot table in one column, and the display controls of the target are below the target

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

#### Scenario: Actions of a long dialog
- **WHEN** the user opens the New session dialog at 1366×768 or at 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** "Create session" is in view without a scroll, the actions do not cover the field that has the focus, and an error of the request is in view

#### Scenario: Pull-down on a tablet
- **WHEN** the user pulls the page down at its top, or swipes at its edge, during a session (`web/e2e/responsive.spec.ts`)
- **THEN** the browser does not load the page again and does not open another page

#### Scenario: Low laptop screen
- **WHEN** the Live view opens at 1366×640, 1280×600 or 1280×560, the page size of a laptop screen without the bars of the browser and the desktop (`web/e2e/responsive.spec.ts`)
- **THEN** the complete target and its replay controls are in view above the footer, and the target is at least 200 px high

#### Scenario: Main controls on a phone
- **WHEN** the owner opens the Live view of a running session at 390×844 (`web/e2e/responsive.spec.ts`)
- **THEN** the sighter switch, "Next phase", Pause, End and the complete target are in view without a scroll, and "More controls" shows the other session controls

#### Scenario: Phone in landscape
- **WHEN** the Live view opens at 844×390 or 667×375 and the user scrolls to the target (`web/e2e/responsive.spec.ts`)
- **THEN** the complete target is in view
