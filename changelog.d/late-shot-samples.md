### Fixed

- Position of a shot on a slow computer or with a large camera image (FR-SHOT-006, `late-shot-samples`): the station could decide a shot before the image after the shot was ready. The shot then had an approximate position or no position. The station now waits up to 500 ms longer when the camera already gave this image.
