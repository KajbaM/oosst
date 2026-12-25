### Fixed

- After a recalibration, a new shot delay or "Refresh history", all parts of the History view show the new values, also the overlay traces, the scope graphs and the episodes (FR-REP-001, `history-refresh`).
- History follows a session that another device starts (FR-REP-001, `history-refresh`).
- "Refresh history" also refreshes the Progress tab, and an import from this tab opens the imported session (FR-HIST-002, FR-REP-001, `history-refresh`).
- The scope graphs of a session with a target swap use the correct target. Before, the expected total counted all shots on the first target (FR-PAR-005, `history-refresh`).
