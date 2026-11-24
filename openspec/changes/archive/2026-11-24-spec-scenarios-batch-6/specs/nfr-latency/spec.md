## MODIFIED Requirements

### Requirement: NFR-LAT-006 Signal cues (voice, beep, light) synchronised across clients within…
Each client SHALL schedule a `signal.cue` at its session time on its own clock with the ping/pong clock offset. The scheduled start of a beep and of a light frame SHALL agree across clients within ±20 ms. Voice cues have a lower accuracy, because the start delay of speech synthesis is not under client control (ADR-015).

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** two browser clients show the live view while a session with a preset of short cues runs (`web/e2e/modes.spec.ts`)
- **THEN** both clients schedule the `green`, `short` and `red` cues, and for each cue the scheduled station times differ by at most 20 000 µs and the wall-clock times by at most 20 ms

#### Scenario: Cue time from the clock offset
- **WHEN** the client has a clock sample with an offset of 1 000 000 µs and a session offset of 500 000 µs, and a beep cue at 2 000 000 µs arrives
- **THEN** the client schedules the beep at client time 1500 ms, and a second copy of the cue is not scheduled again

#### Scenario: Clock change before the cue
- **WHEN** a new clock sample moves the cue time by 2 ms or less, or by more than 2 ms before the cue time
- **THEN** the client keeps the schedule for the small change, and cancels and schedules the cue again for the large change
