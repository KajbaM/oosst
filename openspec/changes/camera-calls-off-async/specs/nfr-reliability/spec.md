## ADDED Requirements

### Requirement: NFR-REL-008 A slow camera does not stop the station
A camera driver call of an API request SHALL NOT run on a worker of the async runtime. While a camera does not answer, the station SHALL answer the other requests and SHALL continue the live streams. A mode change, a control change and a scale lock SHALL be stored also when the client leaves before the answer.

Priority: M (Must) · Milestone: - · Ref: 14 §8.1

#### Scenario: More camera requests than workers
- **WHEN** the simulated camera needs 1.5 s for each answer (`camera.answer_ms`), and 6 clients at the same time read the camera list, the modes or the controls, select the camera, write a control or check the target (`crates/oosst-station/tests/slow_camera.rs`)
- **THEN** each camera request gets its answer, and `GET /api/v1/info` answers in less than 700 ms during that time

#### Scenario: The client leaves before the answer
- **WHEN** the request of a mode change, a control change or a scale lock ends before the camera answers (`crates/oosst-station/src/main.rs`)
- **THEN** the change continues, and the station stores it
