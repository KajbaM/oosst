## ADDED Requirements

### Requirement: FR-NET-013 Wake of the client device
When the page is visible again or the network comes back, the client SHALL connect at once if it has no connection, and SHALL end an open connection that gives no message in 3 s. The client SHALL replace its clock samples when a new sample shows that a clock stopped. A hidden page SHALL NOT count lost render frames.

Priority: S (Should) · Milestone: - · Ref: 17 §3.8 · Origin: `stream-wake`

#### Scenario: Page visible again without a connection
- **WHEN** the client waits for its next attempt to connect, and the page is visible again or the browser is online again (`web/src/streamWake.test.ts`)
- **THEN** the client connects at once, makes no second socket, and starts again with the shortest delay between two attempts

#### Scenario: Socket that died in the sleep
- **WHEN** the page is visible again and the open socket gives no message in 3 s
- **THEN** the client closes the socket and connects again with a resume

#### Scenario: Live socket after the wake
- **WHEN** the page is visible again and the station sends a message in 3 s
- **THEN** the client keeps the socket

#### Scenario: Clock that stopped in the sleep
- **WHEN** the offset of a new clock sample differs from the best sample by more than half of both round trips and 5 ms
- **THEN** the client uses only the new sample, also when its round trip is longer

#### Scenario: Hidden page
- **WHEN** the page is hidden for 60 s and visible again
- **THEN** `client.perf` counts no lost frame for this time
