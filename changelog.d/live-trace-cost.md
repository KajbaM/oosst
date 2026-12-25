### Changed

- A long hold does not make the Live view and the Coach view slow. After 15 s of aiming, one frame of the trace takes about 1 ms instead of 13 ms in the core. The two views use about a quarter to a third less processor time (NFR-PERF-015, `live-trace-cost`).
