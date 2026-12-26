## ADDED Requirements
### Requirement: NFR-REL-020 A sleep of the computer pauses the session
When the computer slept while a session was running, the station SHALL pause the session from the last session time before the sleep, and SHALL tell the reason to the clients. The station SHALL measure the sleep with the clocks of the operating system, so that a busy computer is not a sleep. A session that does not run SHALL NOT change.

Priority: S (Should) · Milestone: - · Ref: 14 §10

#### Scenario: Closed lid in a timed phase
- **WHEN** a session is in a phase of 4 s for 1 s, the computer sleeps for 60 s, and the user resumes the session (`crates/oosst-station/src/session_actor/tests_sleep.rs`)
- **THEN** the session was paused with one message, and the phase has 3 s left, on a system where the session clock continues during the sleep and on a system where it stops

#### Scenario: Sleep without a running session
- **WHEN** the computer sleeps during a pause of the session or after its end
- **THEN** the state of the session does not change, and the clients get no message

#### Scenario: Busy computer
- **WHEN** the station gets no processor time for some seconds, but the computer does not sleep (`crates/oosst-station/src/sleep_clock.rs`)
- **THEN** the session is not paused
