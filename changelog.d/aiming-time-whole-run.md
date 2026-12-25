### Fixed

- The aiming time of a live shot counts the whole stay on the target. Before, the live value and the stored value stopped at 5.5 s, and only a read in History gave the correct value. The station corrects the stored values of earlier sessions after the update, while no session runs (FR-MET-001, `aiming-time-whole-run`).
