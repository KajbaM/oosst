## MODIFIED Requirements

### Requirement: NFR-PERF-003 Station CPU load at 100 fps
The station process SHALL use at most 35 % of one core at 100 fps (MJPEG 640×480, audio on, 2 connected clients, preview off). The input loop SHALL read only the samples that it did not read before, and SHALL count each sample that it lost.

Priority: S (Should) · Milestone: - · Origin: `docs/archive/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the nightly release run replays a 20 s MJPEG 640×480 dataset at 100 fps with audio through the live pipeline (`crates/oosst-station/tests/cpu.rs`)
- **THEN** the user and system CPU time of the station process over 10 s is at most 35 % of the wall time

#### Scenario: Read position of the input loop
- **WHEN** the ring of 512 samples gets the samples 0, 1, 4 and 5, then 6 to 599, and a reader has the position 0, then 5 (`crates/oosst-station/src/camera/platform.rs`)
- **THEN** the reader gets 1, 4 and 5 without a loss, then the 512 samples 88 to 599 and a loss of 82, and a sample that the vision thread overwrites during the read counts as lost

#### Scenario: Order of the audio clock
- **WHEN** the audio clock gets periods with jitter, clock steps and a full window (`crates/oosst-core/src/audio/clock.rs`)
- **THEN** the order that it keeps between two periods gives the same bits for the rate and the offset as a full sort of the window
