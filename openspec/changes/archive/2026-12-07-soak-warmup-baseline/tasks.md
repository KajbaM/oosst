# Tasks

## 1. Spec and test

- [x] 1.1 Modify NFR-REL-002 (delta spec) with concrete scenarios for the memory warm-up. Update docs/19 §2.7. Verify: `openspec validate --all --strict`.
- [x] 1.2 Read the memory start value after `OOSST_SOAK_WARMUP_SECONDS` (default 600 s, at most a quarter of the soak) in `soak.rs`, and keep the latency start value at 60 s. Print both start values. Verify: a 300 s soak (`OOSST_SOAK_SECONDS=300`) passes its memory check and prints the start points.

## 2. Measurement

- [x] 2.1 Run the 2 h soak with `state-recent-shots` (its task 4.3). Write the result in `openspec/GAPS.md` ("Soak").

## Workflow follow-up

- Archive this change with `state-recent-shots`.
