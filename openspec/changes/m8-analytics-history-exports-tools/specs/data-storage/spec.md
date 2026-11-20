## ADDED Requirements

### Requirement: FR-DATA-004 Exports
The system SHALL satisfy this requirement: Exports: `.oosst`, CSV (shots, trace), JSON, PDF report, PNG/SVG.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Shots CSV has one row per shot with the docs/16 columns
- **WHEN** the user exports the shots CSV of a saved session with 5 shots, one of them deleted
- **THEN** the file has a header row and 5 shot rows, the columns `session_id` to `out_of_window` of docs/16 §7 and one column per metric key, and the deleted shot has the status `deleted` and an empty number

#### Scenario: Scores in the CSV are formatted from tenths
- **WHEN** a shot has `score_tenths` 106
- **THEN** its `score_dec` field is `10.6` and its `score_int` field is the integer score

#### Scenario: CSV fields are quoted when necessary
- **WHEN** the session shooter name contains a comma or a double quote
- **THEN** the field is in double quotes, a double quote in it is doubled, and the line ends are CRLF

#### Scenario: Trace CSV marks the gaps
- **WHEN** the user exports the trace CSV of a shot whose trace has a gap
- **THEN** each sample is one row with `shot, t_s, rel_s, x_mm, y_mm, flags`, and the first sample after the gap has the flag `break`

#### Scenario: JSON summary is versioned and has no raw streams
- **WHEN** the user exports the JSON summary
- **THEN** the document has `schema` `oosst.summary.v1`, the core version, the session metadata, the series, the shots with integer tenths and their metrics, and no trace samples or audio

#### Scenario: Target image export
- **WHEN** the user exports the target as SVG
- **THEN** the file is the target face in true nominal mm with one circle of the projectile diameter per valid shot, and the PNG export is the target canvas as shown

#### Scenario: PDF report and session file exports
- **WHEN** the user exports the PDF report or the `.oosst` session file
- **THEN** the file follows docs/13 §8 or docs/16 §7 (open: `m8-pdf-report`, `m8-oosst-archive`)

### Requirement: FR-DATA-005 Import .oosst with conflict handling (transactional)
The system SHALL satisfy this requirement: Import `.oosst` with conflict handling (transactional).

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the behaviour is exercised as the referenced document describes
- **THEN** the result satisfies the requirement text above
