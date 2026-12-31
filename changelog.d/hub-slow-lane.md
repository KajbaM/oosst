### Fixed

- A lane with a slow network does not delay the sessions of the other lanes on a range hub (FR-HUB-007, `hub-slow-lane`). Before, the hub waited for all downloads of a round, for up to 20 minutes, before it asked the lanes for new sessions.
