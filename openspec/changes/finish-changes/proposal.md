## Why

When a client closed its connection before the answer, the HTTP server dropped the request at the point where it waited. A change of more than one step then stayed half done: the settings file had a new value, but the camera, the audio and the session used the old value. An owner claim of a headless station stayed reserved, so no client could claim the station before the next start. Only four camera requests had a protection against this.

## What Changes

- Each request that changes something (each method except `GET` and `HEAD`) runs in its own task after the station has the complete body. It finishes also when the client leaves.
- A panic of such a request gives the answer 500 `internal`. Before, the connection closed without an answer.
- The separate protection of the four camera requests is not necessary and goes away.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-015 (new).

## Impact

- `oosst-station`: one middleware of the router. No change of the API.
