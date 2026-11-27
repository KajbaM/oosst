## MODIFIED Requirements

### Requirement: FR-COACH-003 Composite with scopes and overlays (MPI, enclosing circle, ES, R50)
The Composite view SHALL show the shots of a selected scope (a series, the session or a custom selection) with the MPI, the enclosing circle, the extreme spread and the R50 as overlays, computed by the core.

Priority: M (Must) · Milestone: M5 · Ref: 13 §5.2 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user opens the Composite tab, selects the scope "Session" and turns on the MPI, enclosing circle, extreme spread and R50 overlays
- **THEN** the target shows every valid shot of the session with the four overlays from the core group values, and the G key shows the same overlays on the live target

#### Scenario: Centre on MPI
- **WHEN** the composite shows shots at (0, 0) and (4, 0) and the user checks "Centre on MPI" (`web/e2e/ui.spec.ts`)
- **THEN** the drawing has the MPI at the target centre, the shown MPI x is 0, the MPI value stays 2.0 and the enclosing circle stays 4.0, and the choice is kept for this browser

