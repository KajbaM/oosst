## ADDED Requirements

### Requirement: FR-PAR-004 All traces view
The system SHALL satisfy this requirement: **All traces** view: overlay the traces of all shots in a scope (series, phase, session, selection), each aligned at its own shot point or in absolute coordinates.

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.1 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-005 SCATT analysis graphs
The system SHALL satisfy this requirement: SCATT analysis graphs: Distance (R, X, Y), Coordination, Shift, Speed, Intervals, Probability, with scope-averaged curves.

Priority: M (Probability S) (Must) · Milestone: M8 · Ref: 11 §5 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-006 Compare with model
The system SHALL satisfy this requirement: **Compare with model:** load another session as a model and overlay it on the Distance, Coordination, Shift and Speed graphs.

Priority: S (Should) · Milestone: M8 · Ref: 11 §5 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-007 Session info panel with all fields of 11 §4 (SCATT General Info…
The system SHALL satisfy this requirement: **Session info panel** with all fields of `11` §4 (SCATT General Info equivalent), for any scope.

Priority: M (Must) · Milestone: M8 · Ref: 11 §4 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-010 Target print option "plain black disc" (no ring lines or numbers…
The system SHALL satisfy this requirement: Target print option **"plain black disc"** (no ring lines or numbers inside the black area), recommended for detection robustness. Ring lines outside the black stay optional.

Priority: M (Must) · Milestone: M8 · Ref: 13 §9 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-013 Optional ballistic velocity lead (shot.velocity_lead_ms, default 0)
The system SHALL satisfy this requirement: Optional ballistic velocity lead (`shot.velocity_lead_ms`, default 0).

Priority: C (Could) · Milestone: M8 · Ref: 11 §3.3 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-014 Shift what-if per session
The system SHALL satisfy this requirement: Shift what-if per session: `shot.delay_us` adjustable after the fact, with recompute and audit.

Priority: S (Should) · Milestone: M8 · Ref: 09 §6.1 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-015 PDF report with selectable sections
The system SHALL satisfy this requirement: PDF report with selectable sections: all shots on one target, general info, series with shot details, each graph.

Priority: S (Should) · Milestone: M8 · Ref: 13 §8 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

### Requirement: FR-PAR-020 Experimental
The system SHALL satisfy this requirement: *Experimental:* composite Hold / Aim / Trigger-control scores (Noptel-style): `score_hold`, `score_aim`, `score_trigger`, with the formulas in `11` §3.2.

Priority: C (Could) · Milestone: M8 · Ref: 11 §3.2 · Origin: `oosst-spec/docs/03-scatt-feature-parity.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
