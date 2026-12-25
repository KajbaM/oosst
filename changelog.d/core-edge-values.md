### Fixed

- The correlation chart shows no correlation when a metric has the same value for each shot. Before, a rounding error could give a perfect correlation (FR-MET-006, `core-edge-values`).
- A very large extension of the time (`timer.extend`) is refused. Before, it ended the phase at once (FR-MOD-007, `core-edge-values`).
- A last-shot correction that moves the zero by more than the permitted ±500 mm is refused. Before, the station stored it and then refused each manual change of the zero (FR-CAL-011, `core-edge-values`).
