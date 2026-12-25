## Why

NFR-PERF-011 asks for a raised priority of the capture thread of a session. When a preview client opened the camera first, for example in the calibration wizard or in the New session dialog, the session joined that capture. The capture then continued on the pool thread of the client, at the normal priority. Other programs could delay it, and the driver could lose frames.

## What Changes

- The capture of a preview client runs on its own `cam-capture` thread with the raised priority. The pool thread of the client only waits for the end.
- The counters, the preview stream, the mode change and the end of the capture do not change.

On Windows, the Media Foundation capture already raised its thread in each case.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-performance`: NFR-PERF-011, a session that joins the capture of a preview.

## Impact

- `oosst-station`: `camera/platform.rs`. One more thread while a preview without a session runs.
- `docs/design/14-system-architecture.md` §3.
