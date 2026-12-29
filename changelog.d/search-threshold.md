### Fixed

- Target lost after a change of the light (FR-DET-019, `search-threshold`): the search used the brightness of the last searched area for the next one. After an aim at a bright wall, a target in dim light was found late. It is now found in the first frame.
- Target on a wall that is much brighter than the paper (FR-DET-018): the paper card could hide its own black disc in the search.

### Changed

- The search for the target in the full image needs about half of the time when objects are in view (FR-DET-019).
