### Changed

- History opens a session with fewer requests: the station computes the metrics of the shots once, not two times (FR-REP-001, `history-loads`).
- A refresh, a correction or an excluded shot in History keeps the session on the page until the new values arrive.

### Fixed

- History shows an error when the episodes, the overlay traces, the scope graphs or the model session do not load. Before, the episode list said that the session has no episodes (NFR-USA-005, `history-loads`).
- The error of one shot or of a failed refresh goes away after the next good read.
