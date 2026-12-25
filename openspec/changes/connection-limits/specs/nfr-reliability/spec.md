## ADDED Requirements

### Requirement: NFR-REL-016 One device cannot use up the station
The station SHALL accept at most 64 open connections (160 on a hub) from one LAN address and 512 from all LAN addresses, SHALL count each connection that it closes for this reason, and SHALL have no limit for a loopback peer. It SHALL end the connection of a device that does not answer for 60 s. It SHALL run at most 32 camera previews, 24 of them for LAN addresses and 8 for one LAN address. A WebSocket message of a client SHALL have at most 256 KiB.

Priority: M (Must) · Milestone: - · Ref: 14 §9

#### Scenario: Too many connections from one address
- **WHEN** one LAN address has 64 open connections and opens one more (`crates/oosst-station/src/connections.rs`)
- **THEN** the station closes the new connection, another address and a loopback peer can connect, and a closed connection gives its place back

#### Scenario: Too many connections from many addresses
- **WHEN** 512 LAN addresses have one open connection each
- **THEN** the station closes the next connection of a LAN address, and a loopback peer can connect 512 times

#### Scenario: A device disappears
- **WHEN** a device leaves the network without the end of its connection
- **THEN** the connection has a keepalive and, on Linux, a user timeout of 60 s, so the system ends it

#### Scenario: Too many previews
- **WHEN** 32 camera previews run and a client opens one more (`crates/oosst-station/src/connection_limit_tests.rs`)
- **THEN** the client gets 503 `unavailable` with a text that tells to close a preview, and after the end of one preview the next request gets the preview

#### Scenario: One device opens many previews
- **WHEN** one LAN address has 8 camera previews and opens one more (`crates/oosst-station/src/connection_limit_tests.rs`)
- **THEN** the client gets 503 `unavailable`, and another address and the browser at the station get a preview

#### Scenario: A WebSocket message above the limit
- **WHEN** a client sends a text message of 256 KiB + 1 byte (`crates/oosst-station/src/connection_limit_tests.rs`)
- **THEN** the station closes this connection, and the other clients keep their streams
