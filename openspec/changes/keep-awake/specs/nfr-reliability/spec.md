## ADDED Requirements
### Requirement: NFR-REL-019 The computer stays awake during a session
While a session runs, and for 10 minutes after it, the station SHALL ask the operating system to keep the computer and its screen awake. The operating system SHALL be able to remove the request when the station ends, also after a crash. The station SHALL NOT ask with simulated devices or as a hub. A refused request SHALL NOT stop the session, and the station SHALL log it.

Priority: S (Should) · Milestone: - · Ref: 14 §10

#### Scenario: Pause and end
- **WHEN** a session runs for more than an hour, and then has a pause or ends (`crates/oosst-station/src/keep_awake.rs`)
- **THEN** the station keeps its request for 10 minutes more, and then removes it

#### Scenario: Linux desktop
- **WHEN** a session starts on a Linux desktop
- **THEN** the station calls `Inhibit` of `org.freedesktop.ScreenSaver` on the session bus one time, and keeps the connection open until the request ends

#### Scenario: Windows
- **WHEN** a session starts on Windows
- **THEN** Windows accepts the request of `SetThreadExecutionState` for the system and the display

#### Scenario: Refused request
- **WHEN** the computer has no desktop, or the desktop refuses the request
- **THEN** the session runs, the log has one message, and the station asks again only when a session starts or continues
