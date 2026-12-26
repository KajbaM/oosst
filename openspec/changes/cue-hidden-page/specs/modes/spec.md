## MODIFIED Requirements
### Requirement: FR-MOD-004 Scheduled voice, beep and light signals
The station SHALL send each voice, beep and light signal as `signal.cue` on the `timer` channel at least 200 ms before its session time. Each client SHALL play the cue at that time on its own clock, within ±20 ms of the other clients, as its signal choice sets. A voice cue without a recorded clip SHALL use speech synthesis, or show the text when speech synthesis is not available.

Priority: M (Must) · Milestone: M7 · Ref: 12 §3.3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Cue is sent ahead
- **WHEN** a preset signal or an implicit window cue is due at session time t
- **THEN** the station sends `signal.cue` on the `timer` channel at least 200 ms before t

#### Scenario: Client plays the cue at its time
- **WHEN** a client with the signal choice `play` receives `signal.cue` with type `beep` and value `short`
- **THEN** the client plays a 100 ms 1 kHz tone at the cue time, converted to the client clock with the ping/pong offset

#### Scenario: Two clients stay synchronised
- **WHEN** two clients on one station receive the same `signal.cue`
- **THEN** the scheduled play times of the two clients, converted to the station clock, differ by 20 ms or less

#### Scenario: Visual-only and mute choices
- **WHEN** a client sets its signal choice to `visual` or `mute`
- **THEN** a `visual` client shows only the light frame and the label, a `mute` client shows nothing, and the choice does not change other clients

#### Scenario: Voice fallback
- **WHEN** a `voice` cue has no recorded clip
- **THEN** the client speaks the clip text of docs/12 §3.3 with speech synthesis, or it shows the text and counts the cue as not spoken when speech synthesis is not available

#### Scenario: Signal choice without the Live view
- **WHEN** a client with the stored choice "mute" opens at `/coach` and a session plays its cues (`web/e2e/modes.spec.ts`)
- **THEN** the client speaks no voice cue

#### Scenario: Cues of a former session
- **WHEN** a client has a cue that is not due yet, another session starts, and the new session has a cue with the session time, type and value of an earlier cue (`web/src/cueScheduler.test.ts`)
- **THEN** the client cancels the cue of the former session and plays the cue of the new session

#### Scenario: Page in the background
- **WHEN** the sound is on, the page is hidden, and a voice cue is due (`web/src/cueScheduler.test.ts`)
- **THEN** an event of the audio clock starts the voice, and the late timer of the browser does not start it again
