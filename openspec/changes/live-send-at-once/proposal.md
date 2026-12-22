# Proposal: live-send-at-once

## Why

The end-to-end check of NFR-LAT-002 (p95 at most 50 ms) failed two times in CI with 56.9 ms. The check is right: two defects of the station made live samples late, also on an idle computer.

- The station did not turn on `TCP_NODELAY`. The system keeps a small packet back until the client confirms the packet before it. One time per second, one or two `aim` messages came 20 to 40 ms late at the browser.
- The last sample before a tracking loss waited for the next `aim` message, and a frame without a target sends none. This sample came 40 ms late at 50 fps, and at most 100 ms late. The specification asks for one frame.

The p95 of the browser was up to 62 ms in one second of each shot cycle. With both corrections it is 24 to 31 ms.

## What Changes

- The station sends each small message at once (`TCP_NODELAY`) on each accepted connection and on the connection of the hub to a station.
- The session actor confirms the last provisional sample when the next frame has no aim point. The hub then releases the held sample.
- The tests that check log lines do not depend on the other test threads (`app_settings.rs`).

## Capabilities

### Modified Capabilities

- `detection`: FR-DET-009.
- `nfr-latency`: NFR-LAT-002.

## Impact

- Code: `network.rs`, `main.rs`, `hub.rs`, `hub_relay.rs`, `session_actor/simulator.rs`. The protocol does not change: no client receives the confirmation.
- Documents: docs/08 §6.2, docs/17 §3.9, `openspec/GAPS.md`.
