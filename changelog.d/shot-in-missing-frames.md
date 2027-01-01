### Fixed

- Shot detection (FR-SHOT-017): a shot did not count when the camera gave no frames at its time, for example on a busy computer. Now it counts with the last position before the shot, at most 250 ms old, and the shot list shows the mark "Approx." for it.

### Added

- Shot list and last-shot card (FR-SHOT-017): a shot with an approximate position has the mark "Approx.".
