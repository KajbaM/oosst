## MODIFIED Requirements

### Requirement: FR-NET-002 Sequence-numbered WebSocket channels with replay
The station SHALL number the messages of each WebSocket channel with its own sequence, SHALL send each client the same sequence, SHALL replay missed messages from a buffer on resume, and SHALL report each lost range with an explicit `gap` message.

Priority: M (Must) · Milestone: M4 · Ref: 17 §3 · Origin: `docs/archive/04-functional-requirements.md`

#### Scenario: Behaviour matches the referenced specification
- **WHEN** two clients receive the `aim` channel at different read rates
- **THEN** both clients receive the same aim messages with the same `seq` values 1, 2, 3 and so on, with no `gap` message, and a read of one client does not remove messages for the other

#### Scenario: Resume replays missed messages
- **WHEN** a client reconnects with the epoch and the next `seq` of each channel, and the missed messages are still in the replay buffer
- **THEN** the station sends the missed messages of all channels in the order of the hub, then the new messages, without a gap

#### Scenario: Expired replay gives a gap
- **WHEN** a client resumes from a `seq` that is older than the replay buffer
- **THEN** the station sends `gap` with `from_seq`, `to_seq`, `reason` `expired` and the epoch, then the messages that the buffer still holds

#### Scenario: Other epoch gives a gap
- **WHEN** a client resumes with an epoch of an earlier station run
- **THEN** the station sends `gap` with `reason` `epoch` and does not replay messages

#### Scenario: Slow client
- **WHEN** the send queue of one client is full
- **THEN** the station drops the oldest messages of that client only, sends `gap` with `reason` `slow_client` and the `dropped` count, and counts the drops in the diagnostics

#### Scenario: Reconnect without a missing segment
- **WHEN** a browser client is offline for 5 s and connects again (E2E-03)
- **THEN** the aim sequences that it receives are contiguous, and the client has no gap

#### Scenario: Protocol mismatch
- **WHEN** a client sends `hello` with a protocol other than `oosst.v1`
- **THEN** the station sends `error` with `code` `protocol_mismatch` and closes the socket

#### Scenario: Commands over WebSocket
- **WHEN** a client sends cmd session.pause with an id
- **THEN** the station runs the command through the session actor and answers ack with the same id and ok true

#### Scenario: Unknown command
- **WHEN** a client sends cmd with an unknown name
- **THEN** the station answers ack with ok false and error.code unknown_command, and the socket stays open

#### Scenario: Silent connection
- **WHEN** an open connection gives no message for more than 12 s, for example after a loss of Wi-Fi, or a new socket does not open in 12 s (`web/src/stream.test.ts`)
- **THEN** the client shows `reconnecting`, connects again and resumes from the next `seq` of each channel, and a connection with one message each second stays open
