## Why
A camera frame can lose a USB packet, and the driver does not always mark this frame. The station refused an MJPEG frame that ended early only when the frame had no end marker. With an end marker, the decoder filled the missing blocks with zeros and gave no error. In a test, the station accepted about 99 % of the frames with a lost packet, and about 4 % of these frames moved the aim point by more than 0.3 mm. Such a point can be the point of a shot.

## What Changes
- The station refuses and counts an MJPEG frame with missing image data, also when the frame has an end marker (FR-CAP-004). The frame is a gap in the trace, not a wrong point.

- For a frame with restart markers, the station counts the blocks of each restart interval, because the decoder continues at the next marker after a loss.

## Impact
Capability: capture. Code: `camera/luma.rs`, `camera/jpeg_scan.rs`. `memchr` becomes a direct dependency; it was in the tree through `axum`. Complete frames give the same luma: 3998 recorded frames of a UVC camera are equal before and after the change.
