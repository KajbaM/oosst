# Proposal: revoke-streams

## Why

A revoke closed the live WebSocket of the client, but not the two other connections that do not end. A revoked browser of a hub kept the live stream of a lane, and a revoked tablet kept the camera preview. Both ended only when the client closed them.

## What Changes

- The relay socket of a hub closes with `error` `revoked` when the owner revokes the client or the client pairs again.
- The camera preview of a revoked client ends.

## Capabilities

### Modified Capabilities

- `network`: FR-NET-006.

## Impact

- `oosst-station`: `paired_clients.rs` (`revoked`), `hub_relay.rs`, `ws.rs`, `main.rs`.
- `docs/design/17` §2.
