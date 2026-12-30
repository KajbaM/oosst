### Fixed

- The import refuses a session file with an extreme number, for example a shot time near the limit of a 64-bit integer. Before, the session was imported, but its metrics and its trace could not be read (FR-DATA-005, `extreme-numbers`).
- A request for the simulator truth with an extreme time gets the answer 400. Before, the connection closed (FR-SIM-002, `extreme-numbers`).
