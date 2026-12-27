## MODIFIED Requirements

### Requirement: FR-PAR-004 All traces view
History SHALL overlay the traces of every valid shot of a scope: the series of the selected shot, the phase of the selected shot, or the whole session. The traces SHALL use the same window, position modes, colours and legend as the shot compare (FR-REP-004).

Priority: M (Must) · Milestone: M8 · Ref: 13 §6.1 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: All traces of the session
- **WHEN** the user selects All traces with the scope "Session" in a session with 12 valid shots and 1 deleted shot
- **THEN** the target shows 12 traces, and the deleted shot has no trace

#### Scenario: All traces of a series
- **WHEN** the user selects All traces with the scope "Series" while shot 13 of series 2 is selected
- **THEN** the target shows the traces of the valid shots of series 2 only

#### Scenario: Leave the overlay
- **WHEN** the user selects "Single trace"
- **THEN** the target shows the replay of the selected shot again

#### Scenario: Long session
- **WHEN** the user selects All traces with the scope "Session" in a session with 250 valid shots (`web/src/traceRead.test.ts`)
- **THEN** History reads the traces with more than one request, and the target shows 250 traces

### Requirement: FR-PAR-014 Shift what-if per session
The station SHALL change the shot delay of a stored session after the fact, for one fire kind or for all audio shots: each audio shot of that scope moves by the change of the delay, its position comes from the stored samples at the new time, and the scores, totals and metrics are derived again with an audit entry per changed shot.

Priority: S (Should) · Milestone: M8 · Ref: 09 §6.1 · Origin: `docs/design/03-analysis-feature-set.md`

#### Scenario: Delay change moves the shots
- **WHEN** a stored session used a delay of 0 µs and the owner sets 20 000 µs for all audio shots
- **THEN** each audio shot time is 20 ms later, its position is the stored aim at that time, its score is computed again, and the session stores `shot_delays_us` with `dry` and `live` 20000

#### Scenario: Audit and totals
- **WHEN** the delay change moves two shots to other scores
- **THEN** the audit has a rescore entry for each of the two shots, and the session totals use the new scores

#### Scenario: Shots without audio or samples
- **WHEN** a shot has no sound onset, or no stored sample at the new time
- **THEN** the shot keeps its time and position, and the answer lists it as skipped

#### Scenario: Refused requests
- **WHEN** the session is active, the delay is outside −20 000 to 20 000 µs, or `fire_kind` is not `dry` or `live`
- **THEN** the station answers 409 for the active session and 400 for the delay or the fire kind, and changes nothing

#### Scenario: History control
- **WHEN** the owner enters 20000 µs in the History "Shot delay" control of the fire kind `live` and applies it
- **THEN** the History view shows the moved shots and the new scores

#### Scenario: Delay of one fire kind
- **WHEN** a stored session has dry and live shots and the owner sends `POST /api/v1/sessions/{id}/shot-delay` with `delay_us` 20000 and `fire_kind` `live` (`crates/oosst-station/src/history/tests.rs`)
- **THEN** only the live shots move, the dry shots are not in the answer, the session stores `shot_delays_us.live` 20000, and History shows one delay input for each fire kind of the session

#### Scenario: Older session with one delay
- **WHEN** a session stored before this change has `shot_delay_us` 1000 and the fire mode `air`
- **THEN** its shots have the fire kind `live`, the stored delay of each fire kind reads as 1000, and a change for `live` moves all its audio shots

#### Scenario: Skipped shot and the next change
- **WHEN** a change to 15 000 µs skips a shot, because it has no stored sample at the new time, and the owner then sets 0 µs
- **THEN** the other shots move back and the skipped shot keeps its time, and History shows the number of moved and skipped shots

#### Scenario: Edit after a delay change
- **WHEN** the user ends a session, sets the shot delay to 4000 µs in History and then edits the session (`crates/oosst-station/src/session_actor/tests_live_metrics.rs`)
- **THEN** the stored session still has `shot_delays_us` 4000

#### Scenario: History shows the delay in use
- **WHEN** a stored session used the setting `shot.delay_us.live` 4000 and no delay change came after it
- **THEN** the session detail has `shot_delays_us.live` 4000, and the "Shot delay" control of the fire kind `live` shows 4000
