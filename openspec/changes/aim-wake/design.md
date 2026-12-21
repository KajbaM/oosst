# Design

## Context

`run_inputs` is one async task. It forwards camera samples, makes shot decisions and controls the capture. The vision thread is a normal thread and must not wait (A4).

## Decisions

### D1: `tokio::sync::Notify`

The vision thread calls `notify_one` after it stored the samples of a frame. The call does not wait for the input loop. It keeps at most one permit, so many frames during a long loop step give one wake, and the forward step then reads all new samples from the history ring (A6). No sample can get lost by a missing wake.

Alternative: a channel with the samples. Rejected: the ring already holds them, and a second queue needs its own drop rule.

### D2: The tick has priority

`select!` checks the tick first (`biased`), so a high frame rate cannot delay the shot decisions (NFR-LAT-004). A wake only forwards samples. It does not count as a tick.
