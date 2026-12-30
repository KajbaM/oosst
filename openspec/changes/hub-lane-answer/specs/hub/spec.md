# Range hub

## ADDED Requirements

### Requirement: FR-HUB-023 Reason of a lane that did not do a range command
After a range command, the tile of each lane that did not apply it SHALL show one of these: "Refused" with the reason of the station, "Not sent" when the hub sent nothing to the lane, or "No answer" when the hub does not know if the lane did the command.

Priority: S (Should) · Milestone: - · Ref: 13 §5.4, 17 §4.9

#### Scenario: Three reasons
- **WHEN** one lane answers with the status 409, one lane is not paired, and one lane does not answer in time (`web/src/hub/rangeModel.test.ts`)
- **THEN** the tiles show "Refused", "Not sent" and "No answer", each with its reason

#### Scenario: Lane that stopped
- **WHEN** the program of a lane stops and the user sends a command to it (`web/e2e/hub.spec.ts`)
- **THEN** the tile shows "No answer:" and the reason
