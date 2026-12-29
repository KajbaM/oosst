# data-storage

## ADDED Requirements

### Requirement: FR-DATA-011 Camera images for a problem report
The owner SHALL record the camera images for 10 s while the station tracks, and SHALL download them as one file that `replay` can play after it is unpacked. The recording SHALL not delay the camera pipeline, SHALL end at 256 MB of images, and SHALL show lost frames. The file SHALL have no sound. The station SHALL delete the file on request and at its next start.

Priority: S (Should) · Milestone: M9 · Ref: 19 §3.2 · Origin: change `camera-images`

#### Scenario: Record and replay
- **WHEN** the owner starts a recording in a camera session and downloads the file (`crates/oosst-station/tests/camera_images.rs`)
- **THEN** `tar` unpacks a complete dataset with each frame of the 10 s and `diagnostics.json`, and `replay` plays the folder without an error

#### Scenario: Size limit
- **WHEN** the frames of a recording have more bytes than the limit (`crates/oosst-station/src/recording/images_tests.rs`)
- **THEN** the recording ends before the first frame that does not fit, has each frame before it, and has `size_limit` true

#### Scenario: Refused recording
- **WHEN** the camera does not run, or a recording runs, and the owner starts a recording
- **THEN** the station answers 409, and the Diagnostics view shows the reason

#### Scenario: Deleted images
- **WHEN** the owner clicks "Delete the images" (`web/e2e/simulator.spec.ts`), or the station starts again
- **THEN** the station has no camera images

#### Scenario: Other roles
- **WHEN** a coach or a viewer requests a route of the camera images
- **THEN** the station answers 403
