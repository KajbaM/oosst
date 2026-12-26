## MODIFIED Requirements

### Requirement: FR-DATA-004 Session export formats
The system SHALL export a session as a `.oosst` session file, CSV of the shots and of the trace, a JSON summary, a PDF report and PNG or SVG images of the target. An export SHALL need no free space on the disk of the station.

Priority: M (Must) · Milestone: M8 · Ref: 16 §7 · Origin: `docs/archive/04-functional-requirements.md`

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
- **THEN** each sample is one row with `shot, t_s, rel_s, x_mm, y_mm, flags, kind`, the first sample after the gap has the flag `break`, and `kind` separates sighter 1 from match shot 1

#### Scenario: JSON summary is versioned and has no raw streams
- **WHEN** the user exports the JSON summary
- **THEN** the document has `schema` `oosst.summary.v1`, the core version, the session metadata, the series, the shots with integer tenths and their metrics, and no trace samples or audio

#### Scenario: Target image export
- **WHEN** the user exports the target as SVG
- **THEN** the file is the target face in true nominal mm with one circle of the projectile diameter per valid shot, and the PNG export is the target canvas as shown

#### Scenario: Session file export
- **WHEN** the user exports the `.oosst` session file
- **THEN** the file is a SQLite library with the same schema and exactly one session with its rows and its shooter, equipment profile, calibration profile and custom target (docs/16 §7)

#### Scenario: PDF report export
- **WHEN** the user exports the PDF report
- **THEN** the file is a PDF of the selected report sections (FR-PAR-015, docs/13 §8)

#### Scenario: Metrics are not loaded
- **WHEN** the browser does not have the shot metrics of the session for the selected control time
- **THEN** the export of the shots CSV, the JSON summary and the PDF report is disabled, and the report shortcut shows a message

#### Scenario: Session with two target faces
- **WHEN** a session has shots on two target faces and the user exports the SVG or the PDF report (`fr_mod_008_svg_draws_each_shot_on_its_own_face`)
- **THEN** the drawing has both faces, and each shot is on the face that it was shot on

#### Scenario: Export on a full disk
- **WHEN** the disk of the station is full, or its temporary folder is not usable, and the user exports the `.oosst` session file (`crates/oosst-station/tests/session_archive.rs`)
- **THEN** the browser downloads the complete session file

#### Scenario: Calibration shots in the JSON summary
- **WHEN** the user exports the JSON summary of a session with one calibration shot and one match shot
- **THEN** the shot list has both shots, and `series` has only the series of the match shot

#### Scenario: CSV for a spreadsheet with a decimal comma
- **WHEN** the user exports "Shots (CSV, decimal comma)" or "Trace (CSV, decimal comma)" (`fr_data_004_csv_for_a_spreadsheet_with_a_decimal_comma`)
- **THEN** the file has the same rows and columns, a semicolon between the fields, a decimal comma in each number and the UTF-8 mark at its start, and the score of 106 tenths is `10,6`
