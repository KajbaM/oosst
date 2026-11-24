# Tasks

## 1. Test and scenario

- [x] 1.1 Check the 300 MB limit in the soak. Verify: `OOSST_SOAK_SECONDS=60 cargo test --release -p oosst-station --test soak -- --ignored` (2026-11-24: 38.6 → 44.3 MB).
- [x] 1.2 Write the MODIFIED block and lower `LIMIT` by 1. Verify: `openspec validate --all --strict`.
