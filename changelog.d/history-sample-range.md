### Changed

- History reads the metrics, the traces and the episodes of a long session faster, and a recompute needs less time. For a session with 1000 shots in 2 hours, the metrics of all shots need about 0.3 s. Before, they needed more than 2 s. All values stay the same (NFR-PERF-017, `history-sample-range`).
