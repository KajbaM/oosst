### Fixed

- After an update, OOSST calculates the old sessions again only while no session is open. Before, a shot could appear late for this reason (NFR-REL-017, `history-writer-guard`).
- An internal error in one History operation no longer stops the saving of the later shots (NFR-REL-017, `history-writer-guard`).
- A file with an unusual name in the backup folder no longer stops the daily backup and the Data page (NFR-REL-017, `history-writer-guard`).
