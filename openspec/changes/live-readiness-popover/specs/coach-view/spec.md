## MODIFIED Requirements

### Requirement: FR-COACH-003 Composite with scopes and overlays (MPI, enclosing circle, ES, R50)
The Composite panel of the Coach view SHALL show the shots of a selected scope (a series, the session or a custom selection) with the MPI, the enclosing circle, the extreme spread and the R50 as overlays, computed by the core. The Live view SHALL NOT repeat the composite as a side tab.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user opens the Composite panel of the Coach view (Wide preset), selects the scope "Session" and turns on the MPI, enclosing circle, extreme spread and R50 overlays
- **THEN** the target shows every valid shot of the session with the four overlays from the core group values, and the G key shows the same overlays on the live target

#### Scenario: Centre on MPI
- **WHEN** the composite shows shots at (0, 0) and (4, 0) and the user checks "Centre on MPI" (`web/e2e/ui.spec.ts`)
- **THEN** the drawing has the MPI at the target centre, the shown MPI x is 0, the MPI value stays 2.0 and the enclosing circle stays 4.0, and the choice is kept for this browser

#### Scenario: No composite tab in the Live view
- **WHEN** the user opens the side panel of the Live view (`web/e2e/ui.spec.ts`)
- **THEN** the side panel has the tabs Shots, Statistics and Graphs and no Composite tab, and the G key still shows the group overlay on the live target
