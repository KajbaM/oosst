# Modes Specification

## Purpose
Session modes: the preset and phase engine, the built-in presets, windows and their policies, signals, the preset editor, finals markers, the ISSF-conformity flag and per-phase targets. Narrative: `docs/design/12-sessions-modes-and-workflow.md` §3, §5 and §6.

## Requirements

### Requirement: FR-MOD-001 Phase engine as pure functions of time
The core SHALL run the phases, timers and signals of an `oosst.preset.v1` preset as pure functions of the session time and the session commands.

Priority: M (Must) · Milestone: M1/M7 · Ref: 12 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the engine runs the same preset with the same commands at the same session times twice
- **THEN** both runs give the same phase sequence, the same timer values and the same signal times, and a pause stops the phase timers

#### Scenario: Shot just before the end of the last phase
- **WHEN** the last window closes and ends the session, and the decision of a shot in this window comes 100 ms later
- **THEN** the shot counts in this window, the session stays ENDED, and a sound after the end gives no shot

#### Scenario: Shot just before a target change
- **WHEN** the decision of a shot comes after the phase of the shot ended and the next phase has another target
- **THEN** the shot has the target of its own phase and the score on that target

### Requirement: FR-MOD-002 All built-in presets of 12 §5
The station SHALL bundle all built-in presets of docs/12 §5. Each bundled preset SHALL pass the core validation and SHALL start a session.

Priority: M (Must) · Milestone: M7 · Ref: 12 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Every bundled preset is listed and valid
- **WHEN** a client calls `GET /api/v1/presets`
- **THEN** the list has the 14 presets of docs/12 §5, and each preset passes the core validation

#### Scenario: Every bundled preset starts a session
- **WHEN** a client creates a simulator session with each bundled preset
- **THEN** the station creates the session, and a preset with `start: auto` is RUNNING while a preset with `start: manual` waits in CREATED

### Requirement: FR-MOD-003 Window types series, duel and final_series
The phase engine SHALL support the window types `series`, `duel` and `final_series`. A shot outside a window SHALL follow the phase policy: `flag` counts it with the flag `out_of_window`, `zero` counts it as 0, and `reject` creates no shot. In a `duel` window, only the first shot of each visible period SHALL be in the window.

Priority: M (Must) · Milestone: M7 · Ref: 12 §3.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Flag policy
- **WHEN** a shot comes while no `series` window is open and the phase policy is `flag`
- **THEN** the shot is valid, it counts with its real score, and it has `out_of_window` true

#### Scenario: Zero policy
- **WHEN** a shot comes while no window is open and the phase policy is `zero`
- **THEN** the shot shows its real score, and `counted_tenths` and `counted_int` are 0

#### Scenario: Reject policy
- **WHEN** a shot comes while no window is open and the phase policy is `reject`
- **THEN** the engine creates no shot, and the sound event has reason `out_of_window`

#### Scenario: One shot per duel visible window
- **WHEN** two shots come in the same 3 s visible period of a `duel` window
- **THEN** the first shot is in the window and the second shot is out of window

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

### Requirement: FR-MOD-005 Preset editor with validation, timeline preview and JSON import/export
The Presets page SHALL let the user copy a preset, and edit, import and export custom presets as JSON. The station SHALL validate each preset with the core before it stores it, and SHALL keep the built-in presets read-only. The editor SHALL show a timeline preview with the durations and signal times that the core calculates.

Priority: S (Should) · Milestone: M7 · Ref: 12 §6 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Copy a built-in preset
- **WHEN** the user copies `issf_10m_ap_qualification` on the Presets page and saves it with a new name
- **THEN** the library stores a custom preset with a new id, and the New session dialog lists it

#### Scenario: Validation refuses a bad preset
- **WHEN** the user saves a preset with a window shorter than 1 s, or a timed phase without a shot limit
- **THEN** the station refuses it with 400 `invalid_args`, and the editor shows the core problem text at the field

#### Scenario: Timeline preview
- **WHEN** the user opens the timeline preview of a preset
- **THEN** the editor shows the total duration and the time of each signal, calculated by the core, with a min and max value for random durations

#### Scenario: Signal after the end of a phase with random durations
- **WHEN** a copy of `drill_shot_after_beep` has a voice signal 5 s after each window closes, and the phase ends when its 10th window closes
- **THEN** the preview shows 9 of these signals, and the engine plays 9

#### Scenario: Import and export
- **WHEN** the user exports a custom preset and imports the file again
- **THEN** the imported preset has the same JSON content and a new id, and an import with an unknown field is refused

#### Scenario: Built-in presets are read-only
- **WHEN** a client sends PATCH or DELETE for a built-in preset id
- **THEN** the station refuses it with 409 `conflict`

#### Scenario: Limits of a preset
- **WHEN** the user saves a preset with 4000000000 windows, or with a duration above 24 h
- **THEN** the station refuses it at once with 400 `invalid_args`, and the problem names the field and its limit

#### Scenario: Another editor during a slow answer
- **WHEN** the user saves a preset, presses Cancel before the answer of the station, and opens the editor of another preset (`web/src/librarySaves.test.tsx`)
- **THEN** the late answer does not close the second editor, and the text in it stays; while a save runs, the fields of its editor take no change, and while the page reads a preset for the editor, the other Edit buttons are disabled

### Requirement: FR-MOD-006 Informative elimination-point markers in the final simulation
In the final simulation, the engine SHALL emit the elimination points of docs/12 §5 as informative markers. The Live view and the series strip SHALL show a marker after each elimination point.

Priority: C (Could) · Milestone: M7 · Ref: 12 §5 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Marker after shot 12
- **WHEN** the 12th non-deleted match shot of an `issf_10m_final` session is created
- **THEN** the engine emits an elimination point, and the live view and the series strip show a marker after that shot

### Requirement: FR-MOD-007 ISSF-conformity flag in summaries (pauses or modified timing)
The end summary and the History summary SHALL show "not ISSF-conform" with the reason when a match phase was paused or its timing was modified.

Priority: S (Should) · Milestone: M7 · Ref: 12 §7 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Paused match is not conform
- **WHEN** the user pauses a timed match phase and ends the session
- **THEN** the end summary and the History summary show "not ISSF-conform" with the reason "paused"

#### Scenario: Session without a pause
- **WHEN** a session ends without a pause and without a change of the timing, for example free training or a match with extra shots (`web/e2e/history.spec.ts`)
- **THEN** the summaries show nothing about the ISSF rules, because the station checks only the timing

#### Scenario: Extended time is not conform
- **WHEN** the user runs `timer.extend` in a match phase
- **THEN** the summaries show "not ISSF-conform" with the reason for the modified timing

#### Scenario: Extensions have a limit
- **WHEN** the user runs `timer.extend` with a time that makes all extensions of the phase longer than 86400 s
- **THEN** the station refuses the command with `invalid_args`, and the end time of the phase stays the same

### Requirement: FR-MOD-008 Per-phase targets with a target-swap break
A preset SHALL set the target face per phase. At a change of the target face, the station SHALL start a target-swap break, load the calibration profile of the new target, and ask for a scale re-lock. Each shot SHALL store its `target_id`.

Priority: M (Must) · Milestone: M7 · Ref: 12 §3.4 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Swap break before the rapid stage
- **WHEN** an `issf_25m_pistol_full` session ends its precision stage
- **THEN** the station starts a `target_swap` break, the clients play voice `change_target`, and the UI shows the swap dialog

#### Scenario: Calibration profile and scale re-lock
- **WHEN** the target-swap break starts in a camera session
- **THEN** the station loads the calibration profile for the equipment, the new target and the distance, and the dialog asks for a 1 s steady aim to re-lock the scale

#### Scenario: Confirm continues
- **WHEN** the user presses Confirm, or runs `timer.skip`, in the swap dialog
- **THEN** the next phase starts on the new target, and each later shot stores the new `target_id`

#### Scenario: A target of a later phase is missing
- **WHEN** the user starts a session with a preset whose last phase names a target that the station cannot load
- **THEN** the station refuses the session with an error that names the target

#### Scenario: A target of a later phase is in use
- **WHEN** a session is open and the user deletes the custom target of a later phase
- **THEN** the station answers 409 and keeps the target

#### Scenario: Shots of the former face
- **WHEN** a session has a shot on the first face, and the next phase starts on another face (`web/e2e/modes.spec.ts`)
- **THEN** the Live target does not show this shot on the new face, and the shot drawer of the Coach view shows it on the first face

#### Scenario: One target in the view of the camera all the time
- **WHEN** the camera sees a target also in the break, and the user confirms the target change and fires a shot (`crates/oosst-station/src/session_actor/tests_runtime.rs`)
- **THEN** the episode of this shot starts after the break, and a correction of the series or from this shot does not move the shots on the former target

#### Scenario: Refused scale re-lock
- **WHEN** the station refuses "Accept" in the swap dialog (`web/e2e/wizard.spec.ts`)
- **THEN** the dialog shows the error until the next command of the user

#### Scenario: The camera has no scale for the new target
- **WHEN** the break starts, the camera never had a scale for the new target, and the user does the scale lock of the swap dialog (`crates/oosst-station/tests/target_swap.rs`)
- **THEN** the station stores the scale of the black disc of the new target, Confirm becomes available, and the session counts no skip without a scale

### Requirement: FR-MOD-009 Implicit window cues, quotas and extra-shot handling for windowed phases
In a windowed phase, the engine SHALL emit the implicit window cues of docs/12 §3.2 without entries in `signals`. A shot beyond the shot count of its window SHALL be out of window and SHALL NOT count toward the phase quota. In a phase without windows, each shot above the phase quota SHALL be out of window.

Priority: M (Must) · Milestone: M7 · Ref: 12 §3.2 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Implicit series cues
- **WHEN** a `series` window runs
- **THEN** the engine emits voice `ready` at series start, voice `attention` when `ready_s` ends, light green and beep `short` at window open, and light red at window close, without entries in `signals`

#### Scenario: Extra shots do not fill the quota
- **WHEN** a shot exceeds the shot count of its window in a windowed phase
- **THEN** the shot is out of window, and it does not count toward the phase quota

#### Scenario: Restore into a full match
- **WHEN** a 10 m air pistol match is complete with 60 shots, and the user restores a match shot that was deleted before
- **THEN** the last of the 61 shots in time order is out of window, a new delete takes the flag away, and with the policy `reject` the engine refuses the restore
