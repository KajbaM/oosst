## ADDED Requirements

### Requirement: NFR-REL-007 An error of one part of the page stops only this part
An error of the UI in one view SHALL NOT remove the top bar and the other views. In the Live view, an error of the target, the graphs or the side panel SHALL NOT remove the session controls. The part with the error SHALL show the error text and a control that draws the part again.

Priority: S (Should) · Milestone: - · Ref: 13 §11

#### Scenario: Error in one view
- **WHEN** History gets an answer that it cannot draw (`web/e2e/ui.spec.ts`)
- **THEN** History shows "This part of the page has an error.", and the user can open the Live view

#### Scenario: Error in the Live graphs
- **WHEN** the graphs of the Live view have an error (`web/e2e/ui.spec.ts`)
- **THEN** the target, the shot table and the session controls stay on the page

#### Scenario: Error outside the parts
- **WHEN** the page itself has an error
- **THEN** the page shows the error and the button "Load the page again"
