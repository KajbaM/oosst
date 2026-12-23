### Fixed

- A backup that a full disk or a power loss stops does not count as a backup, and a damaged backup is not restored (FR-DATA-006).
- A restore of a backup keeps the paired clients of now. Before, a revoked client could connect again (FR-DATA-006, FR-NET-006).
- A session that was open at the time of a backup is `recovered` after the restore, so it can be deleted (FR-DATA-006).
- The daily backup does not delay the saves of a session (FR-DATA-006, NFR-REL-002).
- The Data page counts more than 500 sessions (FR-SET-009).
