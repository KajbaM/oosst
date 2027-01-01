### Fixed

- Release acceleration and release quality (FR-MET-003): a shot between two frames no longer gives a false acceleration. Before, a constant motion of 10 mm/s at 100 fps gave −1000 mm/s² and lost up to 20 points of the release quality. Recalculate the metrics of a session to correct its stored values.
