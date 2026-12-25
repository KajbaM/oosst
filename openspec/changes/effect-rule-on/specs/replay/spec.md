## MODIFIED Requirements

### Requirement: FR-REP-002 Shot replay
The shot replay SHALL show the ghost trace and the progressive trace up to the playhead, in the colour modes of the trace. Its transport SHALL step ±1 sample and ±100 ms, jump to the shot, play at 0.1× to 4×, and loop a window around the shot.

In History, Previous shot and Next shot SHALL scroll only the scroll area of the shot table to show the selected row. They SHALL NOT scroll the page.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6.1 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user replays a shot, selects 0.1×, jumps to the shot and steps one sample forward
- **THEN** the playhead is at the shot time plus one sample interval, the progressive trace ends at the playhead over the ghost, and the loop window (default −3 s … +1.5 s) repeats when loop is on

#### Scenario: Next shot without the list
- **WHEN** the user replays shot 3 of a saved session in History and presses Next shot or the next-shot key
- **THEN** the replay loads the next valid shot, and the list selects its row and scrolls its own area to show the row

#### Scenario: Navigation keeps the page in place
- **WHEN** the replay is in view, the shot table is below it, and the user presses Next shot or Previous shot
- **THEN** the page scroll position does not change

#### Scenario: Row out of the list area
- **WHEN** the next shot's row is below the visible part of the shot table scroll area
- **THEN** the list area scrolls until the row is fully visible in it, and the header row stays visible

#### Scenario: Previous shot at the start
- **WHEN** the first valid shot is selected
- **THEN** Previous shot is disabled and the key does nothing

#### Scenario: Deleted shots are skipped
- **WHEN** the next shot in time is deleted
- **THEN** Next shot goes to the next valid shot

#### Scenario: Same shot selected again
- **WHEN** the replay stands before the shot time, so the shot is not visible, and the user clicks the same time of a timeline graph again, or Replay shot of the same shot (`web/e2e/timelineLanes.spec.ts`)
- **THEN** the click on the graph moves the playhead to its time again, and Replay shot shows the complete trace with the shot

#### Scenario: A shot without its own samples
- **WHEN** the user opens a promoted shot of an old session, and the stored samples of its episode end more than 1 s before the shot (`crates/oosst-station/src/history/tests.rs`)
- **THEN** the replay shows no trace and the text "No recorded trace is available for this shot.", and it does not show the trace of another shot

#### Scenario: Next shot two times
- **WHEN** a replay plays, and the user presses Next shot again before the trace of the next shot is loaded (`web/src/TargetView.test.tsx`)
- **THEN** the replay plays the shot that is selected last
