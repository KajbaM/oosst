### Added

- Live-fire hole detection (FR-CAL-013, `m10-hole-detection`): the station finds the new hole of each live shot in the camera image and corrects the zero for the next shots. The Live view shows each result, each change of the zero and why a hole was not used. A result does not go to another session, and a change of the zero between a shot and its result does not count twice. It is off by default (Settings → Calibration, advanced mode). It is not tested with a real gun yet.
