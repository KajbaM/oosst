### Fixed

- Trace of a camera with a large image (FR-TRK-007, `late-samples`): when the decode of a frame took more than 40 ms, the Live view showed single dots and no trace. A late sample does not break the trace now. The decode of large MJPEG frames is also much faster in a development build.
