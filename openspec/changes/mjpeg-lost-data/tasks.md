## 1. Implementation

- [x] 1.1 Decode the frame without its end marker
- [x] 1.2 Count the blocks of each restart interval of a frame with restart markers

## 2. Tests

- [x] 2.1 Test with lost data at 40 positions of a frame with an end marker
- [x] 2.2 Recorded frames of a UVC camera: equal luma for each complete frame, and each simulated packet loss refused
- [x] 2.3 The decode time stays in the budget of docs/08 §9: p50 0.74 ms for a 640×480 frame (limit 1.5 ms)
- [x] 2.4 Test with restart markers: each loss refused, each complete frame accepted
