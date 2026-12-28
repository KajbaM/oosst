### Fixed

- Search for the target in a large image (FR-DET-015, `full-frame-search`): with 1920×1080 and dim light, the search of the full image was slower than the camera. The station dropped frames and did not find the target again. The search now uses a reduced image first and needs 2 to 6 ms, not up to 65 ms.
