## ADDED Requirements

### Requirement: FR-HIST-006 Simulator sessions are no training
The progress chart, the personal bests and the training calendar SHALL leave out the sessions with the simulator. When the History filters show such sessions, the Progress sub-tab SHALL show their number and let the user include them. The personal-best facts of the share image SHALL compare only sessions with the same input source. The PDF report of a session with the simulator SHALL name the simulator.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6, 13 §6

#### Scenario: Bests of real shots
- **WHEN** a camera session has the total 560.0, and a simulator session of the same preset has the total 654.0
- **THEN** the best total is 560.0, and the panel shows "Include 1 session with the simulator"

#### Scenario: The user includes the simulator
- **WHEN** the user selects this check box and loads the page again
- **THEN** the best total is 654.0, the calendar has the shots of both sessions, and the check box is still selected

#### Scenario: Share image
- **WHEN** the user opens the share image of the best camera session, and a simulator session has a higher average
- **THEN** the image shows the personal best of the camera session

#### Scenario: PDF report
- **WHEN** the user makes the PDF report of a simulator session with the section "General information"
- **THEN** the report has the line "Input source" with the value "simulator", and the report of a camera session does not have this line
