## MODIFIED Requirements

### Requirement: FR-PAR-015 PDF report with selectable sections
History SHALL make a PDF session report with selectable sections: general information, all shots on one target, series with shot details, the graphs and the coach notes.

Priority: S (Should) · Milestone: M8 · Ref: 13 §8 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Selected sections
- **WHEN** the user selects "Report (PDF)" in the Export menu, clears "Graphs" and downloads
- **THEN** the PDF has the general information, all shots on one target, the series with shot details and the coach notes, and no graphs

#### Scenario: Numbers from the core
- **WHEN** the report shows totals, series scores, the MPI, the extreme spread, the moving average and the correlation
- **THEN** each value comes from the core (`session_statistics_json`, `group_summary_json`, `correlation_json`) and scores are formatted from tenths

#### Scenario: Long tables
- **WHEN** a series table does not fit on the page
- **THEN** it continues on the next page with its header again, and each page has a footer with the title, the page number and the OOSST version

#### Scenario: Section choice per browser
- **WHEN** the user changes the section choice
- **THEN** the choice is stored in `oosst.v1.view.history.report_sections` for this browser

#### Scenario: Long notes and special letters
- **WHEN** a coach note is longer than one line, or a text has letters such as `č`, `š`, `ž` or `€`
- **THEN** the report shows the complete note with line breaks inside the margins, and it prints these letters

#### Scenario: Many metric columns
- **WHEN** the shot table shows 40 metrics, and the user downloads the report (`fr_par_015_many_metric_columns_do_not_overlap`)
- **THEN** the series table continues in more parts below the first part, each part starts with the shot number, and no text is on another text
