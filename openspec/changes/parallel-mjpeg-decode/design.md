## Context
The capture thread puts the frames in a queue that drops the oldest frame when it is full (A4). The vision thread takes a frame, decodes it and gives it to the tracker. The tracker needs the frames in their order.

## Decisions
- **D1. Complete frames and not parts of a frame.** The decoder (`zune-jpeg`) has no interface for a part of a frame, and most cameras send no restart markers. Different frames do not depend on each other.
- **D2. The vision thread gives out the frames and collects them.** Each frame gets a ticket. The helper threads return the frames in any order, and the vision thread puts them in their order. There are no locks between the threads: two bounded queues, and `unpark` as the signal.
- **D3. Helper threads only when they are necessary.** A change of the thread costs time and power. The mean time for a frame, relative to the frame period, and the number of waiting frames select the mode. Two limits (80 % and 50 %) prevent a frequent change. The time alone is not sufficient: at a small load, the clock rate of the Raspberry Pi is low, and 640×480 at 100 fps then used the helper threads without a need. This added 1.1 ms to the latency.
- **D4. One frame more than the helper threads is given out.** So a helper thread does not wait for the vision thread. The other frames stay in the frame queue, where a full queue drops the oldest frame and counts it.
- **D5. At most 3 helper threads, and one processor stays free** for the capture, the sound and the session. The vision thread also needs one processor, so a host with 4 processors has 2 helper threads. A host with 2 processors has 1 helper thread: the vision thread then only does the tracking.

## Alternatives
- `libjpeg-turbo` decodes faster, but it is a C library with its own build on each platform.
- A lower rate of the tracking loses frames. The project owner does not accept lost frames.

## Risks
- The helper threads use more power on a Raspberry Pi. They run only when the station would lose frames without them.
