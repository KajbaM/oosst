### Fixed

- **Undo shot** deletes the last valid shot. Before, it deleted an excluded shot and the exclusion was lost (FR-SES-006, `undo-and-restore-rules`).
- When you restore a deleted shot into a complete match, the last shot gets the mark "out of window", because it is above the shot count of the match (FR-MOD-009, `undo-and-restore-rules`).
