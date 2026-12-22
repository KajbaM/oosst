# Design

## Context

`thread_priority::raise` raises the priority of the calling thread. Each real-time thread calls it as its first statement. On Windows the thread runs at the normal priority until then.

## Goals / Non-Goals

**Goals:**

- A real-time thread has its raised priority before it needs processor time for the first time.

**Non-Goals:**

- A pool of real-time threads that stays across camera opens.
- A change on Linux.

## Decisions

### D1: The starter raises the new thread

`raise_started(&handle, class)` calls `SetThreadPriority` with the handle of the new thread, directly after `spawn`. The new thread becomes ready at the raised priority, so it runs before the busy threads.

Alternative: start the thread suspended and resume it after the raise. Rejected: `std::thread` cannot start a suspended thread.

Alternative: the capture loop waits for the vision thread before it reads the first frame. Rejected: the source delivers frames from its open, so the frames are lost in the driver or in the simulated camera instead.

### D2: `crossbeam_utils` scope for the vision thread

`std::thread::ScopedJoinHandle` does not implement `AsRawHandle` on Windows. `crossbeam_utils::thread::ScopedJoinHandle` does. A panic of a scoped thread continues in the capture thread with `resume_unwind`, as with `std::thread::scope`.

### D3: No change on Linux

The Linux soak and the Linux load step show no late frames at an open. Linux cannot set `SCHED_RESET_ON_FORK` for another thread through `pthread_setschedparam`. So the new thread raises its own priority, as before.

### D4: The simulated camera starts its clock at the first read

A second diagnostic run (50972153635) showed that a new thread still starts 34 to 96 ms after its spawn under the load, also when its starter raised it: the log at its first statement shows priority 15. The cause is outside the station code (the thread start of the operating system). So the simulated camera thread starts its frame clock only when the pipeline reads the first frame. The simulated camera takes the place of the camera hardware, which does not depend on the start of a station thread.

### D5: The first read waits for the vision thread

The capture loop waits for the vision thread to enter its loop before it reads the first frame, at most 1 s. Without this, the frames of the late start of the vision thread overflow the frame queue (run 50968633765: 8 drops in one of six load steps). A real camera keeps its frames in the driver buffers until the first read; the driver then reports a gap, which the station counts (`driver_gaps`, A10).

## Risks / Trade-offs

- A vision thread that does not start in 1 s: the capture loop then reads as before, and the queue counts the drops.

- The raise from the starter can fail (for example, a handle without the access right). The new thread then raises its own priority as before; the starter logs the error at the debug level.
