# Design

## Context

A frame goes from the capture thread through a lock-free queue to the vision thread. The queue drops its oldest frame when it is full (A4). At 100 fps, a queue of 3 frames is full after 30 ms.

## Goals and non-goals

- Goal: other programs at the normal priority do not cause pipeline drops on Windows, and on Linux with the right.
- Goal: a burst of all driver buffers loses no frame.
- Non-goal: to prevent the effect of a stop of the whole computer (a frozen VM). No thread runs then.

## Decisions

### D1: Priorities

| Thread | Class | Windows | Linux |
|---|---|---|---|
| `cam-capture`, `audio-worker`, `sim-camera` | Critical | `THREAD_PRIORITY_TIME_CRITICAL` | `SCHED_FIFO` 20, else nice −10 |
| `cam-vision` | High | `THREAD_PRIORITY_HIGHEST` | `SCHED_FIFO` 10, else nice −10 |

The process keeps its normal priority class, so the History writer, the web server and the preview do not get an advantage over other programs. On Linux, `SCHED_RESET_ON_FORK` keeps the raised priority away from threads that a raised thread starts.

The capture of a preview without a session runs on a pool thread. It keeps its priority, because the pool uses the thread again for other work.

Alternative: raise the priority class of the process. Rejected: all threads get it, and a long recompute then slows the other programs of the user.

### D2: Queue length

The queue holds `camera.buffer_count` + 2 frames: all buffers of the driver, the frame that the camera delivers next, and one frame that the vision thread did not take yet. The value follows the setting, so there is no second constant (A3).

The vision thread needs 1 to 3 ms for each frame, so it removes a burst in less than two frame periods. The lag does not accumulate.

Alternative: a queue length in milliseconds. Rejected: at 30 fps it gives fewer frames than the driver has buffers.

### D3: Visible cause

`performance.max_queue_wait_us` is the longest time between the read of a frame and its processing. It shows a stall of the vision thread also when no frame was lost. `performance.vision_priority_raised` shows a refused priority (A10).

### D4: Load in the soak

`OOSST_SOAK_CPU_LOAD` starts busy threads at the normal priority in the test process. The Windows Nightly job runs a soak of 120 s with two threads for each logical processor (8 threads on the runner with 4 vCPU, 16 threads on the VM with 8 vCPU). With 16 threads on the runner (four threads for each processor), the station had 0 drops in six runs, but the test client and the WebSocket stream at the normal priority got too little CPU: the client received about 48 aim samples each second, and the soak requires more than 50. A real program, for example the update of Windows at 120 min, uses 60 to 99 % of the CPU, so two threads for each processor is more load than the runner gets from it. A Linux runner refuses the raised priority, so the Linux job has no load step.

## Risks

- A fault that makes the vision thread run without a pause can use one core at the raised priority. Linux limits `SCHED_FIFO` threads to 95 % of the time, and Windows gives waiting threads a boost.
- On a Linux desktop, the right is usually missing, so the threads stay at the normal priority. The station shows this. A later change can ask `rtkit` for the right.
