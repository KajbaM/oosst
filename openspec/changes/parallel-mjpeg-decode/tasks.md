## 1. Implementation

- [x] 1.1 Decoder with helper threads and frames in their order
- [x] 1.2 Selection of the mode from the time for a frame
- [x] 1.3 Fault of a helper thread, and the end of the capture
- [x] 1.4 `decode_helpers` in the performance values and in the diagnostics view

## 2. Tests

- [x] 2.1 Same frames in the same order, with damaged frames
- [x] 2.2 Limits of the mode, one processor, refused threads, uncompressed frames
- [x] 2.3 Counters of a capture with helper threads, and a fault of a helper thread
- [x] 2.4 Load test on a Raspberry Pi 4 before and after the change: 575 of 1200 frames lost before at 1920×1080 and 60 fps, 1080 of 2400 at 1280×720 and 120 fps; none after it. 1280×720 at 60 fps and 640×480 at 100 fps use no helper thread
