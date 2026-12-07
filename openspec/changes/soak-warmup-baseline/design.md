# Design: soak-warmup-baseline

## Context

The soak test (`crates/oosst-station/tests/soak.rs`) starts a station with the 250 fps simulator and two WebSocket clients. After a warm-up of `min(60 s, seconds / 4)` it reads the start values of the resident memory and of the aim latency p95. At the end it checks the memory growth (< 50 MB), the memory level (≤ 300 MB), the drops, the latency limit and the latency drift (p95 at the end ≤ 1.1 × p95 at the start).

The heap profile of 2026-12-03 shows that the hub rings and client queues grow to about 10 MB in the first 600 s and then stay flat.

## Decisions

### D1. Two start points

- The aim latency start value stays at the end of the current warm-up (60 s). A later start value can be higher and would make the drift check easier.
- The memory start value moves to the end of a memory warm-up of 600 s (`OOSST_SOAK_WARMUP_SECONDS`). For a manual soak shorter than 2400 s, the memory warm-up is at most a quarter of the soak, so a short run still measures growth.
- The 300 MB level check uses the larger of the two memory values at the two start points and the end value, so an early peak still counts.

### D2. The soak duration does not change

The measured period starts at the latency start point, as now. The memory warm-up is inside it, so the nightly run is not longer.

## Risks / Trade-offs

- [A leak in the first 600 s is not counted] → The 300 MB level check still includes the whole run, and a leak that grows during the first 10 min also grows after them.
