## ADDED Requirements

### Requirement: FR-UI-011 The Back button and a reload keep the user in the app
Each change of the view SHALL add one step to the browser history, so the Back button of the browser returns to the view before. The address of the page SHALL name the view, so a reload and a copied link show the same view. The selection of a tool or of a settings group SHALL add no step.

Priority: S (Should) · Milestone: M9 · Ref: 13 §2

#### Scenario: Back and Forward
- **WHEN** the user opens History, Settings, Tools, Coach and Diagnostics from the Live view, and then goes back five times and forward one time (`web/e2e/browserBack.spec.ts`)
- **THEN** the app shows Coach, Tools, Settings, History and Live, and then History

#### Scenario: No step without a change of the view
- **WHEN** the user selects the History view two times, opens Settings, selects the group "Station" and goes back two times
- **THEN** the app shows History after the first step and Live after the second step

#### Scenario: Reload
- **WHEN** the user reloads the page in each view
- **THEN** the same view shows
