### Fixed

- Frame times (FR-CAP-003): after one frame with a time that was too late, all later samples of the capture stayed late. The position of each shot then came from the wrong time. The sample times now come back to the frame times after some frames.
