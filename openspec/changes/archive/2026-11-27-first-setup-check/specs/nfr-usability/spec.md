## MODIFIED Requirements

### Requirement: NFR-USA-001 A first-time user completes hardware setup and calibration with the…
The system SHALL satisfy this requirement: A first-time user completes hardware setup and calibration with the wizards in ≤ 20 minutes, without reading external documentation.

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: First setup by a new user
- **WHEN** a person who has not used OOSST connects the camera and the microphone and completes the calibration wizard with the in-app texts only (`RELEASING.md`, check "First setup")
- **THEN** the person is done in 20 minutes or less, and the tester notes each step with a stop of more than 1 minute
