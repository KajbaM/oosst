# Proposal: soak-warmup-baseline

## Why

NFR-REL-002 permits less than 50 MB of resident memory growth in the 2 h soak. The test takes the start value after a warm-up of 60 s. At 60 s the replay rings of the hub are not full: they fill to their byte and time limits in about 600 s, about 10 MB in all (`openspec/GAPS.md`, "Soak", 2026-12-03). The rings are bounded caches by design (docs/17 §3.3). Their fill is not a degradation, but the test counts it as growth.

The project owner decided on 2026-12-07 to measure the memory growth after a warm-up that fills the rings, together with the change `state-recent-shots`, and not to raise the limit.

## What Changes

- **Spec:** NFR-REL-002 measures the resident memory growth from the end of a 600 s warm-up. The limit stays 50 MB. The scenario gets concrete values.
- **Test:** `nfr_rel_002_soak_memory_drops_and_latency_stay_bounded` reads the memory start value after `OOSST_SOAK_WARMUP_SECONDS` (default 600 s; at most a quarter of the soak for short manual runs). The aim latency start value stays at 60 s, so the latency check does not change.
- **Docs:** docs/19 §2.7 tells the warm-up rule.
- **Out of scope:** the 300 MB limit (NFR-PERF-004), the drops and latency checks, the allocator.

## Capabilities

### Modified Capabilities

- `nfr-reliability`: NFR-REL-002 (the start point of the memory growth).

## Impact

- `crates/oosst-station/tests/soak.rs`, docs/19 §2.7, `openspec/specs/nfr-reliability/spec.md` (after the archive).
- The nightly run time does not change: the soak duration counts from the 60 s latency start value, as now.
