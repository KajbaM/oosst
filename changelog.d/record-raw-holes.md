### Fixed

- A raw recording keeps the times of the sounds and frames after a loss (FR-DATA-009, `record-raw-holes`). When the audio input lost samples, each later sound was too early, and the dataset was marked as complete. After a restart of the camera or the microphone, the later times were wrong.
