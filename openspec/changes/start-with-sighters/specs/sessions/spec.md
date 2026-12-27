## MODIFIED Requirements

### Requirement: FR-SES-005 Shot kinds, statuses and the out-of-window flag
The engine SHALL give each shot a kind (match, sighter, practice, calibration) and a status (valid, deleted, excluded, unscored). A shot outside a series window SHALL get the `out_of_window` flag and the policy of its phase (`flag`, `zero` or `reject`). In free training the sighter toggle SHALL mark the next shots as sighters. Free training SHALL start with the toggle on when `session.start_with_sighters` is on (default).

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
