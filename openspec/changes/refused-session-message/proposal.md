# A refused new session gives no false storage error

## Why

When the station refused a new session, it sent the message "History write failed; session stopped" to all clients. For example, a second tablet or the hub asked for a session while one session ran. Each screen then showed a red error, but no write failed and the session continued. A test with random messages on the live stream found this.

## What Changes

- Only the client that asked for the session gets the reason of the refusal, as before.
- The station sends no `error` message to the clients. This message is only for a write that failed.

## Capabilities

### Modified Capabilities

- `ui-general`: FR-UI-004.

## Impact

`crates/oosst-station/src/session_actor/run.rs`, `lifecycle.rs`, `outbox.rs`.
