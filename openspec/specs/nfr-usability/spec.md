# Nfr Usability Specification

## Purpose
Requirements for nfr usability. Migrated from `oosst-spec/docs`. Narrative detail stays in the referenced documents.

## Requirements

### Requirement: NFR-USA-001 A first-time user completes hardware setup and calibration with the…
The system SHALL satisfy this requirement: A first-time user completes hardware setup and calibration with the wizards in ≤ 20 minutes, without reading external documentation.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-USA-002 The Live view in Distance mode is readable at 3 m
The Live view in Distance mode SHALL be readable at 3 m. The last score SHALL use digits of 72 px or larger on a 15″ 1080p screen.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the last shot is 10.5 on a 1600 × 900 screen and the user presses F2
- **THEN** the "Distance view" region shows "10.5" with a computed font size of 72 px or more

#### Scenario: Score size at each screen width
- **WHEN** the Distance view shows the last score at any screen width
- **THEN** the score font size is `clamp(96px, 14vw, 180px)`, so it is never below 96 px

### Requirement: NFR-USA-003 All main actions are reachable by keyboard
The main actions SHALL be reachable by keyboard: the Tab key SHALL reach each view tab with a visible focus ring, and the session, target, replay and view actions SHALL have keyboard shortcuts. The user SHALL be able to change each shortcut, and the UI SHALL list the shortcuts.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user presses Tab in the Live view until the Settings tab has the focus, and then presses Enter
- **THEN** the focused tab has a solid outline, and the Settings view opens with the heading "Camera setup"

#### Scenario: Shortcuts are listed and configurable
- **WHEN** the user presses `?`, selects "Change shortcut: Cycle zoom modes" and presses `x`
- **THEN** the "Keyboard shortcuts" dialog lists each action with its key, `x` cycles the zoom, the binding is stored in `oosst.v1.view.ui.shortcuts`, and "Reset defaults" gives `Z` back

#### Scenario: Session actions have default keys
- **WHEN** the user opens the shortcut list with the default bindings
- **THEN** it has `P` for pause and resume, `U` for undo of the last shot, `N` for the next phase, `V` for preview mode, `Alt+N` for a new session and `Ctrl+O` to open a session from History

### Requirement: NFR-USA-004 WCAG 2.1 AA contrast
The system SHALL satisfy this requirement: WCAG 2.1 AA contrast. A colour-blind-safe palette is available for every colour-coded visualisation.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-USA-005 Every error message says what happened and what to do next
The system SHALL satisfy this requirement: Every error message says what happened and what to do next. No silent failures.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: NFR-USA-006 Touch-friendly coach UI (hit targets ≥ 44 px) on tablets
On a touch screen (`pointer: coarse`), each interactive control of the Coach view SHALL have a hit target of 44 px or more in width and height.

Priority: M (Must) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the Coach view opens with all 11 panels and the shot drawer on a touch device at 1024 × 768, 768 × 1024, 1180 × 820 and 820 × 1180
- **THEN** each visible button, select, input, text area, summary, link, tab and focusable element is at least 44 × 44 px (a checkbox or radio button counts its label), and the page has no horizontal scroll

#### Scenario: Hit size token
- **WHEN** the device has a coarse pointer
- **THEN** the design token `--hit-min` is 44px, and it is 0px with a fine pointer
