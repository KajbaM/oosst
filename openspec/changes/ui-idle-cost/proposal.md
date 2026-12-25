## Why

Each open page counted the frames of the browser for `client.perf`, also when nothing moved. This callback woke the browser 60 times per second. A tablet or a laptop that shows History, Settings or a Live view without a session used battery for no purpose. On the hub, each lane tile had its own callback.

## What Changes

- The client counts frames only while aim samples arrive.
- `client.perf` has no `render_fps` while the client does not count. Diagnostics then shows `--` for this client.

Measured on 2026-12-25 (Chromium without a window, 1366×768, no session, two runs of 6 s for each view):

| View | Browser time before | Browser time after |
|---|---|---|
| Live | 16 and 21 ms/s | 5.7 and 5.1 ms/s |
| History | 9 and 13 ms/s | 4.2 and 3.3 ms/s |
| Settings | 11 and 12 ms/s | 3.7 and 5.0 ms/s |

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: FR-NET-005, the frame rate of a page without a live trace.

## Impact

- `web/src/stream.ts`. No change of the station: each field of `client.perf` is optional.
