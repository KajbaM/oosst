## Why

A live session on the Raspberry Pi 4 uses almost one processor core. The profile shows work without a result: the input loop reads 512 samples and makes the complete diagnostics document 50 times each second, and the audio clock sorts its complete window for each period.

## What Changes

- The input loop reads only the new samples of the ring, and it makes the aim transform only when there is a new sample.
- The input loop asks for the selected camera and for its state directly. Before, it copied all camera settings and made the diagnostics document.
- A sample that the vision thread overwrites during the read counts as lost. Before, this loss was not counted.
- The audio clock keeps the sort order of its window between two periods.
- The stream hub makes no JSON text for an aim sample. Clients get this sample as a binary record.

The results are bit-identical, and no protocol or setting changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-003, the read position of the input loop and the order of the audio clock.

## Impact

- `oosst-core`: `audio/clock.rs`.
- `oosst-station`: `camera.rs`, `camera/platform.rs`, `hub.rs`, `main.rs`.

Measured with a release build and a simulated MJPEG camera (640×480, 100 fps, audio on, no client), as processor time for each second:

| Computer | Part | Before | After |
|---|---|---|---|
| Development computer | Async runtime (input loop and hub) | 13.1 ms to 13.7 ms | 6.7 ms to 7.6 ms |
| Raspberry Pi 4 | Async runtime (input loop and hub) | 94 ms to 97 ms | 39 ms to 42 ms |

One period of the audio clock takes 11 µs to 22 µs instead of 28 µs to 57 µs on the development computer (p50; 48 000 Hz with 480 and 240 samples, 44 100 Hz with 256 samples). The times and the statistics of 40 000 periods with jitter and a clock jump are bit-identical before and after.
