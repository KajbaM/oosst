# Token cookie for each port

## Why

A browser sends a cookie to all ports of a host. A station and the range hub on one computer used the same cookie name. When a tablet paired with the second program, the cookie of the first one was lost. The WebSocket of the first program then got 401, and its live view did not connect.

## What Changes

- The name of the token cookie has the port of the station, for example `oosst_token_8080`.
- The station also accepts the cookie of a client that paired with an earlier version.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: new requirement FR-NET-015.

## Impact

`crates/oosst-station/src/access.rs`, `pairing_api.rs`, docs/15, docs/17 §2 and §4.8. The token, the roles and the attributes of the cookie do not change.
