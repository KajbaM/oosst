## MODIFIED Requirements
### Requirement: NFR-PERF-011 Priority of the real-time threads
Each camera capture thread, the vision thread and the audio DSP thread SHALL run at a raised thread priority, so that other programs at the normal priority do not delay them. On a Linux desktop, the station SHALL ask RealtimeKit when the user has no right. When this is refused too, the station SHALL log a warning, SHALL continue at the normal priority, and SHALL show the refusal of the vision thread in the diagnostics.

Priority: M (Must) · Milestone: M9 · Ref: 14 §3 · Origin: OpenSpec change thread-priority

#### Scenario: CPU load of other programs on Windows
- **WHEN** a simulated camera session runs at 100 fps for 120 s on Windows, and two busy threads for each logical processor run at the normal priority in the test process (`crates/oosst-station/tests/soak.rs`, `OOSST_SOAK_CPU_LOAD`, release build)
- **THEN** `pipeline_drops` is 0 and `vision_priority_raised` is true

#### Scenario: The priority is active on Windows
- **WHEN** a station thread raises its priority on Windows (`crates/oosst-station/src/thread_priority.rs`)
- **THEN** the thread priority is 15 (time critical) for the class of the camera and audio threads, and 2 (highest) for the class of the vision thread

#### Scenario: Linux refuses the priority
- **WHEN** a station thread raises its priority on Linux without the right for `SCHED_FIFO` and for a negative nice value, and without RealtimeKit (`crates/oosst-station/src/thread_priority.rs`)
- **THEN** the thread continues at the normal priority, the station logs "Could not raise the thread priority", and the answer is false

#### Scenario: A new thread does not get the raised priority
- **WHEN** a raised thread starts another thread on Linux
- **THEN** the new thread has the normal priority

#### Scenario: New preview client during a mode change
- **WHEN** a preview client comes while a mode change stops the capture of a session (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the client does not open the camera; it waits at most 3 s for the capture thread of the session, which has the raised priority

#### Scenario: A session joins a preview
- **WHEN** a preview client opens the camera, and then a session uses the same capture (`crates/oosst-station/src/camera/capture_tests.rs`)
- **THEN** the capture runs on the thread `cam-capture` with the raised priority from its start, and the thread of the client keeps its priority

#### Scenario: Linux desktop
- **WHEN** the user has no right for a raised priority, and RealtimeKit is present (`crates/oosst-station/src/realtime_kit.rs`)
- **THEN** RealtimeKit gives each real-time thread the nice value −10, the thread does not wait for the answer, and `vision_priority_raised` becomes true

#### Scenario: Requests for other programs
- **WHEN** the camera is lost, and its threads start again each second (`crates/oosst-station/src/realtime_kit.rs`)
- **THEN** the station sends at most 10 requests in 20 s to RealtimeKit, and none for a thread that ended
