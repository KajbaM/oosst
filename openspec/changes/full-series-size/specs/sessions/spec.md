## MODIFIED Requirements

### Requirement: FR-SES-007 Series assignment and series totals
The engine SHALL give each shot a `series_index`: one series per window in windowed phases, else `floor((n−1)/series_size) + 1` over the valid shots of the phase. The engine SHALL make one series row with the totals for each series. A series SHALL be complete when it has the `series_size` shots of its phase; else the statistics SHALL show it as partial.

Priority: M (Must) · Milestone: M1 · Ref: 12 §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 10 m air pistol qualification gets 60 match shots after the sighting phase
- **THEN** shot 11 has `series_index` 2 and `number_in_series` 1, there are 6 series rows of 10 shots, and the match phase ends by shot count

#### Scenario: Series follow the session actor
- **WHEN** the user deletes a shot in the first series of 10 shots
- **THEN** the series strip, the series total, the Composite series filter and the session statistics use the core series_index, so the first series contains the next valid shot

#### Scenario: Older sessions without series data
- **WHEN** the session statistics get shots without series_index
- **THEN** the statistics group the shots by the configured series size, as before

#### Scenario: Complete series of five shots
- **WHEN** a 25 m session with `series_size` 5 has 12 shots
- **THEN** the statistics show two complete series and one partial series, and the partial series is not the worst series

#### Scenario: Stored session without the series size
- **WHEN** the user opens a session that was stored before its shots had the series size
- **THEN** the station reads the size from the stored preset of the session, and a session without a preset uses the default size of 10 shots
