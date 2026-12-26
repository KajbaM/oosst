## ADDED Requirements

### Requirement: FR-UI-015 An open form keeps its text
A form for a shooter, an equipment profile, a preset or a target, and the text of a coach note, SHALL keep the changes of the user when the user goes to a different view or settings group, presses Back or loads the page again. Save and Cancel SHALL end the draft. A draft SHALL stay in the browser tab and SHALL not go to the station.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: New shooter
- **WHEN** the user types the name of a new shooter, opens a different settings group, goes Back and Forward, and loads the page again (`web/e2e/drafts.spec.ts`)
- **THEN** the form is open with the same text each time, and after Cancel and a reload the form is closed

#### Scenario: Preset editor
- **WHEN** the user changes a preset, opens the Live view, returns, loads the page again, cancels, and edits the preset again
- **THEN** the change stays until Cancel, the station has the old value, and the second edit starts with the stored preset

#### Scenario: End of a draft
- **WHEN** the answer of a save arrives after the user left the view, or the draft is from a different OOSST version, or the browser blocks the storage (`web/src/useDraft.test.ts`)
- **THEN** the saved form does not open again, the old draft does not count, and with blocked storage the draft stays until the page loads again
