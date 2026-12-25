## Why

A tablet or a laptop sleeps between two series, or the user looks at another tab. After that, the page showed old data for some seconds, and its values were wrong:

- A client that waits for its next attempt to connect waited up to 5 s after the page was visible again. A browser can slow the timers of a hidden page, so the wait could be one minute.
- An open socket that died in the sleep stayed for up to 12 s. The page showed the old trace as live.
- The clock of a browser can stop in a sleep. The client used its old clock samples for up to 40 s. In this time, the latency was wrong, and the client played the signals of a session at a wrong time.
- The frames that the browser did not draw in a hidden page counted as lost frames in the diagnostics: 3600 for each minute.

## What Changes

- The client connects at once when the page is visible again or the network comes back.
- An open socket must give a message in 3 s after that. The client sends a ping, so a live connection answers much earlier.
- A clock sample that can not agree with the older samples replaces them.
- A hidden page counts no lost frames.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `network`: FR-NET-013 (new), the wake of the client device.

## Impact

- `web`: `stream.ts`, `wake.ts`, `clockSamples.ts`. The hub lanes use the same client.
- docs/17 §3.8. No change of the protocol or the station.
