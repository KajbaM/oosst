# Tasks

## 1. Latency

- [x] 1.1 Run the audio step every input tick. Verify: `cargo xtask ci`, `npm --prefix web run e2e`.
- [x] 1.2 Add the latency test. Verify: `cargo test -p oosst-station --test latency` (4 runs: 70–76 ms, commands about 3 ms).

## 2. Spec

- [x] 2.1 Write the MODIFIED blocks and lower `LIMIT` by 2. Verify: `openspec validate --all --strict`.
