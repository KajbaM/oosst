## Why

One device in the LAN could stop the station for everybody, also without a client token. 1100 open connections took all 1024 file descriptors of the process. Then the browser of the owner got no answer, and the library could not open a file. A tablet that left the Wi-Fi without a goodbye held its connection for 15 minutes or more. A client could also start any number of camera previews, and each preview holds a thread that the library reads need too.

## What Changes

- One LAN address has at most 64 open connections, and all LAN addresses together have at most 512. A connection above a limit closes at once. The browser on the computer of the station has no limit.
- The station ends the connection of a device that does not answer for 60 s.
- The station runs at most 32 camera previews at the same time. One more gets 503 with a text that says what to do.
- A WebSocket message of a client has at most 256 KiB. Before, the limit was 64 MiB.
- `security.refused_connections` of the diagnostics counts the closed connections.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `nfr-reliability`: NFR-REL-016 (new).

## Impact

- `oosst-station`: the new module `connections.rs`, and the crate `socket2` as a direct dependency. It is already in the tree through `tokio`.
- A client that does not read for 60 s while the station has data for it loses its connection. The UI connects again and continues its streams.
