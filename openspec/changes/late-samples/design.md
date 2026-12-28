# Design: late samples

## D1. A stall is a silent camera

The stall check compares the present time with two times:

- the time of the newest frame read of the capture thread,
- the time of the newest release of the tracker.

Both must be older than the gap break. The release time alone is not sufficient: three decode threads start their frames at almost the same time and release them in groups. With 57 ms for each frame, the time between two groups is longer than the gap break of 40 ms.

When the camera gives frames but the tracker releases no sample for 1 s, the pipeline does not work. The check then reports a stall also.

## D2. The frame times break the trace

`TraceBuffer` compares the frame times of two samples with the gap break. A real gap thus still breaks the trace, also when no stall is reported.

## D3. Replay

A replay keeps the former check with the frame times on its data clock. Its result does not depend on the speed of the computer (A15).

## D4. Not in this change

The timeout of a shot decision stays at 50 ms after the needed frame (`docs/design/09` §5.2).
