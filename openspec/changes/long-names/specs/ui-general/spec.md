## ADDED Requirements

### Requirement: FR-UI-013 Long names fit in each view
A session, shooter or equipment name of the maximum length SHALL not make a view wider than the window, on a computer, a tablet and a phone, also when the name has no space. A name SHALL not cover the controls of its row.

Priority: S (Should) · Milestone: M9 · Ref: 13 §12

#### Scenario: Name of 80 characters without a space
- **WHEN** a session, a shooter and an equipment profile have such a name, and the user opens Live, Coach, History and Settings → Library in a window of 1280 px, 820 px and 390 px (`web/e2e/longNames.spec.ts`)
- **THEN** no page is wider than its window, also when a select has the name as an option, and the name in a library row does not cover the buttons
