## MODIFIED Requirements

### Requirement: FR-SES-005 Shot kinds and statuses, the out_of_window flag with the phase policy…
The system SHALL satisfy this requirement: Shot kinds and statuses, the `out_of_window` flag with the phase policy (flag/zero/reject), and the sighter toggle in free training.

Priority: M (Must) · Milestone: M4 · Ref: 12 §1, §3.1, §4 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above

#### Scenario: Excluded status is produced
- **WHEN** the user excludes a shot from statistics
- **THEN** the shot gets status excluded, it does not count in totals or statistics, it stays visible in the shot list, the user can include it again, and each change writes an audit entry
