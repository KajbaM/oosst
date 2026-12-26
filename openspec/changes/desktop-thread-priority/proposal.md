## Why
A user of a Linux desktop has no right to raise the priority of a thread. So the camera, vision and audio threads of OOSST ran at the normal priority for each desktop user, and only the Raspberry Pi service had the priority. On a busy computer the vision thread then waits. In a test run with other work on the computer, one frame waited 110 ms and the station lost it.

## What Changes
- When the user has no right, the station asks RealtimeKit for nice −10. This service of the desktop does the same for the sound system.
- The real-time thread does not wait for the answer, and `vision_priority_raised` of the diagnostics follows it.
- The station sends at most 10 requests in 20 s, so that other programs of the user still get their answers.

Longest wait of a frame in 45 s at 50 fps, with the web tests as load on a computer with 22 processors, 3 runs each:

| Priority | Longest wait |
|---|---|
| Normal | 81.6 ms, 4.3 ms, 5.8 ms |
| Nice −10 from RealtimeKit | 2.8 ms, 2.8 ms, 2.8 ms |

## Impact
Capability: nfr-performance (NFR-PERF-011). Code: `realtime_kit.rs` (new), `thread_priority.rs`, `camera/platform.rs`, `main.rs`. No new dependency: `zbus` is already in use. Windows and the Raspberry Pi service do not change. A computer without RealtimeKit works as before and logs the warning. The request goes to a service on the same computer, not to the network.
