## MODIFIED Requirements

### Requirement: FR-REP-010 Share image of a session
History SHALL make an image with the highlights of a saved session. The core SHALL find the facts and select the strongest ones. The user SHALL select the scores (decimal, integer or both), the headline, the facts and the picture. The image SHALL show the name OOSST and mark a simulator session. The shooter name SHALL be off until the user switches it on. OOSST SHALL NOT send the image to another computer.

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

#### Scenario: Decimal, integer or both scores
- **WHEN** a session has the total 412.8 (396 points), and the user selects the headline "total" and then the scores "Decimal", "Integer" and "Decimal and integer"
- **THEN** the headline is "412.8", "396" and "412.8 / 396"

#### Scenario: Integer scores in the image
- **WHEN** a session has the best decimal average but not the best integer average of the shooter, and the user selects "Integer"
- **THEN** the image has no "new personal best average", and it has no "perfect shot" for a 10.9

#### Scenario: Selected facts
- **WHEN** the user opens the dialog for a session of 40 shots, switches "total" on and switches "average" off
- **THEN** the image first has "40 shots" in the automatic selection, then shows the total and not the average, and the dialog has the same choices for the next image

#### Scenario: Private at first
- **WHEN** the session has a shooter and the user opens the dialog
- **THEN** the image does not show the shooter name until the user switches "Show the shooter name" on

#### Scenario: Session without a shot
- **WHEN** the session has no shot that counts in its statistics
- **THEN** History does not show the button "Share image"

#### Scenario: Shot far above the centre
- **WHEN** the shot with the largest distance is at 12 o'clock, and the image shows all shots with two rows of facts
- **THEN** the picture of the target shows that shot completely

#### Scenario: Series of five shots
- **WHEN** a 25 m session has two or more complete series of 5 shots
- **THEN** the facts have "best series"

#### Scenario: Shot that counts zero
- **WHEN** a 10.6 out of its window counts 0
- **THEN** the numbers of tens and inner tens do not contain it, as in the statistics
