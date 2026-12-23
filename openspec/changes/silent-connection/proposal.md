# Proposal: silent-connection

## Why

The browser client had no check for a dead connection. After a loss of Wi-Fi or a sleep of a tablet, the browser can keep a dead socket open for minutes, because no close message arrives. During this time the coach view showed old data with the state "connected". A connect to a station that is not reachable also waited for the time limit of the browser. After two gaps in less than 0.5 s, the client asked for one snapshot only, so the state could miss the messages of the second gap.

## What Changes

- A client that receives no message for 12 s closes the socket and connects again with a resume. The same applies to a socket that does not open in 12 s.
- A snapshot request soon after another one goes out later and is not left out.

## Capabilities

### Modified Capabilities

- `network`: FR-NET-002.

## Impact

- `web/src/stream.ts`. No change of the protocol: the station sends `perf` each second and answers each ping already.
- The top bar shows the lost connection after 12 s.
