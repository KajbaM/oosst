# data-storage

## ADDED Requirements

### Requirement: FR-DATA-012 Check of recorded camera images
`check-images <dir>` SHALL run the decoder, the detectors and the tracker of the camera pipeline on each frame of a dataset, with the settings and the scale of the recording. It SHALL show the number of frames with the target, and each time without the target with its reasons. It SHALL start no station and SHALL not change the data of the user.

Priority: C (Could) · Milestone: M9 · Ref: 19 §3.2 · Origin: change `check-images`

#### Scenario: Downloaded recording
- **WHEN** `check-images <dir> --out <dir>` runs on the unpacked camera images of a simulated session (`crates/oosst-station/tests/camera_images.rs`)
- **THEN** `frames.csv` has one row for each frame, and the report has the number of the rows with the target

#### Scenario: Time without a target
- **WHEN** the detection refuses three frames in a row, two without a disc and one because of a jump (`crates/oosst-station/src/camera/check_images.rs`)
- **THEN** the report shows the start and the end of this time, with "no disc 2, jump 1"

#### Scenario: Settings of the recording
- **WHEN** the dataset has `diagnostics.json` with other detector settings and no locked scale
- **THEN** the check uses these settings and does not expect a radius
