## MODIFIED Requirements

### Requirement: FR-SHOT-012 What-if re-evaluation of recent events with modified thresholds
The what-if panel SHALL re-evaluate the detected candidates of the recent sound events with changed thresholds through the core gate function, and SHALL show the old and the new decisions. The settings SHALL change only when the user presses Apply.

Priority: S (Should) · Milestone: M7 · Ref: 09 §5.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: What-if with a changed relative margin
- **WHEN** the user sets `audio.rel_margin_db` to a new value in the what-if panel
- **THEN** the panel shows the old and the new decision of each recent event of the session, from the core gate function, and the settings do not change

#### Scenario: Apply the tested values
- **WHEN** the user presses Apply after a what-if
- **THEN** the station stores the tested values through the settings API, and later decisions use them

#### Scenario: Limit of the re-evaluation
- **WHEN** a lower trigger level would detect a sound that was never a candidate
- **THEN** the what-if does not show it, and the panel states that only detected candidates are re-evaluated

#### Scenario: Result of a former session
- **WHEN** a new session starts before the what-if of the former session answers (`web/src/lateAnswers.test.tsx`)
- **THEN** the panel does not show the events of the former session

#### Scenario: Settings change in another place
- **WHEN** the what-if panel is open, and another browser changes a gate value
- **THEN** the panel shows the new value, and a value that the user typed stays

#### Scenario: Refused value
- **WHEN** the station refuses the values of Apply
- **THEN** the panel shows the problem as a sentence, and the typed values stay
