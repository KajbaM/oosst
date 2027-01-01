### Fixed

- Episodes with a short `trace.outside_hold_ms` (FR-TRK-002, FR-TRK-003): when the aim came back to the target inside the follow-through of a shot, the next hold got no episode. A hold without a shot was then not in the History. Each hold now has its episode.
