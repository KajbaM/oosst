### Changed

- The target detection uses less processor time (NFR-PERF-002, `vision-cost`). On a Raspberry Pi 4, a search in the full frame takes 2.3 ms instead of 7.9 ms, so the station loses no frame at 100 fps when the shooter aims again. The results are the same.

### Fixed

- Target detection (NFR-PERF-016, `vision-cost`): a straight edge in the search area, for example the edge of a sheet of paper in a shadow, no longer stops the detection for seconds. A wrong scale also does not stop it.
