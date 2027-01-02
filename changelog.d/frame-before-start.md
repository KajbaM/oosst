### Fixed

- Start of a session (FR-DATA-003): the last camera frames from before the start are no longer in the session. They had the time 0, so the live trace showed them, and the log had the line "camera frame out of time order not stored".
