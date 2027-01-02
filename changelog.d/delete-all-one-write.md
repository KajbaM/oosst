### Fixed

- "Delete all sessions" (FR-SET-009): the station deletes all sessions in one write. Before, it made one write for each session, so 50 sessions needed 34 s on a slow disk, and no command of a client had an answer during this time. A power loss now leaves all sessions or none.
