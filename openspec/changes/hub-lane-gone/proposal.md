# A lane without power does not hold the results of the other lanes

## Why

At the end of a relay, a shooter can switch off a lane while the hub copies its session. A computer without power does not close its connections. The hub then waited for the rest of the file until the time limit of the download (300 s), and collected no session of the other lanes before that. In a test with two lanes in network name spaces, the good lane had no copy on the hub 75 s after the power loss of the other lane.

## What Changes

- The hub ends a connection to a lane when the computer of the lane does not answer for 15 s. The station has the same rule for its own clients, with 60 s (NFR-REL-016).

## Capabilities

### Modified Capabilities

- `hub`: new requirement FR-HUB-022.

## Impact

`crates/oosst-station/src/connections.rs`, `hub_client.rs`, `hub_relay.rs`, docs/17 §4.9. A slow lane that still answers keeps its connection.
