## MODIFIED Requirements

### Requirement: FR-SES-007 Series assignment and series totals
The engine SHALL give each shot a `series_index`: one series per window in windowed phases, else `floor((n−1)/series_size) + 1` over the valid shots of the phase. The engine SHALL make one series row with the totals for each series. A series SHALL be complete when it has at least the shots of its window, or the `series_size` shots of a phase without windows; else the statistics SHALL show it as partial.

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

#### Scenario: Window of one shot and extra shots
- **WHEN** a window has 1 shot, or a window of 5 shots gets a sixth shot with the policy `flag`
- **THEN** the statistics show the series as complete, although the preset phase has another `series_size`

#### Scenario: Calibration shots before the first series
- **WHEN** a session has 5 zeroing shots and then 1 practice shot
- **THEN** the series strip shows the practice shot and its total, and the PDF series table has no calibration shot

#### Scenario: Series of more than one phase
- **WHEN** a session has match series in two phases
- **THEN** the titles are "Phase 3, Match series 1" and "Phase 4, Match series 1", and a session with one match phase has the title "Series 1"

#### Scenario: Session without a summary
- **WHEN** a crash ends a session with series of 5 shots after 12 shots (`crates/oosst-station/src/history/tests.rs`)
- **THEN** History shows the series totals of 5, 5 and 2 shots, and not one series of 10 shots

### Requirement: FR-SES-005 Shot kinds, statuses and the out-of-window flag
Each shot SHALL have a kind (match, sighter, practice, calibration) and a status (valid, deleted, excluded, unscored). A shot outside a series window SHALL get the `out_of_window` flag and the policy of its phase (`flag`, `zero`, `reject`). In free training the sighter toggle SHALL mark the next shots as sighters; `session.start_with_sighters` (default on) sets it at the start.

Priority: M (Must) · Milestone: M4 · Ref: 12 §1, §3.1, §4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** a 25 m precision stage gets a shot at 190 s before the series window opens, with the policy `flag`, `zero` or `reject`
- **THEN** with `flag` the shot has `out_of_window` and a sixth shot in the five-shot window has `out_of_window` and counts 9, with `zero` the shot has `out_of_window`, status valid, the counted values 0 and the real score 7, and with `reject` the engine creates no shot and counts one `out_of_window` rejection

#### Scenario: Sighter toggle in free training
- **WHEN** the user switches the sighter toggle on before a shot and off before the next shot in free training
- **THEN** the first shot is sighter number 1 and the second is practice number 2, and in a match preset the toggle is refused

#### Scenario: Excluded status is produced
- **WHEN** the user excludes a shot from statistics
- **THEN** the shot gets status excluded, it does not count in totals or statistics, it stays visible in the shot table, the user can include it again, and each change writes an audit entry

#### Scenario: Out-of-window policies
- **WHEN** a shot comes outside a series window
- **THEN** `flag` keeps the score, `zero` counts 0 and keeps the real score, and `reject` creates no shot

#### Scenario: Metrics after an exclusion in History
- **WHEN** the user excludes a shot of a saved session, includes it again or changes its kind
- **THEN** the stored metrics of all shots are equal to the metrics of a recompute of the changed session with the same control time

#### Scenario: Metrics after an exclusion in Live
- **WHEN** the user excludes a shot of the live session (`web/e2e/live.spec.ts`)
- **THEN** the shot table shows the new metric values of the other shots without a new shot

#### Scenario: Excluded shot on the target
- **WHEN** the user excludes a shot and the target shows all shots with the group overlay (`web/e2e/live.spec.ts`)
- **THEN** the shot stays on the target, and the mean point of impact, the group circles and the session graphs do not use it

#### Scenario: Shot choice of the target in a new session
- **WHEN** the user selects shot 1 on the target and a new session starts (`web/e2e/live.spec.ts`)
- **THEN** the target shows the last shot of the new session

#### Scenario: Sighter switch at the shot time
- **WHEN** the user switches sighters on at 2 s and off at 4 s in free training, and then the decisions of shots at 1 s, 3 s and 5 s come
- **THEN** the shots are practice, sighter and practice

#### Scenario: Free training starts with sighters
- **WHEN** a free training session starts with the default settings, gets one shot, the user switches the sighters off, and a second shot comes
- **THEN** the first shot is a sighter and the second is practice; with `session.start_with_sighters` off the first shot is practice, and in a match preset the setting has no effect

#### Scenario: Mark in the shot list
- **WHEN** a session has a shot outside its window with the policy `flag` or `zero`
- **THEN** the shot list shows the mark "Outside" at the shot, and the tooltip tells that it counts with its score, or that it counts as 0
