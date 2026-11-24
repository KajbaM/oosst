# Tasks

## 1. Forward tick, test and scenarios

- [x] 1.1 Forward the camera samples every 5 ms. Verify: `cargo xtask ci`, `npm --prefix web run e2e`.
- [x] 1.2 Check the aim latency in the release soak. Verify: `OOSST_SOAK_SECONDS=120 cargo test --release -p oosst-station --test soak -- --ignored`.
- [x] 1.3 Write the MODIFIED block and lower `LIMIT` by 1. Verify: `openspec validate --all --strict`.
