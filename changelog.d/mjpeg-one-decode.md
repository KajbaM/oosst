### Fixed

- Each MJPEG camera frame is decoded one time again. A library update made most frames need two decodes, so the decode took two times as long (FR-CAP-004, NFR-PERF-002).
