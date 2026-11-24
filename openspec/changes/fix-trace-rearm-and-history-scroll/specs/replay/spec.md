## MODIFIED Requirements

### Requirement: FR-REP-002 Shot replay
The system SHALL satisfy this requirement: Shot replay: ghost plus progressive trace, transport (±sample, ±100 ms, jump to shot), speeds 0.1–4×, loop window, colour modes.

In History, Previous shot and Next shot SHALL scroll only the scroll area of the shot list to show the selected row. They SHALL NOT scroll the page.

Priority: M (Must) · Milestone: M5 · Ref: 13 §6.1 · Origin: `oosst-spec/docs/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the user replays a shot, selects 0.1×, jumps to the shot and steps one sample forward
- **THEN** the playhead is at the shot time plus one sample interval, the progressive trace ends at the playhead over the ghost, and the loop window (default −3 s … +1.5 s) repeats when loop is on

#### Scenario: Next shot without the list
- **WHEN** the user replays shot 3 of a saved session in History and presses Next shot or the next-shot key
- **THEN** the replay loads the next valid shot, and the list selects its row and scrolls its own area to show the row

#### Scenario: Navigation keeps the page in place
- **WHEN** the replay is in view, the shot list is below it, and the user presses Next shot or Previous shot
- **THEN** the page scroll position does not change

#### Scenario: Row out of the list area
- **WHEN** the next shot's row is below the visible part of the shot list scroll area
- **THEN** the list area scrolls until the row is fully visible in it, and the header row stays visible

#### Scenario: Previous shot at the start
- **WHEN** the first valid shot is selected
- **THEN** Previous shot is disabled and the key does nothing

#### Scenario: Deleted shots are skipped
- **WHEN** the next shot in time is deleted
- **THEN** Next shot goes to the next valid shot
