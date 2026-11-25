## MODIFIED Requirements

### Requirement: NFR-PERF-003 Total station CPU ≤ 35 % of one core at 100 fps (MJPEG 640×480, audio…
The station process SHALL use at most 35 % of one core at 100 fps (MJPEG 640×480, audio on, 2 connected clients, preview off).

Priority: S (Should) · Milestone: - · Origin: `oosst-spec/docs/05-non-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** the nightly release run replays a 20 s MJPEG 640×480 dataset at 100 fps with audio through the live pipeline (`crates/oosst-station/tests/cpu.rs`)
- **THEN** the user and system CPU time of the station process over 10 s is at most 35 % of the wall time
