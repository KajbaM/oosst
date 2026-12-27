## ADDED Requirements

### Requirement: FR-REP-010 Share image of a session
History SHALL make an image with the highlights of a saved session. The core SHALL select them from the result shots, the strongest one first. The image SHALL show the best shot with its trace, or all shots, and the name OOSST. The image of a simulator session SHALL tell this. The shooter name SHALL be off until the user switches it on. The browser SHALL make the image, and OOSST SHALL NOT send it to another computer.

Priority: S (Should) · Milestone: M8 · Ref: 11 §6.1, 13 §6.5

#### Scenario: Image of a session
- **WHEN** the user opens a saved session with shots and clicks "Share image"
- **THEN** a preview shows the image with a headline and the trace of the best shot, and "Save image" downloads a PNG file of 1080 × 1350 px

#### Scenario: Story format and all shots
- **WHEN** the user selects the story format and the picture "All shots"
- **THEN** the image has 1080 × 1920 px and shows all shots without a trace

#### Scenario: Highlights of different sessions
- **WHEN** one session has the best average of the shooter, and another session has three shots of low score
- **THEN** the first image has the headline "new personal best average", and the second one shows its best shot and its number of shots, without an average

#### Scenario: Private at first
- **WHEN** the session has a shooter and the user opens the dialog
- **THEN** the image does not show the shooter name until the user switches "Show the shooter name" on

#### Scenario: Session without a shot
- **WHEN** the session has no shot that counts in its statistics
- **THEN** History does not show the button "Share image"
