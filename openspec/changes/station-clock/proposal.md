## Why

A Raspberry Pi has no real-time clock. Without internet, it continues after a start with the time of its last stop. New sessions then get a wrong date, and nothing tells the user (`docs/design/21` Q-PI-2).

## What Changes

- The UI compares the station clock with the clock of the browser at each diagnostics poll.
- From a difference of 5 minutes, a banner tells how much the station clock is behind or ahead.
- The user guide tells how to correct the clock of a Raspberry Pi.

## Capabilities

### Modified Capabilities
- `ui-general`: FR-UI-004 has the banner for different clocks.

## Impact

`web/src/stationClock.ts`, `stationStatus.ts`, `docs/user/`. The station does not change: `generated_unix_ms` of `GET /api/v1/diagnostics` already has its time. The dates of stored sessions do not change.
